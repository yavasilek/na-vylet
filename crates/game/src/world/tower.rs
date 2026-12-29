//! A rooftop construction site. The foreground trolley and the counter-haul
//! use separate rails and planes so the playable block is always in front.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE};
use bevy::prelude::*;
use rules::TowerState;
use std::f32::consts::{FRAC_PI_4, TAU};

const GOLD: u32 = 0xffd735;
const YELLOW: u32 = 0xffeb00;
const GREEN: u32 = 0x49f6a4;
const RED: u32 = 0xff4967;
const DEPTH: f32 = 2.25;
const BEAM: f32 = 9.12;
const GLASS: u32 = 0x1b215c;
const PALETTE: [u32; 6] = [0xff5d38, 0xf73690, 0x774cff, 0x187aff, 0x00b7c3, 0xff963b];

fn city(b: &mut Brush, time: f32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    // A quiet band of more distant towers silhouettes the active stack.
    let heights = [
        9., 14., 11., 16., 10., 8.2, 6.9, 7.8, 8.5, 10.1, 13., 11., 15., 12., 10.,
    ];
    for (i, h) in heights.into_iter().enumerate() {
        let x = (i as f32 - 7.) * 2.82;
        let z = -17. - (i % 3) as f32 * 1.2;
        b.cube(
            v(x, h * 0.5 - 3., z),
            v(2.69, h, 3.),
            [0x6581d8, 0x6d6bcc, 0x4973c0][i % 3],
        );
        b.cube(v(x, h - 3.03, z), v(2.81, 0.16, 3.2), 0xbce8ff);
        if !eco {
            for row in 0..3 {
                b.cube(
                    v(x, h - 3.64 - row as f32 * 0.79, z + 1.53),
                    v(2.21, 0.22, 0.10),
                    0x99deff,
                );
            }
        }
    }
    for side in [-1., 1.] {
        for i in 0..4 {
            let x = side * (6.65 + i as f32 * 2.77);
            let z = -9.6 - (i % 2) as f32 * 1.8;
            let h = 7.7 + (i * 3 % 5) as f32 + side * 0.7;
            b.cube(v(x, h * 0.5 - 3., z), v(2.48, h, 2.6), 0x3e4293);
            b.cube(v(x, h - 3.04, z), v(2.61, 0.18, 2.73), MINT);
            b.cube(v(x, h - 2.74, z), v(1.87, 0.45, 1.68), GLASS);
            if !eco {
                for dx in [-0.71, 0., 0.71] {
                    b.cube(
                        v(x + dx, h * 0.5 - 3., z + 1.32),
                        v(0.35, h - 1.13, 0.08),
                        0x5e8ae8,
                    );
                }
            }
        }
    }
    for (i, x) in [-15., -6., 4., 14.].into_iter().enumerate() {
        let centre = v(
            x + 1.2 * (time * 0.19 + x).sin(),
            12.7 + (i % 2) as f32 * 2.,
            -24.,
        );
        for k in [-1., 0., 1.] {
            b.ball(
                centre + v(k * 1.9, -k * k * 0.48, 0.),
                v(4.7, 2.55 - 0.96 * k * k, 2.),
                0xe4f5ff,
            );
        }
    }
}

fn rooftop(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    b.at(v(0., 0., -2.), ID);
    b.cube(v(0., -1.54, 0.), v(10., 2.73, 7.5), 0x292064);
    b.cube(v(0., -0.22, 0.), v(10.35, 0.14, 7.76), MINT);
    b.cube(v(0., -0.08, 0.), v(10.20, 0.16, 7.60), 0x414696);
    b.cube(v(0., 0.012, 3.59), v(9.77, 0.024, 0.11), GOLD);
    for k in [-1., 1.] {
        b.cube(v(4.9 * k, 0.08, 0.), v(0.16, 0.18, 7.), INK);
        b.cube(v(4.9 * k, 0.175, 0.), v(0.13, 0.05, 7.), MINT);
        if !eco {
            for i in 0..4 {
                b.shape(
                    Shape::Box,
                    v(k * (2.95 + i as f32 * 0.47), 0.02, 3.13),
                    Quat::from_rotation_y(-k * 0.43),
                    v(0.24, 0.038, 0.59),
                    YELLOW,
                );
            }
        }
    }
    b.shape(
        Shape::Drum,
        v(-2.4, 0.009, 2.1),
        ID,
        v(1.75, 0.018, 1.75),
        MINT,
    );
    b.shape(
        Shape::Drum,
        v(-2.4, 0.022, 2.1),
        ID,
        v(1.57, 0.016, 1.57),
        INK,
    );
}

