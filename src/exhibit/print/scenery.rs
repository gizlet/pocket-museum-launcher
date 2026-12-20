//! Miniature travel posters for games without a cover. Build the entire scene
//! once as coloured triangles in the print mesh, including the moving layers.
//! The same seed keeps the cartridge, sleeve and rear illustration together.

use super::{Face, Page, Vertex};
use std::f32::consts::TAU;

// Sky at zenith and horizon, sun, distant range, near range and foreground.
const PALETTES: [[u32; 6]; 8] = [
    [0x254885, 0xffad76, 0xffedab, 0xa86476, 0x5b406d, 0x191938],
    [0x134070, 0x73eddb, 0xffe88d, 0x409997, 0x19677e, 0x062239],
    [0x2f195e, 0xe47898, 0xffd596, 0xa04a83, 0x583778, 0x190f36],
    [0x0f3854, 0xffd292, 0xfff1be, 0x86a078, 0x276058, 0x0a2b34],
    [0x162152, 0x7f91ef, 0xffecd6, 0x6666ae, 0x3b3c86, 0x0b1634],
    [0xa83940, 0xffbb58, 0xffec99, 0xc94f37, 0x8e3040, 0x34182d],
    [0x1c466f, 0x85c9fe, 0xfff5be, 0x5176ae, 0x275078, 0x151c40],
    [0x18435c, 0xef8790, 0xffdf88, 0xaa637b, 0x564168, 0x161534],
];

struct Seed(u32);
impl Seed {
    fn new(id: &str) -> Self {
        Self(
            id.bytes()
                .fold(0x811c9dc5u32, |v, b| (v ^ b as u32).wrapping_mul(16777619)),
        )
    }
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 8
    }
    fn fraction(&mut self) -> f32 {
        self.next() as f32 / 16777216.
    }
}

type Point = [f32; 2];

fn mix(a: u32, b: u32, t: f32) -> [f32; 4] {
    let channel = |shift: i32| {
        let value = |c| ((c >> shift) & 255u32) as f32 / 255.;
        value(a) + t * (value(b) - value(a))
    };
    [channel(16), channel(8), channel(0), 4.]
}

struct Scene<'a> {
    page: &'a mut Page,
    face: Face,
    frame: [f32; 5],
    aspect: f32,
    motion: Point,
}

