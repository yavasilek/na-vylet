//! Power Grid. A two-port pipe never splits the current. Only a full walk
//! from the battery to the *external* lamp socket completes the circuit.
use super::*;

const N: u8 = 1;
const E: u8 = 2;
const S: u8 = 4;
const W: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CircuitState {
    pub size: usize,
    pub powered: usize,
    pub best: usize,
    pub turns: usize,
    /// Row-major N=1, E=2, S=4, W=8. Unused slots are zero.
    pub pipes: [u8; 16],
    pub start: usize,
    pub end: usize,
    /// Both directions point out of the board.
    pub entry: u8,
    pub exit: u8,
    pub live: u16,
    pub lit: bool,
    pub advice: Option<u8>,
    pub last: Option<u8>,
    pub turn_age: u32,
}

impl CircuitState {
    /// Full coverage can still end in a dead end away from the lamp.
    pub fn needs_reroute(&self) -> bool {
        !self.lit
            && self.powered == self.size * self.size
            && self.next_turn() != Some(self.end as u8)
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) powered: usize,
    pub(super) best: usize,
    pipes: [u8; 16],
    live: u16,
    turns: usize,
    last: Option<u8>,
    changed: u32,
    next: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Circuit {
    size: usize,
    start: usize,
    end: usize,
    entry: u8,
    exit: u8,
}

fn rotate(pipe: u8) -> u8 {
    ((pipe << 1) & 15) | (pipe >> 3)
}

fn direction(a: usize, b: usize) -> u8 {
    if a + 1 == b {
        E
    } else if b + 1 == a {
        W
    } else if a < b {
        S
    } else {
        N
    }
}

fn adjacent(i: usize, n: usize, d: u8) -> Option<usize> {
    match d {
        N if i >= n => Some(i - n),
        E if i % n < n - 1 => Some(i + 1),
        S if i + n < n * n => Some(i + n),
        W if !i.is_multiple_of(n) => Some(i - 1),
        _ => None,
    }
}

impl Circuit {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        // Each path lists adjacent row-major indices, including both end
        // cells. On 3x3 the outside contacts give 4, 5 and 7 elbows.
        let (path, mut entry, mut exit): (&[usize], u8, u8) = match (ctx.rookie, ctx.variant) {
            (true, 1) => (&[0, 1, 2, 5, 8, 7, 4, 3, 6], W, S),
            (true, 2) => (&[6, 3, 4, 7, 8, 5, 2, 1, 0], W, N),
            (true, _) => (&[0, 1, 2, 5, 4, 3, 6, 7, 8], W, E),
            (false, 1) => (
                &[0, 1, 2, 3, 7, 11, 15, 14, 13, 12, 8, 9, 10, 6, 5, 4],
                N,
                W,
            ),
            (false, 2) => (
                &[0, 1, 5, 4, 8, 12, 13, 9, 10, 6, 2, 3, 7, 11, 15, 14],
                N,
                S,
            ),
            (false, _) => (
                &[0, 1, 2, 3, 7, 6, 5, 4, 8, 9, 10, 11, 15, 14, 13, 12],
                W,
                W,
            ),
        };
        let size = ctx.choose(3, 4);
        let len = path.len();
        let symmetry = mix(ctx.seed, 0);
        let mut order = [0; 16];
        order[..len].copy_from_slice(path);
        if symmetry & 8 != 0 {
            order[..len].reverse();
            std::mem::swap(&mut entry, &mut exit);
        }
        if symmetry & 4 != 0 {
            for i in &mut order[..len] {
                *i = *i / size * size + (size - 1 - *i % size);
            }
            let reflect = |d| match d {
                E => W,
                W => E,
                _ => d,
            };
            entry = reflect(entry);
            exit = reflect(exit);
        }
        for _ in 0..(symmetry & 3) {
            for i in &mut order[..len] {
                *i = *i % size * size + size - 1 - *i / size;
            }
            entry = rotate(entry);
            exit = rotate(exit);
        }
        let mut solution = [0; 16];
        solution[order[0]] = entry;
        solution[order[len - 1]] = exit;
        for pair in order[..len].windows(2) {
            let (a, b) = (pair[0], pair[1]);
            solution[a] |= direction(a, b);
            solution[b] |= direction(b, a);
        }
        let board = Self {
            size,
            start: order[0],
            end: order[len - 1],
            entry,
            exit,
        };
        let mut pipes = solution;
        // Leave a short powered example, then break the next inlet. At
        // least every other subsequent tile must require a real rotation.
        let cut = 1 + (mix(ctx.seed, 1) & 1) as usize;
        for j in cut..len {
            let i = order[j];
            for _ in 0..(mix(ctx.seed, 10 + j as u64) & 3) {
                pipes[i] = rotate(pipes[i]);
            }
            if j == cut {
                let inlet = direction(i, order[j - 1]);
                while pipes[i] & inlet != 0 {
                    pipes[i] = rotate(pipes[i]);
                }
            } else if (j - cut).is_multiple_of(2) && pipes[i] == solution[i] {
                pipes[i] = rotate(pipes[i]);
            }
        }
        let (live, _) = board.trace(&pipes);
        let powered = live.count_ones() as usize;
        debug_assert_eq!(powered, cut);
        for r in runners {
            r.circuit = Motion {
                pipes,
                live,
                powered,
                best: powered,
                next: ctx.choose(62, 42) + r.brain.reaction,
                ..Motion::default()
            };
            r.s = powered as f32;
        }
        board
    }

