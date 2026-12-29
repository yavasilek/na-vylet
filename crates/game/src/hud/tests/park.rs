use super::*;
use crate::control::golf_aim;
use bevy::input::touch::TouchPhase;

// Board coordinates are logical. Feed pointer() the same physical window
// positions as the touch backend, including scale and the chosen display pane.
fn contact(g: &mut Game, ui: &Hud, id: u64, point: Vec2, phase: TouchPhase) {
    let pixel = g.area.origin + point * g.area.scale;
    pointer(g, ui, id, pixel, phase);
}

fn touch(g: &mut Game, ui: &Hud, id: u64, p: Vec2) {
    contact(g, ui, id, p, Started);
    contact(g, ui, id, p, Ended);
}

fn golf_at(view: &floor::View, [x, z]: [f32; 2]) -> Vec2 {
    view.project([x, 0.2, z])
}

fn check_finish(g: &Game, total: usize) {
    assert_eq!(g.screen, Screen::Result);
    assert_eq!(g.session.outcome, Outcome::Completed);
    let ghost = g.session.ghost().unwrap();
    assert!(ghost.compatible(&g.session));
    assert_eq!(ghost.hits_at(g.session.tick), total);
    let saved = Store::load(g.store.folder.clone(), 2);
    assert!(saved.slot().ghosts.values().any(|entry| entry == &ghost));
}

#[test]
fn flags_and_car_roofs_are_touchable_on_cutouts_and_foldable_panes() {
    for (w, h, pad) in [
        (410, 744, [0; 4]),
        (720, 1600, [0, 45, 0, 30]),
        (940, 484, [47, 0, 15, 0]),
        (1280, 800, [670, 0, 0, 0]),
        (1280, 800, [0, 0, 670, 0]),
        (1200, 1820, [0, 934, 0, 0]),
        (768, 768, [0; 4]),
        (2200, 1080, [0, 30, 0, 20]),
    ] {
        let (mut g, _dir) = isolated();
        let window = Window {
            resolution: WindowResolution::new(w, h),
            ..default()
        };
        g.area = Area::fit(&window, pad);
        let size = g.area.size;
        let inside = |p: Vec2| p.min_element() > 0. && p.cmplt(size).all();
        let field = floor::View::golf(g.area);
        for x in [-3.8, 0., 3.8] {
            for z in [-3.8, 0., 3.8] {
                let p = golf_at(&field, [x, z]);
                assert!(inside(p));
                let picked = field.golf_point(p).unwrap();
                assert!(Vec2::from(picked).distance(Vec2::new(x, z)) < 0.0001);
            }
        }
        assert!(field.golf_point(golf_at(&field, [4.35, 0.])).is_none());
        g.train(Arena::MiniGolf, 0, true);
        let ui = buttons(&g);
        let cup = g.session.golf_state().unwrap().cup;
        let flag = golf_at(&field, crate::world::golf_flag(cup));
        assert!(inside(flag) && ui.hit(flag).is_none());
        contact(&mut g, &ui, 1, flag, Started);
        assert_eq!(golf_aim(&g), Some(cup));
        contact(&mut g, &ui, 1, flag, Ended);
        advance(&mut g, 1. / 30.);
        assert!(g.session.golf_state().unwrap().moving);

        for level in [Level::Rookie, Level::Pro] {
            g.store.edit().level = level;
            g.train(Arena::TrafficJam, 2, true);
            let ui = buttons(&g);
            let s = g.session.traffic_state().unwrap();
            let park = floor::View::circuit(g.area, s.size);
            for i in 0..s.size * s.size {
                let p = park.car(i);
                assert!(inside(p) && ui.hit(p).is_none());
                for d in [-16., 0., 16.] {
                    assert_eq!(park.pick_car(p + Vec2::splat(d)), Some(i as u8));
                }
            }
            let car = s.target.unwrap();
            touch(&mut g, &ui, 2, park.car(car as usize));
            advance(&mut g, 1. / 30.);
            assert_eq!(g.session.traffic_state().unwrap().leaving, Some(car));
        }
    }
}

#[test]
fn leaving_the_green_or_interrupting_aim_cancels_the_shot() {
    let (mut g, _dir) = isolated();
    g.train(Arena::MiniGolf, 1, true);
    let ui = buttons(&g);
    let view = floor::View::golf(g.area);
    let s = g.session.golf_state().unwrap();
    let at = golf_at(&view, s.ball);
    let outside = golf_at(&view, [4.5, 0.]);
    touch(&mut g, &ui, 1, at);
    contact(&mut g, &ui, 1, at, Started);
    contact(&mut g, &ui, 1, outside, Moved);
    assert_eq!(golf_aim(&g), None);
    contact(&mut g, &ui, 1, outside, Ended);
    assert_eq!(g.screen, Screen::Ready);
    contact(&mut g, &ui, 2, at, Started);
    let target = golf_at(&view, s.target.unwrap());
    contact(&mut g, &ui, 2, target, Moved);
    assert!(golf_aim(&g).is_some());
    contact(&mut g, &ui, 2, target, Canceled);
    assert_eq!(g.screen, Screen::Pause);
    tap(&mut g, Act::Resume);
    contact(&mut g, &ui, 2, target, Ended);
    advance(&mut g, 0.5);
    assert_eq!(g.screen, Screen::Ready);
    assert_eq!(g.session.tick, 0);
    assert_eq!(g.session.golf_state(), Some(s));
}

