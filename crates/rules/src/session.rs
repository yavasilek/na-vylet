use super::*;

/// Signals tied to the player's surroundings, independent of HUD wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseCue {
    Countdown(u32),
    Stop,
    Jump,
    Landing,
}

#[derive(Clone, Debug)]
enum Course {
    Lava(lava::Track),
    Bridge(bridge::Bridge),
    Sweep(jump::Sweep),
    Stop(signal::Signal),
    Rope(jump::Ropes),
    Maze(maze::Maze),
    Floor(floor::Floor),
    Penta(penta::Penta),
    Stars(stars::Stars),
    Toss(toss::Toss),
    Slalom(slalom::Slalom),
    Keeper(keeper::Keeper),
    Tower(tower::Tower),
    Balloons(balloons::Balloons),
    Lander(lander::Lander),
    Circuit(circuit::Circuit),
    Treasure(treasure::Treasure),
    Pairs(pairs::Pairs),
    Fire(fire::Fire),
    Penguin(penguin::Penguin),
    Boat(boat::Boat),
    Cream(cream::Cream),
    Golf(golf::Golf),
    Traffic(traffic::Traffic),
    Trail(trail::Trail),
    Fruit(fruit::Orchard),
    Beacon(beacon::Beacon),
    Crystal(crystal::Crystal),
}

#[derive(Clone, Debug)]
struct Snapshot {
    tick: u32,
    runners: Vec<Runner>,
    checkpoint: f32,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub arena: ArenaId,
    pub difficulty: Difficulty,
    pub seed: u64,
    pub variant: u8,
    pub kind: PlayKind,
    pub round: u8,
    pub tick: u32,
    pub outcome: RoundOutcome,
    pub cap: u8,
    pub qualified: Vec<u8>,
    pub runners: Vec<Runner>,
    pub assistance: bool,
    playlist: [ArenaId; 3],
    shuffle: bool,
    timer: bool,
    limit: u32,
    round_seed: u64,
    course: Course,
    checkpoint: Option<Snapshot>,
    recording: ghost::Recording,
}

