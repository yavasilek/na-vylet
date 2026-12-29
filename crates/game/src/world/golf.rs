//! A top-down miniature course. The picking plane, the centre of a
//! resting ball and the guide all coincide at Y = 0.2.
use super::{Brush, Game, ID, INK, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use rules::GolfState;
use std::f32::consts::{FRAC_PI_2, TAU};

const YELLOW: u32 = 0xffd735;
const POST: u32 = 0x733a34;
const WOOD: u32 = 0xffb76a;
const TURF: u32 = 0x068563;
const HEIGHT: f32 = 0.2;

fn pos([x, z]: [f32; 2]) -> Vec3 {
    Vec3::new(x, HEIGHT, z)
}

// The pole leans away from the fairway. The cloth faces the interior
// even on the outermost holes. Use this position for touch input, too.
fn side(x: f32) -> f32 {
    if x > 0. { -1. } else { 1. }
}

pub(crate) fn golf_flag([x, z]: [f32; 2]) -> [f32; 2] {
    [x + side(x) * 0.38, z - 0.93]
}

pub(super) fn pennant() -> Mesh {
    let mut m = Batch::default();
    // Billowed red pennant with a dark lip and a white hoist stripe.
    let section = |i: i32, k: f32| {
        let u = i as f32 / 10.;
        let height = (u * TAU).sin() * 0.09;
        Vec3::new(u * 0.934, height, (0.35 - u * 0.33) * k + u * 0.041)
    };
    for i in 0..10 {
        let (bottom, top) = match i {
            0 => (0xffc6a4, WHITE),
            1..=3 => (0xf21336, 0xff6947),
            4..=6 => (0xc30c39, 0xff1743),
            _ => (0xf81723, 0xff4433),
        };
        let (a, b, c, d) = (
            section(i, 1.),
            section(i + 1, 1.),
            section(i + 1, -1.),
            section(i, -1.),
        );
        let lip = Vec3::new(0., -0.052, 0.049);
        m.face([a + lip, b + lip, b, a], 0x6f1932, 0xd32132);
        m.face([a, b, c, d], bottom, top);
    }
    m.finish()
}

fn course(b: &mut Brush, s: &GolfState, time: f32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.82, 0.), v(65., 0.32, 65.), 0x0a5a63);
    b.shape(
        Shape::Card,
        v(0., -0.43, 0.),
        ID,
        v(8.98, 0.54, 8.98),
        0x194441,
    );
    b.shape(Shape::Card, v(0., -0.24, 0.), ID, v(8.81, 0.31, 8.81), POST);
    b.cube(v(0., -0.108, 0.), v(8.1, 0.19, 8.1), TURF);
    for i in 0..10 {
        let tint = if i % 2 == 0 { 0x0cbd75 } else { 0x23cc71 };
        b.cube(
            v(0., -0.018, -3.6 + i as f32 * 0.8),
            v(8., 0.036, 0.8),
            tint,
        );
    }
    // A narrow, darker fringe leaves the playable area exactly 8 x 8.
    for edge in 0..4 {
        b.at(Vec3::ZERO, Quat::from_rotation_y(edge as f32 * FRAC_PI_2));
        b.cube(v(0., 0.005, 3.93), v(7.983, 0.009, 0.14), 0x149154);
        b.cube(v(0., 0.092, 4.155), v(8.01, 0.276, 0.31), POST);
        for j in -2..=2 {
            let x = j as f32 * 1.6;
            b.shape(
                Shape::Card,
                v(x, 0.212, 4.155),
                ID,
                v(1.585, 0.12, 0.306),
                if j % 2 == 0 { WOOD } else { 0xffa351 },
            );
            if !eco {
                b.cube(v(x - 0.068, 0.276, 4.087), v(1.006, 0.01, 0.024), 0xffdb94);
            }
        }
        let corner = v(4.15, 0.18, 4.15);
        b.shape(Shape::Card, corner, ID, v(0.407, 0.36, 0.407), 0x9c4531);
        b.ball(corner + Vec3::Y * 0.174, v(0.197, 0.085, 0.197), YELLOW);
        for j in -4..=4 {
            let x = j as f32;
            let a = x * 2.8 + edge as f32;
            let p = v(x * 1.04, -0.44, 5.238 + 0.21 * a.sin());
            let sway = 0.075 * (time + a).sin();
            b.ball(p, v(1.493, 0.776, 1.43), 0x0b774e);
            b.ball(
                p + v(-0.158 + sway, 0.317, -0.121),
                v(1.044, 0.76, 1.038),
                if j % 2 == 0 { 0x18a954 } else { 0x58c84a },
            );
            if !eco && j % 3 == 1 {
                for k in 0..4 {
                    let u = k as f32 * FRAC_PI_2;
                    let pf = p + v(u.cos() * 0.125 + sway, 0.726, u.sin() * 0.125);
                    b.ball(pf, Vec3::splat(0.201), WHITE);
                }
                b.ball(p + v(sway, 0.82, 0.), Vec3::splat(0.168), YELLOW);
            }
        }
    }
    b.at(Vec3::ZERO, ID);
    for &[x, z, w, d] in &s.walls[..s.wall_count] {
        let p = v(x, 0., z);
        let long = if w >= d { Vec3::X } else { Vec3::Z };
        let cap = w.max(d) * 0.5 - 0.174;
        b.shape(
            Shape::Card,
            p + v(0.051, 0.022, 0.087),
            ID,
            v(w + 0.14, 0.014, d + 0.14),
            TURF,
        );
        b.cube(p + Vec3::Y * 0.134, v(w, 0.27, d), POST);
        b.shape(
            Shape::Card,
            p + Vec3::Y * 0.28,
            ID,
            v(w * 0.982, 0.142, d * 0.982),
            WOOD,
        );
        for end in [-1., 1.] {
            b.ball(
                p + Vec3::Y * 0.343 + long * cap * end,
                v(0.165, 0.086, 0.165),
                POST,
            );
        }
    }
}

