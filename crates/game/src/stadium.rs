//! Static scenery is baked into one vertex-coloured mesh per stadium / track.
use super::color;
use bevy::{
    asset::RenderAssetUsages,
    mesh::Indices,
    prelude::*,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};
use rules::Session;
use std::f32::consts::{PI, TAU};

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Lava {
    #[uniform(0)]
    pub clock: Vec4,
}
impl Material for Lava {
    fn fragment_shader() -> ShaderRef {
        "shaders/lava.wesl".into()
    }
}

#[derive(Default)]
struct Batch {
    pos: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    ind: Vec<u32>,
}
impl Batch {
    fn face(&mut self, p: [Vec3; 4], c: u32) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let col = color(c).to_linear().to_f32_array();
        let i = self.pos.len() as u32;
        self.pos.extend(p.map(|v| v.to_array()));
        self.normals.extend([n.to_array(); 4]);
        self.colors.extend([col; 4]);
        self.ind.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    fn block(&mut self, p: Vec3, q: Quat, size: Vec3, c: u32) {
        let a = q * Vec3::X * size.x * 0.5;
        let b = q * Vec3::Y * size.y * 0.5;
        let d = q * Vec3::Z * size.z * 0.5;
        for (r, u, v) in [(a, b, d), (b, d, a), (d, a, b)] {
            for k in [-1., 1.] {
                let t = p + r * k;
                let v = v * k;
                self.face([t - u - v, t + u - v, t + u + v, t - u + v], c);
            }
        }
    }
    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.ind))
    }
}
// Bend the panel in track coordinates, just as the runner's lane is
// relative to the local centreline. Gates translate without changing shape.
pub fn barrier(s: &Session, wall: rules::Part) -> Mesh {
    let size = Vec3::from(wall.size);
    let mut g = Batch::default();
    g.block(Vec3::ZERO, Quat::IDENTITY, size, 0xee2483);
    g.block(
        Vec3::Y * (size.y * 0.45),
        Quat::IDENTITY,
        Vec3::new(size.x + 0.012, 0.085, size.z + 0.012),
        0xff9eda,
    );
    for i in -1..=1 {
        g.block(
            Vec3::new(i as f32 * 0.42, 0., size.z * 0.51),
            Quat::from_rotation_z(-0.4),
            Vec3::new(0.173, size.y * 0.53, 0.03),
            0x9d1768,
        );
    }
    let at = -wall.center[2];
    let (x, y) = s.track(at);
    for p in &mut g.pos {
        let (cx, h) = s.track(at - p[2]);
        p[0] += cx - x;
        p[1] += h - y;
    }
    let (faces, _) = g.pos.as_chunks::<4>();
    let (surface_normals, _) = g.normals.as_chunks_mut::<4>();
    for (face, normals) in faces.iter().zip(surface_normals) {
        let p = Vec3::from(face[0]);
        let n = (Vec3::from(face[1]) - p)
            .cross(Vec3::from(face[2]) - p)
            .normalize_or_zero();
        normals.fill(n.to_array());
    }
    g.finish()
}

