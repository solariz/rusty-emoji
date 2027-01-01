//! What the window shows, and what keys and clicks do. Knows nothing about Qt or files.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::HashMap;

use crate::data::kaomoji::Kaomoji;
use crate::data::variants::{Gender, Tone, looks_like_variant};
use crate::data::{Category, Emoji};
use crate::insert::Shortcut;
use crate::search::Index;
use crate::text::{Language, Texts};

/// How many collected emojis are shown.
const COLLECTED_SHOWN: usize = 12;

/// How many recently used emojis we remember, which is one row of the grid.
pub const MAX_RECENT: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    /// Recently used in the first row, favourites below.
    Home,
    Category(Category),
    Kaomoji,
}

/// The window draws the first and the last icon itself. The last tab appears only if it is enabled.
const TABS: [(List, &str); 11] = [
    (List::Home, ""),
    (List::Category(Category::Smileys), "😀"),
    (List::Category(Category::People), "👋"),
    (List::Category(Category::Animals), "🐻"),
    (List::Category(Category::Food), "🍔"),
    (List::Category(Category::Travel), "✈️"),
    (List::Category(Category::Activities), "⚽"),
    (List::Category(Category::Objects), "💡"),
    (List::Category(Category::Symbols), "🔣"),
    (List::Category(Category::Flags), "🏁"),
    (List::Kaomoji, "ツ"),
];
const HOME_TAB: usize = 0;
const SMILEYS_TAB: usize = 1;

/// Something in the lists that the user can change, with its position there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    Recent(usize),
    Favourite(usize),
}

/// The places in the window that hold several things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Tabs,
    Grid,
    /// The collected emojis.
    Collected,
    Tones,
    Genders,
    /// The rows in the settings.
    Options,
    /// The button that opens the settings.
    Gear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Space,
    Backspace,
    Delete,
    Left,
    Right,
    D,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What has the keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Search,
    Grid(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// What the window has to do after an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reaction {
    /// The event means nothing to us.
    #[default]
    Ignored,
    Nothing,
    /// Paint again, but keep the focused cell and the scroll position.
    Refresh,
    /// The grid shows something else, so start at its top.
    NewCells,
    /// Paint again, with the keyboard focus on this cell.
    FocusCell(usize),
    /// Paint again, with the keyboard focus in the search field.
    FocusSearch,
    /// Empty the search field, which then reports its new text.
    ClearSearch,
    /// Put [`Picker::copied`] on the clipboard and paint again.
    Copy,
    /// The same, but close if it worked.
    CopyAndClose,
    Close,
}

/// A place for the window, in logical pixels from the corner of the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub screen: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// A normal click inserts the emoji. Otherwise it copies it.
    pub insert_directly: bool,
    /// Otherwise the picker stays open: each click copies, or it collects and closing inserts.
    pub close_on_select: bool,
    pub shortcut: Shortcut,
    /// Otherwise the window opens in the middle.
    pub position: Option<Position>,
    pub kaomoji: bool,
    pub kde_accent: bool,
    pub tone: Tone,
    pub gender: Gender,
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            insert_directly: true,
            close_on_select: true,
            shortcut: Shortcut::default(),
            position: None,
            kaomoji: false,
            kde_accent: true,
            tone: Tone::default(),
            gender: Gender::default(),
            language: Language::default(),
        }
    }
}

/// The rows of the settings panel, from top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    Tone,
    Gender,
    InsertDirectly,
    KeepOpen,
    Shortcut,
    Position,
    Kaomoji,
    KdeAccent,
    Language,
}

const SETTINGS: [Setting; 9] = [
    Setting::Tone,
    Setting::Gender,
    Setting::InsertDirectly,
    Setting::KeepOpen,
    Setting::Shortcut,
    Setting::Position,
    Setting::Kaomoji,
    Setting::KdeAccent,
    Setting::Language,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionKind {
    Tones,
    Genders,
    Checkbox(bool),
    /// A value between two arrows
    Choice,
}

/// How a row of the settings panel looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionRow {
    pub kind: OptionKind,
    pub label: &'static str,
    pub hint: &'static str,
    /// Empty for tones and genders
    pub value: &'static str,
}

/// What has to be saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Settings or favourites
    pub config: bool,
    pub recents: bool,
}

/// Something in the grid.
struct Cell {
    text: Cow<'static, str>,
    is_kaomoji: bool,
}

pub struct Picker {
    settings: Settings,
    texts: &'static Texts,
    emojis: Vec<Emoji>,
    /// Positions in `emojis`. Needed only for recents and favourites.
    by_text: OnceCell<HashMap<&'static str, usize>>,
    /// The same for all skin tones and genders. Needed only for names.
    by_variant: OnceCell<HashMap<Cow<'static, str>, usize>>,
    /// Made at the first search.
    index: OnceCell<Index>,
    /// Nothing until they are loaded.
    kaomoji: Option<Vec<Kaomoji>>,
    kaomoji_index: OnceCell<Index>,
    recents: Vec<String>,
    favourites: Vec<String>,
    tab: usize,
    /// The text in the search field as it is.
    query: String,
    /// What the grid shows.
    cells: Vec<Cell>,
    collected: Vec<String>,
    /// Copied while the picker was open, oldest first.
    copied: Vec<String>,
    /// Where the window is, once it has told us.
    place: Option<Position>,
    /// Whether KWin lets us insert, once we have asked.
    insert_allowed: Option<bool>,
    settings_open: bool,
    message: Option<&'static str>,
    changes: Changes,
}

impl Picker {
    pub fn new(
        settings: Settings,
        emojis: Vec<Emoji>,
        recents: Vec<String>,
        favourites: Vec<String>,
    ) -> Self {
        let tab = if recents.is_empty() && favourites.is_empty() {
            SMILEYS_TAB
        } else {
            HOME_TAB
        };
        let mut picker = Self {
            texts: settings.language.texts(),
            settings,
            emojis,
            by_text: OnceCell::new(),
            by_variant: OnceCell::new(),
            index: OnceCell::new(),
            kaomoji: None,
            kaomoji_index: OnceCell::new(),
            recents,
            favourites,
            tab,
            query: String::new(),
            cells: Vec::new(),
            collected: Vec::new(),
            copied: Vec::new(),
            place: None,
            insert_allowed: None,
            settings_open: false,
            message: None,
            changes: Changes::default(),
        };
        picker.fill();
        picker
    }

    /// Whether [`Self::set_kaomoji`] should be called. The first frame never shows them.
    pub fn needs_kaomoji(&self) -> bool {
        self.settings.kaomoji && self.kaomoji.is_none()
    }

    pub fn set_kaomoji(&mut self, kaomoji: Vec<Kaomoji>) {
        self.kaomoji = Some(kaomoji);
        self.kaomoji_index = OnceCell::new();
        self.fill();
    }

