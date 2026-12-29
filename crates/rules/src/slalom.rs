//! Gates have fixed longitudinal coordinates. Each leg takes a whole number
//! of ticks, so the projected gate, the physics and the HUD share one clock.
use super::*;

const REACH: f32 = 3.4;
const ICE: f32 = 8.2;
const FIRST: f32 = 15.5;
const GAP: f32 = 13.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlalomState {
    pub passed: usize,
    pub total: usize,
    pub missed: usize,
    /// Lateral positions in slider space (-1..1). Target is the gate centre
    /// at the instant this runner will cross its line, even for moving gates.
    pub x: f32,
    pub aim: f32,
    pub target: f32,
    pub radius: f32,
    pub eta: f32,
    pub feedback: i8,
    /// World metres per slider unit, and full width of the ice.
    pub reach: f32,
    pub ice_width: f32,
    /// Actual [x,z] centres now. Previous, active, then up to two more pairs.
    pub gates: [Option<[f32; 2]>; 4],
}

impl SlalomState {
    pub fn in_lane(&self) -> bool {
        clears_gate((self.x - self.target).abs(), self.radius)
    }
}

fn clears_gate(error: f32, clearance: f32) -> bool {
    // Both edges count, including the rounding error of (target ± radius).
    error <= clearance + f32::EPSILON
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    passed: usize,
    missed: usize,
    x: f32,
    aim: f32,
    speed: f32,
    start: u32,
    arrival: u32,
    feedback: i8,
}

impl Motion {
    fn gate(&self) -> usize {
        self.passed + self.missed
    }

