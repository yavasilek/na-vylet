//! A memory game on a velvet tray. The geometry of each raised picture is
//! deliberately different, so finding its mate does not require colour vision.
use super::{Brush, Game, ID, INK, MINT, Shape, WHITE};
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use rules::{FLOOR_CELL, PairsState};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

const LIME: u32 = 0x49f6a4;
const GOLD: u32 = 0xffeb00;
const CORAL: u32 = 0xff4967;
const NAVY: u32 = 0x171944;

/// One unit card with round corners, bevelled shoulders and a solid edge.
/// Reused for the tray, the rim, both faces, and the enamel on the back.
pub(super) fn card() -> Mesh {
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut face = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize().to_array();
        vertices.extend([a.to_array(), b.to_array(), c.to_array()]);
        normals.extend([n; 3]);
    };
    let ring = |i: usize, y: f32, rad: f32| {
        let q = (i / 6) as f32 * FRAC_PI_2;
        let a = q + (i % 6) as f32 * FRAC_PI_2 / 5.;
        let mid = q + FRAC_PI_4;
        Vec3::new(
            0.39 * mid.cos().signum() + rad * a.cos(),
            y,
            0.39 * mid.sin().signum() + rad * a.sin(),
        )
    };
    for i in 0..24 {
        let j = (i + 1) % 24;
        face(Vec3::Y * 0.5, ring(j, 0.5, 0.09), ring(i, 0.5, 0.09));
        face(Vec3::NEG_Y * 0.5, ring(i, -0.5, 0.09), ring(j, -0.5, 0.09));
        for (high, low, r1, r2) in [
            (0.5, 0.25, 0.09, 0.11),
            (0.25, -0.25, 0.11, 0.11),
            (-0.25, -0.5, 0.11, 0.09),
        ] {
            let (a, b) = (ring(i, high, r1), ring(j, high, r1));
            let (c, d) = (ring(j, low, r2), ring(i, low, r2));
            face(a, b, c);
            face(a, c, d);
        }
    }
    // Share the indexed, textured vertex layout of the standard cuboids.
    // This keeps the tray and cards on the already prepared PBR pipeline.
    let uvs: Vec<_> = vertices.iter().map(|p| [p[0] + 0.5, p[2] + 0.5]).collect();
    let indices = (0..vertices.len() as u32).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

fn plate(b: &mut Brush, y: f32, side: f32, depth: f32, tint: u32) {
    b.shape(
        Shape::Card,
        Vec3::Y * y,
        ID,
        Vec3::new(side, depth, side),
        tint,
    );
}

fn tray(b: &mut Brush, n: usize, eco: bool) {
    let v = Vec3::new;
    let span = n as f32 * FLOOR_CELL;
    b.at(Vec3::ZERO, ID);
    b.cube(v(0., -0.84, 0.), v(60., 0.26, 60.), 0x15102e);
    plate(b, -0.47, span + 0.78, 0.46, 0x4827a6);
    plate(b, -0.26, span + 0.60, 0.18, MINT);
    plate(b, -0.18, span + 0.47, 0.17, 0x4a419e);
    plate(b, -0.12, span + 0.20, 0.13, 0x211550);
    if eco {
        return;
    }
    for side in 0..4 {
        b.at(Vec3::ZERO, Quat::from_rotation_y(side as f32 * FRAC_PI_2));
        for j in -2..=2 {
            let x = j as f32 * span * 0.14;
            b.shape(
                Shape::Box,
                v(x, -0.595, span * 0.5 + 0.76),
                Quat::from_rotation_y(FRAC_PI_4),
                v(0.15, 0.071, 0.15),
                if j == 0 { 0x9c76e6 } else { 0x533a8d },
            );
        }
    }
}

fn back(b: &mut Brush, eco: bool) {
    let v = Vec3::new;
    plate(b, 0.083, 1.47, 0.055, 0x4732c9);
    let q = Quat::from_rotation_y(FRAC_PI_4);
    for (y, width, tint) in [
        (0.119, 0.865, 0x9185ff),
        (0.14, 0.719, 0x251276),
        (0.161, 0.578, 0x665de2),
    ] {
        b.shape(Shape::Card, Vec3::Y * y, q, v(width, 0.027, width), tint);
    }
    // A four-point pinwheel with a small pearl in the middle.
    for k in 0..4 {
        let spin = Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        b.shape(
            Shape::Box,
            spin * v(0., 0.186, 0.179),
            spin * q,
            v(0.141, 0.042, 0.141),
            if k % 2 == 0 { MINT } else { WHITE },
        );
        if !eco {
            b.shape(
                Shape::Box,
                spin * v(0.527, 0.123, 0.527),
                q,
                v(0.128, 0.041, 0.128),
                0xa396ff,
            );
        }
    }
    b.ball(v(0., 0.19, 0.), Vec3::splat(0.174), WHITE);
}

