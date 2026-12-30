use super::*;
mod bridge;
mod carnival;
mod challenges;
mod coast;
mod garden;
mod light;
mod park;
mod penta;
mod reaction;
mod records;
mod rescue;
mod space;
mod sports;
mod summer;
mod tiles;
use bevy::ui::widget::ImageNode;
const NAVY: u32 = 0x161136;
const DARK: u32 = 0x0b0d29;
const CARD: u32 = 0x332663;
const MINT: u32 = 0x21ddff;
const GOLD: u32 = 0xffe600;
const PINK: u32 = 0xed288f;
const WHITE: u32 = 0xffffff;
const SOFT: u32 = 0xcecbf6;

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Rookie => "Новичок",
        Level::Pro => "Профи",
    }
}

#[derive(Clone, PartialEq)]
enum Paint {
    Block(u32, f32, f32),
    Label(String, u32, f32, bool),
    Image(Arena),
    Flavour(usize),
}
#[derive(Clone, PartialEq)]
struct Layer {
    rect: Rect,
    paint: Paint,
    angle: f32,
}
#[derive(Resource)]
pub struct Hud {
    font: Handle<Font>,
    heavy: Handle<Font>,
    images: Vec<Handle<Image>>,
    flavours: [Handle<Image>; 4],
    regions: Vec<(Rect, Act)>,
    last: Vec<(Entity, Layer)>,
    pub max_scroll: f32,
    pixel: f32,
    origin: Vec2,
}
impl Hud {
    pub fn hit(&self, p: Vec2) -> Option<Act> {
        self.regions
            .iter()
            .rev()
            .find_map(|(r, a)| if r.contains(p) { Some(*a) } else { None })
    }
}
pub fn setup(mut cmd: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    cmd.insert_resource(Hud {
        font: assets.load("fonts/Exo2-ExtraBold.ttf"),
        heavy: assets.load("fonts/Exo2-BlackItalic.ttf"),
        flavours: std::array::from_fn(|i| images.add(crate::world::flavour_image(i as u8))),
        images: Arena::ALL
            .iter()
            .map(|a| assets.load(format!("ui/{}.png", a.id())))
            .collect(),
        regions: vec![],
        last: vec![],
        max_scroll: 0.,
        pixel: 0.,
        origin: default(),
    });
}
struct Canvas<'a> {
    g: &'a Game,
    layers: Vec<Layer>,
    hits: Vec<(Rect, Act)>,
    scroll: f32,
    center: f32,
    w: f32,
    h: f32,
    wide: bool,
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(Vec2::new(x, y), Vec2::new(w, h))
}
impl Canvas<'_> {
    fn layer(&mut self, r: Rect, paint: Paint, angle: f32) {
        if r.max.y >= -10. && r.min.y <= self.h + 10. {
            self.layers.push(Layer {
                rect: r,
                paint,
                angle,
            });
        }
    }
    fn panel(&mut self, r: Rect, c: u32, radius: f32) {
        self.layer(r, Paint::Block(c, radius, 1.), 0.);
    }
    fn bar(&mut self, r: Rect, c: u32, a: f32) {
        self.layer(r, Paint::Block(c, 1.5, 1.), a);
    }
    fn text(&mut self, r: Rect, s: impl Into<String>, size: f32, c: u32) {
        let s = s.into().replace('→', "›");
        let width = s
            .lines()
            .map(|line| {
                line.chars()
                    .map(|ch| match ch {
                        ' ' | '.' | ',' | '!' | 'i' | '1' | 'т' | 'г' | 'ь' | ':' | '|' => 0.36,
                        'Ш' | 'Ы' | 'Ю' | 'Ж' | 'М' | 'Щ' | 'Ф' => 0.94,
                        _ if ch.is_uppercase() => 0.71,
                        _ => 0.615,
                    })
                    .sum::<f32>()
            })
            .fold(0., f32::max);
        let size = size.min((r.width() - 5.) / width.max(1.)).max(9.);
        self.layer(r, Paint::Label(s, c, size, false), 0.);
    }
    fn button(&mut self, r: Rect, s: impl Into<String>, a: Act, c: u32) {
        let on = self
            .g
            .input
            .press
            .is_some_and(|t| t.action == Some(a) && !t.moved);
        let drop = if on { 1. } else { 4. };
        let dark = match c {
            GOLD => 0xe19000,
            MINT => 0x1280cf,
            PINK => 0x981357,
            _ => DARK,
        };
        let r0 = rect(r.center().x, r.center().y + 3., r.width(), r.height());
        let r1 = rect(
            r.center().x,
            r.center().y + 3. - drop,
            r.width(),
            r.height(),
        );
        self.panel(r0, dark, 17.);
        self.panel(r1, c, 17.);
        let fg = if c == GOLD || c == MINT { NAVY } else { WHITE };
        self.text(
            rect(
                r1.center().x,
                r1.center().y - 1.,
                r1.width() - 15.,
                r1.height(),
            ),
            s,
            if r.height() > 64. { 27. } else { 19. },
            fg,
        );
        self.hits.push((r, a));
    }
    fn action(&mut self, y: f32, s: impl Into<String>, a: Act, c: u32) {
        self.button(
            rect(self.center, y, self.w, if c == GOLD { 68. } else { 56. }),
            s,
            a,
            c,
        );
    }
    fn title(&mut self, y: f32, text: &str) {
        self.text(rect(self.center, y, self.w, 60.), text, 33., WHITE);
    }
    fn logo(&mut self, x: f32, y: f32, scale: f32) {
        for (word, dy, dx, col, size) in [
            ("НА", -32., -44., WHITE, 62.),
            ("ВЫЛЕТ", 17., 0., GOLD, 85.),
        ] {
            let cases = [
                (-4., 2.),
                (4., -2.),
                (3., 10.),
                (-3., 9.),
                (0., -5.),
                (-5., -2.),
                (4., 6.),
                (0., 0.),
            ];
            for (i, (a, b)) in cases.into_iter().enumerate() {
                let r = rect(
                    x + (dx + a) * scale,
                    y + (dy + b) * scale,
                    365. * scale,
                    size * scale * 1.25,
                );
                self.layer(
                    r,
                    Paint::Label(
                        word.into(),
                        if i == 7 { col } else { DARK },
                        size * scale,
                        true,
                    ),
                    -0.075,
                );
            }
        }
        for i in 0..3 {
            self.bar(
                rect(
                    x + (72. - 5. * i as f32) * scale,
                    y + (-45. + 10. * i as f32) * scale,
                    (85. - 14. * i as f32) * scale,
                    5. * scale,
                ),
                GOLD,
                -0.08,
            );
        }
    }
    fn trophy(&mut self, x: f32, y: f32, scale: f32, c: u32) {
        let mut block = |a: f32, b: f32, w: f32, h: f32, r| {
            self.panel(
                rect(x + a * scale, y + b * scale, w * scale, h * scale),
                c,
                r * scale,
            )
        };
        block(0., -5., 22., 22., 7.);
        block(0., 6., 5., 12., 2.);
        block(0., 12., 17., 4., 1.);
        block(0., -15., 35., 4., 2.);
        for s in [-1., 1.] {
            block(s * 15., -10., 4., 11., 2.);
            block(s * 12., -5., 8., 4., 1.);
        }
    }
    fn home(&mut self) {
        let g = self.g;
        let p = g.store.slot();
        let h = self.h;
        let full = g.area.size.x;
        let x = if self.wide { full * 0.245 } else { self.center };
        let menu_scroll = if self.wide { 0. } else { g.scroll };
        let y = if self.wide { h * 0.58 } else { h * 0.627 + 17. } - menu_scroll;
        let w = self.w;
        let logo_y = if self.wide {
            h * 0.305
        } else {
            (h * 0.154).max(125.)
        } - menu_scroll;
        if !self.wide {
            let top = y - 69.;
            self.layer(
                rect(full * 0.5, top + h * 0.65, full + 40., h * 1.3),
                Paint::Block(NAVY, 31., 0.97),
                0.,
            );
        } else {
            self.layer(
                rect(x, h / 2., w + 32., h + 10.),
                Paint::Block(NAVY, 30., 0.81),
                0.,
            );
            self.layer(
                rect(full * 0.78, h / 2., w + 24., h + 10.),
                Paint::Block(NAVY, 30., 0.94),
                0.,
            );
        }
        let header_y = 40. - menu_scroll;
        self.button(
            rect(x - w / 2. + 66., header_y, 132., 56.),
            if g.store.data.active == 0 {
                "Профиль 1"
            } else {
                "Профиль 2"
            },
            Act::Go(Screen::Slots),
            NAVY,
        );
        self.button(
            rect(x + w / 2. - 58., header_y, 116., 56.),
            "Настройки",
            Act::Go(Screen::Settings),
            NAVY,
        );
        self.panel(
            rect(x + 8., header_y - 1., (w - 259.).clamp(50., 99.), 46.),
            NAVY,
            18.,
        );
        if w > 338. {
            self.trophy(x - 10., header_y, 0.69, GOLD);
        }
        self.text(
            rect(x + if w > 338. { 24. } else { 8. }, header_y, 46., 39.),
            p.cups.to_string(),
            22.,
            WHITE,
        );
        self.logo(x, logo_y, if self.wide { 0.61 } else { 0.93 });
        self.text(rect(x, y - 48., 158., 26.), "СЛОЖНОСТЬ", 16., SOFT);
        let line = (w - 158.) / 2.;
        let tab = w * 0.5;
        self.panel(rect(x, y, w, 60.), CARD, 19.);
        for (side, d) in [(-1., Level::Rookie), (1., Level::Pro)] {
            self.bar(
                rect(x + side * (w - line) * 0.5, y - 48., line, 2.),
                CARD,
                0.,
            );
            let tx = x + side * tab * 0.5;
            let selected = p.level == d;
            let pressed = g
                .input
                .press
                .is_some_and(|t| t.action == Some(Act::Level(d)) && !t.moved);
            if selected {
                self.panel(rect(tx, y, tab - 8., 52.), MINT, 15.);
                let check = tx - 54.;
                self.bar(rect(check - 4., y + 2., 9., 3.5), NAVY, 0.78);
                self.bar(rect(check + 3., y - 1., 16., 3.5), NAVY, -0.87);
            } else if pressed {
                self.panel(rect(tx, y, tab - 8., 52.), NAVY, 15.);
            }
            self.text(
                rect(tx + if selected { 10. } else { 0. }, y, tab - 32., 50.),
                level_name(d),
                20.,
                if selected { NAVY } else { WHITE },
            );
            self.hits.push((rect(tx, y, tab, 60.), Act::Level(d)));
        }
        let play = rect(x, y + 80., w, 74.);
        self.button(play, "", Act::Race, GOLD);
        let early = stage() < 3;
        self.trophy(
            x - if early { 104. } else { w * 0.405 },
            y + 80.,
            1.04,
            NAVY,
        );
        self.layer(
            rect(x + 20., y + 78., w - 60., 69.),
            Paint::Label(
                if early {
                    "ИГРАТЬ"
                } else {
                    "НАЧАТЬ ТУРНИР"
                }
                .into(),
                NAVY,
                if early {
                    40.
                } else {
                    ((w - 66.) / 9.4).min(33.)
                },
                true,
            ),
            0.,
        );
        let cx = if self.wide { full * 0.77 } else { x };
        let start = if self.wide { 45. - g.scroll } else { y + 159. };
        let latest = count() == Arena::ALL.len();
        self.text(
            rect(cx - w * 0.275, start, w * 0.45, 48.),
            "ТРЕНИРОВКА",
            19.,
            WHITE,
        );
        if latest {
            let badge = rect(cx + w * 0.09, start, w * 0.26, 38.);
            self.panel(badge, MINT, 13.);
            self.text(badge, "Новые", 18., NAVY);
            self.hits.push((
                rect(badge.center().x, start, badge.width(), 56.),
                Act::NewMaps,
            ));
        }
        self.text(
            rect(cx + w * 0.36, start, w * 0.27, 48.),
            format!("{} из {}", p.medals(), count()),
            17.,
            MINT,
        );
        let cw = (w - 12.) / 2.;
        let top = start + 30.;
        let pitch = cw * 0.55 + 56.;
        self.scroll = (top + g.scroll + pitch * (count().div_ceil(2) as f32) + 16. - h).max(0.);
        for (i, a) in Arena::ALL.into_iter().take(count()).enumerate() {
            let tx = cx
                + if count() == 1 {
                    0.
                } else if i % 2 == 0 {
                    -(cw + 12.) / 2.
                } else {
                    (cw + 12.) / 2.
                };
            let ty = top + (i / 2) as f32 * pitch + (pitch - 13.) * 0.5;
            let tint = if p.won(a) {
                GOLD
            } else if i % 2 == 0 {
                MINT
            } else {
                PINK
            };
            let card = rect(tx, ty, cw, pitch - 13.);
            self.panel(card, tint, 17.);
            self.panel(rect(tx, ty, cw - 6., pitch - 19.), DARK, 15.);
            self.layer(
                rect(tx, ty + 17., cw - 9., cw * 0.55 - 3.),
                Paint::Image(a),
                0.,
            );
            self.text(
                rect(tx, ty - cw * 0.275 + 2., cw - 20., 38.),
                a.title(),
                16.,
                WHITE,
            );
            self.hits.push((card, Act::Go(Screen::Select(a))));
            if matches!(a, Arena::LightBeam | Arena::CrystalBounce) && !p.won(a) {
                let badge = rect(card.min.x + 42., card.max.y - 19., 66., 23.);
                self.panel(badge, GOLD, 8.);
                self.text(badge, "НОВОЕ", 13., NAVY);
            }
        }
        if !self.wide && self.scroll > 8. {
            let v = h * h / (self.scroll + h);
            self.panel(
                rect(full - 4., v * 0.5 + (h - v) * g.scroll / self.scroll, 3., v),
                0x998ae7,
                2.,
            );
        }
        if let Some(msg) = &g.store.warning {
            self.panel(rect(x, h - 26., w, 44.), DARK, 11.);
            self.text(rect(x, h - 26., w, 44.), msg, 16., GOLD);
        }
    }
    fn race(&mut self) {
        let g = self.g;
        let s = &g.session;
        let h = self.h;
        let w = g.area.size.x;
        let x = self.center;
        let ready = g.screen == Screen::Ready;
        let slot = g.store.slot();
        let left = slot.left && stage() > 1;
        let training = s.kind == Kind::Training;
        let race = if training {
            "Тренировка".into()
        } else if s.arena == Arena::SweepFinal {
            format!("Осталось {}", s.runners.iter().filter(|r| r.alive).count())
        } else {
            format!("Прошли {}/{}", s.qualified.len(), s.cap)
        };
        let head = rect(80., 42., 140., 60.);
        self.panel(head, DARK, 15.);
        self.text(
            rect(80., 29., 132., 22.),
            if training {
                format!("№ 17   •   {}", s.variant + 1)
            } else {
                format!("РАУНД {}", s.round)
            },
            13.,
            MINT,
        );
        self.text(rect(80., 52., 130., 27.), race, 18., WHITE);
        let sec = s.seconds_left();
        let tiles = s.floor_state();
        let penta = s.penta_state();
        let time = if let Some(board) = &tiles {
            let tenths = (board.remaining * 10).div_ceil(rules::HZ);
            format!("{},{} с", tenths / 10, tenths % 10)
        } else {
            sec.map(|t| format!("{:02}:{:02}", t / 60, t % 60))
                .unwrap_or_else(|| format!("{:02}:{:02}", s.tick / 3600, (s.tick / 60) % 60))
        };
        let mid = if w < 475. { x + 14. } else { x };
        self.panel(rect(mid, 42., 120., 60.), DARK, 16.);
        self.text(
            rect(mid, 41., 112., 52.),
            time,
            31.,
            if sec.is_some_and(|t| t < 10) {
                GOLD
            } else {
                WHITE
            },
        );
        self.button(rect(w - 43., 42., 62., 56.), "", Act::Pause, DARK);
        for d in [-6., 6.] {
            self.panel(rect(w - 43. + d, 42., 7., 25.), WHITE, 2.);
        }
        let minimal = g.area.size.y < 550.;
        if let Some(state) = s.trail_state() {
            self.trail(state, ready);
            return;
        }
        if let Some(state) = s.beacon_state() {
            self.beacon(&state, ready);
            return;
        }
        if let Some(state) = s.crystal_state() {
            self.crystal(&state, ready);
            return;
        }
        if let Some(state) = s.fruit_state() {
            self.fruit(state, ready);
            return;
        }
        if let Some(state) = s.golf_state() {
            self.golf(state, ready);
            return;
        }
        if let Some(state) = s.traffic_state() {
            self.traffic(state, ready);
            return;
        }
        if let Some(state) = s.boat_state() {
            self.boat(state, ready);
            return;
        }
        if let Some(state) = s.cream_state() {
            self.cream(state);
            return;
        }
        if let Some(state) = s.fire_state() {
            self.fire(state, ready);
            return;
        }
        if let Some(state) = s.penguin_state() {
            self.penguin(state, ready);
            return;
        }
        if let Some(state) = s.treasure_state() {
            self.treasure(state);
            return;
        }
        if let Some(state) = s.pairs_state() {
            self.pairs(state, ready);
            return;
        }
        if let Some(state) = s.lander_state() {
            self.lander(state, ready);
            return;
        }
        if let Some(state) = s.circuit_state() {
            self.circuit(state, ready);
            return;
        }
        if let Some(state) = s.tower_state() {
            self.tower(state, ready);
            return;
        }
        if let Some(state) = s.balloon_state() {
            self.balloons(state);
            return;
        }
        if let Some(state) = s.slalom_state() {
            self.slalom(state, ready);
            return;
        }
        if let Some(state) = s.keeper_state() {
            self.keeper(state, ready);
            return;
        }
        if let Some(state) = s.star_state() {
            self.star_hunt(state);
            return;
        }
        if let Some(state) = s.toss_state() {
            self.ball_toss(state, ready, left);
            return;
        }
        if let Some(state) = s.bridge_state() {
            self.bridge(state, ready, minimal);
            return;
        }
        if let Some(state) = &tiles {
            self.tiles(state, ready);
        }
        if let Some(state) = penta {
            self.penta(state, ready, left);
        }
        if ready && tiles.is_none() && penta.is_none() {
            let goal = if training {
                s.arena.title().to_string()
            } else if s.arena == Arena::SweepFinal {
                "Останься последним".to_string()
            } else {
                match s.cap {
                    8 => "Успей в восьмёрку".to_owned(),
                    4 => "Успей в четвёрку".to_owned(),
                    n => format!("Мест в отборе   •   {n}"),
                }
            };
            let gx = if minimal { w - 165. } else { x };
            self.panel(rect(gx, 109., 313., 47.), NAVY, 17.);
            self.text(rect(gx, 107., 299., 49.), goal, 24., GOLD);
        }
        if let Some(signal) = s.signal_state() {
            self.signal_track(signal, ready);
            return;
        }
        if let Some(rope) = s.rope_state() {
            self.rope_track(rope, ready, left);
            return;
        }
        let mut hint = s.hint();
        if g.input.hint_until > g.clock {
            hint = "Коснись нижней части".into();
        }
        let reaction = s.arena == Arena::SweepFinal;
        let show = ready
            || g.elapsed < 2.8
            || s.arena != Arena::LavaRise
            || hint.starts_with("Лава")
            || hint.starts_with("Держ")
            || hint.starts_with("Страх");
        let py = if minimal {
            h - 43.
        } else if ready {
            h - 65.
        } else {
            h - 53.
        };
        let alert = hint.contains("через")
            || hint.contains("Стоп")
            || hint.contains("близко")
            || hint.contains("Прыгай");
        if show && tiles.is_none() && penta.is_none() {
            let width = if reaction || minimal { 235. } else { 285. };
            let hy = if reaction && !minimal { h - 134. } else { py };
            let hx = if minimal {
                if left { w - 210. } else { 210. }
            } else if g.input.stick.is_some() {
                x
            } else {
                (x + if left { -25. } else { 25. }).clamp(width / 2., w - width / 2.)
            };
            let hy = if g.input.stick.is_some() && !minimal {
                114.
            } else {
                hy
            };
            self.panel(
                rect(hx, hy, width, 46.),
                if alert { 0x9c1052 } else { DARK },
                18.,
            );
            self.text(
                rect(hx, hy, width - 12., 45.),
                hint,
                21.,
                if alert || slot.contrast { GOLD } else { WHITE },
            );
        }
        if reaction {
            let x = if left { 64. } else { w - 64. };
            let now = s.course_cue() == Some(rules::CourseCue::Jump);
            self.button(
                rect(x, h - 62., 99., 80.),
                if now { "Сейчас!" } else { "Прыжок" },
                Act::Jump,
                if now { MINT } else { GOLD },
            );
        }
        if let Some(t) = g.input.stick {
            if penta.is_some_and(|p| {
                p.stage != rules::PentaStage::Wall
                    && !(p.transition && p.next == Some(rules::PentaStage::Wall))
            }) {
                return;
            }
            if tiles.is_some() && t.start.distance(t.at) <= 62. * 0.12 {
                return;
            }
            self.stick(t);
        } else if ready && !reaction && tiles.is_none() && penta.is_none() {
            let tx = if left { w - 44. } else { 44. };
            let ty = if minimal { h - 43. } else { h - 65. };
            let phase = if slot.calm { 0. } else { g.clock * 4. };
            let rad = 56. + phase.sin() * 8.;
            self.layer(rect(tx, ty, rad, rad), Paint::Block(MINT, 39., 0.55), 0.);
            self.panel(rect(tx, ty + 6. - phase.cos() * 4., 25., 30.), WHITE, 11.);
            self.panel(
                rect(tx - 4., ty - 7. - phase.cos() * 4., 9., 24.),
                WHITE,
                6.,
            );
        }
    }
    fn stick(&mut self, t: control::Touch) {
        self.layer(
            rect(t.start.x, t.start.y, 122., 122.),
            Paint::Block(DARK, 61., 0.47),
            0.,
        );
        let p = t.start + (t.at - t.start).clamp_length_max(62.);
        self.layer(rect(p.x, p.y, 55., 55.), Paint::Block(WHITE, 29., 0.72), 0.);
    }
    fn other(&mut self) {
        let g = self.g;
        let s = &g.session;
        let p = g.store.slot();
        let x = self.center;
        let w = self.w;
        let h = self.h;
        let y = h * 0.5;
        let local_h = h.min(760.);
        let top = y - local_h * 0.5 + 56.;
        let bottom = y + local_h * 0.5 - 48.;
        let back = |cv: &mut Self| cv.action(bottom, "Назад", Act::Back, CARD);
        // Leave the live lamp or the landed ship visible before the result
        // panel covers the playfield. A final double-tap cannot restart it.
        if g.screen == Screen::Result
            && g.elapsed < 0.75
            && matches!(s.outcome, Outcome::Completed | Outcome::Qualified)
            && matches!(
                s.arena,
                Arena::MoonLanding
                    | Arena::PowerGrid
                    | Arena::SeaTreasure
                    | Arena::FindPairs
                    | Arena::FireCrew
                    | Arena::IcePenguin
                    | Arena::RescueBoat
                    | Arena::IceCream
                    | Arena::MiniGolf
                    | Arena::TrafficJam
                    | Arena::FlowerTrail
                    | Arena::FruitRush
                    | Arena::LightBeam
                    | Arena::CrystalBounce
            )
        {
            let banner = rect(x, 64., 308., 62.);
            self.panel(banner, DARK, 18.);
            self.text(
                banner,
                match s.arena {
                    Arena::PowerGrid => "Лампа горит!",
                    Arena::SeaTreasure => "Все сундуки на борту!",
                    Arena::FindPairs => "Все пары найдены!",
                    Arena::FireCrew => "Огонь потушен!",
                    Arena::IcePenguin => "Пингвин дома!",
                    Arena::RescueBoat => "Все на борту!",
                    Arena::IceCream => "Заказы готовы!",
                    Arena::MiniGolf => "Все лунки пройдены!",
                    Arena::TrafficJam => "Парковка свободна!",
                    Arena::FlowerTrail => "Полянка цветёт!",
                    Arena::FruitRush => "Урожай собран!",
                    Arena::LightBeam => "Корабль нашёл путь!",
                    Arena::CrystalBounce => "Поле очищено!",
                    _ => "Мягкая посадка!",
                },
                26.,
                GOLD,
            );
            return;
        }
        if g.screen == Screen::Result
            && matches!(s.outcome, Outcome::Lost(_) | Outcome::Nobody)
            && !p.calm
            && g.elapsed < 0.5
        {
            let phase = g.elapsed * 2.;
            let cx = x + phase * phase * 0.6 * x;
            self.panel(rect(cx, y - phase * 160., 106., 76.), GOLD, 22.);
            self.text(rect(cx, y - phase * 160., 106., 76.), "№ 17", 33., DARK);
            return;
        }
        let mask = if g.screen == Screen::Closet {
            0.26
        } else {
            0.73
        };
        self.layer(
            rect(x, y, x * 2. + 200., h + 200.),
            Paint::Block(DARK, 0., mask),
            0.,
        );
        if !matches!(g.screen, Screen::Closet) {
            self.layer(
                rect(x, y, w + 36., local_h - 15.),
                Paint::Block(NAVY, 26., 0.94),
                0.,
            );
        }
        match g.screen {
            Screen::Records(level, help) => self.records(level, help, top, bottom, w),
            Screen::Slots => {
                self.title(top + 20., "Кто играет?");
                for (i, profile) in g.store.data.slots.iter().enumerate() {
                    let ty = y - 105. + i as f32 * 186.;
                    let c = if i == 0 { MINT } else { PINK };
                    self.panel(rect(x, ty, w, 166.), CARD, 24.);
                    self.text(
                        rect(x, ty - 21., w - 22., 44.),
                        format!(
                            "{}   •   Кубки {}   •   Медали {}",
                            level_name(profile.level),
                            profile.cups,
                            profile.medals()
                        ),
                        18.,
                        WHITE,
                    );
                    self.button(
                        rect(x, ty + 36., w - 44., 62.),
                        if i == 0 {
                            "1   /   Молния"
                        } else {
                            "2   /   Комета"
                        },
                        Act::Slot(i),
                        c,
                    );
                }
                self.action(
                    bottom - 87.,
                    format!("Мои рекорды   •   Игрок {}", g.store.data.active + 1),
                    Act::Go(Screen::Records(p.level, false)),
                    GOLD,
                );
                back(self);
            }
            Screen::Settings => {
                self.title(top, "Настройки");
                self.text(
                    rect(x, top + 37., w, 35.),
                    format!(
                        "Профиль {}   •   Версия {}",
                        g.store.data.active + 1,
                        version()
                    ),
                    16.,
                    SOFT,
                );
                let sound_y = top + 78.;
                self.panel(rect(x, sound_y, w, 56.), CARD, 17.);
                self.text(rect(x - 146., sound_y, 78., 50.), "Звук", 18., WHITE);
                for (offset, label, mode) in [
                    (-55., "Выкл.", SoundMode::Off),
                    (41., "Финиш", SoundMode::Finish),
                    (137., "Все", SoundMode::All),
                ] {
                    let selected = p.sound_mode() == mode;
                    let pos = x + offset;
                    let bounds = rect(pos, sound_y, 92., 54.);
                    self.panel(
                        rect(pos, sound_y, 90., 44.),
                        if selected { MINT } else { DARK },
                        14.,
                    );
                    self.text(bounds, label, 17., if selected { NAVY } else { SOFT });
                    self.hits.push((bounds, Act::Sound(mode)));
                }
                let opts = [
                    ("Вибрация на финише", p.finish_vibration),
                    ("Контраст", p.contrast),
                    ("Меньше движения", p.calm),
                    ("Левая рука", p.left),
                    ("Экономия", p.eco),
                    ("Случайный маршрут", p.shuffle),
                ];
                let mut j = 1;
                for (i, (name, on)) in (1..).zip(opts) {
                    if (i == 1 && g.haptic.is_none())
                        || (i == 4 && stage() < 2)
                        || (i == 6 && stage() < 5)
                    {
                        continue;
                    }
                    let ty = top + 78. + j as f32 * 60.;
                    let a = Act::Toggle(i as u8);
                    self.button(rect(x, ty, w, 56.), "", a, CARD);
                    self.text(rect(x - 49., ty, w - 107., 51.), name, 18., WHITE);
                    self.panel(
                        rect(x + w / 2. - 56., ty, 85., 37.),
                        if on { MINT } else { DARK },
                        14.,
                    );
                    self.text(
                        rect(x + w / 2. - 56., ty, 80., 37.),
                        if on { "Вкл." } else { "Выкл." },
                        16.,
                        if on { DARK } else { SOFT },
                    );
                    j += 1;
                }
                self.action(bottom - 139., "Гардероб", Act::Go(Screen::Closet), MINT);
                self.action(
                    bottom - 70.,
                    g.updater.status_label().map_or_else(
                        || "Родителям   •   Удерживай 2 с".into(),
                        |label| format!("{label}   •   Удержи 2 с"),
                    ),
                    Act::Parents,
                    CARD,
                );
                if let Some(t) = g.input.press
                    && t.action == Some(Act::Parents)
                    && !t.moved
                {
                    let width = ((g.clock - t.since) * 0.5).clamp(0., 1.) * (w - 20.);
                    self.panel(
                        rect(x - w / 2. + 10. + width / 2., bottom - 48., width, 6.),
                        GOLD,
                        2.,
                    );
                }
                back(self);
            }
            Screen::Closet => {
                let colors = progress::Look::COLORS;
                let selected = p.look.selected();
                self.panel(rect(x, top + 38., w, 132.), DARK, 22.);
                self.text(rect(x - 77., top + 4., 197., 44.), "Гардероб", 27., WHITE);
                self.text(
                    rect(x + 97., top + 4., 155., 40.),
                    colors[selected].1,
                    18.,
                    SOFT,
                );
                let spacing = (w - 12.) / colors.len() as f32;
                for (i, (rgb, _)) in colors.into_iter().enumerate() {
                    let cx = x + (i as f32 - 3.) * spacing;
                    let cy = top + 64.;
                    if i == selected {
                        self.panel(rect(cx, cy, 51., 51.), WHITE, 26.);
                        self.panel(rect(cx, cy, 45., 45.), DARK, 23.);
                    }
                    self.panel(rect(cx, cy, 40., 40.), rgb, 20.);
                    if i == selected {
                        self.bar(rect(cx - 5., cy + 2., 10., 4.), DARK, 0.77);
                        self.bar(rect(cx + 3., cy, 18., 4.), DARK, -0.89);
                    }
                    self.hits
                        .push((rect(cx, cy, spacing - 0.5, 64.), Act::Color(i as u8)));
                }
                let u = p.unlocked();
                let gear = [
                    ("Полоса", u.stripe, p.look.stripe, "Пройди лаву"),
                    ("Костюм", u.suit, p.look.suit, "Пройди 3 арены"),
                    ("След", u.trail, p.look.trail, "Выиграй кубок"),
                    ("Визор", u.visor, p.look.visor, "Пройди 8 арен"),
                ];
                for (i, (name, enabled, on, note)) in gear
                    .into_iter()
                    .enumerate()
                    .take(if stage() < 3 { 1 } else { 4 })
                {
                    let r = rect(
                        x + if i % 2 == 0 { -w / 4. } else { w / 4. },
                        bottom - 158. + (i / 2) as f32 * 78.,
                        w / 2. - 6.,
                        66.,
                    );
                    if enabled {
                        self.button(r, name, Act::Gear(i as u8), if on { GOLD } else { CARD });
                    } else {
                        self.panel(r, NAVY, 17.);
                        self.text(r, format!("{name}\n{note}"), 16., SOFT);
                    }
                }
                back(self);
            }
            Screen::Confirm => {
                self.title(y - 144., "Родителям");
                self.text(
                    rect(x, y - 64., w, 92.),
                    "Обновление через GitHub\nПроверять версию может взрослый",
                    18.,
                    SOFT,
                );
                self.action(
                    y + 43.,
                    g.updater
                        .status_label()
                        .unwrap_or_else(|| "Обновление".into()),
                    Act::Go(Screen::Updates),
                    GOLD,
                );
                self.action(y + 127., "Назад", Act::Back, CARD);
            }
            Screen::Updates => {
                let v = g.updater.view();
                self.title(top, "Родителям");
                self.text(
                    rect(x, top + 48., w, 40.),
                    "НА ВЫЛЕТ   /   GITHUB RELEASES",
                    16.,
                    MINT,
                );
                self.text(rect(x, top + 106., w, 48.), v.title, 23., GOLD);
                let progress = g.updater.progress();
                if let Some(p) = progress {
                    let width = w - 36.;
                    self.panel(rect(x, top + 155., width, 14.), CARD, 7.);
                    if p > 0 {
                        let fill = (width * f32::from(p) / 100.).max(8.);
                        self.panel(
                            rect(x - (width - fill) * 0.5, top + 155., fill, 14.),
                            MINT,
                            7.,
                        );
                    }
                }
                let lines = wrap(&v.text, 33);
                let total = lines.len().div_ceil(9).max(1);
                let page = g.page.min(total - 1);
                let block = lines
                    .into_iter()
                    .skip(page * 9)
                    .take(9)
                    .collect::<Vec<_>>()
                    .join("\n");
                let text_y = if progress.is_some() {
                    top + 274.
                } else {
                    top + 237.
                };
                self.text(rect(x, text_y, w - 16., 228.), block, 17., WHITE);
                if total > 1 {
                    let ty = bottom - 219.;
                    if page > 0 {
                        self.button(rect(x - 114., ty, 122., 56.), "Пред.", Act::Page(-1), CARD);
                    }
                    if page + 1 < total {
                        self.button(rect(x + 114., ty, 122., 56.), "След.", Act::Page(1), CARD);
                    }
                    self.text(
                        rect(x, ty, 90., 52.),
                        format!("{} / {total}", page + 1),
                        18.,
                        SOFT,
                    );
                }
                if progress.is_some() {
                    self.action(
                        bottom - 222.,
                        "Вернуться к игре",
                        Act::Go(Screen::Home),
                        GOLD,
                    );
                    self.action(
                        bottom - 146.,
                        "Уведомления Android",
                        Act::NotificationSettings,
                        CARD,
                    );
                }
                for (i, (a, name)) in v.actions.into_iter().enumerate() {
                    self.action(
                        bottom - 146. + (i + usize::from(progress.is_some())) as f32 * 76.,
                        name,
                        Act::Update(a),
                        if i == 0 && progress.is_none() {
                            GOLD
                        } else {
                            CARD
                        },
                    );
                }
                back(self);
            }
            Screen::Select(a) => {
                self.title(top + 5., a.title());
                self.text(rect(x, top + 49., w, 45.), "ТРЕНИРОВКА", 17., MINT);
                let block = rect(x, top + 150., 290., 156.);
                self.layer(block, Paint::Image(a), 0.);
                let key = p.record_key(a, g.help);
                let best = p
                    .best
                    .get(&key)
                    .map(|n| format!("Рекорд  {:.2} с", *n as f32 / 60.))
                    .unwrap_or_else(|| "Ещё нет рекорда".into());
                if let Some(ghost) = g.best_ghost(a) {
                    self.button(
                        rect(x, top + 252., w, 56.),
                        format!(
                            "Призрак   •   {:.2} с",
                            ghost.ticks as f32 / rules::HZ as f32
                        )
                        .replace('.', ","),
                        Act::Ghost(a),
                        CARD,
                    );
                } else {
                    self.text(rect(x, top + 251., w, 47.), best, 18., WHITE);
                }
                for (i, (label, on)) in [("Таймер", g.timer), ("Помощь", g.help)]
                    .into_iter()
                    .enumerate()
                {
                    if i == 0 && matches!(a, Arena::SweepFinal | Arena::SymbolFloor) {
                        self.text(
                            rect(x - w / 4., top + 317., w / 2. - 5., 56.),
                            if a == Arena::SweepFinal {
                                "Цель   •   30 с"
                            } else {
                                "Раунды"
                            },
                            18.,
                            SOFT,
                        );
                        continue;
                    }
                    self.button(
                        rect(
                            x + if i == 0 { -w / 4. } else { w / 4. },
                            top + 317.,
                            w / 2. - 5.,
                            56.,
                        ),
                        format!("{label}   {}", if on { "вкл." } else { "выкл." }),
                        Act::Toggle(7 + i as u8),
                        if on { MINT } else { CARD },
                    );
                }
                for (i, v) in a
                    .variants()
                    .into_iter()
                    .take(variants() as usize)
                    .enumerate()
                {
                    self.action(
                        top + 387. + i as f32 * 74.,
                        v,
                        Act::Train(a, i as u8),
                        if i == 0 { GOLD } else { CARD },
                    );
                }
                back(self);
            }
            Screen::Pause => {
                self.title(y - 202., "Пауза");
                self.text(
                    rect(x, y - 144., w, 44.),
                    g.pause_note.unwrap_or(s.arena.title()),
                    22.,
                    MINT,
                );
                self.action(y - 57., "Продолжить", Act::Resume, GOLD);
                self.action(
                    y + 21.,
                    if s.kind == Kind::Tournament {
                        "Турнир сначала"
                    } else {
                        "Начать сначала"
                    },
                    Act::Repeat,
                    CARD,
                );
                if s.kind == Kind::Training && s.arena == Arena::LavaRise {
                    self.action(y + 91., "С контрольной точки", Act::Checkpoint, CARD);
                }
                self.action(
                    y + 168.,
                    "В меню",
                    Act::Go(if s.kind == Kind::Tournament {
                        Screen::Abandon
                    } else {
                        Screen::Home
                    }),
                    CARD,
                );
            }
            Screen::Quit | Screen::Abandon => {
                self.title(
                    y - 106.,
                    if g.screen == Screen::Quit {
                        "Выйти из игры?"
                    } else {
                        "Покинуть турнир?"
                    },
                );
                if g.screen == Screen::Abandon {
                    self.text(rect(x, y - 51., w, 45.), "Этот забег завершится", 19., SOFT);
                }
                self.action(y + 30., "Остаться", Act::Back, GOLD);
                self.action(
                    y + 114.,
                    "Выйти",
                    if g.screen == Screen::Quit {
                        Act::Exit
                    } else {
                        Act::Go(Screen::Home)
                    },
                    CARD,
                );
            }
            Screen::Result => {
                let lost = matches!(s.outcome, Outcome::Lost(_) | Outcome::Nobody);
                let next = stage() >= 3 && s.next_arena().is_some();
                let title = match s.outcome {
                    Outcome::Lost(reason) => reason.title(),
                    Outcome::Nobody => "Никто не успел",
                    Outcome::Champion if stage() >= 3 => "Ты чемпион!",
                    Outcome::Rematch => "Ещё один круг",
                    Outcome::Completed => "Пройдено!",
                    _ if s.round == 1 && s.qualified.len() == 8 => "Восьмёрка!",
                    _ if s.round == 1 => "Дальше!",
                    _ => "В финал!",
                };
                self.text(rect(x, top + 69., w, 39.), s.arena.title(), 20., MINT);
                self.text(
                    rect(x, top + 131., w, 80.),
                    title,
                    40.,
                    if lost { WHITE } else { GOLD },
                );
                let me = &s.runners[0];
                let result = if s.outcome == Outcome::Rematch {
                    format!("Переигровка   •   Осталось {}", s.qualified.len())
                } else if let Some(bridge) = s.bridge_state() {
                    format!(
                        "Плит пройдено  {}/{}   •   {:.1} с",
                        bridge.passed,
                        bridge.total,
                        me.finish_tick.or(me.out_tick).unwrap_or(s.tick) as f32 / 60.
                    )
                } else if lost && let Some(state) = s.star_state() {
                    format!(
                        "Звёзды  {}/{}   •   {:.1} с",
                        state.collected,
                        state.total,
                        me.out_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                } else if lost && let Some(state) = s.toss_state() {
                    format!(
                        "Попадания  {}/{}   •   Бросков  {}",
                        state.hits, state.total, state.attempts
                    )
                } else if lost && let Some(state) = s.slalom_state() {
                    format!(
                        "Ворота  {}/{}   •   Пропущено  {}",
                        state.passed, state.total, state.missed
                    )
                } else if lost && let Some(state) = s.keeper_state() {
                    format!(
                        "Отбито  {}/{}   •   Голы  {}",
                        state.saves, state.total, state.missed
                    )
                } else if lost && let Some(state) = s.tower_state() {
                    format!(
                        "Этажи  {}/{}   •   Мимо  {}",
                        state.placed, state.total, state.missed
                    )
                } else if lost && let Some(state) = s.balloon_state() {
                    format!(
                        "Шары  {}/{}   •   Ошибки  {}",
                        state.popped, state.total, state.missed
                    )
                } else if lost && let Some(state) = s.lander_state() {
                    format!(
                        "Посадки  {}/{}   •   Повторы  {}",
                        state.landed, state.total, state.missed
                    )
                } else if lost && let Some(state) = s.treasure_state() {
                    format!(
                        "Сундуки  {}/{}   •   Промахи  {}",
                        state.collected, state.total, state.missed
                    )
                } else if lost && let Some(state) = s.fire_state() {
                    format!(
                        "Потушено  {}/{}   •   Волна  {}/{}",
                        state.extinguished, state.total, state.wave, state.waves
                    )
                } else if lost && let Some(state) = s.penguin_state() {
                    format!(
                        "Рыбки  {}/{}   •   Ходы  {}",
                        state.collected, state.total, state.moves
                    )
                } else if lost && let Some(state) = s.trail_state() {
                    format!("Цветы  {}/{}", state.count, state.total)
                } else if lost && let Some(state) = s.fruit_state() {
                    format!("Фрукты  {}/{}", state.collected, state.total)
                } else if lost && let Some(state) = s.beacon_state() {
                    format!(
                        "Свет  {}/{}   ·   Ходов {}",
                        state.score, state.total, state.moves
                    )
                } else if lost && let Some(state) = s.crystal_state() {
                    format!("Кристаллы  {}/{}", state.broken, state.total)
                } else if lost && let Some(state) = s.golf_state() {
                    format!(
                        "Лунки  {}/{}   •   Удары  {}",
                        state.completed, state.total, state.shots
                    )
                } else if lost && let Some(state) = s.traffic_state() {
                    format!("Уехали  {}/{}", state.cleared, state.total)
                } else if lost && let Some(state) = s.boat_state() {
                    format!("Спасено  {}/{}", state.saved, state.total)
                } else if lost && let Some(state) = s.cream_state() {
                    format!("Заказы  {}/{}", state.served, state.total)
                } else if lost && let Some(state) = s.pairs_state() {
                    format!(
                        "Пары  {}/{}   •   Попытки  {}",
                        state.found, state.total, state.turns
                    )
                } else if lost && let Some(state) = s.circuit_state() {
                    format!(
                        "Цепь  {}/{}   •   Ходы  {}",
                        state.best,
                        state.size * state.size,
                        state.turns
                    )
                } else if lost && s.arena == Arena::SweepFinal {
                    format!(
                        "Продержался  {:.1} с",
                        me.out_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                } else if lost && let Some(state) = s.penta_state() {
                    format!(
                        "Этап {} из 5   •   {:.1} с",
                        state.leg,
                        me.out_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                } else if lost && let Some(state) = s.floor_state() {
                    format!(
                        "Волна {}   •   {:.1} с",
                        state.wave,
                        me.out_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                } else if lost {
                    format!(
                        "Дистанция {:.1} м   •   {:.1} с",
                        me.s.max(0.),
                        me.out_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                } else if s.kind == Kind::Training {
                    format!(
                        "Время   •   {:.2} с",
                        me.finish_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                } else {
                    format!(
                        "Место {}   •   {:.2} с",
                        s.qualified.iter().position(|&n| n == 17).unwrap_or(0) + 1,
                        me.finish_tick.unwrap_or(s.tick) as f32 / 60.
                    )
                };
                self.text(rect(x, top + 197., w, 48.), result, 21., SOFT);
                if next {
                    let t = if p.calm {
                        1.
                    } else {
                        (g.elapsed / 1.5).clamp(0., 1.)
                    };
                    let survivors = s.qualified.len().max(1) as f32;
                    let total = s.runners.len() as f32;
                    for (i, r) in s.runners.iter().enumerate() {
                        let idx = s.qualified.iter().position(|&n| n == r.id);
                        if idx.is_none() && t >= 0.75 {
                            continue;
                        }
                        let off = idx
                            .map(|rank| (rank as f32 + 0.5 - survivors * 0.5) * 42.)
                            .unwrap_or(0.);
                        let first = (i as f32 + 0.5 - total * 0.5) * w / total;
                        let k = (t * 2. - 1.).clamp(0., 1.);
                        let shift = if idx.is_none() { 20. * t } else { 0. };
                        let cx = x + first * (1. - k) + off * k;
                        let bg = if r.id == 17 {
                            p.look.player_color()
                        } else if idx.is_none() {
                            PINK
                        } else {
                            CARD
                        };
                        let rw = (w / total - 3.).min(37.) * (1. - k) + 37. * k;
                        self.panel(rect(cx, top + 251. + shift, rw, 34.), bg, 8.);
                        if idx.is_some() && r.id != 17 {
                            self.panel(
                                rect(cx, top + 267., rw * 0.74, 4.),
                                world::rival_color(r.id, p.look.player_color()),
                                2.,
                            );
                        }
                        self.text(
                            rect(cx, top + 251. + shift, rw, 34.),
                            format!("{:02}", r.id),
                            19.,
                            if r.id == 17 { DARK } else { WHITE },
                        );
                    }
                    self.text(
                        rect(x, top + 309., w, 58.),
                        format!("Дальше   •   {}", s.next_arena().unwrap().title()),
                        20.,
                        MINT,
                    );
                } else {
                    let tip = if s.outcome == Outcome::Lost(rules::LossReason::Accuracy) {
                        "В серии важна точность прыжка"
                    } else if let Outcome::Lost(reason) = s.outcome
                        && s.arena == Arena::Pentasprint
                    {
                        use rules::LossReason::*;
                        match reason {
                            Wall => "Веди палец в сторону прохода",
                            Rope => "Прыгай по сигналу «Сейчас!»",
                            Glass => "Коснись стороны со стрелкой",
                            Red => "На жёлтом отпусти палец",
                            Places => "Стартуй сразу на зелёный",
                            _ => "На зелёный держи палец",
                        }
                    } else if lost {
                        // Keep this exhaustive so a new arena cannot ship without a loss screen.
                        match s.arena {
                            Arena::LavaRise => "Веди героя к жёлтым стрелкам",
                            Arena::MemoryBridge => "Запомни светлую плиту",
                            Arena::SweepFinal => "Прыгай до касания балки",
                            Arena::StopGo => "На жёлтом отпускай палец",
                            Arena::RopeRun => "Нажми по сигналу «Сейчас!»",
                            Arena::ChaseMaze => "Ищи открытые проходы",
                            Arena::SymbolFloor => "Замри на нужном знаке",
                            Arena::Pentasprint => "Смотри на следующий жест",
                            Arena::StarHunt => "Собери звёзды и беги в портал",
                            Arena::BallToss => "Бросай, когда метка в зелёной зоне",
                            Arena::IceSlalom => "Веди белую метку между флажками",
                            Arena::GoalKeeper => "Для каждого мяча выбери сторону",
                            Arena::TowerStack => "Жди, пока блок встанет по центру",
                            Arena::BalloonPop => "Ищи на шаре знак с образца",
                            Arena::MoonLanding => "Зажми экран, чтобы затормозить",
                            Arena::PowerGrid => "Начни от батареи и зажги все плитки",
                            Arena::SeaTreasure => "Отпусти палец над сундуком",
                            Arena::FindPairs => "Запомни, где лежат одинаковые пары",
                            Arena::FireCrew => "Держи струю на горящем окне",
                            Arena::IcePenguin => "Собери рыбок и вернись к флажку",
                            Arena::RescueBoat => "Подведи катер под парашют",
                            Arena::IceCream => "Собирай заказ снизу вверх",
                            Arena::MiniGolf => "Веди прицел от мяча к лунке",
                            Arena::TrafficJam => "Выбери машину со свободным выездом",
                            Arena::FlowerTrail => "Нажми на цветок, чтобы вернуться",
                            Arena::FruitRush => "Собери несколько плодов за взмах",
                            Arena::LightBeam if s.variant == 2 => "Направь луч через все буйки",
                            Arena::LightBeam => "Поверни зеркало на пути луча",
                            Arena::CrystalBounce => "Край платформы меняет угол отскока",
                        }
                    } else if s.outcome == Outcome::Champion && stage() >= 3 {
                        "Кубок добавлен в профиль"
                    } else {
                        "Результат сохранён"
                    };
                    self.text(
                        rect(x, top + 263., w - 10., 57.),
                        g.store.warning.as_deref().unwrap_or(tip),
                        19.,
                        MINT,
                    );
                }
                let main = if next {
                    "Дальше"
                } else if s.kind == Kind::Tournament {
                    "Реванш"
                } else {
                    "Ещё раз"
                };
                self.action(
                    bottom - 233.,
                    main,
                    if next { Act::Next } else { Act::Repeat },
                    GOLD,
                );
                let checkpoint = lost && s.kind == Kind::Training && s.arena == Arena::LavaRise;
                if checkpoint && g.offer_help() {
                    self.button(
                        rect(x - w * 0.25, bottom - 151., w * 0.5 - 5., 62.),
                        "Новая трасса",
                        Act::Other,
                        CARD,
                    );
                    self.button(
                        rect(x + w * 0.25, bottom - 151., w * 0.5 - 5., 62.),
                        "С точки",
                        Act::Checkpoint,
                        CARD,
                    );
                } else if s.kind == Kind::Tournament && lost {
                    self.action(bottom - 151., "Потренироваться", Act::Practice, CARD);
                } else if s.kind == Kind::Training {
                    self.action(bottom - 151., "Новая трасса", Act::Other, CARD);
                }
                if g.offer_help() {
                    self.action(
                        bottom - 80.,
                        "Тренировка с подсказкой",
                        Act::StartHelp,
                        MINT,
                    );
                } else if checkpoint {
                    self.action(bottom - 80., "С контрольной точки", Act::Checkpoint, CARD);
                }
                self.action(bottom, "В меню", Act::Back, CARD);
            }
            _ => {}
        }
    }
}
fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = vec![];
    for paragraph in s.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            for ch in word.chars() {
                if line.chars().count() == width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(ch);
            }
        }
        lines.push(line);
    }
    lines
}

fn layout(g: &Game) -> (Canvas<'_>, f32) {
    let (w, h) = (g.area.size.x, g.area.size.y);
    let wide = w > h * 1.15;
    let small = wide && !matches!(g.screen, Screen::Home | Screen::Ready | Screen::Run);
    let k = if small { h / 756. } else { 1. };
    let mut c = Canvas {
        g,
        layers: vec![],
        hits: vec![],
        scroll: 0.,
        center: w / (2. * k),
        w: if wide && g.screen == Screen::Home {
            (w * 0.4).min(386.)
        } else {
            380.
        },
        h: h / k,
        wide,
    };
    match g.screen {
        Screen::Home => c.home(),
        Screen::Ready | Screen::Run => c.race(),
        _ => c.other(),
    }
    (c, k)
}

pub(super) fn home_scroll_limit(g: &Game) -> f32 {
    layout(g).0.scroll
}

pub fn draw(mut cmd: Commands, mut hud: ResMut<Hud>, g: Res<Game>) {
    #[cfg(all(debug_assertions, not(target_os = "android")))]
    if std::env::var_os("NAVYLET_CARDS").is_some() && std::env::var_os("NAVYLET_CAPTURE").is_some()
    {
        return;
    }
    let (c, k) = layout(&g);
    let scale = g.area.scale * k;
    let origin = if g.area.split.is_some() {
        Vec2::ZERO
    } else {
        g.area.origin
    };
    if hud.pixel != scale || hud.origin != origin {
        for (e, _) in hud.last.drain(..) {
            cmd.entity(e).despawn();
        }
        hud.pixel = scale;
        hud.origin = origin;
    }
    hud.regions = c
        .hits
        .into_iter()
        .map(|(r, a)| (Rect::from_corners(r.min * k, r.max * k), a))
        .collect();
    hud.max_scroll = c.scroll;
    if hud.last.len() > c.layers.len() {
        for (e, _) in hud.last.drain(c.layers.len()..) {
            cmd.entity(e).despawn();
        }
    }
    for (i, l) in c.layers.into_iter().enumerate() {
        if let Some((e, prev)) = hud.last.get(i) {
            if prev == &l {
                continue;
            }
            cmd.entity(*e).despawn();
        }
        let r = l.rect;
        let mut node = Node {
            position_type: PositionType::Absolute,
            left: px(origin.x + r.min.x * scale),
            top: px(origin.y + r.min.y * scale),
            width: px(r.width() * scale),
            height: px(r.height() * scale),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let tr = UiTransform::from_rotation(Rot2::radians(l.angle));
        let z = GlobalZIndex(i as i32);
        let id = match &l.paint {
            Paint::Block(rgb, radius, a) => {
                node.border_radius = BorderRadius::all(px(*radius * scale));
                cmd.spawn((node, tr, z, BackgroundColor(color(*rgb).with_alpha(*a))))
                    .id()
            }
            Paint::Flavour(i) => cmd
                .spawn((node, tr, z, ImageNode::new(hud.flavours[*i].clone())))
                .id(),
            Paint::Image(a) => {
                node.border_radius = BorderRadius::all(px(12. * scale));
                cmd.spawn((node, tr, z, ImageNode::new(hud.images[*a as usize].clone())))
                    .id()
            }
            Paint::Label(text, rgb, size, heading) => {
                let font = if *heading {
                    hud.heavy.clone()
                } else {
                    hud.font.clone()
                };
                cmd.spawn((node, tr, z))
                    .with_children(|p| {
                        p.spawn((
                            Text::new(text),
                            TextFont {
                                font: font.into(),
                                font_size: FontSize::Px((*size * scale).round()),
                                ..default()
                            },
                            TextLayout::no_wrap().with_justify(Justify::Center),
                            TextColor(color(*rgb)),
                        ));
                    })
                    .id()
            }
        };
        if i == hud.last.len() {
            hud.last.push((id, l));
        } else {
            hud.last[i] = (id, l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::control::{advance, parents_held, pointer};
    use super::*;
    use bevy::input::touch::TouchPhase::{Canceled, Ended, Moved, Started};

    mod audit;
    mod carnival;
    mod challenges;
    mod coast;
    mod garden;
    mod light;
    mod park;
    mod reaction;
    mod rescue;
    mod space;
    mod sports;
    mod summer;
    mod tournament;
    mod upgrade;

    fn isolated() -> (Game, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut game = Game::new(
            Store::load(dir.path().to_owned(), 2),
            Updater::desktop(),
            Some(|| {}),
            None,
        );
        game.area.size = Vec2::new(410., 820.);
        (game, dir)
    }
    fn buttons(g: &Game) -> Hud {
        let (c, k) = layout(g);
        Hud {
            font: default(),
            heavy: default(),
            images: vec![],
            flavours: default(),
            regions: c
                .hits
                .into_iter()
                .map(|(r, a)| (Rect::from_corners(r.min * k, r.max * k), a))
                .collect(),
            last: vec![],
            max_scroll: c.scroll,
            pixel: 1.,
            origin: default(),
        }
    }
    fn center(ui: &Hud, act: Act) -> Vec2 {
        ui.regions
            .iter()
            .find_map(|(r, a)| (*a == act).then_some(r.center()))
            .unwrap_or_else(|| panic!("Missing action {act:?}"))
    }
    fn tap(g: &mut Game, act: Act) {
        let ui = buttons(g);
        let p = g.area.origin + center(&ui, act) * g.area.scale;
        pointer(g, &ui, 12, p, Started);
        pointer(g, &ui, 12, p, Ended);
    }
    #[test]
    fn difficulty_selector_does_not_start_a_race() {
        let (mut g, _dir) = isolated();
        for size in [Vec2::new(410., 820.), Vec2::new(790., 416.)] {
            g.area.size = size;
            for d in [Level::Pro, Level::Rookie] {
                tap(&mut g, Act::Level(d));
                assert_eq!(g.screen, Screen::Home);
                assert_eq!(g.store.slot().level, d);
                let (canvas, _) = layout(&g);
                let has = |label: &str| {
                    canvas
                        .layers
                        .iter()
                        .any(|l| matches!(&l.paint, Paint::Label(text, ..) if text == label))
                };
                assert!(has("СЛОЖНОСТЬ") && has("Новичок") && has("Профи"));
                assert!(!has("Старт"));
                assert!(has(if stage() < 3 {
                    "ИГРАТЬ"
                } else {
                    "НАЧАТЬ ТУРНИР"
                }));
            }
            tap(&mut g, Act::Race);
            assert_eq!(g.screen, Screen::Ready);
            assert_eq!(g.session.difficulty, Level::Rookie);
            g.go(Screen::Home);
        }
    }
    #[test]
    fn loading_the_first_frame_keeps_the_start_line_ready() {
        let (mut g, _dir) = isolated();
        tap(&mut g, Act::Race);
        assert_eq!(g.begin_frame(false, 0.8), None);
        assert_eq!((g.screen, g.session.tick), (Screen::Ready, 0));
        assert_eq!(g.begin_frame(true, 0.02), None);
        assert_eq!(g.screen, Screen::Pause);
        tap(&mut g, Act::Resume);
        g.start();
        assert_eq!(g.begin_frame(false, 1. / 30.), Some(1. / 30.));
        assert_eq!(g.screen, Screen::Run);
        assert_eq!(g.begin_frame(false, 0.8), Some(0.));
        assert_eq!(g.screen, Screen::Run);
    }
    #[test]
    fn a_stall_keeps_live_input_and_freezes_the_entire_race_until_the_next_frame() {
        let (mut g, _dir) = isolated();
        tap(&mut g, Act::Race);
        let at = Vec2::new(72., 644.);
        let ui = buttons(&g);
        pointer(&mut g, &ui, 7, at, Started);
        advance(&mut g, 0.1);
        let sample = |g: &Game| {
            (
                g.clock,
                g.elapsed,
                g.session.tick,
                g.session.lava_y(),
                g.session.runners.iter().map(|r| r.s).collect::<Vec<_>>(),
            )
        };
        let before = sample(&g);
        for delay in [0.481, 0.8, 3.2] {
            let dt = g.begin_frame(false, delay).unwrap();
            advance(&mut g, dt);
            assert_eq!(sample(&g), before);
            assert_eq!(g.screen, Screen::Run);
            assert_eq!(g.input.stick.unwrap().id, 7);
        }
        let dt = g.begin_frame(false, 1. / 60.).unwrap();
        advance(&mut g, dt);
        assert_eq!(g.session.tick, before.2 + 1);
        assert!(g.session.runners[0].s > before.4[0]);
        let dt = g.begin_frame(false, 1.2).unwrap();
        pointer(&mut g, &ui, 7, at, Ended);
        advance(&mut g, dt);
        assert!(!g.input.take().held);
        assert_eq!(g.begin_frame(false, 0.45), Some(0.1));
        assert_eq!(g.begin_frame(true, 1.2), None);
        assert_eq!(g.screen, Screen::Pause);
        assert!(g.pause_note.is_some());
        let tick = g.session.tick;
        advance(&mut g, 1.);
        assert_eq!(g.session.tick, tick);
        tap(&mut g, Act::Resume);
        tap(&mut g, Act::Pause);
        assert_eq!(g.pause_note, None);
    }
    #[test]
    fn real_menu_hit_regions_hold_pause_cancel_and_two_fingers() {
        let (mut g, _dir) = isolated();
        tap(&mut g, Act::Race);
        assert_eq!(g.screen, Screen::Ready);
        let ui = buttons(&g);
        pointer(&mut g, &ui, 11, Vec2::new(130., 230.), Started);
        assert_eq!(g.screen, Screen::Ready);
        let point = Vec2::new(72., 644.);
        pointer(&mut g, &ui, 11, point, Started);
        pointer(&mut g, &ui, 13, point + Vec2::X * 88., Started);
        assert_eq!(g.input.stick.unwrap().id, 11);
        advance(&mut g, 1. / 30.);
        assert_eq!(g.session.tick, 2);
        assert!(g.session.runners[0].s > 0.);
        let ui = buttons(&g);
        let at = center(&ui, Act::Pause);
        pointer(&mut g, &ui, 13, at, Started);
        pointer(&mut g, &ui, 13, at, Ended);
        assert_eq!(g.screen, Screen::Pause);
        let before = (g.session.tick, g.session.lava_y());
        advance(&mut g, 30.);
        assert_eq!(before, (g.session.tick, g.session.lava_y()));
        tap(&mut g, Act::Resume);
        assert_eq!(g.screen, Screen::Run);
        assert!(g.input.stick.is_none());
        pointer(&mut g, &ui, 11, point, Started);
        pointer(&mut g, &ui, 11, point, Canceled);
        assert_eq!(g.screen, Screen::Pause);
        assert!(g.input.stick.is_none());
        tap(&mut g, Act::Go(Screen::Abandon));
        tap(&mut g, Act::Back);
        assert_eq!(g.screen, Screen::Pause);
        tap(&mut g, Act::Go(Screen::Abandon));
        tap(&mut g, Act::Go(Screen::Home));
        assert_eq!(g.screen, Screen::Home);
    }
    #[test]
    fn parent_hold_requires_2s_continuously_and_another_confirmation() {
        let (mut g, _dir) = isolated();
        tap(&mut g, Act::Go(Screen::Settings));
        tap(&mut g, Act::Parents);
        assert_eq!(g.screen, Screen::Settings);
        let ui = buttons(&g);
        let button = center(&ui, Act::Parents);
        pointer(&mut g, &ui, 1, button, Started);
        g.clock = 1.999;
        assert!(!parents_held(&g));
        g.clock = 2.;
        assert!(parents_held(&g));
        pointer(&mut g, &ui, 1, button + Vec2::Y * 15., Moved);
        assert!(!parents_held(&g));
        g.act(Act::Parents);
        assert_eq!(g.screen, Screen::Confirm);
        assert!(
            buttons(&g)
                .regions
                .iter()
                .all(|(_, a)| !matches!(a, Act::Update(_)))
        );
        tap(&mut g, Act::Go(Screen::Updates));
        tap(&mut g, Act::Back);
        assert_eq!(g.screen, Screen::Settings);
        assert_eq!(g.store.data.active, 0);
    }
    #[test]
    fn scrolling_never_activates_a_card_and_all_cards_are_reachable() {
        let (mut g, _dir) = isolated();
        let ui = buttons(&g);
        let first = center(&ui, Act::Go(Screen::Select(Arena::LavaRise)));
        pointer(&mut g, &ui, 1, first, Started);
        pointer(&mut g, &ui, 1, first - Vec2::Y * 14., Moved);
        pointer(&mut g, &ui, 1, first, Ended);
        assert_eq!(g.screen, Screen::Home);
        g.scroll = ui.max_scroll;
        let ui = buttons(&g);
        let a = Arena::ALL[count() - 1];
        let last = center(&ui, Act::Go(Screen::Select(a)));
        assert!(last.y < g.area.size.y && last.y > 0.);
        tap(&mut g, Act::Go(Screen::Select(a)));
        tap(&mut g, Act::Train(a, 0));
        assert_eq!(g.session.arena, a);
        assert_eq!(g.session.tick, 0);
    }
    #[test]
    fn training_ghost_is_earned_from_the_same_session_and_persists_after_restart() {
        let (mut g, dir) = isolated();
        g.train(Arena::LavaRise, 0, false);
        g.start();
        for _ in 0..2400 {
            if g.screen != Screen::Run {
                break;
            }
            g.tick(Input {
                held: true,
                ..default()
            });
        }
        assert_eq!(g.session.outcome, Outcome::Completed);
        g.store = Store::load(dir.path().to_owned(), 2);
        g.go(Screen::Select(Arena::LavaRise));
        tap(&mut g, Act::Ghost(Arena::LavaRise));
        assert!(g.ghost.as_ref().unwrap().compatible(&g.session));
        assert_eq!(g.store.slot().cups, 0);
        assert!(g.store.slot().unlocked().stripe);
        g.race();
        assert!(g.ghost.is_none());
    }
    #[test]
    fn old_sound_preferences_upgrade_quietly_and_only_change_in_selected_slot() {
        let (mut g, dir) = isolated();
        std::fs::write(
            dir.path().join("profiles.json"),
            r#"{
            "active":0,"schema":2,"slots":[
                {"sound":true,"vibration":true,"cups":3,"best":{"lava_rise/start/normal":2197}},
                {"sound":false,"vibration":false,"left":true,"cups":5}
            ]
        }"#,
        )
        .unwrap();
        g.store = Store::load(dir.path().to_owned(), 2);
        assert_eq!(g.store.slot().sound_mode(), SoundMode::Finish);
        assert!(g.store.data.slots.iter().all(|p| !p.finish_vibration));
        let second = g.store.data.slots[1].clone();
        assert_eq!(second.sound_mode(), SoundMode::Off);
        assert!(second.left);
        g.go(Screen::Settings);
        for mode in [
            SoundMode::All,
            SoundMode::Off,
            SoundMode::Finish,
            SoundMode::All,
        ] {
            tap(&mut g, Act::Sound(mode));
            g.store = Store::load(dir.path().to_owned(), 2);
            assert_eq!(g.store.slot().sound_mode(), mode);
            assert!(!g.store.slot().finish_vibration);
        }
        tap(&mut g, Act::Toggle(1));
        g.store = Store::load(dir.path().to_owned(), 2);
        assert!(g.store.slot().finish_vibration);
        assert_eq!(g.store.slot().sound_mode(), SoundMode::All);
        assert_eq!(g.store.slot().cups, 3);
        assert_eq!(g.store.slot().best["lava_rise/start/normal"], 2197);
        assert_eq!(g.store.data.slots[1], second);
    }
    #[test]
    fn palette_is_free_persistent_and_independent_for_both_players() {
        let (mut g, dir) = isolated();
        g.go(Screen::Closet);
        assert_eq!(g.store.slot().look.player_color(), 0xffde04);
        for (i, &(rgb, _)) in progress::Look::COLORS.iter().enumerate() {
            tap(&mut g, Act::Color(i as u8));
            g.store = Store::load(dir.path().to_owned(), 2);
            assert_eq!(g.store.slot().look.player_color(), rgb);
            assert_eq!(g.store.slot().cups, 0);
            assert!(!g.store.slot().unlocked().suit);
        }
        let first = g.store.slot().look.clone();
        g.store.data.active = 1;
        assert_eq!(g.store.slot().look.player_color(), 0xffde04);
        tap(&mut g, Act::Color(2));
        g.store = Store::load(dir.path().to_owned(), 2);
        assert_eq!(g.store.data.slots[0].look, first);
        assert_eq!(g.store.slot().look.color_index, 2);
        g.store.edit().look.color_index = 255;
        assert_eq!(g.store.slot().look.player_color(), 0xffde04);
    }
    #[test]
    fn bridge_taps_keep_the_first_contact_and_preview_hides_the_answer() {
        let (mut g, _dir) = isolated();
        let left = Vec2::new(100., 760.);
        let right = Vec2::new(310., 760.);
        g.train(Arena::MemoryBridge, 0, true);
        let ui = buttons(&g);
        let side = g.session.bridge_state().unwrap().directions[0];
        let (correct, wrong) = if side < 0 {
            (left, right)
        } else {
            (right, left)
        };
        pointer(&mut g, &ui, 1, correct, Started);
        pointer(&mut g, &ui, 2, wrong, Started);
        assert_eq!(g.input.next.side, side);
        advance(&mut g, 1. / 60.);
        assert_eq!(g.session.bridge_state().unwrap().chosen, side);
        for _ in 0..45 {
            advance(&mut g, 1. / 60.);
        }
        assert_eq!(g.session.bridge_state().unwrap().passed, 1);
        g.store.edit().level = Level::Pro;
        g.train(Arena::MemoryBridge, 0, true);
        let ui = buttons(&g);
        pointer(&mut g, &ui, 3, left, Started);
        assert_eq!(g.screen, Screen::Run);
        assert!(!g.input.next.tap);
        for _ in 0..83 {
            advance(&mut g, 1. / 60.);
        }
        pointer(&mut g, &ui, 4, right, Started);
        advance(&mut g, 1. / 60.);
        let state = g.session.bridge_state().unwrap();
        assert_eq!(state.phase, rules::BridgePhase::Ready);
        assert_eq!(state.directions, [0, 0]);
        tap(&mut g, Act::Preview);
        advance(&mut g, 1. / 60.);
        assert!(g.session.bridge_state().unwrap().replay);
    }
    #[test]
    fn floor_taps_and_stick_are_separate_and_pause_does_not_choose() {
        let (mut g, _dir) = isolated();
        g.train(Arena::SymbolFloor, 0, false);
        let ui = buttons(&g);
        let target = Vec2::new(313., 340.);
        pointer(&mut g, &ui, 1, target, Started);
        pointer(&mut g, &ui, 2, Vec2::new(112., 418.), Started);
        pointer(&mut g, &ui, 2, Vec2::new(112., 418.), Ended);
        assert_eq!(g.input.next.tile, None);
        pointer(&mut g, &ui, 1, target, Ended);
        advance(&mut g, 1. / 60.);
        assert_eq!(g.session.floor_state().unwrap().selected, Some(8));
        pointer(&mut g, &ui, 3, target, Started);
        pointer(&mut g, &ui, 3, target - Vec2::X * 60., Moved);
        advance(&mut g, 1. / 60.);
        pointer(&mut g, &ui, 3, target, Ended);
        assert_eq!(g.input.next.tile, None);
        assert_eq!(g.session.floor_state().unwrap().selected, None);
        tap(&mut g, Act::Pause);
        assert_eq!(g.screen, Screen::Pause);
        tap(&mut g, Act::Resume);
        pointer(&mut g, &ui, 4, target, Started);
        pointer(&mut g, &ui, 4, target, Canceled);
        assert_eq!(g.screen, Screen::Pause);
        assert_eq!(g.input.next.tile, None);
    }
    #[test]
    fn browsing_records_preserves_both_profiles() {
        let (mut g, _dir) = isolated();
        let before = g.store.data.clone();
        tap(&mut g, Act::Go(Screen::Slots));
        for (level, help) in [
            (Level::Rookie, false),
            (Level::Pro, false),
            (Level::Pro, true),
            (Level::Rookie, true),
        ] {
            tap(&mut g, Act::Go(Screen::Records(level, help)));
            assert_eq!(g.screen, Screen::Records(level, help));
        }
        tap(&mut g, Act::Back);
        assert_eq!(g.screen, Screen::Slots);
        assert_eq!(before, g.store.data);
    }
    #[test]
    fn no_overlapping_actions_on_settings_dual_screen_and_portrait() {
        let (mut g, _dir) = isolated();
        for size in [
            Vec2::new(410., 744.),
            Vec2::new(410., 911.),
            Vec2::new(780., 744.),
            Vec2::new(796., 416.),
        ] {
            g.area.size = size;
            for screen in [
                Screen::Settings,
                Screen::Slots,
                Screen::Records(Level::Rookie, false),
                Screen::Records(Level::Pro, true),
                Screen::Select(Arena::LavaRise),
                Screen::Confirm,
                Screen::Closet,
                Screen::Pause,
                Screen::Quit,
            ] {
                g.go(screen);
                let ui = buttons(&g);
                for (i, (r, a)) in ui.regions.iter().enumerate() {
                    assert!(
                        r.min.min_element() >= 0. && r.max.cmple(size).all(),
                        "{a:?} {r:?} {size:?}"
                    );
                    for (other, b) in &ui.regions[..i] {
                        assert!(
                            r.intersect(*other).is_empty(),
                            "{screen:?} {a:?} {b:?} {size:?}"
                        );
                    }
                }
            }
        }
    }
}