    /// The kaomoji, if they are turned on.
    pub fn kaomoji(&self) -> &[Kaomoji] {
        let list = self.kaomoji.as_deref().unwrap_or_default();
        if self.settings.kaomoji { list } else { &[] }
    }

    pub fn set_insert_allowed(&mut self, allowed: bool) {
        self.insert_allowed = Some(allowed);
    }

    /// The window has opened at this place, or the user has moved it there.
    pub fn placed(&mut self, place: Position, by_user: bool) {
        if by_user && self.settings.position.is_some() {
            self.settings.position = Some(place.clone());
            self.changes.config = true;
        }
        self.place = Some(place);
    }

    pub fn texts(&self) -> &'static Texts {
        self.texts
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn favourites(&self) -> &[String] {
        &self.favourites
    }

    pub fn recents(&self) -> &[String] {
        &self.recents
    }

    /// Returns each change only once.
    pub fn take_changes(&mut self) -> Changes {
        std::mem::take(&mut self.changes)
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers, focus: Focus) -> Reaction {
        let none = Modifiers::default();
        let ctrl = Modifiers { ctrl: true, ..none };
        let alt = Modifiers { alt: true, ..none };
        let reaction = match (key, focus) {
            (Key::Escape, _) if self.settings_open => self.toggle_settings(),
            (Key::Escape, _) => Reaction::Close,
            (Key::Enter, Focus::Search) if self.has_enter_target() => self.pick(0, modifiers.shift),
            (Key::Enter, Focus::Search) => Reaction::Nothing,
            (Key::Enter | Key::Space, Focus::Grid(cell)) => self.pick(cell, modifiers.shift),
            (Key::Backspace, _) if self.query.is_empty() => self.take_back(),
            (Key::D, Focus::Grid(cell)) if modifiers == ctrl => self.toggle_favourite(cell),
            (Key::Delete, Focus::Grid(cell)) if modifiers == none => self.remove(cell),
            (Key::Left | Key::Right, Focus::Grid(cell)) if modifiers == alt => {
                self.move_favourite(cell, key == Key::Right)
            }
            (Key::Left | Key::Right, _)
                if modifiers == ctrl && (focus != Focus::Search || self.query.is_empty()) =>
            {
                let count = self.tabs().len();
                let step = if key == Key::Right { 1 } else { count - 1 };
                self.select_tab((self.tab + step) % count)
            }
            _ => Reaction::Ignored,
        };
        self.keep_message(key == Key::D, reaction)
    }

    pub fn click(&mut self, group: Group, index: usize, button: Button, shift: bool) -> Reaction {
        let reaction = match (group, button) {
            (Group::Grid, Button::Left) => self.pick(index, shift),
            (Group::Grid, Button::Right) => self.toggle_favourite(index),
            (Group::Tabs, Button::Left) => self.select_tab(index),
            (Group::Tones, Button::Left) => match Tone::ALL.get(index) {
                Some(tone) => self.set(|settings| settings.tone = *tone),
                None => Reaction::Ignored,
            },
            (Group::Genders, Button::Left) => match Gender::ALL.get(index) {
                Some(gender) => self.set(|settings| settings.gender = *gender),
                None => Reaction::Ignored,
            },
            (Group::Gear, Button::Left) if index == 0 => self.toggle_settings(),
            _ => Reaction::Ignored,
        };
        self.keep_message(group == Group::Grid && button == Button::Right, reaction)
    }

    /// A message stays until the next thing happens.
    fn keep_message(&mut self, keep: bool, reaction: Reaction) -> Reaction {
        let has_copied = matches!(reaction, Reaction::Copy | Reaction::CopyAndClose);
        if !keep && !has_copied && reaction != Reaction::Ignored {
            self.message = None;
        }
        reaction
    }

    /// `step` is -1 or 1, or 0 for the next value with the first one after the last. A checkbox
    /// changes in any case.
    pub fn change_option(&mut self, index: usize, step: i32) -> Reaction {
        self.message = None;
        let Some(setting) = SETTINGS.get(index) else {
            return Reaction::Ignored;
        };
        let place = self.place.clone();
        self.set(|settings| match setting {
            Setting::Tone => settings.tone = neighbour(&Tone::ALL, settings.tone, step),
            Setting::Gender => settings.gender = neighbour(&Gender::ALL, settings.gender, step),
            Setting::InsertDirectly => settings.insert_directly = !settings.insert_directly,
            Setting::KeepOpen => settings.close_on_select = !settings.close_on_select,
            Setting::Shortcut => {
                settings.shortcut = match settings.shortcut {
                    Shortcut::CtrlV => Shortcut::CtrlShiftV,
                    Shortcut::CtrlShiftV => Shortcut::CtrlV,
                }
            }
            Setting::Position => {
                settings.position = match settings.position {
                    Some(_) => None,
                    None => place,
                }
            }
            Setting::Kaomoji => settings.kaomoji = !settings.kaomoji,
            Setting::KdeAccent => settings.kde_accent = !settings.kde_accent,
            Setting::Language => {
                settings.language = neighbour(&Language::ALL, settings.language, step);
            }
        })
    }

    pub fn option(&self, index: usize) -> Option<OptionRow> {
        let settings = &self.settings;
        let texts = self.texts;
        let row = |kind, [label, hint]: [&'static str; 2], value| OptionRow {
            kind,
            label,
            hint,
            value,
        };
        let checkbox = |checked, label| {
            let value = if checked { texts.on } else { texts.off };
            row(OptionKind::Checkbox(checked), label, value)
        };
        Some(match SETTINGS.get(index)? {
            Setting::Tone => row(OptionKind::Tones, [texts.tone, ""], ""),
            Setting::Gender => row(OptionKind::Genders, [texts.gender, ""], ""),
            Setting::InsertDirectly => {
                let [label, mut hint] = texts.insert;
                if settings.insert_directly && self.insert_allowed == Some(false) {
                    hint = texts.insert_not_allowed;
                }
                checkbox(settings.insert_directly, [label, hint])
            }
            Setting::KeepOpen => {
                let hint = texts.keep_open_hints[usize::from(!settings.insert_directly)];
                checkbox(!settings.close_on_select, [texts.keep_open, hint])
            }
            Setting::Shortcut => {
                let value = match settings.shortcut {
                    Shortcut::CtrlV => texts.shortcuts[0],
                    Shortcut::CtrlShiftV => texts.shortcuts[1],
                };
                row(OptionKind::Choice, texts.shortcut, value)
            }
            Setting::Position => checkbox(settings.position.is_some(), texts.position),
            Setting::Kaomoji => checkbox(settings.kaomoji, texts.kaomoji),
            Setting::KdeAccent => checkbox(settings.kde_accent, texts.accent),
            Setting::Language => {
                let position = Language::ALL.iter().position(|l| *l == settings.language);
                let value = texts.languages[position.unwrap_or_default()];
                row(OptionKind::Choice, texts.language, value)
            }
        })
    }

