use super::*;

const JUMP: u32 = 36;
const APEX: u32 = 18;
const RADIUS: f32 = 3.5;
const BEAM_RADIUS: f32 = 0.15;
const BEAM_AXIS_Y: f32 = 0.21;
const CONTACT_RADIUS: f32 = AXIS_RADIUS + BEAM_RADIUS;
const SPEED: f32 = 3.;
const ROPE_RADIUS: f32 = 0.09;
const HIT_RADIUS: f32 = AXIS_RADIUS + ROPE_RADIUS;
const BOOST_SPEED: f32 = 0.36;
const BOOST_TICKS: u32 = 30;
#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    start: Option<u32>,
    ready: u32,
    queue: Option<u32>,
    deferred: Option<u32>,
    angle: f32,
    inside: bool,
    absorbed: bool,
    passages: u32,
    score: u32,
    pending: Option<u32>,
    count: u32,
    rope: usize,
    boost: u32,
    accurate: bool,
}
fn height(ticks: u32) -> f32 {
    flight(ticks as f32)
}

fn flight(ticks: f32) -> f32 {
    let t = ticks.clamp(0., JUMP as f32) * DT;
    9. * t * (JUMP as f32 * DT - t)
}
// The vertical trajectory is concave. The limiting clearance over a swept
// interval is at one of its endpoints, not necessarily at the end of a tick.
fn clearance(ctx: Context, r: &Runner, enter: f32, leave: f32) -> f32 {
    let Some(start) = r.jump.start else { return 0. };
    // Sample the actual parabola instead of the chord between two frames.
    // A tap on this tick starts at ground level at the end of the interval.
    let elapsed = ctx.tick.saturating_sub(start) as f32;
    let sample = |fraction: f32| flight(elapsed - 1. + fraction.clamp(0., 1.));
    sample(enter).min(sample(leave))
}
pub(super) fn control(ctx: Context, r: &mut Runner, tap: bool, eta: f32) -> bool {
    let j = &mut r.jump;
    let accepted = tap && ctx.tick + ctx.choose(9, 6) >= j.ready && j.deferred.is_none();
    if accepted {
        j.queue = Some(ctx.tick + ctx.choose(9, 6));
    }
    if ctx.tick >= j.ready && j.queue.take().is_some_and(|until| until >= ctx.tick) {
        // Limit correction to seven ticks (116.7 ms). It cannot trigger a jump
        // without a real tap or advance the world while waiting for the apex.
        let delay = if ctx.rookie && eta > APEX as f32 && eta <= 32. {
            (eta as u32 - APEX).min(7)
        } else {
            0
        };
        j.deferred = Some(ctx.tick + delay);
    }
    if j.deferred == Some(ctx.tick) {
        j.start = Some(ctx.tick);
        j.ready = ctx.tick + JUMP + ctx.choose(8, 11);
        j.deferred = None;
    }
    r.y = r.ground + j.start.map_or(0., |t| height(ctx.tick - t));
    accepted
}

