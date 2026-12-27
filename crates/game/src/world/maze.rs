use super::{Brush, ID, Marker};
use bevy::prelude::*;
use rules::{Part, PartKind};

// Logical walls overlap by one wall thickness at each joint. Give every
// junction a single post so neighbouring caps never share a visible face.
pub(super) fn layout(parts: &[Part]) -> Vec<Part> {
    let mut result = Vec::new();
    let mut posts = Vec::new();
    for mut wall in parts
        .iter()
        .copied()
        .filter(|p| p.kind == PartKind::MazeWall)
    {
        let axis = if wall.size[0] > wall.size[2] { 0 } else { 2 };
        let width = wall.size[2 - axis];
        let reach = (wall.size[axis] - width) * 0.5;
        wall.size[axis] -= 2. * width;
        result.push(wall);
        for end in [-reach, reach] {
            let mut post = wall;
            post.size[axis] = width;
            post.center[axis] += end;
            if !posts.contains(&post) {
                posts.push(post);
            }
        }
    }
    result.extend(posts);
    result
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Bound the part of the sightline between the shoes and the wall top.
// Distance to the full segment footprint remains continuous at wall ends.
fn height(wall: &Part, focus: Vec3, eye: Vec3) -> f32 {
    let size = Vec3::from(wall.size);
    let reach = (eye - focus).xz() * (size.y / (eye.y - focus.y).max(1.));
    let delta = Vec3::from(wall.center).xz() - focus.xz() - reach * 0.5;
    let gap = (delta.abs() - (size.xz() + reach.abs()) * 0.5).max(Vec2::ZERO);
    0.19 + (size.y - 0.19) * smooth((gap.length() - 0.12) / 0.65)
}

pub(super) fn draw(b: &mut Brush, walls: &[Part], parts: &[Part], focus: Vec3, eye: Vec3) {
    for wall in walls {
        let h = height(wall, focus, eye);
        let [x, y, z] = wall.size;
        let origin = Vec3::from(wall.center) - Vec3::Y * (y * 0.5);
        b.at(origin, ID);
        let body = h - 0.07;
        b.cube(Vec3::Y * (body * 0.5), Vec3::new(x, body, z), 0x54248c);
        b.cube(Vec3::Y * (body + 0.035), Vec3::new(x, 0.07, z), 0xce8ffc);
    }

    // Guide parts name successive cell centres. Anchor each arrow to the
    // destination, above the wave, and align it with its incoming corridor.
    let mut from = focus;
    for guide in parts.iter().filter(|p| p.kind == PartKind::Guide) {
        let to = Vec3::from(guide.center);
        let d = to - from;
        let dir = if d.x.abs() > d.z.abs() {
            Vec3::X * d.x.signum()
        } else {
            Vec3::Z * d.z.signum()
        };
        b.at(
            Vec3::new(to.x, 0.145, to.z) - dir * 0.28,
            Quat::from_rotation_y(dir.x.atan2(dir.z)),
        );
        b.shape(
            Marker,
            Vec3::ZERO,
            Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            Vec3::splat(1.9),
            0,
        );
        from = to;
    }
}

pub(super) fn rival_scale(distance: f32) -> f32 {
    0.01 + 0.82 * smooth((distance - 0.18) / 0.89)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: Part = Part {
        kind: PartKind::MazeWall,
        center: [0., 0.625, 1.],
        size: [2.16, 1.25, 0.16],
        yaw: 0.,
    };

    #[test]
    fn neighbouring_spans_have_one_shared_post() {
        let other = Part {
            center: [2., 0.625, 1.],
            ..WALL
        };
        let pieces = layout(&[WALL, other]);
        assert_eq!(pieces.len(), 5);
        assert!((pieces[0].size[0] - 1.84).abs() < 1e-5);
    }

    #[test]
    fn crossing_the_old_cutoff_keeps_the_base_and_changes_height_gradually() {
        let at = |z| {
            let pos = Vec3::Z * z;
            height(&WALL, pos, pos + Vec3::new(0., 10.8, 4.8))
        };
        assert!(at(0.6) < 0.22);
        assert!((at(-0.31) - at(-0.29)).abs() < 0.06);
        assert_eq!(at(-2.), 1.25);
    }
}
