use super::*;

fn record_time(ticks: u32) -> String {
    let hz = u64::from(rules::HZ);
    let hundredths = (u64::from(ticks) * 100 + hz / 2) / hz;
    format!("{},{:02} с", hundredths / 100, hundredths % 100)
}

impl Canvas<'_> {
    fn record_filter(&mut self, row: Rect, choices: [(&str, Screen); 2]) {
        self.panel(row, DARK, 17.);
        let half = row.width() * 0.5;
        for (i, (name, target)) in choices.into_iter().enumerate() {
            let x = row.min.x + (i as f32 + 0.5) * half;
            let y = row.center().y;
            let selected = self.g.screen == target;
            let action = Act::Go(target);
            let pressed = self
                .g
                .input
                .press
                .is_some_and(|t| t.action == Some(action) && !t.moved);
            let fill = if selected {
                MINT
            } else if pressed {
                NAVY
            } else {
                CARD
            };
            self.panel(rect(x, y, half - 8., row.height() - 8.), fill, 14.);
            if selected {
                let check = x - half * 0.5 + 23.;
                self.bar(rect(check - 4., y + 2., 9., 3.5), NAVY, 0.78);
                self.bar(rect(check + 3., y - 1., 16., 3.5), NAVY, -0.87);
            }
            self.text(
                rect(x + if selected { 9. } else { 0. }, y, half - 49., 39.),
                name,
                19.,
                if selected { NAVY } else { WHITE },
            );
            self.hits.push((rect(x, y, half, row.height()), action));
        }
    }

    fn medal(&mut self, x: f32, y: f32, earned: bool) {
        if !earned {
            self.panel(rect(x, y, 19., 19.), 0x938ac2, 10.);
            self.panel(rect(x, y, 14., 14.), DARK, 7.);
            return;
        }
        for side in [-1., 1.] {
            self.bar(rect(x + side * 4., y - 8., 7., 12.), PINK, side * 0.4);
        }
        self.panel(rect(x, y + 4., 21., 21.), 0xd67900, 11.);
        self.panel(rect(x, y + 2., 21., 21.), GOLD, 11.);
        self.bar(rect(x - 3., y + 3., 6., 2.6), DARK, 0.8);
        self.bar(rect(x + 2., y + 1., 10., 2.6), DARK, -0.89);
    }

    pub(super) fn records(&mut self, level: Level, help: bool, top: f32, bottom: f32, w: f32) {
        let x = self.center;
        let game = self.g;
        let slot = game.store.slot();
        let profile = game.store.data.active;
        let name = if profile == 0 {
            "Молния"
        } else {
            "Комета"
        };
        self.text(rect(x, top - 9., w, 42.), "Мои рекорды", 33., WHITE);
        self.text(
            rect(x - 70., top + 28., w - 140., 28.),
            format!("Профиль {}   •   {name}", profile + 1),
            18.,
            MINT,
        );
        self.trophy(x + 76., top + 29., 0.66, GOLD);
        self.text(
            rect(x + 140., top + 28., 101., 28.),
            format!("Кубки {}", slot.cups),
            17.,
            WHITE,
        );

        self.record_filter(
            rect(x, top + 79., w, 56.),
            [Level::Rookie, Level::Pro].map(|l| (level_name(l), Screen::Records(l, help))),
        );
        self.record_filter(
            rect(x, top + 141., w, 56.),
            [
                ("Без помощи", Screen::Records(level, false)),
                ("С помощью", Screen::Records(level, true)),
            ],
        );

        let scores: Vec<_> = Arena::ALL
            .into_iter()
            .take(count())
            .map(|a| (a, slot.best_ticks(a, level, help)))
            .collect();
        let completed = scores.iter().filter(|(_, score)| score.is_some()).count();
        let right = x + w * 0.5 - 57.;
        let row_space = bottom - 94. - (top + 210.);
        let pitch = (row_space / scores.len() as f32).min(56.);
        let start = top + 210. + (row_space - pitch * scores.len() as f32) * 0.5;
        self.text(
            rect(x - 57., start - 21., w - 114., 30.),
            format!("Пройдено {completed} из {}", scores.len()),
            18.,
            SOFT,
        );
        self.text(rect(right, start - 21., 110., 30.), "Рекорд", 17., SOFT);
        for (i, (arena, score)) in scores.into_iter().enumerate() {
            let y = start + (i as f32 + 0.5) * pitch;
            self.panel(
                rect(x, y, w, pitch - 3.),
                if i % 2 == 0 { CARD } else { 0x251c50 },
                10.,
            );
            self.medal(x - w * 0.5 + 23., y, score.is_some());
            self.text(
                rect(x - 35., y, w - 162., pitch - 4.),
                arena.title(),
                18.,
                WHITE,
            );
            if let Some(ticks) = score {
                self.text(
                    rect(right, y, 106., pitch - 4.),
                    record_time(ticks),
                    19.,
                    GOLD,
                );
            } else {
                self.bar(rect(right, y, 15., 2.5), SOFT, 0.);
            }
        }

        // Wardrobe unlocks belong to the profile across all four filters.
        let gear = slot.unlocked();
        let available = if stage() < 3 { 1 } else { 4 };
        let unlocked = [gear.stripe, gear.suit, gear.trail, gear.visor]
            .into_iter()
            .take(available)
            .filter(|&item| item)
            .count();
        let y = bottom - 65.;
        self.text(
            rect(x - 67., y, w - 134., 30.),
            format!("Награды профиля  {unlocked} из {available}"),
            17.,
            WHITE,
        );
        let segment = 118. / available as f32;
        for i in 0..available {
            let cx = x + w * 0.5 - 124. + (i as f32 + 0.5) * segment;
            self.panel(
                rect(cx, y, segment - 4., 9.),
                if i < unlocked { GOLD } else { 0x8075b0 },
                4.,
            );
        }
        self.action(bottom, "Назад", Act::Back, CARD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_use_the_game_tick_rate_and_round_only_for_display() {
        assert_eq!(record_time(1), "0,02 с");
        assert_eq!(record_time(60), "1,00 с");
        assert_eq!(record_time(2197), "36,62 с");
    }

    #[test]
    fn only_the_selected_category_contributes_to_times_and_medals() {
        let dir = tempfile::tempdir().unwrap();
        let mut game = Game::new(
            Store::load(dir.path().to_owned(), 2),
            Updater::desktop(),
            None,
            None,
        );
        game.area.size = Vec2::new(410., 744.);
        game.store
            .edit()
            .best
            .insert("lava_rise/pro/help".into(), 2197);
        let before = game.store.data.clone();
        for level in [Level::Rookie, Level::Pro] {
            for help in [false, true] {
                game.screen = Screen::Records(level, help);
                let (canvas, _) = layout(&game);
                let has = |label: &str| {
                    canvas
                        .layers
                        .iter()
                        .any(|layer| matches!(&layer.paint, Paint::Label(s, ..) if s == label))
                };
                let passed = level == Level::Pro && help;
                assert_eq!(has("36,62 с"), passed);
                assert!(has(&format!(
                    "Пройдено {} из {}",
                    usize::from(passed),
                    count()
                )));
                for (i, arena) in Arena::ALL.into_iter().enumerate() {
                    assert_eq!(has(arena.title()), i < count());
                }
            }
        }
        assert_eq!(game.store.data, before);
    }
}
