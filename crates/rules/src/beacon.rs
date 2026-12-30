//! A lighthouse casts a single ray along the grid. A buoy only glows
//! while the ray crosses it. Reaching the ship by a shortcut is not enough.
use super::*;

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) best: usize,
    flipped: u32,
    moves: usize,
    thinking: u32,
    feedback: i8,
    until: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeaconState {
    pub size: usize,
    pub source: u8,
    /// 0 north, 1 east, 2 south, 3 west. The first row is at negative Z.
    pub dir: u8,
    pub ship: u8,
    /// All masks use row-major cell numbers. A set slash bit means /.
    pub mirrors: u32,
    pub slash: u32,
    pub rocks: u32,
    pub buoys: u32,
    pub lit: u32,
    /// The actual visited cells, including the source and any object hit.
    pub path: Vec<u8>,
    pub exit: Option<u8>,
    pub target: Option<u8>,
    pub moves: usize,
    pub score: usize,
    pub total: usize,
    pub feedback: i8,
    pub ready: bool,
    pub solved: bool,
}

impl BeaconState {
    pub fn can_turn(&self, i: u8) -> bool {
        self.ready && (i as usize) < self.size * self.size && self.mirrors & bit(i) != 0
    }
}

#[derive(Clone, Debug)]
pub(super) struct Beacon {
    size: usize,
    source: u8,
    dir: u8,
    ship: u8,
    mirrors: u32,
    rocks: u32,
    buoys: u32,
    solution: u32,
    initial: u32,
}

fn bit(i: u8) -> u32 {
    1 << i
}

fn neighbour(n: u8, i: u8, dir: u8) -> Option<u8> {
    match dir {
        0 if i >= n => Some(i - n),
        1 if i % n + 1 < n => Some(i + 1),
        2 if i + n < n * n => Some(i + n),
        3 if !i.is_multiple_of(n) => Some(i - 1),
        _ => None,
    }
}

fn direction(n: u8, from: u8, to: u8) -> u8 {
    if from / n == to / n {
        if from < to { 1 } else { 3 }
    } else if from < to {
        2
    } else {
        0
    }
}

// Each route gives the lighthouse, the mirrors in beam order, and the
// ship. Building the pieces from the same route guarantees a solution
// after any rotation or reflection. Each reef guards a wrong turn.
struct Chart {
    route: &'static [u8],
    rocks: &'static [u8],
    buoys: &'static [u8],
}

fn chart(ctx: Context) -> Chart {
    let other = mix(ctx.seed, 2600) & 1 != 0;
    let (route, rocks, buoys): (&[u8], &[u8], &[u8]) = match (ctx.rookie, ctx.variant, other) {
        (true, 0, false) => (&[4, 6, 14, 12], &[], &[]),
        (true, 0, true) => (&[4, 5, 13, 15, 3], &[], &[]),
        (false, 0, false) => (&[10, 11, 1, 3, 23, 20], &[], &[]),
        (false, 0, true) => (&[5, 8, 18, 16, 21, 24], &[], &[]),
        (true, 1, false) => (&[4, 6, 10, 9, 13], &[2, 11, 1], &[]),
        (true, 1, true) => (&[4, 5, 9, 11, 15], &[1, 8, 3], &[]),
        (false, 1, false) => (&[5, 7, 17, 18, 8, 9], &[2, 16, 23], &[]),
        (false, 1, true) => (&[10, 12, 2, 3, 18, 16, 21], &[22, 1, 19], &[]),
        // The second mirror can light the ship directly or turn the
        // beam through the outer channel containing all the buoys.
        (true, _, false) => (&[4, 5, 9, 8, 12, 15, 11], &[], &[13, 14]),
        (true, _, true) => (&[4, 6, 10, 8, 12, 15, 11], &[], &[9, 14]),
        (false, _, false) => (&[5, 7, 12, 10, 20, 23, 18, 19, 14], &[], &[11, 15, 21]),
        (false, _, true) => (&[5, 8, 13, 10, 20, 24, 14], &[], &[12, 15, 23]),
    };
    Chart {
        route,
        rocks,
        buoys,
    }
}

