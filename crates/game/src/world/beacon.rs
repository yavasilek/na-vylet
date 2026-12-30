//! A miniature harbour. The beam follows the exact ordered ray trace,
//! including crossings, perimeter exits and a possible return to the lamp.
use super::{Brush, Game, ID, MINT, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use rules::{BeaconState, FLOOR_CELL};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const DEEP: u32 = 0x102350;
const SKY: u32 = 0x93f5ff;
const GOLD: u32 = 0xffd735;
const CORAL: u32 = 0xff3647;
const BEAM: f32 = 0.386;

fn cell(n: usize, i: u8) -> Vec3 {
    let coordinate = |j: usize| (j as f32 + 0.5 - n as f32 * 0.5) * FLOOR_CELL;
    let i = usize::from(i);
    Vec3::new(coordinate(i % n), 0.12, coordinate(i / n))
}

fn heading(d: u8) -> Quat {
    Quat::from_rotation_y(-FRAC_PI_2 * d as f32)
}

pub(super) fn lagoon() -> Mesh {
    let mut m = Batch::default();
    let v = Vec3::new;
    // Shallow turquoise water by the board, deep water at the margins.
    let point = |i: usize, r: f32| {
        let (s, c) = (TAU * (i % 40) as f32 / 40.).sin_cos();
        v(r * s, -0.71, r * c)
    };
    for i in 0..40 {
        for (a, b, lo, hi) in [
            (0., 5.1, 0x0da9cc, 0x11bdc7),
            (5.1, 8.7, 0x11bdc7, 0x0a74b1),
            (8.7, 13., 0x0a74b1, 0x15418b),
            (13., 70., 0x15418b, 0x132462),
        ] {
            m.face(
                [point(i, a), point(i + 1, a), point(i + 1, b), point(i, b)],
                lo,
                hi,
            );
        }
    }
    // Small curved foam crests. Batch these into the water mesh.
    for i in 0..112 {
        let a = i as f32 * 2.4;
        let r = 5.1 + (i % 21) as f32 * 0.36;
        let p = v(r * a.sin(), -0.656 + 0.0002 * i as f32, r * a.cos());
        let wave = |j: i32| {
            let t = j as f32 * 0.5;
            p + v(t * (0.34 + 0.12 * a.sin()), 0., t * t * 0.062)
        };
        for j in -2..2 {
            let (a, b) = (wave(j), wave(j + 1));
            let d = Vec3::Z * 0.045;
            m.face([a, b, b + d, a + d], 0x49dcd9, 0x81f8ef);
        }
    }
    m.finish()
}

// Tilt the little tower into the map, so its tapered red and white
// stripes and lantern remain visible directly above the touch plane.
pub(super) fn lighthouse() -> Mesh {
    let mut m = Batch::default();
    let v = Vec3::new;
    let profile = [
        (0., 0.54, 0x26304e, 0x536385),
        (0.10, 0.51, 0xc4d6eb, WHITE),
        (0.28, 0.422, 0xcc1b49, CORAL),
        (0.48, 0.366, 0xd9eafb, WHITE),
        (0.67, 0.312, 0xc91d42, CORAL),
        (0.80, 0.288, 0x15183e, 0x34488c),
        (0.866, 0.432, 0xf99d03, 0xfff658),
        (1.166, 0.351, 0x201d50, 0x373360),
        (1.21, 0.433, 0xe81938, 0xff7948),
        (1.483, 0.036, 0, 0),
    ];
    for band in profile.windows(2) {
        let (h, r, lo, hi) = band[0];
        let (y, w, ..) = band[1];
        let point = |t: f32, r: f32, i: usize| {
            let (s, c) = (TAU * (i % 24) as f32 / 24.).sin_cos();
            v(
                s * r,
                t * 0.295 + c * r * 0.336,
                0.674 - t * 0.944 + c * r * 0.165,
            )
        };
        for i in 0..24 {
            let rim = if (3..=9).contains(&i) { lo } else { hi };
            m.face(
                [
                    point(h, r, i),
                    point(h, r, i + 1),
                    point(y, w, i + 1),
                    point(y, w, i),
                ],
                lo,
                rim,
            );
        }
    }
    m.finish()
}

pub(super) fn sailboat() -> Mesh {
    let mut m = Batch::default();
    let v = Vec3::new;
    // Bow, keel and gunwale. The forward edge of each sail sweeps out
    // into a curved surface, leaving a narrow gap alongside the mast.
    for i in 0..14 {
        let hull = |j: usize| {
            let x = j as f32 / 7. - 1.;
            v(0.764 * x, 0.105, 0.225 - 0.081 * x * x)
        };
        let (a, b) = (hull(i), hull(i + 1));
        let keel = |p: Vec3| v(p.x * 0.706, 0.074, p.z + 0.337);
        m.face([keel(a), keel(b), b, a], 0xb8123c, 0xff5249);
        let d = v(0., 0.036, -0.092);
        m.face([a, b, b + d, a + d], 0xffc48b, WHITE);
    }
    for k in [-1., 1.] {
        for j in 0..10 {
            let sail = |i: usize| {
                let f = i as f32 * 0.1;
                let h = if k < 0. { 0.857 } else { 0.656 };
                let a = v(0.049 * k, 0.159, 0.054 - f * h);
                let b = a + v(k * (1. - f) * (0.658 - 0.10 * f), 0.012, -0.068 * (1. - f));
                [a, (a + b) * 0.5 + Vec3::Y * (1. - f) * 0.16, b]
            };
            let (a, b) = (sail(j), sail(j + 1));
            let (lo, hi) = if k < 0. {
                (0x9fecff, WHITE)
            } else {
                (0xff8635, 0xffed44)
            };
            m.face([a[0], b[0], b[1], a[1]], lo, hi);
            m.face([a[2], b[2], b[1], a[1]], lo, hi);
        }
    }
    m.finish()
}

fn bay(b: &mut Brush, s: &BeaconState, t: f32, eco: bool, tip: Option<u8>) {
    let v = Vec3::new;
    let span = s.size as f32 * FLOOR_CELL;
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Lagoon, Vec3::ZERO, ID, Vec3::ONE, 0);
    for (y, sz, h, c) in [
        (-0.394, 0.76, 0.43, 0x16396d),
        (-0.18, 0.616, 0.133, 0xc17938),
        (-0.098, 0.51, 0.104, 0xffcd70),
        (-0.034, 0.223, 0.079, DEEP),
    ] {
        b.shape(Shape::Card, v(0., y, 0.), ID, v(span + sz, h, span + sz), c);
    }
    for i in 0..s.size * s.size {
        let p = cell(s.size, i as u8);
        let mirror = s.mirrors & (1 << i) != 0;
        let shade = if mirror {
            0x116598
        } else if (i / s.size + i % s.size).is_multiple_of(2) {
            0x07548f
        } else {
            0x104881
        };
        b.shape(
            Shape::Card,
            p - Vec3::Y * 0.066,
            ID,
            v(1.757, 0.132, 1.757),
            shade,
        );
        if tip == Some(i as u8) {
            b.shape(
                Shape::Card,
                p + Vec3::Y * 0.019,
                ID,
                v(1.758, 0.03, 1.758),
                GOLD,
            );
            b.shape(
                Shape::Card,
                p + Vec3::Y * 0.043,
                ID,
                v(1.498, 0.03, 1.498),
                DEEP,
            );
        } else if !eco && !mirror {
            let dx = 0.305 * (i as f32 * 6.996 + t * 0.47).sin();
            b.ball(p + v(dx, 0.016, 0.517), v(0.393, 0.021, 0.048), 0x2392b8);
            b.ball(
                p + v(dx + 0.29, 0.016, 0.427),
                v(0.202, 0.021, 0.044),
                0x1a82b7,
            );
        }
    }
    // Small palm islets stand clear of the board corners and beam exits.
    for n in 0..4 {
        let q = Quat::from_rotation_y(n as f32 * FRAC_PI_2);
        let d = span * 0.5 + 0.81;
        b.at(q * v(d, -0.54, d), q);
        b.ball(Vec3::ZERO, v(2.61, 0.283, 2.38), 0x81ffdf);
        b.ball(v(0., 0.12, 0.), v(2.21, 0.396, 1.96), 0xffc566);
        b.ball(v(-0.31, 0.329, -0.287), v(1.155, 0.326, 0.913), 0x148456);
        if !eco {
            b.limb(v(-0.06, 0.366, 0.), v(0.257, 0.82, 0.127), 0.146, 0xa64526);
            for j in 0..7 {
                let leaf = Quat::from_rotation_y(j as f32 * TAU / 7. + 0.07 * t.sin());
                b.shape(
                    Shape::Orb,
                    v(0.257, 0.79, 0.127) + leaf * Vec3::Z * 0.42,
                    leaf * Quat::from_rotation_x(0.24),
                    v(0.323, 0.163, 1.126),
                    if j % 2 == 0 { 0x5ace38 } else { 0x01a057 },
                );
            }
            b.ball(v(0.252, 0.944, 0.104), Vec3::splat(0.251), 0xb0ed4d);
        }
    }
}

