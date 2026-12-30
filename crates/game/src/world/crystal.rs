//! A cut-glass court viewed along -Y. Every visible collision surface
//! is measured in the same XZ plane as the simulation.
use super::{Brush, Game, ID, MINT, Screen, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use rules::{CrystalBlock, CrystalState};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const DARK: u32 = 0x0c0930;
const PINK: u32 = 0xff276b;
const GOLD: u32 = 0xffd735;
const SKY: u32 = 0x76dfff;
const VIOLET: u32 = 0x9d6dff;
const EDGE: f32 = 4.;
const BAT_DEPTH: f32 = 0.36;
const ARMOUR: u8 = 4;
pub(super) const COLORS: u8 = ARMOUR + 1;

fn pos([x, z]: [f32; 2]) -> Vec3 {
    Vec3::new(x, 0.2, z)
}

// Eight girdle facets, split highlights on the crown and a bevelled
// table. Vertex colours stay legible on the small menu card too.
pub(super) fn gem(paint: u8) -> Mesh {
    let mut m = Batch::default();
    let v = Vec3::new;
    let [base, shadow, mid, light, shine] = match paint {
        0 => [0x01419e, 0x0262db, 0x00c8ff, 0x4ff6ff, 0xecffff],
        1 => [0x900a68, 0xde0959, 0xff257b, 0xff73b7, 0xffedf9],
        2 => [0x3e149e, 0x652bea, 0xaa4cff, 0xe29cff, 0xffedfc],
        3 => [0x006073, 0x008b80, 0x00e59d, 0x70ffc0, 0xecfff2],
        _ => [0xb84200, 0xf47606, 0xffbf05, 0xffed47, 0xffffe3],
    };
    let perimeter = [
        (-0.32, -0.5),
        (0.32, -0.5),
        (0.5, -0.25),
        (0.5, 0.25),
        (0.32, 0.5),
        (-0.32, 0.5),
        (-0.5, 0.25),
        (-0.5, -0.25),
    ];
    let point = |i: usize, h: f32, scale: f32| {
        let (x, z) = perimeter[i % 8];
        v(x * scale, h, z * scale)
    };
    let center = v(-0.028, 0.436, -0.027);
    for i in 0..8 {
        let left = point(i, 0.202, 1.);
        let right = point(i + 1, 0.202, 1.);
        let a = point(i, 0.389, 0.556);
        let b = point(i + 1, 0.389, 0.556);
        let lip = if i == 0 || i == 7 { shine } else { light };
        let rim = [light, mid, shadow, base, shadow, mid, light, shine][i];
        m.face(
            [point(i, 0.05, 0.93), point(i + 1, 0.05, 0.93), right, left],
            base,
            shadow,
        );
        m.face(
            [left, right, b, b],
            rim,
            if i.is_multiple_of(2) { light } else { shadow },
        );
        m.face(
            [a, b, left, left],
            if i.is_multiple_of(2) { mid } else { light },
            lip,
        );
        m.face(
            [a, b, center, center],
            if i < 2 { shine } else { light },
            mid,
        );
        let offset = (a - left) * 0.071 + Vec3::Y * 0.005;
        m.face([left, right, right + offset, left + offset], mid, lip);
    }
    // A white four-point glint on the corner facet.
    let point = |i: usize| {
        let (s, c) = (i as f32 * TAU / 8.).sin_cos();
        let r = if i.is_multiple_of(2) { 0.158 } else { 0.041 };
        v(-0.268 + s * r * 0.625, 0.451, -0.192 + c * r)
    };
    let p = v(-0.268, 0.451, -0.192);
    for i in 0..8 {
        m.face([point(i), point(i + 1), p, p], shine, WHITE);
    }
    m.finish()
}

// Crystalline cave walls outside the rail. The court and large facets are
// static, so they can all share a single prebuilt vertex-colour mesh.
pub(super) fn cavern() -> Mesh {
    let mut m = Batch::default();
    let v = Vec3::new;
    let p = v(0., -0.451, 0.);
    for i in 0..36 {
        let pt = |j: usize, r: f32| {
            let (s, c) = ((j % 36) as f32 * TAU / 36.).sin_cos();
            p + v(s * r, 0., c * r)
        };
        m.face([pt(i, 12.), pt(i + 1, 12.), p, p], 0x140d4c, 0x7526ae);
        m.face(
            [pt(i, 12.), pt(i + 1, 12.), pt(i + 1, 70.), pt(i, 70.)],
            0x140d4c,
            DARK,
        );
    }
    // Amethyst and blue fluorite clusters point towards the playing area.
    for edge in 0..4 {
        let turn = Quat::from_rotation_y(edge as f32 * FRAC_PI_2);
        for i in -7..=7 {
            let a = i as f32 * 6.214 + edge as f32 * 1.629;
            let width = 0.515 + 0.174 * (a * 1.955).sin();
            let base = turn * v(i as f32 * 0.85, -0.378, 8.22 + 0.06 * i as f32);
            // Taper each shaft into the dark outer cave instead of leaving
            // a row of cut ends at the wider edges of a landscape screen.
            let foot = turn * v(i as f32 * 1.263, -0.524, 12.874);
            let tip = turn
                * v(
                    i as f32 * 0.744 + 0.445 * (a * 3.).sin(),
                    0.03 + 0.24 * (a * 1.79).sin(),
                    5.371 + 0.764 * (a * 3.441).cos(),
                );
            let shoulder = tip.lerp(base, 0.235);
            let [shade, colour, light] = match (i + 9 + edge) % 3 {
                0 => [0x19105b, 0x6338cb, 0xb878ff],
                1 => [0x121755, 0x2353c3, 0x22d7ee],
                _ => [0x241168, 0x8f2cb9, 0xeb8cf9],
            };
            let line = |j: f32| turn * v(width * j, 0.235 * (1. - j.abs()), 0.);
            for (j, k, c) in [
                (-1., -0.35, light),
                (-0.35, 0.51, colour),
                (0.51, 1., shade),
            ] {
                let (a, b) = (line(j), line(k));
                m.face([foot + a, foot + b, base + b, base + a], 0x140d4c, shade);
                m.face([base + a, base + b, shoulder + b, shoulder + a], shade, c);
                m.face([shoulder + a, shoulder + b, tip, tip], c, light);
            }
        }
    }
    // No sparkling decoration under the moving ball. The central cut
    // diamond motif is deliberately much darker than any playable gem.
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
        let a = q * v(-4.06, -0.007, 4.06);
        let b = q * v(4.06, -0.007, 4.06);
        let center = v(0., -0.007, 0.);
        m.face([a, b, center, center], 0x291257, 0x120d3c);
        let corner = |r: f32| q * v(0., 0.008, r);
        let side = |r: f32| q * v(r, 0.008, 0.);
        for r in [0.91, 1.044] {
            m.face(
                [corner(r), side(r), side(r - 0.033), corner(r - 0.033)],
                0x29205e,
                0x29205e,
            );
        }
    }
    m.finish()
}

