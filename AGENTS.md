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
| `cpp/grid.cpp`, `cpp/settings.cpp`, `cpp/widgets.cpp`, `cpp/paint.cpp` | Grid, settings panel, smaller parts, shared painting |

## Startup rules

- Before the first frame, do only what that frame needs. No blocking D-Bus call of our own.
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

Window, focus, dragging and inserting need a real Plasma session, or a separate `kwin_wayland --virtual`.

GitHub runs them for every push, on all Ubuntu releases that get a package: [.github/workflows/build.yml](.github/workflows/build.yml).

## Releases

1. Set the version in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and commit both.
2. Push a tag with the same version, for example `v0.2.0`. With a hyphen, such as `v0.2.0-rc.1`, it is a pre-release.

If all checks pass, GitHub publishes the packages, the archive and their checksums. For a new Ubuntu release, add its
container to both lists in the workflow. The archive comes from the oldest one, because newer systems can run it too.

## Traps

- **Fonts are slow.** A character that the interface font does not have can cost 15 to 30 ms at its first use, because Qt
  searches all fonts. So we draw arrows and icons ourselves, and load the fonts for kaomoji once the window has the focus.
  Qt reads the list of all fonts before the first frame, which we cannot avoid. A thread starts that while Qt starts.
- **Plasma's clipboard asks several times.** If we exit after its first read, it keeps nothing. Hence the wait for 50 ms of
  silence.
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
