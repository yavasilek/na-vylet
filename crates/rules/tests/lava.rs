use rules::{ArenaId::LavaRise, Difficulty::*, *};

fn hold() -> Input {
    Input {
        held: true,
        ..Input::default()
    }
}
fn forward() -> Input {
    Input {
        forward: 1.,
        ..hold()
    }
}
fn steer(game: &Session) -> Input {
    let r = &game.runners[0];
    if game.difficulty == Rookie {
        return hold();
    }
    let x = (game.safe_d(r.s + 2.6 / 60.) - r.d) * 60. / 3.;
    Input {
        x: x.clamp(-1., 1.),
        ..forward()
    }
}
#[test]
fn geometry_and_time_match_reference_routes() {
    for (level, target) in [(Rookie, 2197_u32), (Pro, 1944_u32)] {
        let mut g = Session::training(LavaRise, level, 0, 0);
        assert_eq!(g.track_width(), 4.8);
        assert_eq!(g.track_length(), 84.);
        assert_eq!(g.track(-2.), (0., 0.));
        assert_eq!(g.track(84.), (0., 12.));
        assert_eq!(g.track(88.), (0., 12.));
        for (s, x) in [
            (0., 0.),
            (20., 0.),
            (36., 2.),
            (52., -1.),
            (68., 2.),
            (84., 0.),
        ] {
            assert_eq!(g.track(s).0, x);
        }
        assert!((g.track(26.).0 - 1.).abs() < 0.0001);
        assert!((g.track(26.).1 - 3.6).abs() < 0.0001);
        let mut clearance = f32::INFINITY;
        let mut max_speed = 0.0_f32;
        for _ in 0..2500 {
            if g.outcome != RoundOutcome::Running {
                break;
            }
            let previous = g.runners[0].d;
            g.step(steer(&g));
            let r = &g.runners[0];
            max_speed = max_speed.max((r.d - previous).abs() * 60.);
            let (x, y) = g.track(r.s);
            assert_eq!(r.x, x + r.d);
            assert_eq!(r.z, -r.s);
            assert_eq!(r.y, y);
            for (s, side) in [(42., 1.), (58., -1.), (74., 1.)] {
                if (r.s - s).abs() <= 0.78 {
                    clearance = clearance.min(r.d * side - 0.05 - AXIS_RADIUS);
                }
            }
        }
        assert!((clearance - 0.87).abs() < 0.001, "{clearance}");
        assert!(max_speed <= 3.001);
        assert_eq!(g.outcome, RoundOutcome::Completed);
        assert!(g.tick.abs_diff(target) <= 1, "{:?} {}", level, g.tick);
        assert_eq!(g.runners[0].finish_tick, Some(g.tick));
    }
}
#[test]
fn warning_and_lava_contact_23_vs_24_ticks() {
    for (difficulty, limit) in [(Pro, 579), (Rookie, 856)] {
        let mut g = Session::tournament(difficulty, 11, false);
        g.runners[0].shields = 0;
        for i in 1..limit {
            g.step(Input::default());
            if difficulty == Pro && i == 240 {
                assert_eq!(g.seconds_left(), Some(56));
                assert_eq!(g.hint(), "Лава через 1");
            }
        }
        assert!(g.runners[0].alive, "{difficulty:?} {}", g.tick);
        g.step(Input::default());
        assert_eq!(g.outcome, RoundOutcome::Lost(LossReason::Lava));
        let previous = g.tick;
        for _ in 0..30 {
            g.step(hold());
        }
        assert_eq!(g.tick, previous);
    }
}
#[test]
fn touching_wall_blocks_only_inward_motion() {
    let mut g = Session::training(LavaRise, Pro, 9, 0);
    for _ in 0..1100 {
        g.step(forward());
    }
    assert!((g.runners[0].s - 41.22).abs() < 0.001);
    assert_eq!(g.runners[0].d, 0.);
    for _ in 0..20 {
        g.step(Input { x: 1., ..forward() });
    }
    assert!(g.runners[0].s > 41.7 && g.runners[0].d > 0.9);
    for _ in 0..20 {
        g.step(Input { x: -1., ..hold() });
    }
    assert!((g.runners[0].d - 0.33).abs() < 0.001);
    for _ in 0..40 {
        g.step(Input { x: 1., ..hold() });
    }
    assert!(g.runners[0].alive);
    for _ in 0..3 {
        g.step(Input { x: 1., ..hold() });
    }
    assert_eq!(g.outcome, RoundOutcome::Lost(LossReason::Fall));
}
#[test]
fn recovery_obeys_time_distance_clearance_and_quota() {
    let mut g = Session::tournament(Rookie, 7, false);
    let rescue_s = 18.;
    g.runners[0].s = rescue_s;
    for _ in 0..1900 {
        g.step(Input::default());
        if g.runners[0].rescue_ticks > 0 {
            break;
        }
    }
    assert_eq!(g.runners[0].rescue_ticks, 60);
    let old = g.runners[1].s;
    for _ in 0..60 {
        g.step(hold());
    }
    let player = &g.runners[0];
    assert!(player.alive && player.shields == 0);
    assert!((rescue_s..=rescue_s + 6.).contains(&player.s));
    assert!(player.y >= g.lava_y() + 0.5);
    assert!(g.runners[1].s > old);
    for _ in 0..600 {
        g.step(Input::default());
    }
    assert_eq!(g.outcome, RoundOutcome::Lost(LossReason::Lava));

    let mut impossible = Session::tournament(Rookie, 4, false);
    for _ in 0..930 {
        impossible.step(Input::default());
    }
    assert_eq!(impossible.outcome, RoundOutcome::Lost(LossReason::Lava));
    assert_eq!(impossible.runners[0].s, 0.);
    assert!(!impossible.restore_checkpoint());
}
#[test]
fn practice_snapshot_restores_world_and_free_practice_caps_lava() {
    let mut free = Session::training(LavaRise, Rookie, 1, 0);
    assert_eq!(free.seconds_left(), None);
    for _ in 0..5100 {
        free.step(Input::default());
    }
    assert!(free.lava_y() <= -0.7);
    assert_eq!(free.outcome, RoundOutcome::Running);
    let mut g = Session::training(LavaRise, Pro, 15, 2);
    while g.runners[0].s < 66. && g.tick < 1800 {
        g.step(steer(&g));
    }
    assert!(g.runners[0].s >= 66.);
    let snapshot = (g.tick, g.lava_y(), g.parts(), g.runners[0].s);
    for _ in 0..80 {
        g.step(Input { x: -1., ..hold() });
    }
    assert_eq!(g.outcome, RoundOutcome::Lost(LossReason::Fall));
    assert!(g.restore_checkpoint());
    assert_eq!((g.tick, g.lava_y(), g.parts(), g.runners[0].s), snapshot);
    for _ in 0..700 {
        g.step(steer(&g));
    }
    assert_eq!(g.outcome, RoundOutcome::Completed);
}
#[test]
fn same_tick_sequence_across_refresh_rates_and_pause() {
    fn replay(fps: u32) -> (RoundOutcome, Vec<u8>, u32, Vec<Option<u32>>) {
        let mut game = Session::tournament(Pro, 217, false);
        let mut credit = 0;
        let mut pause = 0;
        for frame in 0..fps * 100 {
            if frame == fps * 12 {
                pause = fps * 30;
            }
            if pause > 0 {
                pause -= 1;
                let saved = (game.tick, game.lava_y());
                let _ = game.hint();
                let _ = game.parts();
                assert_eq!(saved, (game.tick, game.lava_y()));
                continue;
            }
            credit += HZ;
            while credit >= fps {
                game.step(steer(&game));
                credit -= fps;
            }
            if game.outcome != RoundOutcome::Running {
                break;
            }
        }
        (
            game.outcome,
            game.qualified,
            game.tick,
            game.runners.iter().map(|r| r.finish_tick).collect(),
        )
    }
    let result = replay(30);
    assert_eq!(result.0, RoundOutcome::Qualified);
    assert_eq!(result.1.len(), 8);
    assert_eq!(replay(60), result);
    assert_eq!(replay(120), result);
}
#[test]
fn rookie_holding_qualifies_on_at_least_95_seeds_and_no_idle_cup() {
    let mut count = 0;
    for seed in 0..100 {
        let mut g = Session::tournament(Rookie, seed, false);
        for _ in 0..2300 {
            if g.outcome != RoundOutcome::Running {
                break;
            }
            g.step(hold());
        }
        if g.outcome == RoundOutcome::Qualified {
            count += 1;
        }
        let mut idle = Session::tournament(Rookie, seed, false);
        for _ in 0..1100 {
            if idle.outcome != RoundOutcome::Running {
                break;
            }
            idle.step(Input::default());
        }
        assert!(matches!(idle.outcome, RoundOutcome::Lost(_)));
    }
    assert!(count >= 95, "{count}/100");
}

#[test]
fn finish_and_fall_in_one_tick_are_resolved_in_geometric_order() {
    for (from, expected) in [
        (83.9995, RoundOutcome::Completed),
        (83.998, RoundOutcome::Lost(LossReason::Fall)),
    ] {
        let mut g = Session::training(LavaRise, Pro, 114, 0);
        g.runners[0].s = from;
        g.runners[0].d = 2.385;
        g.step(Input { x: 1., ..forward() });
        assert_eq!(g.outcome, expected);
    }
}
