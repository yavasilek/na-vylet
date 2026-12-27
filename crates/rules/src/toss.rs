//! Ball Toss. A tap samples exactly the direction presented on the preceding
//! frame. The target keeps moving until contact, then stops for the result.
use super::*;

const SPAN: f32 = 3.9;
const REST: u32 = 33;
const GRAVITY: f32 = 9.81;
const BALL_RADIUS: f32 = 0.18;

#[derive(Clone, Copy, Debug)]
struct Throw {
    aim: f32,
    start: u32,
}

#[derive(Clone, Default, Debug)]
pub(super) struct Motion {
    pub hits: usize,
    attempts: usize,
    clock: u32,
    waiting: u32,
    shot: Option<Throw>,
    release: bool,
    feedback: i8,
    rest: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TossState {
    pub hits: usize,
    pub total: usize,
    pub attempts: usize,
    /// Aim, lead and tolerance share the same normalized horizontal axis.
    pub aim: f32,
    pub target: f32,
    pub radius: f32,
    pub can_throw: bool,
    pub on_target: bool,
    pub feedback: i8,
    pub feedback_progress: f32,
    pub ball: Option<[f32; 3]>,
    pub center: [f32; 3],
    pub moving: bool,
    pub flight: f32,
    origin: [f32; 3],
    seconds: f32,
}

impl TossState {
    pub fn radius_m(&self) -> f32 {
        self.radius * SPAN
    }

    pub fn ball_radius(&self) -> f32 {
        BALL_RADIUS
    }

    pub fn intercept(&self) -> [f32; 3] {
        [self.target * SPAN, self.center[1], self.center[2]]
    }

    /// The free-flight solution for constant horizontal velocity and gravity.
    /// The front of the ball touches the target plane exactly at t = 1.
    pub fn trajectory(&self, fraction: f32) -> [f32; 3] {
        let t = fraction.clamp(0., 1.);
        let [x, y, z] = self.origin;
        let rise = 0.5 * GRAVITY * self.seconds * self.seconds * t * (1. - t);
        [
            x + (self.aim * SPAN - x) * t,
            y + (self.center[1] - y) * t + rise,
            z + (self.center[2] + BALL_RADIUS - z) * t,
        ]
    }
}

#[derive(Clone, Debug)]
pub(super) struct Toss {
    side: f32,
    phase: u32,
}

// A triangular aim sweep has constant speed through every sector. The moving
// target eases at its turning points and is independent of the aim phase.
fn sweep(clock: u32, half: u32) -> f32 {
    let t = clock % (half * 2);
    1. - t.abs_diff(half) as f32 * 2. / half as f32
}

fn hit(aim: f32, target: f32, radius: f32) -> bool {
    (aim - target).abs() <= radius
}

fn sweep_ticks(ctx: Context) -> u32 {
    ctx.choose(204, 144)
}

impl Toss {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let mut slot = 0;
        for r in runners {
            if !r.player() {
                let side = if slot % 2 == 0 { -1. } else { 1. };
                r.x = side * (3.7 + (slot / 6) as f32);
                r.z = 0.8 - ((slot / 2) % 3) as f32 * 1.2;
                slot += 1;
            }
        }
        Self {
            side: if mix(ctx.seed, 74) & 1 == 0 { -1. } else { 1. },
            phase: (mix(ctx.seed, 75) % 500) as u32,
        }
    }

