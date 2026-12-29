use super::*;
use std::collections::VecDeque;
const CELL: f32 = 2.;
const WALL: f32 = 0.16;
const SPEED: f32 = 3.4;
#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    goal: usize,
    turns: u32,
    velocity: (f32, f32),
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
            r.maze = Motion {
                goal: start,
                ..Motion::default()
            };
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
    // Crossing a cell boundary does not mean the runner has cleared the
    // corner post yet. Keep pointing down the old corridor until the entire
    // capsule fits between the side walls of the next one.
    fn align(&self, id: usize, r: &Runner) -> Option<(f32, f32)> {
        if self.to_exit[id] == 0 {
            return None;
        }
        let (x, s) = self.point(id);
        let (next_x, _) = self.point(self.best(id));
        let clearance = (CELL - WALL) * 0.5 - AXIS_RADIUS - SPEED * DT;
        if next_x != x && (s - r.s).abs() > clearance {
            Some((r.x, s))
        } else if next_x == x && (x - r.x).abs() > clearance {
            Some((x, r.s))
        } else {
            None
        }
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
            return steer(&mut r.maze.velocity, input, SPEED);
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
    fn slide(&self, x: &mut f32, s: &mut f32, velocity: &mut (f32, f32)) {
        // A step is shorter than the runner radius. The centre stays outside
        // the wall, so the nearest point gives a well-defined face or corner
        // normal. Resolve the deepest overlap first to avoid catching on seams.
        // Only two perpendicular faces can constrain a runner in this grid.
        for _ in 0..2 {
            let mut closest = AXIS_RADIUS * AXIS_RADIUS;
            let mut normal = None;
            for w in &self.walls {
                let [cx, _, cz] = w.center;
                let (hx, hs) = (w.size[0] * 0.5, w.size[2] * 0.5);
                let (dx, ds) = (*x - cx, *s + cz);
                if dx.abs() >= hx + AXIS_RADIUS || ds.abs() >= hs + AXIS_RADIUS {
                    continue;
                }
                let nx = dx - dx.clamp(-hx, hx);
                let ns = ds - ds.clamp(-hs, hs);
                let dist2 = nx * nx + ns * ns;
                if dist2 < closest && dist2 > 0. {
                    closest = dist2;
                    normal = Some((nx, ns));
                }
            }
            let Some((nx, ns)) = normal else { break };
            let dist = closest.sqrt();
            let (nx, ns) = (nx / dist, ns / dist);
            *x += nx * (AXIS_RADIUS - dist);
            *s += ns * (AXIS_RADIUS - dist);
            let inward = velocity.0 * nx + velocity.1 * ns;
            if inward < 0. {
                velocity.0 -= inward * nx;
                velocity.1 -= inward * ns;
            }
        }
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        let (dx, ds) = self.movement(ctx, r, input);
        let (mut x, mut s) = (r.x + dx, r.s + ds);
        if r.player() {
            self.slide(&mut x, &mut s, &mut r.maze.velocity);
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
                    r.maze.velocity = (0., 0.);
                    return;
                }
            }
            r.lose(ctx.tick, LossReason::Wave);
        }
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let id = self.index(r.x, r.s);
        // The whole width of the finish strip counts. Aiming for its
        // centre can alternate left and right just short of the line.
        if self.to_exit[id] == 0 {
            return "Выход впереди".into();
        }
        let (x, s) = if ctx.rookie || ctx.help {
            self.align(id, r)
                .unwrap_or_else(|| self.point(self.best(id)))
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
            let align = self.align(id, r);
            if let Some((x, s)) = align {
                out.push(Part::new(PartKind::Guide, [x, 0.1, -s], [0.55, 0.15, 0.55]));
            }
            for _ in usize::from(align.is_some())..3 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Context, Maze, Runner) {
        let ctx = Context {
            seed: 17,
            variant: 0,
            rookie: true,
            tick: 1,
            free: false,
            help: false,
        };
        let mut player = Runner::new(PLAYER, ctx);
        let maze = Maze::new(ctx, std::slice::from_mut(&mut player));
        (ctx, maze, player)
    }

    #[test]
    fn steering_is_isotropic_and_brakes_in_two_ticks() {
        for (x, forward) in [(1., 0.), (1., 1.), (-0.6, 0.8)] {
            let input = Input {
                held: true,
                x,
                forward,
                ..Input::default()
            };
            let mut velocity = (0., 0.);
            for tick in 1..=6 {
                let (dx, ds) = steer(&mut velocity, input, SPEED);
                let expected = SPEED * DT * tick.min(4) as f32 / 4.;
                assert!((dx.hypot(ds) - expected).abs() < 1e-6);
            }
            let opposite = Input {
                x: -x,
                forward: -forward,
                ..input
            };
            for _ in 0..2 {
                steer(&mut velocity, opposite, SPEED);
            }
            assert!(velocity.0.hypot(velocity.1) < 1e-6);
            for _ in 0..5 {
                steer(&mut velocity, opposite, SPEED);
            }
            assert_eq!(velocity, stick(opposite));
            for _ in 0..2 {
                steer(&mut velocity, Input::default(), SPEED);
            }
            assert_eq!(velocity, (0., 0.));
        }
    }

    #[test]
    fn sliding_across_wall_seams_and_rounding_an_exposed_tip() {
        let (_, mut maze, _) = setup();
        maze.walls = vec![
            Part::new(PartKind::MazeWall, [0., 0., 0.], [WALL, 1., CELL + WALL]),
            Part::new(PartKind::MazeWall, [0., 0., -CELL], [WALL, 1., CELL + WALL]),
        ];
        let edge = WALL * 0.5;
        let (mut x, mut s) = (-edge - AXIS_RADIUS, 0.);
        let mut velocity = (0., 0.);
        for _ in 0..105 {
            let previous = s;
            let input = Input {
                held: true,
                x: 0.6,
                forward: 0.8,
                ..Input::default()
            };
            let (dx, ds) = steer(&mut velocity, input, SPEED);
            x += dx;
            s += ds;
            maze.slide(&mut x, &mut s, &mut velocity);
            assert!(s > previous);
            for wall in &maze.walls {
                let a = (x.abs() - edge).max(0.);
                let b = ((s + wall.center[2]).abs() - wall.size[2] * 0.5).max(0.);
                assert!(a.hypot(b) >= AXIS_RADIUS - 1e-6);
            }
            if s <= 3. + edge {
                assert!((x + edge + AXIS_RADIUS).abs() < 1e-6);
                assert!(velocity.0.abs() < 1e-6);
            }
        }
        assert!(x > 0. && s > 3. + edge + AXIS_RADIUS);
    }

    #[test]
    fn wave_rescue_cancels_the_previous_direction() {
        let (mut ctx, maze, mut player) = setup();
        ctx.tick = 6 * HZ + 10;
        player.maze.velocity = (1., 0.);
        maze.step(ctx, &mut player, Input::default());
        assert!(player.active() && player.shields == 0);
        let safe = (player.x, player.s);
        assert_ne!(safe, (0., 0.));
        ctx.tick += 1;
        maze.step(ctx, &mut player, Input::default());
        assert_eq!(safe, (player.x, player.s));
        assert_eq!(player.maze.velocity, (0., 0.));
    }

    #[test]
    fn following_cardinal_hints_clears_corners_and_the_finish_strip() {
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for variant in 0..3 {
                for seed in 0..100 {
                    let mut run = Session::training(ArenaId::ChaseMaze, level, seed, variant);
                    run.set_timer(true);
                    run.set_assistance(level == Difficulty::Pro);
                    run.runners[0].shields = 0;
                    while run.outcome == RoundOutcome::Running {
                        let (x, forward) = match run.hint().as_str() {
                            "Выход впереди" => (0., 1.),
                            "Выход позади" => (0., -1.),
                            "Выход слева" => (-1., 0.),
                            "Выход справа" => (1., 0.),
                            other => panic!("Unexpected direction {other}"),
                        };
                        run.step(Input {
                            x,
                            forward,
                            held: true,
                            ..Input::default()
                        });
                    }
                    assert_eq!(
                        run.outcome,
                        RoundOutcome::Completed,
                        "{level:?} {variant} {seed}"
                    );
                }
            }
        }
    }
}
