//! The landing at dusk. All cutouts share a 320×200 drawing grid. In the
//! theater they stand at different depths in front of the painted sky.
use crate::paint::Texture;
use raylib_sys::{self as rl, Matrix, Rectangle};
use std::path::Path;

const SKY: f32 = -36.;
const CASTLE: f32 = -13.;
const PIER: f32 = 20.;
const FRONT: f32 = 39.;
const FOCAL: f32 = 760.;

pub struct Theater {
    atlas: Texture,
}

impl Theater {
    pub fn new(assets: &Path) -> Self {
        let atlas = Texture::load(&assets.join("theater/landing.png"));
        unsafe { rl::SetTextureFilter(atlas.0, rl::TextureFilter::TEXTURE_FILTER_POINT as i32) }
        Self { atlas }
    }

    pub fn draw(&self, frame: Rectangle, seconds: f32, turn: f32, depth: bool, serial: usize) {
        if frame.width < 1. || frame.height < 1. {
            return;
        }
        let (u, v) = match serial {
            3 | 4 | 6 => (512, 0), // teal
            5 => (0, 464),         // vermilion
            8 => (512, 464),       // handheld olive
            _ => (0, 0),           // dusk
        };
        let t = seconds.max(0.);
        let camera = camera(frame, t, turn.clamp(-1., 1.), depth);
        let art = Cutouts::begin(self.atlas.0.id, frame, camera, u, v, depth);
        art.draw([0, 0, 320, 200], 0., 0., SKY, 255);
        for (i, (x, y)) in [
            (36., 33.),
            (67., 14.),
            (135., 38.),
            (189., 15.),
            (262., 26.),
            (288., 11.),
        ]
        .into_iter()
        .enumerate()
        {
            let a = pulse(t * 1.85 + i as f32 * 3.7);
            art.draw([368, 400, 7, 7], x - 3., y - 3., SKY, (a * a * 226.) as u8);
        }
        for i in 0..15 {
            let x = 184. + (i * 23 % 55) as f32;
            let y = 126. + (i * 7 % 32) as f32;
            let phase = i as f32 * 4.3 + 2.75 * t;
            let a = pulse(phase);
            art.draw(
                [420, 400, 5, 3],
                x + phase.sin() * 1.5,
                y,
                SKY,
                (255. * a * a) as u8,
            );
        }
        for (i, (x, y)) in [
            (169., 45.),
            (181., 52.),
            (159., 51.),
            (220., 76.),
            (235., 73.),
        ]
        .into_iter()
        .enumerate()
        {
            let drift = t * 0.31 + i as f32 * 0.4;
            let wing = ((t * 8.) as i32 + 3 * i as i32) % 8;
            art.draw(
                [132 + 12 * wing, 452, 12, 10],
                x + 9. * drift.sin(),
                y + 2. * (drift * 2.).sin(),
                -26.,
                232,
            );
        }

        art.draw([92, 368, 128, 24], 38., 135., CASTLE, 255);
        art.draw([360, 8, 124, 140], 40., 8., CASTLE, 255);
        let wind = (t * 9.) as i32 % 8;
        art.draw([wind * 16, 452, 16, 12], 104., 7., CASTLE, 255);
        let water = 320 + 24 * ((t * 14.) as i32 % 8);
        art.draw([water, 148, 16, 44], 82., 91., CASTLE, 242);
        art.draw([water + 16, 148, 8, 44], 107., 91., CASTLE, 242);
        art.draw([0, 364, 84, 72], 0., 72., 2., 255);
        art.draw([236, 364, 84, 72], 236., 72., 2., 255);

        art.draw([0, 200, 320, 100], 0., 100., PIER, 255);
        for x in [49., 264.] {
            let flame = pulse(3.7 * t + x) + 0.4 * pulse(8. * t + x);
            art.draw(
                [388, 400, 33, 33],
                x - 16.,
                112.,
                PIER,
                (70. + 86. * flame) as u8,
            );
        }
        art.draw([wind * 32, 436, 32, 16], 177., 132., PIER + 3., 255);
        art.draw([320, 400, 48, 48], 148., 119., PIER + 3., 255);
        art.draw([320, 200, 90, 200], 0., 0., FRONT, 255);
        art.draw([410, 200, 90, 200], 230., 0., FRONT, 255);
        art.draw([0, 300, 320, 64], 0., 136., FRONT, 255);
        for i in 0..19 {
            let cycle = (i as f32 * 0.417 + t * 0.093).fract();
            let phase = i as f32 * 2.2 + t * 1.2;
            let x = 20. + (i * 113 % 271) as f32 + phase.sin() * 4.;
            let y = 185. - 63. * cycle + 4. * phase.cos();
            let a = (cycle * std::f32::consts::PI).sin() * (170. + 80. * phase.cos());
            art.draw([376, 400, 9, 9], x, y, FRONT, a as u8);
        }
    }
}

