//! Front elevation of the lagoon. Moving parts use the same z = 0 plane
//! as picking. The gradient, sunbeams and distant reef are one mesh.
use super::{Brush, FRAC_PI_2, Game, ID, INK, MINT, Shape, WHITE, color};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use rules::TreasureState;
use std::f32::consts::TAU;

const GOLD: u32 = 0xffd735;
const LEMON: u32 = 0xffeb00;
const CORAL: u32 = 0xff445d;
const GREEN: u32 = 0x45ffa2;
const DARK: u32 = 0x162859;
const REACH: f32 = 3.6;

pub(super) fn mesh() -> Mesh {
    let v = Vec3::new;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut tri = |points: [Vec3; 3], tints: [u32; 3]| {
        positions.extend(points.map(|p| p.to_array()));
        colors.extend(tints.map(|c| color(c).to_linear().to_f32_array()));
    };
    let bands = [
        (-50., 0x161844),
        (-1.4, 0x222770),
        (1.7, 0x124c98),
        (5.4, 0x009ab7),
        (7., 0x40e8de),
        (7.01, 0xffedab),
        (9.6, 0x6edfff),
        (15., 0x3889ec),
        (56., 0x102d86),
    ];
    for pair in bands.windows(2) {
        let (lo, a) = pair[0];
        let (hi, b) = pair[1];
        let p = v(-74., lo, -1.45);
        let q = v(74., lo, -1.45);
        let r = v(74., hi, -1.45);
        let s = v(-74., hi, -1.45);
        tri([p, q, r], [a, a, b]);
        tri([p, r, s], [a, b, b]);
    }
    for i in -12..12 {
        let x = 2.35 * i as f32;
        let w = 0.78 + 0.49 * (x * 13.).sin();
        let p = v(x, 6.96, -1.41);
        let q = p + Vec3::X * w;
        let r = v(x - 2.24, 0.6, -1.41);
        let s = r - Vec3::X * w * 1.65;
        tri([p, s, r], [0x6de6db, 0x193b8b, 0x193b8b]);
        tri([p, r, q], [0x6de6db, 0x193b8b, 0x6de6db]);
    }
    for i in -42..42 {
        let x = i as f32 * 0.81;
        let h = 0.93 + 0.4 * (x * 7.).sin() + 0.45 * (x * 1.6).cos();
        let a = v(x, -1.5, -1.22);
        let b = v(x + 0.23, h, -1.19);
        let c = v(x + 0.85, h - 0.25, -1.21);
        let d = v(x + 1.24, -1.5, -1.22);
        tri([a, c, b], [0x262766, 0x1f5290, 0x206297]);
        tri([a, d, c], [0x262766, 0x262766, 0x1f5290]);
        let p = v(x, -0.29 + 0.09 * (x * 5.).sin(), -0.79);
        let q = v(x + 0.81, -0.29 + 0.09 * ((x + 0.81) * 5.).sin(), -0.79);
        let r = v(x, -2., -0.79);
        let s = r + Vec3::X * 0.81;
        tri([p, r, q], [0xc48d81, 0x4b376a, 0xc48d81]);
        tri([q, r, s], [0xc48d81, 0x4b376a, 0x4b376a]);
    }
    let normals = vec![[0., 0., 1.]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn sea(b: &mut Brush, s: &TreasureState, time: f32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Sea, Vec3::ZERO, ID, Vec3::ONE, 0);
    b.cube(v(0., 6.94, -0.49), v(95., 0.084, 0.06), MINT);
    for i in -7..=7 {
        let x = i as f32 * 1.5;
        let phase = x * 2.3 + time * 1.9;
        b.ball(
            v(x + 0.19 * phase.sin(), 6.96, -0.25),
            v(1.44, 0.081 + 0.035 * phase.cos(), 0.12),
            WHITE,
        );
    }
    for side in [-1., 1.] {
        let tint = if side > 0. { 0x00c8a1 } else { 0xf06486 };
        let base = v(side * 3.93, -0.37, -0.41);
        for i in 0..3 {
            let a = i as f32 - 1.;
            let top = base + v(a * 0.43, 1.39 - 0.44 * a + 0.23 * (a * 6.3).cos(), 0.);
            b.limb(base, top, 0.17, tint);
            let mid = base.lerp(top, 0.55);
            b.limb(mid, mid + v(0.31, 0.33, 0.), 0.11, tint);
        }
        for j in 0..if eco { 2 } else { 5 } {
            let x = 1.53 * j as f32;
            let p = base + v(side * x, 0.21, 0.);
            b.ball(p, v(1.35, 0.67 + x.sin() * 0.5, 0.81), 0x755788);
            b.ball(p + v(-0.41, 0.23, 0.2), v(0.66, 0.35, 0.51), 0xc39199);
        }
        if eco {
            continue;
        }
        for i in 0..3 {
            let k = i as f32;
            let p = v(
                side * (4.85 + 1.22 * k + 0.47 * (time * 0.71 + k).sin()),
                3.52 + 1.35 * (k + side).cos() + 0.18 * time.sin(),
                -0.84,
            );
            let fish = if i == 1 { 0x479fca } else { 0x66e6da };
            b.ball(p, v(0.76, 0.37, 0.25), fish);
            for sign in [-1., 1.] {
                b.limb(
                    p + v(0.26 * side, 0., 0.),
                    p + v(0.52 * side, 0.15 * sign, 0.),
                    0.14,
                    fish,
                );
            }
            b.ball(p + v(-0.19 * side, 0.034, 0.10), Vec3::splat(0.09), INK);
        }
        for j in 0..7 {
            let k = j as f32;
            let t = (k * 0.86 + time * 0.39) % 5.94;
            b.ball(
                v(side * (3.42 + 0.49 * (t + k).sin()), 0.52 + t, -0.71),
                Vec3::splat(0.072 + 0.045 * k.sin()),
                0x71f2fb,
            );
        }
    }
    let [x, y, _] = s.seabed;
    let h = y - 0.41;
    b.ball(v(x, -0.47, 0.), v(2.66, 2. * (h + 0.45), 1.07), 0x915f84);
    b.ball(v(x, h - 0.154, 0.), v(2.12, 0.304, 0.92), 0xffbf62);
    if s.drift != 0. {
        let dir = s.drift.signum();
        for x in [-2.73, -0.47, 1.79] {
            let p = v(x + 0.4 * dir * (time * 1.9).sin(), 4.17, -0.68);
            b.limb(p, p + Vec3::X * dir * 0.75, 0.07, 0x9ff4ff);
            for side in [-1., 1.] {
                b.limb(
                    p + v(dir * 0.54, side * 0.13, 0.),
                    p + Vec3::X * dir * 0.76,
                    0.084,
                    0x9ff4ff,
                );
            }
        }
    }
}

fn boat(b: &mut Brush, x: f32, helmet: u32, time: f32) {
    let v = Vec3::new;
    b.at(v(x, 7. + 0.028 * (time * 2.1).sin(), 0.), ID);
    b.ball(v(0., 0.15, 0.), v(2.21, 0.89, 0.98), CORAL);
    b.cube(v(0., 0.41, 0.), v(2.19, 0.18, 0.84), WHITE);
    b.cube(v(0., 0.54, 0.), v(2.22, 0.11, 0.88), DARK);
    b.cube(v(0., 0.122, 0.488), v(0.56, 0.442, 0.053), DARK);
    b.shape(
        Shape::Number(17),
        v(-0.045, 0.12, 0.535),
        ID,
        Vec3::splat(1.72),
        0,
    );
    for side in [-1., 1.] {
        b.ball(v(0.651 * side, 0.122, 0.37), Vec3::splat(0.235), WHITE);
        b.ball(v(0.651 * side, 0.122, 0.429), Vec3::splat(0.149), DARK);
    }
    b.cube(v(-0.799, 1., -0.12), v(0.058, 1.05, 0.058), GOLD);
    b.cube(v(-0.585, 1.35, -0.13), v(0.396, 0.264, 0.065), CORAL);
    b.ball(v(0.13, 0.61, 0.), v(0.68, 0.58, 0.56), 0x3054bd);
    b.ball(v(0.13, 0.999, 0.), Vec3::splat(0.77), helmet);
    b.ball(v(0.13, 0.987, 0.246), v(0.665, 0.442, 0.34), DARK);
    b.ball(v(0.012, 1.06, 0.408), v(0.175, 0.063, 0.04), WHITE);
    b.ball(v(0.279, 0.96, 0.404), v(0.101, 0.052, 0.034), MINT);
}

fn chest(b: &mut Brush, state: &TreasureState, time: f32, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::from(state.chest), ID);
    b.cube(v(0., -0.135, 0.), v(1.45, 0.535, 0.784), 0xb64d17);
    let axis = Quat::from_rotation_z(FRAC_PI_2);
    b.shape(
        Shape::Drum,
        v(0., 0.064, 0.),
        axis,
        v(0.744, 1.437, 0.744),
        0xff9513,
    );
    for side in [-1., 1.] {
        let x = 0.584 * side;
        b.cube(v(x, -0.135, 0.), v(0.128, 0.544, 0.83), GOLD);
        b.shape(
            Shape::Drum,
            v(x, 0.056, 0.),
            axis,
            v(0.795, 0.128, 0.795),
            GOLD,
        );
    }
    b.cube(v(0., 0.04, 0.), v(1.505, 0.096, 0.87), GOLD);
    b.cube(v(0., -0.366, 0.), v(1.506, 0.105, 0.85), GOLD);
    b.cube(v(0., -0.037, 0.458), v(0.317, 0.325, 0.088), LEMON);
    b.ball(v(0., 0.013, 0.513), Vec3::splat(0.131), DARK);
    b.cube(v(0., -0.054, 0.512), v(0.065, 0.138, 0.055), DARK);
    for i in 0..if eco { 2 } else { 5 } {
        let a = i as f32 * 2.41 + 0.18 * time;
        let p = v(0.95 * a.cos(), 0.046 + 0.62 * a.sin(), 0.34);
        let r = 0.157 + 0.057 * (time * 2.6 + i as f32).cos();
        b.cube(p, v(r, 0.036, 0.043), LEMON);
        b.cube(p, v(0.036, r * 1.53, 0.055), WHITE);
    }
}

