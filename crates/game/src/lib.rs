//! Shared app for Android GameActivity and the Windows preview.
#[cfg(all(debug_assertions, not(target_os = "android")))]
mod capture;
mod control;
mod economy;
mod floor;
mod hud;
mod progress;
mod sound;
mod stadium;
mod world;

use bevy::{prelude::*, window::WindowResolution};
use control::{Area, Controls};
use progress::{SoundMode, Store};
use rules::{
    ArenaId as Arena, Difficulty as Level, Input, PlayKind as Kind, RoundOutcome as Outcome,
    Session,
};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use updater::{Action, Updater};

fn color(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn version() -> &'static str {
    #[cfg(feature = "e2e")]
    if let Some(v) = option_env!("NAVYLET_TEST_VERSION") {
        return v;
    }
    include_str!("../../../version.properties")
        .lines()
        .find_map(|s| s.strip_prefix("VERSION_NAME="))
        .expect("VERSION_NAME")
}
fn stage() -> u8 {
    match version() {
        "0.1.0" => 1,
        "0.1.1" => 2,
        "0.2.0" => 3,
        "0.3.0" => 4,
        _ => 5,
    }
}
fn count() -> usize {
    match stage() {
        1 | 2 => 1,
        3 => 3,
        4 => 7,
        _ => Arena::ALL.len(),
    }
}
fn variants() -> u8 {
    match stage() {
        1 => 1,
        2 => 2,
        3 | 4 => 1,
        _ => 3,
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Screen {
    Home,
    Slots,
    Records(Level, bool),
    Settings,
    Closet,
    Confirm,
    Updates,
    Select(Arena),
    Ready,
    Run,
    Pause,
    Abandon,
    Result,
    Quit,
}
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Act {
    Go(Screen),
    Back,
    Slot(usize),
    Level(Level),
    Sound(SoundMode),
    Toggle(u8),
    Gear(u8),
    Color(u8),
    Parents,
    Update(Action),
    NotificationSettings,
    Page(i8),
    NewMaps,
    Guard(i8),
    Scoop(u8),
    Race,
    Train(Arena, u8),
    Ghost(Arena),
    Next,
    Repeat,
    Other,
    Practice,
    StartHelp,
    Pause,
    Resume,
    Checkpoint,
    Preview,
    Jump,
    Exit,
}
type Insets = fn() -> (bool, [u32; 4]);
#[derive(Resource)]
struct Game {
    screen: Screen,
    scene: u64,
    elapsed: f32,
    clock: f32,
    dt: f32,
    store: Store,
    updater: Updater,
    haptic: Option<fn()>,
    system: Option<Insets>,
    area: Area,
    input: Controls,
    session: Session,
    resume: Screen,
    pause_note: Option<&'static str>,
    league: u64,
    accumulator: f64,
    prior: Vec<Vec3>,
    velocity: Vec<Vec3>,
    events: Vec<sound::Cue>,
    last_cue: Option<rules::CourseCue>,
    help: bool,
    help_declined: Option<Arena>,
    timer: bool,
    ghost: Option<rules::Ghost>,
    page: usize,
    scroll: f32,
    exit: bool,
    #[cfg(debug_assertions)]
    trace: Vec<(u32, Input)>,
}

impl Game {
    fn new(store: Store, updater: Updater, haptic: Option<fn()>, system: Option<Insets>) -> Self {
        let level = store.slot().level;
        Self {
            screen: Screen::Home,
            scene: 0,
            elapsed: 0.,
            clock: 0.,
            dt: 0.,
            store,
            updater,
            haptic,
            system,
            area: Area::default(),
            input: default(),
            session: Session::training(Arena::LavaRise, level, 0, 0),
            resume: Screen::Ready,
            pause_note: None,
            league: 0,
            accumulator: 0.,
            prior: vec![],
            velocity: vec![],
            events: vec![],
            last_cue: None,
            help: false,
            help_declined: None,
            timer: false,
            ghost: None,
            page: 0,
            scroll: 0.,
            exit: false,
            #[cfg(debug_assertions)]
            trace: vec![],
        }
    }
    fn showcase(&self) -> bool {
        !matches!(
            self.screen,
            Screen::Ready | Screen::Run | Screen::Pause | Screen::Abandon | Screen::Result
        )
    }
    fn position(&self, i: usize) -> Vec3 {
        let r = &self.session.runners[i];
        let p = Vec3::new(r.x, r.y, r.z);
        if self.screen == Screen::Run
            && let Some(prev) = self.prior.get(i)
        {
            return prev.lerp(p, (self.accumulator * 60.).clamp(0., 1.) as f32);
        }
        p
    }
    fn velocity(&self, i: usize) -> Vec3 {
        self.velocity.get(i).copied().unwrap_or_default()
    }
    fn go(&mut self, screen: Screen) {
        if screen == Screen::Home {
            self.help_declined = None;
        }
        if screen == Screen::Updates {
            self.updater.enter();
        }
        if matches!(screen, Screen::Select(_)) {
            self.timer = self.store.slot().level == Level::Pro;
            self.help = false;
        }
        if !matches!(
            (self.screen, screen),
            (Screen::Records(..), Screen::Records(..))
        ) {
            self.page = 0;
        }
        self.screen = screen;
        self.scene += 1;
        self.elapsed = 0.;
        self.input = default();
        self.accumulator = 0.;
    }
    fn begin_frame(&mut self, focus_lost: bool, dt: f64) -> Option<f64> {
        if focus_lost {
            self.pause_because(Some("Игра потеряла фокус"));
            self.input = default();
            return None;
        }
        // A render stall alone says nothing about lifecycle. Keep reading touches
        // (especially releases), but don't simulate an unseen interval.
        if dt > 0.48 && self.screen != Screen::Run {
            self.input = default();
            return None;
        }
        let dt = if dt > 0.48 { 0. } else { dt.min(0.1) };
        self.dt = dt as f32;
        self.clock += self.dt;
        self.elapsed += self.dt;
        Some(dt)
    }
    fn pause(&mut self) {
        self.pause_because(None);
    }
    fn pause_because(&mut self, note: Option<&'static str>) {
        if matches!(self.screen, Screen::Run | Screen::Ready) {
            self.resume = self.screen;
            self.pause_note = note;
            self.go(Screen::Pause);
        }
    }
    fn fresh(&mut self) -> u64 {
        self.store.data.serial = self.store.data.serial.saturating_add(1);
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        (t.as_nanos() as u64) ^ self.store.data.serial.wrapping_mul(0x1a97651)
    }
    fn ready(&mut self) {
        if self.help_declined != Some(self.session.arena) {
            self.help_declined = None;
        }
        self.ghost = None;
        self.prior.clear();
        self.velocity.clear();
        self.last_cue = None;
        #[cfg(debug_assertions)]
        self.trace.clear();
        self.go(Screen::Ready);
    }
    fn race(&mut self) {
        let seed = self.fresh();
        let slot = self.store.slot();
        self.league = self.store.data.serial;
        self.session = Session::tournament(slot.level, seed, stage() >= 5 && slot.can_shuffle());
        self.ready();
    }
    fn best_ghost(&self, a: Arena) -> Option<&rules::Ghost> {
        self.store
            .slot()
            .ghosts
            .values()
            .filter(|best| {
                best.arena == a
                    && best.difficulty == self.store.slot().level
                    && best.assistance == self.help
                    && best.variant < variants()
                    && best.timer == self.timer
            })
            .min_by_key(|best| best.ticks)
    }
    fn train(&mut self, a: Arena, variant: u8, same: bool) {
        let seed = if same {
            self.session.seed
        } else {
            self.fresh()
        };
        self.session = Session::training(a, self.store.slot().level, seed, variant);
        self.session.set_assistance(self.help);
        self.session.set_timer(self.timer);
        self.ready();
    }
    fn back(&mut self) {
        use Screen::*;
        match self.screen {
            Home => self.go(Quit),
            Run | Ready => self.pause(),
            Pause => self.go(self.resume),
            Abandon => self.go(if self.session.outcome == Outcome::Running {
                Pause
            } else {
                Result
            }),
            Confirm | Updates | Closet => self.go(Settings),
            Records(..) => self.go(Slots),
            Result if stage() >= 3 && self.session.next_arena().is_some() => self.go(Abandon),
            Result | Quit | Slots | Settings | Select(_) => self.go(Home),
        }
    }
    fn offer_help(&self) -> bool {
        let s = &self.session;
        matches!(s.outcome, Outcome::Lost(_) | Outcome::Nobody)
            && !s.assistance
            && self.help_declined != Some(s.arena)
            && self.store.slot().defeats[s.arena as usize] >= 2
    }
    fn act(&mut self, action: Act) {
        if self.screen == Screen::Result
            && self.offer_help()
            && matches!(
                action,
                Act::Repeat | Act::Other | Act::Practice | Act::Checkpoint
            )
        {
            self.help_declined = Some(self.session.arena);
        }
        match action {
            Act::Go(screen) => self.go(screen),
            Act::Back => self.back(),
            Act::Exit => self.exit = true,
            Act::Pause => self.pause(),
            Act::Resume => self.go(self.resume),
            Act::Slot(i) => {
                self.store.data.active = i;
                self.store.save();
                self.go(Screen::Home);
            }
            Act::Level(d) => {
                self.store.edit().level = d;
                self.store.save();
            }
            Act::Color(i) => {
                if (i as usize) < progress::Look::COLORS.len() {
                    self.store.edit().look.color_index = i;
                    self.store.save();
                }
            }
            Act::Gear(i) => {
                let open = self.store.slot().unlocked();
                let c = &mut self.store.edit().look;
                match i {
                    0 if open.stripe => c.stripe ^= true,
                    1 if open.suit => c.suit ^= true,
                    2 if open.trail => c.trail ^= true,
                    3 if open.visor => c.visor ^= true,
                    _ => return,
                }
                self.store.save();
            }
            Act::Sound(mode) => {
                self.store.edit().set_sound(mode);
                self.store.save();
            }
            Act::Toggle(i) => {
                let p = self.store.edit();
                match i {
                    1 => p.finish_vibration ^= true,
                    2 => p.contrast ^= true,
                    3 => p.calm ^= true,
                    4 => p.left ^= true,
                    5 => p.eco ^= true,
                    6 => p.shuffle ^= true,
                    7 => {
                        self.timer ^= true;
                        return;
                    }
                    _ => {
                        self.help ^= true;
                        return;
                    }
                }
                self.store.save();
            }
            Act::Parents => self.go(Screen::Confirm),
            Act::NotificationSettings => self.updater.notification_settings(),
            Act::Update(a) => {
                self.page = 0;
                if a == Action::Install && !self.store.save() {
                    self.updater.save_failed();
                } else {
                    self.updater.act(a);
                }
            }
            Act::Page(n) => self.page = self.page.saturating_add_signed(n as isize),
            Act::NewMaps => self.scroll = hud::home_scroll_limit(self),
            Act::Scoop(flavour) => {
                if matches!(self.screen, Screen::Ready | Screen::Run)
                    && self.input.next.tile.is_none()
                    && self.session.cream_state().is_some_and(|s| s.can_scoop)
                {
                    self.start();
                    self.input.next.tile = Some(flavour);
                }
            }
            Act::Guard(side) => {
                if self.screen == Screen::Run
                    && self.session.keeper_state().is_some_and(|s| s.can_move)
                {
                    self.input.next.tap = true;
                    self.input.next.side = side;
                }
            }
            Act::Race => self.race(),
            Act::Train(a, v) => self.train(a, v, false),
            Act::Ghost(a) => {
                if let Some(best) = self.best_ghost(a).cloned() {
                    self.session = Session::training(a, best.difficulty, best.seed, best.variant);
                    self.timer = best.timer;
                    self.help = best.assistance;
                    self.session.set_timer(self.timer);
                    self.session.set_assistance(self.help);
                    self.ready();
                    if best.compatible(&self.session) {
                        self.ghost = Some(best);
                    }
                }
            }
            Act::Next => {
                if self.session.next_round() {
                    self.ready();
                }
            }
            Act::Repeat => {
                if self.session.kind == Kind::Tournament {
                    self.race();
                } else {
                    self.train(self.session.arena, self.session.variant, true);
                }
            }
            Act::Other => self.train(
                self.session.arena,
                (self.session.variant + 1) % variants(),
                false,
            ),
            Act::Practice | Act::StartHelp => {
                self.timer = if self.session.kind == Kind::Training {
                    self.session.timer_enabled()
                } else {
                    self.store.slot().level == Level::Pro
                };
                self.help = action == Act::StartHelp;
                self.train(self.session.arena, self.session.variant, true);
            }
            Act::Checkpoint => {
                if self.session.restore_checkpoint() {
                    self.ready();
                }
            }
            Act::Preview => self.input.next.preview = true,
            Act::Jump => self.input.next.tap = true,
        }
    }
    fn start(&mut self) {
        if self.screen == Screen::Ready {
            self.screen = Screen::Run;
            self.elapsed = 0.;
            if self.store.slot().sound_mode() == SoundMode::All {
                self.events.push(sound::Cue::Start);
            }
        }
    }
    fn finish(&mut self) {
        self.store.data.serial += 1;
        let id = self.store.data.serial;
        self.store
            .edit()
            .record(&self.session, id, self.league, stage() >= 3);
        self.store.save();
        self.events.clear();
        if matches!(
            self.session.outcome,
            Outcome::Qualified | Outcome::Champion | Outcome::Completed
        ) && self.store.slot().finish_vibration
            && let Some(vibrate) = self.haptic
        {
            vibrate();
        }
        if self.store.slot().sound {
            self.events.push(match self.session.outcome {
                Outcome::Champion if stage() >= 3 => sound::Cue::Win,
                Outcome::Lost(_) | Outcome::Nobody => sound::Cue::Drop,
                _ => sound::Cue::Pass,
            });
        }
        #[cfg(debug_assertions)]
        if let Ok(trace) = serde_json::to_vec(&(
            rules::RULES_VERSION,
            self.session.seed,
            self.session.arena,
            self.session.difficulty,
            self.session.kind,
            self.session.round,
            self.session.variant,
            &self.trace,
        )) {
            let _ = std::fs::write(self.store.folder.join("last-run.json"), trace);
        }
        self.go(Screen::Result);
    }
    fn tick(&mut self, input: Input) {
        let s = &mut self.session;
        #[cfg(debug_assertions)]
        self.trace.push((s.tick, input));
        self.prior.clear();
        self.prior
            .extend(s.runners.iter().map(|r| Vec3::new(r.x, r.y, r.z)));
        s.step(input);
        self.velocity.clear();
        self.velocity.extend(
            s.runners
                .iter()
                .zip(&self.prior)
                .map(|(r, p)| (Vec3::new(r.x, r.y, r.z) - *p) * 60.),
        );
        if s.runners[0].rescue_ticks > 0 {
            self.input = default();
        }
        if s.outcome != Outcome::Running {
            self.finish();
            return;
        }
        if self.store.slot().sound_mode() != SoundMode::All {
            return;
        }
        let cue = s.course_cue();
        if let Some(event) = cue
            && cue != self.last_cue
        {
            self.events.push(match event {
                rules::CourseCue::Countdown(_) | rules::CourseCue::Stop => sound::Cue::Warn,
                rules::CourseCue::Jump => sound::Cue::Swoosh,
                rules::CourseCue::Landing => sound::Cue::Tile,
            });
        } else if s.tick.is_multiple_of(17)
            && s.runners[0].rescue_ticks == 0
            && self.velocity[0].length() > 0.15
            && s.runners[0].ground >= s.runners[0].y - 0.02
        {
            self.events.push(sound::Cue::Step);
        }
        self.last_cue = cue;
    }
}

fn pace_frames(g: Res<Game>, mut last: Local<Option<std::time::Instant>>) {
    use std::time::{Duration, Instant};
    if g.store.slot().eco
        && let Some(previous) = *last
    {
        let interval = Duration::from_nanos(1_000_000_000 / 30);
        if let Some(wait) = interval.checked_sub(previous.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    *last = Some(Instant::now());
}

pub fn run(
    updater: Option<Updater>,
    folder: Option<PathBuf>,
    haptic: Option<fn()>,
    system: Option<Insets>,
) {
    let dir = folder.unwrap_or_else(|| {
        directories::ProjectDirs::from("com", "yavasilek", "NaVylet")
            .expect("каталог приложения")
            .data_local_dir()
            .to_path_buf()
    });
    #[cfg(all(debug_assertions, not(target_os = "android")))]
    let dir = capture::isolated(dir);
    let store = Store::load(dir, if stage() == 1 { 1 } else { 2 });
    let initial = Game::new(
        store,
        updater.unwrap_or_else(Updater::desktop),
        haptic,
        system,
    );
    let size = WindowResolution::new(450, 860);
    #[cfg(all(debug_assertions, not(target_os = "android")))]
    let size = capture::resolution(size);
    let assets = AssetPlugin {
        #[cfg(not(target_os = "android"))]
        file_path: if std::path::Path::new("assets").is_dir() {
            std::env::current_dir()
                .unwrap()
                .join("assets")
                .to_string_lossy()
                .into_owned()
        } else {
            "assets".into()
        },
        ..default()
    };
    let mut app = App::new();
    app.insert_resource(ClearColor(color(0x57a8ff)))
        .insert_resource(initial)
        .add_plugins(DefaultPlugins.set(assets).set(WindowPlugin {
            primary_window: Some(Window {
                title: "На вылет".into(),
                resolution: size,
                // Automated captures must not take keyboard focus from the
                // desktop user. Actual focus changes still pause the game.
                #[cfg(all(debug_assertions, not(target_os = "android")))]
                focused: std::env::var_os("NAVYLET_CAPTURE").is_none(),
                #[cfg(all(debug_assertions, not(target_os = "android")))]
                visible: std::env::var_os("NAVYLET_CAPTURE").is_none(),
                present_mode: bevy::window::PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(MaterialPlugin::<stadium::Lava>::default())
        .add_systems(Startup, (world::setup, hud::setup, sound::setup))
        .add_systems(Last, pace_frames)
        .add_systems(
            Update,
            (
                control::step,
                economy::target,
                world::draw,
                hud::draw,
                sound::play,
            )
                .chain(),
        );
    #[cfg(all(debug_assertions, not(target_os = "android")))]
    capture::add(&mut app);
    app.run();
}
