//! Прогоняет управление игрока и всех ботов общей симуляцией, без рендера.
use rules::{ArenaId, Difficulty, HZ, Input, PLAYER, RoundOutcome, Session};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Controller {
    Ideal,
    Delayed,
    Idle,
}
impl Controller {
    fn name(self) -> &'static str {
        match self {
            Self::Ideal => "Эталон",
            Self::Delayed => "Неточно",
            Self::Idle => "Без ввода",
        }
    }
    fn input(self, s: &Session, braking: &mut bool, known: &mut [Option<u8>; 25]) -> Input {
        if matches!(self, Self::Idle) {
            return Input::default();
        }
        let imperfect = matches!(self, Self::Delayed);
        if let Some(board) = s.beacon_state() {
            let delay = if imperfect { 95 } else { 34 };
            let tile = if !s.tick.is_multiple_of(delay) {
                None
            } else if imperfect && (s.seed + u64::from(s.tick / delay)).is_multiple_of(4) {
                (0..(board.size * board.size) as u8)
                    .find(|i| board.can_turn(*i) && Some(*i) != board.target)
            } else {
                board.target
            };
            return Input {
                tile,
                ..Input::default()
            };
        }
        if let Some(field) = s.crystal_state() {
            let delay = if imperfect { 27 } else { 6 };
            let tile = s.tick.is_multiple_of(delay).then(|| {
                if imperfect {
                    ((field.ball[0] + 4.) * 12.5).round().clamp(0., 100.) as u8
                } else {
                    field.target
                }
            });
            return Input {
                tile,
                ..Input::default()
            };
        }
        if let Some(trail) = s.trail_state() {
            let interval = if imperfect { 30 } else { 14 };
            if s.tick.is_multiple_of(interval) {
                let mut tile = trail.target;
                if imperfect
                    && trail.count > 1
                    && (s.seed + u64::from(s.tick / interval)).is_multiple_of(7)
                {
                    tile = Some(trail.path[trail.count - 2]);
                }
                return Input {
                    tile,
                    ..Input::default()
                };
            }
            return Input::default();
        }
        if let Some(orchard) = s.fruit_state() {
            let interval = if imperfect { 44 } else { 28 };
            let mask = orchard.ripe_mask();
            if mask != 0 && s.tick.is_multiple_of(interval) {
                let tile = if !imperfect {
                    0x80 | mask
                } else if (s.seed + u64::from(s.tick / interval)).is_multiple_of(5)
                    && orchard.fruits[3].is_some_and(|f| !f.picked)
                {
                    3
                } else {
                    mask.trailing_zeros() as u8
                };
                return Input {
                    tile: Some(tile),
                    ..Input::default()
                };
            }
            return Input::default();
        }
        if let Some(golf) = s.golf_state() {
            let interval = if imperfect { 63 } else { 22 };
            if s.tick.is_multiple_of(interval)
                && let Some([mut x, forward]) = golf.target
            {
                if imperfect && (s.seed + golf.shots as u64).is_multiple_of(4) {
                    x += 0.92;
                }
                return Input {
                    tap: true,
                    x,
                    forward,
                    ..Input::default()
                };
            }
            return Input::default();
        }
        if let Some(traffic) = s.traffic_state() {
            let interval = if imperfect { 44 } else { 22 };
            if traffic.ready && s.tick.is_multiple_of(interval) {
                let mut tile = traffic.target;
                if imperfect && (s.seed + u64::from(s.tick / interval)).is_multiple_of(5) {
                    tile = (0..25)
                        .find(|&i| traffic.cars[i as usize].is_some() && !traffic.can_exit(i))
                        .or(tile);
                }
                return Input {
                    tile,
                    ..Input::default()
                };
            }
            return Input::default();
        }
        if let Some(b) = s.boat_state() {
            let interval = if imperfect { 65 } else { 12 };
            if b.flying && s.tick.is_multiple_of(interval) {
                return Input {
                    tile: Some((b.bunny * 100.).round() as u8),
                    ..Input::default()
                };
            }
            return Input::default();
        }
        if let Some(c) = s.cream_state() {
            let interval = if imperfect { 45 } else { 21 };
            if c.can_scoop && s.tick.is_multiple_of(interval) {
                let wrong = imperfect && (s.seed + u64::from(s.tick / interval)).is_multiple_of(6);
                let flavour = (c.order[c.scoops] + u8::from(wrong)) % 4;
                return Input {
                    tile: Some(flavour),
                    ..Input::default()
                };
            }
            return Input::default();
        }
        if let Some(f) = s.fire_state() {
            let pause = imperfect && s.tick % 80 < 34;
            return Input {
                tile: f.target,
                held: !pause,
                ..Input::default()
            };
        }
        if let Some(p) = s.penguin_state() {
            if !p.ready || !s.tick.is_multiple_of(if imperfect { 77 } else { 17 }) {
                return Input::default();
            }
            let mut tile = p.next_slide();
            if imperfect
                && (s.seed + p.moves as u64).is_multiple_of(6)
                && let Some(other) = (0..4).find(|&dir| Some(dir) != tile && p.can_slide(dir))
            {
                tile = Some(other);
            }
            return Input {
                tile,
                ..Input::default()
            };
        }
        if let Some(t) = s.treasure_state() {
            let miss = imperfect && (s.seed + (t.collected + t.missed) as u64).is_multiple_of(5);
            let x = if miss { -t.target.signum() } else { t.target };
            return Input {
                x,
                tap: t.can_aim
                    && !t.blocked
                    && s.tick.is_multiple_of(if imperfect { 51 } else { 23 }),
                ..Input::default()
            };
        }
        if let Some(p) = s.pairs_state() {
            for (k, face) in known.iter_mut().zip(p.cards) {
                if face.is_some() {
                    *k = face;
                }
            }
            if !p.ready || !s.tick.is_multiple_of(if imperfect { 39 } else { 18 }) {
                return Input::default();
            }
            if imperfect && p.first.is_none() && (s.seed + p.turns as u64).is_multiple_of(4) {
                known.fill(None);
            }
            return Input {
                tile: p.next_pick(known),
                ..Input::default()
            };
        }
        if let Some(l) = s.lander_state() {
            if !imperfect || s.tick.is_multiple_of(12) {
                *braking = l.brake;
            }
            return Input {
                held: *braking,
                ..Input::default()
            };
        }
        if let Some(c) = s.circuit_state() {
            if !s.tick.is_multiple_of(if imperfect { 47 } else { 19 }) {
                return Input::default();
            }
            let mut tile = c.next_turn();
            if imperfect && (s.seed + c.turns as u64).is_multiple_of(6) {
                tile = tile.map(|i| (i + 1) % (c.size * c.size) as u8);
            }
            return Input {
                tile,
                ..Input::default()
            };
        }
        if let Some(t) = s.tower_state() {
            let n = (t.placed + t.missed) as u64;
            let late = (s.seed + 3 * n).is_multiple_of(7);
            return Input {
                tap: t.can_drop
                    && if imperfect {
                        s.tick.is_multiple_of(14) && (late || t.aligned)
                    } else {
                        t.perfect
                    },
                ..Input::default()
            };
        }
        if let Some(b) = s.balloon_state() {
            let n = (b.popped + b.missed) as u64;
            let target = b
                .symbols
                .iter()
                .position(|&symbol| symbol == b.target)
                .unwrap();
            let wrong = imperfect && (s.seed + 3 * n).is_multiple_of(5);
            let index = (target + usize::from(wrong)) % 3;
            return Input {
                tile: (b.can_pop && (!imperfect || s.tick.is_multiple_of(82)))
                    .then_some(index as u8),
                ..Input::default()
            };
        }
        if let Some(ski) = s.slalom_state() {
            let leg = (ski.passed + ski.missed) as u64;
            let error = if imperfect {
                ((s.seed * 71 + leg * 47) % 65) as f32 * 0.01 - 0.32
            } else {
                0.
            };
            return Input {
                held: true,
                x: (ski.target + error).clamp(-1., 1.),
                ..Input::default()
            };
        }
        if let Some(k) = s.keeper_state() {
            let shot = (k.saves + k.missed) as u64;
            let lapse = imperfect && (s.seed + shot * 3).is_multiple_of(10);
            return Input {
                tap: k.can_move
                    && k.target.is_some()
                    && k.choice.is_none()
                    && !lapse
                    && (!imperfect || k.eta <= 1.),
                side: k.target.unwrap_or_default(),
                ..Input::default()
            };
        }
        let mut input = Input {
            held: true,
            forward: 1.,
            ..Input::default()
        };
        let r = &s.runners[0];
        let delay = match self {
            Self::Idle => return Input::default(),
            Self::Ideal => 0.,
            Self::Delayed => {
                // The controller never reads bot positions or qualification state.
                let period = s.tick % 480;
                let lapse = ((s.seed * 37 + 13) % 145) as u32;
                if period >= 180 && period < 180 + lapse {
                    return Input::default();
                }
                3.7
            }
        };
        if s.difficulty == Difficulty::Pro {
            let target = s.safe_d((r.s + 2.6 / HZ as f32 - delay).max(0.));
            input.x = ((target - r.d) * HZ as f32 / 3.).clamp(-1., 1.);
        } else if delay != 0. {
            input.x = if (s.tick / 180).is_multiple_of(2) {
                1.
            } else {
                -1.
            };
        }
        input
    }
}
fn median(mut values: Vec<u32>) -> String {
    if values.is_empty() {
        return "—".to_owned();
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    let half = (values[(values.len() - 1) / 2] + values[mid]) as f64 * 0.5;
    format!("{:.2}", half / HZ as f64).replace('.', ",")
}
fn simulate(arena: ArenaId) {
    println!("\n## {}\n", arena.title());
    let shuffle = arena != ArenaId::LavaRise;
    let seeds: Vec<_> = (0..)
        .filter(|&seed| {
            !shuffle || Session::tournament(Difficulty::Rookie, seed, true).arena == arena
        })
        .take(100)
        .collect();
    println!(
        "| Сложность | Ввод | Пройдено | Медиана до исхода, с | Медиана финиша, с | Места 1–8 | Причины вылета |"
    );
    println!("|---|---|---:|---:|---:|---|---|");
    for (difficulty, name) in [(Difficulty::Rookie, "Новичок"), (Difficulty::Pro, "Профи")]
    {
        for controller in [Controller::Ideal, Controller::Delayed, Controller::Idle] {
            let mut times = Vec::new();
            let mut finishes = Vec::new();
            let mut positions = [0; 8];
            let mut losses = BTreeMap::new();
            for &seed in &seeds {
                let mut s = Session::tournament(difficulty, seed, shuffle);
                assert_eq!(s.arena, arena);
                let mut braking = false;
                let mut known = [None; 25];
                while s.outcome == RoundOutcome::Running {
                    s.step(controller.input(&s, &mut braking, &mut known));
                }
                let r = &s.runners[0];
                times.push(r.finish_tick.or(r.out_tick).unwrap());
                if let Some(place) = s.qualified.iter().position(|&id| id == PLAYER) {
                    positions[place] += 1;
                    finishes.push(r.finish_tick.unwrap());
                } else {
                    *losses.entry(r.lost.unwrap().title()).or_insert(0) += 1;
                }
            }
            let causes = if losses.is_empty() {
                "—".into()
            } else {
                losses
                    .into_iter()
                    .map(|(name, n)| format!("{name} — {n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            println!(
                "| {name} | {} | {} | {} | {} | {} | {} |",
                controller.name(),
                finishes.len(),
                median(times),
                median(finishes),
                positions.map(|n| n.to_string()).join(" / "),
                causes
            );
        }
    }
}
fn main() {
    println!("# Баланс отборочных раундов");
    println!(
        "\nКоманда из корня проекта — `cargo run --locked -p rules --example balance`. Для лавы взяты начальные значения 0–99. Для каждой следующей арены взяты первые 100 начальных значений от нуля, при которых случайный турнир начинается на этой арене. На старте 12 участников. Каждая строка содержит 100 попыток, поэтому число случаев равно проценту."
    );
    simulate(ArenaId::LavaRise);
    println!(
        "\nНа уровне «Новичок» эталонный контроллер удерживает палец. На «Профи» он даёт полный ход и ведёт по оси прохода. В неточном сценарии каждые 8 секунд игрок останавливается на 0–144 тика, длительность зависит от начального значения. На уровне «Новичок» он меняет боковую поправку между крайними положениями каждые 3 секунды. На «Профи» выбирает смещение с запозданием на 3,7 м."
    );
    simulate(ArenaId::IceSlalom);
    println!(
        "\nЭталон направляется точно в центр следующих ворот. Неточный контроллер смещает цель на величину от −0,32 до +0,32 половины ширины шкалы. Для каждой пары отклонение зависит от номера ворот и начального значения."
    );
    simulate(ArenaId::GoalKeeper);
    println!(
        "\nЭталон выбирает правильную сторону в первый доступный момент. Неточный контроллер реагирует за секунду до контакта и пропускает один из десяти ударов с начальным сдвигом, зависящим от номера попытки."
    );
    simulate(ArenaId::TowerStack);
    println!(
        "\nЭталон сбрасывает блок при точном совмещении. Неточный контроллер проверяет допустимое перекрытие раз в 14 тиков и на одной из семи попыток бросает груз при первой возможности."
    );
    simulate(ArenaId::BalloonPop);
    println!(
        "\nЭталон сразу нажимает на шар с нужным знаком. Неточный контроллер выбирает раз в 82 тика и в одном случае из пяти нажимает соседний шар."
    );
    simulate(ArenaId::MoonLanding);
    println!(
        "\nЭталон меняет тягу сразу по сигналу. Неточный контроллер проверяет сигнал каждые 12 тиков и удерживает решение между проверками."
    );
    simulate(ArenaId::PowerGrid);
    println!(
        "\nОба контроллера ищут маршрут только по форме трубок и положению контактов. Эталон поворачивает плитку раз в 19 тиков. Неточный контроллер делает ход раз в 47 тиков и раз в шесть ходов выбирает соседнюю по номеру плитку."
    );
    simulate(ArenaId::SeaTreasure);
    println!(
        "\nЭталон проверяет линию спуска раз в 23 тика. Неточный контроллер делает это раз в 51 тик и на каждой пятой попытке выбирает противоположную сторону."
    );
    simulate(ArenaId::FindPairs);
    println!(
        "\nКонтроллеры запоминают только открытые картинки. Эталон выбирает карту каждые 18 тиков. Неточный контроллер выбирает каждые 39 тиков и забывает предыдущие картинки раз в четыре попытки."
    );
    simulate(ArenaId::FireCrew);
    println!(
        "\nЭталон удерживает струю на горящем окне и сразу переносит её на следующее. Неточный контроллер отпускает палец на 34 тика из каждых 80."
    );
    simulate(ArenaId::IcePenguin);
    println!(
        "\nЭталон ищет маршрут по расположению льда, рыбок и домика каждые 17 тиков. Неточный контроллер решает раз в 77 тиков и на каждом шестом ходу по возможности выбирает другую сторону."
    );
    simulate(ArenaId::RescueBoat);
    println!(
        "\nОба контроллера направляют катер к видимому положению зайчонка. Эталон обновляет курс раз в 12 тиков, неточный контроллер раз в 65 тиков. Будущее место посадки контроллерам неизвестно."
    );
    simulate(ArenaId::IceCream);
    println!(
        "\nЭталон выбирает следующий вкус снизу вверх по образцу раз в 21 тик. Неточный контроллер выбирает раз в 45 тиков и каждый шестой раз нажимает на соседний вкус. Начальный сдвиг зависит от номера попытки."
    );
    simulate(ArenaId::MiniGolf);
    println!(
        "\nЭталон каждые 22 тика проверяет, остановился ли мяч, и целится по видимой геометрии поля. Неточный контроллер проверяет каждые 63 тика и каждый четвёртый удар смещает вправо на 0,92 м."
    );
    simulate(ArenaId::TrafficJam);
    println!(
        "\nЭталон выбирает машину со свободным выездом каждые 22 тика. Неточный контроллер действует каждые 44 тика и при каждом пятом выборе по возможности нажимает на заблокированную машину."
    );
    simulate(ArenaId::FlowerTrail);
    println!(
        "\nЭталон продолжает тропу по видимому расположению камней и цветов раз в 14 тиков. Неточный контроллер делает ход раз в 30 тиков и каждый седьмой ход по возможности отступает на одну клетку."
    );
    simulate(ArenaId::FruitRush);
    println!(
        "\nЭталон проводит пальцем через все видимые спелые плоды каждые 28 тиков. Неточный контроллер выбирает один плод каждые 44 тика и на каждой пятой попытке при наличии шишки задевает её."
    );
    simulate(ArenaId::LightBeam);
    println!(
        "\nЭталон поворачивает зеркало по подсказке каждые 34 тика. Неточный контроллер тратит 95 тиков на ход и каждую четвёртую попытку по возможности выбирает другое зеркало."
    );
    simulate(ArenaId::CrystalBounce);
    println!(
        "\nЭталон целится в точку перехвата каждые 6 тиков. Неточный контроллер следует за текущим положением мяча раз в 27 тиков."
    );
    println!(
        "\nВремя игрока фиксируется до ускоренного расчёта остальных участников. Прочерк означает отсутствие наблюдений. Эти данные характеризуют программные контроллеры. Для оценки сложности и удобства управления нужны игровые сеансы с людьми на телефоне."
    );
}
