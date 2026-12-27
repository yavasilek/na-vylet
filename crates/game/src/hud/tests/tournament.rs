use super::*;
use rules::PentaStage::*;

#[test]
fn penta_real_hit_regions_survive_release_and_change_at_each_leg() {
    let (mut g, _dir) = isolated();
    for (level, left) in [(Level::Rookie, false), (Level::Pro, true)] {
        g.store.edit().left = left;
        g.store.edit().level = level;
        for variant in 0..3 {
            g.train(Arena::Pentasprint, variant, false);
            let mut jumped = false;
            let mut chosen = false;
            let mut stopped = false;
            let mut visited = [false; 5];
            let mut finger = None;
            for _ in 0..2600 {
                if g.screen == Screen::Result {
                    break;
                }
                let state = g.session.penta_state().unwrap();
                let ui = buttons(&g);
                let has_jump = ui.regions.iter().any(|(_, a)| *a == Act::Jump);
                if state.stage != Rope {
                    assert!(!has_jump);
                }
                visited[state.leg as usize - 1] = true;
                let run = matches!(state.stage, Launch | Wall | Sprint)
                    && !state.stop
                    && !(state.transition && matches!(state.next, Some(Rope | Choice)));
                let origin = Vec2::new(192., 620.);
                if run && finger.is_none() {
                    pointer(&mut g, &ui, 51, origin, Started);
                    finger = Some(origin);
                } else if !run && let Some(p) = finger.take() {
                    pointer(&mut g, &ui, 51, p, Ended);
                }
                if run && state.stage == Wall {
                    let p = origin + Vec2::X * 68. * state.side as f32;
                    pointer(&mut g, &ui, 51, p, Moved);
                    finger = Some(p);
                }
                if !chosen && state.stage == Choice && state.armed {
                    let point = Vec2::new(if state.side < 0 { 70. } else { 340. }, 756.);
                    pointer(&mut g, &ui, 88, point, Started);
                    pointer(&mut g, &ui, 88, point, Ended);
                    chosen = true;
                }
                if state.jump_now && !jumped {
                    assert!(has_jump);
                    tap(&mut g, Act::Jump);
                    jumped = true;
                }
                stopped |= state.stage == Sprint && state.stop;
                advance(&mut g, 1. / 60.);
            }
            assert!(visited.into_iter().all(|v| v) && jumped && chosen && stopped);
            assert_eq!(g.session.outcome, Outcome::Completed, "{variant} {level:?}");
            assert_eq!(
                g.session.runners[0].shields,
                u8::from(level == Level::Rookie)
            );
        }
    }
}

#[test]
fn a_training_result_does_not_shuffle_the_first_tournament() {
    let (mut g, _dir) = isolated();
    g.store.edit().shuffle = true;
    g.train(Arena::LavaRise, 0, false);
    g.session.outcome = Outcome::Completed;
    g.finish();
    assert!(!g.store.slot().can_shuffle());
    g.race();
    assert_eq!(g.session.arena, Arena::LavaRise);
    g.session.outcome = Outcome::Lost(rules::LossReason::Lava);
    g.finish();
    assert!(g.store.slot().can_shuffle());
    assert!(!g.store.data.slots[1].played_tournament);
}

#[test]
fn checkpoint_remains_available_beside_help_and_declining_is_respected() {
    let (mut g, _dir) = isolated();
    g.train(Arena::LavaRise, 0, false);
    for i in 1..=3 {
        g.session.outcome = Outcome::Lost(rules::LossReason::Lava);
        g.finish();
        g.elapsed = 1.;
        let ui = buttons(&g);
        assert_eq!(ui.regions.iter().any(|(_, a)| *a == Act::StartHelp), i == 2);
        tap(&mut g, Act::Checkpoint);
        assert_eq!(g.screen, Screen::Ready);
    }
    g.go(Screen::Home);
    g.train(Arena::LavaRise, 0, false);
    g.session.outcome = Outcome::Lost(rules::LossReason::Lava);
    g.finish();
    g.elapsed = 1.;
    tap(&mut g, Act::StartHelp);
    assert!(g.session.assistance);
    assert_eq!(g.session.kind, Kind::Training);
}

#[test]
fn a_rematch_cannot_display_first_place_or_award_a_cup() {
    let (mut g, _dir) = isolated();
    g.race();
    g.session.qualified = vec![17, 7];
    g.session.outcome = Outcome::Rematch;
    g.finish();
    let (c, _) = layout(&g);
    let shows = |word: &str| {
        c.layers
            .iter()
            .any(|l| matches!(&l.paint,Paint::Label(t,..) if t.contains(word)))
    };
    assert!(!shows("Место 1"));
    assert!(shows("Переигровка"));
    assert_eq!(g.store.slot().cups, 0);
}
