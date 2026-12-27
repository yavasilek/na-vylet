use super::*;

const GREEN: u32 = 0x49f6a4;

impl Canvas<'_> {
    pub(super) fn fire(&mut self, s: rules::FireState, ready: bool) {
        self.score("Потушено", s.extinguished, s.total, MINT);
        self.opponent(s.total);
        if let Some(i) = self.g.input.cursor {
            let view = floor::View::treasure(self.g.area);
            let at = view.project(s.positions[i]);
            let width = (view.project(s.positions[1]).x - view.project(s.positions[0]).x) * 0.86;
            let height = width * 0.82;
            for d in [-0.5, 0.5] {
                self.panel(rect(at.x + d * width, at.y, 4., height), WHITE, 2.);
                self.panel(rect(at.x, at.y + d * height, width, 4.), WHITE, 2.);
            }
        }
        let wave = format!("Волна  {} из {}", s.wave, s.waves);
        if let Some(i) = s.aim.filter(|i| s.burning[*i as usize]) {
            self.prompt("Держи!", &wave, MINT, Some(s.progress[i as usize]));
        } else if s.feedback > 0 || !s.can_spray {
            let detail = if s.can_spray {
                "Веди к огню"
            } else {
                "Смотри на окна"
            };
            self.prompt("Потушено!", detail, GREEN, None);
        } else if ready {
            let (main, sub) = if self.wide {
                ("Зажми огонь", "Веди к огню")
            } else {
                ("Зажми огонь в окне", "Веди струю от окна к окну")
            };
            self.prompt(main, sub, GOLD, None);
        } else {
            self.prompt(
                if self.wide {
                    "Туши огонь"
                } else {
                    "Держи палец на огне"
                },
                &wave,
                GOLD,
                None,
            );
        }
    }

    pub(super) fn penguin(&mut self, s: rules::PenguinState, ready: bool) {
        self.score("Рыбки", s.collected, s.total, MINT);
        self.opponent(s.total);
        let finish = s.collected == s.total;
        let moves = format!("Ходы  {}", s.moves);
        let (main, sub, color) = if let Some(dir) = s.advice {
            let next = ["Вверх", "Вправо", "Вниз", "Влево"][dir as usize];
            (
                next,
                if ready {
                    "Проведи пальцем"
                } else if finish {
                    "Пора домой!"
                } else {
                    "За рыбкой!"
                },
                GOLD,
            )
        } else if ready {
            if self.wide {
                ("Собери рыбок", "Проведи пальцем", GOLD)
            } else {
                ("Собери рыбок и домой!", "Проведи пальцем по льду", GOLD)
            }
        } else if finish {
            (
                "Пора домой!",
                if self.wide {
                    "К флажку"
                } else {
                    "Остановись у флажка"
                },
                GREEN,
            )
        } else if s.feedback < 0 {
            ("Нужны рыбки", "Вернись за ними", GOLD)
        } else if s.feedback > 0 {
            ("Есть рыбка!", moves.as_str(), GREEN)
        } else if s.sliding {
            ("Скользим!", moves.as_str(), MINT)
        } else {
            (
                if self.wide {
                    "За рыбкой!"
                } else {
                    "Скользи до упора"
                },
                moves.as_str(),
                GOLD,
            )
        };
        self.prompt(main, sub, color, None);
    }
}