// Unlike a buffered tap, a "jump now" prompt promises a fresh take-off
// on the next simulation step, including any normal rookie correction.
pub(super) fn ready_at(r: &Runner, tick: u32) -> bool {
    r.active() && tick >= r.jump.ready && r.jump.deferred.is_none() && r.jump.queue.is_none()
}
fn bot_jump(ctx: Context, r: &Runner, eta: f32, index: u32) -> bool {
    let error = if r.brain.wrong(index) {
        16.
    } else {
        (unit(r.brain.seed, 800 + index as u64) - 0.5) * ctx.choose(15., 12.)
    };
    eta <= (APEX as f32 + error) && eta >= 0. && ctx.tick >= r.jump.ready
}
#[derive(Debug, Clone)]
pub(super) struct Sweep {
    angle: f32,
    spacing: f32,
    reversed: bool,
    resume: u32,
    speed: f32,
    series: u32,
    forced: bool,
}
impl Sweep {
    pub(super) fn step_radians(&self, tick: u32) -> f32 {
        if tick <= self.resume {
            0.
        } else {
            (self.speed * DT).to_radians()
        }
    }
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let gap = 360. / runners.len() as f32;
        for (i, r) in runners.iter_mut().enumerate() {
            r.jump.angle = 90. + gap * i as f32;
            let (s, c) = r.jump.angle.to_radians().sin_cos();
            r.x = RADIUS * c;
            r.z = RADIUS * s;
        }
        let spacing = if ctx.variant == 2 { 180. } else { 360. };
        Self {
            angle: 90. - gap.min(spacing) * 0.5,
            spacing,
            reversed: false,
            resume: 2 * HZ,
            speed: ctx.choose(70., 95.),
            series: 0,
            forced: false,
        }
    }
    pub fn tiebreak(&mut self, runners: &mut [Runner]) {
        self.series = 1;
        self.forced = true;
        for r in runners {
            r.shields = 0;
        }
    }
    fn rotation(&self, ctx: Context) -> f32 {
        let max = if self.spacing == 180. {
            ctx.choose(125., 145.)
        } else {
            ctx.choose(145., 185.)
        };
        let speed = ctx.choose(70., 95.) + (ctx.tick / (8 * HZ)) as f32 * ctx.choose(12., 18.);
        speed.min(max)
    }
    fn eta(&self, ctx: Context, r: &Runner) -> f32 {
        let distance = ((r.jump.angle - self.angle) * self.speed.signum()).rem_euclid(self.spacing);
        // The next pass takes less than eight seconds. Account for the one
        // speed change that can occur between a warning and the crossing.
        let start = ctx.tick.max(self.resume);
        let change = (start / (8 * HZ) + 1) * (8 * HZ);
        let before = (change - start - 1) as f32;
        let speed = self.rotation(Context {
            tick: start + 1,
            ..ctx
        }) * DT;
        let first = (distance / speed).min(before);
        let remaining = (distance - first * speed).max(0.);
        (start - ctx.tick) as f32
            + first
            + remaining
                / (self.rotation(Context {
                    tick: change,
                    ..ctx
                }) * DT)
    }
    fn touches(ctx: Context, r: &Runner, dist: f32, span: f32) -> bool {
        // The runner stands at 3.5 m on a 5 m arm. During this pass the
        // nearest point lies on the shaft, away from both ends. The bottom
        // hemisphere of the runner's capsule is centred one radius above
        // the soles. Both distances must be evaluated at the SAME time.
        let flight_ticks = r.jump.start.map(|t| ctx.tick.saturating_sub(t) as f32 - 1.);
        let height_at = |u: f32| flight_ticks.map_or(0., |t| flight(t + u));
        if height_at(0.).min(height_at(1.)) > BEAM_AXIS_Y + BEAM_RADIUS {
            return false;
        }
        let separation2 = |u: f32| {
            let lateral = RADIUS * (dist - span * u).to_radians().sin();
            let vertical = height_at(u) + AXIS_RADIUS - BEAM_AXIS_Y;
            lateral * lateral + vertical * vertical
        };
        let limit = CONTACT_RADIUS * CONTACT_RADIUS;
        if separation2(0.) <= limit || separation2(1.) <= limit {
            return true;
        }
        // In the narrow angular interval that can overlap, squared distance
        // is convex for the game's speeds and jump arc near the ground.
        // Find a possible between-frame graze even when both endpoints clear.
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..18 {
            let third = (hi - lo) / 3.;
            if separation2(lo + third) < separation2(hi - third) {
                hi -= third;
            } else {
                lo += third;
            }
        }
        separation2((lo + hi) * 0.5) <= limit
    }
    fn assess(&self, ctx: Context, r: &mut Runner, next: f32) {
        let width = (CONTACT_RADIUS / RADIUS).asin().to_degrees();
        let span = (next - self.angle).abs();
        if span == 0. {
            return;
        }
        // Keep the same unwrapped target for both endpoints. Reducing the
        // signed distance modulo 360 here can lose a crossing at exactly 0°.
        let target =
            r.jump.angle + ((self.angle - r.jump.angle) / self.spacing).round() * self.spacing;
        let dist = (target - self.angle) * self.speed.signum();
        if dist < -width || dist > span + width {
            if r.jump.inside && !r.jump.absorbed {
                r.recharge(ctx);
            }
            if let Some(error) = r.jump.pending.take() {
                r.jump.score += if r.jump.absorbed { JUMP * 1000 } else { error };
                r.jump.count += 1;
            }
            r.jump.inside = false;
            r.jump.absorbed = false;
            return;
        }
        if !r.jump.absorbed && Self::touches(ctx, r, dist, span) {
            if r.shield() {
                r.jump.absorbed = true;
            } else {
                r.lose(ctx.tick, LossReason::Beam);
                return;
            }
        }
        if dist > 0. && (target - next) * self.speed.signum() <= 0. {
            r.jump.passages += 1;
            if self.series > 0 && r.jump.count < self.series {
                let apex = r.jump.start.map_or(0., |t| (t + APEX) as f32);
                let center = ctx.tick as f32 - 1. + dist / span;
                r.jump.pending = Some(((center - apex).abs() * 1000.).round() as u32);
            }
        }
        r.jump.inside = true;
    }
    pub fn step(
        &mut self,
        ctx: Context,
        runners: &mut [Runner],
        input: Input,
        qualified: &mut Vec<u8>,
        training: bool,
    ) -> RoundOutcome {
        if ctx.variant == 1
            && !self.reversed
            && ctx.tick >= 16 * HZ
            && runners
                .iter()
                .filter(|r| r.active())
                .all(|r| !r.jump.inside && self.eta(ctx, r) > 6.)
        {
            self.reversed = true;
            self.resume = ctx.tick + HZ;
        }
        self.speed = if self.reversed {
            -self.rotation(ctx)
        } else {
            self.rotation(ctx)
        };
        if ctx.tick >= 45 * HZ && self.series == 0 {
            self.series = 3;
        }
        let next = if ctx.tick <= self.resume {
            self.angle
        } else {
            self.angle + self.speed * DT
        };
        let mut before = [0_u8; 4];
        let mut n = 0;
        for r in runners.iter_mut().filter(|r| r.active()) {
            before[n] = r.id;
            n += 1;
            let eta = self.eta(ctx, r);
            let tap = if r.player() {
                input.tap
            } else {
                bot_jump(ctx, r, eta, r.jump.passages)
            };
            control(ctx, r, tap, eta);
            self.assess(ctx, r, next);
        }
        self.angle = next.rem_euclid(360.);
        if training {
            if let Some(reason) = runners[0].lost {
                return RoundOutcome::Lost(reason);
            }
            if ctx.tick >= 30 * HZ {
                runners[0].finish(ctx.tick, 1.);
                qualified.push(PLAYER);
                return RoundOutcome::Completed;
            }
            return RoundOutcome::Running;
        }
        if runners.iter().all(|r| !r.alive) && before[..n].contains(&PLAYER) {
            qualified.extend_from_slice(&before[..n]);
            return RoundOutcome::Rematch;
        }
        if let Some(reason) = runners[0].lost {
            return RoundOutcome::Lost(reason);
        }
        if self.series > 0
            && runners
                .iter()
                .filter(|r| r.active())
                .all(|r| r.jump.count == self.series && !r.jump.inside)
        {
            let best = runners
                .iter()
                .filter(|r| r.active())
                .map(|r| r.jump.score)
                .min()
                .unwrap();
            for r in runners
                .iter_mut()
                .filter(|r| r.active() && r.jump.score > best)
            {
                r.lose(ctx.tick, LossReason::Accuracy);
            }
            if !runners[0].alive {
                return RoundOutcome::Lost(LossReason::Accuracy);
            }
            self.series += 1;
        }
        if runners.iter().filter(|r| r.active()).count() == 1 {
            runners[0].finish(ctx.tick, 1.);
            qualified.push(PLAYER);
            return RoundOutcome::Champion;
        }
        RoundOutcome::Running
    }
    pub(super) fn jump_now(&self, ctx: Context, r: &Runner) -> bool {
        // Input starts at ground level on the next tick. Even at the slowest
        // sweep the soles clear the entire pass with eight ticks of lead.
        // ETA includes the reversal pause. A runner close to the stopped
        // beam may have to take off *before* it starts moving again.
        ready_at(r, ctx.tick + 1) && (9.0..=ctx.choose(29., 23.)).contains(&self.eta(ctx, r))
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        if ctx.tick == 0 {
            return "Прыгай через балку".into();
        }
        if self.jump_now(ctx, r) {
            return "Прыгай!".into();
        }
        if self.reversed && ctx.tick <= self.resume {
            return "Разворот!".into();
        }
        if self.eta(ctx, r) <= ctx.warning(ctx.choose(55, 39)) as f32 {
            return "Балка близко".into();
        }
        if ctx.variant == 1 && !self.reversed && ctx.tick >= 15 * HZ {
            return "Скоро разворот".into();
        }
        if self.series > 0 {
            return if self.forced {
                "Решающий прыжок".into()
            } else {
                format!("Точность  {}/{}", r.jump.count, self.series)
            };
        }
        if ctx.tick >= 42 * HZ {
            return "Три прыжка на точность".into();
        }
        if ctx.tick % (8 * HZ) >= 7 * HZ
            && self.rotation(Context {
                tick: ctx.tick + HZ,
                ..ctx
            }) > self.speed.abs()
        {
            return "Скоро быстрее".into();
        }
        "Следи за балкой".into()
    }
    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::new(PartKind::Disc, [0., -0.28, 0.], [10., 0.56, 10.]));
        out.push(Part::new(
            PartKind::Disc,
            [0., 0.20, 0.],
            [0.82, 0.40, 0.82],
        ));
        let warning = self.eta(ctx, r) <= ctx.warning(ctx.choose(60, 47)) as f32;
        for i in 0..(360. / self.spacing) as usize {
            let a = (self.angle + i as f32 * self.spacing).to_radians();
            let (s, c) = a.sin_cos();
            let mut beam = Part::new(
                PartKind::Beam,
                [c * 2.5, BEAM_AXIS_Y, s * 2.5],
                [5., 2. * BEAM_RADIUS, 2. * BEAM_RADIUS],
            );
            beam.yaw = -a;
            out.push(beam);
            let lead = a + 0.16 * self.speed.signum();
            out.push(Part::new(
                if warning {
                    PartKind::Warning
                } else {
                    PartKind::Guide
                },
                [lead.cos() * 4.6, 0.03, lead.sin() * 4.6],
                [0.4, 0.06, 0.4],
            ));
        }
    }
}

