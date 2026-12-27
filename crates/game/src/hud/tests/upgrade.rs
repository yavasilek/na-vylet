//! Two independently compiled game versions exchange a save via Test-ProfileUpgrade.ps1.
//! Every run uses a private temporary directory, even if a real Windows profile exists.
use super::*;
use std::{fs, io::Write};

fn has(g: &Game, action: Act) -> bool {
    buttons(g).regions.iter().any(|(_, a)| *a == action)
}

fn qualify(g: &mut Game) {
    tap(g, Act::Race);
    assert_eq!(g.session.arena, Arena::LavaRise);
    assert_eq!(g.session.runners.len(), 12);
    g.start();
    for _ in 0..4800 {
        if g.screen != Screen::Run {
            break;
        }
        let mut action = Input {
            held: true,
            ..default()
        };
        if g.store.slot().level == Level::Pro {
            let r = &g.session.runners[0];
            let target = g.session.safe_d(r.s + 2.6 / 60.);
            action.x = ((target - r.d) * 20.).clamp(-1., 1.);
            action.forward = 1.;
        }
        g.tick(action);
    }
    assert_eq!(g.screen, Screen::Result);
    assert_eq!(g.session.outcome, Outcome::Qualified);
    assert_eq!(has(g, Act::Next), stage() >= 3);
    assert_eq!(g.store.slot().cups, 0);
    assert_eq!(g.store.slot().medals(), 1);
    tap(g, Act::Back);
    if g.screen == Screen::Abandon {
        tap(g, Act::Go(Screen::Home));
    }
    assert_eq!(g.screen, Screen::Home);
}

#[test]
fn two_qualifiers_and_saved_settings() {
    let (mut g, dir) = isolated();
    let folder = dir.path().to_owned();
    let schema = if stage() == 1 { 1 } else { 2 };
    let probe = std::env::var_os("NAVYLET_PROFILE_PROBE")
        .filter(|_| cfg!(feature = "e2e"))
        .map(PathBuf::from);
    let current = folder.join("profiles.json");

    if let Some(source) = &probe
        && stage() == 2
    {
        // Consume exactly the previous process's output, before making any edits.
        let bytes = fs::read(source).unwrap();
        let mut expected: crate::progress::Data = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(expected.schema, 1);
        expected.schema = 2;
        fs::write(&current, bytes).unwrap();
        g.store = Store::load(folder.clone(), schema);
        assert_eq!(g.store.data, expected);
        assert!(g.store.save());
    } else {
        g.store = Store::load(folder.clone(), schema);
        qualify(&mut g);
        tap(&mut g, Act::Go(Screen::Settings));
        assert_eq!(has(&g, Act::Toggle(4)), stage() >= 2);
        tap(&mut g, Act::Sound(SoundMode::Off));
        tap(&mut g, Act::Go(Screen::Closet));
        tap(&mut g, Act::Gear(0));
        tap(&mut g, Act::Back);
        tap(&mut g, Act::Back);
        tap(&mut g, Act::Go(Screen::Slots));
        tap(&mut g, Act::Slot(1));
        qualify(&mut g);
        tap(&mut g, Act::Go(Screen::Settings));
        tap(&mut g, Act::Toggle(2));
        tap(&mut g, Act::Back);
        assert!(g.store.save());
        let saved = g.store.data.clone();
        g.store = Store::load(folder.clone(), schema);
        assert_eq!(g.store.data, saved);
    }
    let data = &g.store.data;
    assert_eq!((data.schema, data.active), (schema, 1));
    let [one, two] = &data.slots;
    assert_eq!((one.level, two.level), (Level::Rookie, Level::Pro));
    assert!(!one.sound && two.sound && !one.contrast && two.contrast);
    assert!(one.look.stripe && !two.look.stripe);
    let slow = one.best["lava_rise/start/normal"];
    let fast = two.best["lava_rise/pro/normal"];
    assert!(slow > fast && fast > 0);
    assert!(
        data.slots
            .iter()
            .all(|s| s.cups == 0 && s.medals() == 1 && !s.left)
    );
    println!(
        "Game {} schema {schema} profiles 2 active 2 ticks {slow}/{fast} cups 0/0",
        version()
    );

    let select = Act::Go(Screen::Select(Arena::LavaRise));
    let mirrored = Act::Train(Arena::LavaRise, 1);
    tap(&mut g, select);
    assert!(has(&g, Act::Train(Arena::LavaRise, 0)));
    assert_eq!(has(&g, mirrored), stage() >= 2);
    assert_eq!(has(&g, Act::Train(Arena::LavaRise, 2)), stage() >= 5);
    if stage() == 1 {
        if let Some(path) = probe {
            fs::File::create_new(path)
                .unwrap()
                .write_all(&fs::read(current).unwrap())
                .unwrap();
        }
    } else {
        tap(&mut g, mirrored);
        assert_eq!((g.screen, g.session.variant), (Screen::Ready, 1));
        g.back();
        tap(&mut g, Act::Go(Screen::Home));
        tap(&mut g, Act::Go(Screen::Settings));
        tap(&mut g, Act::Toggle(4));
        let reloaded = Store::load(folder, schema);
        assert_eq!(reloaded.data, g.store.data);
        assert!(!reloaded.data.slots[0].left && reloaded.data.slots[1].left);
    }
}