fn picture(b: &mut Brush, id: u8) {
    let v = Vec3::new;
    let diamond = Quat::from_rotation_y(FRAC_PI_4);
    match id {
        0 => {
            // Faceted star
            b.shape(Shape::Star, v(0., 0.231, 0.029), ID, Vec3::splat(0.626), 0);
        }
        1 => {
            // Heart
            b.shape(
                Shape::Card,
                v(0., 0.191, 0.042),
                diamond,
                v(0.688, 0.167, 0.688),
                0xf52658,
            );
            for side in [-1., 1.] {
                b.ball(
                    v(side * 0.219, 0.203, -0.158),
                    v(0.605, 0.246, 0.605),
                    0xf52658,
                );
            }
            b.ball(v(-0.308, 0.31, -0.273), v(0.127, 0.053, 0.105), WHITE);
        }
        2 => {
            // Paw print
            for (x, z) in [
                (-0.396, -0.067),
                (-0.159, -0.316),
                (0.159, -0.316),
                (0.396, -0.067),
            ] {
                b.ball(v(x, 0.218, z), v(0.255, 0.212, 0.319), 0x8641f9);
            }
            b.ball(v(0., 0.222, 0.217), v(0.705, 0.26, 0.509), 0x702ce3);
        }
        3 => {
            // Flower
            for j in 0..6 {
                let q = Quat::from_rotation_y(j as f32 * TAU / 6.);
                b.shape(
                    Shape::Orb,
                    q * v(0., 0.211, -0.333),
                    q,
                    v(0.343, 0.237, 0.493),
                    0xf72a9a,
                );
            }
            b.ball(v(0., 0.296, 0.), v(0.446, 0.248, 0.446), 0xffd735);
        }
        4 => {
            // A pointed cap at -Z and a two-tone exhaust at +Z.
            for side in [-1., 1.] {
                b.shape(
                    Shape::Box,
                    v(side * 0.264, 0.177, 0.174),
                    Quat::from_rotation_y(-side * 0.46),
                    v(0.245, 0.124, 0.398),
                    0xe72b4f,
                );
            }
            b.shape(
                Shape::Box,
                v(0., 0.209, -0.345),
                diamond,
                v(0.392, 0.169, 0.392),
                CORAL,
            );
            b.ball(v(0., 0.189, 0.401), v(0.226, 0.205, 0.43), 0xff811f);
            b.ball(v(0., 0.278, 0.366), v(0.111, 0.086, 0.274), GOLD);
            b.shape(
                Shape::Card,
                v(0., 0.228, -0.041),
                ID,
                v(0.52, 0.272, 0.647),
                0x2e65e6,
            );
            b.shape(
                Shape::Drum,
                v(0., 0.387, -0.132),
                ID,
                v(0.28, 0.075, 0.28),
                WHITE,
            );
            b.shape(
                Shape::Drum,
                v(0., 0.425, -0.132),
                ID,
                v(0.184, 0.053, 0.184),
                NAVY,
            );
        }
        5 => {
            // Ringed planet
            let q = Quat::from_rotation_y(0.39);
            b.shape(
                Shape::Orb,
                v(0., 0.176, 0.),
                q,
                v(1.27, 0.106, 0.327),
                0x2143aa,
            );
            b.ball(v(0., 0.235, 0.), v(0.802, 0.363, 0.802), 0x00aeaa);
            b.shape(
                Shape::Orb,
                v(0., 0.397, 0.062),
                q,
                v(1.245, 0.112, 0.16),
                0xffd735,
            );
            b.ball(v(-0.125, 0.382, -0.14), v(0.13, 0.052, 0.13), 0x9cffff);
        }
        6 => {
            // Crown
            for k in -1..=1 {
                let x = k as f32 * 0.298;
                b.shape(
                    Shape::Box,
                    v(x, 0.214, -0.031 + k as f32 * 0.003),
                    Quat::from_rotation_y(-x * 0.8),
                    v(
                        0.212,
                        0.145 + 0.005 * k as f32,
                        if k == 0 { 0.7 } else { 0.475 },
                    ),
                    0xff8f10,
                );
                b.ball(
                    v(x * 1.23, 0.24, if k == 0 { -0.378 } else { -0.261 }),
                    Vec3::splat(0.205),
                    0xffd735,
                );
            }
            b.cube(v(0., 0.237, 0.184), v(0.875, 0.148, 0.357), 0xffac10);
            b.shape(
                Shape::Box,
                v(0., 0.325, 0.182),
                diamond,
                v(0.182, 0.071, 0.182),
                0xd21a5f,
            );
        }
        _ => {
            // Rain cloud
            for (x, z, w) in [
                (-0.292, -0.088, 0.482),
                (0.271, -0.088, 0.543),
                (0., -0.21, 0.627),
            ] {
                b.ball(v(x, 0.217, z), v(w, 0.239, w), 0x317de9);
            }
            for k in [-1., 0., 1.] {
                b.shape(
                    Shape::Orb,
                    v(k * 0.282, 0.207, 0.349 - k * k * 0.049),
                    Quat::from_rotation_y(-0.30),
                    v(0.142, 0.119, 0.299),
                    0x075bc1,
                );
            }
        }
    }
}