    fn set(&mut self, change: impl FnOnce(&mut Settings)) -> Reaction {
        let before = self.settings.clone();
        change(&mut self.settings);
        self.texts = self.settings.language.texts();
        self.changes.config |= self.settings != before;
        // The kaomoji tab may have gone.
        if self.tab >= self.tabs().len() {
            self.tab = SMILEYS_TAB;
        }
        self.fill();
        Reaction::Refresh
    }

    fn toggle_settings(&mut self) -> Reaction {
        self.settings_open = !self.settings_open;
        Reaction::Refresh
    }

    /// The message was shown long enough.
    pub fn message_seen(&mut self) -> Reaction {
        match self.message.take() {
            Some(_) => Reaction::Refresh,
            None => Reaction::Ignored,
        }
    }

    pub fn shift_released(&self) -> Reaction {
        let keeps_collecting = self.settings.insert_directly && !self.settings.close_on_select;
        if !keeps_collecting && !self.collected.is_empty() {
            Reaction::Close
        } else {
            Reaction::Ignored
        }
    }

    /// The user has typed.
    pub fn search(&mut self, query: &str) -> Reaction {
        self.settings_open = false;
        self.set_query(query)
    }

    /// The search field has changed in another way, which does not leave the settings.
    pub fn set_query(&mut self, query: &str) -> Reaction {
        query.clone_into(&mut self.query);
        self.message = None;
        self.fill();
        Reaction::NewCells
    }

    /// The text to insert, which is empty if there is none. Also updates the recents.
    pub fn finish(&mut self) -> String {
        let text = self.collected.concat();
        self.changes.recents |= !self.collected.is_empty() || !self.copied.is_empty();
        let mut recents = std::mem::take(&mut self.recents);
        let collected = std::mem::take(&mut self.collected);
        for emoji in std::mem::take(&mut self.copied)
            .into_iter()
            .chain(collected)
        {
            recents.retain(|recent| *recent != emoji && self.look(recent) != emoji);
            recents.insert(0, emoji);
        }
        recents.truncate(MAX_RECENT);
        self.recents = recents;
        text
    }

    /// The latest text for the clipboard.
    pub fn copied(&self) -> Option<&str> {
        self.copied.last().map(String::as_str)
    }

    pub fn copy_failed(&mut self) {
        self.message = Some(self.texts.copy_failed);
    }