fn rails(b: &mut Brush, s: &CrystalState, eco: bool, t: f32) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Cavern, Vec3::ZERO, ID, Vec3::ONE, 0);
    b.shape(
        Shape::Card,
        v(0., -0.242, 0.),
        ID,
        v(9.036, 0.381, 9.036),
        DARK,
    );
    for edge in 0..4 {
        // Local +Z is the edge facing outwards on each side.
        let turn = Quat::from_rotation_y(edge as f32 * FRAC_PI_2);
        b.at(Vec3::ZERO, turn);
        let bottom = edge == 0;
        let tint = if bottom { PINK } else { MINT };
        let h = if bottom { 0.045 } else { 0.207 };
        b.shape(
            Shape::Card,
            v(0., h * 0.53, 4.182),
            ID,
            v(8.185, h + 0.053, 0.364),
            0x403698,
        );
        b.cube(v(0., h + 0.027, 4.162), v(8.248, 0.049, 0.233), DARK);
        b.cube(v(0., h + 0.063, 4.073), v(8.246, 0.033, 0.14), tint);
        for i in -3..=3 {
            let x = i as f32 * 1.12;
            let spark = if eco {
                0.
            } else {
                (0.5 + 0.5 * (t + i as f32 * 1.403).cos()).powi(4)
            };
            b.shape(
                Shape::Card,
                v(x, h + 0.041, 4.311),
                ID,
                v(1.079, 0.092, 0.162),
                0x7061cc,
            );
            if !eco {
                b.cube(
                    v(x, h + 0.108, 4.305),
                    v(0.315 + 0.387 * spark, 0.033, 0.042),
                    if spark > 0.55 { WHITE } else { VIOLET },
                );
            }
        }
        let p = v(4.176, 0.16, 4.176);
        b.shape(Shape::Card, p, ID, v(0.55, 0.337, 0.55), DARK);
        b.shape(
            Shape::Card,
            p + Vec3::Y * 0.188,
            Quat::from_rotation_y(FRAC_PI_4),
            v(0.33, 0.101, 0.33),
            VIOLET,
        );
        b.ball(p + Vec3::Y * 0.242, v(0.162, 0.103, 0.162), WHITE);
    }
    b.at(Vec3::ZERO, ID);
    // The dotted catching line is open on both ends, unlike a solid wall.
    for i in -9..=9 {
        let x = i as f32 * 0.412;
        b.cube(v(x, 0.03, s.paddle_z), v(0.177, 0.02, 0.051), 0x625199);
    }
}