fn slot(b: &mut Brush, s: &PairsState, i: usize, calm: bool, eco: bool) {
    let v = Vec3::new;
    let offset = |j: usize| (j as f32 + 0.5 - s.size as f32 * 0.5) * FLOOR_CELL;
    let p = v(offset(i % s.size), 0., offset(i / s.size));
    if s.mask & (1 << i) == 0 {
        if !eco {
            b.at(p, ID);
            b.shape(
                Shape::Card,
                Vec3::ZERO,
                Quat::from_rotation_y(FRAC_PI_4),
                v(0.295, 0.063, 0.295),
                0x493684,
            );
        }
        return;
    }
    let matched = s.matched & (1 << i) != 0;
    let selected = s.first == Some(i as u8) || s.second == Some(i as u8);
    let advised = s.advice == Some(i as u8);
    let fraction = if calm {
        f32::from(s.cards[i].is_some())
    } else {
        s.flip[i]
    };
    let angle = PI * (1. - fraction);
    let facing = if fraction < 0.5 { angle - PI } else { angle };
    let open = s.cards[i].filter(|_| fraction >= 0.5);
    let lift = angle.sin().max(0.) * 0.83;
    let rim = if advised {
        GOLD
    } else if matched {
        LIME
    } else if selected && s.feedback < 0 {
        CORAL
    } else if selected {
        MINT
    } else {
        0xa48cff
    };
    b.at(p, ID);
    plate(
        b,
        0.,
        if advised { 1.759 } else { 1.674 },
        0.083,
        if advised { GOLD } else { INK },
    );
    b.at(p + v(0., 0.122 + lift, 0.), Quat::from_rotation_z(facing));
    plate(b, 0., 1.623, 0.14, rim);
    if let Some(icon) = open {
        plate(
            b,
            0.078,
            1.444,
            0.056,
            if matched { 0xd4ffed } else { 0xfffaf1 },
        );
        picture(b, icon);
        if matched {
            b.shape(
                Shape::Drum,
                v(0.535, 0.183, -0.537),
                ID,
                v(0.39, 0.132, 0.39),
                LIME,
            );
            for (x, z, yaw, w) in [(0.483, -0.50, -0.78, 0.124), (0.582, -0.539, 0.84, 0.219)] {
                b.shape(
                    Shape::Box,
                    v(x, 0.266 + x * 0.025, z),
                    Quat::from_rotation_y(yaw),
                    v(w, 0.037, 0.059),
                    NAVY,
                );
            }
        }
    } else {
        back(b, eco);
    }
}

pub(super) fn draw(b: &mut Brush, game: &Game) {
    let Some(s) = game.session.pairs_state() else {
        return;
    };
    let prefs = game.store.slot();
    tray(b, s.size, prefs.eco);
    for i in 0..s.size * s.size {
        slot(b, &s, i, prefs.calm, prefs.eco);
    }
    b.at(Vec3::ZERO, ID);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_faces_and_bevels_have_finite_outward_normals() {
        let mesh = card();
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let normals = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        assert_eq!(positions.len(), 24 * 8 * 3);
        assert_eq!(positions.len(), normals.len());
        for (&point, &normal) in positions.iter().zip(normals) {
            let p = Vec3::from(point);
            let n = Vec3::from(normal);
            assert!(p.abs().max_element() <= 0.50001);
            assert!(n.is_normalized() && n.dot(p) > 0.);
        }
    }
}
