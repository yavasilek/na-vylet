//! Drag the boat, release over a clear path, then wait for the winch.
//! The preview, drop, reef interception and opponents share one path.
use super::*;
use std::f32::consts::TAU;

const REACH: f32 = 3.6;
const HOOK: f32 = 6.30;
const GRIP: f32 = 0.67;
const CLAMP: u32 = 7;
const REST: u32 = 21;

#[derive(Clone, Copy, Debug)]
struct Drop {
    age: u32,
    contact: u32,
    blocked: bool,
    caught: bool,
}

impl Drop {
    fn home(self) -> u32 {
        self.contact * 2 + CLAMP
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) collected: usize,
    missed: usize,
    clock: u32,
    waiting: u32,
    holding: bool,
    drop: Option<Drop>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreasureState {
    pub collected: usize,
    pub total: usize,
    pub missed: usize,
    pub can_aim: bool,
    pub holding: bool,
    /// Boat, recommended position and tolerance are all in input units.
    pub boat: f32,
    pub target: f32,
    pub radius: f32,
    pub on_target: bool,
    /// The boat's actual path when steering or aligned, otherwise the recommended path.
    pub blocked: bool,
    pub chest: [f32; 3],
    pub magnet: [f32; 3],
    pub returning: bool,
    pub carrying: bool,
    pub feedback: i8,
    pub feedback_progress: f32,
    pub seabed: [f32; 3],
    pub jelly: Option<[f32; 3]>,
    pub drift: f32,
    pub progress: f32,
    pull: bool,
}

impl TreasureState {
    pub fn trajectory(&self, t: f32) -> [f32; 3] {
        let u = t.clamp(0., 1.);
        let mut x = (self.boat * REACH + self.drift * u * u).clamp(-4.36, 4.36);
        // The magnet centres itself on the latch only within capture range.
        if self.pull {
            x += (self.seabed[0] - x) * smooth(((u - 0.81) / 0.19).clamp(0., 1.));
        }
        [x, HOOK - (HOOK - self.seabed[1] - GRIP) * u, 0.]
    }
}

#[derive(Clone, Copy, Debug)]
struct Site {
    target: f32,
    drift: f32,
    chest: [f32; 3],
    ticks: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Treasure {
    sites: [Site; 6],
    phase: u32,
    total: usize,
}

impl Treasure {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let side = if mix(ctx.seed, 921) & 1 == 0 { 1. } else { -1. };
        let sites = std::array::from_fn(|i| {
            let aim = side
                * ([2.25, -2.26, 0.23, -1.73, 2.57, -0.55][i]
                    + 0.29 * (unit(ctx.seed, 930 + i as u64) - 0.5));
            let y = [1.04, 1.97, 0.47, 1.49, 0.69, 2.09][i] + 0.09 * unit(ctx.seed, 940 + i as u64);
            let drift = if ctx.variant == 1 {
                -aim.signum() * (0.93 + (HOOK - y - GRIP) * 0.085)
            } else {
                0.
            };
            Site {
                target: aim / REACH,
                drift,
                chest: [aim + drift, y, 0.],
                ticks: ((HOOK - y - GRIP) / 0.108).ceil() as u32,
            }
        });
        for r in runners {
            r.y = 7.;
        }
        // Ready freezes the clock until the first touch. Start the jelly on
        // the opposite side so even a slow first drag has a clear path.
        let period = Self::period(ctx);
        let opposite = if side > 0. {
            3 * period / 4
        } else {
            period / 4
        };
        Self {
            sites,
            phase: opposite - 8 + (mix(ctx.seed, 950) % 17) as u32,
            total: ctx.choose(4, 6),
        }
    }

    fn period(ctx: Context) -> u32 {
        ctx.choose(294, 230)
    }

    fn jelly(&self, ctx: Context, clock: u32) -> [f32; 3] {
        let period = Self::period(ctx);
        let t = TAU * (clock.wrapping_add(self.phase) % period) as f32 / period as f32;
        [3.13 * t.sin(), 4.36, 0.]
    }

    // Predict first contact only on the lowering stroke. Once caught,
    // treasure cannot be lost. The jelly swims behind the rising cargo.
    fn intercept(&self, ctx: Context, site: Site, boat: f32, clock: u32) -> Option<u32> {
        if ctx.variant != 2 {
            return None;
        }
        let reach = if ctx.help { 0.67 } else { 0.81 };
        for t in 1..=site.ticks {
            let y = HOOK - (HOOK - site.chest[1] - GRIP) * (t as f32 / site.ticks as f32);
            let dy = y - 4.36;
            if dy.abs() > reach {
                continue;
            }
            let dx = self.jelly(ctx, clock.wrapping_add(t))[0] - boat * REACH;
            if dx * dx + dy * dy <= reach * reach {
                return Some(t);
            }
        }
        None
    }

