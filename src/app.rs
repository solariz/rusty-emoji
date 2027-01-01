//! Passes events from the window to the picker, and its answers back to the window.

use std::cell::RefCell;
use std::fmt::Display;
use std::ops::Range;
use std::path::PathBuf;

use crate::data;
use crate::ffi::{self, View};
use crate::insert::{self, Clipboard, Shortcut};
use crate::kde::{self, Look};
use crate::log::{Step, log, warning};
use crate::picker::{Button, Focus, Group, Key, Modifiers, OptionRow, Picker, Position, Reaction};
use crate::state::{FontFolders, Store};
use crate::text::Texts;
use crate::tiles::Tiles;

struct App {
    picker: Picker,
    store: Store,
    tiles: Tiles,
    /// `0xRRGGBB`
    kde_accent: u32,
    /// Exists after the first copy.
    clipboard: Option<Clipboard>,
    font_folders: FontFolders,
    first_frame_done: bool,
}

thread_local! {
    /// Only the main thread has one. Never call the window from inside [`with`], because it may
    /// answer with another event.
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<T: Default>(action: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|app| app.as_mut().map(action).unwrap_or_default())
}

/// Our folders, as far as there is a place for them.
pub struct Folders {
    pub home: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub state: Option<PathBuf>,
    pub cache: Option<PathBuf>,
}

/// Returns where the window should open, and where the interface font is.
pub fn start(folders: Folders, look: &Look) -> (Option<Position>, String) {
    let font_folders = FontFolders::new(folders.cache.as_deref(), &look.font);
    let known_folders = font_folders.load();
    let tiles = Tiles::new(folders.cache, folders.home, data::LIST_HASH);
    let (store, stored) = Store::load(folders.config, folders.state);
    log!(
        "recently used: {}, favourites: {}",
        stored.recents.len(),
        stored.favourites.len()
    );
    let position = stored.settings.position.clone();
    let picker = Picker::new(
        stored.settings,
        data::load(),
        stored.recents,
        stored.favourites,
    );
    APP.set(Some(App {
        picker,
        store,
        tiles,
        kde_accent: look.accent,
        clipboard: None,
        font_folders,
        first_frame_done: false,
    }));
    (position, known_folders)
}

/// The picked emojis and the keys that insert them.
#[derive(Default)]
pub struct Outcome {
    pub text: String,
    pub shortcut: Shortcut,
}

/// Saves the recents and ends all background work.
pub fn finish() -> Outcome {
    let (outcome, clipboard) = with(|app| {
        app.tiles.stop();
        let text = app.picker.finish();
        app.save();
        let shortcut = app.picker.settings().shortcut;
        (Outcome { text, shortcut }, app.clipboard.take())
    });
    if let Some(clipboard) = clipboard {
        clipboard.finish();
    }
    outcome
}

impl App {
    /// Returns whether it worked.
    fn copy(&mut self) -> bool {
        let Some(text) = self.picker.copied() else {
            return false;
        };
        // The connection may be gone, then a new one helps.
        let is_copied = self
            .clipboard
            .as_mut()
            .is_some_and(|clipboard| clipboard.copy(text).is_ok());
        if is_copied {
            return true;
        }
        let clipboard =
            Clipboard::new().and_then(|mut clipboard| clipboard.copy(text).map(|()| clipboard));
        self.clipboard = match clipboard {
            Ok(clipboard) => Some(clipboard),
            Err(error) => {
                eprintln!("rusty-emoji: cannot copy: {error}");
                self.picker.copy_failed();
                None
            }
        };
        self.clipboard.is_some()
    }

    /// Gets what the picker needs after a change of its settings.
    fn supply(&mut self) {
        if self.picker.needs_kaomoji() {
            self.picker.set_kaomoji(self.store.load_kaomoji());
        }
    }

