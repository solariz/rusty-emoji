//! The emoji list with names and search terms.

pub mod kaomoji;
pub mod variants;

use std::borrow::Cow;
use std::collections::HashSet;

use crate::hash::hash;
use variants::{Gender, Tone};

/// The rows of `data/emoji.tsv`. The notice of its author is in every download, as a file of its own.
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/emoji.tsv"));

/// Changes whenever the list changes.
pub const LIST_HASH: u64 = hash(SOURCE.as_bytes());

/// In tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Smileys,
    People,
    Animals,
    Food,
    Travel,
    Activities,
    Objects,
    Symbols,
    Flags,
}

impl Category {
    fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "smileys" => Self::Smileys,
            "people" => Self::People,
            "animals" => Self::Animals,
            "food" => Self::Food,
            "travel" => Self::Travel,
            "activities" => Self::Activities,
            "objects" => Self::Objects,
            "symbols" => Self::Symbols,
            "flags" => Self::Flags,
            _ => return None,
        })
    }
}

/// How an emoji shows a gender.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GenderForm {
    None,
    /// A sign follows the person: 🚶 and 🚶‍♀️
    Sign,
    /// The person itself changes: 🧑‍🚀 and 👩‍🚀
    Person,
}

#[derive(Clone, Copy, Debug)]
pub struct Emoji {
    pub category: Category,
    pub text: &'static str,
    /// English
    pub name: &'static str,
    terms: &'static str,
    takes_tone: bool,
    gender_form: GenderForm,
}

impl Emoji {
    fn parse(line: &'static str) -> Option<Self> {
        let mut columns = line.split('\t');
        let category = Category::from_key(columns.next()?)?;
        let text = columns.next()?;
        let name = columns.next()?;
        let flags = columns.next()?;
        let terms = columns.next()?;
        Some(Self {
            category,
            text,
            name,
            terms,
            takes_tone: flags.contains('t'),
            gender_form: if flags.contains('s') {
                GenderForm::Person
            } else if flags.contains('g') {
                GenderForm::Sign
            } else {
                GenderForm::None
            },
        })
    }

    /// Every look this emoji can have, also the same one several times.
    pub fn variants(&self) -> impl Iterator<Item = Cow<'static, str>> {
        Tone::ALL.into_iter().flat_map(move |tone| {
            let genders = Gender::ALL.into_iter();
            genders.map(move |gender| self.variant(tone, gender))
        })
    }

    /// English and German search terms, the most important first, separated by `|`.
    pub fn terms(&self) -> &'static str {
        self.terms
    }
}

/// All emojis in display order. A few appear in two categories.
pub fn load() -> Vec<Emoji> {
    SOURCE.lines().filter_map(Emoji::parse).collect()
}

/// Everything that can appear in the grid, each text once: first the emojis as they are, then those
/// with a skin tone or a gender.
pub fn all_texts(emojis: &[Emoji]) -> Vec<Cow<'static, str>> {
    let variants = emojis.iter().flat_map(Emoji::variants);
    let mut seen = HashSet::new();
    emojis
        .iter()
        .map(|emoji| Cow::Borrowed(emoji.text))
        .chain(variants)
        .filter(|text| seen.insert(text.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_loads() {
        let emojis = load();
        assert_eq!(emojis.len(), SOURCE.lines().count());
        assert_eq!(emojis.len(), 1756);
        let different: HashSet<_> = emojis.iter().map(|e| e.text).collect();
        assert_eq!(different.len(), 1752);
        assert!(
            emojis
                .iter()
                .all(|e| !e.text.is_empty() && !e.name.is_empty())
        );
    }

    #[test]
    fn all_texts_are_different_and_have_different_hashes() {
        let texts = all_texts(&load());
        assert_eq!(texts.len(), 1752 + 1777);
        let hashes: HashSet<_> = texts.iter().map(|t| hash(t.as_bytes())).collect();
        assert_eq!(hashes.len(), texts.len());
    }

    #[test]
    fn categories_are_in_tab_order() {
        let mut categories: Vec<_> = load().iter().map(|e| e.category).collect();
        assert!(categories.is_sorted());
        categories.dedup();
        assert_eq!(categories.len(), 9);
    }

    #[test]
    fn the_file_keeps_its_notice() {
        // `packaging/licences.py` takes it from there.
        let file = include_str!("../../data/emoji.tsv");
        assert!(file.contains("Copyright (c) 2026 Kevin Fischer"));
        assert!(file.contains("Permission is hereby granted"));
        assert!(file.contains("https://github.com/jockel09/emoji-picker"));
        assert!(!SOURCE.contains("Copyright"));
    }
}
