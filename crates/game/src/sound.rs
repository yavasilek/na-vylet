use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Start,
    Warn,
    Step,
    Swoosh,
    Tile,
    Pass,
    Win,
    Drop,
}
#[derive(Resource)]
pub struct Bank(Vec<Handle<AudioSource>>);
pub fn setup(mut cmd: Commands, assets: Res<AssetServer>) {
    cmd.insert_resource(Bank(
        [
            "start", "warn", "step", "swoosh", "tile", "pass", "win", "drop",
        ]
        .into_iter()
        .map(|name| assets.load(format!("audio/{name}.wav")))
        .collect(),
    ));
}
#[derive(Component)]
pub struct Expires(f32);
pub fn play(
    mut cmd: Commands,
    mut g: ResMut<Game>,
    bank: Res<Bank>,
    active: Query<(Entity, &Expires)>,
) {
    // Discard even queued sources when leaving a round or a result screen.
    let mode = g.store.slot().sound_mode();
    if !matches!(
        (mode, g.screen),
        (SoundMode::All, Screen::Run | Screen::Result) | (SoundMode::Finish, Screen::Result)
    ) {
        for (e, _) in &active {
            cmd.entity(e).try_despawn();
        }
        g.events.clear();
        return;
    }
    // Without an audio device Bevy cannot drain queued sources itself.
    for (e, expiry) in &active {
        if g.clock >= expiry.0 {
            cmd.entity(e).try_despawn();
        }
    }
    let expiry = g.clock + 1.5;
    for cue in g.events.drain(..) {
        cmd.spawn((
            AudioPlayer::new(bank.0[cue as usize].clone()),
            PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(
                if matches!(cue, Cue::Warn | Cue::Tile) {
                    0.22
                } else {
                    0.4
                },
            )),
            Expires(expiry),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn fresh_profile_is_quiet_during_play_on_every_course() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(
            Store::load(dir.path().to_owned(), 2),
            Updater::desktop(),
            Some(|| panic!("unexpected vibration")),
            None,
        );
        for level in [Level::Rookie, Level::Pro] {
            g.store.edit().level = level;
            for arena in Arena::ALL {
                g.train(arena, 0, true);
                g.events.clear();
                g.start();
                for i in 0..2400 {
                    assert!(g.events.is_empty(), "{arena:?} tick {i}");
                    g.tick(Input {
                        held: true,
                        tap: i % 45 == 0,
                        forward: 1.,
                        side: 1,
                        ..default()
                    });
                    if g.screen == Screen::Result {
                        assert_eq!(g.events.len(), 1);
                        break;
                    }
                }
            }
        }
    }

    #[test]
    fn full_audio_warns_only_on_countdown_and_finish_vibration_is_independent() {
        static BUZZES: AtomicUsize = AtomicUsize::new(0);
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(
            Store::load(dir.path().to_owned(), 2),
            Updater::desktop(),
            Some(|| {
                BUZZES.fetch_add(1, Ordering::SeqCst);
            }),
            None,
        );
        for (mode, vibrate) in [(SoundMode::All, false), (SoundMode::Off, true)] {
            g.store.edit().set_sound(mode);
            g.store.edit().finish_vibration = vibrate;
            g.race();
            g.start();
            let mut warnings = vec![];
            for _ in 0..4800 {
                assert_eq!(BUZZES.load(Ordering::SeqCst), 0);
                g.tick(Input {
                    held: true,
                    ..default()
                });
                for event in g.events.drain(..) {
                    assert_ne!(mode, SoundMode::Off);
                    if event == Cue::Warn {
                        warnings.push(g.session.tick);
                    }
                }
                if g.screen == Screen::Result {
                    break;
                }
            }
            assert_eq!(g.session.outcome, Outcome::Qualified);
            assert_eq!(BUZZES.load(Ordering::SeqCst), usize::from(vibrate));
            if mode == SoundMode::All {
                assert_eq!(warnings, [300, 360, 420]);
            }
        }
        g.race();
        g.start();
        for _ in 0..4800 {
            g.tick(Input::default());
            if g.screen == Screen::Result {
                break;
            }
        }
        assert!(matches!(g.session.outcome, Outcome::Lost(_)));
        assert_eq!(BUZZES.load(Ordering::SeqCst), 1);
        assert!(g.events.is_empty());
    }

    #[test]
    fn ready_screen_removes_unplayed_sounds_without_an_output_device() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new();
        let mut game = Game::new(
            Store::load(temp.path().to_owned(), 2),
            Updater::desktop(),
            None,
            None,
        );
        game.go(Screen::Result);
        game.events.push(Cue::Drop);
        app.insert_resource(game)
            .insert_resource(Bank(vec![Handle::default(); 8]))
            .add_systems(Update, play);
        app.update();
        let mut q = app.world_mut().query::<&AudioPlayer>();
        assert_eq!(q.iter(app.world()).count(), 1);
        app.world_mut().resource_mut::<Game>().race();
        app.update();
        assert_eq!(q.iter(app.world()).count(), 0);
    }
}
