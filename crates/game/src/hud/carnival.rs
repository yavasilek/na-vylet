use super::*;

const HIT: u32 = 0x49f6a4;
const RETRY: u32 = 0xff98b6;

impl Canvas<'_> {
    pub(super) fn opponent(&mut self, total: usize) {
        let g = self.g;
        let other = if let Some(ghost) = &g.ghost {
            Some(("Призрак", ghost.hits_at(g.session.tick)))
        } else {
            g.session.best_rival_score().map(|n| ("Соперник", n))
        };
        if let Some((label, n)) = other {
            let row = rect(if self.wide { 104. } else { self.center }, 161., 186., 33.);
            self.panel(row, DARK, 11.);
            self.text(row, format!("{label}   {n}/{total}"), 17., MINT);
        }
    }

    pub(super) fn tower(&mut self, s: rules::TowerState, ready: bool) {
        self.score("Этажи", s.placed, s.total, HIT);
        self.opponent(s.total);
        let (x, y) = if self.wide {
            (self.g.area.size.x - 103., self.h - 73.)
        } else {
            (self.center, self.h - 95.)
        };
        let w = if self.wide { 184. } else { 340. };
        let (label, color) = match s.feedback {
            _ if ready => ("Начать", GOLD),
            1 => ("Есть этаж!", HIT),
            -1 => ("Ещё раз", RETRY),
            _ if s.dropping => ("Летит…", WHITE),
            _ if !s.can_drop => ("Отпусти", GOLD),
            _ if s.perfect => ("Точно!", GOLD),
            _ if s.aligned => ("Сбросить", MINT),
            _ => ("Сбросить", CARD),
        };
        self.panel(rect(x, y, w + 12., 121.), DARK, 20.);
        if ready {
            self.text(
                rect(x, y - 32., w, 40.),
                if self.wide {
                    "Ставь по центру"
                } else {
                    "Сбрасывай блок по центру"
                },
                19.,
                WHITE,
            );
        } else {
            let k = (w - 32.) / 9.;
            let cy = y - 30.;
            self.panel(rect(x, cy, 8. * k, 10.), CARD, 5.);
            self.panel(rect(x + s.target * k, cy, s.radius * k * 2., 15.), HIT, 5.);
            self.panel(rect(x + s.target * k, cy, 2. * k * s.snap, 15.), GOLD, 2.);
            if s.can_drop {
                self.panel(rect(x + s.aim * k, cy, 15., 29.), NAVY, 6.);
                self.panel(rect(x + s.aim * k, cy, 9., 23.), WHITE, 5.);
            }
        }
        let button = rect(x, y + 21., w - 10., 66.);
        if ready || s.can_drop {
            self.button(button, label, Act::Jump, color);
        } else {
            self.panel(button, NAVY, 16.);
            self.text(button, label, 22., color);
        }
    }

    pub(super) fn balloons(&mut self, s: rules::BalloonState) {
        self.score("Шары", s.popped, s.total, MINT);
        self.opponent(s.total);
        let view = floor::View::balloons(self.g.area);
        for (i, &pos) in s.positions.iter().enumerate() {
            if s.feedback > 0 && s.selected == Some(i as u8) {
                continue;
            }
            let p = view.project(pos);
            let size = (view.balloon_radius() * 1.03).clamp(39., 81.);
            self.symbol(p.x, p.y, s.symbols[i], size);
        }
        let (label, tint) = match s.feedback {
            1 => ("Есть!", HIT),
            -1 => ("Ещё раз", RETRY),
            _ if self.wide => ("Найди шар", WHITE),
            _ => ("Лопни такой шар", WHITE),
        };
        let (x, y) = if self.wide {
            (self.g.area.size.x - 102., self.h * 0.5)
        } else {
            (self.center, self.h - 77.)
        };
        let (sx, sy, tx, ty) = if self.wide {
            self.panel(rect(x, y, 178., 130.), DARK, 24.);
            (x, y + 18., x, y - 39.)
        } else {
            self.panel(rect(x, y, 330., 96.), DARK, 22.);
            (x + 109., y, x - 44., y)
        };
        self.panel(rect(sx, sy, 72., 72.), WHITE, 16.);
        self.symbol(sx, sy, s.target, 64.);
        self.text(
            rect(tx, ty, if self.wide { 166. } else { 225. }, 41.),
            label,
            22.,
            tint,
        );
    }
}
