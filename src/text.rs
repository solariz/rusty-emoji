//! Everything the user can read in the window, except the names of the emojis.

use std::env;

/// The setting
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    /// The language of the system
    #[default]
    Auto,
    English,
    German,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::Auto, Self::English, Self::German];

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::English => "en",
            Self::German => "de",
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::Auto => Self::of_system(|name| env::var(name).ok()).texts(),
            Self::English => &ENGLISH,
            Self::German => &GERMAN,
        }
    }

    /// The same order as other programs on Linux. Never returns [`Self::Auto`].
    fn of_system(variable: impl Fn(&str) -> Option<String>) -> Self {
        let variable = |name| variable(name).filter(|value| !value.is_empty());
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(variable);
        let locale = locale.unwrap_or_default();
        if matches!(
            locale.split(['.', '@']).next(),
            None | Some("" | "C" | "POSIX")
        ) {
            return Self::English;
        }
        let wishes = variable("LANGUAGE").unwrap_or_default();
        let wish = wishes.split(':').find_map(|wish| match wish.get(..2) {
            Some("de") => Some(Self::German),
            Some("en") => Some(Self::English),
            _ => None,
        });
        wish.unwrap_or(if locale.starts_with("de") {
            Self::German
        } else {
            Self::English
        })
    }
}

pub struct Texts {
    pub search: &'static str,

