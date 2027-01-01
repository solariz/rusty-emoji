//! Puts text on the clipboard and pastes it into the window that has the focus.
//!
//! Wayland keeps no copy of the clipboard: the text exists only as long as its owner answers requests
//! for it. So we have to stay until somebody has read it, but never longer than [`PATIENCE`].

use std::fs::File;
use std::io::{self, PipeReader, PipeWriter, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::globals::{BindError, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop, event_created_child,
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self, ExtDataControlDeviceV1},
    ext_data_control_manager_v1::ExtDataControlManagerV1,
    ext_data_control_offer_v1::ExtDataControlOfferV1,
    ext_data_control_source_v1::{self, ExtDataControlSourceV1},
};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput;

use crate::log::{log, warning};

/// How long we wait for somebody to read the text.
const PATIENCE: Duration = Duration::from_secs(1);
/// Most programs ask several times, each time for another format. Plasma's clipboard keeps nothing if
/// we leave in between. So we stay until nobody has asked for this long.
const AFTER_READING: Duration = Duration::from_millis(50);

const TEXT_TYPES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
/// Plasma's clipboard ignores texts that have this type with this content. It was made for password
/// managers.
const IGNORE_TYPE: &str = "x-kde-passwordManagerHint";
const IGNORE_CONTENT: &[u8] = b"secret";

// From linux/input-event-codes.h
const KEY_LEFT_CTRL: u32 = 29;
const KEY_LEFT_SHIFT: u32 = 42;
const KEY_V: u32 = 47;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shortcut {
    #[default]
    CtrlV,
    CtrlShiftV,
}

impl Shortcut {
    fn keys(self) -> &'static [u32] {
        match self {
            Self::CtrlV => &[KEY_LEFT_CTRL, KEY_V],
            Self::CtrlShiftV => &[KEY_LEFT_CTRL, KEY_LEFT_SHIFT, KEY_V],
        }
    }
}

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Whether KWin lets us press keys. It offers the interface only to programs with permission.
/// Without a session, not even copying works.
pub fn is_allowed() -> Result<bool, Error> {
    Ok(Session::new()?.keyboard().is_some())
}

/// Pastes the text into the focused window. If that is not possible, it stays on the clipboard.
pub fn insert(text: &str, shortcut: Shortcut) -> Result<(), Error> {
    let mut session = Session::new()?;
    if let Some(keyboard) = session.keyboard() {
        // Nobody but the target shall read it. Then we know when it has the text, and Plasma's
        // clipboard puts back the old content after we exit.
        let text = session.offer(text, true);
        session.queue.roundtrip(&mut session.state)?;
        keyboard.authenticate("rusty-emoji".into(), "Insert the chosen emoji".into());
        for key in shortcut.keys() {
            keyboard.keyboard_key(*key, 1);
        }
        for key in shortcut.keys().iter().rev() {
            keyboard.keyboard_key(*key, 0);
        }
        log!("pressed {shortcut:?}");
        if session.wait_for_reader(&text, Instant::now() + PATIENCE)? {
            log!("inserted");
            return Ok(());
        }
        warning!("nobody has pasted it, so it stays on the clipboard");
    } else {
        warning!("KWin does not allow us to insert, so it is only copied");
    }
    let text = session.offer(text, false);
    if !session.wait_for_reader(&text, Instant::now() + PATIENCE)? {
        warning!("no clipboard manager has taken it, so it is gone when we end");
    }
    Ok(())
}

/// Keeps copied text available while the picker is open.
pub struct Clipboard {
    texts: Sender<String>,
    /// Each byte announces a text. Closing it ends the thread.
    bell: PipeWriter,
    thread: JoinHandle<()>,
}

impl Clipboard {
    pub fn new() -> Result<Self, Error> {
        let session = Session::new()?;
        let (texts, receiver) = mpsc::channel();
        let (listener, bell) = io::pipe()?;
        let thread = thread::Builder::new().spawn(move || {
            // Without a connection there is no clipboard, and nobody left to tell.
            let _ = serve(session, &receiver, listener);
        })?;
        Ok(Self {
            texts,
            bell,
            thread,
        })
    }

    pub fn copy(&mut self, text: &str) -> Result<(), Error> {
        self.texts.send(text.to_owned())?;
        self.bell.write_all(&[0])?;
        Ok(())
    }

    /// Waits until somebody has read the last text.
    pub fn finish(self) {
        drop(self.texts);
        drop(self.bell);
        let _ = self.thread.join();
    }
}

fn serve(
    mut session: Session,
    texts: &Receiver<String>,
    mut listener: PipeReader,
) -> Result<(), Error> {
    let mut last = None;
    loop {
        session.wait(None, Some(listener.as_fd()), || false)?;
        let closed = listener.read(&mut [0; 16])? == 0;
        while let Ok(text) = texts.try_recv() {
            last = Some((session.offer(&text, false), Instant::now() + PATIENCE));
        }
        if closed {
            break;
        }
    }
    if let Some((text, deadline)) = last
        && !session.wait_for_reader(&text, deadline)?
    {
        warning!("no clipboard manager has taken the copy, so it is gone when we end");
    }
    Ok(())
}

/// Text that we have on the clipboard.
struct Offered {
    text: String,
    times_read: AtomicUsize,
    /// Somebody else has copied something.
    was_replaced: AtomicBool,
}

#[derive(Default)]
struct State {
    /// What is on the clipboard. We never read it, but have to tell KWin when we no longer need it.
    current: Option<ExtDataControlOfferV1>,
}

