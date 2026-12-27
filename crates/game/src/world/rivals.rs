use super::{Brush, ID, INK};
use bevy::prelude::*;
use rules::{HZ, Runner};

// The same number keeps its kit when the field is reordered after qualifying.
// Four shared reserves keep this a finite set of opaque materials, even when
// the player changes their helmet between tournaments.
const ICE: u32 = 0x9df8ff;
const PEACH: u32 = 0xffd893;
const LIME: u32 = 0x89eba0;
const AMBER: u32 = 0xffb90a;

fn separation(a: u32, b: u32) -> i32 {
    let channel = |shift: u32| ((a >> shift) & 255) as i32 - ((b >> shift) & 255) as i32;
    channel(0).pow(2) + channel(8).pow(2) + channel(16).pow(2)
}

pub(crate) fn rival_color(id: u8, player_color: u32) -> u32 {
    let (kit, reserve) = match id {
        rules::PLAYER => return player_color,
        5 => (0x09e7f4, PEACH),
        7 => (0xff526c, ICE),
        12 => (0x7537ff, ICE),
        24 => (0x14d596, AMBER),
        28 => (0xff8338, PEACH),
        33 => (0x3681ff, LIME),
        41 => (0xdf25b9, AMBER),
        53 => (0x56b438, ICE),
        62 => (0xb3f03a, ICE),
        81 => (0xbc98ff, PEACH),
        95 => (0xd91c34, LIME),
        _ => (ICE, PEACH),
    };
    if separation(kit, player_color) < 138 * 138 {
        reserve
    } else {
        kit
    }
}

