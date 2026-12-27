use super::{FLOOR_CELL as CELL, *};
const SPEED: f32 = 4.6;
const REACTION: u32 = 27;
const CRACK: u32 = 27;
const DOWN: u32 = 30;
const NAMES: [&str; 4] = ["Круг", "Ромб", "Крест", "Звезда"];

/// Visible board and player state. Tile numbers start at the near left
/// corner and increase first along +X, then along the course (-Z).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorState {
    pub size: usize,
    /// One-based. Additional waves can break a tie after `rounds`.
    pub wave: u32,
    pub rounds: u32,
    /// Movement ticks left, zero while cracked or down.
    pub remaining: u32,
    pub span: u32,
    /// A single allowed symbol appears twice.
    pub goals: [u8; 2],
    pub next: Option<u8>,
    pub selected: Option<u8>,
    pub current: u8,
    pub underfoot: u8,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    bot_target: usize,
    selected: Option<u8>,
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
    fn next_goal(&self, ctx: Context) -> Option<u8> {
        (ctx.variant == 2 && self.wave + 1 < self.rounds).then(|| Self::goal(ctx, self.wave + 1))
    }
    pub fn state(&self, ctx: Context, r: &Runner) -> FloorState {
        FloorState {
            size: self.n,
            wave: self.wave + 1,
            rounds: self.rounds,
            remaining: self.remaining(ctx),
            span: self.span,
            goals: self.correct,
            next: self.next_goal(ctx),
            selected: if r.active() { r.floor.selected } else { None },
            current: self.index(r) as u8,
            underfoot: self.symbols[self.index(r)],
        }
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
            // Reserve 0.45 s for the player and two more ticks for the
            // four-tick acceleration ramp and braking. Bots have their own
            // reaction delay and top speed. Only add safe tiles in this pass.
            let (delay, stride) = if r.player() {
                (REACTION + 2, SPEED * DT)
            } else {
                (r.brain.reaction, Self::bot_stride(r))
            };
            if self.closest(r, true).1 > self.span.saturating_sub(delay) as f32 * stride {
                let i = self.index(r);
                self.symbols[i] = goal;
            }
        }
        for r in runners.iter_mut().filter(|r| r.active()) {
            let correct = !r.brain.wrong(self.wave);
            r.floor.bot_target = self.closest(r, correct).0;
            r.floor.selected = None;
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
    fn bot_stride(r: &Runner) -> f32 {
        DT * SPEED * (0.75 + r.brain.skill * 0.25)
    }
    fn player_step(&self, r: &mut Runner, input: Input) -> (f32, f32) {
        if input.held && (input.x != 0. || input.forward != 0.) {
            r.floor.selected = None;
        } else if let Some(tile) = input.tile.filter(|&i| usize::from(i) < self.symbols.len()) {
            r.floor.selected = Some(tile);
        }
        let Some(tile) = r.floor.selected else {
            return steer(&mut r.floor.velocity, input, SPEED);
        };
        // A tap drives the same stick controller, with no knowledge of which
        // symbols are safe. Leave enough room to shed half speed per tick.
        let (x, s) = self.point(usize::from(tile));
        let (dx, ds) = (x - r.x, s - r.s);
        let distance = dx.hypot(ds);
        let stride = SPEED * DT;
        if distance <= f32::EPSILON {
            r.floor.velocity = (0., 0.);
            return (dx, ds);
        }
        let steps = distance / stride;
        let desired = steps.min((steps + 0.5) * 0.5).min(1.);
        let aim = Input {
            held: true,
            x: dx / distance * desired,
            forward: ds / distance * desired,
            ..Input::default()
        };
        let (vx, vs) = steer(&mut r.floor.velocity, aim, SPEED);
        if distance <= stride && (dx - vx) * dx + (ds - vs) * ds <= f32::EPSILON * distance {
            r.floor.velocity = (0., 0.);
            (dx, ds)
        } else {
            (vx, vs)
        }
    }
    fn move_runner(&self, ctx: Context, r: &mut Runner, input: Input) {
        let (vx, vs) = if r.player() {
            self.player_step(r, input)
        } else if ctx.tick - self.start < r.brain.reaction {
            (0., 0.)
        } else {
            let (x, s) = self.point(r.floor.bot_target);
            let step = Self::bot_stride(r);
            let mult = (step / (x - r.x).hypot(s - r.s)).min(1.);
            ((x - r.x) * mult, (s - r.s) * mult)
        };
        let edge = CELL * self.n as f32 * 0.5 - AXIS_RADIUS;
        // A released stick may coast inside a tile but never changes the
        // selection. Preserve tangential motion on hitting the outer border.
        let released = r.player()
            && r.floor.selected.is_none()
            && (!input.held || (input.x == 0. && input.forward == 0.));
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
        let completed = self.wave + 1;
        if completed >= self.rounds {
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
                    r.finish(ctx.tick, score as f32 / ((completed * self.span) as f32));
                }
            }
            if !tie {
                return;
            }
        }
        self.wave = completed;
        self.start = ctx.tick;
        self.generate(ctx, runners);
    }
    pub fn hint(&self, ctx: Context) -> String {
        let name = NAMES[self.correct[0] as usize];
        if self.remaining(ctx) == 0 {
            return "Замри!".into();
        }
        if ctx.variant == 1 {
            format!("{} или {}", name, NAMES[self.correct[1] as usize])
        } else if let Some(next) = self.next_goal(ctx) {
            format!("{} → {}", name, NAMES[next as usize])
        } else {
            format!("{}  ·  {}/{}", name, self.wave + 1, self.rounds)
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

    fn tap(tile: u8) -> Input {
        Input {
            tile: Some(tile),
            ..Input::default()
        }
    }

    #[test]
    fn single_tap_accelerates_normally_and_stops_at_the_centre() {
        let (mut ctx, floor, mut player) = setup();
        let target = floor.point(8);
        let stride = SPEED * DT;
        for tick in 1..=60 {
            ctx.tick = tick;
            let before = (player.x, player.s);
            floor.move_runner(
                ctx,
                &mut player,
                if tick == 1 { tap(8) } else { Input::default() },
            );
            let distance = (player.x - before.0).hypot(player.s - before.1);
            assert!(distance <= stride + 1e-6);
            if tick <= 4 {
                assert!((distance - tick as f32 * stride / 4.).abs() < 1e-6);
            }
            assert!(player.x >= before.0 && player.x <= target.0);
            assert!(player.s >= before.1 && player.s <= target.1);
            assert_eq!(floor.state(ctx, &player).selected, Some(8));
        }
        assert_eq!((player.x, player.s), target);
        assert_eq!(player.floor.velocity, (0., 0.));
        assert_eq!(floor.state(ctx, &player).current, 8);
    }

    #[test]
    fn retargeting_works_but_an_active_stick_takes_priority() {
        let mut game = Session::training(ArenaId::SymbolFloor, Difficulty::Rookie, 17, 0);
        game.step(tap(0));
        for _ in 0..7 {
            game.step(Input::default());
        }
        game.step(tap(8));
        game.step(tap(u8::MAX));
        assert_eq!(game.floor_state().unwrap().selected, Some(8));
        for _ in 0..60 {
            game.step(Input {
                held: true,
                ..Input::default()
            });
        }
        let state = game.floor_state().unwrap();
        assert_eq!((state.selected, state.current), (Some(8), 8));
        game.step(Input {
            held: true,
            x: -1.,
            ..tap(2)
        });
        assert_eq!(game.floor_state().unwrap().selected, None);
        let manual = game.runners[0].x;
        assert!(manual < CELL);
        for _ in 0..10 {
            game.step(Input::default());
        }
        assert_eq!(game.runners[0].x, manual);
        assert_eq!(game.floor_state().unwrap().selected, None);
    }

    #[test]
    fn wrong_target_is_not_corrected_and_cracks_reject_new_taps() {
        let mut game = Session::training(ArenaId::SymbolFloor, Difficulty::Pro, 47, 1);
        let state = game.floor_state().unwrap();
        let symbols = tile_symbols(&game);
        let unsafe_tile = symbols
            .iter()
            .position(|s| !state.goals.contains(s))
            .unwrap() as u8;
        let safe = symbols
            .iter()
            .position(|s| state.goals.contains(s))
            .unwrap() as u8;
        game.step(tap(unsafe_tile));
        for _ in 1..state.span {
            game.step(Input::default());
        }
        let locked = game.floor_state().unwrap();
        assert_eq!(locked.remaining, 0);
        assert_eq!(locked.current, unsafe_tile);
        for _ in 1..CRACK {
            game.step(tap(safe));
            assert_eq!(game.floor_state(), Some(locked));
        }
        game.step(tap(safe));
        assert_eq!(game.outcome, RoundOutcome::Lost(LossReason::Tile));
    }

    // Read only what is visible on the board. The raised sign precedes the
    // actual tiles, which are emitted in the same order as tap indices.
    fn tile_symbols(game: &Session) -> Vec<u8> {
        game.parts()
            .into_iter()
            .filter_map(|p| match p.kind {
                PartKind::Symbol(symbol) if p.center[1] < 0.1 => Some(symbol),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn all_variants_are_reachable_with_one_tap_per_wave_after_reaction_delay() {
        for seed in 0..100 {
            for variant in 0..3 {
                for level in [Difficulty::Rookie, Difficulty::Pro] {
                    let mut game = Session::training(ArenaId::SymbolFloor, level, seed, variant);
                    let mut replay = game.clone();
                    let rounds = game.floor_state().unwrap().rounds;
                    let mut next = None;
                    for wave in 1..=rounds {
                        let state = game.floor_state().unwrap();
                        assert_eq!(
                            (state.wave, state.remaining, state.selected),
                            (wave, state.span, None)
                        );
                        assert_eq!(state.goals[0] != state.goals[1], variant == 1);
                        if let Some(promised) = next {
                            assert_eq!(state.goals[0], promised);
                        }
                        next = state.next;
                        assert_eq!(next.is_some(), variant == 2 && wave < rounds);
                        let symbols = tile_symbols(&game);
                        assert_eq!(symbols.len(), state.size * state.size);
                        let offset = (state.size - 1) as f32 * 0.5;
                        let centre = |i: usize| {
                            (
                                (i % state.size) as f32 * FLOOR_CELL - offset * FLOOR_CELL,
                                (i / state.size) as f32 * FLOOR_CELL - offset * FLOOR_CELL,
                            )
                        };
                        let player = &game.runners[0];
                        let nearest = symbols
                            .iter()
                            .enumerate()
                            .filter(|(_, symbol)| state.goals.contains(symbol))
                            .map(|(i, _)| {
                                let (x, s) = centre(i);
                                (i, (player.x - x).hypot(player.s - s))
                            })
                            .min_by(|a, b| a.1.total_cmp(&b.1))
                            .unwrap()
                            .0;
                        for tick in 1..=state.span + CRACK + DOWN {
                            let input = if tick == REACTION + 1 {
                                tap(nearest as u8)
                            } else {
                                Input::default()
                            };
                            game.step(input);
                            replay.step(input);
                            let (a, b) = (&game.runners[0], &replay.runners[0]);
                            assert_eq!((a.x, a.s), (b.x, b.s));
                            if tick == state.span {
                                let locked = game.floor_state().unwrap();
                                assert_eq!(
                                    (locked.current, locked.selected),
                                    (nearest as u8, Some(nearest as u8))
                                );
                                let (x, s) = centre(nearest);
                                assert!(
                                    (a.x - x).hypot(a.s - s) < 1e-5,
                                    "{seed} {variant} {level:?} wave {wave}"
                                );
                            }
                        }
                        assert_eq!(game.floor_state(), replay.floor_state());
                    }
                    assert_eq!(game.outcome, RoundOutcome::Completed);
                    assert_eq!(game.floor_state().unwrap().wave, rounds);
                }
            }
        }
    }

    #[test]
    fn old_input_records_default_to_no_tile_and_other_arenas_ignore_it() {
        let old: Input = serde_json::from_str(r#"{"held":true,"x":-1.0}"#).unwrap();
        assert_eq!(old.tile, None);
        let recorded = serde_json::to_vec(&tap(8)).unwrap();
        assert_eq!(serde_json::from_slice::<Input>(&recorded).unwrap(), tap(8));
        let mut other = Session::training(ArenaId::ChaseMaze, Difficulty::Pro, 7, 0);
        other.step(tap(3));
        assert_eq!(other.floor_state(), None);
        assert_eq!((other.runners[0].x, other.runners[0].s), (0., 0.));
    }
}
