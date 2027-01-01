//! Settings, favourites and recently used emojis on disk.

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::{fs, process};

use serde_json::{Map, Value, json};

use crate::data::kaomoji::{self, Kaomoji};
use crate::data::variants::{Gender, Tone};
use crate::insert::Shortcut;
use crate::log::{self, log, warning};
use crate::picker::{MAX_RECENT, Position, Settings};
use crate::text::Language;

/// One JSON file.
struct JsonFile {
    /// Nothing if there is no place for it, or if it must not be replaced.
    path: Option<PathBuf>,
    /// Keep a copy before writing, because we could not understand it.
    is_broken: bool,
}

impl JsonFile {
    /// Missing, empty and broken files give nothing.
    fn load<T>(
        path: Option<PathBuf>,
        understand: impl Fn(Value) -> Option<T>,
    ) -> (Self, Option<T>) {
        let mut file = Self {
            path,
            is_broken: false,
        };
        let Some(path) = &file.path else {
            return (file, None);
        };
        let content = match fs::read(path) {
            Ok(data) if data.trim_ascii().is_empty() => {
                log!("{}: empty", log::short(path));
                None
            }
            Ok(data) => {
                let content = serde_json::from_slice(&data).ok().and_then(understand);
                file.is_broken = content.is_none();
                if file.is_broken {
                    warning!("{}: broken, using defaults", log::short(path));
                } else {
                    log!("{}: {} bytes", log::short(path), data.len());
                }
                content
            }
            Err(error) => {
                // There is a file, but we cannot see what we would replace.
                if error.kind() == ErrorKind::NotFound {
                    log!("{}: none yet", log::short(path));
                } else {
                    warning!("{}: {error}, will not be saved", log::short(path));
                    file.path = None;
                }
                None
            }
        };
        (file, content)
    }

    fn save(&mut self, content: &Value) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if self.is_broken {
            fs::rename(path, with_ending(path, ".broken"))?;
            self.is_broken = false;
        }
        let mut data = serde_json::to_vec_pretty(content)?;
        data.push(b'\n');
        write(path, &data)
    }
}

