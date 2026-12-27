use super::*;
use rules::PartKind;

#[test]
fn first_contact_starts_rope_run_and_every_cued_contact_clears_a_rope() {
    let (mut g, _dir) = isolated();
    for (level, left, fps) in [
        (Level::Rookie, false, 30),
        (Level::Pro, true, 60),
        (Level::Pro, false, 120),
    ] {
        g.store.edit().left = left;
        g.store.edit().level = level;
        g.timer = true;
        for variant in 0..3 {
            g.train(Arena::RopeRun, variant, false);
            let free = Vec2::new(198., 385.);
            let ui = buttons(&g);
            let jump = center(&ui, Act::Jump);
            // The original schema-1 build has only right-handed controls.
            // Check both the old default and the preference after migration.
            let expected_x = match (version(), left) {
                ("0.1.0", _) | (_, false) => 337.,
                (_, true) => 73.,
            };
            assert_eq!(jump, Vec2::new(expected_x, 757.));
            let start = if variant == 1 { free } else { jump };
            pointer(&mut g, &ui, 12, start, Started);
            pointer(&mut g, &ui, 12, start, Ended);
            assert_eq!(g.screen, Screen::Run);
            advance(&mut g, 1. / 30.);
            assert!(!g.session.rope_state().unwrap().airborne);
            let mut taps = 0;
            for _ in 0..40 * fps {
                let state = g.session.rope_state().unwrap();
                if g.screen == Screen::Result {
                    break;
                }
                if state.jump_now && !g.input.next.tap {
                    if taps % 2 == 0 {
                        tap(&mut g, Act::Jump);
                    } else {
                        let ui = buttons(&g);
                        pointer(&mut g, &ui, 15, free, Started);
                        pointer(&mut g, &ui, 15, free, Ended);
                    }
                    taps += 1;
                }
                advance(&mut g, 1. / fps as f64);
            }
            assert_eq!(g.session.outcome, Outcome::Completed, "{variant} {fps}");
            assert_eq!(g.session.rope_state().unwrap().total, taps);
            assert_eq!(
                g.session.runners[0].shields,
                u8::from(level == Level::Rookie)
            );
        }
    }
}

#[test]
fn signal_uses_held_contact_and_ignores_a_released_finger_on_red() {
    let (mut g, _dir) = isolated();
    let finger = Vec2::new(210., 370.);
    for level in [Level::Rookie, Level::Pro] {
        g.store.edit().level = level;
        g.timer = true;
        for variant in 0..3 {
            g.train(Arena::StopGo, variant, false);
            let mut tested = false;
            let mut phases = [false; 3];
            for _ in 0..40 * 30 {
                if g.screen == Screen::Result {
                    break;
                }
                let s = g.session.signal_state().unwrap();
                let go = s.light == PartKind::Green;
                let red = s.light == PartKind::Red;
                phases[if go {
                    0
                } else if red {
                    2
                } else {
                    1
                }] = true;
                if go != g.input.stick.is_some() {
                    let ui = buttons(&g);
                    pointer(&mut g, &ui, 9, finger, if go { Started } else { Ended });
                } else if red && s.remaining < 10 {
                    let ui = buttons(&g);
                    pointer(&mut g, &ui, 8, finger, Started);
                    pointer(&mut g, &ui, 8, finger, Ended);
                    tested = true;
                }
                advance(&mut g, 1. / 30.);
                assert!(!g.session.signal_state().unwrap().penalized);
            }
            assert!(tested && phases.into_iter().all(|seen| seen));
            assert_eq!(g.session.outcome, Outcome::Completed);
            assert_eq!(
                g.session.runners[0].shields,
                u8::from(level == Level::Rookie)
            );
        }
    }
}

#[test]
fn pause_freezes_jump_and_signal_without_carrying_contacts() {
    let (mut g, _dir) = isolated();
    for arena in [Arena::RopeRun, Arena::StopGo] {
        g.train(arena, 2, false);
        g.start();
        if arena == Arena::RopeRun {
            for _ in 0..166 {
                if g.session.rope_state().unwrap().jump_now {
                    break;
                }
                advance(&mut g, 1. / 60.);
            }
            tap(&mut g, Act::Jump);
            advance(&mut g, 0.25);
            assert!(g.session.runners[0].y > 0.);
        } else {
            let ui = buttons(&g);
            pointer(&mut g, &ui, 9, Vec2::new(163., 621.), Started);
            advance(&mut g, 0.3);
        }
        let tick = g.session.tick;
        let signal = g.session.signal_state();
        let rope = g.session.rope_state();
        tap(&mut g, Act::Pause);
        advance(&mut g, 30.);
        assert_eq!(g.screen, Screen::Pause);
        assert_eq!(g.session.tick, tick);
        assert_eq!(g.session.signal_state(), signal);
        assert_eq!(g.session.rope_state(), rope);
        tap(&mut g, Act::Resume);
        assert_eq!(g.input.take(), Input::default());
    }
}