    // Compute the actual connected prefix, never the number matching a
    // saved solution. A bent pipe can take the current down a different row.
    fn trace(&self, pipes: &[u8; 16]) -> (u16, bool) {
        let len = self.size * self.size;
        let mut i = self.start;
        let mut inlet = self.entry;
        let mut live = 0_u16;
        while live & (1 << i) == 0 && pipes[i] & inlet != 0 {
            live |= 1 << i;
            let outlet = pipes[i] ^ inlet;
            let Some(next) = adjacent(i, self.size, outlet) else {
                let lit = i == self.end && outlet == self.exit && live.count_ones() as usize == len;
                return (live, lit);
            };
            i = next;
            inlet = rotate(rotate(outlet));
        }
        (live, false)
    }

    fn repair(&self, m: &Motion) -> Option<u8> {
        super::wiring::next(
            self.size, &m.pipes, self.start, self.end, self.entry, self.exit,
        )
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let tile = if r.player() {
            input.tile
        } else if ctx.tick >= r.circuit.next {
            self.repair(&r.circuit)
        } else {
            None
        };
        let Some(tile) = tile.filter(|&i| usize::from(i) < self.size * self.size) else {
            return;
        };
        let i = usize::from(tile);
        let bot = !r.player();
        let m = &mut r.circuit;
        let same = m.last == Some(tile);
        m.pipes[i] = rotate(m.pipes[i]);
        m.last = Some(tile);
        m.changed = ctx.tick;
        m.turns += 1;
        let (live, lit) = self.trace(&m.pipes);
        m.live = live;
        m.powered = live.count_ones() as usize;
        m.best = m.best.max(m.powered);
        r.s = m.powered as f32;
        if lit {
            r.finish(ctx.tick, 1.);
        } else if bot {
            // Reading a new connection takes longer than turning the same
            // elbow twice. A bot's hesitation never grants a free rotation.
            let scan = if same { 0 } else { r.brain.reaction };
            let pause = if r.brain.wrong(m.turns as u32) {
                ctx.choose(56, 31)
            } else {
                0
            };
            let think = ctx.choose(51, 29) + ((1. - r.brain.skill) * ctx.choose(41., 24.)) as u32;
            m.next = ctx.tick + think + scan + pause;
        }
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> CircuitState {
        let m = &r.circuit;
        CircuitState {
            size: self.size,
            powered: m.powered,
            best: m.best,
            turns: m.turns,
            pipes: m.pipes,
            start: self.start,
            end: self.end,
            entry: self.entry,
            exit: self.exit,
            live: m.live,
            lit: r.finished,
            advice: if ctx.help && r.player() && r.active() {
                self.repair(m)
            } else {
                None
            },
            last: m.last,
            turn_age: ctx.tick.saturating_sub(m.changed),
        }
    }

    pub fn parts(&self, _ctx: Context, _r: &Runner, out: &mut Vec<Part>) {
        let width = self.size as f32 * FLOOR_CELL;
        out.push(Part::floor(0., 0., width, width));
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        if r.finished {
            "Лампа горит!"
        } else if ctx.help {
            "Поверни плитку в рамке"
        } else if r.circuit.powered == self.size * self.size && self.state(ctx, r).needs_reroute() {
            "Измени путь к лампе"
        } else if r.circuit.powered == self.size * self.size {
            "Соедини выход с лампой"
        } else {
            "Зажги все плитки"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(rookie: bool, variant: u8, seed: u64) -> Context {
        Context {
            rookie,
            variant,
            seed,
            tick: 0,
            help: false,
            free: false,
        }
    }
    fn player(ctx: Context) -> (Circuit, Runner) {
        let mut r = Runner::new(PLAYER, ctx);
        let board = Circuit::new(ctx, std::slice::from_mut(&mut r));
        (board, r)
    }
    fn tick(ctx: &mut Context, board: &Circuit, r: &mut Runner, tile: Option<u8>) {
        ctx.tick += 1;
        board.step(
            *ctx,
            r,
            Input {
                tile,
                ..Input::default()
            },
        );
    }

    #[test]
    fn rotated_and_reflected_schemes_are_solvable_without_access_to_the_seed() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut starts = std::collections::HashSet::new();
                for seed in 0..96 {
                    let mut ctx = context(rookie, variant, seed);
                    ctx.help = seed.is_multiple_of(2);
                    let (board, mut r) = player(ctx);
                    let before = board.state(ctx, &r);
                    let n = before.size;
                    starts.insert((before.start, before.entry));
                    assert_eq!(n, ctx.choose(3, 4));
                    assert!((1..=2).contains(&before.powered));
                    assert!(!before.lit);
                    assert!(adjacent(before.start, n, before.entry).is_none());
                    assert!(adjacent(before.end, n, before.exit).is_none());
                    assert!(
                        before.pipes[..n * n]
                            .iter()
                            .all(|p| p.count_ones() == 2 && *p < 16)
                    );
                    assert!(before.pipes[n * n..].iter().all(|p| *p == 0));
                    let bends = before.pipes[..n * n]
                        .iter()
                        .filter(|&&p| !matches!(p, 5 | 10))
                        .count();
                    assert_eq!(bends, ctx.choose([4, 5, 7], [6, 7, 12])[variant as usize]);
                    for _ in 0..3 * n * n {
                        let s = board.state(ctx, &r);
                        if s.lit {
                            break;
                        }
                        let tile = s
                            .next_turn()
                            .expect("the visible pipes must admit a full path");
                        assert_eq!(s.advice, ctx.help.then_some(tile));
                        tick(&mut ctx, &board, &mut r, Some(tile));
                        let after = board.state(ctx, &r);
                        assert_eq!(after.turns, s.turns + 1);
                        assert_eq!(after.pipes[tile as usize], rotate(s.pipes[tile as usize]));
                        assert_eq!(after.powered, after.live.count_ones() as usize);
                        assert!(after.best >= s.best && after.best >= after.powered);
                    }
                    let done = board.state(ctx, &r);
                    assert!(done.lit && r.finished);
                    assert_eq!(done.powered, n * n);
                    assert_eq!(done.next_turn(), None);
                    assert_eq!(done.advice, None);
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                }
                assert!(starts.len() >= 4);
            }
        }
    }

