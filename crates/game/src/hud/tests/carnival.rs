use super::*;

#[test]
fn new_cards_open_from_the_last_row_and_preserve_the_previous_pair() {
    if count() != Arena::ALL.len() {
        return;
    }
    let (mut g, _dir) = isolated();
    g.area.size = Vec2::new(410., 1000.);
    for arena in [
        Arena::LightBeam,
        Arena::CrystalBounce,
        Arena::FlowerTrail,
        Arena::FruitRush,
        Arena::MiniGolf,
        Arena::TrafficJam,
        Arena::RescueBoat,
        Arena::IceCream,
        Arena::FireCrew,
        Arena::IcePenguin,
        Arena::SeaTreasure,
        Arena::FindPairs,
        Arena::MoonLanding,
        Arena::PowerGrid,
        Arena::TowerStack,
        Arena::BalloonPop,
        Arena::IceSlalom,
        Arena::GoalKeeper,
    ] {
        g.scroll = 0.;
        tap(&mut g, Act::NewMaps);
        let open = Act::Go(Screen::Select(arena));
        let bottom = buttons(&g);
        if center(&bottom, open).y < 80. {
            // Reach the older cards by dragging, without opening the card
            // under the first contact.
            let start = center(&bottom, Act::Go(Screen::Select(Arena::FireCrew)));
            let end = start + Vec2::Y * 380.;
            pointer(&mut g, &bottom, 7, start, Started);
            pointer(&mut g, &bottom, 7, end, Moved);
            pointer(&mut g, &bottom, 7, end, Ended);
            assert_eq!(g.screen, Screen::Home);
        }
        let at = center(&buttons(&g), open);
        assert!(at.y > 0. && at.y < g.area.size.y);
        tap(&mut g, open);
        assert_eq!(g.screen, Screen::Select(arena));
        tap(&mut g, Act::Train(arena, 2));
        assert_eq!(g.session.arena, arena);
        g.go(Screen::Home);
    }
}

#[test]
fn balloon_centers_match_the_renderer_across_the_entire_orbit() {
    use bevy::camera::CameraProjection;
    for (w, h, pad) in [
        (410, 744, [0; 4]),
        (720, 1600, [0, 45, 0, 30]),
        (940, 484, [47, 0, 15, 0]),
        (1280, 800, [670, 0, 0, 0]),
        (768, 768, [0; 4]),
        (2200, 1080, [0, 30, 0, 20]),
    ] {
        let window = Window {
            resolution: WindowResolution::new(w, h),
            ..default()
        };
        let area = Area::fit(&window, pad);
        let view = floor::View::balloons(area);
        let matrix = PerspectiveProjection {
            fov: floor::fov(area.size.x / area.size.y),
            aspect_ratio: area.viewport.width() / area.viewport.height(),
            ..default()
        }
        .get_clip_from_view()
            * view.camera.to_matrix().inverse();
        for v in 0..3 {
            let mut game = Session::training(Arena::BalloonPop, Level::Rookie, 25, v);
            for _ in 0..700 {
                let b = game.balloon_state().unwrap();
                for (i, p) in b.positions.iter().enumerate() {
                    let ndc = matrix.project_point3(Vec3::from(*p));
                    let at = area.viewport.center()
                        + ndc.truncate() * Vec2::new(0.5, -0.5) * area.viewport.size();
                    assert!(at.distance(view.project(*p)) < 0.01);
                    assert!(
                        at.x > 32.
                            && at.x < area.size.x - 32.
                            && at.y > 102.
                            && at.y < area.size.y - 44.
                    );
                    assert_eq!(view.pick_balloon(at + Vec2::X * 28., &b), Some(i as u8));
                }
                game.step(default());
            }
        }
    }
}

#[test]
fn new_games_accept_screen_taps_and_record_exact_points_in_ghosts() {
    for arena in [Arena::TowerStack, Arena::BalloonPop] {
        for level in [Level::Rookie, Level::Pro] {
            for variant in 0..3 {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.timer = true;
                g.train(arena, variant, false);
                let mut hits = vec![];
                if arena == Arena::TowerStack {
                    tap(&mut g, Act::Jump);
                    advance(&mut g, 1. / 60.);
                    assert!(!g.session.tower_state().unwrap().dropping);
                } else {
                    let ui = buttons(&g);
                    pointer(&mut g, &ui, 1, Vec2::new(205., 700.), Started);
                    assert_eq!(g.screen, Screen::Ready);
                }
                while g.screen != Screen::Result {
                    if let Some(t) = g.session.tower_state()
                        && t.perfect
                    {
                        if t.placed % 2 == 0 {
                            tap(&mut g, Act::Jump)
                        } else {
                            let ui = buttons(&g);
                            let p = Vec2::new(142., 352.);
                            pointer(&mut g, &ui, 4, p, Started);
                            pointer(&mut g, &ui, 4, p, Ended);
                        }
                    }
                    if let Some(b) = g.session.balloon_state()
                        && b.can_pop
                    {
                        let ui = buttons(&g);
                        let view = floor::View::balloons(g.area);
                        let i = b.symbols.iter().position(|&x| x == b.target).unwrap();
                        let p = view.project(b.positions[i]);
                        pointer(&mut g, &ui, 1, p, Started);
                        let other = view.project(b.positions[(i + 1) % 3]);
                        pointer(&mut g, &ui, 2, other, Started);
                        pointer(&mut g, &ui, 2, other, Ended);
                        pointer(&mut g, &ui, 1, p, Ended);
                        assert_eq!(g.input.next.tile, Some(i as u8));
                    }
                    advance(&mut g, 1. / 60.);
                    let (n, missed) = if let Some(t) = g.session.tower_state() {
                        (t.placed, t.missed)
                    } else {
                        let b = g.session.balloon_state().unwrap();
                        (b.popped, b.missed)
                    };
                    assert_eq!(missed, 0);
                    if n != hits.len() {
                        hits.push(g.session.tick);
                        if n == 1 {
                            tap(&mut g, Act::Pause);
                            advance(&mut g, 2.);
                            assert_eq!(g.session.tick, hits[0]);
                            tap(&mut g, Act::Resume);
                        }
                    }
                    assert!(g.session.tick < 2700);
                }
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert!(g.store.slot().won(arena));
                let ghost = g.session.ghost().unwrap();
                for (i, t) in hits.into_iter().enumerate() {
                    assert_eq!(ghost.hits_at(t - 1), i);
                    assert_eq!(ghost.hits_at(t), i + 1);
                }
            }
        }
    }
}