/// Never leaves a half-written file behind.
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    // The file can be a link, for example to a folder with dotfiles. Replace the real one then.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = with_ending(&path, &format!(".tmp.{}", process::id()));
    let result = fs::write(&temporary, data).and_then(|()| fs::rename(&temporary, &path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    name.into()
}

pub struct Store {
    config: JsonFile,
    /// Everything in the file, also what we do not know.
    values: Map<String, Value>,
    recents: JsonFile,
    kaomoji: Option<PathBuf>,
}

pub struct Stored {
    pub settings: Settings,
    pub favourites: Vec<String>,
    pub recents: Vec<String>,
}

impl Store {
    pub fn load(config_folder: Option<PathBuf>, state_folder: Option<PathBuf>) -> (Self, Stored) {
        let in_config = |name| config_folder.as_ref().map(|folder| folder.join(name));
        let (config, values) = JsonFile::load(in_config("config.json"), |value| match value {
            Value::Object(values) => Some(values),
            _ => None,
        });
        let recents_path = state_folder.map(|folder| folder.join("recent.json"));
        let (recents_file, recents) = JsonFile::load(recents_path, |value| {
            value.is_array().then(|| texts(Some(&value)))
        });

        let values = values.unwrap_or_default();
        let settings = settings(&values);
        let mut recents = recents.unwrap_or_default();
        recents.truncate(MAX_RECENT);
        let stored = Stored {
            settings,
            favourites: texts(values.get("favorites")),
            recents,
        };
        let store = Self {
            config,
            values,
            recents: recents_file,
            kaomoji: in_config("kaomoji.json"),
        };
        (store, stored)
    }

    /// Changes only what can be changed in the window. The rest of the file stays as it is.
    pub fn save_config(&mut self, settings: &Settings, favourites: &[String]) -> io::Result<()> {
        let method = if settings.insert_directly {
            "auto"
        } else {
            "clipboard"
        };
        let shortcut = match settings.shortcut {
            Shortcut::CtrlV => "ctrl+v",
            Shortcut::CtrlShiftV => "ctrl+shift+v",
        };
        let theme = if settings.kde_accent { "auto" } else { "dark" };
        let position = settings.position.as_ref().map_or(
            Value::Null,
            |Position { screen, x, y }| json!({"screen": screen, "x": x, "y": y}),
        );
        for (key, value) in [
            ("skin_tone", settings.tone.key().into()),
            ("gender", settings.gender.key().into()),
            ("insert_method", method.into()),
            ("close_on_select", settings.close_on_select.into()),
            ("paste_shortcut", shortcut.into()),
            ("kaomoji", settings.kaomoji.into()),
            ("theme", theme.into()),
            ("language", settings.language.key().into()),
            ("position", position),
            ("favorites", favourites.into()),
        ] {
            self.values.insert(key.to_owned(), value);
        }
        self.config.save(&Value::Object(self.values.clone()))
    }

    pub fn save_recents(&mut self, recents: &[String]) -> io::Result<()> {
        self.recents.save(&recents.into())
    }

    /// The user's own ones, or the built-in ones if there is no such file.
    pub fn load_kaomoji(&self) -> Vec<Kaomoji> {
        let list = JsonFile::load(self.kaomoji.clone(), |value| match value {
            Value::Array(list) => Some(list),
            _ => None,
        });
        let Some(list) = list.1 else {
            return kaomoji::built_in();
        };
        let own = |entry: &Value| {
            let text = entry.get("text")?.as_str()?;
            let name = entry.get("name")?.as_str()?;
            (!text.trim().is_empty()).then(|| Kaomoji {
                text: text.to_owned().into(),
                name: name.to_owned().into(),
            })
        };
        list.iter().filter_map(own).collect()
    }
}

/// A missing or wrong value becomes its default.
fn settings(values: &Map<String, Value>) -> Settings {
    let default = Settings::default();
    let flag = |key, default| values.get(key).and_then(Value::as_bool).unwrap_or(default);
    let word = |key| values.get(key).and_then(Value::as_str).unwrap_or_default();
    Settings {
        close_on_select: flag("close_on_select", default.close_on_select),
        insert_directly: word("insert_method") != "clipboard",
        shortcut: if word("paste_shortcut") == "ctrl+shift+v" {
            Shortcut::CtrlShiftV
        } else {
            Shortcut::CtrlV
        },
        kde_accent: word("theme") != "dark",
        kaomoji: flag("kaomoji", default.kaomoji),
        position: position(values.get("position")),
        tone: Tone::ALL
            .into_iter()
            .find(|tone| tone.key() == word("skin_tone"))
            .unwrap_or_default(),
        gender: Gender::ALL
            .into_iter()
            .find(|gender| gender.key() == word("gender"))
            .unwrap_or_default(),
        language: Language::ALL
            .into_iter()
            .find(|language| language.key() == word("language"))
            .unwrap_or_default(),
    }
}

fn position(value: Option<&Value>) -> Option<Position> {
    // No desktop is that large, and the window calculates with these numbers.
    const LIMIT: i32 = 100_000;
    let number = |key| {
        let number = i32::try_from(value?.get(key)?.as_i64()?).ok()?;
        (-LIMIT..=LIMIT).contains(&number).then_some(number)
    };
    Some(Position {
        screen: value?.get("screen")?.as_str()?.to_owned(),
        x: number("x")?,
        y: number("y")?,
    })
}

/// The texts in a list, each once. Everything else in it is skipped.
fn texts(list: Option<&Value>) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for entry in list.and_then(Value::as_array).into_iter().flatten() {
        if let Some(text) = entry.as_str()
            && !text.is_empty()
            && !texts.iter().any(|known| known == text)
        {
            texts.push(text.to_owned());
        }
    }
    texts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::tests::TempDir;
    use std::os::unix::fs::PermissionsExt;

    fn load(folder: &TempDir) -> (Store, Stored) {
        Store::load(Some(folder.0.join("config")), Some(folder.0.join("state")))
    }

    fn with_config(name: &str, content: &str) -> TempDir {
        let folder = TempDir::new(name);
        fs::create_dir_all(folder.0.join("config")).unwrap();
        fs::write(folder.0.join("config/config.json"), content).unwrap();
        folder
    }

    fn files(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn strings(texts: &[&str]) -> Vec<String> {
        texts.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn missing_files_give_defaults_and_are_not_created() {
        let folder = TempDir::new("state-missing");
        let (_, stored) = load(&folder);
        assert_eq!(stored.settings, Settings::default());
        assert!(stored.favourites.is_empty() && stored.recents.is_empty());
        assert!(files(&folder.0).is_empty());
    }

    #[test]
    fn everything_comes_back() {
        let folder = TempDir::new("state-round");
        let (mut store, mut stored) = load(&folder);
        stored.settings.tone = Tone::MediumDark;
        stored.settings.gender = Gender::Female;
        stored.settings.insert_directly = false;
        stored.settings.close_on_select = false;
        stored.settings.shortcut = Shortcut::CtrlShiftV;
        stored.settings.language = Language::German;
        stored.settings.position = Some(Position {
            screen: "DP-1".into(),
            x: -5,
            y: 200,
        });
        stored.settings.kaomoji = true;
        stored.settings.kde_accent = false;
        let favourites = strings(&["👋🏿", "(^_^)"]);
        let recents = strings(&["🍕"]);
        store.save_config(&stored.settings, &favourites).unwrap();
        store.save_recents(&recents).unwrap();

        let (_, again) = load(&folder);
        assert_eq!(again.settings, stored.settings);
        assert_eq!(again.favourites, favourites);
        assert_eq!(again.recents, recents);
        assert_eq!(files(&folder.0.join("config")), ["config.json"]);
        assert_eq!(files(&folder.0.join("state")), ["recent.json"]);
    }

    #[test]
    fn broken_files_give_defaults_and_are_kept() {
        for (i, content) in ["{\"gender\": ", "[1]", "null", "\u{0}"].iter().enumerate() {
            let folder = with_config(&format!("state-broken-{i}"), content);
            let config = folder.0.join("config");
            let (mut store, stored) = load(&folder);
            assert_eq!(stored.settings, Settings::default());
            assert_eq!(files(&config), ["config.json"]);

            store.save_config(&stored.settings, &[]).unwrap();
            store.save_config(&stored.settings, &[]).unwrap();
            assert_eq!(files(&config), ["config.json", "config.json.broken"]);
            let kept = fs::read_to_string(config.join("config.json.broken")).unwrap();
            assert_eq!(kept, *content);
            assert!(load(&folder).0.values.contains_key("gender"));
        }
    }

    #[test]
    fn empty_files_are_simply_replaced() {
        let folder = with_config("state-empty", " \n");
        let (mut store, stored) = load(&folder);
        assert_eq!(stored.settings, Settings::default());
        store.save_config(&stored.settings, &[]).unwrap();
        assert_eq!(files(&folder.0.join("config")), ["config.json"]);
    }

    #[test]
    fn wrong_values_become_defaults() {
        let folder = with_config(
            "state-wrong",
            r#"{"close_on_select": "no", "skin_tone": "green", "gender": 3, "insert_method": "magic",
                "kaomoji": 1, "theme": [], "paste_shortcut": "x", "language": "fr",
                "position": {"screen": "DP-1", "x": 1}, "favorites": ["🍕", 7, "", "🍕", "🍔"]}"#,
        );
        let (_, stored) = load(&folder);
        assert_eq!(stored.settings, Settings::default());
        assert_eq!(stored.favourites, ["🍕", "🍔"]);
        for wrong in [
            "5",
            "[]",
            r#"{"screen": 1, "x": 1, "y": 1}"#,
            r#"{"screen": "a", "x": 1e99, "y": 1}"#,
        ] {
            let value = serde_json::from_str(wrong).unwrap();
            assert_eq!(position(Some(&value)), None, "{wrong}");
        }
    }

    #[test]
    fn unknown_keys_stay() {
        let folder = with_config(
            "state-unknown",
            r#"{"future": {"a": [1, 2]}, "max_recent": 36}"#,
        );
        let (mut store, stored) = load(&folder);
        store.save_config(&stored.settings, &[]).unwrap();
        let values = load(&folder).0.values;
        assert_eq!(values["future"]["a"][1], 2);
        assert_eq!(values["max_recent"], 36);
        assert!(values["position"].is_null());
    }

    #[test]
    fn impossible_positions_are_ignored() {
        for (x, expected) in [
            ("-5", true),
            ("100000", true),
            ("2147483647", false),
            ("-2147483648", false),
            ("1e99", false),
        ] {
            let config = format!(r#"{{"position": {{"screen": "DP-1", "x": {x}, "y": 0}}}}"#);
            let folder = with_config("state-position", &config);
            assert_eq!(load(&folder).1.settings.position.is_some(), expected, "{x}");
        }
    }

    #[test]
    fn only_one_row_of_recents_is_used() {
        let folder = TempDir::new("state-limit");
        fs::create_dir_all(folder.0.join("state")).unwrap();
        let many = r#"["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]"#;
        fs::write(folder.0.join("state/recent.json"), many).unwrap();
        assert_eq!(load(&folder).1.recents.len(), 9);
    }

    #[test]
    fn failures_leave_everything_as_it_was() {
        let folder = with_config("state-read-only", r#"{"gender": "male"}"#);
        let config = folder.0.join("config");
        let set_mode = |path: &Path, mode| {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        };
        set_mode(&config, 0o555);
        let (mut store, stored) = load(&folder);
        assert_eq!(stored.settings.gender, Gender::Male);
        assert!(store.save_config(&Settings::default(), &[]).is_err());
        assert_eq!(files(&config), ["config.json"]);
        set_mode(&config, 0o755);
        assert_eq!(load(&folder).1.settings.gender, Gender::Male);

        // We must not replace what we cannot read.
        set_mode(&config.join("config.json"), 0o000);
        let (mut store, stored) = load(&folder);
        assert_eq!(stored.settings, Settings::default());
        store.save_config(&stored.settings, &[]).unwrap();
        set_mode(&config.join("config.json"), 0o644);
        assert_eq!(load(&folder).1.settings.gender, Gender::Male);

        let (mut store, _) = Store::load(None, None);
        store.save_config(&Settings::default(), &[]).unwrap();
        store.save_recents(&[]).unwrap();
    }

    #[test]
    fn links_to_the_config_stay_links() {
        let folder = with_config("state-link", "{}");
        let config = folder.0.join("config/config.json");
        let real = folder.0.join("dotfiles.json");
        fs::rename(&config, &real).unwrap();
        std::os::unix::fs::symlink(&real, &config).unwrap();
        let (mut store, stored) = load(&folder);
        store.save_config(&stored.settings, &[]).unwrap();
        assert!(config.is_symlink());
        assert!(fs::read_to_string(&real).unwrap().contains("insert_method"));
    }

    #[test]
    fn own_kaomoji_replace_the_built_in_ones() {
        let folder = with_config("state-kaomoji", "{}");
        let (store, _) = load(&folder);
        assert_eq!(store.load_kaomoji(), kaomoji::built_in());
        let path = folder.0.join("config/kaomoji.json");
        let list =
            r#"[{"text": "(x)", "name": "x"}, {"text": "(y)"}, 5, {"text": " ", "name": "z"}]"#;
        fs::write(&path, list).unwrap();
        let own = store.load_kaomoji();
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].text, "(x)");
        fs::write(&path, "[").unwrap();
        assert_eq!(store.load_kaomoji(), kaomoji::built_in());
        assert_eq!(
            files(&folder.0.join("config")),
            ["config.json", "kaomoji.json"]
        );
    }
}
