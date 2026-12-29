use super::*;

#[test]
fn canceled_secondary_and_stale_contacts_cannot_pause_or_drop_a_live_hold() {
    let (mut g, _dir) = isolated();
    for arena in [
        Arena::LavaRise,
        Arena::ChaseMaze,
        Arena::StopGo,
        Arena::MoonLanding,
        Arena::IceSlalom,
    ] {
        g.train(arena, 1, true);
        let ui = buttons(&g);
        let at = Vec2::new(197., 495.);
        pointer(&mut g, &ui, 8, at, Started);
        pointer(&mut g, &ui, 9, at + Vec2::X * 50., Started);
        pointer(&mut g, &ui, 9, at, Canceled);
        advance(&mut g, 1. / 30.);
        assert_eq!(g.screen, Screen::Run, "{arena:?}");
        assert_eq!(g.input.stick.unwrap().id, 8);
        pointer(&mut g, &ui, 8, at, Canceled);
        assert_eq!(g.screen, Screen::Pause);
        tap(&mut g, Act::Resume);
        pointer(&mut g, &ui, 8, at, Canceled);
        assert_eq!(g.screen, Screen::Run);
        assert!(g.input.stick.is_none());
    }
}

#[test]
fn choosing_help_after_a_loss_keeps_the_timer_and_layout() {
    let (mut g, _dir) = isolated();
    for a in Arena::ALL {
        for level in [Level::Rookie, Level::Pro] {
            g.store.edit().level = level;
            g.go(Screen::Select(a));
            g.timer = level == Level::Rookie;
            g.train(a, 1, false);
            let seed = g.session.seed;
            g.session.outcome = Outcome::Lost(rules::LossReason::Timeout);
            g.store.edit().defeats[a as usize] = 2;
            g.go(Screen::Result);
            g.elapsed = 1.;
            tap(&mut g, Act::StartHelp);
            assert_eq!(g.screen, Screen::Ready);
            assert!(g.session.assistance);
            assert_eq!(g.session.seed, seed);
            assert_eq!(g.session.variant, 1);
            assert_eq!(g.session.timer_enabled(), level == Level::Rookie);
        }
    }
}

#[test]
fn timed_and_untimed_replays_survive_each_other_and_show_their_own_time() {
    for first in [true, false] {
        let (mut g, dir) = isolated();
        let a = Arena::LavaRise;
        for timer in [first, !first, first, !first] {
            g.timer = timer;
            g.train(a, 0, true);
            g.start();
            if timer {
                for _ in 0..60 {
                    g.tick(Input::default());
                }
            }
            for _ in 0..2700 {
                if g.screen != Screen::Run {
                    break;
                }
                g.tick(Input {
                    held: true,
                    ..default()
                });
            }
            assert_eq!(g.session.outcome, Outcome::Completed);
        }
        g.store = Store::load(dir.path().to_owned(), 2);
        assert_eq!(g.store.slot().ghosts.len(), 2);
        for timer in [true, false] {
            g.go(Screen::Select(a));
            g.timer = timer;
            let best = g.best_ghost(a).unwrap().clone();
            let time = format!("{:.2} с", best.ticks as f32 / 60.).replace('.', ",");
            assert!(layout(&g).0.layers.iter().any(|layer| matches!(
                &layer.paint, Paint::Label(label, ..) if label.starts_with("Призрак") && label.ends_with(&time)
            )));
            tap(&mut g, Act::Ghost(a));
            assert_eq!(g.session.timer_enabled(), timer);
            assert_eq!(g.ghost.as_ref(), Some(&best));
        }
    }
}

#[test]
fn every_shuffled_qualifier_can_open_practice_from_elimination() {
    let (mut g, _dir) = isolated();
    let mut checked = std::collections::HashSet::new();
    for seed in 0..500 {
        g.session = Session::tournament(Level::Rookie, seed, true);
        let arena = g.session.arena;
        if !checked.insert(arena) {
            continue;
        }
        let variant = g.session.variant;
        for _ in 0..6000 {
            g.session.step(default());
            if g.session.outcome != Outcome::Running {
                break;
            }
        }
        assert!(matches!(
            g.session.outcome,
            Outcome::Lost(_) | Outcome::Nobody
        ));
        g.finish();
        g.elapsed = 1.;
        tap(&mut g, Act::Practice);
        assert_eq!(g.screen, Screen::Ready);
        assert_eq!(g.session.kind, Kind::Training);
        assert_eq!(
            (g.session.arena, g.session.variant, g.session.seed),
            (arena, variant, seed)
        );
    }
    assert_eq!(checked.len(), Arena::ALL.len() - 1);
    assert!(!checked.contains(&Arena::SweepFinal));
}

#[test]
fn every_training_loss_can_be_displayed_and_retried() {
    let (mut g, _dir) = isolated();
    for a in Arena::ALL.into_iter().rev() {
        for level in [Level::Rookie, Level::Pro] {
            g.store.edit().level = level;
            for variant in 0..3 {
                g.timer = true;
                g.train(a, variant, true);
                for _ in 0..6000 {
                    g.session.step(default());
                    if g.session.outcome != Outcome::Running {
                        break;
                    }
                }
                assert!(
                    matches!(g.session.outcome, Outcome::Lost(_)),
                    "{a:?} {level:?} {variant}: {:?}",
                    g.session.outcome
                );
                g.go(Screen::Result);
                g.elapsed = 1.;
                for size in [Vec2::new(410., 820.), Vec2::new(790., 416.)] {
                    g.area.size = size;
                    let ui = buttons(&g);
                    for action in [Act::Repeat, Act::Other, Act::Back] {
                        assert_eq!(ui.hit(center(&ui, action)), Some(action));
                    }
                }
                tap(&mut g, Act::Repeat);
                assert_eq!(g.screen, Screen::Ready);
                assert_eq!(
                    (g.session.arena, g.session.variant, g.session.tick),
                    (a, variant, 0)
                );
            }
        }
    }
}
