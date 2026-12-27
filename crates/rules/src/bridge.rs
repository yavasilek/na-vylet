use super::*;

const MOVE: u32 = 27;
const BUFFER: u32 = 7;
const CRACK: u32 = 18;
const STRIDE: f32 = 2.2;
const LANE: f32 = 1.02;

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
    pub penalty: u32,
}
impl Motion {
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
    fn duration(&self, ctx: Context, m: &Motion) -> u32 {
        if ctx.variant == 2 {
            if (m.row / self.block).is_multiple_of(2) {
                100
            } else {
                68
            }
        } else {
            84
        }
    }
    fn showing(&self, ctx: Context, m: &Motion) -> bool {
        ctx.rookie || ctx.help || ctx.tick.saturating_sub(m.block_start) < self.duration(ctx, m)
    }
    pub fn can_preview(&self, ctx: Context, r: &Runner, deadline: Option<u32>) -> bool {
        let m = &r.bridge;
        m.row < self.path.len()
            && !self.showing(ctx, m)
            && m.motion == 0
            && m.crack == 0
            && r.rescue_ticks == 0
            && deadline.is_none_or(|limit| {
                ctx.tick + m.penalty + 2 * HZ + self.duration(ctx, m) + MOVE <= limit
            })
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
        if player && input.preview && self.can_preview(ctx, r, deadline) {
            let m = &mut r.bridge;
            m.penalty += 2 * HZ;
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
            if m.motion >= MOVE - BUFFER && side != 0 && m.buffered == 0 {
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
        let start = m.row / self.block * self.block;
        out.push(Part::floor(0., 0.8, 5., 3.6));
        for (i, &lane) in self.path.iter().enumerate() {
            let beat = if (start / self.block).is_multiple_of(2) {
                30
            } else {
                18
            };
            let revealed = ctx.variant != 2 || i <= m.row || ctx.tick - m.block_start >= beat;
            let visible = i < m.row
                || (i >= start && i < start + self.block && self.showing(ctx, m) && revealed);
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
}
