//! A compact drawer and a printed collection card. All sizes are logical px.
use super::*;
use crate::{
    catalog::Platform,
    journal,
    state::{Filter, KEYS, Order, Search, Tab},
};

impl Content<'_> {
    pub(super) fn filter_name(&self) -> &'static str {
        let m = self.m;
        match m.prefs.filter {
            Filter::All => m.tr("全部", "All"),
            Filter::Ready => m.tr("只看可玩", "Playable"),
            Filter::Played => m.tr("玩过的", "Played"),
            Filter::Incomplete => m.tr("待补齐", "Not ready"),
        }
    }
    fn sort_name(&self) -> &'static str {
        let m = self.m;
        match m.prefs.order {
            Order::Shelf => m.tr("可玩优先", "Ready first"),
            Order::Recent => m.tr("最近游玩", "Last played"),
            Order::Time => m.tr("游玩时长", "Play time"),
            Order::Title => m.tr("名字 A–Z", "Name A–Z"),
            Order::Series => m.tr("同系列", "Series"),
        }
    }
    pub(super) fn drawer_header(&self) {
        let (m, l) = (self.m, self.l);
        let y = BAR / 2.;
        let c = l.c;
        if let Some(search) = &m.search {
            let title = if search.jump {
                m.tr("首字母定位", "Jump to letter")
            } else {
                m.tr("搜索全部", "Find a game")
            };
            l.bold(26., c.ink).right((l.w - 24.) * l.u, y * l.u, title);
            return;
        }
        let names = [
            m.tr("馆藏", "Library"),
            m.tr("偏好", "Options"),
            m.tr("系统", "System"),
        ];
        let n = if m.can_open { 3 } else { 2 };
        let width = (l.w - 310.).min(380.);
        let d = width / n as f32;
        let start = l.w - 58. - width;
        l.key(start - 20., y, 26., "L");
        l.key(l.w - 30., y, 26., "R");
        for (i, name) in names[..n].iter().enumerate() {
            let focus = i == m.tab as usize;
            let x = start + d * i as f32;
            if focus {
                round(l.cell(x + 4., y - 17., d - 8., 34.), c.brass);
            }
            l.caption(
                x + d * 0.5,
                y,
                d - 14.,
                22.,
                if focus { c.button } else { c.ink },
                name,
            );
        }
    }
    pub(super) fn drawer(&self) {
        let (m, l) = (self.m, self.l);
        let c = l.c;
        let width = (l.w - 76.).min(590.);
        let x = (l.w - width) / 2.;
        let n = m.menu_len();
        let pitch = ((l.h - BAR - FOOT - 22.) / n as f32).min(58.);
        let top = (l.h - FOOT + BAR - pitch * n as f32) / 2.;
        let music = format!("{}%", m.prefs.music * 10);
        let toggle = |v: bool| {
            if v {
                m.tr("开", "On")
            } else {
                m.tr("关", "Off")
            }
        };
        let total = format!("{} / {}", m.items.len(), m.games.len());
        let labels = match m.tab {
            Tab::Library => [
                (
                    m.tr("搜索全部", "Find a game"),
                    if m.query.is_empty() {
                        m.tr("拼音 · A–Z", "A–Z · 0–9")
                    } else {
                        &m.query
                    },
                ),
                (m.tr("筛选", "Show"), self.filter_name()),
                (m.tr("排列", "Sort"), self.sort_name()),
                (m.tr("首字母定位", "Jump to letter"), "A–Z"),
                (
                    m.tr("馆藏手记", "Play journal"),
                    m.selected().map_or("—", |g| g.title.as_str()),
                ),
                (
                    if m.source == Source::Tour {
                        m.tr("结束导览", "End tour")
                    } else {
                        m.tr("离线导览", "Tour")
                    },
                    self.confirm(),
                ),
                (m.tr("刷新", "Refresh"), total.as_str()),
            ],
            Tab::Options => [
                (
                    m.tr("灯光", "Lighting"),
                    match m.prefs.theme {
                        Theme::Night => m.tr("夜场", "Midnight"),
                        Theme::Ivory => m.tr("象牙白", "Ivory"),
                        Theme::Walnut => m.tr("胡桃木", "Walnut"),
                    },
                ),
                (
                    m.tr("视图", "View"),
                    match m.prefs.view {
                        View::Stage => m.tr("展台", "Stage"),
                        View::Wall => m.tr("展柜", "Wall"),
                        View::List => m.tr("目录", "List"),
                    },
                ),
                (m.tr("音乐", "Music"), music.as_str()),
                (m.tr("音效", "Sound"), toggle(m.prefs.fx)),
                (m.tr("震动", "Rumble"), toggle(m.prefs.rumble)),
                (m.tr("减少动效", "Reduce motion"), toggle(m.prefs.still)),
                (
                    m.tr("卡壳", "Shell"),
                    if m.prefs.nes { "NES" } else { "FC" },
                ),
            ],
            Tab::System => [
                (
                    m.tr("游戏详情", "Game details"),
                    m.selected().map_or("—", |g| g.title.as_str()),
                ),
                (m.tr("掌机商店", "Store"), "Gizlet"),
                (m.tr("扫描游戏资源", "Scan game files"), "TF2"),
                (m.tr("系统设置", "Settings"), "Gizlet OS"),
                ("", ""),
                ("", ""),
                ("", ""),
            ],
        };
        panel(
            l.cell(x - 7., top - 6., width + 14., pitch * n as f32 + 12.),
            alpha(c.field, 246),
        );
        for (i, (title, value)) in labels[..n].iter().enumerate() {
            let focus = m.menu == Some(i);
            let y = top + (i as f32 + 0.5) * pitch;
            if focus {
                panel(l.cell(x, y - pitch / 2. + 1., width, pitch - 2.), c.brass);
            }
            let disabled = m.selected().is_none()
                && ((m.tab == Tab::Library && i == 4) || (m.tab == Tab::System && i == 0))
                || m.games.is_empty() && m.tab == Tab::Library && matches!(i, 0 | 3);
            let ink = if focus { c.button } else { c.ink };
            let accent = if focus { ink } else { c.brass };
            let adjust = m.tab == Tab::Options || m.tab == Tab::Library && matches!(i, 1 | 2);
            l.bold(24., if disabled { alpha(ink, 145) } else { ink })
                .draw((x + 21.) * l.u, y * l.u, 0., title, (width * 0.46) * l.u);
            if m.tab == Tab::Options && i == 1 {
                l.center(
                    x + width * 0.55,
                    y,
                    24.,
                    accent,
                    FORMAT_ICONS[m.prefs.view as usize],
                );
            }
            if m.tab == Tab::Options && i == 2 {
                for step in 0..10 {
                    let level = if step < m.prefs.music {
                        accent
                    } else {
                        alpha(accent, 55)
                    };
                    bar(
                        l.cell(x + width * 0.5 + step as f32 * 10., y - 5., 6., 11.),
                        level,
                    );
                }
            }
            let right = x + width - 20.;
            if adjust {
                l.center(right - 140., y, 24., accent, "‹");
                l.center(right, y, 24., accent, "›");
                l.caption(right - 70., y, 121., 22., accent, value);
            } else {
                l.bold(21., accent).draw(
                    right * l.u,
                    y * l.u,
                    1.,
                    value,
                    (width * 0.48 - 16.) * l.u,
                );
            }
        }
    }
    pub(super) fn keyboard(&self, search: &Search, covers: &mut Covers) {
        let (l, m) = (self.l, self.m);
        let c = l.c;
        let w = (l.w - 40.).min(820.);
        let x = (l.w - w) * 0.5;
        let top = BAR + 12.;
        let h = l.h - BAR - FOOT - 24.;
        let left = (w * 0.485).min(360.);
        let col = left / 6.;
        let right = x + left + 16.;
        let width = w - left - 16.;
        let key = KEYS[search.key] as char;
        let title = if search.jump {
            key.to_string()
        } else if search.text.is_empty() {
            m.tr("拼音或英文", "Pinyin or English").to_owned()
        } else {
            search.text.clone()
        };
        panel(l.cell(x, top, left, 45.), c.field);
        l.bold(25., c.brass).draw(
            (x + 15.) * l.u,
            (top + 22.) * l.u,
            0.,
            &title,
            (left - 30.) * l.u,
        );
        let row = ((h - 53.) / 6.).min(66.);
        for (k, code) in KEYS.iter().enumerate() {
            let focus = k == search.key;
            let x = x + (k % 6) as f32 * col;
            let y = top + 53. + (k / 6) as f32 * row;
            let field = l.cell(x + 2., y + 2., col - 4., row - 4.);
            if focus {
                panel(field, c.brass)
            } else {
                bar(field, alpha(c.field, 233))
            }
            l.caption(
                x + 0.5 * col,
                y + 0.5 * row,
                col - 4.,
                27.,
                if focus { c.button } else { c.ink },
                (*code as char).encode_utf8(&mut [0; 4]),
            );
        }
        panel(l.cell(right, top, width, h), alpha(c.field, 243));
        l.key(right + 23., top + 22., 27., "L");
        l.key(right + width - 23., top + 22., 27., "R");
        let count = search.hits.len();
        if count == 0 {
            l.caption(
                right + width / 2.,
                top + h / 2.,
                width - 20.,
                24.,
                c.muted,
                m.tr("没有找到", "No matches"),
            );
            return;
        }
        l.caption(
            right + width * 0.5,
            top + 22.,
            width - 86.,
            22.,
            c.ink,
            &format!("{} / {}", search.row + 1, count),
        );
        let visible = if h > 450. { 7 } else { 5 };
        let first = search
            .row
            .saturating_sub(visible / 2)
            .min(count.saturating_sub(visible));
        let dy = ((h - 53.) / visible as f32).min(84.);
        for (i, &index) in search.hits.iter().skip(first).take(visible).enumerate() {
            let y = top + 49. + (i as f32 + 0.5) * dy;
            let focus = i + first == search.row;
            let g = &m.games[index];
            if focus {
                panel(
                    l.cell(right + 6., y - dy / 2. + 1., width - 12., dy - 2.),
                    c.brass,
                );
            }
            let ink = if focus { c.button } else { c.ink };
            if let Some(t) = covers.get(g) {
                square(t, (right + 14.) * l.u, (y - 18.) * l.u, 36. * l.u)
            } else {
                l.center(right + 32., y, 23., ink, "\u{e1da}")
            }
            l.bold(22., ink).draw(
                (right + 59.) * l.u,
                y * l.u,
                0.,
                &g.title,
                (width - 76.) * l.u,
            );
            if g.availability != Availability::Ready {
                bar(
                    l.cell(right + width - 13., y - 9., 3., 18.),
                    if focus { c.button } else { c.brass },
                );
            }
        }
    }
    pub(super) fn search_footer(&self, search: &Search) {
        let (m, l) = (self.m, self.l);
        let y = l.h - FOOT * 0.5;
        let mid = l.w * 0.5;
        l.hint(mid - 290., y, self.back(), m.tr("返回", "Back"));
        if search.jump {
            l.cta(
                mid,
                y,
                160.,
                self.confirm(),
                m.tr("定位", "Jump"),
                l.c.brass,
            );
            l.center(
                mid + 210.,
                y,
                21.,
                l.c.muted,
                m.tr("L / R   选游戏", "L / R   Pick"),
            );
        } else {
            l.hint(mid - 179., y, self.confirm(), m.tr("输入", "Type"));
            l.hint(mid - 74., y, "X", m.tr("删除", "Delete"));
            l.hint(mid + 43., y, "Y", m.tr("清空", "Clear"));
            round(l.cell(mid + 152., y - 19., 147., 38.), l.c.brass);
            l.caption(
                mid + 225.,
                y,
                140.,
                21.,
                l.c.button,
                m.tr("START  查看", "START  View"),
            );
        }
    }
    pub(super) fn metrics(&self) {
        let (m, l) = (self.m, self.l);
        let y = BAR / 2.;
        let c = l.c;
        l.bold(21., c.ink)
            .draw(62. * l.u, y * l.u, 0., &m.clock, 73. * l.u);
        if let Some(online) = m.device.online {
            for j in 0..3 {
                let h = 6. + j as f32 * 4.;
                bar(
                    l.cell(138. + j as f32 * 5., y + 7. - h, 3., h),
                    if online { c.brass } else { c.line },
                );
            }
            if !online {
                bar(l.cell(137., y, 15., 2.), c.muted);
            }
        }
        if let Some(percent) = m.device.percent {
            let ink = if percent <= 15 && !m.device.charging {
                rgb(0xe26e54)
            } else {
                c.ink
            };
            bar(l.cell(161., y - 10., 35., 20.), ink);
            bar(l.cell(196., y - 4., 3., 8.), ink);
            bar(l.cell(163., y - 8., 31., 16.), c.wall);
            let text = if m.device.charging {
                format!("+{percent}")
            } else {
                percent.to_string()
            };
            l.caption(178., y, 31., 16., ink, &text);
        }
    }
    pub(super) fn journal(&self, g: &Game, objects: &mut Exhibits, covers: &mut Covers) {
        let (m, l) = (self.m, self.l);
        let c = l.c;
        let n = m.prefs.journal.note(&g.id).cloned().unwrap_or_default();
        let w = (l.w - 48.).min(795.);
        let x = (l.w - w) / 2.;
        let height = (l.h - BAR - FOOT - 32.).min(407.);
        let y = (l.h - FOOT + BAR - height) / 2.
            + if m.prefs.still {
                0.
            } else {
                7. * (-m.idle * 17.).exp()
            };
        let (ink, paper) = (rgb(0x312b24), rgb(0xf5e9ce));
        let spine = match g.platform {
            Platform::Gb => 0x43644d,
            Platform::Gbc => 0x226360,
            Platform::Nes if m.prefs.nes => 0x4a505b,
            Platform::Nes => 0x9a4335,
            Platform::Gba => 0x504377,
            Platform::Snes => 0x5d5278,
            Platform::Pce => 0xa34f2c,
            Platform::Wswan => 0x2f5c6b,
        };
        let dye = rgb(spine);
        let split = x + w * 0.387;
        let x2 = x + w;
        panel(l.cell(x + 3., y + 6., w, height), alpha(rgb(0x160e08), 100));
        panel(l.cell(x, y, w, height), paper);
        panel(l.cell(x, y, split - x, height), dye);
        bar(l.cell(split - 19., y, 19., height), dye);
        let unit = (split - x) / 2.;
        let mid = x + unit;
        for j in 0..21 {
            bar(
                l.cell(
                    split + 6.,
                    y + 12. + (height - 26.) / 21. * j as f32,
                    1.5,
                    6.,
                ),
                alpha(ink, 104),
            );
        }
        for ty in [y, y + height] {
            round(l.cell(split - 5., ty - 11., 22., 22.), c.wall);
        }
        let console = if g.platform == Platform::Nes {
            m.hall_name(4)
        } else {
            g.platform.label()
        };
        let number = format!("{console}   /   {:04}", g.serial);
        l.caption(mid, y + 27., unit * 2. - 14., 22., paper, &number);
        let ratio = exhibit::aspect(g.platform, false, m.prefs.nes);
        let size = ((height - 118.) / ratio).min(unit * 1.53);
        let pose = Pose {
            x: mid * l.u,
            y: (y + height * 0.445) * l.u,
            width: size * l.u,
            yaw: -0.27,
            pitch: 0.12,
            roll: -0.085,
            light: 1.,
            ambient: if m.prefs.still { 0. } else { m.idle },
            boxed: false,
            nes: m.prefs.nes,
        };
        objects.draw(g, l.f.bold, covers.get(g), pose);
        let max = *n.recent.iter().max().unwrap_or(&1).max(&1) as f32;
        let pitch = unit * 1.39 / 8.;
        for (i, &session) in n.recent.iter().enumerate() {
            let level = if session == 0 {
                1.5
            } else {
                6. + 27. * (session as f32 / max).sqrt()
            };
            bar(
                l.cell(
                    mid - 4. * pitch + pitch * i as f32,
                    y + height - 43. - level,
                    pitch - 4.,
                    level,
                ),
                alpha(paper, if session == 0 { 95 } else { 220 }),
            );
        }
        l.caption(
            mid,
            y + height - 22.,
            unit * 2. - 16.,
            19.,
            paper,
            if m.source == Source::Tour {
                m.tr("导览样例", "Tour sample")
            } else {
                m.tr("最近八次", "Last 8 visits")
            },
        );
        let tx = split + 26.;
        let available = x2 - tx - 24.;
        l.bold(30., ink)
            .draw(tx * l.u, (y + 36.) * l.u, 0., &g.title, available * l.u);
        let draw_row = |row: f32, key: &str, value: &str| {
            let yy = y + 72. + row * (height - 116.) / 4.6;
            bar(l.cell(tx, yy, available, 1.), alpha(dye, 72));
            let yy = (yy + 0.5 * (height - 116.) / 4.6) * l.u;
            l.bold(21., dye)
                .draw(tx * l.u, yy, 0., key, available * 0.47 * l.u);
            l.bold(22., ink).draw(
                (tx + available) * l.u,
                yy,
                1.,
                value,
                available * 0.52 * l.u,
            );
        };
        let sessions = if n.sessions > 0 {
            n.sessions.to_string()
        } else {
            "—".into()
        };
        draw_row(
            0.,
            m.tr("馆内时长", "Play time"),
            &journal::duration(n.seconds, m.zh),
        );
        draw_row(1., m.tr("游玩次数", "Sessions"), &sessions);
        draw_row(
            2.,
            m.tr("上次游玩", "Last played"),
            &journal::date(m.last_play(g)),
        );
        if n.starred != 0 {
            draw_row(3., m.tr("收藏日期", "Favorited"), &journal::date(n.starred))
        } else {
            draw_row(
                3.,
                m.tr("安装日期", "Installed"),
                &journal::date(g.installed_at),
            )
        }
        let series = m.index.related(m.items[m.cursor]);
        let text = if series > 1 {
            format!("{}  × {}", m.tr("同系列", "Series"), series)
        } else {
            g.platform.core().to_owned()
        };
        l.bold(19., dye).draw(
            tx * l.u,
            (y + height - 25.) * l.u,
            0.,
            &text,
            (available - 40.) * l.u,
        );
        l.center(
            x2 - 38.,
            y + height - 25.,
            24.,
            dye,
            if m.prefs.fav.contains(&g.id) {
                "\u{e46a}"
            } else {
                "\u{e2a8}"
            },
        );
    }
}
