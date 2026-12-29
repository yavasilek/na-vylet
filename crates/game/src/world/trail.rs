//! Raised flowerbeds, viewed straight down at the touch plane. Rebuild
//! the ribbon directly from the live prefix so undo never leaves a branch.
use super::{Brush, Game, ID, INK, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use rules::{FLOOR_CELL, TrailState};
use std::f32::consts::{FRAC_PI_2, TAU};

const GOLD: u32 = 0xffd735;
const SKY: u32 = 0x72eaff;
const HONEY: u32 = 0xffa219;
const SHADE: u32 = 0x107051;

fn tile(n: usize, i: u8) -> Vec3 {
    let cell = |j: usize| (j as f32 + 0.5 - n as f32 * 0.5) * FLOOR_CELL;
    let i = usize::from(i);
    Vec3::new(cell(i % n), 0.12, cell(i / n))
}

// One shared bloom per occupied square. Raised petals curl up around
// the edge, with a domed pollen centre and two small leaves underneath.
pub(super) fn bloom() -> Mesh {
    let mut m = Batch::default();
    let v = Vec3::new;
    for i in 0..6 {
        let turn = Quat::from_rotation_y(i as f32 * TAU / 6.);
        let petal = |j: usize| {
            let (s, c) = (j as f32 * TAU / 12.).sin_cos();
            turn * v(0.183 * s, 0.045 + 0.046 * c, 0.313 + 0.224 * c)
        };
        let mid = turn * v(0., 0.168, 0.301);
        for j in 0..12 {
            m.face([petal(j), petal(j + 1), mid, mid], 0xde1868, 0xff9cbb);
        }
    }
    for i in 0..18 {
        let point = |j: usize| {
            let (s, c) = (j as f32 * TAU / 18.).sin_cos();
            v(s * 0.191, 0.146, c * 0.191)
        };
        let cap = v(0., 0.231, 0.);
        m.face([point(i), point(i + 1), cap, cap], 0xffa610, 0xffffa5);
    }
    for sign in [-1., 1.] {
        let tip = v(0.494 * sign, 0.066, -0.402 * sign);
        for side in [-1., 1.] {
            let flank = v(0.247 + 0.156 * side, 0.033, -0.203 + 0.164 * side) * sign;
            m.face(
                [Vec3::ZERO, flank, tip, tip],
                0x086445,
                if side > 0. { 0x24ad4e } else { 0x8adc43 },
            );
        }
    }
    m.finish()
}

fn garden(b: &mut Brush, s: &TrailState, variant: u8, t: f32, eco: bool) {
    let v = Vec3::new;
    let span = s.size as f32 * FLOOR_CELL;
    b.at(Vec3::ZERO, ID);
    let bg = [0x13875a, 0x278cd3, 0x135866][variant as usize];
    b.cube(v(0., -0.928, 0.), v(64., 0.28, 64.), bg);
    for (y, w, h, c) in [
        (-0.52, 0.86, 0.45, 0x673c47),
        (-0.275, 0.755, 0.145, 0xc56733),
        (-0.164, 0.625, 0.11, 0xffc368),
        (-0.097, 0.236, 0.116, 0x1e6544),
    ] {
        b.shape(Shape::Card, v(0., y, 0.), ID, v(span + w, h, span + w), c);
    }
    for edge in 0..4 {
        b.at(Vec3::ZERO, Quat::from_rotation_y(edge as f32 * FRAC_PI_2));
        for j in -4..=4 {
            let a = j as f32;
            let phase = a * 3.11 + edge as f32 * 2.;
            let p = v(
                a * span * 0.127,
                -0.568,
                0.5 * span + 1.12 + phase.sin() * 0.185,
            );
            if variant == 1 && j % 2 == 0 {
                b.ball(p, v(1.28, 0.14, 0.601), 0x49c6ef);
                b.ball(p + v(0.193, 0.095, 0.), v(0.694, 0.044, 0.092), 0xa4f8ff);
                continue;
            }
            b.ball(p, v(1.698, 0.783, 1.59), 0x0b754d);
            let top = p + v(0.11, 0.274, -0.093);
            b.ball(
                top,
                v(1.195, 0.767, 1.13),
                if j % 2 == 0 { 0x45c455 } else { 0x12a95e },
            );
            if !eco && (j % 3 == 0 || variant == 2) {
                let q = Quat::from_rotation_y(0.155 * (phase + t).sin());
                b.shape(
                    Shape::Bloom,
                    top + Vec3::Y * 0.383,
                    q,
                    Vec3::splat(0.604),
                    0,
                );
            }
        }
    }
    b.at(Vec3::ZERO, ID);
    for i in 0..s.size * s.size {
        let p = tile(s.size, i as u8);
        let c = if (i % s.size + i / s.size).is_multiple_of(2) {
            0x89d658
        } else {
            0x66c352
        };
        b.shape(
            Shape::Card,
            p - Vec3::Y * 0.097,
            ID,
            v(1.754, 0.194, 1.754),
            c,
        );
    }
}

fn stone(b: &mut Brush, p: Vec3, i: usize) {
    let v = Vec3::new;
    let angle = (i as f32 * 1.61).sin();
    b.at(p, Quat::from_rotation_y(0.21 * angle));
    b.ball(v(0.065, 0.035, 0.075), v(1.49, 0.047, 1.365), SHADE);
    b.shape(
        Shape::Card,
        v(0., 0.151, 0.),
        ID,
        v(1.422, 0.242, 1.312),
        0x34435e,
    );
    b.shape(
        Shape::Card,
        v(-0.056, 0.333, -0.041),
        ID,
        v(1.247, 0.369, 1.148),
        0x63779c,
    );
    b.shape(
        Shape::Card,
        v(-0.138, 0.511, 0.036),
        Quat::from_rotation_y(-0.24 * angle),
        v(0.872, 0.114, 0.737),
        0x93a8c2,
    );
    b.cube(v(-0.27, 0.578, 0.19), v(0.323, 0.036, 0.083), 0xc8daea);
    b.ball(v(0.493, 0.425, -0.417), v(0.357, 0.287, 0.326), 0x425472);
}

fn ribbon(b: &mut Brush, s: &TrailState) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    let path = &s.path[..s.count];
    for step in path.windows(2) {
        let a = tile(s.size, step[0]);
        let c = tile(s.size, step[1]);
        let mid = 0.5 * (a + c);
        let len = (a - c).abs();
        for (y, w, tint) in [(0.037, 0.443, 0x176642), (0.069, 0.264, GOLD)] {
            b.cube(mid + Vec3::Y * y, len + v(w, 0.036, w), tint);
        }
    }
    for &i in &path[..path.len() - 1] {
        let p = tile(s.size, i);
        b.ball(p + v(0., 0.052, 0.), v(1.135, 0.113, 1.118), 0x21884b);
        b.shape(
            Shape::Bloom,
            p + Vec3::Y * 0.122,
            Quat::from_rotation_y(i as f32 * 2.64),
            Vec3::ONE,
            0,
        );
    }
}

