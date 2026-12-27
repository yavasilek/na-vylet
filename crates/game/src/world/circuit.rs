//! Pocket switchboard. The board is viewed along -Y, with north at -Z.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE};
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use rules::{CircuitState, FLOOR_CELL};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const HALF: f32 = FLOOR_CELL * 0.5;
const BEND: f32 = 0.39;
const RADIUS: f32 = 0.18;
const GOLD: u32 = 0xffeb00;
const LIME: u32 = 0x49f6a4;
const DARK: u32 = 0x101434;
const STEEL: u32 = 0xa4b8ed;

// A north-to-east pipe. The two tangents meet the circular bend exactly.
fn centre(t: f32) -> Vec3 {
    let leg = HALF - BEND;
    let arc = BEND * FRAC_PI_2;
    let d = t * (leg * 2. + arc);
    if d < leg {
        Vec3::new(0., 0., d - HALF)
    } else if d > leg + arc {
        Vec3::new(BEND + d - leg - arc, 0., 0.)
    } else {
        let a = (d - leg) / BEND;
        Vec3::new(BEND * (1. - a.cos()), 0., BEND * (a.sin() - 1.))
    }
}

/// One reusable tube with a continuous outside normal, including the two
/// tangent sections. The tilt at each end is exactly zero.
pub(super) fn elbow() -> Mesh {
    const SIDES: u32 = 16;
    const STEPS: u32 = 12;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colours = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=STEPS + 2 {
        let a = i.saturating_sub(1).min(STEPS) as f32 * FRAC_PI_2 / STEPS as f32;
        let p = if i == 0 {
            Vec3::NEG_Z * (HALF - 0.006)
        } else if i == STEPS + 2 {
            Vec3::X * (HALF - 0.006)
        } else {
            Vec3::new(BEND * (1. - a.cos()), 0., BEND * (a.sin() - 1.))
        };
        let side = Vec3::new(a.cos(), 0., -a.sin());
        for j in 0..SIDES {
            let angle = j as f32 * TAU / SIDES as f32;
            let n = side * angle.cos() + Vec3::Y * angle.sin();
            positions.push((p + n * RADIUS).to_array());
            normals.push(n.to_array());
            // Preserve the round cross section when the live material is unlit.
            let light = 0.56 + 0.44 * n.y.max(0.);
            colours.push([light, light, light, 1.]);
            if i > 0 {
                let base = (i - 1) * SIDES;
                let (l, r) = (base + j, base + (j + 1) % SIDES);
                indices.extend([l, r, r + SIDES, l, r + SIDES, l + SIDES]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices))
}

fn location(index: usize, n: usize) -> Vec3 {
    let coord = |j: usize| (j as f32 + 0.5 - n as f32 * 0.5) * FLOOR_CELL;
    Vec3::new(coord(index % n), 0., coord(index / n))
}

fn axis(d: u8) -> Vec3 {
    match d {
        1 => Vec3::NEG_Z,
        2 => Vec3::X,
        4 => Vec3::Z,
        _ => Vec3::NEG_X,
    }
}

fn yaw(mask: u8) -> Quat {
    let turns = match mask {
        6 | 10 => 1,
        12 => 2,
        9 => 3,
        _ => 0,
    };
    Quat::from_rotation_y(-(turns as f32) * FRAC_PI_2)
}

fn base(b: &mut Brush, extent: f32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.83, 0.), v(62., 0.28, 62.), 0x18133d);
    b.cube(
        v(0., -0.52, 0.),
        v(extent + 0.61, 0.40, extent + 0.61),
        0x402baf,
    );
    b.cube(
        v(0., -0.32, 0.),
        v(extent + 0.42, 0.18, extent + 0.42),
        MINT,
    );
    b.cube(
        v(0., -0.18, 0.),
        v(extent + 0.31, 0.21, extent + 0.31),
        DARK,
    );
    if eco {
        return;
    }
    for side in 0..4 {
        b.at(Vec3::ZERO, Quat::from_rotation_y(side as f32 * FRAC_PI_2));
        // Copper traces and vias sit below the socket plane.
        for j in 0..3 {
            let x = extent * 0.5 + 0.55 + j as f32 * 0.38;
            let z = extent * 0.5 + 1.9 + j as f32 * 0.37;
            b.cube(v(x, -0.621, -1.2), v(0.062, 0.04, 2. * z), 0x302669);
            b.shape(
                Shape::Drum,
                v(x, -0.59, z - 1.2),
                ID,
                v(0.19, 0.06, 0.19),
                0x6654bf,
            );
        }
        let p = Vec3::new(extent * 0.5 + 0.152, -0.16, extent * 0.5 + 0.152);
        b.shape(Shape::Drum, p, ID, v(0.27, 0.19, 0.27), 0x7986c6);
        b.shape(
            Shape::Box,
            p + Vec3::Y * 0.11,
            Quat::from_rotation_y(FRAC_PI_4),
            v(0.158, 0.044, 0.042),
            INK,
        );
    }
}

