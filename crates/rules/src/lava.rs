use super::*;
use std::sync::OnceLock;

const GATE_TRAVEL: f32 = 0.54;

#[derive(Debug, Deserialize)]
pub(super) struct Config {
    tick_hz: u32,
    pub track: Geometry,
    runner: Body,
    lava: Lava,
    presets: Modes,
    pub tournament: Tournament,
}
#[derive(Debug, Deserialize)]
pub(super) struct Tournament {
    pub start_count: usize,
    pub qualifier_caps: [u8; 3],
    pub fixed_playlist: [ArenaId; 3],
}
#[derive(Debug, Clone, Deserialize)]
pub(super) struct Geometry {
    start_flat_m: f32,
    ramp_m: f32,
    landing_m: f32,
    rise_per_ramp_m: f32,
    center_x_m: Vec<f32>,
    pub width_m: f32,
    barrier_height_m: f32,
    pub finish_s_m: f32,
    checkpoints_s_m: Vec<f32>,
    barriers: Vec<Barrier>,
    assist_approach_m: f32,
    assist_plateau_half_m: f32,
}
#[derive(Debug, Clone, Copy, Deserialize)]
struct Barrier {
    s_m: f32,
    thickness_m: f32,
    blocked_d_m: [f32; 2],
    safe_d_m: f32,
}
#[derive(Debug, Deserialize)]
struct Body {
    radius_m: f32,
    max_lateral_mps: f32,
    max_forward_mps: f32,
    start_ramp_s: f32,
}
#[derive(Debug, Deserialize)]
struct Lava {
    initial_y_m: f32,
    warning_seconds: u32,
    contact_ticks: u32,
}
#[derive(Debug, Deserialize)]
struct Modes {
    rookie: Preset,
    pro: Preset,
}
#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct Preset {
    pub round_seconds: u32,
    lava_starts_s: u32,
    lava_mps: f32,
    assisted_forward_mps: Option<f32>,
    auto_route: bool,
    edge_guard: bool,
    tournament_rescues: u8,
    rescue_delay_s: f32,
    bot_speed_ratio: [f32; 2],
}
pub(super) fn config() -> &'static Config {
    static SOURCE: OnceLock<Config> = OnceLock::new();
    SOURCE.get_or_init(|| {
        let cfg: Config =
            serde_json::from_str(include_str!("../../../assets/levels/lava_rise_01.json"))
                .expect("Проверьте формат lava_rise_01.json");
        assert_eq!(cfg.tick_hz, HZ);
        assert_eq!(cfg.runner.radius_m, AXIS_RADIUS);
        assert_eq!(cfg.tournament.start_count, NUMBERS.len());
        cfg
    })
}

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    drive: f32,
    lateral: f32,
    blocked: bool,
    wet: u32,
    immune: u32,
}
const REVERSE_SPEED: f32 = 1.8;
const BRAKE_TICKS: f32 = 6.; // 100 ms at 60 Hz

impl Motion {
    /// The runner can keep pushing against a wall while steering around it.
    /// Releasing or reversing at that point must not store an impulse.
    fn accelerate(&mut self, target: f32, top: f32, ramp_seconds: f32) -> f32 {
        if self.blocked {
            self.drive = if self.drive * target > 0. {
                self.drive.signum() * self.drive.abs().min(target.abs())
            } else {
                0.
            };
        }
        let braking = self.drive * target < 0. || self.drive.abs() > target.abs();
        let goal = if self.drive * target < 0. { 0. } else { target };
        let step = if braking {
            top / BRAKE_TICKS
        } else {
            let limit = if goal < 0. { REVERSE_SPEED } else { top };
            limit * DT / ramp_seconds
        };
        self.drive = approach(self.drive, goal, step);
        if self.drive.abs() < 1e-6 {
            self.drive = 0.;
        }
        self.drive
    }

