//! Clear the car park one lane at a time. Each departure removes one
//! obstruction permanently, so choosing any open lane is safe.
use super::*;

const EXIT: u32 = 15;
const FLASH: u32 = 19;
type Board = [Option<u8>; 25];

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) cleared: usize,
    cars: Board,
    leaving: Option<u8>,
    exit_dir: u8,
    blocked: Option<u8>,
    blocker: Option<u8>,
    elapsed: u32,
    thinking: u32,
    decisions: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrafficState {
    pub size: usize,
    /// Row-major. Arrow colours need not distinguish the directions.
    /// Up, right, down, left are 0, 1, 2, 3 respectively.
    pub cars: Board,
    pub cleared: usize,
    pub total: usize,
    pub target: Option<u8>,
    pub leaving: Option<u8>,
    pub exit_dir: u8,
    pub exit_progress: f32,
    pub blocked: Option<u8>,
    pub blocker: Option<u8>,
    pub feedback: i8,
    pub ready: bool,
}

fn lane(size: usize, cars: &Board, index: u8, direction: u8) -> Option<u8> {
    let mut i = usize::from(index);
    loop {
        i = match direction {
            0 if i >= size => i - size,
            1 if i % size + 1 < size => i + 1,
            2 if i + size < size * size => i + size,
            3 if !i.is_multiple_of(size) => i - 1,
            _ => return None,
        };
        if cars[i].is_some() {
            return Some(i as u8);
        }
    }
}

impl TrafficState {
    pub fn can_exit(&self, index: u8) -> bool {
        self.cars.get(index as usize).is_some_and(|slot| {
            slot.is_some_and(|dir| lane(self.size, &self.cars, index, dir).is_none())
        })
    }
}

#[derive(Clone, Debug)]
pub(super) struct Traffic {
    size: usize,
    total: usize,
}

