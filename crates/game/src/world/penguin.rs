//! Arctic lagoon. The ice, food, stops and home marker all use exactly
//! the same cell centres as the overhead picking plane.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE};
use bevy::prelude::*;
use rules::{FLOOR_CELL, PenguinState};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

const NIGHT: u32 = 0x101736;
const BILL: u32 = 0xff9c11;
const GOLD: u32 = 0xffeb00;
const RED: u32 = 0xff244d;
const ICE: u32 = 0x9fe8ff;
const OPEN: u32 = 0x49f6a4;

fn at(n: usize, i: usize) -> Vec3 {
    let pos = |k: usize| (k as f32 + 0.5 - n as f32 * 0.5) * FLOOR_CELL;
    Vec3::new(pos(i % n), 0., pos(i / n))
}

fn floe(b: &mut Brush, s: &PenguinState, eco: bool) {
    let v = Vec3::new;
    let span = s.size as f32 * FLOOR_CELL;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.97, 0.), v(54., 0.34, 54.), 0x103974);
    for (y, w, h, tint) in [
        (-0.52, 0.74, 0.48, 0x255ddb),
        (-0.30, 0.65, 0.13, MINT),
        (-0.216, 0.54, 0.139, 0xe8fcff),
        (-0.125, 0.11, 0.134, 0x4396d4),
    ] {
        b.shape(
            Shape::Card,
            v(0., y, 0.),
            ID,
            v(span + w, h, span + w),
            tint,
        );
    }
    for i in 0..s.size * s.size {
        let p = at(s.size, i);
        let tint = if (i % s.size + i / s.size).is_multiple_of(2) {
            ICE
        } else {
            0x8cdafa
        };
        b.shape(
            Shape::Card,
            p - Vec3::Y * 0.05,
            ID,
            v(1.758, 0.10, 1.758),
            tint,
        );
        if !eco && i % 3 == 1 && s.walls & (1 << i) == 0 {
            b.shape(
                Shape::Box,
                p + v(-0.48, 0.008, -0.36),
                Quat::from_rotation_y(FRAC_PI_4),
                v(0.49, 0.016, 0.067),
                0xd5faff,
            );
        }
    }
    if eco {
        return;
    }
    for k in 0..4 {
        b.at(Vec3::ZERO, Quat::from_rotation_y(k as f32 * FRAC_PI_2));
        for j in -2..=2 {
            let x = j as f32;
            let p = v(
                x * span * 0.226,
                -0.71,
                span * 0.5 + 0.83 + 0.24 * (x * 3.56).sin(),
            );
            b.shape(
                Shape::Card,
                p,
                Quat::from_rotation_y(x * 0.61),
                v(0.64, 0.25, 0.44),
                0x4b9fe5,
            );
            b.shape(
                Shape::Card,
                p + Vec3::Y * 0.134,
                Quat::from_rotation_y(x * 0.61),
                v(0.55, 0.088, 0.38),
                0xc7ecff,
            );
        }
    }
}

fn berg(b: &mut Brush, p: Vec3, angle: f32, eco: bool) {
    let v = Vec3::new;
    b.at(p, ID);
    b.shape(
        Shape::Card,
        v(0., 0.16, 0.),
        ID,
        v(1.673, 0.32, 1.673),
        0x163d8b,
    );
    b.shape(
        Shape::Card,
        v(0., 0.36, 0.),
        ID,
        v(1.53, 0.34, 1.51),
        0x3667cd,
    );
    b.shape(
        Shape::Card,
        v(0., 0.58, 0.),
        ID,
        v(1.41, 0.153, 1.39),
        0x7192ea,
    );
    b.at(p, Quat::from_rotation_y(angle));
    b.shape(
        Shape::Card,
        v(-0.11, 0.65, -0.14),
        Quat::from_rotation_y(0.15),
        v(1.09, 0.256, 0.94),
        0xd9f7ff,
    );
    if !eco {
        b.shape(
            Shape::Card,
            v(0.455, 0.684, 0.20),
            Quat::from_rotation_y(-0.16),
            v(0.376, 0.21, 0.64),
            WHITE,
        );
        b.shape(
            Shape::Box,
            v(-0.33, 0.806, -0.34),
            Quat::from_rotation_y(FRAC_PI_4),
            v(0.23, 0.067, 0.23),
            WHITE,
        );
    }
}