fn mirror(b: &mut Brush, p: Vec3, slash: bool, eco: bool) {
    let v = Vec3::new;
    // Rotating the local +X axis by +45 degrees tips its right end north.
    b.at(
        p,
        Quat::from_rotation_y(if slash { FRAC_PI_4 } else { -FRAC_PI_4 }),
    );
    b.shape(
        Shape::Card,
        v(0., 0.113, 0.),
        ID,
        v(1.772, 0.132, 0.47),
        DEEP,
    );
    b.shape(
        Shape::Card,
        v(0., 0.184, 0.),
        ID,
        v(1.692, 0.072, 0.344),
        MINT,
    );
    b.cube(v(0., 0.229, -0.024), v(1.482, 0.026, 0.126), WHITE);
    for k in [-1., 1.] {
        let bolt = v(k * 0.85, 0.185, 0.);
        b.ball(bolt, v(0.32, 0.231, 0.32), DEEP);
        b.ball(bolt + Vec3::Y * 0.077, v(0.208, 0.142, 0.208), SKY);
        if !eco {
            b.shape(
                Shape::Box,
                v(0.425 * k, 0.249, 0.),
                Quat::from_rotation_y(0.491),
                v(0.084, 0.023, 0.394),
                WHITE,
            );
        }
    }
}

