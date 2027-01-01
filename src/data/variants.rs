//! Skin tone and gender.

use std::borrow::Cow;

use super::{Emoji, GenderForm};

const JOINER: char = '\u{200D}';
/// Asks for the coloured form of a character. A skin tone does that too and takes its place.
const COLOURED: char = '\u{FE0F}';
const PERSON: char = '🧑';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Default,
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

impl Tone {
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::Light,
        Self::MediumLight,
        Self::Medium,
        Self::MediumDark,
        Self::Dark,
    ];

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::Light => "light",
            Self::MediumLight => "medium-light",
            Self::Medium => "medium",
            Self::MediumDark => "medium-dark",
            Self::Dark => "dark",
        }
    }

    fn modifier(self) -> Option<char> {
        match self {
            Self::Default => None,
            Self::Light => Some('\u{1F3FB}'),
            Self::MediumLight => Some('\u{1F3FC}'),
            Self::Medium => Some('\u{1F3FD}'),
            Self::MediumDark => Some('\u{1F3FE}'),
            Self::Dark => Some('\u{1F3FF}'),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gender {
    #[default]
    Neutral,
    Male,
    Female,
}

impl Gender {
    pub const ALL: [Self; 3] = [Self::Neutral, Self::Male, Self::Female];

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Self::Neutral => "",
            Self::Male => "male",
            Self::Female => "female",
        }
    }

    /// The sign that follows a person, and the person that stands in for 🧑.
    fn forms(self) -> Option<(char, char)> {
        match self {
            Self::Neutral => None,
            Self::Male => Some(('♂', '👨')),
            Self::Female => Some(('♀', '👩')),
        }
    }
}

/// Whether the text has a part that only emoji variants have. Much faster than comparing it with all of
/// them.
pub fn looks_like_variant(text: &str) -> bool {
    text.contains(|c| matches!(c, JOINER | COLOURED | '\u{1F3FB}'..='\u{1F3FF}'))
}

impl Emoji {
    /// This emoji with a skin tone and a gender, as far as it takes them.
    pub fn variant(&self, tone: Tone, gender: Gender) -> Cow<'static, str> {
        let tone = tone.modifier().filter(|_| self.takes_tone);
        let (sign, person) = match (self.gender_form, gender.forms()) {
            (GenderForm::Sign, Some((sign, _))) => (Some(sign), None),
            (GenderForm::Person, Some((_, person))) => (None, Some(person)),
            _ => (None, None),
        };
        if tone.is_none() && sign.is_none() && person.is_none() {
            return Cow::Borrowed(self.text);
        }

        // Both belong to the first person. What follows, such as a tool or a direction, stays.
        let (first, rest) = self
            .text
            .split_at(self.text.find(JOINER).unwrap_or(self.text.len()));
        // Room for the longest additions: tone, joiner, sign and colour mark.
        let mut out = String::with_capacity(self.text.len() + 16);
        match (person, first.strip_prefix(PERSON)) {
            (Some(person), Some(after)) => {
                out.push(person);
                out.push_str(after);
            }
            _ => out.push_str(first),
        }
        if let Some(tone) = tone {
            if out.ends_with(COLOURED) {
                out.pop();
            }
            out.push(tone);
        }
        if let Some(sign) = sign {
            out.extend([JOINER, sign, COLOURED]);
        }
        out.push_str(rest);
        Cow::Owned(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::load;
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn variants_match_the_fixture() {
        let emojis: HashMap<_, _> = load().into_iter().map(|e| (e.text, e)).collect();
        let mut covered = HashSet::new();
        let mut cases = 0;
        for line in include_str!("../../tests/fixtures/modifiers.tsv").lines() {
            if line.starts_with('#') {
                continue;
            }
            let columns: Vec<_> = line.split('\t').collect();
            let [text, tone, sign, expected] = columns[..] else {
                panic!("bad row: {line}");
            };
            let tone = Tone::ALL
                .into_iter()
                .find(|t| t.modifier().map(String::from).unwrap_or_default() == tone)
                .unwrap();
            let gender = match sign {
                "" => Gender::Neutral,
                s if s.contains('♂') => Gender::Male,
                s if s.contains('♀') => Gender::Female,
                _ => panic!("bad row: {line}"),
            };
            let got = emojis[text].variant(tone, gender);
            assert_eq!(got, expected, "{text} {tone:?} {gender:?}");
            covered.insert(text);
            cases += 1;
        }
        assert_eq!(cases, covered.len() * Tone::ALL.len() * Gender::ALL.len());

        // Everything the fixture leaves out must never change.
        for (text, emoji) in emojis.iter().filter(|(text, _)| !covered.contains(*text)) {
            for tone in Tone::ALL {
                for gender in Gender::ALL {
                    assert_eq!(emoji.variant(tone, gender), *text);
                }
            }
        }
    }
}
