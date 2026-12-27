use super::*;
#[derive(Clone, Copy)]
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
    if !g.store.slot().sound || !matches!(g.screen, Screen::Run | Screen::Result) {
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
            PlaybackSettings::DESPAWN,
            Expires(expiry),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