fn island(b: &mut Brush, p: Vec3, hit: bool) {
    let v = Vec3::new;
    b.at(p, ID);
    b.ball(
        v(0., 0.064, 0.),
        v(1.609, 0.113, 1.372),
        if hit { CORAL } else { 0x21a4bf },
    );
    for (x, z, r) in [
        (-0.296, 0.154, 0.65),
        (0.328, 0.091, 0.573),
        (0.018, -0.176, 0.886),
    ] {
        b.shape(
            Shape::Card,
            v(x, 0.108 + r * 0.157, z),
            Quat::from_rotation_y(r * 2.9),
            v(r, r * 0.349, r * 0.833),
            0x30345a,
        );
        b.shape(
            Shape::Card,
            v(x - 0.05, 0.126 + r * 0.34, z - 0.031),
            Quat::from_rotation_y(r * 2.88),
            v(r * 0.89, r * 0.25, r * 0.747),
            0x7c84a8,
        );
    }
    if hit {
        for k in [-1., 1.] {
            b.limb(
                v(k * 0.21, 0.587, -0.247),
                v(-k * 0.21, 0.587, 0.173),
                0.157,
                CORAL,
            );
        }
    }
}

fn buoy(b: &mut Brush, p: Vec3, lit: bool, t: f32) {
    let v = Vec3::new;
    b.at(p + Vec3::Y * (0.055 + 0.023 * t.sin()), ID);
    let lamp = if lit { 0x58ff93 } else { CORAL };
    b.ball(Vec3::ZERO, v(1.196, 0.074, 1.102), 0x248cb8);
    b.shape(
        Shape::Drum,
        v(0., 0.068, 0.),
        ID,
        v(0.968, 0.109, 0.968),
        DEEP,
    );
    b.shape(
        Shape::Drum,
        v(0., 0.125, 0.),
        ID,
        v(0.824, 0.12, 0.824),
        lamp,
    );
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * FRAC_PI_2 + FRAC_PI_4);
        b.shape(
            Shape::Box,
            q * v(0., 0.17, 0.298),
            q,
            v(0.116, 0.062, 0.193),
            WHITE,
        );
    }
    b.ball(v(0., 0.206, 0.), v(0.54, 0.246, 0.54), DEEP);
    b.ball(
        v(0., 0.283, 0.),
        Vec3::splat(0.39),
        if lit { GOLD } else { 0x68779c },
    );
    b.ball(v(-0.061, 0.447, -0.043), Vec3::splat(0.091), WHITE);
}

// A mirror may be visited from both sides. At that point alone, round
// both reflections so the two paths stay distinct from a four-way cross.
fn route(s: &BeaconState) -> Vec<Vec3> {
    let node = |i| cell(s.size, i).with_y(BEAM);
    let mut seen = 0_u32;
    let mut twice = 0_u32;
    for &i in &s.path {
        let bit = s.mirrors & (1 << i);
        twice |= seen & bit;
        seen |= bit;
    }
    let exit = s
        .exit
        .zip(s.path.last())
        .map(|(d, &i)| node(i) + heading(d) * Vec3::NEG_Z * (0.5 * FLOOR_CELL + 0.324));
    let mut route = Vec::with_capacity(s.path.len() + 1 + 10 * twice.count_ones() as usize);
    for (index, &i) in s.path.iter().enumerate() {
        let p = node(i);
        if twice & (1 << i) != 0
            && index > 0
            && let Some(next) = s.path.get(index + 1).copied().map(node).or(exit)
        {
            let a = (node(s.path[index - 1]) - p).normalize();
            let c = (next - p).normalize();
            let radius = 0.493;
            let center = p + (a + c) * radius;
            for j in 0..=5 {
                let (sin, cos) = (FRAC_PI_2 * j as f32 / 5.).sin_cos();
                route.push(center - (a * sin + c * cos) * radius);
            }
        } else {
            route.push(p);
        }
    }
    route.extend(exit);
    route
}

