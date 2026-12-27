//! One local pitch per keeper. Everyone faces the same sequence of shots,
//! including their release times, bounce points and final destinations.
use super::*;

const RADIUS: f32 = 0.22;
const GRAVITY: f32 = 9.81;
const CONTACT_Z: f32 = -0.59;
const START_Z: f32 = -12.;
const REST: u32 = 42;
const RETURN: u32 = 18;

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    pub(super) saves: usize,
    missed: usize,
    age: u32,
    choice: Option<i8>,
    chosen_at: u32,
    reaction_sum: u32,
    feedback: i8,
    home: f32,
    from: f32,
    pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeeperState {
    pub saves: usize,
    pub total: usize,
    pub missed: usize,
    pub target: Option<i8>,
    pub choice: Option<i8>,
    pub can_move: bool,
    pub eta: f32,
    pub kick_in: f32,
    pub feedback: i8,
    pub feedback_progress: f32,
    pub flight: f32,
    pub ball: [f32; 3],
    pub intercept: Option<[f32; 3]>,
    pub bounce: Option<[f32; 3]>,
    pub previous: [f32; 3],
}

impl KeeperState {
    pub fn zone_x(side: i8) -> f32 {
        side as f32 * 2.05
    }

    pub fn ball_radius(&self) -> f32 {
        RADIUS
    }
}

#[derive(Debug, Clone)]
pub(super) struct Keeper {
    seed: u64,
    total: usize,
    flight_ticks: u32,
    variant: u8,
}

#[derive(Clone, Copy)]
struct Shot {
    side: i8,
    x: f32,
    y: f32,
    bend: f32,
    flight: u32,
    bounce: Option<u32>,
}

impl Shot {
    fn position(&self, elapsed: u32) -> [f32; 3] {
        let ticks = elapsed.min(self.flight);
        let t = ticks as f32 * DT;
        let duration = self.flight as f32 * DT;
        let (u, height) = if let Some(ground) = self.bounce {
            // Launch and first contact are at one ball radius above the turf.
            // On impact, reverse the vertical velocity with restitution 0.88
            // and lose 16% of the horizontal speed to the turf.
            let first = ground as f32 * DT;
            let time = ticks.saturating_sub(ground) as f32 * DT;
            let d = duration - first;
            let fraction = (t.min(first) + 0.84 * time) / (first + 0.84 * d);
            let rise = if ticks <= ground {
                0.5 * GRAVITY * t * (first - t)
            } else {
                0.5 * GRAVITY * time * (0.88 * first - time)
            };
            (fraction, RADIUS + rise)
        } else {
            let u = ticks as f32 / self.flight as f32;
            let rise = 0.5 * GRAVITY * t * (duration - t);
            (u, RADIUS + (self.y - RADIUS) * u + rise)
        };
        // A spinning kick has constant sideways acceleration. Its initial
        // direction compensates for the bend, keeping the same glove target.
        [
            self.x * u + 4. * self.bend * u * (1. - u),
            height,
            START_Z + (CONTACT_Z - START_Z) * u,
        ]
    }

    fn after_contact(&self, saved: bool, ticks: u32) -> [f32; 3] {
        let t = ticks as f32 * DT;
        let [x, y, z] = self.position(self.flight);
        if saved {
            // Deflect back into the pitch and away from the keeper.
            [
                x + x.signum() * 2.4 * t,
                y + (2.25 - 0.5 * GRAVITY * t) * t,
                z - 7.2 * t,
            ]
        } else {
            // Continue across the goal line until the back net yields.
            let time = t.min(0.22);
            let recoil = (t - time).max(0.);
            [
                x,
                (y - (1. + 0.5 * GRAVITY * t) * t).max(RADIUS),
                z + 8.5 * time - 0.66 * recoil,
            ]
        }
    }
}

