use super::*;
use rules::{PartKind, RopeState, SignalState};

const GREEN: u32 = 0x49f6a4;
const RED: u32 = 0xff4967;

impl Canvas<'_> {
    fn meter(&mut self, x: f32, y: f32, width: f32, part: f32, color: u32) {
        self.panel(rect(x, y, width, 7.), CARD, 4.);
        let fill = width * part.clamp(0., 1.);
        if fill > 0. {
            self.panel(rect(x - (width - fill) / 2., y, fill, 7.), color, 4.);
        }
    }

    fn lamp(&mut self, x: f32, y: f32, light: PartKind, color: u32) {
        self.panel(rect(x, y, 47., 47.), color, 24.);
        match light {
            PartKind::Red => {
                // Palm, thumb and four fingers. Recognizable in greyscale.
                self.panel(rect(x, y + 5., 21., 17.), NAVY, 7.);
                for (i, height) in [10., 13., 12., 8.].into_iter().enumerate() {
                    self.panel(
                        rect(
                            x - 8. + i as f32 * 5.3,
                            y - 2. - height / 2.,
                            4.4,
                            height + 3.,
                        ),
                        NAVY,
                        2.2,
                    );
                }
                self.bar(rect(x - 11., y + 4., 5., 15.), NAVY, -0.6);
            }
            PartKind::Warning => {
                self.panel(rect(x, y - 5., 7., 18.), NAVY, 3.);
                self.panel(rect(x, y + 10., 7., 7.), NAVY, 4.);
            }
            _ => {
                self.panel(rect(x, y, 6., 26.), NAVY, 3.);
                for side in [-1., 1.] {
                    self.bar(rect(x + side * 5.5, y - 6., 17., 6.), NAVY, side * 0.79);
                }
            }
        }
    }

    pub(super) fn signal_track(&mut self, s: SignalState, ready: bool) {
        let (color, word) = match s.light {
            PartKind::Red => (RED, "Стой!"),
            PartKind::Warning => (GOLD, "Отпусти!"),
            _ => (GREEN, "Беги!"),
        };
        let x = self.center;
        let y = self.h - 63.;
        if ready {
            self.panel(rect(x, y, 350., 75.), DARK, 22.);
            self.lamp(x - 136., y, PartKind::Green, GREEN);
            self.text(
                rect(x + 28., y - 13., 264., 32.),
                "Держи на зелёном",
                22.,
                WHITE,
            );
            self.text(
                rect(x + 28., y + 14., 264., 30.),
                "На жёлтом отпусти",
                20.,
                GOLD,
            );
            return;
        }
        let cx = if self.wide { 172. } else { x };
        let cy = 108.;
        self.panel(rect(cx, cy, 315., 60.), DARK, 18.);
        self.lamp(cx - 122., cy, s.light, color);
        let tenths = (s.remaining * 10).div_ceil(rules::HZ);
        self.text(rect(cx - 17., cy - 6., 151., 38.), word, 29., color);
        self.text(
            rect(cx + 100., cy - 7., 91., 38.),
            format!("{},{} с", tenths / 10, tenths % 10),
            23.,
            WHITE,
        );
        self.meter(
            cx + 26.,
            cy + 17.,
            230.,
            s.remaining as f32 / s.duration as f32,
            color,
        );
        let x = if self.wide { 170. } else { x };
        self.panel(rect(x, y, 294., 60.), DARK, 18.);
        let remaining = (s.length - s.distance).max(0.).ceil() as u32;
        let text = if s.penalized {
            "Страховка  •  −2 м".to_owned()
        } else {
            format!("До финиша   {remaining} м")
        };
        self.text(
            rect(x, y - 7., 269., 36.),
            text,
            21.,
            if s.penalized { GOLD } else { WHITE },
        );
        self.meter(x, y + 16., 255., s.distance / s.length, MINT);
    }

    pub(super) fn rope_track(&mut self, s: RopeState, ready: bool, left: bool) {
        let x = self.center;
        let w = 2. * x;
        let cy = self.h - 63.;
        let bx = if left { 73. } else { w - 73. };
        let tx = if self.wide {
            if left { w - 147. } else { 147. }
        } else {
            x + if left { 63. } else { -63. }
        };
        if !ready {
            let cx = if self.wide { 152. } else { x };
            self.panel(rect(cx, 113., 272., 60.), DARK, 18.);
            let title = if s.rescue {
                "Страховка!".to_owned()
            } else if s.boost {
                "Точно!   Ускорение".to_owned()
            } else {
                format!("Тросы    {} / {}", s.cleared, s.total)
            };
            self.text(
                rect(cx, 105., 253., 32.),
                title,
                21.,
                if s.rescue {
                    GOLD
                } else if s.boost {
                    GREEN
                } else {
                    WHITE
                },
            );
            let pitch = 242. / s.total as f32;
            for n in 0..s.total {
                let color = if n < s.cleared {
                    MINT
                } else if n == s.cleared {
                    GOLD
                } else {
                    CARD
                };
                self.panel(
                    rect(cx - 121. + pitch * (n as f32 + 0.5), 130., pitch - 4., 7.),
                    color,
                    4.,
                );
            }
        }
        let done = s.cleared == s.total;
        let (hint, tint) = if ready {
            ("Нажми для старта", WHITE)
        } else if s.rescue {
            ("Секунда отдыха", GOLD)
        } else if done {
            ("К финишу!", GREEN)
        } else if s.airborne {
            ("В прыжке", MINT)
        } else if s.jump_now {
            ("Прыгай!", GREEN)
        } else if s.warning && s.high {
            ("Высокий трос", GOLD)
        } else if s.warning {
            ("Трос близко", GOLD)
        } else {
            ("Жди сигнала", WHITE)
        };
        self.panel(rect(tx, cy, 249., 76.), DARK, 20.);
        let moving = s.warning && !s.rescue && !done && !s.airborne;
        self.text(rect(tx, cy - 12., 234., 37.), hint, 24., tint);
        if moving {
            self.meter(
                tx,
                cy + 17.,
                212.,
                s.approach,
                if s.jump_now { GREEN } else { GOLD },
            );
        } else {
            let note = if ready {
                "Потом нажми для прыжка"
            } else if s.rescue || s.airborne || done {
                "Бег автоматически"
            } else {
                "Прыжок по касанию"
            };
            self.text(rect(tx, cy + 15., 231., 28.), note, 16., SOFT);
        }
        if !s.rescue && !done {
            self.button(
                rect(bx, cy, 118., 80.),
                if ready {
                    "Старт"
                } else if s.jump_now {
                    "Сейчас!"
                } else {
                    "Прыжок"
                },
                Act::Jump,
                if s.jump_now { MINT } else { GOLD },
            );
        }
    }
}
