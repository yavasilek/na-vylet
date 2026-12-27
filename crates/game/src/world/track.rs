//! Track lights for Stop Go and Rope Run. The other arenas share some of
//! these part kinds, but their geometry and signals are independent.
use super::{BLUE, Brush, Drum, Game, ID, INK, MINT, Part, PartKind, Shape, WHITE};
use bevy::prelude::*;
use rules::{RopeState, SignalState};
use std::f32::consts::FRAC_PI_2;

const GO: u32 = 0x49f6a4;
const STOP: u32 = 0xff4967;
const WARN: u32 = 0xffeb00;
const LOW: u32 = 0xff287c;
const HIGH: u32 = 0xff811f;
const PANEL: u32 = 0x100d31;

pub(super) fn luminous(tint: u32) -> bool {
    matches!(tint, GO | STOP | LOW | HIGH)
}

// The camera looks towards -Z, so the face of the board is on its +Z side.
// Use the same opaque boxes as the illuminated frame from the first frame.
// Give overlapping strokes separate depths to avoid coplanar faces.
fn glyph(b: &mut Brush, kind: PartKind, light: u32) {
    let v = Vec3::new;
    match kind {
        PartKind::Green => {
            b.cube(v(0., -0.12, 0.38), v(0.34, 1.23, 0.04), light);
            for side in [-1., 1.] {
                b.shape(
                    Shape::Box,
                    v(side * 0.323, 0.29, 0.41 + side * 0.012),
                    Quat::from_rotation_z(-side * 0.78),
                    v(1.15, 0.30, 0.04),
                    light,
                );
            }
        }
        PartKind::Warning => {
            b.cube(v(0., 0.27, 0.38), v(0.36, 0.96, 0.04), light);
            b.cube(v(0., -0.56, 0.38), v(0.36, 0.36, 0.04), light);
        }
        PartKind::Red => {
            b.cube(v(0.06, -0.19, 0.38), v(1., 0.72, 0.04), light);
            b.cube(v(0.06, -0.64, 0.38), v(0.63, 0.18, 0.04), light);
            b.shape(
                Shape::Box,
                v(-0.52, -0.19, 0.418),
                Quat::from_rotation_z(0.68),
                v(0.24, 0.74, 0.04),
                light,
            );
            for (i, height) in [0.65, 0.79, 0.72, 0.49].into_iter().enumerate() {
                let x = -0.345 + i as f32 * 0.27;
                b.cube(
                    v(x, (height + 0.17) * 0.5, 0.38),
                    v(0.19, height - 0.17, 0.04),
                    light,
                );
            }
        }
        _ => unreachable!(),
    }
}

fn signal(b: &mut Brush, part: Part, state: &SignalState, eco: bool, calm: bool) {
    let v = Vec3::new;
    let light = match state.light {
        PartKind::Green => GO,
        PartKind::Red => STOP,
        _ => WARN,
    };
    let size = Vec3::from(part.size);
    b.at(Vec3::from(part.center), ID);
    match part.kind {
        // The two live side rails replace the usual cyan floor edges.
        PartKind::Floor => b.cube(Vec3::ZERO, size, BLUE),
        PartKind::Finish => b.part(part, Vec3::ZERO, false),
        _ if size.z > 1. => b.cube(Vec3::ZERO, size, light),
        _ if size.y > size.x => {
            // A dark upright with a luminous front and cap at every gate.
            b.cube(Vec3::ZERO, size, INK);
            b.cube(v(0., 0., 0.232), v(0.23, 1.86, 0.044), light);
            if !eco {
                b.cube(v(0., 1.18, 0.), v(0.54, 0.18, 0.54), light);
            }
        }
        _ => {
            // The four-metre finish apron keeps the sign clear of the №17 marker.
            b.at(v(0., part.center[1], part.center[2] - 3.4), ID);
            for side in [-1., 1.] {
                b.cube(v(side * 3.28, -1.4, 0.), v(0.34, 2.8, 0.34), INK);
            }
            b.cube(Vec3::ZERO, v(7.26, 0.34, 0.42), INK);
            b.cube(v(0., 0., 0.15), v(4.42, 2.02, 0.29), light);
            b.cube(v(0., 0., 0.31), v(4.2, 1.82, 0.08), PANEL);
            glyph(b, state.light, light);
            if !eco {
                // A single swell on the amber phase. Never dim the symbol.
                let t = state.remaining as f32 / state.duration.max(1) as f32;
                let pulse = if !calm && state.light == PartKind::Warning {
                    4. * t * (1. - t)
                } else {
                    0.
                };
                for side in [-1., 1.] {
                    for i in 0..2 {
                        let x = side * (1.32 + i as f32 * 0.39);
                        b.cube(v(x, 0., 0.37), v(0.19, 0.68 + pulse * 0.72, 0.055), light);
                    }
                }
            }
        }
    }
}

