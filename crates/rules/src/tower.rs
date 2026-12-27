//! Tower Stack. The horizontal position is sampled *before* advancing the
//! crane, so a tap accepts the exact position shown on the previous frame.
use super::*;

const WIDTH: f32 = 2.8;
const MIN_WIDTH: f32 = 1.35;
const FLOOR: f32 = 0.58;
const REACH: f32 = 2.98;
const DEPTH: f32 = -2.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TowerState {
    pub placed: usize,
    pub total: usize,
    pub missed: usize,
    pub can_drop: bool,
    pub aligned: bool,
    pub perfect: bool,
    pub dropping: bool,
    pub feedback: i8,
    pub feedback_progress: f32,
    /// All horizontal values are metres in the same frame as the tower.
    pub aim: f32,
    pub target: f32,
    pub radius: f32,
    pub snap: f32,
    pub width: f32,
    pub top: f32,
    pub floor_height: f32,
    pub z: f32,
    /// [centre x, width] for each of the first `placed` storeys.
    pub levels: [[f32; 2]; 9],
    /// [centre x, centre y] of the active block. The other load runs behind it.
    pub cargo: Option<[f32; 2]>,
    pub counter: Option<f32>,
    /// [centre x, centre y, width] of the offcut or missed block at contact.
    pub scrap: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug)]
struct Drop {
    elapsed: u32,
    duration: u32,
    x: f32,
    landing: f32,
    height: f32,
    hit: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) placed: usize,
    missed: usize,
    levels: [[f32; 2]; 9],
    clock: u32,
    release: bool,
    drop: Option<Drop>,
    rest: u32,
    duration: u32,
    feedback: i8,
    scrap: Option<[f32; 3]>,
}

