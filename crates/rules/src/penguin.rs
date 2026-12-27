//! Ice Penguin. The solver and the skating simulation share a single slide
//! rule. A fish is taken on the way; the home flag requires a full stop.
use super::*;
use std::collections::VecDeque;

const CELL_TICKS: u32 = 11;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenguinState {
    pub size: usize,
    /// Row-major from the top left. During a glide this is its starting cell.
    pub cell: usize,
    pub home: usize,
    pub walls: u64,
    pub fish: u64,
    pub collected: usize,
    pub total: usize,
    pub moves: usize,
    pub x: f32,
    pub z: f32,
    pub sliding: bool,
    pub ready: bool,
    /// Directions 0,1,2,3 are north, east, south, west.
    pub dir: u8,
    pub advice: Option<u8>,
    pub queued: Option<u8>,
    /// 1 for collecting a fish, -1 for reaching home too soon.
    pub feedback: i8,
}

fn neighbour(n: usize, i: usize, d: u8) -> Option<usize> {
    match d {
        0 if i >= n => Some(i - n),
        1 if i % n + 1 < n => Some(i + 1),
        2 if i + n < n * n => Some(i + n),
        3 if !i.is_multiple_of(n) => Some(i - 1),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    end: usize,
    path: u64,
    elapsed: u32,
}

fn slide(n: usize, walls: u64, start: usize, dir: u8) -> Option<Glide> {
    let mut end = start;
    let mut path = 0;
    while let Some(i) = neighbour(n, end, dir) {
        if walls & (1 << i) != 0 {
            break;
        }
        path |= 1 << i;
        end = i;
    }
    (end != start).then_some(Glide {
        end,
        path,
        elapsed: 0,
    })
}

fn point(n: usize, i: usize) -> (f32, f32) {
    let axis = |j: usize| (j as f32 + 0.5 - n as f32 * 0.5) * FLOOR_CELL;
    (axis(i % n), axis(i / n))
}

impl PenguinState {
    pub fn can_slide(&self, dir: u8) -> bool {
        self.ready && slide(self.size, self.walls, self.cell, dir).is_some()
    }

    /// First step on a shortest remaining route. Each search state consists
    /// of a stopping cell and the subset of up to four visible fish left.
    pub fn next_slide(&self) -> Option<u8> {
        if !self.ready || self.fish == 0 && self.cell == self.home {
            return None;
        }
        let mut seen = [0_u16; 36];
        let mut queue = VecDeque::from([(self.cell, self.fish, None)]);
        while let Some((cell, remaining, first)) = queue.pop_front() {
            if remaining == 0 && cell == self.home {
                return first;
            }
            let mut subset = 0;
            let mut bits = self.fish;
            while bits != 0 {
                subset = 2 * subset + usize::from(remaining & bits.isolate_lowest_one() != 0);
                bits &= bits - 1;
            }
            if seen[cell] & (1 << subset) != 0 {
                continue;
            }
            seen[cell] |= 1 << subset;
            for d in 0..4 {
                if let Some(g) = slide(self.size, self.walls, cell, d) {
                    queue.push_back((g.end, remaining & !g.path, first.or(Some(d))));
                }
            }
        }
        None
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) collected: usize,
    cell: usize,
    fish: u64,
    moves: usize,
    dir: u8,
    glide: Option<Glide>,
    queued: Option<u8>,
    feedback: i8,
    until: u32,
    next: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Penguin {
    size: usize,
    walls: u64,
    home: usize,
    total: usize,
}

// # is a rock, P the penguin and H home. Each map has two different catch
// patterns: a or b, plus the fish marked *. The tests check every free cell.
fn chart(ctx: Context) -> &'static [&'static str] {
    match (ctx.rookie, ctx.variant) {
        (true, 1) => &["*..b.", "..###", "b.P.a", "###..", "..a.H"],
        (true, 2) => &[".#...", "*...#", ".P#*.", "#.a..", ".b.#H"],
        (true, _) => &["#a..b", "a.#..", "..##a", ".P..b", "H#.b."],
        (false, 1) => &["..*..H", "####..", "...P.a", "b.a.b.", "..####", "b.a..."],
        (false, 2) => &["b.#a.H", ".a..#.", "#..P.b", "..#.a.", ".ab.b#", ".#...."],
        (false, _) => &["b..#.H", ".#....", "a#.P.b", ".###..", "*.....", ".a#.*."],
    }
}

impl Penguin {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let rows = chart(ctx);
        let size = rows.len();
        let symmetry = mix(ctx.seed, 71);
        let variant = if symmetry & 8 == 0 { b'a' } else { b'b' };
        let (mut walls, mut fish, mut start, mut home) = (0_u64, 0_u64, 0, 0);
        for (row, line) in rows.iter().enumerate() {
            for (col, symbol) in line.bytes().enumerate() {
                let (mut x, mut z) = (col, row);
                if symmetry & 4 != 0 {
                    x = size - 1 - x;
                }
                for _ in 0..(symmetry & 3) {
                    (x, z) = (size - 1 - z, x);
                }
                let i = x + size * z;
                match symbol {
                    b'#' => walls |= 1 << i,
                    b'P' => start = i,
                    b'H' => home = i,
                    b'*' => fish |= 1 << i,
                    c if c == variant => fish |= 1 << i,
                    _ => {}
                }
            }
        }
        for r in runners {
            r.penguin = Motion {
                cell: start,
                fish,
                next: r.brain.reaction + ctx.choose(43, 25),
                ..Motion::default()
            };
            (r.x, r.z) = point(size, start);
        }
        Self {
            size,
            walls,
            home,
            total: fish.count_ones() as usize,
        }
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> PenguinState {
        let m = &r.penguin;
        let mut s = PenguinState {
            size: self.size,
            cell: m.cell,
            home: self.home,
            walls: self.walls,
            fish: m.fish,
            collected: m.collected,
            total: self.total,
            moves: m.moves,
            x: r.x,
            z: r.z,
            sliding: m.glide.is_some(),
            ready: r.active() && m.glide.is_none() && m.queued.is_none(),
            dir: m.dir,
            advice: None,
            queued: m.queued,
            feedback: if ctx.tick < m.until { m.feedback } else { 0 },
        };
        if ctx.help && r.player() {
            s.advice = s.next_slide();
        }
        s
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let player = r.player();
        let manual = input.tile.filter(|&d| d < 4);
        if let Some(g) = r.penguin.glide {
            // Remember one legal turn at the NEXT stop. Replacing a pending
            // direction never bends a slide in the middle of the ice.
            if player
                && let Some(d) = manual
                && slide(self.size, self.walls, g.end, d).is_some()
            {
                r.penguin.queued = Some(d);
            }
        } else {
            let d = if player {
                let pending = r.penguin.queued.take();
                manual
                    .filter(|&d| slide(self.size, self.walls, r.penguin.cell, d).is_some())
                    .or(pending)
            } else if ctx.tick >= r.penguin.next {
                self.state(ctx, r).next_slide()
            } else {
                None
            };
            let Some(dir) = d else {
                return;
            };
            let m = &mut r.penguin;
            let Some(g) = slide(self.size, self.walls, m.cell, dir) else {
                return;
            };
            m.moves += 1;
            m.dir = dir;
            m.glide = Some(g);
        }
        let m = &mut r.penguin;
        let g = m.glide.as_mut().unwrap();
        g.elapsed += 1;
        let length = g.path.count_ones();
        let duration = 6 + CELL_TICKS * length;
        // Six ticks of ramp-up and ramp-down on either side of the
        // constant-speed section. Position is evaluated from the origin.
        let t = g.elapsed as f32;
        let left = (duration - g.elapsed) as f32;
        let distance = if t < 6. {
            t * t / 12.
        } else if left < 6. {
            duration as f32 - 6. - left * left / 12.
        } else {
            t - 3.
        };
        let cells = distance / CELL_TICKS as f32;
        let (x, z) = point(self.size, m.cell);
        let (end_x, end_z) = point(self.size, g.end);
        r.x = x + (end_x - x) * cells / length as f32;
        r.z = z + (end_z - z) * cells / length as f32;
        let passed = (cells + 0.18).floor() as usize;
        if passed > 0 {
            let touched = match m.dir {
                0 => m.cell - self.size * passed,
                1 => m.cell + passed,
                2 => m.cell + self.size * passed,
                _ => m.cell - passed,
            };
            if m.fish & (1 << touched) != 0 {
                m.fish &= !(1 << touched);
                m.collected += 1;
                r.s = m.collected as f32;
                m.feedback = 1;
                m.until = ctx.tick + 23;
            }
        }
        if g.elapsed < duration {
            return;
        }
        m.cell = g.end;
        (r.x, r.z) = (end_x, end_z);
        m.glide = None;
        if m.cell == self.home {
            if m.fish == 0 {
                m.queued = None;
                r.finish(ctx.tick, 1.);
                return;
            }
            m.feedback = -1;
            m.until = ctx.tick + 36;
        }
        if !player {
            let pause = if r.brain.wrong(m.moves as u32) {
                ctx.choose(65, 45)
            } else {
                0
            };
            m.next = ctx.tick
                + r.brain.reaction
                + ctx.choose(72, 36)
                + pause
                + ((1. - r.brain.skill) * ctx.choose(45., 27.)) as u32;
        }
    }

    pub fn parts(&self, _ctx: Context, _r: &Runner, out: &mut Vec<Part>) {
        let span = self.size as f32 * FLOOR_CELL;
        out.push(Part::floor(0., 0., span, span));
        for i in 0..self.size * self.size {
            if self.walls & (1 << i) != 0 {
                let (x, z) = point(self.size, i);
                out.push(Part::new(PartKind::Wall, [x, 0.42, z], [1.65, 0.84, 1.65]));
            }
        }
    }

    pub fn hint(&self, _ctx: Context, r: &Runner) -> String {
        if r.finished {
            "Дома!"
        } else if r.penguin.fish == 0 {
            "Скользи к флажку"
        } else {
            "Собери рыбок"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context(rookie: bool, variant: u8, seed: u64) -> Context {
        Context {
            seed,
            rookie,
            variant,
            tick: 0,
            free: false,
            help: false,
        }
    }
    fn player(ctx: Context) -> (Penguin, Runner) {
        let mut r = Runner::new(PLAYER, ctx);
        let board = Penguin::new(ctx, std::slice::from_mut(&mut r));
        (board, r)
    }
    fn step(ctx: &mut Context, board: &Penguin, r: &mut Runner, dir: Option<u8>) {
        ctx.tick += 1;
        board.step(
            *ctx,
            r,
            Input {
                tile: dir,
                ..Input::default()
            },
        );
    }

    #[test]
    fn every_free_cell_and_remaining_fish_subset_has_a_route_home() {
        let mut cases = 0;
        for rookie in [true, false] {
            for variant in 0..3 {
                let rows = chart(context(rookie, variant, 0));
                assert!(rows.iter().all(|r| r.len() == rows.len()));
                for marker in *b"HP" {
                    assert_eq!(
                        rows.iter()
                            .flat_map(|r| r.bytes())
                            .filter(|&b| b == marker)
                            .count(),
                        1
                    );
                }
                let mut checked = 0_u16;
                for seed in 0..1024 {
                    let bit = 1_u16 << (mix(seed, 71) & 15);
                    if checked & bit != 0 {
                        continue;
                    }
                    checked |= bit;
                    let ctx = context(rookie, variant, seed);
                    let (board, r) = player(ctx);
                    let initial = board.state(ctx, &r);
                    assert_eq!(initial.total, ctx.choose(3, 4));
                    assert_ne!(initial.cell, initial.home);
                    assert_eq!(initial.walls & initial.fish, 0);
                    assert_eq!(
                        (initial.fish | initial.walls)
                            & ((1 << initial.home) | (1 << initial.cell)),
                        0
                    );
                    for cell in 0..initial.size * initial.size {
                        if initial.walls & (1 << cell) != 0 {
                            continue;
                        }
                        let possible = initial.fish & !(1 << cell);
                        let mut fish = possible;
                        loop {
                            let mut s = PenguinState {
                                cell,
                                fish,
                                ..initial
                            };
                            cases += 1;
                            if fish != 0 || cell != initial.home {
                                let dir = s
                                    .next_slide()
                                    .expect("route must exist from every free cell");
                                assert!(s.can_slide(dir));
                                // Taking the full set is the worst case. Verify the
                                // solver reaches home within the child-friendly bound.
                                if fish == possible {
                                    for _ in 0..14 {
                                        let Some(d) = s.next_slide() else {
                                            break;
                                        };
                                        let g = slide(s.size, s.walls, s.cell, d).unwrap();
                                        s.cell = g.end;
                                        s.fish &= !g.path;
                                    }
                                    assert_eq!((s.cell, s.fish), (initial.home, 0));
                                }
                            }
                            if fish == 0 {
                                break;
                            }
                            fish = (fish - 1) & possible;
                        }
                    }
                    if checked == u16::MAX {
                        break;
                    }
                }
                assert_eq!(checked, u16::MAX);
            }
        }
        assert!(cases > 27000);
    }

    #[test]
    fn actual_glides_follow_the_displayed_solution_and_finish_only_at_home() {
        for rookie in [true, false] {
            for variant in 0..3 {
                for seed in 0..24 {
                    let mut ctx = context(rookie, variant, seed);
                    let (board, mut r) = player(ctx);
                    while r.active() && ctx.tick < ctx.choose(65, 55) * HZ {
                        let s = board.state(ctx, &r);
                        assert_eq!(s.advice, None);
                        let d = s.next_slide().unwrap();
                        let expected = slide(s.size, s.walls, s.cell, d).unwrap();
                        ctx.help = true;
                        assert_eq!(board.state(ctx, &r).advice, Some(d));
                        ctx.help = false;
                        step(&mut ctx, &board, &mut r, Some(d));
                        while r.penguin.glide.is_some() {
                            let (x, z) = (r.x, r.z);
                            step(&mut ctx, &board, &mut r, None);
                            assert!(r.x == x || r.z == z);
                            assert!(
                                (r.x - x).hypot(r.z - z) <= FLOOR_CELL / CELL_TICKS as f32 + 1e-5
                            );
                        }
                        let after = board.state(ctx, &r);
                        assert_eq!(after.cell, expected.end);
                        assert_eq!(after.fish, s.fish & !expected.path);
                        assert_eq!(after.fish.count_ones() as usize + after.collected, s.total);
                        assert_eq!((r.x, r.z), point(s.size, after.cell));
                    }
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                    assert_eq!(r.penguin.fish, 0);
                    assert_eq!(r.penguin.cell, board.home);
                }
            }
        }
    }

    #[test]
    fn queued_direction_cannot_turn_mid_slide_or_skip_a_fish() {
        let mut ctx = context(true, 1, 0);
        let (board, mut r) = player(ctx);
        let s = board.state(ctx, &r);
        let d = (0..4).find(|&d| s.can_slide(d)).unwrap();
        let arrival = slide(s.size, s.walls, s.cell, d).unwrap();
        let reverse = (d + 2) % 4;
        step(&mut ctx, &board, &mut r, Some(d));
        step(&mut ctx, &board, &mut r, Some(reverse));
        assert_eq!(r.penguin.queued, Some(reverse));
        while r.penguin.glide.is_some() {
            step(&mut ctx, &board, &mut r, Some(d));
        }
        assert_eq!(r.penguin.cell, arrival.end);
        assert_eq!(r.penguin.moves, 1);
        assert_eq!(r.penguin.fish, s.fish & !arrival.path);
        step(&mut ctx, &board, &mut r, None);
        assert_eq!(r.penguin.dir, reverse);
        assert_eq!(r.penguin.moves, 2);
        assert_eq!(r.penguin.queued, None);
    }

    #[test]
    fn no_idle_progress_and_early_home_is_not_a_finish() {
        let mut ctx = context(true, 0, 21);
        ctx.free = true;
        let (board, mut r) = player(ctx);
        let before = board.state(ctx, &r);
        for _ in 0..70 * HZ {
            step(&mut ctx, &board, &mut r, None);
        }
        step(&mut ctx, &board, &mut r, Some(255));
        assert_eq!(board.state(ctx, &r), before);
        let (from, dir) = (0..4)
            .find_map(|d| {
                neighbour(board.size, board.home, d)
                    .filter(|&i| board.walls & (1 << i) == 0)
                    .map(|i| (i, (d + 2) % 4))
            })
            .unwrap();
        r.penguin.cell = from;
        (r.x, r.z) = point(board.size, from);
        step(&mut ctx, &board, &mut r, Some(dir));
        while r.penguin.glide.is_some() {
            step(&mut ctx, &board, &mut r, None);
        }
        assert_eq!(r.penguin.cell, board.home);
        assert_eq!(board.state(ctx, &r).feedback, -1);
        assert!(r.active());
        step(&mut ctx, &board, &mut r, Some(dir));
        assert_eq!(r.penguin.moves, 1);
    }

    #[test]
    fn all_rivals_use_the_visible_board_and_finish_independently() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant, 15);
                let mut racers = NUMBERS.map(|id| Runner::new(id, ctx));
                let board = Penguin::new(ctx, &mut racers);
                let mut replay = racers.clone();
                for t in 1..=ctx.choose(65, 55) * HZ {
                    ctx.tick = t;
                    for r in racers.iter_mut().chain(replay.iter_mut().rev()) {
                        board.step(ctx, r, Input::default());
                    }
                    if racers[1..].iter().all(|r| r.finished) {
                        break;
                    }
                }
                assert_eq!(racers[0].penguin.collected, 0);
                for (a, b) in racers[1..].iter().zip(&replay[1..]) {
                    assert!(a.finished);
                    assert_eq!(a.finish_tick, b.finish_tick);
                    assert_eq!(board.state(ctx, a), board.state(ctx, b));
                }
            }
        }
    }
}
