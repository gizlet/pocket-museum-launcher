//! Per-profile collection book. Only completed sessions with a matching
//! handoff count. Nothing here opens a game's save directory.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub sessions: u32,
    pub seconds: u64,
    pub last: u64,
    pub starred: u64,
    /// Last eight observed durations for the miniature session chart.
    pub recent: [u32; 8],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    notes: BTreeMap<String, Note>,
    pub pending: Option<String>,
}
impl Journal {
    pub fn sample(&mut self, id: &str, variant: usize) {
        debug_assert!(id.starts_with("tour:"));
        let mut recent = [1240, 2531, 495, 1730, 1110, 721, 2980, 1636];
        recent.rotate_left(variant % 8);
        self.notes.insert(
            id.into(),
            Note {
                sessions: 8,
                seconds: recent.iter().map(|&s| u64::from(s)).sum(),
                last: 1_797_654_600 - 86400 * variant as u64,
                starred: if variant == 0 { 0 } else { 1_793_964_600 },
                recent,
            },
        );
    }
    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.get(id)
    }
    pub fn star(&mut self, id: &str, added: bool) {
        if added {
            self.notes.entry(id.to_owned()).or_default().starred = now();
        } else if let Some(note) = self.notes.get_mut(id) {
            note.starred = 0;
            if note.sessions == 0 {
                self.notes.remove(id);
            }
        }
    }
    /// Consume exactly once, including on a failed launch. Never count a
    /// refresh of a host greeting or an unrelated app returning to Home.
    pub fn finish(&mut self, play: Option<(&str, u64)>, at: u64) -> bool {
        let pending = self.pending.take();
        let Some((id, elapsed)) = play else {
            return false;
        };
        if pending.as_deref() != Some(id)
            || elapsed == 0
            || elapsed > u32::MAX as u64
            || id.starts_with("tour:")
        {
            return false;
        }
        let note = self.notes.entry(id.to_owned()).or_default();
        note.sessions = note.sessions.saturating_add(1);
        note.seconds = note.seconds.saturating_add(elapsed);
        note.last = at;
        note.recent.rotate_left(1);
        note.recent[7] = elapsed as u32;
        true
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn local(seconds: u64) -> Option<libc::tm> {
    if !(1..=253_402_300_799).contains(&seconds) {
        return None;
    }
    let t = seconds as libc::time_t;
    let mut out = std::mem::MaybeUninit::uninit();
    // SAFETY: localtime_r writes the caller-owned tm and reports errors via null.
    unsafe {
        if libc::localtime_r(&t, out.as_mut_ptr()).is_null() {
            return None;
        }
        Some(out.assume_init())
    }
}
pub fn date(seconds: u64) -> String {
    local(seconds).map_or_else(
        || "—".into(),
        |d| {
            format!(
                "{:04}.{:02}.{:02}",
                d.tm_year + 1900,
                d.tm_mon + 1,
                d.tm_mday
            )
        },
    )
}
pub fn clock(seconds: u64, full: bool) -> String {
    let Some(d) = local(seconds) else {
        return String::new();
    };
    if full {
        format!("{:02}:{:02}", d.tm_hour, d.tm_min)
    } else {
        format!(
            "{}:{:02}{}",
            (d.tm_hour + 11) % 12 + 1,
            d.tm_min,
            if d.tm_hour < 12 { "a" } else { "p" }
        )
    }
}
pub fn duration(secs: u64, zh: bool) -> String {
    match (secs, zh) {
        (0, _) => "—".into(),
        (1..60, true) => format!("{secs} 秒"),
        (1..60, false) => format!("{secs}s"),
        (60..3600, true) => format!("{} 分", secs / 60),
        (60..3600, false) => format!("{}m", secs / 60),
        (_, true) => format!("{} 时 {:02} 分", secs / 3600, secs / 60 % 60),
        (_, false) => format!("{}h {:02}m", secs / 3600, secs / 60 % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handoff_is_consumed_even_on_failure_or_mismatch() {
        let mut journal = Journal::default();
        for ret in [
            None,
            Some(("x.a", 0)),
            Some(("x.b", 12)),
            Some(("x.a", u64::MAX)),
        ] {
            journal.pending = Some("x.a".into());
            assert!(!journal.finish(ret, 10));
            assert!(journal.pending.is_none());
        }
        assert!(journal.notes.is_empty());
        for seconds in 1..=12 {
            journal.pending = Some("x.a".into());
            assert!(journal.finish(Some(("x.a", seconds)), 20));
            assert!(!journal.finish(Some(("x.a", seconds)), 20));
        }
        let n = journal.note("x.a").unwrap();
        assert_eq!((n.sessions, n.seconds, n.last), (12, 78, 20));
        assert_eq!(n.recent, [5, 6, 7, 8, 9, 10, 11, 12]);
        journal.star("x.a", true);
        journal.star("x.a", false);
        assert_eq!(journal.note("x.a").unwrap().sessions, 12);
    }
    #[test]
    fn absent_dates_are_not_epoch_and_time_is_localized() {
        assert_eq!(date(0), "—");
        assert_eq!(date(u64::MAX), "—");
        assert_eq!(duration(7620, true), "2 时 07 分");
        assert_eq!(duration(7620, false), "2h 07m");
    }
}
