# rusty-emoji

A fast emoji picker for KDE Plasma 6 on Wayland, written in Rust and Qt 6.

![The picker with its favourites, and its help page](docs/screenshot.png)

- **Fast:** the window is there in about 20 ms, and typing, scrolling and switching take about 1 ms.
- **Small:** 16 MB of memory while it is open, 21 MB with kaomoji. Once the emoji is inserted, nothing keeps running.
- **Direct:** inserts the emoji into the window you came from, and gives you your old clipboard content back.

Measured on a Ryzen 7 9800X3D with Plasma 6.7, process start to first frame, median of 20 starts. The very first start also
makes the emoji images and takes 21 ms.

## Features

- Search in English and German
- Last used emojis and favourites together in the first tab
- Skin tone and gender
- `Shift`+click several emojis to insert them together
- Full keyboard control, and names are announced to screen readers
- Optional tab with kaomoji, faces made of text
- Dark look with your KDE accent colour, in English or German
- Can be moved, and remembers its position if you want

## Requirements

- KDE Plasma 6.6 or newer on Wayland
- Qt 6.8 or newer
- Noto Color Emoji font

To get the old clipboard content back, Plasma's clipboard must be running with its default settings. If inserting is not
possible, the emoji stays on the clipboard and you paste it yourself.

## Building

You need Rust 1.101 or newer. If your distribution's packages are older, use [rustup](https://rustup.rs). On Ubuntu 26.04 and
later and on Debian 14, install the other packages with:

```sh
sudo apt install git g++ pkgconf qt6-base-dev liblayershellqtinterface-dev fonts-noto-color-emoji
git clone https://github.com/solariz/rusty-emoji.git
cd rusty-emoji
cargo build --release
```

The first build downloads the Rust libraries, so it needs a network connection.

## Installing

Each [release](https://github.com/solariz/rusty-emoji/releases) has one package for Ubuntu 26.04 and later and for
Debian 14 (Forky), and an archive for other systems, both for x86-64. KDE's window manager lets a program insert text
only if it is registered, which both do.

**As a package**, for all users:

```sh
sudo apt install ./rusty-emoji_*_amd64.deb
```

**From the archive**, only for you and without root. It needs Qt 6.10, LayerShellQt and the emoji font from your
distribution. The program stays in the unpacked folder, so run this again if you move it:

```sh
./install.sh                      # --remove undoes it
```

**From the source code**, after building it, either way works too. The package needs `dpkg-dev` and `python3`:

```sh
packaging/build-deb.sh            # writes it to dist/
tools/install-local.sh            # only for you
```

Then give it a shortcut in the system settings: Keyboard → Shortcuts → Add New → Application → rusty-emoji.

## Using it

| Input | Action |
|---|---|
| Typing, then `Enter` | Insert the first result |
| Arrow keys | Go to the emojis and move there. Typing takes you back to the search |
| Click, or `Space` or `Enter` in the grid | Insert the emoji |
| `Page Up`/`Down`, `Home`, `End` in the grid | Move faster |
| `Shift`+click | Always insert, as soon as you release `Shift`. Works with several |
| Right-click, or `Ctrl`+`D` in the grid | Add or remove a favourite |
| `Del` | Remove it from the favourites or the last used |
| `Alt`+`←` `→` | Move a favourite |
| `Tab` | Between search and emojis |
| `Ctrl`+`←` `→` | Previous or next category |
| `Ctrl`+`,` | Settings |
| Drag an empty place | Move the window |
| `Esc`, or a click outside | Close |

Everything can be set behind the gear, where you also find a help page with the most important keys. With "Insert directly" off, a click only copies the emoji. With "Keep open after
selecting", you can pick one after the other: they are inserted together when you close the picker, or copied one by one.
Terminals usually paste with `Ctrl+Shift+V`, which you can choose under "Insert with".

For your own kaomoji, create `~/.config/rusty-emoji/kaomoji.json`:

```json
[{"text": "(^_^)", "name": "happy"}]
```

## When something is wrong

```sh
rusty-emoji --verbose
```

This prints each step with its time, and warnings for everything that is missing, fails or takes too long. It does not print
what you search for. After `+++ App ready to use +++`, everything else happens in the background.

| Folder | Content |
|---|---|
| `~/.config/rusty-emoji` | Settings and favourites |
| `~/.local/state/rusty-emoji` | Last used emojis |
| `~/.cache/rusty-emoji` | Emoji images, 8 to 21 MB for each screen scale. Can be deleted at any time |

## Developing

[SPEC.md](SPEC.md) describes what the program does, [AGENTS.md](AGENTS.md) how we work.

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
tests/session.py                                 # uses the installed program in a hidden KWin
tools/launch.py 20 target/release/rusty-emoji    # launch time and memory
```

## Licence

[MIT](LICENSE).

The emoji list, English names and search terms come from [emoji-picker](https://github.com/jockel09/emoji-picker),
Copyright (c) 2026 Kevin Fischer, and stay under its MIT licence. They are all in one file,
[data/emoji.tsv](data/emoji.tsv), together with the full licence text. The expected test results in `tests/fixtures/` were
made with emoji-picker too. The program code is written anew.

The libraries are named on the about page in the settings. Their full licence texts, and the one of the emoji list, are in
`THIRD-PARTY-LICENCES.txt` in the archive, and in `/usr/share/doc/rusty-emoji/copyright` with the package.

## Credits

Based on the idea of [emoji-picker](https://github.com/jockel09/emoji-picker) by
[Kevin Fischer](https://github.com/jockel09).