fn pulse(phase: f32) -> f32 {
    0.5 + 0.5 * phase.sin()
}

// Project into raylib's existing screen space. Homogeneous W keeps the
// texture coordinates perspective-correct on the tilted planes, including
// near the corners. The camera pans to the requested angle even at t = 0.
fn camera(frame: Rectangle, t: f32, turn: f32, depth: bool) -> Matrix {
    unsafe {
        let mut view = rl::MatrixIdentity();
        let (mut w, mut h) = (320., 200.);
        let (mut x, mut y) = (0., 0.);
        if depth {
            let idle = (t * 0.41 + 1.1).sin() * 0.18;
            let yaw = turn * 0.39 + idle * (1. - turn.abs());
            let pitch = -0.117 + 0.019 * (t * 0.62).sin();
            let pose = rl::MatrixMultiply(rl::MatrixRotateY(yaw), rl::MatrixRotateX(pitch));
            view.m10 = 0.;
            view.m11 = -1. / FOCAL;
            view = rl::MatrixMultiply(pose, view);
            // Fit the projected volume at this angle, including the outsets
            // of the two framing trees. Avoid shrinking for the worst case.
            let mut bounds = [0.0_f32; 4];
            for z in [SKY, FRONT] {
                let k = 1. - z / FOCAL;
                for u in [-160. * k, 160. * k] {
                    for v in [-100. * k, 100. * k] {
                        let d = 1. + view.m3 * u + view.m7 * v + view.m11 * z;
                        let a = (view.m0 * u + view.m4 * v + view.m8 * z) / d;
                        let b = (view.m1 * u + view.m5 * v + view.m9 * z) / d;
                        bounds[0] = bounds[0].min(a);
                        bounds[1] = bounds[1].min(b);
                        bounds[2] = bounds[2].max(a);
                        bounds[3] = bounds[3].max(b);
                    }
                }
            }
            let [left, top, right, bottom] = bounds;
            (w, h) = (right - left, bottom - top);
            (x, y) = ((right + left) * 0.5, (bottom + top) * 0.5);
        }
        let scale = (frame.width / w).min(frame.height / h);
        let cx = frame.x + frame.width * 0.5 - x * scale;
        let cy = frame.y + frame.height * 0.5 - y * scale;
        let fit = rl::MatrixMultiply(
            rl::MatrixScale(scale, scale, 1.),
            rl::MatrixTranslate(cx, cy, 0.),
        );
        rl::MatrixMultiply(view, fit)
    }
}

/// One atlas, one painter-ordered batch. Scissoring flushes both the earlier
/// HUD and our quads, so the custom modelview never affects the caller.
struct Cutouts {
    saved: Matrix,
    u: i32,
    v: i32,
    depth: bool,
}

impl Cutouts {
    fn begin(id: u32, frame: Rectangle, camera: Matrix, u: i32, v: i32, depth: bool) -> Self {
        unsafe {
            let saved = rl::rlGetMatrixModelview();
            let x = frame.x.round() as i32;
            let y = frame.y.round() as i32;
            rl::BeginScissorMode(
                x,
                y,
                (frame.x + frame.width).round() as i32 - x,
                (frame.y + frame.height).round() as i32 - y,
            );
            rl::rlSetMatrixModelview(rl::MatrixMultiply(camera, saved));
            rl::rlSetTexture(id);
            rl::rlBegin(rl::RL_QUADS as i32);
            rl::rlNormal3f(0., 0., 1.);
            Self { saved, u, v, depth }
        }
    }

    fn draw(&self, [u, v, w, h]: [i32; 4], x: f32, y: f32, z: f32, alpha: u8) {
        let (x, y, z) = if self.depth {
            (x, y, z)
        } else {
            (x.round(), y.round(), 0.)
        };
        // Undo the rest pose's perspective enlargement at each depth, so all
        // registration marks coincide when the camera faces the set head-on.
        let k = 1. - z / FOCAL;
        unsafe {
            rl::rlColor4ub(255, 255, 255, alpha);
            for (i, j) in [(0, 0), (0, h), (w, h), (w, 0)] {
                rl::rlTexCoord2f(
                    (self.u + u + i) as f32 / 1024.,
                    (self.v + v + j) as f32 / 928.,
                );
                rl::rlVertex3f((x + i as f32 - 160.) * k, (y + j as f32 - 100.) * k, z);
            }
        }
    }
}

impl Drop for Cutouts {
    fn drop(&mut self) {
        unsafe {
            rl::rlColor4ub(255, 255, 255, 255);
            rl::rlEnd();
            rl::rlSetTexture(0);
            rl::EndScissorMode();
            rl::rlSetMatrixModelview(self.saved);
        }
    }
}