    fn tabs(&self) -> &'static [(List, &'static str)] {
        let hidden = usize::from(!self.settings.kaomoji);
        &TABS[..TABS.len() - hidden]
    }

    pub fn count(&self, group: Group) -> usize {
        match group {
            Group::Tabs => self.tabs().len(),
            Group::Grid => self.cells.len(),
            Group::Collected => self.collected.len().min(COLLECTED_SHOWN),
            Group::Tones => Tone::ALL.len(),
            Group::Genders => Gender::ALL.len(),
            Group::Options => SETTINGS.len(),
            Group::Gear => 1,
        }
    }

    /// The emoji at this place.
    pub fn text(&self, group: Group, index: usize) -> Option<&str> {
        match group {
            Group::Tabs => self.tabs().get(index).map(|(_, icon)| *icon),
            Group::Grid => self.cells.get(index).map(|cell| &*cell.text),
            Group::Collected => {
                let hidden = self.collected.len() - self.count(Group::Collected);
                self.collected.get(hidden + index).map(String::as_str)
            }
            Group::Tones | Group::Genders | Group::Options | Group::Gear => None,
        }
    }

    /// Whether the text at this place is no emoji and has to be painted as text.
    pub fn is_kaomoji(&self, group: Group, index: usize) -> bool {
        match group {
            Group::Tabs => self
                .tabs()
                .get(index)
                .is_some_and(|(list, _)| *list == List::Kaomoji),
            Group::Grid => self.cells.get(index).is_some_and(|cell| cell.is_kaomoji),
            Group::Collected => self
                .text(group, index)
                .is_some_and(|text| self.is_stored_kaomoji(text)),
            _ => false,
        }
    }

    /// Recents and favourites hold only texts. What is not an emoji must be a kaomoji.
    fn is_stored_kaomoji(&self, text: &str) -> bool {
        !looks_like_variant(text) && self.find(text).is_none()
    }

    pub fn tooltip(&self, group: Group, index: usize) -> Option<&str> {
        match group {
            Group::Tabs => self.tabs().get(index).map(|(list, _)| match list {
                List::Home => self.texts.tab_home,
                List::Category(category) => self.texts.tab_categories[*category as usize],
                List::Kaomoji => self.texts.tab_kaomoji,
            }),
            Group::Grid | Group::Collected => self.name(self.text(group, index)?),
            Group::Tones => self.texts.tones.get(index).copied(),
            Group::Genders => self.texts.genders.get(index).copied(),
            Group::Options => None,
            Group::Gear => (index == 0).then_some(self.texts.settings),
        }
    }

    /// Nothing during a search or in the settings.
    pub fn active_tab(&self) -> Option<usize> {
        (!self.is_searching() && !self.settings_open).then_some(self.tab)
    }

    /// Whether `Enter` in the search field picks the first cell.
    pub fn has_enter_target(&self) -> bool {
        self.is_searching() && !self.settings_open && !self.cells.is_empty()
    }

    pub fn is_settings_open(&self) -> bool {
        self.settings_open
    }

    /// Whether the grid shows one kaomoji per row.
    pub fn has_wide_rows(&self) -> bool {
        self.open_list() == Some(List::Kaomoji)
    }

    /// If the grid shows recents and favourites: how many of its cells are recents.
    pub fn recent_cells(&self) -> Option<usize> {
        (self.open_list() == Some(List::Home)).then_some(self.recents.len())
    }

    /// What this cell stands for, if the user can change that list.
    fn stored(&self, cell: usize) -> Option<Stored> {
        let recents = self.recent_cells()?;
        Some(match cell.checked_sub(recents) {
            None => Stored::Recent(cell),
            Some(favourite) => Stored::Favourite(favourite),
        })
    }

    /// Whether more emojis are collected than are shown.
    pub fn has_more_collected(&self) -> bool {
        self.collected.len() > COLLECTED_SHOWN
    }

    /// Whether [`Self::status`] should disappear by itself.
    pub fn is_status_brief(&self) -> bool {
        self.message.is_some()
    }

    pub fn status(&self) -> Option<&'static str> {
        if self.message.is_some() {
            self.message
        } else if self.collected.is_empty() {
            // The settings say it in their own row.
            let is_surprising = self.settings.insert_directly
                && self.insert_allowed == Some(false)
                && !self.settings_open;
            is_surprising.then_some(self.texts.only_copied)
        } else if self.settings.close_on_select || !self.settings.insert_directly {
            Some(self.texts.release_to_insert)
        } else {
            Some(self.texts.close_to_insert)
        }
    }

    /// What to show instead of an empty grid.
    pub fn empty_text(&self) -> &'static str {
        match self.open_list() {
            None => self.texts.no_results,
            Some(List::Kaomoji) => self.texts.no_kaomoji,
            // These say it below their headers.
            Some(List::Home) | Some(List::Category(_)) => "",
        }
    }

    fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The list whose entries can be changed in the grid right now.
    fn open_list(&self) -> Option<List> {
        (!self.is_searching()).then(|| TABS[self.tab].0)
    }

    fn fill(&mut self) {
        let Settings { tone, gender, .. } = self.settings;
        let emoji = |emoji: &Emoji| Cell {
            text: emoji.variant(tone, gender),
            is_kaomoji: false,
        };
        let kaomoji = |kaomoji: &Kaomoji| Cell {
            text: kaomoji.text.clone(),
            is_kaomoji: true,
        };
        let stored = |text: &String| match self.find(text) {
            Some(found) => emoji(found),
            None => Cell {
                text: Cow::Owned(text.clone()),
                is_kaomoji: !looks_like_variant(text),
            },
        };
        self.cells = match self.open_list() {
            None => {
                let index = self.index.get_or_init(|| Index::new(&self.emojis));
                let all = self.kaomoji.as_deref().unwrap_or_default();
                // The index covers all of them, so it stays right when they are turned off and on.
                let kaomojis = if self.settings.kaomoji {
                    let names = || all.iter().map(|kaomoji| &*kaomoji.name);
                    let index = self
                        .kaomoji_index
                        .get_or_init(|| Index::from_names(names()));
                    index.search_or_words(&self.query)
                } else {
                    Vec::new()
                };
                let emojis = index.search_or_words(&self.query).into_iter();
                emojis
                    .map(|i| emoji(&self.emojis[i]))
                    .chain(kaomojis.into_iter().map(|i| kaomoji(&all[i])))
                    .collect()
            }
            Some(List::Home) => {
                let lists = self.recents.iter().chain(&self.favourites);
                lists.map(stored).collect()
            }
            Some(List::Category(category)) => self
                .emojis
                .iter()
                .filter(|emoji| emoji.category == category)
                .map(emoji)
                .collect(),
            Some(List::Kaomoji) => self.kaomoji().iter().map(kaomoji).collect(),
        };
    }

    fn find(&self, text: &str) -> Option<&Emoji> {
        let by_text = self.by_text.get_or_init(|| {
            let emojis = self.emojis.iter().enumerate();
            emojis.map(|(i, emoji)| (emoji.text, i)).collect()
        });
        by_text.get(text).map(|i| &self.emojis[*i])
    }

    fn name(&self, text: &str) -> Option<&str> {
        if self.is_stored_kaomoji(text) {
            let mut kaomoji = self.kaomoji.iter().flatten();
            return kaomoji.find(|k| k.text == text).map(|k| &*k.name);
        }
        if let Some(emoji) = self.find(text) {
            return Some(emoji.name);
        }
        let by_variant = self.by_variant.get_or_init(|| {
            let mut all = HashMap::new();
            for (i, emoji) in self.emojis.iter().enumerate() {
                for variant in emoji.variants() {
                    all.entry(variant).or_insert(i);
                }
            }
            all
        });
        by_variant.get(text).map(|i| self.emojis[*i].name)
    }

    /// How something from the recents or favourites appears with the current skin tone and gender.
    fn look<'a>(&self, stored: &'a str) -> Cow<'a, str> {
        let Settings { tone, gender, .. } = self.settings;
        match self.find(stored) {
            Some(emoji) => emoji.variant(tone, gender),
            None => Cow::Borrowed(stored),
        }
    }

    fn select_tab(&mut self, tab: usize) -> Reaction {
        if tab >= self.tabs().len() {
            return Reaction::Ignored;
        }
        self.tab = tab;
        self.settings_open = false;
        if self.query.is_empty() {
            self.fill();
            Reaction::NewCells
        } else {
            Reaction::ClearSearch
        }
    }

    /// With Shift, the release of the key inserts. Before that, the window we insert into would see
    /// Shift together with our keys.
    fn pick(&mut self, cell: usize, shift: bool) -> Reaction {
        let Some(cell) = self.cells.get(cell) else {
            return Reaction::Nothing;
        };
        let text = cell.text.to_string();
        if !shift && !self.settings.insert_directly {
            self.copied.push(text);
            self.message = Some(self.texts.copied);
            return if self.settings.close_on_select {
                Reaction::CopyAndClose
            } else {
                Reaction::Copy
            };
        }
        self.collected.push(text);
        if self.settings.close_on_select && !shift {
            Reaction::Close
        } else {
            Reaction::Refresh
        }
    }

    fn take_back(&mut self) -> Reaction {
        match self.collected.pop() {
            Some(_) => Reaction::Refresh,
            None => Reaction::Nothing,
        }
    }

    fn toggle_favourite(&mut self, cell: usize) -> Reaction {
        let Some(Cell { text, .. }) = self.cells.get(cell) else {
            return Reaction::Nothing;
        };
        let stored = self.stored(cell);
        // The stored text can differ from what is shown by its skin tone.
        let position = match stored {
            Some(Stored::Favourite(position)) => Some(position),
            _ => self.favourites.iter().position(|f| self.look(f) == *text),
        };
        if let Some(position) = position {
            self.favourites.remove(position);
            self.message = Some(self.texts.favourite_removed);
            if self.favourites.is_empty() && matches!(stored, Some(Stored::Favourite(_))) {
                self.changes.config = true;
                self.fill();
                return Reaction::FocusSearch;
            }
        } else {
            self.favourites.push(text.to_string());
            self.message = Some(self.texts.favourite_added);
        }
        self.changes.config = true;
        self.fill();
        Reaction::Refresh
    }

    fn remove(&mut self, cell: usize) -> Reaction {
        if cell >= self.cells.len() {
            return Reaction::Nothing;
        }
        match self.stored(cell) {
            Some(Stored::Recent(position)) => {
                self.recents.remove(position);
                self.changes.recents = true;
                self.fill();
                // Never go on to the other list, or the next Del would remove something there.
                if self.recents.is_empty() {
                    return Reaction::FocusSearch;
                }
                if position == self.recents.len() {
                    return Reaction::FocusCell(position - 1);
                }
            }
            Some(Stored::Favourite(position)) => {
                self.favourites.remove(position);
                self.changes.config = true;
                self.fill();
                if self.favourites.is_empty() {
                    return Reaction::FocusSearch;
                }
            }
            None => return Reaction::Nothing,
        }
        Reaction::Refresh
    }

    fn move_favourite(&mut self, cell: usize, right: bool) -> Reaction {
        let Some(Stored::Favourite(position)) = self.stored(cell) else {
            return Reaction::Nothing;
        };
        let target = if right {
            Some(position + 1)
        } else {
            position.checked_sub(1)
        };
        match target {
            Some(target) if position.max(target) < self.favourites.len() => {
                self.favourites.swap(position, target);
                self.changes.config = true;
                self.fill();
                Reaction::FocusCell(self.recents.len() + target)
            }
            _ => Reaction::Nothing,
        }
    }
}

