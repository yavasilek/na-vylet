use super::*;

#[test]
fn summer_controls_fit_portrait_landscape_and_folding_panes() {
    for (w, h, pad) in [
        (410, 744, [0; 4]),
        (720, 1600, [0, 45, 0, 30]),
        (940, 484, [47, 0, 15, 0]),
        (1280, 800, [670, 0, 0, 0]),
        (1280, 800, [0, 0, 670, 0]),
        (768, 768, [0; 4]),
        (2200, 1080, [0, 30, 0, 20]),
    ] {
        let (mut g, _dir) = isolated();
        let window = Window {
            resolution: WindowResolution::new(w, h),
            ..default()
        };
        let area = Area::fit(&window, pad);
        g.area = area;
        g.train(Arena::IceCream, 2, false);
        let ui = buttons(&g);
        let view = floor::View::treasure(area);
        for n in 0..4 {
            let action = Act::Scoop(n);
            let r = ui.regions.iter().find(|(_, a)| *a == action).unwrap().0;
            assert!(r.min.min_element() > 0. && r.max.cmple(area.size).all());
            assert!(r.width() >= 64. && r.height() >= 64.);
            assert!(
                r.min.y > view.project([0., 1.55, 0.]).y || r.min.x > view.project([4.5, 4., 0.]).x
            );
            for delta in [Vec2::splat(-28.), Vec2::ZERO, Vec2::splat(28.)] {
                assert_eq!(ui.hit(r.center() + delta), Some(action));
            }
        }
        for command in [0, 4, 13, 50, 78, 96, 100] {
            let px = view
                .project([(command as f32 * 0.01 - 0.5) * 7.2, 1., 0.])
                .x;
            assert_eq!(((view.boat_target(px) + 1.) * 50.).round() as u8, command);
        }
    }
}

#[test]
fn drag_boat_with_one_finger_across_every_course_and_resume() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.timer = true;
            g.store.edit().level = level;
            g.train(Arena::RescueBoat, variant, false);
            let view = floor::View::treasure(g.area);
            let ui = buttons(&g);
            let aim = |x: f32| view.project([(x - 0.5) * 7.2, 1., 0.]);
            pointer(&mut g, &ui, 1, aim(0.), Started);
            pointer(&mut g, &ui, 2, aim(1.), Started);
            pointer(&mut g, &ui, 2, aim(1.), Ended);
            advance(&mut g, 0.125);
            let state = g.session.boat_state().unwrap();
            assert!(state.boat < 0.5);
            tap(&mut g, Act::Pause);
            advance(&mut g, 62.);
            assert_eq!(g.session.boat_state(), Some(state));
            tap(&mut g, Act::Resume);
            let ui = buttons(&g);
            pointer(&mut g, &ui, 3, aim(state.bunny), Started);
            while g.screen == Screen::Run {
                let sx = g.session.boat_state().unwrap().bunny;
                pointer(&mut g, &ui, 3, aim(sx), Moved);
                advance(&mut g, 1. / 30.);
                assert!(g.session.tick < 1800);
            }
            assert_eq!(g.session.outcome, Outcome::Completed);
            assert_eq!(
                g.session.ghost().unwrap().hits_at(g.session.tick),
                state.total
            );
        }
    }
}

#[test]
fn only_a_deliberate_scoop_counts_and_errors_keep_the_cone() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.help = variant == 2;
            g.timer = true;
            g.train(Arena::IceCream, variant, false);
            let ui = buttons(&g);
            let at = Vec2::new(200., 430.);
            pointer(&mut g, &ui, 1, at, Started);
            pointer(&mut g, &ui, 1, at, Ended);
            assert_eq!(g.screen, Screen::Ready);
            let s = g.session.cream_state().unwrap();
            let key = Act::Scoop(s.order[0]);
            let p = center(&ui, key);
            pointer(&mut g, &ui, 2, p, Started);
            pointer(&mut g, &ui, 2, at, Moved);
            pointer(&mut g, &ui, 2, p, Ended);
            assert_eq!(g.screen, Screen::Ready);
            tap(&mut g, key);
            tap(&mut g, Act::Scoop(s.order[1]));
            advance(&mut g, 0.25);
            assert_eq!(g.session.cream_state().unwrap().scoops, 1);
            tap(&mut g, Act::Scoop((s.order[1] + 1) % 4));
            advance(&mut g, 0.06);
            let wrong = g.session.cream_state().unwrap();
            assert_eq!(wrong.feedback, -1);
            assert_eq!(wrong.scoops, 1);
            tap(&mut g, Act::Pause);
            advance(&mut g, 70.);
            tap(&mut g, Act::Resume);
            assert_eq!(g.session.cream_state(), Some(wrong));
            while g.screen == Screen::Run {
                let current = g.session.cream_state().unwrap();
                if current.can_scoop {
                    tap(&mut g, Act::Scoop(current.order[current.scoops]));
                }
                advance(&mut g, 0.05);
                assert!(g.session.tick < 1000);
            }
            assert_eq!(g.session.outcome, Outcome::Completed);
            assert_eq!(g.session.ghost().unwrap().hits_at(g.session.tick), s.total);
        }
    }
}
