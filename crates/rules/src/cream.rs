//! Orders are fully visible. Build a cone from the bottom up, with no
//! penalty to the scoops already in place when the wrong tub is tapped.
use super::*;

const SCOOP_DELAY: u32 = 8;
const ERROR_DELAY: u32 = 18;
const SERVE_DELAY: u32 = 38;

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) served: usize,
    scoops: usize,
    wait: u32,
    thinking: u32,
    attempts: u32,
    feedback: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreamState {
    pub served: usize,
    pub total: usize,
    /// The first `layers` entries are the sample cone, bottom first.
    pub order: [u8; 4],
    pub layers: usize,
    pub scoops: usize,
    pub target: Option<u8>,
    pub feedback: i8,
    pub can_scoop: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Cream {
    orders: [[u8; 4]; 4],
    total: usize,
    layers: usize,
}

impl Cream {
    pub fn new(ctx: Context) -> Self {
        let mut orders = [[0, 1, 2, 3]; 4];
        let mut previous = None;
        for (n, order) in orders.iter_mut().enumerate() {
            let key = 1900 + n as u64 * 8;
            for i in (1..4).rev() {
                let j = (mix(ctx.seed, key + i as u64) % (i as u64 + 1)) as usize;
                order.swap(i, j);
            }
            if ctx.variant == 2 {
                // One repeated flavour. Vary both positions, including pairs
                // next to each other, to reward following the whole sample.
                let repeated = (mix(ctx.seed, key + 4) % 3) as usize;
                order[3] = order[repeated];
                order.swap(3, (mix(ctx.seed, key + 5) % 4) as usize);
            }
            if previous == Some(order[0]) {
                // The first scoop changes between customers even if a shuffle
                // would otherwise repeat the previous recipe.
                let other = if order[0] == order[1] { 2 } else { 1 };
                order.swap(0, other);
            }
            previous = Some(order[0]);
        }
        Self {
            orders,
            total: ctx.choose(3, 4),
            layers: 2 + ctx.variant as usize,
        }
    }

    pub fn state(&self, _ctx: Context, r: &Runner) -> CreamState {
        let m = &r.cream;
        // Keep the finished cone and its matching sample together until
        // the serving animation ends, including on the last order.
        let complete = m.scoops == self.layers;
        let order = self.orders[m.served - usize::from(complete)];
        CreamState {
            served: m.served,
            total: self.total,
            order,
            layers: self.layers,
            scoops: m.scoops,
            target: (!complete && r.active()).then(|| order[m.scoops]),
            feedback: m.feedback,
            can_scoop: r.active() && !complete && m.wait == 0,
        }
    }

    fn bot_choice(ctx: Context, r: &Runner, target: u8) -> Option<u8> {
        let delay = r.brain.reaction
            + ctx.choose(16, 9)
            + ((1. - r.brain.skill) * ctx.choose(18., 13.)) as u32;
        if r.cream.thinking < delay {
            return None;
        }
        let wrong = r.brain.wrong(4500 + r.cream.attempts);
        Some((target + u8::from(wrong)) % 4)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() {
            return;
        }
        if r.cream.wait > 0 {
            let m = &mut r.cream;
            m.wait -= 1;
            if m.wait == 0 {
                m.feedback = 0;
                if m.scoops == self.layers {
                    m.scoops = 0;
                }
            }
            return;
        }
        let target = self.orders[r.cream.served][r.cream.scoops];
        let choice = if r.player() {
            input.tile.filter(|&flavour| flavour < 4)
        } else {
            Self::bot_choice(ctx, r, target)
        };
        let m = &mut r.cream;
        m.thinking = m.thinking.saturating_add(1);
        let Some(choice) = choice else {
            return;
        };
        m.thinking = 0;
        m.attempts += 1;
        if choice != target {
            m.feedback = -1;
            m.wait = ERROR_DELAY;
            return;
        }
        m.scoops += 1;
        m.feedback = 1;
        m.wait = SCOOP_DELAY;
        if m.scoops == self.layers {
            m.served += 1;
            m.wait = SERVE_DELAY;
            r.s = m.served as f32;
            if m.served == self.total {
                r.finish(ctx.tick, 1.);
            }
        }
    }

    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        let state = self.state(ctx, r);
        for (x, count) in [(-2., state.layers), (2., state.scoops)] {
            for (i, &id) in state.order.iter().take(count).enumerate() {
                out.push(Part::new(
                    PartKind::Symbol(id),
                    [x, 3.58 + i as f32, 0.],
                    [1.2; 3],
                ));
            }
        }
    }

    pub fn hint(&self, _ctx: Context, r: &Runner) -> String {
        let m = &r.cream;
        if m.scoops == self.layers {
            "Заказ готов!"
        } else if m.feedback < 0 {
            "Попробуй другой вкус"
        } else if m.scoops == 0 {
            "Начни с нижнего шарика"
        } else {
            "Выбери следующий вкус"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(game: &mut Session, flavour: u8) {
        game.step(Input {
            tile: Some(flavour),
            ..Input::default()
        });
    }

    #[test]
    fn recipes_change_with_the_customer_and_only_assortments_repeat_a_scoop() {
        for variant in 0..3 {
            for seed in 0..24 {
                let mut game = Session::training(ArenaId::IceCream, Difficulty::Pro, seed, variant);
                let mut previous = None;
                for _ in 0..600 {
                    let state = game.cream_state().unwrap();
                    assert_eq!(state.layers, 2 + variant as usize);
                    if state.can_scoop {
                        if state.scoops == 0 {
                            assert_ne!(previous, Some(state.order[0]));
                            previous = Some(state.order[0]);
                            let mut seen = [false; 4];
                            for &f in state.order.iter().take(state.layers) {
                                seen[f as usize] = true;
                            }
                            let distinct = seen.into_iter().filter(|&x| x).count();
                            assert_eq!(distinct, state.layers.min(3));
                        }
                        let flavour = state.order[state.scoops];
                        assert_eq!(state.target, Some(flavour));
                        tap(&mut game, flavour);
                    } else {
                        game.step(Input::default());
                    }
                    if game.outcome == RoundOutcome::Completed {
                        break;
                    }
                }
                let finished = game.cream_state().unwrap();
                assert_eq!(finished.served, 4);
                assert_eq!(finished.scoops, finished.layers);
                assert_eq!(finished.target, None);
                assert!(!finished.can_scoop);
                let ghost = game.ghost().unwrap();
                assert_eq!(ghost.hits_at(game.tick - 1), 3);
                assert_eq!(ghost.hits_at(game.tick), 4);
            }
        }
    }

    #[test]
    fn wrong_scoop_preserves_the_cone_and_rapid_taps_cannot_skip_a_customer() {
        let mut game = Session::training(ArenaId::IceCream, Difficulty::Rookie, 1, 0);
        game.set_assistance(true);
        let state = game.cream_state().unwrap();
        assert_eq!(state.total, 3);
        tap(&mut game, 4);
        assert_eq!(state, game.cream_state().unwrap());
        let [bottom, next, ..] = state.order;
        tap(&mut game, bottom);
        for _ in 0..SCOOP_DELAY {
            tap(&mut game, next);
        }
        tap(&mut game, bottom);
        let wrong = game.cream_state().unwrap();
        assert_eq!(
            (wrong.feedback, wrong.scoops, wrong.target),
            (-1, 1, Some(next))
        );
        for _ in 0..ERROR_DELAY {
            tap(&mut game, next);
        }
        assert_eq!(game.cream_state().unwrap().scoops, 1);
        tap(&mut game, next);
        for _ in 0..SERVE_DELAY {
            let now = game.cream_state().unwrap();
            assert_eq!(now.order, state.order);
            assert_eq!((now.served, now.scoops, now.target), (1, 2, None));
            tap(&mut game, next);
        }
        let new_order = game.cream_state().unwrap();
        assert_eq!((new_order.served, new_order.scoops), (1, 0));
        assert!(new_order.can_scoop);
    }
}
