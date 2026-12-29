//! The bee may revisit a planted cell to undo everything after it. A
//! recommendation depends only on the visible rocks and the current trail.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailState {
    pub size: usize,
    /// First count entries, including the starting flower, in visit order.
    pub path: [u8; 25],
    pub count: usize,
    pub total: usize,
    pub rocks: u32,
    /// Either a free step or a flower at which to resume a viable route.
    pub target: Option<u8>,
    pub feedback: i8,
    pub ready: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) best: usize,
    path: [u8; 25],
    count: usize,
    used: u32,
    target: Option<u8>,
    feedback: i8,
    flash: u32,
    thinking: u32,
    decisions: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Trail {
    size: usize,
    free: u32,
    total: usize,
    adjacent: [u32; 25],
}

fn transform(size: usize, cell: usize, symmetry: u64) -> u8 {
    let (mut x, mut y) = (cell % size, cell / size);
    if symmetry & 4 != 0 {
        x = size - 1 - x;
    }
    for _ in 0..(symmetry & 3) {
        (x, y) = (size - 1 - y, x);
    }
    (y * size + x) as u8
}

fn bit(i: u8) -> u32 {
    1 << i
}

impl TrailState {
    fn preview(&self) -> Motion {
        Motion {
            path: self.path,
            count: self.count,
            used: self.path[..self.count]
                .iter()
                .fold(0, |used, &i| used | bit(i)),
            ..Motion::default()
        }
    }

    /// A blocked first drag must not start the timer.
    pub fn can_visit(&self, i: u8) -> bool {
        self.ready && self.preview().visit(self.size, !self.rocks, i)
    }

    /// A drag may turn back one flower at a time. Replay pending samples
    /// first so the same stroke works above and below the simulation rate.
    /// Empty cells, including blocked steps, still get normal feedback.
    pub fn can_drag(&self, queued: impl IntoIterator<Item = u8>, i: u8) -> bool {
        if !self.ready || i as usize >= self.size * self.size {
            return false;
        }
        let mut m = self.preview();
        for cell in queued {
            m.visit(self.size, !self.rocks, cell);
            if m.count == self.total {
                return false;
            }
        }
        m.used & bit(i) == 0 || (m.count > 1 && m.path[m.count - 2] == i)
    }
}

fn pop(mask: &mut u32) -> u8 {
    let i = mask.trailing_zeros() as u8;
    *mask &= *mask - 1;
    i
}

impl Trail {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let size = ctx.choose(4, 5);
        let blocked: &[usize] = match (ctx.rookie, ctx.variant) {
            (true, 0) => &[14, 15],
            (true, 1) => &[4, 5, 11],
            (true, _) => &[5, 9],
            (false, 0) => &[22, 23, 24],
            (false, 1) => &[5, 6, 7, 18],
            (false, _) => &[12],
        };
        let symmetry = mix(ctx.seed, 1320);
        let start = transform(size, 0, symmetry);
        let mut free = (1 << (size * size)) - 1;
        for &i in blocked {
            free &= !bit(transform(size, i, symmetry));
        }
        let mut adjacent = [0; 25];
        for (i, mask) in adjacent.iter_mut().take(size * size).enumerate() {
            let (x, y) = (i % size, i / size);
            if x > 0 {
                *mask |= 1 << (i - 1);
            }
            if x + 1 < size {
                *mask |= 1 << (i + 1);
            }
            if y > 0 {
                *mask |= 1 << (i - size);
            }
            if y + 1 < size {
                *mask |= 1 << (i + size);
            }
            *mask &= free;
        }
        let board = Self {
            size,
            free,
            total: free.count_ones() as usize,
            adjacent,
        };
        let mut initial = Motion {
            count: 1,
            best: 1,
            used: bit(start),
            ..Motion::default()
        };
        initial.path[0] = start;
        initial.target = board.suggest(&initial);
        for r in runners {
            r.trail = initial.clone();
            board.place(r);
        }
        board
    }

    fn coord(&self, i: usize) -> f32 {
        (i as f32 + 0.5 - self.size as f32 * 0.5) * FLOOR_CELL
    }

    fn place(&self, r: &mut Runner) {
        let head = r.trail.path[r.trail.count - 1] as usize;
        r.x = self.coord(head % self.size);
        r.z = self.coord(head / self.size);
        r.y = 0.55;
        r.s = r.trail.count as f32;
    }

    /// Search only unvisited cells. Apart from the current end there
    /// can be at most one remaining cell with a single incident edge.
    fn next(&self, head: u8, left: u32) -> Option<u8> {
        let mut options = self.adjacent[head as usize] & left;
        if options == 0 {
            return None;
        }
        let mut nodes = left;
        let mut endpoint = false;
        while nodes != 0 {
            let i = pop(&mut nodes);
            let degree = (self.adjacent[i as usize] & (left | bit(head))).count_ones();
            if degree == 0 || (degree == 1 && endpoint) {
                return None;
            }
            endpoint |= degree == 1;
        }
        while options != 0 {
            let i = pop(&mut options);
            let rest = left ^ bit(i);
            if rest == 0 || self.next(i, rest).is_some() {
                return Some(i);
            }
        }
        None
    }

    fn suggest(&self, m: &Motion) -> Option<u8> {
        let mut left = self.free & !m.used;
        if left == 0 {
            return None;
        }
        for position in (0..m.count).rev() {
            let head = m.path[position];
            if let Some(step) = self.next(head, left) {
                return Some(if position + 1 == m.count { step } else { head });
            }
            left |= bit(head);
        }
        None
    }

    pub fn state(&self, _ctx: Context, r: &Runner) -> TrailState {
        let m = &r.trail;
        TrailState {
            size: self.size,
            path: m.path,
            count: m.count,
            total: self.total,
            rocks: ((1 << (self.size * self.size)) - 1) ^ self.free,
            target: if r.active() { m.target } else { None },
            feedback: m.feedback,
            ready: r.active(),
        }
    }

    fn bot(&self, ctx: Context, r: &Runner) -> Option<u8> {
        let m = &r.trail;
        let delay = r.brain.reaction
            + ctx.choose(10, 9)
            + ((1. - r.brain.skill) * ctx.choose(16., 10.)) as u32;
        if m.thinking < delay {
            return None;
        }
        let target = m.target?;
        if r.brain.wrong(m.decisions + 1400) {
            let head = m.path[m.count - 1];
            let mut alternatives = self.adjacent[head as usize] & !m.used & !bit(target);
            if alternatives != 0 {
                return Some(pop(&mut alternatives));
            }
        }
        Some(target)
    }

    fn visit(&self, m: &mut Motion, i: u8) -> bool {
        m.visit(self.size, self.free, i)
    }
}