impl Traffic {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let size = ctx.choose(4, 5);
        let mut cars: Board = std::array::from_fn(|i| {
            let (x, y) = (i % size, i / size);
            let edge = x == 0 || x + 1 == size;
            let occupied = match ctx.variant {
                0 => edge || y == size / 2,
                1 => edge || y == 0 || y + 1 == size,
                _ => true,
            };
            (i < size * size && occupied).then_some(0)
        });
        let total = cars.iter().flatten().count();
        // Assign arrows while peeling cars off a copy. Every assigned arrow
        // has a clear ray at its turn in this witness solution. Prefer rays
        // that were previously occupied to create multi-car dependencies.
        let mut left = cars;
        for step in 0..total {
            let mut best = (0, 0, 0);
            for i in 0..(size * size) as u8 {
                if left[i as usize].is_none() {
                    continue;
                }
                for dir in 0..4 {
                    if lane(size, &left, i, dir).is_some() {
                        continue;
                    }
                    let key = step as u64 * 100 + u64::from(i) * 4 + u64::from(dir);
                    let blocked = lane(size, &cars, i, dir).is_some();
                    let score = (mix(ctx.seed, key) >> 1) + (u64::from(blocked) << 62);
                    best = best.max((score, i, dir));
                }
            }
            let (_, cell, dir) = best;
            left[cell as usize] = None;
            cars[cell as usize] = Some(dir);
        }
        for r in runners {
            r.traffic.cars = cars;
        }
        Self { size, total }
    }

    pub fn state(&self, _ctx: Context, r: &Runner) -> TrafficState {
        let m = &r.traffic;
        let ready = r.active() && m.leaving.is_none();
        let mut s = TrafficState {
            size: self.size,
            cars: m.cars,
            cleared: m.cleared,
            total: self.total,
            target: None,
            leaving: m.leaving,
            exit_dir: m.exit_dir,
            exit_progress: if m.leaving.is_some() {
                (m.elapsed as f32 / EXIT as f32).powi(2)
            } else {
                0.
            },
            blocked: m.blocked,
            blocker: m.blocker,
            feedback: i8::from(m.leaving.is_some()) - i8::from(m.blocked.is_some()),
            ready,
        };
        if ready {
            s.target = (0..(self.size * self.size) as u8).find(|&i| s.can_exit(i));
        }
        s
    }

    fn bot(&self, ctx: Context, r: &Runner) -> Option<u8> {
        let delay = r.brain.reaction
            + ctx.choose(12, 6)
            + ((1. - r.brain.skill) * ctx.choose(17., 12.)) as u32;
        if r.traffic.thinking < delay {
            return None;
        }
        let s = self.state(ctx, r);
        let key = r.traffic.decisions + 1200;
        let err = r.brain.wrong(key);
        (0..(s.size * s.size) as u8)
            .filter(|&i| s.cars[i as usize].is_some() && s.can_exit(i) != err)
            .min_by_key(|&i| mix(r.brain.seed, u64::from(key) * 25 + u64::from(i)))
            .or(s.target)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let m = &mut r.traffic;
        if m.leaving.is_some() {
            m.elapsed += 1;
            if m.elapsed >= EXIT {
                m.leaving = None;
                m.cleared += 1;
                r.s = m.cleared as f32;
                if m.cleared == self.total {
                    r.finish(ctx.tick, 1.);
                }
            }
            return;
        }
        if m.blocked.is_some() {
            m.elapsed += 1;
            if m.elapsed >= FLASH {
                m.blocked = None;
                m.blocker = None;
            }
        }
        m.thinking = m.thinking.saturating_add(1);
        let Some(i) = (if r.player() {
            input.tile
        } else {
            self.bot(ctx, r)
        }) else {
            return;
        };
        let m = &mut r.traffic;
        let Some(&Some(dir)) = m.cars.get(i as usize) else {
            return;
        };
        m.decisions += 1;
        m.thinking = 0;
        m.elapsed = 0;
        m.blocker = lane(self.size, &m.cars, i, dir);
        m.blocked = m.blocker.map(|_| i);
        if m.blocker.is_none() {
            m.leaving = Some(i);
            m.exit_dir = dir;
            m.cars[i as usize] = None;
        }
    }

    pub fn parts(&self, _ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let pitch = FLOOR_CELL;
        let pos = |i: usize| (i as f32 + 0.5 - self.size as f32 * 0.5) * pitch;
        for (i, &car) in r.traffic.cars.iter().enumerate() {
            if let Some(direction) = car {
                out.push(Part::new(
                    PartKind::Symbol(direction),
                    [pos(i % self.size), 0.2, pos(i / self.size)],
                    [pitch * 0.8, 0.4, pitch * 0.8],
                ));
            }
        }
    }

    pub fn hint(&self, _ctx: Context, r: &Runner) -> String {
        if r.traffic.blocked.is_some() {
            "Здесь занято"
        } else if r.traffic.leaving.is_some() {
            "Путь свободен!"
        } else {
            "Найди свободный выезд"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(g: &mut Session, i: u8) {
        g.step(Input {
            tile: Some(i),
            ..Input::default()
        });
    }

    #[test]
    fn arrows_do_not_wrap_across_rows_and_only_the_nearest_car_blocks() {
        let mut cars = [None; 25];
        cars[3] = Some(2);
        cars[4] = Some(1);
        cars[7] = Some(3);
        cars[11] = Some(0);
        assert_eq!(lane(4, &cars, 3, 1), None);
        assert_eq!(lane(4, &cars, 4, 3), None);
        assert_eq!(lane(4, &cars, 3, 2), Some(7));
        assert_eq!(lane(4, &cars, 11, 0), Some(7));
        assert_eq!(lane(4, &cars, 7, 3), Some(4));
    }

    #[test]
    fn blocked_tap_highlights_both_cars_and_does_not_lock_the_next_turn() {
        let mut g = Session::training(ArenaId::TrafficJam, Difficulty::Rookie, 19, 2);
        let start = g.traffic_state().unwrap();
        tap(&mut g, 255);
        assert_eq!(g.traffic_state().unwrap(), start);
        let stuck = (0..16).find(|&i| !start.can_exit(i)).unwrap();
        tap(&mut g, stuck);
        let flash = g.traffic_state().unwrap();
        assert_eq!(flash.cars, start.cars);
        assert_eq!(
            (flash.blocked, flash.feedback, flash.cleared),
            (Some(stuck), -1, 0)
        );
        let other = flash.blocker.unwrap();
        assert_ne!(stuck, other);
        assert!(flash.cars[other as usize].is_some());
        let free = flash.target.unwrap();
        tap(&mut g, free);
        for t in 0..EXIT {
            let now = g.traffic_state().unwrap();
            assert!(!now.ready && now.target.is_none());
            assert!(now.blocked.is_none() && now.blocker.is_none());
            assert_eq!(now.leaving, Some(free));
            assert_eq!(Some(now.exit_dir), start.cars[free as usize]);
            assert_eq!(now.cars[free as usize], None);
            assert!(now.exit_progress >= 0. && now.exit_progress < 1.);
            assert_eq!(now.exit_progress > 0., t > 0);
            tap(&mut g, stuck);
        }
        let after = g.traffic_state().unwrap();
        assert_eq!(after.cleared, 1);
        assert!(after.ready && after.leaving.is_none() && after.blocked.is_none());
    }

    #[test]
    fn any_order_of_clear_departures_can_finish_each_layout() {
        for seed in 0..48 {
            for variant in 0..3 {
                for level in [Difficulty::Rookie, Difficulty::Pro] {
                    let mut g = Session::training(ArenaId::TrafficJam, level, seed, variant);
                    g.set_assistance(seed % 2 == 0);
                    let s = g.traffic_state().unwrap();
                    let counts = if level == Difficulty::Rookie {
                        [10, 12, 16]
                    } else {
                        [13, 16, 25]
                    };
                    assert_eq!(s.total, counts[variant as usize]);
                    assert!(!s.can_exit(255));
                    for done in 0..s.total {
                        let before = g.traffic_state().unwrap();
                        assert_eq!(before.cleared, done);
                        assert_eq!(before.cars.iter().flatten().count(), s.total - done);
                        assert!(before.can_exit(before.target.unwrap()));
                        let pick = (0..25)
                            .filter(|&i| before.can_exit(i))
                            .max_by_key(|&i| mix(seed, done as u64 * 25 + u64::from(i)))
                            .unwrap();
                        tap(&mut g, pick);
                        for _ in 0..EXIT {
                            g.step(Input::default());
                        }
                        let after = g.traffic_state().unwrap();
                        for i in 0..25 {
                            if i != pick && before.can_exit(i) {
                                assert!(after.can_exit(i));
                            }
                        }
                    }
                    assert_eq!(g.outcome, RoundOutcome::Completed);
                    assert_eq!(g.ghost().unwrap().hits_at(g.tick), s.total);
                }
            }
        }
    }
}
