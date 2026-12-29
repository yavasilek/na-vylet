use super::*;

impl Canvas<'_> {
    pub(super) fn golf(&mut self, s: rules::GolfState, ready: bool) {
        self.score("Лунки", s.completed, s.total, MINT);
        self.opponent(s.total);
        let shots = format!("Удары  {}", s.shots);
        let (main, sub, color) = if s.feedback > 0 && !s.can_shoot {
            ("В лунке!", shots.as_str(), MINT)
        } else if s.moving {
            ("Мяч катится", shots.as_str(), MINT)
        } else if crate::control::golf_aim(self.g).is_some() {
            (
                "Прицел",
                if self.g.input.stick.is_some() {
                    "Отпусти палец"
                } else {
                    "Нажми пробел"
                },
                MINT,
            )
        } else if self.g.input.stick.is_some() {
            ("За полем", "Удар отменён", GOLD)
        } else if self.g.session.assistance {
            ("По пунктиру", "Коснись метки", GOLD)
        } else if ready && self.wide {
            ("Мяч в лунку!", "Коснись цели", GOLD)
        } else if ready {
            ("Попади в лунку!", "Коснись цели или веди палец", GOLD)
        } else {
            (
                if s.wall_count > 0 {
                    "Обойди борт"
                } else {
                    "Целься в лунку"
                },
                shots.as_str(),
                GOLD,
            )
        };
        self.prompt(main, sub, color, None);
    }

    pub(super) fn traffic(&mut self, s: rules::TrafficState, ready: bool) {
        self.score("Уехали", s.cleared, s.total, MINT);
        self.opponent(s.total);
        if let Some(i) = self.g.input.cursor {
            let view = floor::View::circuit(self.g.area, s.size);
            let at = view.car(i);
            let size = (view.car(1).x - view.car(0).x) * 0.94;
            for d in [-0.5, 0.5] {
                self.panel(rect(at.x + d * size, at.y, 4., size), WHITE, 2.);
                self.panel(rect(at.x, at.y + d * size, size, 4.), WHITE, 2.);
            }
        }
        let (main, sub, color) = if s.feedback < 0 {
            ("Путь занят", "Выбери другую", GOLD)
        } else if s.leaving.is_some() {
            ("Поехали!", "Путь свободен", MINT)
        } else if self.g.session.assistance {
            ("Путь свободен", "Жми на метку", MINT)
        } else if self.wide {
            ("Кто выедет?", "Смотри по стрелке", GOLD)
        } else if ready {
            (
                "Кто может выехать?",
                "Нажми на машинку со свободным путём",
                GOLD,
            )
        } else {
            ("Освободи парковку", "Машинки едут по стрелкам", GOLD)
        };
        self.prompt(main, sub, color, None);
    }
}
