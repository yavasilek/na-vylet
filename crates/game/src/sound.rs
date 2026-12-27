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
    // On machines without an output device the audio plugin leaves sources queued.
    for (e, expiry) in &active {
        if g.clock >= expiry.0 {
            cmd.entity(e).try_despawn();
        }
    }
    if !g.store.slot().sound || matches!(g.screen, Screen::Pause | Screen::Abandon) {
        for (e, _) in &active {
            cmd.entity(e).try_despawn();
        }
        g.events.clear();
        return;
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
