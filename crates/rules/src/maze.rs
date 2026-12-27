use super::*;
use std::collections::VecDeque;
const CELL: f32 = 2.;
const WALL: f32 = 0.16;
const SPEED: f32 = 3.4;
#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    goal: usize,
    turns: u32,
}
#[derive(Clone, Debug)]
pub(super) struct Maze {
    n: usize,
    links: Vec<[bool; 4]>,
    exits: Vec<usize>,
    from_start: Vec<usize>,
    to_exit: Vec<usize>,
    walls: Vec<Part>,
}

fn bfs(links: &[[bool; 4]], n: usize, roots: &[usize]) -> Vec<usize> {
    let mut dist = vec![usize::MAX; n * n];
    let mut queue = VecDeque::from(roots.to_vec());
    for &id in roots {
        dist[id] = 0;
    }
    while let Some(id) = queue.pop_front() {
        for adj in neighbors(links, n, id) {
            if dist[adj] == usize::MAX {
                dist[adj] = dist[id] + 1;
                queue.push_back(adj);
            }
        }
    }
    dist
}
fn neighbors(links: &[[bool; 4]], n: usize, id: usize) -> impl Iterator<Item = usize> + '_ {
    [id + 1, id + n, id.wrapping_sub(1), id.wrapping_sub(n)]
        .into_iter()
        .enumerate()
        .filter_map(move |(i, next)| links[id][i].then_some(next))
}
fn connect(links: &mut [[bool; 4]], a: usize, b: usize) {
    let low = a.min(b);
    let high = a.max(b);
    let dir = usize::from(high != low + 1);
    links[low][dir] = true;
    links[high][dir + 2] = true;
}

