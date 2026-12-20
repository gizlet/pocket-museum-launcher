//! Series identity comes from complete names and explicit installment boundaries.
//! Preserve the original script here so homophones never share a series by accident.

use std::collections::HashMap;

use super::ROMAN;

/// A localized title can also occur without its original name on older packages.
/// Only resolve such a title when all bilingual records agree on its meaning.
#[derive(Default)]
pub(super) struct Aliases(HashMap<String, Option<String>>);

impl Aliases {
    pub(super) fn register(&mut self, title: &str, subtitle: &str, id: &str) -> String {
        let local = base(title);
        let original = base(subtitle);
        if original.is_empty() {
            return if local.is_empty() {
                format!("#{id}")
            } else {
                local
            };
        }
        if !local.is_empty() && local != original {
            self.0
                .entry(local)
                .and_modify(|target| {
                    if target.as_ref() != Some(&original) {
                        *target = None;
                    }
                })
                .or_insert_with(|| Some(original.clone()));
        }
        original
    }

    pub(super) fn resolve(&self, key: &mut String) {
        if let Some(Some(original)) = self.0.get(key) {
            key.clone_from(original);
        }
    }
}

fn region(tag: &str) -> bool {
    const TAGS: &[&str] = &[
        "u",
        "j",
        "e",
        "w",
        "us",
        "usa",
        "jp",
        "japan",
        "eu",
        "europe",
        "world",
        "china",
        "taiwan",
        "korea",
        "australia",
        "cn",
        "tw",
        "kr",
        "uk",
        "en",
        "ja",
        "zh",
        "zh-cn",
        "zh-tw",
        "fr",
        "de",
        "es",
        "it",
        "ko",
        "english",
        "japanese",
        "chinese",
        "日版",
        "美版",
        "欧版",
        "中文版",
        "中文",
        "汉化",
        "汉化版",
        "繁中",
        "简中",
        "汉化中文版",
        "简体中文",
        "繁体中文",
        "繁體中文",
        "漢化版",
    ];
    TAGS.contains(&tag.trim())
}

fn strip_tags(mut name: &str) -> &str {
    while let Some(end) = name.strip_suffix([')', ']', '】']) {
        let Some((before, tag)) = end.rsplit_once(['(', '[', '【']) else {
            break;
        };
        let revision = tag
            .strip_prefix("rev ")
            .is_some_and(|r| r.len() == 1 && r.is_ascii());
        if !revision && !tag.split([',', '/']).all(region) {
            break;
        }
        name = before.trim_end();
    }
    for suffix in [
        "简体中文版",
        "繁体中文版",
        "繁體中文版",
        "汉化版",
        "漢化版",
        "中文版",
        "日版",
        "美版",
        "欧版",
    ] {
        if let Some(bare) = name.strip_suffix(suffix) {
            return bare.trim_end();
        }
    }
    name
}

fn installment(name: &str) -> Option<&str> {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if stem.len() != name.len() {
        // Leave dates, hardware numbers and numeric titles intact.
        let number = &name[stem.len()..];
        if number.len() <= 2 && matches!(number.parse::<u8>(), Ok(1..=20)) {
            return Some(stem.trim_end());
        }
    }
    // Han and Roman numerals are often printed together without a space.
    let stem = name.trim_end_matches(['i', 'v', 'x']);
    if (stem.ends_with(' ') || stem.ends_with(super::han)) && ROMAN.contains(&&name[stem.len()..]) {
        return Some(stem.trim_end());
    }
    if let Some(bare) = name.strip_suffix('代') {
        return bare
            .strip_suffix(['一', '二', '三', '四', '五', '六', '七', '八', '九', '十'])
            .map(str::trim_end);
    }
    None
}

fn words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            out.push(c);
            gap = false;
        } else if !matches!(c, '\'' | '’') {
            gap = true;
        }
    }
    out
}

fn base(name: &str) -> String {
    let name = strip_tags(name.trim());
    let head = name.split([':', '—', '–']).next().unwrap_or_default();
    let head = head.split(" - ").next().unwrap_or_default();
    let root = words(head);
    if let Some(stem) = installment(&root)
        && stem.chars().filter(|c| c.is_alphabetic()).count() >= 2
    {
        return stem.to_owned();
    }
    // All-letter headings like "Star: Dawn" are too ambiguous to merge by
    // their first word. An explicit number still identifies "Star - 2".
    if head != name && !root.contains(' ') && root.chars().filter(|&c| super::han(c)).count() < 3 {
        let full = words(name);
        if installment(&full) == Some(&root) {
            return root;
        }
        return full;
    }
    root
}
