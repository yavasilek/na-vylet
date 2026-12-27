//! Each window stores its own water level. Dragging the stream away
//! never undoes a child's work. The next group waits for every window.
use super::*;

const CHEER: u8 = 26;
const REST: u8 = 30;
const POSITIONS: [[f32; 3]; 9] = [
    [-2.68, 7.13, 0.],
    [0., 7.13, 0.],
    [2.68, 7.13, 0.],
    [-2.68, 4.94, 0.],
    [0., 4.94, 0.],
    [2.68, 4.94, 0.],
    [-2.68, 2.75, 0.],
    [0., 2.75, 0.],
    [2.68, 2.75, 0.],
];

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) extinguished: usize,
    wave: usize,
    water: [u16; 9],
    cheer: [u8; 9],
    rest: u8,
    aim: Option<u8>,
    thinking: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireState {
    pub extinguished: usize,
    pub total: usize,
    pub positions: [[f32; 3]; 9],
    pub burning: [bool; 9],
    pub progress: [f32; 9],
    pub power: [f32; 9],
    pub recent: [f32; 9],
    pub aim: Option<u8>,
    pub target: Option<u8>,
    pub feedback: i8,
    pub wave: usize,
    pub waves: usize,
    pub can_spray: bool,
}

#[derive(Clone, Copy, Default, Debug)]
struct Wave {
    /// Four units of water per normal tick, five with assistance.
    need: [u16; 9],
}

impl Wave {
    fn next(&self, m: &Motion) -> Option<u8> {
        (0..9).find(|&i| m.water[i] < self.need[i]).map(|i| i as u8)
    }
}

#[derive(Clone, Debug)]
pub(super) struct Fire {
    plan: [Wave; 7],
    waves: usize,
    total: usize,
}

impl Fire {
    pub fn new(ctx: Context, _runners: &mut [Runner]) -> Self {
        let mut plan = [Wave::default(); 7];
        let mut deck = [0, 1, 2, 3, 4, 5, 6, 7, 8];
        for i in (1..deck.len()).rev() {
            let j = (mix(ctx.seed, 1110 + i as u64) % (i + 1) as u64) as usize;
            deck.swap(i, j);
        }
        let width = usize::from(ctx.variant.min(2)) + 1;
        let waves = if width == 1 {
            ctx.choose(5, 7)
        } else {
            ctx.choose(3, 4)
        };
        // Opposite sides invite a deliberate change of aim. No window
        // immediately reignites after the previous pair.
        let mut pairs = [[0, 8], [2, 6], [1, 7], [3, 5]];
        for i in (1..pairs.len()).rev() {
            let j = (mix(ctx.seed, 1120 + i as u64) % (i + 1) as u64) as usize;
            pairs.swap(i, j);
        }
        for (i, wave) in plan.iter_mut().take(waves).enumerate() {
            match width {
                1 => wave.need[deck[i]] = 4 * ctx.choose(52, 58),
                2 => {
                    let [a, b] = pairs[i];
                    let (large, small) = if deck[i].is_multiple_of(2) {
                        (a, b)
                    } else {
                        (b, a)
                    };
                    wave.need[large] = 4 * ctx.choose(65, 72);
                    wave.need[small] = 4 * ctx.choose(36, 42);
                }
                _ => {
                    // Alternate diagonals with a horizontal and a vertical
                    // pass. Players can sweep either way without lifting.
                    let d = deck[0] % 2;
                    let line = match i {
                        0 | 3 => {
                            if d == usize::from(i == 3) {
                                [0, 4, 8]
                            } else {
                                [2, 4, 6]
                            }
                        }
                        1 => {
                            let row = 3 * (deck[1] % 3);
                            [row, row + 1, row + 2]
                        }
                        _ => {
                            let col = deck[2] % 3;
                            [col, col + 3, col + 6]
                        }
                    };
                    for j in line {
                        wave.need[j] = 4 * ctx.choose(29, 35);
                    }
                }
            }
        }
        Self {
            plan,
            waves,
            total: waves * width,
        }
    }

