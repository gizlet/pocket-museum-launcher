//! Layout runs on a cache miss. The GPU samples both the supplied font atlas
//! and cover directly, so turning a cartridge never rasterizes text or art.

use super::{Shape, geometry::Vertex};
use crate::catalog::Game;
use raylib_sys as rl;

const GOLD: u32 = 0xffda93;
const CREAM: u32 = 0xfff0ca;
const INK: u32 = 0x201e1b;

#[derive(Clone, Copy)]
enum Face {
    Front,
    Back,
    Left,
    Right,
}

struct Page {
    vertices: Vec<Vertex>,
    shape: Shape,
    font: rl::Font,
}

impl Page {
    fn vertex(&self, face: Face, x: f32, y: f32, uv: [f32; 2], material: [f32; 4]) -> Vertex {
        let depth = self.shape.depth() * 0.5;
        let (p, n) = match face {
            Face::Front => ([x, y, depth + 0.65], [0., 0., 1.]),
            Face::Back => ([600. - x, y, -depth - 0.65], [0., 0., -1.]),
            Face::Right => ([600.65, y, depth - x], [1., 0., 0.]),
            Face::Left => ([-0.65, y, x - depth], [-1., 0., 0.]),
        };
        Vertex::new(self.shape, p, n, uv, material)
    }

    fn cover(&mut self, face: Face, [x, y, w, h, r]: [f32; 5], art: (i32, i32)) {
        // Centre crop keeps the illustration's aspect on the shallow GBA
        // label and on the square retail sleeve.
        let ratio = w / h
            * if self.shape == Shape::SquareBox {
                732. / 612.
            } else {
                1.
            }
            * art.1 as f32
            / art.0 as f32;
        let su = ratio.min(1.);
        let sv = ratio.recip().min(1.);
        let corner = |a: f32, b: f32| {
            let u = (a - x) / w;
            let v = (b - y) / h;
            let fade = if matches!(face, Face::Front) {
                0.96
            } else {
                0.
            };
            self.vertex(
                face,
                a,
                b,
                [0.5 + (u - 0.5) * su, 0.44 + (v - 0.44) * sv],
                [u, v, fade, 2.],
            )
        };
        let centre = corner(x + w * 0.5, y + h * 0.5);
        let mut edge = Vec::with_capacity(20);
        for (cx, cy, start) in [
            (x + r, y + r, 180.),
            (x + w - r, y + r, 270.),
            (x + w - r, y + h - r, 0.),
            (x + r, y + h - r, 90.),
        ] {
            for j in 0..=4 {
                let (sin, cos) = (start + j as f32 * 22.5).to_radians().sin_cos();
                edge.push(corner(cx + r * cos, cy + r * sin));
            }
        }
        for (&a, &b) in edge.iter().zip(edge.iter().cycle().skip(1)) {
            self.vertices.extend([centre, b, a]);
        }
    }

    fn title(&mut self, frame: [f32; 5], name: &str, illustrated: bool) {
        let [x, y, w, h, _] = frame;
        let (first, second) = title_lines(name);
        let (baseline, step, size, color) = match (illustrated, second.is_some()) {
            (true, false) => (0.795, 0., 0.16, CREAM),
            (true, true) => (0.68, 0.14, 0.112, CREAM),
            (false, false) => (0.43, 0., 0.2, INK),
            (false, true) => (0.345, 0.158, 0.13, INK),
        };
        let cx = x + w * 0.5;
        let width = w * if illustrated { 0.897 } else { 0.85 };
        let height = (h * size).min(w * 0.155);
        for (index, text) in [Some(first), second].into_iter().flatten().enumerate() {
            let cy = y + h * (baseline + index as f32 * step);
            if illustrated {
                self.text(
                    Face::Front,
                    [cx, cy + 3., width, height],
                    text,
                    0x180f0c,
                    false,
                );
            }
            self.text(Face::Front, [cx, cy, width, height], text, color, false);
        }
    }

    fn text(
        &mut self,
        face: Face,
        [cx, cy, width, height]: [f32; 4],
        name: &str,
        color: u32,
        vertical: bool,
    ) {
        if name.trim().is_empty()
            || self.font.glyphCount <= 0
            || self.font.glyphs.is_null()
            || self.font.recs.is_null()
        {
            return;
        }
        let ink = [
            ((color >> 16) & 255) as f32 / 255.,
            ((color >> 8) & 255) as f32 / 255.,
            (color & 255) as f32 / 255.,
            3.,
        ];
        let font = self.font;
        let mut pen = 0.;
        let mut top = f32::INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        let mut glyphs = Vec::new();
        for ch in name.chars().take(48) {
            // Follow raylib's own GetGlyphIndex fallback and advance rules.
            let (g, rect) = unsafe {
                let index = rl::GetGlyphIndex(font, ch as i32) as usize;
                (*font.glyphs.add(index), *font.recs.add(index))
            };
            if !ch.is_whitespace() {
                let y = g.offsetY as f32;
                top = top.min(y);
                bottom = bottom.max(y + rect.height);
                glyphs.push((pen + g.offsetX as f32, y, rect));
            }
            pen += if g.advanceX == 0 {
                rect.width
            } else {
                g.advanceX as f32
            };
        }
        if glyphs.is_empty() {
            return;
        }
        let scale = (height / (bottom - top).max(1.)).min(width / pen.max(1.));
        let pad = font.glyphPadding.min(2) as f32;
        for (x, y, rect) in glyphs {
            let quad = |u: f32, v: f32| {
                let dx = (x + u - pen * 0.5) * scale;
                let dy = (y + v - (top + bottom) * 0.5) * scale;
                let (a, b) = if vertical {
                    (cx - dy, cy + dx)
                } else {
                    (cx + dx, cy + dy)
                };
                self.vertex(
                    face,
                    a,
                    b,
                    [
                        (rect.x + u) / font.texture.width as f32,
                        (rect.y + v) / font.texture.height as f32,
                    ],
                    ink,
                )
            };
            let a = quad(-pad, -pad);
            let b = quad(-pad, rect.height + pad);
            let c = quad(rect.width + pad, rect.height + pad);
            let d = quad(rect.width + pad, -pad);
            self.vertices.extend([a, b, c, a, c, d]);
        }
    }
}

