//! Memory cards. Hidden faces exist only in the deal. All decisions,
//! including assistance, use a player's own record of visible pictures.
use super::*;

const PREVIEW: u32 = 96;
const FLIP: u32 = 10;
const SLOTS: usize = 25;
type Faces = [Option<u8>; SLOTS];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PairsState {
    pub size: usize,
    pub total: usize,
    pub found: usize,
    pub turns: usize,
    /// Bit indices are row-major. Holes have no bit, even in the preview.
    pub mask: u32,
    pub matched: u32,
    /// None for both a closed card and an empty slot. Never exposes the deal.
    pub cards: [Option<u8>; SLOTS],
    pub first: Option<u8>,
    pub second: Option<u8>,
    pub ready: bool,
    pub preview: bool,
    pub feedback: i8,
    pub advice: Option<u8>,
    pub remaining: u32,
    /// Independent turns allow the second tap while the first is animating.
    pub flip: [f32; SLOTS],
}

impl PairsState {
    pub fn can_pick(&self, index: u8) -> bool {
        self.ready
            && usize::from(index) < SLOTS
            && self.mask & (1 << index) != 0
            && self.cards[usize::from(index)].is_none()
    }

    fn recall(&self, known: &Faces) -> Option<u8> {
        if !self.ready {
            return None;
        }
        let mate = |i: u8, face: u8| {
            (0..SLOTS as u8)
                .find(|&j| i != j && self.can_pick(j) && known[usize::from(j)] == Some(face))
        };
        if let Some(i) = self.first {
            return mate(i, self.cards[usize::from(i)]?);
        }
        (0..SLOTS as u8).find(|&i| {
            self.can_pick(i) && known[usize::from(i)].is_some_and(|face| mate(i, face).is_some())
        })
    }

