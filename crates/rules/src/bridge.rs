use super::*;

const MOVE: u32 = 27;
const BUFFER: u32 = 7;
const CRACK: u32 = 18;
const PREVIEW_COST: u32 = 2 * HZ;
const STRIDE: f32 = 2.2;
const LANE: f32 = 1.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgePhase {
    Preview,
    Ready,
    Jump,
    Crack,
    Rescue,
    Finish,
    Done,
}

/// Player-visible state. Directions use -1 for left, +1 for right and 0
/// for hidden or absent. A chosen or queued side never confirms correctness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeState {
    pub passed: usize,
    pub total: usize,
    pub phase: BridgePhase,
    /// The next two rows, starting at zero-based index `passed`.
    pub directions: [i8; 2],
    pub chosen: i8,
    pub buffered: i8,
    /// A side tap can start a jump or enter the one-slot buffer.
    pub can_tap: bool,
    pub can_buffer: bool,
    pub can_preview: bool,
    pub replay: bool,
    pub ticks_left: u32,
    pub duration: u32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    row: usize,
    lane: i8,
    target: i8,
    motion: u32,
    buffered: i8,
    crack: u32,
    block_start: u32,
    landed: u32,
    retry: bool,
    replay: bool,
    preview_down: bool,
    penalty: u32,
    replay_ticks: u32,
}
impl Motion {
    /// The replay is paid up front. Time spent in it is already included
    /// in the charge and must not also run down the player's clock.
    pub(super) fn timer_penalty(&self) -> u32 {
        self.penalty.saturating_sub(self.replay_ticks)
    }
    pub(super) fn landed_now(&self, ctx: Context) -> bool {
        !self.retry && self.landed == ctx.tick
    }
}
#[derive(Clone, Debug)]
pub(super) struct Bridge {
    path: Vec<i8>,
    block: usize,
}
impl Bridge {
    pub fn new(ctx: Context) -> Self {
        let path = (0..ctx.choose(6, 10))
            .map(|i| if mix(ctx.seed, i) & 1 == 0 { -1 } else { 1 })
            .collect();
        Self {
            path,
            block: if ctx.variant == 1 { 1 } else { 2 },
        }
    }
    fn duration_at(&self, ctx: Context, row: usize) -> u32 {
        if ctx.variant == 2 {
            if (row / self.block).is_multiple_of(2) {
                100
            } else {
                68
            }
        } else {
            84
        }
    }
    fn showing(&self, ctx: Context, m: &Motion) -> bool {
        ctx.rookie
            || ctx.help
            || ctx.tick.saturating_sub(m.block_start) < self.duration_at(ctx, m.row)
    }
    fn can_buffer(&self, ctx: Context, m: &Motion) -> bool {
        m.motion >= MOVE - BUFFER
            && m.buffered == 0
            && m.row + 1 < self.path.len()
            && (ctx.rookie || ctx.help || !(m.row + 1).is_multiple_of(self.block))
    }
    fn visible(&self, ctx: Context, m: &Motion, row: usize) -> bool {
        if row < m.row {
            return true;
        }
        // Let a guided player see the next step when the buffer opens,
        // including a transition between two one-row blocks.
        if (ctx.rookie || ctx.help) && row == m.row + 1 && m.motion >= MOVE - BUFFER {
            return true;
        }
        let block = m.row / self.block;
        let beat = if block.is_multiple_of(2) { 30 } else { 18 };
        row / self.block == block
            && self.showing(ctx, m)
            && (ctx.variant != 2 || row == m.row || ctx.tick.saturating_sub(m.block_start) >= beat)
    }
    pub fn can_preview(&self, ctx: Context, r: &Runner, deadline: Option<u32>) -> bool {
        let m = &r.bridge;
        r.active()
            && m.row < self.path.len()
            && !self.showing(ctx, m)
            && m.motion == 0
            && m.crack == 0
            && m.buffered == 0
            && !m.preview_down
            && r.rescue_ticks == 0
            && deadline.is_none_or(|limit| {
                // Reserve every remaining hop, including the automatic landing,
                // and each full mandatory preview before the HUD accepts a tap.
                let jumps = (self.path.len() - m.row + 1) as u32 * MOVE;
                let waits: u32 = (m.row + 1..self.path.len())
                    .filter(|row| row.is_multiple_of(self.block))
                    .map(|row| self.duration_at(ctx, row))
                    .sum();
                limit
                    .saturating_sub(ctx.tick)
                    .saturating_sub(m.timer_penalty())
                    >= PREVIEW_COST + jumps + waits - 1
            })
    }