/// Player-visible state of the next rope. Times include any remaining
/// rescue pause, and the approach indicator reaches one at the rope axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeState {
    pub cleared: usize,
    pub total: usize,
    pub high: bool,
    pub warning: bool,
    pub jump_now: bool,
    pub airborne: bool,
    pub boost: bool,
    pub rescue: bool,
    pub approach: f32,
    pub eta: f32,
}

#[derive(Debug, Clone)]
pub(super) struct Ropes {
    lines: Vec<(f32, f32)>,
    end: f32,
}
impl Ropes {
    // A smooth pulse with zero extra speed at both ends. Integrating it
    // preserves the original 18 cm reward regardless of the display rate.
    fn bonus_left(ticks: u32) -> f32 {
        BOOST_SPEED * BOOST_TICKS as f32 * DT * smooth(ticks as f32 / BOOST_TICKS as f32)
    }

    fn stride(ticks: u32) -> f32 {
        SPEED * DT + (Self::bonus_left(ticks) - Self::bonus_left(ticks.saturating_sub(1)))
    }

    fn eta(r: &Runner, position: f32) -> f32 {
        let mut d = position - r.s;
        let left = r.jump.boost;
        let bonus = Self::bonus_left(left);
        if d <= 0. {
            return d / SPEED;
        }
        if d >= SPEED * DT * left as f32 + bonus {
            return (d - bonus) / SPEED;
        }
        for remain in (1..=left).rev() {
            let step = Self::stride(remain);
            if d <= step {
                return ((left - remain) as f32 + d / step) * DT;
            }
            d -= step;
        }
        left as f32 * DT
    }
    fn lead(ctx: Context) -> f32 {
        ctx.warning(ctx.choose(60, 42)) as f32 * DT
    }
    fn warning(ctx: Context, r: &Runner, s: f32) -> bool {
        // One tick of margin covers a warning boundary between updates.
        r.active()
            && r.rescue_ticks == 0
            && r.s <= s
            && Self::eta(r, s - HIT_RADIUS) <= Self::lead(ctx) + DT
    }
    pub fn state(&self, ctx: Context, r: &Runner) -> RopeState {
        let motion = &r.jump;
        let rescue = r.rescue_ticks > 0;
        let airborne = !rescue
            && (motion.deferred.is_some()
                || motion.queue.is_some()
                || motion
                    .start
                    .is_some_and(|start| ctx.tick.saturating_sub(start) < JUMP));
        let mut state = RopeState {
            cleared: motion.rope,
            total: self.lines.len(),
            high: false,
            warning: false,
            jump_now: false,
            airborne,
            boost: motion.boost > 0,
            rescue,
            approach: 0.,
            eta: 0.,
        };
        if let Some(&(s, h)) = self.lines.get(motion.rope) {
            let eta = Self::eta(r, s).max(0.);
            state.eta = eta + r.rescue_ticks as f32 * DT;
            state.high = h > 0.4;
            state.warning = Self::warning(ctx, r, s);
            let contact_span = eta - Self::eta(r, s - HIT_RADIUS);
            state.approach = (1. - state.eta / (Self::lead(ctx) + contact_span)).clamp(0., 1.);
            state.jump_now = state.warning && !airborne && Self::safe_tap(ctx, r, s, h, eta);
        }
        state
    }
    fn advance(ctx: Context, r: &mut Runner, tap: bool, eta: f32) {
        control(ctx, r, tap, eta);
        r.s += Self::stride(r.jump.boost);
        r.jump.boost = r.jump.boost.saturating_sub(1);
    }
    fn safe_tap(ctx: Context, r: &Runner, s: f32, h: f32, eta: f32) -> bool {
        // The displayed instruction can produce input no sooner than the
        // next tick. Reuse the actual queue, take-off correction and stride
        // rather than estimating a rectangular window around the apex.
        let next = ctx.tick + 1;
        let latest = next + ctx.choose(9, 6);
        if r.jump.ready > latest || eta > (JUMP + 1 + 9 + 7) as f32 * DT {
            return false;
        }
        let mut probe = r.clone();
        let mut future = ctx;
        // The horizon is bounded by the jump, input buffer, correction and
        // the last radius of contact. Shields never make an unsafe tap valid.
        while probe.s <= s + HIT_RADIUS {
            future.tick += 1;
            let before = probe.s;
            let ticks = Self::eta(&probe, s) * HZ as f32;
            Self::advance(future, &mut probe, future.tick == next, ticks);
            if rope_collision(future, &probe, before, s, h) {
                return false;
            }
        }
        probe.jump.start.is_some_and(|start| start >= next)
    }
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        for r in runners {
            r.d = if r.player() { 0. } else { r.brain.side * 1.1 };
            r.line_pose();
        }
        let mut s = 8.25;
        let mut lines = Vec::new();
        for i in 0..ctx.choose(6, 10) {
            let high = ctx.variant == 2 && i % 2 == 1;
            lines.push((s, if high { 0.50 } else { 0.36 }));
            let period = match ctx.variant {
                1 => {
                    if i % 2 == 0 {
                        ctx.choose(2.22, 1.48)
                    } else {
                        ctx.choose(2.98, 2.35)
                    }
                }
                2 => ctx.choose(2.25, 1.54) + unit(ctx.seed, i) * ctx.choose(0.7, 0.8),
                _ => ctx.choose(2.5, 1.85),
            };
            s += period * SPEED;
        }
        let end = lines.last().unwrap().0 + 3.;
        Self { lines, end }
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if r.rescue_ticks > 0 {
            r.rescue_ticks -= 1;
            return;
        }
        let index = r.jump.rope;
        let next = self.lines.get(index).copied();
        let eta = next.map_or(f32::INFINITY, |(s, _)| Self::eta(r, s) * HZ as f32);
        let tap = if r.player() {
            input.tap
        } else {
            bot_jump(ctx, r, eta, index as u32)
        };
        let before = r.s;
        Self::advance(ctx, r, tap, eta);
        r.line_pose();
        if let Some((s, h)) = next {
            if rope_collision(ctx, r, before, s, h) {
                if r.shield() {
                    r.rescue_ticks = HZ;
                    r.jump = Motion {
                        rope: index + 1,
                        ..Default::default()
                    };
                    r.y = r.ground;
                } else {
                    r.lose(ctx.tick, LossReason::Rope);
                }
                return;
            }
            if before < s && r.s >= s {
                let crossing = (s - before) / (r.s - before);
                r.jump.accurate = r.jump.start.is_some_and(|start| {
                    let age = ctx.tick.saturating_sub(start) as f32 - 1. + crossing;
                    (age - APEX as f32).abs() <= 3.
                });
            }
            if r.s > s + HIT_RADIUS {
                r.jump.rope += 1;
                r.recharge(ctx);
                if std::mem::take(&mut r.jump.accurate) {
                    r.jump.boost = BOOST_TICKS;
                }
            }
        }
        r.crossing(ctx.tick, before, self.end);
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        if state.rescue {
            return "Страховка!".into();
        }
        if state.jump_now {
            return "Прыгай!".into();
        }
        if state.warning {
            return if state.high {
                "Высокий трос"
            } else {
                "Впереди трос"
            }
            .into();
        }
        if state.boost {
            return "Точно! Ускорение".into();
        }
        if state.cleared == state.total {
            return "К финишу!".into();
        }
        if state.airborne {
            return "В прыжке".into();
        }
        format!("Прыжок касанием   {}/{}", state.cleared, state.total)
    }
    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::floor(0., -self.end / 2., 3.6, self.end + 7.));
        out.push(Part::finish(self.end, 3.6));
        for (index, &(s, h)) in self.lines.iter().enumerate() {
            let kind = if index == r.jump.rope && Self::warning(ctx, r, s) {
                PartKind::Warning
            } else {
                PartKind::Edge
            };
            out.push(Part::new(
                PartKind::Rope,
                [0., h - ROPE_RADIUS, -s],
                [3.85, 2. * ROPE_RADIUS, 2. * ROPE_RADIUS],
            ));
            out.push(Part::new(kind, [0., 0.015, -s], [3.6, 0.03, 0.34]));
        }
    }
}
pub(super) fn rope_collision(ctx: Context, r: &Runner, before: f32, s: f32, height: f32) -> bool {
    if before > s + HIT_RADIUS || r.s < s - HIT_RADIUS {
        return false;
    }
    let span = (r.s - before).max(f32::EPSILON);
    let enter = ((s - HIT_RADIUS - before) / span).clamp(0., 1.);
    let leave = ((s + HIT_RADIUS - before) / span).clamp(0., 1.);
    if r.ground + clearance(ctx, r, enter, leave) > height {
        return false;
    }
    // Measure to the vertical capsule axis. A high rope may be level with
    // the cylindrical section when the runner is still on the ground.
    let axis = height - ROPE_RADIUS;
    let age = r.jump.start.map(|t| ctx.tick.saturating_sub(t) as f32 - 1.);
    let separation2 = |u: f32| {
        let soles = r.ground + age.map_or(0., |t| flight(t + u));
        let vertical = (soles + AXIS_RADIUS - axis).max(0.);
        let along = (before - s) + span * u;
        along * along + vertical * vertical
    };
    let limit = HIT_RADIUS * HIT_RADIUS;
    if separation2(enter) <= limit || separation2(leave) <= limit {
        return true;
    }
    // A tangent between two clear samples still counts. The squared
    // separation is convex over the short near-ground interval of this tick.
    let (mut lo, mut hi) = (enter, leave);
    for _ in 0..18 {
        let third = (hi - lo) / 3.;
        if separation2(lo + third) < separation2(hi - third) {
            hi -= third;
        } else {
            lo += third;
        }
    }
    separation2((hi + lo) * 0.5) <= limit
}

