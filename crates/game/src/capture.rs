//! Desktop-only render checks. The production game cannot select these scenes.
use super::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::{env, fs};
fn path() -> Option<PathBuf> {
    env::var_os("NAVYLET_CAPTURE").map(PathBuf::from)
}
pub fn isolated(dir: PathBuf) -> PathBuf {
    path().map(|p| p.join("isolated")).unwrap_or(dir)
}
pub fn resolution(size: WindowResolution) -> WindowResolution {
    if path().is_none() {
        return size;
    }
    let dims = env::var("NAVYLET_SIZE").unwrap_or_else(|_| "450x860".into());
    let (w, h) = dims.split_once('x').unwrap();
    WindowResolution::new(w.parse().unwrap(), h.parse().unwrap()).with_scale_factor_override(1.)
}
#[derive(Resource)]
struct Run {
    dir: PathBuf,
    frames: u32,
    thumbs: bool,
    dt: Vec<f32>,
    entities: Vec<usize>,
    checks: String,
    before_stall: Option<u32>,
    restarts: Vec<f32>,
    start: std::time::Instant,
}
pub fn add(app: &mut App) {
    if let Some(dir) = path() {
        fs::create_dir_all(&dir).unwrap();
        app.insert_resource(Run {
            dir,
            frames: 0,
            thumbs: env::var_os("NAVYLET_CARDS").is_some(),
            dt: vec![],
            entities: vec![],
            checks: String::new(),
            before_stall: None,
            restarts: vec![],
            start: std::time::Instant::now(),
        })
        .add_systems(PreUpdate, record);
    }
}

// Pose the actual simulation for screenshots. Leave the last turn for the player.
fn light_pose(s: &mut Session) {
    if s.arena == Arena::LightBeam {
        for _ in 0..25 {
            let Some(tile) = s.beacon_state().unwrap().target else {
                break;
            };
            let mut next = s.clone();
            next.step(Input {
                tile: Some(tile),
                ..default()
            });
            if next.beacon_state().unwrap().solved {
                break;
            }
            *s = next;
        }
    } else {
        for _ in 0..90 {
            let state = s.crystal_state().unwrap();
            if state.ball[1] < -0.45 || state.broken > 0 {
                break;
            }
            s.step(Input {
                tile: Some(state.target),
                ..default()
            });
        }
    }
}

fn garden_pose(s: &mut Session) {
    if let Some(t) = s.trail_state() {
        for _ in 0..t.total / 2 {
            let tile = s.trail_state().unwrap().target;
            s.step(Input { tile, ..default() });
        }
    } else {
        for _ in 0..48 {
            s.step(default());
        }
    }
}

fn fill_cone(session: &mut Session, count: usize) {
    for _ in 0..120 {
        let s = session.cream_state().unwrap();
        if s.scoops == count {
            return;
        }
        let tile = if s.can_scoop { s.target } else { None };
        session.step(Input { tile, ..default() });
    }
    panic!("could not assemble the preview cone");
}

fn build_tower(session: &mut Session, levels: usize) {
    while session.tick < 2500 {
        let t = session.tower_state().unwrap();
        if t.placed == levels && t.can_drop && (t.aim - 1.22).abs() < 0.15 {
            return;
        }
        session.step(Input {
            tap: t.placed < levels && t.perfect,
            ..default()
        });
    }
    panic!("tower capture did not reach level {levels}");
}

fn light_chain(session: &mut Session, target: usize) {
    for _ in 0..60 {
        let c = session.circuit_state().unwrap();
        if c.powered >= target || c.lit {
            return;
        }
        let tile = c.next_turn().expect("connected route");
        session.step(Input {
            tile: Some(tile),
            ..default()
        });
    }
    panic!("unreachable circuit length {target}");
}