fn tile(b: &mut Brush, s: &CircuitState, i: usize, eco: bool, effects: bool) {
    let v = Vec3::new;
    let p = location(i, s.size);
    let mask = s.pipes[i];
    let q = yaw(mask);
    let live = s.live & (1 << i) != 0;
    let advised = s.advice == Some(i as u8);
    let touched = s.last == Some(i as u8) && s.turn_age < 13;
    let rim = if advised {
        GOLD
    } else if touched {
        WHITE
    } else if live {
        0x14ada7
    } else {
        0x575ba1
    };
    b.at(p, ID);
    b.cube(v(0., -0.074, 0.), v(1.752, 0.132, 1.752), rim);
    let w = if advised { 1.51 } else { 1.625 };
    b.cube(
        v(0., -0.027, 0.),
        v(w, 0.054, w),
        if live { 0x086080 } else { 0x24245e },
    );
    let straight = matches!(mask, 5 | 10);
    let tint = if live { MINT } else { STEEL };
    let rise = v(0., 0.117, 0.);
    if straight {
        b.shape(
            Shape::Drum,
            rise,
            q * Quat::from_rotation_x(FRAC_PI_2),
            v(2. * RADIUS, FLOOR_CELL - 0.012, 2. * RADIUS),
            tint,
        );
        if live && !eco {
            b.shape(
                Shape::Box,
                rise + Vec3::Y * RADIUS,
                q,
                v(0.047, 0.017, 1.46),
                0xccffff,
            );
        }
    } else {
        b.shape(Shape::Elbow, rise, q, Vec3::ONE, tint);
    }
    // Ferrules point to the exact ports of the mask. No geometry extends
    // into neighbouring tiles or obscures a disconnected end.
    for d in [1, 2, 4, 8] {
        if mask & d == 0 {
            continue;
        }
        let dir = axis(d);
        let rot = Quat::from_rotation_arc(Vec3::Y, dir);
        b.shape(
            Shape::Drum,
            rise + dir * 0.795,
            rot,
            v(0.46, 0.144, 0.46),
            if live { 0x09b4d9 } else { 0x6871c6 },
        );
        if !eco {
            b.shape(
                Shape::Drum,
                rise + dir * 0.826,
                rot,
                v(0.475, 0.042, 0.475),
                if live { WHITE } else { 0xc4d5ff },
            );
        }
    }
    if touched && effects {
        let t = s.turn_age as f32 / 13.;
        for k in 0..4 {
            let rot = Quat::from_rotation_y(k as f32 * FRAC_PI_2);
            b.shape(
                Shape::Box,
                rot * v(0.64 + 0.11 * t, 0.038, 0.64 + 0.11 * t),
                rot * Quat::from_rotation_y(FRAC_PI_4),
                v(0.17, 0.03, 0.17) * (1. - t),
                WHITE,
            );
        }
    }
}

