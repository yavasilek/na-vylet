use super::*;

fn press(g: &mut Game, at: Vec2) {
    let ui = buttons(g);
    pointer(g, &ui, 8, at, Started);
    pointer(g, &ui, 8, at, Ended);
}

#[test]
fn star_taps_walk_collect_unlock_and_finish_only_through_the_portal() {
    for v in 0..3 {
        let (mut g, _dir) = isolated();
        g.train(Arena::StarHunt, v, false);
        let view = floor::View::hunt(g.area);
        let initial = g.session.star_state().unwrap();
        press(&mut g, view.project(initial.portal));
        advance(&mut g, 0.1);
        assert_eq!(g.session.star_state().unwrap().target, None);
        for (i, &point) in initial.positions.iter().enumerate().take(initial.total) {
            if g.session.star_state().unwrap().mask & (1 << i) != 0 {
                continue;
            }
            press(&mut g, view.project(point));
            advance(&mut g, 0.05);
            for _ in 0..40 {
                if g.session.star_state().unwrap().target.is_none() {
                    break;
                }
                advance(&mut g, 0.1);
            }
            assert_ne!(g.session.star_state().unwrap().mask & (1 << i), 0);
        }
        assert_eq!(g.screen, Screen::Run);
        assert_eq!(g.session.star_state().unwrap().collected, initial.total);
        press(&mut g, view.project(initial.portal));
        advance(&mut g, 0.05);
        assert!(layout(&g).0.layers.iter().any(|layer| matches!(
            &layer.paint, Paint::Label(text, ..) if text == "Бежим к порталу"
        )));
        advance(&mut g, 3.);
        assert_eq!(g.session.outcome, Outcome::Completed);
        assert!(g.store.slot().won(Arena::StarHunt));
    }
}

#[test]
fn a_held_throw_or_drop_requests_release_before_the_next_attempt() {
    for arena in [Arena::BallToss, Arena::TowerStack] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.train(arena, variant, false);
            g.start();
            for tick in 0..120 {
                g.session.step(rules::Input {
                    held: true,
                    tap: tick == 0,
                    ..default()
                });
            }
            assert!(layout(&g).0.layers.iter().any(|layer| matches!(
                &layer.paint, Paint::Label(text, ..) if text.starts_with("Отпусти")
            )));
            g.session.step(default());
            assert!(buttons(&g).regions.iter().any(|(_, act)| *act == Act::Jump));
        }
    }
}

#[test]
fn dragging_across_a_star_never_queues_a_pickup_after_release() {
    let (mut g, _dir) = isolated();
    g.train(Arena::StarHunt, 0, false);
    let view = floor::View::hunt(g.area);
    let at = view.project(g.session.star_state().unwrap().positions[0]);
    let ui = buttons(&g);
    pointer(&mut g, &ui, 3, at, Started);
    pointer(&mut g, &ui, 3, at + Vec2::X * 56., Moved);
    advance(&mut g, 0.1);
    pointer(&mut g, &ui, 3, at, Ended);
    advance(&mut g, 0.1);
    assert!(g.session.runners[0].x > 0.);
    assert_eq!(g.session.star_state().unwrap().target, None);
}

#[test]
fn toss_hits_match_the_frame_on_press_at_30_and_60_fps_and_replay_scores() {
    for fps in [30., 60.] {
        for v in 0..3 {
            let (mut g, _dir) = isolated();
            g.train(Arena::BallToss, v, false);
            tap(&mut g, Act::Jump);
            let dt = 1. / fps;
            advance(&mut g, dt);
            assert_eq!(g.session.toss_state().unwrap().attempts, 0);
            tap(&mut g, Act::Pause);
            advance(&mut g, 2.);
            assert_eq!(g.session.toss_state().unwrap().attempts, 0);
            tap(&mut g, Act::Resume);
            let mut hits = vec![];
            while g.screen == Screen::Run {
                let t = g.session.toss_state().unwrap();
                if t.on_target {
                    tap(&mut g, Act::Jump);
                }
                advance(&mut g, dt);
                let next = g.session.toss_state().unwrap();
                if t.hits != next.hits {
                    hits.push(g.session.tick);
                }
                assert_eq!(next.attempts, next.hits + usize::from(next.ball.is_some()));
                assert!(g.session.tick < 2700);
            }
            assert_eq!(g.session.outcome, Outcome::Completed);
            assert_eq!(hits.len(), 3);
            assert!(g.store.slot().won(Arena::BallToss));
            let replay = g
                .store
                .slot()
                .ghosts
                .values()
                .find(|g| g.arena == Arena::BallToss && g.variant == v)
                .expect("the exact run must be saved")
                .clone();
            g.act(Act::Ghost(Arena::BallToss));
            // Historical upgrade probes have only one or two selectable variants.
            assert_eq!(g.ghost.as_ref(), (v < variants()).then_some(&replay));
            for (i, tick) in hits.into_iter().enumerate() {
                assert_eq!(replay.hits_at(tick), i + 1);
                assert_eq!(replay.hits_at(tick - 2), i);
            }
        }
    }
}