    #[test]
    fn the_lamp_needs_both_full_coverage_and_the_right_exit() {
        let board = Circuit {
            size: 3,
            start: 0,
            end: 8,
            entry: W,
            exit: E,
        };
        let mut pipes = [0; 16];
        pipes[..9].copy_from_slice(&[
            W | E,
            W | E,
            W | S,
            E | S,
            W | E,
            W | N,
            N | E,
            W | E,
            W | S,
        ]);
        assert_eq!(board.trace(&pipes), (0x1ff, false));
        pipes[8] = W | E;
        assert_eq!(board.trace(&pipes), (0x1ff, true));
        // Shortcut 0-1-2-5-8 touches the lamp while missing four cells.
        pipes[5] = N | S;
        pipes[8] = N | E;
        assert_eq!(board.trace(&pipes), (0b100_100_111, false));
        pipes[0] = N | S;
        assert_eq!(board.trace(&pipes), (0, false));
    }

    #[test]
    fn a_full_path_ending_away_from_the_lamp_requires_an_earlier_turn() {
        let mut ctx = context(false, 2, 1);
        // This orientation of the third Pro layout reaches the lamp cell
        // (14) midway through its last row, then terminates at cell 6.
        let board = Circuit {
            size: 4,
            start: 0,
            end: 14,
            entry: N,
            exit: S,
        };
        let mut r = Runner::new(PLAYER, ctx);
        let m = &mut r.circuit;
        m.pipes = [3, 12, 6, 12, 6, 9, 5, 5, 5, 6, 12, 5, 3, 9, 3, 9];
        (m.live, _) = board.trace(&m.pipes);
        m.powered = m.live.count_ones() as usize;
        let s = board.state(ctx, &r);
        assert_eq!(s.powered, 16);
        assert!(s.needs_reroute());
        assert_eq!(board.hint(ctx, &r), "Измени путь к лампе");
        ctx.help = true;
        assert_eq!(board.state(ctx, &r).advice, Some(10));
        for _ in 0..48 {
            let Some(tile) = board.state(ctx, &r).advice else {
                break;
            };
            tick(&mut ctx, &board, &mut r, Some(tile));
        }
        assert!(r.finished);
        assert!(!board.state(ctx, &r).needs_reroute());
    }