pub fn stadium(eco: bool) -> Mesh {
    let mut g = Batch::default();
    // Keep the horizon continuous as the camera climbs above the finish.
    let sky = [
        (-55., 0xf1c7ff),
        (5., 0x9aeaff),
        (28., 0x49aaff),
        (67., 0x266af7),
        (180., 0x1a2b96),
    ];
    for band in sky.windows(2) {
        for i in 0..48 {
            let corner = |j: i32, h: f32| {
                Vec3::new(0., h, -40.)
                    + Quat::from_rotation_y(j as f32 * TAU / 48.) * Vec3::Z * 141.
            };
            let (y0, c0) = band[0];
            let (y1, c1) = band[1];
            g.face(
                [
                    corner(i, y0),
                    corner(i + 1, y0),
                    corner(i + 1, y1),
                    corner(i, y1),
                ],
                c0,
            );
            let n = g.colors.len();
            g.colors[n - 2..].fill(color(c1).to_linear().to_f32_array());
        }
    }
    let mut random = 913793u32;
    let mut rand = || {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        (random >> 10) as f32 / 4194304.
    };
    if !eco {
        for i in 0..25 {
            let q = Quat::from_rotation_y(i as f32 * TAU / 25.);
            let center =
                Vec3::new(0., 13. + rand() * 24., -40.) + q * Vec3::Z * (64. + rand() * 14.);
            for j in -2..=2 {
                let x = j as f32;
                let mid = center + q * Vec3::X * x * 1.84;
                let radii = Vec2::new(2.6 + rand(), 1.45 + rand() * 1.2 - 0.17 * x.abs());
                let point =
                    |a: f32| mid + q * Vec3::X * radii.x * a.cos() + Vec3::Y * radii.y * a.sin();
                for k in 0..12 {
                    g.face(
                        [
                            mid,
                            point(k as f32 * TAU / 12.),
                            point((k + 1) as f32 * TAU / 12.),
                            mid,
                        ],
                        0xd9f2ff,
                    );
                }
            }
        }
    }
    for i in 0..64 {
        let angle = i as f32 * TAU / 64.;
        let rot = Quat::from_rotation_y(angle);
        let z = rot * Vec3::Z;
        let pos = z * 23. + Vec3::new(0., 0., if z.z > 0. { 13. } else { -95. });
        // Long sides of the stadium extend in both directions along the running lanes.
        let p = if i == 16 || i == 48 {
            Vec3::new(z.x * 23., 0., -41.)
        } else {
            pos
        };
        let len = if i == 16 || i == 48 { 110.5 } else { 2.34 };
        let col = if i % 4 < 2 { 0xff288f } else { 0x23d9ff };
        for (y, h, w, c) in [
            (-3., 10., 1., 0x221647),
            (2.8, 1.9, 0.75, 0x161136),
            (1.92, 0.13, 1., col),
            (3.72, 0.09, 1., 0xa275ff),
            (8.3, 0.74, 4., 0x291959),
            (8.17, 0.13, 4.06, 0xff39b7),
            (8.56, 0.055, 4.06, 0x6af4ff),
        ] {
            g.block(p + Vec3::Y * y, rot, Vec3::new(len, h, w), c);
        }
        let n = if len > 10. { 36 } else { 1 };
        for j in 0..n {
            let base = p + rot * Vec3::X * (len * ((j as f32 + 0.5) / n as f32 - 0.5));
            let index = i + j;
            let hue = if index % 5 < 3 { 0x34eaff } else { 0xff32a8 };
            for dx in [-0.32, 0.32] {
                for s in [-1., 1.] {
                    g.block(
                        base + rot * Vec3::new(dx, 2.8 + s * 0.26, -0.405),
                        rot * Quat::from_rotation_z(s * 0.81),
                        Vec3::new(0.82, 0.18, 0.055),
                        hue,
                    );
                }
            }
            if index % 6 == 0 {
                for dx in [-0.33, 0.33] {
                    g.block(
                        base + rot * Vec3::new(dx, 4.5, -1.3),
                        rot,
                        Vec3::new(0.13, 15., 0.2),
                        0x382974,
                    );
                    g.block(
                        base + rot * Vec3::new(dx, 4.5, -1.42),
                        rot,
                        Vec3::new(0.05, 15., 0.05),
                        col,
                    );
                }
                for k in 0..12 {
                    g.block(
                        base + rot * Vec3::new(0., k as f32 * 0.84 + 1., -1.33),
                        rot * Quat::from_rotation_z(if k % 2 == 0 { 0.68 } else { -0.68 }),
                        Vec3::new(0.08, 1.04, 0.09),
                        0xbd6df4,
                    );
                }
                let lights = base + rot * Vec3::new(0., 11.6, -1.62);
                g.block(lights, rot, Vec3::new(2.5, 1.38, 0.32), 0x272057);
                for k in 0..8 {
                    g.block(
                        lights
                            + rot
                                * Vec3::new(
                                    (k % 4) as f32 * 0.59 - 0.9,
                                    (k / 4) as f32 * 0.56 - 0.27,
                                    -0.18,
                                ),
                        rot,
                        Vec3::new(0.47, 0.45, 0.18),
                        0xffeeff,
                    );
                }
            } else if index % 3 == 0 {
                g.block(
                    base + Vec3::Y * 9.75,
                    rot,
                    Vec3::new(0.06, 2.5, 0.06),
                    0x252056,
                );
                g.block(
                    base + rot * Vec3::new(0.69, 10.65, 0.),
                    rot * Quat::from_rotation_y(0.38),
                    Vec3::new(1.45, 0.78, 0.06),
                    hue,
                );
            }
        }
        for row in 0..6 {
            let depth = row as f32 * 0.47;
            let center = p + rot * Vec3::new(0., 3.93 + row as f32 * 0.64, depth);
            let span = len * (if n == 1 { 1. + depth / 22. } else { 1. });
            g.block(
                center,
                rot,
                Vec3::new(span, 0.62, 0.73),
                if row % 2 == 0 { 0x432273 } else { 0x292557 },
            );
            let seats = if eco { n * 2 } else { n * 5 };
            for j in 0..seats {
                let spot = center
                    + rot
                        * Vec3::new(
                            span * ((j as f32 + 0.5) / seats as f32 - 0.5),
                            0.47 + rand() * 0.12,
                            -0.16,
                        );
                let c = [
                    0xff51a2, 0x8953dc, 0x567bff, 0x312254, 0x382775, 0x23d4e9, 0xffb75c, 0xb244b5,
                ][(rand() * 8.) as usize];
                let x = rot * Vec3::X * 0.158;
                let y = Vec3::Y * 0.24;
                g.face([spot - x - y, spot - x + y, spot + x + y, spot + x - y], c);
            }
        }
    }
    g.finish()
}

