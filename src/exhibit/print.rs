//! Layout runs on a cache miss. The GPU samples both the supplied font atlas
//! and cover directly, so turning a cartridge never rasterizes text or art.

mod scenery;

use super::{Shape, geometry::Vertex};
use crate::catalog::Game;
use raylib_sys as rl;

const GOLD: u32 = 0xffda93;
const CREAM: u32 = 0xfff0ca;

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

    // The GBA sleeve uses the same unrolled stock as the portrait sleeve
    // with a shorter fold. Work in physical proportions for both the artwork
    // and the miniature (the sun should be circular on either one).
    fn aspect(&self, [_, _, w, h, _]: [f32; 5]) -> f32 {
        let stretch = if self.shape.boxed() {
            732. / self.shape.height()
        } else {
            1.
        };
        w / h * stretch
    }

    fn panel(
        &mut self,
        face: Face,
        [x, y, w, h, r]: [f32; 5],
        paint: impl Fn(f32, f32) -> ([f32; 2], [f32; 4]),
    ) {
        let vertex = |a: f32, b: f32| {
            let (uv, material) = paint((a - x) / w, (b - y) / h);
            self.vertex(face, a, b, uv, material)
        };
        let centre = vertex(x + w * 0.5, y + h * 0.5);
        let mut edge = Vec::with_capacity(20);
        for (cx, cy, start) in [
            (x + r, y + r, 180.),
            (x + w - r, y + r, 270.),
            (x + w - r, y + h - r, 0.),
            (x + r, y + h - r, 90.),
        ] {
            for j in 0..=4 {
                let (sin, cos) = (start + j as f32 * 22.5).to_radians().sin_cos();
                edge.push(vertex(cx + r * cos, cy + r * sin));
            }
        }
        for (&a, &b) in edge.iter().zip(edge.iter().cycle().skip(1)) {
            self.vertices.extend([centre, b, a]);
        }
    }

    fn cover(&mut self, face: Face, frame: [f32; 5], art: (i32, i32)) {
        let [x, y, w, h, r] = frame;
        let ratio = self.aspect(frame) * art.1 as f32 / art.0 as f32;
        let fade = if matches!(face, Face::Front) {
            0.93
        } else {
            0.
        };
        let sample = |u: f32, v: f32| {
            // Never sample a wrapped edge of the caller's texture, even for
            // a 1-pixel axis or a scan with contrasting edge colours.
            let texel = |p: f32, size: i32| {
                let pad = 0.5 / size as f32;
                p.clamp(pad, 1. - pad)
            };
            [texel(u, art.0), texel(v, art.1)]
        };
        let crop = ratio.min(ratio.recip());
        let matte = crop < 0.48;
        self.panel(face, frame, |u, v| {
            let uv = sample(
                0.5 + (u - 0.5) * ratio.min(1.),
                0.43 + (v - 0.43) * ratio.recip().min(1.),
            );
            (uv, [if matte { 0.24 } else { 1. }, v, fade, 2.])
        });
        // When filling the label would discard most of a scan, mount the
        // complete image on top of a subdued crop. Preserve its exact aspect.
        if matte {
            let width = w * ratio.recip().min(1.);
            let height = h * ratio.min(1.);
            let offset = (h - height) * 0.39;
            let inset = [
                x + (w - width) * 0.5,
                y + offset,
                width,
                height,
                r.min(width.min(height) * 0.05),
            ];
            self.panel(face, inset, |u, v| {
                (sample(u, v), [1., (offset + v * height) / h, fade, 2.])
            });
        }
    }

    fn title(&mut self, [x, y, w, h, _]: [f32; 5], name: &str) {
        let (first, second) = title_lines(name, w / h > 1.5);
        let (baseline, step, size) = if second.is_some() {
            (0.69, 0.18, 0.14)
        } else {
            (0.79, 0., 0.235)
        };
        let cx = x + w * 0.5;
        let width = w * 0.9;
        let height = (h * size).min(w * 0.198);
        for (index, text) in [Some(first), second].into_iter().flatten().enumerate() {
            let cy = y + h * (baseline + index as f32 * step);
            self.text(
                Face::Front,
                [cx, cy + 4., width, height],
                text,
                0x140f15,
                false,
            );
            self.text(Face::Front, [cx, cy, width, height], text, CREAM, false);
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
fn title_lines(name: &str, wide: bool) -> (&str, Option<&str>) {
    let count = name.chars().count();
    // Splitting a short name on a shallow GBA/FC label shrinks the type.
    let limit = match (name.is_ascii(), wide) {
        (true, true) => 17,
        (true, false) => 11,
        (false, true) => 8,
        (false, false) => 6,
    };
    if count <= limit {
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

fn front(shape: Shape) -> [f32; 5] {
    match shape {
        Shape::Gb | Shape::Gbc => [62., 174., 476., 425., 16.],
        Shape::Gba => [77., 99., 446., 222., 12.],
        Shape::Fc => [45., 59., 510., 275., 12.],
        Shape::Nes => [190., 39., 368., 451., 8.],
        Shape::Box | Shape::SquareBox => [21., 58., 558., 636., 4.],
    }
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
    let frame = front(shape);
    let family = match shape {
        Shape::Fc => "FC",
        Shape::Nes => "NES",
        _ => game.platform.label(),
    };
    let serial = format!("PM {:03}", game.serial);
    let number = format!("{family}  /  {serial}");
    let title = compact(&game.title);
    let picture = |page: &mut Page, face, frame| {
        if let Some(size) = art {
            page.cover(face, frame, size);
        } else {
            scenery::draw(page, face, frame, &game.id);
        }
    };
    picture(&mut page, Front, frame);
    page.title(frame, &title);
    if shape.boxed() {
        page.text(Front, [300., 29., 220., 30.], family, GOLD, false);
        picture(&mut page, Back, [45., 97., 510., 295., 3.]);
        page.text(Back, [300., 479., 490., 71.], &title, CREAM, false);
        page.text(Back, [206., 638., 239., 35.], &number, GOLD, false);
        for face in [Left, Right] {
            page.text(face, [66., 43., 106., 33.], family, GOLD, false);
            page.text(face, [66., 366., 511., 65.], &title, CREAM, true);
            page.text(face, [66., 689., 111., 25.], &serial, GOLD, false);
        }
    } else if shape == Shape::Gbc {
        page.text(Back, [300., 530., 347., 30.], &number, GOLD, false);
    } else {
        let (y, h) = if shape.height() < 400. {
            (101., 144.)
        } else {
            (167., 276.)
        };
        page.text(
            Back,
            [300., y + h * 0.33, 360., h * 0.32],
            &title,
            CREAM,
            false,
        );
        page.text(
            Back,
            [300., y + h * 0.775, 330., (h * 0.192).min(35.)],
            &number,
            GOLD,
            false,
        );
    }
    page.vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(shape: Shape) -> Page {
        Page {
            vertices: Vec::new(),
            shape,
            font: rl::Font::default(),
        }
    }

    #[test]
    fn narrow_scans_keep_their_aspect_and_sample_inside_texels() {
        for shape in super::super::SHAPES {
            for size in [(1, 448), (448, 1), (94, 432), (434, 90), (448, 448)] {
                let mut page = page(shape);
                page.cover(Face::Front, front(shape), size);
                assert!(page.vertices.iter().all(|v| {
                    v.uv.iter().zip([size.0, size.1]).all(|(&u, n)| {
                        let half = 0.5 / n as f32;
                        (half..=1. - half).contains(&u)
                    })
                }));
                if size.0 == size.1 {
                    continue;
                }
                let inset = &page.vertices[60..];
                let extent = |axis: usize| {
                    let values = inset.iter().map(|p| p.pos[axis]);
                    values.clone().fold(f32::NEG_INFINITY, f32::max)
                        - values.fold(f32::INFINITY, f32::min)
                };
                let scale = extent(0) / extent(1) * size.1 as f32 / size.0 as f32;
                assert!((scale - 1.).abs() < 0.001, "{shape:?} {size:?} {scale}");
            }
        }
    }

    #[test]
    fn miniatures_are_stable_and_fit_the_mount_at_both_drift_limits() {
        for shape in super::super::SHAPES {
            let frame = front(shape);
            let [x, y, w, h, _] = frame;
            let mut page = page(shape);
            let top = page.vertex(Face::Front, x, y, [0.; 2], [0.; 4]).pos;
            let bottom = page.vertex(Face::Front, x + w, y + h, [0.; 2], [0.; 4]).pos;
            scenery::draw(&mut page, Face::Front, frame, "test");
            let first = std::mem::take(&mut page.vertices);
            scenery::draw(&mut page, Face::Front, frame, "test");
            assert!(first == page.vertices);
            for i in 0..64 {
                page.vertices.clear();
                scenery::draw(&mut page, Face::Front, frame, &format!("test-{i}"));
                assert!(first != page.vertices);
                assert!(page.vertices.len() <= 600);
                for v in &page.vertices {
                    let margin = v.uv[0].abs();
                    assert!(
                        v.pos[0] - margin >= top[0] - 0.0001
                            && v.pos[0] + margin <= bottom[0] + 0.0001
                    );
                    assert!((bottom[1] - 0.0001..=top[1] + 0.0001).contains(&v.pos[1]));
                }
                for [a, b, c] in page.vertices.as_chunks::<3>().0 {
                    let area = (b.pos[0] - a.pos[0]) * (c.pos[1] - a.pos[1])
                        - (b.pos[1] - a.pos[1]) * (c.pos[0] - a.pos[0]);
                    assert!(
                        area > 0.,
                        "back-facing or degenerate print triangle {shape:?} {i}"
                    );
                }
            }
        }
    }

    #[test]
    fn long_titles_are_bounded_at_character_boundaries() {
        assert_eq!(title_lines("星尾物语", false), ("星尾物语", None));
        assert_eq!(
            title_lines("The Coast of Midnight", true),
            ("The Coast", Some("of Midnight"))
        );
        assert_eq!(
            title_lines("一二三四五六七八九十", false),
            ("一二三四五", Some("六七八九十"))
        );
        assert_eq!(title_lines("Astral Blade", true), ("Astral Blade", None));
        assert_eq!(
            title_lines("Astral Blade", false),
            ("Astral", Some("Blade"))
        );
        assert_eq!(compact(&"字".repeat(50)), format!("{}…", "字".repeat(24)));
    }
}
