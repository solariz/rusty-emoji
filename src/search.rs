//! Finds emojis by name and search term.

use std::collections::HashSet;

use crate::data::Emoji;

/// How well an emoji fits the query. The order of the variants is the order of the results, and the
/// number is the position of the search term, because the most important terms come first.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    WholeName,
    WholeTerm(usize),
    NameStart,
    WordStart,
    InName,
    InTerm(usize),
}

/// Lowercase texts of one emoji.
struct Entry {
    /// Position in the list the index was made from.
    emoji: usize,
    name: String,
    terms: String,
}

impl Entry {
    fn rank(&self, query: &str) -> Option<Rank> {
        if self.name == query {
            return Some(Rank::WholeName);
        }
        let mut in_term = None;
        for (i, term) in self.terms.split('|').enumerate() {
            if term == query {
                return Some(Rank::WholeTerm(i));
            }
            if in_term.is_none() && term.contains(query) {
                in_term = Some(Rank::InTerm(i));
            }
        }
        if self.name.starts_with(query) {
            Some(Rank::NameStart)
        } else if !self.name.contains(query) {
            in_term
        } else if words(&self.name).any(|word| word.starts_with(query)) {
            Some(Rank::WordStart)
        } else {
            Some(Rank::InName)
        }
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
}

pub struct Index {
    entries: Vec<Entry>,
}

impl Index {
    /// An emoji that is in the list twice is found only at its first place.
    pub fn new(emojis: &[Emoji]) -> Self {
        let mut seen = HashSet::with_capacity(emojis.len());
        let entries = emojis
            .iter()
            .enumerate()
            .filter(|(_, emoji)| seen.insert(emoji.text))
            .map(|(i, emoji)| Entry {
                emoji: i,
                name: emoji.name.to_lowercase(),
                terms: emoji.terms().to_lowercase(),
            })
            .collect();
        Self { entries }
    }

    /// For things that have only a name.
    pub fn from_names<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let entries = names.enumerate().map(|(i, name)| Entry {
            emoji: i,
            name: name.to_lowercase(),
            terms: String::new(),
        });
        Self {
            entries: entries.collect(),
        }
    }

    /// Positions in the list the index was made from, best first. Nothing for an empty query.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<_> = self
            .entries
            .iter()
            .filter_map(|entry| Some((entry.rank(&query)?, entry.emoji)))
            .collect();
        // Positions are unique and ascending, so equal ranks keep the order of the list.
        found.sort_unstable();
        found.into_iter().map(|(_, emoji)| emoji).collect()
    }

    /// The same, but if the query has several words and finds nothing as a whole, each word counts on
    /// its own.
    pub fn search_or_words(&self, query: &str) -> Vec<usize> {
        let found = self.search(query);
        if found.is_empty() {
            self.search_words(query)
        } else {
            found
        }
    }

    /// What fits each of several words. The word that fits worst decides the order.
    fn search_words(&self, query: &str) -> Vec<usize> {
        let query = query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        if words.len() < 2 {
            return Vec::new();
        }
        let rank = |entry: &Entry| {
            let mut worst = Rank::WholeName;
            for word in &words {
                worst = worst.max(entry.rank(word)?);
            }
            Some((worst, entry.emoji))
        };
        let mut found: Vec<_> = self.entries.iter().filter_map(rank).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, emoji)| emoji).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    fn find(query: &str) -> Vec<&'static str> {
        let emojis = data::load();
        let found = Index::new(&emojis).search(query);
        found.into_iter().map(|i| emojis[i].text).collect()
    }

    #[test]
    fn results_match_the_fixture() {
        let emojis = data::load();
        let index = Index::new(&emojis);
        let mut queries = 0;
        for line in include_str!("../tests/fixtures/search.tsv").lines() {
            if line.starts_with('#') {
                continue;
            }
            let mut columns = line.split('\t');
            let query = columns.next().unwrap();
            let expected: Vec<_> = columns.collect();
            let got: Vec<_> = index
                .search(query)
                .into_iter()
                .map(|i| emojis[i].text)
                .collect();
            assert_eq!(got, expected, "query {query:?}");
            queries += 1;
        }
        assert_eq!(queries, 42);
    }

    #[test]
    fn query_is_trimmed_and_lowercased() {
        assert_eq!(find("  HERZ "), find("herz"));
        assert_eq!(find("Hände"), find("hände"));
        assert!(!find("hände").is_empty());
    }

    #[test]
    fn names_alone_are_ranked_too() {
        let index = Index::from_names(["table cat", "Cat", "scatter", "dog"].into_iter());
        assert_eq!(index.search("cat"), [1, 0, 2]);
    }

    #[test]
    fn several_words_may_come_in_any_order() {
        let emojis = data::load();
        let index = Index::new(&emojis);
        let find = |query| -> Vec<_> {
            let found = index.search_words(query).into_iter();
            found.map(|i| emojis[i].text).collect()
        };
        assert!(index.search("happy smile").is_empty());
        assert!(find("happy smile").contains(&"😀"));
        assert_eq!(find("happy smile"), find(" Smile  HAPPY "));
        // Also in both languages at once.
        assert!(find("katze lachen").contains(&"😺"));
        assert!(find("happy zzzz").is_empty());
        // One word alone is the business of the normal search.
        assert!(find("happy").is_empty());
        assert!(find(" ").is_empty());
    }

    #[test]
    fn empty_query_finds_nothing() {
        assert!(find("").is_empty());
        assert!(find("   ").is_empty());
    }

    #[test]
    fn separators_of_the_data_never_match() {
        assert!(find("|").is_empty());
        assert!(find("lachen|happy").is_empty());
        assert!(find("\t").is_empty());
    }

    #[test]
    fn emojis_in_two_categories_appear_once() {
        for (query, emoji) in [
            ("heart hands", "🫶"),
            ("fireworks", "🎆"),
            ("sparkler", "🎇"),
            ("moon viewing ceremony", "🎑"),
        ] {
            let found = find(query);
            assert_eq!(found.iter().filter(|e| **e == emoji).count(), 1, "{query}");
        }
    }
}
