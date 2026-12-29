use rules::{ArenaId::*, Difficulty::*, RoundOutcome::*, *};
use std::collections::BTreeSet;

#[derive(Default)]
struct Driver {
    bridge: [i8; 10],
    seen: [Option<u8>; 25],
    last_hint: String,
    jump_sent: bool,
    maze_path: Vec<[f32; 2]>,
}
fn axes(x: f32, s: f32) -> Input {
    Input {
        held: true,
        x: x.clamp(-1., 1.),
        forward: s.clamp(-1., 1.),
        ..Input::default()
    }
}
impl Driver {
    fn input(&mut self, g: &Session) -> Input {
        let p = &g.runners[0];
        let hint = g.hint();
        let changed = hint != self.last_hint;
        self.last_hint.clone_from(&hint);
        match g.arena {
            LavaRise => {
                let correction = if g.difficulty == Rookie {
                    0.
                } else {
                    (g.safe_d(p.s + 2.6 / 60.) - p.d) * 20.
                };
                axes(correction, 1.)
            }
            MemoryBridge => {
                let row = (p.s / 2.2).round() as usize;
                if p.y > 0. || row >= self.bridge.len() {
                    return Input::default();
                }
                for part in g
                    .parts()
                    .into_iter()
                    .filter(|part| part.kind == PartKind::Safe)
                {
                    let index = (-part.center[2] / 2.2).round() as usize - 1;
                    self.bridge[index] = part.center[0].signum() as i8;
                }
                let can_choose = hint != "Запоминай путь" && self.bridge[row] != 0;
                Input {
                    tap: can_choose,
                    side: self.bridge[row],
                    ..Input::default()
                }
            }
            SweepFinal | RopeRun => Input {
                tap: changed && hint == "Прыгай!",
                ..Input::default()
            },
            StopGo => Input {
                held: hint == "Удерживай и беги",
                ..Input::default()
            },
            SymbolFloor => {
                let name = ["Круг", "Ромб", "Крест", "Звезда"];
                let accepted = hint.split(" → ").next().unwrap();
                let nearest = g
                    .parts()
                    .into_iter()
                    .filter_map(|part| {
                        if let PartKind::Symbol(i) = part.kind
                            && part.center[1] < 0.1
                            && accepted.contains(name[i as usize])
                        {
                            let delta = (part.center[0] - p.x, -part.center[2] - p.s);
                            Some((delta, delta.0.hypot(delta.1)))
                        } else {
                            None
                        }
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some(((x, s), _)) = nearest {
                    axes(x * 10., s * 10.)
                } else {
                    Input::default()
                }
            }
            StarHunt => {
                let state = g.star_state().unwrap();
                let nearest = (0..state.total)
                    .filter(|i| state.mask & (1 << i) == 0)
                    .min_by_key(|&i| {
                        let [x, _, z] = state.positions[i];
                        ((p.x - x).hypot(p.z - z) * 1000.) as u32
                    });
                Input {
                    tile: state.target.is_none().then_some(nearest.unwrap_or(8) as u8),
                    ..Input::default()
                }
            }
            IceSlalom => axes(g.slalom_state().unwrap().target, 0.),
            TowerStack => {
                let t = g.tower_state().unwrap();
                Input {
                    tap: t.can_drop && t.perfect,
                    ..Input::default()
                }
            }
            MoonLanding => Input {
                held: g.lander_state().unwrap().brake,
                ..Input::default()
            },
            SeaTreasure => {
                let s = g.treasure_state().unwrap();
                Input {
                    x: s.target,
                    tap: s.can_aim && !s.blocked,
                    ..Input::default()
                }
            }
            FireCrew => Input {
                held: true,
                tile: g.fire_state().unwrap().target,
                ..Input::default()
            },
            IcePenguin => {
                let s = g.penguin_state().unwrap();
                Input {
                    tile: if s.ready { s.next_slide() } else { None },
                    ..Input::default()
                }
            }
            RescueBoat => Input {
                tile: Some((g.boat_state().unwrap().bunny * 100.).round() as u8),
                ..Input::default()
            },
            IceCream => {
                let s = g.cream_state().unwrap();
                Input {
                    tile: s.target.filter(|_| s.can_scoop),
                    ..Input::default()
                }
            }
            MiniGolf => {
                let s = g.golf_state().unwrap();
                let [x, forward] = s.target.unwrap_or_default();
                Input {
                    tap: s.can_shoot,
                    x,
                    forward,
                    ..Input::default()
                }
            }
            TrafficJam => Input {
                tile: g.traffic_state().unwrap().target,
                ..Input::default()
            },
            FlowerTrail => Input {
                tile: g.trail_state().unwrap().target,
                ..Input::default()
            },
            FruitRush => {
                let mask = g.fruit_state().unwrap().ripe_mask();
                Input {
                    tile: (mask != 0).then_some(0x80 | mask),
                    ..Input::default()
                }
            }
            FindPairs => {
                let s = g.pairs_state().unwrap();
                for (known, visible) in self.seen.iter_mut().zip(s.cards) {
                    if visible.is_some() {
                        *known = visible;
                    }
                }
                Input {
                    tile: s.next_pick(&self.seen),
                    ..Input::default()
                }
            }
            PowerGrid => Input {
                tile: g.circuit_state().unwrap().next_turn(),
                ..Input::default()
            },
            BalloonPop => {
                let b = g.balloon_state().unwrap();
                let i = b.symbols.iter().position(|&n| n == b.target).unwrap();
                Input {
                    tile: b.can_pop.then_some(i as u8),
                    ..Input::default()
                }
            }
            GoalKeeper => {
                let k = g.keeper_state().unwrap();
                Input {
                    tap: k.can_move && k.target.is_some() && k.choice != k.target,
                    side: k.target.unwrap_or(0),
                    ..Input::default()
                }
            }
            BallToss => Input {
                tap: g.toss_state().unwrap().on_target,
                ..Input::default()
            },
            Pentasprint => {
                if hint != "Прыгай!" {
                    self.jump_sent = false;
                }
                match hint.as_str() {
                    "Удерживай на зелёный" | "Беги к финишу" => {
                        axes(0., 1.)
                    }
                    "Уйди влево" => axes(-1., 0.),
                    "Уйди вправо" => axes(1., 0.),
                    "Прыгай!" if !self.jump_sent => {
                        self.jump_sent = true;
                        Input {
                            tap: true,
                            ..Input::default()
                        }
                    }
                    "Нажми слева" | "Нажми справа" => Input {
                        tap: changed,
                        side: if hint.ends_with("слева") { -1 } else { 1 },
                        ..Input::default()
                    },
                    _ => Input::default(),
                }
            }
            ChaseMaze => {
                if g.tick == 0 {
                    self.maze_path = path_from_walls(g);
                }
                if let Some(&[x, s]) = self.maze_path.last() {
                    let (dx, ds) = (x - p.x, s - p.s);
                    if dx.hypot(ds) < 0.02 {
                        self.maze_path.pop();
                    }
                    return axes(dx * 17., ds * 17.);
                }
                axes(0., 1.)
            }
        }
    }
}
// Independent BFS using the exact wall geometry exposed to the renderer.
fn path_from_walls(g: &Session) -> Vec<[f32; 2]> {
    use std::collections::{BTreeMap, VecDeque};
    let parts = g.parts();
    let n = if g.difficulty == Rookie { 7 } else { 11 };
    let mut queue = VecDeque::from([(0_i32, 0_i32)]);
    let mut came = BTreeMap::from([((0, 0), (0, 0))]);
    while let Some((x, s)) = queue.pop_front() {
        if parts.iter().any(|p| {
            p.kind == PartKind::Finish && p.center[0] == x as f32 && p.center[2] == -s as f32
        }) {
            let mut at = (x, s);
            let mut route = Vec::new();
            while at != (0, 0) {
                route.push([at.0 as f32, at.1 as f32]);
                at = came[&at];
            }
            return route;
        }
        for (dx, ds) in [(0, 2), (0, -2), (2, 0), (-2, 0)] {
            let to = (x + dx, s + ds);
            if to.0.abs() >= n || !(0..2 * n).contains(&to.1) || came.contains_key(&to) {
                continue;
            }
            let blocked = parts.iter().any(|p| {
                p.kind == PartKind::MazeWall
                    && p.center[0] == (x + dx / 2) as f32
                    && p.center[2] == -(s + ds / 2) as f32
            });
            if !blocked {
                came.insert(to, (x, s));
                queue.push_back(to);
            }
        }
    }
    panic!("No geometric route for {} / {}", g.seed, g.variant);
}
fn play(g: &mut Session) {
    let mut driver = Driver::default();
    for _ in 0..6000 {
        if g.outcome != Running {
            return;
        }
        g.step(driver.input(g));
    }
    panic!(
        "stalled in {:?} {:?}, variant {}, seed {}: {:?} {:?}",
        g.arena,
        g.difficulty,
        g.variant,
        g.seed,
        g.hint(),
        g.runners[0]
    );
}

#[test]
fn every_training_mode_can_be_completed_by_visible_cues() {
    for arena in ARENAS {
        for variant in 0..3 {
            for difficulty in [Pro, Rookie] {
                let mut g = Session::training(arena, difficulty, 447, variant);
                assert!(g.ghost().is_none());
                assert!(g.parts().iter().all(|p| p.size.into_iter().all(|v| v > 0.)));
                play(&mut g);
                assert_eq!(
                    g.outcome,
                    Completed,
                    "{arena:?} {variant} {difficulty:?} {:?} {}",
                    g.runners[0],
                    g.hint()
                );
                assert_eq!(g.qualified, [PLAYER]);
                assert!(!g.next_round());
                let ghost = g.ghost().unwrap();
                assert!(ghost.compatible(&g));
                let saved = serde_json::to_string(&ghost).unwrap();
                let loaded: Ghost = serde_json::from_str(&saved).unwrap();
                assert_eq!(ghost, loaded);
                assert!(ghost.pose(f32::NAN).is_none());
                assert!(ghost.pose(g.tick as f32 + 1.).is_none());
                assert!(ghost.pose(g.tick as f32 * 0.5).is_some());
                let [x, y, z] = ghost.pose(g.tick as f32).unwrap();
                let p = &g.runners[0];
                assert!(
                    (x - p.x).abs() < 0.006 && (y - p.y).abs() < 0.006 && (z - p.z).abs() < 0.006
                );
                g.assistance = true;
                assert!(!ghost.compatible(&g));
            }
        }
    }
}
#[test]
fn tournament_limits_id_uniqueness_and_survival() {
    let mut wins = [0, 0];
    for (idx, difficulty) in [Rookie, Pro].into_iter().enumerate() {
        for seed in 0..100 {
            let mut g = Session::tournament(difficulty, seed, seed >= 50);
            assert_eq!(g.runners.len(), 12);
            let mut seen = Vec::new();
            for stage in 1..=5 {
                let distinct: BTreeSet<_> = g.runners.iter().map(|r| r.id).collect();
                assert_eq!(distinct.len(), g.runners.len());
                assert!(distinct.contains(&PLAYER));
                if g.round < 3 {
                    assert!(!seen.contains(&g.arena));
                } else {
                    assert_eq!(g.arena, SweepFinal);
                }
                seen.push(g.arena);
                play(&mut g);
                assert!(g.ghost().is_none());
                assert!(g.qualified.len() <= g.cap as usize || g.outcome == Rematch);
                assert!(g.qualified.iter().all(|id| distinct.contains(id)));
                let ids: BTreeSet<_> = g.qualified.iter().copied().collect();
                assert_eq!(ids.len(), g.qualified.len());
                match g.outcome {
                    Champion => {
                        assert_eq!(g.qualified, [PLAYER]);
                        wins[idx] += 1;
                        break;
                    }
                    Lost(_) | Nobody => {
                        assert!(!ids.contains(&PLAYER));
                        break;
                    }
                    Qualified | Rematch => {
                        assert!(stage < 5);
                        let expected = g.next_arena().unwrap();
                        assert!(g.next_round());
                        assert_eq!(g.arena, expected);
                        assert_eq!(g.runners.iter().map(|r| r.id).collect::<BTreeSet<_>>(), ids);
                    }
                    outcome => panic!("unexpected {outcome:?}"),
                }
            }
        }
    }
    assert!(wins.iter().all(|&n| n > 0), "wins {wins:?}");
}
#[test]
fn no_unattended_cup_or_practice_medal() {
    for arena in ARENAS {
        for variant in 0..3 {
            for level in [Pro, Rookie] {
                let mut g = Session::training(arena, level, 92, variant);
                for _ in 0..5000 {
                    if g.outcome != Running {
                        break;
                    }
                    g.step(Input::default());
                }
                assert!(
                    !matches!(g.outcome, Champion | Completed | Qualified),
                    "{arena:?} {variant} {level:?}"
                );
            }
        }
    }
}
#[test]
fn checkpoint_rewind_discards_the_abandoned_ghost_segment() {
    let mut g = Session::training(LavaRise, Pro, 12, 0);
    let mut driver = Driver::default();
    while g.runners[0].s < 40. {
        g.step(driver.input(&g));
    }
    for _ in 0..60 {
        g.step(axes(1., 0.));
    }
    assert!(g.restore_checkpoint());
    let restored = g.tick;
    play(&mut g);
    let ghost = g.ghost().unwrap();
    assert!(ghost.compatible(&g));
    assert!(ghost.pose(restored as f32).unwrap()[2].abs() < 34.1);
    assert!((ghost.pose(ghost.ticks as f32).unwrap()[2] + 84.).abs() < 0.01);
    let other = Session::training(LavaRise, Pro, 77, 1);
    assert!(!ghost.compatible(&other));
}

#[test]
fn twenty_arenas_are_playable_across_100_seeds() {
    for seed in 0..100 {
        for arena in [
            ChaseMaze,
            SymbolFloor,
            StarHunt,
            BallToss,
            IceSlalom,
            GoalKeeper,
            TowerStack,
            BalloonPop,
            MoonLanding,
            PowerGrid,
            SeaTreasure,
            FindPairs,
            FireCrew,
            IcePenguin,
            RescueBoat,
            IceCream,
            MiniGolf,
            TrafficJam,
            FlowerTrail,
            FruitRush,
        ] {
            for variant in 0..3 {
                for difficulty in [Pro, Rookie] {
                    let mut g = Session::training(arena, difficulty, seed, variant);
                    g.set_timer(true);
                    g.runners[0].shields = 0;
                    play(&mut g);
                    assert_eq!(
                        g.outcome,
                        Completed,
                        "{arena:?} {difficulty:?} v{variant} seed {seed} s={} tick={} hint={}",
                        g.runners[0].s,
                        g.tick,
                        g.hint()
                    );
                }
            }
        }
    }
}

#[test]
fn idle_never_wins_on_a_shuffled_playlist() {
    for seed in 0..100 {
        for difficulty in [Rookie, Pro] {
            let mut game = Session::tournament(difficulty, seed, true);
            for _ in 0..5000 {
                if game.outcome != Running {
                    break;
                }
                game.step(Input::default());
            }
            assert!(
                matches!(game.outcome, Lost(_) | Nobody),
                "{difficulty:?} {:?} seed {seed}: {:?}",
                game.arena,
                game.outcome
            );
        }
    }
}
#[test]
fn same_actions_replay_at_30_60_and_120_hz_after_a_30_second_pause() {
    for arena in ARENAS {
        for deliberately_miss in [false, true] {
            let mut source = Session::training(arena, Pro, 8765, 2);
            let mut driver = Driver::default();
            let mut actions = Vec::new();
            while source.outcome == Running && source.tick < 6000 {
                let input = if deliberately_miss {
                    Input::default()
                } else {
                    driver.input(&source)
                };
                actions.push(input);
                source.step(input);
            }
            assert_ne!(source.outcome, Running);
            for fps in [30, 60, 120] {
                let mut replay = Session::training(arena, Pro, 8765, 2);
                let mut credit = 0;
                let mut read = 0;
                let mut paused = false;
                while read < actions.len() {
                    if !paused && read >= actions.len() / 2 {
                        let snapshot = (replay.tick, replay.lava_y(), replay.parts());
                        for _ in 0..fps * 30 {
                            let _ = replay.hint();
                        }
                        assert_eq!(snapshot, (replay.tick, replay.lava_y(), replay.parts()));
                        paused = true;
                    }
                    credit += HZ;
                    while credit >= fps && read < actions.len() {
                        replay.step(actions[read]);
                        read += 1;
                        credit -= fps;
                    }
                }
                assert_eq!(source.outcome, replay.outcome);
                assert_eq!(source.tick, replay.tick);
                assert_eq!(source.qualified, replay.qualified);
                assert_eq!(source.ghost(), replay.ghost());
            }
        }
    }
}
