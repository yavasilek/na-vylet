//! One board per competitor. All geometry, including the hint and the
//! swipe coordinate, uses the same top-down (X, Z) plane, Z growing down.
use super::*;

type Point = [f32; 2];
const EDGE: f32 = 4.;
const BALL: f32 = 0.21;
const RAIL: f32 = EDGE - BALL;
const PADDLE_Z: f32 = 3.25;
const DEPTH: f32 = 0.36;
const CONTACT: f32 = PADDLE_Z - DEPTH * 0.5 - BALL;
const BUMPER: u8 = 3;
const FLASH: u32 = 15;
const REST: u32 = 27;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrystalBlock {
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    /// 1 regular, 2 armoured, 3 permanent bumper.
    pub hp: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrystalState {
    pub blocks: [Option<CrystalBlock>; 12],
    pub ball: Point,
    pub velocity: Point,
    pub radius: f32,
    pub paddle: f32,
    pub paddle_z: f32,
    pub width: f32,
    /// Input coordinate 0..=100. Follow the ball going up, then intercept
    /// its return, including side wall reflections, on the way down.
    pub target: u8,
    pub broken: usize,
    pub total: usize,
    pub misses: usize,
    pub respawning: bool,
    /// -1 miss, 1 shattered, 2 chipped, 3 bumper, 4 paddle, 5 wall.
    pub feedback: i8,
    pub last_hit: Option<Point>,
    pub flash: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) broken: usize,
    damage: [u8; 12],
    paddle: f32,
    goal: f32,
    ball: Point,
    dir: Point,
    misses: usize,
    rest: u32,
    returns: u32,
    last_catch: f32,
    flight: u32,
    feedback: i8,
    hit: Point,
    flash: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Crystal {
    blocks: [Option<CrystalBlock>; 12],
    total: usize,
}

fn unit_vector(x: f32, z: f32) -> Point {
    let length = x.hypot(z);
    [x / length, z / length]
}

fn moved(p: Point, d: Point, distance: f32) -> Point {
    [p[0] + d[0] * distance, p[1] + d[1] * distance]
}

impl CrystalBlock {
    // Sweep the disc against the actual faces and round corner arcs. A
    // square expanded box would report a hit even in the empty corners.
    fn impact(self, p: Point, d: Point, limit: f32) -> Option<(f32, Point)> {
        let q = [p[0] - self.x, p[1] - self.z];
        let h = [self.width * 0.5, self.depth * 0.5];
        let mut entry = f32::NEG_INFINITY;
        let mut axis = 0;
        for i in 0..2 {
            let reach = h[i] + BALL;
            if q[i].abs() > reach + limit * d[i].abs() {
                return None;
            }
            if d[i].abs() > 1e-6 {
                let t = (-d[i].signum() * reach - q[i]) / d[i];
                if t > entry {
                    entry = t;
                    axis = i;
                }
            }
        }
        if entry > limit {
            return None;
        }
        let other = 1 - axis;
        let at = moved(q, d, entry);
        let mut n = [0.; 2];
        n[axis] = -d[axis].signum();
        if at[other].abs() <= h[other] {
            return (entry >= -1e-5).then_some((entry.max(0.), n));
        }
        let mut v = q;
        v[axis] -= n[axis] * h[axis];
        v[other] -= at[other].signum() * h[other];
        let dot = d[0] * v[0] + d[1] * v[1];
        let gap = dot * dot - (v[0] * v[0] + v[1] * v[1] - BALL * BALL);
        if gap <= 0. {
            return None;
        }
        let t = -dot - gap.sqrt();
        if t < -1e-5 || t > limit {
            return None;
        }
        let [x, z] = moved(v, d, t);
        Some((t.max(0.), unit_vector(x, z)))
    }
}

impl Motion {
    fn flash(&mut self, event: i8) {
        self.feedback = event;
        self.hit = self.ball;
        self.flash = FLASH;
    }
    fn direction(&self, ctx: Context) -> Point {
        if self.dir != [0., 0.] {
            return self.dir;
        }
        // Start on the way down and outside the parked paddle's reach.
        // After a rally, serve towards the side opposite the last catch.
        // A missed serve repeats until intercepted, retaining all damage.
        let sign = if self.returns > 0 {
            -self.last_catch.signum()
        } else if ctx.seed & 1 == 0 {
            1.
        } else {
            -1.
        };
        unit_vector(
            sign * (2.1 + unit(ctx.seed, 4201 + u64::from(self.returns)) * 0.56),
            CONTACT,
        )
    }
    fn intercept(&self, ctx: Context) -> f32 {
        let [dx, dz] = self.direction(ctx);
        if dz < 0. {
            return self.ball[0];
        }
        let x = self.ball[0] + dx * (CONTACT - self.ball[1]) / dz;
        RAIL - ((x + RAIL).rem_euclid(4. * RAIL) - 2. * RAIL).abs()
    }
}

fn tile(x: f32) -> u8 {
    (50. + 50. * x / EDGE).round().clamp(0., 100.) as u8
}

impl Crystal {
    pub fn new(ctx: Context) -> Self {
        let mut blocks = [None; 12];
        let cols = ctx.choose(3, 4);
        for row in 0..2 {
            let armour = mix(ctx.seed, 4200 + row as u64) as usize % cols;
            for col in 0..cols {
                let i = row * cols + col;
                let shift = (unit(ctx.seed, 4300 + i as u64) - 0.5) * 0.16;
                blocks[i] = Some(CrystalBlock {
                    x: (col as f32 - (cols - 1) as f32 * 0.5) * ctx.choose(2.12, 1.63) + shift,
                    z: -2.94 + 1.32 * row as f32,
                    width: ctx.choose(1.55, 1.25),
                    depth: 0.71,
                    hp: 1 + u8::from(ctx.variant == 1 && col == armour),
                });
            }
        }
        if ctx.variant == 2 {
            for (i, side) in [-1., 1.].into_iter().enumerate() {
                blocks[10 + i] = Some(CrystalBlock {
                    x: side * 3.59,
                    z: -0.42,
                    width: 0.82,
                    depth: 1.1,
                    hp: BUMPER,
                });
            }
        }
        Self {
            blocks,
            total: cols * 2,
        }
    }

    fn width(ctx: Context) -> f32 {
        ctx.choose(2.30, 1.94) + if ctx.help { 0.56 } else { 0. }
    }

    fn speed(ctx: Context) -> f32 {
        ctx.choose(5.15, 6.15) * if ctx.help { 0.85 } else { 1. }
    }

    fn live(&self, m: &Motion, i: usize) -> Option<CrystalBlock> {
        let mut block = self.blocks[i]?;
        block.hp -= m.damage[i];
        (block.hp != 0).then_some(block)
    }

    pub fn state(&self, r: &Runner, ctx: Context) -> CrystalState {
        let m = &r.crystal;
        let velocity = if m.rest == 0 && r.active() {
            m.direction(ctx).map(|v| v * Self::speed(ctx))
        } else {
            [0.; 2]
        };
        CrystalState {
            blocks: std::array::from_fn(|i| self.live(m, i)),
            ball: m.ball,
            velocity,
            radius: BALL,
            paddle: m.paddle,
            paddle_z: PADDLE_Z,
            width: Self::width(ctx),
            target: tile(m.intercept(ctx)),
            broken: m.broken,
            total: self.total,
            misses: m.misses,
            respawning: m.rest > 0,
            feedback: m.feedback,
            last_hit: (m.flash > 0).then_some(m.hit),
            flash: m.flash as f32 / FLASH as f32,
        }
    }

    fn rebound(&self, m: &Motion, half: f32, paddle: f32) -> Point {
        let limit = EDGE - half;
        // Even a perfect catch at the rail is off-centre geometrically.
        // Measure the player's aim relative to the closest reachable centre.
        let offset = ((m.ball[0].clamp(-limit, limit) - paddle) / half).clamp(-1., 1.);
        if offset.abs() > 0.60 {
            return unit_vector(offset * 1.35, -1.);
        }
        // A centred catch aims at a remaining crystal. Sliding the paddle
        // selects the side, with a slight preference for the closest row.
        let aim = m.ball[0] + offset * 5.;
        let target = (0..self.total)
            .filter_map(|i| self.live(m, i))
            .min_by(|a, b| {
                let rank = |block: &CrystalBlock| (block.x - aim).abs() - block.z * 0.3;
                rank(a).total_cmp(&rank(b))
            })
            .expect("an active board has a crystal");
        unit_vector(target.x - m.ball[0], target.z - m.ball[1])
    }

    fn bot(ctx: Context, r: &Runner) -> Option<u8> {
        let m = &r.crystal;
        let delay = r.brain.reaction + ctx.choose(5, 8);
        if ctx.tick < delay || !ctx.tick.is_multiple_of(delay) {
            return None;
        }
        let key = 4500 + m.returns + m.misses as u32;
        // Estimate the return from the current position. Less experienced
        // rivals trail the ball, especially after a change of direction.
        let lead = if r.brain.wrong(key) {
            0.
        } else {
            0.1 + 0.6 * r.brain.skill
        };
        let error = (unit(r.brain.seed, u64::from(key)) - 0.5)
            * (ctx.choose(1.95, 2.15) - 0.9 * r.brain.skill);
        Some(tile(
            m.ball[0] + lead * (m.intercept(ctx) - m.ball[0]) + error,
        ))
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let command = if r.player() {
            input.tile.filter(|x| *x <= 100)
        } else {
            Self::bot(ctx, r)
        };
        let m = &mut r.crystal;
        let half = Self::width(ctx) * 0.5;
        if let Some(x) = command {
            m.goal = ((f32::from(x) - 50.) * EDGE / 50.).clamp(half - EDGE, EDGE - half);
        }
        let old = m.paddle;
        m.paddle = approach(m.paddle, m.goal, 10. * DT);
        r.x = m.paddle;
        r.z = PADDLE_Z;
        m.flash = m.flash.saturating_sub(1);
        if m.flash == 0 {
            m.feedback = 0;
        }
        if m.rest > 0 {
            m.rest -= 1;
            return;
        }
        m.flight += 1;
        m.dir = m.direction(ctx);
        let stride = Self::speed(ctx) * DT;
        let mut left = stride;
        // Carry the unused part of the tick through the reflection. A
        // corner can involve both axes, or a brick and a side wall.
        for _ in 0..4 {
            let [dx, dz] = m.dir;
            let [x, z] = m.ball;
            let mut distance = if dz > 0. {
                (CONTACT - z) / dz
            } else {
                (-RAIL - z) / dz
            };
            let mut normal = [0., -dz.signum()];
            let mut paddle = dz > 0.;
            let mut hit = None;
            if dx != 0. {
                let wall = (dx.signum() * RAIL - x) / dx;
                if wall < distance {
                    distance = wall;
                    normal = [-dx.signum(), 0.];
                    paddle = false;
                }
            }
            for i in 0..self.blocks.len() {
                if let Some(block) = self.live(m, i)
                    && let Some((t, n)) = block.impact(m.ball, m.dir, left.min(distance))
                {
                    hit = Some((i, block.hp));
                    normal = n;
                    distance = t;
                    paddle = false;
                }
            }
            if distance > left {
                m.ball = moved(m.ball, m.dir, left);
                break;
            }
            m.ball = moved(m.ball, m.dir, distance.max(0.));
            left -= distance.max(0.);
            let fraction = 1. - left / stride;
            if paddle {
                let at = old + (m.paddle - old) * fraction;
                // Include a grazing disc, and measure both contact and aim
                // against the same interpolated paddle on a moving swipe.
                if (m.ball[0] - at).abs() > half + BALL + 1e-5 {
                    m.flash(-1);
                    m.misses += 1;
                    m.dir = [0.; 2];
                    m.ball = [0.; 2];
                    m.flight = 0;
                    m.rest = REST;
                    return;
                }
                m.dir = self.rebound(m, half, at);
                m.returns += 1;
                m.last_catch = at;
                m.flight = 0;
                m.flash(4);
            } else {
                if let Some((i, hp)) = hit {
                    if hp != BUMPER {
                        m.damage[i] += 1;
                        if hp == 1 {
                            m.broken += 1;
                            r.s = m.broken as f32;
                        }
                    }
                    m.flash(hp as i8);
                    if m.broken == self.total {
                        r.finish(ctx.tick, fraction);
                        return;
                    }
                } else {
                    m.flash(5);
                }
                let dot = dx * normal[0] + dz * normal[1];
                let [vx, vz] = moved(m.dir, normal, -2. * dot);
                // Prevent a horizontal orbit between parallel side walls.
                m.dir = unit_vector(vx, vz.signum() * vz.abs().max(0.46));
            }
        }
        // A repeated bumper corner trap gets a fresh serve, never a penalty.
        if m.flight > 5 * HZ {
            m.dir = [0.; 2];
            m.ball = [0.; 2];
            m.flight = 0;
            m.rest = REST;
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let s = self.state(r, ctx);
        out.push(Part::floor(0., 0., 2. * EDGE, 2. * EDGE));
        for b in s.blocks.into_iter().flatten() {
            out.push(Part::new(
                if b.hp == BUMPER {
                    PartKind::Wall
                } else {
                    PartKind::Glass
                },
                [b.x, 0.2, b.z],
                [b.width, 0.4, b.depth],
            ));
        }
        out.push(Part::new(
            PartKind::Safe,
            [s.paddle, 0.16, PADDLE_Z],
            [s.width, 0.32, DEPTH],
        ));
        out.push(Part::new(
            PartKind::Disc,
            [s.ball[0], BALL, s.ball[1]],
            [2. * BALL; 3],
        ));
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let m = &r.crystal;
        if m.rest > 0 {
            "Лови снова!"
        } else if m.feedback == 2 {
            "Ещё один удар!"
        } else if ctx.variant == 2 {
            "Используй отскок"
        } else {
            "Подведи платформу под мяч"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ArenaId::CrystalBounce;
    use Difficulty::{Pro, Rookie};
    use RoundOutcome::{Completed, Running};

    fn step(g: &mut Session, command: Option<u8>) {
        g.step(Input {
            tile: command,
            ..Input::default()
        });
    }

    #[test]
    fn timed_boards_clear_with_spaced_touches_and_record_each_shattered_crystal() {
        for level in [Rookie, Pro] {
            for variant in 0..3 {
                for seed in 0..100 {
                    let mut game = Session::training(CrystalBounce, level, seed, variant);
                    game.set_timer(true);
                    game.set_assistance(seed % 2 == 0);
                    let initial = game.crystal_state().unwrap();
                    let count = |hp| {
                        initial
                            .blocks
                            .iter()
                            .flatten()
                            .filter(|b| b.hp == hp)
                            .count()
                    };
                    assert_eq!(count(1) + count(2), initial.total);
                    assert_eq!(count(2), if variant == 1 { 2 } else { 0 });
                    assert_eq!(count(BUMPER), if variant == 2 { 2 } else { 0 });
                    while game.outcome == Running {
                        // One touch per quarter second with a 250 ms start delay.
                        let cmd = (game.tick > 0 && game.tick.is_multiple_of(15))
                            .then(|| game.crystal_state().unwrap().target);
                        step(&mut game, cmd);
                        let m = &game.runners[0].crystal;
                        assert!(
                            m.ball[0].abs() <= RAIL + 1e-4
                                && (-RAIL - 1e-4..=CONTACT + 1e-4).contains(&m.ball[1])
                        );
                    }
                    assert_eq!(
                        game.outcome,
                        Completed,
                        "{level:?} {variant} {seed} {:?}",
                        game.crystal_state()
                    );
                    let end = game.crystal_state().unwrap();
                    assert_eq!(end.broken, end.total);
                    assert!(end.blocks.iter().flatten().all(|b| b.hp == BUMPER));
                    let ghost = game.ghost().unwrap();
                    assert!(ghost.compatible(&game));
                    assert_eq!(ghost.hits_at(game.tick), end.total);
                    assert_eq!(ghost.hits_at(game.tick - 1), end.total - 1);
                }
            }
        }
    }

    #[test]
    fn following_only_the_visible_ball_is_fast_enough_without_assistance() {
        for period in [6, 10, 15] {
            for level in [Rookie, Pro] {
                for variant in 0..3 {
                    for seed in 0..100 {
                        let mut g = Session::training(CrystalBounce, level, seed, variant);
                        g.set_timer(true);
                        while g.outcome == Running {
                            let tile = g
                                .tick
                                .is_multiple_of(period)
                                .then(|| tile(g.runners[0].crystal.ball[0]));
                            step(&mut g, tile);
                        }
                        assert_eq!(g.outcome, Completed, "{level:?} {variant} {period} {seed}");
                    }
                }
            }
        }
    }

    #[test]
    fn holding_the_first_intercept_does_not_clear_the_board() {
        for level in [Rookie, Pro] {
            for variant in 0..3 {
                for seed in 0..100 {
                    let mut g = Session::training(CrystalBounce, level, seed, variant);
                    g.set_assistance(seed % 2 == 1);
                    g.set_timer(true);
                    let initial = g.crystal_state().unwrap().target;
                    while g.outcome == Running {
                        step(&mut g, Some(initial));
                    }
                    assert_ne!(g.outcome, Completed, "{level:?} {variant} {seed}");
                }
            }
        }
    }

    #[test]
    fn parked_paddle_cannot_win_and_a_missed_serve_keeps_damage() {
        for level in [Rookie, Pro] {
            for variant in 0..3 {
                for seed in 0..6 {
                    let mut g = Session::training(CrystalBounce, level, seed, variant);
                    g.set_timer(seed % 2 == 0);
                    g.set_assistance(seed % 3 == 0);
                    for _ in 0..4 * HZ {
                        step(&mut g, None);
                    }
                    let state = g.crystal_state().unwrap();
                    assert_eq!(state.broken, 0);
                    assert!(state.misses > 0);
                    while g.tick < 12 * HZ && g.crystal_state().unwrap().broken == 0 {
                        let target = g.crystal_state().unwrap().target;
                        step(&mut g, Some(target));
                    }
                    let before = g.crystal_state().unwrap();
                    assert!(before.broken > 0);
                    while g.tick < 20 * HZ && g.crystal_state().unwrap().misses == before.misses {
                        let x = if g.crystal_state().unwrap().target > 50 {
                            0
                        } else {
                            100
                        };
                        step(&mut g, Some(x));
                    }
                    let after = g.crystal_state().unwrap();
                    assert!(after.respawning && after.broken >= before.broken);
                    assert_eq!(after.feedback, -1);
                    let opposite = if after.paddle < 0. { 100 } else { 0 };
                    step(&mut g, Some(opposite));
                    for _ in 1..REST {
                        step(&mut g, None);
                    }
                    let next = g.crystal_state().unwrap();
                    assert!(!next.respawning && next.blocks == after.blocks);
                    assert!((next.paddle - after.paddle).abs() > 1.);
                }
            }
        }
    }

    #[test]
    fn a_grazing_corner_outside_the_disc_does_not_damage_the_block() {
        let b = CrystalBlock {
            x: 0.,
            z: 0.,
            width: 2.,
            depth: 1.,
            hp: 1,
        };
        let p = [1.2, 0.8];
        assert!(b.impact(p, [0., -1.], 0.12).is_none());
        let (distance, normal) = b.impact(p, [0., -1.], 0.3).unwrap();
        let hit = moved(p, [0., -1.], distance);
        assert!(((hit[0] - 1.).hypot(hit[1] - 0.5) - BALL).abs() < 1e-5);
        assert!(normal[0] > 0. && normal[1] > 0.);
    }

    #[test]
    fn grazing_a_moving_paddle_uses_its_centre_at_the_crossing() {
        for level in [Rookie, Pro] {
            for sign in [-1., 1.] {
                for (gap, expected) in [(-0.01, true), (0., true), (0.01, false)] {
                    let mut g = Session::training(CrystalBounce, level, 42, 0);
                    let state = g.crystal_state().unwrap();
                    let speed = state.velocity[0].hypot(state.velocity[1]);
                    let at = 10. * DT * 0.25;
                    let m = &mut g.runners[0].crystal;
                    m.ball = [
                        sign * (at + state.width * 0.5 + BALL + gap),
                        CONTACT - speed * DT * 0.25,
                    ];
                    m.dir = [0., 1.];
                    step(&mut g, Some(if sign < 0. { 0 } else { 100 }));
                    let s = g.crystal_state().unwrap();
                    assert_eq!(s.feedback == 4, expected);
                    assert_eq!(s.respawning, !expected);
                }
            }
        }
    }

    #[test]
    fn bumpers_are_solid_but_never_break_or_count_as_points() {
        let mut g = Session::training(CrystalBounce, Pro, 17, 2);
        let s = g.crystal_state().unwrap();
        let bumper = s.blocks[11].unwrap();
        let m = &mut g.runners[0].crystal;
        m.ball = [bumper.x, bumper.z + bumper.depth * 0.5 + BALL + 0.04];
        m.dir = [0., -1.];
        step(&mut g, None);
        let s = g.crystal_state().unwrap();
        assert_eq!(s.feedback, 3);
        assert_eq!(s.broken, 0);
        assert_eq!(s.blocks[11], Some(bumper));
        assert!(s.velocity[1] > 0.);
    }

    #[test]
    fn a_rival_cannot_move_before_reacting_or_score_without_hitting_blocks() {
        for rookie in [true, false] {
            let mut ctx = Context {
                seed: 4,
                tick: 0,
                rookie,
                variant: 1,
                free: false,
                help: false,
            };
            let board = Crystal::new(ctx);
            let mut bot = Runner::new(7, ctx);
            bot.brain.error = 0.;
            let mut catches = 0;
            while bot.active() && ctx.tick < 60 * HZ {
                ctx.tick += 1;
                let before = bot.crystal.paddle;
                board.step(ctx, &mut bot, Input::default());
                let m = &bot.crystal;
                if ctx.tick < bot.brain.reaction {
                    assert_eq!(m.paddle, 0.);
                }
                assert!((m.paddle - before).abs() <= 10. * DT + 1e-5);
                if m.flash == FLASH && m.feedback == 4 {
                    catches += 1;
                }
                assert_eq!(
                    bot.points(),
                    (0..board.total)
                        .filter(|&i| board.live(m, i).is_none())
                        .count()
                );
            }
            assert!(bot.finished && catches > 1);
        }
    }

    #[test]
    fn paddle_edges_steer_in_opposite_directions_without_changing_speed() {
        for sign in [-1., 1.] {
            let ctx = Context {
                seed: 0,
                tick: 1,
                rookie: false,
                variant: 2,
                free: false,
                help: false,
            };
            let board = Crystal::new(ctx);
            let mut r = Runner::new(PLAYER, ctx);
            r.crystal.ball = [sign * 0.9, CONTACT - 0.05];
            r.crystal.dir = [0., 1.];
            board.step(ctx, &mut r, Input::default());
            let [x, z] = board.state(&r, ctx).velocity;
            assert!(x * sign > 0. && z < 0.);
            assert!((x.hypot(z) - Crystal::speed(ctx)).abs() < 1e-5);
        }
    }
}
