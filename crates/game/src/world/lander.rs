//! The pilot and vehicle move as one. The landing feet are at local y = 0.
use super::{Brush, FRAC_PI_2, Game, ID, INK, MINT, Shape, WHITE, color};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use rules::LanderState;
use std::f32::consts::TAU;

const GOLD: u32 = 0xffd735;
const RED: u32 = 0xff3754;
const BLUE: u32 = 0x345ee9;
const LIGHT: u32 = 0x87f9ff;
const METAL: u32 = 0x8188bf;

// Bake the deep sky and the two ridgelines once, including all the stars.
pub(super) fn mesh() -> Mesh {
    let v = Vec3::new;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut tri = |p: [Vec3; 3], tints: [u32; 3]| {
        positions.extend(p.map(|p| p.to_array()));
        colors.extend(tints.map(|c| color(c).to_linear().to_f32_array()));
    };
    let bands = [
        (-40., 0x673b97),
        (0., 0x643aa1),
        (6., 0x27205d),
        (13., 0x10123c),
        (50., 0x070a26),
    ];
    for band in bands.windows(2) {
        let (bottom, low) = band[0];
        let (top, high) = band[1];
        let (a, b, c, d) = (
            v(-75., bottom, -12.),
            v(75., bottom, -12.),
            v(75., top, -12.),
            v(-75., top, -12.),
        );
        tri([a, b, c], [low, low, high]);
        tri([a, c, d], [low, high, high]);
    }
    let mut seed = 5321u32;
    let mut unit = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 10) as f32 / 4194304.
    };
    for i in 0..590 {
        let center = v(unit() * 56. - 28., unit() * 22., -11.7);
        let tint = [WHITE, 0xa6b5ff, 0xeab8ff, 0x98e8ff][i % 4];
        let r = 0.018 + unit() * 0.041;
        let x = Vec3::X * r;
        let y = Vec3::Y * r;
        if i % 13 == 0 {
            for (a, b) in [(3.1 * x, 0.65 * y), (0.63 * x, 4. * y)] {
                tri([center - a, center - b, center + a], [tint; 3]);
                tri([center - a, center + a, center + b], [tint; 3]);
            }
        } else {
            tri([center - x, center - y, center + x], [tint; 3]);
            tri([center - x, center + x, center + y], [tint; 3]);
        }
    }
    for (z, scale, face, shade) in [
        (-8., 2.7, 0x8354bd, 0x503986),
        (-4.5, 1.6, 0x4e4285, 0x332668),
    ] {
        for i in -18..18 {
            let x = i as f32 * 2.9;
            let foot = v(x, -1., z);
            let peak = v(x + 1. + unit(), scale * (0.36 + unit()) - 0.1, z);
            let mid = foot + v(1.32, 0., 0.82);
            tri([foot, mid, peak], [shade; 3]);
            tri([mid, foot + Vec3::X * 2.9, peak], [face; 3]);
            tri([foot, peak, foot + Vec3::X * 2.9], [shade; 3]);
        }
    }
    let normals = vec![[0., 0., 1.]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn landscape(b: &mut Brush, variant: u8, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Space, Vec3::ZERO, ID, Vec3::ONE, 0);
    let (planet, ring, ground, rock) = match variant {
        0 => (0x3681fa, 0x9bf5ff, 0x514781, 0x807cb0),
        1 => (0xff6e38, 0xffcb83, 0x8d414e, 0xdd6543),
        _ => (0x00d9bb, 0xffd87b, 0x284973, 0x46b0c3),
    };
    let center = v(-3.46, 7.1, -6.1);
    b.ball(center, Vec3::splat(2.46), planet);
    let tilt = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(0.36);
    b.shape(Shape::Drum, center, tilt, v(4.72, 0.082, 4.72), ring);
    b.shape(Shape::Drum, center, tilt, v(3.91, 0.104, 3.91), planet);
    b.ball(v(3.89, 10.26, -6.), Vec3::splat(1.21), 0xffb867);
    b.ball(v(4.85, 9.41, -6.4), Vec3::splat(0.44), ring);
    b.cube(v(0., -1.4, 0.), v(96., 1.4, 26.), ground);
    for side in [-1., 1.] {
        for i in 0..if eco { 3 } else { 9 } {
            let p = i as f32;
            let h = 0.27 + 0.18 * (i % 4) as f32;
            let base = v(side * (2.92 + p * 1.29), -0.66, (p * 4.2).sin() * 2.3);
            b.shape(
                Shape::Box,
                base,
                Quat::from_rotation_z(p * 0.57 + 0.28),
                v(h * 1.63, h, h),
                rock,
            );
            if !eco {
                b.ball(base + v(0.7, 0., 0.45), v(0.54, 0.38, 0.44), ground);
            }
        }
    }
    // Keep the checkered landing marker outside the flight path.
    b.cube(v(2.03, 0.73, -0.59), v(0.077, 2.9, 0.077), WHITE);
    b.ball(v(2.03, 2.22, -0.59), Vec3::splat(0.17), GOLD);
    for row in 0..3 {
        for col in 0..5 {
            b.cube(
                v(2.18 + col as f32 * 0.22, 1.972 - row as f32 * 0.22, -0.59),
                v(0.22, 0.22, 0.061),
                if (row + col) % 2 == 0 { WHITE } else { INK },
            );
        }
    }
}