impl Scene<'_> {
    fn point(&self, [u, v]: Point, color: [f32; 4]) -> Vertex {
        let [x, y, w, h, _] = self.frame;
        let [drift, glow] = self.motion;
        let side = if matches!(self.face, Face::Front) {
            1.
        } else {
            -1.
        };
        self.page.vertex(
            self.face,
            x + u * w,
            y + v * h,
            [side * drift * w / 600., glow],
            color,
        )
    }

    /// Clockwise polygons in the drawing's top-left coordinates.
    fn fill(&mut self, points: &[Point], color: u32) {
        let ink = mix(color, color, 0.);
        let a = self.point(points[0], ink);
        let mut b = self.point(points[1], ink);
        for &point in &points[2..] {
            let c = self.point(point, ink);
            self.page.vertices.extend([a, c, b]);
            b = c;
        }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.fill(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], color);
    }

    fn sun(&mut self, x: f32, y: f32, palette: [u32; 6]) {
        let [sky, horizon, sun, ..] = palette;
        let core = self.point([x, y], mix(sun, sun, 0.));
        // End the halo at the local sky colour so the outer rim disappears.
        for (r, halo) in [(0.203, true), (0.119, false)] {
            self.motion = [0., if halo { 0. } else { 0.085 }];
            let edge = |scene: &Self, i: i32| {
                let (dy, dx) = (TAU * i as f32 / 24.).sin_cos();
                let v = y + r * dy;
                let c = if halo {
                    mix(sky, horizon, v / 0.536)
                } else {
                    mix(sun, horizon, dy.max(0.) * 0.2)
                };
                scene.point([x + dx * r / scene.aspect, v], c)
            };
            for i in 0..24 {
                let (a, b) = (edge(self, i), edge(self, i + 1));
                self.page.vertices.extend([core, b, a]);
            }
        }
    }

    fn landscape(&mut self, seed: &mut Seed, sun_x: f32, colors: [u32; 6]) {
        let [_, horizon, sun, far, near, dark] = colors;
        self.sun(sun_x, 0.265, colors);
        for i in 0..4 {
            let x = 0.12 + seed.fraction() * 0.58;
            let y = 0.085 + i as f32 * 0.075;
            let w = 0.09 + seed.fraction() * 0.10;
            self.motion = [0.035 + 0.009 * i as f32, 0.];
            self.fill(
                &[
                    [x, y],
                    [x + 0.22 * w, y - 0.014],
                    [x + 0.68 * w, y - 0.014],
                    [x + w, y],
                ],
                sun,
            );
            self.rect(x + 0.18 * w, y + 0.009, w * 0.49, 0.006, horizon);
        }
        self.motion = [0.; 2];
        // Two cut-paper ridgelines with differently lit facets.
        for (peaks, base, depth, shade, light) in
            [(8, 0.439, 0.154, far, horizon), (5, 0.53, 0.125, near, far)]
        {
            self.rect(0., base - 0.004, 1., 0.55 - base + 0.004, shade);
            let width = 1. / peaks as f32;
            for i in 0..peaks {
                let x = i as f32 * width;
                let high = base - depth * (0.49 + 0.68 * seed.fraction());
                let peak = x + width * (0.22 + seed.fraction() * 0.56);
                self.fill(&[[x, base], [peak, high], [x + width, base]], shade);
                self.fill(
                    &[
                        [x, base],
                        [peak, high],
                        [peak - 0.075 * width, high + (base - high) * 0.46],
                    ],
                    light,
                );
            }
        }
        // The reflection narrows towards the near shore. Only its short
        // alternating strokes move, so the mountains and horizon stay sharp.
        for i in 0..6 {
            let w = (0.23 - 0.028 * i as f32) / self.aspect;
            let x = sun_x - w * (0.35 + seed.fraction() * 0.3);
            self.motion = [if i % 2 == 0 { 0.013 } else { -0.01 }, 0.18];
            self.rect(
                x,
                0.558 + i as f32 * 0.019,
                w,
                0.008,
                if i < 3 { sun } else { horizon },
            );
        }
        self.motion = [0.; 2];
        for side in [false, true] {
            let width = 0.10 + seed.fraction() * 0.14;
            let top = 0.38 + seed.fraction() * 0.14;
            if side {
                self.fill(&[[1. - width, 0.642], [1., top], [1., 0.642]], dark);
            } else {
                self.fill(&[[0., top], [width, 0.613], [0., 0.613]], dark);
            }
        }
    }

    // A small, recognisable silhouette opposite the sun. X and Y scale
    // equally on the physical paper, including the shallow GBA label.
    fn landmark(&mut self, kind: u32, x: f32, ink: u32, gold: u32, accent: u32) {
        let s = self.aspect.recip();
        let shore = 0.558;
        let p = |u: f32, v: f32| [x + s * u, v];
        match kind {
            0 => {
                // lighthouse
                self.fill(
                    &[
                        p(-0.048, shore),
                        p(-0.024, 0.277),
                        p(0.024, 0.277),
                        p(0.048, shore),
                    ],
                    ink,
                );
                self.rect(x - 0.043 * s, 0.265, 0.086 * s, 0.021, ink);
                self.rect(x - 0.031 * s, 0.212, 0.062 * s, 0.054, ink);
                self.fill(&[p(-0.05, 0.22), p(0., 0.17), p(0.05, 0.22)], ink);
                self.motion = [0., 0.28];
                self.rect(x - 0.019 * s, 0.226, 0.038 * s, 0.033, gold);
                self.motion = [0.; 2];
                self.fill(
                    &[
                        p(-0.03, 0.373),
                        p(0.03, 0.337),
                        p(0.033, 0.381),
                        p(-0.034, 0.418),
                    ],
                    accent,
                );
            }
            1 => {
                // three-tier pavilion
                self.rect(x - 0.046 * s, 0.274, 0.092 * s, 0.28, ink);
                self.rect(x - 0.005 * s, 0.137, 0.01 * s, 0.13, ink);
                for i in 0..3 {
                    let y = 0.199 + i as f32 * 0.102;
                    let w = 0.072 + i as f32 * 0.022;
                    self.fill(&[p(-w, y + 0.063), p(0., y), p(w, y + 0.063)], ink);
                    self.rect(x - 0.049 * s, y + 0.06, 0.098 * s, 0.025, ink);
                    self.rect(x - 0.021 * s, y + 0.084, 0.042 * s, 0.015, gold);
                }
            }
            2 => {
                // a sloop under two sails
                self.fill(
                    &[
                        p(-0.127, 0.523),
                        p(0.124, 0.523),
                        p(0.087, 0.566),
                        p(-0.075, 0.566),
                    ],
                    ink,
                );
                self.rect(x - 0.01 * s, 0.195, 0.012 * s, 0.338, ink);
                self.fill(&[p(-0.13, 0.494), p(-0.025, 0.251), p(-0.025, 0.494)], gold);
                self.fill(&[p(0.015, 0.224), p(0.109, 0.495), p(0.015, 0.495)], accent);
                return;
            }
            3 => {
                // hilltop fort
                self.rect(x - 0.105 * s, 0.403, 0.21 * s, 0.155, ink);
                for (u, v) in [(-0.078, 0.312), (0., 0.192), (0.078, 0.349)] {
                    self.rect(x + (u - 0.03) * s, v, 0.06 * s, 0.49 - v, ink);
                    self.fill(&[p(u - 0.041, v), p(u, v - 0.085), p(u + 0.041, v)], ink);
                    self.rect(x + (u - 0.007) * s, v + 0.025, 0.014 * s, 0.039, gold);
                }
            }
            _ => {
                // alpine grove
                for (u, v) in [(-0.077, 0.31), (0.065, 0.264), (-0.018, 0.149)] {
                    self.rect(x + (u - 0.009) * s, 0.415, 0.018 * s, 0.14, ink);
                    for i in 0..3 {
                        let y = v + i as f32 * (0.496 - v) * 0.23;
                        let span = 0.033 + 0.015 * i as f32;
                        let base = y + (0.496 - v) * 0.54;
                        self.fill(&[p(u - span, base), p(u, y), p(u + span, base)], ink);
                    }
                }
            }
        }
        self.fill(
            &[
                p(-0.166, 0.594),
                p(-0.073, 0.505),
                p(0.068, 0.501),
                p(0.162, 0.594),
            ],
            ink,
        );
    }
}

pub(super) fn draw(page: &mut Page, face: Face, frame: [f32; 5], id: &str) {
    let mut seed = Seed::new(id);
    let palette = PALETTES[seed.next() as usize % PALETTES.len()];
    let [sky, horizon, sun, far, _, dark] = palette;
    let [x, y, w, h, r] = frame;
    let stretch = if matches!(face, Face::Back | Face::Manual) {
        1.28
    } else {
        1.
    };
    let visible = h * stretch;
    page.panel(face, frame, |_, v| ([0.; 2], mix(far, dark, v)));
    // The rear illustration can use the area reserved for the title in front.
    page.panel(face, [x, y, w, visible * 0.536, r], |_, v| {
        ([0.; 2], mix(sky, horizon, v))
    });
    let mut scene = Scene {
        aspect: page.aspect(frame) / stretch,
        page,
        face,
        frame: [x, y, w, visible, r],
        motion: [0.; 2],
    };
    let east = seed.next() & 1 == 0;
    let kind = seed.next() % 5;
    let offset = 0.287 + 0.058 * seed.fraction();
    let sun_x = if east { offset } else { 1. - offset };
    scene.landscape(&mut seed, sun_x, palette);
    scene.landmark(kind, 1. - sun_x, dark, sun, horizon);
}