#[test]
fn golf_uses_the_release_point_and_ignores_extra_touches_during_roll() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.timer = true;
            g.help = variant == 2;
            g.train(Arena::MiniGolf, variant, true);
            let field = floor::View::golf(g.area);
            let total = g.session.golf_state().unwrap().total;
            let mut sent = 0;
            while matches!(g.screen, Screen::Run | Screen::Ready) {
                let s = g.session.golf_state().unwrap();
                if let Some(dest) = s.target {
                    let ui = buttons(&g);
                    assert_eq!(s.shots, sent);
                    let ball = golf_at(&field, s.ball);
                    let to = golf_at(
                        &field,
                        if dest == s.cup {
                            crate::world::golf_flag(s.cup)
                        } else {
                            dest
                        },
                    );
                    contact(&mut g, &ui, 7, ball, Started);
                    contact(&mut g, &ui, 7, to, Moved);
                    touch(&mut g, &ui, 8, golf_at(&field, [0., 3.]));
                    assert!(Vec2::from(golf_aim(&g).unwrap()).distance(Vec2::from(dest)) < 0.0001);
                    if sent == 0 {
                        advance(&mut g, 0.3);
                        assert_eq!(g.session.tick, 0);
                        assert_eq!(g.screen, Screen::Ready);
                    }
                    contact(&mut g, &ui, 7, to, Ended);
                    sent += 1;
                    advance(&mut g, 1. / 30.);
                    let rolling = g.session.golf_state().unwrap();
                    assert!(rolling.moving && !rolling.can_shoot);
                    assert_eq!(rolling.shots, sent);
                    touch(&mut g, &ui, 9, ball);
                    assert_eq!(golf_aim(&g), None);
                    if sent == 1 {
                        tap(&mut g, Act::Pause);
                        advance(&mut g, 80.);
                        tap(&mut g, Act::Resume);
                        assert_eq!(g.session.golf_state(), Some(rolling));
                    }
                }
                advance(&mut g, 1. / 30.);
                assert!(g.session.tick < 2100);
            }
            assert_eq!(g.session.golf_state().unwrap().shots, sent);
            assert!(sent <= (1 + 2 * variant as usize) * total);
            check_finish(&g, total);
        }
    }
}

#[test]
fn parking_requires_one_tap_on_the_same_car_and_survives_pause_mid_exit() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            let (mut g, _dir) = isolated();
            g.store.edit().level = level;
            g.timer = true;
            g.help = variant == 2;
            g.train(Arena::TrafficJam, variant, true);
            let ui = buttons(&g);
            let first = g.session.traffic_state().unwrap();
            let park = floor::View::circuit(g.area, first.size);
            let at = |i: u8| park.car(i as usize);
            contact(&mut g, &ui, 2, at(0), Started);
            contact(&mut g, &ui, 2, at((first.size - 1) as u8), Moved);
            contact(&mut g, &ui, 2, at((first.size - 1) as u8), Ended);
            if let Some(empty) = first.cars[..first.size * first.size]
                .iter()
                .position(Option::is_none)
            {
                touch(&mut g, &ui, 3, park.car(empty));
            }
            assert_eq!(g.screen, Screen::Ready);
            if variant == 2 {
                // Every neighbour of this interior car is occupied.
                let i = (first.size + 1) as u8;
                touch(&mut g, &ui, 4, at(i));
                advance(&mut g, 1. / 30.);
                let wrong = g.session.traffic_state().unwrap();
                let n = first.size as u8;
                let blocker =
                    [i - n, i + 1, i + n, i - 1][first.cars[i as usize].unwrap() as usize];
                assert_eq!((wrong.blocked, wrong.blocker), (Some(i), Some(blocker)));
                assert_eq!(wrong.feedback, -1);
                assert_eq!(wrong.cars, first.cars);
                assert_eq!(wrong.cleared, 0);
            }
            let mut sent = 0;
            while matches!(g.screen, Screen::Ready | Screen::Run) {
                let s = g.session.traffic_state().unwrap();
                if s.ready {
                    assert_eq!(s.cleared, sent);
                    let ui = buttons(&g);
                    let i = s.target.unwrap();
                    assert!(s.can_exit(i));
                    contact(&mut g, &ui, 5, at(i), Started);
                    touch(&mut g, &ui, 6, at(0));
                    contact(&mut g, &ui, 5, at(i), Ended);
                    sent += 1;
                    advance(&mut g, 1. / 30.);
                    let moving = g.session.traffic_state().unwrap();
                    assert_eq!(moving.leaving, Some(i));
                    assert_eq!(moving.exit_dir, s.cars[i as usize].unwrap());
                    assert!(moving.exit_progress > 0. && !moving.ready);
                    if sent == 1 {
                        tap(&mut g, Act::Pause);
                        advance(&mut g, 71.);
                        tap(&mut g, Act::Resume);
                        assert_eq!(g.session.traffic_state(), Some(moving));
                        let other = (0..25).find(|&k| moving.can_exit(k)).unwrap();
                        contact(&mut g, &ui, 7, at(other), Started);
                        advance(&mut g, 0.31);
                        contact(&mut g, &ui, 7, at(other), Ended);
                        advance(&mut g, 1. / 30.);
                        let next = g.session.traffic_state().unwrap();
                        assert!(next.ready && next.leaving.is_none());
                        assert_eq!(next.cleared, 1);
                    }
                }
                advance(&mut g, 1. / 30.);
                assert!(g.session.tick < 1000);
            }
            assert_eq!(sent, first.total);
            check_finish(&g, first.total);
        }
    }
}
