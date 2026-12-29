//! Fruit travel on the same projection plane used by stroke detection.
//! Static trees, fences and distant hills share one coloured background.
use super::{Brush, Game, ID, INK, Screen, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use std::f32::consts::TAU;

const GOLD: u32 = 0xffd735;

fn tree(b: &mut Batch, side: f32) {
    let v = Vec3::new;
    let trunk = v(6.48 * side, 0.19, -2.36);
    b.face(
        [
            trunk - v(0.64, 0., 0.),
            trunk + v(0.64, 0., 0.),
            trunk + v(0.27, 6.2, 0.),
            trunk - v(0.27, 6.2, 0.),
        ],
        0x5b4862,
        0xb66e5b,
    );
    let limb = trunk + v(-side * 0.16, 3., 0.03);
    let end = limb + v(-side * 1.33, 1.67, 0.);
    b.face(
        [
            limb,
            limb + v(side * 0.35, 0., 0.),
            end + v(side * 0.14, 0., 0.),
            end,
        ],
        0x925447,
        0x9a6249,
    );
    for i in 0..8 {
        let a = TAU * i as f32 / 8.;
        let p = trunk
            + v(
                1.33 * a.cos(),
                6.05 + 1.89 * a.sin(),
                0.07 + i as f32 * 0.015,
            );
        b.oval(p, 1.137, 1.236, 0x129272);
        b.oval(
            p + v(-0.144, 0.396, 0.02),
            1.063,
            0.931,
            if i % 2 == 0 { 0x4bc758 } else { 0x66ce66 },
        );
    }
    for i in 0..7 {
        let a = TAU * i as f32 / 7.;
        let p = trunk
            + v(
                0.911 * a.cos(),
                6.069 + 1.071 * a.sin(),
                0.234 + 0.012 * i as f32,
            );
        b.oval(p, 1.025, 1.067, 0x279646);
        b.oval(
            p + v(-0.07, 0.24, 0.007),
            0.956,
            0.876,
            if i % 2 == 0 { 0x59b851 } else { 0x6cbf48 },
        );
    }
    for j in 0..14 {
        let a = j as f32 * 2.41;
        let r = if j < 10 { 1. } else { 0.54 };
        let p = trunk + v(r * 1.82 * a.cos(), 6.16 + r * 2.194 * a.sin(), 0.371);
        let src = p + v(0., 0.133, 0.);
        let leaf = src + v(0.263, 0.218, 0.);
        b.face(
            [src, src + v(0.03, 0.211, 0.), leaf, leaf],
            0x128148,
            0xb7e857,
        );
        b.face(
            [src, src + v(0.207, 0.025, 0.), leaf, leaf],
            0x147647,
            0x7ad235,
        );
        b.oval(p, 0.146, 0.162, 0xff8250);
        b.oval(p + v(-0.051, 0.072, 0.022), 0.042, 0.048, 0xffeb7a);
    }
}

pub(super) fn orchard() -> Mesh {
    let v = Vec3::new;
    let mut b = Batch::default();
    b.panel(v(0., 7., -7.), 150., 14., 0xffe9ac, 0x58beff);
    b.panel(v(0., 34., -7.), 150., 40., 0x58beff, 0x3580ce);
    b.oval(v(2.77, 8.9, -6.6), 1.626, 1.626, 0xffffb0);
    b.oval(v(2.77, 8.9, -6.57), 1.438, 1.438, 0xffffea);
    for i in -4..=4 {
        let x = i as f32 * 7.32;
        let p = v(x - 2.86, 7.49 + 0.72 * (x * 1.46).sin(), -6.12);
        b.oval(p, 2.37, 0.36, 0xe3f9ff);
        b.oval(p + v(-0.183, 0.29, 0.), 0.974, 0.78, 0xe3f9ff);
        b.oval(p + v(0.835, 0.176, 0.), 0.727, 0.573, 0xe3f9ff);
    }
    for j in -6..=6 {
        let x = j as f32 * 7.;
        b.oval(v(x, 0.67, -5.3), 6.4, 3.354 + 0.63 * x.sin(), 0x6bc9a9);
        b.oval(
            v(x - 2.4, 0.14, -4.8),
            5.8,
            3.317 + 0.33 * x.cos(),
            0x9ad581,
        );
    }
    b.panel(v(0., -19.08, -4.), 160., 42., 0x005e83, 0x8ecf54);
    // Two low fence rails leave a clear silhouette behind the entire arc.
    for y in [0.21, 1.04] {
        b.panel(v(0., y, -3.4), 90., 0.215, 0xdbae80, 0xffe6b9);
    }
    for i in -18..=18 {
        let p = v(i as f32 * 0.891, 0.64, -3.19);
        b.panel(p, 0.391, 1.495, 0xd79860, 0xffefc9);
        let tip = p + Vec3::Y * 0.929;
        b.face(
            [
                p + v(-0.1955, 0.7475, 0.),
                p + v(0.1955, 0.7475, 0.),
                tip,
                tip,
            ],
            0xffefc9,
            0xfffdeb,
        );
    }
    for k in [-1., 1.] {
        tree(&mut b, k)
    }
    for i in -16..=16 {
        let x = i as f32;
        let y = -0.64 + 0.56 * (x.abs() / 3.).min(1.) + 0.151 * x.sin();
        b.oval(v(x, y, -1.62), 0.713, 0.754, 0x158865);
        b.oval(v(x - 0.192, y + 0.116, -1.52), 0.678, 0.499, 0x3cb756);
        let p = v(x + 0.085, y + 0.081, -1.46);
        for j in 0..5 {
            let a = j as f32 * TAU / 5.;
            b.oval(
                p + v(0.088 * a.sin(), 0.088 * a.cos(), 0.),
                0.079,
                0.082,
                WHITE,
            );
        }
        b.oval(p + Vec3::Z * 0.02, 0.081, 0.081, 0xff9f1f);
    }
    b.finish()
}

fn stem(b: &mut Batch, y: f32) {
    let v = Vec3::new;
    let base = v(0., y, 0.182);
    let tip = base + v(0.168, 0.505, 0.);
    b.face(
        [
            base - v(0.084, 0., 0.),
            base + v(0.084, 0., 0.),
            tip + v(0.063, 0., 0.),
            tip - v(0.063, 0., 0.),
        ],
        0x412630,
        0x855027,
    );
    let p = base + v(0.066, 0.252, 0.051);
    let end = p + v(0.633, 0.22, 0.);
    for (side, tint) in [(1., 0x9ae322), (-1., 0x008746)] {
        let q = p + v(0.306 - side * 0.07, 0.111 + side * 0.29, 0.016);
        b.face([p, q, end, end], 0x006637, tint);
    }
}

// Lathed fruit with a slightly lobed peel, shaded across the rings.
// A separate, tapered profile makes the pear recognisable at a glance.
fn fruit(rings: &[(f32, f32, u32, u32)], leaf: f32, pear: bool) -> Mesh {
    let mut m = Batch::default();
    let point = |i: usize, (y, r, _, _): (f32, f32, u32, u32)| {
        let a = (i % 24) as f32 * TAU / 24.;
        let bend = if pear { 0.126 * y.max(0.) } else { 0. };
        Vec3::new(
            a.sin() * r + bend,
            y + 0.059 * r * (a * 5.).cos(),
            a.cos() * r * 0.816,
        )
    };
    for i in 0..24 {
        let bright = !(5..=18).contains(&i);
        for pair in rings.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            m.face(
                [point(i, a), point(i + 1, a), point(i + 1, b), point(i, b)],
                if bright { a.2 } else { a.3 },
                if bright { b.2 } else { b.3 },
            );
        }
    }
    stem(&mut m, leaf);
    let glare = if pear {
        Vec3::new(-0.379, -0.012, 0.62)
    } else {
        Vec3::new(-0.424, 0.353, 0.654)
    };
    m.oval(glare, 0.119, 0.169, 0xfff4ca);
    m.oval(glare + Vec3::new(-0.152, -0.199, 0.), 0.058, 0.064, WHITE);
    m.finish()
}

