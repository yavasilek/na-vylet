use super::*;

const GREEN: u32 = 0x49f6a4;

impl Canvas<'_> {
    pub(super) fn boat(&mut self, s: rules::BoatState, ready: bool) {
        self.score("Спасено", s.saved, s.total, MINT);
        self.opponent(s.total);
        let (main, sub, colour) = if ready {
            if self.wide {
                ("Лови зайчат", "Веди катер", GOLD)
            } else {
                ("Подбери зайчат!", "Веди катер пальцем", GOLD)
            }
        } else if s.feedback > 0 {
            ("На борту!", "Так держать!", GREEN)
        } else if s.feedback < 0 {
            ("Мимо!", "Лови дальше", GOLD)
        } else if s.parcel.is_some() {
            ("Лови зайца", "Ящик пропусти", GOLD)
        } else if self.g.session.variant == 1 {
            ("Ветер!", "Следи за сносом", MINT)
        } else {
            ("К зайчонку!", "Веди катер", MINT)
        };
        self.prompt(main, sub, colour, None);
    }

    pub(super) fn cream(&mut self, s: rules::CreamState) {
        self.score("Заказы", s.served, s.total, MINT);
        self.opponent(s.total);
        let view = floor::View::treasure(self.g.area);
        for (wx, title) in [(-2., "Заказ"), (2., "Твой рожок")] {
            let at = view.project([wx, 7.91, 0.]);
            let r = rect(
                at.x,
                at.y.max(if self.wide { 96. } else { 195. }),
                116.,
                31.,
            );
            self.panel(r, NAVY, 14.);
            self.text(r, title, 17., WHITE);
        }
        let (title, colour) = if s.feedback < 0 {
            ("Другой вкус!", 0xffbaca)
        } else if s.scoops == s.layers {
            ("Готово!", GREEN)
        } else if s.scoops == 0 {
            ("Начни снизу", GOLD)
        } else {
            ("Ещё шарик!", WHITE)
        };
        let (x, y, w, h) = if self.wide {
            (self.g.area.size.x - 101., self.h * 0.5 + 36., 184., 224.)
        } else {
            (self.center, self.h - 82., 384., 136.)
        };
        self.panel(rect(x, y, w, h), DARK, 22.);
        let line_y = y - h * 0.5 + 23.;
        self.text(rect(x, line_y, w - 12., 38.), title, 23., colour);
        let columns = if self.wide { 2 } else { 4 };
        let pitch = (w - 16.) / columns as f32;
        for (i, tint) in crate::world::FLAVORS.iter().enumerate() {
            let cx = x + (i % columns) as f32 * pitch - (w - 16. - pitch) * 0.5;
            let cy = line_y + 62. + 86. * (i / columns) as f32;
            let action = Act::Scoop(i as u8);
            let down = self
                .g
                .input
                .press
                .is_some_and(|t| t.action == Some(action) && !t.moved);
            let lit = self.g.session.assistance && s.target == Some(i as u8);
            let d = pitch.min(86.) - 12.;
            let top = cy + if down { 3. } else { 0. };
            if lit {
                self.panel(rect(cx, cy, d + 12., d + 12.), WHITE, 24.);
            }
            self.panel(rect(cx, cy + 3., d, d - 2.), CARD, 18.);
            self.panel(rect(cx, top - 2., d, d - 4.), *tint, 18.);
            self.layer(rect(cx, top - 2., 54., 54.), Paint::Flavour(i), 0.);
            self.hits.push((rect(cx, cy, pitch - 3., 81.), action));
        }
    }
}
