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
        let Vec2 { x: w, y: h } = area.size;
        let center = area.viewport.center();
        let focal = area.viewport.height() * 0.5 / (fov(w / h) * 0.5).tan();
        let wide = w > h * 1.15;
        let focus = Vec2::new(w * 0.5, h * 0.5 + if wide { 12. } else { 38. });
        let free = (h - focus.y - if wide { 57. } else { 91. }).max(1.);
        let lateral = w * 0.5 - if wide { 207. } else { 17. };
        let axis = Vec3::new(0., 1., 0.37).normalize();
        let half = size as f32 * FLOOR_CELL * 0.5;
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