pub(super) fn apple() -> Mesh {
    fruit(
        &[
            (-0.759, 0., 0xa51744, 0x740e2e),
            (-0.874, 0.404, 0xbc1336, 0x970f33),
            (-0.618, 0.745, 0xe6182c, 0xa80734),
            (-0.229, 0.922, 0xfd1934, 0xcc0f30),
            (0.169, 0.964, 0xff3331, 0xd91b32),
            (0.537, 0.856, 0xff5741, 0xea172c),
            (0.781, 0.51, 0xff7762, 0xff3547),
            (0.632, 0., 0xdc1835, 0xdb1035),
        ],
        0.607,
        false,
    )
}

pub(super) fn pear() -> Mesh {
    fruit(
        &[
            (-0.899, 0., 0x688320, 0x155934),
            (-0.862, 0.369, 0x9eb717, 0x278337),
            (-0.661, 0.724, 0xcbd904, 0x56990a),
            (-0.284, 0.913, 0xffe22b, 0x78ba00),
            (0.041, 0.783, 0xe3ed19, 0x6eb914),
            (0.404, 0.488, 0xaee616, 0x469f15),
            (0.793, 0.341, 0xc6f541, 0x439e12),
            (0.939, 0., 0x8ed236, 0x2c9736),
        ],
        0.779,
        true,
    )
}

