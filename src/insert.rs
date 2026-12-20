//! The same cartridge travels from an open case into a layered, lit socket.
mod motion;

use crate::{covers::Covers, exhibit::Exhibits, paint::*, state::Museum};
use motion::{Stage, smooth};
use raylib_sys as rl;
use std::path::Path;

pub struct Dock {
    tray: Texture,
    lip: Texture,
    lights: Texture,
}

impl Dock {
    pub fn new(root: &Path) -> Self {
        Self {
            tray: Texture::load(&root.join("cradle.png")),
            lip: Texture::load(&root.join("lip.png")),
            lights: Texture::load(&root.join("power.png")),
        }
    }

    // scripts/slot.py packs four 192x96 tiles above pairs of 384x48 inlays.
    // Inset by half a texel to keep bilinear filtering inside each tile.
    fn tile(&self, src: rl::Rectangle, dest: rl::Rectangle, opacity: f32) {
        if opacity > 0. {
            unsafe {
                rl::DrawTexturePro(
                    self.lights.0,
                    rect(src.x + 0.5, src.y + 0.5, src.width - 1., src.height - 1.),
                    dest,
                    rl::Vector2 { x: 0., y: 0. },
                    0.,
                    alpha(WHITE, (opacity * 255.) as u8),
                )
            }
        }
    }

    pub fn preview(&self, m: &Museum, objects: &mut Exhibits, cache: &mut Covers, font: rl::Font) {
        self.draw(m, -1., objects, cache, font)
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
        let stage = Stage::new(w, h, g.platform, m.prefs.nes);
        let art = cache.get(g);
        let slot = stage.landing(p, m.prefs.still);
        let mut cart = slot.cart;
        let shadow = rect(576., 0., 192., 96.);
        if p < 0. {
            let (case, open) = stage.book(p, m.case_open, m.zoom);
            let back = stage.retreat(p, case);
            objects.case(g, font, art, back, open);
            if open <= 0. {
                return;
            }
            cart = stage.extract(p, case, slot.cart);
            let size = 0.90 * back.width;
            let height = size * stage.aspect;
            self.tile(
                shadow,
                rect(back.x - size * 0.49, back.y - height * 0.47, size, height),
                0.63 * smooth(open, 0.49, 0.62) * (1. - smooth(p, -0.46, -0.18)),
            );
        }
        // Rack focus to the rising cartridge. The matching soft wall hides
        // the retreating case completely at p=0 without a framebuffer copy.
        if m.prefs.boxed && !m.prefs.still {
            self.tile(
                rect((m.prefs.theme as usize * 192) as f32, 0., 192., 96.),
                rect(0., 0., w, h),
                smooth(p, -0.38, 0.) * (1. - smooth(p, 0., 0.28)),
            );
        }
        let reveal = smooth(p, -0.30, 0.);
        if reveal == 0. {
            objects.draw(g, font, art, cart);
            return;
        }
        let cut = slot.cut + (1. - reveal) * h * 0.045;
        let tray = rect(
            (w - slot.width) * 0.5,
            cut - slot.height * (43. / 108.),
            slot.width,
            slot.height,
        );
        let tint = alpha(WHITE, (255. * reveal) as u8);
        image(self.tray.0, tray, tint);
        self.tile(
            shadow,
            rect(
                cart.x - cart.width * 0.60,
                cut - slot.height * 0.27,
                cart.width * 1.20,
                slot.height * 0.32,
            ),
            reveal * (0.17 + 0.78 * slot.seated),
        );
        // The lip overlaps the scissor by a pixel even at fractional scales.
        unsafe { rl::BeginScissorMode(0, 0, w as i32, cut.ceil() as i32 + 1) };
        objects.draw(g, font, art, cart);
        unsafe { rl::EndScissorMode() };
        image(self.lip.0, tray, tint);
        let badge = rect(
            tray.x + tray.width * (144. / 480.),
            tray.y + tray.height * (60. / 108.),
            tray.width * (192. / 480.),
            tray.height * (24. / 108.),
        );
        let row = 96. + stage.inlay as f32 * 48.;
        self.tile(rect(0., row, 384., 48.), badge, reveal);
        self.tile(rect(384., row, 384., 48.), badge, slot.lamp);
        if slot.mask > 0. {
            bar(
                rect(0., 0., w, h),
                alpha(rgb(0x080809), (slot.mask * 255.) as u8),
            )
        }
    }
}
