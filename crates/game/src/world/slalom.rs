//! The ice and fir trees are fixed to the course. Repeating a baked stretch
//! keeps both the draw count and memory use bounded in untimed practice.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE, color};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use rules::SlalomState;
use std::f32::consts::{FRAC_PI_4, TAU};

const SECTION: f32 = 32.;
const ICE: u32 = 0x49bcf3;
const SNOW: u32 = 0xf1fdff;
const FLAG: u32 = 0xff287c;
const LIGHT: u32 = 0xffeb00;
const DARK: u32 = 0x25205a;

#[derive(Default)]
struct Landscape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Landscape {
    fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, tint: u32) {
        let n = (b - a).cross(c - a).normalize_or_zero().to_array();
        self.positions
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.normals.extend([n; 3]);
        self.colors
            .extend([color(tint).to_linear().to_f32_array(); 3]);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }

    // Split each facet along a jagged snow line. Sharing the exact edge
    // prevents the white cap from shimmering against the coloured rock.
    fn peak(&mut self, base: Vec3, size: Vec3, faces: [u32; 3], snow: f32) {
        let tip = base + size * Vec3::new(0.08, 1., 0.);
        let vertex = |i: usize| {
            let a = (i % 8) as f32 * TAU / 8. + 0.16;
            let r = if i.is_multiple_of(2) { 1. } else { 0.84 };
            let foot = base + size * Vec3::new(a.sin() * r, 0., a.cos() * r);
            let edge = foot.lerp(
                tip,
                if i.is_multiple_of(2) {
                    snow
                } else {
                    snow * 0.68
                },
            );
            (foot, edge)
        };
        for (i, side) in [0, 1, 2, 1, 2, 1, 0, 1].into_iter().enumerate() {
            let (a, sa) = vertex(i);
            let (b, sb) = vertex(i + 1);
            self.triangle(a, b, sb, faces[side]);
            self.triangle(a, sb, sa, faces[side]);
            self.triangle(sa, sb, tip, [SNOW, 0xc7eaff, 0x9dbdf6][side]);
        }
    }

    fn fir(&mut self, root: Vec3, h: f32) {
        let v = Vec3::new;
        let needles = [0x0abbb9, 0x1379a1, 0x31377a];
        self.peak(
            root,
            h * v(0.084, 0.7, 0.084),
            [0x4d4181, 0x47336a, INK],
            0.91,
        );
        for (y, w) in [(0.14, 0.285), (0.35, 0.231), (0.55, 0.173)] {
            self.peak(root + Vec3::Y * y * h, h * v(w, 0.45, w), needles, 0.50);
        }
    }
}

pub(super) fn slope() -> Mesh {
    let v = Vec3::new;
    let mut land = Landscape::default();
    for side in [-1., 1.] {
        let p = |i: usize, j: usize| {
            let z = -(i as f32) * SECTION / 8.;
            let h = [0., 0.4, 0.8, 0.3, 1., 0.4, 0.1, 0.6][i % 8];
            match j {
                0 => v(4.09 * side, -0.045, z),
                1 => v(4.95 * side, 0.26 + h * 0.22, z),
                2 => v(8. * side, 0.31 + h * 0.42, z),
                3 => v(17. * side, 1.2 + 2.7 * h, z),
                _ => v(64. * side, 1.5 + 0.8 * h, z),
            }
        };
        for i in 0..8 {
            for j in 0..4 {
                let [a, b, c, d] = [p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)];
                let colors = [
                    [0xc3eaff, SNOW],
                    [SNOW, 0xe1f1ff],
                    [0xcedfff, 0xb4c8fc],
                    [0x9aacf2, 0x808ddd],
                ][j];
                land.triangle(a, b, c, colors[i % 2]);
                land.triangle(a, c, d, colors[1 - i % 2]);
            }
            let z = -4. * i as f32 - 2.;
            let k = (i + usize::from(side < 0.) * 3) % 8;
            let h = [3.5, 4.4, 2.9, 3.6, 5.1, 2.2, 4.1, 3.8][k];
            land.fir(v(side * (6.2 + (k % 3) as f32 * 1.1), 0.18, z), h);
            land.fir(
                v(side * (12. + (k % 2) as f32 * 2.), 0.55, z + 0.8),
                h * 1.45,
            );
            // Slim faceted shards embedded in the ice, all below the guide.
            let x = side * (1.1 + (k % 4) as f32 * 0.73);
            let a = v(x, 0.005, z + 1.3);
            let c = v(x - 0.21 * side, 0.005, z - 1.8);
            land.triangle(a, c, v(x + 0.037 * side, 0.005, z - 0.7), 0x85dcff);
            land.triangle(a, c, v(x - 0.19 * side, 0.005, z + 0.5), 0x51b7ee);
        }
    }
    land.mesh()
}