    fn save(&mut self) {
        let changes = self.picker.take_changes();
        // A full or read-only disk must not stop anyone from picking an emoji.
        if changes.config {
            let (settings, favourites) = (self.picker.settings(), self.picker.favourites());
            if let Err(error) = self.store.save_config(settings, favourites) {
                warning!("cannot save the settings: {error}");
            }
        }
        if changes.recents
            && let Err(error) = self.store.save_recents(self.picker.recents())
        {
            warning!("cannot save the recently used emojis: {error}");
        }
    }
}

/// The place for work that the first frame does not need.
pub fn after_first_frame() {
    log!("the first frame is on its way to the screen");
    let font_missing = with(|app| {
        app.first_frame_done = true;
        app.tiles.complete_file(ffi::wake);
        app.tiles.is_font_missing()
    });
    // Only the paint has shown that it is missing, and now there is something to say about it.
    if font_missing {
        warning!("the font Noto Color Emoji was not found");
        ffi::refresh();
    }
}

/// Only now, because KWin's answer can take 10 ms, and nothing else happens in the meantime.
pub fn on_ready() {
    let allowed = insert::is_allowed();
    match &allowed {
        Ok(true) => log!("KWin allows us to insert"),
        Ok(false) => {
            // No library or tool is missing, so say what KWin is waiting for.
            let program = std::env::current_exe().unwrap_or_else(|_| "<full path>".into());
            warning!(
                "KWin does not allow us to insert, so emojis are only copied. It needs an installed \
                 .desktop file with the lines \"Exec={}\" and \
                 \"X-KDE-Wayland-Interfaces=org_kde_kwin_fake_input\". Install the package, or run \
                 install.sh from the archive, or tools/install-local.sh from the source code",
                program.display()
            );
        }
        Err(error) => warning!("neither inserting nor copying will work: {error}"),
    }
    let allowed = allowed.unwrap_or(false);
    with(|app| app.picker.set_insert_allowed(allowed));
    if !allowed {
        ffi::refresh();
    }
}

/// Where the interface font is. The next start then needs to look nowhere else.
pub fn on_font_folders(folders: &str) {
    with(|app| {
        if let Err(error) = app.font_folders.save(folders) {
            warning!("cannot save where the font is: {error}");
        }
    });
}

/// Runs on the main thread after a worker thread called [`ffi::wake`].
pub fn on_wake() {
    with(|app| app.tiles.file_completed());
}

/// The window has opened at this place, or the user has moved it there.
pub fn on_placed(place: Position, by_user: bool) {
    log!("window at {}, {} on {}", place.x, place.y, place.screen);
    with(|app| {
        app.picker.placed(place, by_user);
        app.save();
    });
}

pub fn on_focus_lost() {
    log!("lost the focus");
    ffi::close();
}

/// Returns whether the key was used.
pub fn on_key(key: Key, modifiers: Modifiers, focus: Focus) -> bool {
    react(&format_args!("key {key:?}"), |picker| {
        picker.key(key, modifiers, focus)
    })
}

pub fn on_shift_released() {
    react(&"Shift released", |picker| picker.shift_released());
}

pub fn on_click(group: Group, index: usize, button: Button, shift: bool) {
    react(&format_args!("click on {group:?} {index}"), |picker| {
        picker.click(group, index, button, shift)
    });
}

pub fn on_option(index: usize, step: i32) {
    react(&format_args!("setting {index}"), |picker| {
        picker.change_option(index, step)
    });
}

pub fn on_search(query: &str, typed: bool) {
    react(
        &format_args!("search for {} characters", query.chars().count()),
        |picker| {
            if typed {
                picker.search(query)
            } else {
                picker.set_query(query)
            }
        },
    );
}

pub fn on_message_seen() {
    react(&"message seen", Picker::message_seen);
}

