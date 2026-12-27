use super::*;

const MEDAL_EDGE: u32 = 0xd67900;
const PER_PAGE: usize = 10;

fn record_range(page: usize, total: usize) -> std::ops::Range<usize> {
    let start = (page * PER_PAGE).min(total);
    start..(start + PER_PAGE).min(total)
}

fn record_time(ticks: u32) -> String {
    let hz = u64::from(rules::HZ);
    let hundredths = (u64::from(ticks) * 100 + hz / 2) / hz;
    format!("{},{:02} с", hundredths / 100, hundredths % 100)
}

impl Canvas<'_> {
    fn record_font(&self, size: f32) -> f32 {
        // The dialog has its own landscape scale on top of the device scale.
        let display_scale = self.g.area.scale * self.g.area.size.y / self.h;
        size.max(15. / display_scale)
    }

    fn record_button(&mut self, bounds: Rect, name: &str, action: Act, fill: u32, k: f32) {
        let pressed = self
            .g
            .input
            .press
            .is_some_and(|t| t.action == Some(action) && !t.moved);
        let mid = bounds.center();
        let y = mid.y + if pressed { 2. } else { -1. };
        self.panel(
            rect(mid.x, mid.y + 3., bounds.width(), bounds.height()),
            DARK,
            16. * k,
        );
        self.panel(
            rect(mid.x, y, bounds.width(), bounds.height()),
            fill,
            16. * k,
        );
        self.text(
            rect(mid.x, y, bounds.width() - 12., bounds.height() - 8.),
            name,
            self.record_font(19. * k),
            if fill == MINT { NAVY } else { WHITE },
        );
        self.hits.push((bounds, action));
    }

    fn record_pages(&mut self, bounds: Rect, page: usize, total: usize, k: f32) {
        let pages = total.div_ceil(PER_PAGE);
        let previous = page > 0;
        let next = page + 1 < pages;
        let middle = previous && next;
        let width = bounds.width() / if middle { 3. } else { 2. };
        let y = bounds.center().y;
        let x = bounds.min.x + width * if previous { 1.5 } else { 0.5 };
        let number = if middle {
            format!("{} / {pages}", page + 1)
        } else {
            format!("Страница {} из {pages}", page + 1)
        };
        self.text(
            rect(x, y, width - 6., 36. * k),
            number,
            self.record_font(18. * k),
            WHITE,
        );
        for direction in [-1_i8, 1] {
            if (direction < 0 && !previous) || (direction > 0 && !next) {
                continue;
            }
            let destination = page.saturating_add_signed(direction as isize);
            let range = record_range(destination, total);
            let first = range.start + 1;
            let last = range.end;
            let label = if first == last {
                first.to_string()
            } else {
                format!("{first}–{last}")
            };
            let label = if middle {
                label
            } else if first == last {
                format!("Арена {label}")
            } else {
                format!("Арены {label}")
            };
            let name = if direction < 0 {
                format!("‹  {label}")
            } else {
                format!("{label}  ›")
            };
            let cx = bounds.center().x + f32::from(direction) * (bounds.width() - width) / 2.;
            self.record_button(
                rect(cx, y, width - 6., bounds.height()),
                &name,
                Act::Page(direction),
                MINT,
                k,
            );
        }
    }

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
                self.record_font(19. * k),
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
        let total = count();
        let pages = total.div_ceil(PER_PAGE);
        let page = game.page.min(pages - 1);
        let visible = record_range(page, total);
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
        // Keep controls in place on the last page even if it has fewer scores.
        let pager_height = if pages == 1 {
            0.
        } else if wide {
            120.
        } else {
            68.
        };
        let capacity = total.min(PER_PAGE);
        let height = self
            .h
            .min((356. + pager_height + 56. * capacity as f32).max(760.));
        // Reclaim up to 30 units from the margins on short phones. At 410×744
        // each row retains a 35-unit pitch and all actions keep their height.
        let compact = if wide {
            0.
        } else {
            ((356. + pager_height + 35. * capacity as f32 - height) / 30.).clamp(0., 1.)
        };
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
            self.text(rect(x, y, width * 0.28, 56.), "Мои рекорды", 42., WHITE);
            self.text(
                rect(x - width * 0.32, y, width * 0.345, 44.),
                player,
                self.record_font(18. * k),
                MINT,
            );
            self.trophy(x + width * 0.23, y, 0.66 * k, GOLD);
            self.text(
                rect(x + width * 0.365, y, width * 0.21, 44.),
                cups,
                self.record_font(17. * k),
                WHITE,
            );
            (
                rect(x - offset, top + 76., column, 104.),
                rect(x + offset, top + 76., column, 104.),
            )
        } else {
            let header = top - 9. * compact;
            let filters = top - 12. * compact;
            self.text(rect(x, header - 9., w, 42.), "Мои рекорды", 33., WHITE);
            self.text(
                rect(x - 70., header + 28., w - 140., 28.),
                player,
                self.record_font(18.),
                MINT,
            );
            self.trophy(x + 76., header + 29., 0.66, GOLD);
            self.text(
                rect(x + 140., header + 28., 101., 28.),
                cups,
                self.record_font(17.),
                WHITE,
            );
            (
                rect(x, filters + 79., w, 56.),
                rect(x, filters + 141., w, 56.),
            )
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

        let scores: Vec<_> = Arena::ALL[..total]
            .iter()
            .map(|&arena| slot.best_ticks(arena, level, help))
            .collect();
        let completed = scores.iter().flatten().count();
        let rows = if wide { capacity.div_ceil(2) } else { capacity };
        let footer = pager_height + if wide { 84. } else { 42. - 10. * compact };
        let table_top = top + if wide { 172. } else { 210. - 20. * compact };
        let row_space = bottom - footer - table_top;
        let pitch = (row_space / rows as f32).min(56. * k);
        // The ribbons are taller than the disc. Keep both inside the row.
        let medal_scale = k.min((pitch - 3. * k) / 32.);
        let start = table_top + (row_space - pitch * rows as f32) * 0.5;
        let heading_y = start - 21. + 4. * compact;
        let heading_height = 30. - 4. * compact;
        self.text(
            if wide {
                rect(x, start - 22., width, 40.)
            } else {
                rect(x - 57., heading_y, w - 114., heading_height)
            },
            format!("Пройдено {completed} из {}", scores.len()),
            self.record_font(18. * k),
            SOFT,
        );
        if !wide {
            self.text(
                rect(x + w * 0.5 - 57., heading_y, 110., heading_height),
                "Рекорд",
                self.record_font(17.),
                SOFT,
            );
        }
        let split = visible.len() > rows;
        let min_font = self.record_font(0.).min((pitch - 4. * k) * 0.86);
        for (i, index) in visible.enumerate() {
            let arena = Arena::ALL[index];
            let score = scores[index];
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

        if pages > 1 {
            let pager = if wide {
                rect(x, bottom - 140., width, 104.)
            } else {
                rect(x, bottom - 70. + 4. * compact, width, 56.)
            };
            self.record_pages(pager, page, total, k);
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
                rect(x - offset - 43. * k, y, column - 86. * k, 30. * k),
                rect(x - offset + column * 0.5 - 43. * k, y, 76. * k, 9. * k),
                rect(x + offset, y, column, 104.),
            )
        } else {
            // The label and meter share the footer with Back, freeing a row
            // of height on the smallest portrait screens.
            (
                rect(x - 58., bottom - 11., w - 116., 28.),
                rect(x - 58., bottom + 13., w - 184., 9.),
                rect(x + w * 0.5 - 53., bottom, 106., 56.),
            )
        };
        self.text(
            caption,
            format!("Награды профиля  {unlocked} из {available}"),
            self.record_font(17. * k),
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
        self.record_button(back, "Назад", Act::Back, CARD, k);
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
        game.store
            .edit()
            .best
            .insert("find_pairs/start/normal".into(), 1200);
        game.store
            .edit()
            .best
            .insert("fire_crew/pro/normal".into(), 1500);
        game.store
            .edit()
            .best
            .insert("ice_penguin/start/help".into(), 1800);
        let before = game.store.data.clone();
        for level in [Level::Rookie, Level::Pro] {
            for help in [false, true] {
                game.screen = Screen::Records(level, help);
                for page in 0..count().div_ceil(PER_PAGE) {
                    game.page = page;
                    let visible = record_range(page, count());
                    let (canvas, _) = layout(&game);
                    let has = |label: &str| {
                        canvas
                            .layers
                            .iter()
                            .any(|layer| matches!(&layer.paint, Paint::Label(s, ..) if s == label))
                    };
                    let passed = level == Level::Pro && help;
                    let pairs =
                        level == Level::Rookie && !help && count() > Arena::FindPairs as usize;
                    let fire = level == Level::Pro && !help && count() > Arena::FireCrew as usize;
                    let ice =
                        level == Level::Rookie && help && count() > Arena::IcePenguin as usize;
                    assert_eq!(has("36,62 с"), passed && page == 0);
                    assert_eq!(
                        has("20,00 с"),
                        pairs && visible.contains(&(Arena::FindPairs as usize))
                    );
                    assert_eq!(
                        has("25,00 с"),
                        fire && visible.contains(&(Arena::FireCrew as usize))
                    );
                    assert_eq!(
                        has("30,00 с"),
                        ice && visible.contains(&(Arena::IcePenguin as usize))
                    );
                    assert!(has(&format!(
                        "Пройдено {} из {}",
                        usize::from(passed || pairs || fire || ice),
                        count()
                    )));
                    for (i, arena) in Arena::ALL.into_iter().enumerate() {
                        assert_eq!(has(arena.title()), visible.contains(&i));
                    }
                }
            }
        }
        assert_eq!(game.store.data, before);
    }

    #[test]
    fn pages_cover_every_arena_exactly_once_including_short_final_pages() {
        assert_eq!(record_range(0, 20), 0..10);
        assert_eq!(record_range(1, 20), 10..20);
        assert_eq!(record_range(2, 21), 20..21);
        for total in 1_usize..=60 {
            let pages = total.div_ceil(PER_PAGE);
            let indices: Vec<_> = (0..pages)
                .flat_map(|page| record_range(page, total))
                .collect();
            assert_eq!(indices, (0..total).collect::<Vec<_>>());
            assert!(record_range(pages, total).is_empty());
        }
    }

    #[test]
    fn switching_filters_keeps_the_current_page_and_reopening_starts_at_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut game = Game::new(
            Store::load(dir.path().to_owned(), 2),
            Updater::desktop(),
            None,
            None,
        );
        let before = game.store.data.clone();
        game.go(Screen::Records(Level::Rookie, false));
        let pages = count().div_ceil(PER_PAGE);
        for page in 0..pages {
            let (canvas, _) = layout(&game);
            assert_eq!(
                canvas.hits.iter().any(|(_, a)| *a == Act::Page(-1)),
                page > 0
            );
            assert_eq!(
                canvas.hits.iter().any(|(_, a)| *a == Act::Page(1)),
                page + 1 < pages
            );
            if page + 1 < pages {
                game.act(Act::Page(1));
            }
        }
        game.act(Act::Go(Screen::Records(Level::Pro, true)));
        assert_eq!(game.page, pages - 1);
        if pages > 1 {
            game.act(Act::Page(-1));
            assert_eq!(game.page, pages - 2);
            game.act(Act::Page(1));
        }
        game.act(Act::Back);
        game.act(Act::Go(Screen::Records(Level::Rookie, false)));
        assert_eq!(game.page, 0);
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
            assert_eq!(count(), Arena::ALL.len());
        }
        for size in [
            Vec2::new(410., 744.),
            Vec2::new(410., 760.),
            Vec2::new(410., 773.),
            Vec2::new(410., 774.),
            Vec2::new(410., 803.),
            Vec2::new(410., 804.),
            Vec2::new(410., 867.),
            Vec2::new(410., 868.),
            Vec2::new(410., 911.),
            Vec2::new(410., 928.),
            Vec2::new(410., 984.),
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
            let mut previous_page: Option<Vec<(Rect, Rect)>> = None;
            for page in 0..count().div_ceil(PER_PAGE) {
                game.page = page;
                let visible = record_range(page, count());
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
                label("Назад");
                if count() == 20 {
                    label(&format!("Страница {} из 2", page + 1));
                    label(if page == 0 {
                        "Арены 11–20  ›"
                    } else {
                        "‹  Арены 1–10"
                    });
                    label("Награды профиля  3 из 4");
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
                let mut positions = Vec::new();
                let column_rows = count().min(PER_PAGE).div_ceil(2);
                let split = canvas.wide && visible.len() > column_rows;
                for (local, i) in visible.enumerate() {
                    let arena = Arena::ALL[i];
                    let name = label(arena.title());
                    let time = label(&format!("{},00 с", 20 + i));
                    positions.push((name, time));
                    let medal = medals.next().unwrap();
                    assert!(medal.max.x < name.min.x && name.max.x < time.min.x);
                    assert!((name.center().y - time.center().y).abs() < 0.1);
                    assert!(medal.min.y < name.center().y && name.center().y < medal.max.y);
                    if split {
                        let first_column = local < column_rows;
                        assert_eq!(name.center().x < canvas.center, first_column);
                        if !first_column {
                            let other = label(Arena::ALL[i - column_rows].title());
                            assert!((other.center().y - name.center().y).abs() < 0.1);
                            assert!(other.max.x < name.min.x);
                        }
                    }
                    if !canvas.wide && local > 0 {
                        let previous = label(Arena::ALL[i - 1].title());
                        let spacing = name.center().y - previous.center().y;
                        assert!(spacing >= 35., "{size:?} {spacing}");
                        if size.y >= 984. {
                            assert!((spacing - 56.).abs() < 0.1);
                        }
                    }
                    for _ in 0..2 {
                        let ribbon = ribbons.next().unwrap();
                        let (sin, cos) = ribbon.angle.sin_cos();
                        let extent = (ribbon.rect.width() * sin.abs()
                            + ribbon.rect.height() * cos.abs())
                            / 2.;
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
                if let Some(previous) = &previous_page
                    && previous.len() == positions.len()
                {
                    assert_eq!(
                        previous, &positions,
                        "rows moved on page {page} at {size:?}"
                    );
                }
                previous_page = Some(positions);
                assert!(medals.next().is_none());
                assert!(ribbons.next().is_none());
                assert!(canvas.hits.iter().all(|(r, _)| r.height() * scale >= 56.));
                for (i, (r, _)) in canvas.hits.iter().enumerate() {
                    assert!(r.min.min_element() >= 0. && (r.max * scale).cmple(size).all());
                    assert!(
                        canvas.hits[..i]
                            .iter()
                            .all(|(other, _)| r.intersect(*other).is_empty())
                    );
                }
            }
        }

        // Check the final font size after both the device and dialog scales.
        game.area.scale = 0.75;
        for size in [
            Vec2::new(410., 744.),
            Vec2::new(410., 760.),
            Vec2::new(790., 680.),
            Vec2::new(796., 416.),
            Vec2::new(1210., 416.),
        ] {
            game.area.size = size;
            for page in 0..count().div_ceil(PER_PAGE) {
                game.page = page;
                let (canvas, scale) = layout(&game);
                for layer in &canvas.layers {
                    if let Paint::Label(text, _, font, _) = &layer.paint {
                        assert!(
                            (font * scale * game.area.scale).round() >= 15.,
                            "{size:?} {text}"
                        );
                    }
                }
                for i in record_range(page, count()) {
                    let arena = Arena::ALL[i];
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
}
