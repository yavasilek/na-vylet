use super::*;

fn setup(rookie: bool, variant: u8, seed: u64) -> (Context, Keeper, Runner) {
    let ctx = Context {
        seed,
        variant,
        rookie,
        tick: 0,
        free: false,
        help: false,
    };
    let mut player = Runner::new(PLAYER, ctx);
    let game = Keeper::new(ctx, std::slice::from_mut(&mut player));
    (ctx, game, player)
}

fn tap(side: i8) -> Input {
    Input {
        side,
        tap: true,
        ..Input::default()
    }
}

#[test]
fn all_zones_including_the_middle_require_a_new_contact() {
    for rookie in [false, true] {
        let (mut ctx, game, mut idle) = setup(rookie, 0, 42);
        let mut held = idle.clone();
        let mut repeated = idle.clone();
        let mut seen = [false; 3];
        let mut shots = 0;
        for tick in 1..=ctx.choose(55, 45) * HZ {
            ctx.tick = tick;
            game.step(ctx, &mut idle, Input::default());
            game.step(
                ctx,
                &mut held,
                Input {
                    held: true,
                    ..Input::default()
                },
            );
            game.step(ctx, &mut repeated, tap(0));
            let state = game.state(ctx, &idle);
            if state.missed > shots {
                assert_eq!(state.feedback, -1);
                assert!(!state.can_move);
                seen[(state.target.unwrap() + 1) as usize] = true;
                shots = state.missed;
            }
        }
        assert!(seen.into_iter().all(|present| present));
        assert!(shots > game.total);
        assert_eq!(idle.keeper.saves, 0);
        assert_eq!(held.keeper.saves, 0);
        assert!(repeated.keeper.saves <= 1);
        assert!(idle.active() && held.active() && repeated.active());
    }
}

#[test]
fn the_last_choice_counts_up_to_contact_then_feedback_blocks_input() {
    let (mut ctx, game, mut r) = setup(true, 1, 23);
    let initial = game.state(ctx, &r);
    let side = initial.target.unwrap();
    let other = if side == 1 { -1 } else { 1 };
    for tick in 1..=Keeper::deadline(ctx) {
        ctx.tick = tick;
        let input = if tick == 1 {
            tap(other)
        } else if tick == Keeper::deadline(ctx) {
            tap(side)
        } else {
            Input::default()
        };
        game.step(ctx, &mut r, input);
    }
    let saved = game.state(ctx, &r);
    assert_eq!(saved.choice, Some(side));
    assert_eq!(saved.feedback, 1);
    assert_eq!(saved.ball, initial.intercept.unwrap());
    assert_eq!(r.x, KeeperState::zone_x(side));
    for tick in 1..=REST {
        ctx.tick += 1;
        game.step(ctx, &mut r, tap(other));
        let state = game.state(ctx, &r);
        if tick < REST {
            assert_eq!(state.choice, Some(side));
            assert_eq!(state.target, initial.target);
            assert!(state.ball[2] < CONTACT_Z);
            assert!(!state.can_move);
        }
    }
    assert_eq!((r.x, r.y, r.z), (0., 0., 0.));
    assert_eq!(game.state(ctx, &r).choice, None);
    for _ in 0..Keeper::deadline(ctx) {
        ctx.tick += 1;
        game.step(ctx, &mut r, Input::default());
    }
    assert_eq!((r.keeper.saves, r.keeper.missed), (1, 1));
    assert!(r.active());
    ctx.tick += 1;
    game.step(ctx, &mut r, Input::default());
    assert!(game.state(ctx, &r).ball[2] > CONTACT_Z);
}