fn pad(b: &mut Brush, s: &LanderState, calm: bool, eco: bool) {
    let v = Vec3::new;
    let signal = match s.feedback {
        1 => 0x39ffac,
        -1 => RED,
        _ if s.brake => GOLD,
        _ => MINT,
    };
    for (d, y, h, c) in [
        (4.48, -0.48, 0.54, INK),
        (4.7, -0.31, 0.105, signal),
        (4.8, -0.13, 0.26, METAL),
        (4.31, -0.095, 0.2, INK),
        (3.77, -0.083, 0.19, 0x494584),
    ] {
        b.shape(Shape::Drum, v(0., y, 0.), ID, v(d, h, d), c);
    }
    let d = 0.72 + 1.51 * (1. - s.altitude / s.start_altitude);
    b.shape(Shape::Drum, v(0., 0.018, 0.), ID, v(d, 0.012, d), 0x2b225b);
    let n = if eco { 8 } else { 16 };
    for i in 0..n {
        let q = Quat::from_rotation_y(i as f32 * TAU / n as f32);
        b.shape(
            Shape::Box,
            q * v(0., 0.025, 2.04),
            q,
            v(0.37, 0.043, 0.15),
            signal,
        );
    }
    if s.feedback != 0 && !calm {
        let t = s.feedback_progress;
        for i in 0..n {
            let a = TAU * (i as f32 + 0.5) / n as f32;
            let r = 1. + t * 1.82;
            let h = if s.feedback > 0 { 1.1 } else { 0.41 };
            let p = v(r * a.sin(), 0.095 + h * 4. * t * (1. - t), r * a.cos());
            if s.feedback > 0 {
                b.shape(
                    Shape::Box,
                    p,
                    Quat::from_rotation_z(a + 4. * t),
                    v(0.13, 0.33, 0.11) * (1. - t),
                    if i % 2 == 0 { GOLD } else { signal },
                );
            } else {
                b.ball(p, v(0.54, 0.42, 0.42) * (1. - t), 0xe7b5a2);
            }
        }
    }
}

fn rocket(b: &mut Brush, s: &LanderState, helmet: u32, flicker: f32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::Y * s.altitude, ID);
    b.ball(v(0., 1.72, 0.), v(1.42, 2.14, 1.42), WHITE);
    b.ball(v(0., 2.37, 0.), v(1.10, 0.96, 1.10), RED);
    for (d, y, h, tint) in [
        (1.35, 1.43, 0.89, WHITE),
        (1.37, 0.96, 0.16, BLUE),
        (1.25, 0.82, 0.12, METAL),
        (0.66, 0.65, 0.25, INK),
        (0.78, 0.51, 0.11, 0x494784),
    ] {
        b.shape(Shape::Drum, v(0., y, 0.), ID, v(d, h, d), tint);
    }
    for side in [-1., 1.] {
        let foot = v(side * 0.91, 0.12, 0.);
        b.limb(v(0.49 * side, 1.15, 0.), foot, 0.175, METAL);
        b.shape(
            Shape::Orb,
            v(side * 0.737, 1.046, 0.),
            Quat::from_rotation_z(side * 0.41),
            v(0.47, 1.25, 0.67),
            RED,
        );
        b.shape(
            Shape::Drum,
            foot * Vec3::new(1., 0.5, 1.),
            ID,
            v(0.39, 0.12, 0.56),
            INK,
        );
        b.ball(foot + v(0., 0.063, 0.), v(0.29, 0.22, 0.34), GOLD);
        if !eco {
            b.limb(
                v(side * 0.845, 1.25, 0.222),
                v(side * 0.944, 0.92, 0.239),
                0.068,
                0xff9d71,
            );
        }
    }
    let front = Quat::from_rotation_x(FRAC_PI_2);
    for (d, z, tint) in [
        (1.065, 0.588, BLUE),
        (0.949, 0.644, MINT),
        (0.86, 0.693, INK),
    ] {
        b.shape(Shape::Drum, v(0., 1.876, z), front, v(d, 0.099, d), tint);
    }
    b.ball(v(0., 1.866, 0.78), v(0.72, 0.714, 0.45), helmet);
    b.ball(v(0., 1.842, 0.914), v(0.636, 0.435, 0.285), 0x111535);
    b.ball(v(-0.123, 1.906, 1.042), v(0.183, 0.084, 0.048), WHITE);
    b.ball(v(0.143, 1.802, 1.041), v(0.11, 0.052, 0.04), LIGHT);
    b.cube(v(0., 1.143, 0.684), v(0.586, 0.417, 0.08), INK);
    b.shape(
        Shape::Number(17),
        v(-0.035, 1.143, 0.739),
        ID,
        Vec3::splat(1.73),
        0,
    );
    if s.thrust {
        let length = (1.35 + 0.094 * flicker).min(s.altitude + 0.431);
        for (width, f, z, tint) in [
            (0.62, 1., 0., 0xff5d26),
            (0.44, 0.82, 0.149, GOLD),
            (0.22, 0.59, 0.296, WHITE),
        ] {
            let h = length * f;
            b.ball(v(0., 0.48 - h * 0.5, z), v(width, h, width * 0.88), tint);
        }
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(state) = game.session.lander_state() else {
        return;
    };
    let slot = game.store.slot();
    let flicker = if slot.calm {
        0.
    } else {
        (game.session.tick as f32 * 0.49).sin()
    };
    landscape(b, game.session.variant, slot.eco);
    pad(b, &state, slot.calm, slot.eco);
    rocket(b, &state, slot.look.player_color(), flicker, slot.eco);
    b.at(Vec3::ZERO, ID);
}