    pub fn state(&self, _ctx: Context, r: &Runner) -> FireState {
        let m = &r.fire;
        let wave = &self.plan[m.wave];
        let can_spray = r.active() && m.rest == 0;
        let burning = std::array::from_fn(|i| m.water[i] < wave.need[i]);
        let target = if can_spray {
            m.aim
                .filter(|&i| burning[i as usize])
                .or_else(|| wave.next(m))
        } else {
            None
        };
        FireState {
            extinguished: m.extinguished,
            total: self.total,
            positions: POSITIONS,
            burning,
            progress: std::array::from_fn(|i| m.water[i] as f32 / wave.need[i].max(1) as f32),
            power: wave.need.map(|n| n as f32 / (72. * 4.)),
            recent: m.cheer.map(|n| n as f32 / CHEER as f32),
            aim: m.aim,
            target,
            feedback: i8::from(m.cheer.iter().any(|&n| n > 0)),
            wave: m.wave + 1,
            waves: self.waves,
            can_spray,
        }
    }

    fn bot(&self, ctx: Context, r: &Runner) -> Option<u8> {
        let m = &r.fire;
        let wave = &self.plan[m.wave];
        let target = wave.next(m)?;
        let delay = r.brain.reaction
            + ctx.choose(23, 10)
            + ((1. - r.brain.skill) * ctx.choose(20., 14.)) as u32;
        if m.thinking < delay {
            return None;
        }
        if m.thinking < delay + 23 && r.brain.wrong(1140 + m.extinguished as u32) {
            // A short, visible mis-aim. The hose obeys the same flow rate.
            return (0..9).find(|&i| wave.need[i] == 0).map(|i| i as u8);
        }
        Some(target)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        for n in &mut r.fire.cheer {
            *n = n.saturating_sub(1);
        }
        if r.fire.rest > 0 {
            r.fire.aim = None;
            r.fire.rest -= 1;
            if r.fire.rest == 0 {
                r.fire.wave += 1;
                r.fire.water = [0; 9];
            }
            return;
        }
        let aim = if r.player() {
            input.tile.filter(|&i| input.held && i < 9)
        } else {
            self.bot(ctx, r)
        };
        let m = &mut r.fire;
        m.aim = aim;
        m.thinking = m.thinking.saturating_add(1);
        let Some(i) = aim.map(usize::from) else {
            return;
        };
        let wave = &self.plan[m.wave];
        let need = wave.need[i];
        if m.water[i] >= need {
            return;
        }
        m.water[i] = (m.water[i] + if ctx.help { 5 } else { 4 }).min(need);
        if m.water[i] != need {
            return;
        }
        m.cheer[i] = CHEER;
        m.extinguished += 1;
        m.thinking = 0;
        r.s = m.extinguished as f32;
        if m.extinguished == self.total {
            r.finish(ctx.tick, 1.);
        } else if wave.next(m).is_none() {
            m.rest = REST;
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let state = self.state(ctx, r);
        for (i, p) in POSITIONS.into_iter().enumerate() {
            let kind = if state.burning[i] {
                PartKind::Warning
            } else if state.progress[i] == 1. {
                PartKind::Safe
            } else {
                PartKind::Glass
            };
            out.push(Part::new(kind, p, [2.42, 1.98, 0.15]));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        if state.feedback == 1 {
            "Потушено!"
        } else if state.aim.is_some_and(|i| state.burning[i as usize]) {
            "Держи до галочки"
        } else if ctx.variant == 2 {
            "Веди струю от огня к огню"
        } else {
            "Удерживай палец на огне"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(variant: u8, rookie: bool, seed: u64) -> Context {
        Context {
            variant,
            rookie,
            seed,
            help: false,
            free: false,
            tick: 0,
        }
    }

    fn spray(tile: Option<u8>) -> Input {
        Input {
            held: true,
            tile,
            ..Input::default()
        }
    }

    #[test]
    fn visible_fire_is_enough_to_complete_every_assignment_with_one_drag() {
        for seed in 0..24 {
            for variant in 0..3 {
                for rookie in [true, false] {
                    let mut ctx = mode(variant, rookie, seed);
                    let mut r = Runner::new(PLAYER, ctx);
                    let game = Fire::new(ctx, std::slice::from_mut(&mut r));
                    ctx.help = seed % 2 != 0;
                    let initial = game.state(ctx, &r);
                    assert_eq!(
                        initial.total,
                        ctx.choose([5, 6, 9], [7, 8, 12])[variant as usize]
                    );
                    for tick in 1..=45 * HZ {
                        ctx.tick = tick;
                        let before = game.state(ctx, &r);
                        let tile = before.target;
                        assert_eq!(tile.is_some(), before.can_spray);
                        if let Some(i) = tile {
                            assert!(before.burning[i as usize]);
                        }
                        game.step(ctx, &mut r, spray(tile));
                        let after = game.state(ctx, &r);
                        if after.extinguished != before.extinguished {
                            let index = tile.unwrap() as usize;
                            assert_eq!(after.extinguished, before.extinguished + 1);
                            assert_eq!(after.feedback, 1);
                            assert_eq!(after.progress[index], 1.);
                            assert!(!after.burning[index]);
                        }
                        if r.finished {
                            break;
                        }
                    }
                    let end = game.state(ctx, &r);
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                    assert_eq!(end.extinguished, end.total);
                    assert_eq!(end.wave, end.waves);
                    assert!(!end.can_spray && !end.burning.contains(&true));
                }
            }
        }
    }

    #[test]
    fn each_group_has_its_own_layout() {
        for variant in 0..3 {
            let game = Fire::new(mode(variant, false, 591), &mut []);
            let mut seen = [false; 9];
            for wave in game.plan.iter().take(game.waves) {
                let active: Vec<_> = (0..9).filter(|&i| wave.need[i] > 0).collect();
                assert_eq!(active.len(), variant as usize + 1);
                match *active.as_slice() {
                    [a, b, c] => {
                        assert_eq!(b - a, c - b);
                        assert!((1..=4).contains(&(b - a)));
                    }
                    [a, b] => {
                        assert_eq!(a + b, 8);
                        assert_ne!(wave.need[a], wave.need[b]);
                    }
                    [a] => {
                        assert!(!seen[a]);
                        seen[a] = true;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    #[test]
    fn interrupted_stream_keeps_partial_progress_and_help_changes_flow_live() {
        let mut ctx = mode(1, true, 9);
        let mut r = Runner::new(PLAYER, ctx);
        let game = Fire::new(ctx, std::slice::from_mut(&mut r));
        let s = game.state(ctx, &r);
        let a = s.target.unwrap();
        let b = 8 - a;
        let dry = s.burning.iter().position(|&lit| !lit).unwrap() as u8;
        game.step(ctx, &mut r, spray(Some(a)));
        let partial = game.state(ctx, &r).progress;
        for input in [
            spray(None),
            spray(Some(99)),
            spray(Some(dry)),
            Input {
                tap: true,
                tile: Some(a),
                ..Input::default()
            },
        ] {
            game.step(ctx, &mut r, input);
            assert_eq!(game.state(ctx, &r).progress, partial);
        }
        game.step(ctx, &mut r, spray(Some(b)));
        assert_eq!(game.state(ctx, &r).target, Some(b));
        ctx.help = true;
        game.step(ctx, &mut r, spray(Some(a)));
        let now = game.state(ctx, &r);
        assert!(now.progress[b as usize] > 0.);
        assert!(now.progress[a as usize] > 2. * partial[a as usize]);
        for _ in 0..4 * HZ {
            game.step(ctx, &mut r, spray(Some(a)));
        }
        let done = game.state(ctx, &r);
        assert_eq!((done.extinguished, done.target), (1, Some(b)));
    }

    #[test]
    fn idle_pilot_cannot_score_while_rivals_work_independently() {
        for variant in 0..3 {
            let mut ctx = mode(variant, false, 19);
            let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
            let game = Fire::new(ctx, &mut runners);
            for t in 1..=45 * HZ {
                ctx.tick = t;
                for r in &mut runners {
                    game.step(ctx, r, Input::default());
                }
            }
            assert_eq!(runners[0].fire.extinguished, 0);
            assert!(runners[1..].iter().all(|r| r.finished));
        }
    }
}
