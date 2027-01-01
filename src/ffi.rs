//! The only boundary to C++. Must match `cpp/ffi.h`.

use std::borrow::Cow;
use std::ffi::c_void;

use crate::app;
use crate::log::{log, warning};
use crate::picker::{Button, Focus, Group, Key, Modifiers, OptionKind, Position};
use crate::text;

#[repr(C)]
struct Utf8 {
    ptr: *const u8,
    len: u32,
}

impl Utf8 {
    fn new(text: &str) -> Self {
        Self {
            ptr: text.as_ptr(),
            len: u32::try_from(text.len()).unwrap_or(0),
        }
    }

    /// # Safety
    ///
    /// `ptr` is null or points to `len` bytes, which stay valid as long as the result is used.
    unsafe fn read<'a>(&self) -> Cow<'a, str> {
        if self.ptr.is_null() {
            return Cow::Borrowed("");
        }
        // SAFETY: the caller guarantees it.
        let bytes = unsafe { std::slice::from_raw_parts(self.ptr, self.len as usize) };
        String::from_utf8_lossy(bytes)
    }
}

impl Default for Utf8 {
    fn default() -> Self {
        Self {
            ptr: std::ptr::null(),
            len: 0,
        }
    }
}

#[repr(C)]
struct UiView {
    active_tab: i32,
    enter_target: i32,
    tone: u32,
    gender: u32,
    more_collected: i32,
    settings_open: i32,
    accent: u32,
    wide_rows: i32,
    recent_cells: i32,
    status_brief: i32,
}

#[repr(C)]
#[derive(Default)]
struct UiOption {
    kind: i32,
    checked: i32,
}

#[repr(C)]
struct UiInit {
    font: Utf8,
    font_folders: Utf8,
    font_settings: Utf8,
    screen: Utf8,
    x: i32,
    y: i32,
    verbose: i32,
}

unsafe extern "C" {
    fn ui_run(init: *const UiInit) -> i32;
    fn ui_exit(code: i32) -> !;
    fn ui_close();
    fn ui_refresh();
    fn ui_show_cells();
    fn ui_focus_cell(cell: u32);
    fn ui_focus_search();
    fn ui_clear_search();
    fn ui_wake();
}

/// What the window needs to know before its first frame.
pub struct Init<'a> {
    pub font: &'a str,
    /// From [`app::on_font_folders`] of an earlier start, or empty.
    pub font_folders: &'a str,
    /// From [`crate::state::font_settings`]
    pub font_settings: &'a str,
    /// Otherwise it opens in the middle of the active screen.
    pub position: Option<&'a Position>,
    /// Report more with `rs_log`.
    pub verbose: bool,
}

/// What the window paints, apart from the emojis.
#[derive(Default)]
pub struct View {
    pub active_tab: Option<usize>,
    /// The first cell is marked, because `Enter` picks it.
    pub enter_target: bool,
    pub tone: u32,
    pub gender: u32,
    pub more_collected: bool,
    pub settings_open: bool,
    /// `0xRRGGBB`
    pub accent: u32,
    /// One kaomoji per row
    pub wide_rows: bool,
    /// Only if the grid shows recents and favourites
    pub recent_cells: Option<usize>,
    /// The status disappears by itself.
    pub status_brief: bool,
}

/// Shows the window and returns when it is closed.
pub fn run(init: &Init) -> i32 {
    let init = UiInit {
        font: Utf8::new(init.font),
        font_folders: Utf8::new(init.font_folders),
        font_settings: Utf8::new(init.font_settings),
        screen: init
            .position
            .map_or_else(Utf8::default, |position| Utf8::new(&position.screen)),
        x: init.position.map_or(0, |position| position.x),
        y: init.position.map_or(0, |position| position.y),
        verbose: i32::from(init.verbose),
    };
    // SAFETY: `init` and the texts it points to outlive the call, and we are on the main thread.
    unsafe { ui_run(&init) }
}

/// Ends the program after [`run`]. A normal exit would clean up Qt while its threads are still running.
pub fn exit(code: i32) -> ! {
    // SAFETY: takes no data and runs no code of ours.
    unsafe { ui_exit(code) }
}

/// Closes the window, which ends [`run`]. Main thread only.
pub fn close() {
    // SAFETY: takes no data. Only called from `rs_*` functions, so on the main thread.
    unsafe { ui_close() }
}

/// Paints everything again. Main thread only, like all functions here except [`wake`].
pub fn refresh() {
    // SAFETY: takes no data, and we are on the main thread.
    unsafe { ui_refresh() }
}

/// Shows new content in the grid from its top.
pub fn show_cells() {
    // SAFETY: as in `refresh`.
    unsafe { ui_show_cells() }
}

