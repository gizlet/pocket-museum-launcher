//! Static, textured meshes drawn directly into raylib's current 2D frame.
//! The shape and lettering are separate so loading a game's art never needs
//! a framebuffer pass, a readback, or a copy of the caller's texture.

mod geometry;
mod gpu;
mod print;

use crate::catalog::{Game, Platform};
use gpu::{Material, Mesh, Program};
use raylib_sys as rl;
use std::path::Path;

#[derive(Clone, Copy)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub light: f32,
    /// Seconds since selection. Zero holds a still, unlit foil pass.
    pub ambient: f32,
    pub boxed: bool,
    pub nes: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Gb,
    Gbc,
    Gba,
    Fc,
    Nes,
    Snes,
    Pce,
    Wswan,
    Box,
    SquareBox,
}

const SHAPES: [Shape; 10] = [
    Shape::Gb,
    Shape::Gbc,
    Shape::Gba,
    Shape::Fc,
    Shape::Nes,
    Shape::Snes,
    Shape::Pce,
    Shape::Wswan,
    Shape::Box,
    Shape::SquareBox,
];

impl Shape {
    fn for_game(platform: Platform, boxed: bool, nes: bool) -> Self {
        match (platform, boxed) {
            (Platform::Gba, true) => Self::SquareBox,
            (_, true) => Self::Box,
            (Platform::Gb, false) => Self::Gb,
            (Platform::Gbc, false) => Self::Gbc,
            (Platform::Gba, false) => Self::Gba,
            (Platform::Nes, false) if nes => Self::Nes,
            (Platform::Nes, false) => Self::Fc,
            (Platform::Snes, false) => Self::Snes,
            (Platform::Pce, false) => Self::Pce,
            (Platform::Wswan, false) => Self::Wswan,
        }
    }

    fn boxed(self) -> bool {
        matches!(self, Self::Box | Self::SquareBox)
    }

    fn height(self) -> f32 {
        match self {
            Self::Gb | Self::Gbc => 684.,
            Self::Gba => 357.,
            Self::Fc => 390.,
            Self::Nes => 660.,
            Self::Snes => 414.,
            Self::Pce => 678.,
            Self::Wswan => 402.,
            Self::Box => 732.,
            Self::SquareBox => 612.,
        }
    }

    fn depth(self) -> f32 {
        match self {
            Self::Box | Self::SquareBox => 132.,
            Self::Snes => 98.,
            Self::Fc => 92.,
            Self::Wswan => 72.,
            Self::Pce => 34.,
            _ => 84.,
        }
    }

    fn dye(self, id: &str) -> [f32; 4] {
        let choice = id
            .bytes()
            .fold(0u32, |h, val| h.wrapping_mul(31).wrapping_add(val as u32));
        match self {
            Self::Gbc => match id {
                "tour:star" => [1.27, 0.75, 0.19, 0.12],
                "tour:tide" => [0.23, 1.03, 0.9, 0.12],
                _ => [
                    [0.26, 1.03, 0.9, 0.12],
                    [1.25, 0.74, 0.2, 0.12],
                    [0.84, 0.55, 1.25, 0.12],
                    [0.25, 0.73, 1.25, 0.12],
                ][choice as usize % 4],
            },
            Self::Gb => [1.08, 1.07, 1.01, 0.034],
            Self::Gba if id == "tour:moon" => [0.54, 0.29, 0.37, 0.06],
            Self::Gba => [0.42, 0.44, 0.54, 0.06],
            Self::Fc if id == "tour:jungle" => [0.24, 0.48, 0.84, 0.065],
            Self::Fc => [1.15, 0.275, 0.235, 0.065],
            Self::Nes => [1.05, 1.08, 1.07, 0.038],
            Self::Snes => [1.03, 1.01, 1.08, 0.045],
            Self::Pce => [1.09, 1.07, 1.03, 0.088],
            Self::Wswan => [
                [0.44, 0.50, 0.57, 0.07],
                [0.37, 0.49, 0.50, 0.07],
                [0.52, 0.53, 0.58, 0.06],
            ][choice as usize % 3],
            _ => [1., 1., 1., 0.05],
        }
    }
}

pub fn aspect(platform: Platform, boxed: bool, nes: bool) -> f32 {
    Shape::for_game(platform, boxed, nes).height() / 600.
}

/// Cache just the geometry of the print. All texture handles come from the
/// current draw call, including when the caller evicts and reloads a cover.
struct Print {
    shape: Shape,
    platform: Platform,
    title: String,
    id: String,
    serial: usize,
    font: u32,
    art_size: Option<(i32, i32)>,
    manual: bool,
    mesh: Mesh,
    last_used: u64,
}

pub struct Exhibits {
    program: Program,
    materials: [Material; 9],
    shells: [Mesh; 10],
    cases: [Mesh; 3],
    labels: Vec<Print>,
    count: u64,
}

