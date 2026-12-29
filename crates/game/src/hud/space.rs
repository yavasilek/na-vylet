use super::*;

const GREEN: u32 = 0x49f6a4;
const CORAL: u32 = 0xff98b6;

impl Canvas<'_> {
    pub(super) fn lander(&mut self, s: rules::LanderState, ready: bool) {
        self.score("Посадки", s.landed, s.total, MINT);
        self.opponent(s.total);
        let (x, y, w) = if self.wide {
            (self.g.area.size.x - 108., self.h * 0.5 + 31., 194.)
        } else {
            (self.center, self.h - 88., 354.)
        };
        let safe = s.speed <= s.safe_speed;
        let status = if safe { GREEN } else { CORAL };
        let speed = format!("{:.1} м/с", s.speed.abs()).replace('.', ",");
        let height = format!("{:.1} м", s.altitude.max(0.)).replace('.', ",");
        let (label, tint) = match s.feedback {
            _ if ready => ("Начать", GOLD),
            1 => ("Мягко!", GREEN),
            -1 => ("Ещё раз", CORAL),
            _ if s.brake && s.thrust => ("Держи!", GOLD),
            _ if s.brake => ("Зажми!", GOLD),
            _ if s.thrust => ("Отпусти", MINT),
            _ => ("Снижаемся", CARD),
        };
        let hint = if ready {
            "Зажми, чтобы затормозить"
        } else if s.feedback < 0 {
            "Тормози перед посадкой"
        } else if s.feedback > 0 {
            "Посадка удалась"
        } else if s.brake {
            "Удерживай палец"
        } else if s.thrust {
            "Отпусти палец"
        } else {
            "Жди сигнала"
        };
        self.panel(
            rect(x, y, w, if self.wide { 221. } else { 148. }),
            DARK,
            21.,
        );
        let row = y - if self.wide { 82. } else { 49. };
        let dx = if self.wide { 0. } else { 79. };
        self.text(
            rect(x - dx, row, 144., 31.),
            format!("Высота  {height}"),
            17.,
            WHITE,
        );
        self.text(
            rect(x + dx, row + if self.wide { 31. } else { 0. }, 165., 32.),
            format!("Спуск  {speed}"),
            17.,
            status,
        );
        let rail = w - 44.;
        let cy = y - 27.;
        self.panel(rect(x, cy, rail, 8.), CARD, 4.);
        self.panel(rect(x - rail * 0.375, cy, rail * 0.25, 8.), GREEN, 4.);
        let frac = (s.speed / (4. * s.safe_speed)).clamp(0., 1.);
        self.panel(rect(x + rail * (frac - 0.5), cy, 7., 16.), WHITE, 4.);
        let bottom = if self.wide { y + 57. } else { y + 36. };
        let btn = rect(x, bottom, w - 24., if self.wide { 70. } else { 57. });
        let msg = if self.wide && ready {
            "Зажми для тяги"
        } else if self.wide && s.feedback < 0 {
            "Тормози раньше"
        } else {
            hint
        };
        self.text(
            rect(x, y + if self.wide { 0. } else { -10. }, w - 12., 30.),
            msg,
            18.,
            SOFT,
        );
        self.panel(btn, tint, 16.);
        self.text(btn, label, 26., if tint == CARD { WHITE } else { NAVY });
    }

    pub(super) fn circuit(&mut self, s: rules::CircuitState, ready: bool) {
        let n = s.size * s.size;
        self.score("Под током", s.powered, n, MINT);
        self.opponent(n);
        let (x, y, w) = if self.wide {
            (self.g.area.size.x - 101., self.h * 0.5 + 36., 184.)
        } else {
            (self.center, self.h - 68., 356.)
        };
        let (main, sub) = if s.lit {
            ("Есть свет!", "Лампа горит")
        } else if s.advice.is_some() {
            ("Следуй рамке", "Нажми на плитку")
        } else if s.needs_reroute() {
            ("Тупик", "Измени путь")
        } else if s.powered == n {
            ("Осталась лампа", "Поверни выход")
        } else if self.wide {
            ("Вращай плитки", "Зажги все клетки")
        } else if ready {
            ("Коснись плитки для поворота", "Соедини все плитки с лампой")
        } else {
            ("Веди ток от батареи к лампе", "Поверни все нужные плитки")
        };
        self.panel(rect(x, y, w, if self.wide { 145. } else { 92. }), DARK, 19.);
        self.text(
            rect(x, y - if self.wide { 38. } else { 18. }, w - 16., 36.),
            main,
            21.,
            GOLD,
        );
        self.text(
            rect(x, y + if self.wide { 0. } else { 17. }, w - 14., 34.),
            sub,
            18.,
            WHITE,
        );
        if self.wide {
            self.text(
                rect(x, y + 39., w - 16., 31.),
                format!("Ходы  {}", s.turns),
                18.,
                MINT,
            );
        }
        self.board_cursor(s.size);
    }
    pub(super) fn board_cursor(&mut self, size: usize) {
        if let Some(i) = self.g.input.cursor {
            let view = floor::View::circuit(self.g.area, size);
            let p = view.cell(i);
            let span = view.cell(1).x - view.cell(0).x - 5.;
            for d in [-0.5, 0.5] {
                self.panel(rect(p.x + d * span, p.y, 4., span), WHITE, 2.);
                self.panel(rect(p.x, p.y + d * span, span, 4.), WHITE, 2.);
            }
        }
    }
}
