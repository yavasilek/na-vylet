//! Прогоняет управление игрока и всех ботов общей симуляцией, без рендера.
use rules::{Difficulty, HZ, Input, PLAYER, RoundOutcome, Session};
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
    fn input(self, s: &Session) -> Input {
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
fn main() {
    println!("# Баланс первой лавы\n");
    println!(
        "Команда из корня проекта — `cargo run --locked -p rules --example balance`. На каждый режим взяты начальные значения 0–99. На старте 12 участников. В каждой строке 100 попыток, поэтому число случаев равно проценту.\n"
    );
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
            for seed in 0..100 {
                let mut s = Session::tournament(difficulty, seed, false);
                while s.outcome == RoundOutcome::Running {
                    s.step(controller.input(&s));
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
    println!(
        "\nНа уровне «Новичок» эталонный контроллер удерживает палец. На «Профи» он даёт полный ход и ведёт по оси прохода. В неточном сценарии каждые 8 секунд игрок останавливается на 0–144 тика, длительность зависит от начального значения. На уровне «Новичок» он меняет боковую поправку между крайними положениями каждые 3 секунды. На «Профи» выбирает смещение с запозданием на 3,7 м."
    );
    println!(
        "\nВремя игрока фиксируется до ускоренного расчёта остальных участников. Прочерк означает отсутствие наблюдений. Эти данные характеризуют программные контроллеры. Для оценки сложности и удобства управления нужны игровые сеансы с людьми на телефоне."
    );
}
