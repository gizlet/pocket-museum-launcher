mod collection;
#[cfg(test)]
#[path = "state/tests.rs"]
mod collection_tests;
use crate::{
    audio::Cue,
    catalog::{Availability, Game, Launch, Platform},
    controls::Press,
    host::{DeviceStatus, Page},
    index::Index,
    journal::Journal,
};
pub use collection::{Filter, KEYS, Order, Search, Tab};
use gizlet_device_input::Button;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    #[default]
    Stage,
    Wall,
    List,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Night,
    Ivory,
    Walnut,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub fav: BTreeSet<String>,
    pub journal: Journal,
    pub order: Order,
    pub filter: Filter,
    pub selected: String,
    pub hall: usize,
    #[serde(default)]
    hall_version: u8,
    pub view: View,
    pub theme: Theme,
    pub music: u8,
    pub fx: bool,
    pub rumble: bool,
    pub still: bool,
    pub boxed: bool,
    pub nes: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            fav: BTreeSet::new(),
            journal: Journal::default(),
            order: Order::Shelf,
            filter: Filter::All,
            selected: String::new(),
            hall: 0,
            hall_version: HALL_VERSION,
            view: View::Stage,
            theme: Theme::Night,
            music: 4,
            fx: true,
            rumble: true,
            still: false,
            boxed: false,
            nes: false,
        }
    }
}
impl Prefs {
    pub fn load(dir: &Path) -> Self {
        let mut p: Self = fs::read(dir.join("gallery.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        p.music = p.music.min(10);
        if p.hall_version == 0 {
            // v0.2.0 stored Favorites at hall index 5 before SNES/PCE/WSwan were added.
            if p.hall == 5 {
                p.hall = FAVORITES;
            }
            p.hall_version = HALL_VERSION;
        }
        p.hall = p.hall.min(FAVORITES);
        p
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let temp = dir.join("gallery.json.tmp");
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, dir.join("gallery.json"))
    }
}
const HALL_VERSION: u8 = 1;
pub const FAVORITES: usize = 8;
pub const HALLS: [&str; 9] = [
    "All",
    "GBA",
    "GB",
    "GBC",
    "FC / NES",
    "SNES",
    "PCE",
    "WSwan",
    "Favorites",
];
pub fn list_rows(w: i32, h: i32) -> usize {
    if w * 10 < h * 12 { 7 } else { 5 }
}
pub fn cols(w: i32, h: i32) -> usize {
    if w * 10 >= h * 16 {
        5
    } else if w * 10 >= h * 12 {
        4
    } else {
        3
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Library,
    Tour,
    Preview,
    Setup,
    Unavailable,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    #[default]
    Stay,
    Check,
    Open(Page),
    Launch(Launch),
    Leave,
    Tour,
    Refresh,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    pub intent: Intent,
    pub sound: Option<Cue>,
    pub pulse: u32,
}
impl Outcome {
    fn cue(c: Cue) -> Self {
        Self {
            sound: Some(c),
            ..Self::default()
        }
    }
    fn command(intent: Intent) -> Self {
        Self {
            intent,
            ..Self::default()
        }
    }
}
pub struct Museum {
    pub games: Vec<Game>,
    pub items: Vec<usize>,
    pub cursor: usize,
    pub prefs: Prefs,
    pub source: Source,
    pub inspect: bool,
    pub menu: Option<usize>,
    pub tab: Tab,
    pub index: Index,
    pub query: String,
    pub search: Option<Search>,
    pub detail: bool,
    pub case_open: f32,
    pub case_goal: bool,
    pub fast: f32,
    pub wall_rows: usize,
    pub can_open: bool,
    pub device: DeviceStatus,
    pub clock: String,
    pub arrival: f32,
    pub zh: bool,
    pub slide: f32,
    pub yaw: f32,
    pub remaining_turn: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub flip: f32,
    pub launch: Option<f32>,
    pub rom_prompt: bool,
    pub message: Option<(String, f32)>,
    pub elapsed: f32,
    pub idle: f32,
    pub screening: bool,
    pub parallax: bool,
    pub preview_offset: f32,
    available: [bool; HALLS.len()],
    pub dirty: bool,
    pub flash: f32,
    pub(crate) speed: [f32; 2],
}
impl Museum {
    pub fn new(
        games: Vec<Game>,
        prefs: Prefs,
        source: Source,
        zh: bool,
        returned: Option<&str>,
    ) -> Self {
        let mut m = Self {
            index: Index::new(&games),
            games,
            tab: Tab::Library,
            query: String::new(),
            search: None,
            detail: false,
            case_open: 0.,
            case_goal: false,
            fast: 0.,
            wall_rows: 2,
            can_open: false,
            device: DeviceStatus::default(),
            clock: String::new(),
            arrival: 0.,
            prefs,
            source,
            zh,
            items: Vec::new(),
            cursor: 0,
            inspect: false,
            menu: None,
            slide: 0.,
            yaw: 0.,
            remaining_turn: 0.,
            pitch: 0.,
            zoom: 0.,
            flip: 0.,
            launch: None,
            rom_prompt: false,
            message: None,
            elapsed: 0.,
            idle: 0.,
            screening: false,
            parallax: true,
            preview_offset: 0.,
            available: [false; HALLS.len()],
            dirty: false,
            flash: 0.,
            speed: [0.; 2],
        };
        let id = returned.unwrap_or(&m.prefs.selected).to_owned();
        m.rebuild();
        let returning = returned.is_some() && m.games.iter().any(|g| g.id == id);
        if returning && !m.items.iter().any(|&i| m.games[i].id == id) {
            m.prefs.filter = Filter::All;
            m.prefs.hall = 0;
            m.rebuild();
        } else if m.items.is_empty() && m.prefs.hall != 0 {
            m.prefs.hall = 0;
            m.rebuild();
        }
        if returning {
            if !m.prefs.still {
                m.arrival = 1.;
            }
            m.prefs.selected = id.clone();
        }
        m.cursor = m
            .items
            .iter()
            .position(|&i| m.games[i].id == id)
            .unwrap_or(0);
        m
    }
    pub fn tr<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.zh { zh } else { en }
    }
    pub fn selected(&self) -> Option<&Game> {
        self.items.get(self.cursor).map(|&i| &self.games[i])
    }
    pub fn has_hall(&self, i: usize) -> bool {
        self.available[i]
    }
    pub fn hall_name(&self, i: usize) -> &'static str {
        match i {
            0 => self.tr("全部", "All"),
            4 => {
                if self.prefs.nes {
                    "NES"
                } else {
                    "FC"
                }
            }
            FAVORITES => self.tr("收藏", "Favorites"),
            _ => HALLS[i],
        }
    }
    fn matches(&self, i: usize, g: &Game) -> bool {
        match i {
            0 => true,
            1..FAVORITES => hall_index(g.platform) == i,
            _ => self.prefs.fav.contains(&g.id),
        }
    }
    fn remember(&mut self) {
        self.prefs.selected = self.selected().map(|g| g.id.clone()).unwrap_or_default();
        self.dirty = true
    }
    fn hall(&mut self, dir: isize) {
        let current = self.items.get(self.cursor).copied();
        for _ in 0..HALLS.len() {
            self.prefs.hall = cycle(self.prefs.hall, dir, HALLS.len());
            if self.has_hall(self.prefs.hall) {
                break;
            }
        }
        self.rebuild();
        self.cursor = self
            .items
            .iter()
            .position(|i| Some(i) == current.as_ref())
            .unwrap_or(0);
        self.slide = 0.;
        self.flash = 1.;
        self.reset_orbit();
        self.remember();
    }
    fn reset_orbit(&mut self) {
        self.speed = [0.; 2];
        self.case_goal = false;
        self.case_open = 0.;
        self.idle = 0.;
        self.pitch = 0.;
        self.yaw = 0.;
        self.remaining_turn = 0.;
    }
    pub fn toast(&mut self, zh: &str, en: &str) {
        self.message = Some((self.tr(zh, en).to_string(), 1.65))
    }
    pub fn report_availability(&mut self, status: Availability) {
        let Some(&index) = self.items.get(self.cursor) else {
            return;
        };
        if self.games[index].availability != status {
            self.games[index].availability = status;
            if (self.prefs.filter == Filter::Ready && status != Availability::Ready)
                || (self.prefs.filter == Filter::Incomplete && status == Availability::Ready)
            {
                self.prefs.filter = Filter::All;
            }
            self.rebuild();
            self.cursor = self.items.iter().position(|&i| i == index).unwrap_or(0);
            self.remember();
        }
        let message = match status {
            Availability::Ready => self.tr("ROM 已就绪", "ROM ready"),
            Availability::MissingRom => self.tr(
                "请在系统游戏详情里绑定 ROM",
                "Link a ROM in the game's system details",
            ),
            Availability::MissingData => self.tr(
                "请在系统游戏详情里补齐资源",
                "Check required files in the game's system details",
            ),
            Availability::Offline => self.tr(
                "请插回存有游戏的卡，再按确认",
                "Reconnect storage and press confirm again",
            ),
            Availability::ExternalRom => {
                self.rom_prompt = true;
                self.message = None;
                return;
            }
            Availability::Unverified => self.tr(
                "无法确认 ROM，请从系统主页打开游戏",
                "ROM unverified. Open the game from System Home",
            ),
        };
        self.message = Some((message.into(), 3.));
    }
    pub fn volume(&self) -> f32 {
        let base = self.prefs.music as f32 / 10.;
        if self.launch.is_some() || self.screening {
            0.
        } else if self.inspect {
            base * 0.35
        } else if self.menu.is_some() {
            base * 0.65
        } else {
            base
        }
    }
    fn option(&mut self, index: usize, dir: isize) -> Outcome {
        use Theme::*;
        use View::*;
        let p = &mut self.prefs;
        match index {
            0 => p.theme = [Night, Ivory, Walnut][cycle(p.theme as usize, dir, 3)],
            1 => {
                p.view = [Stage, Wall, List][cycle(p.view as usize, dir, 3)];
                self.slide = 0.;
                self.inspect = false;
                self.reset_orbit()
            }
            2 => p.music = cycle(p.music as usize, dir, 11) as u8,
            3 => p.fx = !p.fx,
            4 => p.rumble = !p.rumble,
            5 => p.still = !p.still,
            6 => p.nes = !p.nes,
            7 if self.source != Source::Tour => {
                self.menu = None;
                return Outcome::command(Intent::Tour);
            }
            _ => {
                return Outcome::command(if self.source == Source::Tour {
                    Intent::Leave
                } else {
                    Intent::Refresh
                });
            }
        }
        self.dirty = true;
        let mut out = Outcome::cue(if index == 0 { Cue::Hall } else { Cue::Tick });
        if index == 4 {
            out.pulse = 25
        }
        out
    }
    fn insert(&mut self) -> Outcome {
        self.remember();
        self.slide = 0.;
        if self.prefs.boxed && !self.prefs.still {
            let open = self.case_open >= 0.98;
            self.launch = Some(if open { -0.46 } else { -1. });
            return Outcome {
                sound: Some(if open { Cue::Lift } else { Cue::Unbox }),
                pulse: 13,
                ..Outcome::default()
            };
        }
        self.launch = Some(0.);
        Outcome::cue(Cue::Tick)
    }
    pub fn input(&mut self, press: Press, dt: f32, columns: usize) -> Outcome {
        use Button::*;
        if self.launch.is_some() {
            return Outcome::default();
        }
        if self.rom_prompt {
            // Only an explicit, separate button can confirm a legacy binding.
            match press.action {
                Some(X)
                    if self.source == Source::Library
                        && self
                            .selected()
                            .is_some_and(|g| g.availability == Availability::ExternalRom) =>
                {
                    return self.insert();
                }
                Some(B) => {
                    self.rom_prompt = false;
                    return Outcome::cue(Cue::Back);
                }
                _ => return Outcome::default(),
            }
        }
        if self.screening {
            match press.action {
                Some(B | X | Start) => {
                    self.screening = false;
                    self.idle = 0.;
                    return Outcome::cue(Cue::Back);
                }
                Some(A | Y) => {
                    self.parallax = !self.parallax;
                    return Outcome::cue(Cue::Tick);
                }
                _ => {}
            }
            let x = match press.action {
                Some(Left) => -1.,
                Some(Right) => 1.,
                _ => press.orbit.0,
            };
            self.preview_offset += (x - self.preview_offset) * (1. - (-dt * 12.).exp());
            return Outcome::default();
        }
        if press.page != 0 && self.can_page() {
            self.message = None;
            return self.flip_page(press.page, columns);
        }
        if self.inspect
            && self.menu.is_none()
            && !self.detail
            && self.case_open == 0.
            && !self.case_goal
        {
            let input = [press.orbit.0, press.orbit.1];
            let before = (self.yaw * 4.).round();
            for (i, v) in input.into_iter().enumerate() {
                let ease = if v == 0. { 26. } else { 19. };
                self.speed[i] += (v - self.speed[i]) * (1. - (-ease * dt).exp());
            }
            self.yaw += self.speed[0] * dt * 4.9;
            self.pitch = (self.pitch + self.speed[1] * dt * 3.1).clamp(-1.54, 1.54);
            if before != (self.yaw * 4.).round() && press.action.is_none() {
                return Outcome::cue(Cue::Detent);
            }
        }
        let Some(button) = press.action else {
            return Outcome::default();
        };
        self.message = None;
        let dir = if matches!(button, Left | Up | L1) {
            -1
        } else {
            1
        };
        if self.search.is_some() {
            return self.search_input(button);
        }
        if let Some(row) = self.menu {
            return self.menu_input(row, button, dir);
        }
        if self.detail {
            match button {
                B | L2 | X => {
                    self.detail = false;
                    return Outcome::cue(Cue::Back);
                }
                Left | Right | L1 | R1 if !self.items.is_empty() => {
                    self.cursor = cycle(self.cursor, dir, self.items.len());
                    self.remember();
                    self.reset_orbit();
                    return Outcome::cue(Cue::Page);
                }
                A | Select => {}
                _ => return Outcome::default(),
            }
        }
        match button {
            Start => {
                self.menu = Some(0);
                self.tab = Tab::Library;
            }
            B if self.case_goal => {
                self.case_goal = false;
                return Outcome::cue(Cue::Snap);
            }
            B if self.inspect => {
                self.inspect = false;
                self.reset_orbit();
                return Outcome::cue(Cue::Back);
            }
            B if self.prefs.hall != 0 || self.narrowed() => {
                let current = self.items.get(self.cursor).copied();
                if self.prefs.hall != 0 {
                    self.prefs.hall = 0;
                } else {
                    self.query.clear();
                    self.prefs.filter = Filter::All;
                }
                self.refocus(current);
                return Outcome::cue(Cue::Back);
            }
            B => return Outcome::command(Intent::Leave),
            L2 if self.inspect && !self.items.is_empty() => {
                self.detail = true;
                self.idle = 0.;
                return Outcome::cue(Cue::Page);
            }
            R2 if self.inspect && !self.items.is_empty() => {
                self.prefs.boxed = true;
                self.dirty = true;
                self.case_goal = !self.case_goal;
                self.yaw = 0.;
                self.pitch = 0.;
                self.remaining_turn = 0.;
                self.speed = [0.; 2];
                self.flip = 0.;
                return Outcome {
                    sound: Some(if self.case_goal {
                        Cue::Unbox
                    } else {
                        Cue::Snap
                    }),
                    pulse: 14,
                    ..Outcome::default()
                };
            }
            L2 => return self.option(1, 1),
            R2 => return self.option(0, 1),
            L1 | R1 if self.case_goal || self.case_open > 0. => return Outcome::default(),
            L1 | R1 if self.inspect => {
                self.remaining_turn += std::f32::consts::PI * dir as f32;
                self.pitch = 0.;
                self.speed = [0.; 2];
                return Outcome::cue(Cue::Detent);
            }
            L1 | R1 if !self.games.is_empty() => {
                self.hall(dir);
                return Outcome::cue(Cue::Hall);
            }
            X | A if self.games.is_empty() => return Outcome::command(Intent::Tour),
            A if self.items.is_empty() => {
                self.prefs.hall = 0;
                self.query.clear();
                self.prefs.filter = Filter::All;
                self.refocus(None);
                return Outcome::cue(Cue::Back);
            }
            _ if self.items.is_empty() => return Outcome::default(),
            X => {
                self.inspect = !self.inspect;
                self.slide = 0.;
                self.reset_orbit();
                return Outcome::cue(if self.inspect { Cue::Tick } else { Cue::Back });
            }
            Y => {
                if self.prefs.view == View::Wall && !self.inspect {
                    self.inspect = true;
                    self.reset_orbit();
                }
                self.idle = 0.;
                self.case_goal = false;
                self.case_open = 0.;
                self.prefs.boxed = !self.prefs.boxed;
                self.flip = 1.;
                self.dirty = true;
                return Outcome {
                    sound: Some(Cue::Snap),
                    pulse: 16,
                    ..Outcome::default()
                };
            }
            Select => {
                let id = self.selected().unwrap().id.clone();
                let added = self.prefs.fav.insert(id.clone());
                self.prefs.journal.star(&id, added);
                if !added {
                    self.prefs.fav.remove(&id);
                    if self.prefs.hall == FAVORITES {
                        self.rebuild();
                        if self.items.is_empty() {
                            self.detail = false;
                            self.inspect = false
                        }
                        self.reset_orbit()
                    }
                }
                self.remember();
                self.flash = 1.;
                return Outcome {
                    sound: Some(if added { Cue::Favorite } else { Cue::Back }),
                    pulse: 23,
                    ..Outcome::default()
                };
            }
            A if self.can_open
                && self.selected().is_some_and(|g| {
                    matches!(
                        g.availability,
                        Availability::MissingRom | Availability::MissingData
                    )
                }) =>
            {
                return self.system_page(Page::Details);
            }
            A if self.source == Source::Library
                && self
                    .selected()
                    .is_some_and(|g| g.availability != Availability::Ready) =>
            {
                // A status check never starts the insertion animation or hands off.
                return Outcome {
                    sound: Some(Cue::Tick),
                    ..Outcome::command(Intent::Check)
                };
            }
            A => {
                match self.source {
                    Source::Library | Source::Tour => return self.insert(),
                    Source::Preview => self.toast("试用模式仅供浏览", "Preview only"),
                    _ => self.toast("请开启启动权限", "Allow app launches"),
                }
                return Outcome::cue(Cue::Back);
            }
            Up | Down if self.prefs.view == View::Stage => {
                self.hall(dir);
                return Outcome::cue(Cue::Hall);
            }
            Left | Right | Up | Down => {
                let len = self.items.len();
                if len < 2 {
                    return Outcome::default();
                }
                self.cursor = match (self.prefs.view, button) {
                    (View::Wall, Up | Down) => {
                        let row = cycle(self.cursor / columns, dir, len.div_ceil(columns));
                        (row * columns + self.cursor % columns).min(len - 1)
                    }
                    (View::List, Left | Right) if len > columns => {
                        cycle(self.cursor, dir * columns as isize, len)
                    }
                    _ => cycle(self.cursor, dir, len),
                };
                if self.idle < 0.145 {
                    self.fast = 0.16;
                }
                if self.prefs.view == View::Stage {
                    self.slide = (self.slide + dir as f32).clamp(-1.25, 1.25)
                }
                self.remember();
                self.reset_orbit();
            }
            _ => return Outcome::default(),
        }
        Outcome::cue(Cue::Tick)
    }
    pub fn tick(&mut self, dt: f32) -> Outcome {
        if !self.prefs.still {
            self.elapsed += dt;
            if self.menu.is_none() {
                self.idle += dt;
            }
        }
        self.flash = (self.flash - dt * 2.8).max(0.);
        self.fast = (self.fast - dt).max(0.);
        self.arrival = if self.prefs.still {
            0.
        } else {
            (self.arrival - dt * 2.65).max(0.)
        };
        if self.launch.is_none() {
            let target = f32::from(self.case_goal);
            let step = if self.prefs.still { 1. } else { dt / 0.36 };
            self.case_open += (target - self.case_open).clamp(-step, step);
        }
        if let Some((_, left)) = self.message.as_mut() {
            *left -= dt;
            if *left <= 0. {
                self.message = None
            }
        }
        let factor = if self.prefs.still {
            0.
        } else {
            (-dt * 18.).exp()
        };
        self.zoom += (f32::from(self.inspect) - self.zoom) * (1. - factor);
        let turn = self.remaining_turn * (1. - factor);
        self.yaw += turn;
        self.remaining_turn -= turn;
        // Stop within a fraction of a card after fast repeat or a reversal.
        self.slide *= if self.prefs.still {
            0.
        } else {
            (-dt * 22.).exp()
        };
        if self.slide.abs() < 0.001 {
            self.slide = 0.;
        }
        self.flip *= factor;
        if let Some(progress) = self.launch.as_mut() {
            let before = *progress;
            if before < 0. {
                let next = before + dt / 0.56;
                *progress = if next > 0. { next * 0.56 / 0.64 } else { next };
                if before < -0.46 && next >= -0.46 {
                    return Outcome {
                        sound: Some(Cue::Lift),
                        pulse: 12,
                        ..Outcome::default()
                    };
                }
                return Outcome::default();
            }
            *progress += dt / if self.prefs.still { 0.18 } else { 0.64 };
            if *progress >= 1. {
                self.launch = None;
                if self.source == Source::Tour {
                    self.screening = true;
                    self.parallax = true;
                    self.preview_offset = 0.;
                    self.idle = 0.;
                    return Outcome::default();
                }
                let choice = if std::mem::take(&mut self.rom_prompt) {
                    Launch::LinkedRom
                } else {
                    Launch::Play
                };
                return Outcome::command(Intent::Launch(choice));
            }
            if before < 0.57 && *progress >= 0.57 {
                return Outcome {
                    sound: Some(if self.prefs.still {
                        Cue::QuickLatch
                    } else {
                        Cue::Snap
                    }),
                    pulse: 35,
                    ..Outcome::default()
                };
            }
            if !self.prefs.still && before < 0.66 && *progress >= 0.66 {
                return Outcome {
                    sound: Some(Cue::Bloom),
                    pulse: 14,
                    ..Outcome::default()
                };
            }
        }
        Outcome::default()
    }
}
fn hall_index(platform: Platform) -> usize {
    match platform {
        Platform::Gba => 1,
        Platform::Gb => 2,
        Platform::Gbc => 3,
        Platform::Nes => 4,
        Platform::Snes => 5,
        Platform::Pce => 6,
        Platform::Wswan => 7,
    }
}
fn cycle(current: usize, delta: isize, len: usize) -> usize {
    (current as isize + delta).rem_euclid(len as isize) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;
    fn gallery(s: Source) -> Museum {
        Museum::new(
            crate::catalog::tour(Path::new("."), true),
            Prefs::default(),
            s,
            true,
            None,
        )
    }
    fn tap(m: &mut Museum, b: Button) -> Intent {
        m.input(
            Press {
                action: Some(b),
                ..Press::default()
            },
            0.016,
            4,
        )
        .intent
    }
    #[test]
    fn scroll_and_return() {
        let mut m = gallery(Source::Library);
        tap(&mut m, Left);
        assert_eq!(m.cursor, 7);
        tap(&mut m, R1);
        assert_eq!(m.items.len(), 3);
        tap(&mut m, Right);
        let id = m.selected().unwrap().id.clone();
        let again = Museum::new(m.games, m.prefs, Source::Library, false, Some(&id));
        assert_eq!(again.prefs.hall, 1);
        assert_eq!(again.selected().unwrap().id, id)
    }
    #[test]
    fn favorite_removal_keeps_valid_focus() {
        let mut m = gallery(Source::Library);
        tap(&mut m, Select);
        tap(&mut m, L1);
        tap(&mut m, X);
        tap(&mut m, Select);
        assert!(m.selected().is_none() && !m.inspect);
        tap(&mut m, A);
        assert!(m.selected().is_some());
    }
    #[test]
    fn only_live_library_can_launch() {
        for s in [
            Source::Tour,
            Source::Preview,
            Source::Setup,
            Source::Library,
        ] {
            let mut m = gallery(s);
            tap(&mut m, A);
            tap(&mut m, Right);
            let mut launches = 0;
            for _ in 0..80 {
                if m.tick(0.016).intent == Intent::Launch(Launch::Play) {
                    launches += 1
                }
            }
            assert_eq!(launches, usize::from(s == Source::Library));
            if s == Source::Library {
                assert_eq!(m.cursor, 0)
            }
        }
    }
    #[test]
    fn unavailable_games_can_be_inspected_and_favorited_without_insertion() {
        use Availability::*;
        for status in [MissingRom, MissingData, Offline, Unverified] {
            for view in [View::Stage, View::Wall, View::List] {
                let mut m = gallery(Source::Library);
                m.prefs.view = view;
                m.games[0].availability = status;
                tap(&mut m, Select);
                assert!(m.prefs.fav.contains(&m.games[0].id));
                for inspect in [false, true] {
                    m.inspect = inspect;
                    assert_eq!(tap(&mut m, A), Intent::Check);
                    assert!(m.launch.is_none());
                    m.report_availability(status);
                    assert!(m.message.is_some());
                    assert_eq!(m.tick(1.).intent, Intent::Stay);
                    assert_eq!(m.inspect, inspect);
                }
                m.report_availability(Ready);
                assert!(m.launch.is_none());
                tap(&mut m, A);
                assert_eq!(m.tick(1.).intent, Intent::Launch(Launch::Play));
            }
        }
    }
    #[test]
    fn legacy_binding_needs_a_separate_confirmation_each_time() {
        let mut m = gallery(Source::Library);
        m.games[0].availability = Availability::ExternalRom;
        assert_eq!(tap(&mut m, A), Intent::Check);
        m.report_availability(Availability::ExternalRom);
        for button in [A, A, Right, Start, Select] {
            assert_eq!(tap(&mut m, button), Intent::Stay);
            assert!(m.launch.is_none() && m.rom_prompt);
        }
        assert_eq!(m.cursor, 0);
        tap(&mut m, B);
        assert!(!m.rom_prompt);
        tap(&mut m, X);
        assert!(m.inspect && m.launch.is_none());
        assert_eq!(tap(&mut m, A), Intent::Check);
        m.report_availability(Availability::ExternalRom);
        tap(&mut m, X);
        assert_eq!(m.tick(1.).intent, Intent::Launch(Launch::LinkedRom));
        assert!(!m.rom_prompt);
        assert_eq!(tap(&mut m, A), Intent::Check);
    }
    #[test]
    fn last_grid_row_and_smooth_flip() {
        let mut m = gallery(Source::Library);
        m.prefs.view = View::Wall;
        m.cursor = 4;
        m.input(
            Press {
                action: Some(Down),
                ..Press::default()
            },
            0.016,
            5,
        );
        assert_eq!(m.cursor, 7);
        tap(&mut m, X);
        tap(&mut m, R1);
        m.tick(0.016);
        assert!(m.yaw > 0. && m.yaw < 1.);
        for _ in 0..60 {
            m.tick(0.016);
        }
        assert!((m.yaw - std::f32::consts::PI).abs() < 0.001);
        tap(&mut m, B);
        assert_eq!(m.yaw, 0.);
    }
    #[test]
    fn tour_cannot_nest_and_closes_back_to_library() {
        let mut m = gallery(Source::Tour);
        tap(&mut m, Start);
        tap(&mut m, Up);
        assert_eq!(tap(&mut m, A), Intent::Leave);
        let mut m = gallery(Source::Library);
        tap(&mut m, Start);
        tap(&mut m, Up);
        tap(&mut m, Up);
        assert_eq!(tap(&mut m, A), Intent::Tour);
        assert_eq!(m.menu, None);
    }
    #[test]
    fn tour_previews_preserve_focus_and_never_launch() {
        let mut m = gallery(Source::Tour);
        tap(&mut m, Right);
        tap(&mut m, Y);
        tap(&mut m, A);
        for _ in 0..78 {
            assert_eq!(m.tick(0.016).intent, Intent::Stay)
        }
        assert!(m.screening && m.parallax);
        tap(&mut m, A);
        assert!(!m.parallax);
        tap(&mut m, Right);
        tap(&mut m, B);
        assert!(!m.screening);
        assert_eq!(m.cursor, 1);
        assert!(m.prefs.boxed);
    }
    #[test]
    fn insertion_cues_arrive_in_order_at_every_frame_rate() {
        for hz in [20, 30, 60, 120] {
            for still in [true, false] {
                let mut m = gallery(Source::Library);
                m.prefs.still = still;
                tap(&mut m, A);
                let mut cues = Vec::new();
                let mut sent = 0;
                for _ in 0..hz {
                    let e = m.tick(1. / hz as f32);
                    if let Some(c) = e.sound {
                        cues.push(format!("{c:?}"))
                    }
                    if e.intent == Intent::Launch(Launch::Play) {
                        sent += 1
                    }
                }
                assert_eq!(sent, 1);
                if still {
                    assert_eq!(cues, ["QuickLatch"])
                } else {
                    assert_eq!(cues, ["Snap", "Bloom"])
                }
            }
        }
    }
    #[test]
    fn rapid_scroll_reverses_immediately_and_settles() {
        let mut m = gallery(Source::Library);
        for _ in 0..100 {
            tap(&mut m, Right);
            for _ in 0..4 {
                m.tick(1. / 60.);
            }
        }
        assert_eq!(m.cursor, 4);
        tap(&mut m, Left);
        assert!(m.slide < 0.);
        assert_eq!(m.cursor, 3);
        for _ in 0..12 {
            m.tick(1. / 60.);
        }
        assert!(m.slide.abs() < 0.02);
        assert_eq!(m.selected().unwrap().id, m.prefs.selected);
    }
    #[test]
    fn v010_preferences_keep_favorites_and_readable_selection() {
        let games = crate::catalog::tour(Path::new("."), true);
        let prefs:Prefs=serde_json::from_str(r#"{"fav":["tour:tide"],"selected":"tour:tide","hall":3,"view":"List","theme":"Ivory","music":6,"fx":false,"rumble":false,"still":true,"boxed":true,"nes":false}"#).unwrap();
        let mut m = Museum::new(games, prefs, Source::Library, true, None);
        assert_eq!(m.selected().unwrap().id, "tour:tide");
        assert_eq!(m.prefs.theme, Theme::Ivory);
        assert!(m.prefs.fav.contains("tour:tide"));
        assert!(m.prefs.boxed && m.prefs.still);
        for _ in 0..240 {
            m.tick(1. / 60.);
        }
        assert_eq!(m.idle, 0.);
    }
    #[test]
    fn v020_favorites_hall_migrates_without_disturbing_snes() {
        let dir = std::env::temp_dir().join(format!("pocket-museum-hall-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("gallery.json"), r#"{"hall":5}"#).unwrap();
        let migrated = Prefs::load(&dir);
        assert_eq!(migrated.hall, FAVORITES);
        assert_eq!(migrated.hall_version, HALL_VERSION);
        migrated.save(&dir).unwrap();
        fs::write(dir.join("gallery.json"), r#"{"hall":5,"hall_version":1}"#).unwrap();
        let snes = Prefs::load(&dir);
        assert_eq!(snes.hall, hall_index(Platform::Snes));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn new_platforms_have_distinct_halls_and_favorites_stays_last() {
        let mut games = crate::catalog::tour(Path::new("."), false);
        for (id, platform, title) in [
            ("dev.mock.snes", Platform::Snes, "Chrono Test"),
            ("dev.mock.pce", Platform::Pce, "HuCard Test"),
            ("dev.mock.wswan", Platform::Wswan, "Swan Test"),
        ] {
            games.push(Game {
                id: id.into(),
                title: title.into(),
                platform,
                availability: Availability::Ready,
                art: None,
                alternative_art: Vec::new(),
                subtitle: String::new(),
                serial: games.len() + 1,
                installed_at: 0,
                last_played_at: 0,
            });
        }
        let mut m = Museum::new(games, Prefs::default(), Source::Library, false, None);
        for (platform, expected_id, expected_label) in [
            (Platform::Snes, "dev.mock.snes", "SNES"),
            (Platform::Pce, "dev.mock.pce", "PCE"),
            (Platform::Wswan, "dev.mock.wswan", "WSwan"),
        ] {
            let hall = hall_index(platform);
            assert!(m.has_hall(hall));
            assert_eq!(m.hall_name(hall), expected_label);
            m.prefs.hall = hall;
            m.rebuild();
            assert_eq!(m.items.len(), 1);
            assert_eq!(m.selected().unwrap().id, expected_id);
        }
        assert_eq!(HALLS[FAVORITES], "Favorites");
        assert!(m.has_hall(FAVORITES));
    }
    #[test]
    fn stale_id_or_empty_install() {
        let mut m = Museum::new(
            vec![],
            Prefs::default(),
            Source::Library,
            true,
            Some("deleted"),
        );
        assert_eq!(tap(&mut m, A), Intent::Tour);
        assert_eq!(tap(&mut m, B), Intent::Leave)
    }
}