fn react(what: &dyn Display, event: impl FnOnce(&mut Picker) -> Reaction) -> bool {
    let step = Step::start();
    let reaction = with(|app| {
        let mut reaction = event(&mut app.picker);
        if matches!(reaction, Reaction::Copy | Reaction::CopyAndClose) && !app.copy() {
            // Stay open to say so.
            reaction = Reaction::Copy;
        }
        app.supply();
        app.save();
        reaction
    });
    if reaction != Reaction::Ignored {
        step.done(8, format_args!("{what}: {reaction:?}"));
    }
    match reaction {
        Reaction::Ignored => return false,
        Reaction::Nothing => {}
        Reaction::Refresh | Reaction::Copy => ffi::refresh(),
        Reaction::NewCells => ffi::show_cells(),
        Reaction::FocusCell(cell) => ffi::focus_cell(cell),
        Reaction::FocusSearch => ffi::focus_search(),
        Reaction::ClearSearch => ffi::clear_search(),
        Reaction::Close | Reaction::CopyAndClose => ffi::close(),
    }
    true
}

pub fn view() -> View {
    with(|app| View {
        active_tab: app.picker.active_tab(),
        enter_target: app.picker.has_enter_target(),
        tone: app.picker.settings().tone as u32,
        gender: app.picker.settings().gender as u32,
        more_collected: app.picker.has_more_collected(),
        settings_open: app.picker.is_settings_open(),
        accent: if app.picker.settings().kde_accent {
            app.kde_accent
        } else {
            kde::DEFAULT_ACCENT
        },
        wide_rows: app.picker.has_wide_rows(),
        recent_cells: app.picker.recent_cells(),
        status_brief: app.picker.is_status_brief(),
    })
}

pub fn status() -> Option<&'static str> {
    with(|app| {
        let missing = app.tiles.is_font_missing();
        let missing = missing.then_some(app.picker.texts().no_font);
        app.picker.status().or(missing)
    })
}

pub fn empty_text() -> &'static str {
    with(|app| app.picker.empty_text())
}

pub fn text(choose: impl FnOnce(&'static Texts) -> &'static str) -> &'static str {
    with(|app| choose(app.picker.texts()))
}

pub fn help_step(index: usize) -> &'static str {
    with(|app| {
        let inserts = app.picker.settings().insert_directly;
        let step = app.picker.texts().help_step(index, inserts);
        step.unwrap_or_default()
    })
}

/// Passes a row of the settings panel to `read`.
pub fn read_option<T: Default>(index: usize, read: impl FnOnce(&OptionRow) -> T) -> T {
    with(|app| {
        app.picker
            .option(index)
            .as_ref()
            .map(read)
            .unwrap_or_default()
    })
}

/// Passes the name of this place to `read`.
pub fn read_tooltip<T: Default>(group: Group, index: usize, read: impl FnOnce(&str) -> T) -> T {
    with(|app| {
        let tooltip = app.picker.tooltip(group, index);
        tooltip.map(read).unwrap_or_default()
    })
}

pub fn is_kaomoji(group: Group, index: usize) -> bool {
    with(|app| app.picker.is_kaomoji(group, index))
}

pub fn count(group: Group) -> usize {
    with(|app| app.picker.count(group))
}

/// Returns the size of the images in pixels.
pub fn prepare_images(group: Group, range: Range<usize>, scale: f64) -> u32 {
    with(|app| {
        let texts = range.map_while(|i| app.picker.text(group, i));
        let px = app.tiles.prepare(scale, texts);
        // The window may have moved to a screen with another scale.
        if app.first_frame_done {
            app.tiles.complete_file(ffi::wake);
        }
        px
    })
}

pub fn image(group: Group, index: usize) -> Option<*const u8> {
    with(|app| {
        let text = app.picker.text(group, index)?;
        app.tiles.get(text).map(<[u8]>::as_ptr)
    })
}

/// Passes the emoji at this place to `read`.
pub fn read_text<T: Default>(group: Group, index: usize, read: impl FnOnce(&str) -> T) -> T {
    with(|app| app.picker.text(group, index).map(read).unwrap_or_default())
}

/// Passes one of the kaomoji to `read`, if they are turned on.
pub fn read_kaomoji<T: Default>(index: usize, read: impl FnOnce(&str) -> T) -> T {
    with(|app| {
        app.supply();
        let kaomoji = app.picker.kaomoji().get(index);
        kaomoji
            .map(|kaomoji| read(&kaomoji.text))
            .unwrap_or_default()
    })
}