impl Motion {
    fn support(&self) -> [f32; 2] {
        if self.placed == 0 {
            [0., WIDTH]
        } else {
            self.levels[self.placed - 1]
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Tower {
    side: f32,
    total: usize,
}

impl Tower {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        for r in runners {
            r.tower = Motion::default();
            r.x = -2.4;
            r.z = 0.1;
        }
        Self {
            side: if mix(ctx.seed, 24) & 1 == 0 { -1. } else { 1. },
            total: ctx.choose(6, 9),
        }
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> TowerState {
        let m = &r.tower;
        let [target, width] = m.support();
        let attempt = m.placed + m.missed;
        let sign = if attempt.is_multiple_of(2) {
            self.side
        } else {
            -self.side
        };
        let half = ctx.choose(166_u32, 134) + if ctx.help { 28 } else { 0 };
        let t = sign * (2. * (m.clock % (2 * half)).abs_diff(half) as f32 / half as f32 - 1.);
        // Constant-speed trolley, counter-haul slowing at the crossing,
        // and a pendulum with eased reversals and variable fall height.
        let swing = match ctx.variant {
            1 => t * (0.61 + 0.39 * t * t),
            2 => t * (1.5 - 0.5 * t * t),
            _ => t,
        };
        let aim = swing * REACH;
        let top = (m.placed + 1) as f32 * FLOOR;
        let height = 1.54
            + if ctx.variant == 2 {
                0.89 * swing * swing
            } else {
                0.
            };
        let radius = width * ctx.choose(0.60, 0.50) + if ctx.help { 0.16 } else { 0. };
        let snap = ctx.choose(0.32, 0.235) + if ctx.help { 0.15 } else { 0. };
        let error = (aim - target).abs();
        let ready = r.active() && m.drop.is_none() && m.rest == 0;
        let can_drop = ready && !m.release;
        let feedback_progress = if m.rest > 0 {
            1. - m.rest as f32 / m.duration as f32
        } else {
            0.
        };
        // On contact the attempt parity changes. Return the counterweight
        // from its old position to the next start during the landing pause.
        let counter = if m.rest > 0 {
            t - (sign + t) * smooth(feedback_progress)
        } else {
            -t
        };
        let cargo = if let Some(d) = m.drop {
            let t = d.elapsed as f32 / d.duration as f32;
            let x = d.x + (d.landing - d.x) * smooth((t - 0.50) * 2.);
            Some([x, top + FLOOR * 0.5 + d.height * (1. - t * t)])
        } else {
            ready.then_some([aim, top + FLOOR * 0.5 + height])
        };
        TowerState {
            placed: m.placed,
            total: self.total,
            missed: m.missed,
            can_drop,
            aligned: can_drop && error <= radius,
            perfect: can_drop && error <= snap,
            dropping: m.drop.is_some(),
            feedback: m.feedback,
            feedback_progress,
            aim,
            target,
            width,
            radius,
            snap,
            top,
            z: DEPTH,
            floor_height: FLOOR,
            levels: m.levels,
            cargo,
            counter: (ctx.variant == 1).then_some(counter * REACH),
            scrap: m.scrap,
        }
    }

    fn bot_tap(r: &Runner, s: &TowerState) -> bool {
        let n = (s.placed + s.missed) as u32;
        if r.tower.clock < r.brain.reaction {
            return false;
        }
        if r.brain.wrong(340 + n) {
            return !s.aligned;
        }
        let offset =
            (unit(r.brain.seed, 1600 + n as u64) * 2. - 1.) * (1. - r.brain.skill) * s.radius;
        (s.aim - s.target - offset).abs() < 0.09
    }

    fn contact(&self, ctx: Context, r: &mut Runner, d: Drop) {
        let m = &mut r.tower;
        m.drop = None;
        let [target, width] = m.support();
        let y = (m.placed as f32 + 1.5) * FLOOR;
        if d.hit {
            // At the minimum width the guide shoes stop a partial hit from
            // eating the last playable platform. No placed floor grows back.
            let offset = d.landing - target;
            let trimmed = offset.abs();
            let kept = (width - trimmed).max(MIN_WIDTH);
            m.levels[m.placed] = [target + offset * 0.5, kept];
            if trimmed > 0.001 {
                let x = target + offset.signum() * (width + trimmed) * 0.5;
                m.scrap = Some([x, y, trimmed]);
            }
            m.feedback = 1;
            m.duration = if trimmed < 0.001 { 18 } else { 27 };
            m.placed += 1;
            r.s = m.placed as f32;
        } else {
            m.scrap = Some([d.x, y, width]);
            m.missed += 1;
            m.feedback = -1;
            m.duration = 32;
        }
        m.rest = m.duration;
        if m.placed == self.total {
            r.finish(ctx.tick, 1.);
        }
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let m = &mut r.tower;
        if !input.held && !input.tap {
            m.release = false;
        }
        if m.rest > 0 {
            m.rest -= 1;
            if m.rest == 0 {
                m.clock = 0;
                m.feedback = 0;
                m.scrap = None;
            }
            return;
        }
        if let Some(mut d) = m.drop {
            d.elapsed += 1;
            if d.elapsed >= d.duration {
                self.contact(ctx, r, d);
            } else {
                m.drop = Some(d);
            }
            return;
        }
        let s = self.state(ctx, r);
        let tap = if r.player() {
            input.tap
        } else {
            Self::bot_tap(r, &s)
        };
        if s.can_drop && tap {
            let height = s.cargo.unwrap()[1] - s.top - FLOOR * 0.5;
            let trim = (s.width - MIN_WIDTH).max(0.);
            let landing = if s.perfect {
                s.target
            } else if s.aligned {
                s.target + (s.aim - s.target).clamp(-trim, trim)
            } else {
                s.aim
            };
            r.tower.drop = Some(Drop {
                elapsed: 0,
                duration: ((2. * height / 9.81).sqrt() * HZ as f32).ceil() as u32,
                x: s.aim,
                landing,
                height,
                hit: s.aligned,
            });
            r.tower.release = r.player();
        } else {
            r.tower.clock = r.tower.clock.wrapping_add(1);
        }
    }

    pub fn parts(&self, _ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::floor(0., -2., 10.2, 7.6));
        out.push(Part::new(
            PartKind::Floor,
            [0., FLOOR * 0.5, DEPTH],
            [WIDTH, FLOOR, 2.25],
        ));
        for (i, &[x, w]) in r.tower.levels[..r.tower.placed].iter().enumerate() {
            out.push(Part::new(
                PartKind::Floor,
                [x, (i as f32 + 1.5) * FLOOR, DEPTH],
                [w, FLOOR, 2.25],
            ));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let s = self.state(ctx, r);
        if r.finished {
            "Башня готова!"
        } else if s.feedback < 0 {
            "Попробуй ещё"
        } else if s.feedback > 0 {
            "Этаж готов!"
        } else if s.dropping {
            "Груз опускается"
        } else if s.aligned {
            "Сбрасывай!"
        } else {
            "Совмести блоки"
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
            free: false,
            help: false,
            tick: 0,
        }
    }
    fn player(ctx: Context) -> (Tower, Runner) {
        let mut r = Runner::new(PLAYER, ctx);
        let tower = Tower::new(ctx, std::slice::from_mut(&mut r));
        (tower, r)
    }
    fn step(ctx: &mut Context, tower: &Tower, r: &mut Runner, tap: bool) {
        ctx.tick += 1;
        tower.step(
            *ctx,
            r,
            Input {
                tap,
                ..Input::default()
            },
        );
    }
    fn drop_now(ctx: &mut Context, tower: &Tower, r: &mut Runner) {
        let before = tower.state(*ctx, r);
        assert!(before.can_drop);
        step(ctx, tower, r, true);
        let s = tower.state(*ctx, r);
        assert!(s.dropping && !s.can_drop);
        assert_eq!(before.aim, s.cargo.unwrap()[0]);
        for _ in 0..60 {
            step(ctx, tower, r, false);
            if !tower.state(*ctx, r).dropping {
                break;
            }
        }
        let after = tower.state(*ctx, r);
        assert_eq!(after.feedback, if before.aligned { 1 } else { -1 });
        assert_eq!(after.placed, before.placed + usize::from(before.aligned));
    }
    #[test]
    fn all_cranes_allow_a_perfect_tower_and_stop_on_last_landing() {
        for rookie in [true, false] {
            for variant in 0..3 {
                for seed in 0..18 {
                    let mut ctx = context(rookie, variant, seed);
                    ctx.help = seed.is_multiple_of(2);
                    let (tower, mut r) = player(ctx);
                    while ctx.tick < ctx.choose(55, 45) * HZ && r.active() {
                        if tower.state(ctx, &r).perfect {
                            drop_now(&mut ctx, &tower, &mut r);
                        } else {
                            step(&mut ctx, &tower, &mut r, false);
                        }
                    }
                    let s = tower.state(ctx, &r);
                    assert!(r.finished && !s.can_drop && s.cargo.is_none());
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                    assert_eq!((s.placed, s.missed), (ctx.choose(6, 9), 0));
                    assert!(s.levels[..s.placed].iter().all(|p| *p == [0., WIDTH]));
                }
            }
        }
    }
    #[test]
    fn edge_hits_cut_overhang_without_making_later_levels_unplayable() {
        for variant in 0..3 {
            let mut ctx = context(false, variant, 8);
            let (tower, mut r) = player(ctx);
            let mut support = [0., WIDTH];
            while ctx.tick < 45 * HZ && r.active() {
                let s = tower.state(ctx, &r);
                if s.aligned {
                    drop_now(&mut ctx, &tower, &mut r);
                    let s = tower.state(ctx, &r);
                    assert!(s.width >= MIN_WIDTH && s.width <= support[1]);
                    assert!(
                        (s.target - support[0]).abs() + s.width * 0.5 <= support[1] * 0.5 + 1e-6
                    );
                    if let Some([_, _, trim]) = s.scrap {
                        assert!((s.width + trim - support[1]).abs() < 1e-6);
                    }
                    support = [s.target, s.width];
                } else {
                    step(&mut ctx, &tower, &mut r, false);
                }
            }
            assert!(r.finished);
            assert_eq!(support[1], MIN_WIDTH);
        }
    }
    #[test]
    fn missed_load_does_not_remove_a_floor_and_can_be_retried() {
        let mut ctx = context(true, 1, 61);
        let (tower, mut r) = player(ctx);
        for _ in 0..83 {
            step(&mut ctx, &tower, &mut r, false);
        }
        drop_now(&mut ctx, &tower, &mut r);
        let floor = r.tower.levels[0];
        for _ in 0..18 {
            step(&mut ctx, &tower, &mut r, false);
        }
        drop_now(&mut ctx, &tower, &mut r);
        assert_eq!((r.tower.placed, r.tower.missed), (1, 1));
        assert_eq!(r.tower.levels[0], floor);
        for _ in 0..32 + 83 {
            step(&mut ctx, &tower, &mut r, false);
        }
        drop_now(&mut ctx, &tower, &mut r);
        assert_eq!((r.tower.placed, r.tower.missed), (2, 1));
    }
    #[test]
    fn held_and_idle_controls_cannot_auto_build() {
        let mut ctx = context(true, 2, 2);
        ctx.free = true;
        ctx.help = true;
        let (tower, mut r) = player(ctx);
        for _ in 0..80 * HZ {
            step(&mut ctx, &tower, &mut r, false);
        }
        assert_eq!((r.tower.placed, r.tower.missed), (0, 0));
        for _ in 0..15 * HZ {
            step(&mut ctx, &tower, &mut r, true);
        }
        assert_eq!(r.tower.placed + r.tower.missed, 1);
        step(&mut ctx, &tower, &mut r, false);
        assert!(tower.state(ctx, &r).can_drop);
    }
    #[test]
    fn assistance_broadens_both_windows_and_slows_each_crane() {
        for variant in 0..3 {
            let mut ctx = context(false, variant, 95);
            let (tower, mut r) = player(ctx);
            r.tower.clock = 39;
            let normal = tower.state(ctx, &r);
            ctx.help = true;
            let helped = tower.state(ctx, &r);
            assert!(helped.radius > normal.radius && helped.snap > normal.snap);
            assert!(helped.aim.abs() > normal.aim.abs());
        }
    }
    #[test]
    fn rival_towers_are_independent_and_replay_in_either_order() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant, 15);
                let mut all = NUMBERS.map(|id| Runner::new(id, ctx));
                let tower = Tower::new(ctx, &mut all);
                let mut reverse = all.clone();
                for tick in 1..=ctx.choose(55, 45) * HZ {
                    ctx.tick = tick;
                    for r in all.iter_mut().chain(reverse.iter_mut().rev()) {
                        tower.step(ctx, r, Input::default());
                    }
                }
                assert_eq!(all[0].tower.placed, 0);
                for (a, b) in all[1..].iter().zip(&reverse[1..]) {
                    assert!(a.finished);
                    assert_eq!(a.finish_tick, b.finish_tick);
                    assert_eq!(tower.state(ctx, a), tower.state(ctx, b));
                }
            }
        }
    }
}
