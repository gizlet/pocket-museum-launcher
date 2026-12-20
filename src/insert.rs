//! One short insertion gesture. Put the real cartridge behind an opaque
//! front lip at the contact plane, then switch on the lamp at the chime.
use crate::{
    covers::Covers,
    exhibit::{self, Exhibits, Pose},
    paint::*,
    state::Museum,
};
use raylib_sys as rl;
use std::path::Path;

pub struct Dock {
    tray: Texture,
    lip: Texture,
    lamp: Texture,
}
fn smooth(p: f32, start: f32, end: f32) -> f32 {
    let x = ((p - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}
#[derive(Debug, Clone, Copy)]
struct Movement {
    zoom: f32,
    lift: f32,
    seated: f32,
    lamp: f32,
    mask: f32,
}
impl Movement {
    fn at(p: f32, still: bool) -> Self {
        let zoom = if still { 1. } else { smooth(p, 0., 0.38) };
        Self {
            zoom,
            lift: if still {
                0.
            } else {
                smooth(p, 0., 0.24) * (1. - smooth(p, 0.24, 0.54))
            },
            seated: if still {
                1.
            } else {
                smooth(p, 0.30, 0.61) - 0.025 * smooth(p, 0.61, 0.65) * (1. - smooth(p, 0.65, 0.72))
            },
            lamp: smooth(p, 0.61, 0.69),
            mask: smooth(p, 0.78, 1.),
        }
    }
}
impl Dock {
    pub fn new(root: &Path) -> Self {
        Self {
            tray: Texture::load(&root.join("cradle.png")),
            lip: Texture::load(&root.join("lip.png")),
            lamp: Texture::load(&root.join("power.png")),
        }
    }
    pub fn draw(
        &self,
        m: &Museum,
        p: f32,
        objects: &mut Exhibits,
        cache: &mut Covers,
        font: rl::Font,
    ) {
        let Some(g) = m.selected() else { return };
        let (w, h) = unsafe { (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32) };
        let anim = Movement::at(p, m.prefs.still);
        let aspect = exhibit::aspect(g.platform, false, m.prefs.nes);
        let width = (w * 0.49).min(h * 0.50 / aspect);
        let zoom = 0.84 + anim.zoom * 0.16;
        let width = width * zoom;
        let slot_width = (width * 1.48).min(w * 0.87);
        let slot_height = slot_width * 108. / 480.;
        let cut = h * (0.80 - 0.092 * anim.zoom);
        let tray = rect(
            (w - slot_width) / 2.,
            cut - slot_height * (43. / 108.),
            slot_width,
            slot_height,
        );
        let start = h * (0.435 - anim.lift * 0.084);
        let stop = cut - width * aspect * 0.20;
        let center = start + (stop - start) * anim.seated;
        let tilt = 1. - anim.zoom;
        let pose = Pose {
            x: w * 0.5,
            y: center,
            width,
            yaw: -0.23 * tilt,
            pitch: 0.08 * tilt,
            roll: 0.035 * tilt,
            light: 1.,
            ambient: 0.,
            boxed: false,
            nes: m.prefs.nes,
        };
        image(self.tray.0, tray, WHITE);
        // Occlude the lower edge independently of platform and screen ratio.
        unsafe { rl::BeginScissorMode(0, 0, w as i32, cut.ceil() as i32 + 1) };
        objects.draw(g, font, cache.get(g), pose);
        unsafe { rl::EndScissorMode() };
        image(self.lip.0, tray, WHITE);
        image(self.lamp.0, tray, alpha(WHITE, (anim.lamp * 255.) as u8));
        if anim.mask > 0. {
            bar(
                rect(0., 0., w, h),
                alpha(rgb(0x080809), (anim.mask * 255.) as u8),
            )
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_before_light_and_no_motion_in_short_mode() {
        let a = Movement::at(0.61, false);
        assert_eq!(a.seated, 1.);
        assert_eq!(a.lamp, 0.);
        assert!(Movement::at(0.67, false).lamp > 0.8);
        assert_eq!(Movement::at(1., false).mask, 1.);
        for i in 0..100 {
            let a = Movement::at(i as f32 / 100., true);
            assert_eq!((a.zoom, a.lift, a.seated), (1., 0., 1.))
        }
    }
}
