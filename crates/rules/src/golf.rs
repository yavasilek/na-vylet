//! Roll to a point with constant deceleration. The aiming line, practice
//! helper and simulation use the same swept contacts, including rail ends.
use super::*;

type Vec2 = [f32; 2];
type Wall = [f32; 4];
const RADIUS: f32 = 0.20;
pub(super) const EDGE: f32 = 4. - RADIUS;
const FRICTION: f32 = 12.;
const BOUNCE: f32 = 0.68;
const SINK: u32 = 9;
const REST: u32 = 28;

fn cup_radius(ctx: Context) -> f32 {
    if ctx.help { 0.60 } else { 0.47 }
}

fn add(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn scale(a: Vec2, k: f32) -> Vec2 {
    [a[0] * k, a[1] * k]
}
fn dot(a: Vec2, b: Vec2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn length(a: Vec2) -> f32 {
    dot(a, a).sqrt()
}

// First contact between a moving point and a circle. Ignore a tangent and
// contacts facing away from the movement, including a shot away from a rail.
fn circle(p: Vec2, d: Vec2, center: Vec2, radius: f32) -> Option<f32> {
    let rel = sub(center, p);
    let forward = dot(rel, d);
    if forward <= 0. {
        return None;
    }
    let dd = dot(d, d);
    let cross = rel[0] * d[1] - rel[1] * d[0];
    let disc = radius * radius * dd - cross * cross;
    if disc <= 0. {
        return None;
    }
    let t = (forward - disc.sqrt()) / dd;
    (t <= 1.).then_some(t.max(0.))
}

#[derive(Clone, Copy)]
struct Hit {
    t: f32,
    normal: Vec2,
}

fn contact(p: Vec2, d: Vec2, walls: &[Wall], radius: f32) -> Option<Hit> {
    let mut first = None;
    let mut record = |t: f32, normal| {
        if (0. ..=1.).contains(&t) && first.is_none_or(|h: Hit| t < h.t) {
            first = Some(Hit { t, normal });
        }
    };
    for a in 0..2 {
        if d[a] == 0. {
            continue;
        }
        let sign = d[a].signum();
        let mut normal = [0.; 2];
        normal[a] = -sign;
        record((sign * EDGE - p[a]) / d[a], normal);
        for w in walls {
            let face = w[a] - sign * (w[a + 2] * 0.5 + radius);
            let t = (face - p[a]) / d[a];
            let b = 1 - a;
            if (p[b] + d[b] * t - w[b]).abs() <= w[b + 2] * 0.5 {
                record(t, normal);
            }
        }
    }
    // The outer two corners are embedded in the boundary. Only the
    // two exposed corners on the free end can touch the ball.
    for &[x, z, width, depth] in walls {
        let tip = x - x.signum() * width * 0.5;
        for side in [-0.5, 0.5] {
            let corner = [tip, z + depth * side];
            if let Some(t) = circle(p, d, corner, radius) {
                let away = sub(add(p, scale(d, t)), corner);
                record(t, scale(away, 1. / length(away).max(1e-6)));
            }
        }
    }
    first
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) completed: usize,
    shots: usize,
    spin: Vec2,
    velocity: Vec2,
    sinking: u32,
    rest: u32,
    thinking: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GolfState {
    pub completed: usize,
    pub total: usize,
    pub ball: Vec2,
    pub cup: Vec2,
    pub radius: f32,
    pub cup_radius: f32,
    /// The first wall_count rectangles are [center_x, center_z, width, depth].
    pub walls: [Wall; 2],
    pub wall_count: usize,
    pub moving: bool,
    pub can_shoot: bool,
    pub shots: usize,
    pub feedback: i8,
    pub target: Option<Vec2>,
    pub spin: Vec2,
}

impl GolfState {
    pub fn clamp_target(&self, raw: Vec2) -> Vec2 {
        if !raw[0].is_finite() || !raw[1].is_finite() {
            return self.ball;
        }
        raw.map(|a| a.clamp(-EDGE, EDGE))
    }

    /// Before a bank shot, draw only the first leg, up to the rail.
    pub fn aim_end(&self, raw: Vec2) -> Vec2 {
        let target = self.clamp_target(raw);
        let d = sub(target, self.ball);
        match contact(self.ball, d, &self.walls[..self.wall_count], RADIUS) {
            Some(hit) => add(self.ball, scale(d, hit.t)),
            None => target,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Hole {
    tee: Vec2,
    cup: Vec2,
    walls: [Wall; 2],
    count: usize,
}

impl Hole {
    fn new(ctx: Context, index: usize) -> Self {
        let key = 1500 + index as u64 * 8;
        let side = if (mix(ctx.seed, 1460) ^ index as u64) & 1 == 0 {
            1.
        } else {
            -1.
        };
        let count = ctx.variant as usize;
        let tee = [-side * (0.4 + unit(ctx.seed, key) * 1.9), 2.94];
        let x = if count == 1 { -side } else { side };
        let cup = [
            x * (0.65 + unit(ctx.seed, key + 1) * 2.09),
            -2.72 - unit(ctx.seed, key + 2) * 0.20,
        ];
        let mut walls = [[0.; 4]; 2];
        for (i, wall) in walls.iter_mut().take(count).enumerate() {
            let sign = if i == 0 { side } else { -side };
            let z = if count == 1 {
                0.
            } else if i == 0 {
                1.1
            } else {
                -1.1
            };
            let width = 5.10 + unit(ctx.seed, key + 3 + i as u64) * 0.26;
            *wall = [-sign * (4. - 0.5 * width), z, width, 0.4];
        }
        Self {
            tee,
            cup,
            walls,
            count,
        }
    }

    fn rails(&self) -> &[Wall] {
        &self.walls[..self.count]
    }

    // The only barriers run horizontally out of alternate sides. On the
    // near side of each barrier, align with the middle of the gap. Inside
    // the gap, roll through to the far side. Try the latest reachable
    // waypoint first so a miss can never force a return to the tee.
    fn guide(&self, p: Vec2) -> Vec2 {
        let clear = |to: Vec2| {
            let d = sub(to, p);
            length(d) > 0.01 && contact(p, d, self.rails(), RADIUS).is_none()
        };
        if clear(self.cup) {
            return self.cup;
        }
        for w in self.rails().iter().rev() {
            for dz in [-0.85, 0.85] {
                let next = [-w[0].signum() * 2.74, w[1] + dz];
                if clear(next) {
                    return next;
                }
            }
        }
        self.cup
    }
}

#[derive(Clone, Debug)]
pub(super) struct Golf {
    holes: [Hole; 3],
    total: usize,
}

fn place(r: &mut Runner, p: Vec2) {
    r.x = p[0];
    r.y = RADIUS;
    r.z = p[1];
}
fn roll(r: &mut Runner, p: Vec2) {
    r.golf.spin[0] += (p[1] - r.z) / RADIUS;
    r.golf.spin[1] -= (p[0] - r.x) / RADIUS;
    place(r, p);
}

impl Golf {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let holes = std::array::from_fn(|i| Hole::new(ctx, i));
        for r in runners {
            place(r, holes[0].tee);
        }
        Self {
            holes,
            total: ctx.choose(2, 3),
        }
    }

    fn current(&self, m: &Motion) -> Hole {
        self.holes[m.completed - usize::from(m.rest > 0)]
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> GolfState {
        let m = &r.golf;
        let hole = self.current(m);
        let moving = m.velocity != [0.; 2] || m.sinking > 0;
        let can_shoot = r.active() && !moving && m.rest == 0;
        let ball = [r.x, r.z];
        GolfState {
            completed: m.completed,
            total: self.total,
            ball,
            cup: hole.cup,
            radius: RADIUS,
            cup_radius: cup_radius(ctx),
            walls: hole.walls,
            wall_count: hole.count,
            moving,
            can_shoot,
            shots: m.shots,
            feedback: i8::from(m.rest > 0),
            target: can_shoot.then(|| hole.guide(ball)),
            spin: m.spin,
        }
    }

    fn bot(ctx: Context, r: &Runner, hole: Hole) -> Option<Vec2> {
        let delay = r.brain.reaction
            + ctx.choose(25, 15)
            + ((1. - r.brain.skill) * ctx.choose(23., 14.)) as u32;
        if r.golf.thinking < delay {
            return None;
        }
        let key = r.golf.shots as u32 + 1500;
        let mut target = hole.guide([r.x, r.z]);
        let error = if r.brain.wrong(key) { 0.84 } else { 0.24 };
        for (i, a) in target.iter_mut().enumerate() {
            let offset = 2. * unit(r.brain.seed, 2 * u64::from(key) + i as u64) - 1.;
            *a = (*a + offset * error).clamp(-EDGE, EDGE);
        }
        Some(target)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let hole = self.current(&r.golf);
        if r.golf.rest > 0 {
            r.golf.rest -= 1;
            if r.golf.rest == 0 {
                place(r, self.holes[r.golf.completed].tee);
                r.golf.spin = [0.; 2];
            }
            return;
        }
        if r.golf.sinking > 0 {
            let p = [r.x, r.z];
            roll(
                r,
                add(p, scale(sub(hole.cup, p), 1. / r.golf.sinking as f32)),
            );
            r.golf.sinking -= 1;
            if r.golf.sinking == 0 {
                r.golf.rest = REST;
                r.golf.completed += 1;
                r.s = r.golf.completed as f32;
                if r.golf.completed == self.total {
                    r.finish(ctx.tick, 1.);
                }
            }
            return;
        }
        if r.golf.velocity == [0.; 2] {
            r.golf.thinking = r.golf.thinking.saturating_add(1);
            let Some(point) = (if r.player() {
                input.tap.then_some([input.x, input.forward])
            } else {
                Self::bot(ctx, r, hole)
            }) else {
                return;
            };
            let delta = sub(point, [r.x, r.z]);
            let distance = length(delta);
            if distance < 0.005 {
                return;
            }
            // v² = 2 a s. This is the speed needed to stop at the tap.
            r.golf.velocity = scale(delta, (2. * FRICTION / distance).sqrt());
            r.golf.shots += 1;
            r.golf.thinking = 0;
        }
        let speed = length(r.golf.velocity);
        let next = (speed - FRICTION * DT).max(0.);
        let mut distance = (speed * speed - next * next) / (2. * FRICTION);
        let mut direction = scale(r.golf.velocity, 1. / speed);
        let mut remaining_speed = next;
        for _ in 0..4 {
            let p = [r.x, r.z];
            let d = scale(direction, distance);
            let hit = contact(p, d, hole.rails(), RADIUS);
            let t = hit.map_or(1., |h| h.t);
            if let Some(entry) = circle(p, d, hole.cup, cup_radius(ctx))
                && entry <= t
            {
                roll(r, add(p, scale(d, entry)));
                r.golf.velocity = [0.; 2];
                r.golf.sinking = SINK;
                return;
            }
            roll(r, add(p, scale(d, t)).map(|a| a.clamp(-EDGE, EDGE)));
            let Some(hit) = hit else {
                break;
            };
            // Start just outside the contact to avoid repeatedly detecting
            // the same approaching face after the velocity is reflected.
            place(
                r,
                add([r.x, r.z], scale(hit.normal, 0.0001)).map(|a| a.clamp(-EDGE, EDGE)),
            );
            direction = sub(
                direction,
                scale(hit.normal, 2. * dot(direction, hit.normal)),
            );
            distance *= (1. - hit.t) * BOUNCE;
            remaining_speed *= BOUNCE;
        }
        r.golf.velocity = scale(direction, remaining_speed);
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let hole = self.current(&r.golf);
        out.push(Part::floor(0., 0., 8., 8.));
        for &[x, z, width, depth] in hole.rails() {
            out.push(Part::new(
                PartKind::Wall,
                [x, 0.24, z],
                [width, 0.48, depth],
            ));
        }
        out.push(Part::new(
            PartKind::Disc,
            [hole.cup[0], 0., hole.cup[1]],
            [2. * cup_radius(ctx), 0.02, 2. * cup_radius(ctx)],
        ));
    }

    pub fn hint(&self, _ctx: Context, r: &Runner) -> String {
        if r.golf.rest > 0 {
            "В лунке!"
        } else if r.golf.velocity != [0.; 2] || r.golf.sinking > 0 {
            "Мяч катится"
        } else {
            "Выбери точку удара"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strike(g: &mut Session, [x, forward]: Vec2) {
        assert!(g.golf_state().unwrap().can_shoot);
        for tick in 0..180 {
            g.step(Input {
                x,
                forward,
                tap: tick == 0,
                ..Input::default()
            });
            let b = g.golf_state().unwrap();
            assert!(b.ball.iter().all(|a| a.abs() <= EDGE));
            for &[cx, cz, w, d] in &b.walls[..b.wall_count] {
                let dx = ((b.ball[0] - cx).abs() - w * 0.5).max(0.);
                let dz = ((b.ball[1] - cz).abs() - d * 0.5).max(0.);
                assert!(dx.hypot(dz) >= RADIUS - 0.0001, "buried at {b:?}");
            }
            if b.can_shoot || g.outcome == RoundOutcome::Completed {
                return;
            }
        }
        panic!("ball did not come to rest");
    }

    fn complete(g: &mut Session) {
        let mut counts = [0; 3];
        while g.outcome == RoundOutcome::Running {
            let b = g.golf_state().unwrap();
            counts[b.completed] += 1;
            assert!(counts[b.completed] <= 1 + 2 * b.wall_count, "stalled {b:?}");
            let target = b.target.unwrap();
            assert_eq!(b.aim_end(target), target, "obstructed {b:?}");
            strike(g, target);
        }
        assert_eq!(g.outcome, RoundOutcome::Completed);
        let b = g.golf_state().unwrap();
        let ghost = g.ghost().unwrap();
        assert_eq!(ghost.hits_at(g.tick), b.total);
        let [x, y, z] = ghost.pose(g.tick as f32).unwrap();
        assert!((y - RADIUS).abs() <= f32::EPSILON);
        assert!(length(sub([x, z], b.cup)) < 0.008);
    }

    #[test]
    fn world_tap_has_correct_stopping_distance_and_ball_rotation() {
        let mut g = Session::training(ArenaId::MiniGolf, Difficulty::Pro, 2, 0);
        let start = g.golf_state().unwrap();
        for [x, forward] in [[f32::NAN, 1.], [5., f32::INFINITY], start.ball] {
            g.step(Input {
                x,
                forward,
                tap: true,
                ..Input::default()
            });
        }
        assert_eq!(g.golf_state().unwrap(), start);
        let target = [2.8, -1.3];
        strike(&mut g, target);
        let end = g.golf_state().unwrap();
        assert!(length(sub(end.ball, target)) < 0.0001);
        let [dx, dz] = sub(target, start.ball);
        assert!(length(sub(end.spin, [dz / RADIUS, -dx / RADIUS])) < 0.001);
        let beyond = add(end.cup, scale(sub(end.cup, end.ball), 0.12));
        strike(&mut g, beyond);
        assert_eq!(g.golf_state().unwrap().completed, 1);
    }

    #[test]
    fn centre_line_hits_a_rail_and_aim_ends_at_the_same_boundary() {
        let mut g = Session::training(ArenaId::MiniGolf, Difficulty::Rookie, 102, 1);
        let b = g.golf_state().unwrap();
        let point = [b.ball[0], -8.];
        assert_eq!(b.clamp_target(point)[1], -EDGE);
        let aim = b.aim_end(point);
        assert!((aim[1] - 0.4).abs() < 1e-5);
        strike(&mut g, point);
        let after = g.golf_state().unwrap();
        assert!(after.ball[1] > 0.5 && after.ball[1] < b.ball[1]);
        assert_eq!(after.shots, 1);
        assert_eq!(after.completed, 0);
        complete(&mut g);
    }

    #[test]
    fn guidance_recovers_from_arbitrary_misses_and_rail_contacts() {
        for seed in 0..32 {
            for v in 0..3 {
                let mut g = Session::training(ArenaId::MiniGolf, Difficulty::Pro, seed, v);
                g.set_assistance(seed % 2 == 0);
                for shot in 0_u64..6 {
                    if g.outcome != RoundOutcome::Running {
                        break;
                    }
                    let coord = |axis: u64| 10. * unit(seed, shot * 2 + axis) - 5.;
                    strike(&mut g, [coord(0), coord(1)]);
                }
                complete(&mut g);
            }
        }
        for seed in [19, 44] {
            let g = Session::training(ArenaId::MiniGolf, Difficulty::Pro, seed, 2);
            let check = |p: Vec2| {
                let mut attempt = g.clone();
                place(&mut attempt.runners[0], p);
                complete(&mut attempt);
            };
            for [x, z, width, depth] in g.golf_state().unwrap().walls {
                let end = x - x.signum() * width * 0.5;
                for side in [-1., 1.] {
                    let edge = z + side * (depth * 0.5 + RADIUS + 0.00001);
                    check([x.signum() * EDGE, edge]);
                    check([end, edge]);
                    for i in 0..=12 {
                        let angle = std::f32::consts::FRAC_PI_2 * i as f32 / 12.;
                        let offset = RADIUS + 0.00001;
                        check([
                            end - x.signum() * angle.sin() * offset,
                            z + side * (depth * 0.5 + angle.cos() * offset),
                        ]);
                    }
                }
            }
        }
    }
}
