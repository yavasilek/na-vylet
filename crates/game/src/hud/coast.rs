use super::*;

const GOOD: u32 = 0x49f6a4;
const RETRY: u32 = 0xffacc3;

impl Canvas<'_> {
    pub(super) fn prompt(&mut self, main: &str, detail: &str, color: u32, progress: Option<f32>) {
        let (x, y, w, h) = if self.wide {
            (self.g.area.size.x - 101., self.h * 0.5 + 36., 184., 148.)
        } else {
            (self.center, self.h - 65., 352., 103.)
        };
        self.panel(rect(x, y, w, h), DARK, 20.);
        let dy = if self.wide { 29. } else { 21. };
        self.text(rect(x, y - dy, w - 18., dy * 2.), main, 23., color);
        self.text(rect(x, y + dy - 3., w - 14., dy * 2.), detail, 18., WHITE);
        if let Some(fraction) = progress {
            let len = w - 42.;
            self.panel(rect(x, y + h * 0.5 - 12., len, 6.), CARD, 3.);
            self.panel(
                rect(
                    x - len * 0.5 * (1. - fraction),
                    y + h * 0.5 - 12.,
                    len * fraction,
                    6.,
                ),
                color,
                3.,
            );
        }
    }

    pub(super) fn treasure(&mut self, s: rules::TreasureState) {
        self.score("Сундуки", s.collected, s.total, MINT);
        self.opponent(s.total);
        let (main, sub, color) = match s.feedback {
            1 => ("Есть клад!", "Поднимаем", GOOD),
            -1 if s.blocked => ("Медуза!", "Дай ей уплыть", RETRY),
            -1 => ("Мимо!", "Попробуй ещё", RETRY),
            _ if !s.can_aim => ("Магнит в пути", "Ищем сундук", MINT),
            _ if s.blocked => ("Подожди", "Медуза на пути", RETRY),
            _ if s.on_target && s.holding => ("Отпусти!", "Цель на линии", GOOD),
            _ if self.g.screen == Screen::Ready && s.jelly.is_some() => (
                "Веди лодку",
                if self.wide {
                    "Мимо медузы"
                } else {
                    "Отпусти, когда путь свободен"
                },
                GOLD,
            ),
            _ if self.g.screen == Screen::Ready && s.drift != 0. && !self.wide => {
                ("Веди лодку пальцем", "Совмести пунктир с сундуком", GOLD)
            }
            _ if s.drift != 0. && self.wide => ("Есть течение", "Следи за линией", GOLD),
            _ if s.drift != 0. => ("Учти течение", "Веди пунктир к сундуку", GOLD),
            _ if self.wide => ("Веди лодку", "Отпусти над целью", GOLD),
            _ => ("Веди лодку пальцем", "Отпусти над сундуком", GOLD),
        };
        self.prompt(main, sub, color, None);
    }

    pub(super) fn pairs(&mut self, s: rules::PairsState, ready: bool) {
        self.score("Пары", s.found, s.total, MINT);
        self.opponent(s.total);
        self.board_cursor(s.size);
        let (main, sub, color) = match s.feedback {
            _ if ready => (
                "Начать",
                if self.wide {
                    "Найди пары"
                } else {
                    "Найди одинаковые картинки"
                },
                GOLD,
            ),
            _ if s.preview => ("Запоминай!", "Где какая карта?", GOLD),
            1 => ("Есть пара!", "Отлично!", GOOD),
            -1 => ("Разные", "Запомни их места", RETRY),
            _ if s.advice.is_some() => ("Вижу пару", "Следуй рамке", GOLD),
            _ if s.first.is_some() => ("Найди пару", "Где такая же?", MINT),
            _ => ("Открой карту", "Выбери любую", GOLD),
        };
        self.prompt(
            main,
            sub,
            color,
            (s.preview && !ready).then_some(s.remaining as f32 / 96.),
        );
    }
}