pub(super) fn alps() -> Mesh {
    let v = Vec3::new;
    let mut land = Landscape::default();
    for i in 0_usize..13 {
        let a = (i as f32 - 6.) * 0.254;
        let d = if i.is_multiple_of(2) { 82. } else { 68. };
        let h = [17., 19., 31., 18., 27., 15., 21.][i % 7];
        let tint = if i.is_multiple_of(2) {
            [0xadc7ff, 0x8aa0ec, 0x7e7edd]
        } else {
            [0x7191ec, 0x6864d7, 0x5847c0]
        };
        land.peak(
            v(d * a.sin(), -4., -d * a.cos()),
            v(23., h, 21.),
            tint,
            0.61,
        );
    }
    land.mesh()
}

fn ice(b: &mut Brush, state: &SlalomState, pos: Vec3, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::Z * pos.z, ID);
    b.cube(v(0., -0.24, -41.), v(state.ice_width, 0.48, 116.), ICE);
    b.cube(v(0., -0.8, -53.), v(155., 1., 148.), 0xccdcff);
    b.shape(Shape::Alps, Vec3::ZERO, ID, Vec3::ONE, 0);
    for k in [-1., 1.] {
        let x = state.ice_width * 0.5 * k;
        b.cube(v(x, 0.08, -41.), v(0.18, 0.24, 116.), 0x444fd0);
        b.cube(v(x, 0.215, -41.), v(0.20, 0.06, 116.), MINT);
        b.cube(v(x - k * 0.27, 0.008, -41.), v(0.08, 0.014, 116.), WHITE);
    }
    let index = (-pos.z / SECTION).floor();
    b.at(Vec3::ZERO, ID);
    for i in -1..=2 {
        b.shape(
            Shape::Slope,
            Vec3::NEG_Z * (index + i as f32) * SECTION,
            ID,
            Vec3::ONE,
            0,
        );
    }
    let stride = if eco { 8. } else { 4. };
    let base = (-pos.z / stride).floor();
    for i in -1..=if eco { 6 } else { 12 } {
        let z = -(base + i as f32) * stride;
        for side in [-1., 1.] {
            b.cube(v(side * 4.1, 0.24, z), v(0.235, 0.16, 1.2), WHITE);
        }
    }
}