fn jelly(b: &mut Brush, p: [f32; 3], time: f32) {
    let v = Vec3::new;
    b.at(Vec3::from(p), ID);
    b.ball(v(0., 0.112, 0.), v(1.13, 0.903, 0.84), 0xff439a);
    b.ball(v(0., -0.085, 0.), v(1.165, 0.28, 0.86), 0xc02f95);
    for i in -2..=2 {
        let x = i as f32 * 0.187;
        let p = v(x, -0.13, 0.);
        let end = v(
            x + 0.09 * (time * 3. + x * 7.).sin(),
            -0.58 + 0.178 * x.abs(),
            0.,
        );
        b.limb(p, end, 0.124, 0xfc72bd);
    }
    for x in [-0.179, 0.179] {
        b.ball(v(x, 0.159, 0.383), Vec3::splat(0.214), WHITE);
        b.ball(v(x, 0.137, 0.458), Vec3::splat(0.13), INK);
    }
    b.ball(v(-0.166, 0.397, 0.277), v(0.182, 0.071, 0.079), WHITE);
}

fn winch(b: &mut Brush, s: &TreasureState, help: bool, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    let tone = if s.feedback < 0 || (s.can_aim && s.blocked) {
        CORAL
    } else if s.on_target || s.carrying {
        GREEN
    } else if help {
        LEMON
    } else {
        WHITE
    };
    let mut start = v(s.boat * REACH, 6.81, 0.);
    let steps = if s.drift != 0. || s.carrying { 8 } else { 1 };
    for i in 0..=steps {
        let next = Vec3::from(s.trajectory(s.progress * i as f32 / steps as f32));
        b.limb(start, next, 0.064, DARK);
        start = next;
    }
    if s.can_aim {
        let count = if eco { 8 } else { 13 };
        for i in 1..=count {
            let t = i as f32 / count as f32;
            b.ball(Vec3::from(s.trajectory(t)), Vec3::splat(0.098), tone);
        }
        let p = Vec3::from(s.trajectory(1.));
        for side in [-1., 1.] {
            b.limb(p + v(0.176 * side, 0.172, 0.), p, 0.082, tone);
        }
        if help {
            for side in [-1., 1.] {
                let x = (s.target + side * s.radius).clamp(-1., 1.) * REACH;
                b.cube(v(x, 6.441, 0.), v(0.071, 0.39, 0.09), LEMON);
                b.cube(v(x - side * 0.109, 6.268, 0.), v(0.255, 0.073, 0.09), LEMON);
            }
        }
    }
    b.at(Vec3::from(s.magnet), ID);
    b.ball(v(0., 0.244, 0.), Vec3::splat(0.181), DARK);
    b.ball(v(0., 0.1, 0.), v(0.603, 0.325, 0.356), CORAL);
    for x in [-0.197, 0.197] {
        b.cube(v(x, -0.021, 0.), v(0.191, 0.274, 0.251), CORAL);
        b.cube(
            v(x, -0.177, 0.),
            v(0.198, 0.136, 0.264),
            if s.carrying { GREEN } else { WHITE },
        );
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(state) = game.session.treasure_state() else {
        return;
    };
    let slot = game.store.slot();
    let time = if slot.calm {
        0.
    } else {
        game.session.tick as f32 / rules::HZ as f32
    };
    sea(b, &state, time, slot.eco);
    boat(b, state.boat * REACH, slot.look.player_color(), time);
    if let Some(p) = state.jelly {
        jelly(b, p, time);
    }
    chest(b, &state, time, slot.eco);
    winch(b, &state, game.session.assistance, slot.eco);
    if state.returning && !slot.calm {
        let t = state.feedback_progress;
        let n = if slot.eco { 5 } else { 9 };
        for i in 0..n {
            let a = i as f32 * TAU / n as f32;
            let p = Vec3::new(a.cos(), a.sin(), 0.) * (0.46 + t * 0.73);
            b.ball(
                p,
                Vec3::splat((1. - t) * 0.141),
                if state.carrying { LEMON } else { MINT },
            );
        }
    }
    b.at(Vec3::ZERO, ID);
}
