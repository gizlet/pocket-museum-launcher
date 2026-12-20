//! Unmodified GZPY v1 data from gizlet/os at a645a1fd293656ea5d340ba09989d7a0cf7cae65,
//! launcher/assets/pinyin.bin. Unicode Unihan kMandarin, kXHC1983 and kHanyuPinyin.
//! Copyright © 2015-2024 Unicode, Inc. See UNICODE-LICENSE.txt (Unicode-3.0).

use std::sync::LazyLock;

const FIRST: usize = 0x4e00;
const COUNT: usize = 0xa000 - FIRST;
const DATA: &[u8] = include_bytes!("pinyin.bin");

struct Table {
    syllables: Vec<&'static str>,
    characters: &'static [u8],
    alternatives: &'static [u8],
}

fn word(bytes: &[u8]) -> usize {
    u16::from_le_bytes([bytes[0], bytes[1]]) as usize
}

// Only the short list of syllables needs unpacking. Both ID arrays stay in rodata.
static TABLE: LazyLock<Table> = LazyLock::new(|| {
    assert_eq!(&DATA[..6], b"GZPY\x01\x00");
    let mut rest = &DATA[12..];
    let syllables = (0..word(&DATA[6..]))
        .map(|_| {
            let (value, tail) = rest[1..].split_at(rest[0] as usize);
            rest = tail;
            str::from_utf8(value).expect("embedded pinyin syllable")
        })
        .collect();
    let (characters, alternatives) = rest.split_at(COUNT * 2);
    Table {
        syllables,
        characters,
        alternatives,
    }
});

impl Table {
    fn ids(&self, ch: char) -> &'static [u8] {
        let offset = (ch as usize - FIRST) * 2;
        let slot = &self.characters[offset..offset + 2];
        match word(slot) {
            0xffff => &[],
            0..0x8000 => slot,
            tag => {
                let list = &self.alternatives[2 * (tag & 0x7fff)..];
                &list[2..2 + 2 * word(list)]
            }
        }
    }
}

pub(super) enum Sound {
    Literal(u8),
    Han(&'static [u8]),
}

/// Append the primary initials and return the full spelling. A zero literal
/// separates names and stops phonetic matches at unknown characters.
pub(super) fn spell(name: &str, initials: &mut String, sounds: &mut Vec<Sound>) -> String {
    let table = &*TABLE;
    let mut key = String::with_capacity(name.len());
    if !sounds.is_empty() {
        sounds.push(Sound::Literal(0));
    }
    for ch in name.chars() {
        if super::han(ch) {
            let ids = table.ids(ch);
            if !ids.is_empty() {
                let primary = table.syllables[word(ids)];
                initials.push(primary.as_bytes()[0] as char);
                key.push_str(primary);
                sounds.push(Sound::Han(ids));
                continue;
            }
        }
        initials.push(ch);
        key.push(ch);
        sounds.push(Sound::Literal(if ch.is_ascii() { ch as u8 } else { 0 }));
    }
    key
}

/// Bit i means that the previous character could end at byte i of the query.
/// Start at any syllable and advance by an initial or a whole reading. This
/// handles consecutive polyphones without building their Cartesian product.
/// The 64-bit limit applies only to this fallback. The controller allows 18.
pub(super) fn matches(sounds: &[Sound], query: &str) -> bool {
    if sounds.is_empty() || query.is_empty() || query.len() > 64 || !query.is_ascii() {
        return false;
    }
    let table = &*TABLE;
    let mut active = 1u64;
    for sound in sounds {
        let mut next = 1u64;
        while active != 0 {
            let i = active.trailing_zeros() as usize;
            active &= active - 1;
            let tail = &query.as_bytes()[i..];
            match sound {
                Sound::Literal(letter) => {
                    if *letter == tail[0] {
                        if tail.len() == 1 {
                            return true;
                        }
                        next |= 1 << (i + 1);
                    }
                }
                Sound::Han(ids) => {
                    for id in ids.as_chunks::<2>().0 {
                        let syllable = table.syllables[word(id)].as_bytes();
                        if syllable[0] != tail[0] {
                            continue;
                        }
                        if syllable.starts_with(tail) {
                            return true;
                        }
                        next |= 1 << (i + 1);
                        if tail.starts_with(syllable) {
                            next |= 1 << (i + syllable.len());
                        }
                    }
                }
            }
        }
        active = next;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_reading_points_to_an_ascii_syllable() {
        let mut mapped = 0;
        for c in '\u{4e00}'..='\u{9fff}' {
            let ids = TABLE.ids(c);
            mapped += usize::from(!ids.is_empty());
            for id in ids.as_chunks::<2>().0 {
                let text = TABLE.syllables[word(id)];
                assert!(!text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase()));
            }
        }
        assert_eq!(mapped, 20_924);
    }
}
