//! Render-thread resources. No GPU object may outlive the window.
use crate::catalog::Game;
use raylib_sys as rl;
use rl::{Color, Font, Rectangle, Texture2D, Vector2};
use std::{collections::BTreeSet, ffi::CString, path::Path};
pub const WHITE: Color = rgb(0xffffff);
pub const fn rgb(v: u32) -> Color {
    Color {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
        a: 255,
    }
}
pub fn alpha(c: Color, a: u8) -> Color {
    Color { a, ..c }
}
pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle {
        x,
        y,
        width,
        height,
    }
}
pub fn bar(r: Rectangle, c: Color) {
    unsafe { rl::DrawRectangleRec(r, c) }
}
pub fn round(r: Rectangle, c: Color) {
    unsafe { rl::DrawRectangleRounded(r, 1., 4, c) }
}
pub fn panel(r: Rectangle, c: Color) {
    unsafe { rl::DrawRectangleRounded(r, 0.18, 4, c) }
}
pub fn image(t: Texture2D, r: Rectangle, c: Color) {
    unsafe {
        rl::DrawTexturePro(
            t,
            rect(0., 0., t.width as f32, t.height as f32),
            r,
            Vector2 { x: 0., y: 0. },
            0.,
            c,
        )
    }
}
pub fn square(t: Texture2D, x: f32, y: f32, d: f32) {
    let a = t.width as f32;
    let b = t.height as f32;
    let l = a.min(b);
    unsafe {
        rl::DrawTexturePro(
            t,
            rect((a - l) * 0.5, (b - l) * 0.5, l, l),
            rect(x, y, d, d),
            Vector2 { x: 0., y: 0. },
            0.,
            WHITE,
        )
    }
}
pub fn filter(t: Texture2D) {
    unsafe { rl::SetTextureFilter(t, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32) }
}
pub struct Texture(pub Texture2D);
impl Texture {
    pub fn load(path: &Path) -> Self {
        let c = CString::new(path.as_os_str().as_encoded_bytes()).expect("asset path");
        let t = unsafe { rl::LoadTexture(c.as_ptr()) };
        assert_ne!(t.id, 0, "missing texture {}", path.display());
        filter(t);
        Self(t)
    }
}
impl Drop for Texture {
    fn drop(&mut self) {
        unsafe { rl::UnloadTexture(self.0) }
    }
}

pub struct Type {
    pub body: Font,
    pub bold: Font,
}
impl Type {
    pub fn new(assets: &Path, games: &[Game], selected: Option<&Game>) -> Self {
        let mut chars: BTreeSet<i32> = (32..=126).collect();
        for s in [
            include_str!("ui.rs"),
            include_str!("ui/desk.rs"),
            include_str!("journal.rs"),
            include_str!("state.rs"),
            include_str!("catalog.rs"),
            include_str!("insert.rs"),
            include_str!("main.rs"),
            "… · — ‹ › ★",
        ] {
            chars.extend(s.chars().filter(|c| !c.is_ascii()).map(|c| c as i32));
        }
        chars.extend([
            0xe2a8, 0xe1da, 0xe45a, 0xe138, 0xe13a, 0xe270, 0xe46a, 0xe464, 0xe2f0,
        ]);
        // Body text is limited to UI controls. Keep space in the high-resolution
        // atlas for titles, including those in a restored, distant hall.
        let body_codes: Vec<i32> = chars.iter().copied().collect();
        for g in selected.into_iter().chain(games) {
            if chars.len() > 1150 {
                break;
            }
            chars.extend(
                g.title
                    .chars()
                    .chain(g.subtitle.chars())
                    .take(72)
                    .map(|c| c as i32),
            );
        }
        let codes: Vec<i32> = chars.into_iter().collect();
        let load = |name: &str, px: i32, codes: &[i32]| {
            let path = std::env::var_os("GIZLET_FONT_DIR")
                .map(|p| Path::new(&p).join(name))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| assets.join("font.ttf"));
            let c = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
            let font =
                unsafe { rl::LoadFontEx(c.as_ptr(), px, codes.as_ptr(), codes.len() as i32) };
            filter(font.texture);
            font
        };
        let (width, height) = unsafe { (rl::GetScreenWidth(), rl::GetScreenHeight()) };
        let logical = (width as f32 / 640.).min(height as f32 / 480.);
        // Keep the common 480p title at its native raster size, and avoid
        // excessive magnification on a 768p panel. Large libraries trade
        // oversampling for more glyphs within the same atlas budget.
        let cap = if codes.len() <= 550 { 68. } else { 44. };
        let px = (logical * 42.).round().clamp(42., cap) as i32;
        Self {
            body: load("GizletSans-Regular.ttf", 30, &body_codes),
            bold: load("GizletSans-Bold.ttf", px, &codes),
        }
    }
}
impl Drop for Type {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadFont(self.body);
            rl::UnloadFont(self.bold)
        }
    }
}