struct Session {
    connection: Connection,
    globals: GlobalList,
    queue: EventQueue<State>,
    state: State,
    manager: ExtDataControlManagerV1,
    device: ExtDataControlDeviceV1,
    source: Option<ExtDataControlSourceV1>,
}

impl Session {
    fn new() -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (globals, queue) = registry_queue_init::<State>(&connection)?;
        let handle = queue.handle();
        let manager: ExtDataControlManagerV1 = globals.bind(&handle, 1..=1, ())?;
        let seat: WlSeat = globals.bind(&handle, 1..=5, ())?;
        let device = manager.get_data_device(&seat, &handle, ());
        Ok(Self {
            connection,
            globals,
            queue,
            state: State::default(),
            manager,
            device,
            source: None,
        })
    }

    fn keyboard(&self) -> Option<OrgKdeKwinFakeInput> {
        let keyboard: Result<_, BindError> = self.globals.bind(&self.queue.handle(), 4..=5, ());
        keyboard.ok()
    }

    fn offer(&mut self, text: &str, hidden_from_history: bool) -> Arc<Offered> {
        let offered = Arc::new(Offered {
            text: text.to_owned(),
            times_read: AtomicUsize::new(0),
            was_replaced: AtomicBool::new(false),
        });
        let handle = self.queue.handle();
        let source = self
            .manager
            .create_data_source(&handle, Arc::clone(&offered));
        for kind in TEXT_TYPES {
            source.offer(kind.into());
        }
        if hidden_from_history {
            source.offer(IGNORE_TYPE.into());
        }
        self.device.set_selection(Some(&source));
        log!("on the clipboard: {} bytes", text.len());
        if let Some(old) = self.source.replace(source) {
            old.destroy();
        }
        offered
    }

    /// Waits until the text was read and the reader has all it wants. Returns whether it was read.
    fn wait_for_reader(&mut self, text: &Offered, deadline: Instant) -> Result<bool, Error> {
        let times_read = || text.times_read.load(Ordering::Relaxed);
        let was_replaced = || text.was_replaced.load(Ordering::Relaxed);
        self.wait(Some(deadline), None, || times_read() > 0 || was_replaced())?;
        if times_read() == 0 {
            return Ok(false);
        }
        // Somebody who never stops asking must not keep us alive.
        let limit = Instant::now() + PATIENCE;
        while !was_replaced() && Instant::now() < limit {
            let before = times_read();
            let quiet = Some(Instant::now() + AFTER_READING);
            self.wait(quiet, None, || times_read() > before || was_replaced())?;
            if times_read() == before {
                break;
            }
        }
        Ok(true)
    }

    /// Answers requests until `done`, until the deadline, or until `bell` has something to read.
    fn wait(
        &mut self,
        deadline: Option<Instant>,
        bell: Option<BorrowedFd>,
        done: impl Fn() -> bool,
    ) -> Result<(), Error> {
        loop {
            self.queue.dispatch_pending(&mut self.state)?;
            if done() {
                return Ok(());
            }
            self.queue.flush()?;
            let Some(events) = self.queue.prepare_read() else {
                continue;
            };
            let left = match deadline.map(|end| end.saturating_duration_since(Instant::now())) {
                Some(Duration::ZERO) => return Ok(()),
                left => left.and_then(|left| Timespec::try_from(left).ok()),
            };
            let display = self.connection.as_fd();
            let mut waiting = vec![PollFd::from_borrowed_fd(display, PollFlags::IN)];
            waiting.extend(bell.map(|bell| PollFd::from_borrowed_fd(bell, PollFlags::IN)));
            match poll(&mut waiting, left.as_ref()) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(error) => return Err(error.into()),
            }
            let is_ready = |i: usize| waiting.get(i).is_some_and(|fd| !fd.revents().is_empty());
            let rings = is_ready(1);
            if is_ready(0) {
                events.read()?;
            }
            if rings {
                self.queue.dispatch_pending(&mut self.state)?;
                return Ok(());
            }
        }
    }
}

impl Dispatch<ExtDataControlSourceV1, Arc<Offered>> for State {
    fn event(
        _: &mut Self,
        _: &ExtDataControlSourceV1,
        event: ext_data_control_source_v1::Event,
        offered: &Arc<Offered>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_source_v1::Event::Send { mime_type, fd } => {
                let is_text = mime_type != IGNORE_TYPE;
                log!("somebody reads the clipboard as {mime_type}");
                let content = if is_text {
                    offered.text.as_bytes()
                } else {
                    IGNORE_CONTENT
                };
                // The reader may have given up, which is its own business.
                if File::from(fd).write_all(content).is_ok() && is_text {
                    offered.times_read.fetch_add(1, Ordering::Relaxed);
                }
            }
            ext_data_control_source_v1::Event::Cancelled => {
                offered.was_replaced.store(true, Ordering::Relaxed);
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtDataControlDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtDataControlDeviceV1,
        event: ext_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let unused = match event {
            ext_data_control_device_v1::Event::Selection { id } => {
                std::mem::replace(&mut state.current, id)
            }
            ext_data_control_device_v1::Event::PrimarySelection { id } => id,
            _ => None,
        };
        if let Some(offer) = unused {
            offer.destroy();
        }
    }

    event_created_child!(State, ExtDataControlDeviceV1, [
        ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, ()),
    ]);
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ignore ExtDataControlOfferV1);
delegate_noop!(State: ExtDataControlManagerV1);
delegate_noop!(State: OrgKdeKwinFakeInput);