fn bumper(b: &mut Brush, block: CrystalBlock, active: bool) {
    let v = Vec3::new;
    let k = block.x.signum();
    let p = v(block.x, 0., block.z);
    let (w, d) = (block.width, block.depth);
    b.at(p, ID);
    b.shape(Shape::Card, v(0., 0.118, 0.), ID, v(w, 0.218, d), 0x5663a1);
    b.shape(
        Shape::Card,
        v(0., 0.246, 0.),
        ID,
        v(w - 0.052, 0.151, d - 0.074),
        if active { GOLD } else { 0xb4def9 },
    );
    b.shape(
        Shape::Card,
        v(0., 0.327, 0.),
        ID,
        v(w - 0.156, 0.077, d - 0.206),
        0x261951,
    );
    for x in [-0.111, 0.113] {
        for z in [-1., 1.] {
            let a = v((x - 0.093) * k, 0.392, 0.);
            let c = v((x + 0.073) * k, 0.392, z * 0.253);
            b.limb(a, c, 0.108, if active { WHITE } else { MINT });
        }
    }
}

fn block(b: &mut Brush, s: &CrystalState, i: usize, c: CrystalBlock) {
    let v = Vec3::new;
    if c.hp == 3 {
        let active = s.feedback == 3 && s.last_hit.is_some_and(|p| p[0] * c.x > 0.);
        bumper(b, c, active);
        return;
    }
    b.at(v(c.x, 0., c.z), ID);
    // The backing plate fills the rectangular collision footprint. The
    // facets above it are clipped without hiding the physical corners.
    b.shape(
        Shape::Card,
        v(0., 0.076, 0.),
        ID,
        v(c.width, 0.15, c.depth),
        if c.hp == 2 { 0xff8414 } else { 0x48228c },
    );
    let color = if c.hp == 2 {
        ARMOUR
    } else {
        let cols = s.total / 2;
        ((i % cols + 2 * (i / cols)) % 4) as u8
    };
    b.shape(
        Shape::Gem(color),
        Vec3::ZERO,
        ID,
        v(c.width, 1., c.depth),
        0,
    );
    if c.hp == 2 {
        // Two inset studs remain clearly countable without colour cues.
        for x in [-0.137, 0.137] {
            let q = Quat::from_rotation_y(FRAC_PI_4);
            b.shape(
                Shape::Card,
                v(x, 0.443, 0.),
                q,
                v(0.184, 0.074, 0.184),
                0x8a301c,
            );
            b.shape(
                Shape::Card,
                v(x, 0.485, 0.),
                q,
                v(0.108, 0.036, 0.108),
                WHITE,
            );
        }
    }
}

fn paddle(b: &mut Brush, s: &CrystalState, player: u32) {
    let v = Vec3::new;
    let w = s.width;
    b.at(pos([s.paddle, s.paddle_z]), ID);
    let rim = match s.feedback {
        4 => GOLD,
        -1 => PINK,
        _ => MINT,
    };
    b.shape(
        Shape::Card,
        v(0., -0.107, 0.),
        ID,
        v(w, 0.181, BAT_DEPTH),
        0x493593,
    );
    b.shape(Shape::Card, v(0., 0., 0.), ID, v(w, 0.165, BAT_DEPTH), rim);
    b.shape(
        Shape::Card,
        v(0., 0.102, 0.015),
        ID,
        v(w - 0.199, 0.064, 0.241),
        DARK,
    );
    b.cube(v(0., 0.129, -0.124), v(w - 0.207, 0.043, 0.052), WHITE);
    b.shape(
        Shape::Card,
        v(0., 0.151, 0.021),
        ID,
        v(w - 0.493, 0.059, 0.153),
        player,
    );
    for k in [-1., 1.] {
        b.cube(
            v(k * (w * 0.5 - 0.204), 0.161, 0.014),
            v(0.079, 0.039, 0.192),
            WHITE,
        );
    }
    b.shape(
        Shape::Card,
        v(0., 0.194, 0.),
        Quat::from_rotation_y(FRAC_PI_4),
        v(0.226, 0.047, 0.226),
        DARK,
    );
    b.shape(
        Shape::Card,
        v(0., 0.224, 0.),
        Quat::from_rotation_y(FRAC_PI_4),
        v(0.146, 0.036, 0.146),
        WHITE,
    );
}

