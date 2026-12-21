//! Screen-space poses, in physical pixels. The inspection frame is also
//! the first frame of a boxed launch, even halfway through opening the lid.
use crate::{
    catalog::Platform,
    exhibit::{self, Pose},
};

const RELEASE: f32 = -0.46;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1. - t) + b * t
}

pub(super) fn smooth(p: f32, start: f32, end: f32) -> f32 {
    let x = ((p - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub(super) struct Stage {
    w: f32,
    h: f32,
    pub aspect: f32,
    pub inlay: usize,
    depth: f32,
    case_aspect: f32,
    nes: bool,
}

pub(super) struct Landing {
    pub cart: Pose,
    pub cut: f32,
    pub width: f32,
    pub height: f32,
    pub seated: f32,
    pub lamp: f32,
    pub mask: f32,
}

impl Stage {
    pub fn new(w: f32, h: f32, platform: Platform, nes: bool) -> Self {
        // Row in the lighting atlas and front-to-back depth of the housing.
        let (inlay, depth) = match platform {
            Platform::Nes if nes => (1, 1.08),
            Platform::Nes => (0, 1.04),
            Platform::Gb => (2, 1.),
            Platform::Gbc => (3, 0.98),
            Platform::Gba => (4, 0.90),
            Platform::Snes => (5, 1.06),
            Platform::Pce => (6, 0.84),
            Platform::Wswan => (7, 0.94),
        };
        Self {
            w,
            h,
            aspect: exhibit::aspect(platform, false, nes),
            inlay,
            depth,
            case_aspect: exhibit::aspect(platform, true, nes),
            nes,
        }
    }

    pub fn book(&self, p: f32, retained: f32, zoom: f32) -> (Pose, f32) {
        let progress = ((p + 1.) / (RELEASE + 1.)).clamp(0., 1.);
        let open = smooth(mix(retained, 1., progress), 0., 1.);
        let unit = (self.w / 640.).min(self.h / 480.);
        let room = self.h - (60. + 126.) * unit;
        // Match the closed inspection view. Ease back to clear the lid as
        // its outer edge swings towards us, then centre the two-page spread.
        let reach = 4. * open * (1. - open);
        let align = smooth(open, 0., 0.5);
        let spread = smooth(open, 0.16, 0.92);
        let height = room * (mix(0.685 + 0.10 * zoom, 0.90, open) - 0.14 * reach);
        // On square panels the near corner projects furthest left before
        // the lid lies flat. Make room before it reaches that part of the arc.
        let span = mix(0.475 + 0.11 * zoom, 0.44, smooth(open, 0., 0.70)) - 0.022 * reach;
        let width = (height / self.case_aspect).min(self.w * span);
        let case = Pose {
            x: self.w * 0.5 + 0.475 * width * spread,
            y: 60. * unit + room * (0.44 + 0.06 * open - 0.018 * reach),
            width,
            yaw: mix(-0.24, -0.10, align),
            pitch: mix(0.115, 0.06, align),
            roll: 0.035 * (1. - align),
            light: 1. - 0.06 * align,
            ambient: 0.,
            boxed: true,
            nes: self.nes,
        };
        (case, open)
    }

    pub fn extract(&self, p: f32, case: Pose, target: Pose) -> Pose {
        // Tip out of the retaining clips before moving sideways. Both ends
        // have zero velocity, including the join with the unboxed gesture.
        let lift = smooth(p, RELEASE, 0.);
        let guide = smooth(p, -0.39, 0.);
        let arc = 4. * lift * (1. - lift);
        Pose {
            x: mix(case.x, target.x, guide),
            y: mix(case.y, target.y, lift) - self.h * 0.012 * arc,
            width: mix(0.70 * case.width, target.width, lift),
            yaw: mix(case.yaw, target.yaw, guide) - 0.095 * arc,
            pitch: mix(case.pitch, target.pitch, lift) + 0.14 * arc,
            roll: mix(case.roll, target.roll, guide) + 0.025 * arc,
            light: mix(0.99, target.light, lift),
            ..target
        }
    }

    pub fn retreat(&self, p: f32, mut case: Pose) -> Pose {
        let t = smooth(p, -0.43, 0.);
        case.y += self.h * 0.077 * t;
        case.width *= 1. - 0.22 * t;
        case.yaw -= 0.085 * t;
        case.light -= 0.14 * t;
        case
    }

    pub fn landing(&self, p: f32, still: bool) -> Landing {
        let zoom = if still { 1. } else { smooth(p, 0., 0.38) };
        let lift = smooth(p, 0., 0.24) * (1. - smooth(p, 0.24, 0.54));
        // Let the spring stop the descent at the latch, then give back a
        // few pixels. The lamp starts only once contact has been made.
        let seated = if still {
            1.
        } else {
            let push = ((p - 0.30) / (0.61 - 0.30)).clamp(0., 1.);
            let recoil = smooth(p, 0.61, 0.65) * (1. - smooth(p, 0.65, 0.72));
            push * push * (2. - push) - 0.025 * recoil
        };
        let width = (self.w * 0.49).min(self.h * 0.50 / self.aspect) * (0.84 + zoom * 0.16);
        let cut = self.h * (0.80 - 0.092 * zoom);
        let start = self.h * (0.435 - lift * 0.084);
        let stop = cut - width * self.aspect * 0.20;
        let tilt = 1. - zoom;
        let cart = Pose {
            x: self.w * 0.5,
            y: mix(start, stop, seated),
            width,
            yaw: -0.23 * tilt,
            pitch: 0.08 * tilt,
            roll: 0.035 * tilt,
            light: 1.,
            ambient: 0.,
            boxed: false,
            nes: self.nes,
        };
        let width = width * 1.48;
        Landing {
            cart,
            cut,
            width,
            height: width * (108. / 480.) * self.depth,
            seated,
            lamp: smooth(p, 0.61, 0.69),
            mask: smooth(p, 0.78, 1.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose_values(p: Pose) -> [f32; 7] {
        [p.x, p.y, p.width, p.pitch, p.yaw, p.roll, p.light]
    }

    #[test]
    fn launch_keeps_partial_opening_and_releases_only_after_the_lid() {
        let stage = Stage::new(640., 480., Platform::Gbc, false);
        let target = stage.landing(0., false).cart;
        let (full, _) = stage.book(-1., 1., 1.);
        for retained in [0., 0.35, 0.65, 1.] {
            let (start, open) = stage.book(-1., retained, 1.);
            assert_eq!(open, smooth(retained, 0., 1.));
            assert_eq!(pose_values(start), pose_values(stage.retreat(-1., start)));
            let (case, open) = stage.book(RELEASE, retained, 1.);
            assert_eq!(open, 1.);
            assert_eq!(pose_values(case), pose_values(full));
            let nested = stage.extract(RELEASE, case, target);
            assert_eq!((nested.x, nested.y), (case.x, case.y));
            assert!(case.boxed && !nested.boxed);
            assert_eq!(nested.width, 0.70 * case.width);
        }
    }

    #[test]
    fn spread_and_cartridge_fit_and_join_the_same_dock_on_every_panel() {
        for (w, h) in [(640., 480.), (720., 720.), (1024., 768.), (1280., 720.)] {
            let unit = (w / 640_f32).min(h / 480.);
            for (inlay, (platform, nes)) in [
                (Platform::Nes, false),
                (Platform::Nes, true),
                (Platform::Gb, false),
                (Platform::Gbc, false),
                (Platform::Gba, false),
                (Platform::Snes, false),
                (Platform::Pce, false),
                (Platform::Wswan, false),
            ]
            .into_iter()
            .enumerate()
            {
                let s = Stage::new(w, h, platform, nes);
                assert_eq!(s.inlay, inlay);
                let (case, _) = s.book(RELEASE, 0., 1.);
                let half = case.width * s.case_aspect * 0.5;
                assert!(case.y - half >= 60. * unit && case.y + half <= h - 126. * unit);
                assert!(case.x >= 1.45 * case.width && case.x + 0.50 * case.width <= w);
                let target = s.landing(0., false).cart;
                assert_eq!(
                    pose_values(s.extract(0., case, target)),
                    pose_values(target)
                );
                for i in 0..=100 {
                    let t = i as f32 / 100.;
                    let flying = s.extract(mix(RELEASE, 0., t), case, target);
                    let slot = s.landing(t, false);
                    for cart in [flying, slot.cart] {
                        assert!(cart.x >= cart.width * 0.5 && cart.x + cart.width * 0.5 <= w);
                        assert!(cart.y >= cart.width * s.aspect * 0.5);
                    }
                    assert!(slot.width <= w && slot.cut + slot.height * (65. / 108.) <= h);
                }
            }
        }
    }

    #[test]
    fn square_panel_clears_the_near_corner_during_the_whole_swing() {
        for platform in [Platform::Gb, Platform::Gba] {
            let stage = Stage::new(720., 720., platform, false);
            for i in 50..=100 {
                let (case, open) = stage.book(-1., i as f32 / 100., 1.);
                // Outer top corner after the hinge passes 90 degrees. Use
                // the same pivot, rotation and perspective as material.vert.
                assert_eq!(case.roll, 0.);
                let (s, c) = (std::f32::consts::PI * open).sin_cos();
                let (x, z) = (-0.5 + c - 0.05 * s, 0.06 + s + 0.05 * c);
                let (s, c) = case.yaw.sin_cos();
                let (x, z) = (x * c + z * s, z * c - x * s);
                let (s, c) = case.pitch.sin_cos();
                let z = 0.5 * stage.case_aspect * s + z * c;
                let left = case.x + case.width * x / (1. - 0.195 * z);
                assert!(left >= 12., "{platform:?} at {open} projects to {left}");
            }
        }
    }

    #[test]
    fn latch_before_light_and_no_motion_in_short_mode() {
        let s = Stage::new(640., 480., Platform::Gb, false);
        let latch = s.landing(0.61, false);
        assert_eq!((latch.seated, latch.lamp), (1., 0.));
        assert!(s.landing(0.57, false).cart.y < latch.cart.y);
        assert!(s.landing(0.65, false).cart.y < latch.cart.y);
        assert!(s.landing(0.67, false).lamp > 0.8);
        assert_eq!(s.landing(0.72, false).cart.y, latch.cart.y);
        assert_eq!(s.landing(1., false).mask, 1.);
        for i in 0..=100 {
            let still = s.landing(i as f32 / 100., true);
            assert_eq!((still.seated, still.cut), (1., latch.cut));
            assert_eq!(pose_values(still.cart), pose_values(latch.cart));
        }
    }
}