// One reflective band at each end for a low cable, two for a high one.
// Spans meet end-to-end at the physical radius, even on the simplified rig.
fn cable(b: &mut Brush, part: Part, high: bool, simple: bool) {
    let v = Vec3::new;
    let [width, h, d] = part.size;
    let glow = if high { HIGH } else { LOW };
    let half = width * 0.5;
    let q = Quat::from_rotation_z(FRAC_PI_2);
    b.at(Vec3::from(part.center), ID);
    let count = if high { 2 } else { 1 };
    let strip = if simple { 0. } else { 0.38 * count as f32 };
    b.shape(Drum, Vec3::ZERO, q, v(h, width - 2. * strip, d), glow);
    for side in [-1., 1.] {
        if !simple {
            for i in 0..count {
                for (offset, len, tint) in [(0.11, 0.22, glow), (0.30, 0.16, WHITE)] {
                    let x = side * (half - i as f32 * 0.38 - offset);
                    b.shape(Drum, v(x, 0., 0.), q, v(h, len, d), tint);
                }
            }
        }
        let end = side * (half + 0.095);
        let height = part.center[1];
        b.cube(v(end, -height * 0.5, 0.), v(0.19, height + 0.2, 0.28), INK);
        b.cube(v(end, 0., 0.143), v(0.15, 0.11, 0.025), glow);
        if high {
            b.cube(v(end, -0.18, 0.143), v(0.15, 0.11, 0.025), glow);
        }
    }
}

fn footprint(b: &mut Brush, part: Part, state: &RopeState, runner: Vec3, eco: bool, calm: bool) {
    let v = Vec3::new;
    let z = part.center[2];
    b.at(v(part.center[0], 0., z), ID);
    let warning = part.kind == PartKind::Warning && state.warning && !state.rescue;
    let light = if warning {
        if state.jump_now {
            GO
        } else if state.airborne {
            MINT
        } else {
            WARN
        }
    } else {
        0x8272ff
    };
    // Reuse the supplied Edge/Warning footprint. Its upper face sits below
    // the shoe shadow and cannot fight a second, coincident lane marking.
    let width = part.size[0] - 0.32;
    b.cube(v(0., 0.0025, 0.), v(width, 0.005, part.size[2]), PANEL);
    b.cube(v(0., 0.0075, 0.), v(width - 0.06, 0.005, 0.13), light);
    if !warning {
        return;
    }
    // The runner advances along -Z. Keep both approach strips entirely on
    // the near side of the cable and outside the athlete's silhouette.
    let start = part.size[2] * 0.5 + 0.04;
    let depth = runner.z - z - start;
    if depth <= 0.01 {
        return;
    }
    let width = if calm {
        0.21
    } else {
        0.16 + 0.14 * state.approach.clamp(0., 1.)
    };
    for side in [-1., 1.] {
        let centre = v(side * 1.10, 0.005, start + depth * 0.5);
        b.cube(centre, v(width, 0.01, depth), light);
        if !eco {
            let glow = if state.high { HIGH } else { LOW };
            b.cube(centre + Vec3::X * side * 0.31, v(0.09, 0.01, depth), glow);
        }
    }
}