fn hint(b: &mut Brush, s: &TrailState, to: u8, t: f32) {
    let v = Vec3::new;
    let p = tile(s.size, to);
    b.at(p, ID);
    let back = s.path[..s.count].contains(&to);
    let active = if back { SKY } else { GOLD };
    for (y, width, tint) in [(0.011, 1.736, INK), (0.033, 1.593, active)] {
        b.shape(Shape::Card, Vec3::Y * y, ID, v(width, 0.021, width), tint);
    }
    for i in 0..4 {
        let a = (i as f32 + 0.5) * FRAC_PI_2;
        let d = 0.916 + 0.043 * t.sin();
        b.ball(
            v(a.sin() * d, 0.146, a.cos() * d),
            Vec3::splat(0.157),
            WHITE,
        );
    }
    if back {
        return;
    }
    let from = tile(s.size, s.path[s.count - 1]);
    let delta = p - from;
    let q = Quat::from_rotation_y((-delta.x).atan2(-delta.z));
    b.at(p, q);
    b.cube(v(0., 0.128, 0.102), v(0.193, 0.059, 0.746), INK);
    for side in [-1., 1.] {
        b.shape(
            Shape::Box,
            v(0.18 * side, 0.147 + 0.004 * side, -0.198),
            Quat::from_rotation_y(-side * 0.777),
            v(0.67, 0.079, 0.188),
            INK,
        );
    }
}

fn bee(b: &mut Brush, p: Vec3, t: f32) {
    let v = Vec3::new;
    b.at(p, ID);
    b.ball(v(0., 0.118, 0.013), v(1.101, 0.083, 1.487), 0x24672a);
    let lift = 0.046 * (t * 1.614).sin();
    b.at(
        p + Vec3::Y * (0.307 + lift),
        Quat::from_rotation_y(0.087 * t.sin()),
    );
    b.ball(v(0., 0.092, -0.382), v(0.685, 0.533, 0.822), INK);
    b.ball(v(0., 0.11, -0.532), v(0.636, 0.522, 0.236), HONEY);
    b.ball(v(0., 0.109, -0.293), v(0.729, 0.571, 0.251), GOLD);
    for k in [-1., 1.] {
        let q = Quat::from_rotation_y(-k * 0.67)
            * Quat::from_rotation_z(k * (0.285 + 0.302 * (t * 5.2).sin()));
        b.shape(
            Shape::Orb,
            v(k * 0.541, 0.101, -0.285),
            q,
            v(0.83, 0.216, 0.419),
            0x4fa5d3,
        );
        b.shape(
            Shape::Orb,
            v(k * 0.536, 0.176, -0.291),
            q,
            v(0.77, 0.182, 0.356),
            0xd6fbff,
        );
        b.ball(v(k * 0.507, 0.154, -0.025), v(0.493, 0.142, 0.312), WHITE);
    }
    b.ball(v(0., 0.206, 0.259), v(1.084, 0.718, 0.993), HONEY);
    b.ball(v(0., 0.27, 0.23), v(1.072, 0.707, 0.942), 0xffd839);
    for k in [-1., 1.] {
        let a = v(k * 0.197, 0.556, -0.014);
        let tip = v(k * 0.374, 0.672, -0.31);
        b.limb(a, tip, 0.052, INK);
        b.ball(tip, Vec3::splat(0.134), INK);
        b.ball(v(k * 0.216, 0.591, 0.215), v(0.166, 0.124, 0.202), INK);
        b.ball(v(k * 0.216 - 0.014, 0.648, 0.18), Vec3::splat(0.064), WHITE);
        b.ball(v(k * 0.324, 0.52, 0.356), v(0.13, 0.071, 0.098), 0xff643b);
        b.limb(v(0., 0.587, 0.474), v(k * 0.124, 0.591, 0.409), 0.053, INK);
    }
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.trail_state() else {
        return;
    };
    let slot = g.store.slot();
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 * 0.066
    };
    garden(b, &s, g.session.variant, t, slot.eco);
    for i in 0..s.size * s.size {
        if s.rocks & (1 << i) != 0 {
            stone(b, tile(s.size, i as u8), i);
        }
    }
    ribbon(b, &s);
    if g.session.assistance
        && let Some(next) = s.target
    {
        hint(b, &s, next, t);
    }
    bee(b, tile(s.size, s.path[s.count - 1]), t);
}