fn fish(b: &mut Brush, p: Vec3, turn: f32, time: f32, eco: bool) {
    let v = Vec3::new;
    b.at(p, Quat::from_rotation_y(turn));
    b.ball(v(0., 0.043, 0.105), v(1.245, 0.073, 0.584), 0x337eac);
    let bob = 0.046 * time.sin();
    b.at(p + Vec3::Y * bob, Quat::from_rotation_y(turn));
    // Two lobes form a forked tail at the opposite end from the eye.
    for side in [-1., 1.] {
        b.shape(
            Shape::Orb,
            v(-0.443, 0.235, side * 0.123),
            Quat::from_rotation_y(side * 0.65),
            v(0.501, 0.202, 0.218),
            0xff551b,
        );
    }
    b.ball(v(0.127, 0.232, 0.), v(1.01, 0.36, 0.732), 0x9c341a);
    b.ball(v(0.127, 0.289, 0.), v(0.994, 0.35, 0.69), 0xff811f);
    b.ball(v(-0.029, 0.419, 0.), v(0.148, 0.115, 0.563), WHITE);
    b.ball(v(0.341, 0.444, -0.079), v(0.253, 0.102, 0.253), WHITE);
    b.ball(v(0.369, 0.49, -0.080), v(0.151, 0.077, 0.153), NIGHT);
    if !eco {
        b.ball(v(0.161, 0.423, 0.157), v(0.274, 0.080, 0.131), GOLD);
        b.ball(v(0.398, 0.522, -0.117), Vec3::splat(0.056), WHITE);
    }
}

fn flag(b: &mut Brush, s: &PenguinState, time: f32) {
    let v = Vec3::new;
    let open = s.fish == 0;
    let tint = if open { OPEN } else { 0xff4967 };
    b.at(at(s.size, s.home), ID);
    // The flag is canted towards the overhead camera. Preserve the coloured
    // ring while passing over the cell, without drawing through the penguin.
    for (y, size, c) in [
        (0.035, 1.73, INK),
        (0.089, 1.607, tint),
        (0.139, 1.38, WHITE),
    ] {
        b.shape(Shape::Drum, v(0., y, 0.), ID, v(size, 0.073, size), c);
    }
    if s.cell == s.home && !s.sliding {
        return;
    }
    b.cube(v(-0.315, 0.236, 0.), v(0.094, 0.11, 1.07), INK);
    b.ball(v(-0.315, 0.251, -0.53), Vec3::splat(0.172), GOLD);
    b.cube(v(-0.315, 0.221, 0.488), v(0.457, 0.119, 0.111), INK);
    let sway = 0.044 * time.sin();
    b.cube(v(0.026, 0.289, -0.169), v(0.61, 0.134, 0.575), tint);
    b.cube(v(0.425, 0.255, -0.121 + sway), v(0.244, 0.123, 0.479), tint);
    for k in [-1., 1.] {
        b.shape(
            Shape::Box,
            v(0.008 + k * 0.086, 0.368 + k * 0.009, -0.158),
            Quat::from_rotation_y(k * 0.70),
            v(0.235, 0.044, 0.096),
            WHITE,
        );
    }
}

fn arrow(b: &mut Brush, s: &PenguinState, d: u8, time: f32) {
    let v = Vec3::new;
    let q = Quat::from_rotation_y(-(d as f32) * FRAC_PI_2);
    b.at(v(s.x, 0., s.z), q);
    let centre = -1.081 - 0.058 * time.sin();
    for (y, width, tint) in [(0.536, 0.272, NIGHT), (0.601, 0.154, GOLD)] {
        b.cube(v(0., y, centre + 0.044), v(width, 0.06, 0.604), tint);
        for k in [-1., 1.] {
            b.shape(
                Shape::Box,
                v(k * 0.156, y + 0.016 + k * 0.007, centre - 0.124),
                Quat::from_rotation_y(-k * 0.77),
                v(0.506, 0.059, width),
                tint,
            );
        }
    }
}

