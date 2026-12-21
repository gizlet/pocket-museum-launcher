//! Artwork coordinates start at the top left. The object space is centred,
//! Y up, with one unit equal to 600 artwork pixels and +Z towards the viewer.

mod interior;

use super::Shape;

pub(super) const HINGE: f32 = 36.;
// Keep stationary vertices strictly behind the pivot, including after rounding.
const TRAY_RIM: f32 = HINGE - 0.001;
pub(super) const PAPER: f32 = 39.;

// The box has two half-size interior panels packed beside its outer wrap.
pub(super) fn atlas(shape: Shape) -> [f32; 2] {
    match shape {
        Shape::Box | Shape::SquareBox => [1652., 864.],
        Shape::Gbc => [1884., 768.],
        _ => [
            1200. + shape.depth().max(84.),
            shape.height() + shape.depth().max(84.),
        ],
    }
}

#[derive(Clone, Copy)]
#[cfg_attr(test, derive(PartialEq))]
#[repr(C)]
pub(super) struct Vertex {
    pub(super) pos: [f32; 3],
    normal: [f32; 3],
    pub(super) uv: [f32; 2],
    // w selects plastic, acrylic, cover, ink, scenery or foil. xyz depend on it.
    material: [f32; 4],
}

impl Vertex {
    pub fn new(
        shape: Shape,
        [x, y, z]: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        material: [f32; 4],
    ) -> Self {
        let height = if shape.boxed() { 732. } else { shape.height() };
        Self {
            pos: [
                x / 600. - 0.5,
                (0.5 - y / height) * shape.height() / 600.,
                z / 600.,
            ],
            normal,
            uv,
            material,
        }
    }
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    nx: f32,
    ny: f32,
}

impl Point {
    fn offset(self, inset: f32) -> [f32; 2] {
        [self.x - self.nx * inset, self.y - self.ny * inset]
    }
}

fn outline(shape: Shape, lip: bool) -> Vec<Point> {
    let r = if shape.boxed() {
        5.
    } else if matches!(shape, Shape::Gba | Shape::Wswan) {
        14.
    } else if shape == Shape::Pce {
        18.
    } else if shape == Shape::Snes {
        24.
    } else {
        21.
    };
    let h = if lip {
        84.
    } else if shape.boxed() {
        732.
    } else {
        shape.height()
    };
    // The upper end of the short card seats inside the wider lip. Keeping
    // its top recessed avoids two coincident top surfaces when tilted.
    let (x, y) = if shape == Shape::Gba && !lip {
        (14., 60.)
    } else {
        (0., 0.)
    };
    let mut path = Vec::new();
    // A negative radius traverses the concave corner of the GB lock recess.
    let mut corner = |x: f32, y: f32, radius: f32, degrees: f32| {
        let steps = if shape.boxed() { 3 } else { 5 };
        for i in 0..=steps {
            let theta = (degrees + radius.signum() * i as f32 * 90. / steps as f32).to_radians();
            let (ny, nx) = theta.sin_cos();
            path.push(Point {
                x: x + nx * radius,
                y: y + ny * radius,
                nx,
                ny,
            });
        }
    };
    corner(x + r, y + r, r, 180.);
    if shape == Shape::Gb {
        corner(515., 10., 10., 270.);
        corner(535., 47., -10., 0.);
        corner(590., 67., 10., 270.);
    } else {
        corner(600. - x - r, y + r, r, 270.);
    }
    corner(600. - x - r, h - r, r, 0.);
    corner(x + r, h - r, r, 90.);
    path
}

struct Body {
    shape: Shape,
    lip: bool,
    half_depth: f32,
    bevel: f32,
    h: f32,
    atlas: [f32; 2],
}

impl Body {
    fn new(shape: Shape, lip: bool) -> Self {
        let h = if shape.boxed() { 732. } else { shape.height() };
        let d = shape.depth();
        Self {
            shape,
            lip,
            h,
            half_depth: d * 0.5 + if lip { 7. } else { 0. },
            bevel: if shape.boxed() {
                3.
            } else if lip || shape == Shape::Pce {
                5.
            } else {
                8.
            },
            atlas: atlas(shape),
        }
    }

    fn face(&self, [x, y]: [f32; 2], sign: f32) -> Vertex {
        let u = if sign > 0. { x } else { 1200. - x };
        let acrylic = if self.shape == Shape::Gbc { 1. } else { 0. };
        Vertex::new(
            self.shape,
            [x, y, self.half_depth * sign],
            [0., 0., sign],
            [u / self.atlas[0], y / self.atlas[1]],
            [1. - x / 600., y / self.h, 0., acrylic],
        )
    }

