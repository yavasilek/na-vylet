use super::*;

#[test]
fn shortcut_opens_the_last_row_without_starting_a_race() {
    let (mut g, _dir) = isolated();
    for size in [
        Vec2::new(410., 744.),
        Vec2::new(790., 416.),
        Vec2::new(744., 744.),
        Vec2::new(410., 950.),
    ] {
        g.area.size = size;
        g.scroll = 0.;
        let hud = buttons(&g);
        let all = count() == Arena::ALL.len();
        assert_eq!(hud.regions.iter().any(|(_, a)| *a == Act::NewMaps), all);
        if all {
            let shortcut = center(&hud, Act::NewMaps);
            assert!(shortcut.y > 0. && shortcut.y < size.y);
            tap(&mut g, Act::NewMaps);
            assert_eq!(g.screen, Screen::Home);
            assert_eq!(g.scroll, hud.max_scroll);
            let bottom = buttons(&g);
            for arena in [Arena::LightBeam, Arena::CrystalBounce] {
                let act = Act::Go(Screen::Select(arena));
                let at = center(&bottom, act);
                assert_eq!(bottom.hit(at), Some(act));
                assert!(at.y > 0. && at.y < size.y);
            }
            if size.x > size.y * 1.15 {
                assert_eq!(center(&hud, Act::Race), center(&bottom, Act::Race));
            }
        }
    }
}

