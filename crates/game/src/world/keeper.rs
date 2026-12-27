//! The camera sits behind the home goal. Keep its central sightline open:
//! side netting here, a complete goal and net at the far end of the pitch.
use super::{Brush, Drum, FRAC_PI_2, Game, ID, INK, MINT, Marker, SHADOW, Shape, WHITE};
use bevy::prelude::*;
use rules::KeeperState;
use std::f32::consts::TAU;

const GRASS: u32 = 0x008955;
const STRIPE: u32 = 0x0da760;
const LINE: u32 = 0xdbfff4;
const PANEL: u32 = 0x10142f;
const GOLD: u32 = 0xffeb00;
const SAVED: u32 = 0x49f6a4;
const GOAL: u32 = 0xff4967;

fn pitch(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.29, -6.7), v(11.6, 0.46, 17.), PANEL);
    // Adjacent strips meet along edges. Painted lines sit above the turf.
    for i in 0..10 {
        b.cube(
            v(0., -0.036, 0.95 - 1.7 * i as f32),
            v(11.6, 0.048, 1.7),
            if i % 2 == 0 { GRASS } else { STRIPE },
        );
    }
    for side in [-1., 1.] {
        b.cube(v(side * 5.58, -0.007, -7.23), v(0.09, 0.01, 14.98), LINE);
        b.cube(v(side * 5.79, 0.21, -7.), v(0.16, 0.46, 15.6), 0x294acb);
        b.cube(v(side * 5.79, 0.45, -7.), v(0.17, 0.055, 15.6), MINT);
        for z in [-1.82, -12.68] {
            b.cube(v(side * 4.03, -0.007, z), v(0.083, 0.01, 3.86), LINE);
        }
        if !eco {
            for i in 0..8 {
                b.cube(
                    v(side * 5.7, 0.21, -(i as f32) * 1.93),
                    v(0.055, 0.18, 1.32),
                    if i % 2 == 0 { WHITE } else { GOAL },
                );
            }
        }
    }
    for z in [0.22, -14.65] {
        b.cube(v(0., -0.006, z), v(11.06, 0.01, 0.1), LINE);
    }
    for z in [-3.79, -10.71] {
        b.cube(v(0., -0.007, z), v(8.14, 0.01, 0.08), LINE);
    }
    b.cube(v(0., -0.007, -7.25), v(11.06, 0.01, 0.08), LINE);
    // Centre circle and penalty spot.
    let pieces = if eco { 18 } else { 32 };
    for i in 0..pieces {
        let angle = TAU * i as f32 / pieces as f32;
        let q = Quat::from_rotation_y(angle);
        b.shape(
            Shape::Box,
            v(0., -0.002, -7.25) + q * Vec3::Z * 1.63,
            q,
            v(3.26 * (TAU / pieces as f32 * 0.5).tan(), 0.009, 0.076),
            LINE,
        );
    }
    b.shape(Drum, v(0., -0.004, -12.), ID, v(0.78, 0.012, 0.78), WHITE);
}

fn goals(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    for side in [-1., 1.] {
        let x = side * 3.25;
        b.shape(Drum, v(x, 1.2, 0.28), ID, v(0.14, 2.4, 0.14), WHITE);
        b.shape(Drum, v(x, 2.41, 0.28), ID, v(0.16, 0.11, 0.16), MINT);
        b.cube(v(x, 2.35, 0.94), v(0.11, 0.11, 1.34), LINE);
        b.cube(v(x, 1.17, 1.59), v(0.08, 2.36, 0.08), LINE);
        b.cube(v(x, 0.046, 0.93), v(0.1, 0.115, 1.36), LINE);
        if !eco {
            for row in 1..7 {
                b.cube(
                    v(x, row as f32 * 0.34, 0.93),
                    v(0.025, 0.027, 1.26),
                    0xb1dcff,
                );
            }
            for col in 1..4 {
                b.cube(
                    v(x + side * 0.017, 1.2, 0.28 + col as f32 * 0.32),
                    v(0.024, 2.27, 0.025),
                    0xb1dcff,
                );
            }
        }
        b.shape(
            Drum,
            v(side * 2.71, 1.08, -14.63),
            ID,
            v(0.15, 2.18, 0.15),
            WHITE,
        );
    }
    b.shape(
        Drum,
        v(0., 2.18, -14.63),
        Quat::from_rotation_z(FRAC_PI_2),
        v(0.15, 5.58, 0.15),
        WHITE,
    );
    b.cube(v(0., 1.08, -15.08), v(5.5, 2.18, 0.12), 0x17326d);
    let cols = if eco { 8 } else { 14 };
    for col in 0..=cols {
        let x = 5.42 * (col as f32 / cols as f32 - 0.5);
        b.cube(v(x, 1.09, -14.95), v(0.032, 2.18, 0.035), 0x83c8ef);
    }
    for row in 1..6 {
        b.cube(
            v(0., row as f32 * 0.36, -14.92),
            v(5.42, 0.032, 0.034),
            0x83c8ef,
        );
    }
}

