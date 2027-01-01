# AGENTS.md

Rules for anyone, human or AI, working on this project. [SPEC.md](SPEC.md) describes what the program does.

## Goals, in this order

1. The window appears within milliseconds.
2. Typing, switching categories and scrolling never stall.
3. Small footprint: few dependencies, little memory. **No background process at any price:** once the emoji is inserted,
   nothing of ours is running. No daemon, no helper, no service.

Not goals: other desktops, X11, Windows, macOS, QML or Kirigami, themes beyond dark with KDE's accent colour.

## Ground rules

- Ask when unsure. Do not guess at requirements.
- Commit and push only when the owner asks.
- Keep `SPEC.md` and `README.md` up to date when behaviour changes.
- Say plainly what you could not test.
- Ask before `sudo`, changing system or KDE settings, or deleting the program's folders in `~/.config`, `~/.local/state`
  and `~/.cache`.

## Performance budget

A change that breaks a limit is not finished. Measure release builds only, and report before and after, with the machine
and the number of runs.

| What | Limit |
|---|---|
| Process start to first frame, warm | 50 ms |
| Process start to first frame, cold page cache | 150 ms |
| Keystroke to updated results | 8 ms |
| Category switch | 8 ms |
| One scroll step | 4 ms |
| Memory (PSS) with the window open | 40 MB |

- Launch time and memory: `tools/launch.py 20 target/release/rusty-emoji`, and once more with `--first-start`. The window
  flashes up once per run. Do not click anything meanwhile.
- Times inside the program: `cargo build --release --features bench` prints them for each key, click and scroll step.

## Architecture

- **Rust owns everything except widgets:** data, search, settings, lists, emoji images, clipboard, inserting.
- **C++ is a thin layer** in `cpp/`: event loop, window, painting, moving the focus. It decides nothing else, and has no
  settings and no file access of its own.
- **One boundary:** `cpp/ffi.h` and `src/ffi.rs`. `rs_*` is Rust called by C++, `ui_*` is C++ called by Rust. Pass plain
  integers, pointers and lengths. All calls run on the main thread, except `ui_wake()`. No panic or exception may cross.
- **The grid is one widget** that paints only the visible cells. Never create a widget per emoji.
- **Emojis are pre-rendered images.** No text shaping or PNG decoding while painting or scrolling.

| File | Content |
|---|---|
| `src/main.rs` | Command line, startup order |
| `src/app.rs` | Connects the window with everything else |
| `src/picker.rs` | What the window shows, and what keys and clicks do. Knows neither Qt nor files |
| `src/search.rs`, `src/data/` | Ranking, emoji list, skin tone and gender, kaomoji |
| `src/tiles/` | Emoji images: making, storing, loading |
| `src/state.rs`, `src/kde.rs` | Our files, KDE's accent colour and font |
| `src/insert.rs` | Clipboard and inserting |
| `src/text.rs` | All texts, English and German |
| `cpp/ui.cpp`, `cpp/mover.cpp` | Window and keys, placing and dragging |
| `cpp/fonts.cpp` | Which fonts Qt knows |
| `cpp/grid.cpp`, `cpp/settings.cpp`, `cpp/widgets.cpp`, `cpp/paint.cpp` | Grid, settings panel, smaller parts, shared painting |

## Startup rules

- Before the first frame, do only what that frame needs. No blocking D-Bus call of our own.
- Keep `hideDBus()`. Qt would wait for several answers from D-Bus, most of them for screen readers. Starting fast is more
  important for now.
- Keep `QApplication::setDesktopSettingsAware(false)`. Without it Qt loads KDE's theme plugin, which nearly triples the
  launch time.
- No stylesheets, no `QGraphicsEffect`, no QtSvg, no QtQuick.
- No subprocess and no network access. The only exception is the link on the about page, which opens the browser.

## Code style

- No `unwrap()` or `expect()` outside tests and build code. A broken config file must never stop the picker from opening.
- Every `unsafe` block gets a `// SAFETY:` comment.
- Comments explain why, not what. Code, comments and docs are in English.
- Texts the user can see go into `src/text.rs`, English and German together.
- Write files atomically: temporary file, then rename.
- Prefer the standard library. Justify every new crate, and add it to the list in `src/text.rs`. A test checks that.

## Checks

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --check
```

Window, focus and inserting are tested in a KWin of its own, without showing a window. Install the program first, and see
the top of the file for what it needs. Dragging and Plasma's clipboard still need a real Plasma session.

```sh
tests/session.py
```

GitHub runs all of them for every push and once a week, on every system that gets the package, and looks for known
security holes in our crates: [.github/workflows/build.yml](.github/workflows/build.yml).

## Releases

Set the version in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and bring both to `main`. That is all: a version
that has no tag yet is a release. With a hyphen, such as `0.2.0-rc.1`, it is a pre-release. Never create the tag by hand,
or GitHub takes the version as published.

If all checks pass, GitHub creates the tag and publishes the package, the archive and their checksums. They are built on
the oldest Ubuntu we support, because newer systems can run them too. For a new Debian or Ubuntu release, add it to the
`install` job in the workflow, which tests them there.

## Traps

- **Fonts are slow.** A character that the interface font does not have can cost 15 to 30 ms at its first use, because Qt
  searches all fonts. So we draw arrows and icons ourselves, and load the fonts for kaomoji once the window has the focus.
  Qt registers every font it knows before the first frame, which took 30 ms with 3600 fonts. So `cpp/fonts.cpp` tells it
  only about those we need, while Qt starts. Call `needFonts()` for every text that the user can bring in.
  Reading all of fontconfig's settings takes 9 ms and sometimes 20, which held up Qt. So we read only some of them.
- **Laptops are slow after a pause.** The processor needs a moment to wake up, and everything takes 2 to 4 times as long.
  Measure with a pause of 3 seconds before each start too.
- **Plasma's clipboard asks several times.** If we exit after its first read, it keeps nothing. Hence the wait for 50 ms of
  silence.
- **Qt can hang while it ends its Wayland threads**, if the compositor sends something at that moment, for example the
  release of `Enter`. So we never destroy the `QApplication`, and end the program with `ui_exit()`.
- **KWin's input interface** is private to KDE and may change. Version 5 is the highest that our crate knows, so never ask
  for more. Do not send emojis as key symbols, KWin needs them in the keyboard layout.
- **Scale:** before the first paint, Qt reports whole numbers only, for example 2 on a 150 % screen.
- **Dragging:** mouse positions count from the window, so they are wrong until the compositor has shown the last step. Qt
  also hides mouse moves that leave this position the same. So after a drag the window can be a few pixels off.
- **Sharp image filters** give black specks with pre-multiplied pixels. Limit each colour to the alpha value afterwards.
- **Never measure with an empty `XDG_CACHE_HOME`.** Qt's font cache is in there too, and the start then takes 400 ms.

## Credits

`data/emoji.tsv` and the expected results in `tests/fixtures/` come from
[emoji-picker](https://github.com/jockel09/emoji-picker) by Kevin Fischer. Keep his MIT notice in these
files. It is not in the program, so every download must have it as a file, which `packaging/licences.py` writes.
