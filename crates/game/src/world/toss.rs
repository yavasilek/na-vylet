//! A marked throwing court, with one live target and one player trajectory.
use super::{BLUE, Brush, Drum, FRAC_PI_2, Game, ID, INK, MINT, SHADOW, Shape, WHITE};
use bevy::prelude::*;
use rules::TossState;
use std::f32::consts::{FRAC_PI_4, TAU};

const RED: u32 = 0xff234f;
const GREEN: u32 = 0x49f6a4;
const GOLD: u32 = 0xffeb00;
const DARK: u32 = 0x151038;

fn court(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.24, -4.), v(11., 0.4, 13.), INK);
    b.cube(v(0., -0.025, -4.), v(10.86, 0.03, 12.9), BLUE);
    // Painted throw circle with a flat contact surface at y=0.
    for (width, y, col) in [(3.62, -0.009, WHITE), (3.39, -0.005, 0x4120b0)] {
        b.shape(Drum, v(0., y, 0.), ID, v(width, 0.01, width), col);
    }
    b.cube(v(0., -0.004, -1.98), v(6.36, 0.012, 0.14), WHITE);
    b.cube(v(0., 1.9, -10.32), v(10.94, 3.84, 0.24), DARK);
    b.cube(v(0., 3.82, -10.32), v(11., 0.09, 0.29), MINT);
    for side in [-1., 1.] {
        b.cube(v(side * 5.42, 0., -4.), v(0.12, 0.09, 13.), MINT);
        b.cube(v(side * 3.28, -0.005, -4.), v(0.09, 0.01, 12.9), WHITE);
        // Painted depth scale. It remains fixed when the throwing distance changes.
        for metre in 3..=9 {
            let length = if metre % 2 == 0 { 0.42 } else { 0.24 };
            b.cube(
                v(side * (3.22 - length * 0.5), -0.004, -(metre as f32)),
                v(length, 0.012, 0.084),
                MINT,
            );
        }
        if !eco {
            for i in 0..3 {
                let x = side * (4.06 + i as f32 * 0.43);
                b.shape(
                    Shape::Box,
                    v(x, 1.88, -10.16),
                    Quat::from_rotation_z(-side * 0.22),
                    v(0.29, 3.2, 0.11),
                    [WHITE, BLUE, RED][i],
                );
            }
            for z in [-1., -5., -9.] {
                b.cube(v(side * 5.38, 0.43, z), v(0.21, 0.9, 0.27), INK);
                b.cube(v(side * 5.38, 0.86, z), v(0.24, 0.14, 0.29), MINT);
            }
        }
    }
}

fn target(b: &mut Brush, s: &TossState, effects: bool) {
    let v = Vec3::new;
    let center = Vec3::from(s.center);
    let radius = s.radius_m();
    let face = Quat::from_rotation_x(FRAC_PI_2);
    let hit = s.feedback > 0;
    let outer = if hit || s.on_target { GREEN } else { RED };
    b.at(center, ID);
    b.cube(v(0., -center.y * 0.5, -0.24), v(0.19, center.y, 0.22), DARK);
    b.cube(v(0., -center.y + 0.075, -0.22), v(1.32, 0.17, 0.65), INK);
    b.cube(v(0., -center.y + 0.085, 0.11), v(1.18, 0.074, 0.04), MINT);
    // Front is +Z. The coloured outer rim spans the actual scoring diameter.
    // Each inset has a different depth, with the bullseye flush at z=0.
    let width = radius * 2.;
    b.shape(
        Drum,
        v(0., 0., -0.142),
        face,
        v(width + 0.11, 0.18, width + 0.11),
        DARK,
    );
    for (i, (ratio, tint)) in [
        (1., outer),
        (0.83, WHITE),
        (0.65, RED),
        (0.48, WHITE),
        (0.31, 0x263087),
        (0.19, GOLD),
    ]
    .into_iter()
    .enumerate()
    {
        let d = width * ratio;
        b.shape(
            Drum,
            v(0., 0., -0.055 + i as f32 * 0.01),
            face,
            v(d, 0.01, d),
            tint,
        );
    }
    if hit {
        b.shape(
            Drum,
            v(0., 0., 0.012),
            face,
            v(width * 0.67, 0.022, width * 0.67),
            GREEN,
        );
        for (x, y, angle, length, z) in [
            (-0.21, -0.09, -0.75, 0.4, 0.04),
            (0.13, 0.028, 0.85, 0.7, 0.06),
        ] {
            b.shape(
                Shape::Box,
                v(x * radius, y * radius, z),
                Quat::from_rotation_z(angle),
                v(length * radius, 0.14 * radius, 0.024),
                DARK,
            );
        }
        if effects {
            let t = s.feedback_progress;
            for i in 0..8 {
                let a = TAU * i as f32 / 8.;
                let ray = v(a.cos(), a.sin(), 0.);
                b.shape(
                    Shape::Box,
                    ray * (radius + 0.24 + t * 0.37),
                    Quat::from_rotation_z(a),
                    v(0.26, 0.088, 0.08) * (1. - t),
                    GOLD,
                );
            }
        }
    }
}