pub(super) fn cone() -> Mesh {
    let v = Vec3::new;
    let mut m = Batch::default();
    m.oval(v(0., 0., -0.114), 0.728, 1.012, 0x512a33);
    for i in 0..6 {
        let y = -0.778 + i as f32 * 0.31;
        let width = 0.699 - 0.511 * y * y;
        for j in 0..8 {
            let a = (j as f32 + 0.5 * (i % 2) as f32) * TAU / 8.;
            let point = |dx: f32, dy: f32, dr: f32| {
                let r = width + dr;
                v(r * (a + dx).sin(), y + dy, r * (a + dx).cos())
            };
            let low = point(0., -0.227, 0.113);
            let high = point(0., 0.271, 0.037);
            let left = point(-0.403, 0., 0.173);
            let right = point(0.403, 0., 0.173);
            let mid = point(0., 0.072, 0.246);
            m.face([low, left, mid, mid], 0x612d28, 0xcb6a2a);
            m.face([low, right, mid, mid], 0x4c2231, 0xac582c);
            m.face([left, right, high, high], 0xfeb067, 0x823228);
        }
    }
    m.finish()
}

fn stroke(b: &mut Brush, g: &Game) {
    let eye = crate::floor::View::fruit(g.area).camera.translation;
    let mut last = None;
    b.at(Vec3::ZERO, ID);
    for (i, [x, y]) in crate::control::fruit_trace(g).enumerate() {
        // Lift the ribbon in front of the fruit without displacing the
        // projected contact point, even on asymmetrical foldable displays.
        let p = eye.lerp(Vec3::new(x, y, 0.), 1. - 0.856 / eye.z);
        let radius = 0.10 + i as f32 * 0.009;
        if let Some(prev) = last {
            b.limb(prev, p, radius, 0x21edff);
            b.limb(
                prev + Vec3::Z * 0.055,
                p + Vec3::Z * 0.055,
                radius * 0.65,
                WHITE,
            );
        }
        b.ball(p, Vec3::splat(radius), WHITE);
        last = Some(p);
    }
}

