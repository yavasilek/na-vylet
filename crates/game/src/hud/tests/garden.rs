use super::*;
use bevy::input::touch::TouchPhase;

fn contact(g: &mut Game, ui: &Hud, id: u64, p: Vec2, phase: TouchPhase) {
    let px = g.area.origin + p * g.area.scale;
    pointer(g, ui, id, px, phase);
}

fn finished(g: &Game, total: usize) {
    assert_eq!(g.screen, Screen::Result);
    assert_eq!(g.session.outcome, Outcome::Completed);
    let ghost = g.session.ghost().unwrap();
    assert!(ghost.compatible(&g.session));
    assert_eq!(ghost.hits_at(g.session.tick), total);
    let after = Store::load(g.store.folder.clone(), 2);
    assert!(after.slot().ghosts.values().any(|v| v == &ghost));
}

#[test]
fn tapping_past_a_rock_keeps_the_clock_stopped() {
    for level in [Level::Rookie, Level::Pro] {
        let (mut g, _dir) = isolated();
        g.store.edit().level = level;
        g.timer = true;
        g.train(Arena::FlowerTrail, 1, true);
        let s = g.session.trail_state().unwrap();
        let ui = buttons(&g);
        let view = floor::View::circuit(g.area, s.size);
        let home = s.path[0] as usize;
        // In every rotation of layout 2 one neighbour is a rock, and
        // the square two steps away in the same direction is empty.
        let blocked = (0..s.size * s.size)
            .find(|&i| {
                (i.abs_diff(home) == 2 * s.size
                    || (i.abs_diff(home) == 2 && i / s.size == home / s.size))
                    && s.rocks & (1 << ((home + i) / 2)) != 0
                    && s.rocks & (1 << i) == 0
            })
            .unwrap();
        for phase in [Started, Ended] {
            contact(&mut g, &ui, 1, view.cell(blocked), phase);
        }
        advance(&mut g, 0.5);
        assert_eq!(g.screen, Screen::Ready);
        assert_eq!(g.session.tick, 0);
        assert_eq!(g.session.trail_state(), Some(s));
        for phase in [Started, Ended] {
            contact(&mut g, &ui, 2, view.cell(s.target.unwrap() as usize), phase);
        }
        advance(&mut g, 1. / 30.);
        assert_eq!(g.screen, Screen::Run);
        assert_eq!(g.session.trail_state().unwrap().count, 2);
    }
}

#[test]
fn reversing_a_drag_before_the_next_tick_still_returns_to_the_flower() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.train(Arena::FlowerTrail, variant, true);
            let s = g.session.trail_state().unwrap();
            let ui = buttons(&g);
            let view = floor::View::circuit(g.area, s.size);
            let home = view.cell(s.path[0] as usize);
            let next = view.cell(s.target.unwrap() as usize);
            contact(&mut g, &ui, 1, home, Started);
            contact(&mut g, &ui, 1, next, Moved);
            contact(&mut g, &ui, 1, home, Ended);
            advance(&mut g, 1. / 60.);
            assert_eq!(g.session.trail_state().unwrap().count, 2);
            advance(&mut g, 1. / 60.);
            let returned = g.session.trail_state().unwrap();
            assert_eq!(returned.count, 1);
            assert_eq!(returned.path, s.path);
            assert_eq!(returned.target, s.target);
        }
    }
}

#[test]
fn trace_every_garden_and_restore_after_rewind_and_pause() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.timer = true;
            g.help = variant == 2;
            g.train(Arena::FlowerTrail, variant, true);
            let s = g.session.trail_state().unwrap();
            let ui = buttons(&g);
            let view = floor::View::circuit(g.area, s.size);
            let cell = |i: u8| view.cell(i as usize);
            let home = cell(s.path[0]);
            let next = cell(s.target.unwrap());
            contact(&mut g, &ui, 1, home, Started);
            contact(&mut g, &ui, 2, next, Started);
            contact(&mut g, &ui, 2, next, Ended);
            advance(&mut g, 0.5);
            assert_eq!(g.screen, Screen::Ready);
            contact(&mut g, &ui, 1, next, Ended);
            advance(&mut g, 1. / 30.);
            assert!(g.session.trail_state().unwrap().count > 1);
            contact(&mut g, &ui, 1, home, Started);
            contact(&mut g, &ui, 1, home, Ended);
            advance(&mut g, 1. / 30.);
            assert_eq!(g.session.trail_state().unwrap().count, 1);
            tap(&mut g, Act::Pause);
            let paused = g.session.trail_state().unwrap();
            advance(&mut g, 100.);
            assert_eq!(g.session.trail_state().unwrap(), paused);
            tap(&mut g, Act::Resume);
            let ui = buttons(&g);
            contact(&mut g, &ui, 3, home, Started);
            while g.screen == Screen::Run {
                let state = g.session.trail_state().unwrap();
                let dest = cell(state.target.unwrap());
                contact(&mut g, &ui, 3, dest, Moved);
                advance(&mut g, 1. / 30.);
                assert!(g.session.tick < 240);
            }
            finished(&g, s.total);
        }
    }
}