    fn glide(&mut self) {
        // Bounded acceleration and stopping distance in slider units. A tap
        // changes only the destination. Releasing does not snap or recenter.
        const ACCEL: f32 = 18.;
        const MAX_SPEED: f32 = 2.4;
        let delta = self.aim - self.x;
        let brake = (2. * ACCEL * delta.abs()).sqrt();
        let desired = delta.signum() * brake.min(MAX_SPEED);
        self.speed = approach(self.speed, desired, ACCEL * DT);
        let step = self.speed * DT;
        if step * delta >= 0. && step.abs() >= delta.abs() {
            self.x = self.aim;
            self.speed = 0.;
        } else {
            self.x = (self.x + step).clamp(-1., 1.);
            if self.x.abs() >= 1. {
                self.speed = 0.;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Slalom {
    total: usize,
    mirror: f32,
}

fn line(index: usize) -> f32 {
    FIRST + GAP * index as f32
}

fn radius(ctx: Context) -> f32 {
    ctx.choose(0.295, 0.225) + if ctx.help { 0.06 } else { 0. }
}

impl Slalom {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        for r in runners {
            let x = if r.player() { 0. } else { r.brain.side * 0.78 };
            r.slalom = Motion {
                x,
                aim: x,
                arrival: ctx.choose(180, 150),
                ..Motion::default()
            };
            r.d = x * REACH;
            r.s = 0.;
            r.line_pose();
        }
        Self {
            total: ctx.choose(6, 9),
            mirror: if mix(ctx.seed, 0) & 1 == 0 { -1. } else { 1. },
        }
    }

    fn centre(&self, ctx: Context, index: usize, tick: u32) -> f32 {
        // Even the innermost sliding gate with assistance leaves the middle
        // of the track outside its opening. There is no idle practice win.
        let key = 1 + index as u64 * 3;
        let random = unit(ctx.seed, key);
        let (turn, width) = match ctx.variant {
            1 => (index, 0.48 + random * 0.165),
            2 => {
                let half = ctx.choose(135, 98) + mix(ctx.seed, key + 1) % 25;
                let phase = (tick as u64 + mix(ctx.seed, key + 2) % (2 * half)) % (2 * half);
                let sweep = smooth(phase.abs_diff(half) as f32 / half as f32);
                (index, 0.39 + 0.04 * random + 0.21 * sweep)
            }
            _ => {
                let inner = index.is_multiple_of(2);
                (
                    index / 2,
                    if inner {
                        0.43 + 0.06 * random
                    } else {
                        0.60 + 0.045 * random
                    },
                )
            }
        };
        self.mirror
            * if turn.is_multiple_of(2) {
                width
            } else {
                -width
            }
    }

    fn steer_bot(&self, ctx: Context, r: &Runner, target: f32) -> f32 {
        let key = r.slalom.gate() as u32;
        if ctx.tick - r.slalom.start < r.brain.reaction {
            return r.slalom.aim;
        }
        // Bots see the same projected opening, and wait for their reaction
        // before steering. A poor read aims too close to the centre line.
        let raw = unit(r.brain.seed, 400 + key as u64);
        let error = if r.brain.wrong(key) {
            -target.signum() * (radius(ctx) + 0.05 + raw * 0.14)
        } else {
            let side = if mix(r.brain.seed, 800 + key as u64) & 1 == 0 {
                -1.
            } else {
                1.
            };
            // Aim error is a physical distance. Narrowing the gates on Pro
            // cannot also steer the bots closer to their centre.
            side * 0.40 * (0.10 + raw * 0.90) * (1. - 0.66 * r.brain.skill)
        };
        (target + error).clamp(-1., 1.)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        let index = r.slalom.gate();
        let target = self.centre(ctx, index, r.slalom.arrival);
        if r.player() {
            if input.held && input.x.is_finite() {
                r.slalom.aim = input.x.clamp(-1., 1.);
            }
        } else {
            r.slalom.aim = self.steer_bot(ctx, r, target);
        }
        let m = &mut r.slalom;
        m.glide();
        r.d = m.x * REACH;
        let start = if index == 0 { 0. } else { line(index - 1) };
        let fraction = (ctx.tick - m.start) as f32 / (m.arrival - m.start) as f32;
        r.s = start + (line(index) - start) * fraction;
        r.line_pose();
        if ctx.tick < r.slalom.arrival {
            return;
        }
        let m = &mut r.slalom;
        let error = (m.x - target).abs();
        let clearance = radius(ctx);
        m.start = ctx.tick;
        if clears_gate(error, clearance) {
            m.passed += 1;
            m.feedback = 1;
            if m.passed == self.total {
                r.finish(ctx.tick, 1.);
                return;
            }
        } else {
            m.missed += 1;
            m.feedback = -1;
        }
        // A clean line carries more speed into the next leg. This also
        // distinguishes equally successful runners by accuracy, not by seed.
        let cost = (18. * (error / clearance).min(1.)).round() as u32;
        m.arrival = ctx.tick + ctx.choose(144, 111) + cost;
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> SlalomState {
        let m = &r.slalom;
        let index = m.gate();
        let gates = std::array::from_fn(|slot| {
            let i = (index + slot).checked_sub(1)?;
            (i < self.total + m.missed).then(|| [self.centre(ctx, i, ctx.tick) * REACH, -line(i)])
        });
        SlalomState {
            passed: m.passed,
            total: self.total,
            missed: m.missed,
            x: m.x,
            aim: m.aim,
            target: if r.finished {
                m.x
            } else {
                self.centre(ctx, index, m.arrival)
            },
            radius: radius(ctx),
            eta: m.arrival.saturating_sub(ctx.tick) as f32 * DT,
            feedback: if ctx.tick - m.start < 36 {
                m.feedback
            } else {
                0
            },
            reach: REACH,
            ice_width: ICE,
            gates,
        }
    }

    pub fn parts(&self, _ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::floor(0., r.z - 28., ICE, 78.));
    }

    pub fn hint(&self, _ctx: Context, r: &Runner) -> String {
        if r.finished {
            "Финиш!"
        } else {
            "Веди ползунок к метке"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(rookie: bool, variant: u8, seed: u64) -> Context {
        Context {
            rookie,
            variant,
            seed,
            tick: 0,
            free: true,
            help: false,
        }
    }

    fn player(ctx: Context) -> (Slalom, Runner) {
        let mut r = Runner::new(PLAYER, ctx);
        let slope = Slalom::new(ctx, std::slice::from_mut(&mut r));
        (slope, r)
    }

    fn tick(ctx: &mut Context, slope: &Slalom, r: &mut Runner, x: Option<f32>) {
        ctx.tick += 1;
        slope.step(
            *ctx,
            r,
            Input {
                held: x.is_some(),
                x: x.unwrap_or(0.),
                ..Input::default()
            },
        );
    }

    // Deliberately give the player time to read the next target before
    // tapping once, then release until the gate line.
    fn take(ctx: &mut Context, slope: &Slalom, r: &mut Runner, x: f32) {
        let arrive = r.slalom.arrival;
        let read = ctx.tick + ctx.choose(45, 32);
        while ctx.tick < read {
            tick(ctx, slope, r, None);
        }
        tick(ctx, slope, r, Some(x));
        while ctx.tick < arrive {
            tick(ctx, slope, r, None);
        }
    }

    #[test]
    fn every_projected_gate_is_reachable_with_one_tap_after_a_delay() {
        for rookie in [true, false] {
            for variant in 0..3 {
                for seed in 0..32 {
                    let mut ctx = context(rookie, variant, seed);
                    ctx.help = seed.is_multiple_of(2);
                    let (slope, mut r) = player(ctx);
                    let total = ctx.choose(6, 9);
                    for i in 0..total {
                        let before = slope.state(ctx, &r);
                        assert_eq!(before.total, total);
                        assert!(before.target.abs() > before.radius);
                        assert!(before.target.abs() + before.radius <= 1.);
                        assert!(
                            (before.eta * HZ as f32 - (r.slalom.arrival - ctx.tick) as f32).abs()
                                < 1e-4
                        );
                        take(&mut ctx, &slope, &mut r, before.target);
                        let after = slope.state(ctx, &r);
                        assert_eq!(after.passed, i + 1);
                        assert_eq!(after.missed, 0);
                        assert_eq!(after.feedback, 1);
                        assert_eq!(after.gates[0], Some([r.x, r.z]));
                        assert_eq!(after.x, before.target);
                        assert_eq!(after.aim, before.target);
                    }
                    let end = slope.state(ctx, &r);
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                    assert_eq!(end.eta, 0.);
                    assert!(end.gates[1..].iter().all(Option::is_none));
                    assert!(ctx.tick < ctx.choose(55, 45) * HZ);
                }
            }
        }
    }

    #[test]
    fn moving_gate_shares_world_clock_but_forecasts_each_arrival() {
        let mut centred = context(false, 2, 5);
        let mut wide = centred;
        let (slope, mut a) = player(centred);
        let mut b = a.clone();
        let first = slope.state(centred, &a);
        take(&mut centred, &slope, &mut a, first.target);
        take(&mut wide, &slope, &mut b, first.target + first.radius);
        assert_eq!(a.slalom.passed, b.slalom.passed);
        assert_eq!(b.slalom.arrival - a.slalom.arrival, 18);
        let early = slope.state(centred, &a);
        let late = slope.state(wide, &b);
        let mut moved = false;
        for _ in 0..90 {
            tick(&mut centred, &slope, &mut a, None);
            tick(&mut wide, &slope, &mut b, None);
            let now = slope.state(centred, &a);
            let other = slope.state(wide, &b);
            assert_eq!(now.gates, other.gates);
            moved |= now.gates[1] != early.gates[1];
            assert_eq!(now.target, early.target);
            assert_eq!(other.target, late.target);
        }
        assert!(moved);
    }

    #[test]
    fn idle_never_scores_in_untimed_practice_even_with_assistance() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant, 72);
                ctx.help = true;
                let (slope, mut r) = player(ctx);
                for _ in 0..180 * HZ {
                    tick(&mut ctx, &slope, &mut r, None);
                }
                let state = slope.state(ctx, &r);
                assert!(r.active() && state.missed > 60);
                assert_eq!(state.passed, 0);
                assert_eq!((r.x, state.aim), (0., 0.));
                assert!(state.gates[1].unwrap()[1] < r.z);
            }
        }
    }

    #[test]
    fn missing_the_last_gate_preserves_progress_and_extends_the_run() {
        let mut ctx = context(true, 2, 96);
        let (slope, mut r) = player(ctx);
        for _ in 1..slope.total {
            let target = slope.state(ctx, &r).target;
            take(&mut ctx, &slope, &mut r, target);
        }
        let last = slope.state(ctx, &r);
        assert!(last.gates[2].is_none());
        take(&mut ctx, &slope, &mut r, 0.);
        let extra = slope.state(ctx, &r);
        assert_eq!(extra.passed, last.passed);
        assert_eq!((extra.feedback, extra.missed), (-1, 1));
        assert_eq!(extra.gates[1].unwrap()[1], r.z - GAP);
        assert!(r.active());
        for _ in 0..36 {
            tick(&mut ctx, &slope, &mut r, None);
        }
        assert_eq!(slope.state(ctx, &r).feedback, 0);
        take(&mut ctx, &slope, &mut r, extra.target);
        assert!(r.finished);
        assert_eq!(r.s, line(slope.total));
    }

    #[test]
    fn clearance_is_inclusive_on_both_sides_and_only_help_extends_it() {
        for rookie in [true, false] {
            for sign in [-1., 1.] {
                for (delta, help, expected) in [
                    (0., false, 1),
                    (0.001, false, 0),
                    (0.05, true, 1),
                    (0.061, true, 0),
                ] {
                    let mut ctx = context(rookie, 2, 47);
                    let offset = radius(ctx) + delta;
                    ctx.help = help;
                    let (slope, mut r) = player(ctx);
                    let target = slope.state(ctx, &r).target;
                    take(&mut ctx, &slope, &mut r, target + sign * offset);
                    assert_eq!(r.slalom.passed, expected);
                }
            }
        }
    }

    #[test]
    fn slider_matches_gate_contact_at_both_edges() {
        for rookie in [true, false] {
            for variant in 0..3 {
                for seed in 0..16 {
                    let mut ctx = context(rookie, variant, seed);
                    ctx.help = seed.is_multiple_of(2);
                    let (slope, r) = player(ctx);
                    let s = slope.state(ctx, &r);
                    ctx.tick = r.slalom.arrival - 1;
                    for side in [-1., 1.] {
                        for delta in [0., 0.0001] {
                            let mut trial = r.clone();
                            trial.slalom.x = s.target + side * (s.radius + delta);
                            trial.slalom.aim = trial.slalom.x;
                            let shown = slope.state(ctx, &trial).in_lane();
                            let mut now = ctx;
                            tick(&mut now, &slope, &mut trial, None);
                            assert_eq!(shown, delta == 0.);
                            assert_eq!(shown, trial.slalom.passed == 1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn aim_persists_after_release_and_reversal_has_bounded_motion() {
        let mut ctx = context(false, 0, 13);
        let (slope, mut r) = player(ctx);
        tick(&mut ctx, &slope, &mut r, Some(3.));
        assert!(r.slalom.x > 0. && r.slalom.x < 0.01);
        assert_eq!(r.slalom.aim, 1.);
        for _ in 0..8 {
            tick(&mut ctx, &slope, &mut r, None);
        }
        tick(&mut ctx, &slope, &mut r, Some(-1.));
        for _ in 0..60 {
            let x = r.slalom.x;
            tick(&mut ctx, &slope, &mut r, None);
            assert!((r.slalom.x - x).abs() <= 2.4 * DT + 1e-6);
            assert!(r.slalom.x.abs() <= 1.);
        }
        assert_eq!((r.slalom.x, r.slalom.aim), (-1., -1.));
    }

    #[test]
    fn bots_share_gate_motion_and_physics_but_control_their_own_line() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant, 807);
                ctx.free = false;
                let mut racers = NUMBERS.map(|id| Runner::new(id, ctx));
                let slope = Slalom::new(ctx, &mut racers);
                let mut reversed = racers.clone();
                for t in 1..=ctx.choose(55, 45) * HZ {
                    ctx.tick = t;
                    for r in racers.iter_mut().chain(reversed.iter_mut().rev()) {
                        if !r.active() {
                            continue;
                        }
                        let x = r.x;
                        slope.step(ctx, r, Input::default());
                        assert!((r.x - x).abs() <= REACH * 2.4 * DT + 1e-6);
                    }
                    if racers[1..].iter().all(|r| r.finished) {
                        break;
                    }
                }
                assert!(racers[0].active());
                for (a, b) in racers[1..].iter().zip(&reversed[1..]) {
                    assert!(a.finished);
                    assert_eq!(a.finish_tick, b.finish_tick);
                    assert_eq!(slope.state(ctx, a), slope.state(ctx, b));
                }
            }
        }
    }
}
