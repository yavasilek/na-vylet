//! Front-facing play windows at z = 0, with a separate depth layer for
//! the water. All the fixed masonry and distant houses share one mesh.
use super::{Brush, FRAC_PI_2, Game, ID, INK, MINT, Shape, WHITE, color};
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use rules::FireState;
use std::f32::consts::TAU;

const GOLD: u32 = 0xffd735;
const RED: u32 = 0xff293d;
const NAVY: u32 = 0x172044;
const STEEL: u32 = 0x8c9fc8;
const GREEN: u32 = 0x48ffab;
const TURRET: Vec3 = Vec3::new(-0.68, 1.16, 0.41);

#[derive(Default)]
struct Batch {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Batch {
    fn face(&mut self, points: [Vec3; 4], low: u32, high: u32) {
        let base = self.points.len() as u32;
        self.colors
            .extend([low, low, high, high].map(|c| color(c).to_linear().to_f32_array()));
        self.points.extend(points.map(|p| p.to_array()));
        self.indices.extend([base, base + 1, base + 2]);
        if points[2] != points[3] {
            self.indices.extend([base, base + 2, base + 3]);
        }
    }

    fn panel(&mut self, p: Vec3, w: f32, h: f32, low: u32, high: u32) {
        let x = Vec3::X * (w * 0.5);
        let y = Vec3::Y * (h * 0.5);
        self.face([p - x - y, p + x - y, p + x + y, p - x + y], low, high);
    }

