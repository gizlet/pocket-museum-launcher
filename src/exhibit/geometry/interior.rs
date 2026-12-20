//! Each half is a stack of rounded contours. The outer contour is shared
//! with the wrapping, so even an edge-on lid has a solid, bevelled profile.
use super::{HINGE, PAPER, Point, Shape, TRAY_RIM, Vertex, atlas, outline};

// Horizontal and vertical margins, corner radius and height. The texture
// follows the mould when the two shorter cartridges use a shallower pocket.
type Ring = [f32; 4];

pub(super) fn append(vertices: &mut Vec<Vertex>, shape: Shape, card: Shape) {
    let points = outline(shape, false);
    let drop = match card {
        Shape::Gba => 81.,
        Shape::Fc => 90.,
        _ => 0.,
    };
    // A raised stack of paper on a recessed fabric lining, facing -Z.
    let lid = [
        [0., 0., 5., HINGE],
        [12., 12., 9., HINGE],
        [21., 21., 12., 50.],
        [51., 51., 9., 50.],
        [55., 55., 7., PAPER],
    ];
    // The bed is below the origin. A 70%-width cartridge resting on it
    // clears both the side clips and the closed cover, even for the FC.
    let base = [
        [0., 0., 5., TRAY_RIM],
        [12., 12., 9., TRAY_RIM],
        [20., 20., 12., 29.],
        [43., 83., 32., 29.],
        [54., 94., 26., 22.],
        [68., 108., 20., -29.],
        [76., 116., 14., -34.],
    ];
    for direction in [-1., 1.] {
        for dy in [-131., 131.] {
            clip(vertices, shape, direction, 366. + dy * (1. - drop / 250.));
        }
    }
    for (rings, inside) in [(&lid[..], true), (&base[..], false)] {
        let point = |p: Point, [x, y, r, z]: Ring| {
            let u = x + r;
            let v = y + r;
            let x = (if p.x < 300. { u } else { 600. - u }) + p.nx * r;
            let y = (if p.y < 366. { v } else { 732. - v }) + p.ny * r;
            let tuck = if !inside && u > 40. { drop } else { 0. };
            let pos = [x, if p.y < 366. { y + tuck } else { y - tuck }, z];
            let [w, h] = atlas(shape);
            let (u, v) = if inside { (600. - x, 10.) } else { (x, 396.) };
            (pos, [(1342. + u * 0.5) / w, (v + y * 0.5) / h])
        };
        let side = if inside { -1. } else { 1. };
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            let (a, b) = if inside { (b, a) } else { (a, b) };
            for pair in rings.windows(2) {
                let [outer, inner] = [pair[0], pair[1]];
                let bevel = |p: Point| {
                    let (from, uv) = point(p, outer);
                    let (to, st) = point(p, inner);
                    let dz = to[2] - from[2];
                    let run =
                        (from[0] - to[0]) * p.nx + (from[1] - to[1]) * p.ny * shape.height() / 732.;
                    let s = side / run.hypot(dz);
                    let n = [p.nx * dz * s, -p.ny * dz * s, run * s];
                    [
                        Vertex::new(shape, from, n, uv, [0.; 4]),
                        Vertex::new(shape, to, n, st, [0.; 4]),
                    ]
                };
                let [p, q] = bevel(a);
                let [r, s] = bevel(b);
                vertices.extend([p, q, r, r, q, s]);
            }
            let floor = *rings.last().unwrap();
            let flat = |(p, uv)| Vertex::new(shape, p, [0., 0., side], uv, [0.; 4]);
            let (p, uv) = point(a, floor);
            let (q, st) = point(b, floor);
            let [w, h] = atlas(shape);
            let centre = [1492. / w, if inside { 193. } else { 579. } / h];
            vertices.extend([
                flat(([300., 366., floor[3]], centre)),
                flat((q, st)),
                flat((p, uv)),
            ]);
        }
    }
}

// Mirrored spring clips terminate just short of the cartridge at x=90.
// The last slope turns down into the well, so it also reads in profile.
fn clip(vertices: &mut Vec<Vertex>, shape: Shape, direction: f32, y: f32) {
    let [w, h] = atlas(shape);
    let section = [
        [31., 24., 0.],
        [40., 35., 10.],
        [74., 35., 44.],
        [84., 25., 54.],
        [84., -34., 114.],
    ];
    let vertex = |[x, z, u]: [f32; 3], dy: f32, normal| {
        Vertex::new(
            shape,
            [300. + direction * (x - 300.), y + dy, z],
            normal,
            [(1346. + u) / w, (800. + dy) / h],
            [0.; 4],
        )
    };
    let mut quad = |a, b, c, d| {
        if direction > 0. {
            vertices.extend([a, b, c, c, b, d]);
        } else {
            vertices.extend([a, c, b, c, d, b]);
        }
    };
    for pair in section.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = f32::hypot(dx, dz);
        let n = [-direction * dz / length, 0., dx / length];
        let top = |point, dy| vertex(point, dy, n);
        quad(top(a, -24.), top(a, 24.), top(b, -24.), top(b, 24.));
        if dx > 0. {
            for side in [-1., 1.] {
                let wall = |p| vertex(p, side * 24., [0., -side, 0.]);
                let (a, b) = if side < 0. { (a, b) } else { (b, a) };
                quad(
                    wall(a),
                    wall(b),
                    wall([a[0], -34., 114.]),
                    wall([b[0], -34., 114.]),
                );
            }
        }
    }
}
