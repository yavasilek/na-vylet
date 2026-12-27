use super::*;

#[test]
fn fire_windows_match_projection_even_on_foldable_screens() {
    for (w, h, pad) in [
        (410, 744, [0; 4]),
        (720, 1600, [0, 45, 0, 30]),
        (940, 484, [47, 0, 15, 0]),
        (1280, 800, [670, 0, 0, 0]),
        (1280, 800, [0, 0, 670, 0]),
        (768, 768, [0; 4]),
        (2200, 1080, [0, 30, 0, 20]),
    ] {
        let window = Window {
            resolution: WindowResolution::new(w, h),
            ..default()
        };
        let area = Area::fit(&window, pad);
        let view = floor::View::treasure(area);
        let state = Session::training(Arena::FireCrew, Level::Pro, 44, 2)
            .fire_state()
            .unwrap();
        for (i, &position) in state.positions.iter().enumerate() {
            let at = view.project(position);
            assert!(
                at.x > 32. && at.x < area.size.x - 32. && at.y > 80. && at.y < area.size.y - 40.
            );
            for offset in [Vec2::ZERO, Vec2::splat(15.), Vec2::splat(-15.)] {
                for help in [false, true] {
                    assert_eq!(view.pick_window(at + offset, &state, help), Some(i as u8));
                }
            }
        }
        assert_eq!(view.pick_window(Vec2::ZERO, &state, true), None);
    }
}

#[test]
fn hose_tracks_one_finger_and_preserves_water_on_pause() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.help = help;
                g.timer = true;
                g.train(Arena::FireCrew, v, false);
                let view = floor::View::treasure(g.area);
                let ui = buttons(&g);
                let start = Vec2::new(215., 702.);
                pointer(&mut g, &ui, 1, start, Started);
                advance(&mut g, 0.2);
                assert_eq!(g.screen, Screen::Ready);
                let first = g.session.fire_state().unwrap();
                let target = first.target.unwrap() as usize;
                let at = view.project(first.positions[target]);
                pointer(&mut g, &ui, 1, at, Moved);
                pointer(&mut g, &ui, 2, start, Started);
                pointer(&mut g, &ui, 2, start, Ended);
                advance(&mut g, 0.2);
                let partial = g.session.fire_state().unwrap();
                assert!(partial.progress[target] > 0. && partial.progress[target] < 1.);
                tap(&mut g, Act::Pause);
                advance(&mut g, 35.);
                assert_eq!(g.session.fire_state().unwrap().progress, partial.progress);
                tap(&mut g, Act::Resume);
                advance(&mut g, 0.1);
                assert_eq!(g.session.fire_state().unwrap().progress, partial.progress);
                pointer(&mut g, &ui, 3, at, Started);
                while g.screen == Screen::Run {
                    let state = g.session.fire_state().unwrap();
                    if let Some(i) = state.target {
                        pointer(
                            &mut g,
                            &ui,
                            3,
                            view.project(state.positions[i as usize]),
                            Moved,
                        );
                    }
                    advance(&mut g, 1. / 30.);
                    assert!(g.session.tick < 1400);
                }
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert_eq!(
                    g.session.ghost().unwrap().hits_at(g.session.tick),
                    first.total
                );
                assert!(buttons(&g).regions.is_empty());
            }
        }
    }
}

#[test]
fn one_glide_per_swipe_or_tap_even_after_a_pause() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.help = help;
                g.timer = true;
                g.train(Arena::IcePenguin, v, false);
                let ui = buttons(&g);
                let first = g.session.penguin_state().unwrap();
                let view = floor::View::circuit(g.area, first.size);
                let center = view.cell(first.cell);
                pointer(&mut g, &ui, 1, center, Started);
                pointer(&mut g, &ui, 1, center, Ended);
                assert_eq!(g.screen, Screen::Ready);
                let mut sent = 0usize;
                let mut paused = false;
                while matches!(g.screen, Screen::Ready | Screen::Run) {
                    let p = g.session.penguin_state().unwrap();
                    if p.ready {
                        assert_eq!(p.moves, sent);
                        let d = p.next_slide().expect("route");
                        assert_eq!(p.advice, help.then_some(d));
                        let axis = [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X][d as usize];
                        let at = view.cell(p.cell);
                        let dest = at + axis * 45.;
                        if sent.is_multiple_of(2) {
                            pointer(&mut g, &ui, 2, at, Started);
                            pointer(&mut g, &ui, 2, dest, Moved);
                            pointer(&mut g, &ui, 2, at - axis * 38., Ended);
                        } else {
                            pointer(&mut g, &ui, 3, dest, Started);
                            pointer(&mut g, &ui, 3, dest, Ended);
                        }
                        sent += 1;
                        assert_eq!(g.screen, Screen::Run);
                    } else if !paused && p.sliding {
                        tap(&mut g, Act::Pause);
                        advance(&mut g, 35.);
                        assert_eq!(g.session.penguin_state(), Some(p));
                        tap(&mut g, Act::Resume);
                        paused = true;
                    }
                    advance(&mut g, 1. / 30.);
                    assert!(g.session.tick < 2400);
                }
                assert!(paused);
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert_eq!(g.session.penguin_state().unwrap().moves, sent);
                assert_eq!(
                    g.session.ghost().unwrap().hits_at(g.session.tick),
                    first.total
                );
                assert!(buttons(&g).regions.is_empty());
            }
        }
    }
}
