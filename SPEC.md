# Specification

What `rusty-emoji` does and how it behaves. [AGENTS.md](AGENTS.md) holds the working rules.

## 1. Window

- Fixed size 460×475, including an 8 px margin on each side for the shadow, which we paint ourselves.
- Dark rounded box, radius 12, background `#2b2d31`, 1 px border `#3f4147`. Inner margin 10, spacing 6.

```
┌───────────────────────────────────────────────┐
│ [ Search emoji…                       x]   ⚙  │  search, settings
│ ☆  😀  👋  🐻  🍔  ✈  ⚽  💡  🔣  🏁  (ツ)      │  tabs
│ ───────────────────────────────────────────── │
│ 😀 😃 😄 😁 😆 😅 🤣 😂 🙂                     ▐ │  9 columns, 8 rows, scrolls
│ ...                                           │
│        ( collected emojis  message )          │  floats, only when needed
└───────────────────────────────────────────────┘
```

| Element | Details |
|---|---|
| Search field | A real `QLineEdit`, so cursor, selection, compose keys and input methods work. Accent border when focused, clear button. No right-click menu, because it would take the focus |
| Settings button | A gear, accent while the settings are open |
| Tabs | 24 px icons that share the whole width: last used and favourites, smileys, people, animals, food, travel, activities, objects, symbols, flags, and kaomoji if they are on. Active: 12 % white and an accent line below. The first icon is a white star outline, so that it does not look like a group of emojis |
| Grid | 9 columns, 42 px cells, 2 px gaps, 32 px emojis. It scrolls by whole rows, so that no row is ever cut off |
| Highlight | In the accent colour. Mouse: 40 %. Keyboard: 65 % with a border. What `Enter` would pick during a search: 18 % with a border. Moving with the keyboard hides the mouse's highlight until the mouse moves |
| First tab | Last used and favourites, each below a header. Last used is one row of up to 9 that always stays visible, only the favourites scroll. Empty parts say so |
| Message | Floats over the last row: the collected emojis, or a short message that disappears after 1.5 s. A missing emoji font, or a missing permission to insert (section 7), is shown all the time. Clicks go through it. Meanwhile the grid scrolls one row further, so that nothing stays hidden |

The picker opens on the first tab, or on smileys if that one is empty. Tooltips show the emoji's English name. Screen readers
cannot read the window, see section 8.

**Colours and font:** the accent colour comes from `~/.config/kdeglobals`: `[General] AccentColor`, else `[Colors:Selection]
BackgroundNormal`, else `#5294e2`. The font is the family in `[General] font`, else Noto Sans. All other colours are fixed.

### Settings

The gear opens a panel in the place of the grid, with three pages, and the panel takes the keyboard focus. Another click on
the gear, `Esc`, a tab or typing leaves it. Every change counts and is saved at once. If the interface font is wide, the
help and about pages use smaller text.

| Settings | Details |
|---|---|
| Skin tone, gender | Buttons |
| Insert directly | If off, a click only copies the emoji. Without KWin's permission (section 7), the row says so |
| Keep open after selecting | Off by default. Applies to inserting and copying, and its hint says what happens |
| Insert with | `Ctrl+V` or `Ctrl+Shift+V` |
| Remember the position | On saves the current place, off forgets it |
| Kaomoji tab | |
| KDE accent colour | If off, `#5294e2` |
| Language | Automatic, English, Deutsch |

- **Help:** five steps and the most important keys. The second step depends on "Insert directly".
- **About:** version, link to the repository, licences, and the names of all libraries.

## 2. Keyboard and mouse

| Input | Where | Action |
|---|---|---|
| Typing | Anywhere | Search, without delay. From the grid or the settings it goes back to the search field and continues there. So does `Backspace`, if there is a text |
| `Enter` | Search field, during a search | Pick the first result |
| `↓`, and `←` `→` if it is empty | Search field | Go to the grid or the settings |
| Arrows | Grid | Move. At the edges nothing happens, except that `↑` in the top row goes back to the search field |
| `Page Up`, `Page Down` | Grid | Move by as many rows as are visible |
| `Home`, `End` | Grid | The first or last emoji |
| `Tab` | Anywhere | Between the search field and the grid or the settings |
| `Enter`, `Space`, click | Grid | Pick the emoji: insert it, or copy it if "Insert directly" is off. Then close, unless it is kept open |
| `Shift` + the above | Grid, also `Enter` in the search field | Always insert, whatever the settings say. Happens when `Shift` is released, so several can be collected before |
| `Ctrl+D`, right-click | Grid | Add or remove favourite. What looks the same with the current skin tone and gender is the same favourite |
| `Del` | First tab | Remove the emoji from its list. After the last one of a list, the focus goes to the search field, so that the next `Del` removes nothing from the other list |
| `Alt+←/→` | Favourites | Move the emoji |
| `Ctrl+←/→` | Grid, or empty search field | Previous or next tab, wraps around. Ends a search |
| `Backspace` | While the search is empty | Take back the last collected emoji |
| `Ctrl+F` | Anywhere | Go to the search field |
| `Ctrl+,` | Anywhere | Open or leave the settings |
| `↑` `↓` | Settings | Move between the rows, and to the pages above them |
| `←` `→`, `Space`, `Enter` | Settings | Change the row or the page. `Space` and `Enter` start again after the last value |
| `Esc` | Settings | Back to the emojis |
| `Esc`, click outside | Anywhere else | Close, and insert what was collected |
| Drag | Every empty place | Move the window |

