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
pub fn stroke(r: Rectangle, c: Color) {
    unsafe { rl::DrawRectangleRoundedLinesEx(r, 0.18, 4, 2., c) }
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
    pub fn new(assets: &Path, games: &[Game]) -> Self {
        let mut chars: BTreeSet<i32> = (32..=126).collect();
        for s in [
            include_str!("ui.rs"),
            include_str!("state.rs"),
            include_str!("catalog.rs"),
            include_str!("main.rs"),
            "… · — ‹ › ★",
        ] {
            chars.extend(s.chars().filter(|c| !c.is_ascii()).map(|c| c as i32));
        }
        chars.extend([0xe2a8, 0xe1da, 0xe45a, 0xe138, 0xe13a, 0xe270, 0xe46a]);
        // Keep the 44px atlas within 2048 squared even for very large libraries.
        for g in games {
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
        let load = |name: &str, px: i32| {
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
        Self {
            body: load("GizletSans-Regular.ttf", 30),
            bold: load("GizletSans-Bold.ttf", 44),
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

// Store a UTF-8 label and the trailing C null in a bounded stack buffer.
fn label(s: &str) -> [u8; 512] {
    let mut buf = [0; 512];
    let mut n = 511.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1
    }
    buf[..n].copy_from_slice(&s.as_bytes()[..n]);
    buf
}
#[derive(Clone, Copy)]
pub struct Ink(pub Font, pub f32, pub Color);
impl Ink {
    pub fn at(self, x: f32, y: f32, s: &str) {
        self.draw(x, y, 0., s, f32::INFINITY)
    }
    pub fn center(self, x: f32, y: f32, s: &str) {
        self.draw(x, y, 0.5, s, f32::INFINITY)
    }
    pub fn right(self, x: f32, y: f32, s: &str) {
        self.draw(x, y, 1., s, f32::INFINITY)
    }
    pub fn draw(self, x: f32, y: f32, anchor: f32, s: &str, max: f32) {
        let mut buf = label(s);
        let mut px = self.1.round().max(1.);
        let step = (px / 30.).min(1.);
        let width = |buf: &[u8], size| unsafe {
            rl::MeasureTextEx(self.0, buf.as_ptr().cast(), size, step).x
        };
        let mut w = width(&buf, px);
        if w > max {
            px = (px * max / w).max(px * 0.8).round();
            w = width(&buf, px);
            if w > max {
                let mut n = s.len().min(506);
                while n > 0 {
                    n -= 1;
                    if !s.is_char_boundary(n) {
                        continue;
                    }
                    buf[n..n + 4].copy_from_slice(b"...\0");
                    w = width(&buf, px);
                    if w <= max {
                        break;
                    }
                }
            }
        }
        unsafe {
            rl::DrawTextEx(
                self.0,
                buf.as_ptr().cast(),
                Vector2 {
                    x: (x - w * anchor).round(),
                    y: (y - px * 0.5).round(),
                },
                px,
                step,
                self.2,
            )
        }
    }
}
