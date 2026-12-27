//! A vertical descent. All pilots fly the same stages with the same engine.
//! Positions are measured up from the pad, speed is positive downwards.
use super::*;

const REST: u32 = 48;

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) landed: usize,
    missed: usize,
    speed: f32,
    thrust: bool,
    thinking: u32,
    retry: bool,
    rest: u32,
    feedback: i8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanderState {
    pub landed: usize,
    pub total: usize,
    pub missed: usize,
    pub altitude: f32,
    pub start_altitude: f32,
    /// Retain the actual touchdown speed during the feedback interval.
    pub speed: f32,
    pub safe_speed: f32,
    pub brake: bool,
    pub thrust: bool,
    pub feedback: i8,
    pub feedback_progress: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Lander {
    heights: [f32; 3],
    total: usize,
    surface: f32,
    gradient: f32,
    deceleration: f32,
    safe_speed: f32,
}

impl Lander {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        // The comet pulls weakly high above the pad and more strongly
        // near the ground. The engine compensates for the varying pull.
        let (surface, gradient, deceleration, safe_speed) = match ctx.variant {
            0 => (1.14, 0., 1.9, ctx.choose(2.13, 1.73)),
            1 => (1.92, 0., 3.1, ctx.choose(3., 2.35)),
            _ => (1.84, 0.165, 2.35, ctx.choose(2.56, 1.97)),
        };
        let game = Self {
            heights: std::array::from_fn(|i| {
                6.9 + i as f32 * 0.40 + unit(ctx.seed, 450 + i as u64) * 0.09
            }),
            total: ctx.choose(2, 3),
            surface,
            gradient,
            deceleration,
            safe_speed,
        };
        for r in runners {
            game.launch(r);
        }
        game
    }

    fn launch(&self, r: &mut Runner) {
        let m = &mut r.lander;
        r.y = self.heights[m.landed];
        m.speed = 0.65 + 0.34 * m.landed as f32;
        m.thrust = false;
        m.thinking = 0;
        m.feedback = 0;
    }

    fn gravity(&self, height: f32) -> f32 {
        self.surface - self.gradient * height
    }

    fn safe_speed(&self, ctx: Context) -> f32 {
        self.safe_speed * if ctx.help { 1.18 } else { 1. }
    }

    fn brake(&self, ctx: Context, r: &Runner) -> bool {
        let v2 = r.lander.speed * r.lander.speed;
        // Integrate the linear gravity curve to predict a free fall.
        // Once release is safe it stays safe all the way to the pad.
        let impact2 = v2 + (self.gravity(r.y) + self.surface) * r.y;
        let stop_height = r.y - v2 / (2. * self.deceleration);
        let safe2 = self.safe_speed(ctx).powi(2);
        // The stopping height stays constant during a burn. Prompt early
        // enough to allow a delayed press, and reserve a release margin.
        impact2 > 0.88 * safe2 && stop_height <= 0.80 * safe2 / (2. * self.surface)
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> LanderState {
        let m = &r.lander;
        LanderState {
            landed: m.landed,
            total: self.total,
            missed: m.missed,
            altitude: r.y,
            start_altitude: self.heights[m.landed - usize::from(m.feedback > 0)],
            speed: m.speed,
            safe_speed: self.safe_speed(ctx),
            brake: r.active() && m.rest == 0 && self.brake(ctx, r),
            thrust: m.thrust,
            feedback: m.feedback,
            feedback_progress: if m.rest == 0 {
                0.
            } else {
                1. - m.rest.min(REST) as f32 / REST as f32
            },
        }
    }

    fn bot(&self, ctx: Context, r: &mut Runner) -> bool {
        let cue = self.brake(ctx, r);
        let m = &mut r.lander;
        if m.thrust == cue {
            m.thinking = 0;
            return cue;
        }
        let attempt = (m.landed + m.missed) as u32;
        let mut delay = ctx.choose(5, 3)
            + (unit(r.brain.seed, 810 + attempt as u64) * ctx.choose(11., 9.)) as u32;
        if cue && !m.retry && r.brain.wrong(820 + attempt) {
            delay += 32;
        }
        if m.thinking >= delay {
            m.thinking = 0;
            cue
        } else {
            m.thinking += 1;
            m.thrust
        }
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        if r.lander.rest > 0 {
            r.lander.rest -= 1;
            if r.lander.rest == 0 {
                self.launch(r);
            }
            return;
        }
        let player = r.player();
        let held = if player { input.held } else { self.bot(ctx, r) };
        let m = &mut r.lander;
        m.thrust = held;
        let acceleration = if held {
            -self.deceleration
        } else {
            self.gravity(r.y)
        };
        // The regulator holds a hover instead of letting a sustained
        // press reverse the descent or push the ship out of view.
        let dt = if held {
            DT.min(m.speed / self.deceleration)
        } else {
            DT
        };
        let travel = (m.speed + 0.5 * acceleration * dt) * dt;
        if travel < r.y {
            r.y -= travel;
            m.speed = (m.speed + acceleration * dt).max(0.);
            return;
        }
        // Use speed at the exact crossing, not the end of the tick.
        let impact = (m.speed * m.speed + 2. * acceleration * r.y).max(0.).sqrt();
        let fraction = (2. * r.y / ((m.speed + impact).max(f32::EPSILON) * DT)).clamp(0., 1.);
        r.y = 0.;
        m.speed = impact;
        m.thrust = false;
        m.rest = REST;
        m.retry = impact > self.safe_speed(ctx);
        if m.retry {
            m.feedback = -1;
            m.missed += 1;
        } else {
            m.feedback = 1;
            m.landed += 1;
            r.s = m.landed as f32;
            if m.landed == self.total {
                r.finish(ctx.tick, fraction);
            } else if !player {
                // A late burn cuts flight time. Rivals still need to prepare
                // for their next descent, independently of the human pilot.
                m.rest += 30 + r.brain.reaction + (30. * (1. - r.brain.skill)) as u32;
            }
        }
    }

    pub fn parts(&self, _ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::new(PartKind::Disc, [0., -0.2, 0.], [4.8, 0.4, 4.8]));
        out.push(Part::new(
            PartKind::Guide,
            [0., r.y + 1.425, 0.],
            [2.2, 2.85, 1.5],
        ));
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        match state.feedback {
            1 => "Мягкая посадка!",
            -1 => "Слишком быстро! Ещё раз",
            _ if state.brake => "Держи для торможения",
            _ => "Отпусти для снижения",
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(variant: u8, rookie: bool, help: bool, seed: u64) -> Context {
        Context {
            variant,
            rookie,
            help,
            seed,
            tick: 0,
            free: false,
        }
    }

    #[test]
    fn one_delayed_press_per_stage_follows_the_cue() {
        for variant in 0..3 {
            for rookie in [true, false] {
                for help in [false, true] {
                    for seed in 0..8 {
                        let mut ctx = mode(variant, rookie, help, seed);
                        for lag in [0, 8, ctx.choose(22, 14)] {
                            let mut r = Runner::new(PLAYER, ctx);
                            let game = Lander::new(ctx, std::slice::from_mut(&mut r));
                            let (mut held, mut delay, mut presses) = (false, 0, 0);
                            for t in 1..=ctx.choose(60, 50) * HZ {
                                ctx.tick = t;
                                let s = game.state(ctx, &r);
                                if held == s.brake {
                                    delay = 0;
                                } else if delay == lag {
                                    held = s.brake;
                                    presses += usize::from(held);
                                    delay = 0;
                                } else {
                                    delay += 1;
                                }
                                game.step(
                                    ctx,
                                    &mut r,
                                    Input {
                                        held,
                                        ..Input::default()
                                    },
                                );
                                if r.finished {
                                    break;
                                }
                            }
                            let s = game.state(ctx, &r);
                            assert!(r.finished && s.speed <= s.safe_speed, "{ctx:?} {s:?}");
                            assert_eq!((s.landed, s.missed, presses), (s.total, 0, s.total));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn no_free_wins_or_lost_points_and_hover_can_be_released() {
        for variant in 0..3 {
            let mut ctx = mode(variant, true, true, 19);
            let mut r = Runner::new(PLAYER, ctx);
            let game = Lander::new(ctx, std::slice::from_mut(&mut r));
            for t in 1..=10 * HZ {
                ctx.tick = t;
                game.step(
                    ctx,
                    &mut r,
                    Input {
                        held: true,
                        ..Input::default()
                    },
                );
            }
            assert!(r.y > 6. && r.lander.speed < 0.001 && r.lander.landed == 0);
            for _ in 0..10 * HZ {
                ctx.tick += 1;
                let held = game.brake(ctx, &r);
                game.step(
                    ctx,
                    &mut r,
                    Input {
                        held,
                        ..Input::default()
                    },
                );
                if r.lander.landed > 0 {
                    break;
                }
            }
            assert_eq!(r.lander.landed, 1);
            for _ in 0..10 * HZ {
                ctx.tick += 1;
                game.step(ctx, &mut r, Input::default());
                if r.lander.missed > 0 {
                    break;
                }
            }
            let hard = game.state(ctx, &r);
            assert_eq!((hard.landed, hard.missed, hard.feedback), (1, 1, -1));
            assert!(hard.speed > hard.safe_speed && hard.altitude == 0.);
            for _ in 0..REST {
                ctx.tick += 1;
                game.step(ctx, &mut r, Input::default());
            }
            assert_eq!(r.y, hard.start_altitude);
            assert_eq!(r.lander.landed, 1);
        }
    }

    #[test]
    fn bots_complete_but_an_idle_player_does_not() {
        for variant in 0..3 {
            for rookie in [true, false] {
                let mut ctx = mode(variant, rookie, false, 91);
                let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
                let game = Lander::new(ctx, &mut runners);
                for t in 1..=ctx.choose(60, 50) * HZ {
                    ctx.tick = t;
                    for r in &mut runners {
                        game.step(ctx, r, Input::default());
                    }
                }
                assert_eq!(runners[0].lander.landed, 0);
                assert!(runners[0].lander.missed > 1);
                assert!(runners[1..].iter().all(|r| r.finished));
            }
        }
    }
}