fn ray(b: &mut Brush, s: &BeaconState, t: f32, effects: bool) {
    let v = Vec3::new;
    let route = route(s);
    let length = route.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>();
    let mut pulse = if effects && length > 0. {
        (t * 1.59) % length
    } else {
        -1.
    };
    b.at(Vec3::ZERO, ID);
    for pair in route.windows(2) {
        let (a, c) = (pair[0], pair[1]);
        let delta = c - a;
        let span = delta.length();
        let q = Quat::from_rotation_y(-delta.z.atan2(delta.x));
        let overlap = if span < 0.5 { 0.28 } else { 1. };
        for (y, w, col) in [
            (-0.038, 0.286, 0xff8814),
            (0., 0.201, GOLD),
            (0.037, 0.084, WHITE),
        ] {
            b.shape(
                Shape::Box,
                (a + c) * 0.5 + Vec3::Y * y,
                q,
                v(span + w * overlap, 0.031, w),
                col,
            );
        }
        if pulse >= 0. && pulse < span {
            let p = a.lerp(c, pulse / span);
            b.ball(p + Vec3::Y * 0.062, Vec3::splat(0.218), WHITE);
        }
        pulse -= span;
    }
    if s.exit.is_some()
        && let Some(&end) = route.last()
    {
        b.ball(end, Vec3::splat(0.293), GOLD);
    }
    b.at(cell(s.size, s.source).with_y(BEAM), heading(s.dir));
    for k in [-1., 1.] {
        b.limb(v(k * 0.174, 0.11, -0.793), v(0., 0.11, -1.021), 0.119, GOLD);
    }
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.beacon_state() else {
        return;
    };
    let slot = g.store.slot();
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 * 0.054
    };
    let tip = s.target.filter(|_| g.session.assistance);
    bay(b, &s, t, slot.eco, tip);
    for i in 0..(s.size * s.size) as u8 {
        let p = cell(s.size, i);
        let bit = 1 << i;
        if s.mirrors & bit != 0 {
            mirror(b, p, s.slash & bit != 0, slot.eco);
        } else if s.rocks & bit != 0 {
            island(b, p, s.path.last() == Some(&i));
        } else if s.buoys & bit != 0 {
            buoy(b, p, s.lit & bit != 0, t + i as f32);
        }
    }
    ray(b, &s, t, !slot.calm && !slot.eco);
    let v = Vec3::new;
    b.at(cell(s.size, s.source), ID);
    b.ball(v(0., 0.171, 0.48), v(1.517, 0.16, 0.791), DEEP);
    b.ball(v(0., 0.242, 0.48), v(1.384, 0.151, 0.68), 0xffbb47);
    b.shape(
        Shape::Lighthouse,
        v(0., 0.27, 0.12),
        ID,
        Vec3::splat(0.956),
        0,
    );
    b.ball(v(0., 0.713, -0.052), Vec3::splat(0.367), GOLD);
    b.ball(v(-0.025, 0.812, -0.06), Vec3::splat(0.231), WHITE);
    b.at(cell(s.size, s.ship), ID);
    let arrival = s.path.last() == Some(&s.ship);
    let foam = if s.solved {
        0x57fa91
    } else if arrival {
        CORAL
    } else {
        MINT
    };
    b.ball(v(0., 0.059, 0.482), v(1.611, 0.094, 0.557), foam);
    b.at(
        cell(s.size, s.ship) + Vec3::Y * 0.339,
        Quat::from_rotation_y(0.065 * t.sin()),
    );
    b.shape(Shape::Sailboat, Vec3::ZERO, ID, Vec3::ONE, 0);
    b.cube(v(0., 0.143, -0.274), v(0.067, 0.083, 1.095), DEEP);
    for j in -1..=1 {
        b.ball(v(j as f32 * 0.291, 0.113, 0.368), Vec3::splat(0.106), WHITE);
    }
}
