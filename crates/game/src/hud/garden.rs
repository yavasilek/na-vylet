use super::*;

impl Canvas<'_> {
    pub(super) fn trail(&mut self, s: rules::TrailState, ready: bool) {
        self.score("Цветы", s.count, s.total, MINT);
        self.opponent(s.total);
        self.board_cursor(s.size);
        let undo = s.target.is_some_and(|i| s.path[..s.count].contains(&i));
        let (main, sub, tint) = if self.g.session.assistance && undo {
            (
                "Вернись",
                if self.wide {
                    "К метке"
                } else {
                    "Нажми на отмеченный цветок"
                },
                GOLD,
            )
        } else if self.g.session.assistance {
            (
                "За меткой!",
                if self.wide {
                    "Веди пчёлку"
                } else {
                    "Веди пчёлку к подсветке"
                },
                MINT,
            )
        } else if ready {
            if self.wide {
                ("Веди пчёлку", "По клеткам", GOLD)
            } else {
                ("Заполни полянку", "Веди пчёлку по соседним клеткам", GOLD)
            }
        } else if s.feedback < 0 {
            (
                "Путь закрыт",
                if self.wide {
                    "Обойди преграду"
                } else {
                    "Попробуй с другой стороны"
                },
                GOLD,
            )
        } else if s.count + 1 == s.total {
            ("Ещё цветок!", "Осталась одна клетка", MINT)
        } else if self.wide {
            ("Застрял?", "Назад по цветам", GOLD)
        } else {
            ("Веди пчёлку", "Коснись цветка для возврата", MINT)
        };
        self.prompt(main, sub, tint, None);
    }

    pub(super) fn fruit(&mut self, s: rules::FruitState, ready: bool) {
        self.score("Фрукты", s.collected, s.total, MINT);
        self.opponent(s.total);
        let cones = self.g.session.variant == 2;
        if ready {
            let (x, y, w) = if self.wide {
                (self.g.area.size.x - 101., self.h * 0.5 + 36., 184.)
            } else {
                (self.center, self.h - 81., 352.)
            };
            self.panel(rect(x, y, w, 134.), DARK, 20.);
            let hint = if cones {
                if self.wide {
                    "Без шишек!"
                } else {
                    "Собери фрукты, пропусти шишки"
                }
            } else if self.wide {
                "Лови фрукты"
            } else {
                "Проведи пальцем по фруктам"
            };
            self.text(rect(x, y - 34., w - 10., 43.), hint, 18., WHITE);
            self.button(rect(x, y + 24., w - 24., 62.), "Начать", Act::Jump, GOLD);
            return;
        }
        let combo = format!("За раз  ×{}", s.combo);
        let (main, tint) = match s.feedback {
            n if n < 0 => ("Ещё раз!", GOLD),
            n if n > 0 && s.combo > 1 => (combo.as_str(), MINT),
            n if n > 0 => ("Поймано!", MINT),
            _ => ("Лови фрукты", GOLD),
        };
        let sub = if cones {
            if self.wide {
                "Без шишек"
            } else {
                "Не задевай шишки"
            }
        } else if self.wide {
            "Веди пальцем"
        } else {
            "Коснись или проведи пальцем"
        };
        self.prompt(main, sub, tint, None);
    }
}