impl Beacon {
    pub fn new(ctx: Context) -> Self {
        let n = ctx.choose(4_u8, 5);
        let plan = chart(ctx);
        let symmetry = mix(ctx.seed, 2601);
        let transform = |i: u8| {
            let (mut x, mut y) = (i % n, i / n);
            if symmetry & 4 != 0 {
                y = n - 1 - y;
            }
            for _ in 0..(symmetry & 3) {
                (x, y) = (n - 1 - y, x);
            }
            y * n + x
        };
        let mask = |cells: &[u8]| cells.iter().fold(0, |m, &i| m | bit(transform(i)));
        let route = plan.route;
        let source = transform(route[0]);
        let dir = direction(n, source, transform(route[1]));
        let mut solution = 0;
        let mut scrambled = 0_u32;
        // The first reflection always needs a turn. Keep at least two
        // decisions on the easiest bay and more on the larger routes.
        let minimum: u32 = match ctx.variant {
            0 => ctx.choose(2, 3),
            _ => ctx.choose(3, 4),
        };
        for (j, triple) in route.windows(3).enumerate() {
            let (a, i, b) = (
                transform(triple[0]),
                transform(triple[1]),
                transform(triple[2]),
            );
            if direction(n, a, i) ^ direction(n, i, b) == 1 {
                solution |= bit(i);
            }
            let left = (route.len() - 2 - j) as u32;
            if j == 0
                || scrambled.count_ones() + left <= minimum
                || mix(ctx.seed, 2610 + j as u64) & 1 != 0
            {
                scrambled |= bit(i);
            }
        }
        Self {
            size: n as usize,
            source,
            dir,
            ship: transform(route[route.len() - 1]),
            mirrors: mask(&route[1..route.len() - 1]),
            rocks: mask(plan.rocks),
            buoys: mask(plan.buoys),
            solution,
            initial: solution ^ scrambled,
        }
    }

    pub fn state(&self, r: &Runner, ctx: Context) -> BeaconState {
        let m = &r.beacon;
        let slash = self.initial ^ m.flipped;
        let mut dir = self.dir;
        let mut cell = self.source;
        let mut path = Vec::with_capacity(self.size * 3);
        path.push(cell);
        let mut lit = 0;
        let mut correct = 0;
        let mut target = None;
        let mut exit = None;
        // A mirror is reversible. A ray starting at the lighthouse
        // cannot enter a closed circuit without returning to its source.
        loop {
            let Some(next) = neighbour(self.size as u8, cell, dir) else {
                exit = Some(dir);
                break;
            };
            cell = next;
            path.push(cell);
            let slot = bit(cell);
            if cell == self.ship || cell == self.source || self.rocks & slot != 0 {
                break;
            }
            lit |= self.buoys & slot;
            if self.mirrors & slot != 0 {
                // Only the first incorrect reflection is a hint. Fixing
                // it always extends the correct prefix even after a detour.
                if target.is_none() {
                    if (self.solution ^ slash) & slot == 0 {
                        correct += 1;
                    } else {
                        target = Some(cell);
                    }
                }
                dir ^= if slash & slot != 0 { 1 } else { 3 };
            }
        }
        let solved = cell == self.ship && lit == self.buoys;
        let ready = r.active() && !solved;
        let total = (self.mirrors | self.buoys).count_ones() as usize + 1;
        BeaconState {
            size: self.size,
            source: self.source,
            dir: self.dir,
            ship: self.ship,
            mirrors: self.mirrors,
            slash,
            rocks: self.rocks,
            buoys: self.buoys,
            lit,
            path,
            exit,
            target: if ready { target } else { None },
            moves: m.moves,
            score: if solved {
                total
            } else {
                correct + lit.count_ones() as usize
            },
            total,
            feedback: if ctx.tick < m.until { m.feedback } else { 0 },
            ready,
            solved,
        }
    }