fn reticle(b: &mut Brush, s: &TossState, eco: bool) {
    let v = Vec3::new;
    let p = Vec3::from(s.trajectory(1.));
    b.at(p, ID);
    if s.feedback < 0 {
        // Leave the miss at the actual intersection with the target plane.
        for side in [-1., 1.] {
            b.shape(
                Shape::Box,
                v(0., 0., side * 0.012),
                Quat::from_rotation_z(side * FRAC_PI_4),
                v(0.57, 0.13, 0.022),
                RED,
            );
        }
        return;
    }
    if !s.can_throw {
        return;
    }
    let tint = if s.on_target { GREEN } else { GOLD };
    // Small dotted guide to the future centre on the swinging target.
    let lead = Vec3::from(s.intercept());
    if s.moving {
        let dots = if eco { 8 } else { 16 };
        b.at(lead + Vec3::Z * 0.072, ID);
        for i in 0..dots {
            let a = TAU * i as f32 / dots as f32;
            b.ball(
                v(a.cos(), a.sin(), 0.) * s.radius_m(),
                Vec3::splat(0.078),
                MINT,
            );
        }
    }
    b.at(p, ID);
    for i in 0..4 {
        let angle = FRAC_PI_2 * i as f32;
        let q = Quat::from_rotation_z(angle);
        let mark = q * Vec3::X * 0.265;
        b.shape(Shape::Box, mark, q, v(0.27, 0.15, 0.03), DARK);
        b.shape(
            Shape::Box,
            mark + Vec3::Z * 0.025,
            q,
            v(0.205, 0.092, 0.024),
            tint,
        );
    }
    b.ball(Vec3::ZERO, Vec3::splat(0.108), tint);
    b.at(Vec3::ZERO, ID);
    let count = if eco { 7 } else { 12 };
    for i in 1..count {
        let t = i as f32 / count as f32;
        b.ball(
            Vec3::from(s.trajectory(t)),
            Vec3::splat(0.073 + 0.035 * t),
            tint,
        );
    }
}

fn ball(b: &mut Brush, s: &TossState, calm: bool) {
    if s.feedback != 0 {
        return;
    }
    let p = Vec3::from(s.ball.unwrap_or_else(|| s.trajectory(0.)));
    let diameter = 2. * s.ball_radius();
    b.at(Vec3::new(p.x, 0.012, p.z), ID);
    b.ball(Vec3::ZERO, Vec3::new(0.31, 0.012, 0.31), SHADOW);
    let spin = if calm { 0. } else { s.flight * TAU * 1.5 };
    b.at(
        p,
        Quat::from_rotation_z(-0.57) * Quat::from_rotation_x(spin),
    );
    b.ball(Vec3::ZERO, Vec3::splat(diameter), 0xff640d);
    for rot in [ID, Quat::from_rotation_z(FRAC_PI_2)] {
        b.shape(
            Drum,
            Vec3::ZERO,
            rot,
            Vec3::new(diameter + 0.005, 0.022, diameter + 0.005),
            DARK,
        );
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(state) = game.session.toss_state() else {
        return;
    };
    let slot = game.store.slot();
    court(b, slot.eco);
    target(b, &state, !slot.calm && !slot.eco);
    reticle(b, &state, slot.eco);
    ball(b, &state, slot.calm);
    b.at(Vec3::ZERO, ID);
}