fn lights(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    for side in [-1., 1.] {
        b.at(v(side * 4.62, 0., -12.85), ID);
        b.shape(Drum, v(0., 1.95, 0.), ID, v(0.18, 3.92, 0.18), PANEL);
        b.cube(v(0., 0.49, 0.), v(0.47, 1., 0.43), 0x273fc4);
        b.cube(v(0., 0.87, 0.), v(0.5, 0.16, 0.46), GOAL);
        b.at(
            v(side * 4.62, 3.91, -12.85),
            Quat::from_rotation_y(-side * 0.39) * Quat::from_rotation_x(0.22),
        );
        b.cube(Vec3::ZERO, v(1.87, 1.07, 0.29), PANEL);
        if eco {
            b.cube(v(0., 0., 0.15), v(1.62, 0.83, 0.03), WHITE);
        } else {
            for x in [-0.61, 0., 0.61] {
                for y in [-0.25, 0.25] {
                    b.cube(
                        v(x, y, 0.16),
                        v(0.5, 0.39, 0.055),
                        if y < 0. { MINT } else { WHITE },
                    );
                }
            }
        }
    }
}

fn zones(b: &mut Brush, state: &KeeperState, calm: bool) {
    let v = Vec3::new;
    for side in -1..=1 {
        let target = state.target == Some(side);
        let chosen = state.choice == Some(side);
        let color = if target {
            match state.feedback {
                1 => SAVED,
                -1 => GOAL,
                _ if chosen => SAVED,
                _ => GOLD,
            }
        } else if chosen {
            MINT
        } else {
            LINE
        };
        b.at(v(KeeperState::zone_x(side), 0., 0.), ID);
        b.shape(Drum, v(0., -0.005, 0.), ID, v(1.86, 0.014, 1.52), color);
        b.shape(
            Drum,
            v(0., 0.006, 0.),
            ID,
            v(1.66, 0.008, 1.32),
            if target { INK } else { 0x075f53 },
        );
        if target {
            // A high-contrast chevron and expanding side marks keep the
            // question legible even when the centre pad is under the player.
            let approach = if calm { 0. } else { state.flight };
            for edge in [-1., 1.] {
                b.cube(
                    v(edge * 0.89, 0.016, 0.),
                    v(0.12, 0.025, 0.54 + 0.65 * approach),
                    color,
                );
            }
            b.shape(
                Marker,
                v(0., 0.038, -1.08),
                Quat::from_rotation_x(-FRAC_PI_2),
                Vec3::splat(1.69),
                0,
            );
        }
    }
}

fn football(b: &mut Brush, state: &KeeperState, eco: bool, calm: bool) {
    let v = Vec3::new;
    let p = Vec3::from(state.ball);
    let radius = state.ball_radius();
    b.at(Vec3::ZERO, ID);
    let shadow = 0.52 - 0.064 * p.y;
    b.ball(v(p.x, 0.018, p.z), v(shadow, 0.014, shadow * 0.81), SHADOW);
    if let Some([x, _, z]) = state.bounce {
        // The split marker lies exactly at the first ground contact.
        for side in [-1., 1.] {
            b.cube(v(x + side * 0.38, 0.018, z), v(0.26, 0.02, 0.13), GOLD);
        }
    }
    if !eco && !calm && state.feedback == 0 && state.flight > 0. {
        let prev = Vec3::from(state.previous);
        b.limb(prev, p, 0.065, MINT);
    }
    let turns = if calm {
        0.
    } else {
        state.flight * 2.6 + state.feedback_progress
    };
    let rot = Quat::from_rotation_x(turns * TAU) * Quat::from_rotation_z(0.32 + turns);
    b.at(p, rot);
    b.ball(Vec3::ZERO, Vec3::splat(2. * radius), WHITE);
    // Twelve dark patches at the vertices of an icosahedron, attached to
    // the ball's local rotation. No texture, transparency or per-frame mesh.
    let phi = (1. + 5_f32.sqrt()) * 0.5;
    for a in [-1., 1.] {
        for c in [-phi, phi] {
            for point in [v(0., a, c), v(c, 0., a), v(a, c, 0.)] {
                let n = point.normalize();
                if eco && (rot * n).z < -0.75 {
                    continue;
                }
                b.shape(
                    Shape::Orb,
                    n * (radius * 0.93),
                    Quat::from_rotation_arc(Vec3::Y, n),
                    v(0.75, 0.19, 0.75) * radius,
                    PANEL,
                );
            }
        }
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(state) = game.session.keeper_state() else {
        return;
    };
    let slot = game.store.slot();
    pitch(b, slot.eco);
    goals(b, slot.eco);
    lights(b, slot.eco);
    zones(b, &state, slot.calm);
    football(b, &state, slot.eco, slot.calm);
    b.at(Vec3::ZERO, ID);
}
