//! Three persistent balloon slots. A correct pop replaces just one balloon,
//! while a mistake keeps the same sample and every balloon in play.
use super::*;
use std::f32::consts::TAU;

const POP: u32 = 24;
const RETRY: u32 = 18;

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    pub(super) popped: usize,
    missed: usize,
    clock: u32,
    thinking: u32,
    remaining: u32,
    selected: Option<u8>,
    feedback: i8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalloonState {
    pub popped: usize,
    pub total: usize,
    pub missed: usize,
    pub can_pop: bool,
    pub positions: [[f32; 3]; 3],
    pub symbols: [u8; 3],
    /// Value of the symbol shown in the sample, never a screen index.
    pub target: u8,
    /// The index touched, held only for the feedback interval.
    pub selected: Option<u8>,
    pub feedback: i8,
    pub feedback_progress: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Round {
    symbols: [u8; 3],
    correct: usize,
}

#[derive(Debug, Clone)]
pub(super) struct Balloons {
    rounds: [Round; 9],
    total: usize,
    phase: u32,
}

impl Balloons {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        for (i, r) in runners.iter_mut().filter(|r| !r.player()).enumerate() {
            r.x = if i.is_multiple_of(2) { -6.6 } else { 6.6 };
            r.z = -((i / 2) as f32) * 1.5;
        }

        // Three different symbols are visible, the fourth waits in reserve.
        // Every block visits each position once, with no repeat across blocks.
        let mut deck = [0, 1, 2, 3];
        for i in (1..deck.len()).rev() {
            let j = (mix(ctx.seed, 301 + i as u64) % (i + 1) as u64) as usize;
            deck.swap(i, j);
        }
        let mut rounds = [Round::default(); 9];
        let mut last = (mix(ctx.seed, 305) % 3) as usize;
        for (block, group) in rounds.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let order = mix(ctx.seed, 310 + block as u64);
            let first = (last + 1 + (order & 1) as usize) % 3;
            let stride = 1 + ((order >> 1) & 1) as usize;
            for (i, round) in group.iter_mut().enumerate() {
                let correct = (first + i * stride) % 3;
                *round = Round {
                    symbols: [deck[0], deck[1], deck[2]],
                    correct,
                };
                deck.swap(correct, 3);
                last = correct;
            }
        }
        Self {
            rounds,
            total: ctx.choose(6, 9),
            phase: (mix(ctx.seed, 318) % 720) as u32,
        }
    }

    fn positions(&self, ctx: Context, clock: u32) -> [[f32; 3]; 3] {
        let period = match ctx.variant {
            0 => ctx.choose(432, 330),
            1 => ctx.choose(480, 360),
            _ => ctx.choose(690, 510),
        };
        let period = if ctx.help { period * 3 / 2 } else { period };
        let a = TAU * ((clock % period) as f32 / period as f32 + self.phase as f32 / 720.);
        std::array::from_fn(|i| {
            let lane = i as f32 - 1.;
            let p = i as f32 * TAU / 3.;
            let (x, y) = match ctx.variant {
                // A shared wind gust plus a small independent bob.
                0 => (
                    lane * 2.86 + 0.48 * a.sin() + 0.10 * (2. * a + p).sin(),
                    4.62 - 0.64 * lane.abs() + 0.53 * (a + p).cos(),
                ),
                // Successive crests travel left to right.
                1 => (
                    lane * 2.86 + 0.12 * (a - p).cos(),
                    4.38 + 1.38 * (a - p).sin(),
                ),
                // Equally spaced on an ellipse, so even at the narrowest
                // point the separation is at least sqrt(3) * 1.52 metres.
                _ => (3.22 * (a + p).cos(), 4.43 + 1.52 * (a + p).sin()),
            };
            [x, y, 0.]
        })
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> BalloonState {
        let m = &r.balloons;
        let index = m.popped - usize::from(m.feedback == 1);
        let round = self.rounds[index];
        let duration = if m.feedback == 1 { POP } else { RETRY };
        BalloonState {
            popped: m.popped,
            total: self.total,
            missed: m.missed,
            can_pop: r.active() && m.remaining == 0,
            positions: self.positions(ctx, m.clock),
            symbols: round.symbols,
            target: round.symbols[round.correct],
            selected: m.selected,
            feedback: m.feedback,
            feedback_progress: if m.remaining == 0 {
                0.
            } else {
                1. - m.remaining as f32 / duration as f32
            },
        }
    }

    fn bot(r: &Runner, ctx: Context, round: Round) -> Option<u8> {
        let m = &r.balloons;
        let turn = (m.popped + m.missed) as u32;
        let delay = r.brain.reaction
            + ctx.choose(42, 29)
            + (22. * (1. - r.brain.skill) + 21. * unit(r.brain.seed, 700 + turn as u64)) as u32;
        if m.thinking < delay {
            return None;
        }
        let chosen = if r.brain.wrong(450 + turn) {
            (round.correct + 1 + (mix(r.brain.seed, 760 + turn as u64) & 1) as usize) % 3
        } else {
            round.correct
        };
        Some(chosen as u8)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        if r.balloons.remaining > 0 {
            let m = &mut r.balloons;
            m.remaining -= 1;
            if m.remaining == 0 {
                m.selected = None;
                m.feedback = 0;
            }
            return;
        }
        let round = self.rounds[r.balloons.popped];
        let chosen = if r.player() {
            input.tile
        } else {
            Self::bot(r, ctx, round)
        };
        let m = &mut r.balloons;
        let Some(index) = chosen.filter(|&i| i < 3) else {
            m.clock = m.clock.wrapping_add(1);
            m.thinking = m.thinking.saturating_add(1);
            return;
        };
        // Freeze the displayed centres for the short burst or error cue.
        // Contacts during that interval are discarded, never queued.
        m.selected = Some(index);
        m.thinking = 0;
        if index as usize == round.correct {
            m.feedback = 1;
            m.remaining = POP;
            m.popped += 1;
            r.s = m.popped as f32;
            if m.popped == self.total {
                r.finish(ctx.tick, 1.);
            }
        } else {
            m.feedback = -1;
            m.remaining = RETRY;
            m.missed += 1;
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let state = self.state(ctx, r);
        out.push(Part::floor(0., 0., 12., 6.));
        for (i, center) in state.positions.into_iter().enumerate() {
            if state.feedback > 0 && state.selected == Some(i as u8) {
                continue;
            }
            out.push(Part::new(
                PartKind::Symbol(state.symbols[i]),
                center,
                [1.98, 2.2, 1.76],
            ));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let state = self.state(ctx, r);
        match state.feedback {
            1 => "Лопнул!".into(),
            -1 => "Попробуй ещё".into(),
            _ => ["Найди круг", "Найди ромб", "Найди крест", "Найди звезду"][state.target as usize]
                .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(variant: u8, rookie: bool, seed: u64) -> (Context, Balloons, Runner) {
        let ctx = Context {
            seed,
            variant,
            rookie,
            tick: 0,
            free: false,
            help: false,
        };
        let mut runner = Runner::new(PLAYER, ctx);
        let game = Balloons::new(ctx, std::slice::from_mut(&mut runner));
        (ctx, game, runner)
    }

    fn pick(index: usize) -> Input {
        Input {
            tile: Some(index as u8),
            ..Input::default()
        }
    }

    #[test]
    fn every_path_stays_separated_in_bounds_and_smooth_through_wrap() {
        for variant in 0..3 {
            for rookie in [true, false] {
                let (ctx, game, _) = setup(variant, rookie, 79);
                let help = Context { help: true, ..ctx };
                // Assistance stretches the same path to 150% of its period.
                assert_eq!(game.positions(ctx, 0), game.positions(help, 0));
                assert_eq!(game.positions(ctx, 80), game.positions(help, 120));
                for mode in [ctx, help] {
                    let mut previous = game.positions(mode, 0);
                    for tick in 1..=1150 {
                        let points = game.positions(mode, tick);
                        for (i, [x, y, z]) in points.into_iter().enumerate() {
                            assert!(x.abs() <= 3.5 && (2.2..=6.).contains(&y) && z == 0.);
                            assert!((previous[i][0] - x).hypot(previous[i][1] - y) <= 0.043);
                            for [px, py, _] in &points[..i] {
                                assert!((px - x).hypot(py - y) >= 2.55);
                            }
                        }
                        previous = points;
                    }
                }
            }
        }
    }

    #[test]
    fn each_sample_is_unique_and_only_the_popped_symbol_changes() {
        for seed in 0..100 {
            let (mut ctx, game, mut player) = setup((seed % 3) as u8, seed % 2 == 0, seed);
            for score in 0..game.total {
                let now = game.state(ctx, &player);
                assert!(now.can_pop);
                assert_eq!(now.popped, score);
                assert!(now.symbols.iter().all(|&s| s < 4));
                assert_eq!(now.symbols.iter().filter(|&&s| s == now.target).count(), 1);
                let i = now.symbols.iter().position(|&s| s == now.target).unwrap();
                ctx.tick += 1;
                game.step(ctx, &mut player, pick(i));
                let burst = game.state(ctx, &player);
                assert_eq!(burst.positions, now.positions);
                assert_eq!(burst.feedback, 1);
                assert_eq!(burst.selected, Some(i as u8));
                assert_eq!(burst.popped, score + 1);
                if player.finished {
                    break;
                }
                for _ in 0..POP {
                    ctx.tick += 1;
                    game.step(ctx, &mut player, pick((i + 1) % 3));
                }
                let next = game.state(ctx, &player);
                assert_ne!(next.target, now.target);
                assert_eq!(next.missed, 0);
                assert_eq!(next.selected, None);
                for j in 0..3 {
                    assert_eq!(next.symbols[j] != now.symbols[j], i == j);
                }
            }
            assert_eq!(player.balloons.popped, ctx.choose(6, 9));
            assert_eq!(player.finish_tick, Some(ctx.tick));
            assert!(!game.state(ctx, &player).can_pop);
        }
    }

    #[test]
    fn incorrect_pick_keeps_the_target_and_never_buffers_a_contact() {
        let (mut ctx, game, mut player) = setup(2, false, 3);
        let sample = game.state(ctx, &player);
        let correct = sample
            .symbols
            .iter()
            .position(|&s| s == sample.target)
            .unwrap();
        ctx.tick = 1;
        game.step(ctx, &mut player, pick((correct + 1) % 3));
        for _ in 0..RETRY {
            let feedback = game.state(ctx, &player);
            assert_eq!(feedback.feedback, -1);
            assert!(!feedback.can_pop);
            assert_eq!(feedback.positions, sample.positions);
            ctx.tick += 1;
            game.step(ctx, &mut player, pick(correct));
        }
        let retry = game.state(ctx, &player);
        assert!(retry.can_pop && player.active());
        assert_eq!(retry.symbols, sample.symbols);
        assert_eq!(retry.target, sample.target);
        assert_eq!((retry.missed, retry.popped), (1, 0));
        ctx.tick += 1;
        game.step(ctx, &mut player, pick(correct));
        assert_eq!(player.balloons.popped, 1);
    }

    #[test]
    fn only_indexed_input_can_score_and_rivals_play_independently() {
        let (mut ctx, _, _) = setup(1, true, 48);
        let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
        let game = Balloons::new(ctx, &mut runners);
        for t in 1..=55 * HZ {
            ctx.tick = t;
            for r in &mut runners {
                let input = if t < HZ {
                    pick(8)
                } else {
                    Input {
                        tap: true,
                        ..Input::default()
                    }
                };
                game.step(ctx, r, input);
                if t < HZ {
                    assert_eq!(r.balloons.popped, 0);
                }
            }
        }
        assert_eq!(runners[0].balloons.popped, 0);
        assert_eq!(runners[0].balloons.missed, 0);
        assert!(
            runners[1..]
                .iter()
                .all(|r| r.finished && r.balloons.popped == game.total)
        );
    }
}
