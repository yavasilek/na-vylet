//! The deck and the passenger's feet use the same plane as the touch
//! projection. Bob the water instead of the boat, especially at touchdown.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use rules::BoatState;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const CORAL: u32 = 0xff4043;
const SUN: u32 = 0xffd735;
const SPAN: f32 = 7.2;
const DECK: f32 = 1.;

fn x(u: f32) -> f32 {
    SPAN * (u - 0.5)
}

pub(super) fn bay() -> Mesh {
    let mut b = Batch::default();
    let v = Vec3::new;
    b.panel(v(0., 32., -5.), 180., 38., 0x3cafff, 0x3843ca);
    b.panel(v(0., 6.75, -5.), 150., 13., 0xffeda4, 0x3cafff);
    b.oval(v(4.8, 8.71, -4.8), 1.31, 1.31, 0xffec98);
    b.oval(v(4.8, 8.71, -4.7), 1.14, 1.14, 0xfffae1);
    for i in -4..=4 {
        let p = v(
            i as f32 * 6.46 - 1.64,
            6.35 + (i as f32 * 2.1).sin() * 1.83,
            -4.3,
        );
        b.oval(p, 2.376, 0.32, 0xd1f4ff);
        b.oval(p + v(-0.4, 0.36, 0.04), 0.85, 0.57, 0xd1f4ff);
        b.oval(p + v(0.61, 0.22, 0.05), 0.76, 0.42, 0xd1f4ff);
    }
    for i in -12..=12 {
        let a = i as f32;
        b.oval(v(2.78 * a, 1., -3.8), 2.16, 1.77 + 0.38 * a.sin(), 0x69bdd8);
    }
    // A striped lighthouse on a rocky outcrop occupies the far shore.
    let p = v(-4.44, 1.98, -2.58);
    for i in 0..4 {
        let tint = if i % 2 == 0 { WHITE } else { 0xef6369 };
        let a = |j: i32, side: f32| p + v(side * (0.43 - j as f32 * 0.045), j as f32 * 0.49, 0.);
        b.face(
            [a(i, -1.), a(i, 1.), a(i + 1, 1.), a(i + 1, -1.)],
            tint,
            tint,
        );
    }
    b.panel(p + v(0., 2.02, -0.03), 0.84, 0.14, 0x494e98, 0x6269b7);
    b.panel(p + v(0., 2.29, 0.), 0.47, 0.39, 0xffad56, 0xffffbb);
    let peak = p + v(0., 2.85, 0.);
    b.face(
        [p + v(-0.51, 2.48, 0.), p + v(0.51, 2.48, 0.), peak, peak],
        CORAL,
        0xff9f89,
    );
    for side in [-1., 1.] {
        for i in 0..5 {
            let u = i as f32;
            b.oval(
                v(side * (4.5 + 2.01 * u), 1.68, -2.3),
                1.47,
                0.6 + 0.3 * u.sin(),
                0x328eaf,
            );
        }
    }
    b.panel(v(0., -20.73, -1.35), 160., 37., 0x172977, 0x156ace);
    b.panel(v(0., -0.23, -1.35), 130., 4., 0x156ace, 0x38dae9);
    b.panel(v(0., 1.75, -1.25), 120., 0.045, 0xaafeff, WHITE);
    for i in 0..87 {
        let t = i as f32;
        let p = v(
            14. * (t * 4.2).sin(),
            1.49 - (t * 0.937).fract() * 3.24,
            -1.12,
        );
        b.oval(p, 0.24 + t.sin() * 0.18, 0.028, 0x6ee4fc);
    }
    b.finish()
}

