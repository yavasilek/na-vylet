use super::*;

fn context(rookie: bool, variant: u8) -> Context {
    Context {
        tick: 0,
        rookie,
        variant,
        seed: 31,
        help: false,
        free: false,
    }
}

fn step(track: &Ropes, ctx: &mut Context, r: &mut Runner, tap: bool) {
    ctx.tick += 1;
    track.step(
        *ctx,
        r,
        Input {
            tap,
            ..Input::default()
        },
    );
}

fn one_rope(position: f32, height: f32) -> Ropes {
    Ropes {
        lines: vec![(position, height)],
        end: position + 3.,
    }
}

#[test]
fn cues_match_next_tick_input_even_with_a_speed_pulse() {
    for rookie in [false, true] {
        for height in [0.36, 0.50] {
            for boost in [0, BOOST_TICKS / 2, BOOST_TICKS] {
                let mut first = None;
                let mut last = None;
                for distance in 1..=45 {
                    let mut ctx = context(rookie, 2);
                    let ropes = one_rope((distance as f32 + 0.25) * SPEED * DT, height);
                    let mut r = Runner::new(PLAYER, ctx);
                    r.shields = 0;
                    r.jump.boost = boost;
                    let shown = ropes.state(ctx, &r);
                    assert_eq!(ropes.hint(ctx, &r) == "Прыгай!", shown.jump_now);
                    assert_eq!(shown.high, height > 0.4);
                    step(&ropes, &mut ctx, &mut r, true);
                    if r.active() {
                        let accepted = ropes.state(ctx, &r);
                        assert!(accepted.airborne);
                        assert!(!accepted.jump_now);
                    }
                    while r.active() && r.jump.rope == 0 {
                        step(&ropes, &mut ctx, &mut r, false);
                    }
                    assert_eq!(
                        shown.jump_now,
                        r.jump.rope == 1,
                        "rookie={rookie} height={height} boost={boost} distance={distance}"
                    );
                    if shown.jump_now {
                        first.get_or_insert(distance);
                        last = Some(distance);
                    }
                }
                assert!(first.unwrap() > 1 && last.unwrap() < 45);
            }
        }
    }
}

#[test]
fn complete_runs_warn_before_first_possible_contact_and_reward_precision() {
    for rookie in [false, true] {
        for variant in 0..3 {
            for help in [false, true] {
                let mut ctx = Context {
                    help,
                    ..context(rookie, variant)
                };
                let mut r = Runner::new(PLAYER, ctx);
                r.shields = 0;
                let course = Ropes::new(ctx, std::slice::from_mut(&mut r));
                let mut warned = 0;
                let mut rewards = 0;
                let mut progress = 0.;
                while r.active() && ctx.tick < 40 * HZ {
                    let state = course.state(ctx, &r);
                    if state.warning && warned == state.cleared {
                        let pos = course.lines[warned].0 - HIT_RADIUS;
                        let mut position = r.s;
                        let mut boost = r.jump.boost;
                        for _ in 0..ctx.warning(ctx.choose(60, 42)) {
                            position += Ropes::stride(boost);
                            boost = boost.saturating_sub(1);
                        }
                        assert!(position <= pos + 1e-4);
                        assert_eq!(state.approach, 0.);
                        warned += 1;
                    }
                    assert!((0. ..=1.).contains(&state.approach));
                    assert!(state.approach >= progress);
                    let tap = state.jump_now && state.eta <= (APEX as f32 + 1.5) * DT;
                    step(&course, &mut ctx, &mut r, tap);
                    if state.cleared != r.jump.rope {
                        assert!(course.state(ctx, &r).boost);
                        rewards += 1;
                        progress = 0.;
                    } else {
                        progress = state.approach;
                    }
                }
                let end = course.state(ctx, &r);
                assert!(r.finished);
                assert_eq!(
                    (end.cleared, warned, rewards),
                    (end.total, end.total, end.total)
                );
                assert_eq!(end.eta, 0.);
                assert!(!end.warning && !end.jump_now && !end.high);
            }
        }
    }
}