/// Paints everything again and moves the focus inside the grid.
pub fn focus_cell(cell: usize) {
    // SAFETY: as in `refresh`. The window checks the number.
    unsafe { ui_focus_cell(u32::try_from(cell).unwrap_or(0)) }
}

/// Paints everything again and moves the focus to the search field.
pub fn focus_search() {
    // SAFETY: as in `refresh`.
    unsafe { ui_focus_search() }
}

/// Empties the search field, which answers with [`app::on_search`].
pub fn clear_search() {
    // SAFETY: as in `refresh`.
    unsafe { ui_clear_search() }
}

/// Runs [`app::on_wake`] on the main thread. May be called from any thread.
pub fn wake() {
    // SAFETY: takes no data and only queues an event, which Qt allows from every thread.
    unsafe { ui_wake() }
}

// SAFETY, for all `no_mangle` below: the names are prefixed and appear only once in the program.

#[unsafe(no_mangle)]
extern "C" fn rs_after_first_frame() {
    app::after_first_frame();
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_ready() {
    app::on_ready();
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_font_folders(folders: Utf8) {
    // SAFETY: as in `rs_on_search`.
    app::on_font_folders(&unsafe { folders.read() });
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_wake() {
    app::on_wake();
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_focus_lost() {
    app::on_focus_lost();
}

/// `cell` is the focused cell, or negative if the search field has the focus.
#[unsafe(no_mangle)]
extern "C" fn rs_on_key(key: u32, modifiers: u32, cell: i32) -> i32 {
    // Qt::Key
    let key = match key {
        0x20 => Key::Space,
        0x44 => Key::D,
        0x0100_0000 => Key::Escape,
        0x0100_0003 => Key::Backspace,
        0x0100_0004 | 0x0100_0005 => Key::Enter,
        0x0100_0007 => Key::Delete,
        0x0100_0012 => Key::Left,
        0x0100_0014 => Key::Right,
        _ => return 0,
    };
    // Qt::KeyboardModifier
    let modifiers = Modifiers {
        shift: modifiers & 0x0200_0000 != 0,
        ctrl: modifiers & 0x0400_0000 != 0,
        alt: modifiers & 0x0800_0000 != 0,
    };
    let focus = usize::try_from(cell).map_or(Focus::Search, Focus::Grid);
    i32::from(app::on_key(key, modifiers, focus))
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_shift_released() {
    app::on_shift_released();
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_click(group: u32, index: u32, right_button: i32, shift: i32) {
    let button = if right_button == 0 {
        Button::Left
    } else {
        Button::Right
    };
    if let Some(group) = group_from(group) {
        app::on_click(group, index as usize, button, shift != 0);
    }
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_option(index: u32, step: i32) {
    app::on_option(index as usize, step);
}

#[unsafe(no_mangle)]
extern "C" fn rs_option(index: u32) -> UiOption {
    app::read_option(index as usize, |row| {
        let (kind, checked) = match row.kind {
            OptionKind::Tones => (0, false),
            OptionKind::Genders => (1, false),
            OptionKind::Checkbox(checked) => (2, checked),
            OptionKind::Choice => (3, false),
        };
        UiOption {
            kind,
            checked: i32::from(checked),
        }
    })
}

/// Passes the label, the hint and the value of a row to `read`, where they are valid only during the
/// call.
#[unsafe(no_mangle)]
extern "C" fn rs_option_texts(
    index: u32,
    target: *mut c_void,
    read: extern "C" fn(*mut c_void, Utf8, Utf8, Utf8),
) {
    app::read_option(index as usize, |row| {
        let [label, hint, value] = [row.label, row.hint, row.value].map(Utf8::new);
        read(target, label, hint, value);
    });
}

/// `typed` is 0 if it was not the user who typed.
#[unsafe(no_mangle)]
extern "C" fn rs_on_search(query: Utf8, typed: i32) {
    // SAFETY: the window passes a valid text, and we use it only during this call.
    app::on_search(&unsafe { query.read() }, typed != 0);
}

/// Where the window is, in logical pixels from the corner of this screen.
#[unsafe(no_mangle)]
extern "C" fn rs_on_placed(screen: Utf8, x: i32, y: i32, by_user: i32) {
    // SAFETY: as in `rs_on_search`.
    let screen = unsafe { screen.read() }.into_owned();
    app::on_placed(Position { screen, x, y }, by_user != 0);
}

/// Something for `--verbose`.
#[unsafe(no_mangle)]
extern "C" fn rs_log(text: Utf8, is_warning: i32) {
    // SAFETY: as in `rs_on_search`.
    let text = unsafe { text.read() };
    if is_warning == 0 {
        log!("{text}");
    } else {
        warning!("{text}");
    }
}

#[unsafe(no_mangle)]
extern "C" fn rs_on_message_seen() {
    app::on_message_seen();
}

#[unsafe(no_mangle)]
extern "C" fn rs_view() -> UiView {
    let view = app::view();
    UiView {
        active_tab: view
            .active_tab
            .and_then(|tab| i32::try_from(tab).ok())
            .unwrap_or(-1),
        enter_target: i32::from(view.enter_target),
        tone: view.tone,
        gender: view.gender,
        more_collected: i32::from(view.more_collected),
        settings_open: i32::from(view.settings_open),
        accent: view.accent,
        wide_rows: i32::from(view.wide_rows),
        recent_cells: view
            .recent_cells
            .and_then(|count| i32::try_from(count).ok())
            .unwrap_or(-1),
        status_brief: i32::from(view.status_brief),
    }
}

#[unsafe(no_mangle)]
extern "C" fn rs_status() -> Utf8 {
    app::status().map_or_else(Utf8::default, Utf8::new)
}

#[unsafe(no_mangle)]
extern "C" fn rs_text(id: u32) -> Utf8 {
    Utf8::new(match id {
        0 => app::empty_text(),
        1 => app::text(|texts| texts.settings),
        2 => app::text(|texts| texts.page_about),
        3 => text::ABOUT_TITLE,
        4 => text::REPOSITORY,
        5 => app::text(|texts| texts.search),
        6 => app::text(|texts| texts.header_recent),
        7 => app::text(|texts| texts.header_favourites),
        8 => app::text(|texts| texts.no_recents),
        9 => app::text(|texts| texts.no_favourites),
        10 => app::text(|texts| texts.page_help),
        11 => app::text(|texts| texts.help_steps_title),
        12 => app::text(|texts| texts.help_keys_title),
        _ => "",
    })
}

/// Empty after the last one.
#[unsafe(no_mangle)]
extern "C" fn rs_list(list: u32, index: u32) -> Utf8 {
    let index = index as usize;
    Utf8::new(match list {
        0 => app::help_step(index),
        1 => app::text(|texts| texts.help_keys.get(index).map_or("", |row| row[0])),
        2 => app::text(|texts| texts.help_keys.get(index).map_or("", |row| row[1])),
        3 => app::text(|texts| texts.about_section(index).map_or("", |section| section[0])),
        4 => app::text(|texts| texts.about_section(index).map_or("", |section| section[1])),
        _ => "",
    })
}

#[unsafe(no_mangle)]
extern "C" fn rs_tooltip(group: u32, index: u32) -> Utf8 {
    group_from(group).map_or_else(Utf8::default, |group| {
        app::read_tooltip(group, index as usize, Utf8::new)
    })
}

#[unsafe(no_mangle)]
extern "C" fn rs_is_kaomoji(group: u32, index: u32) -> i32 {
    let is_kaomoji = group_from(group).is_some_and(|group| app::is_kaomoji(group, index as usize));
    i32::from(is_kaomoji)
}

fn group_from(value: u32) -> Option<Group> {
    Some(match value {
        0 => Group::Tabs,
        1 => Group::Grid,
        2 => Group::Collected,
        3 => Group::Tones,
        4 => Group::Genders,
        5 => Group::Options,
        6 => Group::Gear,
        _ => return None,
    })
}

#[unsafe(no_mangle)]
extern "C" fn rs_count(group: u32) -> u32 {
    let count = group_from(group).map_or(0, app::count);
    u32::try_from(count).unwrap_or(0)
}

#[unsafe(no_mangle)]
extern "C" fn rs_prepare_images(group: u32, first: u32, count: u32, scale: f64) -> u32 {
    let first = first as usize;
    let range = first..first.saturating_add(count as usize);
    group_from(group).map_or(0, |group| app::prepare_images(group, range, scale))
}

/// The image stays valid until the next call of `rs_prepare_images`.
#[unsafe(no_mangle)]
extern "C" fn rs_image(group: u32, index: u32) -> *const u8 {
    group_from(group)
        .and_then(|group| app::image(group, index as usize))
        .unwrap_or(std::ptr::null())
}

/// Valid until the next event.
#[unsafe(no_mangle)]
extern "C" fn rs_image_text(group: u32, index: u32) -> Utf8 {
    group_from(group).map_or_else(Utf8::default, |group| {
        app::read_text(group, index as usize, Utf8::new)
    })
}

/// Valid until the next event. Empty after the last one.
#[unsafe(no_mangle)]
extern "C" fn rs_kaomoji(index: u32) -> Utf8 {
    app::read_kaomoji(index as usize, Utf8::new)
}