fn pair(b: &mut Brush, state: &SlalomState, centre: Vec3, slot: usize, pos: Vec3, eco: bool) {
    let v = Vec3::new;
    let active = slot == 1;
    // Let the pair sink as it passes behind the skier, clear of the camera.
    let lift = if slot == 0 {
        (1. - (centre.z - pos.z) * 0.69).clamp(0., 1.)
    } else {
        1.
    };
    if lift < 0.02 {
        return;
    }
    let light = match slot {
        0 if state.feedback > 0 => 0x49f6a4,
        0 => 0xff4967,
        1 => FLAG,
        _ => 0x3948cd,
    };
    let opening = state.radius * state.reach;
    let pole = opening + rules::AXIS_RADIUS + 0.065;
    b.at(centre, ID);
    b.cube(v(0., 0.024, 0.), v(pole * 2., 0.036, 0.40), DARK);
    b.cube(
        v(0., 0.047, 0.),
        v(opening * 2., 0.026, 0.24),
        if active { MINT } else { light },
    );
    for side in [-1., 1.] {
        let x = side * pole;
        b.at(centre + v(x, (lift - 1.) * 2.83, 0.), ID);
        b.cube(v(0., 1.37, 0.), v(0.13, 2.74, 0.13), INK);
        b.cube(v(0., 0.22, 0.), v(0.31, 0.44, 0.29), light);
        b.cube(v(0., 1.03, 0.), v(0.08, 1.19, 0.15), WHITE);
        b.cube(v(side * 0.475, 2.16, 0.), v(0.89, 1.01, 0.087), light);
        if active {
            for sign in [-1., 1.] {
                b.shape(
                    Shape::Box,
                    v(side * 0.465, 2.16 + sign * 0.135, 0.065 + sign * 0.008),
                    Quat::from_rotation_z(sign * side * 0.65),
                    v(0.57, 0.15, 0.038),
                    WHITE,
                );
            }
            b.ball(v(0., 2.745, 0.), Vec3::splat(0.216), LIGHT);
        }
        if !eco && slot < 3 {
            b.cube(v(side * 0.89, 2.16, 0.), v(0.097, 1.02, 0.105), DARK);
            b.cube(v(0., 0.63, 0.), v(0.16, 0.145, 0.16), light);
        }
    }
}

fn guide(b: &mut Brush, state: &SlalomState, pos: Vec3) {
    let Some([_, z]) = state.gates[1] else {
        return;
    };
    let v = Vec3::new;
    let x = state.target * state.reach;
    let length = (pos.z - z).max(0.) + 0.24;
    b.at(v(x, 0., z), ID);
    // The gold track ends at the predicted passage, including when the
    // flags are still travelling sideways. Pale chevrons point down-course.
    b.cube(v(0., 0.019, length * 0.5), v(0.29, 0.018, length), 0x3950ba);
    b.cube(v(0., 0.035, length * 0.5), v(0.15, 0.018, length), LIGHT);
    for i in 0..6 {
        let offset = 1.5 + i as f32 * 2.5;
        if offset > length {
            break;
        }
        for k in [-1., 1.] {
            b.shape(
                Shape::Box,
                v(k * 0.175, 0.054 + k * 0.005, offset),
                Quat::from_rotation_y(-k * 0.77),
                v(0.63, 0.03, 0.17),
                WHITE,
            );
        }
    }
    b.shape(
        Shape::Box,
        v(0., 0.071, 0.),
        Quat::from_rotation_y(FRAC_PI_4),
        v(0.49, 0.027, 0.49),
        DARK,
    );
    b.shape(
        Shape::Box,
        v(0., 0.097, 0.),
        Quat::from_rotation_y(FRAC_PI_4),
        v(0.34, 0.031, 0.34),
        LIGHT,
    );
}

pub(super) fn draw(b: &mut Brush, game: &Game, pos: Vec3) {
    let Some(state) = game.session.slalom_state() else {
        return;
    };
    let slot = game.store.slot();
    ice(b, &state, pos, slot.eco);
    for (i, p) in state.gates.iter().enumerate() {
        if let Some([x, z]) = *p {
            pair(b, &state, Vec3::new(x, 0., z), i, pos, slot.eco);
        }
    }
    guide(b, &state, pos);
    b.at(Vec3::ZERO, ID);
    if !slot.eco && !slot.calm {
        // Small drifting crystals stay over the banks, out of the racing line.
        let t = game.session.tick as f32 / rules::HZ as f32;
        for i in 0_usize..22 {
            let n = i as f32;
            let side = if i.is_multiple_of(2) { -1. } else { 1. };
            let x = side * (5.2 + 1.6 * (n * 3.87).sin().abs()) + 0.42 * (t + n).sin();
            let y = (n * 1.77 - t * 0.85).rem_euclid(6.) + 0.43;
            let z = pos.z - (n * 6.42 + pos.z).rem_euclid(26.);
            b.shape(
                Shape::Box,
                Vec3::new(x, y, z),
                Quat::from_rotation_z(FRAC_PI_4),
                Vec3::splat(0.081),
                WHITE,
            );
        }
    }
}
