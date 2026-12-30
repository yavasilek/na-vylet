use super::*;

impl Canvas<'_> {
    pub(super) fn beacon(&mut self, s: &rules::BeaconState, ready: bool) {
        self.score("Свет", s.score, s.total, MINT);
        self.opponent(s.total);
        self.board_cursor(s.size);
        let buoys = s.buoys.count_ones();
        let lit = (s.buoys & s.lit).count_ones();
        let lit_text = format!("Буйки  {lit}/{buoys}");
        let help = self.g.session.assistance;
        let main = if lit < buoys && (!ready || help) {
            lit_text.as_str()
        } else if ready && buoys > 0 {
            if self.wide {
                "Зажги буйки"
            } else {
                "Через буйки к кораблю"
            }
        } else if !self.wide && s.path.last().is_some_and(|i| s.rocks & (1 << i) != 0) {
            "Обойди скалу"
        } else if self.wide {
            "К кораблю!"
        } else {
            "Направь луч к кораблю"
        };
        let detail = match (self.wide, help) {
            (true, true) => "Жми на метку",
            (true, false) => "Жми на зеркала",
            (false, true) => "Коснись зеркала в жёлтой рамке",
            (false, false) => "Коснись зеркала, чтобы повернуть",
        };
        self.prompt(main, detail, if s.feedback > 0 { MINT } else { GOLD }, None);
    }

    pub(super) fn crystal(&mut self, s: &rules::CrystalState, ready: bool) {
        self.score("Кристаллы", s.broken, s.total, MINT);
        self.opponent(s.total);
        let variant = self.g.session.variant;
        if ready {
            let (x, y, w) = if self.wide {
                (self.g.area.size.x - 101., self.h * 0.5 + 36., 184.)
            } else {
                (self.center, self.h - 81., 352.)
            };
            self.panel(rect(x, y, w, 134.), DARK, 20.);
            let hint = if self.wide {
                "Отбей мяч!"
            } else {
                "Веди платформу под мяч"
            };
            self.text(rect(x, y - 34., w - 10., 43.), hint, 20., WHITE);
            self.button(rect(x, y + 24., w - 24., 62.), "Начать", Act::Jump, GOLD);
            return;
        }
        let (main, color) = if s.respawning {
            ("Новый мяч", GOLD)
        } else if matches!(s.feedback, 1 | 2) {
            ("Попадание!", MINT)
        } else if self.wide {
            ("Лови мяч!", GOLD)
        } else {
            ("Веди платформу", GOLD)
        };
        let hint = match (self.wide, variant) {
            (true, 1) => "По золотым ×2",
            (true, 2) => "Отскок от стен",
            (true, _) => "Веди пальцем",
            (false, 1) => "Золотым нужны два удара",
            (false, 2) => "Сталь отталкивает мяч",
            _ if self.g.session.assistance => "Веди платформу к метке",
            _ => "Край меняет угол отскока",
        };
        self.prompt(main, hint, color, None);
    }
}