impl Maze {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let n = ctx.choose(7_usize, 11);
        let start = n / 2;
        let mut links = vec![[false; 4]; n * n];
        let mut id = start;
        let mut exits = Vec::new();
        // Carve a bounded guaranteed route, then attach branches and cycles.
        for row in 0..n - 1 {
            if row % 2 == 0 || ctx.variant == 1 {
                let left = mix(ctx.seed, row as u64) % 2 == 0;
                let next = if id % n == n - 1 || (left && !id.is_multiple_of(n)) {
                    id - 1
                } else {
                    id + 1
                };
                connect(&mut links, id, next);
                id = next;
            }
            connect(&mut links, id, id + n);
            id += n;
        }
        exits.push(id);
        if ctx.variant == 2 {
            let second = (n - 1) * n + if id % n < n / 2 { n - 1 } else { 0 };
            for i in id.min(second)..id.max(second) {
                connect(&mut links, i, i + 1);
            }
            exits.push(second);
        }
        let ring = |i: usize| (i % n).min(n - 1 - i % n).min(i / n).min(n - 1 - i / n);
        let mut edges = Vec::new();
        for i in 0..n * n {
            for offset in [1, n] {
                let j = i + offset;
                if j >= n * n || (offset == 1 && i % n == n - 1) {
                    continue;
                }
                let key = mix(ctx.seed, 200 + i as u64 * 2 + u64::from(offset == 1));
                let ring_penalty = u8::from(ctx.variant == 1 && ring(i) != ring(j));
                edges.push((ring_penalty, key, i, j));
            }
        }
        edges.sort_unstable();
        let mut group: Vec<usize> = (0..n * n).collect();
        let join = |group: &mut [usize], i: usize, j: usize| {
            let (a, b) = (group[i], group[j]);
            if a != b {
                for entry in group {
                    if *entry == b {
                        *entry = a;
                    }
                }
            }
        };
        for i in 0..n * n {
            for j in neighbors(&links, n, i) {
                join(&mut group, i, j);
            }
        }
        for (_, key, i, j) in edges {
            if group[i] != group[j] || key % 9 == 0 {
                join(&mut group, i, j);
                connect(&mut links, i, j);
            }
        }
        let from_start = bfs(&links, n, &[start]);
        let to_exit = bfs(&links, n, &exits);
        assert!(to_exit[start] as f32 * CELL / SPEED + 2. < ctx.choose(60., 50.));
        let mut maze = Self {
            n,
            links,
            exits,
            from_start,
            to_exit,
            walls: Vec::new(),
        };
        for id in 0..n * n {
            let (x, s) = maze.point(id);
            for dir in 0..4 {
                if maze.links[id][dir]
                    || (dir == 2 && !id.is_multiple_of(n))
                    || (dir == 3 && id >= n)
                    || (dir == 1 && maze.exits.contains(&id))
                {
                    continue;
                }
                let axis = dir % 2;
                let sign = if dir < 2 { 1. } else { -1. };
                let mut size = [CELL + WALL, 1.25, CELL + WALL];
                size[axis * 2] = WALL;
                let mut center = [x, 0.625, -s];
                center[axis * 2] += if axis == 0 { sign } else { -sign };
                maze.walls.push(Part::new(PartKind::MazeWall, center, size));
            }
        }
        for r in runners {
            r.maze.goal = start;
        }
        maze
    }
    fn point(&self, id: usize) -> (f32, f32) {
        (
            (id % self.n) as f32 * CELL - (self.n / 2) as f32 * CELL,
            (id / self.n) as f32 * CELL,
        )
    }
    fn index(&self, x: f32, s: f32) -> usize {
        let clamp = |a: f32| (a.round() as usize).min(self.n - 1);
        clamp(x / CELL + (self.n / 2) as f32) + clamp(s / CELL) * self.n
    }
    fn best(&self, id: usize) -> usize {
        if self.to_exit[id] == 0 {
            return id;
        }
        neighbors(&self.links, self.n, id)
            .min_by_key(|&i| self.to_exit[i])
            .unwrap()
    }
    fn wave(&self, ctx: Context) -> f32 {
        let wait = ctx.choose(6, 4) * HZ;
        if ctx.tick < wait {
            return -1.;
        }
        (ctx.tick - wait) as f32 * DT * SPEED * ctx.choose(0.45, 0.65)
    }
    fn movement(&self, ctx: Context, r: &mut Runner, input: Input) -> (f32, f32) {
        if r.player() {
            let (x, y) = stick(input);
            return (x * SPEED * DT, y * SPEED * DT);
        }
        if ctx.tick <= r.brain.reaction {
            return (0., 0.);
        }
        let target = self.point(r.maze.goal);
        if (target.0 - r.x).abs() + (target.1 - r.s).abs() < 0.001 {
            let id = r.maze.goal;
            let mut next = self.best(id);
            if r.brain.wrong(r.maze.turns) && self.to_exit[id] > 0 {
                next = neighbors(&self.links, self.n, id)
                    .find(|&i| i != next)
                    .unwrap_or(next);
            }
            r.maze.goal = next;
            r.maze.turns += 1;
        }
        let (x, s) = self.point(r.maze.goal);
        let speed = SPEED * DT * (0.76 + 0.23 * r.brain.skill);
        (
            (x - r.x).clamp(-speed, speed),
            (s - r.s).clamp(-speed, speed),
        )
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        let (dx, ds) = self.movement(ctx, r, input);
        let (mut x, mut s) = (r.x + dx, r.s + ds);
        if r.player() {
            for w in &self.walls {
                let [cx, _, cz] = w.center;
                let half_x = w.size[0] / 2. + AXIS_RADIUS;
                let half_s = w.size[2] / 2. + AXIS_RADIUS;
                if (r.s + cz).abs() < half_s - 0.00001 && (x - cx).abs() < half_x {
                    x = cx + (r.x - cx).signum() * half_x;
                }
            }
            for w in &self.walls {
                let [cx, _, cz] = w.center;
                let half_x = w.size[0] / 2. + AXIS_RADIUS;
                let half_s = w.size[2] / 2. + AXIS_RADIUS;
                if (x - cx).abs() < half_x - 0.00001 && (s + cz).abs() < half_s {
                    s = -cz + (r.s + cz).signum() * half_s;
                }
            }
        }
        let before = r.s;
        r.d = x;
        r.s = s;
        r.line_pose();
        let id = self.index(x, s);
        let line = (self.n - 1) as f32 * CELL;
        if self.exits.contains(&id) && s >= line - 0.0001 {
            if s > before {
                r.crossing(ctx.tick, before, line.min(s));
            } else {
                r.finish(ctx.tick, 1.);
            }
            return;
        }
        let wave = self.wave(ctx);
        if wave < 0. {
            return;
        }
        let (cx, cs) = self.point(id);
        let distance = neighbors(&self.links, self.n, id)
            .chain([id])
            .map(|next| {
                let (nx, ns) = self.point(next);
                let (dx, ds) = (nx - cx, ns - cs);
                let along = ((x - cx) * dx + (s - cs) * ds) / CELL;
                self.from_start[next] as f32 * CELL
                    + if id == next {
                        (x - cx).hypot(s - cs)
                    } else {
                        CELL - along
                    }
            })
            .fold(f32::INFINITY, f32::min);
        if distance <= wave {
            if r.shield() {
                let mut safe = id;
                while self.to_exit[safe] > 1 && self.from_start[safe] as f32 * CELL < wave + 0.75 {
                    safe = self.best(safe);
                }
                if self.from_start[safe] as f32 * CELL > wave {
                    (r.d, r.s) = self.point(safe);
                    r.line_pose();
                    r.maze.goal = safe;
                    return;
                }
            }
            r.lose(ctx.tick, LossReason::Wave);
        }
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let id = self.index(r.x, r.s);
        let (x, s) = if ctx.rookie || ctx.help {
            self.point(self.best(id))
        } else {
            self.point(
                *self
                    .exits
                    .iter()
                    .min_by_key(|&&idx| (self.point(idx).0 - r.x).abs() as usize)
                    .unwrap(),
            )
        };
        if (x - r.x).abs() > (s - r.s).abs() {
            if x < r.x {
                "Выход слева"
            } else {
                "Выход справа"
            }
        } else if s < r.s {
            "Выход позади"
        } else {
            "Выход впереди"
        }
        .into()
    }
    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let size = self.n as f32 * CELL;
        out.push(Part::floor(0., -(size - CELL) / 2., size, size));
        out.extend_from_slice(&self.walls);
        for &exit in &self.exits {
            let (x, s) = self.point(exit);
            out.push(Part::new(
                PartKind::Finish,
                [x, 0.02, -s],
                [CELL - WALL, 0.05, 0.4],
            ));
        }
        let wave = self.wave(ctx);
        for (id, &steps) in self.from_start.iter().enumerate() {
            let d = steps as f32 * CELL;
            if d > wave {
                continue;
            }
            let (x, s) = self.point(id);
            out.push(Part::new(
                PartKind::Wave,
                [x, 0.06, -s],
                [CELL - WALL, 0.11, CELL - WALL],
            ));
        }
        if ctx.rookie || ctx.help {
            let mut id = self.index(r.x, r.s);
            for _ in 0..3 {
                if self.to_exit[id] == 0 {
                    break;
                }
                id = self.best(id);
                let (x, s) = self.point(id);
                out.push(Part::new(PartKind::Guide, [x, 0.1, -s], [0.55, 0.15, 0.55]));
            }
        }
    }
}
