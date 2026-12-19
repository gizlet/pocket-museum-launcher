use crate::{
    audio::Cue,
    catalog::{Game, Platform},
    controls::Press,
};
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
    pub selected: String,
    pub hall: usize,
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
            selected: String::new(),
            hall: 0,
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
const FAVORITES: usize = 5;
pub const HALLS: [&str; 6] = ["All", "GBA", "GB", "GBC", "FC / NES", "Favorites"];
pub const OPTIONS: usize = 9;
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
    Launch,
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
    pub zh: bool,
    pub slide: f32,
    pub yaw: f32,
    pub remaining_turn: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub flip: f32,
    pub launch: Option<f32>,
    pub message: Option<(String, f32)>,
    pub elapsed: f32,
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
            games,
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
            message: None,
            elapsed: 0.,
            dirty: false,
            flash: 0.,
            speed: [0.; 2],
        };
        let id = returned.unwrap_or(&m.prefs.selected).to_owned();
        m.rebuild();
        if m.items.is_empty()
            || m.games.iter().any(|g| g.id == id) && !m.items.iter().any(|&i| m.games[i].id == id)
        {
            m.prefs.hall = 0;
            m.rebuild()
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
    pub fn hall_name(&self, i: usize) -> &'static str {
        match i {
            0 => self.tr("全部馆藏", "All"),
            FAVORITES => self.tr("收藏", "Favorites"),
            _ => HALLS[i],
        }
    }
    fn matches(&self, i: usize, g: &Game) -> bool {
        match i {
            0 => true,
            1 => g.platform == Platform::Gba,
            2 => g.platform == Platform::Gb,
            3 => g.platform == Platform::Gbc,
            4 => g.platform == Platform::Nes,
            _ => self.prefs.fav.contains(&g.id),
        }
    }
    fn rebuild(&mut self) {
        self.items.clear();
        for (i, g) in self.games.iter().enumerate() {
            if self.matches(self.prefs.hall, g) {
                self.items.push(i)
            }
        }
        self.cursor = self.cursor.min(self.items.len().saturating_sub(1));
    }
    fn remember(&mut self) {
        self.prefs.selected = self.selected().map(|g| g.id.clone()).unwrap_or_default();
        self.dirty = true
    }
    fn hall(&mut self, dir: isize) {
        let current = self.items.get(self.cursor).copied();
        for _ in 0..HALLS.len() {
            self.prefs.hall = cycle(self.prefs.hall, dir, HALLS.len());
            if matches!(self.prefs.hall, 0 | FAVORITES)
                || self.games.iter().any(|g| self.matches(self.prefs.hall, g))
            {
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
        self.pitch = 0.;
        self.yaw = 0.;
        self.remaining_turn = 0.;
    }
    pub fn toast(&mut self, zh: &str, en: &str) {
        self.message = Some((self.tr(zh, en).to_string(), 2.25))
    }
    pub fn volume(&self) -> f32 {
        let base = self.prefs.music as f32 / 10.;
        if self.launch.is_some() {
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
    pub fn input(&mut self, press: Press, dt: f32, columns: usize) -> Outcome {
        use Button::*;
        if self.launch.is_some() {
            return Outcome::default();
        }
        if self.inspect && self.menu.is_none() {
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
        let dir = if matches!(button, Left | Up | L1) {
            -1
        } else {
            1
        };
        if let Some(row) = self.menu {
            match button {
                B | Start => {
                    self.menu = None;
                    return Outcome::cue(Cue::Back);
                }
                Up | Down => {
                    self.menu = Some(cycle(
                        row,
                        dir,
                        OPTIONS - usize::from(self.source == Source::Tour),
                    ))
                }
                A => return self.option(row, 1),
                Left | Right if row < 7 => return self.option(row, dir),
                _ => return Outcome::default(),
            }
            return Outcome::cue(Cue::Tick);
        }
        match button {
            Start => self.menu = Some(0),
            B if self.inspect => {
                self.inspect = false;
                self.reset_orbit();
                return Outcome::cue(Cue::Back);
            }
            B if self.prefs.hall != 0 => {
                self.prefs.hall = 0;
                let current = self.items.get(self.cursor).copied().unwrap_or_default();
                self.rebuild();
                self.cursor = current.min(self.items.len().saturating_sub(1));
                self.remember();
                return Outcome::cue(Cue::Back);
            }
            B => return Outcome::command(Intent::Leave),
            L2 => return self.option(1, 1),
            R2 => return self.option(0, 1),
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
                self.hall(1);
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
                if !added {
                    self.prefs.fav.remove(&id);
                    if self.prefs.hall == FAVORITES {
                        self.rebuild();
                        if self.items.is_empty() {
                            self.inspect = false
                        }
                        self.reset_orbit()
                    }
                }
                self.remember();
                self.flash = 1.;
                if added {
                    self.toast("已加入收藏", "Added to favorites")
                } else {
                    self.toast("已移出收藏", "Removed from favorites")
                }
                return Outcome {
                    sound: Some(if added { Cue::Favorite } else { Cue::Back }),
                    pulse: 23,
                    ..Outcome::default()
                };
            }
            A => {
                match self.source {
                    Source::Library => {
                        self.remember();
                        self.launch = Some(0.);
                        self.slide = 0.;
                        return Outcome {
                            sound: Some(Cue::Snap),
                            pulse: 36,
                            ..Outcome::default()
                        };
                    }
                    Source::Tour => {
                        self.toast(
                            "导览展品 · 安装 RAG 游戏后即可游玩",
                            "Exhibit only · install a RAG game to play",
                        );
                        self.inspect = true;
                        return Outcome::cue(Cue::Bloom);
                    }
                    Source::Preview => self.toast(
                        "只读试用 · 请从已安装的应用进入",
                        "Read-only preview · open the installed launcher",
                    ),
                    _ => self.toast(
                        "请在应用权限中允许启动应用",
                        "Enable Launch apps in Permissions",
                    ),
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
                    (View::List, Left | Right) if len > 6 => cycle(self.cursor, dir * 6, len),
                    _ => cycle(self.cursor, dir, len),
                };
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
        }
        self.flash = (self.flash - dt * 2.8).max(0.);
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
        self.slide *= factor;
        self.flip *= factor;
        if let Some(progress) = self.launch.as_mut() {
            let before = *progress;
            *progress += dt / if self.prefs.still { 0.18 } else { 0.46 };
            if *progress >= 1. {
                self.launch = None;
                return Outcome::command(Intent::Launch);
            }
            if before < 0.55 && *progress >= 0.55 {
                return Outcome {
                    sound: Some(Cue::Bloom),
                    pulse: 26,
                    ..Outcome::default()
                };
            }
        }
        Outcome::default()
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
                if m.tick(0.016).intent == Intent::Launch {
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
