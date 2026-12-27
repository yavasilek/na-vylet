use super::*;

const MEDAL_EDGE: u32 = 0xd67900;

fn record_time(ticks: u32) -> String {
    let hz = u64::from(rules::HZ);
    let hundredths = (u64::from(ticks) * 100 + hz / 2) / hz;
    format!("{},{:02} с", hundredths / 100, hundredths % 100)
}

impl Canvas<'_> {
    fn record_filter(&mut self, row: Rect, choices: [(&str, Screen); 2]) {
        let k = row.width() / self.w;
        self.panel(row, DARK, 17. * k);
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
            self.panel(
                rect(x, y, half - 8. * k, row.height() - 8. * k),
                fill,
                14. * k,
            );
            if selected {
                let check = x - half * 0.5 + 23. * k;
                self.bar(
                    rect(check - 4. * k, y + 2. * k, 9. * k, 3.5 * k),
                    NAVY,
                    0.78,
                );
                self.bar(rect(check + 3. * k, y - k, 16. * k, 3.5 * k), NAVY, -0.87);
            }
            self.text(
                rect(
                    x + if selected { 9. * k } else { 0. },
                    y,
                    half - 49. * k,
                    39. * k,
                ),
                name,
                19. * k,
                if selected { NAVY } else { WHITE },
            );
            self.hits.push((rect(x, y, half, row.height()), action));
        }
    }

    fn medal(&mut self, x: f32, y: f32, earned: bool, k: f32) {
        let shape = |dx: f32, dy: f32, w: f32, h: f32| rect(x + dx * k, y + dy * k, w * k, h * k);
        if !earned {
            self.panel(shape(0., 0., 19., 19.), 0x938ac2, 10. * k);
            self.panel(shape(0., 0., 14., 14.), DARK, 7. * k);
            return;
        }
        for side in [-1., 1.] {
            self.bar(shape(side * 4., -8., 7., 12.), PINK, side * 0.4);
        }
        self.panel(shape(0., 4., 21., 21.), MEDAL_EDGE, 11. * k);
        self.panel(shape(0., 2., 21., 21.), GOLD, 11. * k);
        self.bar(shape(-3., 3., 6., 2.6), DARK, 0.8);
        self.bar(shape(2., 1., 10., 2.6), DARK, -0.89);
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
        // The landscape modal uses a 756-unit virtual height. Use the extra
        // width for two lists and keep controls large after viewport scaling.
        let wide = self.wide;
        let width = if wide { (2. * x - 72.).min(1272.) } else { w };
        let column = if wide { (width - 18.) / 2. } else { w };
        let offset = (width - column) / 2.;
        let k = column / w;
        let player = format!("Профиль {}   •   {name}", profile + 1);
        let cups = format!("Кубки {}", slot.cups);
        let (levels, modes) = if wide {
            let y = top + 5.;
            self.panel(rect(x, self.h / 2., width + 36., self.h - 16.), NAVY, 26.);
            self.text(rect(x, y, width * 0.4, 56.), "Мои рекорды", 42., WHITE);
            self.text(
                rect(x - width * 0.35, y, width * 0.28, 44.),
                player,
                18. * k,
                MINT,
            );
            self.trophy(x + width * 0.23, y, 0.66 * k, GOLD);
            self.text(
                rect(x + width * 0.365, y, width * 0.21, 44.),
                cups,
                17. * k,
                WHITE,
            );
            (
                rect(x - offset, top + 96., column, 104.),
                rect(x + offset, top + 96., column, 104.),
            )
        } else {
            self.text(rect(x, top - 9., w, 42.), "Мои рекорды", 33., WHITE);
            self.text(rect(x - 70., top + 28., w - 140., 28.), player, 18., MINT);
            self.trophy(x + 76., top + 29., 0.66, GOLD);
            self.text(rect(x + 140., top + 28., 101., 28.), cups, 17., WHITE);
            (rect(x, top + 79., w, 56.), rect(x, top + 141., w, 56.))
        };
        self.record_filter(
            levels,
            [Level::Rookie, Level::Pro].map(|l| (level_name(l), Screen::Records(l, help))),
        );
        self.record_filter(
            modes,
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
        let rows = if wide {
            scores.len().div_ceil(2)
        } else {
            scores.len()
        };
        let row_space = bottom - 94. - (top + 210.);
        let pitch = (row_space / rows as f32).min(56. * k);
        let start = top + 210. + (row_space - pitch * rows as f32) * 0.5;
        self.text(
            if wide {
                rect(x, start - 31., width, 46.)
            } else {
                rect(x - 57., start - 21., w - 114., 30.)
            },
            format!("Пройдено {completed} из {}", scores.len()),
            18. * k,
            SOFT,
        );
        if !wide {
            self.text(
                rect(x + w * 0.5 - 57., start - 21., 110., 30.),
                "Рекорд",
                17.,
                SOFT,
            );
        }
        let split = scores.len() > rows;
        for (i, (arena, score)) in scores.into_iter().enumerate() {
            let row = i % rows;
            let cx = if !split {
                x
            } else if i < rows {
                x - offset
            } else {
                x + offset
            };
            let right = cx + column * 0.5 - 57. * k;
            let y = start + (row as f32 + 0.5) * pitch;
            self.panel(
                rect(cx, y, column, pitch - 3. * k),
                if row % 2 == 0 { CARD } else { 0x251c50 },
                10. * k,
            );
            self.medal(cx - column * 0.5 + 23. * k, y, score.is_some(), k);
            self.text(
                rect(cx - 35. * k, y, column - 162. * k, pitch - 4. * k),
                arena.title(),
                18. * k,
                WHITE,
            );
            if let Some(ticks) = score {
                self.text(
                    rect(right, y, 106. * k, pitch - 4. * k),
                    record_time(ticks),
                    19. * k,
                    GOLD,
                );
            } else {
                self.bar(rect(right, y, 15. * k, 2.5 * k), SOFT, 0.);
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
        let y = bottom - if wide { 28. } else { 65. };
        self.text(
            rect(x - offset - 67. * k, y, column - 134. * k, 30. * k),
            format!("Награды профиля  {unlocked} из {available}"),
            17. * k,
            WHITE,
        );
        let segment = 118. * k / available as f32;
        for i in 0..available {
            let cx = x - offset + column * 0.5 - 124. * k + (i as f32 + 0.5) * segment;
            self.panel(
                rect(cx, y, segment - 4. * k, 9. * k),
                if i < unlocked { GOLD } else { 0x8075b0 },
                4. * k,
            );
        }
        if wide {
            self.button(rect(x + offset, y, column, 104.), "Назад", Act::Back, CARD);
        } else {
            self.action(bottom, "Назад", Act::Back, CARD);
        }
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

    #[test]
    fn every_record_fits_with_its_medal_in_portrait_and_landscape() {
        let dir = tempfile::tempdir().unwrap();
        let mut game = Game::new(
            Store::load(dir.path().to_owned(), 2),
            Updater::desktop(),
            None,
            None,
        );
        game.screen = Screen::Records(Level::Pro, false);
        for (i, arena) in Arena::ALL.into_iter().enumerate() {
            game.store.edit().best.insert(
                format!("{}/pro/normal", arena.id()),
                (20 + i as u32) * rules::HZ,
            );
        }
        if stage() >= 5 {
            assert_eq!(count(), 10);
        }
        for size in [
            Vec2::new(410., 744.),
            Vec2::new(410., 911.),
            Vec2::new(780., 744.),
            Vec2::new(790., 680.),
            Vec2::new(796., 416.),
            Vec2::new(924., 416.),
        ] {
            game.area.size = size;
            let (canvas, scale) = layout(&game);
            let label = |text: &str| {
                canvas
                    .layers
                    .iter()
                    .find_map(|layer| match &layer.paint {
                        Paint::Label(s, _, font, _) if s == text => {
                            assert!(font * scale >= 15., "{size:?} {text}");
                            Some(layer.rect)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{size:?} {text}"))
            };
            label(&format!("Пройдено {} из {}", count(), count()));
            let mut medals = canvas.layers.iter().filter_map(|layer| {
                matches!(layer.paint, Paint::Block(MEDAL_EDGE, ..)).then_some(layer.rect)
            });
            let mut occupied = Vec::<Rect>::new();
            for (i, arena) in Arena::ALL.into_iter().take(count()).enumerate() {
                let name = label(arena.title());
                let time = label(&format!("{},00 с", 20 + i));
                let medal = medals.next().unwrap();
                assert!(medal.max.x < name.min.x && name.max.x < time.min.x);
                assert!((name.center().y - time.center().y).abs() < 0.1);
                assert!(medal.min.y < name.center().y && name.center().y < medal.max.y);
                for r in [name, time, medal] {
                    assert!(r.min.min_element() >= 0. && (r.max * scale).cmple(size).all());
                    assert!(occupied.iter().all(|other| r.intersect(*other).is_empty()));
                    assert!(
                        canvas
                            .hits
                            .iter()
                            .all(|(hit, _)| r.intersect(*hit).is_empty())
                    );
                    occupied.push(r);
                }
            }
            assert!(medals.next().is_none());
            assert!(canvas.hits.iter().all(|(r, _)| r.height() * scale >= 56.));
        }
    }
}