fn cue(b: &mut Brush, s: &CrystalState, ready: bool, help: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    let x = f32::from(s.target) * 0.08 - EDGE;
    if ready {
        // The unobstructed serve points downwards. Show its direction
        // before play starts, leaving the controls and ball uncovered.
        let start = pos(s.ball);
        let end = pos([x, s.paddle_z - BAT_DEPTH * 0.5 - s.radius]);
        for i in 1..10 {
            let u = i as f32 * 0.1;
            b.ball(start.lerp(end, u), Vec3::splat(0.081 + u * 0.058), SKY);
        }
        let d = (end - start).normalize_or_zero();
        for k in [-1., 1.] {
            b.limb(
                end,
                end - Quat::from_rotation_y(k * 0.726) * d * 0.327,
                0.106,
                WHITE,
            );
        }
    }
    if help && s.velocity[1] > 0. {
        let tint = if (s.paddle - x).abs() <= s.width * 0.5 + s.radius {
            0x53ff96
        } else {
            GOLD
        };
        let p = v(x, 0.178, s.paddle_z + 0.331);
        for k in [-1., 1.] {
            b.limb(p, p + v(k * 0.196, 0., 0.206), 0.117, tint);
        }
        b.ball(p + v(0., 0., 0.287), Vec3::splat(0.098), tint);
    }
}

fn ball(b: &mut Brush, s: &CrystalState, effects: bool) {
    b.at(Vec3::ZERO, ID);
    let v = Vec3::new;
    let p = pos(s.ball);
    let r = s.radius;
    let speed = Vec3::new(s.velocity[0], 0., s.velocity[1]);
    if effects && speed.length_squared() > 0. {
        // End the wake at the most recent bounce. This keeps it out of
        // blocks, rails and the paddle on the first frame after impact.
        let span = s.last_hit.map_or(0.712, |h| p.distance(pos(h)).min(0.712));
        let dir = speed.normalize();
        for i in 1..=4 {
            let u = i as f32 * 0.25;
            let d = (1. - u * 0.827) * r;
            b.ball(
                p - dir * span * u - Vec3::Y * 0.087,
                v(d * 1.64, d * 0.81, d * 1.64),
                if i < 3 { GOLD } else { 0xff795b },
            );
        }
    }
    let accent = if s.respawning { SKY } else { GOLD };
    b.ball(p - v(0., 0.163, 0.), v(2.71 * r, 0.039, 2.71 * r), DARK);
    b.ball(p, Vec3::splat(2. * r), accent);
    b.ball(p + v(-0.016, 0.087, -0.021), Vec3::splat(1.512 * r), WHITE);
    if s.respawning {
        for i in 0..4 {
            let q = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
            b.shape(
                Shape::Box,
                p + q * Vec3::Z * 0.43,
                q,
                v(0.095, 0.057, 0.207),
                MINT,
            );
        }
    }
}

fn burst(b: &mut Brush, s: &CrystalState) {
    let Some(hit) = s.last_hit else { return };
    let v = Vec3::new;
    b.at(pos(hit), ID);
    let f = s.flash;
    if s.feedback < 0 {
        for k in [-1., 1.] {
            b.limb(
                v(k * 0.23, 0.13, -0.23),
                v(-k * 0.23, 0.13, 0.23),
                0.176 * f,
                PINK,
            );
        }
        return;
    }
    let n: usize = if s.feedback == 1 { 11 } else { 7 };
    for i in 0..n {
        let tint = if s.feedback == 1 {
            [MINT, WHITE, PINK, VIOLET][i % 4]
        } else if i.is_multiple_of(2) {
            GOLD
        } else {
            WHITE
        };
        let q = Quat::from_rotation_y(TAU * (i as f32 + 0.233) / n as f32);
        let strength = if s.feedback == 1 { 0.87 } else { 0.465 };
        let p = q * v(0., 0.225 + 0.322 * f * (1. - f), 0.24 + strength * (1. - f));
        b.shape(
            Shape::Card,
            p,
            q * Quat::from_rotation_y(f * 1.3),
            v(0.107, 0.092, 0.257) * f,
            tint,
        );
    }
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.crystal_state() else {
        return;
    };
    let slot = g.store.slot();
    let effects = !slot.eco && !slot.calm;
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 * 0.053
    };
    let ready = g.session.tick == 0
        && (g.screen == Screen::Ready
            || (matches!(g.screen, Screen::Pause | Screen::Abandon) && g.resume == Screen::Ready));
    rails(b, &s, !effects, t);
    for (i, c) in s.blocks.iter().enumerate() {
        if let Some(c) = *c {
            block(b, &s, i, c);
        }
    }
    cue(b, &s, ready, g.session.assistance);
    paddle(b, &s, slot.look.player_color());
    if effects || s.feedback < 0 {
        burst(b, &s);
    }
    ball(b, &s, effects && !ready);
}
