use super::*;
use rules::{PartKind, PentaStage, PentaState};

fn label(stage: PentaStage) -> &'static str {
    use PentaStage::*;
    match stage {
        Launch => "Разгон",
        Wall => "Стена",
        Rope => "Трос",
        Choice => "Плита",
        Sprint => "Спринт",
    }
}
impl Canvas<'_> {
    pub(super) fn penta(&mut self, state: PentaState, ready: bool, left: bool) {
        use PentaStage::*;
        let x = self.center;
        let h = self.h;
        let wide = self.wide;
        let cx = if wide { 150. } else { x };
        let cy = 113.;
        self.panel(rect(cx, cy, 272., 62.), DARK, 18.);
        let title = if let Some(next) = state.next.filter(|_| state.transition) {
            format!("Дальше   •   {}", label(next))
        } else {
            format!("{}  /  5    •    {}", state.leg, label(state.stage))
        };
        self.text(rect(cx, cy - 7., 245., 33.), title, 20., WHITE);
        for n in 1..=5 {
            let dx = cx + (n as f32 - 3.) * 49.;
            let y = cy + 16.;
            self.panel(
                rect(dx, y, 44., 6.),
                if n < state.leg { MINT } else { CARD },
                3.,
            );
            if n == state.leg {
                let width = (state.progress * 44.).max(6.);
                self.panel(rect(dx - 22. + width * 0.5, y, width, 6.), GOLD, 3.);
            }
        }
        let jumping = state.stage == Rope && !state.transition && state.progress < 0.70;
        let choice = state.stage == Choice && !state.transition && state.progress < 0.70;
        let cue_x = if wide { x * 2. - 192. } else { x };
        let cue_y = if wide {
            cy
        } else if jumping || choice {
            h - 139.
        } else {
            h - 67.
        };
        let light = state.light;
        let glyph = light.is_some() || (state.stage == Wall && !state.transition);
        let alert = state.stop || state.jump_now;
        let bg = if state.stop {
            0x881842
        } else if state.jump_now {
            0x04575e
        } else {
            DARK
        };
        self.panel(rect(cue_x, cue_y, 354., 58.), bg, 17.);
        if let Some(light) = light {
            let (tint, d) = match light {
                PartKind::Red => (0xff3654, 14.),
                PartKind::Warning => (GOLD, 8.),
                _ => (0x25e589, 18.),
            };
            let ax = cue_x - 148.;
            self.panel(rect(ax, cue_y, 37., 37.), tint, 19.);
            match light {
                PartKind::Red => self.panel(rect(ax, cue_y, d, d), DARK, 2.),
                PartKind::Warning => {
                    self.panel(rect(ax, cue_y - 4., 5., 14.), DARK, 2.);
                    self.panel(rect(ax, cue_y + 8., 5., 5.), DARK, 3.);
                }
                _ => {
                    self.bar(rect(ax, cue_y, 4., d), DARK, 0.);
                    for side in [-1., 1.] {
                        self.bar(rect(ax + side * 4., cue_y - 5., 11., 4.), DARK, side * 0.8);
                    }
                }
            }
        } else if glyph {
            self.arrow(cue_x - 146., cue_y, state.side, MINT);
        }
        let text = if ready {
            "Зажми и жди зелёный"
        } else {
            state.instruction
        };
        self.text(
            rect(
                cue_x + if glyph { 22. } else { 0. },
                cue_y,
                if glyph { 292. } else { 337. },
                48.,
            ),
            text,
            22.,
            if ready || alert || state.transition {
                GOLD
            } else {
                WHITE
            },
        );
        if jumping && state.armed {
            self.button(
                rect(if left { 70. } else { 2. * x - 70. }, h - 61., 111., 78.),
                if state.jump_now {
                    "Сейчас!"
                } else {
                    "Прыжок"
                },
                Act::Jump,
                if state.jump_now { MINT } else { GOLD },
            );
        }
        if choice {
            // Visual labels only: the entire corresponding half of the
            // play area handles the contact on press, exactly once.
            for side in [-1, 1] {
                let bx = x + side as f32 * if wide { 212. } else { 99. };
                let y = h - 60.;
                let active = state.chosen == side;
                let hint = state.side == side;
                let bg = if active {
                    GOLD
                } else if hint {
                    MINT
                } else {
                    CARD
                };
                let fg = if hint || active { NAVY } else { WHITE };
                self.panel(rect(bx, y, 185., 77.), bg, 18.);
                self.arrow(bx + side as f32 * 61., y, side, fg);
                self.text(
                    rect(bx - side as f32 * 16., y, 114., 45.),
                    if side < 0 {
                        "Слева"
                    } else {
                        "Справа"
                    },
                    22.,
                    fg,
                );
            }
        }
    }
}