fn terminal(b: &mut Brush, s: &CircuitState, source: bool) {
    let v = Vec3::new;
    let (i, d) = if source {
        (s.start, s.entry)
    } else {
        (s.end, s.exit)
    };
    let dir = axis(d);
    let p = location(i, s.size) + dir * HALF;
    let tint = if source {
        LIME
    } else if s.lit {
        GOLD
    } else {
        STEEL
    };
    b.at(p, ID);
    b.shape(
        Shape::Drum,
        dir * 0.22 + Vec3::Y * 0.113,
        Quat::from_rotation_arc(Vec3::Y, dir),
        v(0.29, 0.436, 0.29),
        tint,
    );
    // Keep icons upright when the board has been rotated or reflected.
    b.at(p + dir * 0.57, ID);
    b.shape(
        Shape::Drum,
        Vec3::Y * 0.024,
        ID,
        v(1.014, 0.198, 1.014),
        tint,
    );
    b.shape(
        Shape::Drum,
        Vec3::Y * 0.138,
        ID,
        v(0.901, 0.109, 0.901),
        DARK,
    );
    if source {
        b.cube(v(0., 0.218, 0.016), v(0.464, 0.086, 0.612), LIME);
        b.cube(v(0., 0.211, -0.326), v(0.206, 0.076, 0.098), LIME);
        b.cube(v(0., 0.267, 0.016), v(0.373, 0.049, 0.518), DARK);
        for j in -1..=1 {
            b.cube(
                v(0., 0.296, 0.016 + j as f32 * 0.16),
                v(0.31, 0.05, 0.107),
                LIME,
            );
        }
    } else {
        b.ball(v(0., 0.216, -0.087), v(0.50, 0.168, 0.487), tint);
        b.cube(v(0., 0.223, 0.105), v(0.235, 0.085, 0.129), tint);
        b.cube(v(0., 0.227, 0.241), v(0.238, 0.072, 0.074), WHITE);
        b.cube(v(0., 0.227, 0.320), v(0.122, 0.068, 0.057), WHITE);
        b.ball(v(-0.075, 0.297, -0.159), v(0.104, 0.046, 0.093), WHITE);
        if s.lit {
            for j in -2..=2 {
                let q = Quat::from_rotation_y(j as f32 * 0.77);
                b.shape(
                    Shape::Box,
                    q * v(0., 0.261, -0.399),
                    q,
                    v(0.036, 0.072, 0.088),
                    GOLD,
                );
            }
        }
    }
}

// One spark follows actual current from the battery, including a wrong turn.
fn spark(b: &mut Brush, s: &CircuitState, tick: u32) {
    let step = 18;
    let clock = tick % ((s.powered as u32 + 1) * step);
    let index = (clock / step) as usize;
    if index >= s.powered {
        return;
    }
    let mut i = s.start;
    let mut inlet = s.entry;
    for _ in 0..index {
        let out = s.pipes[i] ^ inlet;
        i = match out {
            1 => i - s.size,
            2 => i + 1,
            4 => i + s.size,
            _ => i - 1,
        };
        inlet = match out {
            1 => 4,
            2 => 8,
            4 => 1,
            _ => 2,
        };
    }
    let mask = s.pipes[i];
    let q = yaw(mask);
    let t = (clock % step) as f32 / step as f32;
    let t = if (q * Vec3::NEG_Z).dot(axis(inlet)) > 0.5 {
        t
    } else {
        1. - t
    };
    let along = if matches!(mask, 5 | 10) {
        Vec3::Z * (t - 0.5) * FLOOR_CELL
    } else {
        centre(t)
    };
    b.at(location(i, s.size) + q * along, ID);
    b.ball(Vec3::Y * 0.341, Vec3::splat(0.193), WHITE);
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(s) = game.session.circuit_state() else {
        return;
    };
    let slot = game.store.slot();
    let effects = !slot.calm && !slot.eco;
    base(b, s.size as f32 * FLOOR_CELL, slot.eco);
    for i in 0..s.size * s.size {
        tile(b, &s, i, slot.eco, effects);
    }
    terminal(b, &s, true);
    terminal(b, &s, false);
    if effects {
        spark(b, &s, game.session.tick);
    }
    b.at(Vec3::ZERO, ID);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rotated_mesh_ends_at_the_ports_described_by_its_mask() {
        for mask in [3, 6, 12, 9, 5, 10] {
            let q = yaw(mask);
            let ends = if matches!(mask, 5 | 10) {
                [Vec3::NEG_Z * HALF, Vec3::Z * HALF]
            } else {
                [centre(0.), centre(1.)]
            };
            for d in [1, 2, 4, 8] {
                let socket = axis(d) * HALF;
                let meets = ends.iter().any(|&p| (q * p).distance(socket) < 1e-5);
                assert_eq!(meets, mask & d != 0);
            }
        }
    }

    #[test]
    fn tile_zero_is_top_left_and_adjacent_contacts_meet() {
        for n in [3, 4] {
            let corner = location(0, n);
            assert!(corner.x < 0. && corner.z < 0.);
            for i in 0..n * n {
                for (next, side) in [(i + 1, Vec3::X), (i + n, Vec3::Z)] {
                    if next >= n * n || (side == Vec3::X && i % n == n - 1) {
                        continue;
                    }
                    let a = location(i, n) + side * HALF;
                    let b = location(next, n) - side * HALF;
                    assert!(a.distance(b) < 1e-5);
                }
            }
        }
    }
}