/// The previous one for -1 and the next one for 1, or the same at the end. 0 wraps around.
fn neighbour<T: Copy + PartialEq>(all: &[T], current: T, step: i32) -> T {
    let position = all.iter().position(|value| *value == current);
    let position = position.unwrap_or_default();
    let next = match step {
        0 => (position + 1) % all.len().max(1),
        1.. => position + 1,
        _ => position.saturating_sub(1),
    };
    all.get(next).copied().unwrap_or(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    const NONE: Modifiers = Modifiers {
        shift: false,
        ctrl: false,
        alt: false,
    };
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..NONE
    };
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
    const ALT: Modifiers = Modifiers { alt: true, ..NONE };
    const GRID: Focus = Focus::Grid(0);

    fn strings(texts: &[&str]) -> Vec<String> {
        texts.iter().map(ToString::to_string).collect()
    }

    fn picker(recents: &[&str], favourites: &[&str]) -> Picker {
        Picker::new(
            Settings::default(),
            data::load(),
            strings(recents),
            strings(favourites),
        )
    }

    fn first(picker: &Picker) -> &str {
        picker.text(Group::Grid, 0).unwrap()
    }

    /// As the window does it.
    fn open_tab(picker: &mut Picker, tab: usize) {
        if picker.click(Group::Tabs, tab, Button::Left, false) == Reaction::ClearSearch {
            picker.search("");
        }
        assert_eq!(picker.active_tab(), Some(tab));
    }

    #[test]
    fn opens_on_recents_or_else_on_smileys() {
        let empty = picker(&[], &[]);
        assert_eq!(empty.active_tab(), Some(SMILEYS_TAB));
        assert_eq!(first(&empty), "😀");
        let used = picker(&["🍕"], &[]);
        assert_eq!(used.active_tab(), Some(HOME_TAB));
        assert_eq!(first(&used), "🍕");
        assert_eq!(picker(&[], &["🍔"]).active_tab(), Some(HOME_TAB));
    }

    #[test]
    fn enter_picks_the_first_result_only_during_a_search() {
        let mut picker = picker(&[], &[]);
        assert!(!picker.has_enter_target());
        assert_eq!(
            picker.key(Key::Enter, NONE, Focus::Search),
            Reaction::Nothing
        );
        picker.search("pizza");
        assert!(picker.has_enter_target());
        assert_eq!(picker.active_tab(), None);
        assert_eq!(picker.key(Key::Enter, NONE, Focus::Search), Reaction::Close);
        assert_eq!(picker.finish(), "🍕");
        picker.search("zzzz");
        assert_eq!(
            picker.key(Key::Enter, NONE, Focus::Search),
            Reaction::Nothing
        );
        assert_eq!(picker.empty_text(), picker.texts.no_results);
    }

    #[test]
    fn empty_search_shows_the_tab_again() {
        let mut picker = picker(&[], &[]);
        open_tab(&mut picker, 5);
        let food = first(&picker).to_owned();
        picker.search("herz");
        assert_ne!(first(&picker), food);
        picker.search(" ");
        assert_eq!(first(&picker), food);
        assert_eq!(picker.active_tab(), Some(5));
    }

    #[test]
    fn shift_collects_and_its_release_inserts() {
        let mut picker = picker(&[], &[]);
        assert_eq!(picker.shift_released(), Reaction::Ignored);
        assert_eq!(picker.key(Key::Space, SHIFT, GRID), Reaction::Refresh);
        let click = picker.click(Group::Grid, 1, Button::Left, true);
        assert_eq!(click, Reaction::Refresh);
        assert_eq!(picker.count(Group::Collected), 2);
        assert_eq!(picker.shift_released(), Reaction::Close);
        assert_eq!(picker.finish(), "😀😃");
        assert_eq!(picker.recents, ["😃", "😀"]);
    }

    #[test]
    fn without_close_on_select_only_closing_inserts() {
        let mut picker = picker(&[], &[]);
        picker.settings.close_on_select = false;
        assert_eq!(picker.key(Key::Enter, NONE, GRID), Reaction::Refresh);
        assert_eq!(picker.shift_released(), Reaction::Ignored);
        assert_eq!(picker.status(), Some(picker.texts.close_to_insert));
        assert_eq!(picker.key(Key::Escape, NONE, GRID), Reaction::Close);
        assert_eq!(picker.finish(), "😀");
    }

    #[test]
    fn backspace_takes_back_only_while_the_search_is_empty() {
        let mut picker = picker(&[], &[]);
        picker.key(Key::Enter, SHIFT, GRID);
        picker.search("a");
        for focus in [Focus::Search, GRID] {
            assert_eq!(picker.key(Key::Backspace, NONE, focus), Reaction::Ignored);
        }
        picker.search("");
        assert_eq!(
            picker.key(Key::Backspace, NONE, Focus::Search),
            Reaction::Refresh
        );
        assert_eq!(picker.key(Key::Backspace, NONE, GRID), Reaction::Nothing);
        assert_eq!(picker.finish(), "");
        assert!(picker.recents.is_empty());
    }

    #[test]
    fn status_line_shows_the_last_twelve() {
        let mut picker = picker(&[], &[]);
        for cell in 0..12 {
            picker.click(Group::Grid, cell, Button::Left, true);
        }
        assert!(!picker.has_more_collected());
        picker.click(Group::Grid, 12, Button::Left, true);
        assert!(picker.has_more_collected());
        assert_eq!(picker.count(Group::Collected), 12);
        assert_eq!(
            picker.text(Group::Collected, 0),
            picker.text(Group::Grid, 1)
        );
        assert_eq!(
            picker.text(Group::Collected, 11),
            picker.text(Group::Grid, 12)
        );
        assert_eq!(picker.text(Group::Collected, 12), None);
    }

    #[test]
    fn ctrl_arrows_switch_tabs_and_wrap_around() {
        let mut picker = picker(&["🍕"], &[]);
        assert_eq!(
            picker.key(Key::Left, CTRL, Focus::Search),
            Reaction::NewCells
        );
        assert_eq!(picker.active_tab(), Some(9));
        assert_eq!(picker.key(Key::Right, CTRL, GRID), Reaction::NewCells);
        assert_eq!(picker.active_tab(), Some(HOME_TAB));
        // Otherwise the cursor moves by words.
        picker.search("a b");
        assert_eq!(
            picker.key(Key::Right, CTRL, Focus::Search),
            Reaction::Ignored
        );
        assert_eq!(picker.key(Key::Right, CTRL, GRID), Reaction::ClearSearch);
        picker.search("");
        assert_eq!(picker.active_tab(), Some(1));
    }

    fn shown(picker: &Picker) -> Vec<&str> {
        picker.cells.iter().map(|cell| &*cell.text).collect()
    }

    #[test]
    fn recents_and_favourites_share_a_tab() {
        let mut picker = picker(&["🍕", "🍔"], &["🍔", "😀", "🍇"]);
        assert_eq!(picker.recent_cells(), Some(2));
        assert_eq!(shown(&picker), ["🍕", "🍔", "🍔", "😀", "🍇"]);

        // From a recent one, this looks for it in the favourites.
        assert_eq!(picker.key(Key::D, CTRL, Focus::Grid(1)), Reaction::Refresh);
        assert_eq!(picker.favourites, ["😀", "🍇"]);
        picker.key(Key::D, CTRL, Focus::Grid(0));
        assert_eq!(picker.favourites, ["😀", "🍇", "🍕"]);

        // Only favourites can be moved, and not out of their list.
        let mut press = |key, cell| picker.key(key, ALT, Focus::Grid(cell));
        assert_eq!(press(Key::Right, 0), Reaction::Nothing);
        assert_eq!(press(Key::Left, 2), Reaction::Nothing);
        assert_eq!(press(Key::Right, 2), Reaction::FocusCell(3));
        assert_eq!(press(Key::Right, 4), Reaction::Nothing);
        assert_eq!(picker.favourites, ["🍇", "😀", "🍕"]);

        picker.search("pizza");
        assert_eq!(picker.recent_cells(), None);
        open_tab(&mut picker, SMILEYS_TAB);
        assert_eq!(picker.recent_cells(), None);
    }

    #[test]
    fn deleting_recents_never_slips_into_the_favourites() {
        let mut picker = picker(&["🍕", "🍔", "😀"], &["🍇"]);
        let mut delete = |cell| picker.key(Key::Delete, NONE, Focus::Grid(cell));
        assert_eq!(delete(0), Reaction::Refresh);
        assert_eq!(delete(1), Reaction::FocusCell(0));
        // The favourite takes the place of the last recent one, so the focus has to leave.
        assert_eq!(delete(0), Reaction::FocusSearch);
        assert!(picker.recents.is_empty());
        assert_eq!(shown(&picker), ["🍇"]);
        assert_eq!(picker.key(Key::Delete, NONE, GRID), Reaction::FocusSearch);
        assert!(picker.favourites.is_empty());
        assert_eq!(picker.key(Key::Delete, NONE, GRID), Reaction::Nothing);
        assert_eq!(picker.recent_cells(), Some(0));
    }

    #[test]
    fn removing_the_last_favourite_never_slips_into_the_recents() {
        for (key, modifiers) in [(Key::Delete, NONE), (Key::D, CTRL)] {
            let mut picker = picker(&["🍕", "🍔"], &["🍇", "😀"]);
            let mut press = |cell| picker.key(key, modifiers, Focus::Grid(cell));
            assert_eq!(press(3), Reaction::Refresh);
            assert_eq!(press(2), Reaction::FocusSearch);
            assert!(picker.favourites.is_empty());
            assert!(picker.take_changes().config);
            assert_eq!(picker.recents, ["🍕", "🍔"]);
        }
    }

    #[test]
    fn what_looks_the_same_is_one_favourite_and_one_recent() {
        let mut picker = picker(&["👋", "🍕"], &["👋", "👋🏿"]);
        picker.click(Group::Tones, 1, Button::Left, false);
        picker.search("waving hand");
        assert_eq!(first(&picker), "👋🏻");
        picker.key(Key::D, CTRL, GRID);
        // The dark one looks different, so it stays.
        assert_eq!(picker.favourites, ["👋🏿"]);
        picker.key(Key::D, CTRL, GRID);
        assert_eq!(picker.favourites, ["👋🏿", "👋🏻"]);
        picker.key(Key::D, CTRL, GRID);
        assert_eq!(picker.favourites, ["👋🏿"]);
        picker.key(Key::Enter, NONE, GRID);
        picker.finish();
        assert_eq!(picker.recents, ["👋🏻", "🍕"]);
    }

    #[test]
    fn words_are_searched_one_by_one_only_if_nothing_else_fits() {
        let mut picker = picker(&[], &[]);
        picker.search("katze lachen");
        assert!(shown(&picker).contains(&"😺"));
        picker.search("waving hand");
        assert_eq!(shown(&picker), ["👋"]);

        // A kaomoji with this name must not hide the emojis.
        picker.search("in love");
        let emojis: Vec<_> = shown(&picker).iter().map(ToString::to_string).collect();
        assert!(emojis.iter().any(|emoji| emoji == "🥰"));
        change(&mut picker, Setting::Kaomoji, 1);
        picker.set_kaomoji(data::kaomoji::built_in());
        assert_eq!(shown(&picker)[..emojis.len()], emojis);
        assert!(shown(&picker).contains(&"(♥‿♥)"));
        picker.search("love in");
        assert!(shown(&picker).contains(&"(♥‿♥)"));
    }

    #[test]
    fn favourites_are_added_and_removed_everywhere() {
        let mut picker = picker(&[], &[]);
        // The letter alone belongs to the search.
        assert_eq!(picker.key(Key::D, NONE, GRID), Reaction::Ignored);
        assert_eq!(picker.key(Key::D, CTRL, GRID), Reaction::Refresh);
        assert_eq!(picker.status(), Some(picker.texts.favourite_added));
        assert_eq!(picker.favourites, ["😀"]);
        picker.click(Group::Grid, 0, Button::Right, false);
        assert_eq!(picker.status(), Some(picker.texts.favourite_removed));
        assert!(picker.favourites.is_empty());
        assert_eq!(picker.key(Key::Right, ALT, GRID), Reaction::Nothing);
    }

    #[test]
    fn delete_works_only_in_recents_and_favourites() {
        let mut picker = picker(&["🍕", "🍔"], &[]);
        picker.search("pizza");
        assert_eq!(picker.key(Key::Delete, NONE, GRID), Reaction::Nothing);
        picker.search("");
        let in_search = picker.key(Key::Delete, NONE, Focus::Search);
        assert_eq!(in_search, Reaction::Ignored);
        open_tab(&mut picker, SMILEYS_TAB);
        assert_eq!(picker.key(Key::Delete, NONE, GRID), Reaction::Nothing);
        assert_eq!(picker.recents, ["🍕", "🍔"]);
    }

    #[test]
    fn tone_and_gender_change_every_list_but_not_what_is_stored() {
        let mut picker = picker(&["👋", "👋🏿", "🍕"], &["🚶"]);
        picker.click(Group::Tones, 1, Button::Left, false);
        picker.click(Group::Genders, 2, Button::Left, false);
        assert_eq!(shown(&picker), ["👋🏻", "👋🏿", "🍕", "🚶🏻‍♀️"]);
        assert_eq!(picker.recents, ["👋", "👋🏿", "🍕"]);
        picker.search("waving hand");
        assert_eq!(first(&picker), "👋🏻");
        picker.search("");
        // Removes the stored one, although it looks different.
        picker.key(Key::D, CTRL, Focus::Grid(3));
        assert!(picker.favourites.is_empty());
        open_tab(&mut picker, 2);
        picker.key(Key::Enter, NONE, GRID);
        let text = picker.finish();
        assert!(text.contains('\u{1F3FB}'));
        assert_eq!(picker.recents[0], text);
    }

    #[test]
    fn recents_hold_each_emoji_once_and_keep_their_limit() {
        let mut picker = picker(&["🍕", "🍔", "😀", "4", "5", "6", "7", "8", "9"], &[]);
        open_tab(&mut picker, SMILEYS_TAB);
        picker.key(Key::Enter, SHIFT, Focus::Grid(0));
        picker.key(Key::Enter, SHIFT, Focus::Grid(1));
        picker.key(Key::Enter, SHIFT, Focus::Grid(1));
        assert_eq!(picker.finish(), "😀😃😃");
        assert_eq!(
            picker.recents,
            ["😃", "😀", "🍕", "🍔", "4", "5", "6", "7", "8"]
        );
    }

    #[test]
    fn tooltips_name_everything() {
        let picker = picker(&["👋🏿", "🍕", "unknown"], &[]);
        assert_eq!(picker.tooltip(Group::Grid, 0), Some("waving hand"));
        assert_eq!(picker.tooltip(Group::Grid, 1), Some("pizza"));
        assert_eq!(picker.tooltip(Group::Grid, 2), None);
        for group in [Group::Tabs, Group::Tones, Group::Genders, Group::Gear] {
            for index in 0..picker.count(group) {
                assert!(picker.tooltip(group, index).is_some());
            }
            assert!(picker.tooltip(group, picker.count(group)).is_none());
        }
    }

    /// Opens the settings as the window does it, and changes one of them.
    fn change(picker: &mut Picker, setting: Setting, step: i32) {
        let index = SETTINGS.iter().position(|s| *s == setting).unwrap();
        assert_eq!(picker.change_option(index, step), Reaction::Refresh);
    }

    #[test]
    fn without_direct_insertion_a_click_copies_and_closes() {
        let mut picker = picker(&[], &[]);
        change(&mut picker, Setting::InsertDirectly, 1);
        let click = picker.click(Group::Grid, 0, Button::Left, false);
        assert_eq!(click, Reaction::CopyAndClose);
        assert_eq!(picker.copied(), Some("😀"));
        // If copying fails, it stays open and says so.
        picker.copy_failed();
        assert_eq!(picker.status(), Some(picker.texts.copy_failed));
        assert_eq!(picker.finish(), "");
        assert_eq!(picker.recents, ["😀"]);
    }

    #[test]
    fn keep_open_copies_again_and_again() {
        let mut picker = picker(&[], &[]);
        change(&mut picker, Setting::InsertDirectly, 1);
        change(&mut picker, Setting::KeepOpen, 1);
        assert_eq!(picker.key(Key::Enter, NONE, GRID), Reaction::Copy);
        assert_eq!(picker.copied(), Some("😀"));
        assert_eq!(picker.status(), Some(picker.texts.copied));
        let click = picker.click(Group::Grid, 1, Button::Left, false);
        assert_eq!(click, Reaction::Copy);
        assert_eq!(picker.copied(), Some("😃"));
        assert_eq!(picker.key(Key::Escape, NONE, GRID), Reaction::Close);
        assert_eq!(picker.finish(), "");
        assert_eq!(picker.recents, ["😃", "😀"]);
        assert!(picker.take_changes().recents);
    }

    #[test]
    fn shift_inserts_whatever_the_settings_say() {
        for close_on_select in [true, false] {
            let mut picker = picker(&[], &[]);
            picker.settings.insert_directly = false;
            picker.settings.close_on_select = close_on_select;
            picker.key(Key::Enter, NONE, GRID);
            let click = picker.click(Group::Grid, 1, Button::Left, true);
            assert_eq!(click, Reaction::Refresh);
            assert_eq!(picker.status(), Some(picker.texts.release_to_insert));
            assert_eq!(picker.shift_released(), Reaction::Close);
            assert_eq!(picker.finish(), "😃");
            assert_eq!(picker.recents, ["😃", "😀"]);
        }
    }

    #[test]
    fn every_setting_can_be_changed_and_back() {
        let mut picker = picker(&[], &[]);
        let place = Position {
            screen: "DP-1".into(),
            x: 3,
            y: 4,
        };
        picker.placed(place, false);
        for (index, setting) in SETTINGS.into_iter().enumerate() {
            let before = picker.option(index).unwrap();
            assert!(!before.label.is_empty());
            change(&mut picker, setting, 1);
            assert_ne!(picker.settings, Settings::default(), "{setting:?}");
            assert!(picker.take_changes().config);
            change(&mut picker, setting, -1);
            assert_eq!(picker.settings, Settings::default(), "{setting:?}");
            assert_eq!(picker.option(index), Some(before));
        }
        assert_eq!(picker.option(SETTINGS.len()), None);
        assert_eq!(picker.change_option(SETTINGS.len(), 1), Reaction::Ignored);
    }

    #[test]
    fn position_is_saved_only_when_the_user_wants_it() {
        let place = |x| Position {
            screen: "DP-1".into(),
            x,
            y: 5,
        };
        let mut picker = picker(&[], &[]);
        picker.placed(place(1), false);
        picker.placed(place(2), true);
        assert_eq!(picker.take_changes(), Changes::default());
        assert_eq!(picker.settings.position, None);
        change(&mut picker, Setting::Position, 1);
        assert_eq!(picker.settings.position, Some(place(2)));
        assert!(picker.take_changes().config);
        // For example in the middle, because the saved screen is not there today.
        picker.placed(place(3), false);
        assert_eq!(picker.settings.position, Some(place(2)));
        assert!(!picker.take_changes().config);
        picker.placed(place(4), true);
        assert_eq!(picker.settings.position, Some(place(4)));
        assert!(picker.take_changes().config);
        change(&mut picker, Setting::Position, 1);
        assert_eq!(picker.settings.position, None);
    }

    #[test]
    fn language_changes_at_once() {
        let mut picker = picker(&[], &[]);
        picker.settings.language = Language::English;
        change(&mut picker, Setting::Language, 1);
        assert_eq!(picker.settings.language, Language::German);
        assert_eq!(picker.option(0).unwrap().label, "Hautton");
        assert_eq!(picker.tooltip(Group::Tabs, 2), Some("Menschen"));
        assert_eq!(picker.tooltip(Group::Grid, 0), Some("grinning face"));
    }

    #[test]
    fn missing_permission_is_shown() {
        let mut picker = picker(&[], &[]);
        assert_eq!(picker.status(), None);
        picker.set_insert_allowed(false);
        assert_eq!(picker.status(), Some(picker.texts.only_copied));
        picker.key(Key::Enter, SHIFT, GRID);
        assert_eq!(picker.status(), Some(picker.texts.release_to_insert));
        picker.key(Key::Backspace, NONE, GRID);
        picker.click(Group::Gear, 0, Button::Left, false);
        assert_eq!(picker.status(), None);
        assert_eq!(
            picker.option(2).unwrap().hint,
            picker.texts.insert_not_allowed
        );
        picker.set_insert_allowed(true);
        assert_eq!(picker.option(2).unwrap().hint, picker.texts.insert[1]);
        // Whoever turns it off knows what to expect.
        picker.set_insert_allowed(false);
        change(&mut picker, Setting::InsertDirectly, 1);
        picker.key(Key::Escape, NONE, GRID);
        assert_eq!(picker.status(), None);
    }

    #[test]
    fn space_goes_through_all_values_and_starts_again() {
        let mut picker = picker(&[], &[]);
        for (setting, count) in [
            (Setting::Tone, 6),
            (Setting::Gender, 3),
            (Setting::Shortcut, 2),
            (Setting::KeepOpen, 2),
            (Setting::Language, 3),
        ] {
            for _ in 1..count {
                change(&mut picker, setting, 0);
                assert_ne!(picker.settings, Settings::default(), "{setting:?}");
            }
            change(&mut picker, setting, 0);
            assert_eq!(picker.settings, Settings::default(), "{setting:?}");
        }
    }

    #[test]
    fn only_typing_leaves_the_settings() {
        let mut picker = picker(&[], &[]);
        picker.search("pizza");
        picker.click(Group::Gear, 0, Button::Left, false);
        picker.set_query("");
        assert!(picker.is_settings_open());
        picker.search("a");
        assert!(!picker.is_settings_open());
    }

    #[test]
    fn settings_open_and_close() {
        let mut picker = picker(&[], &[]);
        let gear = |picker: &mut Picker| picker.click(Group::Gear, 0, Button::Left, false);
        assert_eq!(gear(&mut picker), Reaction::Refresh);
        assert!(picker.is_settings_open());
        assert_eq!(picker.active_tab(), None);
        // The first Esc only goes back.
        assert_eq!(
            picker.key(Key::Escape, NONE, Focus::Search),
            Reaction::Refresh
        );
        assert!(!picker.is_settings_open());
        assert_eq!(
            picker.key(Key::Escape, NONE, Focus::Search),
            Reaction::Close
        );

        gear(&mut picker);
        open_tab(&mut picker, 4);
        gear(&mut picker);
        picker.search("pizza");
        assert!(picker.has_enter_target());
        gear(&mut picker);
        assert!(!picker.has_enter_target());
        assert_eq!(
            picker.key(Key::Enter, NONE, Focus::Search),
            Reaction::Nothing
        );
    }

    #[test]
    fn only_real_changes_are_reported() {
        const CONFIG: Changes = Changes {
            config: true,
            recents: false,
        };
        const RECENTS: Changes = Changes {
            config: false,
            recents: true,
        };
        let mut picker = picker(&["🍕", "🍔"], &[]);
        picker.search("a");
        picker.search("");
        picker.click(Group::Tones, 0, Button::Left, false);
        picker.click(Group::Gear, 0, Button::Left, false);
        picker.click(Group::Gear, 0, Button::Left, false);
        assert_eq!(picker.take_changes(), Changes::default());
        picker.click(Group::Tones, 1, Button::Left, false);
        assert_eq!(picker.take_changes(), CONFIG);
        picker.key(Key::D, CTRL, GRID);
        assert_eq!(picker.take_changes(), CONFIG);
        picker.key(Key::Delete, NONE, GRID);
        assert_eq!(picker.take_changes(), RECENTS);
        picker.finish();
        assert_eq!(picker.take_changes(), Changes::default());
        picker.key(Key::Enter, NONE, GRID);
        picker.finish();
        assert_eq!(picker.take_changes(), RECENTS);
    }

    #[test]
    fn keep_open_is_off_at_first_and_explains_itself() {
        let mut picker = picker(&[], &[]);
        let row = |picker: &Picker| picker.option(3).unwrap();
        assert_eq!(row(&picker).kind, OptionKind::Checkbox(false));
        assert_eq!(row(&picker).hint, picker.texts.keep_open_hints[0]);
        change(&mut picker, Setting::InsertDirectly, 1);
        assert_eq!(row(&picker).hint, picker.texts.keep_open_hints[1]);
        change(&mut picker, Setting::KeepOpen, 1);
        assert_eq!(row(&picker).kind, OptionKind::Checkbox(true));
        assert!(!picker.settings.close_on_select);
    }

    #[test]
    fn kaomoji_have_a_tab_and_come_last_in_a_search() {
        let mut picker = picker(&["(=^･ω･^=)", "👋🏿", "🍕"], &[]);
        assert_eq!(picker.count(Group::Tabs), 10);
        let kinds = (0..3).map(|i| picker.is_kaomoji(Group::Grid, i));
        assert_eq!(kinds.collect::<Vec<_>>(), [true, false, false]);

        assert!(!picker.needs_kaomoji());
        change(&mut picker, Setting::Kaomoji, 1);
        assert!(picker.needs_kaomoji());
        picker.set_kaomoji(data::kaomoji::built_in());
        assert_eq!(picker.tooltip(Group::Grid, 0), Some("happy cat"));
        assert!(picker.is_kaomoji(Group::Tabs, 10));
        open_tab(&mut picker, 10);
        assert!(picker.has_wide_rows());
        assert_eq!(picker.count(Group::Grid), data::kaomoji::built_in().len());

        picker.search("cat");
        assert!(!picker.has_wide_rows());
        assert!(!picker.cells[0].is_kaomoji);
        assert!(picker.cells.is_sorted_by_key(|cell| cell.is_kaomoji));
        picker.search("happy cat");
        let last = picker.count(Group::Grid) - 1;
        assert_eq!(picker.text(Group::Grid, last), Some("(=^･ω･^=)"));
        picker.key(Key::Enter, SHIFT, Focus::Grid(last));
        assert!(picker.is_kaomoji(Group::Collected, 0));
        assert_eq!(picker.finish(), "(=^･ω･^=)");

        picker.search("");
        assert_eq!(picker.active_tab(), Some(10));
        change(&mut picker, Setting::Kaomoji, 1);
        assert_eq!(picker.active_tab(), Some(SMILEYS_TAB));
        picker.search("no idea");
        assert_eq!(picker.count(Group::Grid), 0);
    }

    #[test]
    fn places_outside_the_grid_are_harmless() {
        let mut picker = picker(&["🍕"], &[]);
        let far = Focus::Grid(99);
        for key in [Key::Enter, Key::Space, Key::Delete] {
            assert_eq!(picker.key(key, NONE, far), Reaction::Nothing);
        }
        for group in [
            Group::Tabs,
            Group::Tones,
            Group::Genders,
            Group::Collected,
            Group::Gear,
        ] {
            let click = picker.click(group, 99, Button::Left, false);
            assert_eq!(click, Reaction::Ignored);
        }
        assert_eq!(picker.key(Key::Right, ALT, far), Reaction::Nothing);
        assert_eq!(picker.key(Key::D, CTRL, far), Reaction::Nothing);
    }
}