    /// Choose from visible information. The caller remembers Some entries
    /// from earlier states. Unknown cards are explored in row-major order.
    pub fn next_pick(&self, known: &[Option<u8>; SLOTS]) -> Option<u8> {
        self.recall(known).or_else(|| {
            (0..SLOTS as u8)
                .filter(|&i| self.can_pick(i))
                .min_by_key(|&i| known[usize::from(i)].is_some())
        })
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    pub(super) found: usize,
    matched: u32,
    turns: usize,
    known: Faces,
    first: Option<u8>,
    second: Option<u8>,
    opened: [u32; 2],
    until: u32,
    next: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Pairs {
    size: usize,
    mask: u32,
    total: usize,
    deal: Faces,
}

fn layout(ctx: Context) -> (usize, u32) {
    let size: usize = match ctx.variant {
        1 | 2 => ctx.choose(4, 5),
        _ => ctx.choose(3, 4),
    };
    let mut mask = 0;
    for i in 0..size * size {
        let (x, y) = (i % size, i / size);
        let edge = |v: usize| v == 0 || v + 1 == size;
        let card = match ctx.variant {
            1 if ctx.rookie => !(edge(x) && edge(y)),
            1 => matches!(x.abs_diff(2) + y.abs_diff(2), 1 | 2),
            2 => edge(x) || edge(y),
            _ => !ctx.rookie || i != 4,
        };
        if card {
            mask |= 1 << i;
        }
    }
    (size, mask)
}

fn shuffle(items: &mut [u8], seed: u64, key: u64) {
    for i in (1..items.len()).rev() {
        let j = (mix(seed, key + i as u64) % (i + 1) as u64) as usize;
        items.swap(i, j);
    }
}

impl Pairs {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        let (size, mask) = layout(ctx);
        let total = mask.count_ones() as usize / 2;
        let mut icons = [0, 1, 2, 3, 4, 5, 6, 7];
        shuffle(&mut icons, ctx.seed, 10);
        let mut slots: Vec<_> = (0..SLOTS as u8).filter(|&i| mask & (1 << i) != 0).collect();
        shuffle(&mut slots, ctx.seed, 50);
        let mut deal = [None; SLOTS];
        let mut known = [None; SLOTS];
        // The first cards in the shuffled order always have different faces.
        for (j, &slot) in slots.iter().enumerate() {
            let id = usize::from(slot);
            deal[id] = Some(icons[j % total]);
            if j < ctx.choose(3, 4) {
                known[id] = deal[id];
            }
        }
        for r in runners {
            r.pairs = Motion {
                known,
                until: PREVIEW,
                next: PREVIEW + r.brain.reaction,
                ..Motion::default()
            };
        }
        Self {
            size,
            mask,
            total,
            deal,
        }
    }

    pub fn state(&self, ctx: Context, r: &Runner) -> PairsState {
        let m = &r.pairs;
        let preview = ctx.tick < PREVIEW;
        let remaining = m.until.saturating_sub(ctx.tick);
        let feedback = match m.second {
            Some(i) if m.matched & (1 << i) != 0 => 1,
            Some(_) => -1,
            None => 0,
        };
        let mut s = PairsState {
            size: self.size,
            total: self.total,
            mask: self.mask,
            matched: m.matched,
            found: m.found,
            turns: m.turns,
            ready: r.active() && remaining == 0,
            preview,
            remaining,
            feedback,
            cards: [None; SLOTS],
            flip: [0.; SLOTS],
            first: m.first,
            second: m.second,
            advice: None,
        };
        for (i, &face) in m.known.iter().enumerate() {
            if face.is_none() {
                continue;
            }
            let slot = Some(i as u8);
            let selected = m.first == slot || m.second == slot;
            if !preview && !selected && m.matched & (1 << i) == 0 {
                continue;
            }
            s.cards[i] = face;
            let mut openness = 1.;
            if selected && !r.finished {
                let began = m.opened[usize::from(m.second == slot)];
                openness = smooth(ctx.tick.saturating_sub(began) as f32 / FLIP as f32);
            }
            if preview || feedback < 0 && selected {
                openness = openness.min(smooth(remaining as f32 / FLIP as f32));
            }
            s.flip[i] = openness;
        }
        if ctx.help && r.player() {
            s.advice = s.recall(&m.known);
        }
        s
    }

    // No receiver and no deck argument: a rival can use only its observations.
    fn bot_pick(s: &PairsState, known: &Faces, brain: &Bot) -> Option<u8> {
        let turn = (2 * s.turns + usize::from(s.first.is_some())) as u32;
        let remembered = s.recall(known);
        if remembered.is_some() && !brain.wrong(turn + 400) {
            return remembered;
        }
        (0..SLOTS as u8)
            .filter(|&i| s.can_pick(i) && known[usize::from(i)].is_none())
            .min_by_key(|&i| mix(brain.seed, 900 + 32 * turn as u64 + u64::from(i)))
            .or(remembered)
    }

    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if !r.active() || ctx.tick < r.pairs.until {
            return;
        }
        if r.pairs.second.is_some() {
            r.pairs.first = None;
            r.pairs.second = None;
        }
        let player = r.player();
        if (player && input.tile.is_none()) || (!player && ctx.tick < r.pairs.next) {
            return;
        }
        let s = self.state(ctx, r);
        let tap = if player {
            input.tile
        } else {
            Self::bot_pick(&s, &r.pairs.known, &r.brain)
        };
        let Some(i) = tap.filter(|&i| s.can_pick(i)) else {
            return;
        };
        let id = usize::from(i);
        let m = &mut r.pairs;
        // This is the only read from the secret deal after setup, and it
        // happens after a legal selection has been committed.
        m.known[id] = self.deal[id];
        if let Some(first) = m.first {
            m.second = Some(i);
            m.opened[1] = ctx.tick;
            m.turns += 1;
            if m.known[usize::from(first)] == m.known[id] {
                m.matched |= (1 << first) | (1 << i);
                m.found += 1;
                r.s = m.found as f32;
                m.until = ctx.tick + 21;
                if m.found == self.total {
                    r.finish(ctx.tick, 1.);
                    return;
                }
            } else {
                m.until = ctx.tick + ctx.choose(64, 51);
            }
        } else {
            m.first = Some(i);
            m.opened[0] = ctx.tick;
        }
        if !player {
            let think = ctx.choose(45, 32)
                + r.brain.reaction / 2
                + ((1. - r.brain.skill) * ctx.choose(24., 17.)) as u32;
            m.next = m.until.max(ctx.tick) + think;
        }
    }

