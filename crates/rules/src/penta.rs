use super::*;
const LENGTH: f32 = 15.;
const SPEED: f32 = 3.;
const MARK: f32 = 10.5;
const NOTICE: f32 = SPEED * 1.2;
const LEG_TICKS: u32 = (LENGTH / SPEED) as u32 * HZ;
// Less than one leg of continuous green, even when the warning is ignored.
const GREEN: u32 = LEG_TICKS - 12;
const RED: u32 = HZ * 3 / 2;
const CYCLE: u32 = GREEN + RED;
const LANE_LIMIT: f32 = 2.4 - AXIS_RADIUS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PentaStage {
    Launch,
    Wall,
    Rope,
    Choice,
    Sprint,
}
use PentaStage as Stage;

impl PentaStage {
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Launch => "Зажми экран для старта",
            Self::Wall => "Веди палец в проход",
            Self::Rope => "Отпусти перед прыжком",
            Self::Choice => "Отпусти перед выбором",
            Self::Sprint => "На зелёный держи экран",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PentaState {
    pub stage: PentaStage,
    /// Current leg, numbered 1 through 5.
    pub leg: u8,
    pub next: Option<PentaStage>,
    pub transition: bool,
    pub instruction: &'static str,
    pub armed: bool,
    /// Opening at the wall or correct tile. Left is -1 and right is +1.
    pub side: i8,
    pub chosen: i8,
    pub jump_now: bool,
    pub light: Option<PartKind>,
    pub stop: bool,
    pub progress: f32,
}

#[derive(Clone, Copy)]
struct SprintSignal {
    light: PartKind,
    phase: u32,
    cycle: u32,
    warning_at: u32,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    stage: usize,
    start: u32,
    armed: bool,
    checked: bool,
    choice: i8,
    jumping: bool,
}
#[derive(Clone, Debug)]
pub(super) struct Penta {
    stages: [Stage; 5],
    wall: i8,
    tile: i8,
    cycle_offset: u32,
}
impl Penta {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        use Stage::*;
        let stages = match ctx.variant {
            1 => [Launch, Rope, Choice, Wall, Sprint],
            2 => [Launch, Choice, Wall, Rope, Sprint],
            _ => [Launch, Wall, Rope, Choice, Sprint],
        };
        // Reserve the centre for the player. Seeded lanes keep opponents
        // spread across the track even in a small second-round field.
        let mut bots: Vec<_> = runners.iter_mut().filter(|r| !r.player()).collect();
        bots.sort_unstable_by_key(|r| r.start_order);
        let per_side = bots.len().div_ceil(2);
        for (i, r) in bots.into_iter().enumerate() {
            let side = if (i as u64 ^ ctx.seed) & 1 == 0 {
                -1.
            } else {
                1.
            };
            r.brain.side = side * (i / 2 + 1) as f32 / per_side as f32;
            r.d = Self::lane(r);
            r.line_pose();
        }
        // Anchor the first stop to an uninterrupted run, never to a
        // particular runner. Late arrivals see the cycle already in progress.
        let first_red = HZ + 4 * LEG_TICKS + [160, 140, 185][ctx.variant as usize];
        Self {
            stages,
            wall: if ctx.variant == 1 { -1 } else { 1 },
            tile: if mix(ctx.seed, 55) % 2 == 0 { -1 } else { 1 },
            cycle_offset: (GREEN + CYCLE - first_red % CYCLE) % CYCLE,
        }
    }
    fn lane(r: &Runner) -> f32 {
        if r.player() {
            0.
        } else {
            r.brain.side * (LANE_LIMIT - 0.16)
        }
    }
    fn stage(&self, r: &Runner) -> Stage {
        self.stages[r.penta.stage]
    }
    fn launch_light(ctx: Context) -> PartKind {
        if ctx.tick < HZ {
            PartKind::Red
        } else {
            PartKind::Green
        }
    }
    fn sprint_signal(&self, ctx: Context) -> SprintSignal {
        let clock = ctx.tick as u64 + self.cycle_offset as u64;
        let phase = (clock % CYCLE as u64) as u32;
        let warning_at = GREEN - ctx.warning(ctx.choose(54, 36));
        let light = if phase >= GREEN {
            PartKind::Red
        } else if phase >= warning_at {
            PartKind::Warning
        } else {
            PartKind::Green
        };
        SprintSignal {
            light,
            phase,
            cycle: (clock / CYCLE as u64) as u32,
            warning_at,
        }
    }
    fn jump_window(ctx: Context, eta: f32) -> bool {
        // Allow for both edges of the rope crossing, not just the apex over
        // its centre. Rookie mode can defer an early tap by seven ticks.
        (13.5..=ctx.choose(31.5, 24.5)).contains(&eta)
    }
    pub fn state(&self, ctx: Context, r: &Runner) -> PentaState {
        let m = &r.penta;
        let stage = self.stage(r);
        let next = self.stages.get(m.stage + 1).copied();
        let local = r.s - m.stage as f32 * LENGTH;
        let playing = r.active() && r.rescue_ticks == 0;
        let transition = playing && next.is_some() && LENGTH - local <= NOTICE + 0.001;
        let light = if stage == Stage::Launch {
            Some(Self::launch_light(ctx))
        } else if stage == Stage::Sprint || (transition && next == Some(Stage::Sprint)) {
            Some(self.sprint_signal(ctx).light)
        } else {
            None
        };
        let stop =
            stage != Stage::Launch && matches!(light, Some(PartKind::Warning | PartKind::Red));
        let eta = (MARK - local) / (SPEED * DT);
        let armed = playing && m.armed;
        let jump_now = stage == Stage::Rope
            && armed
            && !m.jumping
            && !m.checked
            && jump::ready_at(r, ctx.tick + 1)
            && Self::jump_window(ctx, eta);
        let side = match stage {
            Stage::Wall => self.wall,
            Stage::Choice => self.tile,
            _ => 0,
        };
        let instruction = if r.rescue_ticks > 0 {
            "Страховка!"
        } else if transition && let Some(upcoming) = next {
            match upcoming {
                Stage::Wall if self.wall < 0 => "Держи и веди влево",
                Stage::Wall => "Держи и веди вправо",
                Stage::Sprint if stop => "Впереди стоп. Отпусти",
                _ => upcoming.prompt(),
            }
        } else {
            match stage {
                Stage::Launch if light == Some(PartKind::Red) => "Зажми экран. Жди зелёный",
                Stage::Launch => "Держи палец для бега",
                Stage::Wall if side < 0 => "Уйди влево",
                Stage::Wall => "Уйди вправо",
                Stage::Rope if m.jumping || local > MARK => "Бежим дальше",
                Stage::Rope if !armed => "Отпусти палец",
                Stage::Rope if jump_now => "Прыгай!",
                Stage::Rope => "Жди сигнала прыжка",
                Stage::Choice if m.checked => "Бежим дальше",
                Stage::Choice if m.choice < 0 => "Выбрано слева",
                Stage::Choice if m.choice > 0 => "Выбрано справа",
                Stage::Choice if !armed => "Отпусти палец",
                Stage::Choice if side < 0 => "Нажми слева",
                Stage::Choice => "Нажми справа",
                Stage::Sprint if light == Some(PartKind::Red) => "Стой!",
                Stage::Sprint if stop => "Отпусти палец",
                Stage::Sprint => "Беги к финишу",
            }
        };
        PentaState {
            stage,
            leg: m.stage as u8 + 1,
            next,
            transition,
            instruction,
            armed,
            side,
            chosen: m.choice,
            jump_now,
            light,
            stop,
            progress: (local / LENGTH).clamp(0., 1.),
        }
    }
    fn mistake(ctx: Context, r: &mut Runner, loss: LossReason) {
        if r.shield() {
            r.rescue_ticks = HZ;
            r.y = 0.75;
        } else {
            r.lose(ctx.tick, loss);
        }
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if r.rescue_ticks > 0 {
            r.rescue_ticks -= 1;
            if r.rescue_ticks == 0 {
                r.y = 0.;
            }
            return;
        }
        let stage = self.stage(r);
        let elapsed = ctx.tick - r.penta.start;
        let beginning = r.penta.stage as f32 * LENGTH;
        let mark = beginning + MARK;
        let wrong = r.brain.wrong(r.penta.stage as u32);
        let before = r.s;
        let auto = !r.player();
        let mut moving = true;
        let mut target = Self::lane(r);
        // A release inherited from the last leg re-arms the *next* tap.
        let fresh_tap = r.penta.armed && input.tap;
        // A new contact may deliver its tap on either press or release.
        // Holding it after a press cannot generate a second decision.
        if auto || !input.held {
            r.penta.armed = true;
        } else if input.tap || !matches!(stage, Stage::Choice | Stage::Rope) {
            r.penta.armed = false;
        }
        match stage {
            Stage::Launch => {
                moving = if auto {
                    ctx.tick >= HZ + r.brain.reaction
                } else {
                    // The preview may explicitly ask the player to release
                    // before a discrete tap. Let the runner carry into it.
                    Self::launch_light(ctx) == PartKind::Green
                        && (input.held || LENGTH - r.s <= NOTICE + 0.001)
                };
            }
            Stage::Wall => {
                if auto {
                    target = if wrong && r.s < mark - 0.75 {
                        0.
                    } else {
                        self.wall as f32 * (1.24 + r.brain.side * 0.68)
                    };
                } else {
                    let x = if input.held { input.x } else { 0. };
                    target = (r.d + x * SPEED * DT).clamp(-LANE_LIMIT, LANE_LIMIT);
                }
            }
            Stage::Rope => {
                let eta = (mark - r.s) / SPEED * HZ as f32;
                let tap = if auto {
                    eta > 0. && eta <= if wrong { 36. } else { 18. }
                } else {
                    fresh_tap
                };
                if jump::control(ctx, r, tap, eta) && Self::jump_window(ctx, eta) {
                    r.penta.jumping = true;
                }
            }
            Stage::Choice => {
                if auto && elapsed >= r.brain.reaction {
                    r.penta.choice = if wrong { -self.tile } else { self.tile };
                }
                if !auto && fresh_tap && matches!(input.side, -1 | 1) && !r.penta.checked {
                    r.penta.choice = input.side;
                }
                if r.penta.choice != 0 {
                    target =
                        r.penta.choice as f32 * if auto { 1.1 + r.brain.side * 0.55 } else { 1.1 };
                }
            }
            Stage::Sprint => {
                let signal = self.sprint_signal(ctx);
                // The light blocks everyone immediately. Entering during
                // red still grants a fresh reaction window before a foul.
                let red = signal.phase.checked_sub(GREEN).map(|age| age.min(elapsed));
                let intent = if auto {
                    signal.phase >= r.brain.reaction
                        && (signal.phase < signal.warning_at + r.brain.reaction
                            || r.brain.wrong(5 + signal.cycle))
                } else {
                    input.held
                };
                // All five legs share one shield, even in untimed practice.
                moving =
                    signal::red_check(Context { free: false, ..ctx }, r, red, intent) && intent;
                r.s = r.s.max(beginning);
            }
        }
        if !r.alive {
            return;
        }
        if moving {
            r.d = approach(r.d, target, SPEED * DT);
            r.s += SPEED * DT;
        }
        if !r.penta.checked {
            let event = match stage {
                Stage::Wall
                    if r.s >= mark - 0.5 - AXIS_RADIUS && before <= mark + 0.5 + AXIS_RADIUS =>
                {
                    let hit = r.d * self.wall as f32 <= AXIS_RADIUS + 0.05;
                    r.penta.checked = hit;
                    if hit && r.shields > 0 {
                        r.d = self.wall as f32 * 1.2;
                    }
                    hit.then_some(LossReason::Wall)
                }
                Stage::Choice if r.s >= mark => {
                    r.penta.checked = true;
                    (r.d * self.tile as f32 <= AXIS_RADIUS || r.penta.choice != self.tile)
                        .then_some(LossReason::Glass)
                }
                Stage::Rope if jump::rope_collision(ctx, r, before, mark, 0.36) => {
                    r.penta.checked = true;
                    Some(LossReason::Rope)
                }
                _ => None,
            };
            if let Some(reason) = event {
                Self::mistake(ctx, r, reason);
            }
        }
        if stage == Stage::Sprint {
            r.crossing(ctx.tick, before, LENGTH * 5.);
        } else if r.s >= beginning + LENGTH {
            r.s = beginning + LENGTH;
            r.penta = Motion {
                stage: r.penta.stage + 1,
                start: ctx.tick,
                armed: !input.held,
                ..Default::default()
            };
            r.jump = Default::default();
            r.y = 0.;
        }
        r.line_pose();
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        if state.stage == Stage::Launch && !state.transition && state.light == Some(PartKind::Green)
        {
            "Удерживай на зелёный".into()
        } else {
            state.instruction.into()
        }
    }
    pub fn parts(&self, ctx: Context, out: &mut Vec<Part>) {
        out.push(Part::floor(0., -2.5 * LENGTH, 4.8, 5. * LENGTH + 7.));
        out.push(Part::finish(5. * LENGTH, 4.8));
        for (i, stage) in self.stages.iter().enumerate() {
            let start = i as f32 * LENGTH;
            let z = -start - MARK;
            out.push(Part::new(
                PartKind::Edge,
                [0., 0.015, -start],
                [4.8, 0.03, 0.1],
            ));
            match stage {
                Stage::Wall => out.push(Part::new(
                    PartKind::Wall,
                    [-1.175 * self.wall as f32, 0.775, z],
                    [2.45, 1.55, 1.],
                )),
                Stage::Rope => {
                    out.push(Part::new(PartKind::Rope, [0., 0.27, z], [4.8, 0.18, 0.18]))
                }
                Stage::Choice => {
                    for side in [-1, 1] {
                        let kind = if side == self.tile {
                            PartKind::Safe
                        } else {
                            PartKind::Glass
                        };
                        out.push(Part::new(
                            kind,
                            [side as f32 * 1.2, 0.03, z],
                            [2.3, 0.06, 2.3],
                        ));
                    }
                }
                _ => {
                    for x in [-2.4, 2.4] {
                        let kind = if *stage == Stage::Sprint {
                            self.sprint_signal(ctx).light
                        } else {
                            Self::launch_light(ctx)
                        };
                        out.push(Part::new(
                            kind,
                            [x, 0.2, -start - LENGTH / 2.],
                            [0.15, 0.4, LENGTH],
                        ));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(rookie: bool, variant: u8) -> Context {
        Context {
            seed: 71,
            variant,
            rookie,
            tick: 0,
            free: false,
            help: false,
        }
    }
    fn enter(track: &Penta, r: &mut Runner, stage: Stage, tick: u32) {
        let index = track.stages.iter().position(|s| *s == stage).unwrap();
        r.penta = Motion {
            stage: index,
            start: tick,
            armed: true,
            ..Default::default()
        };
        r.s = LENGTH * index as f32;
        r.line_pose();
    }
    fn at_phase(track: &Penta, phase: u32) -> u32 {
        CYCLE * 5 + phase - track.cycle_offset
    }
    fn hold() -> Input {
        Input {
            held: true,
            ..Input::default()
        }
    }
    fn tap(side: i8) -> Input {
        Input {
            tap: true,
            side,
            ..Input::default()
        }
    }

    #[test]
    fn all_orders_can_be_completed_using_only_the_visible_actions() {
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for variant in 0..3 {
                for delay in [0, HZ + 35, HZ + 150, HZ + 230] {
                    let mut run = Session::training(ArenaId::Pentasprint, level, 7, variant);
                    run.set_timer(true);
                    let mut notices = [0; 4];
                    let mut saw_stop = false;
                    let mut jumped = false;
                    while run.outcome == RoundOutcome::Running {
                        let state = run.penta_state().unwrap();
                        if state.transition {
                            notices[state.leg as usize - 1] += 1;
                            assert!(state.next.is_some());
                        }
                        let input = match state.stage {
                            Stage::Launch if run.tick >= delay && !state.transition => hold(),
                            Stage::Wall if !state.transition => Input {
                                x: state.side as f32,
                                ..hold()
                            },
                            Stage::Choice if state.armed && state.chosen == 0 => tap(state.side),
                            Stage::Rope if state.jump_now => {
                                assert!(!jumped);
                                jumped = true;
                                tap(0)
                            }
                            Stage::Sprint if !state.stop => hold(),
                            Stage::Sprint => {
                                saw_stop |= state.light == Some(PartKind::Red);
                                Input::default()
                            }
                            _ => Input::default(),
                        };
                        run.step(input);
                    }
                    assert_eq!(
                        run.outcome,
                        RoundOutcome::Completed,
                        "{level:?} {variant} {delay}"
                    );
                    assert!(jumped && saw_stop);
                    assert!(notices.iter().all(|n| (71..=73).contains(n)), "{notices:?}");
                    assert_eq!(
                        run.runners[0].shields,
                        u8::from(level == Difficulty::Rookie)
                    );
                }
            }
        }
    }

    #[test]
    fn held_contact_cannot_select_a_tile_and_a_neutral_tap_never_erases_it() {
        let mut game = Session::training(ArenaId::Pentasprint, Difficulty::Pro, 7, 2);
        for _ in 0..HZ + LEG_TICKS + 5 {
            game.step(hold());
        }
        let state = game.penta_state().unwrap();
        assert_eq!(state.stage, Stage::Choice);
        assert!(!state.armed);
        game.step(tap(state.side));
        assert_eq!(game.penta_state().unwrap().chosen, 0);
        assert!(game.penta_state().unwrap().armed);
        game.step(hold());
        game.step(tap(state.side));
        for invalid in [0, 2, -2, i8::MIN] {
            game.step(tap(invalid));
            assert_eq!(game.penta_state().unwrap().chosen, state.side);
        }
        game.step(tap(-state.side));
        assert_eq!(game.penta_state().unwrap().chosen, -state.side);
    }

    #[test]
    fn every_offered_jump_tick_clears_the_whole_rope() {
        for rookie in [false, true] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant);
                let p = Penta::new(ctx, &mut []);
                for eta in 14..=ctx.choose(31, 24) {
                    let mut r = Runner::new(PLAYER, ctx);
                    enter(&p, &mut r, Stage::Rope, 0);
                    r.s += MARK - eta as f32 * SPEED * DT;
                    r.shields = 0;
                    assert!(p.state(ctx, &r).jump_now);
                    for tick in 1..=50 {
                        ctx.tick = tick;
                        p.step(
                            ctx,
                            &mut r,
                            if tick == 1 { tap(0) } else { Input::default() },
                        );
                        assert!(r.active(), "{rookie} {variant} {eta}");
                        assert!(!p.state(ctx, &r).jump_now);
                    }
                }
            }
        }
    }

    #[test]
    fn ignored_tap_during_recovery_does_not_consume_the_next_jump_prompt() {
        for rookie in [false, true] {
            let mut ctx = context(rookie, 0);
            let track = Penta::new(ctx, &mut []);
            let mut r = Runner::new(PLAYER, ctx);
            r.shields = 0;
            enter(&track, &mut r, Stage::Rope, 0);
            r.s += MARK - ctx.choose(65., 64.) * SPEED * DT;
            let mut prompted = false;
            for tick in 1..=80 {
                ctx.tick = tick - 1;
                let shown = track.state(ctx, &r);
                let ignored = tick == ctx.choose(35, 41);
                if ignored {
                    assert!(!shown.jump_now);
                }
                if shown.jump_now {
                    assert!(!prompted);
                    prompted = true;
                }
                let input = if tick == 1 || ignored || shown.jump_now {
                    tap(0)
                } else {
                    Input::default()
                };
                ctx.tick = tick;
                track.step(ctx, &mut r, input);
                assert!(r.active());
            }
            assert!(prompted);
        }
    }

    #[test]
    fn late_entry_matches_the_visible_red_and_preserves_reaction_time() {
        for rookie in [false, true] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant);
                let track = Penta::new(ctx, &mut []);
                let mut player = Runner::new(PLAYER, ctx);
                let mut bot = Runner::new(7, ctx);
                let arrival = at_phase(&track, GREEN + 25);
                enter(&track, &mut player, Stage::Sprint, arrival);
                enter(&track, &mut bot, Stage::Sprint, arrival - 117);
                player.shields = 0;
                bot.brain.error = 0.;
                for offset in 0..ctx.choose(21, 11) {
                    ctx.tick = arrival + offset;
                    let mut parts = Vec::new();
                    track.parts(ctx, &mut parts);
                    assert_eq!(parts.last().unwrap().kind, PartKind::Red);
                    for r in [&mut player, &mut bot] {
                        assert_eq!(track.state(ctx, r).light, Some(PartKind::Red));
                        let position = (r.x, r.s);
                        track.step(ctx, r, hold());
                        assert_eq!((r.x, r.s), position);
                        assert!(r.active());
                    }
                }
                ctx.tick += 1;
                track.step(ctx, &mut player, hold());
                assert_eq!(player.lost, Some(LossReason::Red));
            }
        }
    }

    #[test]
    fn warning_on_approach_repeats_and_bots_observe_reaction_delays() {
        let mut ctx = context(false, 0);
        let mut group: Vec<_> = NUMBERS.iter().map(|&id| Runner::new(id, ctx)).collect();
        let p = Penta::new(ctx, &mut group);
        for (i, r) in group.iter().enumerate() {
            assert!(r.x.abs() <= LANE_LIMIT);
            assert!(group[..i].iter().all(|b| b.x != r.x));
        }
        let mut player = group.remove(0);
        enter(&p, &mut player, p.stages[3], 0);
        player.s = 4. * LENGTH - 2.;
        let warning = GREEN - ctx.warning(36);
        for cycle in 0..3 {
            ctx.tick = at_phase(&p, warning) + cycle * CYCLE;
            let state = p.state(ctx, &player);
            assert!(state.transition && state.stop);
            assert_eq!(state.light, Some(PartKind::Warning));
        }
        let bot = &mut group[0];
        bot.brain.error = 0.;
        let reaction = bot.brain.reaction;
        let start = at_phase(&p, 0);
        enter(&p, bot, Stage::Sprint, start);
        for elapsed in [
            reaction - 1,
            reaction,
            warning + reaction - 1,
            warning + reaction,
            GREEN,
            GREEN + RED - 1,
        ] {
            ctx.tick = start + elapsed;
            let before = bot.s;
            p.step(ctx, bot, Input::default());
            assert_eq!(
                bot.s > before,
                (reaction..warning + reaction).contains(&elapsed)
            );
        }
    }

    #[test]
    fn shield_spent_at_wall_is_not_recharged_by_a_later_stop() {
        let mut ctx = context(true, 0);
        ctx.free = true;
        let p = Penta::new(ctx, &mut []);
        let mut r = Runner::new(PLAYER, ctx);
        enter(&p, &mut r, Stage::Wall, 0);
        r.s += MARK - 0.8;
        ctx.tick = 1;
        p.step(ctx, &mut r, Input::default());
        assert_eq!((r.shields, r.rescue_ticks), (0, HZ));
        for _ in 0..HZ {
            ctx.tick += 1;
            p.step(ctx, &mut r, Input::default());
        }
        enter(&p, &mut r, Stage::Sprint, ctx.tick);
        ctx.tick = at_phase(&p, GREEN + 30);
        p.step(ctx, &mut r, Input::default());
        assert_eq!(r.shields, 0);
        ctx.tick += CYCLE;
        p.step(ctx, &mut r, hold());
        assert_eq!(r.lost, Some(LossReason::Red));
    }
}