    #[test]
    fn taps_are_immediate_clockwise_and_neither_waiting_nor_bad_indices_rotate() {
        assert_eq!([rotate(N), rotate(E), rotate(S), rotate(W)], [E, S, W, N]);
        let mut ctx = context(true, 1, 312);
        ctx.free = true;
        let (board, mut r) = player(ctx);
        let initial = board.state(ctx, &r);
        for _ in 0..90 * HZ {
            tick(&mut ctx, &board, &mut r, None);
        }
        for tile in [9, 16, u8::MAX] {
            tick(&mut ctx, &board, &mut r, Some(tile));
        }
        assert_eq!(r.circuit.turns, 0);
        assert_eq!(r.circuit.pipes, initial.pipes);
        let tile = initial.start as u8;
        let mut dark = false;
        for _ in 0..4 {
            tick(&mut ctx, &board, &mut r, Some(tile));
            let s = board.state(ctx, &r);
            assert_eq!(s.last, Some(tile));
            assert_eq!(s.turn_age, 0);
            assert_eq!(s.advice, None);
            dark |= s.powered == 0;
        }
        let s = board.state(ctx, &r);
        assert!(dark && !s.lit && s.best >= initial.powered);
        assert_eq!((s.turns, s.pipes, s.live), (4, initial.pipes, initial.live));
    }

    #[test]
    fn bots_use_identical_tiles_and_turn_independently_at_their_own_pace() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant, 84);
                let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
                let board = Circuit::new(ctx, &mut runners);
                let initial = runners[0].circuit.pipes;
                assert!(runners.iter().all(|r| r.circuit.pipes == initial));
                let mut replay = runners.clone();
                for t in 1..=ctx.choose(75, 65) * HZ {
                    ctx.tick = t;
                    for r in runners.iter_mut().chain(replay.iter_mut().rev()) {
                        let before = r.circuit.turns;
                        board.step(ctx, r, Input::default());
                        assert!(r.circuit.turns <= before + 1);
                    }
                    if runners[1..].iter().all(|r| r.finished) {
                        break;
                    }
                }
                assert_eq!(runners[0].circuit.pipes, initial);
                assert_eq!(runners[0].circuit.turns, 0);
                for (a, b) in runners[1..].iter().zip(&replay[1..]) {
                    assert!(a.finished);
                    assert_eq!(a.finish_tick, b.finish_tick);
                    assert_eq!(board.state(ctx, a), board.state(ctx, b));
                }
            }
        }
    }
}