#[cfg(test)]
mod rope_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn context(rookie: bool, variant: u8) -> Context {
        Context {
            seed: 0,
            tick: 1,
            rookie,
            variant,
            free: false,
            help: false,
        }
    }
    #[test]
    fn fractional_contacts_use_the_full_jump_arc() {
        let mut ctx = context(false, 0);
        let mut r = Runner::new(PLAYER, ctx);
        control(ctx, &mut r, true, 18.);
        assert_eq!(clearance(ctx, &r, 0., 1.), 0.);
        ctx.tick += APEX;
        control(ctx, &mut r, false, 0.);
        let near_apex = clearance(ctx, &r, 0.5, 1.);
        assert!((near_apex - 0.809375).abs() < 1e-6);
        ctx.tick += 1;
        assert!((clearance(ctx, &r, 0., 0.5) - near_apex).abs() < 1e-6);
        ctx.tick += APEX;
        assert_eq!(clearance(ctx, &r, 0., 1.), 0.);
    }

    #[test]
    fn pulse_is_symmetric_and_eta_matches_integrated_distance() {
        let mut r = Runner::new(PLAYER, context(false, 0));
        r.jump.boost = BOOST_TICKS;
        let mut distance = 0.;
        for tick in 0..BOOST_TICKS {
            let step = Ropes::stride(BOOST_TICKS - tick);
            assert!((step - Ropes::stride(tick + 1)).abs() < 1e-6);
            distance += step;
            let eta = Ropes::eta(&r, distance);
            assert!((eta - (tick + 1) as f32 * DT).abs() < 1e-5);
        }
        assert!((distance - 1.68).abs() < 1e-5);
        assert!(Ropes::stride(BOOST_TICKS) < Ropes::stride(BOOST_TICKS / 2));
        assert!((Ropes::eta(&r, distance + 3.) - 1.5).abs() < 1e-5);
    }

    #[test]
    fn trajectory_recovery_and_single_buffered_tap() {
        assert_eq!(height(0), 0.);
        assert!((height(18) - 0.81).abs() < 0.0001);
        assert_eq!(height(36), 0.);
        for rookie in [true, false] {
            let mut ctx = context(rookie, 0);
            let mut r = Runner::new(PLAYER, ctx);
            control(ctx, &mut r, true, 18.);
            let ready = 1 + JUMP + ctx.choose(8, 11);
            assert_eq!(r.jump.ready, ready);
            for t in 2..ready {
                ctx.tick = t;
                control(ctx, &mut r, t == ready - 5, 18.);
                assert_eq!(r.jump.start, Some(1));
            }
            assert_eq!(r.y, 0.);
            ctx.tick = ready;
            control(ctx, &mut r, false, 18.);
            assert_eq!(r.jump.start, Some(ready));
            ctx.tick += 100;
            control(ctx, &mut r, false, 18.);
            assert_eq!(r.jump.start, Some(ready));
        }
    }
    #[test]
    fn no_automatic_takeoff_and_early_assistance_is_bounded() {
        let mut ctx = context(true, 0);
        let mut r = Runner::new(PLAYER, ctx);
        for t in 1..100 {
            ctx.tick = t;
            control(ctx, &mut r, t == 90, 31.);
        }
        assert_eq!(r.jump.start, Some(97));
    }
    #[test]
    fn every_beam_prompt_takes_off_in_time_and_stops_after_one_tap() {
        for rookie in [false, true] {
            for variant in 0..3 {
                for start in [200, 466, 1200] {
                    let mut offered = 0;
                    for half in 0..=64 {
                        let mut ctx = Context {
                            tick: start,
                            ..context(rookie, variant)
                        };
                        let mut r = Runner::new(PLAYER, ctx);
                        r.shields = 0;
                        let mut beam = Sweep::new(ctx, std::slice::from_mut(&mut r));
                        beam.reversed = variant == 1 && start > 960;
                        beam.speed = beam.rotation(ctx) * if beam.reversed { -1. } else { 1. };
                        beam.angle = r.jump.angle - half as f32 * 0.5 * beam.speed * DT;
                        if !beam.jump_now(ctx, &r) {
                            continue;
                        }
                        offered += 1;
                        let mut qualified = Vec::new();
                        for t in 1..=40 {
                            ctx.tick += 1;
                            beam.step(
                                ctx,
                                std::slice::from_mut(&mut r),
                                Input {
                                    tap: t == 1,
                                    ..Input::default()
                                },
                                &mut qualified,
                                true,
                            );
                            assert!(r.active(), "{rookie} {variant} {start} {half}");
                            assert!(!beam.jump_now(ctx, &r));
                        }
                        assert_eq!(r.jump.passages, 1);
                    }
                    assert!(offered > 20);
                }
            }
        }
    }

    #[test]
    fn reversal_with_a_nearby_runner_warns_during_the_freeze() {
        let mut ctx = Context {
            tick: 970,
            ..context(false, 1)
        };
        let mut player = Runner::new(PLAYER, ctx);
        let mut beam = Sweep::new(ctx, std::slice::from_mut(&mut player));
        // Four finalists, Pro speed. The beam has just cleared the last
        // runner when it stops, leaving only four ticks once it restarts.
        beam.angle = player.jump.angle + 9.25;
        let mut jumped = false;
        for _ in 0..80 {
            let tap = beam.hint(ctx, &player) == "Прыгай!";
            if tap {
                assert!(!jumped && ctx.tick < beam.resume);
                jumped = true;
            }
            ctx.tick += 1;
            beam.step(
                ctx,
                std::slice::from_mut(&mut player),
                Input {
                    tap,
                    ..Input::default()
                },
                &mut Vec::new(),
                true,
            );
            assert!(player.active());
        }
        assert!(jumped);
        assert_eq!(player.jump.passages, 1);
    }

    #[test]
    fn rounded_beam_clears_the_edges_of_a_jump_but_still_hits_low_feet() {
        // Old box test failed these take-offs and landings. At 8 ticks
        // from take-off the closest true clearance is about 4.7 cm.
        for sign in [-1., 1.] {
            for (variant, angle) in [(0, 0.), (2, 180.)] {
                for (elapsed, safe) in [(8, true), (28, true), (6, false), (30, false)] {
                    let mut ctx = context(false, variant);
                    let mut r = Runner::new(PLAYER, ctx);
                    let mut beam = Sweep::new(ctx, std::slice::from_mut(&mut r));
                    beam.speed = sign * 70.;
                    let step = beam.speed * DT;
                    r.jump.angle = 0.;
                    r.jump.start = Some(100);
                    beam.angle = (angle - 10. * step).rem_euclid(360.);
                    for offset in -9..=9 {
                        ctx.tick = (100 + elapsed + offset) as u32;
                        beam.assess(ctx, &mut r, beam.angle + step);
                        beam.angle = (beam.angle + step).rem_euclid(360.);
                        if !r.alive {
                            break;
                        }
                    }
                    assert_eq!(
                        r.alive, safe,
                        "{elapsed} ticks, direction {sign}, variant {variant}"
                    );
                    if safe {
                        assert_eq!(r.jump.passages, 1);
                    }
                }
            }
        }
    }
    #[test]
    fn real_contact_between_clear_endpoints_is_not_missed() {
        let mut ctx = context(false, 0);
        let mut r = Runner::new(PLAYER, ctx);
        ctx.tick = 104;
        r.jump.start = Some(100);
        let dist = 4.76_f32;
        let span = 95. * DT;
        for (t, angle) in [(3, dist), (4, dist - span)] {
            assert!(
                (RADIUS * angle.to_radians().sin()).hypot(height(t) + AXIS_RADIUS - BEAM_AXIS_Y)
                    > CONTACT_RADIUS
            );
        }
        assert!(Sweep::touches(ctx, &r, dist, span));
    }
    #[test]
    fn forecast_accounts_for_speed_increase_and_freeze() {
        let mut ctx = context(true, 0);
        let mut r = Runner::new(PLAYER, ctx);
        let mut beam = Sweep::new(ctx, std::slice::from_mut(&mut r));
        assert_eq!(beam.step_radians(120), 0.);
        ctx.tick = 469;
        beam.angle = r.jump.angle - (10. * 70. + 15. * 82.) * DT;
        assert!((beam.eta(ctx, &r) - 25.).abs() < 0.001);
        beam.resume = 480;
        beam.angle = r.jump.angle - 14. * 82. * DT;
        assert!((beam.eta(ctx, &r) - 25.).abs() < 0.001);
    }
    #[test]
    fn angular_wrap_and_one_charge_for_exactly_one_pass() {
        for (angle, step) in [(359., 2.), (1., -2.)] {
            let mut ctx = context(true, 0);
            let mut r = Runner::new(PLAYER, ctx);
            let mut s = Sweep::new(ctx, std::slice::from_mut(&mut r));
            s.angle = angle;
            s.speed = step * HZ as f32;
            r.jump.angle = 0.;
            for _ in 0..6 {
                ctx.tick += 1;
                s.assess(ctx, &mut r, s.angle + step);
                s.angle += step;
                assert!(r.alive);
            }
            assert_eq!(r.shields, 0);
            s.angle = angle;
            s.assess(ctx, &mut r, s.angle + step);
            assert_eq!(r.lost, Some(LossReason::Beam));
        }
    }
    #[test]
    fn simultaneous_losses_replay_only_the_tied_finalists() {
        let mut ctx = context(false, 2);
        let mut runners = [Runner::new(PLAYER, ctx), Runner::new(7, ctx)];
        let mut s = Sweep::new(ctx, &mut runners);
        let mut ids = Vec::new();
        for r in &mut runners {
            r.jump.ready = 10000;
        }
        for t in 1..400 {
            ctx.tick = t;
            let result = s.step(ctx, &mut runners, Input::default(), &mut ids, false);
            if t <= 2 * HZ {
                assert!(runners.iter().all(|r| r.alive));
            }
            if result != RoundOutcome::Running {
                assert_eq!(result, RoundOutcome::Rematch);
                assert_eq!(ids, [PLAYER, 7]);
                return;
            }
        }
        panic!("expected simultaneous contact");
    }
    #[test]
    fn extra_pass_for_exact_tie_then_accuracy_selects_the_winner() {
        let mut ctx = context(false, 0);
        let mut runners = [Runner::new(PLAYER, ctx), Runner::new(41, ctx)];
        let mut s = Sweep::new(ctx, &mut runners);
        let mut ids = Vec::new();
        ctx.tick = 45 * HZ;
        for r in &mut runners {
            r.jump.count = 3;
            r.jump.score = 17;
        }
        let a = s.step(ctx, &mut runners, Input::default(), &mut ids, false);
        assert_eq!(a, RoundOutcome::Running);
        assert_eq!(s.series, 4);
        ctx.tick += 1;
        for r in &mut runners {
            r.jump.count = 4;
        }
        runners[1].jump.score += 1;
        assert_eq!(
            s.step(ctx, &mut runners, Input::default(), &mut ids, false),
            RoundOutcome::Champion
        );
        assert_eq!(ids, [PLAYER]);
        assert_eq!(runners[1].lost, Some(LossReason::Accuracy));
    }
    #[test]
    fn every_generated_rope_gap_allows_recovery_even_after_full_boost() {
        for seed in 0..100 {
            for variant in 0..3 {
                for rookie in [false, true] {
                    let ctx = Context {
                        seed,
                        ..context(rookie, variant)
                    };
                    let ropes = Ropes::new(ctx, &mut []);
                    assert_eq!(ropes.lines.len(), ctx.choose(6, 10));
                    assert!((ropes.lines[0].0 - HIT_RADIUS) / SPEED >= 2.5);
                    for pair in ropes.lines.windows(2) {
                        let period = (pair[1].0 - pair[0].0) / SPEED;
                        let after_boost = period - BOOST_SPEED * BOOST_TICKS as f32 * DT / SPEED;
                        assert!(period <= ctx.choose(3., 2.4));
                        assert!(after_boost >= ctx.choose(2.1, 1.35));
                        assert!(after_boost >= (JUMP + 11) as f32 * DT);
                        assert!(after_boost > ctx.choose(1., 0.7) + 2. * HIT_RADIUS / SPEED);
                    }
                    let sweep = Sweep::new(ctx, &mut [Runner::new(PLAYER, ctx)]);
                    assert!(
                        sweep.spacing
                            / sweep.rotation(Context {
                                tick: 90 * HZ,
                                ..ctx
                            })
                            > (JUMP + 11) as f32 * DT
                    );
                }
            }
        }
    }
}
