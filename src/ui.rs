//! A single logical gallery wall shared by wide, square and 4:3 screens.
mod desk;
use crate::{
    catalog::{Availability, Game},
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
            0x0e0f12, 0xfaf5eb, 0xccc6bf, 0xf0cd88, 0x343332, 0x1e1e22, 0x20180f,
        ],
        Theme::Ivory => [
            0xf1eada, 0x2a221a, 0x574934, 0x835822, 0xcfc2ac, 0xe8decc, 0xfff7e3,
        ],
        Theme::Walnut => [
            0x211410, 0xfff1dc, 0xe5cbae, 0xffbf73, 0x553a29, 0x39251b, 0x25130b,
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
    dock: crate::insert::Dock,
    theater: Option<crate::theater::Theater>,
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
    fn key(&self, x: f32, y: f32, w: f32, label: &str) {
        panel(self.cell(x - w * 0.5, y - 13., w, 26.), self.c.line);
        self.caption(x, y, w - 3., 19., self.c.ink, label)
    }
    fn cta(&self, x: f32, y: f32, width: f32, key: &str, label: &str, accent: Color) {
        let c = self.c;
        round(self.cell(x - width / 2., y - 21., width, 42.), accent);
        let key_x = x - width / 2. + 24.;
        round(self.cell(key_x - 14., y - 14., 28., 28.), c.button);
        self.caption(key_x, y, 24., 21., accent, key);
        self.caption(x + 15., y, width - 55., 23., c.button, label)
    }
    fn hint(&self, x: f32, y: f32, key: &str, label: &str) {
        self.key(x + 14., y, 28., key);
        self.bold(21., self.c.ink)
            .at((x + 36.) * self.u, y * self.u, label)
    }
}
const BAR: f32 = 60.;
const FOOT: f32 = 66.;
const LABEL: f32 = 60.;
const TITLE: f32 = 42.;
const TAB: f32 = 21.;
const ROW: f32 = 22.;
const FORMAT_ICONS: [&str; 3] = ["\u{e1da}", "\u{e464}", "\u{e2f0}"];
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
            fonts: Type::new(assets, &m.games, m.selected()),
            plates: [
                Plate::new(&root, "night", "vitrine.png"),
                Plate::new(&root, "ivory", "ivory_arch.png"),
                Plate::new(&root, "walnut", "jewel_cart.png"),
            ],
            word: Texture::load(&root.join("word.png")),
            swap,
            dock: crate::insert::Dock::new(&root),
            theater: (m.source == Source::Tour).then(|| crate::theater::Theater::new(assets)),
        }
    }
    pub fn draw(&mut self, m: &Museum, sw: i32, sh: i32) {
        self.covers.advance();
        if let Some(g) = m.selected() {
            let _ = self.covers.get(g);
        }
        let u = (sw as f32 / 640.).min(sh as f32 / 480.);
        let (w, h) = (sw as f32 / u, sh as f32 / u);
        let c = palette(m.prefs.theme);
        let l = Layout {
            u,
            w,
            h,
            c,
            f: &self.fonts,
        };
        let plate = &self.plates[m.prefs.theme as usize];
        let content = Content {
            plate,
            l: &l,
            m,
            swap: self.swap,
        };
        unsafe {
            rl::BeginDrawing();
            rl::ClearBackground(c.wall)
        }
        if let Some(p) = m.launch {
            image(plate.wall.0, l.cell(0., 0., w, h), WHITE);
            self.dock
                .draw(m, p, &mut self.objects, &mut self.covers, self.fonts.bold);
        } else if m.screening
            && let Some(theater) = self.theater.as_ref()
        {
            content.screening(theater)
        } else {
            image(plate.wall.0, l.cell(0., BAR, w, h - BAR - FOOT), WHITE);
            content.header(self.word.0);
            if let Some(search) = &m.search {
                content.keyboard(search, &mut self.covers);
            } else if m.menu.is_some() {
                content.drawer()
            } else if let Some(g) = m.selected() {
                if m.detail {
                    content.journal(g, &mut self.objects, &mut self.covers);
                } else {
                    if m.inspect && m.case_open > 0. {
                        self.dock
                            .preview(m, &mut self.objects, &mut self.covers, self.fonts.bold);
                    } else if m.inspect || m.prefs.view != View::Wall {
                        content.stage(&mut self.objects, &mut self.covers)
                    }
                    if !m.inspect {
                        match m.prefs.view {
                            View::Wall => content.wall(&mut self.objects, &mut self.covers),
                            View::List => content.list(&mut self.covers),
                            View::Stage => {}
                        }
                    }
                    content.plaque(g);
                }
            } else {
                content.empty()
            }
            content.footer();
            if m.arrival > 0. {
                bar(
                    l.cell(0., 0., w, h),
                    alpha(c.wall, (m.arrival * m.arrival * 156.) as u8),
                );
            }
            if let Some((s, time)) = &m.message {
                let width = (l.bold(20., c.button).width(s) / u + 36.).min(w - 42.);
                let y = BAR + 31. + (1. - (time * 8.).min(1.)) * 5.;
                round(l.cell((w - width) / 2., y - 18., width, 36.), c.brass);
                l.caption(w / 2., y, width - 16., 20., c.button, s)
            }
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
        let (l, m) = (self.l, self.m);
        let (c, w) = (l.c, l.w);
        let y = BAR / 2.;
        image(self.plate.logo.0, l.cell(17., 11., 38., 38.), WHITE);
        let brand = 133.;
        let height = brand * word.height as f32 / word.width as f32;
        if m.narrowed() && m.menu.is_none() && !m.detail {
            let label = if m.query.is_empty() {
                self.filter_name()
            } else {
                &m.query
            };
            l.bold(22., c.brass)
                .draw(65. * l.u, y * l.u, 0., label, 125. * l.u);
        } else if m.device.online.is_some() || m.device.percent.is_some() {
            self.metrics();
        } else {
            image(word, l.cell(64., y - height / 2., brand, height), c.ink);
        }
        bar(l.cell(0., BAR - 1., w, 1.), c.line);
        if m.menu.is_some() {
            self.drawer_header();
            return;
        }
        if m.detail {
            l.caption(
                w * 0.5,
                y,
                w - 410.,
                24.,
                c.brass,
                m.tr("馆藏手记", "Journal"),
            );
            l.bold(20., c.ink).right(
                (w - 20.) * l.u,
                y * l.u,
                m.tr("L / R   翻页", "L / R   Page"),
            );
            return;
        }
        if m.inspect {
            let g = m.selected().unwrap();
            l.caption(w * 0.5, y, w - 420., 22., c.brass, g.platform.core());
            if !m.case_goal {
                l.text(21., c.ink).right(
                    (w - 20.) * l.u,
                    y * l.u,
                    m.tr("L / R   翻面", "L / R   Flip"),
                );
            }
            return;
        }
        if m.games.is_empty() {
            return;
        }
        // A single tab strip. Omit empty systems and center the remaining
        // labels between actual shoulder keys, even with a one-game library.
        let width = (w - 260.).min(540.);
        let mid = (w + 170.) * 0.5;
        let tab_widths = [48., 46., 34., 46., 40., 50., 40., 46., 30.];
        let sum: f32 = tab_widths
            .iter()
            .enumerate()
            .filter(|(i, _)| m.has_hall(*i))
            .map(|(_, v)| v)
            .sum();
        let scale = ((width - 54.) / sum).min(1.36);
        let tab_size = if scale < 0.92 { 19. } else { TAB };
        let mut left = mid - sum * scale / 2.;
        l.key(left - 18., y, 26., "L");
        l.key(mid + sum * scale / 2. + 18., y, 26., "R");
        for (i, span) in tab_widths.into_iter().enumerate() {
            if !m.has_hall(i) {
                continue;
            }
            let span = span * scale;
            let active = i == m.prefs.hall;
            if active {
                round(l.cell(left + 1., y - 17., span - 2., 34.), c.brass)
            }
            let name = if i == state::FAVORITES {
                "\u{e2a8}"
            } else if i == 7 && l.bold(tab_size, c.ink).width(m.hall_name(i)) / l.u > span - 5. {
                "WS"
            } else {
                m.hall_name(i)
            };
            l.caption(
                left + span / 2.,
                y,
                span - 5.,
                if i == state::FAVORITES { 25. } else { tab_size },
                if active { c.button } else { c.ink },
                name,
            );
            left += span
        }
        if m.prefs.music > 0 {
            for i in 0..5 {
                let k = i as f32;
                let h = if m.prefs.still {
                    [7., 15., 21., 11., 8.][i]
                } else {
                    6. + (m.elapsed * (3.2 + k * 0.43) + k * 1.74).cos().abs() * 15.
                };
                bar(l.cell(w - 37. + 4.6 * k, y - h / 2., 2.35, h), c.brass)
            }
        } else {
            l.center(w - 26., y, 23., c.muted, "\u{e45a}")
        }
    }
    fn stage(&self, objects: &mut Exhibits, cache: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let (w, h, c) = (l.w, l.h, l.c);
        let area = h - BAR - FOOT - LABEL;
        let list = m.prefs.view == View::List && !m.inspect;
        let center = if list { w * 0.744 } else { w * 0.5 };
        let cy = BAR + area * 0.44;
        let diam = if list {
            w * 0.424
        } else {
            w * (0.49 + 0.065 * m.zoom)
        }
        .min(area * 1.16);
        let base_y = BAR + area * 0.858;
        image(
            self.plate.dais.0,
            l.cell(
                center - diam / 2.,
                base_y - diam * 0.092,
                diam,
                diam * 0.194,
            ),
            WHITE,
        );
        if !m.prefs.still && m.fast <= 0. {
            for i in 1..=23 {
                let idx = i as f32;
                let t = m.elapsed * 0.45 + idx * 4.7;
                let x = center + (idx * 4.1).sin() * diam * 0.618 + t.cos() * 5.;
                let y = BAR + 12. + (idx * 9.1).cos().abs() * area * 0.72 + t.sin() * 6.;
                bar(
                    l.cell(x, y, 1.35, 1.35),
                    alpha(c.brass, (56. + t.cos() * 46.) as u8),
                )
            }
        }
        let len = m.items.len();
        let single = m.inspect || list || len == 1;
        // Both directions remain continuous when a selection wraps. When
        // there are two pieces, show the other on both sides of the carousel.
        for j in [-2_i32, 2, -1, 1, 0] {
            if single && j != 0 {
                continue;
            }
            let delta = if single { 0. } else { j as f32 + m.slide };
            let d = delta.abs();
            if d > 1.57 {
                continue;
            }
            let slot = (m.cursor as i32 + j).rem_euclid(len as i32) as usize;
            let g = &m.games[m.items[slot]];
            let f = 1. - d.min(1.);
            let focus = f * f * (3. - 2. * f);
            let a = exhibit::aspect(g.platform, m.prefs.boxed, m.prefs.nes);
            let max_w = if list {
                w * 0.412
            } else {
                w * (0.475 + 0.11 * m.zoom)
            };
            let max_h = area * (0.685 + 0.10 * m.zoom);
            // Keep side pieces clear of the shoulder hints and of the lid.
            let width =
                (max_h / a).min(max_w).min(area * (1.05 + 0.14 * m.zoom)) * (0.54 + focus * 0.46);
            let idle = if m.inspect || m.prefs.still { 0. } else { 1. };
            let t = m.elapsed;
            let x = center + delta * w * 0.349;
            let y = cy + (1. - focus) * area * 0.036 + (t * 1.5).sin() * 2.2 * idle * focus;
            let swing = if m.prefs.still { 0. } else { m.flip };
            let yaw = focus * (-0.24 + m.yaw + (t * 0.73).sin() * 0.105 * idle + swing * 1.40)
                - (1. - focus) * delta.signum() * 0.61;
            // Keep the actual 3D housings in view during repeat. Only the
            // destination can start a decode until the controls settle.
            let art = if j != 0 && m.fast > 0. {
                cache.cached(g)
            } else {
                cache.get(g)
            };
            let ambient = if m.prefs.still || m.fast > 0. || j != 0 || cache.pending(g) {
                0.
            } else {
                m.idle
            };
            let pose = Pose {
                x: x * l.u,
                y: y * l.u,
                width: width * l.u * (1. - 0.085 * swing),
                yaw,
                pitch: focus * (0.115 + m.pitch + (t * 0.65).sin() * 0.035 * idle),
                roll: 0.035 * focus,
                light: (0.54 + 0.46 * focus) * (1. - 0.62 * (d - 1.).max(0.)),
                boxed: m.prefs.boxed,
                nes: m.prefs.nes,
                ambient,
            };
            objects.draw(g, l.f.bold, art, pose)
        }
        if m.inspect {
            for (x, s) in [(w * 0.12, "\u{e138}"), (w * 0.88, "\u{e13a}")] {
                l.center(x, cy, 29., c.brass, s)
            }
        }
    }
    // The same short caption replaces Start on the focused exhibit and
    // identifies unavailable cartridges before selection in both dense views.
    fn status(&self, g: &Game) -> Option<(&'static str, Color)> {
        let m = self.m;
        let light = m.prefs.theme == Theme::Ivory;
        let missing = rgb(if light { 0x97392a } else { 0xffa492 });
        Some(match g.availability {
            Availability::Ready => return None,
            Availability::MissingRom => (m.tr("缺 ROM", "No ROM"), missing),
            Availability::MissingData => (m.tr("缺资源", "No data"), missing),
            Availability::Offline => (
                m.tr("卡离线", "Offline"),
                rgb(if light { 0x285a80 } else { 0x9ed6ff }),
            ),
            Availability::ExternalRom => (m.tr("需 ROM", "Link ROM"), self.l.c.muted),
            Availability::Unverified => (m.tr("待确认", "Check"), self.l.c.muted),
        })
    }
    fn badge(&self, x: f32, y: f32, label: &str, accent: Color) {
        let l = self.l;
        round(l.cell(x - 43., y - 13., 86., 26.), accent);
        l.caption(x, y, 80., 18., l.c.button, label);
    }
    fn wall(&self, objects: &mut Exhibits, cache: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let (w, c) = (l.w, l.c);
        let cols = state::cols((w * l.u).round() as i32, (l.h * l.u).round() as i32);
        let rows = if l.h > 570. { 3 } else { 2 };
        let page = cols * rows;
        let first = m.cursor / page * page;
        let cw = (w - 32.) / cols as f32;
        let ch = (l.h - BAR - FOOT - LABEL - 4.) / rows as f32;
        for i in first..(first + page).min(m.items.len()) {
            let g = &m.games[m.items[i]];
            let j = i - first;
            let x = 16. + (j % cols) as f32 * cw;
            let y = BAR + 7. + (j / cols) as f32 * ch;
            let selected = i == m.cursor;
            let d = (ch - 41.).min(cw - 15.);
            let a = x + (cw - d) / 2.;
            let r = l.cell(a - 4., y, d + 8., d + 8.);
            if selected {
                panel(r, c.brass)
            }
            let cover = if m.fast > 0. && !selected {
                cache.cached(g)
            } else {
                cache.get(g)
            };
            if let Some(t) = cover {
                square(t, a * l.u, (y + 4.) * l.u, d * l.u)
            } else {
                panel(l.cell(a, y + 4., d, d), c.field);
                if cache.pending(g) {
                    l.center(x + cw / 2., y + 4. + d / 2., 32., c.muted, "\u{e1da}");
                } else {
                    // The printed miniature is the exhibit's own label even on
                    // the wall. Keep non-selected thumbnails still.
                    objects.draw(
                        g,
                        l.f.bold,
                        None,
                        Pose {
                            x: (a + d / 2.) * l.u,
                            y: (y + 4. + d / 2.) * l.u,
                            width: d * l.u * 0.91 / exhibit::aspect(g.platform, true, m.prefs.nes),
                            yaw: 0.,
                            pitch: 0.,
                            roll: 0.,
                            light: if selected { 1. } else { 0.88 },
                            ambient: if selected && !m.prefs.still {
                                m.idle
                            } else {
                                0.
                            },
                            boxed: true,
                            nes: m.prefs.nes,
                        },
                    )
                }
            }
            if let Some((label, accent)) = self.status(g) {
                self.badge(x + cw / 2., y + d - 10., label, accent);
            }
            if m.prefs.fav.contains(&g.id) {
                round(l.cell(a + d - 24., y + 6., 22., 22.), c.wall);
                l.center(a + d - 13., y + 17., 18., c.brass, "\u{e46a}")
            }
            l.caption(
                x + cw / 2.,
                y + d + 21.,
                cw - 9.,
                20.,
                if selected { c.brass } else { c.ink },
                &g.title,
            );
        }
    }
    fn list(&self, cache: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let c = l.c;
        let width = l.w * 0.463;
        let n = state::list_rows((l.w * l.u).round() as i32, (l.h * l.u).round() as i32);
        let first = m
            .cursor
            .saturating_sub(n / 2)
            .min(m.items.len().saturating_sub(n));
        let height = (l.h - BAR - FOOT - LABEL - 10.) / n as f32;
        for (index, &k) in m.items.iter().skip(first).take(n).enumerate() {
            let g = &m.games[k];
            let focused = first + index == m.cursor;
            let y = BAR + 8. + height * (index as f32 + 0.5);
            panel(
                l.cell(17., y - height / 2. + 2., width, height - 4.),
                if focused {
                    c.brass
                } else {
                    alpha(c.field, 210)
                },
            );
            let ink = if focused { c.button } else { c.ink };
            let cover = if m.fast > 0. && !focused {
                cache.cached(g)
            } else {
                cache.get(g)
            };
            if let Some(t) = cover {
                square(t, 26. * l.u, (y - 19.) * l.u, 38. * l.u)
            } else {
                l.center(45., y, 24., ink, "\u{e1da}")
            }
            let fav = m.prefs.fav.contains(&g.id);
            let mut space = width - if fav { 97. } else { 66. };
            if let Some((label, accent)) = self.status(g) {
                self.badge(75. + space - 43., y, label, accent);
                space -= 92.;
            }
            l.bold(ROW, ink)
                .draw(75. * l.u, y * l.u, 0., &g.title, space * l.u);
            if fav {
                l.center(width - 3., y, 20., ink, "\u{e46a}")
            }
        }
    }
    fn plaque(&self, g: &Game) {
        let (l, m) = (self.l, self.m);
        let (w, h, c) = (l.w, l.h, l.c);
        let y = h - FOOT - LABEL / 2.;
        let platform = if g.platform == crate::catalog::Platform::Nes {
            m.hall_name(4)
        } else {
            g.platform.label()
        };
        let badge_w = (l.bold(20., c.brass).width(platform) / l.u + 16.).clamp(60., 88.);
        let num = format!("{} / {}", m.cursor + 1, m.items.len());
        let size = l.bold(20., c.muted).width(&num) / l.u;
        let inset = (size + 28.).clamp(92., 140.).max(badge_w + 30.);
        panel(l.cell(19., y - 15., badge_w, 30.), c.field);
        l.caption(19. + badge_w * 0.5, y, badge_w - 4., 20., c.brass, platform);
        l.bold(20., c.muted)
            .draw((w - 20.) * l.u, y * l.u, 1., &num, (inset - 24.) * l.u);
        let still = m.prefs.still || m.menu.is_some();
        l.bold(TITLE, c.ink).title(
            w * 0.5 * l.u,
            y * l.u,
            (w - 2. * inset) * l.u,
            &g.title,
            m.idle,
            still,
        );
    }
    fn empty(&self) {
        let (l, m) = (self.l, self.m);
        let c = l.c;
        let x = l.w / 2.;
        let y = l.h * 0.49;
        image(
            self.plate.logo.0,
            l.cell(x - 46., y - 118., 92., 92.),
            WHITE,
        );
        let (title, sub, action) = if m.narrowed() && !m.games.is_empty() {
            (
                m.tr("这里还没有游戏", "No matches"),
                m.tr("换个筛选条件试试", "Try a different filter"),
                m.tr("全部", "All"),
            )
        } else if !m.games.is_empty() {
            (
                m.tr("暂无收藏", "No favorites"),
                m.tr("SELECT 收藏卡带", "SELECT to save a favorite"),
                m.tr("全部", "All"),
            )
        } else if matches!(m.source, Source::Setup | Source::Unavailable) {
            (
                m.tr("未连接游戏库", "Library unavailable"),
                m.tr("请允许读取和启动应用", "Allow Read apps and Launch apps"),
                m.tr("导览", "Tour"),
            )
        } else {
            (
                m.tr("暂无卡带", "No cartridges"),
                m.tr("安装 RAG 游戏后刷新", "Install a RAG game, then refresh"),
                m.tr("导览", "Tour"),
            )
        };
        l.caption(x, y, l.w - 50., 36., c.ink, title);
        l.caption(x, y + 43., l.w - 48., 22., c.muted, sub);
        l.cta(x, y + 100., 142., self.confirm(), action, c.brass)
    }
    fn footer(&self) {
        let (l, m) = (self.l, self.m);
        let (w, c, y) = (l.w, l.c, l.h - FOOT / 2.);
        bar(l.cell(0., l.h - FOOT, w, 1.), c.line);
        if let Some(search) = &m.search {
            self.search_footer(search);
            return;
        }
        if m.rom_prompt {
            let text = m.tr(
                "请先在系统游戏详情里绑定 ROM",
                "Link your ROM in the game's system details first",
            );
            let width = (l.bold(21., c.ink).width(text) / l.u + 36.).min(w - 42.);
            round(l.cell((w - width) / 2., BAR + 13., width, 38.), c.field);
            l.caption(w / 2., BAR + 32., width - 16., 21., c.ink, text);
            l.hint(w / 2. - 188., y, self.back(), m.tr("返回", "Back"));
            l.cta(
                w / 2. + 78.,
                y,
                224.,
                "X",
                m.tr("已绑定，启动", "Linked · Play"),
                c.brass,
            );
            return;
        }
        if m.menu.is_some() || m.selected().is_none() {
            if m.menu.is_some() {
                l.hint(24., y, self.confirm(), m.tr("确认", "OK"));
                l.center(
                    w / 2.,
                    y,
                    21.,
                    c.muted,
                    if m.tab == state::Tab::Options
                        || m.tab == state::Tab::Library && matches!(m.menu, Some(1 | 2))
                    {
                        m.tr("‹   调整   ›", "‹   Adjust   ›")
                    } else {
                        m.tr("L / R   换页", "L / R   Tabs")
                    },
                );
            } else {
                l.text(20., c.ink)
                    .at(24. * l.u, y * l.u, m.tr("START  设置", "START  Settings"))
            }
            l.hint(w - 103., y, self.back(), m.tr("返回", "Back"));
            return;
        }
        let mid = w / 2.;
        let stretch = (w / 640.).min(1.25);
        let (a, b) = if m.inspect || m.detail {
            (self.back(), m.tr("返回", "Back"))
        } else {
            ("X", m.tr("细赏", "Inspect"))
        };
        l.hint(mid - 298. * stretch, y, a, b);
        if !m.detail {
            l.hint(
                mid - 181. * stretch,
                y,
                "Y",
                if m.prefs.boxed {
                    m.tr("卡带", "Cart")
                } else {
                    m.tr("盒装", "Box")
                },
            );
        }
        let primary = match m.source {
            Source::Library => m.tr("启动", "Start"),
            Source::Tour => m.tr("试映", "Preview"),
            Source::Preview => m.tr("试用", "Preview"),
            _ => m.tr("授权", "Access"),
        };
        if let Some((label, accent)) = m.selected().and_then(|g| self.status(g)) {
            let action = if m.can_open
                && m.selected().is_some_and(|g| {
                    matches!(
                        g.availability,
                        Availability::MissingRom | Availability::MissingData
                    )
                }) {
                if m.prefs.view == View::Stage || m.inspect || m.detail {
                    self.badge(mid, BAR + 28., label, accent);
                }
                m.tr("详情", "Details")
            } else {
                label
            };
            l.cta(mid, y, 158., self.confirm(), action, accent);
        } else {
            l.cta(mid, y, 148., self.confirm(), primary, c.brass);
        }
        if m.inspect && !m.detail {
            l.hint(mid + 99. * stretch, y, "L2", m.tr("手记", "Journal"));
            l.hint(
                mid + 210. * stretch,
                y,
                "R2",
                if m.case_goal {
                    m.tr("合盒", "Close")
                } else {
                    m.tr("开盒", "Open")
                },
            );
            return;
        }
        let favorite = m.selected().is_some_and(|g| m.prefs.fav.contains(&g.id));
        l.key(mid + 133. * stretch, y, 69., "SELECT");
        l.center(
            mid + 186. * stretch,
            y,
            26. + if m.prefs.still { 0. } else { 4. * m.flash },
            if favorite { c.brass } else { c.muted },
            if favorite { "\u{e46a}" } else { "\u{e2a8}" },
        );
        if m.detail {
            return;
        }
        l.key(mid + 249. * stretch, y, 61., "START");
        l.center(mid + 296. * stretch, y, 25., c.ink, "\u{e270}")
    }
    fn screening(&self, theater: &crate::theater::Theater) {
        let (l, m) = (self.l, self.m);
        let (w, h, c) = (l.w, l.h, l.c);
        let Some(g) = m.selected() else { return };
        let width = (w - 18.).min((h - 112.) * 1.6);
        let height = width / 1.6;
        let frame = l.cell((w - width) * 0.5, (h - height) * 0.5 - 4., width, height);
        l.bold(23., c.ink)
            .draw(20. * l.u, 24. * l.u, 0., &g.title, (w - 178.) * l.u);
        l.bold(21., c.brass).right(
            (w - 22.) * l.u,
            24. * l.u,
            if m.parallax { "HD-2D" } else { "2D" },
        );
        theater.draw(
            frame,
            if m.prefs.still { 0. } else { m.idle },
            m.preview_offset,
            m.parallax,
            g.serial,
        );
        let y = h - 29.;
        l.hint(22., y, self.back(), m.tr("返回", "Back"));
        l.cta(
            w / 2.,
            y,
            150.,
            self.confirm(),
            if m.parallax { "2D" } else { "HD-2D" },
            c.brass,
        );
        l.bold(20., c.muted)
            .right((w - 22.) * l.u, y * l.u, m.tr("导览", "Tour"));
    }
}
