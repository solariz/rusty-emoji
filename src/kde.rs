//! Reads KDE's accent colour and font from its settings.

use std::path::Path;
use std::{fs, str};

use crate::log::{self, log};

/// Used when KDE has no colour for us, or when the user wants the built-in one.
pub const DEFAULT_ACCENT: u32 = 0x52_94_e2;
/// KDE leaves its default font out of the file.
const DEFAULT_FONT: &str = "Noto Sans";

pub struct Look {
    /// `0xRRGGBB`
    pub accent: u32,
    pub font: String,
}

impl Look {
    pub fn load(file: Option<&Path>) -> Self {
        let data = file.and_then(|file| fs::read(file).ok());
        if let Some(file) = file {
            let found = if data.is_some() {
                "read"
            } else {
                "not readable"
            };
            log!("{}: {found}", log::short(file));
        }
        let look = Self::from_settings(&String::from_utf8_lossy(&data.unwrap_or_default()));
        log!("accent #{:06x}, font {}", look.accent, look.font);
        look
    }

    fn from_settings(settings: &str) -> Self {
        let color = |group, key| parse_color(find(settings, group, key)?);
        Self {
            accent: color("General", "AccentColor")
                .or_else(|| color("Colors:Selection", "BackgroundNormal"))
                .unwrap_or(DEFAULT_ACCENT),
            font: find(settings, "General", "font")
                .and_then(|font| font.split(',').next())
                .map(str::trim)
                .filter(|family| !family.is_empty())
                .unwrap_or(DEFAULT_FONT)
                .to_owned(),
        }
    }
}

fn find<'a>(settings: &'a str, group: &str, key: &str) -> Option<&'a str> {
    let header = |line: &str| {
        let name = line.trim().strip_prefix('[')?.strip_suffix(']')?;
        Some(name == group)
    };
    let mut in_group = false;
    for line in settings.lines() {
        if let Some(is_ours) = header(line) {
            in_group = is_ours;
        } else if in_group
            && let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            return Some(value.trim());
        }
    }
    None
}

/// `r,g,b` or `r,g,b,a`
fn parse_color(value: &str) -> Option<u32> {
    let mut parts = value.split(',').map(|part| part.trim().parse::<u8>().ok());
    let [r, g, b] = [parts.next()??, parts.next()??, parts.next()??];
    Some(u32::from_be_bytes([0, r, g, b]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_comes_before_the_selection_colour() {
        let selection = "[Colors:Selection]\nBackgroundNormal=247,159,82\n";
        assert_eq!(Look::from_settings(selection).accent, 0xf7_9f_52);
        let both = format!("{selection}\n[General]\nAccentColor=1,2,3,255\n");
        assert_eq!(Look::from_settings(&both).accent, 0x01_02_03);
    }

    #[test]
    fn groups_and_names_are_exact() {
        let other = "AccentColor=1,1,1\n[general]\nAccentColor=2,2,2\n[General][x]\n\
                     AccentColor=3,3,3\n[General]\naccentcolor=4,4,4\n";
        assert_eq!(Look::from_settings(other).accent, DEFAULT_ACCENT);
    }

    #[test]
    fn nonsense_is_ignored() {
        for value in ["", "1,2", "300,0,0", "a,b,c", "-1,0,0"] {
            let settings = format!("[General]\nAccentColor={value}\nfont=\n");
            let look = Look::from_settings(&settings);
            assert_eq!(look.accent, DEFAULT_ACCENT, "{value}");
            assert_eq!(look.font, DEFAULT_FONT);
        }
        assert_eq!(Look::load(None).accent, DEFAULT_ACCENT);
    }

    #[test]
    fn font_is_only_the_family() {
        let settings = "[General]\nfont=Fira Sans,10,-1,5,400,0,0\n";
        assert_eq!(Look::from_settings(settings).font, "Fira Sans");
    }
}