pub fn runway(s: &Session) -> Mesh {
    let mut g = Batch::default();
    let end = s.track_length();
    let half = s.track_width() * 0.5;
    let point = |d: f32, t: f32, y: f32| {
        let (x, h) = s.track(t.clamp(0., end));
        Vec3::new(x + d, y + h, -t)
    };
    for step in -16..((end + 4.) * 4.) as i32 {
        let t = step as f32 * 0.25;
        let u = t + 0.25;
        let width = |v: f32| half + 2.2 * (1. - v * 0.25).clamp(0., 1.);
        let (a, b) = (width(t), width(u));
        let (l, r) = (point(-a, t, 0.), point(a, t, 0.));
        let (l2, r2) = (point(-b, u, 0.), point(b, u, 0.));
        g.face(
            [l, r, r2, l2],
            if step % 32 == 0 {
                0x3975ef
            } else if step.rem_euclid(128) < 64 {
                0x295fed
            } else {
                0x2c66f2
            },
        );
        for side in [-1., 1.] {
            let p = |dist: f32, h: f32| point((a - dist) * side, t, h);
            let q = |dist: f32, h: f32| point((b - dist) * side, u, h);
            for (d, e, c) in [
                (0., 0.16, 0x25ffff),
                (0.17, 0.27, 0x1355d4),
                (0.30, 0.33, 0x91eaff),
            ] {
                g.face([p(d, 0.009), p(e, 0.009), q(e, 0.009), q(d, 0.009)], c);
            }
            for (low, high, c) in [
                (-0.24, 0.01, 0x00d9f8),
                (-0.6, -0.24, 0x1c1b5d),
                (-0.68, -0.6, 0xac4afd),
            ] {
                g.face([p(0., low), p(0., high), q(0., high), q(0., low)], c);
            }
            if step % 32 == 8 && t > 1. {
                let root = p(0.27, -0.6);
                g.block(
                    root - Vec3::Y * (root.y + 5.) * 0.5,
                    Quat::IDENTITY,
                    Vec3::new(0.3, root.y + 5., 0.45),
                    0x312257,
                );
                g.block(
                    root - Vec3::Y * 1.52,
                    Quat::from_rotation_x(side * 0.68),
                    Vec3::new(0.23, 3.9, 0.26),
                    0x4d3883,
                );
            }
        }
    }
    for i in 0..10 {
        let dist = 5.0 + i as f32 * 8.;
        let mid = s.safe_d(dist);
        for off in [0., 0.56] {
            for k in [-1., 1.] {
                let a = point(mid, dist + off + 0.44, 0.035);
                let b = point(mid + k * 0.66, dist + off, 0.035);
                let dv = Vec3::new(0., -0.04, 0.22);
                let dv = if a.y == b.y { Vec3::Z * 0.22 } else { dv };
                g.face([a, b, b + dv, a + dv], 0xffea15);
            }
        }
    }
    for d in [-1., 1.] {
        let at = point(d * half, end, 2.);
        g.block(at, Quat::IDENTITY, Vec3::new(0.58, 4.2, 0.54), 0xfe258b);
        g.block(
            at + Vec3::Z * 0.28,
            Quat::IDENTITY,
            Vec3::new(0.16, 4., 0.08),
            0xffb6ee,
        );
    }
    for i in 0..16 {
        for j in 0..3 {
            let c = if (i + j) % 2 == 0 { 0xffffff } else { 0x181540 };
            let x = (i as f32 - 7.5) * half / 8.;
            for (l, h) in [(0., 0.024), (0., 3.7)] {
                let mut p = point(x, end + l, h);
                if h > 1. {
                    p.y += j as f32 * 0.3;
                } else {
                    p.z += j as f32 * 0.3;
                }
                g.block(
                    p,
                    Quat::IDENTITY,
                    Vec3::new(half / 8. + 0.002, if h > 1. { 0.3 } else { 0.02 }, 0.3),
                    c,
                );
            }
        }
    }
    g.finish()
}

