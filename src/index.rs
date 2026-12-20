//! One immutable search index per catalog. Indices always refer to the input slice,
//! even when a hall or search result has been sorted or filtered.

mod pinyin;
mod series;

use crate::catalog::Game;
use std::collections::HashMap;

pub struct Index {
    entries: Vec<Entry>,
}

struct Entry {
    title: String,
    series: String,
    related: usize,
    terms: String,
    sounds: Vec<pinyin::Sound>,
}

impl Index {
    pub fn new(games: &[Game]) -> Self {
        let mut aliases = series::Aliases::default();
        let mut entries = Vec::with_capacity(games.len());
        for game in games {
            let title = fold(&game.title);
            let subtitle = fold(&game.subtitle);
            let series = aliases.register(&title, &subtitle, &game.id);
            let mut sounds = Vec::new();
            let mut terms = String::with_capacity(title.len() + subtitle.len() + game.id.len());
            let title_key = index_name(&title, &mut terms, &mut sounds);
            if !subtitle.is_empty() && subtitle != title {
                index_name(&subtitle, &mut terms, &mut sounds);
            }
            // Search the package slug without matching a shared reverse-DNS prefix.
            let slug = game.id.rsplit(['.', ':', '/']).next().unwrap_or_default();
            terms.push('\0');
            terms.extend(
                slug.chars()
                    .filter(char::is_ascii_alphanumeric)
                    .map(|c| c.to_ascii_lowercase()),
            );
            entries.push(Entry {
                title: title_key,
                series,
                related: 0,
                terms,
                sounds,
            });
        }

        let mut counts = HashMap::new();
        for (entry, game) in entries.iter_mut().zip(games) {
            if game.subtitle.is_empty() {
                aliases.resolve(&mut entry.series);
            }
            *counts.entry(entry.series.clone()).or_insert(0) += 1;
        }
        for entry in &mut entries {
            entry.related = counts[&entry.series];
        }
        Self { entries }
    }

    /// Empty input keeps the whole catalog. Normal controller queries never allocate.
    pub fn matches(&self, idx: usize, query: &str) -> bool {
        let Some(entry) = self.entries.get(idx) else {
            return false;
        };
        if query.is_empty() {
            return true;
        }
        if !query.is_ascii() && query.chars().all(han) {
            return entry.terms.contains(query);
        }
        let mut buffer = [0; 64];
        let owned;
        let needle =
            if query.len() <= buffer.len() && query.bytes().all(|b| b.is_ascii_alphanumeric()) {
                let part = &mut buffer[..query.len()];
                part.copy_from_slice(query.as_bytes());
                part.make_ascii_lowercase();
                str::from_utf8(part).expect("alphanumeric ASCII")
            } else {
                owned = compact(&fold(query));
                if owned.is_empty() {
                    return false;
                }
                &owned
            };
        entry.terms.contains(needle) || pinyin::matches(&entry.sounds, needle)
    }

    /// Compact lowercase display name, using the primary Mandarin reading for Han.
    pub fn title(&self, idx: usize) -> &str {
        &self.entries[idx].title
    }

    pub fn series(&self, idx: usize) -> &str {
        &self.entries[idx].series
    }

    /// A–Z, 0–9 or `#` for titles with no indexable first character.
    pub fn initial(&self, idx: usize) -> char {
        self.title(idx)
            .chars()
            .next()
            .filter(char::is_ascii_alphanumeric)
            .map_or('#', |c| c.to_ascii_uppercase())
    }

    /// Count across the entire catalog, including this game.
    pub fn related(&self, idx: usize) -> usize {
        self.entries[idx].related
    }
}

fn han(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn index_name(name: &str, terms: &mut String, sounds: &mut Vec<pinyin::Sound>) -> String {
    let literal = compact(name);
    if !terms.is_empty() {
        terms.push('\0');
    }
    terms.push_str(&literal);
    if !literal.contains(han) {
        return literal;
    }
    terms.push('\0');
    let key = pinyin::spell(&literal, terms, sounds);
    if key != literal {
        terms.push('\0');
        terms.push_str(&key);
    }
    key
}

const ROMAN: [&str; 12] = [
    "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii",
];

/// Common Latin accents, full-width ASCII and typographic Roman numerals can
/// all be entered with the controller alphabet. Keep punctuation for series parsing.
fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            '！'..='～' => (c as u32 - 0xfee0) as u8 as char,
            'ⅰ'..='ⅻ' => {
                out.push(' ');
                out.push_str(ROMAN[c as usize - 'ⅰ' as usize]);
                out.push(' ');
                continue;
            }
            'à'..='å' | 'ā' | 'ǎ' => 'a',
            'ç' => 'c',
            'è'..='ë' | 'ē' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'ǐ' => 'i',
            'ñ' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ǒ' => 'o',
            'ù'..='ü' | 'ū' | 'ǔ' => 'u',
            'ý' | 'ÿ' => 'y',
            '\u{300}'..='\u{36f}' => continue,
            _ => c,
        };
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests;