// Alternating gores on a domed parachute. This uses the same vertex
// layout as the static sky and does not add a new material pipeline.
pub(super) fn canopy() -> Mesh {
    let mut b = Batch::default();
    let point = |i: usize, row: usize| {
        let a = (i % 48) as f32 * TAU / 48.;
        let theta = row as f32 * FRAC_PI_2 / 8.;
        let lobe = (a * 6.).cos().abs();
        let r = (1.08 + 0.07 * lobe) * theta.cos();
        Vec3::new(
            r * a.sin(),
            theta.sin() * 0.78 - lobe * 0.13 * r,
            r * a.cos() * 0.4,
        )
    };
    for i in 0usize..48 {
        for j in 0..8 {
            let tint = |row: usize| {
                let colors = if ((i + 2) / 4).is_multiple_of(2) {
                    [0xbc2244, 0xed243b, 0xff4545, 0xff5351, 0xff6862]
                } else {
                    [0xffb321, 0xffdf23, 0xffea53, 0xfff28c, 0xfff9be]
                };
                colors[row / 2]
            };
            b.face(
                [
                    point(i, j),
                    point(i + 1, j),
                    point(i + 1, j + 1),
                    point(i, j + 1),
                ],
                tint(j),
                tint(j + 1),
            );
        }
    }
    b.finish()
}

fn cutter(b: &mut Brush, s: &BoatState, t: f32, helmet: u32) {
    let v = Vec3::new;
    let radius = s.radius * SPAN;
    b.at(v(x(s.boat), DECK, 0.), ID);
    let width = radius * 2.;
    let front = Quat::from_rotation_x(FRAC_PI_2);
    b.ball(v(0., -0.965, 0.), v(width + 0.67, 0.21, 0.73), 0x1768b0);
    b.ball(v(0., -0.794, 0.), v(width * 0.83, 0.44, 0.57), 0x223b83);
    b.cube(v(0., -0.462, 0.), v(width * 0.736, 0.772, 0.556), CORAL);
    for side in [-1., 1.] {
        b.shape(
            Shape::Box,
            v(side * radius * 0.748, -0.427, 0.),
            Quat::from_rotation_z(-0.344 * side),
            v(0.24 * radius, 0.775, 0.55),
            CORAL,
        );
        let phase = (t * 4.83 + side).cos();
        b.ball(
            v(side * radius * 0.92, -0.87 + phase * 0.026, 0.39),
            v(0.88, 0.18, 0.27),
            WHITE,
        );
        b.ball(
            v(side * (radius + 0.33), -0.74 + phase * 0.12, 0.41),
            Vec3::splat(0.114),
            WHITE,
        );
        let p = v(side * radius * 0.594, -0.454, 0.299);
        for (z, d, color) in [(0., 0.32, WHITE), (0.052, 0.209, INK)] {
            b.shape(Shape::Drum, p + Vec3::Z * z, front, v(d, 0.08, d), color);
        }
    }
    b.cube(v(0., -0.085, 0.), v(width, 0.164, 0.61), WHITE);
    b.cube(
        v(0., -0.044, 0.306),
        v(width, 0.076, 0.08),
        if s.feedback > 0 { 0x35ff9b } else { SUN },
    );
    b.cube(v(0., -0.454, 0.306), v(0.562, 0.458, 0.057), 0x223b83);
    b.shape(
        Shape::Number(17),
        v(-0.03, -0.455, 0.348),
        ID,
        Vec3::splat(1.52),
        0,
    );
    let head = v(-radius * 0.56, 0.39, -0.34);
    b.cube(head - v(0., 0.284, 0.034), v(0.71, 0.25, 0.312), 0x205093);
    b.cube(head - v(0., 0.232, -0.17), v(0.653, 0.106, 0.088), MINT);
    b.ball(head, Vec3::splat(0.526), helmet);
    b.ball(head + v(0.03, 0., 0.161), v(0.424, 0.26, 0.202), INK);
    b.ball(head + v(-0.042, 0.04, 0.255), v(0.095, 0.042, 0.038), WHITE);
}