#[test]
fn moving_ball_has_the_advertised_destination_and_bounces_only_once() {
    for rookie in [true, false] {
        for variant in 0..3 {
            let (ctx, game, r) = setup(rookie, variant, 83);
            let shot = game.shot(&r.keeper);
            let start = shot.position(0);
            let end = shot.position(shot.flight);
            assert_eq!(start, [0., RADIUS, START_Z]);
            assert!((end[0] - KeeperState::zone_x(shot.side)).abs() <= 0.441);
            assert!((end[2] - CONTACT_Z).abs() < 1e-5);
            let mut contacts = 0;
            for tick in 1..=shot.flight {
                let [x, y, z] = shot.position(tick);
                assert!(y >= RADIUS && z > shot.position(tick - 1)[2]);
                if (y - RADIUS).abs() < 1e-5 {
                    contacts += 1;
                    assert_eq!(shot.bounce, Some(tick));
                    let after = shot.position(tick + 1);
                    let before = shot.position(tick - 1);
                    assert!(after[1] > y && after[1] < before[1]);
                    assert!(after[2] - z < z - before[2]);
                }
                let linear = end[0] * ((z - START_Z) / (CONTACT_Z - START_Z));
                if variant < 2 {
                    assert!((x - linear).abs() < 1e-5);
                } else if tick == shot.flight / 2 {
                    assert!((x - linear).abs() > 1.4);
                }
            }
            assert_eq!(contacts, usize::from(variant == 1));
            let assist = game.state(Context { help: true, ..ctx }, &r);
            let normal = game.state(ctx, &r);
            assert!(assist.eta > normal.eta);
            assert_eq!(assist.intercept.unwrap(), end);
            assert_eq!(normal.target.is_some(), rookie);
            assert_eq!(normal.intercept.is_some(), rookie);
            assert_eq!(assist.bounce.is_some(), variant == 1);
            assert_eq!(normal.bounce.is_some(), rookie && variant == 1);
        }
    }
}

#[test]
fn delayed_taps_win_with_a_miss_and_no_score_reset() {
    for rookie in [true, false] {
        for variant in 0..3 {
            for seed in 0..12 {
                let (mut ctx, game, mut r) = setup(rookie, variant, seed);
                ctx.help = seed % 2 == 0;
                for tick in 1..=ctx.choose(55, 45) * HZ {
                    ctx.tick = tick;
                    let s = game.state(ctx, &r);
                    let skip = s.saves == 1 && s.missed == 0;
                    let input = if !skip && s.can_move && s.eta < 0.45 && s.choice.is_none() {
                        tap(s.target.unwrap())
                    } else {
                        Input::default()
                    };
                    game.step(ctx, &mut r, input);
                    if r.finished {
                        break;
                    }
                }
                assert_eq!(r.finish_tick, Some(ctx.tick));
                assert_eq!(r.keeper.saves, ctx.choose(5, 8));
                assert_eq!(r.keeper.missed, 1);
                assert!(r.alive && r.finished);
            }
        }
    }
}

#[test]
fn bots_wait_for_the_cue_and_resolve_the_same_shot_as_the_player() {
    let (mut ctx, _, _) = setup(false, 2, 91);
    let mut runners = NUMBERS.map(|id| Runner::new(id, ctx));
    let game = Keeper::new(ctx, &mut runners);
    let mut saw_save = false;
    let mut saw_goal = false;
    for tick in 1..=45 * HZ {
        ctx.tick = tick;
        game.step(ctx, &mut runners[0], Input::default());
        let player = game.state(ctx, &runners[0]);
        for r in &mut runners[1..] {
            if !r.active() {
                continue;
            }
            game.step(ctx, r, Input::default());
            let state = game.state(ctx, r);
            assert_eq!(state.target, player.target);
            assert!(r.x.abs() > 5.8);
            if state.can_move {
                assert_eq!(state.ball, player.ball);
                if r.keeper.age < Keeper::reveal(ctx) + 14 {
                    assert_eq!(state.choice, None);
                }
            } else {
                assert_eq!(state.feedback == 1, state.choice == state.target);
                saw_save |= state.feedback == 1;
                saw_goal |= state.feedback == -1;
            }
        }
    }
    assert!(saw_save && saw_goal);
    assert_eq!(runners[0].keeper.saves, 0);
    assert!(runners[1..].iter().all(|r| r.finished));
}
