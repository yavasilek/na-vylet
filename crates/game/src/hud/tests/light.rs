use super::*;

fn touch(g: &mut Game, ui: &Hud, id: u64, at: Vec2, phase: bevy::input::touch::TouchPhase) {
    pointer(g, ui, id, g.area.origin + at * g.area.scale, phase);
}

fn verify_replay(g: &Game, total: usize) {
    assert_eq!(g.screen, Screen::Result);
    assert_eq!(g.session.outcome, Outcome::Completed);
    let ghost = g.session.ghost().unwrap();
    assert!(ghost.compatible(&g.session));
    assert_eq!(ghost.hits_at(g.session.tick), total);
    let reloaded = Store::load(g.store.folder.clone(), 2);
    assert!(reloaded.slot().ghosts.values().any(|v| v == &ghost));
}

fn areas() -> impl Iterator<Item = Area> {
    [
        (410, 744, [0; 4]),
        (720, 1600, [0, 40, 0, 50]),
        (940, 484, [44, 0, 14, 0]),
        (768, 768, [0; 4]),
        (1280, 800, [670, 0, 0, 0]),
        (1280, 800, [0, 0, 670, 0]),
    ]
    .into_iter()
    .map(|(w, h, insets)| {
        Area::fit(
            &Window {
                resolution: WindowResolution::new(w, h),
                ..default()
            },
            insets,
        )
    })
}

#[test]
fn only_an_intentional_mirror_turn_starts_the_round() {
    for area in areas() {
        for level in [Level::Rookie, Level::Pro] {
            for variant in 0..3 {
                let (mut g, _dir) = isolated();
                g.area = area;
                g.store.edit().level = level;
                g.help = variant == 2;
                g.timer = true;
                g.train(Arena::LightBeam, variant, true);
                let s = g.session.beacon_state().unwrap();
                let view = floor::View::circuit(area, s.size);
                let ui = buttons(&g);
                let source = view.cell(s.source as usize);
                let mirror = view.cell(s.target.unwrap() as usize);
                for from in [source, mirror] {
                    touch(&mut g, &ui, 1, from, Started);
                    touch(&mut g, &ui, 1, source, Ended);
                }
                advance(&mut g, 0.5);
                assert_eq!(g.screen, Screen::Ready);
                assert_eq!(g.session.tick, 0);
                for _ in 0..12 {
                    if g.screen == Screen::Result {
                        break;
                    }
                    let target = g.session.beacon_state().unwrap().target.unwrap();
                    let p = view.cell(target as usize);
                    assert_eq!(view.pick_circuit(p), Some(target));
                    for phase in [Started, Ended] {
                        touch(&mut g, &ui, 1, p, phase);
                    }
                    advance(&mut g, 0.2);
                }
                verify_replay(&g, s.total);
            }
        }
    }
}

#[test]
fn paddle_uses_the_visible_rail_and_keeps_progress_across_a_pause() {
    for area in areas() {
        for (i, level) in [Level::Rookie, Level::Pro].into_iter().enumerate() {
            for variant in 0..3 {
                let (mut g, _dir) = isolated();
                g.area = area;
                g.store.edit().level = level;
                g.help = variant == 2;
                g.timer = true;
                g.train(Arena::CrystalBounce, variant, true);
                let ui = buttons(&g);
                let view = floor::View::golf(area);
                let point = |x| view.project([x, 0.2, 3.25]);
                for phase in [Started, Ended] {
                    touch(&mut g, &ui, 5, point(2.), phase);
                }
                assert_eq!(g.screen, Screen::Ready);
                tap(&mut g, Act::Jump);
                assert_eq!(g.screen, Screen::Run);
                let ui = buttons(&g);
                touch(&mut g, &ui, 1, point(-4.), Started);
                assert_eq!(g.input.next.tile, Some(0));
                touch(&mut g, &ui, 2, point(0.), Started);
                assert_eq!(g.input.next.tile, Some(0));
                touch(&mut g, &ui, 1, point(4.), Moved);
                assert_eq!(g.input.next.tile, Some(100));
                touch(&mut g, &ui, 1, point(0.), Ended);
                assert_eq!(g.input.next.tile, Some(50));
                advance(&mut g, 0.2);
                let before = g.session.crystal_state().unwrap();
                tap(&mut g, Act::Pause);
                advance(&mut g, 30.);
                tap(&mut g, Act::Resume);
                assert_eq!(g.session.crystal_state().unwrap(), before);
                let ui = buttons(&g);
                touch(&mut g, &ui, 3, point(0.), Started);
                while g.screen == Screen::Run {
                    let target = g.session.crystal_state().unwrap().target;
                    let at = point(f32::from(target) * 0.08 - 4.);
                    touch(&mut g, &ui, 3, at, Moved);
                    assert_eq!(g.input.next.tile, Some(target));
                    advance(&mut g, if i == 0 { 0.15 } else { 0.1 });
                    assert!(g.session.tick <= 3900);
                }
                verify_replay(&g, before.total);
            }
        }
    }
}
