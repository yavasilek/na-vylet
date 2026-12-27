use super::*;

#[derive(Debug, Clone, Default)]
pub(super) struct Motion {
    red_counted: bool,
}
#[derive(Debug, Clone, Copy)]
struct Phase {
    start: u32,
    red: u32,
    end: u32,
}
#[derive(Debug, Clone)]
pub(super) struct Signal {
    phases: Vec<Phase>,
    length: f32,
}

pub(super) fn red_check(ctx: Context, r: &mut Runner, red: Option<u32>, intent: bool) -> bool {
    if let Some(elapsed) = red {
        if !intent && !r.red.red_counted && elapsed >= ctx.choose(21, 11) {
            r.recharge(ctx);
        }
        if !r.red.red_counted && intent && elapsed >= ctx.choose(21, 11) {
            r.red.red_counted = true;
            if r.shield() {
                r.s = (r.s - 2.).max(0.);
                r.line_pose();
            } else {
                r.lose(ctx.tick, LossReason::Red);
            }
        }
        false
    } else {
        r.red.red_counted = false;
        true
    }
}
impl Signal {
    pub fn new(ctx: Context, runners: &mut [Runner]) -> Self {
        for r in runners {
            r.d = if r.player() { 0. } else { r.brain.side * 2.7 };
            r.line_pose();
        }
        let limit = ctx.choose(40, 36) * HZ;
        let length = ctx.choose(32., 48.);
        let min_green = (length / 3. * 1.25 * HZ as f32) as u32;
        for attempt in 0..=16 {
            let seed = mix(ctx.seed, 100 + attempt);
            let mut phases = Vec::new();
            let mut total = 0;
            let mut start = 0;
            while start < limit {
                let i = phases.len() as u64;
                let green = match ctx.variant {
                    1 => 120 + (mix(seed, i * 2) % 61) as u32,
                    2 => {
                        if i.is_multiple_of(2) {
                            240
                        } else {
                            120
                        }
                    }
                    _ => 120 + (mix(seed, i * 2) % 121) as u32,
                };
                // Keep the last candidate inside normal phase bounds, with
                // enough movement time even under the longer practice warning.
                let green = if attempt == 16 {
                    match ctx.variant {
                        1 => 180,
                        2 => green,
                        _ => 210,
                    }
                } else {
                    green
                };
                let red = start + green;
                let end = red + HZ + (mix(seed, i * 2 + 1) % (1 + 60 * (16 - attempt) / 16)) as u32;
                // The prompt asks for an immediate release at the first flash.
                // Count only time before that flash, not the full green phase.
                let warning = ctx.choose(68, 45);
                total += (red - warning).min(limit) - start;
                phases.push(Phase { start, red, end });
                start = end;
            }
            if total >= min_green {
                return Self { phases, length };
            }
        }
        unreachable!("bounded final candidate guarantees sufficient time")
    }
    fn phase(&self, tick: u32) -> (usize, Phase) {
        let period = self.phases.last().unwrap().end;
        let epoch = tick / period;
        let local = tick % period;
        let i = self.phases.partition_point(|p| p.end <= local);
        let mut p = self.phases[i];
        p.start += epoch * period;
        p.red += epoch * period;
        p.end += epoch * period;
        (i, p)
    }
    pub(super) fn light(&self, ctx: Context) -> PartKind {
        let (_, p) = self.phase(ctx.tick);
        if ctx.tick >= p.red {
            PartKind::Red
        } else if p.red - ctx.tick <= ctx.warning(ctx.choose(54, 36)) {
            PartKind::Warning
        } else {
            PartKind::Green
        }
    }
    pub fn step(&self, ctx: Context, r: &mut Runner, input: Input) {
        let (i, p) = self.phase(ctx.tick);
        let intent = if r.player() {
            input.held
        } else {
            ctx.tick >= p.start + r.brain.reaction
                && (ctx.tick + ctx.choose(54, 36) < p.red + r.brain.reaction
                    || r.brain.wrong(i as u32))
        };
        if red_check(ctx, r, ctx.tick.checked_sub(p.red), intent) && intent {
            let old = r.s;
            r.s += 3. * DT;
            r.crossing(ctx.tick, old, self.length);
            r.line_pose();
        }
    }
    pub fn hint(&self, ctx: Context) -> String {
        match self.light(ctx) {
            PartKind::Red => "Стоп! Замри",
            PartKind::Warning => "Отпусти палец",
            _ => "Удерживай и беги",
        }
        .into()
    }
    pub fn parts(&self, ctx: Context, out: &mut Vec<Part>) {
        let light = self.light(ctx);
        out.push(Part::floor(0., -self.length / 2., 7., self.length + 8.));
        out.push(Part::finish(self.length, 7.));
        for x in [-3.45, 3.45] {
            out.push(Part::new(
                light,
                [x, 0.04, -self.length / 2.],
                [0.14, 0.12, self.length],
            ));
            for gate in 1..=(self.length as u32 / 8) {
                out.push(Part::new(
                    light,
                    [x, 1.2, -8. * gate as f32],
                    [0.45, 2.4, 0.45],
                ));
            }
        }
        out.push(Part::new(light, [0., 2.8, -self.length], [3., 1.25, 0.25]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_signal_plan_survives_an_immediate_warning_release() {
        for seed in 0..100 {
            for variant in 0..3 {
                for rookie in [true, false] {
                    let mut ctx = Context {
                        seed,
                        variant,
                        rookie,
                        tick: 0,
                        free: false,
                        help: true,
                    };
                    let mut r = Runner::new(PLAYER, ctx);
                    let signal = Signal::new(ctx, std::slice::from_mut(&mut r));
                    let mut total = 0;
                    let limit = ctx.choose(40, 36) * HZ;
                    let warning = ctx.warning(ctx.choose(54, 36));
                    for p in &signal.phases {
                        assert!((120..=240).contains(&(p.red - p.start)));
                        assert!((60..=120).contains(&(p.end - p.red)));
                        total += (p.red - warning).min(limit) - p.start;
                    }
                    assert!(total as f32 * 3. * DT >= signal.length * 1.25 - 0.001);
                    for t in 1..=limit {
                        let held = signal.light(ctx) == PartKind::Green;
                        ctx.tick = t;
                        signal.step(
                            ctx,
                            &mut r,
                            Input {
                                held,
                                ..Input::default()
                            },
                        );
                        if !r.active() {
                            break;
                        }
                    }
                    assert!(r.finished, "{rookie} v{variant} seed={seed}");
                }
            }
        }
    }
    #[test]
    fn release_grace_and_first_rookie_foul_are_distinct() {
        for rookie in [true, false] {
            let ctx = Context {
                seed: 1,
                variant: 0,
                rookie,
                tick: 100,
                free: false,
                help: false,
            };
            let mut r = Runner::new(PLAYER, ctx);
            r.s = 10.;
            let delay = ctx.choose(21, 11);
            assert!(!red_check(ctx, &mut r, Some(delay - 1), true));
            assert!(r.alive && r.s == 10.);
            assert!(!red_check(ctx, &mut r, Some(delay), true));
            if rookie {
                assert!(r.alive && r.s == 8.);
                red_check(ctx, &mut r, Some(delay + 1), true);
                assert!(r.alive && r.s == 8.);
                red_check(ctx, &mut r, None, false);
                red_check(ctx, &mut r, Some(delay), true);
            }
            assert_eq!(r.lost, Some(LossReason::Red));
        }
    }
}
