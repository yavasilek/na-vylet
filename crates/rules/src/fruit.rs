//! Fruit arcs are sampled at the very instant shown to the player. A
//! single swipe may cross several slots between two physics frames.
use super::*;

const POP: u32 = 16;
const GAP: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fruit {
    pub x: f32,
    pub y: f32,
    /// 0 apple, 1 pear, 2 pine cone.
    pub kind: u8,
    pub radius: f32,
    pub picked: bool,
    pub phase: f32,
    pub pop: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FruitState {
    pub fruits: [Option<Fruit>; 4],
    pub collected: usize,
    pub total: usize,
    pub combo: usize,
    pub feedback: i8,
    pub misses: usize,
}

impl FruitState {
    pub fn ripe_mask(&self) -> u8 {
        self.fruits.iter().enumerate().fold(0, |bits, (i, slot)| {
            if slot.is_some_and(|f| !f.picked && f.kind < 2) {
                bits | (1 << i)
            } else {
                bits
            }
        })
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) collected: usize,
    combo: usize,
    misses: usize,
    start_score: usize,
    wave: u32,
    elapsed: u32,
    picked: [Option<u32>; 4],
    wait: u32,
    flash: u32,
    feedback: i8,
    thinking: u32,
    decisions: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Orchard {
    total: usize,
}

#[derive(Clone, Copy)]
struct Arc {
    start: u32,
    duration: u32,
    from: f32,
    to: f32,
    peak: f32,
    kind: u8,
}

impl Arc {
    fn sample(self, ctx: Context, m: &Motion, i: usize) -> Option<Fruit> {
        // A cone must not appear after the last ripe fruit was picked.
        if m.wait > 0 && m.picked[i].is_none() {
            return None;
        }
        let tick = m.picked[i].unwrap_or(m.elapsed);
        let age = tick.checked_sub(self.start)?;
        let pop = (m.elapsed - tick) as f32 / POP as f32;
        if age >= self.duration || pop >= 1. {
            return None;
        }
        let t = age as f32 / self.duration as f32;
        Some(Fruit {
            x: self.from + (self.to - self.from) * t,
            y: 0.64 + (self.peak - 0.64) * 4. * t * (1. - t),
            kind: self.kind,
            radius: if self.kind == 2 {
                0.52
            } else if ctx.help {
                0.73
            } else {
                0.64
            },
            picked: m.picked[i].is_some(),
            phase: t,
            pop,
        })
    }
}

impl Orchard {
    pub fn new(ctx: Context) -> Self {
        Self {
            total: ctx.choose(6, 9),
        }
    }

    fn wave_size(&self, ctx: Context, m: &Motion) -> usize {
        (ctx.variant as usize + 1).min(self.total - m.start_score)
    }

    fn arc(&self, ctx: Context, m: &Motion, i: usize) -> Option<Arc> {
        let cone = ctx.variant == 2 && i == 3;
        if !cone && i >= self.wave_size(ctx, m) {
            return None;
        }
        let base = 2300 + u64::from(m.wave) * 32;
        let key = base + 2 + (i as u64) * 6;
        let sign = if mix(ctx.seed, base) & 1 == 0 {
            1.
        } else {
            -1.
        };
        let (from, to) = match ctx.variant {
            0 => (
                sign * (1.8 + 1.2 * unit(ctx.seed, key)),
                -sign * (1.8 + 1.2 * unit(ctx.seed, key + 1)),
            ),
            1 => {
                let side = if i == 0 { sign } else { -sign };
                let a = side * (2.6 + 0.5 * unit(ctx.seed, key));
                let b = side * (0.95 + 0.4 * unit(ctx.seed, key + 1));
                if mix(ctx.seed, base + 1) & 1 == 0 {
                    (a, b)
                } else {
                    (b, a)
                }
            }
            _ => {
                // Mirror the whole arrangement. These lanes have disjoint
                // catch discs even with the larger assistance radius.
                let center = sign * (i as f32 - 1.5) * 1.96;
                let offset = 0.24 * (2. * unit(ctx.seed, key) - 1.);
                (center + offset, center - offset)
            }
        };
        let duration = ctx.choose(136, 109) + (mix(ctx.seed, key + 2) % 14) as u32;
        let duration = if ctx.help {
            (duration * 135).div_ceil(100)
        } else {
            duration
        };
        let kind = if cone {
            2
        } else if ctx.variant == 0 {
            0
        } else {
            ((mix(ctx.seed, base + 1) ^ i as u64) & 1) as u8
        };
        Some(Arc {
            start: i as u32 * 6,
            duration,
            from,
            to,
            peak: 4.8 + unit(ctx.seed, key + 3) * 1.65,
            kind,
        })
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> FruitState {
        let m = &r.fruit;
        FruitState {
            fruits: std::array::from_fn(|i| self.arc(ctx, m, i)?.sample(ctx, m, i)),
            collected: m.collected,
            total: self.total,
            combo: m.combo,
            feedback: m.feedback,
            misses: m.misses,
        }
    }

    fn bot(ctx: Context, r: &Runner, state: &FruitState) -> u8 {
        let delay = r.brain.reaction
            + ctx.choose(21, 13)
            + ((1. - r.brain.skill) * ctx.choose(17., 10.)) as u32;
        if r.fruit.thinking < delay {
            return 0;
        }
        let wrong = r.brain.wrong(2500 + r.fruit.decisions);
        let ripe = state.ripe_mask();
        if ripe == 0 {
            return 0;
        }
        if wrong && state.fruits[3].is_some_and(|f| !f.picked) {
            return 1 << 3;
        }
        // A slower rival can still collect a pair with a single swipe.
        if !wrong && r.brain.skill > ctx.choose(0.8, 0.65) {
            return ripe;
        }
        1 << ripe.trailing_zeros()
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        let m = &mut r.fruit;
        m.flash = m.flash.saturating_sub(1);
        if m.flash == 0 {
            m.feedback = 0;
        }
        if m.wait > 0 {
            m.wait -= 1;
            m.elapsed += 1;
            if m.wait == 0 {
                m.wave += 1;
                m.start_score = m.collected;
                m.picked = [None; 4];
                m.elapsed = 0;
                m.combo = 0;
                m.thinking = 0;
            }
            return;
        }
        m.thinking = m.thinking.saturating_add(1);
        let state = self.state(ctx, r);
        let mask = if r.player() {
            match input.tile {
                Some(i @ 0..=3) => 1 << i,
                Some(bits @ 0x80..=0x8f) => bits & 15,
                _ => 0,
            }
        } else {
            Self::bot(ctx, r, &state)
        };
        let m = &mut r.fruit;
        let ripe = state.ripe_mask() & mask;
        // Forgiving overlap: collecting a real fruit wins over a cone
        // crossed by that same sample. One fruit can never score twice.
        let hits = if ripe != 0 {
            ripe
        } else if mask & 8 != 0 && state.fruits[3].is_some_and(|f| !f.picked) {
            8
        } else {
            0
        };
        if hits != 0 {
            m.thinking = 0;
            m.decisions += 1;
            for i in 0..4 {
                if hits & (1 << i) != 0 {
                    m.picked[i] = Some(m.elapsed);
                }
            }
            m.flash = POP;
            if ripe != 0 {
                let points = ripe.count_ones() as usize;
                m.combo += points;
                m.collected += points;
                m.feedback = 1;
                r.s = m.collected as f32;
            } else {
                m.combo = 0;
                m.misses += 1;
                m.feedback = -1;
            }
        }
        m.elapsed += 1;
        let mut active = false;
        for i in 0..self.wave_size(ctx, m) {
            if m.picked[i].is_none() {
                let arc = self.arc(ctx, m, i).unwrap();
                let end = arc.start + arc.duration;
                active |= m.elapsed < end;
                if m.elapsed == end {
                    m.misses += 1;
                    if ripe == 0 {
                        m.feedback = -1;
                        m.flash = POP;
                    }
                }
            }
        }
        if !active {
            m.wait = GAP;
            // Finish after closing the wave. The result keeps this frame,
            // so an unpicked cone and intact fruit must not remain on it.
            if m.collected == self.total {
                r.finish(ctx.tick, 1.);
            }
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        for f in self.state(ctx, r).fruits.into_iter().flatten() {
            if !f.picked {
                out.push(Part::new(
                    PartKind::Symbol(f.kind),
                    [f.x, f.y, 0.],
                    [2. * f.radius; 3],
                ));
            }
        }
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        if r.fruit.combo > 1 {
            "Отличная связка!"
        } else if ctx.variant == 2 {
            "Пропускай шишки"
        } else {
            "Коснись фрукта"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(g: &mut Session, n: u32) {
        for _ in 0..n {
            g.step(Input::default());
        }
    }
    fn hit(g: &mut Session, slot: u8) -> FruitState {
        g.step(Input {
            tile: Some(slot),
            ..Input::default()
        });
        g.fruit_state().unwrap()
    }

    #[test]
    fn one_sweep_scores_each_visible_fruit_once_and_ignores_the_cone() {
        let mut g = Session::training(ArenaId::FruitRush, Difficulty::Pro, 53, 2);
        assert_eq!(hit(&mut g, 1).collected, 0);
        wait(&mut g, 35);
        let shown = g.fruit_state().unwrap();
        assert_eq!(shown.ripe_mask(), 7);
        assert_eq!(shown.fruits[3].unwrap().kind, 2);
        let first = hit(&mut g, 0x8f);
        assert_eq!((first.collected, first.misses, first.combo), (3, 0, 3));
        for i in 0..3 {
            let p = first.fruits[i].unwrap();
            let q = shown.fruits[i].unwrap();
            assert!(p.picked && p.pop > 0.);
            assert_eq!((p.x, p.y, p.phase), (q.x, q.y, q.phase));
        }
        assert_eq!(hit(&mut g, 0x8f).collected, 3);
        wait(&mut g, GAP - 1);
        assert_eq!(g.fruit_state().unwrap().combo, 0);
        wait(&mut g, 30);
        assert_eq!(hit(&mut g, 0x87).collected, 6);
        wait(&mut g, GAP + 30);
        let end = hit(&mut g, 0x8f);
        assert_eq!(end.collected, 9);
        assert_eq!(g.outcome, RoundOutcome::Completed);
        assert!(
            end.fruits[3].is_none(),
            "the last cone must leave with its wave"
        );
        assert!(
            end.fruits[..3]
                .iter()
                .all(|f| f.is_some_and(|f| f.picked && f.pop > 0.))
        );
        let ghost = g.ghost().unwrap();
        assert_eq!(ghost.hits_at(g.tick - 1), 6);
        assert_eq!(ghost.hits_at(g.tick), 9);
    }

    #[test]
    fn a_separate_cone_resets_only_the_combo_and_missed_fruit_can_be_replaced() {
        let mut g = Session::training(ArenaId::FruitRush, Difficulty::Rookie, 7, 2);
        wait(&mut g, 42);
        for invalid in [0x80, 0x9f, 4, 255] {
            let state = hit(&mut g, invalid);
            assert_eq!(state.ripe_mask(), 7);
            assert_eq!((state.collected, state.misses), (0, 0));
        }
        assert_eq!(hit(&mut g, 0).combo, 1);
        assert_eq!(hit(&mut g, 0).collected, 1);
        let s = hit(&mut g, 3);
        assert_eq!((s.collected, s.misses, s.combo, s.feedback), (1, 1, 0, -1));
        assert_eq!(hit(&mut g, 3).misses, 1);
        assert_eq!(hit(&mut g, 1).combo, 1);
        wait(&mut g, 145);
        let s = g.fruit_state().unwrap();
        assert_eq!((s.collected, s.misses), (2, 2));
        for _ in 0..300 {
            if g.outcome == RoundOutcome::Completed {
                break;
            }
            let mask = g.fruit_state().unwrap().ripe_mask();
            hit(&mut g, 0x80 | mask);
        }
        assert_eq!(g.outcome, RoundOutcome::Completed);
        assert_eq!(g.fruit_state().unwrap().collected, 6);
    }

    #[test]
    fn visible_catch_discs_are_disjoint_and_help_extends_each_flight() {
        for level in [Difficulty::Rookie, Difficulty::Pro] {
            for variant in 0..3 {
                for seed in 0..12 {
                    let mut normal = Session::training(ArenaId::FruitRush, level, seed, variant);
                    let mut guided = normal.clone();
                    guided.set_assistance(true);
                    wait(&mut normal, 36);
                    wait(&mut guided, 36);
                    let fast = normal.fruit_state().unwrap();
                    let slow = guided.fruit_state().unwrap();
                    for (i, f) in fast.fruits.iter().enumerate() {
                        if let Some(f) = f {
                            let other = slow.fruits[i].unwrap();
                            assert_eq!(f.kind, other.kind);
                            assert!(other.phase < f.phase && other.radius >= f.radius);
                        }
                    }
                    for _ in 0..180 {
                        let s = guided.fruit_state().unwrap();
                        for (i, f) in s.fruits.iter().enumerate() {
                            let Some(f) = f else {
                                continue;
                            };
                            assert!(f.x.abs() <= 3.25 && (0. ..=7.).contains(&f.y));
                            for other in s.fruits[..i].iter().flatten() {
                                assert!(
                                    (f.x - other.x).hypot(f.y - other.y) > f.radius + other.radius
                                );
                            }
                        }
                        guided.step(Input::default());
                    }
                }
            }
        }
    }
}