impl Keeper {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let mut slot = 0;
        for r in runners {
            if !r.player() {
                r.keeper.home = if slot % 2 == 0 { -8.4 } else { 8.4 };
                r.x = r.keeper.home;
                r.z = -(slot / 2) as f32 * 2.1;
                slot += 1;
            }
        }
        Self {
            seed: ctx.seed,
            total: ctx.choose(5, 8),
            flight_ticks: if ctx.variant == 1 {
                ctx.choose(90, 84)
            } else {
                ctx.choose(70, 55)
            },
            variant: ctx.variant,
        }
    }

    fn shot(&self, motion: &Motion) -> Shot {
        // A shuffled set of three contains every lane once. Adjacent sets
        // may share an endpoint, which still requires a fresh choice.
        let index = motion.saves + motion.missed - usize::from(motion.feedback != 0);
        let order = mix(self.seed, 220 + (index / 3) as u64);
        let stride = 1 + ((order >> 4) & 1) as usize;
        let side = (((order % 3) as usize + (index % 3) * stride) % 3) as i8 - 1;
        let hand = if side != 0 {
            side as f32
        } else if mix(self.seed, 740 + index as u64) & 1 == 0 {
            -1.
        } else {
            1.
        };
        Shot {
            side,
            x: KeeperState::zone_x(side) + 0.44 * hand,
            y: 1.25 + unit(self.seed, 500 + index as u64) * 0.30,
            bend: if self.variant == 2 { -1.42 * hand } else { 0. },
            flight: self.flight_ticks,
            bounce: (self.variant == 1).then_some(self.flight_ticks - 18),
        }
    }

    fn reveal(ctx: Context) -> u32 {
        if ctx.rookie || ctx.help { 0 } else { 8 }
    }

    fn deadline(ctx: Context) -> u32 {
        ctx.warning(ctx.choose(125, 93))
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> KeeperState {
        let m = &r.keeper;
        let shot = self.shot(m);
        let visible = m.age >= Self::reveal(ctx);
        let deadline = Self::deadline(ctx);
        let kick = deadline - shot.flight;
        let elapsed = m.age.saturating_sub(kick).min(shot.flight);
        let rest = m.age.saturating_sub(deadline);
        KeeperState {
            saves: m.saves,
            total: self.total,
            missed: m.missed,
            target: visible.then_some(shot.side),
            choice: m.choice,
            can_move: r.active() && m.feedback == 0,
            eta: deadline.saturating_sub(m.age) as f32 * DT,
            kick_in: kick.saturating_sub(m.age) as f32 * DT,
            feedback: m.feedback,
            feedback_progress: rest as f32 / REST as f32,
            flight: elapsed as f32 / shot.flight as f32,
            ball: if m.feedback == 0 {
                shot.position(elapsed)
            } else {
                shot.after_contact(m.feedback > 0, rest)
            },
            previous: shot.position(elapsed.saturating_sub(4)),
            intercept: visible.then(|| shot.position(shot.flight)),
            bounce: shot
                .bounce
                .filter(|&t| visible && elapsed < t)
                .map(|t| shot.position(t)),
        }
    }

    fn bot_choice(ctx: Context, r: &Runner, target: i8) -> Option<i8> {
        let m = &r.keeper;
        let n = (m.saves + m.missed) as u32;
        let reaction = r.brain.reaction
            + ctx.choose(20, 14)
            + (unit(r.brain.seed, 420 + n as u64) * 18.) as u32;
        if m.age < Self::reveal(ctx) + reaction || m.choice.is_some() {
            return None;
        }
        let wrong = r.brain.wrong(570 + n);
        Some(if wrong { (target + 2) % 3 - 1 } else { target })
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let deadline = Self::deadline(ctx);
        let shot = self.shot(&r.keeper);
        let choice = if r.player() {
            let tap = input.tap
                && (-1..=1).contains(&input.side)
                && (!r.keeper.pressed || r.keeper.choice.is_some_and(|old| old != input.side));
            r.keeper.pressed = input.tap || input.held;
            tap.then_some(input.side)
        } else {
            Self::bot_choice(ctx, r, shot.side)
        };
        let m = &mut r.keeper;
        m.age += 1;
        if m.feedback != 0 {
            // Ignore contacts during feedback. Recover from the dive, then
            // return to the middle before arming the next, independent shot.
            let rest = m.age - deadline;
            r.y = hop(rest, m.choice.is_some());
            let back = smooth(rest.saturating_sub(REST - RETURN) as f32 / RETURN as f32);
            r.x = m.home + m.choice.map_or(0., KeeperState::zone_x) * (1. - back);
            if rest == REST {
                m.choice = None;
                m.feedback = 0;
                m.age = 0;
            }
            return;
        }
        if let Some(side) = choice
            && m.choice != Some(side)
        {
            m.choice = Some(side);
            m.chosen_at = m.age;
            m.from = r.x;
        }
        if let Some(side) = m.choice {
            // Even a last-moment correction reaches the selected zone at
            // contact. The interpolation affects only the approach pose.
            let duration = (deadline + 1 - m.chosen_at).min(15);
            let u = (m.age + 1 - m.chosen_at) as f32 / duration as f32;
            r.x = m.from + (m.home + KeeperState::zone_x(side) - m.from) * smooth(u);
        }
        r.y = hop(deadline - m.age, m.choice.is_some());
        if m.age == deadline {
            if m.choice == Some(shot.side) {
                m.saves += 1;
                m.feedback = 1;
                m.reaction_sum += m.chosen_at;
                r.s = m.saves as f32;
                if m.saves == self.total {
                    let fraction = m.reaction_sum as f32 / (deadline as f32 * self.total as f32);
                    r.finish(ctx.tick, fraction);
                }
            } else {
                m.missed += 1;
                m.feedback = -1;
            }
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let state = self.state(ctx, r);
        out.push(Part::floor(0., -6.7, 11.6, 17.));
        for x in [-3.25, 3.25] {
            out.push(Part::new(PartKind::Edge, [x, 1.2, 0.28], [0.14, 2.4, 0.14]));
        }
        if let Some(zone) = state.target {
            out.push(Part::new(
                PartKind::Guide,
                [KeeperState::zone_x(zone), 0., 0.],
                [1.82, 0.01, 1.4],
            ));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        match state.feedback {
            1 => "Отбито!",
            -1 => "Мимо! Попробуй ещё",
            _ if state.choice.is_some() && state.choice == state.target => "На месте!",
            _ => match state.target {
                Some(-1) => "Нажми слева",
                Some(0) => "Нажми в центре",
                Some(1) => "Нажми справа",
                _ => "Следи за мячом",
            },
        }
        .into()
    }
}

fn hop(distance: u32, selected: bool) -> f32 {
    if selected {
        (0.12 - 0.5 * GRAVITY * (distance as f32 * DT).powi(2)).max(0.)
    } else {
        0.
    }
}

#[cfg(test)]
mod tests;
