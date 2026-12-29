//! Toy cars parked on a square street grid. Each car, including its
//! direction marker, is a single reusable mesh. No font glyphs are needed.
use super::{Brush, Game, ID, INK, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use rules::{FLOOR_CELL, TrafficState};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) const PAINTS: [(u32, u32); 6] = [
    (0xff4b63, 0xad204d),
    (0xffcb13, 0xe37824),
    (0x22e6b2, 0x0a977f),
    (0x369eff, 0x234fca),
    (0xb887ff, 0x753bd9),
    (0xff843f, 0xcc352b),
];
const LIME: u32 = 0x78ff3e;
const HIGHLIGHT: u32 = 0xffd735;
const NIGHT: u32 = 0x142044;
const BRAKE: u32 = 0xff3159;
const ARROW_HEIGHT: f32 = 0.446;

fn at(n: usize, i: u8) -> Vec3 {
    let coord = |k: usize| (k as f32 + 0.5 - n as f32 * 0.5) * FLOOR_CELL;
    let i = usize::from(i);
    Vec3::new(coord(i % n), 0., coord(i / n))
}

fn turn(dir: u8) -> Quat {
    Quat::from_rotation_y(-(dir as f32) * FRAC_PI_2)
}

fn rect(m: &mut Batch, p: Vec3, w: f32, d: f32, paint: u32) {
    let x = Vec3::X * w * 0.5;
    let z = Vec3::Z * d * 0.5;
    m.face([p - x - z, p + x - z, p + x + z, p - x + z], paint, paint);
}

fn body(m: &mut Batch, p: Vec3, size: Vec3, dark: u32, light: u32) {
    // Rounded deck and sides, with a slight bevel below the windscreen.
    let point = |i: usize, roof: bool| {
        let corner = (i % 20) / 5;
        let a = FRAC_PI_2 * (corner as f32 + (i % 5) as f32 * 0.25);
        let (s, c) = a.sin_cos();
        let (sx, sz) = [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)][corner];
        let rad = if roof { 0.084 } else { 0.136 };
        p + Vec3::new(
            sx * (size.x * 0.5 - 0.136) + c * rad,
            if roof { size.y } else { 0. },
            sz * (size.z * 0.5 - 0.136) + s * rad,
        )
    };
    for i in 0..20 {
        let top = p + Vec3::Y * size.y;
        let a = point(i, true);
        let b = point(i + 1, true);
        m.face([point(i, false), point(i + 1, false), b, a], dark, light);
        m.face([a, b, top, top], light, light);
    }
}

fn arrow(m: &mut Batch, width: f32, y: f32, color: u32) {
    let v = |x: f32, z: f32| Vec3::new(width * x, y, width * z);
    let tip = v(0., -0.58);
    m.face([v(-0.52, -0.012), v(0.52, -0.012), tip, tip], color, color);
    rect(m, v(0., 0.239), 0.36 * width, 0.505 * width, color);
}

pub(super) fn car(index: usize) -> Mesh {
    let mut m = Batch::default();
    let (paint, edge) = PAINTS[index];
    let v = Vec3::new;
    for k in [-1., 1.] {
        for z in [-0.48, 0.47] {
            rect(&mut m, v(k * 0.607, 0.099, z), 0.158, 0.325, NIGHT);
        }
    }
    body(&mut m, v(0., 0.09, 0.), v(1.285, 0.145, 1.636), edge, paint);
    body(
        &mut m,
        v(0., 0.235, 0.036),
        v(1.165, 0.109, 1.235),
        NIGHT,
        0x284483,
    );
    body(
        &mut m,
        v(0., 0.339, 0.056),
        v(1.108, 0.068, 0.923),
        edge,
        paint,
    );
    for k in [-1., 1.] {
        let x = k * 0.393;
        rect(&mut m, v(x, 0.245, -0.679), 0.204, 0.133, 0xfffcce);
        rect(&mut m, v(x, 0.248, 0.698), 0.165, 0.104, 0xde183c);
        rect(&mut m, v(x, 0.253, 0.726), 0.127, 0.041, 0xffb282);
        rect(&mut m, v(k * 0.625, 0.306, -0.329), 0.133, 0.11, edge);
        rect(&mut m, v(k * 0.573, 0.297, 0.052), 0.038, 0.565, NIGHT);
    }
    rect(&mut m, v(0., 0.244, -0.706), 0.41, 0.089, NIGHT);
    rect(&mut m, v(0., 0.356, -0.474), 0.724, 0.067, 0x64cbff);
    rect(&mut m, v(0., 0.364, 0.576), 0.658, 0.046, 0x5774ae);
    arrow(&mut m, 1., 0.429, NIGHT);
    arrow(&mut m, 0.792, ARROW_HEIGHT, WHITE);
    m.finish()
}