impl Motion {
    fn visit(&mut self, size: usize, free: u32, i: u8) -> bool {
        if self.count == 0
            || self.path[self.count - 1] == i
            || i as usize >= size * size
            || free & bit(i) == 0
        {
            return false;
        }
        if self.used & bit(i) != 0 {
            while self.path[self.count - 1] != i {
                self.count -= 1;
                self.used &= !bit(self.path[self.count]);
                self.path[self.count] = 0;
            }
            return true;
        }
        let head = self.path[self.count - 1] as usize;
        let dest = i as usize;
        let stride = if head / size == dest / size {
            1
        } else if head % size == dest % size {
            size
        } else {
            return false;
        };
        // Stage the whole segment. A blocked drag never leaves a partial
        // move in the visible path, even across several skipped input frames.
        let mut cursor = head;
        let mut end = self.count;
        let mut used = self.used;
        let mut path = self.path;
        while cursor != dest {
            if dest > head {
                cursor += stride;
            } else {
                cursor -= stride;
            }
            let slot = bit(cursor as u8);
            if (free & !used) & slot == 0 {
                return false;
            }
            path[end] = cursor as u8;
            used |= slot;
            end += 1;
        }
        self.path = path;
        self.count = end;
        self.used = used;
        self.best = self.best.max(self.count);
        true
    }
}