fn smooth(value: f32) -> f32 {
    let t = value.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Follow the simulation clock, not the elapsed time on a particular screen.
// A paused race holds its pose. There is no flash or material swap at impact.
const EXIT_TICKS: u32 = (HZ * 8).div_ceil(15);

#[derive(Default)]
pub(super) struct ExitClock {
    tick: u32,
    fraction: f32,
}

impl ExitClock {
    pub fn fraction(&mut self, tick: u32, accumulator: f64) -> f32 {
        // Game::go resets the accumulator on pause. Hold the sub-frame until
        // the simulation advances, so a nearly vanished rival cannot reappear.
        if tick != self.tick {
            self.tick = tick;
            self.fraction = 0.;
        }
        self.fraction = self
            .fraction
            .max((accumulator as f32 * HZ as f32).clamp(0., 1.));
        self.fraction
    }
}

pub(super) fn departure(r: &Runner, tick: u32, fraction: f32, animate: bool) -> Option<f32> {
    if r.active() {
        return Some(0.);
    }
    if !animate || r.finished {
        return None;
    }
    let age = tick.checked_sub(r.out_tick?)?;
    (age < EXIT_TICKS).then(|| smooth((age as f32 + fraction) / EXIT_TICKS as f32))
}

// Measure across the actual camera line, including bends in the track. A
// passing runner shrinks towards their own feet, with no change to physics.
pub(super) fn track_scale(p: Vec3, hero: Vec3, eye: Vec3) -> f32 {
    let to_eye = (eye - hero).xz();
    let axis = to_eye.normalize_or_zero();
    let offset = (p - hero).xz();
    let along = offset.dot(axis);
    let across = offset.perp_dot(axis).abs();
    let between = smooth((along + 1.25) / 1.1);
    let covered = between * (1. - smooth((across - 0.22) / 0.92));
    let in_view = smooth((to_eye.length() - along - 0.55) / 1.65);
    (1. - 0.92 * covered) * in_view
}

// Compact markers stay by the rail or at the lip of a tile. Never reveal
// the bridge lane, even while an eliminated runner is leaving the race.
pub(super) fn marker(
    brush: &mut Brush,
    index: usize,
    p: Vec3,
    bridge_gap: Option<f32>,
    accent: u32,
    exit: f32,
) {
    let (anchor, diameter, visibility) = if let Some(gap) = bridge_gap {
        let lane = if index.is_multiple_of(2) { -1. } else { 1. };
        let track = ((index - 1) / 2) as f32;
        (
            Vec3::new(lane * (2.165 + track * 0.185), 0.06, p.z),
            0.19,
            smooth((7.5 - gap.abs()) / 1.25),
        )
    } else {
        // Six across, with the remaining five on the opposite lip.
        let i = index - 1;
        let row = if i < 6 { 1. } else { -1. };
        let dx = (i % 6) as f32 * 0.235 - if i < 6 { 0.5875 } else { 0.47 };
        (p + Vec3::new(dx, 0.14, row * 0.69), 0.215, 1.)
    };
    let size = diameter * visibility * (1. - exit);
    if size < 0.001 {
        return;
    }
    brush.at(anchor + Vec3::Y * (0.32 * exit * (1. - exit)), ID);
    brush.ball(Vec3::ZERO, Vec3::splat(size), INK);
    brush.ball(Vec3::Y * (size * 0.3), Vec3::splat(size * 0.78), accent);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Look;
    use rules::{Difficulty, RoundOutcome, Session};
    use std::collections::HashSet;

    #[test]
    fn all_helmets_are_distinct_and_the_shortlist_keeps_its_colours() {
        let mut game = Session::tournament(Difficulty::Rookie, 41, false);
        let ids: Vec<_> = game.runners[1..].iter().map(|r| r.id).collect();
        game.qualified = vec![rules::PLAYER, ids[7], ids[3]];
        game.outcome = RoundOutcome::Qualified;
        assert!(game.next_round());
        let mut palette = HashSet::new();
        for (player, _) in Look::COLORS {
            let field: Vec<_> = ids
                .iter()
                .map(|&id| (id, rival_color(id, player)))
                .collect();
            for (i, &(_, color)) in field.iter().enumerate() {
                assert!(separation(color, player) >= 138 * 138);
                assert!(
                    field[..i]
                        .iter()
                        .all(|&(_, other)| separation(color, other) > 70 * 70)
                );
                palette.insert(color);
            }
            for r in &game.runners[1..] {
                assert!(field.contains(&(r.id, rival_color(r.id, player))));
            }
        }
        assert!(palette.len() <= 15);
    }

    #[test]
    fn exit_is_one_smooth_simulation_interval_and_optional() {
        let mut game = Session::tournament(Difficulty::Pro, 7, false);
        let runner = &mut game.runners[1];
        assert_eq!(departure(runner, 900, 0., false), Some(0.));
        runner.alive = false;
        assert_eq!(departure(runner, 900, 0., true), None);
        runner.out_tick = Some(900);
        assert_eq!(departure(runner, 899, 0., true), None);
        assert_eq!(departure(runner, 900, 0., false), None);
        assert_eq!(departure(runner, 900, 0., true), Some(0.));
        assert!((0.4..=0.7).contains(&(EXIT_TICKS as f32 / HZ as f32)));
        let mut prev = 0.;
        for age in 0..EXIT_TICKS {
            for fraction in [0., 0.5] {
                let t = departure(runner, 900 + age, fraction, true).unwrap();
                assert!((prev..=prev + 0.03).contains(&t) && t < 1.);
                prev = t;
            }
        }
        assert!(prev > 0.99);
        assert_eq!(departure(runner, 900 + EXIT_TICKS, 0., true), None);
        runner.finished = true;
        assert_eq!(departure(runner, 900, 0., true), None);
    }

    #[test]
    fn pausing_and_resuming_cannot_rewind_a_partial_tick() {
        let mut clock = ExitClock::default();
        let previous = clock.fraction(312, 0.75 / HZ as f64);
        assert!(previous > 0.7);
        assert_eq!(clock.fraction(312, 0.), previous);
        assert_eq!(clock.fraction(312, 0.3 / HZ as f64), previous);
        assert_eq!(clock.fraction(313, 0.), 0.);
        assert_eq!(clock.fraction(0, 0.), 0.);
    }

    #[test]
    fn passing_the_camera_line_has_no_visibility_cutoff() {
        let eye = Vec3::new(0., 3.05, 4.64);
        let scale = |x, z| track_scale(Vec3::new(x, 0., z), Vec3::ZERO, eye);
        assert_eq!(scale(0., -2.), 1.);
        assert!(scale(0., 1.) < 0.1);
        assert_eq!(scale(1.5, 1.), 1.);
        assert_eq!(scale(1.5, 5.), 0.);
        for n in -200..500 {
            let x = n as f32 * 0.01;
            assert!((scale(x, 0.5) - scale(x + 0.01, 0.5)).abs() < 0.02);
            assert!((scale(0., x) - scale(0., x + 0.01)).abs() < 0.02);
        }
        let bend = Quat::from_rotation_y(0.6);
        let at = bend * Vec3::Z;
        assert!((track_scale(at, Vec3::ZERO, bend * eye) - scale(0., 1.)).abs() < 1e-5);
    }

    #[test]
    fn compact_markers_hide_the_bridge_lane_and_leave_symbols_clear() {
        let draw = |index, x, gap, exit| {
            let mut items = Vec::new();
            let mut brush = Brush {
                items: &mut items,
                base: Vec3::ZERO,
                q: ID,
            };
            marker(&mut brush, index, Vec3::X * x, gap, ICE, exit);
            assert_eq!(items.len(), 2);
            assert_eq!(items[1].tint, ICE);
            items[0].tr
        };
        let left = draw(1, -1., Some(0.), 0.);
        let right = draw(1, 1., Some(0.), 0.);
        assert_eq!(left, right);
        assert!(left.translation.x.abs() > 2.);
        assert!(draw(1, 1., Some(0.), 0.5).scale.x < left.scale.x);
        let mut centres: Vec<Vec3> = Vec::new();
        for index in 1..=11 {
            let tr = draw(index, 0., None, 0.);
            assert!(tr.translation.z.abs() > 0.67);
            assert!(
                centres
                    .iter()
                    .all(|p| p.distance(tr.translation) > tr.scale.x)
            );
            centres.push(tr.translation);
        }
    }
}
