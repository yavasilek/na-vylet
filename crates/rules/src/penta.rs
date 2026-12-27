use super::*;
const LENGTH: f32 = 15.;
const SPEED: f32 = 3.;
const MARK: f32 = 10.5;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Launch,
    Wall,
    Rope,
    Choice,
    Sprint,
}
impl Stage {
    fn prompt(self) -> &'static str {
        match self {
            Self::Launch => "Удерживай на зелёный",
            Self::Wall => "Сдвинь палец в проход",
            Self::Rope => "Отпусти, затем прыгай",
            Self::Choice => "Коснись нужной стороны",
            Self::Sprint => "Удерживай до сигнала",
        }
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Motion {
    stage: usize,
    start: u32,
    armed: bool,
    checked: bool,
    choice: i8,
}
#[derive(Clone, Debug)]
pub(super) struct Penta {
    stages: [Stage; 5],
    wall: i8,
    tile: i8,
    red_at: u32,
}
impl Penta {
    pub fn new(ctx: Context) -> Self {
        use Stage::*;
        let stages = match ctx.variant {
            1 => [Launch, Rope, Choice, Wall, Sprint],
            2 => [Launch, Choice, Wall, Rope, Sprint],
            _ => [Launch, Wall, Rope, Choice, Sprint],
        };
        Self {
            stages,
            wall: if ctx.variant == 1 { -1 } else { 1 },
            tile: if mix(ctx.seed, 55) % 2 == 0 { -1 } else { 1 },
            red_at: [150, 110, 185][ctx.variant as usize],
        }
    }
    fn stage(&self, r: &Runner) -> Stage {
        self.stages[r.penta.stage]
    }
    fn color(&self, ctx: Context, r: &Runner) -> PartKind {
        let elapsed = ctx.tick - r.penta.start;
        if self.stage(r) == Stage::Launch {
            return if elapsed < HZ {
                PartKind::Red
            } else {
                PartKind::Green
            };
        }
        if (self.red_at..self.red_at + 90).contains(&elapsed) {
            PartKind::Red
        } else if elapsed < self.red_at && elapsed + ctx.warning(ctx.choose(54, 36)) >= self.red_at
        {
            PartKind::Warning
        } else {
            PartKind::Green
        }
    }
    fn mistake(ctx: Context, r: &mut Runner, loss: LossReason) {
        if r.shield() {
            r.rescue_ticks = HZ;
            r.y = 0.75;
        } else {
            r.lose(ctx.tick, loss);
        }
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        if r.rescue_ticks > 0 {
            r.rescue_ticks -= 1;
            if r.rescue_ticks == 0 {
                r.y = 0.;
            }
            return;
        }
        let stage = self.stage(r);
        let elapsed = ctx.tick - r.penta.start;
        let beginning = r.penta.stage as f32 * LENGTH;
        let mark = beginning + MARK;
        let wrong = r.brain.wrong(r.penta.stage as u32);
        let before = r.s;
        let auto = !r.player();
        let mut moving = true;
        let mut target = 0.;
        if !input.held || auto {
            r.penta.armed = true;
        }
        match stage {
            Stage::Launch => {
                moving = if auto {
                    elapsed >= HZ + r.brain.reaction
                } else {
                    // The preview may explicitly ask the player to release
                    // before a discrete tap. Let the runner carry into it.
                    elapsed >= HZ && (input.held || LENGTH - r.s <= SPEED * 1.21)
                };
            }
            Stage::Wall => {
                if auto {
                    target = if wrong && r.s < mark - 0.75 {
                        0.
                    } else {
                        self.wall as f32 * 1.3
                    };
                } else {
                    let x = if input.held { input.x } else { 0. };
                    target = (r.d + x * SPEED * DT).clamp(-2.12, 2.12);
                }
            }
            Stage::Rope => {
                let eta = (mark - r.s) / SPEED * HZ as f32;
                let tap = if auto {
                    eta > 0. && eta <= if wrong { 36. } else { 18. }
                } else {
                    r.penta.armed && input.tap
                };
                jump::control(ctx, r, tap, eta);
            }
            Stage::Choice => {
                if auto && elapsed >= r.brain.reaction {
                    r.penta.choice = if wrong { -self.tile } else { self.tile };
                }
                if !auto && r.penta.armed && input.tap && !r.penta.checked {
                    r.penta.choice = input.side;
                }
                target = r.penta.choice as f32 * 1.1;
            }
            Stage::Sprint => {
                let red = (self.red_at..self.red_at + 90)
                    .contains(&elapsed)
                    .then(|| elapsed - self.red_at);
                let intent = if auto {
                    self.color(ctx, r) == PartKind::Green || wrong
                } else {
                    input.held
                };
                moving = signal::red_check(ctx, r, red, intent) && intent;
                r.s = r.s.max(beginning);
            }
        }
        if !r.alive {
            return;
        }
        r.d = approach(r.d, target, SPEED * DT);
        if moving {
            r.s += SPEED * DT;
        }
        if !r.penta.checked {
            let event = match stage {
                Stage::Wall
                    if r.s >= mark - 0.5 - AXIS_RADIUS && before <= mark + 0.5 + AXIS_RADIUS =>
                {
                    let hit = r.d * self.wall as f32 <= AXIS_RADIUS + 0.05;
                    r.penta.checked = hit;
                    if hit && r.shields > 0 {
                        r.d = self.wall as f32 * 1.2;
                    }
                    hit.then_some(LossReason::Wall)
                }
                Stage::Choice if r.s >= mark => {
                    r.penta.checked = true;
                    (r.d * self.tile as f32 <= AXIS_RADIUS || r.penta.choice != self.tile)
                        .then_some(LossReason::Glass)
                }
                Stage::Rope if jump::rope_collision(ctx, r, before, mark, 0.36) => {
                    r.penta.checked = true;
                    Some(LossReason::Rope)
                }
                _ => None,
            };
            if let Some(reason) = event {
                Self::mistake(ctx, r, reason);
            }
        }
        if stage == Stage::Sprint {
            r.crossing(ctx.tick, before, LENGTH * 5.);
        } else if r.s >= beginning + LENGTH {
            r.penta = Motion {
                stage: r.penta.stage + 1,
                start: ctx.tick,
                armed: !input.held,
                ..Default::default()
            };
            r.jump = Default::default();
            r.y = 0.;
        }
        r.line_pose();
    }
    pub fn hint(&self, ctx: Context, r: &Runner) -> String {
        let stage = self.stage(r);
        let local = r.s - r.penta.stage as f32 * LENGTH;
        if r.rescue_ticks > 0 {
            return "Страховка!".into();
        }
        if LENGTH - local <= SPEED * 1.21
            && let Some(next) = self.stages.get(r.penta.stage + 1)
        {
            return next.prompt().into();
        }
        match stage {
            Stage::Wall => {
                if self.wall < 0 {
                    "Уйди влево"
                } else {
                    "Уйди вправо"
                }
            }
            Stage::Rope if (MARK - local).abs() < 1.05 => "Прыгай!",
            Stage::Choice => {
                if self.tile < 0 {
                    "Нажми слева"
                } else {
                    "Нажми справа"
                }
            }
            Stage::Launch if self.color(ctx, r) == PartKind::Red => "Жди зелёный",
            Stage::Sprint => match self.color(ctx, r) {
                PartKind::Red => "Стой!",
                PartKind::Warning => "Отпусти палец",
                _ => "Беги к финишу",
            },
            _ => stage.prompt(),
        }
        .into()
    }
    pub fn parts(&self, ctx: Context, r: &Runner, out: &mut Vec<Part>) {
        out.push(Part::floor(0., -2.5 * LENGTH, 4.8, 5. * LENGTH + 7.));
        out.push(Part::finish(5. * LENGTH, 4.8));
        for (i, stage) in self.stages.iter().enumerate() {
            let start = i as f32 * LENGTH;
            let z = -start - MARK;
            out.push(Part::new(
                PartKind::Edge,
                [0., 0.015, -start],
                [4.8, 0.03, 0.1],
            ));
            match stage {
                Stage::Wall => out.push(Part::new(
                    PartKind::Wall,
                    [-1.175 * self.wall as f32, 0.775, z],
                    [2.45, 1.55, 1.],
                )),
                Stage::Rope => {
                    out.push(Part::new(PartKind::Rope, [0., 0.27, z], [4.8, 0.18, 0.18]))
                }
                Stage::Choice => {
                    for side in [-1, 1] {
                        let kind = if side == self.tile {
                            PartKind::Safe
                        } else {
                            PartKind::Glass
                        };
                        out.push(Part::new(
                            kind,
                            [side as f32 * 1.2, 0.03, z],
                            [2.3, 0.06, 2.3],
                        ));
                    }
                }
                _ => {
                    for x in [-2.4, 2.4] {
                        let kind = if r.penta.stage == i {
                            self.color(ctx, r)
                        } else {
                            PartKind::Edge
                        };
                        out.push(Part::new(
                            kind,
                            [x, 0.2, -start - LENGTH / 2.],
                            [0.15, 0.4, LENGTH],
                        ));
                    }
                }
            }
        }
    }
}