    fn target_x(&self, ctx: Context, index: usize, clock: u32) -> f32 {
        let x = if ctx.variant == 1 {
            let t = sweep(clock.wrapping_add(self.phase), ctx.choose(264, 207));
            2.16 * (2. * smooth((t + 1.) * 0.5) - 1.)
        } else {
            [0., 2.22, -2.22][index % 3] * self.side
        };
        x / SPAN
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> TossState {
        let m = &r.toss;
        // A hit is credited immediately, but the next target appears only
        // after the feedback interval, including when this is the final hit.
        let index = m.hits.saturating_sub(usize::from(m.feedback > 0));
        let depth = if ctx.variant == 2 {
            [5.4, 7.1, 8.8, 5.9, 8.3][index % 5]
        } else {
            6.4
        };
        let origin = [r.x + 0.42, 1.22, r.z - 0.22];
        let ticks = (((depth + origin[2] - BALL_RADIUS) / 9.0) * HZ as f32)
            .round()
            .max(1.) as u32;
        let end = m
            .shot
            .map_or(m.clock, |shot| shot.start)
            .wrapping_add(ticks);
        let aim = m
            .shot
            .map_or_else(|| sweep(m.clock, sweep_ticks(ctx)), |shot| shot.aim);
        let target = self.target_x(ctx, index, end);
        let radius = ctx.choose(0.235, 0.18) * if ctx.help { 1.25 } else { 1. };
        let can_throw = r.active() && m.shot.is_none() && !m.release;
        let mut state = TossState {
            hits: m.hits,
            total: ctx.choose(3, 5),
            attempts: m.attempts,
            aim,
            target,
            radius,
            can_throw,
            on_target: can_throw && hit(aim, target, radius),
            feedback: m.feedback,
            feedback_progress: if m.feedback == 0 {
                0.
            } else {
                1. - m.rest as f32 / REST as f32
            },
            ball: None,
            moving: ctx.variant == 1,
            center: [
                self.target_x(ctx, index, m.clock) * SPAN,
                1.9 + (depth - 5.4) * 0.08,
                -depth,
            ],
            flight: m.shot.map_or(0., |shot| {
                m.clock.wrapping_sub(shot.start) as f32 / ticks as f32
            }),
            origin,
            seconds: ticks as f32 * DT,
        };
        if m.shot.is_some() && m.feedback == 0 {
            state.ball = Some(state.trajectory(state.flight));
        }
        state
    }

    fn bot_tap(ctx: Context, r: &Runner, state: &TossState) -> bool {
        let n = state.attempts as u32;
        let delay = r.brain.reaction + (unit(r.brain.seed, 750 + n as u64) * 24.) as u32;
        if r.toss.waiting < delay {
            return false;
        }
        // A mistake changes timing only. The ball and score are resolved by
        // exactly the same trajectory and contact tests as the player's.
        if r.brain.wrong(450 + n) {
            return true;
        }
        // Strong rivals lead the centre a little, slower ones wait until the
        // reticle has crossed it. They still have to wait for their own sweep.
        let half = sweep_ticks(ctx);
        let direction = if r.toss.clock % (2 * half) < half {
            1.
        } else {
            -1.
        };
        let offset = ctx.choose(0.64, 0.52) - 0.96 * r.brain.skill;
        let target = state.target + direction * offset * state.radius;
        hit(state.aim, target, state.radius * 0.23)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        if !input.held && !input.tap {
            r.toss.release = false;
        }
        if r.toss.rest > 0 {
            r.toss.rest -= 1;
            if r.toss.rest == 0 {
                r.toss.feedback = 0;
                r.toss.shot = None;
            }
            return;
        }
        if r.toss.shot.is_some() {
            r.toss.clock = r.toss.clock.wrapping_add(1);
            let state = self.state(ctx, r);
            if state.flight < 1. {
                return;
            }
            r.toss.rest = REST;
            if hit(state.aim, state.target, state.radius) {
                r.toss.feedback = 1;
                r.toss.hits += 1;
                r.s = r.toss.hits as f32;
                if r.toss.hits == state.total {
                    r.finish(ctx.tick, 1.);
                }
            } else {
                r.toss.feedback = -1;
            }
            return;
        }
        let state = self.state(ctx, r);
        let tap = if r.player() {
            state.can_throw && input.tap
        } else {
            Self::bot_tap(ctx, r, &state)
        };
        if tap {
            r.toss.shot = Some(Throw {
                aim: state.aim,
                start: r.toss.clock,
            });
            r.toss.attempts += 1;
            r.toss.release = r.player();
            r.toss.waiting = 0;
        } else {
            r.toss.clock = r.toss.clock.wrapping_add(1);
            r.toss.waiting = r.toss.waiting.saturating_add(1);
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let state = self.state(ctx, r);
        let diameter = state.radius_m() * 2.;
        out.push(Part::floor(0., -4., 11., 13.));
        out.push(Part::new(
            PartKind::Guide,
            state.center,
            [diameter, diameter, 0.1],
        ));
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        match state.feedback {
            1 => "Попадание!",
            -1 => "Мимо! Ещё раз",
            _ if state.ball.is_some() => "Мяч в полёте",
            _ if !state.can_throw => "Отпусти палец",
            _ if state.on_target => "Бросай!",
            _ => "Поймай момент",
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(variant: u8, rookie: bool, seed: u64) -> (Context, Toss, Runner) {
        let ctx = Context {
            seed,
            variant,
            rookie,
            tick: 0,
            free: false,
            help: false,
        };
        let mut player = Runner::new(PLAYER, ctx);
        let track = Toss::new(ctx, std::slice::from_mut(&mut player));
        (ctx, track, player)
    }

    fn tap() -> Input {
        Input {
            tap: true,
            ..Input::default()
        }
    }

    #[test]
    fn every_green_window_predicts_the_actual_impact_including_moving_targets() {
        for variant in 0..3 {
            for rookie in [true, false] {
                let (mut ctx, game, mut player) = setup(variant, rookie, 51);
                let mut hits = 0;
                let mut misses = 0;
                for clock in 0..420 {
                    player.toss.clock = clock;
                    let before = game.state(ctx, &player);
                    let mut trial = player.clone();
                    game.step(ctx, &mut trial, tap());
                    let launch = game.state(ctx, &trial);
                    assert_eq!(launch.ball, Some(before.trajectory(0.)));
                    for _ in 0..HZ {
                        ctx.tick += 1;
                        game.step(ctx, &mut trial, Input::default());
                        if trial.toss.feedback != 0 {
                            break;
                        }
                    }
                    let result = game.state(ctx, &trial);
                    assert_eq!(result.center, before.intercept());
                    assert_eq!(result.feedback, if before.on_target { 1 } else { -1 });
                    assert_eq!(result.hits, usize::from(before.on_target));
                    if before.on_target {
                        hits += 1;
                    } else {
                        misses += 1;
                    }
                    let contact = before.trajectory(1.);
                    assert!((contact[1] - result.center[1]).abs() < 1e-5);
                    assert!((contact[2] - BALL_RADIUS - result.center[2]).abs() < 1e-5);
                    assert!(before.trajectory(0.5)[1] > result.center[1]);
                    for _ in 1..REST {
                        ctx.tick += 1;
                        game.step(ctx, &mut trial, tap());
                        let paused = game.state(ctx, &trial);
                        assert_eq!(paused.center, result.center);
                        assert!(!paused.can_throw && paused.feedback == result.feedback);
                        assert_eq!(paused.attempts, 1);
                    }
                }
                assert!(hits > 0 && misses > 0);
            }
        }
    }

    #[test]
    fn idle_or_held_input_cannot_score_and_a_miss_is_retryable() {
        let (mut ctx, game, mut r) = setup(0, true, 1);
        let mut idle = r.clone();
        for t in 1..=55 * HZ {
            ctx.tick = t;
            game.step(ctx, &mut idle, Input::default());
            game.step(ctx, &mut r, tap());
        }
        assert_eq!(idle.toss.attempts, 0);
        assert_eq!(r.toss.attempts, 1);
        assert_eq!(r.toss.hits, 0);
        assert!(r.active());
        assert!(!game.state(ctx, &r).can_throw);
        game.step(ctx, &mut r, Input::default());
        assert!(game.state(ctx, &r).can_throw);
        game.step(ctx, &mut r, tap());
        assert_eq!(r.toss.attempts, 2);
    }

    #[test]
    fn delayed_reactions_finish_all_layouts_and_assistance_only_widens_the_window() {
        for variant in 0..3 {
            for rookie in [true, false] {
                for seed in 0..24 {
                    let (mut ctx, game, mut player) = setup(variant, rookie, seed);
                    let mut delay = 0;
                    for tick in 1..=ctx.choose(55, 45) * HZ {
                        ctx.tick = tick;
                        let now = game.state(ctx, &player);
                        let help = game.state(Context { help: true, ..ctx }, &player);
                        assert!(help.radius > now.radius);
                        assert_eq!(help.center, now.center);
                        assert_eq!(help.target, now.target);
                        assert!(!now.on_target || help.on_target);
                        delay = if now.on_target { delay + 1 } else { 0 };
                        let input = if delay > ctx.choose(18, 12) {
                            tap()
                        } else {
                            Input::default()
                        };
                        game.step(ctx, &mut player, input);
                        if player.finished {
                            break;
                        }
                    }
                    assert!(
                        player.finished,
                        "variant {variant}, seed {seed}, rookie {rookie}"
                    );
                    assert_eq!(player.toss.hits, ctx.choose(3, 5));
                    assert_eq!(player.toss.attempts, player.toss.hits);
                    assert_eq!(player.finish_tick, Some(ctx.tick));
                }
            }
        }
    }

    #[test]
    fn rivals_throw_independently_from_their_own_stations() {
        let (mut ctx, _, _) = setup(1, true, 93);
        let mut field = NUMBERS.map(|id| Runner::new(id, ctx));
        let game = Toss::new(ctx, &mut field);
        let mut simultaneous = false;
        for t in 1..=55 * HZ {
            ctx.tick = t;
            for runner in &mut field {
                game.step(ctx, runner, Input::default());
            }
            simultaneous |= field
                .iter()
                .filter(|r| game.state(ctx, r).ball.is_some())
                .count()
                >= 2;
        }
        assert!(simultaneous);
        assert_eq!(field[0].toss.attempts, 0);
        for (i, r) in field.iter().enumerate().skip(1) {
            assert!(r.x.abs() > 3.5);
            assert!(
                field[..i]
                    .iter()
                    .all(|other| (r.x, r.z) != (other.x, other.z))
            );
            assert!(r.finished && r.toss.hits == 3);
        }
    }
}
