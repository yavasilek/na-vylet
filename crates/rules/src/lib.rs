//! Детерминированные раунды без рендера, часов и файловой системы.
//! До старта и во время паузы вызывающий код не вызывает Session::step.
use serde::{Deserialize, Serialize};

pub const HZ: u32 = 60;
pub const PLAYER: u8 = 17;
pub const RULES_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Rookie,
    Pro,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayKind {
    Tournament,
    Training,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundOutcome {
    Running,
    Qualified,
    Champion,
    Completed,
    Lost(LossReason),
    Nobody,
    Rematch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LossReason {
    Lava,
    Fall,
    Timeout,
    Places,
    Glass,
    Beam,
    Red,
    Rope,
    Wave,
    Tile,
    Wall,
    Accuracy,
}

impl LossReason {
    pub fn title(self) -> &'static str {
        match self {
            Self::Lava => "Лава догнала",
            Self::Fall => "За краем трассы",
            Self::Timeout => "Время вышло",
            Self::Places => "Места закончились",
            Self::Glass => "Хрупкая плита",
            Self::Beam => "Задело балкой",
            Self::Red => "На красный нельзя",
            Self::Rope => "Задело тросом",
            Self::Wave => "Волна догнала",
            Self::Tile => "Другая фигура",
            Self::Wall => "Врезались в стену",
            Self::Accuracy => "Чуть точнее прыгай",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArenaId {
    LavaRise,
    MemoryBridge,
    SweepFinal,
    StopGo,
    RopeRun,
    ChaseMaze,
    SymbolFloor,
    Pentasprint,
    StarHunt,
    BallToss,
    IceSlalom,
    GoalKeeper,
    TowerStack,
    BalloonPop,
    MoonLanding,
    PowerGrid,
    SeaTreasure,
    FindPairs,
    FireCrew,
    IcePenguin,
    RescueBoat,
    IceCream,
    MiniGolf,
    TrafficJam,
    FlowerTrail,
    FruitRush,
    LightBeam,
    CrystalBounce,
}

pub const ARENAS: [ArenaId; 28] = ArenaId::ALL;
impl ArenaId {
    pub const ALL: [Self; 28] = [
        Self::LavaRise,
        Self::MemoryBridge,
        Self::SweepFinal,
        Self::StopGo,
        Self::RopeRun,
        Self::ChaseMaze,
        Self::SymbolFloor,
        Self::Pentasprint,
        Self::StarHunt,
        Self::BallToss,
        Self::IceSlalom,
        Self::GoalKeeper,
        Self::TowerStack,
        Self::BalloonPop,
        Self::MoonLanding,
        Self::PowerGrid,
        Self::SeaTreasure,
        Self::FindPairs,
        Self::FireCrew,
        Self::IcePenguin,
        Self::RescueBoat,
        Self::IceCream,
        Self::MiniGolf,
        Self::TrafficJam,
        Self::FlowerTrail,
        Self::FruitRush,
        Self::LightBeam,
        Self::CrystalBounce,
    ];
    pub fn title(self) -> &'static str {
        [
            "Лава наступает",
            "Хрупкий мост",
            "Последний круг",
            "Стоп-сигнал",
            "Над пропастью",
            "Лабиринт погони",
            "Исчезающие плиты",
            "Пять испытаний",
            "Охота за звёздами",
            "Меткий бросок",
            "Ледовый слалом",
            "Вратарь",
            "Башня",
            "Воздушные шары",
            "Лунная посадка",
            "Энергоцепь",
            "Морской клад",
            "Найди пару",
            "Пожарная команда",
            "Пингвин на льду",
            "Спасательный катер",
            "Кафе-мороженое",
            "Мини-гольф",
            "Час пик",
            "Цветочная тропа",
            "Фруктовый сад",
            "Луч маяка",
            "Кристальный отскок",
        ][self as usize]
    }
    pub fn id(self) -> &'static str {
        [
            "lava_rise",
            "memory_bridge",
            "sweep_final",
            "stop_go",
            "rope_run",
            "chase_maze",
            "symbol_floor",
            "pentasprint",
            "star_hunt",
            "ball_toss",
            "ice_slalom",
            "goal_keeper",
            "tower_stack",
            "balloon_pop",
            "moon_landing",
            "power_grid",
            "sea_treasure",
            "find_pairs",
            "fire_crew",
            "ice_penguin",
            "rescue_boat",
            "ice_cream",
            "mini_golf",
            "traffic_jam",
            "flower_trail",
            "fruit_rush",
            "light_beam",
            "crystal_bounce",
        ][self as usize]
    }
    pub fn variants(self) -> [&'static str; 3] {
        [
            ["Подъём", "Отражение", "Ворота"],
            ["Пары", "По одному", "Переменный ритм"],
            ["Одна балка", "Разворот", "Две балки"],
            ["Ровный темп", "Короткий свет", "Смена ритма"],
            ["Ровный ритм", "Двойки", "Высота"],
            ["Квадрат", "Кольца", "Два выхода"],
            ["Один знак", "Два знака", "Серия"],
            ["Стена первой", "Прыжок первым", "Плита первой"],
            ["Созвездие", "Кольцо", "Зигзаг"],
            ["Три сектора", "Качели", "Дальний бросок"],
            ["Виражи", "Змейка", "Скользящие ворота"],
            ["Пенальти", "С отскоком", "Кручёный мяч"],
            ["Этажи", "Встречный груз", "Качели"],
            ["На ветру", "Волна", "Хоровод"],
            ["Луна", "Марс", "Комета"],
            ["Змейка", "Спираль", "Петля"],
            ["Лагуна", "Течение", "Риф"],
            ["Квадрат", "Ромб", "Рамка"],
            ["По одному", "Два окна", "Три в ряд"],
            ["Бухта", "Пролив", "Острова"],
            ["Штиль", "Ветер", "Посылки"],
            ["Два шарика", "Три шарика", "Ассорти"],
            ["Лужайка", "Бортик", "Зигзаг"],
            ["Улица", "Квартал", "Развязка"],
            ["Лужайка", "Ручей", "Клумба"],
            ["Яблоки", "Дуэты", "Шишки"],
            ["Залив", "Скалы", "Огоньки"],
            ["Россыпь", "Броня", "Рикошет"],
        ][self as usize]
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Input {
    pub held: bool,
    /// For mini-golf a tap carries the destination in world X and Z.
    pub x: f32,
    pub forward: f32,
    pub tap: bool,
    pub side: i8,
    pub preview: bool,
    /// Floor, card or circuit tile (row-major), balloon, star, or 8 for the star portal.
    /// Also a window (row-major) or penguin direction (clockwise from up).
    /// Boat destination in percent (0..=100) or selected flavour (0..=3).
    /// Traffic or flower cell in row-major order. For the orchard,
    /// a fruit index or 0x80 | a mask of the crossed fruit slots.
    /// Lighthouse mirror cell or a paddle destination in percent (0..=100).
    pub tile: Option<u8>,
}
/// Box in world coordinates. Disc is a vertical cylinder, yaw is a Y rotation
/// in radians. The lava runway and lava plane are separate (track/lava_y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub kind: PartKind,
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    Floor,
    Edge,
    Finish,
    Wall,
    Glass,
    Safe,
    Crack,
    Disc,
    Beam,
    Rope,
    Red,
    Green,
    Warning,
    MazeWall,
    Wave,
    Symbol(u8),
    Guide,
}

mod balloons;
mod boat;
mod cream;
pub use boat::BoatState;
pub use cream::CreamState;
mod golf;
mod traffic;
pub use golf::GolfState;
pub use traffic::TrafficState;
mod fruit;
mod trail;
pub use fruit::{Fruit, FruitState};
pub use trail::TrailState;
mod beacon;
mod crystal;
pub use beacon::BeaconState;
pub use crystal::{CrystalBlock, CrystalState};
mod circuit;
pub use circuit::CircuitState;
mod lander;
pub use balloons::BalloonState;
pub use lander::LanderState;
mod bridge;
pub use bridge::{BridgePhase, BridgeState};
mod floor;
pub use floor::FloorState;
mod ghost;
pub use ghost::Ghost;
mod jump;
mod keeper;
pub use jump::RopeState;
pub use keeper::KeeperState;
mod fire;
mod lava;
mod maze;
pub use fire::FireState;
mod penguin;
pub use penguin::PenguinState;
mod pairs;
pub use pairs::PairsState;
mod treasure;
pub use treasure::TreasureState;
mod penta;
pub use penta::{PentaStage, PentaState};
mod session;
mod signal;
mod slalom;
pub use slalom::SlalomState;
mod stars;
mod toss;
mod tower;
mod wiring;
pub use session::{CourseCue, Session};
pub use signal::SignalState;
pub use stars::StarState;
pub use toss::TossState;
pub use tower::TowerState;

pub const AXIS_RADIUS: f32 = 0.28;
/// Spacing in metres between adjacent Symbol Floor tile centres.
pub const FLOOR_CELL: f32 = 1.8;
const DT: f32 = 1.0 / HZ as f32;
const NUMBERS: [u8; 12] = [PLAYER, 7, 24, 81, 12, 33, 95, 41, 5, 62, 28, 53];

#[derive(Debug, Clone, Default)]
pub struct Runner {
    pub id: u8,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub ground: f32,
    pub s: f32,
    pub d: f32,
    pub alive: bool,
    pub finished: bool,
    pub finish_tick: Option<u32>,
    pub lost: Option<LossReason>,
    pub out_tick: Option<u32>,
    pub shields: u8,
    pub rescue_ticks: u32,
    // Fraction of the final tick of a crossing. The seed only resolves exact ties.
    finish_fraction: f32,
    start_order: u64,
    brain: Bot,
    run: lava::Motion,
    bridge: bridge::Motion,
    jump: jump::Motion,
    red: signal::Motion,
    maze: maze::Motion,
    floor: floor::Motion,
    penta: penta::Motion,
    stars: stars::Motion,
    toss: toss::Motion,
    slalom: slalom::Motion,
    keeper: keeper::Motion,
    tower: tower::Motion,
    balloons: balloons::Motion,
    lander: lander::Motion,
    circuit: circuit::Motion,
    pairs: pairs::Motion,
    fire: fire::Motion,
    penguin: penguin::Motion,
    boat: boat::Motion,
    cream: cream::Motion,
    golf: golf::Motion,
    traffic: traffic::Motion,
    trail: trail::Motion,
    fruit: fruit::Motion,
    beacon: beacon::Motion,
    crystal: crystal::Motion,
    treasure: treasure::Motion,
}
impl Runner {
    // Only the current course has nonzero progress. For a circuit the rival
    // and ghost compare the longest powered chain so far.
    fn points(&self) -> usize {
        self.toss
            .hits
            .max(self.keeper.saves)
            .max(self.tower.placed)
            .max(self.balloons.popped)
            .max(self.lander.landed)
            .max(self.circuit.best)
            .max(self.treasure.collected)
            .max(self.pairs.found)
            .max(self.fire.extinguished)
            .max(self.penguin.collected)
            .max(self.boat.saved)
            .max(self.cream.served)
            .max(self.golf.completed)
            .max(self.traffic.cleared)
            .max(self.trail.best)
            .max(self.fruit.collected)
            .max(self.beacon.best)
            .max(self.crystal.broken)
    }
    fn new(id: u8, ctx: Context) -> Self {
        Self {
            id,
            alive: true,
            shields: u8::from(ctx.rookie),
            start_order: mix(ctx.seed, 1000 + id as u64),
            brain: Bot::new(id, ctx),
            ..Self::default()
        }
    }
    pub fn active(&self) -> bool {
        self.alive && !self.finished
    }
    fn player(&self) -> bool {
        self.id == PLAYER
    }
    fn lose(&mut self, tick: u32, reason: LossReason) {
        if self.active() {
            self.alive = false;
            self.lost = Some(reason);
            self.out_tick = Some(tick);
        }
    }
    fn shield(&mut self) -> bool {
        if self.shields == 0 {
            return false;
        }
        self.shields -= 1;
        true
    }
    // Free practice may recharge repeatedly, but standing still never pays
    // for an automatic win in a reaction or memory challenge.
    fn recharge(&mut self, ctx: Context) {
        if ctx.free {
            self.shields = 1;
        }
    }
    fn finish(&mut self, tick: u32, fraction: f32) {
        self.finished = true;
        self.finish_tick = Some(tick);
        self.finish_fraction = fraction.clamp(0., 1.);
    }
    fn crossing(&mut self, tick: u32, before: f32, line: f32) {
        if self.alive && self.s >= line && self.s > before {
            self.finish(tick, (line - before) / (self.s - before));
            self.s = line;
            self.z = -line;
        }
    }
    fn line_pose(&mut self) {
        self.x = self.d;
        self.z = -self.s;
    }
}

#[derive(Debug, Clone, Copy)]
struct Context {
    seed: u64,
    variant: u8,
    rookie: bool,
    tick: u32,
    free: bool,
    help: bool,
}
impl Context {
    fn choose<T>(self, rookie: T, pro: T) -> T {
        if self.rookie { rookie } else { pro }
    }
    fn warning(self, base: u32) -> u32 {
        if self.help {
            (base * 5).div_ceil(4)
        } else {
            base
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Bot {
    seed: u64,
    reaction: u32,
    side: f32,
    skill: f32,
    error: f32,
    goal: f32,
}
impl Bot {
    fn new(id: u8, ctx: Context) -> Self {
        let seed = mix(ctx.seed, 2000 + id as u64);
        let group = match NUMBERS.iter().position(|&i| i == id) {
            Some(1..=3) => 2.,
            Some(4..=8) => 1.,
            _ => 0.,
        };
        let skill = (group + unit(seed, 0)) / 3.;
        Self {
            seed,
            reaction: ctx.choose(21, 11) + (unit(seed, 1) * ctx.choose(30., 22.)).round() as u32,
            side: unit(seed, 2) * 2. - 1.,
            skill,
            error: ctx.choose(0.10, 0.045) + (1. - skill) * ctx.choose(0.12, 0.09),
            goal: 0.,
        }
    }
    fn wrong(&self, key: u32) -> bool {
        unit(self.seed, 100 + key as u64) < self.error
    }
}
// SplitMix64 counter streams. A visual frame or skipped bot never consumes arena RNG.
fn mix(seed: u64, key: u64) -> u64 {
    let mut n = seed.wrapping_add((key.wrapping_add(1)).wrapping_mul(0x9e3779b97f4a7c15));
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
fn unit(seed: u64, key: u64) -> f32 {
    (mix(seed, key) >> 40) as f32 / 16777216.
}
fn approach(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
}
fn smooth(x: f32) -> f32 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn stick(input: Input) -> (f32, f32) {
    if !input.held {
        return (0., 0.);
    }
    let norm = input.x.hypot(input.forward).max(1.);
    (input.x / norm, input.forward / norm)
}
impl Part {
    fn new(kind: PartKind, center: [f32; 3], size: [f32; 3]) -> Self {
        Self {
            kind,
            center,
            size,
            yaw: 0.,
        }
    }
    fn floor(x: f32, z: f32, w: f32, d: f32) -> Self {
        Self::new(PartKind::Floor, [x, -0.2, z], [w, 0.4, d])
    }
    fn finish(s: f32, w: f32) -> Self {
        Self::new(PartKind::Finish, [0., 0.02, -s], [w, 0.04, 0.24])
    }
}

/// Both top-down courses use velocity in units of full stick deflection.
/// Limit the vector change, so a diagonal start takes the same four ticks
/// as an axial one. A release or reversal brakes in at most two ticks.
fn steer(velocity: &mut (f32, f32), input: Input, speed: f32) -> (f32, f32) {
    let target = stick(input);
    let dx = target.0 - velocity.0;
    let ds = target.1 - velocity.1;
    let change = dx.hypot(ds);
    let braking = velocity.0 * dx + velocity.1 * ds < 0.;
    let limit = if braking { 0.5 } else { 0.25 };
    if change <= limit + f32::EPSILON {
        *velocity = target;
    } else {
        velocity.0 += dx * (limit / change);
        velocity.1 += ds * (limit / change);
    }
    (velocity.0 * speed * DT, velocity.1 * speed * DT)
}