fn crane(b: &mut Brush, s: &TowerState, eco: bool) {
    let v = Vec3::new;
    b.at(v(4.36, 0., -4.88), ID);
    b.cube(v(0., 0.37, 0.), v(1.16, 0.74, 1.24), INK);
    for k in [-1., 1.] {
        b.cube(v(k * 0.39, 4.7, 0.), v(0.16, 9.4, 0.65), GOLD);
    }
    for i in 0..10 {
        b.shape(
            Shape::Box,
            v(0., 0.96 + 0.86 * i as f32, 0.),
            Quat::from_rotation_z(if i % 2 == 0 { 0.78 } else { -0.78 }),
            v(1.16, 0.12, 0.21),
            0xf48b1c,
        );
    }
    b.cube(v(0., BEAM + 0.18, 1.), v(1.05, 0.57, 3.86), GOLD);
    b.cube(v(0., BEAM + 0.19, -0.28), v(1.29, 1.1, 1.21), INK);
    b.cube(v(0., BEAM + 0.36, -0.28), v(1.33, 0.38, 1.26), MINT);
    b.at(v(0., BEAM, s.z), ID);
    b.cube(v(0., 0.18, 0.), v(9.68, 0.35, 0.43), GOLD);
    b.cube(v(0., -0.055, 0.), v(9.82, 0.12, 0.49), INK);
    if !eco {
        for i in -6..=6 {
            b.cube(
                v(i as f32 * 0.711, 0.174, 0.224),
                v(0.38, 0.14, 0.037),
                0xde7422,
            );
        }
    }
    if let Some(x) = s.counter {
        b.at(v(0., BEAM, -5.15), ID);
        b.cube(Vec3::ZERO, v(9.68, 0.19, 0.34), 0x5c50cc);
        b.cube(v(x, -0.67, 0.), v(0.085, 1.36, 0.07), INK);
        b.cube(v(x, -1.5, 0.), v(1.56, 0.57, 0.72), GLASS);
        for k in [-1., 1.] {
            b.cube(v(x + k * 0.52, -1.5, 0.), v(0.14, 0.60, 0.77), MINT);
        }
    }
}

fn storey(b: &mut Brush, p: Vec3, w: f32, h: f32, tint: u32, eco: bool) {
    let v = Vec3::new;
    b.at(p, ID);
    // Inset panels and separated mullions make the lost strip visible from
    // the front even after several slightly off-centre placements.
    b.cube(Vec3::ZERO, v(w, h, DEPTH), tint);
    b.cube(
        v(0., -0.027, DEPTH * 0.50 + 0.018),
        v(w - 0.19, h * 0.52, 0.045),
        GLASS,
    );
    b.cube(
        v(0., 0.014, DEPTH * 0.50 + 0.05),
        v(w - 0.30, h * 0.27, 0.032),
        0x81eeff,
    );
    if !eco {
        for k in [-1., 1.] {
            b.cube(
                v(k * w * 0.165, -0.019, DEPTH * 0.5 + 0.067),
                v(0.064, h * 0.48, 0.046),
                GLASS,
            );
        }
    }
}

