use super::*;

#[test]
fn circuit_contacts_match_tiles_on_both_sides_of_the_hinge() {
    use bevy::camera::CameraProjection;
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
        for size in [3, 4] {
            let view = floor::View::circuit(area, size);
            let matrix = PerspectiveProjection {
                fov: floor::fov(area.size.x / area.size.y),
                aspect_ratio: area.viewport.width() / area.viewport.height(),
                ..default()
            }
            .get_clip_from_view()
                * view.camera.to_matrix().inverse();
            let coord = |n: usize| (n as f32 + 0.5 - size as f32 / 2.) * rules::FLOOR_CELL;
            for i in 0..size * size {
                let ndc = matrix.project_point3(Vec3::new(coord(i % size), 0.12, coord(i / size)));
                let at = area.viewport.center()
                    + ndc.truncate() * Vec2::new(0.5, -0.5) * area.viewport.size();
                assert!(at.distance(view.cell(i)) < 0.01);
                assert!(
                    at.x > 30.
                        && at.x < area.size.x - 30.
                        && at.y > 92.
                        && at.y < area.size.y - 35.
                );
                for shift in [Vec2::splat(24.), -Vec2::splat(24.), Vec2::ZERO] {
                    assert_eq!(view.pick_circuit(at + shift), Some(i as u8));
                }
            }
            assert_eq!(view.pick_circuit(Vec2::new(5., 5.)), None);
        }
    }
}

fn touch_cell(g: &mut Game, index: usize) {
    let board = g.session.circuit_state().unwrap();
    let p = floor::View::circuit(g.area, board.size).cell(index);
    let ui = buttons(g);
    pointer(g, &ui, 4, p, Started);
    pointer(g, &ui, 4, p, Ended);
}

#[test]
fn quarter_turns_are_queued_once_and_discarded_when_pausing() {
    let (mut g, _dir) = isolated();
    g.train(Arena::PowerGrid, 0, false);
    let ui = buttons(&g);
    let at = Vec2::new(29., 770.);
    pointer(&mut g, &ui, 2, at, Started);
    assert_eq!(g.screen, Screen::Ready);
    let s = g.session.circuit_state().unwrap();
    let view = floor::View::circuit(g.area, s.size);
    let corner = s
        .pipes
        .iter()
        .position(|x| matches!(x, 3 | 6 | 9 | 12))
        .unwrap();
    let p = view.cell(corner);
    pointer(&mut g, &ui, 1, p, Started);
    pointer(&mut g, &ui, 2, view.cell(2), Started);
    pointer(&mut g, &ui, 1, p, Ended);
    touch_cell(&mut g, corner);
    assert_eq!(g.session.tick, 0);
    advance(&mut g, 0.05);
    let after = g.session.circuit_state().unwrap();
    assert_eq!(after.turns, 2);
    assert_eq!(
        after.pipes[corner],
        (s.pipes[corner] << 2) & 15 | s.pipes[corner] >> 2
    );
    touch_cell(&mut g, 0);
    tap(&mut g, Act::Pause);
    advance(&mut g, 12.);
    assert_eq!(g.session.circuit_state(), Some(after));
    tap(&mut g, Act::Resume);
    advance(&mut g, 0.1);
    assert_eq!(g.session.circuit_state().unwrap().turns, 2);
}

#[test]
fn full_circuit_records_simultaneous_connections_and_respects_help() {
    for level in [Level::Rookie, Level::Pro] {
        for variant in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.help = help;
                g.timer = true;
                g.train(Arena::PowerGrid, variant, false);
                let mut samples = vec![];
                loop {
                    let b = g.session.circuit_state().unwrap();
                    samples.push((g.session.tick, b.best));
                    if b.lit {
                        break;
                    }
                    let tile = b.next_turn().unwrap();
                    assert_eq!(b.advice, help.then_some(tile));
                    touch_cell(&mut g, tile as usize);
                    advance(&mut g, 0.04);
                    assert!(g.session.tick < 240);
                }
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert!(buttons(&g).regions.is_empty());
                g.elapsed = 0.8;
                assert!(buttons(&g).regions.iter().any(|(_, a)| *a == Act::Repeat));
                let ghost = g.session.ghost().unwrap();
                for (t, n) in samples {
                    assert_eq!(ghost.hits_at(t), n);
                }
            }
        }
    }
}

#[test]
fn lander_holds_and_releases_across_pauses_and_rewards_a_soft_landing() {
    for level in [Level::Rookie, Level::Pro] {
        for v in 0..3 {
            for help in [false, true] {
                let (mut g, _dir) = isolated();
                g.store.edit().level = level;
                g.help = help;
                g.timer = true;
                g.train(Arena::MoonLanding, v, false);
                let normal = Session::training(Arena::MoonLanding, level, g.session.seed, v)
                    .lander_state()
                    .unwrap();
                let start = g.session.lander_state().unwrap();
                assert_eq!(start.safe_speed > normal.safe_speed, help);
                let at = Vec2::new(155., 711.);
                let ui = buttons(&g);
                pointer(&mut g, &ui, 1, at, Started);
                pointer(&mut g, &ui, 1, at, Ended);
                let mut paused = false;
                while g.screen == Screen::Run {
                    let l = g.session.lander_state().unwrap();
                    assert_eq!(l.missed, 0);
                    if l.brake && g.input.stick.is_none() {
                        pointer(&mut g, &ui, 1, at, Started);
                        pointer(&mut g, &ui, 3, at, Started);
                        pointer(&mut g, &ui, 3, at, Ended);
                        assert_eq!(g.input.stick.unwrap().id, 1);
                    } else if !l.brake && g.input.stick.is_some() {
                        pointer(&mut g, &ui, 1, at, Ended);
                    }
                    if !paused && l.thrust {
                        tap(&mut g, Act::Pause);
                        advance(&mut g, 45.);
                        assert_eq!(g.session.lander_state(), Some(l));
                        tap(&mut g, Act::Resume);
                        assert!(g.input.stick.is_none());
                        paused = true;
                        continue;
                    }
                    advance(&mut g, 1. / 30.);
                    assert!(g.session.tick < 2550);
                }
                assert!(paused);
                assert_eq!(g.session.outcome, Outcome::Completed);
                assert_eq!(
                    g.session.ghost().unwrap().hits_at(g.session.tick),
                    start.total
                );
            }
        }
    }
}