impl Session {
    pub fn training(arena: ArenaId, difficulty: Difficulty, seed: u64, variant: u8) -> Self {
        Self::start(
            [arena; 3],
            difficulty,
            seed,
            variant,
            PlayKind::Training,
            &[PLAYER],
            1,
        )
    }
    pub fn tournament(difficulty: Difficulty, seed: u64, shuffle: bool) -> Self {
        let mut list = lava::config().tournament.fixed_playlist;
        let mut variant = 0;
        if shuffle {
            let mut arenas = ArenaId::ALL;
            arenas.sort_unstable_by_key(|a| mix(seed, *a as u64 + 74));
            for (i, arena) in arenas
                .into_iter()
                .filter(|a| *a != ArenaId::SweepFinal)
                .take(2)
                .enumerate()
            {
                list[i] = arena;
            }
            variant = (mix(seed, 98) % 3) as u8;
        }
        let count = lava::config().tournament.start_count;
        let mut game = Self::start(
            list,
            difficulty,
            seed,
            variant,
            PlayKind::Tournament,
            &NUMBERS[..count],
            1,
        );
        game.shuffle = shuffle;
        game
    }
    fn start(
        playlist: [ArenaId; 3],
        difficulty: Difficulty,
        seed: u64,
        variant: u8,
        kind: PlayKind,
        ids: &[u8],
        round: u8,
    ) -> Self {
        let arena = playlist[round as usize - 1];
        let variant = variant % 3;
        // Practice after losing a later stage must recreate exactly its layout.
        // The stage number is not part of the arena's random stream.
        // Keep the original eight random streams compatible with saved ghosts.
        let stream = match arena {
            ArenaId::StarHunt => 500 + 2 * variant as u64,
            ArenaId::BallToss => 501 + 2 * variant as u64,
            ArenaId::IceSlalom => 600 + 2 * variant as u64,
            ArenaId::GoalKeeper => 601 + 2 * variant as u64,
            ArenaId::TowerStack => 700 + 2 * variant as u64,
            ArenaId::BalloonPop => 701 + 2 * variant as u64,
            ArenaId::MoonLanding => 800 + 2 * variant as u64,
            ArenaId::PowerGrid => 801 + 2 * variant as u64,
            ArenaId::SeaTreasure => 900 + 2 * variant as u64,
            ArenaId::FindPairs => 901 + 2 * variant as u64,
            ArenaId::FireCrew => 1000 + 2 * variant as u64,
            ArenaId::IcePenguin => 1001 + 2 * variant as u64,
            ArenaId::RescueBoat => 1100 + 2 * variant as u64,
            ArenaId::IceCream => 1101 + 2 * variant as u64,
            ArenaId::MiniGolf => 1200 + 2 * variant as u64,
            ArenaId::TrafficJam => 1201 + 2 * variant as u64,
            ArenaId::FlowerTrail => 1300 + 2 * variant as u64,
            ArenaId::FruitRush => 1301 + 2 * variant as u64,
            ArenaId::LightBeam => 1400 + 2 * variant as u64,
            ArenaId::CrystalBounce => 1401 + 2 * variant as u64,
            _ => 78 + arena as u64 + 8 * variant as u64,
        };
        let round_seed = mix(seed, stream);
        let rookie = difficulty == Difficulty::Rookie;
        let free = kind == PlayKind::Training && rookie;
        let ctx = Context {
            seed: round_seed,
            rookie,
            variant,
            tick: 0,
            free,
            help: false,
        };
        let mut runners: Vec<_> = ids.iter().copied().map(|id| Runner::new(id, ctx)).collect();
        // Player-first for the public API. All tie-breaks use seed + number.
        runners.sort_by_key(|r| (r.id != PLAYER, r.id));
        let cap = if kind == PlayKind::Training {
            1
        } else {
            lava::config().tournament.qualifier_caps[round as usize - 1].min(ids.len() as u8)
        };
        let (course, seconds) = match arena {
            ArenaId::LavaRise => {
                let track = lava::Track::new(ctx);
                let secs = track.mode.round_seconds;
                for r in &mut runners {
                    track.place(r);
                }
                (Course::Lava(track), secs)
            }
            ArenaId::MemoryBridge => (Course::Bridge(bridge::Bridge::new(ctx)), ctx.choose(45, 32)),
            ArenaId::SweepFinal => (Course::Sweep(jump::Sweep::new(ctx, &mut runners)), 30),
            ArenaId::StopGo => (
                Course::Stop(signal::Signal::new(ctx, &mut runners)),
                ctx.choose(40, 36),
            ),
            ArenaId::RopeRun => (Course::Rope(jump::Ropes::new(ctx, &mut runners)), 40),
            ArenaId::ChaseMaze => (
                Course::Maze(maze::Maze::new(ctx, &mut runners)),
                ctx.choose(60, 50),
            ),
            ArenaId::SymbolFloor => (Course::Floor(floor::Floor::new(ctx, &mut runners)), 0),
            ArenaId::Pentasprint => (
                Course::Penta(penta::Penta::new(ctx, &mut runners)),
                ctx.choose(70, 55),
            ),
            ArenaId::StarHunt => (
                Course::Stars(stars::Stars::new(ctx, &mut runners)),
                ctx.choose(60, 45),
            ),
            ArenaId::BallToss => (
                Course::Toss(toss::Toss::new(ctx, &mut runners)),
                ctx.choose(55, 45),
            ),
            ArenaId::IceSlalom => (
                Course::Slalom(slalom::Slalom::new(ctx, &mut runners)),
                ctx.choose(55, 45),
            ),
            ArenaId::GoalKeeper => (
                Course::Keeper(keeper::Keeper::new(ctx, &mut runners)),
                ctx.choose(55, 45),
            ),
            ArenaId::TowerStack => (
                Course::Tower(tower::Tower::new(ctx, &mut runners)),
                ctx.choose(55, 45),
            ),
            ArenaId::BalloonPop => (
                Course::Balloons(balloons::Balloons::new(ctx, &mut runners)),
                ctx.choose(55, 45),
            ),
            ArenaId::MoonLanding => (
                Course::Lander(lander::Lander::new(ctx, &mut runners)),
                ctx.choose(60, 50),
            ),
            ArenaId::SeaTreasure => (
                Course::Treasure(treasure::Treasure::new(ctx, &mut runners)),
                ctx.choose(60, 50),
            ),
            ArenaId::FindPairs => (
                Course::Pairs(pairs::Pairs::new(ctx, &mut runners)),
                ctx.choose(65, 55),
            ),
            ArenaId::FireCrew => (
                Course::Fire(fire::Fire::new(ctx, &mut runners)),
                ctx.choose(55, 45),
            ),
            ArenaId::IcePenguin => (
                Course::Penguin(penguin::Penguin::new(ctx, &mut runners)),
                ctx.choose(65, 55),
            ),
            ArenaId::RescueBoat => (Course::Boat(boat::Boat::new(ctx, &mut runners)), 55),
            ArenaId::IceCream => (Course::Cream(cream::Cream::new(ctx)), 55),
            ArenaId::MiniGolf => (
                Course::Golf(golf::Golf::new(ctx, &mut runners)),
                ctx.choose(75, 65),
            ),
            ArenaId::TrafficJam => (
                Course::Traffic(traffic::Traffic::new(ctx, &mut runners)),
                ctx.choose(60, 50),
            ),
            ArenaId::FlowerTrail => (
                Course::Trail(trail::Trail::new(ctx, &mut runners)),
                ctx.choose(75, 65),
            ),
            ArenaId::FruitRush => (Course::Fruit(fruit::Orchard::new(ctx)), 50),
            ArenaId::LightBeam => (Course::Beacon(beacon::Beacon::new(ctx)), ctx.choose(65, 55)),
            ArenaId::CrystalBounce => (
                Course::Crystal(crystal::Crystal::new(ctx)),
                ctx.choose(65, 60),
            ),
            ArenaId::PowerGrid => (
                Course::Circuit(circuit::Circuit::new(ctx, &mut runners)),
                ctx.choose(75, 65),
            ),
        };
        let checkpoint =
            (arena == ArenaId::LavaRise && kind == PlayKind::Training).then(|| Snapshot {
                tick: 0,
                runners: runners.clone(),
                checkpoint: 0.,
            });
        let mut recording = ghost::Recording::default();
        if kind == PlayKind::Training {
            recording.sample(&runners[0], 0);
        }
        Self {
            arena,
            difficulty,
            seed,
            variant,
            kind,
            round,
            tick: 0,
            outcome: RoundOutcome::Running,
            cap,
            qualified: Vec::with_capacity(cap as usize),
            runners,
            assistance: false,
            playlist,
            shuffle: false,
            timer: !free,
            limit: seconds * HZ,
            round_seed,
            course,
            checkpoint,
            recording,
        }
    }
    pub fn next_round(&mut self) -> bool {
        let repeat = self.outcome == RoundOutcome::Rematch;
        if self.kind != PlayKind::Tournament
            || !(repeat || (self.outcome == RoundOutcome::Qualified && self.round < 3))
        {
            return false;
        }
        let round = if repeat { self.round } else { self.round + 1 };
        let variant = if self.shuffle {
            (mix(self.seed, 97 + round as u64) % 3) as u8
        } else {
            0
        };
        let mut next = Self::start(
            self.playlist,
            self.difficulty,
            self.seed,
            variant,
            self.kind,
            &self.qualified,
            round,
        );
        next.shuffle = self.shuffle;
        if repeat && let Course::Sweep(s) = &mut next.course {
            s.tiebreak(&mut next.runners);
        }
        *self = next;
        true
    }
    pub fn next_arena(&self) -> Option<ArenaId> {
        match self.outcome {
            RoundOutcome::Rematch => Some(self.arena),
            RoundOutcome::Qualified => self.playlist.get(self.round as usize).copied(),
            _ => None,
        }
    }
    pub fn set_timer(&mut self, enabled: bool) {
        if self.kind == PlayKind::Training && self.tick == 0 {
            self.timer = enabled;
        }
    }
    pub fn timer_enabled(&self) -> bool {
        self.timer
    }
    pub fn ghost(&self) -> Option<Ghost> {
        self.recording.finish(self)
    }
    pub fn set_assistance(&mut self, enabled: bool) {
        if self.kind == PlayKind::Training && self.tick == 0 {
            self.assistance = enabled;
        }
    }
    pub fn restore_checkpoint(&mut self) -> bool {
        let Some(snapshot) = self.checkpoint.as_ref() else {
            return false;
        };
        self.tick = snapshot.tick;
        self.recording.rewind(snapshot.tick);
        self.runners.clone_from(&snapshot.runners);
        for r in &mut self.runners {
            r.run = Default::default();
        }
        self.qualified.clear();
        self.outcome = RoundOutcome::Running;
        true
    }
    fn ctx(&self) -> Context {
        Context {
            seed: self.round_seed,
            variant: self.variant,
            rookie: self.difficulty == Difficulty::Rookie,
            tick: self.tick,
            free: self.kind == PlayKind::Training
                && !self.timer
                && self.difficulty == Difficulty::Rookie,
            help: self.assistance,
        }
    }
    pub fn step(&mut self, mut input: Input) {
        if self.outcome != RoundOutcome::Running {
            return;
        }
        let bound = if self.arena == ArenaId::MiniGolf {
            if !input.x.is_finite() || !input.forward.is_finite() {
                input.tap = false;
            }
            golf::EDGE
        } else {
            1.
        };
        for axis in [&mut input.x, &mut input.forward] {
            *axis = if axis.is_finite() {
                axis.clamp(-bound, bound)
            } else {
                0.
            };
        }
        if self.arena != ArenaId::Pentasprint {
            input.side = input.side.signum();
        }
        self.advance(input);
        if self.kind == PlayKind::Training {
            self.recording.sample(&self.runners[0], self.tick);
        }
        // The world keeps running with the very same control and collision rules.
        while self.outcome == RoundOutcome::Running && self.runners[0].finished {
            self.advance(Input::default());
        }
    }
    fn advance(&mut self, input: Input) {
        self.tick = self.tick.saturating_add(1);
        let ctx = self.ctx();
        let before = self.runners[0].s;
        let deadline = self.timer.then_some(self.limit);
        match &mut self.course {
            Course::Lava(track) => {
                let lava = track.lava(ctx, self.runners[0].s);
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input, lava);
                }
                let player = &self.runners[0];
                if let Some(saved) = &mut self.checkpoint
                    && player.active()
                    && let Some(point) =
                        track.checkpoint(ctx, before, player.s, saved.checkpoint, deadline)
                {
                    *saved = Snapshot {
                        tick: self.tick,
                        runners: self.runners.clone(),
                        checkpoint: point,
                    };
                }
            }
            Course::Bridge(path) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    path.step(ctx, r, input, deadline);
                }
            }
            Course::Sweep(beam) => {
                self.outcome = beam.step(
                    ctx,
                    &mut self.runners,
                    input,
                    &mut self.qualified,
                    self.kind == PlayKind::Training,
                );
                return;
            }
            Course::Stop(signal) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    signal.step(ctx, r, input);
                }
            }
            Course::Rope(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Maze(maze) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    maze.step(ctx, r, input);
                }
            }
            Course::Floor(floor) => {
                let open = self.cap - self.qualified.len() as u8;
                floor.step(ctx, &mut self.runners, input, open);
            }
            Course::Penta(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Stars(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Toss(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Slalom(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Keeper(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Tower(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Balloons(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Lander(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Treasure(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Penguin(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Boat(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Cream(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Golf(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Traffic(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Trail(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Beacon(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Crystal(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Fruit(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Fire(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Pairs(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
            Course::Circuit(track) => {
                for r in self.runners.iter_mut().filter(|r| r.active()) {
                    track.step(ctx, r, input);
                }
            }
        }
        self.resolve();
    }
    fn resolve(&mut self) {
        // Crossings beat timeout, including the last legal tick. Never depend on
        // entity traversal order when several feet crossed in the same tick.
        let mut finishers = [0_usize; 12];
        let mut count = 0;
        for (index, r) in self.runners.iter().enumerate() {
            if r.finish_tick == Some(self.tick) {
                finishers[count] = index;
                count += 1;
            }
        }
        finishers[..count].sort_unstable_by(|&a, &b| {
            let a = &self.runners[a];
            let b = &self.runners[b];
            a.finish_fraction
                .total_cmp(&b.finish_fraction)
                .then(a.start_order.cmp(&b.start_order))
        });
        for &index in &finishers[..count] {
            let r = &mut self.runners[index];
            if self.qualified.len() < self.cap as usize {
                self.qualified.push(r.id);
            } else {
                r.finish_tick = None;
                r.finished = false;
                r.lose(self.tick, LossReason::Places);
            }
        }
        let full = self.qualified.len() >= self.cap as usize;
        for r in self.runners.iter_mut().filter(|r| r.active()) {
            if full {
                r.lose(self.tick, LossReason::Places);
            } else if self.timer
                && self.limit != 0
                && self.tick.saturating_add(r.bridge.timer_penalty()) >= self.limit
            {
                r.lose(self.tick, LossReason::Timeout);
            }
        }
        if let Some(loss) = self.runners[0].lost {
            self.outcome = if self.kind == PlayKind::Tournament
                && self.qualified.is_empty()
                && self.runners.iter().all(|r| !r.alive)
            {
                RoundOutcome::Nobody
            } else {
                RoundOutcome::Lost(loss)
            };
        } else if self.runners[0].finished && self.runners.iter().all(|r| !r.active()) {
            self.outcome = if self.kind == PlayKind::Training {
                RoundOutcome::Completed
            } else if self.qualified.len() == 1 {
                RoundOutcome::Champion
            } else {
                RoundOutcome::Qualified
            };
        }
    }
    pub fn seconds_left(&self) -> Option<u32> {
        match &self.course {
            Course::Floor(f) => Some(f.remaining(self.ctx()).div_ceil(HZ)),
            Course::Sweep(_) if self.kind == PlayKind::Tournament => {
                Some((45 * HZ).saturating_sub(self.tick).div_ceil(HZ))
            }
            Course::Sweep(_) => Some((30 * HZ).saturating_sub(self.tick).div_ceil(HZ)),
            _ if self.timer => Some(
                self.limit
                    .saturating_sub(self.tick)
                    .saturating_sub(self.runners[0].bridge.timer_penalty())
                    .div_ceil(HZ),
            ),
            _ => None,
        }
    }
    pub fn track(&self, s: f32) -> (f32, f32) {
        match &self.course {
            Course::Lava(t) => t.track(s),
            _ => (0., 0.),
        }
    }
    pub fn track_width(&self) -> f32 {
        lava::config().track.width_m
    }
    pub fn track_length(&self) -> f32 {
        lava::config().track.finish_s_m
    }
    pub fn safe_d(&self, s: f32) -> f32 {
        match &self.course {
            Course::Lava(t) => t.safe_d(s, self.tick),
            _ => 0.,
        }
    }
    pub fn lava_y(&self) -> f32 {
        match &self.course {
            Course::Lava(t) => t.lava(self.ctx(), self.runners[0].s),
            _ => -1.,
        }
    }
    pub fn can_preview(&self) -> bool {
        self.bridge_state().is_some_and(|state| state.can_preview)
    }
    pub fn bridge_state(&self) -> Option<BridgeState> {
        let Course::Bridge(bridge) = &self.course else {
            return None;
        };
        Some(bridge.state(
            self.ctx(),
            &self.runners[0],
            self.timer.then_some(self.limit),
        ))
    }
    pub fn floor_state(&self) -> Option<FloorState> {
        let Course::Floor(floor) = &self.course else {
            return None;
        };
        Some(floor.state(self.ctx(), &self.runners[0]))
    }
    pub fn penta_state(&self) -> Option<PentaState> {
        let Course::Penta(penta) = &self.course else {
            return None;
        };
        Some(penta.state(self.ctx(), &self.runners[0]))
    }
    pub fn star_state(&self) -> Option<StarState> {
        let Course::Stars(track) = &self.course else {
            return None;
        };
        Some(track.state(self.ctx(), &self.runners[0]))
    }
    pub fn slalom_state(&self) -> Option<SlalomState> {
        let Course::Slalom(track) = &self.course else {
            return None;
        };
        Some(track.state(self.ctx(), &self.runners[0]))
    }
    pub fn tower_state(&self) -> Option<TowerState> {
        let Course::Tower(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn balloon_state(&self) -> Option<BalloonState> {
        let Course::Balloons(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn lander_state(&self) -> Option<LanderState> {
        let Course::Lander(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn treasure_state(&self) -> Option<TreasureState> {
        let Course::Treasure(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn fire_state(&self) -> Option<FireState> {
        let Course::Fire(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn penguin_state(&self) -> Option<PenguinState> {
        let Course::Penguin(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn boat_state(&self) -> Option<BoatState> {
        let Course::Boat(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn cream_state(&self) -> Option<CreamState> {
        let Course::Cream(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn golf_state(&self) -> Option<GolfState> {
        let Course::Golf(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn traffic_state(&self) -> Option<TrafficState> {
        let Course::Traffic(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn trail_state(&self) -> Option<TrailState> {
        let Course::Trail(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn beacon_state(&self) -> Option<BeaconState> {
        let Course::Beacon(t) = &self.course else {
            return None;
        };
        Some(t.state(&self.runners[0], self.ctx()))
    }
    pub fn crystal_state(&self) -> Option<CrystalState> {
        let Course::Crystal(t) = &self.course else {
            return None;
        };
        Some(t.state(&self.runners[0], self.ctx()))
    }
    pub fn fruit_state(&self) -> Option<FruitState> {
        let Course::Fruit(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn pairs_state(&self) -> Option<PairsState> {
        let Course::Pairs(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn circuit_state(&self) -> Option<CircuitState> {
        let Course::Circuit(t) = &self.course else {
            return None;
        };
        Some(t.state(self.ctx(), &self.runners[0]))
    }
    pub fn best_rival_score(&self) -> Option<usize> {
        self.runners.iter().skip(1).map(Runner::points).max()
    }
    pub fn keeper_state(&self) -> Option<KeeperState> {
        let Course::Keeper(track) = &self.course else {
            return None;
        };
        Some(track.state(self.ctx(), &self.runners[0]))
    }
    pub fn best_rival_saves(&self) -> Option<usize> {
        self.runners.iter().skip(1).map(|r| r.keeper.saves).max()
    }
    pub fn toss_state(&self) -> Option<TossState> {
        let Course::Toss(track) = &self.course else {
            return None;
        };
        Some(track.state(self.ctx(), &self.runners[0]))
    }
    pub fn signal_state(&self) -> Option<SignalState> {
        let Course::Stop(signal) = &self.course else {
            return None;
        };
        Some(signal.state(self.ctx(), &self.runners[0]))
    }
    pub fn rope_state(&self) -> Option<RopeState> {
        let Course::Rope(track) = &self.course else {
            return None;
        };
        Some(track.state(self.ctx(), &self.runners[0]))
    }
    pub fn sweep_step_radians(&self) -> f32 {
        match &self.course {
            Course::Sweep(t) => t.step_radians(self.tick),
            _ => 0.,
        }
    }
    pub fn course_cue(&self) -> Option<CourseCue> {
        let ctx = self.ctx();
        let r = &self.runners[0];
        if ctx.tick == 0 || r.rescue_ticks > 0 || self.outcome != RoundOutcome::Running {
            return None;
        }
        match &self.course {
            Course::Lava(t) => t.countdown(ctx).map(CourseCue::Countdown),
            Course::Stop(t) if t.light(ctx) == PartKind::Warning => Some(CourseCue::Stop),
            Course::Sweep(t) if t.jump_now(ctx, r) => Some(CourseCue::Jump),
            Course::Rope(t) if t.state(ctx, r).jump_now => Some(CourseCue::Jump),
            Course::Bridge(_) if r.bridge.landed_now(ctx) => Some(CourseCue::Landing),
            _ => None,
        }
    }

    pub fn hint(&self) -> String {
        let ctx = self.ctx();
        let r = &self.runners[0];
        match &self.course {
            Course::Lava(t) => t.hint(ctx, r),
            Course::Bridge(t) => t.hint(ctx, r),
            Course::Sweep(t) => t.hint(ctx, r),
            Course::Stop(t) => t.hint(ctx),
            Course::Rope(t) => t.hint(ctx, r),
            Course::Maze(t) => t.hint(ctx, r),
            Course::Floor(t) => t.hint(ctx),
            Course::Penta(t) => t.hint(ctx, r),
            Course::Stars(t) => t.hint(ctx, r),
            Course::Toss(t) => t.hint(ctx, r),
            Course::Slalom(t) => t.hint(ctx, r),
            Course::Keeper(t) => t.hint(ctx, r),
            Course::Tower(t) => t.hint(ctx, r),
            Course::Balloons(t) => t.hint(ctx, r),
            Course::Lander(t) => t.hint(ctx, r),
            Course::Circuit(t) => t.hint(ctx, r),
            Course::Treasure(t) => t.hint(ctx, r),
            Course::Pairs(t) => t.hint(ctx, r),
            Course::Fire(t) => t.hint(ctx, r),
            Course::Penguin(t) => t.hint(ctx, r),
            Course::Boat(t) => t.hint(ctx, r),
            Course::Cream(t) => t.hint(ctx, r),
            Course::Golf(t) => t.hint(ctx, r),
            Course::Traffic(t) => t.hint(ctx, r),
            Course::Trail(t) => t.hint(ctx, r),
            Course::Fruit(t) => t.hint(ctx, r),
            Course::Beacon(t) => t.hint(ctx, r),
            Course::Crystal(t) => t.hint(ctx, r),
        }
    }
    pub fn parts(&self) -> Vec<Part> {
        let mut result = Vec::new();
        self.write_parts(&mut result);
        result
    }
    pub fn write_parts(&self, parts: &mut Vec<Part>) {
        parts.clear();
        let ctx = self.ctx();
        let r = &self.runners[0];
        match &self.course {
            Course::Lava(t) => t.parts(ctx, r, parts),
            Course::Bridge(t) => t.parts(ctx, r, parts),
            Course::Sweep(t) => t.parts(ctx, r, parts),
            Course::Stop(t) => t.parts(ctx, parts),
            Course::Rope(t) => t.parts(ctx, r, parts),
            Course::Maze(t) => t.parts(ctx, r, parts),
            Course::Floor(t) => t.parts(ctx, parts),
            Course::Penta(t) => t.parts(ctx, parts),
            Course::Stars(t) => t.parts(ctx, r, parts),
            Course::Toss(t) => t.parts(ctx, r, parts),
            Course::Slalom(t) => t.parts(ctx, r, parts),
            Course::Keeper(t) => t.parts(ctx, r, parts),
            Course::Tower(t) => t.parts(ctx, r, parts),
            Course::Balloons(t) => t.parts(ctx, r, parts),
            Course::Lander(t) => t.parts(ctx, r, parts),
            Course::Circuit(t) => t.parts(ctx, r, parts),
            Course::Treasure(t) => t.parts(ctx, r, parts),
            Course::Pairs(t) => t.parts(ctx, r, parts),
            Course::Fire(t) => t.parts(ctx, r, parts),
            Course::Penguin(t) => t.parts(ctx, r, parts),
            Course::Boat(t) => t.parts(ctx, r, parts),
            Course::Cream(t) => t.parts(ctx, r, parts),
            Course::Golf(t) => t.parts(ctx, r, parts),
            Course::Traffic(t) => t.parts(ctx, r, parts),
            Course::Trail(t) => t.parts(ctx, r, parts),
            Course::Fruit(t) => t.parts(ctx, r, parts),
            Course::Beacon(t) => t.parts(ctx, r, parts),
            Course::Crystal(t) => t.parts(ctx, r, parts),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Difficulty::*;
    use RoundOutcome::*;

    #[test]
    fn final_tick_counts_a_crossing_before_timeout() {
        let mut g = Session::training(ArenaId::LavaRise, Pro, 5, 0);
        g.tick = g.limit - 1;
        g.runners[0].s = g.track_length() - 0.001;
        g.step(Input {
            held: true,
            forward: 1.,
            ..Default::default()
        });
        assert_eq!(g.outcome, Completed);
        assert_eq!(g.runners[0].finish_tick, Some(60 * HZ));
        let mut late = Session::training(ArenaId::LavaRise, Pro, 5, 0);
        late.tick = late.limit - 1;
        late.runners[0].s = late.track_length() - 0.001;
        late.step(Input::default());
        assert_eq!(late.outcome, Lost(LossReason::Timeout));
        assert_eq!(late.seconds_left(), Some(0));
    }

    #[test]
    fn dead_heat_uses_seed_order_and_one_finish_per_athlete() {
        let mut g = Session::tournament(Rookie, 1234, false);
        g.tick = 100;
        g.cap = 3;
        let mut tied = g.runners[1..].to_vec();
        tied.sort_by_key(|r| r.start_order);
        for r in &mut g.runners {
            r.finish(g.tick, 0.8);
        }
        g.runners[0].finish(g.tick, 0.5);
        g.resolve();
        assert_eq!(g.outcome, Qualified);
        assert_eq!(g.qualified, [PLAYER, tied[0].id, tied[1].id]);
        for _ in 0..500 {
            g.step(Input::default());
        }
        assert_eq!(g.qualified.len(), 3);
        assert!(g.next_round());
        assert_eq!(g.runners.len(), 3);
        assert_eq!(g.cap, 3);
        assert!(!g.next_round());
    }

    #[test]
    fn zero_or_one_finisher_never_revives_eliminated_runners() {
        let mut g = Session::tournament(Pro, 500, false);
        g.tick = g.limit;
        let mut sole = g.clone();
        g.resolve();
        assert_eq!(g.outcome, Nobody);
        assert!(g.qualified.is_empty());
        assert!(!g.next_round());
        sole.runners[0].finish(sole.tick, 1.);
        sole.resolve();
        assert_eq!(sole.outcome, Champion);
        assert_eq!(sole.qualified, [PLAYER]);
        assert!(!sole.next_round());
        let mut out = Session::tournament(Pro, 500, false);
        out.runners[0].lose(1, LossReason::Fall);
        out.tick = 1;
        out.runners[1].finish(1, 0.4);
        out.resolve();
        assert_eq!(out.outcome, Lost(LossReason::Fall));
        assert!(!out.next_round());
    }

    #[test]
    fn shuffled_arenas_are_distinct_and_practice_keeps_the_second_layout() {
        let mut seen = [false; ARENAS.len()];
        for seed in 0..100 {
            let mut g = Session::tournament(Pro, seed, true);
            let list = g.playlist;
            assert_ne!(list[0], list[1]);
            assert!(!list[..2].contains(&ArenaId::SweepFinal));
            assert_eq!(list[2], ArenaId::SweepFinal);
            seen[list[0] as usize] = true;
            seen[list[1] as usize] = true;
            g.outcome = Qualified;
            g.qualified = NUMBERS[..8].to_vec();
            assert!(g.next_round());
            let training = Session::training(g.arena, Pro, g.seed, g.variant);
            assert_eq!(g.round_seed, training.round_seed);
            assert_eq!(g.parts(), training.parts());
        }
        for a in ARENAS {
            assert_eq!(seen[a as usize], a != ArenaId::SweepFinal);
        }
    }

    #[test]
    fn fast_forward_is_the_same_simulation_as_watching_all_bots() {
        let mut full = Session::tournament(Rookie, 42, false);
        let mut quick = full.clone();
        let held = Input {
            held: true,
            ..Input::default()
        };
        while full.outcome == Running {
            full.advance(held);
        }
        while quick.outcome == Running {
            quick.step(held);
        }
        assert_eq!(full.tick, quick.tick);
        assert_eq!(full.qualified, quick.qualified);
        assert_eq!(full.outcome, quick.outcome);
        for (a, b) in full.runners.iter().zip(&quick.runners) {
            assert_eq!(
                (a.id, a.s, a.d, a.finish_tick, a.lost),
                (b.id, b.s, b.d, b.finish_tick, b.lost)
            );
        }
    }
}