fn passenger(b: &mut Brush, p: Vec3, flying: bool, t: f32, eco: bool) {
    let v = Vec3::new;
    b.at(p, ID);
    if flying {
        b.shape(Shape::Canopy, v(0., 2.02, 0.), ID, Vec3::ONE, 0);
    } else {
        b.ball(v(0., 0.167, 0.15), v(1.46, 0.346, 0.78), SUN);
    }
    b.ball(v(0., 0.513, 0.), v(0.68, 0.72, 0.61), 0xff661c);
    b.ball(v(0., 0.449, 0.01), v(0.704, 0.12, 0.617), SUN);
    b.ball(v(0., 1., 0.), v(1.018, 0.832, 0.71), WHITE);
    for side in [-1., 1.] {
        let ear = v(side * 0.286, 1.474, 0.);
        let q = Quat::from_rotation_z(-side * 0.29 + 0.06 * (t * 6.).sin());
        b.shape(Shape::Orb, ear, q, v(0.26, 0.744, 0.215), WHITE);
        b.shape(
            Shape::Orb,
            ear + Vec3::Z * 0.069,
            q,
            v(0.146, 0.573, 0.112),
            0xff8aa0,
        );
        if flying {
            let at = v(side * 0.47, 0.581, 0.);
            b.limb(at, v(side * 1.086, 1.979, 0.), 0.054, INK);
            b.limb(at, v(side * 0.51, 1.983, -0.074), 0.039, INK);
        }
        b.limb(
            v(side * 0.239, 0.382, 0.),
            v(side * 0.508, 0.63, 0.),
            0.206,
            WHITE,
        );
        b.ball(v(side * 0.191, 0.154, 0.071), v(0.251, 0.309, 0.332), WHITE);
        b.ball(v(side * 0.209, 1.04, 0.31), v(0.13, 0.183, 0.091), INK);
        if !eco {
            b.ball(v(side * 0.2, 1.078, 0.355), Vec3::splat(0.05), WHITE);
            b.ball(v(side * 0.31, 0.929, 0.27), v(0.139, 0.074, 0.05), 0xff9090);
        }
    }
    b.ball(v(0., 0.935, 0.358), v(0.133, 0.096, 0.052), INK);
}

fn parcel(b: &mut Brush, p: Vec3) {
    let v = Vec3::new;
    b.at(p, ID);
    b.ball(v(0., 2.114, -0.16), v(1.81, 0.772, 0.49), 0x564798);
    b.cube(v(0., 0.482, 0.), v(0.957, 0.917, 0.63), 0xc4683c);
    for side in [-1., 1.] {
        b.limb(
            v(side * 0.361, 0.878, 0.),
            v(side * 0.79, 2., -0.101),
            0.062,
            INK,
        );
        b.shape(
            Shape::Box,
            v(0., 0.475, 0.349 + 0.031 * side),
            Quat::from_rotation_z(side * PI * 0.25),
            v(1.016, 0.12, 0.058),
            0xffd59d,
        );
        b.cube(
            v(0., 0.48 + side * 0.395, 0.),
            v(1.037, 0.13, 0.733),
            0xffbf63,
        );
    }
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.boat_state() else {
        return;
    };
    let slot = g.store.slot();
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 / rules::HZ as f32
    };
    let v = Vec3::new;
    let y = DECK + (1. - s.flight) * 4.72;
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Bay, Vec3::ZERO, ID, Vec3::ONE, 0);
    if !slot.eco {
        for i in -9..=9 {
            let u = i as f32;
            let a = 2.19 * u + t * 2.04;
            b.ball(
                v(u + a.sin() * 0.097, -0.138 + a.cos() * 0.097, 0.14),
                v(1.12, 0.38, 0.19),
                0x449dff,
            );
        }
    }
    if g.session.assistance && s.flying {
        for i in 0..9 {
            let h = DECK + 0.15 + i as f32 * 0.45;
            if h < y {
                b.ball(v(x(s.landing), h, -0.26), Vec3::splat(0.116), MINT);
            }
        }
        b.ball(v(x(s.landing), DECK, -0.24), v(0.8, 0.084, 0.29), SUN);
    }
    if s.flying
        && let Some(u) = s.parcel
    {
        parcel(b, v(x(u), y, -0.25));
    }
    cutter(b, &s, t, slot.look.player_color());
    if s.flying || s.feedback > 0 {
        passenger(b, v(x(s.bunny), y, 0.), s.flying, t, slot.eco);
    } else if s.feedback < 0 {
        // A missed passenger stays safely afloat in a life ring.
        passenger(b, v(x(s.bunny), 0.188, 0.69), false, t, slot.eco);
    }
}