fn compact(title: &str) -> String {
    let mut chars = title.trim().chars();
    let mut name: String = chars.by_ref().take(24).collect();
    if chars.next().is_some() {
        name.push('…');
    }
    name
}

// Prefer a word boundary near the centre. CJK and other unspaced names
// break between complete characters, with two rows for wider inscriptions.
fn title_lines(name: &str) -> (&str, Option<&str>) {
    let count = name.chars().count();
    if count <= if name.is_ascii() { 16 } else { 9 } {
        return (name, None);
    }
    let (_, (index, _)) = name
        .char_indices()
        .enumerate()
        .min_by_key(|(i, (_, c))| {
            i.abs_diff(count / 2) + if c.is_whitespace() { 0 } else { count / 5 }
        })
        .unwrap();
    let (left, right) = name.split_at(index);
    (left.trim_end(), Some(right.trim_start()))
}

pub(super) fn layout(
    game: &Game,
    font: rl::Font,
    shape: Shape,
    art: Option<(i32, i32)>,
) -> Vec<Vertex> {
    use Face::*;
    let mut page = Page {
        vertices: Vec::with_capacity(640),
        shape,
        font,
    };
    let frame = match shape {
        Shape::Gb | Shape::Gbc => [62., 174., 476., 425., 16.],
        Shape::Gba => [77., 99., 446., 222., 12.],
        Shape::Fc => [45., 59., 510., 275., 12.],
        Shape::Nes => [219., 39., 328., 442., 6.],
        Shape::Box | Shape::SquareBox => [21., 58., 558., 636., 4.],
    };
    let [x, y, w, h, _] = frame;
    let family = match shape {
        Shape::Fc => "FC",
        Shape::Nes => "NES",
        _ => game.platform.label(),
    };
    let serial = format!("PM {:03}", game.serial);
    let number = format!("{family}   /   {serial}");
    let title = compact(&game.title);
    let sub = if game.subtitle.is_empty() || game.subtitle.eq_ignore_ascii_case(&game.title) {
        family.to_string()
    } else {
        compact(&game.subtitle)
    };
    let cx = x + w * 0.5;
    if let Some(size) = art {
        page.cover(Front, frame, size);
        let name = if title.is_ascii() {
            title.to_ascii_uppercase()
        } else {
            title.clone()
        };
        page.title(frame, &name, true);
        page.text(
            Front,
            [cx, y + h * 0.93, w * 0.83, (h * 0.065).min(w * 0.05)],
            &number,
            GOLD,
            false,
        );
    } else {
        page.title(frame, &title, false);
        page.text(
            Front,
            [cx, y + h * 0.665, w * 0.84, (h * 0.085).min(w * 0.058)],
            &sub,
            0x785831,
            false,
        );
        page.text(
            Front,
            [
                x + w * 0.327,
                y + h * 0.87,
                w * 0.50,
                (h * 0.075).min(w * 0.046),
            ],
            &number,
            INK,
            false,
        );
    }
    if shape.boxed() {
        page.text(Front, [99., 29., 146., 23.], family, GOLD, false);
        if let Some(size) = art {
            page.cover(Back, [45., 97., 510., 295., 3.], size);
        } else {
            page.text(Back, [300., 232., 450., 47.], &title, INK, false);
            page.text(Back, [300., 295., 430., 18.], &sub, INK, false);
            page.text(Back, [205., 351., 250., 18.], &number, INK, false);
        }
        page.text(Back, [300., 456., 490., 48.], &title, CREAM, false);
        page.text(Back, [300., 516., 490., 22.], &sub, GOLD, false);
        page.text(Back, [183., 610., 265., 25.], &number, CREAM, false);
        for face in [Left, Right] {
            page.text(face, [66., 43., 106., 29.], family, GOLD, false);
            page.text(face, [66., 366., 511., 49.], &title, CREAM, true);
            page.text(face, [66., 689., 111., 21.], &serial, GOLD, false);
        }
    } else if shape == Shape::Gbc {
        page.text(
            Back,
            [300., 530., 347., 18.],
            &format!("POCKET MUSEUM   /   {serial}"),
            GOLD,
            false,
        );
    } else {
        let cy = if shape.height() < 400. { 173. } else { 305. };
        page.text(Back, [300., cy, 350., 26.], &number, CREAM, false);
    }
    page.vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_are_bounded_at_character_boundaries() {
        assert_eq!(title_lines("星尾物语"), ("星尾物语", None));
        assert_eq!(
            title_lines("The Coast of Midnight"),
            ("The Coast", Some("of Midnight"))
        );
        assert_eq!(
            title_lines("一二三四五六七八九十"),
            ("一二三四五", Some("六七八九十"))
        );
        assert_eq!(compact(&"字".repeat(50)), format!("{}…", "字".repeat(24)));
    }
}
