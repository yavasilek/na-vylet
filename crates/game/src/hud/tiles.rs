use super::*;
use rules::FloorState;
use std::f32::consts::FRAC_PI_4;

impl Canvas<'_> {
    pub(super) fn symbol(&mut self, x: f32, y: f32, n: u8, size: f32) {
        self.panel(
            rect(x, y, size, size),
            floor::COLORS[n as usize],
            size * 0.18,
        );
        let d = size * 0.53;
        match n {
            0 => self.panel(rect(x, y, d, d), WHITE, d * 0.5),
            1 => self.bar(rect(x, y, d * 0.8, d * 0.8), WHITE, FRAC_PI_4),
            _ => {
                for i in 0..if n == 2 { 2 } else { 4 } {
                    let angle = i as f32 * if n == 2 { 2. } else { 1. } * FRAC_PI_4;
                    self.bar(rect(x, y, d, d * 0.235), WHITE, angle);
                }
            }
        }
    }
    pub(super) fn tiles(&mut self, board: &FloorState, ready: bool) {
        let wide = self.wide;
        let x = self.center;
        let h = self.h;
        let (cx, cy) = if wide { (105., h * 0.5) } else { (x, 123.) };
        let goals = board.goals;
        let extra = board
            .next
            .or_else(|| (goals[1] != goals[0]).then_some(goals[1]));
        let heading = if board.wave > board.rounds {
            "Дуэль".to_owned()
        } else {
            format!("Волна {} / {}", board.wave, board.rounds)
        };
        let w = if wide { 186. } else { 324. };
        self.panel(rect(cx, cy, w, if wide { 142. } else { 78. }), DARK, 19.);
        let y = cy + if wide { 10. } else { -4. };
        let tx = if wide { cx } else { cx - 91. };
        let ty = if wide { cy - 42. } else { y };
        self.text(rect(tx, ty, 127., 32.), heading, 19., MINT);
        let mid = if wide { cx } else { cx + 65. };
        if let Some(n) = extra {
            self.symbol(mid - 54., y, goals[0], 48.);
            self.text(
                rect(mid, y, 58., 34.),
                if board.next.is_some() {
                    "затем"
                } else {
                    "или"
                },
                17.,
                WHITE,
            );
            self.symbol(
                mid + 54.,
                y,
                n,
                if board.next.is_some() { 37. } else { 48. },
            );
        } else {
            self.symbol(mid - 48., y, goals[0], 49.);
            self.text(
                rect(mid + 27., y, 94., 36.),
                ["Круг", "Ромб", "Крест", "Звезда"][goals[0] as usize],
                21.,
                WHITE,
            );
        }
        let by = cy + if wide { 52. } else { 29. };
        self.panel(rect(cx, by, w - 32., 6.), CARD, 3.);
        let ratio = board.remaining as f32 / board.span as f32;
        let len = (w - 32.) * ratio;
        if len > 0. {
            self.panel(
                rect(cx - (w - 32. - len) * 0.5, by, len, 6.),
                if ratio < 0.3 { PINK } else { GOLD },
                3.,
            );
        }
        let text = if board.remaining == 0 {
            "Замри!"
        } else if ready {
            "Коснись плиты"
        } else if let Some(target) = board.selected {
            if target == board.current {
                "На месте"
            } else {
                "Бежим к плите"
            }
        } else {
            "Тап или стик"
        };
        let y = h - if wide { 30. } else { 52. };
        self.panel(rect(x - 93., y, 194., 48.), NAVY, 17.);
        self.panel(rect(x + 101., y, 178., 48.), DARK, 17.);
        self.text(rect(x + 79., y, 129., 44.), "Под ногами", 16., SOFT);
        self.symbol(x + 164., y, board.underfoot, 34.);
        self.text(
            rect(x - 93., y, 183., 45.),
            text,
            20.,
            if ready || board.remaining == 0 {
                GOLD
            } else {
                WHITE
            },
        );
    }
}
