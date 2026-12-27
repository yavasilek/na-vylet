use super::*;

// 20 samples/s. Quantized centimetres keep a five-minute training run under
// 40 KiB in RAM. The last sample is always the actual finish, even mid-stride.
const STRIDE: u32 = 3;
const MAX_TICKS: u32 = 300 * HZ;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ghost {
    version: u32,
    pub arena: ArenaId,
    pub difficulty: Difficulty,
    pub seed: u64,
    pub variant: u8,
    pub assistance: bool,
    pub ticks: u32,
    pub timer: bool,
    samples: Vec<[i16; 3]>,
    // Compare throws and saves by score, without obstructing the court or goal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hit_ticks: Vec<u32>,
}
fn quantize(r: &Runner) -> [i16; 3] {
    [r.x, r.y, r.z].map(|v| (v * 100.).round() as i16)
}
impl Ghost {
    pub fn hits_at(&self, tick: u32) -> usize {
        self.hit_ticks.partition_point(|t| *t <= tick)
    }
    pub fn compatible(&self, game: &Session) -> bool {
        let same_layout = self.seed == game.seed
            || matches!(self.arena, ArenaId::LavaRise | ArenaId::SweepFinal)
            || (self.arena == ArenaId::RopeRun && self.variant != 2);
        game.kind == PlayKind::Training
            && self.version == RULES_VERSION
            && self.arena == game.arena
            && self.difficulty == game.difficulty
            && self.variant == game.variant
            && same_layout
            && self.assistance == game.assistance
            && self.timer == game.timer_enabled()
            && self.ticks > 0
            && self.ticks <= MAX_TICKS
            && self.samples.len() == 1 + self.ticks.div_ceil(STRIDE) as usize
    }
    pub fn pose(&self, tick: f32) -> Option<[f32; 3]> {
        if !tick.is_finite() || tick < 0. || tick > self.ticks as f32 || self.ticks > MAX_TICKS {
            return None;
        }
        let from = tick as u32 / STRIDE;
        let start = from * STRIDE;
        let length = (self.ticks - start).clamp(1, STRIDE);
        let alpha = (tick - start as f32) / length as f32;
        let first = self.samples.get(from as usize)?;
        let second = self.samples.get(from as usize + 1).unwrap_or(first);
        Some(std::array::from_fn(|i| {
            (first[i] as f32 + (second[i] as f32 - first[i] as f32) * alpha) * 0.01
        }))
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Recording {
    samples: Vec<[i16; 3]>,
    hit_ticks: Vec<u32>,
}
impl Recording {
    pub fn sample(&mut self, r: &Runner, tick: u32) {
        if tick <= MAX_TICKS && tick.is_multiple_of(STRIDE) {
            self.samples.push(quantize(r));
        }
        let hits = r
            .toss
            .hits
            .max(r.keeper.saves)
            .max(r.tower.placed)
            .max(r.balloons.popped);
        if tick <= MAX_TICKS && hits > self.hit_ticks.len() {
            self.hit_ticks.push(tick);
        }
    }
    pub fn rewind(&mut self, tick: u32) {
        self.samples.truncate(1 + (tick / STRIDE) as usize);
        self.hit_ticks.retain(|t| *t <= tick);
    }
    pub fn finish(&self, game: &Session) -> Option<Ghost> {
        if game.kind != PlayKind::Training
            || game.outcome != RoundOutcome::Completed
            || game.tick > MAX_TICKS
        {
            return None;
        }
        let mut samples = self.samples.clone();
        if !game.tick.is_multiple_of(STRIDE) {
            samples.push(quantize(&game.runners[0]));
        }
        Some(Ghost {
            version: RULES_VERSION,
            arena: game.arena,
            difficulty: game.difficulty,
            seed: game.seed,
            variant: game.variant,
            assistance: game.assistance,
            ticks: game.tick,
            timer: game.timer_enabled(),
            samples,
            hit_ticks: self.hit_ticks.clone(),
        })
    }
}