pub(super) fn draw(b: &mut Brush, parts: &[Part], game: &Game, runner: Vec3) {
    let slot = game.store.slot();
    let (eco, calm) = (slot.eco, slot.calm);
    if let Some(state) = game.session.signal_state() {
        for &part in parts {
            signal(b, part, &state, eco, calm);
        }
        return;
    }
    let Some(state) = game.session.rope_state() else {
        return;
    };
    for &part in parts {
        let distance = runner.z - part.center[2];
        match part.kind {
            PartKind::Rope => {
                if distance >= -4. {
                    let high = part.center[1] + part.size[1] * 0.5 > 0.4;
                    // Near the runner, keep the band count readable even in eco mode.
                    cable(b, part, high, distance > 13.);
                }
            }
            PartKind::Edge | PartKind::Warning => {
                if distance >= -4. {
                    footprint(b, part, &state, runner, eco, calm);
                }
            }
            _ => b.part(part, runner, false),
        }
    }
    if state.boost && !state.rescue && !calm {
        // The extra displacement follows the actual speed pulse. The glints
        // are behind the shoes, with the centre clear for the cosmetic trail.
        let strength = ((game.velocity(0).z.abs() - 3.) * 2.).clamp(0., 1.);
        let length = 0.66 + 0.42 * strength;
        b.at(runner, ID);
        for side in [-1., 1.] {
            let tip = Vec3::new(side * 0.42, 0.11, 0.13);
            let tail = Vec3::new(side * 0.2, -0.045, 1.12) * length;
            b.limb(tip, tip + tail, 0.075, MINT);
            if !eco {
                let second = tip + Vec3::X * side * 0.15;
                b.limb(second, second + tail * 0.64, 0.054, WARN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Item;
    use super::*;
    use rules::{ArenaId, Difficulty, Session};

    fn render(draw: impl FnOnce(&mut Brush<'_>)) -> Vec<Item> {
        let mut items = Vec::new();
        draw(&mut Brush {
            items: &mut items,
            base: Vec3::ZERO,
            q: ID,
        });
        items
    }

    #[test]
    fn all_three_signs_face_the_camera_and_the_arrow_points_up() {
        for (kind, light, count) in [
            (PartKind::Green, GO, 3),
            (PartKind::Warning, WARN, 2),
            (PartKind::Red, STOP, 7),
        ] {
            let strokes = render(|b| glyph(b, kind, light));
            assert_eq!(strokes.len(), count);
            for item in &strokes {
                assert!(item.mesh == Shape::Box && item.tint == light);
                assert!(item.tr.translation.z - item.tr.scale.z * 0.5 > 0.35);
            }
            if kind == PartKind::Green {
                for wing in &strokes[1..] {
                    let p = wing.tr.translation;
                    let outer = wing.tr.rotation * Vec3::X * p.x.signum();
                    assert!(outer.y < -0.6);
                }
            }
        }
    }

    #[test]
    fn white_bands_distinguish_height_without_extending_the_hitbox() {
        for (high, height, count) in [(false, 0.36, 2), (true, 0.50, 4)] {
            let part = Part {
                kind: PartKind::Rope,
                center: [0., height - 0.09, -8.25],
                size: [3.85, 0.18, 0.18],
                yaw: 0.,
            };
            let items = render(|b| cable(b, part, high, false));
            assert_eq!(
                items.iter().filter(|item| item.tint == WHITE).count(),
                count
            );
            let mut spans = items
                .iter()
                .filter(|i| i.mesh == Drum)
                .map(|i| i.tr)
                .collect::<Vec<_>>();
            spans.sort_by(|a, b| a.translation.x.total_cmp(&b.translation.x));
            let mut x = -part.size[0] * 0.5;
            for tr in spans {
                assert!((tr.translation.x - tr.scale.y * 0.5 - x).abs() < 1e-5);
                assert!((tr.translation.y + tr.scale.x * 0.5 - height).abs() < 1e-5);
                x += tr.scale.y;
            }
            assert!((x - part.size[0] * 0.5).abs() < 1e-5);
        }
    }

    #[test]
    fn only_the_announced_line_lights_the_deck_and_leaves_the_runner_clear() {
        let game = Session::training(ArenaId::RopeRun, Difficulty::Rookie, 1, 0);
        let mut state = game.rope_state().unwrap();
        state.warning = true;
        state.jump_now = true;
        let mut part = Part {
            kind: PartKind::Warning,
            center: [0., 0.015, -8.25],
            size: [3.6, 0.03, 0.34],
            yaw: 0.,
        };
        let runner = Vec3::new(0., 0., -7.25);
        for eco in [true, false] {
            let items = render(|b| footprint(b, part, &state, runner, eco, true));
            assert_eq!(items.len(), if eco { 4 } else { 6 });
            assert_eq!(items[1].tint, GO);
            for item in &items[2..] {
                let tr = item.tr;
                assert!(tr.translation.x.abs() - tr.scale.x * 0.5 > 0.8);
                assert!(tr.translation.z - tr.scale.z * 0.5 > part.center[2] + 0.17);
                assert!(tr.translation.z + tr.scale.z * 0.5 <= runner.z + 1e-5);
            }
        }
        part.kind = PartKind::Edge;
        let inactive = render(|b| footprint(b, part, &state, runner, false, false));
        assert_eq!(inactive.len(), 2);
    }
}