    pub tab_home: &'static str,
    /// In the order of the emoji list
    pub tab_categories: [&'static str; 9],
    pub tab_kaomoji: &'static str,
    pub settings: &'static str,

    pub tones: [&'static str; 6],
    pub genders: [&'static str; 3],

    pub header_recent: &'static str,
    pub header_favourites: &'static str,
    pub no_results: &'static str,
    pub no_recents: &'static str,
    pub no_favourites: &'static str,
    pub no_kaomoji: &'static str,

    pub favourite_added: &'static str,
    pub favourite_removed: &'static str,
    pub release_to_insert: &'static str,
    pub close_to_insert: &'static str,
    pub copied: &'static str,
    pub copy_failed: &'static str,
    /// Shown all the time if KWin does not let us insert, although the settings ask for it
    pub only_copied: &'static str,
    pub no_font: &'static str,

    pub page_help: &'static str,
    pub page_about: &'static str,
    pub tone: &'static str,
    pub gender: &'static str,
    /// Name and explanation
    pub insert: [&'static str; 2],
    pub insert_not_allowed: &'static str,
    pub keep_open: &'static str,
    /// If "Insert directly" is on, and if it is off
    pub keep_open_hints: [&'static str; 2],
    pub shortcut: [&'static str; 2],
    pub shortcuts: [&'static str; 2],
    pub position: [&'static str; 2],
    pub kaomoji: [&'static str; 2],
    pub accent: [&'static str; 2],
    pub language: [&'static str; 2],
    /// In the order of [`Language::ALL`]
    pub languages: [&'static str; 3],
    pub on: &'static str,
    pub off: &'static str,

    pub help_steps_title: &'static str,
    pub help_steps: [&'static str; 5],
    /// Takes the place of the second step if a click only copies.
    pub help_copy_step: &'static str,
    pub help_keys_title: &'static str,
    /// The keys, separated by spaces, and what they do
    pub help_keys: [[&'static str; 2]; 12],
    /// Title and text
    pub about: [[&'static str; 2]; 3],
    pub about_libraries: &'static str,
}

pub const ABOUT_TITLE: &str = concat!("rusty-emoji ", env!("CARGO_PKG_VERSION"));
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Everything from crates.io that is in the program. A test makes sure that our own dependencies are
/// there, and `packaging/licences.py` compares it with all of them.
const LIBRARIES: &str = "\
adler2, bitflags, bytemuck, cfg-if, core_maths, crc32fast, downcast-rs, fast_image_resize, \
fdeflate, flate2, itoa, libc, libm, linux-raw-sys, log, lz4_flex, memchr, memmap2, miniz_oxide, \
num-traits, png, rustix, rustybuzz, serde_core, serde_json, simd-adler32, smallvec, thiserror, \
ttf-parser, unicode-bidi-mirroring, unicode-ccc, unicode-properties, unicode-script, \
wayland-backend, wayland-client, wayland-protocols, wayland-protocols-plasma, wayland-sys, zmij";

impl Texts {
    pub fn help_step(&self, index: usize, inserts: bool) -> Option<&'static str> {
        if index == 1 && !inserts {
            return Some(self.help_copy_step);
        }
        self.help_steps.get(index).copied()
    }

    /// Title and text of a section of the about page.
    pub fn about_section(&self, index: usize) -> Option<[&'static str; 2]> {
        if index == self.about.len() {
            return Some([self.about_libraries, LIBRARIES]);
        }
        self.about.get(index).copied()
    }
}

static ENGLISH: Texts = Texts {
    search: "Search emoji…",

    tab_home: "Last used and favourites",
    tab_categories: [
        "Smileys",
        "People",
        "Animals and nature",
        "Food and drink",
        "Travel and places",
        "Activities",
        "Objects",
        "Symbols",
        "Flags",
    ],
    tab_kaomoji: "Kaomoji",
    settings: "Settings",

    tones: [
        "Default skin tone",
        "Light skin tone",
        "Medium-light skin tone",
        "Medium skin tone",
        "Medium-dark skin tone",
        "Dark skin tone",
    ],
    genders: ["Any gender", "Male", "Female"],

    header_recent: "LAST USED",
    header_favourites: "FAVOURITES",
    no_results: "No emoji found",
    no_recents: "Nothing used yet",
    no_favourites: "No favourites yet.\nRight-click an emoji or press Ctrl+D to add it.",
    no_kaomoji: "Your kaomoji.json has no entries",

    favourite_added: "Added to favourites",
    favourite_removed: "Removed from favourites",
    release_to_insert: "Release Shift to insert",
    close_to_insert: "Press Esc to insert",
    copied: "Copied",
    copy_failed: "Copying failed",
    only_copied: "KWin does not allow inserting, so emojis are only copied",
    no_font: "The font Noto Color Emoji is missing",

    page_help: "Help",
    page_about: "About",
    tone: "Skin tone",
    gender: "Gender",
    insert: ["Insert directly", "If off, a click only copies the emoji"],
    insert_not_allowed: "KWin does not allow it yet, so emojis are only copied",
    keep_open: "Keep open after selecting",
    keep_open_hints: [
        "Clicks collect, and closing inserts them all",
        "Each click replaces what was copied before",
    ],
    shortcut: ["Insert with", "Most terminals need Ctrl+Shift+V"],
    shortcuts: ["Ctrl+V", "Ctrl+Shift+V"],
    position: [
        "Remember the position",
        "If off, the picker opens in the middle of the screen",
    ],
    kaomoji: ["Kaomoji tab", "Faces made of text, such as (^_^)"],
    accent: ["KDE accent colour", "If off, the picker uses blue"],
    language: ["Language", "Of this window. Search always knows both"],
    languages: ["Automatic", "English", "Deutsch"],
    on: "on",
    off: "off",

    help_steps_title: "HOW IT WORKS",
    help_steps: [
        "Type what you are looking for, or choose a category.",
        "Click an emoji. It goes straight into the window you came from.",
        "For several at once, hold Shift while you click.",
        "Right-click an emoji to keep it in your favourites.",
        "Drag an empty place to move the window.",
    ],
    help_copy_step: "Click an emoji to copy it, then paste it where you need it.",
    help_keys_title: "KEYS",
    help_keys: [
        ["← ↑ ↓ →", "Move"],
        ["Space Enter", "Choose"],
        ["Shift + Click", "Choose several"],
        ["Tab", "Search / emojis"],
        ["Ctrl + ← →", "Change category"],
        ["Esc", "Back, close"],
        ["Ctrl + D", "Favourite"],
        ["Alt + ← →", "Move favourite"],
        ["Del", "Remove from list"],
        ["Backspace", "Undo last choice"],
        ["Ctrl + F", "Search"],
        ["Ctrl + ,", "Settings"],
    ],
    about: [
        [
            "Licence",
            "MIT. Copyright © 2027 The rusty-emoji contributors",
        ],
        [
            "Emoji names and search terms",
            "From github.com/jockel09/emoji-picker (MIT)",
        ],
        [
            "Window and font",
            "Qt 6 (LGPL 3), LayerShellQt (LGPL 3), Fontconfig (MIT style), Noto Color Emoji (OFL 1.1)",
        ],
    ],
    about_libraries: "Rust libraries, all available under the MIT licence",
};

static GERMAN: Texts = Texts {
    search: "Emoji suchen …",

    tab_home: "Zuletzt verwendet und Favoriten",
    tab_categories: [
        "Smileys",
        "Menschen",
        "Tiere und Natur",
        "Essen und Trinken",
        "Reisen und Orte",
        "Aktivitäten",
        "Gegenstände",
        "Symbole",
        "Flaggen",
    ],
    tab_kaomoji: "Kaomoji",
    settings: "Einstellungen",

    tones: [
        "Standard-Hautton",
        "Heller Hautton",
        "Mittelheller Hautton",
        "Mittlerer Hautton",
        "Mitteldunkler Hautton",
        "Dunkler Hautton",
    ],
    genders: ["Beliebiges Geschlecht", "Männlich", "Weiblich"],

    header_recent: "ZULETZT VERWENDET",
    header_favourites: "FAVORITEN",
    no_results: "Kein Emoji gefunden",
    no_recents: "Noch nichts verwendet",
    no_favourites: "Noch keine Favoriten.\nRechtsklick auf ein Emoji oder Strg+D fügt es hinzu.",
    no_kaomoji: "Deine kaomoji.json hat keine Einträge",

    favourite_added: "Zu den Favoriten hinzugefügt",
    favourite_removed: "Aus den Favoriten entfernt",
    release_to_insert: "Umschalt loslassen zum Einfügen",
    close_to_insert: "Esc drücken zum Einfügen",
    copied: "Kopiert",
    copy_failed: "Kopieren fehlgeschlagen",
    only_copied: "KWin erlaubt kein Einfügen, Emojis werden nur kopiert",
    no_font: "Die Schrift Noto Color Emoji fehlt",

    page_help: "Hilfe",
    page_about: "Info",
    tone: "Hautton",
    gender: "Geschlecht",
    insert: [
        "Direkt einfügen",
        "Wenn aus: Ein Klick kopiert das Emoji nur",
    ],
    insert_not_allowed: "KWin erlaubt es noch nicht, Emojis werden nur kopiert",
    keep_open: "Nach dem Auswählen offen bleiben",
    keep_open_hints: [
        "Klicks sammeln, Schließen fügt alle ein",
        "Jeder Klick ersetzt das zuvor Kopierte",
    ],
    shortcut: ["Einfügen mit", "Terminals brauchen oft Strg+Umschalt+V"],
    shortcuts: ["Strg+V", "Strg+Umsch+V"],
    position: [
        "Position merken",
        "Wenn aus: Öffnet in der Mitte des Bildschirms",
    ],
    kaomoji: ["Kaomoji-Reiter", "Gesichter aus Textzeichen wie (^_^)"],
    accent: ["KDE-Akzentfarbe", "Wenn aus: Blau"],
    language: ["Sprache", "Nur im Fenster, die Suche kennt beide"],
    languages: ["Automatisch", "English", "Deutsch"],
    on: "an",
    off: "aus",

    help_steps_title: "SO GEHT ES",
    help_steps: [
        "Tippe, was du suchst, oder wähle eine Kategorie.",
        "Klicke auf ein Emoji. Es landet direkt im Fenster davor.",
        "Für mehrere auf einmal: beim Klicken Umschalt halten.",
        "Ein Rechtsklick nimmt ein Emoji in die Favoriten auf.",
        "Ziehe an einer leeren Stelle, um das Fenster zu verschieben.",
    ],
    help_copy_step: "Klicke auf ein Emoji, um es zu kopieren, und füge es dann ein.",
    help_keys_title: "TASTEN",
    help_keys: [
        ["← ↑ ↓ →", "Bewegen"],
        ["Leer Enter", "Auswählen"],
        ["Umsch + Klick", "Mehrere wählen"],
        ["Tab", "Suche / Emojis"],
        ["Strg + ← →", "Kategorie"],
        ["Esc", "Zurück, schließen"],
        ["Strg + D", "Favorit"],
        ["Alt + ← →", "Favorit schieben"],
        ["Entf", "Aus Liste löschen"],
        ["Rück", "Letztes zurück"],
        ["Strg + F", "Suche"],
        ["Strg + ,", "Einstellungen"],
    ],
    about: [
        [
            "Lizenz",
            "MIT. Copyright © 2027 The rusty-emoji contributors",
        ],
        [
            "Emoji-Namen und Suchwörter",
            "Aus github.com/jockel09/emoji-picker (MIT)",
        ],
        [
            "Fenster und Schrift",
            "Qt 6 (LGPL 3), LayerShellQt (LGPL 3), Fontconfig (MIT style), Noto Color Emoji (OFL 1.1)",
        ],
    ],
    about_libraries: "Rust-Bibliotheken, alle unter der MIT-Lizenz verfügbar",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_page_names_every_library() {
        let listed: Vec<_> = LIBRARIES.split(", ").collect();
        assert!(listed.is_sorted());
        let lock = include_str!("../Cargo.lock");
        for name in &listed {
            assert!(lock.contains(&format!("name = \"{name}\"")), "{name}");
        }
        // Cargo.lock also has what only builds the program, so this is the other direction.
        let manifest = include_str!("../Cargo.toml");
        let ours = manifest.split("\n[dependencies]\n").nth(1).unwrap();
        for line in ours.lines() {
            let name = line.split(" = ").next().unwrap();
            assert!(listed.contains(&name), "{name}");
        }
    }

    #[test]
    fn system_language_follows_the_usual_order() {
        let system = |variables: &[(&str, &str)]| {
            Language::of_system(|name| {
                let found = variables.iter().find(|(known, _)| *known == name);
                found.map(|(_, value)| (*value).to_owned())
            })
        };
        for (variables, expected) in [
            (&[][..], Language::English),
            (&[("LANG", "de_DE.UTF-8")], Language::German),
            (&[("LANG", "de")], Language::German),
            (&[("LANG", "fr_FR.UTF-8")], Language::English),
            (
                &[("LC_ALL", "en_US.UTF-8"), ("LANG", "de_DE.UTF-8")],
                Language::English,
            ),
            (
                &[("LC_ALL", ""), ("LC_MESSAGES", "de_AT"), ("LANG", "en_US")],
                Language::German,
            ),
            (
                &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "fr:de:en")],
                Language::German,
            ),
            (
                &[("LANG", "de_DE.UTF-8"), ("LANGUAGE", "fr")],
                Language::German,
            ),
            (
                &[("LANG", "C.UTF-8"), ("LANGUAGE", "de")],
                Language::English,
            ),
            (&[("LC_ALL", "POSIX"), ("LANG", "de_DE")], Language::English),
            (&[("LANGUAGE", "de")], Language::English),
            (&[("LANG", "ß")], Language::English),
        ] {
            assert_eq!(system(variables), expected, "{variables:?}");
        }
    }
}