    fn radius(ctx: Context) -> f32 {
        (ctx.choose(0.83, 0.64) + if ctx.help { 0.24 } else { 0. }) / REACH
    }

    fn aligned(boat: f32, target: f32, radius: f32) -> bool {
        // The guide's inclusive endpoints round once on the way to world
        // coordinates and back to input units.
        (boat - target).abs() <= radius + f32::EPSILON
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> TreasureState {
        let m = &r.treasure;
        let delivered = m.drop.is_some_and(|d| d.caught && d.age >= d.home());
        let site = self.sites[m.collected - usize::from(delivered)];
        let boat = r.x / REACH;
        let radius = Self::radius(ctx);
        let can_aim = r.active() && m.drop.is_none();
        let aligned = Self::aligned(boat, site.target, radius);
        // Keyboard steering can stop before the cast. While within reach,
        // the warning must still predict the drop from this position.
        let selected = if m.holding || aligned {
            boat
        } else {
            site.target
        };
        let blocked = m.drop.map_or_else(
            || self.intercept(ctx, site, selected, m.clock).is_some(),
            |d| d.blocked,
        );
        let on_target = can_aim && aligned && !blocked;
        let mut state = TreasureState {
            collected: m.collected,
            total: self.total,
            missed: m.missed,
            can_aim,
            holding: m.holding,
            boat,
            target: site.target,
            radius,
            on_target,
            blocked,
            chest: site.chest,
            magnet: [r.x, HOOK, 0.],
            returning: false,
            carrying: false,
            feedback: 0,
            feedback_progress: 0.,
            seabed: site.chest,
            jelly: (ctx.variant == 2).then(|| self.jelly(ctx, m.clock)),
            drift: site.drift,
            progress: 0.,
            pull: m.drop.map_or(aligned, |d| d.caught),
        };
        if let Some(d) = m.drop {
            let travel = d
                .age
                .min(d.contact)
                .saturating_sub(d.age.saturating_sub(d.contact + CLAMP));
            state.progress = travel as f32 / site.ticks as f32;
            state.magnet = state.trajectory(state.progress);
            if d.age >= d.contact {
                state.returning = true;
                state.carrying = d.caught;
                state.feedback = if d.caught { 1 } else { -1 };
                state.feedback_progress =
                    (d.age - d.contact) as f32 / (d.contact + CLAMP + REST) as f32;
                if d.caught {
                    state.chest = [state.magnet[0], state.magnet[1] - GRIP, 0.];
                }
                if let Some(jelly) = &mut state.jelly {
                    jelly[2] = -1.65
                        * ((d.age - d.contact) as f32 / CLAMP as f32).min(1.)
                        * ((d.home() + REST - d.age) as f32 / REST as f32).min(1.);
                }
            }
        }
        state
    }

    fn bot(&self, ctx: Context, r: &Runner, site: Site) -> Input {
        let m = &r.treasure;
        let attempt = (m.collected + m.missed) as u32;
        let delay = r.brain.reaction + ctx.choose(42, 26) + (24. * (1. - r.brain.skill)) as u32;
        let error = r.brain.wrong(961 + attempt);
        let amount = if error {
            1.18
        } else {
            unit(r.brain.seed, 981 + attempt as u64) * 0.68
        };
        let x = site.target - site.target.signum() * amount * Self::radius(ctx);
        let tap = m.waiting >= delay && (error || self.intercept(ctx, site, x, m.clock).is_none());
        Input {
            held: !tap && m.waiting >= r.brain.reaction,
            x,
            tap,
            ..Input::default()
        }
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        if let Some(d) = &mut r.treasure.drop {
            d.age += 1;
            r.treasure.clock = r.treasure.clock.wrapping_add(1);
            if d.age == d.home() {
                if d.caught {
                    r.treasure.collected += 1;
                    r.s = r.treasure.collected as f32;
                    if r.treasure.collected == self.total {
                        r.finish(ctx.tick, 1.);
                    }
                } else {
                    r.treasure.missed += 1;
                }
            } else if d.age == d.home() + REST {
                r.treasure.drop = None;
            }
            return;
        }
        let site = self.sites[r.treasure.collected];
        let control = if r.player() {
            input
        } else {
            self.bot(ctx, r, site)
        };
        let m = &mut r.treasure;
        m.holding = control.held && !control.preview;
        let release = control.tap && !control.held && !control.preview;
        if m.holding || release {
            r.x = control.x.clamp(-1., 1.) * REACH;
        }
        // A release carries its own last coordinate. Losing focus without
        // a release message cannot silently turn a drag into a drop.
        if release {
            let boat = r.x / REACH;
            let stop = self.intercept(ctx, site, boat, m.clock);
            m.drop = Some(Drop {
                age: 0,
                contact: stop.unwrap_or(site.ticks),
                blocked: stop.is_some(),
                caught: stop.is_none() && Self::aligned(boat, site.target, Self::radius(ctx)),
            });
            m.waiting = 0;
        } else {
            m.clock = m.clock.wrapping_add(1);
            m.waiting = m.waiting.saturating_add(1);
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let s = self.state(ctx, r);
        out.push(Part::new(PartKind::Guide, s.chest, [1.49, 0.86, 0.91]));
        out.push(Part::new(PartKind::Rope, s.magnet, [0.57, 0.49, 0.35]));
        if let Some(jelly) = s.jelly {
            out.push(Part::new(PartKind::Warning, jelly, [1.1, 1.1, 0.8]));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let s = self.state(ctx, r);
        match s.feedback {
            1 => "Поднимаем клад!",
            -1 if s.blocked => "Медуза! Попробуй ещё",
            -1 => "Мимо! Попробуй ещё",
            _ if !s.can_aim => "Магнит опускается",
            _ if s.blocked => "Подожди, пока медуза уплывёт",
            _ if s.holding && s.on_target => "Отпусти палец!",
            _ if s.drift != 0. => "Совмести пунктир с сундуком",
            _ => "Подведи лодку к сундуку",
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(variant: u8, rookie: bool, seed: u64) -> Context {
        Context {
            seed,
            variant,
            rookie,
            tick: 0,
            free: false,
            help: false,
        }
    }

    fn tap(x: f32) -> Input {
        Input {
            x,
            tap: true,
            ..Input::default()
        }
    }

    #[test]
    fn both_edges_of_the_capture_band_count_for_preview_and_release() {
        for variant in 0..3 {
            for rookie in [true, false] {
                for help in [true, false] {
                    for seed in 0..32 {
                        let mut ctx = mode(variant, rookie, seed);
                        ctx.help = help;
                        let mut r = Runner::new(PLAYER, ctx);
                        let game = Treasure::new(ctx, std::slice::from_mut(&mut r));
                        let s = game.state(ctx, &r);
                        for side in [-1., 1.] {
                            for offset in [0., 0.0001] {
                                let mut trial = r.clone();
                                let x = s.target + side * (s.radius + offset);
                                game.step(
                                    ctx,
                                    &mut trial,
                                    Input {
                                        held: true,
                                        x,
                                        ..Input::default()
                                    },
                                );
                                let preview = game.state(ctx, &trial);
                                assert!(!preview.blocked);
                                assert_eq!(preview.on_target, offset == 0., "{ctx:?} {x}");
                                game.step(ctx, &mut trial, tap(x));
                                assert_eq!(trial.treasure.drop.unwrap().caught, offset == 0.);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn an_aligned_boat_keeps_the_same_reef_prediction_after_steering_stops() {
        let ctx = mode(2, false, 34);
        let mut r = Runner::new(PLAYER, ctx);
        let game = Treasure::new(ctx, std::slice::from_mut(&mut r));
        let start = game.state(ctx, &r);
        r.x = (start.target + 0.8 * start.radius) * REACH;
        for time in 0..Treasure::period(ctx) {
            r.treasure.clock = time;
            let s = game.state(ctx, &r);
            let mut trial = r.clone();
            game.step(ctx, &mut trial, tap(s.boat));
            let drop = trial.treasure.drop.unwrap();
            assert_eq!(s.on_target, drop.caught);
            assert_eq!(s.blocked, drop.blocked, "clock={time}");
        }
    }

    #[test]
    fn first_reef_chest_is_clear_before_input_and_during_initial_drag() {
        for rookie in [true, false] {
            for seed in 0..256 {
                let ctx = mode(2, rookie, seed);
                let mut r = Runner::new(PLAYER, ctx);
                let game = Treasure::new(ctx, std::slice::from_mut(&mut r));
                for clock in 0..=36 {
                    r.treasure.clock = clock;
                    let s = game.state(ctx, &r);
                    assert!(s.can_aim && !s.blocked, "{rookie} {seed} {clock}");
                }
            }
        }
    }

    #[test]
    fn every_site_can_be_won_by_its_visible_route_and_only_on_delivery() {
        for seed in 0..24 {
            for variant in 0..3 {
                for rookie in [true, false] {
                    let mut ctx = mode(variant, rookie, seed);
                    let mut r = Runner::new(PLAYER, ctx);
                    let game = Treasure::new(ctx, std::slice::from_mut(&mut r));
                    ctx.help = seed % 2 == 0;
                    let mut carrying = false;
                    for t in 1..=50 * HZ {
                        ctx.tick = t;
                        let s = game.state(ctx, &r);
                        assert!(s.target.abs() < 1. && s.magnet[1] >= s.seabed[1]);
                        let input = if s.can_aim && !s.blocked {
                            tap(s.target)
                        } else {
                            Input::default()
                        };
                        game.step(ctx, &mut r, input);
                        let next = game.state(ctx, &r);
                        assert_eq!(next.missed, 0);
                        if next.collected > s.collected {
                            assert!(carrying && next.progress == 0.);
                            carrying = false;
                        } else if next.carrying && next.progress > 0. {
                            carrying = true;
                            assert_eq!(next.magnet[0], next.chest[0]);
                            assert!((next.chest[1] + GRIP - next.magnet[1]).abs() < 0.0001);
                        }
                        if r.finished {
                            break;
                        }
                    }
                    assert!(r.finished && r.treasure.collected == ctx.choose(4, 6));
                }
            }
        }
    }

    #[test]
    fn final_position_wins_over_drag_and_cancel_never_drops() {
        let ctx = mode(1, true, 41);
        let mut r = Runner::new(PLAYER, ctx);
        let game = Treasure::new(ctx, std::slice::from_mut(&mut r));
        let start = game.state(ctx, &r);
        let drag = Input {
            held: true,
            ..tap(-start.target)
        };
        for input in [
            drag,
            Input::default(),
            drag,
            Input {
                preview: true,
                ..tap(start.target)
            },
            drag,
        ] {
            game.step(ctx, &mut r, input);
            assert!(game.state(ctx, &r).can_aim);
        }
        game.step(ctx, &mut r, tap(start.target));
        let path = game.state(ctx, &r);
        assert!(!path.can_aim && path.drift.abs() > 1.);
        for _ in 0..150 {
            game.step(ctx, &mut r, drag);
            let now = game.state(ctx, &r);
            assert_eq!(now.magnet, path.trajectory(now.progress));
            if now.collected == 1 {
                return;
            }
        }
        panic!("the chest never reached the boat")
    }

    #[test]
    fn reef_preview_predicts_the_magnet_turnaround_and_retries_preserve_the_chest() {
        let ctx = mode(2, false, 34);
        let mut r = Runner::new(PLAYER, ctx);
        let game = Treasure::new(ctx, std::slice::from_mut(&mut r));
        let target = game.state(ctx, &r).target;
        let mut seen = [false; 2];
        for time in 0..230 {
            r.treasure.clock = time;
            game.step(
                ctx,
                &mut r,
                Input {
                    held: true,
                    x: target,
                    ..Input::default()
                },
            );
            let before = game.state(ctx, &r);
            assert_ne!(before.blocked, before.on_target);
            seen[usize::from(before.blocked)] = true;
            let mut copy = r.clone();
            game.step(ctx, &mut copy, tap(target));
            for _ in 0..160 {
                game.step(ctx, &mut copy, Input::default());
                let s = game.state(ctx, &copy);
                if s.can_aim {
                    break;
                }
                if s.feedback < 0 && s.feedback_progress == 0. {
                    let p = s.jelly.unwrap();
                    assert!((s.magnet[0] - p[0]).hypot(s.magnet[1] - p[1]) <= 0.811);
                }
            }
            let after = game.state(ctx, &copy);
            assert_eq!(after.collected, usize::from(before.on_target));
            assert_eq!(after.missed, usize::from(before.blocked));
            if before.blocked {
                assert_eq!(after.chest, before.chest);
            }
        }
        assert_eq!(seen, [true, true]);
    }

    #[test]
    fn help_is_live_and_rivals_do_not_need_the_player() {
        let mut ctx = mode(0, false, 17);
        let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
        let game = Treasure::new(ctx, &mut runners);
        let s = game.state(ctx, &runners[0]);
        let x = s.target - s.target.signum() * (s.radius + 0.03);
        let held = Input {
            x,
            held: true,
            ..Input::default()
        };
        game.step(ctx, &mut runners[0], held);
        assert!(!game.state(ctx, &runners[0]).on_target);
        ctx.help = true;
        assert!(game.state(ctx, &runners[0]).on_target);
        for t in 1..=50 * HZ {
            ctx.tick = t;
            for r in &mut runners {
                game.step(ctx, r, held);
            }
        }
        assert_eq!(runners[0].treasure.collected, 0);
        assert!(runners[1..].iter().all(|r| r.finished));
    }
}