fn cup(b: &mut Brush, s: &GolfState, t: f32) {
    let v = Vec3::new;
    b.at(v(s.cup[0], 0., s.cup[1]), ID);
    let diameter = s.cup_radius * 2.;
    for (y, width, c) in [
        (0.017, diameter + 0.145, TURF),
        (0.034, diameter + 0.066, WHITE),
        (0.051, diameter, 0x2c2042),
        (0.068, diameter - 0.17, 0x131431),
    ] {
        b.shape(Shape::Drum, v(0., y, 0.), ID, v(width, 0.02, width), c);
    }
    // The top of the pin can extend over the wooden rim. Raise it
    // slightly above the planks, including the low fold of the cloth.
    let pole = v(0., 0.324, -0.872);
    b.cube(pole, v(0.098, 0.095, 0.986), INK);
    b.cube(pole + v(-0.023, 0.045, 0.), v(0.043, 0.034, 0.957), WHITE);
    b.ball(v(0., 0.378, -1.371), Vec3::splat(0.146), YELLOW);
    b.shape(
        Shape::Pennant,
        v(0., 0.393, -0.93),
        Quat::from_rotation_z(0.082 * t.sin()),
        v(side(s.cup[0]), 1., 1.),
        0,
    );
}

fn guide(b: &mut Brush, g: &Game, s: &GolfState) {
    if !s.can_shoot {
        return;
    }
    let actual = crate::control::golf_aim(g);
    let Some(target) = actual.or(s.target.filter(|_| g.session.assistance)) else {
        return;
    };
    let color = if actual.is_some() { WHITE } else { YELLOW };
    let start = pos(s.ball);
    let end = pos(s.aim_end(target));
    let len = start.distance(end);
    if len < 0.13 {
        return;
    }
    b.at(Vec3::ZERO, ID);
    let steps = (len / 0.339).ceil() as usize;
    for i in 1..steps {
        let p = start.lerp(end, i as f32 / steps as f32);
        b.ball(p, Vec3::new(0.178, 0.05, 0.178), 0x166452);
        b.ball(p + Vec3::Y * 0.046, Vec3::splat(0.111), color);
    }
    let mark = pos(s.clamp_target(target));
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
        let p = mark + q * (Vec3::Z * 0.242);
        b.shape(Shape::Card, p, q, Vec3::new(0.095, 0.03, 0.247), color);
    }
}

fn ball(b: &mut Brush, s: &GolfState, eco: bool) {
    let radius = if s.feedback > 0 {
        s.radius * 0.7
    } else {
        s.radius
    };
    let p = pos(s.ball);
    b.at(p, ID);
    b.ball(
        Vec3::new(0.045, -0.143, 0.046),
        Vec3::new(2.49 * radius, 0.052, 2.33 * radius),
        TURF,
    );
    b.ball(Vec3::ZERO, Vec3::splat(radius * 2.), WHITE);
    let rotation = Quat::from_rotation_x(s.spin[0]) * Quat::from_rotation_z(s.spin[1]);
    b.at(p, rotation);
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        for side in [-1., 1.] {
            // Keep the dimples flush so the rolling silhouette keeps its
            // collision radius even when a mark reaches the edge.
            b.ball(
                axis * (radius * side * 0.966),
                (Vec3::splat(0.36) - axis * 0.264) * radius,
                0x699ed7,
            );
        }
    }
    if !eco && s.feedback > 0 {
        b.at(p, ID);
        for k in [-1., 1.] {
            b.shape(
                Shape::Star,
                Vec3::new(0.437 * k, 0.231, 0.169),
                ID,
                Vec3::splat(0.184),
                0,
            );
        }
    }
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.golf_state() else {
        return;
    };
    let slot = g.store.slot();
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 * 0.048
    };
    course(b, &s, t, slot.eco);
    cup(b, &s, t);
    guide(b, g, &s);
    ball(b, &s, slot.eco);
}
