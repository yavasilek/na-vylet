//! Intercept a descending passenger. The boat keeps its last destination
//! after release so both a single touch and continuous steering work.
use super::*;

const REST: u32 = 24;
const SPEED: f32 = 1.55;

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) saved: usize,
    boat: f32,
    goal: f32,
    elapsed: u32,
    rest: u32,
    attempt: u32,
    feedback: i8,
    landing: f32,
    deck_offset: f32,
    drift: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoatState {
    pub saved: usize,
    pub total: usize,
    /// All horizontal coordinates and the catch radius use the playable span.
    pub boat: f32,
    pub bunny: f32,
    pub landing: f32,
    /// Zero at the top and one at the catch line.
    pub flight: f32,
    pub parcel: Option<f32>,
    pub radius: f32,
    pub feedback: i8,
    pub flying: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Boat {
    duration: u32,
    total: usize,
}

impl Motion {
    fn launch(&mut self, ctx: Context) {
        // Each pair requires a rescue on each side. Parking the boat or
        // holding a single point cannot complete the round. Misses get
        // another pass on the same side, with a fresh approach.
        let key = 1800 + u64::from(self.attempt) * 2;
        let left = (mix(ctx.seed, 1700 + self.saved as u64 / 2) & 1) == (self.saved as u64 & 1);
        let margin = 4 + mix(ctx.seed, key) % 24;
        self.landing = (if left { margin } else { 100 - margin }) as f32 / 100.;
        self.drift = if ctx.variant == 1 {
            let span = 0.22 + 0.20 * unit(ctx.seed, key + 1);
            if left { span } else { -span }
        } else {
            0.
        };
        self.elapsed = 0;
        self.feedback = 0;
    }
}

impl Boat {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        for r in runners {
            let mut m = Motion {
                boat: 0.5,
                goal: 0.5,
                ..Motion::default()
            };
            m.launch(ctx);
            r.boat = m;
        }
        Self {
            duration: ctx.choose(150, 112),
            total: ctx.choose(5, 7),
        }
    }

    fn radius(ctx: Context) -> f32 {
        if ctx.help {
            ctx.choose(0.20, 0.16)
        } else {
            ctx.choose(0.15, 0.12)
        }
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> BoatState {
        let m = &r.boat;
        let flight = m.elapsed as f32 / self.duration as f32;
        // Leave the final fifth of the descent straight for fine adjustments.
        let bunny = if m.feedback > 0 {
            // Carry a rescued passenger on deck even when the player
            // immediately turns towards the opposite end of the bay.
            (m.boat + m.deck_offset).clamp(0., 1.)
        } else {
            m.landing + m.drift * (1. - smooth(flight / 0.8))
        };
        BoatState {
            saved: m.saved,
            total: self.total,
            boat: m.boat,
            bunny,
            landing: m.landing,
            flight,
            parcel: (ctx.variant == 2 && m.rest == 0).then_some(1. - bunny),
            radius: Self::radius(ctx),
            feedback: m.feedback,
            flying: m.rest == 0 && r.active(),
        }
    }

    fn bot_goal(&self, ctx: Context, r: &Runner) -> Option<u8> {
        let m = &r.boat;
        let delay = r.brain.reaction;
        if m.elapsed < delay || !(m.elapsed - delay).is_multiple_of(delay) {
            return None;
        }
        // Observe the passenger now, never the future destination. A bias
        // lasts for one approach and does not change the actual catch radius.
        let seen = self.state(ctx, r);
        let key = 3500 + m.attempt;
        let x = if r.brain.wrong(key) {
            seen.parcel.unwrap_or(0.5)
        } else {
            let error = unit(r.brain.seed, u64::from(key)) * 2. - 1.;
            seen.bunny + error * (0.045 + (1. - r.brain.skill) * ctx.choose(0.25, 0.15))
        };
        Some((x.clamp(0., 1.) * 100.).round() as u8)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let command = if r.player() {
            input.tile.filter(|&x| x <= 100)
        } else if r.boat.rest > 0 {
            None
        } else {
            self.bot_goal(ctx, r)
        };
        let m = &mut r.boat;
        if let Some(x) = command {
            m.goal = f32::from(x) / 100.;
        }
        m.boat = approach(m.boat, m.goal, SPEED * DT);
        if m.rest > 0 {
            m.rest -= 1;
            if m.rest == 0 {
                m.attempt += 1;
                m.launch(ctx);
            }
            return;
        }
        m.elapsed += 1;
        if m.elapsed < self.duration {
            return;
        }
        m.rest = REST;
        let offset = (m.boat - m.landing).abs();
        let radius = Self::radius(ctx);
        // Include a touch exactly on either end of the advertised catch area.
        if offset <= radius + f32::EPSILON {
            m.feedback = 1;
            m.deck_offset = m.landing - m.boat;
            m.saved += 1;
            r.s = m.saved as f32;
            if m.saved == self.total {
                // For simultaneous rescues prefer the closest to the centre.
                let fraction = offset / radius;
                r.finish(ctx.tick, fraction);
            }
        } else {
            m.feedback = -1;
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let s = self.state(ctx, r);
        let x = |v: f32| (v - 0.5) * 7.2;
        let y = 1. + 4.72 * (1. - s.flight);
        out.push(Part::new(
            PartKind::Safe,
            [x(s.boat), 0.6, 0.],
            [14.4 * s.radius, 0.8, 0.5],
        ));
        out.push(Part::new(
            PartKind::Guide,
            [x(s.bunny), y + 0.9, 0.],
            [1.02, 1.8, 0.4],
        ));
        if let Some(parcel) = s.parcel {
            out.push(Part::new(PartKind::Wall, [x(parcel), y, 0.], [0.7; 3]));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        match r.boat.feedback {
            1 => "Зайчик на борту!",
            -1 => "Попробуй ещё раз",
            _ if ctx.variant == 1 => "Следи за ветром",
            _ if ctx.variant == 2 => "Лови зайчика",
            _ => "Подведи катер под зайчика",
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steer_to(game: &mut Session, x: f32) {
        game.step(Input {
            tile: Some((100. * x).round() as u8),
            ..Input::default()
        });
    }

    fn coast(game: &mut Session, ticks: u32) {
        for _ in 0..ticks {
            game.step(Input::default());
        }
    }

    #[test]
    fn landing_uses_actual_boat_and_includes_the_drawn_edges() {
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for help in [false, true] {
                for delta in [-0.01, 0., 0.01] {
                    let mut game = Session::training(ArenaId::RescueBoat, level, 17, 0);
                    game.set_assistance(help);
                    let b = game.boat_state().unwrap();
                    assert!(b.flying && b.flight == 0.);
                    assert_eq!(b.bunny, b.landing);
                    let offset = (b.radius + delta) * (0.5 - b.bunny).signum();
                    steer_to(&mut game, b.bunny + offset);
                    let after = game.boat_state().unwrap();
                    assert!((after.boat - 0.5).abs() < 0.03);
                    let until_last = if level == Difficulty::Rookie {
                        148
                    } else {
                        110
                    };
                    coast(&mut game, until_last);
                    assert_eq!(game.boat_state().unwrap().saved, 0);
                    game.step(Input::default());
                    let net = game.boat_state().unwrap();
                    assert_eq!(net.saved, usize::from(delta <= 0.));
                    assert_eq!(net.flight, 1.);
                    assert_eq!(net.feedback, if delta <= 0. { 1 } else { -1 });
                    assert!(!net.flying);
                }
            }
        }
    }

    #[test]
    fn a_parcel_is_a_decoy_and_a_tap_between_flights_is_not_lost() {
        let mut g = Session::training(ArenaId::RescueBoat, Difficulty::Pro, 33, 2);
        let b = g.boat_state().unwrap();
        steer_to(&mut g, b.bunny);
        coast(&mut g, 111);
        assert_eq!(g.boat_state().unwrap().saved, 1);
        steer_to(&mut g, 0.5);
        coast(&mut g, REST - 2);
        let aboard = g.boat_state().unwrap();
        assert_eq!(aboard.bunny, aboard.boat);
        assert!(aboard.parcel.is_none() && !aboard.flying);
        coast(&mut g, 1);
        let next = g.boat_state().unwrap();
        assert_eq!(next.boat, 0.5);
        assert!(next.flying);
        steer_to(&mut g, next.parcel.unwrap());
        coast(&mut g, 111);
        let missed = g.boat_state().unwrap();
        assert_eq!((missed.feedback, missed.saved), (-1, 1));
        coast(&mut g, REST);
        let retry = g.boat_state().unwrap();
        assert_eq!(retry.saved, 1);
        steer_to(&mut g, retry.bunny);
        coast(&mut g, 111);
        assert_eq!(g.boat_state().unwrap().saved, 2);
    }

    #[test]
    fn wind_settles_before_touchdown_and_waiting_in_one_lane_never_wins() {
        for seed in 0..12 {
            let mut g = Session::training(ArenaId::RescueBoat, Difficulty::Rookie, seed, 1);
            g.set_assistance(true);
            let b = g.boat_state().unwrap();
            assert!(b.parcel.is_none() && (b.bunny - b.landing).abs() > 0.21);
            steer_to(&mut g, b.landing);
            coast(&mut g, 119);
            let settled = g.boat_state().unwrap();
            assert_eq!(settled.bunny, b.landing);
            assert!(settled.flying);
            coast(&mut g, 12 * HZ);
            assert_eq!(g.boat_state().unwrap().saved, 1);
        }
    }
}