#[test]
fn fruit_launches_require_fresh_contact_and_allow_fast_swipes() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.timer = true;
            g.help = variant == 2;
            g.train(Arena::FruitRush, variant, true);
            let v = floor::View::fruit(g.area);
            let ui = buttons(&g);
            let total = g.session.fruit_state().unwrap().total;
            tap(&mut g, Act::Jump);
            assert_eq!(g.screen, Screen::Run);
            advance(&mut g, 0.6);
            let paused = g.session.fruit_state().unwrap();
            assert_eq!(paused.collected, 0);
            tap(&mut g, Act::Pause);
            advance(&mut g, 60.);
            tap(&mut g, Act::Resume);
            assert_eq!(g.session.fruit_state().unwrap(), paused);
            while g.screen == Screen::Run {
                let s = g.session.fruit_state().unwrap();
                for f in s
                    .fruits
                    .iter()
                    .flatten()
                    .filter(|f| !f.picked && f.kind < 2 && (2.5..6.8).contains(&f.y))
                {
                    let p = v.project([f.x, f.y, 0.]);
                    let offset = if variant == 0 {
                        Vec2::ZERO
                    } else {
                        Vec2::Y * v.balloon_radius() * 1.1
                    };
                    contact(&mut g, &ui, 7, p - offset, Started);
                    contact(&mut g, &ui, 7, p + offset, Ended);
                }
                advance(&mut g, 1. / 30.);
                assert!(g.session.tick < 2400);
            }
            finished(&g, total);
        }
    }
}

#[test]
fn fruit_taps_use_the_drawn_radius_with_and_without_help() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                let window = Window {
                    resolution: WindowResolution::new(940, 484),
                    ..default()
                };
                g.area = Area::fit(&window, [47, 0, 15, 0]);
                g.store.edit().level = level;
                g.help = help;
                g.train(Arena::FruitRush, variant, true);
                let ui = buttons(&g);
                let start = center(&ui, Act::Jump);
                contact(&mut g, &ui, 1, start, Started);
                contact(&mut g, &ui, 1, start, Ended);
                assert_eq!(g.screen, Screen::Run);
                advance(&mut g, 0.35);
                let ui = buttons(&g);
                let v = floor::View::fruit(g.area);
                let f = g.session.fruit_state().unwrap().fruits[0].unwrap();
                assert_eq!(f.radius, if help { 0.73 } else { 0.64 });
                // Stay on the outer side of the first lane, clear of all
                // other fruit. Sample both sides of the rim in one frame.
                for (factor, expected) in [(1.01, None), (0.99, Some(0x81))] {
                    let x = f.x + f.x.signum() * f.radius * factor;
                    let p = v.project([x, f.y, 0.]);
                    contact(&mut g, &ui, 1, p, Started);
                    contact(&mut g, &ui, 1, p, Ended);
                    assert_eq!(g.input.next.tile, expected);
                }
                advance(&mut g, 1. / 60.);
                assert_eq!(g.session.fruit_state().unwrap().collected, 1);
            }
        }
    }
}

#[test]
fn a_single_fast_stroke_scores_both_fruit_without_lifting_or_double_counting() {
    let (mut g, _dir) = isolated();
    g.train(Arena::FruitRush, 1, true);
    let v = floor::View::fruit(g.area);
    let ui = buttons(&g);
    let center = v.project([0., 4., 0.]);
    contact(&mut g, &ui, 1, center, Started);
    contact(&mut g, &ui, 1, center, Ended);
    assert_eq!(g.screen, Screen::Ready);
    tap(&mut g, Act::Jump);
    advance(&mut g, 0.8);
    let s = g.session.fruit_state().unwrap();
    let point = |i: usize| {
        let f = s.fruits[i].unwrap();
        v.project([f.x, f.y, 0.])
    };
    let a = point(0);
    let b = point(1);
    let dir = (b - a).normalize() * v.balloon_radius() * 0.95;
    contact(&mut g, &ui, 2, a - dir, Started);
    contact(&mut g, &ui, 2, b + dir, Moved);
    contact(&mut g, &ui, 2, a - dir, Ended);
    advance(&mut g, 1. / 30.);
    let s = g.session.fruit_state().unwrap();
    assert_eq!((s.collected, s.combo), (2, 2));
    assert_eq!(crate::control::fruit_trace(&g).count(), 3);
    tap(&mut g, Act::Pause);
    assert_eq!(crate::control::fruit_trace(&g).count(), 0);
}

#[test]
fn hit_testing_tracks_asymmetric_safe_areas_and_hinges() {
    for (w, h, pad) in [
        (410, 744, [0; 4]),
        (720, 1600, [0, 45, 0, 30]),
        (940, 484, [47, 0, 15, 0]),
        (1280, 800, [670, 0, 0, 0]),
        (1280, 800, [0, 0, 670, 0]),
        (768, 768, [0; 4]),
    ] {
        let (mut g, _dir) = isolated();
        let window = Window {
            resolution: WindowResolution::new(w, h),
            ..default()
        };
        g.area = Area::fit(&window, pad);
        g.store.edit().level = Level::Pro;
        g.train(Arena::FlowerTrail, 2, true);
        let s = g.session.trail_state().unwrap();
        let v = floor::View::circuit(g.area, s.size);
        for n in 0..s.size * s.size {
            let p = v.cell(n);
            assert!(p.min_element() > 0. && p.cmplt(g.area.size).all());
            assert_eq!(v.pick_circuit(p), Some(n as u8));
        }
        g.train(Arena::FruitRush, 1, true);
        let v = floor::View::fruit(g.area);
        for x in [-3.25, 0., 3.25] {
            for y in [0., 4., 8.] {
                let p = v.project([x, y, 0.]);
                assert!(p.min_element() > 0. && p.cmplt(g.area.size).all());
                assert!(v.fruit_point(p).distance(Vec2::new(x, y)) < 1e-4);
            }
        }
    }
}
