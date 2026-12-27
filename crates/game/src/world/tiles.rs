use super::*;
use rules::{FLOOR_CELL, FloorState};

// The target sign lives in the HUD so it stays legible on very tall screens.
// Both tile and glyph follow the height of the same falling slab.
pub(super) fn draw(b: &mut Brush, state: &FloorState, part: &mut Part) -> bool {
    let p = Vec3::from(part.center);
    if p.z < -(state.size as f32 * FLOOR_CELL * 0.5) {
        return true;
    }
    if matches!(part.kind, PartKind::Symbol(_)) {
        part.size[0] = 1.19;
        part.size[2] = 1.19;
        part.center[1] += 0.028;
        return false;
    }
    let axis = |x: f32| (x / FLOOR_CELL + state.size as f32 * 0.5) as usize;
    let index = axis(p.x) + state.size * axis(-p.z);
    let selected = state.selected == Some(index as u8);
    let occupied = state.current as usize == index;
    let rim = match part.kind {
        PartKind::Crack => 0xff254a,
        _ if selected => GOLD_RIM,
        PartKind::Safe => 0x3dff98,
        _ if occupied => WHITE,
        _ => 0x6384fb,
    };
    let cracked = part.kind == PartKind::Crack;
    let v = Vec3::new;
    b.at(p, ID);
    b.cube(Vec3::ZERO, Vec3::from(part.size), rim);
    let width = if selected || cracked { 1.48 } else { 1.61 };
    let base = if cracked {
        0x781c4e
    } else if part.kind == PartKind::Safe {
        0x096577
    } else {
        0x202865
    };
    b.cube(Vec3::Y * 0.145, v(width, 0.023, width), base);
    if selected && !cracked {
        for k in [-1., 1.] {
            for j in [-1., 1.] {
                b.cube(v(k * 0.64, 0.176, j * 0.64), v(0.136, 0.025, 0.136), WHITE);
            }
        }
    }
    if cracked {
        for (x, z, yaw) in [(-0.37, 0.4, 0.64), (0., 0., 1.04), (0.38, -0.38, 0.58)] {
            b.shape(
                Box,
                v(x, 0.294, z),
                Quat::from_rotation_y(-yaw),
                v(0.075, 0.025, 0.67),
                SHADOW,
            );
        }
    }
    true
}
const GOLD_RIM: u32 = 0xffe600;