    fn steer(&mut self, delta: f32, limit: f32, follow_line: bool) -> f32 {
        let target = (delta / DT).clamp(-limit, limit);
        // A short lateral response preserves quick dodges. Never overshoot
        // the assisted route when it becomes level in front of a gate.
        self.lateral = approach(self.lateral, target, limit * 0.6);
        let step = self.lateral * DT;
        if follow_line && step * delta >= 0. && step.abs() >= delta.abs() {
            self.lateral = 0.;
            delta
        } else {
            step
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Track {
    pub mode: Preset,
    geom: Geometry,
    gate: bool,
}
impl Track {
    pub fn new(ctx: Context) -> Self {
        let cfg = config();
        let mut geom = cfg.track.clone();
        if ctx.variant == 1 {
            for x in &mut geom.center_x_m {
                *x = -*x;
            }
            // A different sequence and spacing in addition to the reflected turns.
            for (i, b) in geom.barriers.iter_mut().enumerate() {
                b.s_m -= [4., 1.5, 3.][i];
                b.safe_d_m = -b.safe_d_m;
                b.blocked_d_m = [-b.blocked_d_m[1], -b.blocked_d_m[0]];
            }
            let mut extra = geom.barriers[1];
            extra.s_m = 25.;
            geom.barriers.insert(0, extra);
        }
        Self {
            mode: ctx.choose(cfg.presets.rookie, cfg.presets.pro),
            geom,
            gate: ctx.variant == 2,
        }
    }
    pub fn place(&self, r: &mut Runner) {
        r.shields = self.mode.tournament_rescues;
        let (center, h) = self.track(r.s);
        r.x = center + r.d;
        r.y = h;
        r.ground = h;
        r.z = -r.s;
    }
    pub fn track(&self, s: f32) -> (f32, f32) {
        let g = &self.geom;
        let distance = (s - g.start_flat_m).max(0.);
        let step = g.ramp_m + g.landing_m;
        let i = ((distance / step) as usize).min(g.center_x_m.len() - 2);
        let u = ((distance - i as f32 * step) / g.ramp_m).clamp(0., 1.);
        let x = g.center_x_m[i] + (g.center_x_m[i + 1] - g.center_x_m[i]) * smooth(u);
        (x, (i as f32 + u) * g.rise_per_ramp_m)
    }
    fn barriers(&self, tick: u32) -> impl Iterator<Item = Barrier> + '_ {
        self.geom.barriers.iter().enumerate().map(move |(i, base)| {
            let mut b = *base;
            if self.gate {
                let t = ((tick % 240 + i as u32 * 80) % 240) as f32 / 120.;
                let offset = (smooth((t - 1.).abs()) - 0.5) * GATE_TRAVEL;
                let edge = usize::from(b.safe_d_m > 0.);
                b.blocked_d_m[edge] += offset;
                b.safe_d_m += offset * 0.5;
            }
            b
        })
    }
    pub fn safe_d(&self, s: f32, tick: u32) -> f32 {
        let g = &self.geom;
        self.barriers(tick)
            .map(|b| {
                let weight = (g.assist_approach_m - (s - b.s_m).abs())
                    / (g.assist_approach_m - g.assist_plateau_half_m);
                smooth(weight) * b.safe_d_m
            })
            .sum()
    }
    fn height(&self, tick: u32) -> f32 {
        config().lava.initial_y_m
            + tick.saturating_sub(self.mode.lava_starts_s * HZ) as f32 * DT * self.mode.lava_mps
    }
    pub fn lava(&self, ctx: Context, s: f32) -> f32 {
        let h = self.height(ctx.tick);
        if ctx.free {
            h.min(self.track(s).1 - 0.7)
        } else {
            h
        }
    }
    pub fn checkpoint(
        &self,
        ctx: Context,
        old: f32,
        s: f32,
        last: f32,
        deadline: Option<u32>,
    ) -> Option<f32> {
        let point = *self
            .geom
            .checkpoints_s_m
            .iter()
            .find(|&&p| p > last && p > old && p <= s)?;
        if ctx.free {
            return Some(point);
        }
        let speed = self
            .mode
            .assisted_forward_mps
            .unwrap_or(config().runner.max_forward_mps);
        let mut probe = s;
        // Include reaction time and another linear acceleration after resuming.
        let mut tick = ctx.tick + 2 * HZ;
        let mut k = 0_u32;
        while probe < self.geom.finish_s_m {
            if self.track(probe).1 < self.height(tick) + 0.5 {
                return None;
            }
            tick += 1;
            k += 1;
            probe += speed * (k as f32 * DT / config().runner.start_ramp_s).min(1.) * DT;
        }
        if deadline.is_some_and(|end| tick > end) {
            None
        } else {
            Some(point)
        }
    }
    fn rescue(&self, ctx: Context, r: &mut Runner, lava: f32) {
        r.rescue_ticks -= 1;
        if r.rescue_ticks > 0 {
            r.y = lava.max(r.ground) + 1.5;
            return;
        }
        for j in 0..=24 {
            let s = r.s + j as f32 * 0.25;
            if s > self.geom.finish_s_m - 1. {
                break;
            }
            if self.track(s).1 < lava + 0.5 {
                continue;
            }
            let d = self.safe_d(s, ctx.tick);
            if self.barriers(ctx.tick).any(|b| b.contains(s, d)) {
                continue;
            }
            r.s = s;
            r.d = d;
            r.run.immune = HZ;
            self.place_after_move(r);
            return;
        }
        r.lose(ctx.tick, LossReason::Lava);
    }
    fn place_after_move(&self, r: &mut Runner) {
        let (x, y) = self.track(r.s);
        r.x = x + r.d;
        r.z = -r.s;
        r.y = y;
        r.ground = y;
    }
    fn target(&self, ctx: Context, r: &mut Runner, input: Input) -> (f32, f32) {
        let body = &config().runner;
        if r.player() {
            if !input.held {
                return (0., r.d);
            }
            if self.mode.auto_route {
                return (
                    self.mode.assisted_forward_mps.unwrap(),
                    self.safe_d(r.s, ctx.tick) + input.x * 0.6,
                );
            }
            let speed = if input.forward < 0. {
                REVERSE_SPEED * input.forward
            } else {
                body.max_forward_mps * (input.forward / 0.9).min(1.)
            };
            return (speed, r.d + input.x * body.max_lateral_mps * DT);
        }
        if ctx.tick <= r.brain.reaction {
            return (0., r.d);
        }
        if (ctx.tick - r.brain.reaction - 1).is_multiple_of(HZ / 10) {
            let mut target = self.safe_d(r.s, ctx.tick) + r.brain.side * 0.55;
            for (i, b) in self.barriers(ctx.tick).enumerate() {
                let distance = b.s_m - r.s;
                // Late first decision makes actual wall contact possible.
                if (0.82..6.).contains(&distance) && r.brain.wrong(i as u32) {
                    target = r.brain.side * 0.45;
                }
            }
            r.brain.goal = target;
        }
        let [a, b] = self.mode.bot_speed_ratio;
        (
            body.max_forward_mps * (a + (b - a) * r.brain.skill),
            r.brain.goal,
        )
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input, lava: f32) {
        if r.rescue_ticks > 0 {
            self.rescue(ctx, r, lava);
            return;
        }
        let body = &config().runner;
        let (speed, target) = self.target(ctx, r, input);
        let assisted = r.player() && self.mode.auto_route;
        let top = if assisted {
            self.mode.assisted_forward_mps.unwrap()
        } else {
            body.max_forward_mps
        };
        let drive = r.run.accelerate(speed, top, body.start_ramp_s);
        let follow = assisted || !r.player();
        let side = r.run.steer(target - r.d, body.max_lateral_mps, follow);
        let before = r.s;
        let proposed_s = r.s + drive * DT;
        let proposed_d = r.d + side;
        let mut s = proposed_s.max(0.);
        let mut d = proposed_d;
        let edge = self.geom.width_m * 0.5;
        if self.mode.edge_guard {
            d = d.clamp(-edge + body.radius_m, edge - body.radius_m);
        }
        for (b, old) in self.barriers(ctx.tick).zip(self.barriers(ctx.tick - 1)) {
            b.slide(old, r.s, r.d, &mut s, &mut d);
        }
        r.run.blocked = s != proposed_s;
        if d != proposed_d {
            // Cancel just the component stopped by a wall or the edge guard.
            r.run.lateral = 0.;
        }
        let start_d = r.d;
        r.s = s;
        r.d = d;
        if d.abs() > edge {
            let leave = (edge * d.signum() - start_d) / (d - start_d);
            let finish = if s > before {
                (self.geom.finish_s_m - before) / (s - before)
            } else {
                f32::INFINITY
            };
            if leave < finish {
                r.s = before + (s - before) * leave;
                r.d = d.signum() * edge;
                self.place_after_move(r);
                r.lose(ctx.tick, LossReason::Fall);
                return;
            }
            r.d = start_d + (d - start_d) * finish;
        }
        self.place_after_move(r);
        r.crossing(ctx.tick, before, self.geom.finish_s_m);
        if r.finished {
            self.place_after_move(r);
            return;
        }
        r.run.wet = if r.run.immune == 0 && r.y <= lava {
            r.run.wet + 1
        } else {
            0
        };
        r.run.immune = r.run.immune.saturating_sub(1);
        if r.run.wet >= config().lava.contact_ticks {
            if r.shield() {
                r.rescue_ticks = (self.mode.rescue_delay_s * HZ as f32).round() as u32;
                r.run = Motion::default();
                r.y = lava.max(r.ground) + 1.5;
            } else {
                r.lose(ctx.tick, LossReason::Lava);
            }
        }
    }
    pub(super) fn countdown(&self, ctx: Context) -> Option<u32> {
        let left = (self.mode.lava_starts_s * HZ).saturating_sub(ctx.tick);
        (left > 0 && left <= config().lava.warning_seconds * HZ).then(|| left.div_ceil(HZ))
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        if let Some(seconds) = self.countdown(ctx) {
            return format!("Лава через {seconds}");
        }
        if r.rescue_ticks > 0 {
            return "Страховка!".into();
        }
        if let Some(b) = self
            .barriers(ctx.tick)
            .find(|b| (-0.8..=6.5).contains(&(b.s_m - r.s)))
        {
            return if b.safe_d_m > 0. {
                "Держись правее"
            } else {
                "Держись левее"
            }
            .into();
        }
        if r.ground - self.lava(ctx, r.s) < 0.6 {
            return "Лава близко!".into();
        }
        ctx.choose("Удерживай, чтобы бежать", "Вперёд и в обход")
            .into()
    }
    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let h = self.geom.barrier_height_m;
        for (b, base) in self.barriers(ctx.tick).zip(&self.geom.barriers) {
            let (cx, y) = self.track(b.s_m);
            // A sliding panel retracts over the edge of the track. Keep the
            // open end on the collider and its physical width constant.
            let width = base.blocked_d_m[1] - base.blocked_d_m[0]
                + if self.gate { GATE_TRAVEL * 0.5 } else { 0. };
            let center = if b.safe_d_m > 0. {
                b.blocked_d_m[1] - width * 0.5
            } else {
                b.blocked_d_m[0] + width * 0.5
            };
            out.push(Part::new(
                PartKind::Wall,
                [cx + center, y + h * 0.5, -b.s_m],
                [width, h, b.thickness_m],
            ));
            out.push(Part::new(
                PartKind::Guide,
                [cx + b.safe_d_m, y + 0.05, -b.s_m],
                [0.85, 0.09, 0.36],
            ));
        }
        if ctx.help || ctx.rookie {
            for i in 1..=9 {
                let s = r.s.floor() + i as f32;
                if s >= self.geom.finish_s_m {
                    break;
                }
                let (cx, y) = self.track(s);
                out.push(Part::new(
                    PartKind::Guide,
                    [cx + self.safe_d(s, ctx.tick), y + 0.065, -s],
                    [0.20, 0.08, 0.30],
                ));
            }
        }
    }
}

impl Barrier {
    fn contains(self, s: f32, d: f32) -> bool {
        (s - self.s_m).abs() < self.thickness_m * 0.5 + AXIS_RADIUS
            && d > self.blocked_d_m[0] - AXIS_RADIUS
            && d < self.blocked_d_m[1] + AXIS_RADIUS
    }
    fn slide(self, old: Self, s0: f32, d0: f32, s: &mut f32, d: &mut f32) {
        // Swept centre against a radius-expanded slab. Only the open side can
        // be reached laterally, so the moving gate reduces to one half-space.
        let near = self.s_m - self.thickness_m * 0.5 - AXIS_RADIUS;
        let far = self.s_m + self.thickness_m * 0.5 + AXIS_RADIUS;
        if (*s <= near && s0 <= near) || (*s >= far && s0 >= far) {
            return;
        }
        let side = self.safe_d_m.signum();
        let edge = usize::from(side > 0.);
        let open = side * self.blocked_d_m[edge] + AXIS_RADIUS;
        let a = side * (d0 - old.blocked_d_m[edge]) - AXIS_RADIUS;
        let b = side * (*d) - open;
        if a >= 0. && b >= 0. {
            return;
        }
        let entry = if s0 <= near {
            Some(near)
        } else if s0 >= far {
            Some(far)
        } else {
            None
        };
        if let Some(line) = entry {
            let fraction = (line - s0) / (*s - s0);
            if a + (b - a) * fraction < 0. {
                *s = line;
                return;
            }
        }
        if b < 0. {
            let crossing = (a / (a - b)).clamp(0., 1.);
            let impact = s0 + (*s - s0) * crossing;
            if impact >= near && impact <= far {
                *d = side * open;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acceleration_braking_and_reversal_are_bounded() {
        for speed in [2.3_f32, 2.6] {
            let mut motion = Motion::default();
            for tick in 1..=12 {
                let v = motion.accelerate(speed, speed, 0.2);
                assert!((v - speed * tick as f32 / 12.).abs() < 1e-5);
            }
            let mut stop = motion.clone();
            let mut distance = 0.;
            for _ in 0..6 {
                let v = stop.accelerate(0., speed, 0.2);
                assert!(v >= 0.);
                distance += v * DT;
            }
            assert_eq!(stop.drive, 0.);
            assert!((0.08..0.12).contains(&distance));

            for _ in 0..6 {
                assert!(motion.accelerate(-REVERSE_SPEED, speed, 0.2) >= 0.);
            }
            assert_eq!(motion.drive, 0.);
            for _ in 0..12 {
                motion.accelerate(-REVERSE_SPEED, speed, 0.2);
            }
            assert!((motion.drive + REVERSE_SPEED).abs() < 1e-5);
        }
    }

    #[test]
    fn releasing_against_wall_stores_no_forward_impulse() {
        let mut ctx = Context {
            seed: 0,
            tick: 0,
            rookie: false,
            variant: 0,
            help: false,
            free: true,
        };
        let track = Track::new(ctx);
        let mut player = Runner::new(PLAYER, ctx);
        player.s = 41.;
        for _ in 0..30 {
            ctx.tick += 1;
            track.step(
                ctx,
                &mut player,
                Input {
                    held: true,
                    forward: 1.,
                    ..Input::default()
                },
                -1.,
            );
        }
        assert!(player.run.blocked);
        let at_wall = player.s;
        for _ in 0..28 {
            ctx.tick += 1;
            track.step(
                ctx,
                &mut player,
                Input {
                    held: true,
                    x: 1.,
                    ..Input::default()
                },
                -1.,
            );
        }
        assert!(player.d > 1. && player.alive);
        assert_eq!(player.s, at_wall);
        ctx.tick += 1;
        track.step(ctx, &mut player, Input::default(), -1.);
        assert!(player.s == at_wall && player.run.lateral < 3.);
    }

    #[test]
    fn wet_counter_resets_after_clear_tick() {
        let mut ctx = Context {
            seed: 0,
            tick: 1,
            rookie: false,
            variant: 0,
            help: false,
            free: false,
        };
        let track = Track::new(ctx);
        let mut player = Runner::new(PLAYER, ctx);
        for tick in 1..=48 {
            ctx.tick = tick;
            track.step(
                ctx,
                &mut player,
                Input::default(),
                if tick == 24 { -0.1 } else { 0. },
            );
            assert_eq!(player.alive, tick < 48);
        }
        assert_eq!(player.out_tick, Some(48));
    }
    #[test]
    fn cannot_tunnel_or_push_through_a_barrier_from_either_direction() {
        let wall = config().track.barriers[0];
        for (start, mut end, expected) in [(37., 48., 41.22), (47., 38., 42.78)] {
            let mut d = 0.;
            wall.slide(wall, start, 0., &mut end, &mut d);
            assert!((end - expected).abs() < 0.0001);
        }
        let (mut s, mut d) = (42.5, -1.);
        wall.slide(wall, 42., 1.2, &mut s, &mut d);
        assert_eq!(s, 42.5);
        assert!((d - 0.33).abs() < 0.0001);
    }
    #[test]
    fn checkpoint_rejects_an_unreachable_finish_and_dangerous_return() {
        let mut ctx = Context {
            seed: 0,
            tick: 1500,
            rookie: false,
            variant: 0,
            help: false,
            free: false,
        };
        let track = Track::new(ctx);
        assert_eq!(track.checkpoint(ctx, 33.99, 34., 0., Some(3600)), None);
        ctx.tick = 810;
        assert_eq!(track.checkpoint(ctx, 33.99, 34., 0., Some(1200)), None);
        assert_eq!(track.checkpoint(ctx, 33.99, 34., 0., Some(3600)), Some(34.));
    }
}