fn load(b: &mut Brush, s: &TowerState, pendulum: bool) {
    let Some([x, y]) = s.cargo else {
        return;
    };
    let v = Vec3::new;
    let h = s.floor_height;
    let w = s.width;
    let tint = if s.perfect {
        GREEN
    } else if s.aligned {
        MINT
    } else {
        GOLD
    };
    if !s.dropping {
        b.at(Vec3::ZERO, ID);
        let pivot = if pendulum { 0. } else { x };
        let top = v(pivot, BEAM - 0.29, s.z);
        b.cube(top, v(0.82, 0.39, 0.68), INK);
        b.cube(top + v(0., 0., 0.35), v(0.49, 0.16, 0.04), GOLD);
        let hook = v(x, y + h * 0.5 + 0.54, s.z);
        let d = top - hook;
        b.shape(
            Shape::Box,
            (top + hook) * 0.5,
            Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            v(0.074, d.length(), 0.074),
            INK,
        );
        b.ball(hook, Vec3::splat(0.22), INK);
        for side in [-1., 1.] {
            let end = v(x + side * w * 0.31, y + h * 0.50, s.z);
            let cable = end - hook;
            b.shape(
                Shape::Box,
                (end + hook) * 0.5,
                Quat::from_rotation_arc(Vec3::Y, cable.normalize()),
                v(0.063, cable.length(), 0.063),
                INK,
            );
        }
        // The allowed centre range extends past the physical roof on Rookie
        // and with assistance. Match the same limits as the HUD.
        b.cube(
            v(s.target, s.top + 0.036, s.z),
            v(2. * s.radius, 0.069, DEPTH + 0.045),
            if s.aligned { GREEN } else { MINT },
        );
        b.cube(
            v(s.target, s.top + 0.081, s.z),
            v(2. * s.snap, 0.035, DEPTH + 0.068),
            WHITE,
        );
        for i in 1..=4 {
            let t = i as f32 / 5.;
            b.ball(
                v(x, s.top + (y - h * 0.50 - s.top) * t, s.z + DEPTH * 0.50),
                Vec3::splat(0.102),
                tint,
            );
        }
    }
    b.at(v(x, y, s.z), ID);
    b.cube(
        Vec3::ZERO,
        v(w, h, DEPTH),
        PALETTE[s.placed % PALETTE.len()],
    );
    b.cube(
        v(0., 0., DEPTH * 0.50 + 0.02),
        v(w - 0.12, h * 0.73, 0.06),
        INK,
    );
    b.cube(
        v(0., 0., DEPTH * 0.50 + 0.06),
        v(w - 0.24, h * 0.46, 0.047),
        tint,
    );
    for k in [-1., 1.] {
        b.cube(
            v(k * w * 0.31, 0., 0.),
            v(0.123, h + 0.044, DEPTH + 0.19),
            INK,
        );
        b.cube(
            v(k * w * 0.31, 0., DEPTH * 0.5 + 0.103),
            v(0.072, h * 0.45, 0.037),
            WHITE,
        );
    }
    b.shape(
        Shape::Box,
        v(0., 0., DEPTH * 0.5 + 0.11),
        Quat::from_rotation_z(FRAC_PI_4),
        v(0.21, 0.21, 0.038),
        WHITE,
    );
}

fn contact(b: &mut Brush, s: &TowerState, effects: bool) {
    let v = Vec3::new;
    let t = s.feedback_progress;
    // The final tower is a still pose. No loose strip should hang in midair.
    if let Some([x, y, w]) = s.scrap.filter(|_| s.placed < s.total) {
        let side = (x - s.target).signum();
        let drift = if s.feedback < 0 { 1.42 } else { 0.88 };
        b.at(v(x + side * t * drift, y - 2.9 * t * t, s.z), ID);
        b.shape(
            Shape::Box,
            Vec3::ZERO,
            Quat::from_rotation_z(-side * t * 1.55),
            v(w, s.floor_height, DEPTH),
            if s.feedback < 0 {
                RED
            } else {
                PALETTE[(s.placed - 1) % 6]
            },
        );
    }
    if s.feedback > 0 && effects {
        b.at(v(s.target, s.top - 0.27, s.z), ID);
        for i in 0..10 {
            let a = TAU * i as f32 / 10.;
            let p = v(
                a.cos() * (s.width * 0.57 + 0.68 * t),
                0.47 * a.sin() + 1.91 * t - 1.72 * t * t,
                a.sin() * 1.42,
            );
            b.shape(
                Shape::Box,
                p,
                Quat::from_rotation_z(a + 2. * t),
                v(0.112, 0.21, 0.09) * (1. - t),
                if i % 2 == 0 { YELLOW } else { GREEN },
            );
        }
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(s) = game.session.tower_state() else {
        return;
    };
    let slot = game.store.slot();
    let time = if slot.calm {
        0.
    } else {
        game.session.tick as f32 / rules::HZ as f32
    };
    city(b, time, slot.eco);
    rooftop(b, slot.eco);
    crane(b, &s, slot.eco);
    let h = s.floor_height;
    storey(b, Vec3::new(0., 0.5 * h, s.z), 2.8, h, INK, slot.eco);
    for (i, &[x, w]) in s.levels[..s.placed].iter().enumerate() {
        storey(
            b,
            Vec3::new(x, (i as f32 + 1.5) * h, s.z),
            w,
            h,
            PALETTE[i % 6],
            slot.eco,
        );
    }
    load(b, &s, game.session.variant == 2);
    contact(b, &s, !slot.calm && !slot.eco);
    b.at(Vec3::ZERO, ID);
}