// A bounded NUL-terminated UTF-8 label. Strip line controls from package
// titles so a hand-edited manifest cannot add a second row of UI.
fn label(s: &str) -> [u8; 512] {
    let mut buf = [0; 512];
    let mut n = 508.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    buf[..n].copy_from_slice(&s.as_bytes()[..n]);
    for b in &mut buf[..n] {
        if b.is_ascii_control() {
            *b = b' ';
        }
    }
    if n < s.len() {
        buf[n..n + 3].copy_from_slice("…".as_bytes());
    }
    buf
}

#[derive(Clone, Copy)]
pub struct Ink(pub Font, pub f32, pub Color);
impl Ink {
    fn px(self) -> f32 {
        self.1.round().max(1.)
    }
    fn spacing(self) -> f32 {
        (self.px() / 32.).min(1.)
    }
    fn measure(self, bytes: &[u8; 512]) -> f32 {
        unsafe { rl::MeasureTextEx(self.0, bytes.as_ptr().cast(), self.px(), self.spacing()).x }
    }
    pub fn width(self, s: &str) -> f32 {
        self.measure(&label(s))
    }
    pub fn at(self, x: f32, y: f32, s: &str) {
        self.draw(x, y, 0., s, f32::INFINITY)
    }
    pub fn center(self, x: f32, y: f32, s: &str) {
        self.draw(x, y, 0.5, s, f32::INFINITY)
    }
    pub fn right(self, x: f32, y: f32, s: &str) {
        self.draw(x, y, 1., s, f32::INFINITY)
    }
    fn paint(self, x: f32, y: f32, b: &[u8; 512]) {
        let pos = Vector2 {
            x: x.round(),
            y: (y - self.px() * 0.5).round(),
        };
        unsafe {
            rl::DrawTextEx(
                self.0,
                b.as_ptr().cast(),
                pos,
                self.px(),
                self.spacing(),
                self.2,
            )
        }
    }
    // Keep an even type scale throughout a grid. No per-title font shrinking.
    pub fn draw(self, x: f32, y: f32, anchor: f32, s: &str, max: f32) {
        let mut buf = label(s);
        if anchor == 0. && !max.is_finite() {
            self.paint(x, y, &buf);
            return;
        }
        let mut w = self.measure(&buf);
        if w > max {
            let base = buf;
            let len = base.iter().position(|v| *v == 0).unwrap();
            let s = std::str::from_utf8(&base[..len]).expect("label preserves UTF-8");
            let mut lo = 0;
            let mut hi = len.min(buf.len() - 4);
            while lo < hi {
                let n = (lo + hi).div_ceil(2);
                let mut cut = n;
                while !s.is_char_boundary(cut) {
                    cut -= 1;
                }
                buf[..cut].copy_from_slice(&base[..cut]);
                buf[cut..cut + 4].copy_from_slice("…\0".as_bytes());
                if self.measure(&buf) <= max {
                    lo = n;
                } else {
                    hi = n - 1;
                }
            }
            while !s.is_char_boundary(lo) {
                lo -= 1;
            }
            buf[..lo].copy_from_slice(&base[..lo]);
            buf[lo..lo + 4].copy_from_slice("…\0".as_bytes());
            w = self.measure(&buf);
            if w > max {
                return;
            }
        }
        self.paint(x - w * anchor, y, &buf);
    }
    pub fn title(self, center: f32, y: f32, max: f32, s: &str, idle: f32, still: bool) {
        let b = label(s);
        let width = self.measure(&b);
        if width <= max {
            self.paint(center - width / 2., y, &b);
            return;
        }
        if still {
            self.draw(center, y, 0.5, s, max);
            return;
        }
        let travel = width - max;
        let offset = pan(travel, idle, self.px());
        let x = (center - max / 2.).round();
        unsafe {
            rl::BeginScissorMode(
                x as i32,
                (y - self.px() * 0.62).floor() as i32,
                max.floor() as i32,
                (self.px() * 1.26).ceil() as i32,
            )
        }
        self.paint(x - offset, y, &b);
        unsafe { rl::EndScissorMode() }
    }
}
// Allow one second to take in a title. Pause at both ends, then reverse.
fn pan(distance: f32, seconds: f32, size: f32) -> f32 {
    let run = (distance / (size * 1.09)).max(0.5);
    let half = run + 1.05;
    let t = seconds.rem_euclid(half * 2.);
    let f = ((t.rem_euclid(half) - 1.05) / run).clamp(0., 1.);
    if t < half {
        distance * f
    } else {
        distance * (1. - f)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dimensions_and_utf8_stay_safe() {
        let b = label(&format!("\t\n\0{}", "海".repeat(500)));
        let s = std::ffi::CStr::from_bytes_until_nul(&b)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(s.starts_with("   海") && s.ends_with('…'));
    }
    #[test]
    fn a_long_name_starts_still_and_stops_at_both_ends() {
        for t in [0., 0.25, 1.] {
            assert_eq!(pan(109., t, 50.), 0.)
        }
        assert!((pan(109., 2.05, 50.) - 54.5).abs() < 0.001);
        assert_eq!(pan(109., 3.65, 50.), 109.);
        assert!(pan(109., 6.1, 50.) < 0.001);
    }
}