    // Rounded profile from the flat front to the split seam and around to
    // the rear. Derive normals analytically so the highlight moves smoothly.
    fn rim(
        &self,
        point: Point,
        angle: f32,
        side: f32,
        horizontal: bool,
        split: Option<f32>,
    ) -> Vertex {
        let (out, face) = angle.to_radians().sin_cos();
        let [x, y] = point.offset((1. - out) * self.bevel);
        let z = split.unwrap_or((self.half_depth - (1. - face) * self.bevel) * side);
        let d = self.shape.depth();
        let across = (0.5 - z / (2. * self.half_depth)) * (d - 4.) + 2.;
        let [u, v] = if horizontal && (!self.lip || point.ny < 0.) {
            if point.ny < 0. {
                [600. + x, self.h + across]
            } else {
                [x, self.h + d - across]
            }
        } else {
            let along = if point.nx > 0. { across } else { d - across };
            [1200. + along, y.clamp(3., self.h - 3.)]
        };
        Vertex::new(
            self.shape,
            [x, y, z],
            [point.nx * out, -point.ny * out, face * side],
            [u / self.atlas[0], v / self.atlas[1]],
            [0.; 4],
        )
    }

    fn append(&self, vertices: &mut Vec<Vertex>, hinged: bool) {
        let points = outline(self.shape, self.lip);
        let centre = [300., if self.lip { 42. } else { self.h * 0.5 }];
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            // All outlines, including the locking recess, are star-shaped
            // about the centre. Winding is reversed on the opposite side.
            for s in [1., -1.] {
                let (p, q) = if s > 0. { (b, a) } else { (a, b) };
                vertices.extend([
                    self.face(centre, s),
                    self.face(p.offset(self.bevel), s),
                    self.face(q.offset(self.bevel), s),
                ]);
            }
            let horizontal = (a.x - b.x).abs() > (a.y - b.y).abs();
            let ring = |angle, s, split| [a, b].map(|p| self.rim(p, angle, s, horizontal, split));
            let mut previous = ring(0., 1., None);
            let mut join = |previous: [Vertex; 2], next: [Vertex; 2]| {
                vertices.extend([
                    previous[0],
                    previous[1],
                    next[0],
                    next[0],
                    previous[1],
                    next[1],
                ]);
            };
            for (angle, s) in [
                (30., 1.),
                (60., 1.),
                (90., 1.),
                (90., -1.),
                (60., -1.),
                (30., -1.),
                (0., -1.),
            ] {
                if hinged && angle == 90. && s < 0. {
                    // End one sidewall and start another, without a triangle
                    // bridging the stationary base and the moving cover.
                    join(previous, ring(90., 1., Some(HINGE)));
                    previous = ring(90., -1., Some(TRAY_RIM));
                }
                let next = ring(angle, s, None);
                join(previous, next);
                previous = next;
            }
        }
    }
}

pub(super) fn shell(shape: Shape) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    Body::new(shape, false).append(&mut vertices, false);
    if shape == Shape::Gba {
        Body::new(shape, true).append(&mut vertices, false);
    }
    vertices
}

pub(super) fn case(card: Shape) -> Vec<Vertex> {
    let shape = if card == Shape::Gba {
        Shape::SquareBox
    } else {
        Shape::Box
    };
    let mut vertices = Vec::with_capacity(2400);
    Body::new(shape, false).append(&mut vertices, true);
    interior::append(&mut vertices, shape, card);
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_triangle_belongs_to_just_one_half_of_the_case() {
        for card in [
            Shape::Gb,
            Shape::Gba,
            Shape::Fc,
            Shape::Snes,
            Shape::Pce,
            Shape::Wswan,
        ] {
            let vertices = case(card);
            let split = HINGE / 600.;
            for [a, b, c] in vertices.as_chunks::<3>().0 {
                let half = |v: &Vertex| v.pos[2] >= split;
                assert_eq!(half(a), half(b));
                assert_eq!(half(b), half(c));
            }
            // A clear bed for the cartridge, with a separate raised manual.
            let bed = |v: &&Vertex| v.normal[2] == 1. && v.pos[2] == -34. / 600.;
            let max = |axis: usize| {
                vertices
                    .iter()
                    .filter(bed)
                    .map(|v| v.pos[axis])
                    .fold(0., f32::max)
            };
            assert!(max(0) >= 0.35 && max(1) >= 0.35 * card.height() / 600.);
            assert!(
                vertices
                    .iter()
                    .any(|v| v.normal[2] == -1. && v.pos[2] == PAPER / 600.)
            );
            assert!(
                vertices
                    .iter()
                    .any(|v| v.pos[0] == -0.5 && v.pos[2] == split)
            );
        }
    }

    #[test]
    fn shells_have_consistent_winding_and_valid_uvs() {
        let shells = super::super::SHAPES.map(|shape| (shape, shell(shape)));
        let cases = [Shape::Gb, Shape::Gba, Shape::Fc].map(|shape| (shape, case(shape)));
        for (shape, v) in shells.into_iter().chain(cases) {
            assert!(v.len() <= 2400);
            assert!(
                v.iter()
                    .flat_map(|p| p.uv)
                    .all(|value| (0.0..=1.).contains(&value))
            );
            for tri in v.as_chunks::<3>().0 {
                let [a, b, c] = [tri[0].pos, tri[1].pos, tri[2].pos];
                let [x, y, z] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let [u, v, w] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let [nx, ny, nz] = tri[0].normal;
                let dot = nx * (y * w - z * v) + ny * (z * u - x * w) + nz * (x * v - y * u);
                assert!(dot > 0., "{shape:?} {a:?} {b:?} {c:?}");
            }
        }
    }
}