pub fn number(id: u8) -> Mesh {
    let mut g = Batch::default();
    let masks = [0x3f, 6, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 7, 0x7f, 0x6f];
    for (dx, digit) in [(-0.064, id / 10), (0.064, id % 10)] {
        let layout = [
            (0., 0.09),
            (0.043, 0.045),
            (0.043, -0.045),
            (0., -0.09),
            (-0.043, -0.045),
            (-0.043, 0.045),
            (0., 0.),
        ];
        for (i, (x, y)) in layout.into_iter().enumerate() {
            if masks[digit as usize] & (1 << i) != 0 {
                let size = if x == 0. {
                    Vec3::new(0.112, 0.032, 0.007)
                } else {
                    Vec3::new(0.032, 0.102, 0.007)
                };
                g.block(
                    Vec3::new(dx + x + y * 0.14, y, 0.),
                    Quat::IDENTITY,
                    size,
                    0xffffff,
                );
            }
        }
    }
    g.finish()
}

pub fn marker() -> Mesh {
    let mut g = Batch::default();
    for (z, k, c) in [(0., 1., 0x180d36), (0.015, 0.73, 0xffec00)] {
        let r = 0.2 * k;
        let l = Vec3::new(-r, r * 0.58, z);
        let a = Vec3::new(0., -r, z);
        let b = Vec3::new(r, r * 0.58, z);
        g.face([l, a, b, b], c);
    }
    g.finish()
}

pub fn disc_rim() -> Mesh {
    let mut g = Batch::default();
    for i in 0..72 {
        let point = |j: i32, r: f32, y: f32| {
            Quat::from_rotation_y(j as f32 * PI / 36.) * Vec3::new(0., y, r)
        };
        g.face(
            [
                point(i, 4.77, 0.012),
                point(i, 5., 0.012),
                point(i + 1, 5., 0.012),
                point(i + 1, 4.77, 0.012),
            ],
            if i % 3 == 0 { 0x36238b } else { 0xffdf13 },
        );
        g.face(
            [
                point(i, 5.015, -0.36),
                point(i, 5.015, -0.05),
                point(i + 1, 5.015, -0.05),
                point(i + 1, 5.015, -0.36),
            ],
            if i % 3 == 0 { 0x261657 } else { 0xff299a },
        );
        if i % 9 == 0 {
            g.face(
                [
                    point(i, 0.8, 0.009),
                    point(i, 4.77, 0.009),
                    point(i + 1, 4.77, 0.009),
                    point(i + 1, 0.8, 0.009),
                ],
                0x8156d7,
            );
        }
    }
    g.finish()
}
