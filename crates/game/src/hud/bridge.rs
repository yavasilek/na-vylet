use super::*;
use rules::{BridgePhase, BridgeState};

impl Canvas<'_> {
    pub(super) fn arrow(&mut self, x: f32, y: f32, side: i8, color: u32) {
        let d = side as f32;
        self.bar(rect(x, y, 23., 4.), color, 0.);
        for sign in [-1., 1.] {
            self.bar(
                rect(x + 6. * d, y + sign * 4.5, 15., 4.),
                color,
                -sign * d * 0.78,
            );
        }
    }

    pub(super) fn bridge(&mut self, b: BridgeState, ready: bool, wide: bool) {
        use BridgePhase::*;
        let (x, w, h) = (self.center, self.g.area.size.x, self.h);
        let preview = b.phase == Preview;
        let guided = b.directions[0] != 0 && !preview;
        let start = preview && ready;
        let y = if wide { 42. } else { 110. };
        let px = if wide {
            230.
        } else if b.can_preview {
            x + 94.
        } else {
            x
        };
        let strip = if wide {
            140.
        } else if b.can_preview {
            176.
        } else {
            294.
        };
        self.panel(rect(px, y, strip, 52.), DARK, 16.);
        let n = b.passed.min(b.total);
        let progress = format!("{n} / {}", b.total);
        let label = if wide || b.can_preview {
            progress
        } else {
            format!("ПРОЙДЕНО   {progress}")
        };
        self.text(rect(px, y - 7., strip - 8., 30.), label, 17., WHITE);
        let segment = (strip - 22.) / b.total as f32;
        for i in 0..b.total {
            let tx = px - strip / 2. + 11. + (i as f32 + 0.5) * segment;
            let color = if i < n {
                MINT
            } else if i == n {
                GOLD
            } else {
                CARD
            };
            self.panel(rect(tx, y + 13., segment - 3., 6.), color, 3.);
        }
        if b.can_preview {
            let tx = if wide { w - 178. } else { x - 94. };
            self.button(rect(tx, y, 178., 54.), "Показать  −2 с", Act::Preview, CARD);
        }

        // Preview and choice are separate. Once the preview closes no
        // hidden lane is available here, even for a queued second input.
        let prompt_y = if wide { h - 38. } else { h - 124. };
        let prompt_w = if wide { 264. } else { 352. };
        if preview && !start {
            let label = if b.replay {
                "Ещё раз"
            } else {
                "Запомни"
            };
            self.panel(rect(x, prompt_y, prompt_w, 60.), NAVY, 16.);
            self.text(rect(x - 70., prompt_y - 4., 108., 38.), label, 18., WHITE);
            for (index, &side) in b.directions.iter().enumerate() {
                if side == 0 {
                    continue;
                }
                let tx = x + 14. + 74. * index as f32;
                self.panel(rect(tx, prompt_y - 4., 67., 36.), GOLD, 10.);
                self.text(
                    rect(tx - 15., prompt_y - 4., 31., 30.),
                    (n + index + 1).to_string(),
                    16.,
                    DARK,
                );
                self.arrow(tx + 11., prompt_y - 4., side, DARK);
            }
            let bar_w = prompt_w - 32.;
            let left = bar_w * b.ticks_left as f32 / b.duration.max(1) as f32;
            self.panel(rect(x, prompt_y + 20., bar_w, 5.), CARD, 3.);
            self.panel(
                rect(x - (bar_w - left) / 2., prompt_y + 20., left, 5.),
                MINT,
                3.,
            );
        } else {
            let text = match b.phase {
                Preview => "Коснись для показа".into(),
                Crack => "Трещина!".into(),
                Rescue => "Попробуй ещё раз".into(),
                Finish | Done => "К финишу!".into(),
                _ if b.buffered != 0 => if b.buffered < 0 {
                    "Дальше влево"
                } else {
                    "Дальше вправо"
                }
                .into(),
                Jump if b.can_buffer => "Выбери следующий шаг".into(),
                Jump => if b.chosen < 0 {
                    "Прыжок влево"
                } else {
                    "Прыжок вправо"
                }
                .into(),
                Ready if guided => if b.directions[0] < 0 {
                    "Нажми слева"
                } else {
                    "Нажми справа"
                }
                .into(),
                Ready => format!("Шаг {}   •   Куда?", n + 1),
            };
            self.panel(
                rect(x, prompt_y, prompt_w, 46.),
                if start { GOLD } else { DARK },
                15.,
            );
            self.text(
                rect(x, prompt_y, prompt_w - 12., 44.),
                text,
                20.,
                if start { NAVY } else { WHITE },
            );
        }
        let target = if b.can_buffer {
            b.directions[1]
        } else if b.phase == Ready {
            b.directions[0]
        } else {
            0
        };
        let chosen = if b.buffered != 0 {
            b.buffered
        } else if b.can_buffer {
            0
        } else {
            b.chosen
        };
        for side in [-1_i8, 1] {
            let dir = side as f32;
            let tx = if wide {
                x + dir * (x - 111.)
            } else {
                x + dir * 98.
            };
            let ty = if wide { h - 38. } else { h - 60. };
            let height = if wide { 54. } else { 65. };
            let (bg, fg) = if target == side && b.can_tap {
                (MINT, NAVY)
            } else if chosen == side {
                if b.phase == Crack {
                    (PINK, WHITE)
                } else {
                    (GOLD, NAVY)
                }
            } else if b.can_tap {
                (CARD, WHITE)
            } else {
                (DARK, SOFT)
            };
            self.panel(rect(tx, ty + 4., 184., height), NAVY, 18.);
            self.panel(rect(tx, ty, 184., height), bg, 18.);
            self.arrow(tx + dir * 61., ty, side, fg);
            self.text(
                rect(tx - dir * 8., ty, 109., 48.),
                if side < 0 { "Лево" } else { "Право" },
                22.,
                fg,
            );
            if b.phase == Ready && guided && n < 2 && target == side {
                let lift = if self.g.store.slot().calm {
                    0.
                } else {
                    4. * (self.g.clock * 5.).sin()
                };
                let finger = tx - dir * 61.;
                self.panel(rect(finger, ty + 7. + lift, 21., 21.), WHITE, 9.);
                self.panel(rect(finger - 2., ty - 5. + lift, 8., 22.), WHITE, 4.);
            }
        }
    }
}