    fn finish(self) -> Mesh {
        // Reuse the prewarmed vertex layout of the stadium and numbers.
        // Adding unused UVs here creates a separate coloured PBR pipeline.
        let normals = vec![[0., 0., 1.]; self.points.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

pub(super) fn mesh() -> Mesh {
    let mut b = Batch::default();
    let v = Vec3::new;
    b.panel(v(0., -21., -9.), 160., 39., 0x392b63, 0xffb97a);
    b.panel(v(0., 6.5, -9.), 160., 16., 0xffdb97, 0x4fcaff);
    b.panel(v(0., 35., -9.), 160., 41., 0x4fcaff, 0x2575d6);
    for side in [-1., 1.] {
        for k in 0..13 {
            let i = k as f32;
            let h = 8.1 + 2.32 * (i * 3.8 + side).sin();
            let p = v(side * (6.1 + i * 3.52), 0.5 * h - 2., -4. + 0.025 * i);
            b.panel(p, 3.43, h, 0x7787d0, 0x9fc2eb);
            b.panel(p + v(0., h * 0.5, 0.012), 3.49, 0.26, 0x5269bd, 0x899bdf);
            for row in 0..3 {
                for dx in [-1., 0., 1.] {
                    let at = p + v(dx, h * 0.5 - 1. - row as f32 * 1.6, 0.015);
                    b.panel(at, 0.58, 0.91, 0x6c90db, 0x4669b0);
                }
            }
        }
    }
    b.panel(v(0., -19.96, -1.03), 128., 42., 0x231644, 0x585278);
    b.panel(v(0., 0.38, -0.93), 128., 0.34, 0x746d9a, 0xb3d5ed);
    for i in -21..22 {
        b.panel(
            v(i as f32 * 2.72, -0.85, -0.88),
            1.4,
            0.16,
            0xf9d692,
            0xffedc0,
        );
    }
    b.panel(v(0., 4.54, -0.67), 8.42, 7.94, 0xc8686d, 0xffb978);
    b.panel(v(0., 1.09, -0.62), 8.46, 1.1, 0x54487b, 0x756ba0);
    for i in -1..=1 {
        for row in 0..3 {
            let p = v(i as f32 * 2.68, 7.13 - row as f32 * 2.19, 0.);
            b.panel(p + v(0., -0.056, -0.49), 2.39, 1.94, 0xae5866, 0xcd776c);
            b.panel(p + v(0., 0., -0.39), 2.28, 1.83, 0xffcf9f, 0xfff5d9);
            b.panel(p + v(0., 0., -0.30), 2.024, 1.588, 0x584278, 0x181944);
            b.panel(p + v(0., -0.016, -0.222), 1.90, 1.439, 0x5275ab, 0x27386d);
            b.panel(p + v(0., 0., -0.205), 0.083, 1.476, 0x394b82, 0x302758);
            b.panel(p + v(0., 0.291, -0.194), 1.939, 0.077, 0x394b82, 0x302758);
            b.panel(p + v(0., -0.864, -0.18), 2.39, 0.18, 0xd79087, 0xffedd2);
            for dx in [-0.76, 0.23] {
                let a = p + v(dx, -0.32, -0.17);
                b.face(
                    [
                        a,
                        a + Vec3::X * 0.12,
                        a + v(0.322, 0.49, 0.),
                        a + v(0.202, 0.49, 0.),
                    ],
                    0x445d96,
                    0x526ca9,
                );
            }
        }
    }
    for x in [-4.055, 4.055] {
        b.panel(v(x, 4.94, -0.31), 0.205, 7.07, 0xffaa81, 0xffe0a3);
    }
    for y in [1.62, 8.31] {
        b.panel(v(0., y, -0.077), 8.61, 0.209, 0x55346c, 0x805095);
        b.panel(v(0., y + 0.112, -0.061), 8.72, 0.111, 0xffc885, 0xfff1b9);
    }
    b.finish()
}

// Irregular tapered rings give the tongues a rounded belly and a curled
// tip. A warm yellow core is built into the same mesh for every flame.
pub(super) fn flame_mesh() -> Mesh {
    let mut b = Batch::default();
    let rings = [
        (0., 0.06, 0., 0xff5a1f, 0xffbb08),
        (0.08, 0.32, 0., 0xff3c22, 0xffeb00),
        (0.26, 0.49, -0.01, 0xff521e, 0xfffd93),
        (0.46, 0.46, 0.016, 0xff7116, 0xffef3c),
        (0.65, 0.295, 0.076, 0xff9419, 0xffd105),
        (0.82, 0.155, 0.032, 0xff8910, 0xffc500),
        (0.94, 0.062, -0.057, 0xff5f1d, 0xffd105),
        (1., 0., -0.15, 0xff4229, 0xffdf20),
    ];
    for core in [false, true] {
        let point = |(y, r, bend, _, _): (f32, f32, f32, u32, u32), i: usize| {
            let (sin, cos) = (TAU * (i % 14) as f32 / 14.).sin_cos();
            let p = Vec3::new(bend + r * cos, y, r * 0.62 * sin);
            if core {
                p * Vec3::new(-0.54, 0.62, 0.46) + Vec3::new(0., 0.036, 0.242)
            } else {
                p
            }
        };
        for pair in rings.windows(2) {
            let (a, c) = (pair[0], pair[1]);
            for i in 0..14 {
                b.face(
                    [point(a, i), point(a, i + 1), point(c, i + 1), point(c, i)],
                    if core { a.4 } else { a.3 },
                    if core { c.4 } else { c.3 },
                );
            }
        }
    }
    b.finish()
}

fn truck(b: &mut Brush, helmet: u32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    let front = Quat::from_rotation_x(FRAC_PI_2);
    b.ball(v(0., -0.257, 0.14), v(4.27, 0.23, 0.58), 0x302149);
    b.cube(v(0., 0.181, 0.), v(3.91, 0.35, 0.83), NAVY);
    b.cube(v(-0.644, 0.579, 0.), v(2.474, 0.842, 0.83), RED);
    b.cube(v(1.23, 0.708, 0.), v(1.268, 1.108, 0.834), RED);
    b.cube(v(1.217, 1.234, 0.), v(1.36, 0.127, 0.91), WHITE);
    b.cube(v(1.22, 0.902, 0.427), v(1.026, 0.523, 0.063), NAVY);
    b.cube(v(0., 0.485, 0.428), v(3.79, 0.155, 0.068), WHITE);
    b.cube(v(-1.33, 0.699, 0.463), v(0.674, 0.509, 0.062), NAVY);
    b.shape(
        Shape::Number(17),
        v(-1.39, 0.703, 0.51),
        ID,
        Vec3::splat(1.95),
        0,
    );
    b.cube(v(1.219, 1.384, 0.), v(0.549, 0.16, 0.396), MINT);
    b.cube(v(1.83, 0.427, 0.467), v(0.202, 0.18, 0.109), GOLD);
    b.cube(v(1.881, 0.186, 0.402), v(0.355, 0.119, 0.36), STEEL);
    b.ball(v(1.227, 0.889, 0.469), v(0.479, 0.458, 0.22), helmet);
    b.ball(v(1.23, 0.878, 0.535), v(0.392, 0.241, 0.158), INK);
    b.ball(v(1.163, 0.918, 0.604), v(0.108, 0.052, 0.033), WHITE);
    for x in [-1.189, 1.193] {
        for (diameter, z, tint) in [
            (0.74, 0.448, NAVY),
            (0.47, 0.522, WHITE),
            (0.249, 0.582, STEEL),
        ] {
            b.shape(
                Shape::Drum,
                v(x, 0.126, z),
                front,
                v(diameter, 0.163, diameter),
                tint,
            );
        }
    }
    b.cube(v(-0.18, 0.745, 0.453), v(1.29, 0.373, 0.064), STEEL);
    if !eco {
        for i in 0..4 {
            b.cube(
                v(-0.18, 0.621 + i as f32 * 0.081, 0.503),
                v(1.159, 0.037, 0.039),
                WHITE,
            );
        }
    }
    b.ball(TURRET, v(0.483, 0.441, 0.461), STEEL);
    b.ball(TURRET + Vec3::Z * 0.17, Vec3::splat(0.264), NAVY);
}

fn window(b: &mut Brush, s: &FireState, i: usize, t: f32, help: bool, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::from(s.positions[i]), ID);
    if s.burning[i] {
        let p = s.progress[i];
        let phase = t * 4.5 + i as f32 * 2.31;
        let height = (1.01 + 0.62 * s.power[i]) * (1. - 0.64 * p);
        let width = (0.92 + 0.34 * s.power[i]) * (1. - 0.48 * p);
        let focus = s.aim == Some(i as u8);
        if focus || (help && s.target == Some(i as u8)) {
            b.cube(
                v(0., 0., -0.108),
                v(2.227, 1.803, 0.06),
                if focus { MINT } else { GOLD },
            );
        }
        b.cube(v(0., 0., -0.039), v(1.992, 1.56, 0.057), 0x502036);
        for side in [-1., 1.] {
            b.shape(
                Shape::Flame,
                v(side * width * 0.37, -0.577, 0.117),
                Quat::from_rotation_z(-side * 0.131 + 0.074 * phase.cos()),
                v(
                    0.58 * width,
                    height * (0.64 + 0.096 * (phase + side).sin()),
                    0.48,
                ),
                0,
            );
        }
        b.shape(
            Shape::Flame,
            v(0., -0.61, 0.241),
            Quat::from_rotation_z(0.099 * phase.sin()),
            v(width * 0.904, height * (0.929 + 0.053 * phase.cos()), 0.536),
            0,
        );
        if !eco {
            for j in [-1., 1.] {
                b.ball(
                    v(j * 0.739, 0.468 + 0.135 * (phase + j).sin(), 0.186),
                    Vec3::splat(0.079),
                    GOLD,
                );
            }
        }
        if p > 0. {
            b.cube(v(0., -0.684, 0.247), v(1.866, 0.192, 0.067), INK);
            b.cube(
                v((p - 1.) * 0.882, -0.684, 0.311),
                v(p * 1.764, 0.118, 0.074),
                MINT,
            );
        }
    } else if s.progress[i] == 1. {
        b.cube(v(0., 0., -0.05), v(1.931, 1.504, 0.064), 0x116569);
        b.limb(v(-0.462, 0., 0.03), v(-0.126, -0.31, 0.03), 0.202, GREEN);
        b.limb(
            v(-0.146, -0.307, 0.041),
            v(0.493, 0.337, 0.041),
            0.202,
            GREEN,
        );
        if s.recent[i] > 0. {
            let fade = s.recent[i];
            let n = if eco { 6 } else { 10 };
            for j in 0..n {
                let angle = TAU * j as f32 / n as f32;
                let p = v(angle.cos(), angle.sin() * 0.78, 0.21) * (1.2 - 0.64 * fade);
                b.shape(
                    Shape::Box,
                    p,
                    Quat::from_rotation_z(angle + fade * 1.71),
                    v(0.103, 0.289, 0.072) * fade,
                    if j % 2 == 0 { GOLD } else { WHITE },
                );
            }
        }
    }
}

fn cylinder(b: &mut Brush, a: Vec3, c: Vec3, d: f32, tint: u32) {
    let delta = c - a;
    b.shape(
        Shape::Drum,
        (a + c) * 0.5,
        Quat::from_rotation_arc(Vec3::Y, delta.normalize()),
        Vec3::new(d, delta.length() + 0.016, d),
        tint,
    );
}

fn spray(b: &mut Brush, s: &FireState, t: f32, eco: bool) {
    b.at(Vec3::ZERO, ID);
    let goal = s.aim.or(s.target).unwrap_or(4);
    let end = Vec3::from(s.positions[goal as usize]) + Vec3::Z * 0.465;
    let delta = end - TURRET;
    // The water leaves the nozzle tangent to its parabola. Gravity bends
    // the stream most noticeably when aiming at a low or distant window.
    let lift = Vec3::Y * (1.95 + 0.68 * delta.x.abs() + 0.48 * delta.y);
    let path = |u: f32| TURRET + delta * u + lift * u * (1. - u);
    let forward = (delta + lift).normalize();
    cylinder(b, TURRET, TURRET + forward * 0.485, 0.197, NAVY);
    cylinder(
        b,
        TURRET + forward * 0.354,
        TURRET + forward * 0.511,
        0.248,
        GOLD,
    );
    if s.aim.is_none() {
        return;
    }
    let count = if eco { 9 } else { 16 };
    let start = 0.454 / (delta + lift).length();
    let u = |i| start + (1. - start) * i as f32 / count as f32;
    for i in 0..count {
        cylinder(b, path(u(i)), path(u(i + 1)), 0.107, MINT);
    }
    for i in 0..if eco { 4 } else { 8 } {
        let pos = (t * 1.47 + i as f32 * 0.119).fract();
        let p = path(start + pos * (1. - start)) + Vec3::Z * 0.057;
        b.ball(p, Vec3::splat(0.069), WHITE);
        let a = i as f32 * 2.11;
        let r = pos * 0.394;
        let dir = Vec3::new(a.cos(), a.sin() - pos * 0.383, 0.31);
        b.ball(
            end + dir * r,
            Vec3::splat(0.111 - 0.06 * pos),
            if i % 2 == 0 { MINT } else { WHITE },
        );
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(s) = game.session.fire_state() else {
        return;
    };
    let slot = game.store.slot();
    let time = if slot.calm {
        0.
    } else {
        game.session.tick as f32 / rules::HZ as f32
    };
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::FireHouse, Vec3::ZERO, ID, Vec3::ONE, 0);
    if !slot.eco {
        for side in [-1., 1.] {
            let p = Vec3::new(5.09 * side, 1.48, -0.78);
            b.cube(p, Vec3::new(0.339, 2.43, 0.26), 0x79465d);
            for i in [-1., 0., 1.] {
                b.ball(
                    p + Vec3::new(i * 0.56, 1.09 - 0.36 * i.abs(), 0.),
                    Vec3::new(1.39, 1.86, 0.91),
                    if i == 0. { 0x47d5a1 } else { 0x1aa999 },
                );
            }
        }
    }
    truck(b, slot.look.player_color(), slot.eco);
    for i in 0..9 {
        window(b, &s, i, time, game.session.assistance, slot.eco);
    }
    spray(b, &s, time, slot.eco);
}