    pub fn parts(&self, _ctx: Context, _r: &Runner, out: &mut Vec<Part>) {
        let span = self.size as f32 * FLOOR_CELL;
        out.push(Part::floor(0., 0., span, span));
    }

    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let s = self.state(ctx, r);
        if r.finished {
            "Все пары найдены!"
        } else if s.preview {
            "Запомни картинки"
        } else if s.feedback > 0 {
            "Есть пара!"
        } else if s.feedback < 0 {
            "Разные картинки"
        } else if s.first.is_some() {
            "Найди такую же"
        } else {
            "Открой карточку"
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(rookie: bool, variant: u8, seed: u64) -> Context {
        Context {
            rookie,
            variant,
            seed,
            tick: 0,
            help: false,
            free: false,
        }
    }

    fn player(ctx: Context) -> (Pairs, Runner) {
        let mut r = Runner::new(PLAYER, ctx);
        let pairs = Pairs::new(ctx, std::slice::from_mut(&mut r));
        (pairs, r)
    }

    fn select(ctx: &mut Context, pairs: &Pairs, r: &mut Runner, tile: Option<u8>) {
        ctx.tick += 1;
        pairs.step(
            *ctx,
            r,
            Input {
                tile,
                ..Input::default()
            },
        );
    }

    #[test]
    fn each_deal_has_exact_pairs_and_a_distinct_preview() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut deals = std::collections::HashSet::new();
                for seed in 0..64 {
                    let ctx = context(rookie, variant, seed);
                    let (pairs, r) = player(ctx);
                    let s = pairs.state(ctx, &r);
                    assert_eq!(s.total, ctx.choose([4, 6, 6], [8, 6, 8])[variant as usize]);
                    assert_eq!(s.mask.count_ones() as usize, s.total * 2);
                    assert!(s.preview && !s.ready && s.remaining == PREVIEW);
                    let mut counts = [0; 8];
                    let mut shown = 0_u16;
                    for (i, &face) in pairs.deal.iter().enumerate() {
                        assert_eq!(face.is_some(), s.mask & (1 << i) != 0);
                        if let Some(icon) = face {
                            counts[usize::from(icon)] += 1;
                        }
                        if let Some(icon) = s.cards[i] {
                            assert_eq!(face, Some(icon));
                            assert_eq!(shown & (1 << icon), 0);
                            shown |= 1 << icon;
                            assert_eq!(s.flip[i], 1.);
                        }
                    }
                    assert!(counts.iter().all(|&k| k == 0 || k == 2));
                    assert_eq!(shown.count_ones(), ctx.choose(3, 4));
                    assert_eq!(player(ctx).0.deal, pairs.deal);
                    deals.insert(pairs.deal);
                }
                assert!(deals.len() > 60);
            }
        }
    }

    #[test]
    fn all_layouts_can_be_solved_from_visible_observations_only() {
        for rookie in [true, false] {
            for variant in 0..3 {
                for seed in 0..32 {
                    let mut ctx = context(rookie, variant, seed);
                    ctx.help = seed.is_multiple_of(2);
                    let (pairs, mut r) = player(ctx);
                    let mut known = [None; SLOTS];
                    while r.active() && ctx.tick < ctx.choose(65, 55) * HZ {
                        let s = pairs.state(ctx, &r);
                        for (memory, face) in known.iter_mut().zip(s.cards) {
                            if face.is_some() {
                                *memory = face;
                            }
                        }
                        if let Some(i) = s.advice {
                            assert!(ctx.help && s.can_pick(i));
                            let mate = known[usize::from(i)].unwrap();
                            assert_eq!(known.iter().filter(|&&p| p == Some(mate)).count(), 2);
                        }
                        let tile = s.next_pick(&known);
                        assert_eq!(tile.is_some(), s.ready);
                        select(&mut ctx, &pairs, &mut r, tile);
                    }
                    let s = pairs.state(ctx, &r);
                    assert_eq!(r.finish_tick, Some(ctx.tick));
                    assert_eq!(s.found, s.total);
                    assert_eq!(s.matched, s.mask);
                    assert!(s.turns >= s.total && s.turns <= 2 * s.total);
                    assert!(s.advice.is_none() && !s.ready);
                }
            }
        }
    }

    #[test]
    fn first_flip_does_not_block_an_immediate_second_pick() {
        let mut ctx = context(true, 0, 51);
        let (pairs, mut r) = player(ctx);
        let first = 0;
        let second = (1..SLOTS)
            .find(|&i| pairs.deal[i] == pairs.deal[first])
            .unwrap();
        ctx.tick = PREVIEW - 2;
        select(&mut ctx, &pairs, &mut r, Some(first as u8));
        assert_eq!(r.pairs.first, None);
        select(&mut ctx, &pairs, &mut r, Some(first as u8));
        let s = pairs.state(ctx, &r);
        assert_eq!(s.first, Some(0));
        assert!(!s.can_pick(0) && s.can_pick(second as u8));
        assert_eq!(s.flip[first], 0.);
        select(&mut ctx, &pairs, &mut r, Some(second as u8));
        let s = pairs.state(ctx, &r);
        assert_eq!((s.found, s.turns, s.feedback), (1, 1, 1));
        assert!(s.flip[first] > s.flip[second] && s.flip[first] < 1.);
        assert!(!s.ready);
        for _ in 0..s.remaining {
            select(&mut ctx, &pairs, &mut r, Some(0));
        }
        let s = pairs.state(ctx, &r);
        assert!(s.ready && s.first.is_none() && s.second.is_none());
        assert!(!s.can_pick(0) && !s.can_pick(second as u8));
        assert_eq!(s.cards[first], s.cards[second]);
        assert_eq!(s.flip[second], 1.);
    }

    #[test]
    fn holes_duplicates_and_waiting_taps_do_not_turn_other_cards() {
        let mut ctx = context(true, 0, 66);
        ctx.help = true;
        let (pairs, mut r) = player(ctx);
        let shown: Vec<_> = r
            .pairs
            .known
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.map(|_| i as u8))
            .collect();
        ctx.tick = PREVIEW;
        for i in [4, 9, 24, 255] {
            select(&mut ctx, &pairs, &mut r, Some(i));
        }
        assert!(r.pairs.first.is_none());
        select(&mut ctx, &pairs, &mut r, Some(shown[0]));
        select(&mut ctx, &pairs, &mut r, Some(shown[0]));
        assert_eq!(r.pairs.turns, 0);
        assert!(pairs.state(ctx, &r).advice.is_none());
        select(&mut ctx, &pairs, &mut r, Some(shown[1]));
        let s = pairs.state(ctx, &r);
        assert_eq!((s.found, s.feedback, s.turns), (0, -1, 1));
        assert_eq!(s.flip[usize::from(shown[1])], 0.);
        for _ in 1..s.remaining {
            select(&mut ctx, &pairs, &mut r, Some(shown[2]));
        }
        select(&mut ctx, &pairs, &mut r, None);
        let closed = pairs.state(ctx, &r);
        assert!(closed.ready && closed.cards == [None; SLOTS]);
        assert!(closed.advice.is_none());
        assert_eq!(closed.turns, 1);
    }

    #[test]
    fn hidden_permutation_cannot_change_the_next_rival_decision() {
        let mut ctx = context(false, 2, 21);
        let mut a = Runner::new(7, ctx);
        let table = Pairs::new(ctx, std::slice::from_mut(&mut a));
        let mut b = a.clone();
        ctx.tick = a.pairs.next;
        let s = table.state(ctx, &a);
        let i = usize::from(Pairs::bot_pick(&s, &a.pairs.known, &a.brain).unwrap());
        let j = (0..SLOTS)
            .find(|&j| {
                a.pairs.known[j].is_none()
                    && table.deal[j].is_some()
                    && table.deal[j] != table.deal[i]
            })
            .unwrap();
        let mut swapped = table.clone();
        swapped.deal.swap(i, j);
        assert_eq!(s, swapped.state(ctx, &b));
        table.step(ctx, &mut a, Input::default());
        swapped.step(ctx, &mut b, Input::default());
        assert_eq!(a.pairs.first, b.pairs.first);
        assert_ne!(a.pairs.known[i], b.pairs.known[i]);
    }

    #[test]
    fn rivals_finish_without_touching_an_idle_players_memory() {
        for rookie in [true, false] {
            for variant in 0..3 {
                let mut ctx = context(rookie, variant, 31);
                let mut all = NUMBERS.map(|id| Runner::new(id, ctx));
                let pairs = Pairs::new(ctx, &mut all);
                let mut reverse = all.clone();
                let preview = all[0].pairs.known;
                for tick in 1..=ctx.choose(65, 55) * HZ {
                    ctx.tick = tick;
                    for r in all.iter_mut().chain(reverse.iter_mut().rev()) {
                        pairs.step(ctx, r, Input::default());
                    }
                    if all[1..].iter().all(|r| r.finished) {
                        break;
                    }
                }
                assert_eq!(all[0].pairs.known, preview);
                assert_eq!(all[0].pairs.found, 0);
                for (a, b) in all[1..].iter().zip(&reverse[1..]) {
                    assert!(a.finished);
                    assert_eq!(a.finish_tick, b.finish_tick);
                    assert_eq!(pairs.state(ctx, a), pairs.state(ctx, b));
                }
            }
        }
    }
}
