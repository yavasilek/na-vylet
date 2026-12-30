use super::*;
use bevy::{
    input::{
        mouse::{MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    window::{AppLifecycle, WindowFocused},
};
#[derive(Clone, Copy)]
pub struct Area {
    pub size: Vec2,
    // Full perspective viewport in the same coordinates as HUD hit regions.
    pub viewport: Rect,
    pub origin: Vec2,
    pub scale: f32,
    pub split: Option<(UVec2, UVec2)>,
}
impl Default for Area {
    fn default() -> Self {
        Self {
            size: Vec2::new(410., 800.),
            viewport: Rect::new(0., 0., 410., 800.),
            origin: Vec2::ZERO,
            scale: 1.,
            split: None,
        }
    }
}
impl Area {
    pub(super) fn fit(window: &Window, insets: [u32; 4]) -> Self {
        let [l, t, r, b] = insets.map(|x| x as f32 / window.scale_factor());
        let size = Vec2::new(window.width() - l - r, window.height() - t - b).max(Vec2::ONE);
        // Losing the surface can temporarily leave only a single pixel.
        // Keep the logical canvas large enough for the pause panel even then.
        let scale = if size.x > size.y * 1.15 {
            (size.x / 790.).min(size.y / 416.)
        } else {
            (size.x / 410.).min(size.y / 744.)
        }
        .min(2.);
        let split = if l.max(r) > window.width() / 3. || t.max(b) > window.height() / 3. {
            let start = UVec2::new(insets[0], insets[1]);
            let pixels = UVec2::new(window.physical_width(), window.physical_height());
            let bounds = pixels.saturating_sub(UVec2::new(insets[2], insets[3]));
            (bounds.x > start.x && bounds.y > start.y).then(|| (start, bounds - start))
        } else {
            None
        };
        Self {
            size: size / scale,
            viewport: if split.is_some() {
                Rect::from_corners(Vec2::ZERO, size / scale)
            } else {
                Rect::from_corners(-Vec2::new(l, t) / scale, (size + Vec2::new(r, b)) / scale)
            },
            origin: Vec2::new(l, t),
            scale,
            split,
        }
    }
    fn local(&self, p: Vec2) -> Vec2 {
        (p - self.origin) / self.scale
    }
}

#[derive(Clone, Copy)]
pub struct Touch {
    pub id: u64,
    pub start: Vec2,
    pub at: Vec2,
    pub action: Option<Act>,
    pub moved: bool,
    pub since: f32,
}
#[derive(Default)]
pub struct Controls {
    pub stick: Option<Touch>,
    floor_press: Option<(u32, u8)>,
    // Several quick taps on a corner must produce several quarter turns.
    tile_queue: std::collections::VecDeque<u8>,
    pub(super) cursor: Option<usize>,
    // Keep the last thumb position until physics samples it, even for a very short tap.
    ski_target: Option<f32>,
    // A release carries its own position even if no render tick saw the drag.
    cast_at: Option<f32>,
    // A golf shot is a destination in world space, independent of stick axes.
    shot: Option<[f32; 2]>,
    golf_cursor: Option<[f32; 2]>,
    trace: std::collections::VecDeque<(f32, [f32; 2])>,
    pub press: Option<Touch>,
    pub next: Input,
    pub hint_until: f32,
    pub keys: Vec2,
    pub space: bool,
}
fn dead(v: Vec2) -> Vec2 {
    let len = v.length();
    if len <= 0.12 {
        Vec2::ZERO
    } else {
        v.normalize() * ((len - 0.12) / 0.88).min(1.)
    }
}
impl Controls {
    pub fn axes(&self) -> Vec2 {
        if self.keys != Vec2::ZERO {
            return self.keys;
        }
        if let Some(t) = self.stick {
            let d = (t.at - t.start) / 62.;
            return dead(Vec2::new(d.x, -d.y));
        }
        Vec2::ZERO
    }
    pub(super) fn take(&mut self) -> Input {
        let axes = self.axes();
        let mut i = std::mem::take(&mut self.next);
        if let Some(tile) = self.tile_queue.pop_front() {
            i.tile = Some(tile);
        }
        i.held |= self.stick.is_some() || self.space || self.keys != Vec2::ZERO;
        i.x = axes.x;
        i.forward = axes.y;
        i
    }
}
pub(super) fn ski_span(area: Area) -> f32 {
    (area.size.x * 0.5 - 50.).clamp(155., 236.)
}
fn ski_target(area: Area, x: f32) -> f32 {
    ((x - area.size.x * 0.5) / ski_span(area)).clamp(-1., 1.)
}
fn keeper_side(area: Area, x: f32) -> i8 {
    let view = floor::View::keeper(area);
    let center = view.project([0.; 3]).x;
    let right = view.project([rules::KeeperState::zone_x(1), 0., 0.]).x;
    let dx = x - center;
    if dx.abs() <= (right - center) * 0.5 {
        0
    } else if dx < 0. {
        -1
    } else {
        1
    }
}
fn start_only(g: &Game) -> bool {
    g.screen == Screen::Ready
        && matches!(
            g.session.arena,
            Arena::RopeRun
                | Arena::BallToss
                | Arena::GoalKeeper
                | Arena::TowerStack
                | Arena::FruitRush
                | Arena::CrystalBounce
        )
}
pub(super) fn pointer(g: &mut Game, ui: &hud::Hud, id: u64, point: Vec2, phase: TouchPhase) {
    let local = g.area.local(point);
    let zone = ui.hit(local);
    let start_only = start_only(g);
    match phase {
        TouchPhase::Started => {
            let t = Touch {
                id,
                start: local,
                at: local,
                action: zone,
                moved: false,
                since: g.clock,
            };
            if let Some(a) = zone {
                if a == Act::Preview && g.input.next.tap {
                    return;
                }
                if a == Act::Jump && g.session.penta_state().is_some() {
                    // A penta jump is a normal discrete contact. Retain the
                    // finger until release, including across a leg boundary.
                    if g.input.stick.is_none() {
                        g.input.stick = Some(t);
                        g.input.next.held = true;
                        penta_input(g, 0);
                    }
                } else if matches!(a, Act::Jump | Act::Preview | Act::Guard(_)) {
                    g.start();
                    if !start_only {
                        g.act(a);
                    }
                } else if g.input.press.is_none() {
                    g.input.press = Some(t);
                }
            } else if matches!(g.screen, Screen::Ready | Screen::Run) {
                let arena = g.session.arena;
                let stick = matches!(
                    arena,
                    Arena::LavaRise
                        | Arena::ChaseMaze
                        | Arena::SymbolFloor
                        | Arena::StarHunt
                        | Arena::IceSlalom
                        | Arena::MoonLanding
                        | Arena::PowerGrid
                        | Arena::SeaTreasure
                        | Arena::FindPairs
                        | Arena::FireCrew
                        | Arena::IcePenguin
                        | Arena::RescueBoat
                        | Arena::MiniGolf
                        | Arena::TrafficJam
                        | Arena::LightBeam
                        | Arena::CrystalBounce
                        | Arena::FlowerTrail
                        | Arena::FruitRush
                        | Arena::StopGo
                        | Arena::Pentasprint
                );
                if arena == Arena::LavaRise && local.y < g.area.size.y * 0.45 {
                    g.input.hint_until = g.clock + 1.;
                    return;
                }
                if g.input.stick.is_some() && stick {
                    return;
                }
                if let Some(state) = g.session.trail_state() {
                    let view = floor::View::circuit(g.area, state.size);
                    if let Some(i) = view.pick_circuit(local) {
                        g.input.cursor = None;
                        g.input.stick = Some(t);
                        trail_step(g, &state, i);
                    }
                    return;
                }
                if let Some(board) = g.session.beacon_state() {
                    let view = floor::View::circuit(g.area, board.size);
                    if let Some(i) = view.pick_circuit(local)
                        && board.can_turn(i)
                    {
                        g.input.cursor = None;
                        g.input.stick = Some(t);
                    }
                    return;
                }
                if arena == Arena::CrystalBounce {
                    // The entire width, including the area below the paddle, is
                    // available for steering without covering the ball.
                    if g.screen == Screen::Run {
                        g.input.stick = Some(t);
                        steer_paddle(g, local.x);
                    }
                    return;
                }
                if arena == Arena::FruitRush {
                    if g.screen == Screen::Run {
                        g.input.trace.clear();
                        g.input.stick = Some(t);
                        fruit_stroke(g, local, local);
                    }
                    return;
                }
                if arena == Arena::MiniGolf {
                    if g.input.shot.is_none() && golf_target(g, local).is_some() {
                        g.input.golf_cursor = None;
                        g.input.stick = Some(t);
                    }
                    return;
                }
                if let Some(board) = g.session.traffic_state() {
                    if board.ready
                        && g.input.next.tile.is_none()
                        && let Some(i) = floor::View::circuit(g.area, board.size).pick_car(local)
                        && board.cars[i as usize].is_some()
                    {
                        g.input.cursor = None;
                        g.input.stick = Some(t);
                    }
                    return;
                }
                if arena == Arena::IceCream {
                    // Only the four flavour buttons can start an order.
                    return;
                }
                if arena == Arena::RescueBoat {
                    g.start();
                    g.input.stick = Some(t);
                    steer_boat(g, local.x);
                    return;
                }
                if arena == Arena::IcePenguin {
                    // Wait for the direction before starting the clock.
                    g.input.stick = Some(t);
                    return;
                }
                if arena == Arena::FireCrew {
                    g.input.stick = Some(t);
                    g.input.cursor = None;
                    aim_hose(g, local);
                    return;
                }
                if let Some(board) = g.session.pairs_state() {
                    g.input.cursor = None;
                    if g.screen == Screen::Ready {
                        g.start();
                    } else if let Some(tile) =
                        floor::View::circuit(g.area, board.size).pick_circuit(local)
                        && board.can_pick(tile)
                    {
                        g.input.stick = Some(t);
                        g.input.tile_queue.push_back(tile);
                    }
                    return;
                }
                if let Some(board) = g.session.circuit_state() {
                    if let Some(tile) = floor::View::circuit(g.area, board.size).pick_circuit(local)
                    {
                        g.start();
                        g.input.stick = Some(t);
                        g.input.cursor = None;
                        g.input.tile_queue.push_back(tile);
                    }
                    return;
                }
                if let Some(state) = g.session.balloon_state() {
                    if state.can_pop
                        && g.input.next.tile.is_none()
                        && let Some(i) = floor::View::balloons(g.area).pick_balloon(local, &state)
                    {
                        g.start();
                        g.input.next.tile = Some(i);
                    }
                    return;
                }
                g.start();
                if start_only {
                    return;
                }
                if arena == Arena::GoalKeeper {
                    g.act(Act::Guard(keeper_side(g.area, local.x)));
                    return;
                }
                if arena == Arena::MemoryBridge {
                    bridge_input(g, if local.x < g.area.size.x * 0.5 { -1 } else { 1 });
                    return;
                }
                if stick {
                    g.input.stick = Some(t);
                    g.input.next.held = true;
                }
                if arena == Arena::SeaTreasure {
                    return;
                }
                if arena == Arena::IceSlalom {
                    g.input.ski_target = Some(ski_target(g.area, local.x));
                    return;
                }
                if arena == Arena::StarHunt {
                    g.input.floor_press = g.session.star_state().and_then(|state| {
                        floor::View::hunt(g.area)
                            .pick_star(local, &state)
                            .map(|index| (0, index))
                    });
                    return;
                }
                if arena == Arena::SymbolFloor {
                    g.input.floor_press = g.session.floor_state().and_then(|state| {
                        if state.remaining == 0 {
                            return None;
                        }
                        let index = floor::View::new(g.area, state.size).pick(local)?;
                        Some((state.wave, index))
                    });
                    return;
                }
                if arena == Arena::Pentasprint {
                    penta_input(g, if local.x < g.area.size.x * 0.5 { -1 } else { 1 });
                    return;
                }
                g.input.next.tap = true;
                g.input.next.side = if local.x < g.area.size.x * 0.5 { -1 } else { 1 };
            } else if g.screen == Screen::Home && g.input.press.is_none() {
                g.input.press = Some(t);
            }
        }
        TouchPhase::Moved => {
            if garden_move(g, id, local, false) {
                return;
            }
            if let Some(t) = g.input.stick.as_mut().filter(|t| t.id == id) {
                t.at = local;
                if g.session.arena == Arena::IceSlalom {
                    g.input.ski_target = Some(ski_target(g.area, local.x));
                }
                if t.at.distance(t.start) > 62. * 0.12 {
                    g.input.floor_press = None;
                }
            }
            if let Some(t) = g.input.stick.filter(|t| t.id == id) {
                if g.session.arena == Arena::CrystalBounce {
                    steer_paddle(g, local.x);
                } else if g.session.arena == Arena::RescueBoat {
                    steer_boat(g, local.x);
                } else if g.session.arena == Arena::FireCrew {
                    aim_hose(g, local);
                } else if g.session.arena == Arena::IcePenguin
                    && !t.moved
                    && local.distance(t.start) >= 19.
                {
                    g.input.stick = Some(Touch { moved: true, ..t });
                    slide(g, local - t.start);
                }
            }
            if let Some(t) = g.input.press.as_mut().filter(|t| t.id == id) {
                t.moved |= t.start.distance(local) > 10.;
                if t.moved && g.screen == Screen::Home {
                    g.scroll = (g.scroll + t.at.y - local.y).clamp(0., ui.max_scroll);
                }
                t.at = local;
            }
        }
        TouchPhase::Ended => {
            if garden_move(g, id, local, true) {
                return;
            }
            if let Some(t) = g.input.stick.filter(|t| t.id == id) {
                g.input.stick = None;
                if g.session.arena == Arena::MiniGolf {
                    if let Some(aim) = golf_target(g, local) {
                        shoot(g, aim);
                    }
                    return;
                }
                if let Some(board) = g.session.beacon_state() {
                    let view = floor::View::circuit(g.area, board.size);
                    if let Some(i) = view.pick_circuit(local)
                        && view.pick_circuit(t.start) == Some(i)
                    {
                        turn_mirror(g, &board, i);
                    }
                    return;
                }
                if let Some(board) = g.session.traffic_state() {
                    let view = floor::View::circuit(g.area, board.size);
                    if let Some(i) = view.pick_car(local)
                        && view.pick_car(t.start) == Some(i)
                    {
                        dispatch(g, i);
                    }
                    return;
                }
                if g.session.arena == Arena::CrystalBounce {
                    steer_paddle(g, local.x);
                } else if g.session.arena == Arena::RescueBoat {
                    steer_boat(g, local.x);
                }
                if !t.moved
                    && let Some(p) = g.session.penguin_state()
                {
                    let delta = local - t.start;
                    if delta.length() >= 19. {
                        slide(g, delta);
                    } else {
                        let view = floor::View::circuit(g.area, p.size);
                        let step = view.cell(1).x - view.cell(0).x;
                        let delta = local - view.project([p.x, 0.12, p.z]);
                        if delta.abs().max_element() >= step * 0.48 {
                            slide(g, delta);
                        }
                    }
                }
                if g.session.arena == Arena::IceSlalom {
                    g.input.ski_target = Some(ski_target(g.area, local.x));
                }
                if g.session.arena == Arena::SeaTreasure
                    && g.session.treasure_state().is_some_and(|s| s.can_aim)
                {
                    g.input.cast_at = Some(floor::View::treasure(g.area).boat_target(local.x));
                }
                // Only a live hold is movement on the signal track. A
                // press AND release between ticks must not trip a red light.
                if matches!(g.session.arena, Arena::StopGo | Arena::MoonLanding) {
                    g.input.next.held = false;
                }
                // Commit on release, never on a drag, hold across waves or
                // secondary contact. Keep a short tap until the next tick.
                if let Some((wave, index)) = g.input.floor_press.take()
                    && local.distance(t.start) <= 10.
                    && g.clock - t.since <= 0.4
                    && (g.session.arena == Arena::StarHunt
                        || g.session
                            .floor_state()
                            .is_some_and(|s| s.remaining > 0 && s.wave == wave))
                {
                    g.input.next.tile = Some(index);
                }
            }
            if g.input.press.is_some_and(|t| t.id == id) {
                let t = g.input.press.take().unwrap();
                if !t.moved
                    && t.action == zone
                    && let Some(a) = zone
                    && a != Act::Parents
                {
                    g.act(a);
                }
            }
        }
        TouchPhase::Canceled => {
            // A discarded second finger or an old Android contact must not
            // interrupt another finger's live hold or cancel a committed tap.
            if g.input.stick.is_some_and(|t| t.id == id) {
                g.input = default();
                g.pause_because(Some("Касание прервано"));
            } else if g.input.press.is_some_and(|t| t.id == id) {
                g.input.press = None;
            }
        }
    }
}
fn trail_step(g: &mut Game, state: &rules::TrailState, i: u8) {
    if !state.ready || g.input.tile_queue.len() >= 25 {
        return;
    }
    let head = g
        .input
        .tile_queue
        .back()
        .copied()
        .unwrap_or(state.path[state.count - 1]);
    if head != i && (g.screen == Screen::Run || state.can_visit(i)) {
        g.start();
        g.input.tile_queue.push_back(i);
    }
}

// Sample an entire stroke between touch events, even if the frame spans
// multiple fruit. A single tick can contain more than one short swipe.
fn fruit_stroke(g: &mut Game, from: Vec2, to: Vec2) {
    let Some(s) = g.session.fruit_state() else {
        return;
    };
    let view = floor::View::fruit(g.area);
    let a = view.fruit_point(from);
    let b = view.fruit_point(to);
    let delta = b - a;
    if g.input.trace.len() >= 10 {
        g.input.trace.pop_front();
    }
    g.input.trace.push_back((g.clock, b.to_array()));
    let mut mask = 0_u8;
    for (i, item) in s.fruits.iter().enumerate() {
        let Some(fruit) = item else { continue };
        if fruit.picked || fruit.y < 0. || fruit.y > 8. {
            continue;
        }
        let center = Vec2::new(fruit.x, fruit.y);
        let t = ((center - a).dot(delta) / delta.length_squared().max(1e-6)).clamp(0., 1.);
        if (a + t * delta).distance_squared(center) <= fruit.radius * fruit.radius {
            mask |= 1 << i;
        }
    }
    if mask != 0 {
        g.input.next.tile = Some(g.input.next.tile.unwrap_or(0x80) | mask);
    }
}

pub(super) fn fruit_trace(g: &Game) -> impl Iterator<Item = [f32; 2]> + '_ {
    g.input
        .trace
        .iter()
        .filter(|(time, _)| g.clock - *time <= 0.13)
        .map(|(_, p)| *p)
}

fn garden_move(g: &mut Game, id: u64, local: Vec2, ended: bool) -> bool {
    let Some(t) = g.input.stick.filter(|t| t.id == id) else {
        return false;
    };
    if let Some(state) = g.session.trail_state() {
        let view = floor::View::circuit(g.area, state.size);
        if let Some(i) = view.pick_circuit(local)
            && view.pick_circuit(t.at) != Some(i)
        {
            // Wait for a deliberate crossing. A slight diagonal drift across
            // the edge of a neighbouring flower must not undo a long path.
            let step = view.cell(1).x - view.cell(0).x;
            if !ended && (local - view.cell(i as usize)).abs().max_element() > step * 0.41 {
                return true;
            }
            if state.can_drag(g.input.tile_queue.iter().copied(), i) {
                trail_step(g, &state, i);
            }
        }
    } else if g.session.arena == Arena::FruitRush {
        if t.at != local {
            fruit_stroke(g, t.at, local);
        }
    } else {
        return false;
    }
    g.input.stick = (!ended).then_some(Touch { at: local, ..t });
    true
}

fn golf_target(g: &Game, point: Vec2) -> Option<[f32; 2]> {
    let s = g.session.golf_state()?;
    if !s.can_shoot {
        return None;
    }
    let view = floor::View::golf(g.area);
    let [x, z] = crate::world::golf_flag(s.cup);
    let flag = view.project([x, 0.2, z]);
    let unit = view.project([1., 0.2, 0.]).x - view.project([0., 0.2, 0.]).x;
    if (point - flag)
        .abs()
        .cmple(Vec2::new(0.5, 0.45) * unit)
        .all()
    {
        return Some(s.cup);
    }
    let target = view.golf_point(point)?;
    if Vec2::from(target).distance(Vec2::from(s.cup)) <= s.cup_radius {
        return Some(s.cup);
    }
    Some(s.clamp_target(target))
}
pub(crate) fn golf_aim(g: &Game) -> Option<[f32; 2]> {
    if let Some(t) = g.input.stick {
        golf_target(g, t.at)
    } else {
        g.input.golf_cursor
    }
}
fn shoot(g: &mut Game, target: [f32; 2]) {
    if g.input.shot.is_none()
        && let Some(state) = g.session.golf_state()
        && state.can_shoot
        && Vec2::from(target).distance(Vec2::from(state.ball)) > 0.06
    {
        g.start();
        g.input.golf_cursor = None;
        g.input.shot = Some(target);
    }
}
fn dispatch(g: &mut Game, i: u8) {
    if g.input.next.tile.is_none()
        && let Some(board) = g.session.traffic_state()
        && board.ready
        && board.cars[i as usize].is_some()
    {
        g.start();
        g.input.next.tile = Some(i);
    }
}
fn turn_mirror(g: &mut Game, board: &rules::BeaconState, i: u8) {
    if board.can_turn(i) && g.input.next.tile.is_none() {
        g.start();
        g.input.next.tile = Some(i);
    }
}

fn steer_paddle(g: &mut Game, x: f32) {
    let view = floor::View::golf(g.area);
    let left = view.project([-4., 0.2, 0.]).x;
    let right = view.project([4., 0.2, 0.]).x;
    g.input.next.tile = Some(((x - left) * 100. / (right - left)).round().clamp(0., 100.) as u8);
}

fn steer_boat(g: &mut Game, x: f32) {
    let aim = floor::View::treasure(g.area).boat_target(x);
    g.input.next.tile = Some(((aim + 1.) * 50.).round() as u8);
}
fn aim_hose(g: &mut Game, point: Vec2) {
    if g.screen == Screen::Ready
        && let Some(f) = g.session.fire_state()
        && let Some(tile) =
            floor::View::treasure(g.area).pick_window(point, &f, g.session.assistance)
        && f.burning[tile as usize]
    {
        g.start();
    }
}
fn slide(g: &mut Game, delta: Vec2) {
    let dir = if delta.x.abs() > delta.y.abs() {
        if delta.x > 0. { 1 } else { 3 }
    } else if delta.y > 0. {
        2
    } else {
        0
    };
    queue_slide(g, dir);
}
fn queue_slide(g: &mut Game, dir: u8) {
    if let Some(p) = g.session.penguin_state()
        && (p.sliding || p.can_slide(dir))
    {
        g.start();
        // At most one buffered turn. Do not carry an old drag over a pause.
        g.input.next.tile = Some(dir);
    }
}
fn penta_input(g: &mut Game, side: i8) {
    use rules::PentaStage::*;
    if let Some(state) = g.session.penta_state()
        && state.armed
        && !g.input.next.tap
        && !state.transition
        && (state.stage == Rope || (state.stage == Choice && side != 0))
    {
        g.input.next.tap = true;
        g.input.next.side = if state.stage == Choice { side } else { 0 };
    }
}
fn bridge_input(g: &mut Game, side: i8) {
    // A second contact in the same frame cannot replace a committed choice.
    // Consume the start gesture on Pro without choosing a lane during preview.
    if side != 0
        && !g.input.next.tap
        && !g.input.next.preview
        && g.session.bridge_state().is_some_and(|state| state.can_tap)
    {
        g.input.next.tap = true;
        g.input.next.side = side;
    }
}
pub(super) fn parents_held(g: &Game) -> bool {
    g.input
        .press
        .is_some_and(|t| t.action == Some(Act::Parents) && !t.moved && g.clock - t.since >= 2.)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Events<'w, 's> {
    touch: MessageReader<'w, 's, TouchInput>,
    wheel: MessageReader<'w, 's, MouseWheel>,
    focus: MessageReader<'w, 's, WindowFocused>,
    lifecycle: MessageReader<'w, 's, AppLifecycle>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    logical: Res<'w, ButtonInput<bevy::input::keyboard::Key>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    exit: MessageWriter<'w, AppExit>,
}
pub fn step(
    mut g: ResMut<Game>,
    time: Res<Time<Real>>,
    window: Single<&Window>,
    ui: Res<hud::Hud>,
    mut ev: Events,
    mut suspended: Local<bool>,
) {
    let g = &mut *g;
    let (back, insets) = g.system.map(|f| f()).unwrap_or_default();
    g.area = Area::fit(&window, insets);
    let dt = time.delta_secs_f64();
    let mut interrupted = false;
    for e in ev.lifecycle.read() {
        match e {
            AppLifecycle::Suspended | AppLifecycle::WillSuspend => {
                *suspended = true;
                interrupted = true;
            }
            AppLifecycle::Running | AppLifecycle::WillResume => {
                *suspended = false;
                g.updater.resume();
            }
            _ => {}
        }
    }
    for e in ev.focus.read() {
        if !e.focused {
            interrupted = true;
        } else {
            g.updater.resume();
        }
    }
    g.updater.poll();
    let Some(dt) = g.begin_frame(interrupted || *suspended, dt) else {
        ev.touch.clear();
        ev.wheel.clear();
        return;
    };
    let keys = &ev.keys;
    use KeyCode::*;
    if back
        || keys.just_pressed(Escape)
        || keys.just_pressed(BrowserBack)
        || ev
            .logical
            .just_pressed(bevy::input::keyboard::Key::BrowserBack)
    {
        g.back();
        return;
    }
    if g.exit {
        ev.exit.write(AppExit::Success);
        return;
    }
    let scene = g.scene;
    for e in ev.touch.read() {
        if g.scene == scene {
            pointer(g, &ui, e.id, e.position, e.phase);
        }
    }
    if cfg!(not(target_os = "android")) && g.scene == scene {
        if let Some(pos) = window.cursor_position() {
            let id = u64::MAX;
            if ev.mouse.just_pressed(MouseButton::Left) {
                pointer(g, &ui, id, pos, TouchPhase::Started);
            }
            if ev.mouse.pressed(MouseButton::Left) {
                pointer(g, &ui, id, pos, TouchPhase::Moved);
            }
            if ev.mouse.just_released(MouseButton::Left) {
                pointer(g, &ui, id, pos, TouchPhase::Ended);
            }
        } else if ev.mouse.just_released(MouseButton::Left) {
            g.input = default();
        }
        for e in ev.wheel.read() {
            if g.screen == Screen::Home {
                let dy = if e.unit == MouseScrollUnit::Line {
                    e.y * 56.
                } else {
                    e.y / g.area.scale
                };
                g.scroll = (g.scroll - dy).clamp(0., ui.max_scroll);
            }
        }
    }
    if parents_held(g) {
        g.act(Act::Parents);
        return;
    }
    if scene != g.scene {
        return;
    }
    if keys.just_pressed(Enter) {
        match g.screen {
            Screen::Home => g.race(),
            Screen::Pause => g.act(Act::Resume),
            Screen::Result if stage() >= 3 && g.session.next_arena().is_some() => g.act(Act::Next),
            Screen::Result => g.act(Act::Repeat),
            _ => {}
        }
    }
    if matches!(g.screen, Screen::Ready | Screen::Run) {
        let axis = |a, b| i32::from(keys.pressed(a) || keys.pressed(b)) as f32;
        let x = axis(KeyD, ArrowRight) - axis(KeyA, ArrowLeft);
        let y = axis(KeyW, ArrowUp) - axis(KeyS, ArrowDown);
        let side = if keys.any_just_pressed([KeyA, ArrowLeft]) {
            -1
        } else if keys.any_just_pressed([KeyD, ArrowRight]) {
            1
        } else {
            0
        };
        let grid = g
            .session
            .circuit_state()
            .map(|b| (b.size, b.start))
            .or_else(|| {
                g.session
                    .beacon_state()
                    .map(|s| (s.size, s.mirrors.trailing_zeros() as usize))
            })
            .or_else(|| {
                g.session
                    .trail_state()
                    .map(|s| (s.size, s.path[s.count - 1] as usize))
            })
            .or_else(|| {
                g.session
                    .pairs_state()
                    .map(|b| (b.size, b.mask.trailing_zeros() as usize))
            });
        if let Some(s) = g.session.golf_state() {
            if s.can_shoot && g.input.stick.is_none() {
                let mut p = Vec2::from(g.input.golf_cursor.unwrap_or(s.ball));
                if x != 0. || y != 0. {
                    p += Vec2::new(x, -y) * dt as f32 * 4.5;
                    g.input.golf_cursor = Some(s.clamp_target(p.to_array()));
                }
                if keys.just_pressed(Space)
                    && let Some(aim) = g.input.golf_cursor
                {
                    shoot(g, aim);
                }
            }
        } else if let Some(board) = g.session.traffic_state() {
            let dy = i32::from(keys.any_just_pressed([KeyS, ArrowDown]))
                - i32::from(keys.any_just_pressed([KeyW, ArrowUp]));
            if side != 0 || dy != 0 || keys.just_pressed(Space) {
                let n = board.size;
                let i = g.input.cursor.unwrap_or(0);
                let col = (i % n).saturating_add_signed(side as isize).min(n - 1);
                let row = (i / n).saturating_add_signed(dy as isize).min(n - 1);
                g.input.cursor = Some(row * n + col);
                if keys.just_pressed(Space) {
                    dispatch(g, (row * n + col) as u8);
                }
            }
        } else if let Some(s) = g.session.fruit_state() {
            if g.screen == Screen::Ready && keys.just_pressed(Space) {
                g.start();
            } else if g.screen == Screen::Run {
                for (i, k) in [Digit1, Digit2, Digit3, Digit4].into_iter().enumerate() {
                    if keys.just_pressed(k)
                        && let Some(f) = s.fruits[i]
                        && !f.picked
                    {
                        let p = floor::View::fruit(g.area).project([f.x, f.y, 0.]);
                        fruit_stroke(g, p, p);
                    }
                }
            }
        } else if g.session.arena == Arena::IceCream {
            if let Some(index) = [Digit1, Digit2, Digit3, Digit4]
                .into_iter()
                .position(|key| keys.just_pressed(key))
            {
                g.act(Act::Scoop(index as u8));
            }
        } else if matches!(g.session.arena, Arena::RescueBoat | Arena::CrystalBounce) {
            if x != 0. || keys.just_pressed(Space) {
                g.start();
            }
        } else if g.session.arena == Arena::IcePenguin {
            if keys.any_just_pressed([KeyW, ArrowUp]) {
                queue_slide(g, 0);
            } else if keys.any_just_pressed([KeyS, ArrowDown]) {
                queue_slide(g, 2);
            } else if side != 0 {
                queue_slide(g, if side > 0 { 1 } else { 3 });
            }
        } else if let Some(f) = g.session.fire_state() {
            let dy = i32::from(keys.any_just_pressed([KeyS, ArrowDown]))
                - i32::from(keys.any_just_pressed([KeyW, ArrowUp]));
            if side != 0 || dy != 0 || keys.just_pressed(Space) {
                let i = g.input.cursor.unwrap_or(4);
                let col = (i % 3).saturating_add_signed(side as isize).min(2);
                let row = (i / 3).saturating_add_signed(dy as isize).min(2);
                g.input.cursor = Some(3 * row + col);
            }
            if keys.pressed(Space) && g.input.cursor.is_some_and(|i| f.burning[i]) {
                g.start();
            }
        } else if let Some((n, first)) = grid {
            let cursor = g.input.cursor.unwrap_or(first);
            let dy = i32::from(keys.any_just_pressed([KeyS, ArrowDown]))
                - i32::from(keys.any_just_pressed([KeyW, ArrowUp]));
            if dy != 0 || side != 0 || keys.just_pressed(Space) {
                let col = (cursor % n).saturating_add_signed(side as isize).min(n - 1);
                let row = (cursor / n).saturating_add_signed(dy as isize).min(n - 1);
                let tile = row * n + col;
                g.input.cursor = Some(tile);
                if keys.just_pressed(Space) {
                    if let Some(trail) = g.session.trail_state() {
                        trail_step(g, &trail, tile as u8);
                    } else if let Some(board) = g.session.beacon_state() {
                        turn_mirror(g, &board, tile as u8);
                    } else {
                        g.start();
                        if g.session
                            .pairs_state()
                            .is_none_or(|b| b.can_pick(tile as u8))
                        {
                            g.input.tile_queue.push_back(tile as u8);
                        }
                    }
                }
            }
        } else if let Some(sea) = g.session.treasure_state() {
            if side != 0 || keys.just_pressed(Space) {
                g.start();
                if sea.can_aim && keys.just_pressed(Space) {
                    g.input.cast_at = Some(sea.boat);
                }
            }
        } else if keys.any_just_pressed([Space, KeyW, ArrowUp, ArrowDown, KeyS]) || side != 0 {
            let start_only = start_only(g);
            g.start();
            if let Some(b) = g.session.balloon_state() {
                if b.can_pop && g.input.next.tile.is_none() {
                    let mut order = [0usize, 1, 2];
                    order.sort_by(|&i, &j| b.positions[i][0].total_cmp(&b.positions[j][0]));
                    g.input.next.tile = Some(order[(side + 1) as usize] as u8);
                }
            } else if g.session.arena == Arena::GoalKeeper {
                if !start_only {
                    g.act(Act::Guard(side));
                }
            } else if g.session.arena == Arena::MemoryBridge {
                bridge_input(g, side);
            } else if g.session.arena == Arena::Pentasprint {
                if keys.just_pressed(Space) || side != 0 {
                    penta_input(g, side);
                }
            } else if !start_only
                && (keys.just_pressed(Space) || (side != 0 && g.session.arena != Arena::BallToss))
            {
                g.input.next.tap = true;
                g.input.next.side = side;
            }
        }
        g.input.space = keys.pressed(Space);
        g.input.keys = Vec2::new(x, y);
    }
    advance(g, dt);
}
pub(super) fn advance(g: &mut Game, dt: f64) {
    if g.screen == Screen::Run {
        g.accumulator += dt;
        while g.accumulator >= 1. / 60. && g.screen == Screen::Run {
            g.accumulator -= 1. / 60.;
            let mut input = g.input.take();
            if g.session.arena == Arena::MiniGolf {
                input = if let Some([x, z]) = g.input.shot.take() {
                    Input {
                        tap: true,
                        x,
                        forward: z,
                        ..default()
                    }
                } else {
                    default()
                };
            } else if g.session.arena == Arena::CrystalBounce {
                let dx = g.input.keys.x;
                if dx != 0.
                    && g.input.stick.is_none()
                    && input.tile.is_none()
                    && let Some(s) = g.session.crystal_state()
                {
                    input.tile =
                        Some((50. + s.paddle * 12.5 + dx * 2.).round().clamp(0., 100.) as u8);
                }
            } else if let Some(s) = g.session.boat_state() {
                let dx = g.input.keys.x;
                if dx != 0. && g.input.stick.is_none() && input.tile.is_none() {
                    input.tile = Some((s.boat * 100. + dx * 2.).round().clamp(0., 100.) as u8);
                }
            } else if let Some(f) = g.session.fire_state() {
                let tile = if let Some(t) = g.input.stick {
                    floor::View::treasure(g.area).pick_window(t.at, &f, g.session.assistance)
                } else if g.input.space {
                    g.input.cursor.map(|i| i as u8)
                } else {
                    None
                };
                input = Input {
                    tile,
                    held: tile.is_some(),
                    ..default()
                };
            } else if let Some(s) = g.session.treasure_state() {
                let cast = g.input.cast_at.take();
                let drag = g
                    .input
                    .stick
                    .map(|t| floor::View::treasure(g.area).boat_target(t.at.x));
                let dx = g.input.keys.x;
                input = Input {
                    x: cast
                        .or(drag)
                        .unwrap_or_else(|| (s.boat + dx * 0.023).clamp(-1., 1.)),
                    held: cast.is_none() && (drag.is_some() || dx != 0.),
                    tap: cast.is_some(),
                    ..default()
                };
            } else if let Some(s) = g.session.slalom_state() {
                let keys = g.input.keys;
                let steering = if keys.x != 0. {
                    Some((s.aim + keys.x * 0.05).clamp(-1., 1.))
                } else if g.input.space || keys.y != 0. {
                    Some(0.)
                } else {
                    g.input.ski_target.take()
                };
                input = Input {
                    held: steering.is_some(),
                    x: steering.unwrap_or_default(),
                    ..default()
                };
            }
            g.tick(input);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimizing_or_losing_surface_keeps_a_valid_canvas() {
        for (w, h) in [(1, 1), (96, 48), (940, 484), (432, 960)] {
            let win = Window {
                resolution: WindowResolution::new(w, h),
                ..default()
            };
            let a = Area::fit(&win, [0; 4]);
            assert!(a.scale > 0. && a.size.is_finite());
            assert!(a.size.x >= 409.9 && a.size.y >= 415.9);
            let hidden = Area::fit(&win, [w, h, 0, 0]);
            assert!(hidden.size.x >= 409.9 && hidden.size.y >= 743.9);
        }
    }
    #[test]
    fn radial_dead_zone_and_single_consumption() {
        assert_eq!(dead(Vec2::new(0.08, 0.08)), Vec2::ZERO);
        assert_eq!(dead(Vec2::new(0., 3.)), Vec2::Y);
        let mut c = Controls::default();
        c.next.tap = true;
        c.next.held = true;
        c.next.side = -1;
        assert!(c.take().tap);
        assert_eq!(c.take(), Input::default());
    }
}