impl Trail {
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let m = &mut r.trail;
        m.flash = m.flash.saturating_sub(1);
        if m.flash == 0 {
            m.feedback = 0;
        }
        m.thinking = m.thinking.saturating_add(1);
        let Some(i) = (if r.player() {
            input.tile
        } else {
            self.bot(ctx, r)
        }) else {
            return;
        };
        let m = &mut r.trail;
        if m.path[m.count - 1] == i {
            return;
        }
        m.thinking = 0;
        m.decisions += 1;
        if !self.visit(m, i) {
            m.feedback = -1;
            m.flash = 16;
            return;
        }
        m.feedback = 1;
        m.flash = 8;
        m.target = self.suggest(m);
        self.place(r);
        if r.trail.count == self.total {
            r.finish(ctx.tick, 1.);
        }
    }

    pub fn parts(&self, _ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        for i in 0..self.size * self.size {
            let kind = if self.free & (1 << i) == 0 {
                PartKind::Wall
            } else if r.trail.used & (1 << i) != 0 {
                PartKind::Safe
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
        let m = &r.trail;
        if ctx.help && m.target.is_some_and(|i| m.used & bit(i) != 0) {
            "Вернись к метке"
        } else if m.feedback < 0 {
            "Веди по прямой"
        } else {
            "Посади все цветы"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn original(variant: u8) -> (Trail, Motion) {
        let seed = (0..).find(|&n| mix(n, 1320) & 7 == 0).unwrap();
        let ctx = Context {
            seed,
            rookie: true,
            variant,
            tick: 0,
            free: true,
            help: false,
        };
        let mut r = Runner::new(PLAYER, ctx);
        let board = Trail::new(ctx, std::slice::from_mut(&mut r));
        assert_eq!(r.trail.path[0], 0);
        (board, r.trail)
    }

    #[test]
    fn straight_segments_fill_skipped_cells_and_a_block_cancels_the_whole_move() {
        let (board, mut m) = original(0);
        assert!(board.visit(&mut m, 3));
        assert_eq!(&m.path[..m.count], &[0, 1, 2, 3]);
        assert!(!board.visit(&mut m, 4)); // no wrapping between rows
        assert!(board.visit(&mut m, 7));
        assert!(board.visit(&mut m, 1)); // any flower can roll back the tail
        assert_eq!((m.count, m.best, m.used), (2, 5, 3));
        assert!(board.visit(&mut m, 5));
        assert!(board.visit(&mut m, 6));
        assert!(board.visit(&mut m, 2));
        let before = (m.path, m.count, m.used);
        for invalid in [10, 12, 15, 255] {
            assert!(!board.visit(&mut m, invalid));
            assert_eq!((m.path, m.count, m.used), before);
        }
        let (board, mut m) = original(1);
        assert!(!board.visit(&mut m, 12));
        assert_eq!(m.count, 1);
    }

    fn tap(g: &mut Session, i: u8) {
        g.step(Input {
            tile: Some(i),
            ..Input::default()
        });
    }

    #[test]
    fn first_move_prediction_matches_every_destination_even_across_rocks() {
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for variant in 0..3 {
                for seed in 0..12 {
                    let g = Session::training(ArenaId::FlowerTrail, level, seed, variant);
                    let s = g.trail_state().unwrap();
                    for i in 0..=(s.size * s.size) as u8 {
                        let mut trial = g.clone();
                        tap(&mut trial, i);
                        assert_eq!(s.can_visit(i), trial.trail_state().unwrap().count > 1);
                    }
                }
            }
        }
    }

    #[test]
    fn pending_drag_replays_skipped_flowers_and_preserves_long_paths() {
        let (board, m) = original(0);
        let s = TrailState {
            size: board.size,
            path: m.path,
            total: board.total,
            count: m.count,
            rocks: !board.free,
            target: m.target,
            ready: true,
            feedback: 0,
        };
        assert!(s.can_drag([1], 0));
        assert!(s.can_drag([3], 2));
        assert!(!s.can_drag([3], 0));
        assert!(s.can_drag([3, 2, 1], 0));
        assert!(!s.can_drag([3, 7, 14], 1));
        assert!(s.can_drag([3, 7, 14], 3));
        assert!(!s.can_drag([], 255));
    }

    #[test]
    fn hints_recover_from_detours_with_at_most_one_rewind() {
        let mut rewinds = 0;
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for variant in 0..3 {
                for seed in 0..64 {
                    let mut g = Session::training(ArenaId::FlowerTrail, level, seed, variant);
                    g.set_assistance(seed % 2 == 1);
                    let first = g.trail_state().unwrap();
                    tap(&mut g, first.path[0]);
                    assert_eq!(g.trail_state().unwrap(), first);
                    for step in 0..7 {
                        let s = g.trail_state().unwrap();
                        let head = s.path[s.count - 1] as usize;
                        let next = (0..(s.size * s.size) as u8)
                            .filter(|&i| {
                                let k = i as usize;
                                let d = (k % s.size).abs_diff(head % s.size)
                                    + (k / s.size).abs_diff(head / s.size);
                                d == 1 && s.rocks & bit(i) == 0 && !s.path[..s.count].contains(&i)
                            })
                            .min_by_key(|&i| mix(seed, step * 25 + u64::from(i)));
                        let Some(i) = next else {
                            break;
                        };
                        tap(&mut g, i);
                    }
                    let mut undone = false;
                    for _ in 0..=first.total {
                        let s = g.trail_state().unwrap();
                        if !s.ready {
                            break;
                        }
                        let i = s.target.unwrap();
                        let rewind = s.path[..s.count].contains(&i);
                        tap(&mut g, i);
                        let now = g.trail_state().unwrap();
                        if rewind {
                            assert!(!undone && now.count < s.count);
                            undone = true;
                            rewinds += 1;
                        } else {
                            assert_eq!(now.count, s.count + 1);
                        }
                    }
                    assert_eq!(g.outcome, RoundOutcome::Completed);
                    let end = g.trail_state().unwrap();
                    let mask = end.path[..end.count]
                        .iter()
                        .fold(0, |bits, &i| bits | bit(i));
                    assert_eq!(mask.count_ones() as usize, end.total);
                    assert_eq!(mask & end.rocks, 0);
                    assert_eq!(g.ghost().unwrap().hits_at(g.tick), end.total);
                }
            }
        }
        assert!(rewinds > 0);
    }
}
