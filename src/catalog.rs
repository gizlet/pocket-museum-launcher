use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Nes,
    Gb,
    Gbc,
    Gba,
    Snes,
    Pce,
    Wswan,
}
impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nes => "FC / NES",
            Self::Gb => "GB",
            Self::Gbc => "GBC",
            Self::Gba => "GBA",
            Self::Snes => "SNES",
            Self::Pce => "PCE",
            Self::Wswan => "WSwan",
        }
    }
    pub fn core(self) -> &'static str {
        match self {
            Self::Nes => "Nestopia",
            Self::Gb | Self::Gbc => "Gambatte",
            Self::Gba => "mGBA",
            Self::Snes => "bsnes-mercury",
            Self::Pce => "Beetle PCE Fast",
            Self::Wswan => "Beetle WonderSwan",
        }
    }
}

/// A shell is still a collectible, even when it cannot be played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Ready,
    MissingRom,
    MissingData,
    Offline,
    /// A verified ROM slot on a host that cannot report bindings.
    ExternalRom,
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    Play,
    LinkedRom,
}

impl Launch {
    pub fn accepts(self, status: Availability) -> bool {
        matches!(
            (self, status),
            (Self::Play, Availability::Ready) | (Self::LinkedRom, Availability::ExternalRom)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub platform: Platform,
    pub availability: Availability,
    pub art: Option<PathBuf>,
    pub alternative_art: Vec<PathBuf>,
    pub subtitle: String,
    pub serial: usize,
    /// Unix seconds supplied by the current profile's host. Zero means unknown.
    pub installed_at: u64,
    pub last_played_at: u64,
}

/// Artwork for an explicitly selected, non-playable gallery tour. Never
/// append these records to an installed collection or send them to the host.
pub fn tour(assets: &Path, zh: bool) -> Vec<Game> {
    use Platform::*;
    [
        ("star", Gbc, "星尾物语", "Starbound Tales"),
        ("sword", Gba, "晨星之剑", "Astral Blade"),
        ("sky", Nes, "破晓飞行", "Suncrest"),
        ("tide", Gbc, "翡翠潮汐", "Emerald Drift"),
        ("moon", Gba, "绯月夜曲", "Crimson Nocturne"),
        ("jungle", Nes, "铁幕丛林", "Iron Canopy"),
        ("circuit", Gba, "极光赛道", "Velocia Circuit"),
        ("cloud", Gb, "云上旅人", "Cloud Wander"),
    ]
    .iter()
    .enumerate()
    .map(|(i, &(key, platform, cn, en))| Game {
        id: format!("tour:{key}"),
        title: if zh { cn } else { en }.to_owned(),
        platform,
        availability: Availability::Ready,
        art: Some(assets.join("demo").join(format!("{key}.png"))),
        alternative_art: Vec::new(),
        subtitle: en.to_uppercase(),
        serial: i + 1,
        installed_at: 0,
        last_played_at: 0,
    })
    .collect()
}