- Inserting has to wait for the release of `Shift`, or the other window would see `Ctrl+Shift+V` instead of `Ctrl+V`.
- Holding `Enter`, `Space`, `Ctrl+D` or `Del` down counts once, in the settings also `←` and `→`. One step of the mouse wheel moves 2 rows.
- Kept open with "Insert directly" on, every pick collects, and closing inserts them all. Inserting one by one is not
  possible, because the picker has the keyboard focus. With "Insert directly" off, each pick replaces the last copy.
- If copying fails, the picker stays open and says so.

## 3. Search

The query is trimmed and lowercased. Names are English, search terms English and German, whatever the interface language is.
Lower rank comes first, equal ranks keep the order of the data:

| Rank | Match |
|---|---|
| 0 | The whole name |
| 1 | A whole search term, earlier ones first |
| 2 | The name starts with it |
| 3 | A word in the name starts with it. Words split at everything that is not a letter, digit or `_` |
| 4 | The name contains it |
| 5 | A search term contains it, earlier ones first |

- If a query of several words finds nothing this way, each word is searched on its own, and an emoji has to fit all of them.
  Its worst rank counts.
- Four emojis are in two categories. A search shows each once.
- Kaomoji, if they are on, come after all emojis, ranked by name only.
- The index is built at the first key press, in under 1 ms.

## 4. Skin tone, gender and kaomoji

- Skin tone and gender apply to all lists, on display. Last used and favourites store what was picked. Picking an emoji
  replaces an older one in last used that looks the same.
- The tone goes on the first person in the sequence and replaces its `U+FE0F`. The gender sign follows that person. In some
  sequences the person 🧑 itself becomes 👨 or 👩, which the data marks.
- Kaomoji are off by default. Their tab shows one per row. Everywhere else they take one normal cell: up to 6 characters,
  then `…`.
- `kaomoji.json`, a list of `{"text": …, "name": …}`, replaces the built-in ones. Broken entries are skipped.

## 5. Files

| File | Content |
|---|---|
| `$XDG_CONFIG_HOME/rusty-emoji/config.json` | Settings and favourites |
| `$XDG_CONFIG_HOME/rusty-emoji/kaomoji.json` | Own kaomoji, optional |
| `$XDG_STATE_HOME/rusty-emoji/recent.json` | Last used |
| `$XDG_CACHE_HOME/rusty-emoji/tiles-<px>.bin` | Emoji images, can be deleted at any time |
| `$XDG_CACHE_HOME/rusty-emoji/font-folders.txt` | Where the interface font is, can be deleted at any time. Looked up again after 7 days |

