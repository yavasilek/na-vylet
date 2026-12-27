//! Plan a turn from the visible connectors alone. No seed or generated route
//! is required. Enumerate the fixed exits in compass order so that a rotation
//! never changes which of two valid solutions is being followed.
use super::CircuitState;

impl CircuitState {
    pub fn next_turn(&self) -> Option<u8> {
        next(
            self.size,
            &self.pipes,
            self.start,
            self.end,
            self.entry,
            self.exit,
        )
    }
}
struct Board<'a> {
    n: usize,
    pipes: &'a [u8; 16],
    end: usize,
    exit: u8,
}
impl Board<'_> {
    fn route(&self, at: usize, inlet: u8, seen: u16, first: Option<u8>) -> Option<Option<u8>> {
        if seen & (1 << at) != 0 {
            return None;
        }
        let seen = seen | (1 << at);
        let pipe = self.pipes[at];
        let straight = matches!(pipe, 5 | 10);
        for (outlet, opposite) in [(1, 4), (2, 8), (4, 1), (8, 2)] {
            if inlet == outlet || (opposite == inlet) != straight {
                continue;
            }
            let turn = first.or_else(|| (pipe != (inlet | outlet)).then_some(at as u8));
            if at == self.end {
                if outlet == self.exit && seen.count_ones() as usize == self.n * self.n {
                    return Some(turn);
                }
                continue;
            }
            let next = match outlet {
                1 if at >= self.n => at - self.n,
                2 if at % self.n < self.n - 1 => at + 1,
                4 if at + self.n < self.n * self.n => at + self.n,
                8 if !at.is_multiple_of(self.n) => at - 1,
                _ => continue,
            };
            if let Some(plan) = self.route(next, opposite, seen, turn) {
                return Some(plan);
            }
        }
        None
    }
}
pub(super) fn next(
    n: usize,
    pipes: &[u8; 16],
    start: usize,
    end: usize,
    entry: u8,
    exit: u8,
) -> Option<u8> {
    if !(3..=4).contains(&n) || start >= n * n || end >= n * n {
        return None;
    }
    Board {
        n,
        pipes,
        end,
        exit,
    }
    .route(start, entry, 0, None)
    .flatten()
}