fn penguin(b: &mut Brush, s: &PenguinState, time: f32, eco: bool) {
    let v = Vec3::new;
    let p = v(s.x, 0., s.z);
    b.at(p, ID);
    b.ball(v(0., 0.099, 0.046), v(1.446, 0.092, 1.46), 0x3d86b7);
    let steer = if s.sliding {
        [0., -0.26, 0., 0.26][s.dir as usize]
    } else {
        0.
    };
    let wave = 0.05 * time.sin();
    b.at(p + Vec3::Y * (wave + 0.052), Quat::from_rotation_y(steer));
    for k in [-1., 1.] {
        b.shape(
            Shape::Orb,
            v(k * 0.227, 0.144, 0.601),
            Quat::from_rotation_y(0.25 * k),
            v(0.359, 0.21, 0.373),
            BILL,
        );
        let flap = if s.sliding { 0.62 } else { 0.22 };
        b.shape(
            Shape::Orb,
            v(k * 0.529, 0.324, 0.211),
            Quat::from_rotation_y(k * (flap + wave)),
            v(0.296, 0.252, 0.713),
            NIGHT,
        );
    }
    b.ball(v(0., 0.338, 0.217), v(1.049, 0.643, 0.938), NIGHT);
    b.ball(v(0., 0.518, 0.302), v(0.826, 0.39, 0.704), WHITE);
    b.shape(
        Shape::Card,
        v(0.391, 0.669, 0.349),
        Quat::from_rotation_y(0.43),
        v(0.184, 0.119, 0.478),
        RED,
    );
    b.ball(v(0., 0.578, 0.185), v(1.102, 0.402, 0.245), RED);
    b.ball(v(0., 0.48, -0.234), v(1.191, 0.775, 1.091), NIGHT);
    for k in [-1., 1.] {
        b.ball(v(k * 0.176, 0.779, -0.201), v(0.599, 0.265, 0.669), WHITE);
        b.ball(v(k * 0.217, 0.914, -0.26), v(0.172, 0.168, 0.197), NIGHT);
        b.ball(
            v(k * 0.217 - 0.025, 0.986, -0.296),
            Vec3::splat(0.064),
            WHITE,
        );
        if !eco {
            b.ball(v(k * 0.32, 0.881, -0.097), v(0.149, 0.037, 0.083), 0xff83a3);
        }
    }
    b.shape(
        Shape::Card,
        v(0., 0.917, -0.058),
        Quat::from_rotation_y(FRAC_PI_4),
        v(0.211, 0.141, 0.216),
        BILL,
    );
    b.ball(v(-0.094, 0.619, -0.68), v(0.16, 0.158, 0.301), NIGHT);
    if s.feedback == 1 && !eco {
        for k in [-1., 1.] {
            b.shape(
                Shape::Star,
                v(k * 0.68, 0.658, -0.518),
                ID,
                Vec3::splat(0.172),
                0,
            );
        }
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(s) = game.session.penguin_state() else {
        return;
    };
    let slot = game.store.slot();
    let time = if slot.calm {
        0.
    } else {
        game.session.tick as f32 * 0.078
    };
    floe(b, &s, slot.eco);
    for i in 0..s.size * s.size {
        let p = at(s.size, i);
        if s.walls & (1 << i) != 0 {
            berg(b, p, (i % 4) as f32 * FRAC_PI_2, slot.eco);
        } else if s.fish & (1 << i) != 0 {
            let tilt = if i.is_multiple_of(2) { 0.30 } else { -0.30 };
            fish(b, p, tilt, time, slot.eco);
        }
    }
    flag(b, &s, time);
    if let Some(d) = s.advice {
        arrow(b, &s, d, time);
    }
    penguin(b, &s, time, slot.eco);
    b.at(Vec3::ZERO, ID);
}
