//! A single logical gallery wall shared by wide, square and 4:3 screens.
use crate::{
    catalog::Game,
    covers::Covers,
    exhibit::{self, Exhibits, Pose},
    paint::*,
    state::{self, Museum, Source, Theme, View},
};
use raylib_sys as rl;
use rl::Color;
use std::path::Path;

#[derive(Clone, Copy)]
struct Colors {
    wall: Color,
    ink: Color,
    muted: Color,
    brass: Color,
    line: Color,
    field: Color,
    button: Color,
}
fn palette(theme: Theme) -> Colors {
    let [wall, ink, muted, brass, line, field, button] = match theme {
        Theme::Night => [
            0x0e0f12, 0xfaf5eb, 0xb7b2aa, 0xf0cd88, 0x343332, 0x1e1e22, 0x20180f,
        ],
        Theme::Ivory => [
            0xf1eada, 0x2a221a, 0x695941, 0x835822, 0xcfc2ac, 0xe8decc, 0xfff7e3,
        ],
        Theme::Walnut => [
            0x211410, 0xfff1dc, 0xd7bd9f, 0xffbf73, 0x553a29, 0x39251b, 0x25130b,
        ],
    }
    .map(rgb);
    Colors {
        wall,
        ink,
        muted,
        brass,
        line,
        field,
        button,
    }
}
struct Plate {
    wall: Texture,
    dais: Texture,
    logo: Texture,
}
impl Plate {
    fn new(root: &Path, name: &str, icon: &str) -> Self {
        Self {
            wall: Texture::load(&root.join(format!("{name}.jpg"))),
            dais: Texture::load(&root.join(format!("{name}-base.png"))),
            logo: Texture::load(&root.join(icon)),
        }
    }
}
pub struct Renderer {
    objects: Exhibits,
    covers: Covers,
    fonts: Type,
    plates: [Plate; 3],
    word: Texture,
    swap: bool,
}
struct Layout<'a> {
    w: f32,
    h: f32,
    u: f32,
    c: Colors,
    f: &'a Type,
}
impl Layout<'_> {
    fn text(&self, s: f32, c: Color) -> Ink {
        Ink(self.f.body, self.u * s, c)
    }
    fn bold(&self, s: f32, c: Color) -> Ink {
        Ink(self.f.bold, self.u * s, c)
    }
    fn cell(&self, x: f32, y: f32, w: f32, h: f32) -> rl::Rectangle {
        rect(x * self.u, y * self.u, w * self.u, h * self.u)
    }
    fn center(&self, x: f32, y: f32, size: f32, ink: Color, label: &str) {
        self.text(size, ink).center(x * self.u, y * self.u, label)
    }
    fn caption(&self, x: f32, y: f32, width: f32, size: f32, ink: Color, s: &str) {
        self.bold(size, ink)
            .draw(x * self.u, y * self.u, 0.5, s, width * self.u)
    }
    fn badge(&self, x: f32, y: f32, w: f32, s: &str, primary: bool) {
        let c = self.c;
        round(
            self.cell(x - w / 2., y - 14., w, 28.),
            if primary { c.brass } else { c.line },
        );
        if !primary {
            round(self.cell(x - w / 2. + 1., y - 13., w - 2., 26.), c.field)
        }
        self.caption(
            x,
            y,
            w - 8.,
            14.5,
            if primary { c.button } else { c.ink },
            s,
        );
    }
}
impl Renderer {
    pub fn new(assets: &Path, m: &Museum, preload: bool) -> Self {
        let root = assets.join("gallery");
        let mut covers = Covers::new();
        if preload {
            for g in m.games.iter().take(16) {
                covers.warm(g)
            }
        }
        let swap = std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1");
        Self {
            objects: Exhibits::new(assets),
            covers,
            fonts: Type::new(assets, &m.games),
            plates: [
                Plate::new(&root, "night", "vitrine.png"),
                Plate::new(&root, "ivory", "ivory_arch.png"),
                Plate::new(&root, "walnut", "jewel_cart.png"),
            ],
            word: Texture::load(&root.join("word.png")),
            swap,
        }
    }
    pub fn draw(&mut self, m: &Museum, sw: i32, sh: i32) {
        self.covers.advance();
        if let Some(g) = m.selected() {
            let _ = self.covers.get(g);
        }
        let u = (sw as f32 / 640.).min(sh as f32 / 480.);
        let w = sw as f32 / u;
        let h = sh as f32 / u;
        let c = palette(m.prefs.theme);
        let l = Layout {
            u,
            w,
            h,
            c,
            f: &self.fonts,
        };
        let plate = &self.plates[m.prefs.theme as usize];
        unsafe {
            rl::BeginDrawing();
            rl::ClearBackground(c.wall)
        }
        let area = h - 180.;
        image(plate.wall.0, l.cell(0., 53., w, area + 31.), WHITE);
        let content = Content {
            plate,
            l: &l,
            m,
            swap: self.swap,
        };
        content.header(self.word.0);
        if m.menu.is_some() {
            content.menu()
        } else if let Some(g) = m.selected() {
            if m.inspect || m.launch.is_some() || m.prefs.view != View::Wall {
                content.stage(&mut self.objects, &mut self.covers);
            }
            if !m.inspect && m.launch.is_none() {
                match m.prefs.view {
                    View::Wall => content.wall(&mut self.covers),
                    View::List => content.list(&mut self.covers),
                    View::Stage => {}
                }
            }
            content.plaque(g);
        } else {
            content.empty()
        }
        content.footer();
        if let Some((s, time)) = &m.message {
            let width = (s.chars().count() as f32 * if m.zh { 14. } else { 8. } + 40.).min(w - 48.);
            let y = 82. + (1. - (time * 8.).min(1.)) * 5.;
            round(l.cell((w - width) * 0.5, y - 15., width, 30.), c.brass);
            l.caption(w / 2., y, width - 16., 14., c.button, s)
        }
        if let Some(p) = m.launch {
            let shade = ((p - 0.60) / 0.36).clamp(0., 1.);
            bar(
                rect(0., 0., sw as f32, sh as f32),
                alpha(rgb(0x080807), (shade * 255.) as u8),
            )
        }
        unsafe { rl::EndDrawing() }
    }
}
struct Content<'a> {
    l: &'a Layout<'a>,
    m: &'a Museum,
    plate: &'a Plate,
    swap: bool,
}
impl Content<'_> {
    fn confirm(&self) -> &'static str {
        if self.swap { "B" } else { "A" }
    }
    fn back(&self) -> &'static str {
        if self.swap { "A" } else { "B" }
    }
    fn header(&self, word: rl::Texture2D) {
        let l = self.l;
        let (w, c, m) = (l.w, l.c, self.m);
        image(self.plate.logo.0, l.cell(19., 11., 31., 31.), WHITE);
        image(
            word,
            l.cell(
                58.,
                12.,
                112.,
                112. * word.height as f32 / word.width as f32,
            ),
            c.ink,
        );
        l.text(11.4, c.brass).at(
            59. * l.u,
            37. * l.u,
            m.tr("口 袋 博 物 馆", "G I Z L E T   O S"),
        );
        bar(l.cell(0., 52., w, 0.9), c.line);
        let widths = [72., 53., 40., 52., 80., 72.];
        let spread = ((w - 640.) * 0.47) / 6.;
        let mut left = (w + 110. - widths.iter().sum::<f32>() - spread * 6.) / 2.;
        for (i, dx) in widths.into_iter().enumerate() {
            let span = dx + spread;
            let center = left + span * 0.5;
            let selected = m.prefs.hall == i;
            if selected {
                bar(l.cell(center - dx * 0.34, 51., dx * 0.68, 2.), c.brass)
            }
            let label = if i == 5 && m.zh {
                "\u{e2a8} 收藏"
            } else {
                m.hall_name(i)
            };
            l.caption(
                center,
                27.,
                dx - 5.,
                14.4,
                if selected { c.brass } else { c.muted },
                label,
            );
            left += span;
        }
        if m.prefs.music > 0 {
            for i in 0..5 {
                let height = if m.prefs.still {
                    [5., 10., 15., 8., 5.][i]
                } else {
                    5. + (m.elapsed * (4. + i as f32 * 0.43) + i as f32 * 1.74)
                        .cos()
                        .abs()
                        * 10.
                };
                bar(
                    l.cell(w - 68. + i as f32 * 3.5, 26. - height / 2., 1.8, height),
                    c.brass,
                )
            }
        } else {
            l.center(w - 60., 26., 17., c.muted, "\u{e45a}")
        }
        l.center(w - 29., 26., 20., c.ink, "\u{e270}");
    }
    fn stage(&self, objects: &mut Exhibits, cache: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let (w, h, c) = (l.w, l.h, l.c);
        let area = h - 180.;
        let list = m.prefs.view == View::List && !m.inspect && m.launch.is_none();
        let ratio = if m.inspect || (m.zoom > 0.002 && !list) {
            0.5 - m.zoom * 0.197
        } else if list {
            0.736
        } else {
            0.5
        };
        let center = w * ratio;
        let cy = 53. + area * 0.455;
        let diam = if m.inspect {
            (w * 0.49).min(area * 0.98)
        } else if list {
            (w * 0.42).min(area * 0.9)
        } else {
            (w * 0.435).min(area * 1.12)
        };
        let launch = if m.prefs.still {
            0.
        } else {
            m.launch.unwrap_or(0.)
        };
        let base_y = 53. + area * 0.836;
        image(
            self.plate.dais.0,
            l.cell(
                center - diam * 0.5,
                base_y - diam * 0.092,
                diam,
                diam * 0.19,
            ),
            WHITE,
        );
        if !m.prefs.still {
            for i in 1..=23 {
                let index = i as f32;
                let t = m.elapsed * 0.42 + index * 4.7;
                let x = center + (index * 4.1).sin() * diam * 0.62 + t.cos() * 5.;
                let y = 65. + (index * 9.1).cos().abs() * area * 0.72 + t.sin() * 6.;
                bar(
                    l.cell(x, y, 1.25, 1.25),
                    alpha(c.brass, (51. + t.cos() * 44.) as u8),
                )
            }
        }
        let len = m.items.len();
        let side = m.inspect || list || len == 1;
        // Draw distant objects first. The highlighted item moves through the
        // same continuous trajectory on both sides of a wrapped selection.
        for j in [-2_i32, 2, -1, 1, 0] {
            if side && j != 0 {
                continue;
            }
            let delta = if side { 0. } else { j as f32 + m.slide };
            let distance = delta.abs();
            if distance > 1.58 || (len == 2 && j != 0 && j != if m.slide > 0. { -1 } else { 1 }) {
                continue;
            }
            let slot = (m.cursor as i32 + j).rem_euclid(len as i32) as usize;
            let g = &m.games[m.items[slot]];
            let focus = 1. - distance.clamp(0., 1.);
            let focus = focus * focus * (3. - 2. * focus);
            let a = exhibit::aspect(g.platform, m.prefs.boxed, m.prefs.nes);
            let max_w = w * if list {
                0.38
            } else if m.inspect {
                0.465
            } else {
                0.415
            };
            let max_h = area * (0.615 + 0.125 * m.zoom);
            let width = (max_h / a).min(max_w).min(area * 0.93) * (0.59 + focus * 0.41);
            let t = m.elapsed;
            let idle = if m.inspect || m.prefs.still { 0. } else { 1. };
            let x = center + delta * w * 0.322;
            let y = cy + (1. - focus) * area * 0.046 + (t * 1.44).sin() * 3.2 * idle * focus;
            let shift = area
                * (if launch < 0.38 {
                    -0.077 * (launch / 0.38).sin()
                } else {
                    -0.065 + ((launch - 0.38) / 0.62).powi(2) * 0.91
                });
            let swing = if m.prefs.still { 0. } else { m.flip };
            let yaw = focus * (-0.26 + m.yaw + (t * 0.71).sin() * 0.13 * idle + swing * 1.48)
                - (1. - focus) * delta.signum() * 0.63;
            let pose = Pose {
                x: x * l.u,
                y: (y + shift * focus) * l.u,
                width: width * l.u * (1. - 0.085 * swing),
                yaw,
                pitch: focus * (0.11 + m.pitch + (t * 0.68).sin() * 0.04 * idle),
                roll: 0.04 * focus,
                light: (0.53 + 0.47 * focus) * (1. - 0.28 * (distance - 1.).max(0.)),
                boxed: m.prefs.boxed,
                nes: m.prefs.nes,
            };
            objects.draw(g, l.f.bold, cache.get(g), pose);
        }
        if m.inspect {
            self.record();
            return;
        }
        if list {
            return;
        }
        let g = m.selected().unwrap();
        let serial = format!(
            "NO. {:03}    /    {}",
            g.serial,
            g.platform.core().to_uppercase()
        );
        l.text(12., c.brass).at(21. * l.u, 73. * l.u, &serial);
        let form = if m.prefs.boxed {
            m.tr("纸盒", "Box")
        } else {
            m.tr("卡带", "Cart")
        };
        l.text(13., c.muted)
            .right((w - 20.) * l.u, 73. * l.u, &format!("\u{e1da}  {form}"));
        if len > 1 {
            for (x, s) in [(32., "\u{e138}"), (w - 32., "\u{e13a}")] {
                round(l.cell(x - 14., cy - 14., 28., 28.), alpha(c.wall, 170));
                l.center(x, cy, 19., c.ink, s)
            }
            let count = len.min(9);
            let start = m.cursor.saturating_sub(4).min(len - count);
            for i in 0..count {
                let x = center + (i as f32 - (count - 1) as f32 / 2.) * 12.;
                let active = i + start == m.cursor;
                let d = if active { 5. + 2. * m.flash } else { 2.4 };
                bar(
                    l.cell(x - d / 2., h - 131. - d / 2., d, d),
                    if active { c.brass } else { alpha(c.muted, 130) },
                )
            }
        }
    }
    fn record(&self) {
        let (l, m) = (self.l, self.m);
        let g = m.selected().unwrap();
        let (w, c) = (l.w, l.c);
        let x = w * 0.59;
        let y = 53. + (l.h - 180.) * 0.48;
        let width = w * 0.354;
        l.text(12., c.brass)
            .at(x * l.u, (y - 87.) * l.u, "O B J E C T   /   R E C O R D");
        l.bold(26., c.ink)
            .draw(x * l.u, (y - 56.) * l.u, 0., &g.title, width * l.u);
        for (i, (key, val)) in [
            (m.tr("馆藏编号", "Accession"), format!("PM {:03}", g.serial)),
            (m.tr("平台", "System"), g.platform.label().into()),
            (m.tr("模拟核心", "Core"), g.platform.core().into()),
            (
                m.tr("方位", "Yaw"),
                format!("{:03.0}°", m.yaw.to_degrees().rem_euclid(360.)),
            ),
        ]
        .iter()
        .enumerate()
        {
            let row = y - 16. + 26. * i as f32;
            bar(l.cell(x, row - 13., width, 0.7), c.line);
            l.text(13.5, c.muted).at(x * l.u, row * l.u, key);
            l.bold(14., c.ink).right((x + width) * l.u, row * l.u, val)
        }
        l.text(13., c.brass).at(
            x * l.u,
            (y + 94.) * l.u,
            m.tr(
                "方向键转动   ·   L / R 翻面",
                "D-pad to turn   ·   L / R to flip",
            ),
        );
    }
    fn wall(&self, cache: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let (w, c) = (l.w, l.c);
        let cols = state::cols((w * l.u) as i32, (l.h * l.u) as i32);
        let rows = if l.h > 570. { 3 } else { 2 };
        let page = cols * rows;
        let first = m.cursor / page * page;
        let cw = (w - 36.) / cols as f32;
        let ch = (l.h - 194.) / rows as f32;
        for i in first..(first + page).min(m.items.len()) {
            let g = &m.games[m.items[i]];
            let j = i - first;
            let x = 18. + (j % cols) as f32 * cw;
            let y = 61. + (j / cols) as f32 * ch;
            let focused = i == m.cursor;
            let r = l.cell(x + 4., y + 4., cw - 8., ch - 8.);
            panel(
                r,
                if focused {
                    alpha(c.brass, 42)
                } else {
                    alpha(c.field, 206)
                },
            );
            if focused {
                stroke(r, c.brass)
            }
            let d = (ch - 49.).min(cw - 27.);
            let a = x + (cw - d) * 0.5;
            if let Some(t) = cache.get(g) {
                square(t, a * l.u, (y + 10.) * l.u, d * l.u)
            } else {
                panel(l.cell(a, y + 10., d, d), c.line);
                l.caption(
                    x + cw / 2.,
                    y + 10. + d * 0.5,
                    d,
                    16.,
                    c.brass,
                    g.platform.label(),
                )
            }
            if m.prefs.fav.contains(&g.id) {
                l.center(x + cw - 18., y + 19., 15., c.brass, "\u{e2a8}")
            }
            l.caption(
                x + cw * 0.5,
                y + ch - 22.,
                cw - 16.,
                14.2,
                if focused { c.brass } else { c.ink },
                &g.title,
            )
        }
    }
    fn list(&self, cache: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let c = l.c;
        let width = l.w * 0.46;
        let n = ((l.h - 194.) / 45.).floor() as usize;
        let n = n.max(1);
        let first = m
            .cursor
            .saturating_sub(n / 2)
            .min(m.items.len().saturating_sub(n));
        let height = (l.h - 194.) / n as f32;
        for (index, &k) in m.items.iter().skip(first).take(n).enumerate() {
            let g = &m.games[k];
            let focused = first + index == m.cursor;
            let y = 61. + height * (index as f32 + 0.5);
            let r = l.cell(18., y - height / 2. + 2., width, height - 4.);
            panel(
                r,
                if focused {
                    c.brass
                } else {
                    alpha(c.field, 195)
                },
            );
            let ink = if focused { c.button } else { c.ink };
            if let Some(t) = cache.get(g) {
                square(t, 26. * l.u, (y - 15.) * l.u, 30. * l.u)
            } else {
                l.center(41., y, 18., ink, "\u{e1da}")
            }
            l.bold(15., ink).draw(
                65. * l.u,
                (y - 7.5) * l.u,
                0.,
                &g.title,
                (width - 75.) * l.u,
            );
            l.text(12., if focused { ink } else { c.muted }).at(
                65. * l.u,
                (y + 9.) * l.u,
                g.platform.label(),
            );
            if m.prefs.fav.contains(&g.id) {
                l.center(width, y, 15., ink, "\u{e2a8}")
            }
        }
    }
    fn plaque(&self, g: &Game) {
        let (l, m) = (self.l, self.m);
        let (w, h, c) = (l.w, l.h, l.c);
        let x = w * 0.5;
        let subtitle = if g.subtitle.is_empty() || !m.zh {
            g.platform.core()
        } else {
            &g.subtitle
        };
        l.caption(
            x,
            h - 113.,
            w - 60.,
            12.8,
            c.brass,
            &format!("{}    /    {}", g.platform.label(), subtitle),
        );
        l.caption(x, h - 85., w - 46., 28., c.ink, &g.title);
        let y = h - 50.;
        let fav = m.prefs.fav.contains(&g.id);
        let primary = match m.source {
            Source::Library => m.tr("进入剧场", "Play HD-2D"),
            Source::Preview => m.tr("只读试用", "Preview"),
            Source::Tour => m.tr("展品导览", "Tour"),
            _ => m.tr("查看授权", "Permissions"),
        };
        let label = format!("{}    {}", self.confirm(), primary);
        let inspect = if m.inspect {
            m.tr("X   返回", "X   Back")
        } else {
            m.tr("X   细赏", "X   Inspect")
        };
        let form = if m.prefs.boxed {
            m.tr("Y   卡带", "Y   Cart")
        } else {
            m.tr("Y   盒装", "Y   Box")
        };
        l.badge(x - 123., y, 94., inspect, false);
        l.badge(x, y, 132., &label, true);
        l.badge(x + 123., y, 94., form, false);
        l.center(
            x - 197.,
            y,
            19.,
            if fav { c.brass } else { c.muted },
            if fav { "\u{e46a}" } else { "\u{e2a8}" },
        );
        l.center(x + 196., y, 19., c.brass, "\u{e1da}");
    }
    fn empty(&self) {
        let (m, l) = (self.m, self.l);
        let c = l.c;
        let x = l.w * 0.5;
        let y = l.h * 0.49;
        image(
            self.plate.logo.0,
            l.cell(x - 40., y - 105., 80., 80.),
            WHITE,
        );
        let (title, sub, action) = if !m.games.is_empty() {
            (
                m.tr("还没有收藏", "No favorites yet"),
                m.tr(
                    "选一张喜欢的卡带，按 SELECT 加入收藏。",
                    "Press SELECT on a cartridge to save it here.",
                ),
                m.tr("浏览全部馆藏", "View all"),
            )
        } else if matches!(m.source, Source::Setup | Source::Unavailable) {
            (
                m.tr("连接游戏库", "Connect your library"),
                m.tr(
                    "请允许读取与启动应用，或将口袋博物馆设为主屏。",
                    "Allow Read apps and Launch apps, or set Pocket Museum as Home.",
                ),
                m.tr("离线导览", "Take a tour"),
            )
        } else {
            (
                m.tr("等你放入第一张卡带", "Your first cartridge"),
                m.tr(
                    "在系统里安装 RAG 游戏，再按 START 刷新馆藏。",
                    "Install a RAG game, then press START and refresh the gallery.",
                ),
                m.tr("离线导览", "Take a tour"),
            )
        };
        l.caption(x, y, l.w - 55., 27., c.ink, title);
        l.center(x, y + 37., 15., c.muted, sub);
        l.badge(
            x,
            y + 89.,
            160.,
            &format!("{}   {action}", self.confirm()),
            true,
        );
    }
    fn menu(&self) {
        let (l, m) = (self.l, self.m);
        let (c, w, h) = (l.c, l.w, l.h);
        let width = 402.;
        let left = (w - width) * 0.5;
        let top = (h - 353.) / 2.;
        panel(l.cell(left, top, width, 353.), alpha(c.field, 247));
        l.bold(21., c.ink).at(
            (left + 22.) * l.u,
            (top + 28.) * l.u,
            m.tr("展馆设置", "Gallery settings"),
        );
        l.text(12., c.brass).right(
            (left + width - 22.) * l.u,
            (top + 28.) * l.u,
            "POCKET MUSEUM",
        );
        let boolean = |v| {
            if v {
                m.tr("开", "On")
            } else {
                m.tr("关", "Off")
            }
        };
        let music = format!("{}%", m.prefs.music * 10);
        let labels = [
            (
                m.tr("灯光与材质", "Lighting"),
                match m.prefs.theme {
                    Theme::Night => m.tr("夜场", "Midnight"),
                    Theme::Ivory => m.tr("象牙白", "Ivory"),
                    Theme::Walnut => m.tr("胡桃木", "Walnut"),
                },
            ),
            (
                m.tr("陈列方式", "Layout"),
                match m.prefs.view {
                    View::Stage => m.tr("立体展台", "Stage"),
                    View::Wall => m.tr("展柜墙", "Wall"),
                    View::List => m.tr("目录", "Catalog"),
                },
            ),
            (m.tr("馆内音乐", "Music"), music.as_str()),
            (m.tr("按键音效", "Sound effects"), boolean(m.prefs.fx)),
            (m.tr("手柄震动", "Rumble"), boolean(m.prefs.rumble)),
            (
                m.tr("减少动态效果", "Reduce motion"),
                boolean(m.prefs.still),
            ),
            (
                m.tr("红白机卡壳", "NES shell"),
                if m.prefs.nes { "NES" } else { "FC" },
            ),
            (
                if m.source == Source::Tour {
                    m.tr("结束导览", "End tour")
                } else {
                    m.tr("离线导览", "Offline tour")
                },
                self.confirm(),
            ),
            (m.tr("刷新馆藏", "Refresh library"), self.confirm()),
        ];
        let count = labels.len() - usize::from(m.source == Source::Tour);
        for (i, (key, val)) in labels[..count].iter().enumerate() {
            let y = top + 64. + i as f32 * (282. / count as f32);
            let selected = m.menu == Some(i);
            if selected {
                panel(l.cell(left + 13., y - 16., width - 26., 32.), c.brass)
            }
            let ink = if selected { c.button } else { c.ink };
            l.text(15., ink).at((left + 28.) * l.u, y * l.u, key);
            l.bold(15., if selected { ink } else { c.brass }).right(
                (left + width - 28.) * l.u,
                y * l.u,
                val,
            )
        }
    }
    fn footer(&self) {
        let (l, m) = (self.l, self.m);
        let (w, h, c) = (l.w, l.h, l.c);
        let y = h - 14.;
        bar(l.cell(0., h - 29., w, 0.8), c.line);
        let footer = if m.menu.is_some() {
            m.tr(
                "方向键调整   ·   START 关闭",
                "D-pad to adjust   ·   START close",
            )
        } else if m.inspect {
            m.tr(
                "右摇杆 旋转    ·    L / R 翻面    ·    SELECT 收藏",
                "Stick  Turn      L / R  Flip      SELECT  Favorite",
            )
        } else {
            m.tr(
                "L / R 换厅    L2 视图    R2 灯光    SELECT 收藏    START 设置",
                "L / R  Halls     L2  View     R2  Light     SELECT  Save     START  Setup",
            )
        };
        let count = format!(
            "{:02} / {:02}",
            if m.items.is_empty() { 0 } else { m.cursor + 1 },
            m.items.len()
        );
        l.bold(12.5, c.brass).at(17. * l.u, y * l.u, &count);
        l.text(12.4, c.muted)
            .draw(w * 0.5 * l.u, y * l.u, 0.5, footer, (w - 182.) * l.u);
        let back = if m.menu.is_some() || m.inspect || m.prefs.hall != 0 {
            m.tr("返回", "Back")
        } else {
            m.tr("离开", "Exit")
        };
        l.text(13., c.muted).right(
            (w - 17.) * l.u,
            y * l.u,
            &format!("{}  {back}", self.back()),
        );
    }
}
