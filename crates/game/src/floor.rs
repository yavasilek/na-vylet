//! One perspective projection for framing the board and picking a tile.
//! Coordinates are in HUD units, including on panes beside a hinge.
use super::*;
use rules::FLOOR_CELL;

pub const COLORS: [u32; 4] = [0xe51b76, 0xf4860b, 0x5444d9, 0x009e80];
pub fn fov(aspect: f32) -> f32 {
    if aspect > 1.1 { 1.02 } else { 1.035 }
}

pub struct View {
    pub camera: Transform,
    center: Vec2,
    focal: f32,
    size: usize,
}
impl View {
    pub fn new(area: Area, size: usize) -> Self {
        Self::frame(area, size, size as f32 * FLOOR_CELL * 0.5)
    }
    pub fn hunt(area: Area) -> Self {
        Self::frame(area, 0, 5.25)
    }
    pub fn circuit(area: Area, size: usize) -> Self {
        Self::overhead(area, size, size as f32 * FLOOR_CELL + 2.52)
    }
    pub fn golf(area: Area) -> Self {
        Self::overhead(area, 0, 9.64)
    }
    pub fn keeper(area: Area) -> Self {
        let aspect = area.size.x / area.size.y;
        let center = area.viewport.center();
        let focal = area.viewport.height() * 0.5 / (fov(aspect) * 0.5).tan();
        let zoom = (0.575 / aspect).max(if aspect > 1.1 { 0.8 } else { 1. });
        let mut camera = Transform::from_xyz(0., 6.4 * zoom, 9.6 * zoom)
            .looking_at(Vec3::new(0., 0.52, -4.6), Vec3::Y);
        // Align the middle zone with the centre button even beside a cutout.
        let depth = (camera.rotation.inverse() * camera.translation).z;
        camera.translation.x += (center.x - area.size.x * 0.5) * depth / focal;
        Self {
            camera,
            center,
            focal,
            size: 0,
        }
    }
    fn overhead(area: Area, size: usize, span: f32) -> Self {
        let Vec2 { x: w, y: h } = area.size;
        let wide = w > h * 1.15;
        let center = area.viewport.center();
        let focal = area.viewport.height() * 0.5 / (fov(w / h) * 0.5).tan();
        let space = if wide {
            (w - 396.).min(h - 88.)
        } else {
            (w - 10.).min(h - 305.)
        };
        let focus = Vec2::new(w * 0.5, h * 0.5 + if wide { 36. } else { 33. });
        let scale = space / span;
        let camera = Transform::from_xyz(
            (center.x - focus.x) / scale,
            focal / scale,
            (center.y - focus.y) / scale,
        )
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        Self {
            camera,
            center,
            focal,
            size,
        }
    }
    pub fn cell(&self, index: usize) -> Vec2 {
        self.cell_at(index, 0.12)
    }
    fn cell_at(&self, index: usize, y: f32) -> Vec2 {
        let pos = |i: usize| (i as f32 + 0.5 - self.size as f32 * 0.5) * FLOOR_CELL;
        self.project([pos(index % self.size), y, pos(index / self.size)])
    }
    pub fn car(&self, index: usize) -> Vec2 {
        self.cell_at(index, 0.446)
    }
    pub fn pick_car(&self, at: Vec2) -> Option<u8> {
        self.pick_grid(at, self.car(0), self.car(1))
    }
    // Invert the top-down projection at ball height, including any offset
    // between the safe gameplay area and a foldable's full viewport.
    pub fn golf_point(&self, at: Vec2) -> Option<[f32; 2]> {
        let center = self.project([0., 0.2, 0.]);
        let scale = self.project([1., 0.2, 0.]).x - center.x;
        let point = (at - center) / scale;
        (point.abs().max_element() <= 4.17).then_some(point.to_array())
    }
    // The circuit has its first row at -Z. Use the visible tops of the
    // tiles as the input plane and leave the two outer terminals inert.
    pub fn pick_circuit(&self, at: Vec2) -> Option<u8> {
        self.pick_grid(at, self.cell(0), self.cell(1))
    }
    fn pick_grid(&self, at: Vec2, first: Vec2, second: Vec2) -> Option<u8> {
        let stride = second.x - first.x;
        let uv = (at - first) / stride + Vec2::splat(0.5);
        (uv.min_element() >= 0. && uv.max_element() < self.size as f32)
            .then(|| (uv.y as usize * self.size + uv.x as usize) as u8)
    }
    // Keep the balloon plane parallel to the screen. The HUD and the hit
    // regions use this same projection, including on asymmetric fold panes.
    pub fn balloons(area: Area) -> Self {
        Self::front(
            area,
            4.12,
            9.56,
            7.7,
            if area.size.x > area.size.y * 1.15 {
                5.
            } else {
                6.
            },
        )
    }
    pub fn fruit(area: Area) -> Self {
        Self::front(
            area,
            4.,
            8.9,
            9.4,
            if area.size.x > area.size.y * 1.15 {
                36.
            } else {
                32.
            },
        )
    }
    pub fn fruit_point(&self, at: Vec2) -> Vec2 {
        (at - self.project([0.; 3])) * Vec2::new(1., -1.) / self.balloon_radius()
    }
    pub fn treasure(area: Area) -> Self {
        Self::front(
            area,
            4.,
            9.8,
            9.3,
            if area.size.x > area.size.y * 1.15 {
                36.
            } else {
                24.
            },
        )
    }
    pub fn pick_window(&self, point: Vec2, f: &rules::FireState, help: bool) -> Option<u8> {
        let scale = self.focal / self.camera.translation.z;
        let reach = scale
            * if help {
                Vec2::new(1.34, 1.095)
            } else {
                Vec2::new(1.21, 0.99)
            };
        f.positions
            .iter()
            .enumerate()
            .filter_map(|(i, &pos)| {
                let delta = (self.project(pos) - point).abs();
                delta
                    .cmple(reach)
                    .all()
                    .then_some((i, delta.length_squared()))
            })
            .min_by(|(i, a), (j, b)| f.burning[*j].cmp(&f.burning[*i]).then(a.total_cmp(b)))
            .map(|(i, _)| i as u8)
    }
    pub fn boat_target(&self, x: f32) -> f32 {
        let origin = self.project([0.; 3]).x;
        let right = self.project([3.6, 0., 0.]).x;
        ((x - origin) / (right - origin)).clamp(-1., 1.)
    }
    fn front(area: Area, y: f32, width: f32, height: f32, offset: f32) -> Self {
        let Vec2 { x: w, y: h } = area.size;
        let wide = w > h * 1.15;
        let center = area.viewport.center();
        let focal = area.viewport.height() * 0.5 / (fov(w / h) * 0.5).tan();
        let half = w * 0.5 - if wide { 202. } else { 8. };
        let scale = (2. * half / width).min((h - if wide { 88. } else { 264. }) / height);
        let focus = Vec2::new(w * 0.5, h * 0.5 + offset);
        let camera = Transform::from_xyz(
            (center.x - focus.x) / scale,
            y + (focus.y - center.y) / scale,
            focal / scale,
        );
        Self {
            camera,
            center,
            focal,
            size: 0,
        }
    }
    pub fn balloon_radius(&self) -> f32 {
        self.focal / self.camera.translation.z
    }
    pub fn pick_balloon(&self, at: Vec2, state: &rules::BalloonState) -> Option<u8> {
        let reach = (self.balloon_radius() * 1.18).max(30.);
        state
            .positions
            .iter()
            .enumerate()
            .map(|(i, &p)| (i, self.project(p).distance(at)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i as u8)
    }
    fn frame(area: Area, size: usize, half: f32) -> Self {
        let Vec2 { x: w, y: h } = area.size;
        let center = area.viewport.center();
        let focal = area.viewport.height() * 0.5 / (fov(w / h) * 0.5).tan();
        let wide = w > h * 1.15;
        let focus = Vec2::new(w * 0.5, h * 0.5 + if wide { 12. } else { 38. });
        let free = (h - focus.y - if wide { 57. } else { 91. }).max(1.);
        let lateral = w * 0.5 - if wide { 207. } else { 17. };
        let axis = Vec3::new(0., 1., 0.37).normalize();
        // The nearest two corners govern the perspective footprint.
        let distance = half * (axis.z + focal * (1. / lateral).max(axis.y / free));
        let mut camera =
            Transform::from_translation(axis * distance).looking_at(Vec3::ZERO, Vec3::Y);
        camera.translation += camera.rotation
            * Vec3::new(center.x - focus.x, focus.y - center.y, 0.)
            * (distance / focal);
        Self {
            camera,
            center,
            focal,
            size,
        }
    }
    pub fn project(&self, pos: [f32; 3]) -> Vec2 {
        let v = self.camera.rotation.inverse() * (Vec3::from(pos) - self.camera.translation);
        self.center + Vec2::new(v.x, -v.y) * self.focal / -v.z
    }
    pub fn pick_star(&self, at: Vec2, state: &rules::StarState) -> Option<u8> {
        // Pick the projected centres of the floating stars, not their shadows.
        if state.collected == state.total {
            return (self.project(state.portal).distance(at) <= 48.).then_some(8);
        }
        (0..state.total)
            .filter(|i| state.mask & (1 << i) == 0)
            .map(|i| (i, self.project(state.positions[i]).distance(at)))
            .filter(|&(_, d)| d <= 32.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i as u8)
    }
    pub fn pick(&self, at: Vec2) -> Option<u8> {
        let p = at - self.center;
        let dir = self.camera.rotation * Vec3::new(p.x, -p.y, -self.focal);
        let origin = self.camera.translation;
        if dir.y >= 0. {
            return None;
        }
        let hit = origin - dir * (origin.y / dir.y);
        let cell = Vec2::new(hit.x, -hit.z) / FLOOR_CELL + Vec2::splat(self.size as f32 * 0.5);
        if cell.min_element() < 0. || cell.max_element() >= self.size as f32 {
            return None;
        }
        Some((cell.y as usize * self.size + cell.x as usize) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;
    #[test]
    fn hunt_uses_the_visible_star_and_portal_centres_even_beside_a_hinge() {
        for (w, h, pad) in [
            (432, 960, [0; 4]),
            (720, 1280, [0, 40, 0, 24]),
            (768, 768, [0; 4]),
            (940, 484, [55, 0, 10, 9]),
            (1280, 800, [670, 0, 0, 0]),
            (720, 2160, [0; 4]),
        ] {
            let win = Window {
                resolution: WindowResolution::new(w, h),
                ..default()
            };
            let area = Area::fit(&win, pad);
            let view = View::hunt(area);
            let matrix = PerspectiveProjection {
                fov: fov(area.size.x / area.size.y),
                aspect_ratio: area.viewport.width() / area.viewport.height(),
                ..default()
            }
            .get_clip_from_view()
                * view.camera.to_matrix().inverse();
            let pixel = |p: [f32; 3]| {
                let ndc = matrix.project_point3(Vec3::from(p));
                let at = area.viewport.center()
                    + ndc.truncate() * Vec2::new(0.5, -0.5) * area.viewport.size();
                assert!(
                    at.x > 12.
                        && at.x < area.size.x - 12.
                        && at.y > 74.
                        && at.y < area.size.y - 54.
                );
                at
            };
            for variant in 0..3 {
                let mut state = Session::training(Arena::StarHunt, Level::Pro, 7, variant)
                    .star_state()
                    .unwrap();
                for i in 0..state.total {
                    assert_eq!(
                        view.pick_star(pixel(state.positions[i]), &state),
                        Some(i as u8)
                    );
                }
                let gate = pixel(state.portal);
                assert_ne!(view.pick_star(gate, &state), Some(8));
                state.collected = state.total;
                assert_eq!(view.pick_star(gate, &state), Some(8));
            }
        }
    }
    #[test]
    fn projected_tiles_stay_on_screen_and_round_trip_at_all_layouts() {
        for (width, height, insets) in [
            (432, 960, [0; 4]),
            (720, 1280, [0, 40, 0, 24]),
            (768, 768, [0; 4]),
            (940, 484, [55, 0, 10, 9]),
            (1280, 800, [670, 0, 0, 0]),
            (720, 2160, [0; 4]),
        ] {
            let window = Window {
                resolution: WindowResolution::new(width, height),
                ..default()
            };
            let area = Area::fit(&window, insets);
            for n in [3, 4] {
                let view = View::new(area, n);
                let projection = PerspectiveProjection {
                    fov: fov(area.size.x / area.size.y),
                    aspect_ratio: area.viewport.width() / area.viewport.height(),
                    ..default()
                }
                .get_clip_from_view()
                    * view.camera.to_matrix().inverse();
                for i in 0..n * n {
                    for offset in [-0.46, 0., 0.46] {
                        let zero = (n - 1) as f32 * 0.5;
                        let p = Vec3::new(
                            (i % n) as f32 - zero + offset,
                            0.,
                            zero - (i / n) as f32 + offset,
                        ) * FLOOR_CELL;
                        let ndc = projection.project_point3(p);
                        let pixel = area.viewport.center()
                            + ndc.truncate() * Vec2::new(0.5, -0.5) * area.viewport.size();
                        assert_eq!(view.pick(pixel), Some(i as u8));
                        assert!(
                            pixel.x > 0.
                                && pixel.x < area.size.x
                                && pixel.y > 74.
                                && pixel.y < area.size.y - 48.
                        );
                    }
                }
                assert_eq!(view.pick(Vec2::ZERO), None);
            }
        }
    }
}
