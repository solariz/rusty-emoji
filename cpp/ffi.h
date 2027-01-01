// The boundary to Rust. Must match src/ffi.rs.
#pragma once

#include <cstdint>

extern "C" {

// UTF-8 without a terminating zero, valid only during the call, or until the next event if Rust
// returned it.
struct Utf8 {
    const char *ptr;
    uint32_t len;
};

struct UiInit {
    Utf8 font;
    Utf8 font_folders; // where it was the last time, one per line, or empty
    Utf8 font_settings; // files of fontconfig, one per line, empty: all
    Utf8 screen; // the place for the window, empty: in the middle of the active screen
    int32_t x;
    int32_t y;
    int32_t verbose; // 1: report more with rs_log()
};

// What to paint, apart from the emojis.
struct UiView {
    int32_t active_tab; // -1: none
    int32_t enter_target; // 1: mark the first cell, because Enter picks it
    uint32_t tone;
    uint32_t gender;
    int32_t more_collected; // 1: more than rs_count() says
    int32_t settings_open; // 1: show the settings instead of the grid
    uint32_t accent; // 0xRRGGBB
    int32_t wide_rows; // 1: one kaomoji per row
    int32_t recent_cells; // recents at the start of the grid, favourites follow. -1: no such parts
    int32_t status_brief; // 1: call rs_on_message_seen() after a moment
};

constexpr int32_t OptionTones = 0;
constexpr int32_t OptionGenders = 1;
constexpr int32_t OptionCheckbox = 2;
constexpr int32_t OptionChoice = 3; // a value between two arrows

// A row of the settings panel.
struct UiOption {
    int32_t kind;
    int32_t checked;
};

// C++, called by Rust. Main thread only, except ui_wake().
int32_t ui_run(const UiInit *init);
// Ends the program at once. A normal exit would clean up Qt while its threads are still running.
[[noreturn]] void ui_exit(int32_t code);
void ui_close();
void ui_wake();
void ui_refresh(); // keeps the focused cell and the scroll position
void ui_show_cells(); // new content, starts at the top
void ui_focus_cell(uint32_t cell);
void ui_focus_search();
void ui_clear_search(); // answers with rs_on_search()

// Rust, called by C++, always on the main thread.
void rs_after_first_frame();
// The window has the focus, or does not get it.
void rs_on_ready();
void rs_on_wake();
void rs_on_focus_lost();
// Qt::Key and Qt::KeyboardModifiers. `cell` is the focused cell, or -1 in the search field. Returns
// 1 if the key was used.
int32_t rs_on_key(uint32_t key, uint32_t modifiers, int32_t cell);
void rs_on_shift_released();
void rs_on_click(uint32_t group, uint32_t index, int32_t right_button, int32_t shift);
void rs_on_option(uint32_t index, int32_t step); // -1 or 1, or 0: the next one, the first after the last
void rs_on_search(Utf8 query, int32_t typed); // 0: changed by something else than typing
void rs_on_message_seen();
// The window has opened there, or the user has moved it there. Counted from the corner of the screen.
void rs_on_placed(Utf8 screen, int32_t x, int32_t y, int32_t by_user);
// To be remembered for the next start, one per line.
void rs_on_font_folders(Utf8 folders);
void rs_log(Utf8 text, int32_t is_warning);

// Places that hold several things. Only the first three have emojis.
constexpr uint32_t GroupTabs = 0;
constexpr uint32_t GroupGrid = 1;
constexpr uint32_t GroupCollected = 2;
constexpr uint32_t GroupTones = 3;
constexpr uint32_t GroupGenders = 4;
constexpr uint32_t GroupOptions = 5;
constexpr uint32_t GroupGear = 6;

// The first tab has no emoji, the window draws its icon.
constexpr uint32_t TabHome = 0;

constexpr uint32_t TextEmpty = 0; // for a grid without content
constexpr uint32_t TextPageSettings = 1;
constexpr uint32_t TextPageAbout = 2;
constexpr uint32_t TextAboutTitle = 3;
constexpr uint32_t TextRepository = 4; // a web address
constexpr uint32_t TextSearch = 5;
constexpr uint32_t TextHeaderRecent = 6;
constexpr uint32_t TextHeaderFavourites = 7;
constexpr uint32_t TextNoRecents = 8;
constexpr uint32_t TextNoFavourites = 9;
constexpr uint32_t TextPageHelp = 10;
constexpr uint32_t TextHelpSteps = 11; // headers
constexpr uint32_t TextHelpKeys = 12;

constexpr uint32_t ListSteps = 0;
constexpr uint32_t ListKeys = 1; // separated by spaces, with "+" between keys that belong together
constexpr uint32_t ListKeyNames = 2; // what they do
constexpr uint32_t ListAboutTitles = 3;
constexpr uint32_t ListAboutTexts = 4;

UiView rs_view();
Utf8 rs_status();
Utf8 rs_text(uint32_t id);
Utf8 rs_list(uint32_t list, uint32_t index); // empty after the last one
UiOption rs_option(uint32_t index);
// Calls `read` once with label, hint and value. It must copy them and not call Rust.
void rs_option_texts(uint32_t index, void *target, void (*read)(void *target, Utf8 label, Utf8 hint, Utf8 value));
Utf8 rs_tooltip(uint32_t group, uint32_t index);
uint32_t rs_count(uint32_t group);
int32_t rs_is_kaomoji(uint32_t group, uint32_t index);
// Call it before painting. Returns the width and height of the images in pixels.
uint32_t rs_prepare_images(uint32_t group, uint32_t first, uint32_t count, double scale);
// Pre-multiplied BGRA, valid until the next rs_prepare_images(). Null: paint the text instead.
const uint8_t *rs_image(uint32_t group, uint32_t index);
Utf8 rs_image_text(uint32_t group, uint32_t index);
// The kaomoji of the tab, whatever the grid shows. Loads them at the first call, if they are turned on.
// Empty after the last one.
Utf8 rs_kaomoji(uint32_t index);
}