#[test]
fn new_badges_follow_each_profiles_medals() {
    if count() != Arena::ALL.len() {
        return;
    }
    let (mut g, _dir) = isolated();
    tap(&mut g, Act::NewMaps);
    let badges = |game: &Game| {
        let (canvas, _) = layout(game);
        let hud = buttons(game);
        canvas
            .layers
            .iter()
            .filter_map(|layer| match &layer.paint {
                Paint::Label(text, ..) if text == "НОВОЕ" => {
                    let Some(Act::Go(Screen::Select(arena))) = hud.hit(layer.rect.center()) else {
                        panic!("badge must point to a playable card");
                    };
                    Some(arena)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(badges(&g), [Arena::LightBeam, Arena::CrystalBounce]);
    g.store
        .edit()
        .best
        .insert("light_beam/start/help".into(), 751);
    assert_eq!(badges(&g), [Arena::CrystalBounce]);
    g.store
        .edit()
        .best
        .insert("crystal_bounce/pro/normal".into(), 477);
    assert!(badges(&g).is_empty());
    g.store.data.active = 1;
    assert_eq!(badges(&g), [Arena::LightBeam, Arena::CrystalBounce]);
}

#[test]
fn newest_records_are_one_tap_away_on_both_screen_orientations() {
    if count() != Arena::ALL.len() {
        return;
    }
    let (mut g, _dir) = isolated();
    let before = g.store.data.clone();
    for size in [Vec2::new(410., 744.), Vec2::new(790., 416.)] {
        g.area.size = size;
        g.go(Screen::Records(Level::Rookie, false));
        let latest = center(&buttons(&g), Act::Page(2));
        tap(&mut g, Act::Page(2));
        assert_eq!(g.page, 2);
        tap(&mut g, Act::Go(Screen::Records(Level::Pro, false)));
        tap(&mut g, Act::Go(Screen::Records(Level::Pro, true)));
        assert_eq!(g.page, 2);
        let (canvas, _) = layout(&g);
        for arena in [
            Arena::RescueBoat,
            Arena::IceCream,
            Arena::MiniGolf,
            Arena::TrafficJam,
            Arena::FlowerTrail,
            Arena::FruitRush,
            Arena::LightBeam,
            Arena::CrystalBounce,
        ] {
            assert!(canvas.layers.iter().any(|layer| matches!(
                &layer.paint, Paint::Label(text, ..) if text == arena.title()
            )));
        }
        assert_eq!(center(&buttons(&g), Act::Page(0)), latest);
        tap(&mut g, Act::Page(-2));
        assert_eq!(g.page, 0);
        tap(&mut g, Act::Back);
    }
    assert_eq!(g.store.data, before);
}

fn ski_at(g: &Game, x: f32) -> Vec2 {
    Vec2::new(
        g.area.size.x * 0.5 + x * control::ski_span(g.area),
        g.area.size.y - 70.,
    )
}

#[test]
fn ski_target_survives_short_contact_drag_and_second_finger() {
    let (mut g, _dir) = isolated();
    g.train(Arena::IceSlalom, 0, false);
    let ui = buttons(&g);
    let left = ski_at(&g, -0.66);
    let right = ski_at(&g, 0.8);
    pointer(&mut g, &ui, 2, left, Started);
    pointer(&mut g, &ui, 2, left, Ended);
    advance(&mut g, 0.1);
    assert!((g.session.slalom_state().unwrap().aim + 0.66).abs() < 0.001);
    pointer(&mut g, &ui, 1, left, Started);
    pointer(&mut g, &ui, 1, right, Moved);
    pointer(&mut g, &ui, 3, left, Started);
    pointer(&mut g, &ui, 3, left, Ended);
    advance(&mut g, 0.3);
    assert!((g.session.slalom_state().unwrap().aim - 0.8).abs() < 0.001);
    pointer(&mut g, &ui, 1, right, Canceled);
    let paused = g.session.slalom_state();
    advance(&mut g, 5.);
    assert_eq!(g.screen, Screen::Pause);
    assert_eq!(paused, g.session.slalom_state());
    assert!(g.input.stick.is_none());
}

#[test]
fn three_slalom_runs_on_each_level_through_slider_hits() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.timer = true;
            g.train(Arena::IceSlalom, v, false);
            for _ in 0..12 {
                let s = g.session.slalom_state().unwrap();
                let at = ski_at(&g, s.target);
                let ui = buttons(&g);
                pointer(&mut g, &ui, 11, at, Started);
                pointer(&mut g, &ui, 11, at, Ended);
                advance(&mut g, s.eta as f64 + 0.04);
                let next = g.session.slalom_state().unwrap();
                assert_eq!(next.passed, s.passed + 1);
                assert_eq!(next.missed, 0);
                if g.screen == Screen::Result {
                    break;
                }
            }
            assert_eq!(g.session.outcome, Outcome::Completed);
            assert!(g.store.slot().won(Arena::IceSlalom));
        }
    }
}

#[test]
fn keeper_arrows_and_inner_pad_edges_select_the_lane_shown_on_the_pitch() {
    for (w, h, insets) in [
        (940, 484, [0; 4]),
        (940, 484, [47, 0, 15, 0]),
        (720, 1600, [0, 45, 0, 30]),
        (1280, 800, [670, 0, 0, 0]),
    ] {
        let window = Window {
            resolution: WindowResolution::new(w, h),
            ..default()
        };
        let (mut g, _dir) = isolated();
        g.area = Area::fit(&window, insets);
        g.train(Arena::GoalKeeper, 1, false);
        g.start();
        let view = floor::View::keeper(g.area);
        for side in [-1, 0, 1] {
            let x = rules::KeeperState::zone_x(side);
            for spot in [[x, 0.038, -1.08], [x - side as f32 * 0.64, 0., 0.]] {
                let p = g.area.origin + view.project(spot) * g.area.scale;
                let ui = buttons(&g);
                pointer(&mut g, &ui, 5, p, Started);
                pointer(&mut g, &ui, 5, p, Ended);
                advance(&mut g, 0.05);
                assert_eq!(
                    g.session.keeper_state().unwrap().choice,
                    Some(side),
                    "{w}×{h}, {spot:?}"
                );
                // Ensure the next contact cannot pass on a stale choice.
                let other = if side == 0 { 1 } else { 0 };
                g.act(Act::Guard(other));
                advance(&mut g, 0.05);
                assert_eq!(g.session.keeper_state().unwrap().choice, Some(other));
            }
        }
    }
}

#[test]
fn keeper_allows_corrections_and_records_the_save_on_contact() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.timer = true;
            g.train(Arena::GoalKeeper, v, false);
            tap(&mut g, Act::Jump);
            advance(&mut g, 0.2);
            assert_eq!(g.session.keeper_state().unwrap().choice, None);
            let target = g.session.keeper_state().unwrap().target.unwrap();
            tap(&mut g, Act::Guard(if target == 1 { -1 } else { 1 }));
            advance(&mut g, 0.2);
            let before = g.session.keeper_state();
            tap(&mut g, Act::Pause);
            advance(&mut g, 5.);
            assert_eq!(before, g.session.keeper_state());
            tap(&mut g, Act::Resume);
            let mut saves = vec![];
            while g.screen == Screen::Run {
                let state = g.session.keeper_state().unwrap();
                if state.can_move
                    && let Some(side) = state.target
                    && state.choice != Some(side)
                {
                    if state.saves % 2 == 0 {
                        tap(&mut g, Act::Guard(side));
                    } else {
                        let ui = buttons(&g);
                        let at = Vec2::new(205. + side as f32 * 132., 394.);
                        pointer(&mut g, &ui, 4, at, Started);
                        pointer(&mut g, &ui, 4, at, Ended);
                    }
                }
                advance(&mut g, 1. / 60.);
                if g.session.keeper_state().unwrap().saves != state.saves {
                    saves.push(g.session.tick);
                }
                assert!(g.session.tick < 2100);
            }
            let last = g.session.keeper_state().unwrap();
            assert_eq!(last.missed, 0);
            assert_eq!(last.saves, last.total);
            assert_eq!(g.session.outcome, Outcome::Completed);
            let ghost = g.session.ghost().unwrap();
            for (i, tick) in saves.into_iter().enumerate() {
                assert_eq!(ghost.hits_at(tick - 1), i);
                assert_eq!(ghost.hits_at(tick), i + 1);
            }
        }
    }
}