fn lot(b: &mut Brush, n: usize, eco: bool) {
    let v = Vec3::new;
    let span = n as f32 * FLOOR_CELL;
    let edge = span * 0.5;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.571, 0.), v(56., 0.59, 56.), 0x179572);
    for (y, w, c) in [
        (-0.24, 5.31, 0x216357),
        (-0.2, 5.04, 0xb4c0e8),
        (-0.16, 4.76, 0x303052),
        (-0.116, 0.272, 0xffdf81),
        (-0.084, 0.119, 0x242249),
    ] {
        b.shape(
            Shape::Card,
            v(0., y, 0.),
            ID,
            v(span + w, 0.054, span + w),
            c,
        );
    }
    for i in 0..n * n {
        let p = at(n, i as u8);
        let tint = if (i / n + i % n).is_multiple_of(2) {
            0x677294
        } else {
            0x646988
        };
        b.shape(
            Shape::Card,
            p - Vec3::Y * 0.044,
            ID,
            v(1.749, 0.085, 1.749),
            tint,
        );
    }
    for e in 0..4 {
        b.at(Vec3::ZERO, Quat::from_rotation_y(e as f32 * FRAC_PI_2));
        for j in 0..=n {
            let x = j as f32 * FLOOR_CELL - edge;
            b.cube(v(x, -0.102, edge + 1.16), v(0.956, 0.023, 0.109), 0x99a6cc);
        }
        for k in 0..5 {
            let z = edge + 0.388 + 0.361 * k as f32;
            b.cube(v(edge + 1.288, -0.09, z), v(1.35, 0.02, 0.182), 0xd7ddff);
        }
        for k in -4..=4 {
            let a = k as f32;
            let p = v(a * 1.39, -0.174, edge + 3.307 + (a * 3.4).sin() * 0.27);
            b.ball(p, v(1.716, 0.59, 1.548), 0x13604f);
            b.ball(
                p + v(-0.13, 0.28, -0.037),
                v(1.359, 0.871, 1.273),
                if k % 2 == 0 { 0x51c354 } else { 0x19af6a },
            );
            if !eco {
                b.ball(p + v(-0.36, 0.56, 0.17), v(0.698, 0.578, 0.719), 0x8ada50);
            }
        }
    }
}

fn hint(b: &mut Brush, s: &TrafficState, help: bool, t: f32) {
    b.at(Vec3::ZERO, ID);
    let v = Vec3::new;
    if let (Some(from), Some(to)) = (s.blocked, s.blocker) {
        let a = at(s.size, from);
        let d = at(s.size, to);
        for (p, c) in [(a, BRAKE), (d, HIGHLIGHT)] {
            b.shape(
                Shape::Card,
                p + Vec3::Y * 0.037,
                ID,
                v(1.778, 0.038, 1.778),
                c,
            );
        }
        let steps = (a.distance(d) / 0.28).ceil() as usize;
        for i in 1..steps {
            let p = a.lerp(d, i as f32 / steps as f32);
            b.ball(p + Vec3::Y * 0.082, Vec3::splat(0.127), BRAKE);
        }
        // Warning pips sit at the edge of the obstructing car, never over
        // either direction arrow.
        for side in [-1., 1.] {
            b.ball(
                d + v(0.766 * side, 0.397, 0.),
                v(0.127, 0.132, 0.499),
                HIGHLIGHT,
            );
        }
    } else if help && let Some(i) = s.target {
        let p = at(s.size, i);
        b.shape(
            Shape::Card,
            p + Vec3::Y * 0.022,
            ID,
            v(1.792, 0.029, 1.792),
            LIME,
        );
        let d = 0.994 + 0.044 * t.sin();
        for k in 0..4 {
            let a = (k as f32 + 0.5) * TAU * 0.25;
            b.ball(
                p + v(a.cos() * d, 0.174, a.sin() * d),
                Vec3::splat(0.141),
                WHITE,
            );
        }
    }
}

fn vehicle(b: &mut Brush, i: u8, dir: u8, p: Vec3, scale: f32) {
    let paint = (usize::from(i) * 5 + usize::from(i) / 3) % PAINTS.len();
    b.at(p, turn(dir));
    b.shape(
        Shape::Card,
        Vec3::new(0., 0.063, 0.023),
        ID,
        Vec3::new(1.345, 0.014, 1.674) * scale,
        INK,
    );
    b.shape(
        Shape::Car(paint as u8),
        Vec3::ZERO,
        ID,
        Vec3::splat(scale),
        0,
    );
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.traffic_state() else {
        return;
    };
    let slot = g.store.slot();
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 * 0.113
    };
    lot(b, s.size, slot.eco);
    hint(b, &s, g.session.assistance, t);
    for (i, dir) in s.cars.iter().enumerate() {
        if let Some(d) = dir {
            let i = i as u8;
            let p = at(s.size, i);
            let recoil = if s.blocked == Some(i) {
                turn(*d) * Vec3::NEG_Z * 0.064 * t.sin()
            } else {
                Vec3::ZERO
            };
            vehicle(b, i, *d, p + recoil, 1.);
        }
    }
    if let Some(i) = s.leaving {
        let p = at(s.size, i);
        let forward = turn(s.exit_dir) * Vec3::NEG_Z;
        let dist = s.size as f32 * FLOOR_CELL * 0.5 + 1.604 - p.dot(forward);
        let u = s.exit_progress;
        let current = p + forward * (dist * u);
        let scale = ((1. - u) * 5.).clamp(0.01, 1.);
        vehicle(b, i, s.exit_dir, current, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Area, floor::View};
    use bevy::window::WindowResolution;

    #[test]
    fn roof_arrows_match_lane_direction_and_tap_cell() {
        for (w, h, pad) in [(720, 1280, [0; 4]), (1280, 720, [86, 0, 28, 10])] {
            let window = Window {
                resolution: WindowResolution::new(w, h),
                ..default()
            };
            let area = Area::fit(&window, pad);
            for n in [4, 5] {
                let view = View::circuit(area, n);
                for i in 0..(n * n) as u8 {
                    let p = at(n, i) + Vec3::Y * ARROW_HEIGHT;
                    let centre = view.project(p.to_array());
                    assert!(centre.distance(view.car(i as usize)) < 0.01);
                    for (d, expected) in [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X]
                        .into_iter()
                        .enumerate()
                    {
                        let tip = p + turn(d as u8) * Vec3::NEG_Z * 0.58;
                        let pixel = view.project(tip.to_array());
                        assert_eq!(view.pick_car(pixel), Some(i));
                        assert!((pixel - centre).normalize().dot(expected) > 0.999);
                    }
                }
            }
        }
    }
}
