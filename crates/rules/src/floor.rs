use super::*;
const CELL: f32 = 1.8;
const SPEED: f32 = 4.6;
const CRACK: u32 = 27;
const DOWN: u32 = 30;
const NAMES: [&str; 4] = ["Круг", "Ромб", "Крест", "Звезда"];

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    target: usize,
    since: Option<u32>,
    total: u32,
    velocity: (f32, f32),
}
#[derive(Debug, Clone)]
pub(super) struct Floor {
    n: usize,
    wave: u32,
    start: u32,
    span: u32,
    rounds: u32,
    symbols: Vec<u8>,
    correct: [u8; 2],
    previous: Vec<bool>,
}
impl Floor {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let n = ctx.choose(3, 4);
        let mut floor = Self {
            n,
            wave: 0,
            start: 0,
            span: ctx.choose(210, 132),
            rounds: ctx.choose(5, 8),
            symbols: vec![0; n * n],
            correct: [0; 2],
            previous: vec![false; n * n],
        };
        for (i, r) in runners.iter_mut().enumerate() {
            let (x, s) = floor.point((n * n / 2 + i * 5) % (n * n));
            r.s = s;
            r.d = x;
            r.line_pose();
        }
        floor.generate(ctx, runners);
        floor
    }
    fn point(&self, index: usize) -> (f32, f32) {
        let a = (self.n - 1) as f32 * 0.5;
        (
            ((index % self.n) as f32 - a) * CELL,
            ((index / self.n) as f32 - a) * CELL,
        )
    }
    fn axis(&self, x: f32) -> usize {
        ((x / CELL + self.n as f32 / 2.) as usize).min(self.n - 1)
    }
    fn index(&self, r: &Runner) -> usize {
        self.axis(r.x) + self.axis(r.s) * self.n
    }
    fn goal(ctx: Context, wave: u32) -> u8 {
        (mix(ctx.seed, 300) as u32).wrapping_add(wave).rem_euclid(4) as u8
    }
    fn accepted(&self, index: usize) -> bool {
        self.correct.contains(&self.symbols[index])
    }
    fn closest(&self, r: &Runner, good: bool) -> (usize, f32) {
        self.symbols
            .iter()
            .enumerate()
            .filter(|(i, _)| self.accepted(*i) == good)
            .map(|(i, _)| {
                let (x, s) = self.point(i);
                (i, (r.x - x).hypot(r.s - s))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, f32::INFINITY))
    }
    fn generate(&mut self, ctx: Context, runners: &mut [Runner]) {
        let goal = Self::goal(ctx, self.wave);
        self.correct = [
            goal,
            if ctx.variant == 1 {
                (goal + 1) % 4
            } else {
                goal
            },
        ];
        let seed = mix(ctx.seed, 400 + self.wave as u64);
        let mut order: Vec<_> = (0..self.n * self.n).collect();
        order.sort_by_key(|&i| (self.previous[i], mix(seed, i as u64)));
        for (rank, &idx) in order.iter().enumerate() {
            self.symbols[idx] = if rank < self.n {
                self.correct[rank % 2]
            } else {
                (goal + 2 + (rank % 2) as u8) % 4
            };
        }
        for r in runners.iter().filter(|r| r.active()) {
            if self.closest(r, true).1 / SPEED + 0.45 > self.span as f32 * DT {
                let i = self.index(r);
                self.symbols[i] = goal;
            }
        }
        for r in runners.iter_mut().filter(|r| r.active()) {
            let correct = !r.brain.wrong(self.wave);
            r.floor.target = self.closest(r, correct).0;
            r.floor.since = None;
            r.floor.velocity = (0., 0.);
            r.y = 0.;
        }
        for i in 0..self.symbols.len() {
            self.previous[i] = self.accepted(i);
        }
    }
    pub fn remaining(&self, ctx: Context) -> u32 {
        (self.start + self.span).saturating_sub(ctx.tick)
    }
    fn move_runner(&self, ctx: Context, r: &mut Runner, input: Input) {
        let (vx, vs) = if r.player() {
            steer(&mut r.floor.velocity, input, SPEED)
        } else if ctx.tick - self.start < r.brain.reaction {
            (0., 0.)
        } else {
            let (x, s) = self.point(r.floor.target);
            let step = DT * SPEED * (0.75 + r.brain.skill * 0.25);
            let mult = (step / (x - r.x).hypot(s - r.s)).min(1.);
            ((x - r.x) * mult, (s - r.s) * mult)
        };
        let edge = CELL * self.n as f32 * 0.5 - AXIS_RADIUS;
        // A released stick may coast inside a tile but never changes the
        // selection. Preserve tangential motion on hitting the outer border.
        let released = r.player() && (!input.held || (input.x == 0. && input.forward == 0.));
        let advance = |pos: f32, delta: f32, velocity: &mut f32| {
            let next = pos + delta;
            if released && self.axis(next) != self.axis(pos) {
                *velocity = 0.;
                return pos;
            }
            if next.abs() >= edge {
                *velocity = 0.;
            }
            next.clamp(-edge, edge)
        };
        r.d = advance(r.d, vx, &mut r.floor.velocity.0);
        r.s = advance(r.s, vs, &mut r.floor.velocity.1);
        r.line_pose();
        if self.accepted(self.index(r)) {
            r.floor.since.get_or_insert(ctx.tick - self.start);
        } else {
            r.floor.since = None;
        }
    }
    pub fn step(&mut self, ctx: Context, runners: &mut [Runner], input: Input, cap: u8) {
        let elapsed = ctx.tick - self.start;
        if elapsed <= self.span {
            for r in runners.iter_mut().filter(|r| r.active()) {
                self.move_runner(ctx, r, input);
                if elapsed == self.span {
                    r.floor.velocity = (0., 0.);
                }
            }
        }
        if elapsed == self.span + CRACK {
            for r in runners.iter_mut().filter(|r| r.active()) {
                if let Some(t) = r.floor.since {
                    r.floor.total += t;
                    if t > 1 {
                        r.recharge(ctx);
                    }
                } else if r.shield() {
                    r.y = 0.85;
                    r.floor.total += self.span;
                } else {
                    r.lose(ctx.tick, LossReason::Tile);
                }
            }
        }
        if elapsed != self.span + CRACK + DOWN {
            return;
        }
        self.wave += 1;
        if self.wave >= self.rounds {
            let mut order: Vec<usize> = runners
                .iter()
                .enumerate()
                .filter_map(|(i, r)| r.active().then_some(i))
                .collect();
            order.sort_by_key(|&i| runners[i].floor.total);
            let limit = cap as usize;
            let cutoff = order.get(limit - 1).map(|&i| runners[i].floor.total);
            let tie = order.len() > limit && cutoff == Some(runners[order[limit]].floor.total);
            for &i in &order {
                let r = &mut runners[i];
                let score = r.floor.total;
                if cutoff.is_some_and(|max| score > max) {
                    r.lose(ctx.tick, LossReason::Places);
                } else if !tie || Some(score) != cutoff {
                    r.finish(ctx.tick, score as f32 / ((self.wave * self.span) as f32));
                }
            }
            if !tie {
                return;
            }
        }
        self.start = ctx.tick;
        self.generate(ctx, runners);
    }
    pub fn hint(&self, ctx: Context) -> String {
        let name = NAMES[self.correct[0] as usize];
        if self.remaining(ctx) == 0 {
            return "Замри!".into();
        }
        match ctx.variant {
            1 => format!("{} или {}", name, NAMES[self.correct[1] as usize]),
            2 if self.wave + 1 < self.rounds => format!(
                "{} → {}",
                name,
                NAMES[Self::goal(ctx, self.wave + 1) as usize]
            ),
            _ => format!("{}  ·  {}/{}", name, self.wave + 1, self.rounds),
        }
    }
    pub fn parts(&self, ctx: Context, out: &mut Vec<Part>) {
        let elapsed = ctx.tick - self.start;
        // A raised sign beyond the far edge repeats the exact silhouettes used
        // on the tiles. The player can follow the board without reading a word.
        let board_z = -(self.n as f32) * CELL * 0.5 - 1.;
        let (offset, width) = if self.correct[0] == self.correct[1] {
            (0., 1.8)
        } else {
            (0.8, 3.4)
        };
        out.push(Part::new(
            PartKind::Floor,
            [0., 0.34, board_z],
            [width, 0.36, 1.7],
        ));
        for (i, &target) in self.correct.iter().enumerate() {
            if i > 0 && offset == 0. {
                break;
            }
            let x = if i == 0 { -offset } else { offset };
            out.push(Part::new(
                PartKind::Symbol(target),
                [x, 0.57, board_z],
                [1.4, 0.1, 1.4],
            ));
        }
        for (i, &symbol) in self.symbols.iter().enumerate() {
            let (x, s) = self.point(i);
            let wrong = elapsed >= self.span && !self.accepted(i);
            let drop = if wrong {
                ((elapsed.saturating_sub(self.span + CRACK)) as f32 * 0.12).powi(2)
            } else {
                0.
            };
            let kind = if wrong {
                PartKind::Crack
            } else if ctx.help && self.accepted(i) {
                PartKind::Safe
            } else {
                PartKind::Floor
            };
            out.push(Part::new(
                kind,
                [x, -0.14 - drop, -s],
                [CELL - 0.06, 0.28, CELL - 0.06],
            ));
            out.push(Part::new(
                PartKind::Symbol(symbol),
                [x, 0.025 - drop, -s],
                [0.9, 0.05, 0.9],
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Context, Floor, Runner) {
        let ctx = Context {
            seed: 78,
            variant: 0,
            rookie: true,
            tick: 1,
            free: false,
            help: false,
        };
        let mut player = Runner::new(PLAYER, ctx);
        let floor = Floor::new(ctx, std::slice::from_mut(&mut player));
        (ctx, floor, player)
    }

    #[test]
    fn releasing_at_an_internal_corner_preserves_the_selected_tile() {
        let (ctx, floor, mut player) = setup();
        for side in [-1., 1.] {
            player.d = side * (CELL * 0.5 - 0.01);
            player.s = -player.d;
            player.line_pose();
            let tile = floor.index(&player);
            player.floor.velocity = (side * 0.6, -side * 0.8);
            floor.move_runner(ctx, &mut player, Input::default());
            assert_eq!(tile, floor.index(&player));
            assert_eq!(player.floor.velocity, (0., 0.));
            floor.move_runner(
                ctx,
                &mut player,
                Input {
                    held: true,
                    x: side,
                    ..Input::default()
                },
            );
            assert_ne!(tile, floor.index(&player));
        }
    }

    #[test]
    fn board_edge_cancels_only_outward_speed() {
        let (ctx, floor, mut player) = setup();
        let edge = CELL * floor.n as f32 * 0.5 - AXIS_RADIUS;
        player.d = edge;
        player.line_pose();
        let diagonal = Input {
            held: true,
            x: 1.,
            forward: 1.,
            ..Input::default()
        };
        for _ in 0..8 {
            let old_s = player.s;
            floor.move_runner(ctx, &mut player, diagonal);
            assert_eq!(player.d, edge);
            assert_eq!(player.floor.velocity.0, 0.);
            assert!(player.s > old_s);
        }
        floor.move_runner(ctx, &mut player, Input { x: -1., ..diagonal });
        assert!(player.d < edge);
    }

    #[test]
    fn floor_lock_and_rescue_do_not_carry_motion_into_the_next_wave() {
        let (mut ctx, mut floor, mut player) = setup();
        let wrong = (0..floor.symbols.len())
            .find(|&i| !floor.accepted(i))
            .unwrap();
        (player.d, player.s) = floor.point(wrong);
        player.line_pose();
        ctx.tick = floor.span;
        let input = Input {
            held: true,
            forward: 1.,
            ..Input::default()
        };
        floor.step(ctx, std::slice::from_mut(&mut player), input, 1);
        let locked = (player.x, player.s);
        assert_eq!(player.floor.velocity, (0., 0.));
        ctx.tick += CRACK;
        floor.step(ctx, std::slice::from_mut(&mut player), input, 1);
        assert!(player.y > 0. && player.shields == 0);
        ctx.tick += DOWN;
        floor.step(ctx, std::slice::from_mut(&mut player), input, 1);
        assert_eq!(floor.wave, 1);
        assert_eq!(player.y, 0.);
        ctx.tick += 1;
        floor.step(ctx, std::slice::from_mut(&mut player), Input::default(), 1);
        assert_eq!((player.x, player.s), locked);
    }
}
