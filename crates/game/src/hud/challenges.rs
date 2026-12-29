use super::*;

const GREEN: u32 = 0x49f6a4;

impl Canvas<'_> {
    pub(super) fn score(&mut self, label: &str, done: usize, total: usize, tint: u32) {
        let (x, y) = if self.wide {
            (104., 114.)
        } else {
            (self.center, 111.)
        };
        self.panel(rect(x, y, 186., 54.), NAVY, 16.);
        self.text(rect(x - 35., y - 6., 105., 34.), label, 18., WHITE);
        self.text(
            rect(x + 54., y - 6., 66., 36.),
            format!("{done}/{total}"),
            23.,
            tint,
        );
        let step = 156. / total as f32;
        for i in 0..total {
            let color = if i < done { tint } else { 0x594b90 };
            self.panel(
                rect(x - 78. + (i as f32 + 0.5) * step, y + 15., step - 4., 6.),
                color,
                3.,
            );
        }
    }

    pub(super) fn star_hunt(&mut self, state: rules::StarState) {
        let open = state.collected == state.total;
        self.score(
            "Звёзды",
            state.collected,
            state.total,
            if open { GREEN } else { GOLD },
        );
        let hint = if open && state.target.is_some() {
            "Бежим к порталу"
        } else if open {
            "Коснись портала"
        } else if state.target.is_some() {
            "Бежим к звезде"
        } else {
            "Коснись звезды или веди пальцем"
        };
        let r = rect(
            self.center,
            self.h - if self.wide { 29. } else { 52. },
            364.,
            46.,
        );
        self.panel(r, DARK, 16.);
        self.text(r, hint, 19., if open { GREEN } else { GOLD });
        if let Some(t) = self.g.input.stick
            && t.start.distance(t.at) > 62. * 0.12
        {
            self.stick(t);
        }
    }

    pub(super) fn ball_toss(&mut self, s: rules::TossState, ready: bool, left: bool) {
        self.score("Попадания", s.hits, s.total, GREEN);
        let game = self.g;
        let session = &game.session;
        let rival = if let Some(replay) = &game.ghost {
            Some(("Призрак", replay.hits_at(session.tick)))
        } else {
            session
                .runners
                .iter()
                .skip(1)
                .map(|r| r.s as usize)
                .max()
                .map(|n| ("Соперник", n))
        };
        if let Some((name, hits)) = rival {
            let x = if self.wide { 104. } else { self.center };
            let row = rect(x, 161., 186., 33.);
            self.panel(row, DARK, 11.);
            self.text(row, format!("{name}    {hits}/{}", s.total), 17., MINT);
        }
        let (x, y, width) = if self.wide {
            (self.center, self.h - 43., 336.)
        } else {
            (self.center, self.h - 148., 362.)
        };
        let tint = if s.feedback == -1 {
            0xff759b
        } else if s.on_target || s.feedback == 1 {
            GREEN
        } else {
            WHITE
        };
        let hint = if !s.can_throw {
            self.g.session.hint()
        } else {
            "Бросай в зелёной зоне".into()
        };
        self.panel(rect(x, y, width, 74.), DARK, 18.);
        self.text(rect(x, y - 17., width - 14., 33.), hint, 19., tint);
        let span = width * 0.5 - 21.;
        let rail = y + 14.;
        self.panel(rect(x, rail, span * 2., 14.), CARD, 7.);
        let a = (s.target - s.radius).max(-1.);
        let b = (s.target + s.radius).min(1.);
        self.panel(
            rect(x + (a + b) * span * 0.5, rail, (b - a) * span, 18.),
            GREEN,
            7.,
        );
        let cursor = x + s.aim * span;
        self.panel(rect(cursor, rail, 14., 34.), NAVY, 7.);
        self.panel(rect(cursor, rail, 8., 28.), WHITE, 4.);
        let button = if self.wide {
            rect(
                if left { 106. } else { self.center * 2. - 106. },
                self.h - 46.,
                182.,
                68.,
            )
        } else {
            rect(x, self.h - 57., width, 74.)
        };
        if s.can_throw {
            let label = if ready {
                "Начать"
            } else if s.on_target {
                "Бросай!"
            } else {
                "Бросок"
            };
            self.button(
                button,
                label,
                Act::Jump,
                if !ready && s.on_target { GOLD } else { MINT },
            );
        } else {
            self.panel(button, NAVY, 17.);
            self.text(button, format!("Бросок № {}", s.attempts), 21., SOFT);
        }
    }
}
