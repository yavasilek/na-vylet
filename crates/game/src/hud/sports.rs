use super::*;

const GREEN: u32 = 0x49f6a4;
const MISS: u32 = 0xff89ac;

impl Canvas<'_> {
    pub(super) fn slalom(&mut self, s: rules::SlalomState, ready: bool) {
        self.score("Ворота", s.passed, s.total, MINT);
        let half = control::ski_span(self.g.area);
        let x = self.center;
        let y = self.h - if self.wide { 48. } else { 84. };
        let rail = y + 15.;
        let width = half * 2. + 62.;
        let in_lane = (s.x - s.target).abs() <= s.radius;
        let (text, tint) = match s.feedback {
            1 => ("Есть! Дальше", GREEN),
            -1 => ("Мимо! Впереди ещё ворота", MISS),
            _ if ready => ("Веди метку между флажками", WHITE),
            _ if in_lane => ("Держи курс", GREEN),
            _ if s.target < s.x => ("Левее", GOLD),
            _ => ("Правее", GOLD),
        };
        self.panel(
            rect(x, y, width, if self.wide { 82. } else { 100. }),
            DARK,
            22.,
        );
        self.text(rect(x, y - 22., width - 12., 32.), text, 20., tint);
        self.panel(rect(x, rail, 2. * half, 10.), CARD, 5.);
        let left = (s.target - s.radius).max(-1.);
        let right = (s.target + s.radius).min(1.);
        let gate = if in_lane { GREEN } else { GOLD };
        self.panel(
            rect(
                x + half * (left + right) * 0.5,
                rail,
                (right - left) * half,
                13.,
            ),
            gate,
            6.,
        );
        for (offset, side) in [(left, -1.), (right, 1.)] {
            let pole = x + offset * half;
            self.panel(rect(pole, rail - 3., 4., 33.), gate, 2.);
            self.panel(rect(pole + side * 7., rail - 14., 15., 10.), gate, 2.);
        }
        if (s.x - s.aim).abs() > 0.06 {
            self.panel(rect(x + s.aim * half, rail, 10., 24.), MINT, 5.);
        }
        let player = x + s.x * half;
        self.panel(rect(player, rail, 30., 30.), NAVY, 15.);
        self.panel(rect(player, rail, 22., 22.), WHITE, 11.);
        // Show the crossing time separately from progress to the finish.
        if !ready {
            let remaining = (s.eta / 3.).clamp(0., 1.);
            let w = half * 2. * remaining;
            if w > 1. {
                self.panel(rect(x, rail + 19., w, 4.), MINT, 2.);
            }
        }
    }

    pub(super) fn keeper(&mut self, s: rules::KeeperState, ready: bool) {
        self.score("Отбито", s.saves, s.total, GREEN);
        let g = self.g;
        let rival = if let Some(ghost) = &g.ghost {
            Some(("Призрак", ghost.hits_at(g.session.tick)))
        } else {
            g.session.best_rival_saves().map(|hits| ("Соперник", hits))
        };
        if let Some((label, n)) = rival {
            let row = rect(if self.wide { 104. } else { self.center }, 161., 186., 33.);
            self.panel(row, DARK, 11.);
            self.text(row, format!("{label}   {n}/{}", s.total), 17., MINT);
        }
        let x = self.center;
        let y = self.h - if self.wide { 46. } else { 65. };
        let step = (g.area.size.x / 3.).min(150.);
        let (hint, color) = if ready {
            ("Отбивай мячи в трёх зонах", WHITE)
        } else if s.feedback > 0 {
            ("Отбито!", GREEN)
        } else if s.feedback < 0 {
            ("Гол! Попробуй ещё", MISS)
        } else if s.target.is_none() {
            ("Следи за мячом", WHITE)
        } else if s.target == s.choice {
            ("На месте", GREEN)
        } else {
            (
                match s.target {
                    Some(-1) => "Влево!",
                    Some(1) => "Вправо!",
                    _ => "В центр!",
                },
                GOLD,
            )
        };
        let msg = if self.wide {
            rect(g.area.size.x - 124., 115., 224., 61.)
        } else {
            rect(x, y - 84., (step * 3. - 40.).min(378.), 62.)
        };
        self.panel(msg, DARK, 17.);
        let show_time = !ready && s.can_move && s.eta > 0.;
        self.text(
            rect(
                msg.center().x,
                msg.center().y - if show_time { 5. } else { 0. },
                msg.width() - 12.,
                42.,
            ),
            hint,
            22.,
            color,
        );
        if show_time {
            let full = msg.width() - 40.;
            let len = (s.eta / 2.6).clamp(0., 1.) * full;
            self.panel(
                rect(msg.center().x, msg.center().y + 17., full, 5.),
                CARD,
                3.,
            );
            self.panel(
                rect(msg.center().x, msg.center().y + 17., len.max(1.), 5.),
                color,
                3.,
            );
        }
        if ready {
            self.button(rect(x, y, 340., 70.), "Начать", Act::Jump, GOLD);
            return;
        }
        for (lane, name) in [(-1, "Влево"), (0, "Центр"), (1, "Вправо")] {
            let cx = x + lane as f32 * step;
            let btn = rect(cx, y, step - 17., 70.);
            let picked = s.choice == Some(lane);
            let incoming = s.target == Some(lane);
            if s.can_move {
                let tint = if picked {
                    MINT
                } else if incoming {
                    GOLD
                } else {
                    CARD
                };
                self.button(btn, name, Act::Guard(lane), tint);
                if incoming {
                    self.panel(rect(cx, y - 26., step - 56., 5.), NAVY, 3.);
                }
            } else {
                let color = if incoming && s.feedback > 0 {
                    GREEN
                } else if incoming {
                    MISS
                } else {
                    SOFT
                };
                self.panel(btn, NAVY, 17.);
                self.text(btn, name, 22., color);
            }
        }
    }
}