const LABEL_CAPACITY: usize = 24;

impl Exhibits {
    pub fn new(assets: &Path) -> Self {
        let root = assets.join("exhibits");
        Self {
            program: Program::new(),
            materials: [
                "gb.png",
                "gbc.png",
                "gba.png",
                "fc.png",
                "nes.png",
                "snes.png",
                "pce.png",
                "wswan.png",
                "box.png",
            ]
            .map(|file| Material::load(&root.join(file))),
            shells: SHAPES.map(|shape| Mesh::upload(&geometry::shell(shape))),
            cases: [Shape::Gb, Shape::Fc, Shape::Gba]
                .map(|card| Mesh::upload(&geometry::case(card))),
            labels: Vec::with_capacity(LABEL_CAPACITY),
            count: 0,
        }
    }

    pub fn draw(&mut self, game: &Game, font: rl::Font, art: Option<rl::Texture2D>, pose: Pose) {
        self.render(game, font, art, pose, None);
    }

    /// The base stays at `pose` throughout. Draw the loose cartridge afterwards
    /// at the same centre, 70% of the box width. The lid occludes it until clear.
    pub fn case(
        &mut self,
        game: &Game,
        font: rl::Font,
        art: Option<rl::Texture2D>,
        pose: Pose,
        open: f32,
    ) {
        let pose = Pose {
            boxed: true,
            ..pose
        };
        self.render(game, font, art, pose, (open > 0.).then_some(open.min(1.)));
    }

    fn render(
        &mut self,
        game: &Game,
        font: rl::Font,
        art: Option<rl::Texture2D>,
        pose: Pose,
        open: Option<f32>,
    ) {
        if pose.width <= 0. {
            return;
        }
        let shape = Shape::for_game(game.platform, pose.boxed, pose.nes);
        let art = art.filter(|t| t.id != 0 && t.width > 0 && t.height > 0);
        let art_size = art.map(|t| (t.width, t.height));
        let manual = open.is_some();
        self.count += 1;
        let hit = self.labels.iter().position(|label| {
            label.serial == game.serial
                && label.shape == shape
                && label.font == font.texture.id
                && label.art_size == art_size
                && label.manual == manual
                && label.platform == game.platform
                && label.title == game.title
                && label.id == game.id
        });
        let i = hit.unwrap_or_else(|| {
            if self.labels.len() == LABEL_CAPACITY {
                let (oldest, _) = self
                    .labels
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, label)| label.last_used)
                    .unwrap();
                self.labels.swap_remove(oldest);
            }
            self.labels.push(Print {
                shape,
                platform: game.platform,
                title: game.title.clone(),
                id: game.id.clone(),
                serial: game.serial,
                font: font.texture.id,
                art_size,
                manual,
                mesh: Mesh::upload(&print::layout(game, font, shape, art_size, manual)),
                last_used: self.count,
            });
            self.labels.len() - 1
        });
        self.labels[i].last_used = self.count;
        let atlas = &self.materials[(shape as usize).min(Shape::Box as usize)];
        let shell = if manual {
            match Shape::for_game(game.platform, false, pose.nes) {
                Shape::Fc | Shape::Snes | Shape::Wswan => &self.cases[1],
                Shape::Gba => &self.cases[2],
                _ => &self.cases[0],
            }
        } else {
            &self.shells[shape as usize]
        };
        self.program.draw(
            pose,
            shape.dye(&game.id),
            [
                atlas.0.id,
                art.map_or(atlas.0.id, |texture| texture.id),
                font.texture.id,
            ],
            shell,
            &self.labels[i].mesh,
            open,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_tracks_only_applicable_options() {
        assert_eq!(aspect(Platform::Nes, false, false), 0.65);
        assert_eq!(aspect(Platform::Nes, false, true), 1.1);
        for nes in [false, true] {
            assert_eq!(aspect(Platform::Nes, true, nes), 1.22);
            assert_eq!(aspect(Platform::Gb, false, nes), 1.14);
            assert_eq!(aspect(Platform::Gbc, false, nes), 1.14);
            assert_eq!(aspect(Platform::Gba, false, nes), 0.595);
            assert_eq!(aspect(Platform::Gba, true, nes), 1.02);
            assert_eq!(aspect(Platform::Snes, false, nes), 0.69);
            assert_eq!(aspect(Platform::Snes, true, nes), 1.22);
            assert_eq!(aspect(Platform::Pce, false, nes), 1.13);
            assert_eq!(aspect(Platform::Pce, true, nes), 1.22);
            assert_eq!(aspect(Platform::Wswan, false, nes), 0.67);
            assert_eq!(aspect(Platform::Wswan, true, nes), 1.22);
        }
    }
}
