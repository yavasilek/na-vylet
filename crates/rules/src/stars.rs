//! Star Hunt. Everyone sees the same layout, but no runner can take a
//! collectible away from another. All positions exposed here are world XYZ.
use super::*;

const HALF: f32 = 5.;
const SPEED: f32 = 4.2;
const START_Z: f32 = 4.15;
const PORTAL: [f32; 3] = [0., 0.85, -4.25];
const GATE: u8 = 8;
const GATE_RADIUS: f32 = 0.67;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarState {
    /// Only the first `total` entries are active. Collected stars keep their indices.
    pub positions: [[f32; 3]; 8],
    pub portal: [f32; 3],
    pub total: usize,
    pub collected: usize,
    /// One bit per collected star, starting with bit zero.
    pub mask: u16,
    /// A star index or 8 for the unlocked portal.
    pub target: Option<u8>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    mask: u16,
    target: Option<u8>,
    velocity: (f32, f32),
    decide_at: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Stars {
    positions: [[f32; 3]; 8],
    total: usize,
}

// Templates leave room around both the launch pad and the gate. The ring
// uses precomputed polygon vertices so generation needs no platform trig.
const CONSTELLATION: [[f32; 2]; 8] = [
    [-3.55, 2.48],
    [-2.9, -2.05],
    [-0.22, -0.05],
    [2.55, -2.57],
    [3.60, 1.88],
    [-3.82, 0.23],
    [1.11, 2.37],
    [-0.82, -2.37],
];
const PENTAGON: [[f32; 2]; 5] = [
    [3.72, 0.],
    [1.15, 2.62],
    [-3.01, 1.62],
    [-3.01, -1.62],
    [1.15, -2.62],
];
const OCTAGON: [[f32; 2]; 8] = [
    [3.52, 1.13],
    [1.46, 2.73],
    [-1.46, 2.73],
    [-3.52, 1.13],
    [-3.52, -1.13],
    [-1.46, -2.73],
    [1.46, -2.73],
    [3.52, -1.13],
];
const ZIGZAG: [[f32; 2]; 5] = [
    [-2.82, 3.15],
    [2.82, 1.57],
    [-2.82, 0.],
    [2.82, -1.57],
    [-2.82, -3.15],
];
const DOUBLE_ZIGZAG: [[f32; 2]; 8] = [
    [-3.48, 3.],
    [1.6, 3.],
    [3.48, 1.],
    [-1.6, 1.],
    [-3.48, -1.],
    [1.6, -1.],
    [3.48, -3.],
    [-1.6, -3.],
];

/// Earliest point on this tick's travel segment entering a circular trigger.
/// In particular, two finishes in one tick are ordered by actual arrival.
fn entry(from: [f32; 2], to: [f32; 2], goal: [f32; 3], radius: f32) -> Option<f32> {
    let (x, z) = (goal[0] - from[0], goal[2] - from[1]);
    let outside = x * x + z * z - radius * radius;
    if outside <= 0. {
        return Some(0.);
    }
    let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
    let toward = x * dx + z * dz;
    let discriminant = toward * toward - (dx * dx + dz * dz) * outside;
    if toward <= 0. || discriminant < 0. {
        return None;
    }
    let t = outside / (toward + discriminant.sqrt());
    (t <= 1.).then_some(t)
}

impl Stars {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let layout: &[[f32; 2]] = match (ctx.variant, ctx.rookie) {
            (1, true) => &PENTAGON,
            (1, false) => &OCTAGON,
            (2, true) => &ZIGZAG,
            (2, false) => &DOUBLE_ZIGZAG,
            _ => &CONSTELLATION[..ctx.choose(5, 8)],
        };
        let mirror = if mix(ctx.seed, 0) & 1 == 0 { -1. } else { 1. };
        let mut positions = [[0.; 3]; 8];
        for (i, &[x, z]) in layout.iter().enumerate() {
            let jitter = |axis: u64| (unit(ctx.seed, 10 + 2 * i as u64 + axis) - 0.5) * 0.32;
            positions[i] = [mirror * (x + jitter(0)), 0.68, z + jitter(1)];
        }
        for runner in runners {
            runner.stars = Motion {
                decide_at: runner.brain.reaction,
                ..Motion::default()
            };
            runner.d = if runner.player() {
                0.
            } else {
                runner.brain.side * 1.05
            };
            runner.s = -START_Z;
            runner.line_pose();
        }
        Self {
            positions,
            total: layout.len(),
        }
    }

    fn complete(&self, r: &Runner) -> bool {
        r.stars.mask == (1_u16 << self.total) - 1
    }

    fn available(&self, r: &Runner, i: u8) -> bool {
        if i == GATE {
            self.complete(r)
        } else {
            usize::from(i) < self.total && r.stars.mask & (1 << i) == 0
        }
    }

    fn bot_target(&self, r: &Runner) -> u8 {
        if self.complete(r) {
            return GATE;
        }
        // A lapse changes the route, never the physics or the player's stars.
        let distracted = r.brain.wrong(r.stars.mask as u32);
        let score = |&i: &u8| {
            let [x, _, z] = self.positions[usize::from(i)];
            let distance = (r.x - x).hypot(r.z - z);
            let bias = unit(r.brain.seed, 300 + i as u64);
            distance + bias * if distracted { 6. } else { 1. - r.brain.skill }
        };
        (0..self.total as u8)
            .filter(|&i| self.available(r, i))
            .min_by(|a, b| score(a).total_cmp(&score(b)))
            .expect("an unfinished board has a remaining star")
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        let mut command = Input::default();
        if r.player() {
            if input.held && (input.x != 0. || input.forward != 0.) {
                r.stars.target = None;
                command = input;
            } else if let Some(index) = input.tile.filter(|&i| self.available(r, i)) {
                r.stars.target = Some(index);
            }
        } else if r.stars.target.is_none() && ctx.tick >= r.stars.decide_at {
            r.stars.target = Some(self.bot_target(r));
        }
        if let Some(index) = r.stars.target {
            let [x, _, z] = if index == GATE {
                PORTAL
            } else {
                self.positions[usize::from(index)]
            };
            let (dx, ds) = (x - r.x, r.z - z);
            let distance = dx.hypot(ds).max(SPEED * DT);
            command.held = true;
            command.x = dx / distance;
            command.forward = ds / distance;
        }
        let from = [r.x, r.z];
        let (dx, ds) = steer(&mut r.stars.velocity, command, SPEED);
        let edge = HALF - AXIS_RADIUS;
        let advance = |x: f32, v: f32, velocity: &mut f32| {
            let next = x + v;
            if next.abs() >= edge {
                *velocity = 0.;
            }
            next.clamp(-edge, edge)
        };
        r.d = advance(r.d, dx, &mut r.stars.velocity.0);
        r.s = advance(r.s, ds, &mut r.stars.velocity.1);
        r.line_pose();
        let to = [r.x, r.z];
        if self.complete(r) {
            if let Some(t) = entry(from, to, PORTAL, GATE_RADIUS) {
                r.d = from[0] + (to[0] - from[0]) * t;
                r.s = -from[1] - (to[1] - from[1]) * t;
                r.line_pose();
                r.stars.target = None;
                r.finish(ctx.tick, t);
            }
            return;
        }
        let radius = ctx.choose(0.58, 0.5) + if ctx.help { 0.24 } else { 0. };
        for (i, &position) in self.positions[..self.total].iter().enumerate() {
            if r.stars.mask & (1 << i) == 0 && entry(from, to, position, radius).is_some() {
                r.stars.mask |= 1 << i;
                // Crossing another star en route does not cancel the requested
                // destination. Reaching it requires a fresh choice afterwards.
                if r.stars.target == Some(i as u8) {
                    r.stars.target = None;
                    r.stars.velocity = (0., 0.);
                    r.stars.decide_at = ctx.tick
                        + r.brain.reaction
                        + ((1. - r.brain.skill) * ctx.choose(40., 19.)) as u32;
                }
            }
        }
    }

    pub fn state(&self, _ctx: Context, r: &Runner) -> StarState {
        StarState {
            positions: self.positions,
            portal: PORTAL,
            total: self.total,
            collected: r.stars.mask.count_ones() as usize,
            mask: r.stars.mask,
            target: r.stars.target,
        }
    }

    pub fn parts(&self, _ctx: Context, _r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::floor(0., 0., HALF * 2., HALF * 2.));
    }

    pub fn hint(&self, _ctx: Context, r: &Runner) -> String {
        if r.finished {
            "Финиш!".into()
        } else if self.complete(r) {
            "Коснись портала".into()
        } else {
            "Коснись звезды".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(variant: u8, rookie: bool, seed: u64) -> Context {
        Context {
            seed,
            variant,
            rookie,
            tick: 0,
            free: false,
            help: false,
        }
    }

    fn player(ctx: Context) -> (Stars, Runner) {
        let mut r = Runner::new(PLAYER, ctx);
        let hunt = Stars::new(ctx, std::slice::from_mut(&mut r));
        (hunt, r)
    }

    fn tap(ctx: &mut Context, hunt: &Stars, r: &mut Runner, tile: Option<u8>) {
        ctx.tick += 1;
        hunt.step(
            *ctx,
            r,
            Input {
                tile,
                ..Input::default()
            },
        );
    }

    #[test]
    fn layouts_leave_room_for_stars_start_and_gate() {
        let distance = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
        for variant in 0..3 {
            for rookie in [true, false] {
                for seed in 0..128 {
                    let ctx = context(variant, rookie, seed);
                    let (hunt, r) = player(ctx);
                    let s = hunt.state(ctx, &r);
                    assert_eq!(s.total, ctx.choose(5, 8));
                    assert_eq!(s.positions, player(ctx).0.positions);
                    assert_ne!(
                        s.positions,
                        player(context(variant, rookie, seed + 1)).0.positions
                    );
                    for (i, &p) in s.positions[..s.total].iter().enumerate() {
                        assert!(p[0].abs().max(p[2].abs()) + 0.85 < HALF);
                        assert!(distance(p, [r.x, 0., r.z]) > 1.5);
                        assert!(distance(p, s.portal) > 1.5);
                        assert!(s.positions[..i].iter().all(|&q| distance(p, q) > 1.5));
                    }
                }
            }
        }
    }

    #[test]
    fn tap_in_either_order_then_choose_portal_separately() {
        for variant in 0..3 {
            for rookie in [true, false] {
                for seed in 0..32 {
                    let mut ctx = context(variant, rookie, seed);
                    let (hunt, mut r) = player(ctx);
                    let limit = ctx.choose(60, 45) * HZ;
                    for i in 0..hunt.total {
                        let index = if seed.is_multiple_of(2) {
                            i
                        } else {
                            hunt.total - i - 1
                        };
                        if !hunt.available(&r, index as u8) {
                            continue;
                        }
                        tap(&mut ctx, &hunt, &mut r, Some(index as u8));
                        while r.stars.target.is_some() && ctx.tick < limit {
                            tap(&mut ctx, &hunt, &mut r, None);
                        }
                        assert_ne!(r.stars.mask & (1 << index), 0);
                    }
                    assert!(hunt.complete(&r));
                    let pos = (r.x, r.z);
                    for _ in 0..HZ {
                        tap(&mut ctx, &hunt, &mut r, None);
                    }
                    assert_eq!((r.x, r.z), pos);
                    assert!(r.active());
                    tap(&mut ctx, &hunt, &mut r, Some(GATE));
                    while r.active() && ctx.tick < limit {
                        tap(&mut ctx, &hunt, &mut r, None);
                    }
                    assert!(r.finished && ctx.tick < limit);
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                    assert_eq!(r.stars.target, None);
                    assert!((r.x.hypot(r.z - PORTAL[2]) - GATE_RADIUS).abs() < 0.00001);
                }
            }
        }
    }

    #[test]
    fn crossing_a_star_on_the_way_keeps_the_intended_target() {
        let mut ctx = context(0, true, 12);
        let (mut hunt, mut r) = player(ctx);
        hunt.positions[0] = [0., 0.68, 2.];
        hunt.positions[1] = [0., 0.68, 0.];
        tap(&mut ctx, &hunt, &mut r, Some(1));
        for _ in 0..32 {
            tap(&mut ctx, &hunt, &mut r, None);
        }
        assert_eq!(r.stars.mask, 1);
        assert_eq!(r.stars.target, Some(1));
        for _ in 0..32 {
            tap(&mut ctx, &hunt, &mut r, None);
        }
        assert_eq!(r.stars.mask & 3, 3);
        assert_eq!(r.stars.target, None);
    }

    #[test]
    fn entry_uses_first_contact_including_tangent_and_ignores_misses() {
        let goal = [1., 0.68, 0.];
        assert_eq!(entry([0., 0.], [2., 0.], goal, 0.5), Some(0.25));
        assert_eq!(entry([0., 0.5], [2., 0.5], goal, 0.5), Some(0.5));
        assert_eq!(entry([0., 0.51], [2., 0.51], goal, 0.5), None);
        assert_eq!(entry([0., 0.], [-1., 0.], goal, 0.5), None);
        assert_eq!(entry([0., 0.], [0.4, 0.], goal, 0.5), None);
    }

    #[test]
    fn stale_taps_do_not_cancel_a_route_but_a_stick_move_does() {
        let mut ctx = context(1, true, 54);
        let (hunt, mut r) = player(ctx);
        r.stars.mask = 1;
        tap(&mut ctx, &hunt, &mut r, Some(1));
        assert_eq!(r.stars.target, Some(1));
        tap(&mut ctx, &hunt, &mut r, Some(2));
        for tile in [None, Some(0), Some(7), Some(GATE), Some(u8::MAX)] {
            tap(&mut ctx, &hunt, &mut r, tile);
            assert_eq!(r.stars.target, Some(2));
        }
        hunt.step(
            ctx,
            &mut r,
            Input {
                held: true,
                ..Input::default()
            },
        );
        assert_eq!(r.stars.target, Some(2));
        let manual = Input {
            held: true,
            x: 1.,
            forward: 1.,
            ..Input::default()
        };
        for _ in 0..200 {
            let before = (r.x, r.z);
            hunt.step(ctx, &mut r, manual);
            assert_eq!(r.stars.target, None);
            assert!((r.x - before.0).hypot(r.z - before.1) <= SPEED * DT + 1e-6);
        }
        assert_eq!((r.x, -r.z), (HALF - AXIS_RADIUS, HALF - AXIS_RADIUS));
    }

    #[test]
    fn closed_gate_cannot_finish_and_help_expands_pickup() {
        for rookie in [true, false] {
            let mut ctx = context(2, rookie, 108);
            let (hunt, mut r) = player(ctx);
            r.s = -PORTAL[2];
            r.line_pose();
            tap(&mut ctx, &hunt, &mut r, Some(GATE));
            assert!(r.active() && r.stars.target.is_none());
            let [x, _, z] = hunt.positions[0];
            r.d = x + 0.68;
            r.s = -z;
            r.line_pose();
            tap(&mut ctx, &hunt, &mut r, None);
            assert_eq!(r.stars.mask, 0);
            ctx.help = true;
            tap(&mut ctx, &hunt, &mut r, None);
            assert_eq!(r.stars.mask, 1);
        }
    }

    #[test]
    fn bot_collections_and_finishes_are_private_and_independent_of_step_order() {
        for variant in 0..3 {
            for rookie in [true, false] {
                let mut ctx = context(variant, rookie, 293);
                let mut crowd = NUMBERS.map(|id| Runner::new(id, ctx));
                let hunt = Stars::new(ctx, &mut crowd);
                let mut reversed = crowd.clone();
                for tick in 1..=ctx.choose(60, 45) * HZ {
                    ctx.tick = tick;
                    for r in crowd.iter_mut().chain(reversed.iter_mut().rev()) {
                        if r.active() {
                            hunt.step(ctx, r, Input::default());
                        }
                    }
                    if crowd[1..].iter().all(|r| r.finished) {
                        break;
                    }
                }
                assert!(crowd[0].active());
                assert_eq!(crowd[0].stars.mask, 0);
                for (a, b) in crowd[1..].iter().zip(&reversed[1..]) {
                    assert!(a.finished && hunt.complete(a));
                    assert_eq!(a.finish_tick, b.finish_tick);
                    assert_eq!(a.finish_fraction, b.finish_fraction);
                    assert_eq!(hunt.state(ctx, a), hunt.state(ctx, b));
                }
            }
        }
    }
}