    fn bot(&self, ctx: Context, r: &Runner) -> Option<u8> {
        let m = &r.beacon;
        let delay = r.brain.reaction
            + ctx.choose(70, 39)
            + ((1. - r.brain.skill) * ctx.choose(58., 36.)) as u32
            + if m.moves == 0 { ctx.choose(150, 95) } else { 0 };
        if m.thinking < delay {
            return None;
        }
        let s = self.state(r, ctx);
        let target = s.target?;
        // A mistaken rival sometimes revisits a previous mirror. The next
        // two turns always allow it to recover and make progress.
        if m.moves % 3 == 1
            && r.brain.wrong(2700 + m.moves as u32)
            && let Some(&other) = s.path.iter().find(|&&i| i != target && s.can_turn(i))
        {
            return Some(other);
        }
        Some(target)
    }

    fn coord(&self, i: usize) -> f32 {
        (i as f32 + 0.5 - self.size as f32 * 0.5) * FLOOR_CELL
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        r.beacon.thinking = r.beacon.thinking.saturating_add(1);
        let Some(i) = (if r.player() {
            input.tile
        } else {
            self.bot(ctx, r)
        }) else {
            return;
        };
        let before = self.state(r, ctx);
        if !before.can_turn(i) {
            return;
        }
        r.beacon.flipped ^= bit(i);
        r.beacon.moves += 1;
        r.beacon.thinking = 0;
        let after = self.state(r, ctx);
        let last = *after.path.last().unwrap();
        let m = &mut r.beacon;
        m.feedback = if after.solved {
            1
        } else if after.path == before.path {
            0
        } else if last == self.ship || self.rocks & bit(last) != 0 || after.score < before.score {
            -1
        } else {
            i8::from(after.score > before.score)
        };
        m.until = ctx.tick + 18;
        m.best = m.best.max(after.score);
        r.s = m.best as f32;
        r.x = self.coord(last as usize % self.size);
        r.z = self.coord(last as usize / self.size);
        r.y = 0.5;
        if after.solved {
            r.finish(ctx.tick, 1.);
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let s = self.state(r, ctx);
        for i in 0..self.size * self.size {
            let slot = 1 << i;
            let kind = if i == self.source as usize {
                PartKind::Guide
            } else if i == self.ship as usize {
                PartKind::Finish
            } else if self.rocks & slot != 0 {
                PartKind::Wall
            } else if self.mirrors & slot != 0 {
                PartKind::Symbol(u8::from(s.slash & slot != 0))
            } else if s.lit & slot != 0 {
                PartKind::Safe
            } else if self.buoys & slot != 0 {
                PartKind::Disc
            } else {
                PartKind::Floor
            };
            out.push(Part::new(
                kind,
                [self.coord(i % self.size), 0., self.coord(i / self.size)],
                [FLOOR_CELL * 0.96, 0.25, FLOOR_CELL * 0.96],
            ));
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let s = self.state(r, ctx);
        if s.solved {
            "Кораблик видит свет!"
        } else if ctx.help {
            "Коснись метки"
        } else if s.lit != self.buoys {
            "Зажги все буйки"
        } else if s.path.last().is_some_and(|&i| self.rocks & bit(i) != 0) {
            "Обойди скалы"
        } else {
            "Поверни зеркало"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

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

    fn turn(i: u8) -> Input {
        Input {
            tile: Some(i),
            ..Input::default()
        }
    }

    // Check the polyline independently of the discrete direction/bit logic.
    fn verify_ray(s: &BeaconState) {
        let n = s.size as i32;
        let xy = |i: u8| (i32::from(i) % n, i32::from(i) / n);
        let axes = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let (mut dx, mut dy) = axes[s.dir as usize];
        let (mut x, mut y) = xy(s.source);
        assert_eq!(s.path[0], s.source);
        let mut lit = 0;
        for (k, &i) in s.path.iter().enumerate().skip(1) {
            x += dx;
            y += dy;
            assert_eq!((x, y), xy(i));
            assert!((0..n).contains(&x) && (0..n).contains(&y));
            if i == s.source || i == s.ship || s.rocks & bit(i) != 0 {
                assert_eq!(k + 1, s.path.len());
                assert_eq!(s.exit, None);
            }
            lit |= s.buoys & bit(i);
            if s.mirrors & bit(i) != 0 {
                (dx, dy) = if s.slash & bit(i) != 0 {
                    (-dy, -dx)
                } else {
                    (dy, dx)
                };
            }
        }
        if let Some(dir) = s.exit {
            assert_eq!((dx, dy), axes[dir as usize]);
            assert!(!(0..n).contains(&(x + dx)) || !(0..n).contains(&(y + dy)));
        } else {
            let end = *s.path.last().unwrap();
            assert!(end == s.ship || end == s.source || s.rocks & bit(end) != 0);
        }
        assert_eq!(s.lit, lit);
        assert_eq!(s.solved, (x, y) == xy(s.ship) && lit == s.buoys);
        assert_eq!(s.score == s.total, s.solved);
    }

    #[test]
    fn every_orientation_on_600_boards_has_an_unambiguous_way_to_the_ship() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut layouts = BTreeSet::new();
                for seed in 0..100 {
                    let ctx = context(rookie, variant, seed);
                    let b = Beacon::new(ctx);
                    let mut r = Runner::new(PLAYER, ctx);
                    let start = b.state(&r, ctx);
                    assert_eq!((start.score, start.moves, start.ready), (0, 0, true));
                    assert_eq!(start.size, ctx.choose(4, 5));
                    assert_eq!(b.rocks != 0, variant == 1);
                    assert_eq!(b.buoys != 0, variant == 2);
                    let mut occupied = 0;
                    for mask in [bit(b.source), bit(b.ship), b.mirrors, b.rocks, b.buoys] {
                        assert_eq!(occupied & mask, 0);
                        occupied |= mask;
                    }
                    assert_eq!(occupied >> (b.size * b.size), 0);
                    if variant == 1 {
                        assert_ne!(b.rocks & bit(*start.path.last().unwrap()), 0);
                    }
                    layouts.insert((b.source, b.ship, b.mirrors, b.initial, b.rocks, b.buoys));
                    // Check all player-made detours, not just the initial scramble.
                    let mut flips = b.mirrors;
                    let mut wins = 0;
                    let mut shortcut = false;
                    loop {
                        r.beacon.flipped = flips;
                        let s = b.state(&r, ctx);
                        verify_ray(&s);
                        let wrong = s.slash ^ b.solution;
                        if s.solved {
                            wins += 1;
                            assert_eq!(wrong, 0);
                            assert_eq!(s.target, None);
                        } else {
                            shortcut |= s.path.last() == Some(&s.ship);
                            let next = s.target.unwrap();
                            assert!(s.can_turn(next) && s.path.contains(&next));
                            // Every helper step decreases the number of
                            // remaining flips by exactly one.
                            assert_eq!((wrong ^ bit(next)).count_ones() + 1, wrong.count_ones());
                        }
                        if flips == 0 {
                            break;
                        }
                        flips = (flips - 1) & b.mirrors;
                    }
                    assert_eq!(wins, 1);
                    assert_eq!(shortcut, variant == 2);
                }
                assert!(
                    layouts.len() >= 12,
                    "only {} distinct starts",
                    layouts.len()
                );
            }
        }
    }

    #[test]
    fn timed_hints_finish_and_record_the_ship_even_after_an_undo() {
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for variant in 0..3 {
                for seed in 0..100 {
                    let mut g = Session::training(ArenaId::LightBeam, level, seed, variant);
                    g.set_timer(true);
                    g.set_assistance(seed % 2 == 1);
                    let start = g.beacon_state().unwrap();
                    for i in [
                        start.ship,
                        start.source,
                        (start.size * start.size) as u8,
                        255,
                    ] {
                        assert!(!start.can_turn(i));
                        g.step(turn(i));
                        assert_eq!(g.beacon_state().unwrap(), start);
                    }
                    let first = start.target.unwrap();
                    g.step(turn(first));
                    let best = g.runners[0].points();
                    assert!(best > 0);
                    g.step(turn(first));
                    let back = g.beacon_state().unwrap();
                    assert_eq!(back.path, start.path);
                    assert_eq!(back.score, 0);
                    assert_eq!(g.runners[0].points(), best);
                    for _ in 0..start.mirrors.count_ones() {
                        let s = g.beacon_state().unwrap();
                        if s.solved {
                            break;
                        }
                        g.step(turn(s.target.unwrap()));
                    }
                    let end = g.beacon_state().unwrap();
                    assert_eq!(g.outcome, RoundOutcome::Completed);
                    assert!(end.solved && !end.ready && !end.can_turn(first));
                    assert_eq!(end.lit, end.buoys);
                    let ghost = g.ghost().unwrap();
                    assert!(ghost.compatible(&g));
                    assert_eq!(ghost.hits_at(6), best);
                    assert!(ghost.hits_at(g.tick - 1) < end.total);
                    assert_eq!(ghost.hits_at(g.tick), end.total);
                    let [x, _, z] = ghost.pose(g.tick as f32).unwrap();
                    let axis = |v: usize| (v as f32 + 0.5 - end.size as f32 * 0.5) * FLOOR_CELL;
                    assert!((x - axis(end.ship as usize % end.size)).abs() < 0.01);
                    assert!((z - axis(end.ship as usize / end.size)).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn a_shortcut_to_the_ship_switches_off_the_buoys_without_finishing() {
        for rookie in [true, false] {
            for seed in 0..12 {
                let mut ctx = context(rookie, 2, seed);
                let b = Beacon::new(ctx);
                let mut r = Runner::new(PLAYER, ctx);
                let mut solution = r.clone();
                solution.beacon.flipped = b.initial ^ b.solution;
                let mirrors: Vec<_> = b
                    .state(&solution, ctx)
                    .path
                    .into_iter()
                    .filter(|&i| b.mirrors & bit(i) != 0)
                    .collect();
                let fork = mirrors[1];
                let last = *mirrors.last().unwrap();
                // Prepare every mirror except the last, leaving the first
                // turn until the end so we cannot finish during setup.
                for &i in mirrors.iter().rev() {
                    let desired = b.solution ^ bit(last);
                    if (b.initial ^ desired) & bit(i) != 0 {
                        ctx.tick += 1;
                        b.step(ctx, &mut r, turn(i));
                    }
                }
                let lit = b.state(&r, ctx);
                assert!(lit.ready && lit.lit == b.buoys);
                assert_eq!(lit.target, Some(last));
                ctx.tick += 1;
                b.step(ctx, &mut r, turn(fork));
                let shortcut = b.state(&r, ctx);
                assert_eq!(shortcut.path.last(), Some(&b.ship));
                assert_eq!(
                    (shortcut.lit, shortcut.feedback, shortcut.target),
                    (0, -1, Some(fork))
                );
                assert!(!shortcut.solved && r.active());
                assert_eq!(r.points(), lit.score);
                for i in [fork, last] {
                    ctx.tick += 1;
                    b.step(ctx, &mut r, turn(i));
                }
                assert!(r.finished && b.state(&r, ctx).solved);
            }
        }
    }

    #[test]
    fn rivals_turn_their_own_mirrors_and_an_idle_player_gets_no_light() {
        for rookie in [true, false] {
            for variant in 0..3 {
                for seed in 0..8 {
                    let mut ctx = context(rookie, variant, seed);
                    let b = Beacon::new(ctx);
                    let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
                    let start = b.state(&runners[0], ctx);
                    for tick in 1..=ctx.choose(65, 55) * HZ {
                        ctx.tick = tick;
                        for r in &mut runners {
                            b.step(ctx, r, Input::default());
                        }
                        if runners[1..].iter().all(|r| r.finished) {
                            break;
                        }
                    }
                    assert_eq!(b.state(&runners[0], ctx), start);
                    for rival in &runners[1..] {
                        assert!(rival.finished && b.state(rival, ctx).solved);
                        assert_eq!(rival.points(), start.total);
                        assert!(rival.finish_tick.unwrap() > 2 * HZ);
                    }
                }
            }
        }
    }
}
