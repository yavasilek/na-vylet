//! A small observatory deck. The collected sockets stay on the chart, so
//! their positions and the uncollected targets remain easy to recognise.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE, color};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use rules::StarState;
use std::f32::consts::{FRAC_PI_4, TAU};

const DECK: u32 = 0x282368;
const TRACE: u32 = 0x5158b1;
const LIT: u32 = 0x49f6a4;
const LOCKED: u32 = 0xff4967;
const GOLD: u32 = 0xffd735;

/// Closed, five-point solid with clipped tips, a raised centre and a gold
/// bevel. Duplicated vertices keep facet normals and colours independent.
pub(super) fn mesh() -> Mesh {
    let corner = |i: usize| {
        let a = (i % 10) as f32 * TAU / 10.;
        let radius = if i.is_multiple_of(2) { 1. } else { 0.49 };
        Vec3::new(a.sin(), 0., -a.cos()) * radius
    };
    let rim: [Vec3; 20] = std::array::from_fn(|i| {
        let j = i / 2;
        let neighbour = if i.is_multiple_of(2) { j + 9 } else { j + 1 };
        corner(j).lerp(corner(neighbour), 0.075)
    });
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut triangle = |a: Vec3, b: Vec3, c: Vec3, tints: [u32; 3]| {
        let normal = (b - a).cross(c - a).normalize().to_array();
        positions.extend([a.to_array(), b.to_array(), c.to_array()]);
        normals.extend([normal; 3]);
        colors.extend(tints.map(|tint| color(tint).to_linear().to_f32_array()));
    };
    for i in 0..rim.len() {
        let a = rim[i];
        let b = rim[(i + 1) % rim.len()];
        let y = Vec3::Y;
        let (af, bf) = (a * 0.82 + y * 0.21, b * 0.82 + y * 0.21);
        let (ar, br) = (a + y * 0.09, b + y * 0.09);
        let (ab, bb) = (a - y * 0.17, b - y * 0.17);
        let glint = (a.z + b.z) * 0.5 < -0.22;
        let edge = if glint { 0xfff9ac } else { 0xffda36 };
        let face = [0xffec45, 0xffb90e, 0xffdd20, 0xffed53][i % 4];
        let side = if (b - a).z > 0. { 0xff9820 } else { 0xe95d10 };
        triangle(y * 0.42, bf, af, [0xffef76, face, face]);
        triangle(af, bf, br, [edge, edge, 0xffbb14]);
        triangle(af, br, ar, [edge, 0xffbb14, 0xffbb14]);
        triangle(ar, br, bb, [side, side, 0xb74112]);
        triangle(ar, bb, ab, [side, 0xb74112, 0xb74112]);
        triangle(-y * 0.17, ab, bb, [0xd65015; 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn disc(b: &mut Brush, y: f32, width: f32, height: f32, tint: u32) {
    b.shape(
        Shape::Drum,
        Vec3::Y * y,
        ID,
        Vec3::new(width, height, width),
        tint,
    );
}

fn deck(b: &mut Brush, state: &StarState, ring: bool, eco: bool) {
    let v = Vec3::new;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.43, 0.), v(10.22, 0.48, 10.22), INK);
    b.cube(v(0., -0.19, 0.), v(10.32, 0.11, 10.32), MINT);
    b.cube(v(0., -0.093, 0.), v(10.23, 0.16, 10.23), 0x6852f5);
    b.cube(v(0., -0.04, 0.), v(10., 0.08, 10.), DECK);
    // Keep each rail away from its neighbours' end caps.
    for side in 0..4 {
        b.at(
            Vec3::ZERO,
            Quat::from_rotation_y(side as f32 * FRAC_PI_4 * 2.),
        );
        b.cube(v(0., 0.012, 4.90), v(9.54, 0.024, 0.08), 0x808dff);
        for sign in [-1., 1.] {
            b.cube(v(sign * 3.86, 0.035, 4.90), v(1.36, 0.034, 0.12), MINT);
        }
        if !eco {
            for k in -2..=2 {
                b.cube(
                    v(k as f32 * 1.48, 0.008, 4.72),
                    v(0.048, 0.016, 0.16),
                    TRACE,
                );
            }
        }
        b.shape(
            Shape::Box,
            v(4.88, 0.026, 4.88),
            Quat::from_rotation_y(FRAC_PI_4),
            v(0.24, 0.072, 0.24),
            WHITE,
        );
    }
    // Thin, quiet lines trace this particular constellation. They remain
    // static when a star is taken and never prescribe an order.
    b.at(Vec3::ZERO, ID);
    for i in 0..state.total - usize::from(!ring) {
        let a = Vec3::from(state.positions[i]);
        let c = Vec3::from(state.positions[(i + 1) % state.total]);
        let d = c - a;
        let mid = v(
            (a.x + c.x) * 0.5,
            0.003 + i as f32 * 0.001,
            (a.z + c.z) * 0.5,
        );
        b.shape(
            Shape::Box,
            mid,
            Quat::from_rotation_y(d.x.atan2(d.z)),
            v(0.047, 0.005, d.length()),
            TRACE,
        );
        if !eco {
            b.shape(
                Shape::Box,
                mid + Vec3::Y * 0.009,
                Quat::from_rotation_y(FRAC_PI_4),
                v(0.105, 0.01, 0.105),
                0x7a83d8,
            );
        }
    }
}

fn focus(b: &mut Brush, radius: f32, depth: f32, phase: f32) {
    for i in 0..4 {
        let q = Quat::from_rotation_y(FRAC_PI_4 + i as f32 * TAU / 4.);
        b.shape(
            Shape::Box,
            q * Vec3::new(0., depth, radius + phase * 0.026),
            q * Quat::from_rotation_y(FRAC_PI_4),
            Vec3::new(0.14, 0.043, 0.14),
            WHITE,
        );
    }
}

fn socket(b: &mut Brush, p: Vec3, spent: bool, selected: bool, phase: f32, eco: bool) {
    let v = Vec3::new;
    b.at(v(p.x, 0., p.z), ID);
    let accent = if selected {
        MINT
    } else if spent {
        0x436cab
    } else {
        0xd78a3c
    };
    let size = if selected {
        1.34
    } else if spent {
        0.49
    } else {
        0.87
    };
    disc(b, 0.017, size, 0.018, accent);
    disc(b, 0.031, size * 0.85, 0.014, INK);
    if spent {
        // A cyan point on the chart replaces the raised collectible.
        disc(b, 0.044, 0.17, 0.016, MINT);
        return;
    }
    let tilt = Quat::from_rotation_x(0.32) * Quat::from_rotation_y(0.12 * phase);
    let scale = if selected { 0.645 } else { 0.57 };
    let centre = v(0., p.y + phase * 0.042, 0.);
    b.shape(Shape::Star, centre, tilt, Vec3::splat(scale), 0);
    if selected {
        focus(b, 0.73, 0.049, phase);
    }
    if !eco {
        // A four-point glint on the lit facet. Both strokes have distinct
        // depths, even at the lowest point of the gentle bob.
        let glint = centre + tilt * v(-0.30, 0.43, -0.16) * scale;
        let scale = 1. + 0.18 * phase;
        b.shape(
            Shape::Box,
            glint,
            tilt,
            v(0.16, 0.022, 0.032) * scale,
            WHITE,
        );
        b.shape(
            Shape::Box,
            glint + tilt * Vec3::Y * 0.013,
            tilt,
            v(0.032, 0.023, 0.22) * scale,
            WHITE,
        );
    }
}

fn portal(b: &mut Brush, state: &StarState, phase: f32, eco: bool) {
    let v = Vec3::new;
    let p = Vec3::from(state.portal);
    let open = state.collected == state.total;
    let light = if open { LIT } else { LOCKED };
    b.at(v(p.x, 0., p.z), ID);
    disc(b, 0.027, 1.53, 0.052, INK);
    disc(
        b,
        0.067,
        1.33,
        0.034,
        if state.target == Some(8) {
            WHITE
        } else {
            light
        },
    );
    for side in [-1., 1.] {
        b.cube(v(0.72 * side, 0.30, 0.), v(0.18, 0.57, 0.23), 0x645be6);
    }
    // Lean the aperture towards the overhead camera so that the lock and
    // the two upward chevrons remain legible even in a narrow portrait view.
    b.at(p, Quat::from_rotation_x(0.56));
    disc(b, 0., 1.90, 0.24, INK);
    disc(b, 0.125, 1.77, 0.075, light);
    disc(
        b,
        0.167,
        1.48,
        0.061,
        if open { 0x0875ce } else { 0x352151 },
    );
    if open {
        if state.target == Some(8) {
            focus(b, 1.025, 0.20, phase);
        }
        disc(b, 0.204, 1.22, 0.034, 0x134699);
        if !eco {
            disc(b, 0.226, 0.92 + 0.07 * phase, 0.026, 0x172770);
        }
        for i in 0..2 {
            for k in [-1., 1.] {
                b.shape(
                    Shape::Box,
                    v(
                        k * 0.135,
                        0.271 + k * 0.006,
                        -0.12 + i as f32 * 0.34 - phase * 0.048,
                    ),
                    Quat::from_rotation_y(-k * 0.68),
                    v(0.427, 0.053, 0.128),
                    if i == 0 { WHITE } else { MINT },
                );
            }
        }
    } else {
        // Lock with a real cutout between the shackle and the body.
        for k in [-1., 1.] {
            b.cube(v(k * 0.184, 0.235, -0.206), v(0.099, 0.06, 0.31), WHITE);
        }
        b.cube(v(0., 0.235, -0.410), v(0.467, 0.06, 0.098), WHITE);
        b.cube(v(0., 0.25, 0.141), v(0.64, 0.085, 0.439), WHITE);
        b.cube(v(0., 0.304, 0.155), v(0.096, 0.033, 0.19), INK);
    }
    for i in 0..state.total {
        let q = Quat::from_rotation_y(TAU * i as f32 / state.total as f32);
        let color = if state.mask & (1 << i) != 0 {
            GOLD
        } else {
            INK
        };
        b.shape(
            Shape::Box,
            q * v(0., 0.179, -0.812),
            q,
            v(0.15, 0.038, 0.095),
            color,
        );
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(state) = game.session.star_state() else {
        return;
    };
    let slot = game.store.slot();
    let t = game.session.tick as f32 / rules::HZ as f32;
    let phase = |offset: f32| {
        if slot.calm {
            0.
        } else {
            (t * 2.5 + offset).sin()
        }
    };
    deck(b, &state, game.session.variant == 1, slot.eco);
    portal(b, &state, phase(0.), slot.eco);
    for (i, p) in state.positions[..state.total].iter().enumerate() {
        socket(
            b,
            Vec3::from(*p),
            state.mask & (1 << i) != 0,
            state.target == Some(i as u8),
            phase(i as f32 * 1.37),
            slot.eco,
        );
    }
    b.at(Vec3::ZERO, ID);
}