    pub fn state(&self, ctx: Context, r: &Runner, deadline: Option<u32>) -> BridgeState {
        use BridgePhase::*;
        let m = &r.bridge;
        let (phase, ticks_left, duration) = if !r.active() {
            (Done, 0, 0)
        } else if r.rescue_ticks > 0 {
            (Rescue, r.rescue_ticks, HZ)
        } else if m.crack > 0 {
            (Crack, m.crack, CRACK)
        } else if m.row == self.path.len() {
            (Finish, MOVE - m.motion, MOVE)
        } else if m.motion > 0 {
            (Jump, MOVE - m.motion, MOVE)
        } else if self.can_choose(ctx, m) {
            (Ready, 0, 0)
        } else {
            let duration = self.duration_at(ctx, m.row);
            (
                Preview,
                duration - ctx.tick.saturating_sub(m.block_start),
                duration,
            )
        };
        let can_buffer = phase == Jump && self.can_buffer(ctx, m);
        let directions = std::array::from_fn(|i| {
            let row = m.row + i;
            if phase != Done && row < self.path.len() && self.visible(ctx, m, row) {
                self.path[row]
            } else {
                0
            }
        });
        // A fresh input presented by the HUD will be read on the next tick.
        let next = Context {
            tick: ctx.tick.saturating_add(1),
            ..ctx
        };
        BridgeState {
            passed: m.row,
            total: self.path.len(),
            phase,
            directions,
            chosen: if matches!(phase, Jump | Crack) {
                m.target
            } else {
                0
            },
            buffered: if phase == Done { 0 } else { m.buffered },
            can_tap: can_buffer || (phase == Ready && m.buffered == 0),
            can_buffer,
            can_preview: phase == Ready && self.can_preview(next, r, deadline),
            replay: phase == Preview && m.replay,
            ticks_left,
            duration,
        }
    }
    fn can_choose(&self, ctx: Context, m: &Motion) -> bool {
        ctx.rookie || ctx.help || !self.showing(ctx, m)
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input, deadline: Option<u32>) {
        if r.rescue_ticks > 0 {
            r.rescue_ticks -= 1;
            if r.rescue_ticks == 0 {
                r.s = r.bridge.row as f32 * STRIDE;
                r.d = r.bridge.lane as f32 * LANE;
                r.y = 0.;
                r.line_pose();
                r.bridge.retry = true;
                r.bridge.landed = ctx.tick;
            } else {
                r.y = 1.;
            }
            return;
        }
        if r.bridge.crack > 0 {
            r.bridge.crack -= 1;
            if r.bridge.crack == 0 {
                if r.shield() {
                    r.rescue_ticks = HZ;
                    r.bridge.buffered = 0;
                } else {
                    r.lose(ctx.tick, LossReason::Glass);
                }
            }
            return;
        }
        let player = r.player();
        if !input.preview {
            r.bridge.preview_down = false;
        }
        if r.bridge.replay && ctx.tick > r.bridge.block_start {
            r.bridge.replay_ticks = r.bridge.replay_ticks.saturating_add(1);
            r.bridge.replay = self.showing(ctx, &r.bridge);
        }
        if player && input.preview && self.can_preview(ctx, r, deadline) {
            let m = &mut r.bridge;
            m.preview_down = true;
            m.replay = true;
            m.penalty = m.penalty.saturating_add(PREVIEW_COST);
            m.replay_ticks = m.replay_ticks.saturating_add(1);
            m.block_start = ctx.tick;
            m.buffered = 0;
            return;
        }
        let m = &mut r.bridge;
        if m.row == self.path.len() {
            // The final hop onto the common landing needs no extra guess.
            m.motion += 1;
            let t = m.motion as f32 / MOVE as f32;
            r.s = (m.row as f32 + t) * STRIDE;
            r.d = LANE * m.lane as f32 * (1. - smooth(t));
            r.x = r.d;
            r.z = -r.s;
            r.y = 2.25 * t * (1. - t);
            if m.motion == MOVE {
                r.finish(ctx.tick, 1.);
            }
            return;
        }
        let mut side = if player && input.tap { input.side } else { 0 };
        if m.motion > 0 {
            if side != 0 && self.can_buffer(ctx, m) {
                m.buffered = side;
            }
        } else {
            if !self.can_choose(ctx, m) {
                return;
            }
            if !player {
                if ctx.tick - m.landed < r.brain.reaction {
                    return;
                }
                side = self.path[m.row];
                if !m.retry && r.brain.wrong(m.row as u32) {
                    side = -side;
                }
            }
            if m.buffered != 0 {
                side = std::mem::take(&mut m.buffered);
            }
            if side == 0 {
                return;
            }
            m.target = side;
        }
        m.motion += 1;
        let t = m.motion as f32 / MOVE as f32;
        r.s = (m.row as f32 + t) * STRIDE;
        r.d = LANE * (m.lane as f32 + (m.target - m.lane) as f32 * smooth(t));
        r.y = 2.25 * t * (1. - t);
        r.x = r.d;
        r.z = -r.s;
        if m.motion == MOVE {
            m.motion = 0;
            if m.target != self.path[m.row] {
                m.crack = CRACK;
                m.buffered = 0;
                return;
            }
            m.row += 1;
            m.lane = m.target;
            m.retry = false;
            m.landed = ctx.tick;
            if m.row.is_multiple_of(self.block) {
                m.block_start = ctx.tick;
                if !ctx.rookie && !ctx.help {
                    m.buffered = 0;
                }
            }
            r.recharge(ctx);
        }
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        if r.rescue_ticks > 0 {
            return "Ещё попытка".into();
        }
        let m = &r.bridge;
        if m.row == self.path.len() {
            return if r.finished {
                "Мост пройден!"
            } else {
                "К финишу!"
            }
            .into();
        }
        if m.crack > 0 {
            return "Трещина!".into();
        }
        if ctx.rookie || ctx.help {
            return if self.path[m.row] < 0 {
                "Нажми слева"
            } else {
                "Нажми справа"
            }
            .into();
        }
        if self.showing(ctx, m) {
            "Запоминай путь".into()
        } else {
            format!("Лево или право?  {}/{}", m.row + 1, self.path.len())
        }
    }
    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let m = &r.bridge;
        out.push(Part::floor(0., 0.8, 5., 3.6));
        for (i, &lane) in self.path.iter().enumerate() {
            let visible = self.visible(ctx, m, i);
            for side in [-1_i8, 1] {
                let kind = if m.row == i && m.target == side && m.crack > 0 {
                    PartKind::Crack
                } else if visible && lane == side {
                    PartKind::Safe
                } else {
                    PartKind::Glass
                };
                out.push(Part::new(
                    kind,
                    [LANE * side as f32, -0.11, -((i + 1) as f32) * STRIDE],
                    [1.92, 0.22, 1.98],
                ));
            }
        }
        let end = self.path.len() as f32 * STRIDE;
        out.push(Part::floor(0., -end - 2.7, 5., 3.2));
        out.push(Part::finish(end + STRIDE, 5.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(rookie: bool) -> (Context, Bridge, Runner) {
        let ctx = Context {
            seed: 12,
            tick: 0,
            variant: 0,
            rookie,
            help: false,
            free: false,
        };
        (ctx, Bridge::new(ctx), Runner::new(PLAYER, ctx))
    }
    fn select(side: i8) -> Input {
        Input {
            tap: true,
            side,
            ..Input::default()
        }
    }
    #[test]
    fn early_tap_ignored_and_last_window_buffers_exactly_one() {
        let (mut ctx, b, mut r) = setup(true);
        for tick in 1..=81 {
            ctx.tick = tick;
            let input = match tick {
                1 => select(b.path[0]),
                10 => select(-b.path[1]),
                21 => select(b.path[1]),
                22 => select(-b.path[1]),
                _ => Input::default(),
            };
            b.step(ctx, &mut r, input, None);
            if tick == 26 {
                assert_eq!(r.bridge.row, 0);
            }
            if tick == 27 {
                assert_eq!(r.bridge.row, 1);
            }
            if tick == 54 {
                assert_eq!(r.bridge.row, 2);
            }
        }
        assert_eq!(r.s, STRIDE * 2.);
        assert_eq!(r.bridge.motion, 0);
    }
    #[test]
    fn path_preview_costs_only_when_time_allows_it() {
        let (mut ctx, b, mut r) = setup(false);
        let request = Input {
            preview: true,
            ..Input::default()
        };
        ctx.tick = 83;
        assert!(b.showing(ctx, &r.bridge));
        ctx.tick = 84;
        assert!(!b.showing(ctx, &r.bridge));
        b.step(ctx, &mut r, request, Some(120));
        assert_eq!(r.bridge.penalty, 0);
        b.step(ctx, &mut r, request, Some(32 * HZ));
        assert!(b.showing(ctx, &r.bridge));
        assert_eq!(r.bridge.penalty, 2 * HZ);
        b.step(ctx, &mut r, request, Some(32 * HZ));
        assert_eq!(r.bridge.penalty, 2 * HZ);
    }
    #[test]
    fn wrong_tile_cracks_before_drop_or_one_second_rescue() {
        for rookie in [true, false] {
            let (mut ctx, b, mut r) = setup(rookie);
            for offset in 1..=(MOVE + CRACK) {
                ctx.tick = 100 + offset;
                b.step(
                    ctx,
                    &mut r,
                    if offset == 1 {
                        select(-b.path[0])
                    } else {
                        Input::default()
                    },
                    None,
                );
                if offset == MOVE {
                    assert_eq!(r.bridge.crack, CRACK);
                }
                if offset < MOVE + CRACK {
                    assert!(r.alive);
                }
            }
            if rookie {
                assert_eq!(r.rescue_ticks, HZ);
                assert_eq!(r.shields, 0);
                for _ in 0..HZ {
                    ctx.tick += 1;
                    b.step(ctx, &mut r, Input::default(), None);
                }
                assert_eq!(r.s, 0.);
            } else {
                assert_eq!(r.lost, Some(LossReason::Glass));
            }
        }
    }

    #[test]
    fn both_pro_directions_disappear_together_and_early_taps_are_discarded() {
        let mut game = Session::training(ArenaId::MemoryBridge, Difficulty::Pro, 12, 0);
        let initial = game.bridge_state().unwrap();
        assert_eq!(
            (initial.phase, initial.duration),
            (BridgePhase::Preview, 84)
        );
        assert!(initial.directions.iter().all(|side| side.abs() == 1));
        for remaining in (1..84).rev() {
            game.step(select(initial.directions[0]));
            let state = game.bridge_state().unwrap();
            assert_eq!(state.ticks_left, remaining);
            assert_eq!(state.directions, initial.directions);
            assert!(!state.can_tap && !state.can_preview);
            assert_eq!((state.chosen, state.buffered), (0, 0));
        }
        game.step(Input::default());
        let ready = game.bridge_state().unwrap();
        assert_eq!(ready.phase, BridgePhase::Ready);
        assert_eq!(ready.directions, [0, 0]);
        assert!(ready.can_tap && ready.can_preview);
        assert!(!game.parts().iter().any(|part| part.kind == PartKind::Safe));
        game.step(select(initial.directions[0]));
        for _ in 1..MOVE - BUFFER {
            game.step(Input::default());
        }
        let open = game.bridge_state().unwrap();
        assert!(open.can_tap && open.can_buffer);
        assert_eq!(open.chosen, initial.directions[0]);
        assert_eq!(open.directions, [0, 0]);
        for _ in 0..BUFFER {
            game.step(select(initial.directions[1]));
        }
        let queued = game.bridge_state().unwrap();
        assert_eq!(queued.passed, 1);
        assert_eq!(queued.buffered, initial.directions[1]);
        assert_eq!(queued.directions, [0, 0]);
        assert!(!queued.can_tap && !queued.can_preview);
        for _ in 0..MOVE {
            game.step(select(1));
            assert!(!game.bridge_state().unwrap().can_buffer);
        }
        let next = game.bridge_state().unwrap();
        assert_eq!(
            (next.passed, next.phase, next.buffered),
            (2, BridgePhase::Preview, 0)
        );
    }

    #[test]
    fn paid_preview_includes_all_display_ticks_and_holding_never_buys_twice() {
        let request = Input {
            preview: true,
            ..Input::default()
        };
        for variant in 0..3 {
            let mut game = Session::training(ArenaId::MemoryBridge, Difficulty::Pro, 17, variant);
            let duration = game.bridge_state().unwrap().duration;
            for _ in 0..duration {
                game.step(Input::default());
            }
            let before = game.tick;
            let clock = game.seconds_left().unwrap();
            assert!(game.can_preview());
            for _ in 0..duration {
                game.step(request);
                let state = game.bridge_state().unwrap();
                assert!(state.replay && !state.can_preview && !state.can_tap);
                assert_eq!(game.seconds_left(), Some(clock - 2));
            }
            game.step(request);
            let ready = game.bridge_state().unwrap();
            assert_eq!(ready.phase, BridgePhase::Ready);
            assert!(ready.can_tap && !ready.replay && !ready.can_preview);
            assert_eq!(
                game.tick + game.runners[0].bridge.timer_penalty(),
                before + 2 * HZ
            );
            game.step(Input::default());
            assert!(game.can_preview());
        }
    }

    #[test]
    fn replay_reserves_the_automatic_finish_and_future_mandatory_shows() {
        let (mut ctx, b, mut player) = setup(false);
        ctx.tick = 100;
        let need = PREVIEW_COST + 11 * MOVE + 4 * 84;
        assert!(!b.state(ctx, &player, Some(ctx.tick + need - 1)).can_preview);
        assert!(b.state(ctx, &player, Some(ctx.tick + need)).can_preview);
        player.bridge.row = b.path.len() - 1;
        let last = PREVIEW_COST + 2 * MOVE;
        assert!(!b.state(ctx, &player, Some(ctx.tick + last - 1)).can_preview);
        assert!(b.state(ctx, &player, Some(ctx.tick + last)).can_preview);
    }

    #[test]
    fn rookie_state_follows_crack_rescue_and_the_final_automatic_jump() {
        let mut game = Session::training(ArenaId::MemoryBridge, Difficulty::Rookie, 1, 1);
        let start = game.bridge_state().unwrap();
        assert!(start.can_tap && !start.can_preview);
        let wrong = -start.directions[0];
        for _ in 0..MOVE {
            game.step(select(wrong));
        }
        let crack = game.bridge_state().unwrap();
        assert_eq!(
            (crack.phase, crack.chosen, crack.ticks_left),
            (BridgePhase::Crack, wrong, CRACK)
        );
        assert_eq!(crack.buffered, 0);
        for _ in 0..CRACK {
            game.step(Input::default());
        }
        assert_eq!(game.bridge_state().unwrap().phase, BridgePhase::Rescue);
        for _ in 0..HZ {
            game.step(Input::default());
        }
        assert_eq!(game.bridge_state().unwrap(), start);
        for row in 0..start.total {
            let state = game.bridge_state().unwrap();
            assert_eq!(state.passed, row);
            game.step(select(state.directions[0]));
            for _ in 1..MOVE {
                game.step(Input::default());
            }
        }
        let finish = game.bridge_state().unwrap();
        assert_eq!(
            (finish.phase, finish.passed),
            (BridgePhase::Finish, start.total)
        );
        assert!(!finish.can_tap && !finish.can_preview);
        for _ in 0..MOVE {
            game.step(Input::default());
        }
        assert_eq!(game.bridge_state().unwrap().phase, BridgePhase::Done);
        assert_eq!(game.outcome, RoundOutcome::Completed);
    }
}