fn record(
    mut cmd: Commands,
    mut run: ResMut<Run>,
    mut g: ResMut<Game>,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time<Real>>,
    all: Query<(Entity, Has<AudioPlayer>, Has<Mesh3d>)>,
) {
    let i = run.frames;
    run.frames += 1;
    if i == 0 {
        g.store.edit().eco = env::var_os("NAVYLET_CAPTURE_ECO").is_some();
    }
    if time.delta_secs() > 0.48 {
        run.checks.push_str(&format!(
            "frame {i} {:?} gap {:.3} s\n",
            g.screen,
            time.delta_secs()
        ));
    }
    if matches!(g.screen, Screen::Run) && i >= 225 {
        run.dt.push(time.delta_secs() * 1000.);
    }
    let save = |cmd: &mut Commands, name: &str| {
        let dest = run.dir.join(format!("{name}.png"));
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(dest));
    };
    if i < 225 {
        return;
    }
    let n = (i - 225) / 20;
    let frame = (i - 225) % 20;
    let modes = [
        "menu",
        "lava",
        "bridge",
        "final",
        "result",
        "settings",
        "closet",
        "parents",
        "ready",
        "pause",
        "slots",
        "select",
        "defeat",
        "scroll",
        "bridge-show",
        "bridge-choose",
        "maze",
        "bridge-ready",
        "palette",
        "final-jump",
        "floor",
        "floor-pair",
        "floor-sequence",
        "records",
        "penta-wall",
        "penta-choice",
        "penta-jump",
        "penta-stop",
        "signal-go",
        "signal-release",
        "signal-stop",
        "rope-high",
        "rope-jump",
        "rope-boost",
        "stars",
        "toss",
        "new-maps",
        "star-portal",
        "toss-flight",
        "slalom",
        "slalom-moving",
        "keeper",
        "keeper-bounce",
        "keeper-save",
        "slalom-crowd",
        "keeper-curl",
        "tower",
        "tower-counter",
        "tower-swing",
        "balloons",
        "balloon-wave",
        "balloon-pop",
        "lander",
        "lander-mars",
        "lander-comet",
        "circuit",
        "circuit-spiral",
        "circuit-help",
        "treasure",
        "treasure-current",
        "treasure-reef",
        "pairs",
        "pairs-diamond",
        "pairs-help",
        "records-more",
        "fire",
        "fire-double",
        "fire-line",
        "penguin",
        "penguin-strait",
        "penguin-help",
        "boat",
        "boat-wind",
        "boat-parcel",
        "cream",
        "cream-three",
        "cream-help",
        "records-last",
        "golf",
        "golf-bank",
        "golf-help",
        "traffic",
        "traffic-blocked",
        "traffic-help",
        "trail",
        "trail-stream",
        "trail-help",
        "fruit",
        "fruit-duo",
        "fruit-cones",
        "beacon",
        "beacon-rocks",
        "beacon-help",
        "crystal",
        "crystal-armor",
        "crystal-bounce",
    ];
    let end = if run.thumbs {
        Arena::ALL.len() as u32
    } else {
        modes.len() as u32
    };
    if n >= end {
        if !run.thumbs && n < end + 21 {
            if frame == 0 {
                run.start = std::time::Instant::now();
                if n == end {
                    g.race();
                } else {
                    g.act(Act::Repeat);
                }
            }
            if frame == 2 {
                let elapsed = run.start.elapsed().as_secs_f32() * 1000.;
                run.restarts.push(elapsed);
            }
            if frame == 7 {
                let count = all.iter().count();
                let sounds = all.iter().filter(|t| t.1).count();
                let meshes = all.iter().filter(|t| t.2).count();
                run.checks.push_str(&format!(
                    "attempt {} {:?} total {count} sound {sounds} meshes {meshes}\n",
                    n - end,
                    g.screen
                ));
                run.entities.push(count);
                g.start();
            }
            if frame == 8 {
                g.input.stick = Some(control::Touch {
                    id: 51,
                    start: Vec2::new(56., 632.),
                    at: Vec2::new(56., 632.),
                    action: None,
                    moved: false,
                    since: g.clock,
                });
            }
            if frame == 18 {
                g.pause();
            }
            if n == end + 20 {
                // The pipelined renderer delivers the delayed timestamp asynchronously.
                // Compare gameplay across the Update that consumed that exact interval.
                if frame == 11 {
                    std::thread::sleep(std::time::Duration::from_millis(650));
                }
                if let Some(tick) = run.before_stall.take()
                    && g.screen == Screen::Run
                    && g.input.stick.map(|t| t.id) == Some(51)
                    && g.dt == 0.
                    && g.session.tick == tick
                {
                    run.checks
                        .push_str("foreground stall: still running, no catch-up\n");
                }
                if (12..=16).contains(&frame) && time.delta_secs() > 0.48 && g.screen == Screen::Run
                {
                    run.before_stall = Some(g.session.tick);
                }
            }
            return;
        }
        if run.thumbs || n >= end + 21 {
            if run.dt.is_empty() {
                run.dt.push(0.);
            }
            run.dt.sort_by(f32::total_cmp);
            let metrics = format!(
                "frames {} p50 {:.2} ms p95 {:.2} ms entities {}\n",
                run.dt.len(),
                run.dt[run.dt.len() / 2],
                run.dt[run.dt.len() * 95 / 100],
                all.iter().count()
            );
            fs::write(run.dir.join("states.txt"), &run.checks).unwrap();
            fs::write(
                run.dir.join("metrics.txt"),
                format!(
                    "{metrics}ready entities {:?}\nrestart ms {:?}\n",
                    run.entities, run.restarts
                ),
            )
            .unwrap();
            exit.write(AppExit::Success);
        }
        return;
    }
    if run.thumbs {
        if frame == 0 {
            g.session = Session::training(Arena::ALL[n as usize], Level::Rookie, 27, 0);
            if matches!(g.session.arena, Arena::LightBeam | Arena::CrystalBounce) {
                g.session = Session::training(g.session.arena, Level::Rookie, 27, 2);
                light_pose(&mut g.session);
            }
            if matches!(g.session.arena, Arena::FlowerTrail | Arena::FruitRush) {
                let is_fruit = g.session.arena == Arena::FruitRush;
                g.session = Session::training(
                    g.session.arena,
                    Level::Rookie,
                    27,
                    if is_fruit { 2 } else { 1 },
                );
                garden_pose(&mut g.session);
            }
            if matches!(g.session.arena, Arena::MiniGolf | Arena::TrafficJam) {
                g.session = Session::training(g.session.arena, Level::Rookie, 27, 1);
                let help = g.session.arena == Arena::MiniGolf;
                g.session.set_assistance(help);
            }
            if g.session.arena == Arena::RescueBoat {
                for _ in 0..15 {
                    g.session.step(default());
                }
            }
            if g.session.arena == Arena::IceCream {
                g.session = Session::training(Arena::IceCream, Level::Rookie, 27, 2);
                fill_cone(&mut g.session, 3);
            }
            if g.session.arena == Arena::FireCrew {
                g.session = Session::training(Arena::FireCrew, Level::Rookie, 27, 2);
                let tile = g.session.fire_state().unwrap().target;
                for _ in 0..12 {
                    g.session.step(Input {
                        tile,
                        held: true,
                        ..default()
                    });
                }
            }
            if g.session.arena == Arena::SeaTreasure {
                let x = g.session.treasure_state().unwrap().target;
                g.session.step(Input {
                    x,
                    tap: true,
                    ..default()
                });
                while !g
                    .session
                    .treasure_state()
                    .is_some_and(|t| t.carrying && t.magnet[1] >= 3.9)
                {
                    g.session.step(default());
                    assert!(g.session.tick < 180);
                }
            }
            if g.session.arena == Arena::MoonLanding {
                for i in 0..79 {
                    g.session.step(Input {
                        held: i >= 70,
                        ..default()
                    });
                }
            }
            if g.session.arena == Arena::PowerGrid {
                light_chain(&mut g.session, 6);
            }
            if g.session.arena == Arena::TowerStack {
                build_tower(&mut g.session, 4);
            }
            if g.session.arena == Arena::IceSlalom {
                for _ in 0..138 {
                    let x = g.session.slalom_state().unwrap().target * 0.68;
                    g.session.step(Input {
                        held: true,
                        x,
                        ..default()
                    });
                }
            }
            if g.session.arena == Arena::GoalKeeper {
                while g.session.keeper_state().unwrap().eta > 0.19 {
                    g.session.step(Input::default());
                    assert!(g.session.tick < 140);
                }
            }
            if g.session.arena == Arena::BallToss {
                while !g.session.toss_state().unwrap().on_target {
                    g.session.step(Input::default());
                    assert!(g.session.tick < 300);
                }
            }
            if n == 0 {
                for _ in 0..945 {
                    g.session.step(Input {
                        held: true,
                        ..default()
                    });
                }
            }
            g.ready();
        }
        if frame == 16 {
            save(&mut cmd, Arena::ALL[n as usize].id());
        }
        return;
    }
    if frame == 0 {
        match n {
            1 => {
                g.session = Session::tournament(Level::Rookie, 27, false);
                g.ready();
                for _ in 0..943 {
                    g.session.step(Input {
                        held: true,
                        ..default()
                    });
                }
                g.start();
                g.input.stick = Some(control::Touch {
                    id: 44,
                    start: Vec2::new(57., g.area.size.y - 70.),
                    at: Vec2::new(57., g.area.size.y - 70.),
                    action: None,
                    moved: false,
                    since: g.clock,
                });
            }
            2 | 3 => {
                let mut sim = Session::tournament(Level::Rookie, 27, false);
                while sim.outcome == Outcome::Running {
                    sim.step(Input {
                        held: true,
                        ..default()
                    });
                }
                assert!(sim.next_round());
                if n == 3 {
                    while sim.outcome == Outcome::Running {
                        let hint = sim.hint();
                        let side = if hint.ends_with("слева") { -1 } else { 1 };
                        sim.step(Input {
                            tap: sim.runners[0].y <= 0.,
                            side,
                            ..default()
                        });
                    }
                    assert!(sim.next_round());
                    for _ in 0..68 {
                        sim.step(Input::default());
                    }
                }
                g.session = sim;
                g.ready();
                g.start();
            }
            4 => {
                g.session = Session::tournament(Level::Rookie, 27, false);
                g.ready();
                while g.session.outcome == Outcome::Running {
                    g.session.step(Input {
                        held: true,
                        ..default()
                    });
                }
                g.finish();
            }
            5 => g.go(Screen::Settings),
            6 => g.go(Screen::Closet),
            7 => g.go(Screen::Updates),
            8 => g.race(),
            9 => g.pause(),
            10 => g.go(Screen::Slots),
            11 => g.go(Screen::Select(Arena::LavaRise)),
            12 => {
                g.session = Session::tournament(Level::Pro, 27, false);
                g.ready();
                while g.session.outcome == Outcome::Running {
                    g.session.step(Input::default());
                }
                g.finish();
            }
            13 => {
                g.go(Screen::Home);
                g.scroll = 410.;
            }
            14 | 15 => {
                g.session = Session::training(Arena::MemoryBridge, Level::Pro, 32, 0);
                g.ready();
                if n == 15 {
                    for _ in 0..85 {
                        g.session.step(Input::default());
                    }
                }
                g.start();
            }
            16 => {
                g.session = Session::training(Arena::ChaseMaze, Level::Rookie, 19, 0);
                g.ready();
                g.start();
            }
            17 => {
                g.session = Session::training(Arena::MemoryBridge, Level::Rookie, 12, 0);
                g.ready();
            }
            18 => {
                g.go(Screen::Closet);
                g.store.edit().look.color_index = 4;
            }
            19 => {
                g.store.edit().look.color_index = 0;
                g.session = Session::training(Arena::SweepFinal, Level::Pro, 5, 0);
                g.ready();
                g.start();
                for _ in 0..215 {
                    g.session.step(Input::default());
                }
                g.input.next.tap = true;
            }
            20..=22 => {
                g.session = Session::training(
                    Arena::SymbolFloor,
                    if n == 20 { Level::Rookie } else { Level::Pro },
                    72,
                    (n - 20) as u8,
                );
                g.ready();
                if n > 20 {
                    g.start();
                    g.input.next.tile = Some(2);
                }
            }
            23 => g.go(Screen::Records(Level::Rookie, false)),
            24..=27 => {
                use rules::PentaStage::*;
                g.session = Session::training(Arena::Pentasprint, Level::Rookie, 27, 0);
                g.ready();
                let target = [Wall, Choice, Rope, Sprint][(n - 24) as usize];
                loop {
                    let state = g.session.penta_state().unwrap();
                    let reached = match state.stage {
                        Wall | Choice => state.progress >= 0.29,
                        Rope => state.jump_now,
                        Sprint => state.stop,
                        _ => false,
                    };
                    if state.stage == target && reached {
                        break;
                    }
                    let input = Input {
                        held: matches!(state.stage, Launch | Sprint | Wall) && !state.stop,
                        x: state.side as f32,
                        tap: state.jump_now
                            || state.stage == Choice && state.armed && state.chosen == 0,
                        side: state.side,
                        ..default()
                    };
                    g.session.step(input);
                    assert!(g.session.tick < 2200 && g.session.outcome == Outcome::Running);
                }
                // Hold an exact tick during the automated capture.
                g.start();
            }
            28..=30 => {
                use rules::PartKind::*;
                g.session = Session::training(Arena::StopGo, Level::Rookie, 19, 0);
                g.ready();
                let light = [Green, Warning, Red][(n - 28) as usize];
                loop {
                    let s = g.session.signal_state().unwrap();
                    if s.light == light && s.remaining <= s.duration * 2 / 3 {
                        break;
                    }
                    g.session.step(Input {
                        held: s.light == Green,
                        ..default()
                    });
                    assert!(g.session.tick < 500);
                }
                g.start();
            }
            31..=33 => {
                g.session = Session::training(Arena::RopeRun, Level::Rookie, 12, 2);
                g.ready();
                loop {
                    let r = g.session.rope_state().unwrap();
                    if (n == 31 && r.high && r.warning && r.eta < 0.75)
                        || (n == 32 && r.jump_now)
                        || (n == 33 && r.boost && !r.airborne)
                    {
                        break;
                    }
                    g.session.step(Input {
                        tap: r.jump_now && r.eta <= 0.35,
                        ..default()
                    });
                    assert!(g.session.tick < 600 && g.session.outcome == Outcome::Running);
                }
                g.start();
            }
            34 | 37 => {
                g.session = Session::training(Arena::StarHunt, Level::Rookie, 27, 0);
                g.ready();
                if n == 37 {
                    g.start();
                    for tile in [0, 4, 2, 1, 3] {
                        g.session.step(Input {
                            tile: Some(tile),
                            ..default()
                        });
                        while g.session.star_state().unwrap().target.is_some() {
                            g.session.step(Input::default());
                            assert!(g.session.tick < 1800);
                        }
                    }
                    assert_eq!(g.session.star_state().unwrap().collected, 5);
                }
            }
            35 | 38 => {
                g.session = Session::training(Arena::BallToss, Level::Rookie, 27, 1);
                g.ready();
                g.start();
                while !g.session.toss_state().unwrap().on_target {
                    g.session.step(Input::default());
                    assert!(g.session.tick < 300);
                }
                if n == 38 {
                    g.session.step(Input {
                        tap: true,
                        ..default()
                    });
                    for _ in 0..18 {
                        g.session.step(Input::default());
                    }
                }
            }
            36 => {
                g.go(Screen::Home);
                g.scroll = hud::home_scroll_limit(&g);
            }
            39 | 40 | 44 => {
                g.session = match n {
                    39 => Session::training(Arena::IceSlalom, Level::Rookie, 27, 0),
                    40 => Session::training(Arena::IceSlalom, Level::Pro, 45, 2),
                    _ => (0..300)
                        .map(|seed| Session::tournament(Level::Rookie, seed, true))
                        .find(|session| session.arena == Arena::IceSlalom)
                        .unwrap(),
                };
                g.ready();
                if n != 39 {
                    g.start();
                    for _ in 0..if n == 40 { 245 } else { 347 } {
                        let state = g.session.slalom_state().unwrap();
                        let x = state.target;
                        g.session.step(Input {
                            held: true,
                            x,
                            ..default()
                        });
                    }
                }
            }
            41..=43 | 45 => {
                let v = match n {
                    42 => 1,
                    45 => 2,
                    _ => 0,
                };
                g.session = Session::training(Arena::GoalKeeper, Level::Rookie, 27, v);
                g.ready();
                if n != 41 {
                    g.start();
                    for _ in 0..match n {
                        42 => 102,
                        43 => 132,
                        _ => 92,
                    } {
                        let state = g.session.keeper_state().unwrap();
                        g.session.step(Input {
                            tap: n == 43 && state.choice.is_none(),
                            side: state.target.unwrap_or_default(),
                            ..default()
                        });
                    }
                }
            }
            46..=48 => {
                g.session = Session::training(Arena::TowerStack, Level::Pro, 27, (n - 46) as u8);
                g.ready();
                if n > 46 {
                    g.start();
                    build_tower(&mut g.session, if n == 47 { 4 } else { 8 });
                }
            }
            49..=51 => {
                g.session = Session::training(Arena::BalloonPop, Level::Rookie, 27, (n - 49) as u8);
                g.ready();
                if n > 49 {
                    g.start();
                    for _ in 0..if n == 50 { 87 } else { 58 } {
                        let b = g.session.balloon_state().unwrap();
                        let i = b.symbols.iter().position(|&v| v == b.target).unwrap();
                        g.session.step(Input {
                            tile: (b.can_pop && (n == 51 || b.popped < 2)).then_some(i as u8),
                            ..default()
                        });
                    }
                }
            }
            52..=54 => {
                g.session =
                    Session::training(Arena::MoonLanding, Level::Rookie, 27, (n - 52) as u8);
                g.ready();
                if n != 52 {
                    g.start();
                    while !g.session.lander_state().unwrap().brake {
                        g.session.step(default());
                        assert!(g.session.tick < 270);
                    }
                    if n == 53 {
                        for _ in 0..16 {
                            g.session.step(Input {
                                held: true,
                                ..default()
                            });
                        }
                    }
                }
            }
            55..=57 => {
                g.session = Session::training(
                    Arena::PowerGrid,
                    if n == 55 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 55) as u8,
                );
                g.session.set_assistance(n == 57);
                g.ready();
                if n != 55 {
                    g.start();
                    light_chain(&mut g.session, if n == 56 { 10 } else { 5 });
                }
            }
            58..=60 => {
                g.session = Session::training(
                    Arena::SeaTreasure,
                    if n == 58 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 58) as u8,
                );
                g.ready();
                if n != 58 {
                    g.start();
                    let x = g.session.treasure_state().unwrap().target;
                    g.session.step(Input {
                        held: true,
                        x,
                        ..default()
                    });
                }
            }
            61..=63 => {
                g.session = Session::training(
                    Arena::FindPairs,
                    if n == 61 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 61) as u8,
                );
                g.session.set_assistance(n == 63);
                g.ready();
                if n != 61 {
                    g.start();
                    let mut seen = [None; 25];
                    loop {
                        let p = g.session.pairs_state().unwrap();
                        if (n == 62 && p.found >= 2 && p.first.is_some() && p.ready)
                            || (n == 63 && p.advice.is_some())
                        {
                            break;
                        }
                        for (k, v) in seen.iter_mut().zip(p.cards) {
                            if v.is_some() {
                                *k = v;
                            }
                        }
                        let tile = g
                            .session
                            .tick
                            .is_multiple_of(17)
                            .then(|| p.next_pick(&seen))
                            .flatten();
                        g.session.step(Input { tile, ..default() });
                        assert!(g.session.tick < 1800);
                    }
                    for _ in 0..11 {
                        g.session.step(default());
                    }
                }
            }
            64 => {
                g.go(Screen::Records(Level::Rookie, false));
                g.act(Act::Page(1));
            }
            65..=67 => {
                g.session = Session::training(
                    Arena::FireCrew,
                    if n == 65 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 65) as u8,
                );
                g.session.set_assistance(n == 67);
                g.ready();
                if n != 65 {
                    g.start();
                    let tile = g.session.fire_state().unwrap().target;
                    for _ in 0..16 {
                        g.session.step(Input {
                            held: true,
                            tile,
                            ..default()
                        });
                    }
                }
            }
            68..=70 => {
                g.session = Session::training(
                    Arena::IcePenguin,
                    if n == 68 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 68) as u8,
                );
                g.session.set_assistance(n == 70);
                g.ready();
                if n == 69 {
                    g.start();
                    let tile = g.session.penguin_state().unwrap().next_slide();
                    g.session.step(Input { tile, ..default() });
                    for _ in 0..6 {
                        g.session.step(default());
                    }
                }
            }
            71..=73 => {
                g.session = Session::training(
                    Arena::RescueBoat,
                    if n == 71 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 71) as u8,
                );
                g.session.set_assistance(n == 73);
                g.ready();
                if n != 71 {
                    g.start();
                    for _ in 0..47 {
                        g.session.step(Input {
                            tile: Some(30),
                            ..default()
                        });
                    }
                }
            }
            74..=76 => {
                g.session = Session::training(
                    Arena::IceCream,
                    if n == 74 { Level::Rookie } else { Level::Pro },
                    27,
                    (n - 74) as u8,
                );
                g.session.set_assistance(n == 76);
                g.ready();
                if n != 74 {
                    g.start();
                    fill_cone(&mut g.session, (n - 74) as usize);
                    for _ in 0..14 {
                        g.session.step(default());
                    }
                }
            }
            77 => {
                g.go(Screen::Records(Level::Rookie, false));
                g.act(Act::Page(2));
            }
            90..=95 => {
                let arena = if n < 93 {
                    Arena::LightBeam
                } else {
                    Arena::CrystalBounce
                };
                let variant = (n % 3) as u8;
                let level = if variant == 0 {
                    Level::Rookie
                } else {
                    Level::Pro
                };
                g.session = Session::training(arena, level, 27, variant);
                g.session.set_assistance(variant == 2);
                g.ready();
                if variant != 0 {
                    g.start();
                    light_pose(&mut g.session);
                }
            }
            84..=89 => {
                let arena = if n < 87 {
                    Arena::FlowerTrail
                } else {
                    Arena::FruitRush
                };
                let variant = (n % 3) as u8;
                let level = if variant == 0 {
                    Level::Rookie
                } else {
                    Level::Pro
                };
                g.session = Session::training(arena, level, 27, variant);
                g.session.set_assistance(variant == 2);
                g.ready();
                if variant != 0 {
                    g.start();
                    garden_pose(&mut g.session);
                }
            }
            78..=83 => {
                let arena = if n < 81 {
                    Arena::MiniGolf
                } else {
                    Arena::TrafficJam
                };
                let variant = (n % 3) as u8;
                let level = if variant == 0 {
                    Level::Rookie
                } else {
                    Level::Pro
                };
                g.session = Session::training(arena, level, 27, variant);
                g.session.set_assistance(variant == 2);
                g.ready();
                if variant == 1 {
                    g.start();
                    let input = if let Some(state) = g.session.golf_state() {
                        let [x, forward] = state.target.unwrap();
                        Input {
                            x,
                            forward,
                            tap: true,
                            ..default()
                        }
                    } else {
                        let s = g.session.traffic_state().unwrap();
                        let tile = (0..(s.size * s.size) as u8)
                            .find(|&i| s.cars[i as usize].is_some() && !s.can_exit(i));
                        Input { tile, ..default() }
                    };
                    g.session.step(input);
                    for _ in 0..10 {
                        g.session.step(default());
                    }
                }
            }
            _ => {}
        }
    }
    if (24..modes.len() as u32).contains(&n) {
        // Cancel this frame's dt before the input system advances the clock.
        g.accumulator = -time.delta_secs_f64();
    }
    if n == 2 && frame == 1 {
        let hint = g.session.hint();
        g.input.next = Input {
            tap: true,
            side: if hint.ends_with("слева") { -1 } else { 1 },
            ..default()
        };
    }
    if matches!(n, 4 | 12) && frame == 15 {
        g.elapsed = 1.6;
    }
    if frame == 16 {
        save(&mut cmd, modes[n as usize]);
    }
}
