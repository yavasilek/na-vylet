use super::*;

fn touch(g: &mut Game, at: Vec2) {
    let ui = buttons(g);
    pointer(g, &ui, 1, at, Started);
    pointer(g, &ui, 1, at, Ended);
}

#[test]
fn hook_follows_the_release_point_even_on_a_single_frame_tap() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.help = help;
                g.timer = true;
                g.train(Arena::SeaTreasure, v, false);
                let view = floor::View::treasure(g.area);
                let total = g.session.treasure_state().unwrap().total;
                while g.screen != Screen::Result {
                    let s = g.session.treasure_state().unwrap();
                    assert_eq!(s.missed, 0);
                    if s.can_aim && !s.blocked {
                        let point = view.project([s.target * 3.6, 2., 0.]);
                        assert!((view.boat_target(point.x) - s.target).abs() < 0.0001);
                        if s.collected == 0 {
                            let ui = buttons(&g);
                            pointer(&mut g, &ui, 4, Vec2::new(36., 385.), Started);
                            pointer(&mut g, &ui, 5, Vec2::new(345., 412.), Started);
                            pointer(&mut g, &ui, 5, Vec2::new(345., 412.), Ended);
                            pointer(&mut g, &ui, 4, point, Ended);
                        } else {
                            touch(&mut g, point);
                        }
                    }
                    advance(&mut g, 1. / 60.);
                    assert!(g.session.tick < 2900);
                    assert_ne!(g.screen, Screen::Ready);
                }
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert_eq!(g.session.ghost().unwrap().hits_at(g.session.tick), total);
            }
        }
    }
}

#[test]
fn pausing_a_drag_does_not_release_the_magnet() {
    let (mut g, _dir) = isolated();
    g.train(Arena::SeaTreasure, 0, false);
    let ui = buttons(&g);
    pointer(&mut g, &ui, 4, Vec2::new(43., 433.), Started);
    pointer(&mut g, &ui, 4, Vec2::new(315., 433.), Moved);
    advance(&mut g, 0.05);
    let s = g.session.treasure_state().unwrap();
    assert!(s.holding && s.boat > 0.5);
    tap(&mut g, Act::Pause);
    advance(&mut g, 20.);
    assert_eq!(g.session.treasure_state(), Some(s));
    tap(&mut g, Act::Resume);
    advance(&mut g, 0.12);
    let s = g.session.treasure_state().unwrap();
    assert!(!s.holding && s.can_aim);
}

#[test]
fn all_card_layouts_work_by_touch_using_only_seen_faces() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.help = help;
                g.timer = true;
                g.train(Arena::FindPairs, v, false);
                touch(&mut g, Vec2::new(200., 720.));
                assert_eq!(g.screen, Screen::Run);
                let mut known = [None; 25];
                let initial = g.session.pairs_state().unwrap();
                let view = floor::View::circuit(g.area, initial.size);
                let mut paused = false;
                let mut hint = false;
                while g.screen == Screen::Run {
                    let b = g.session.pairs_state().unwrap();
                    if !paused && b.first.is_some() && b.second.is_none() {
                        tap(&mut g, Act::Pause);
                        advance(&mut g, 40.);
                        assert_eq!(g.session.pairs_state(), Some(b));
                        tap(&mut g, Act::Resume);
                        paused = true;
                    }
                    for (k, v) in known.iter_mut().zip(b.cards) {
                        if v.is_some() {
                            *k = v;
                        }
                    }
                    if let Some(i) = b.next_pick(&known) {
                        if let Some(advice) = b.advice {
                            hint = true;
                            assert_eq!(i, advice);
                        }
                        touch(&mut g, view.cell(i as usize));
                    }
                    advance(&mut g, 1. / 60.);
                    assert!(g.session.tick < 2200);
                }
                assert!(paused);
                assert_eq!(help, hint);
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert!(buttons(&g).regions.is_empty());
                assert_eq!(
                    g.session.ghost().unwrap().hits_at(g.session.tick),
                    initial.total
                );
            }
        }
    }
}