| Key | Default | Allowed |
|---|---|---|
| `favorites` | `[]` | List of strings |
| `close_on_select` | `true` | `false` is "Keep open after selecting" |
| `insert_method` | `"auto"` | `auto`, `clipboard` |
| `paste_shortcut` | `"ctrl+v"` | `ctrl+v`, `ctrl+shift+v` |
| `skin_tone` | `""` | `""`, `light`, `medium-light`, `medium`, `medium-dark`, `dark` |
| `gender` | `""` | `""`, `male`, `female` |
| `language` | `"auto"` | `auto`, `en`, `de` |
| `kaomoji` | `false` | |
| `theme` | `"auto"` | `auto` (KDE's accent colour), `dark` |
| `position` | `null` | `{"screen": "DP-1", "x": 300, "y": 200}` |

- A missing key or a wrong value means its default. Unknown keys stay in the file.
- We write only when something changes, to a temporary file that is then renamed. If that fails, we continue without saving.
- A broken file is renamed to `<name>.broken` at the next save. A file we cannot read is never replaced. If a file is a link,
  its target is replaced.
- Language with `auto` follows the order of other Linux programs: `LC_ALL`, `LC_MESSAGES`, `LANG`, and `LANGUAGE` for the
  choice between German and English.

## 6. Window behaviour

The window is a layer-shell surface through LayerShellQt: layer top, keyboard "on demand", exclusive zone −1.

- Without a saved place, the compositor centres it on the active screen.
- With one, it opens there. If that screen is gone, or the place does not fit on it any more, it opens in the middle of the
  active screen. The setting stays, so the place is used again when the screen is back. A drag in the meantime saves the
  new place.
- A drag starts after 4 px. At its end, the window is moved completely into the screen that holds its middle.
- It closes as soon as it loses the keyboard focus. A click on an empty part of the panel does not do that.
- Started a second time, the new window takes the focus and the old one closes.

## 7. Inserting

KWin lets us press keys (`org_kde_kwin_fake_input`) only if an installed `.desktop` file has these two lines, with the
absolute path of the program. After a change, `kbuildsycoca6` must run.

```
Exec=/usr/bin/rusty-emoji
X-KDE-Wayland-Interfaces=org_kde_kwin_fake_input
```

**With permission:**

1. Save the list of last used emojis and close the window.
2. Put the text on the clipboard through `ext_data_control_v1`, in our own process. Mark it with the type
   `x-kde-passwordManagerHint` and the content `secret`, so that Plasma's clipboard ignores it.
3. Press the shortcut.
4. Wait until the text has been read, and then until nobody has asked for 50 ms. Exit. Plasma's clipboard puts back what was
   there before.
5. If nothing has read it after 1 second, continue as below, so that the user can paste by hand.

We ask for the permission as soon as the window takes keys. If it is missing although "Insert directly" is on, a message
says so before the first pick. The warning in the terminal also names the two lines with the real path, and how to install them.

**Without permission, or if the emoji is only copied:** put the text on the clipboard without the mark. When the picker
closes, wait until it has been read, 1 second at most, and then until nobody has asked for 50 ms. This needs a clipboard
manager such as Plasma's own, or the text is gone when we exit.

Collected emojis are joined without a separator and inserted once.

## 8. First frame

The first frame is the complete window with the emojis of the first tab, also at the very first start. The only exception
are kaomoji among them: their cells are filled once the window has the focus, because finding their fonts can take longer than all the rest.

| Before the first frame | After it |
|---|---|
| Settings, lists, accent colour and font | Once the window has the focus: KWin's permission, then kaomoji, and their fonts in small steps, only if they are on |
| Qt and the window | The remaining emoji images, if the image file is missing or outdated |
| The visible emoji images | Search index, at the first key press |

Qt starts without D-Bus, because it waits there for answers that mainly serve screen readers, which takes about 3 ms or
more. So screen readers cannot read the window. Only if `QT_IM_MODULE` or `QT_IM_MODULES` names IBus or Fcitx, D-Bus stays,
because they need it. The browser behind the link on the about page gets D-Bus as usual.

Qt gets only the interface font. Of fontconfig's settings in `/etc/fonts/conf.d`, only those that matter for a single
font are read, so not 30 to 49 and 60 to 69, unless a `FONTCONFIG_` variable names other files. If a text has characters
that it lacks, a thread looks for the fonts that Qt would take, and Qt gets these too. Until then, which takes about 50
ms, such characters are empty boxes. If the interface font is not installed, or has no Latin letters, Qt gets all fonts
at once.

## 9. Emoji images

- Font: `NotoColorEmoji.ttf` in the usual font folders. Of several files, the one with the highest version. Without it, the
  emojis appear as text, and a message says so.
- One file per physical size, which is 32 px times the screen scale. It holds all emojis with all variants, each compressed
  with LZ4, as pre-multiplied BGRA. It is memory-mapped.
- It is made again if the font, the emoji list or the format has changed, or if an image in it is damaged.
- An image that is needed and not there is made on the spot, in about 0.2 ms. So the first start needs no placeholders.
- After the first frame, threads make the file under a temporary name and rename it. Each image is written at once, because
  all together would take tens of MB of memory. If the picker closes earlier, the next
  start tries again.

## 10. Command line

| Option | Effect |
|---|---|
| `-v`, `--verbose` | Prints each step to stderr with the time since the start, warnings, and `SLOW` for steps over their limit. Never the text of a search |
| `-V`, `--version` | Version |
| `-h`, `--help` | Help |

An unknown option prints the help and ends with exit code 2. Without a Wayland session, a message and exit code 1.