// A still demonstration belongs only to the waiting screen. It never
// changes the first wave, and the direction cue sits behind the props.
fn example(b: &mut Brush, variant: u8) {
    let v = Vec3::new;
    let (left, right) = match variant {
        0 => {
            b.shape(
                Shape::Apple,
                v(0., 4.29, 0.),
                Quat::from_rotation_z(-0.13),
                Vec3::splat(1.23),
                0,
            );
            (-2.46, 2.58)
        }
        1 => {
            b.shape(
                Shape::Apple,
                v(-1.273, 4.35, 0.),
                Quat::from_rotation_z(0.18),
                Vec3::splat(0.957),
                0,
            );
            b.shape(
                Shape::Pear,
                v(1.201, 4.38, 0.),
                Quat::from_rotation_z(-0.24),
                Vec3::splat(1.007),
                0,
            );
            (-3.01, 3.07)
        }
        _ => {
            b.shape(
                Shape::Apple,
                v(-2.244, 4.37, 0.),
                Quat::from_rotation_z(0.16),
                Vec3::splat(0.776),
                0,
            );
            b.shape(
                Shape::Pear,
                v(-0.353, 4.337, 0.),
                Quat::from_rotation_z(-0.26),
                Vec3::splat(0.812),
                0,
            );
            b.shape(
                Shape::PineCone,
                v(2.60, 4.48, 0.),
                Quat::from_rotation_z(-0.133),
                Vec3::splat(0.796),
                0,
            );
            let badge = v(2.60, 3.276, 0.);
            b.ball(badge, v(0.862, 0.862, 0.152), INK);
            b.ball(badge + Vec3::Z * 0.067, v(0.778, 0.778, 0.168), 0xff1547);
            for k in [-1., 1.] {
                b.limb(
                    badge + v(-0.179, k * 0.179, 0.18),
                    badge + v(0.179, -k * 0.179, 0.18),
                    0.134,
                    WHITE,
                );
            }
            (-3.57, 1.181)
        }
    };
    let curve = |u: f32| {
        v(
            left + (right - left) * u,
            4.14 + 0.53 * (2. * u - 1.).powi(2),
            -0.39,
        )
    };
    let origin = curve(0.);
    for (d, z, tint) in [
        (0.476, 0., INK),
        (0.39, 0.084, WHITE),
        (0.226, 0.16, 0x0886b6),
    ] {
        b.ball(origin + Vec3::Z * z, v(d, d, 0.14), tint);
    }
    for i in 1..16 {
        let p = curve(i as f32 / 16.);
        b.ball(p, v(0.182, 0.182, 0.129), INK);
        b.ball(p + Vec3::Z * 0.074, Vec3::splat(0.113), WHITE);
    }
    for (z, w, tint) in [(0., 0.252, INK), (0.116, 0.152, WHITE)] {
        let tip = curve(1.) + Vec3::Z * z;
        for dy in [-1., 1.] {
            let tail = tip + Quat::from_rotation_z(0.316) * v(-0.398, 0.346 * dy, 0.);
            b.limb(tip, tail, w, tint);
        }
    }
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.fruit_state() else {
        return;
    };
    let slot = g.store.slot();
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Orchard, Vec3::ZERO, ID, Vec3::ONE, 0);
    if g.session.tick == 0
        && (g.screen == Screen::Ready
            || (matches!(g.screen, Screen::Pause | Screen::Abandon) && g.resume == Screen::Ready))
    {
        example(b, g.session.variant);
        return;
    }
    for f in s.fruits.iter().flatten() {
        let p = Vec3::new(f.x, f.y, 0.);
        let shape = match f.kind {
            0 => Shape::Apple,
            1 => Shape::Pear,
            _ => Shape::PineCone,
        };
        let tilt = if slot.calm {
            0.
        } else {
            (f.phase * TAU - 0.6).sin() * 0.33
        };
        let u = if f.picked { f.pop } else { 0. };
        let scale = f.radius * (1. - u * u).max(0.01);
        b.shape(shape, p, Quat::from_rotation_z(tilt), Vec3::splat(scale), 0);
        if f.picked && !slot.calm {
            let c = match f.kind {
                0 => 0xff5545,
                1 => GOLD,
                _ => 0xffac5c,
            };
            let n = if slot.eco { 5 } else { 9 };
            for i in 0..n {
                let a = i as f32 * TAU / n as f32;
                let ray = Vec3::new(a.cos(), a.sin(), 0.21);
                let start = p + ray * (0.508 + 0.618 * u);
                b.limb(
                    start,
                    start + ray * (0.331 * (1. - u)),
                    0.121 * (1. - u),
                    if i % 3 == 0 { WHITE } else { c },
                );
            }
        }
    }
    if !slot.calm {
        stroke(b, g);
    }
}