#[test]
fn landing_queue_and_deferred_jump_suppress_repeated_instructions() {
    for rookie in [false, true] {
        let mut ctx = context(rookie, 0);
        let mut r = Runner::new(PLAYER, ctx);
        control(ctx, &mut r, true, 18.);
        let ready = r.jump.ready;
        ctx.tick = ready - ctx.choose(9, 6) - 2;
        let track = one_rope(((ready - ctx.tick) as f32 + APEX as f32) * SPEED * DT, 0.36);
        assert!(!track.state(ctx, &r).jump_now);
        while ctx.tick < JUMP || ctx.tick + 1 + ctx.choose(9, 6) < ready {
            assert!(!track.state(ctx, &r).jump_now);
            step(&track, &mut ctx, &mut r, false);
        }
        assert!(track.state(ctx, &r).jump_now);
        step(&track, &mut ctx, &mut r, true);
        assert!(r.jump.queue.is_some());
        while ctx.tick < ready {
            let state = track.state(ctx, &r);
            assert!(state.airborne && !state.jump_now);
            step(&track, &mut ctx, &mut r, false);
        }
        while r.active() && r.jump.rope == 0 {
            step(&track, &mut ctx, &mut r, false);
        }
        assert!(r.alive && !track.state(ctx, &r).rescue);
    }
    let mut ctx = context(true, 0);
    let mut r = Runner::new(PLAYER, ctx);
    let track = one_rope(30.5 * SPEED * DT, 0.5);
    assert!(track.state(ctx, &r).jump_now);
    step(&track, &mut ctx, &mut r, true);
    assert!(r.jump.deferred.is_some());
    assert_eq!(r.y, 0.);
    assert!(track.state(ctx, &r).airborne && !track.state(ctx, &r).jump_now);
}

#[test]
fn boost_uses_the_fractional_axis_crossing_but_waits_for_full_clearance() {
    for error in [-3.25_f32, -2.75, 0., 2.75, 3.25] {
        let mut ctx = context(false, 2);
        let mut r = Runner::new(PLAYER, ctx);
        let axis = (1. + APEX as f32 + error) * SPEED * DT;
        let track = one_rope(axis, 0.5);
        assert!(track.state(ctx, &r).jump_now);
        step(&track, &mut ctx, &mut r, true);
        while r.s <= axis + HIT_RADIUS {
            assert!(r.active() && !track.state(ctx, &r).boost);
            step(&track, &mut ctx, &mut r, false);
        }
        assert_eq!(r.jump.rope, 1);
        let rewarded = error.abs() < 3.;
        assert_eq!(track.state(ctx, &r).boost, rewarded);
        let from = r.s;
        for _ in 0..BOOST_TICKS {
            step(&track, &mut ctx, &mut r, false);
        }
        assert!(!track.state(ctx, &r).boost);
        let expected = if rewarded { 1.68 } else { 1.5 };
        assert!((r.s - from - expected).abs() < 1e-5);
    }
}

#[test]
fn rescue_spends_one_charge_discards_pending_motion_and_costs_a_second() {
    let mut ctx = context(true, 0);
    let mut r = Runner::new(PLAYER, ctx);
    let track = Ropes {
        lines: vec![(0.39, 0.5), (7., 0.36)],
        end: 10.,
    };
    r.jump.boost = BOOST_TICKS;
    step(&track, &mut ctx, &mut r, true);
    let saved = track.state(ctx, &r);
    assert_eq!((r.shields, r.rescue_ticks, saved.cleared), (0, HZ, 1));
    assert!(saved.rescue && !saved.boost && !saved.airborne && !saved.jump_now);
    let position = r.s;
    for _ in 0..HZ {
        step(&track, &mut ctx, &mut r, true);
        assert_eq!((r.s, r.y), (position, 0.));
    }
    let resumed = track.state(ctx, &r);
    assert!(!resumed.rescue);
    assert!((saved.eta - resumed.eta - 1.).abs() < 1e-5);
    step(&track, &mut ctx, &mut r, false);
    assert!((r.s - position - SPEED * DT).abs() < 1e-6);
    while r.active() {
        step(&track, &mut ctx, &mut r, false);
    }
    assert_eq!(r.lost, Some(LossReason::Rope));
}

#[test]
fn rounded_contact_clears_receding_edges_and_detects_between_tick_grazes() {
    let mut ctx = context(false, 2);
    let mut r = Runner::new(PLAYER, ctx);
    r.jump.start = Some(100);
    for (height, centre, safe) in [
        (0.36, 9, true),
        (0.36, 8, false),
        (0.5, 11, true),
        (0.5, 10, false),
    ] {
        for time in [centre, JUMP - centre] {
            let mut hit = false;
            for t in 1..=JUMP {
                ctx.tick = 100 + t;
                r.s = (t as f32 - time as f32) * SPEED * DT;
                hit |= rope_collision(ctx, &r, r.s - SPEED * DT, 0., height);
            }
            assert_eq!(!hit, safe, "height={height} time={time}");
        }
    }
    ctx.tick = 105;
    let before = -0.3185;
    r.s = before + SPEED * DT;
    for (t, s) in [(4, before), (5, r.s)] {
        assert!(s.hypot(height(t) + AXIS_RADIUS - (0.50 - ROPE_RADIUS)) > HIT_RADIUS);
    }
    assert!(rope_collision(ctx, &r, before, 0., 0.50));
}
