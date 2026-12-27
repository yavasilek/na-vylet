//! A festival stage viewed from +Z. The HUD projects the symbol on the
//! exact centre used here and by the touch picker.
use super::{Brush, FRAC_PI_2, Game, ID, INK, MINT, Shape, WHITE};
use crate::floor::COLORS;
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use rules::BalloonState;
use std::f32::consts::{PI, TAU};

const GOLD: u32 = 0xffeb00;
const MISS: u32 = 0xff4967;
const PALE: [u32; 4] = [0xffbade, 0xffe798, 0xc9caff, 0x96ffed];

// A tapered surface of revolution. The widest latitude is just above
// the centre. Positions, normals and soft edge shading are baked only once.
pub(super) fn mesh() -> Mesh {
    const LAT: u32 = 22;
    const LON: u32 = 32;
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for row in 0..=LAT {
        let (s, h) = (PI * row as f32 / LAT as f32).sin_cos();
        let r = if row == 0 || row == LAT {
            0.
        } else {
            s * (1. + 0.20 * h)
        };
        let slope = h + 0.20 * (h * h - s * s);
        for col in 0..LON {
            let (z, x) = (TAU * col as f32 / LON as f32).sin_cos();
            let n = Vec3::new(x * s / 0.972, slope / 1.10, z * s / 0.87).normalize();
            vertices.push([0.972 * x * r, 1.10 * h, 0.87 * z * r]);
            normals.push(n.to_array());
            let shade = 0.84 + 0.18 * h + 0.15 * n.z;
            colors.push([shade, shade, shade, 1.]);
            if row < LAT {
                let a = row * LON + col;
                let b = row * LON + (col + 1) % LON;
                if row > 0 {
                    indices.extend([a, b, b + LON]);
                }
                if row + 1 < LAT {
                    indices.extend([a, b + LON, a + LON]);
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

fn stage(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., 3.5, -4.1), v(57., 32., 0.2), 0x19134c);
    b.cube(v(0., -0.46, 0.), v(12., 0.66, 6.), INK);
    b.cube(v(0., -0.17, 0.), v(12.04, 0.07, 6.04), MINT);
    b.cube(v(0., -0.065, 0.), v(12., 0.13, 6.), 0x4833a8);
    for side in [-1., 1.] {
        // Layered silhouettes keep the play area quiet behind the balloons.
        for i in 0..3 {
            let t = i as f32;
            b.shape(
                Shape::Box,
                v(side * (3.3 + 2.2 * t), 4.7, -3.8 + 0.1 * t),
                Quat::from_rotation_z(-side * (0.39 + 0.22 * t)),
                v(0.85 + 0.13 * t, 22., 0.06),
                0x231d61,
            );
        }
        for (x, y, width, height) in [
            (2.5, -0.24, 4.9, 2.0),
            (4.6, 0.32, 3.75, 2.84),
            (6.7, 0.1, 4.2, 4.8),
        ] {
            b.ball(v(side * x, y, -2.65), v(width, height, 1.1), 0x4436a0);
        }
        b.cube(v(side * 5.78, 4.14, -1.47), v(0.17, 8.3, 0.17), 0x7767ec);
        b.cube(v(side * 5.78, 3.96, -1.36), v(0.065, 7.9, 0.08), MINT);
        if !eco {
            for i in 0..4 {
                let x = side * (2.25 + i as f32 * 1.1);
                b.ball(
                    v(x, 0.11, -1.84),
                    v(1.5, 0.85 + 0.38 * (i % 2) as f32, 0.7),
                    0x7265dd,
                );
            }
        }
    }
    let string = |x: f32| v(x, 7.98 + 0.022 * x * x, -1.5);
    let pieces = if eco { 10 } else { 18 };
    let width = 11.6 / pieces as f32;
    for i in 0..pieces {
        let x = -5.8 + width * i as f32;
        let p = string(x + width * 0.5);
        b.limb(string(x), string(x + width), 0.046, 0x9a8ae6);
        b.shape(
            Shape::Box,
            p - Vec3::Y * 0.21,
            Quat::from_rotation_z(0.044 * x),
            v(width * 0.56, 0.44, 0.05),
            [MINT, 0xff497a, GOLD, 0x8d74ff][i % 4],
        );
    }
}

fn tie(b: &mut Brush, sway: f32, tint: u32, eco: bool) {
    let v = Vec3::new;
    // Keep the ribbon behind this balloon and behind its neighbours as
    // their projected positions trade sides during the circular pattern.
    let start = v(0., -1.1, -0.04);
    let end = v(sway * 0.29, -2.03, -0.42);
    if eco {
        b.limb(start, end, 0.032, WHITE);
    } else {
        let a = v(0.11 * sway, -1.39, -0.13);
        let c = v(-0.07 + 0.14 * sway, -1.71, -0.25);
        for (from, to) in [(start, a), (a, c), (c, end)] {
            b.limb(from, to, 0.028, WHITE);
        }
    }
    b.ball(v(0., -1.12, 0.), v(0.15, 0.17, 0.15), tint);
    b.ball(v(0., -1.206, 0.), v(0.23, 0.086, 0.16), tint);
}

fn balloon(b: &mut Brush, symbol: u8, rim: Option<u32>, sway: f32, eco: bool) {
    let v = Vec3::new;
    let tint = COLORS[symbol as usize];
    if let Some(color) = rim {
        // Keep the halo behind the latex, not over the tappable sign.
        b.shape(
            Shape::Drum,
            v(0., 0., -0.24),
            Quat::from_rotation_x(FRAC_PI_2),
            v(2.29, 0.06, 2.49),
            color,
        );
    }
    tie(b, sway, tint, eco);
    b.shape(Shape::Balloon, Vec3::ZERO, ID, Vec3::ONE, tint);
    let sheen = Quat::from_rotation_arc(Vec3::Z, v(-0.45, 0.51, 0.74).normalize())
        * Quat::from_rotation_z(-0.67);
    b.shape(
        Shape::Orb,
        v(-0.54, 0.64, 0.63),
        sheen,
        v(0.35, 0.122, 0.074),
        WHITE,
    );
    if !eco {
        b.ball(v(-0.715, 0.438, 0.58), v(0.084, 0.097, 0.063), WHITE);
        let edge = Quat::from_rotation_arc(Vec3::Z, v(0.75, -0.36, 0.54).normalize())
            * Quat::from_rotation_z(-0.68);
        b.shape(
            Shape::Orb,
            v(0.68, -0.5, 0.37),
            edge,
            v(0.07, 0.31, 0.075),
            PALE[symbol as usize],
        );
    }
}

fn burst(b: &mut Brush, state: &BalloonState, eco: bool, calm: bool) {
    let v = Vec3::new;
    let t = if calm { 0.38 } else { state.feedback_progress };
    let travel = t * (2. - t);
    let count = if eco || calm { 6 } else { 10 };
    for i in 0..count {
        let a = TAU * i as f32 / count as f32;
        let direction = v(a.cos(), a.sin(), 0.);
        let pos = direction * (0.51 + travel * 0.67);
        b.shape(
            Shape::Box,
            pos,
            Quat::from_rotation_z(a),
            v(0.65, 0.14, 0.09) * (1. - t),
            if i % 2 == 0 { GOLD } else { WHITE },
        );
        if !eco && !calm {
            let p = Quat::from_rotation_z(0.31) * pos * 0.77 - Vec3::Y * t * t * 0.36;
            b.shape(
                Shape::Box,
                p,
                Quat::from_rotation_z(a + travel * 3.),
                v(0.22, 0.13, 0.08) * (1. - t),
                PALE[state.target as usize],
            );
        }
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(state) = game.session.balloon_state() else {
        return;
    };
    let slot = game.store.slot();
    stage(b, slot.eco);
    for (i, center) in state.positions.into_iter().enumerate() {
        b.at(Vec3::from(center), ID);
        let selected = state.selected == Some(i as u8);
        if selected && state.feedback == 1 {
            burst(b, &state, slot.eco, slot.calm);
            continue;
        }
        let symbol = state.symbols[i];
        let rim = if selected && state.feedback < 0 {
            Some(MISS)
        } else if game.session.assistance && symbol == state.target {
            Some(GOLD)
        } else {
            None
        };
        let sway = if slot.calm {
            0.
        } else {
            (center[0] * 0.7 + center[1]).sin()
        };
        balloon(b, symbol, rim, sway, slot.eco);
    }
    b.at(Vec3::ZERO, ID);
}
