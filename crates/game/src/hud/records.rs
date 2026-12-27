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
        // Use the room above 760 up to a full 56-unit row per arena.
        let height = self.h.min((356. + 56. * count() as f32).max(760.));
        let compact = !wide && height < 356. + 32. * count() as f32;
        let extra = (height - 760.).max(0.) / 2.;
        let top = top - extra;
        let bottom = bottom + extra;
        if wide || extra > 0. {
            self.panel(rect(x, self.h / 2., width + 36., height - 16.), NAVY, 26.);
        }
        let player = format!("Профиль {}   •   {name}", profile + 1);
        let cups = format!("Кубки {}", slot.cups);
        let (levels, modes) = if wide {
            let y = top - 12.;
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
                rect(x - offset, top + 76., column, 104.),
                rect(x + offset, top + 76., column, 104.),
            )
        } else if compact {
            // Put the profile beside the title so sixteen rows still fit
            // without reducing any of the tap targets.
            self.text(
                rect(x - 99., top - 15., 182., 46.),
                "Мои рекорды",
                26.,
                WHITE,
            );
            self.text(rect(x + 95., top - 28., 190., 24.), player, 16., MINT);
            self.trophy(x + 31., top - 3., 0.57, GOLD);
            self.text(rect(x + 117., top - 3., 140., 22.), cups, 16., WHITE);
            (rect(x, top + 42., w, 56.), rect(x, top + 101., w, 56.))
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
        let footer = if wide {
            84.
        } else if compact {
            36.
        } else {
            42.
        };
        // Leave 448 units for 16 rows on a 744-high portrait canvas, and
        // 396 for two columns of eight on a 756-high landscape canvas.
        let table_top = top
            + if wide {
                172.
            } else if compact {
                156.
            } else {
                210.
            };
        let row_space = bottom - footer - table_top;
        let pitch = (row_space / rows as f32).min(56. * k);
        // The ribbons are taller than the disc. Keep both inside the row.
        let medal_scale = k.min((pitch - 3. * k) / 32.);
        let start = table_top + (row_space - pitch * rows as f32) * 0.5;
        let (heading, heading_height) = if compact {
            (start - 13., 22.)
        } else {
            (start - 21., 30.)
        };
        self.text(
            if wide {
                rect(x, start - 22., width, 40.)
            } else {
                rect(x - 57., heading, w - 114., heading_height)
            },
            format!("Пройдено {completed} из {}", scores.len()),
            18. * k,
            SOFT,
        );
        if !wide {
            self.text(
                rect(x + w * 0.5 - 57., heading, 110., heading_height),
                "Рекорд",
                17.,
                SOFT,
            );
        }
        let split = scores.len() > rows;
        // Compensate for scaling down the virtual canvas on smaller devices.
        let display_scale = game.area.scale * game.area.size.y / self.h;
        let min_font = (15. / display_scale).min((pitch - 4. * k) * 0.86);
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
            self.medal(cx - column * 0.5 + 23. * k, y, score.is_some(), medal_scale);
            self.text(
                rect(cx - 38. * k, y, column - 148. * k, pitch - 4. * k),
                arena.title(),
                (18. * k).max(min_font),
                WHITE,
            );
            if let Some(ticks) = score {
                self.text(
                    rect(right, y, 106. * k, pitch - 4. * k),
                    record_time(ticks),
                    (19. * k).max(min_font),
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
        let (caption, meter, back) = if wide {
            let y = bottom - 24.;
            (
                rect(x - offset - 67. * k, y, column - 134. * k, 30. * k),
                rect(x - offset + column * 0.5 - 65. * k, y, 118. * k, 9. * k),
                rect(x + offset, y, column, 104.),
            )
        } else {
            // The label and meter share the footer with Back, freeing a row
            // of height on the smallest portrait screens.
            (
                rect(x - 67., bottom - 11., w - 134., 28.),
                rect(x - 67., bottom + 13., w - 184., 9.),
                rect(x + w * 0.5 - 60., bottom, 120., 56.),
            )
        };
        self.text(
            caption,
            format!("Награды профиля  {unlocked} из {available}"),
            17. * k,
            WHITE,
        );
        let segment = meter.width() / available as f32;
        for i in 0..available {
            let cx = meter.min.x + (i as f32 + 0.5) * segment;
            self.panel(
                rect(cx, meter.center().y, segment - 4. * k, meter.height()),
                if i < unlocked { GOLD } else { 0x8075b0 },
                4. * k,
            );
        }
        self.button(back, "Назад", Act::Back, CARD);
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
            assert_eq!(count(), 16);
        }
        for size in [
            Vec2::new(410., 744.),
            Vec2::new(410., 760.),
            Vec2::new(410., 803.),
            Vec2::new(410., 804.),
            Vec2::new(410., 867.),
            Vec2::new(410., 868.),
            Vec2::new(410., 911.),
            Vec2::new(410., 1028.),
            Vec2::new(410., 1140.),
            Vec2::new(410., 1210.),
            Vec2::new(410., 1252.),
            Vec2::new(410., 1400.),
            Vec2::new(780., 744.),
            Vec2::new(790., 680.),
            Vec2::new(796., 416.),
            Vec2::new(924., 416.),
            Vec2::new(1210., 416.),
        ] {
            game.area.size = size;
            let (canvas, scale) = layout(&game);
            let mut labels = Vec::<Rect>::new();
            for layer in &canvas.layers {
                if let Paint::Label(text, _, font, _) = &layer.paint {
                    let r = layer.rect;
                    assert!((font * scale).round() >= 15., "{size:?} {text}");
                    assert!(r.min.min_element() >= 0. && (r.max * scale).cmple(size).all());
                    assert!(
                        labels.iter().all(|other| r.intersect(*other).is_empty()),
                        "{size:?} {text}"
                    );
                    labels.push(r);
                }
            }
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
            for heading in [
                "Мои рекорды",
                "Профиль 1   •   Молния",
                "Кубки 0",
                "Новичок",
                "Профи",
                "Без помощи",
                "С помощью",
            ] {
                label(heading);
            }
            if !canvas.wide {
                label("Рекорд");
            }
            label(&format!("Пройдено {} из {}", count(), count()));
            let mut medals = canvas.layers.iter().filter_map(|layer| {
                matches!(layer.paint, Paint::Block(MEDAL_EDGE, ..)).then_some(layer.rect)
            });
            let mut ribbons = canvas
                .layers
                .iter()
                .filter(|layer| matches!(layer.paint, Paint::Block(PINK, ..)));
            let mut occupied = Vec::<Rect>::new();
            for (i, arena) in Arena::ALL.into_iter().take(count()).enumerate() {
                let name = label(arena.title());
                let time = label(&format!("{},00 с", 20 + i));
                let medal = medals.next().unwrap();
                assert!(medal.max.x < name.min.x && name.max.x < time.min.x);
                assert!((name.center().y - time.center().y).abs() < 0.1);
                assert!(medal.min.y < name.center().y && name.center().y < medal.max.y);
                if canvas.wide && count() == 16 {
                    let first_column = i < 8;
                    assert_eq!(name.center().x < canvas.center, first_column);
                    if !first_column {
                        let other = label(Arena::ALL[i - 8].title());
                        assert!((other.center().y - name.center().y).abs() < 0.1);
                        assert!(other.max.x < name.min.x);
                    }
                }
                if !canvas.wide && i > 0 {
                    let previous = label(Arena::ALL[i - 1].title());
                    let spacing = name.center().y - previous.center().y;
                    let expected_minimum = if size.y >= 1124. {
                        48.
                    } else if size.y >= 1028. {
                        42.
                    } else if size.y >= 808. {
                        32.
                    } else {
                        28.
                    };
                    assert!(spacing >= expected_minimum, "{size:?} {spacing}");
                    if count() == 16 && size.y == 744. {
                        assert!((spacing - 28.).abs() < 0.1);
                    }
                    if size.y >= 356. + 56. * count() as f32 {
                        assert!((spacing - 56.).abs() < 0.1);
                    }
                }
                for _ in 0..2 {
                    let ribbon = ribbons.next().unwrap();
                    let (sin, cos) = ribbon.angle.sin_cos();
                    let extent =
                        (ribbon.rect.width() * sin.abs() + ribbon.rect.height() * cos.abs()) / 2.;
                    assert!(
                        ribbon.rect.center().y - extent >= name.min.y,
                        "{size:?} {i}"
                    );
                    assert!(
                        ribbon.rect.center().y + extent <= name.max.y,
                        "{size:?} {i}"
                    );
                }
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
            assert!(ribbons.next().is_none());
            assert!(canvas.hits.iter().all(|(r, _)| r.height() * scale >= 56.));
        }

        // Check the final font size after both the device and dialog scales.
        game.area.scale = 0.75;
        for size in [Vec2::new(410., 744.), Vec2::new(796., 416.)] {
            game.area.size = size;
            let (canvas, scale) = layout(&game);
            for (i, arena) in Arena::ALL.into_iter().take(count()).enumerate() {
                let time = format!("{},00 с", 20 + i);
                for text in [arena.title(), time.as_str()] {
                    let font = canvas
                        .layers
                        .iter()
                        .find_map(|layer| match &layer.paint {
                            Paint::Label(s, _, font, _) if s == text => Some(*font),
                            _ => None,
                        })
                        .unwrap();
                    assert!(
                        (font * scale * game.area.scale).round() >= 15.,
                        "{size:?} {text}"
                    );
                }
            }
        }
    }
}
