//! An order and a working cone at identical scale. A ball and its
//! high-contrast flavour badge form one mesh, so their colours never drift.
use super::{Brush, FLAVORS, Game, ID, INK, Shape, WHITE, batch::Batch};
use bevy::prelude::*;
use std::f32::consts::TAU;

const LEMON: u32 = 0xffd735;
const FIRST: f32 = 3.58;
const STEP: f32 = 1.;

// Each stripe ends in its own scallop. Keep the sunny backdrop behind
// the full stacking height, including the four-scoop order.
pub(super) fn kiosk() -> Mesh {
    let v = Vec3::new;
    let mut b = Batch::default();
    b.panel(v(0., 6., -5.), 140., 75., 0x70dcff, 0x5441bc);
    b.panel(v(0., 5., -1.6), 110., 11., 0xbfefff, 0x46d8fa);
    for i in -14..=14 {
        let x = i as f32 * 2.73;
        b.oval(v(x, 1.72, -1.35), 1.99, 1.74 + 0.6 * x.sin(), 0x7cd7fa);
    }
    for side in [-1., 1.] {
        let x = 4.23 * side;
        b.panel(v(x, 5., -0.87), 0.35, 8., 0x8a4284, 0xd75492);
        b.panel(v(x - 0.08, 5., -0.85), 0.08, 8., 0xfd99be, 0xffebdf);
    }
    for i in -5..=5 {
        let x = 0.86 * i as f32;
        let (low, high) = if i % 2 == 0 {
            (0xff407b, 0xff8a9c)
        } else {
            (0xffe2b3, 0xfff9ee)
        };
        b.oval(v(x, 8.62, -0.47), 0.431, 0.37, 0xa33f82);
        b.oval(v(x, 8.66, -0.43), 0.43, 0.31, low);
        b.panel(v(x, 9.64, -0.4), 0.86, 2., low, high);
    }
    // Checkerboard counter and an inset order card.
    b.panel(v(0., -17., -0.88), 100., 38., 0x452879, 0xb43984);
    for i in -24..=24 {
        let x = i as f32 * 0.77;
        for j in 0..=4 {
            let c = if (i + j) % 2 == 0 { 0xff94ab } else { 0xffe2ca };
            b.panel(v(x, 1.56 - j as f32 * 0.77, -0.77), 0.77, 0.77, c, c);
        }
    }
    b.panel(v(0., 1.91, -0.61), 80., 0.28, 0xf4907f, 0xffdf8d);
    b.panel(v(0., 2.05, -0.58), 80., 0.074, WHITE, WHITE);
    b.panel(v(-2., 4.96, -0.29), 3.76, 6.22, 0x402975, 0x7f519c);
    b.panel(v(-2., 5., -0.24), 3.57, 6., 0xffedcf, 0xfff8eb);
    for i in 0..9 {
        b.oval(
            v(-3.44 + i as f32 * 0.36, 2.14, -0.2),
            0.083,
            0.063,
            0xb5747a,
        );
    }
    b.finish()
}

fn tint(rgb: u32, brightness: f32) -> u32 {
    let channel = |shift: u32| {
        let x = ((rgb >> shift) & 255) as f32;
        let c = if brightness > 1. {
            x + (255. - x) * (brightness - 1.)
        } else {
            x * brightness
        };
        (c.round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

// Sloped facets separated by baked diagonal waffle ridges. The pattern
// wraps around the cone rather than sitting on a plane in front of it.
pub(super) fn waffle() -> Mesh {
    let mut b = Batch::default();
    let point = |u: f32, y: f32| {
        let (s, c) = (u * TAU / 14.).sin_cos();
        let r = 0.08 + y * 0.54;
        Vec3::new(r * s, y, r * c * 0.49)
    };
    for i in 0..14 {
        let u = i as f32;
        let face = tint(0xffac49, 0.85 + 0.17 * ((u + 1.) * TAU / 14.).cos());
        for j in 0..4 {
            let y = j as f32 * 0.31;
            let corners = [
                point(u, y),
                point(u + 1., y),
                point(u + 1., y + 0.31),
                point(u, y + 0.31),
            ];
            let center = point(u + 0.5, y + 0.155);
            for k in 0..4 {
                let a = corners[k];
                let c = corners[(k + 1) % 4];
                let inner = |p: Vec3| p.lerp(center, 0.86);
                let ridge = tint(face, if k < 2 { 1.53 } else { 0.66 });
                b.face([a, c, inner(c), inner(a)], face, ridge);
                b.face([inner(a), inner(c), center, center], ridge, ridge);
            }
        }
        let a = point(u, 1.26);
        let c = point(u + 1., 1.26);
        let up = Vec3::Y * 0.15;
        b.face(
            [a - up * 0.5, c - up * 0.5, c + up, a + up],
            tint(face, 0.78),
            tint(face, 1.65),
        );
    }
    b.finish()
}

fn outline(flavor: u8) -> Vec<Vec3> {
    let n = [40, 10, 4, 28][flavor as usize];
    let point = |i: usize| {
        let angle = (i % n) as f32 * TAU / n as f32;
        let (s, c) = angle.sin_cos();
        match flavor {
            0 => Vec3::new(
                s.powi(3),
                (13. * c - 5. * (2. * angle).cos() - 2. * (3. * angle).cos() - (4. * angle).cos()
                    + 2.)
                    / 16.,
                0.,
            ),
            1 => Vec3::new(s, c, 0.) * if i.is_multiple_of(2) { 1.12 } else { 0.54 },
            2 => Vec3::new(0.9 * s, c, 0.),
            _ => Vec3::new(0.88 * s, 0.88 * c, 0.),
        }
    };
    (0..=n).map(point).collect()
}

fn badge(b: &mut Batch, flavor: u8) {
    let contour = outline(flavor);
    for (z, radius, color) in [(0.5, 0.422, INK), (0.518, 0.312, WHITE)] {
        let p = Vec3::new(0., 0.006, z);
        for edge in contour.windows(2) {
            b.face(
                [p + edge[0] * radius, p + edge[1] * radius, p, p],
                color,
                color,
            );
        }
    }
}

// Rasterise the same closed outline once for the HUD. No font glyphs or
// colour discrimination are required to match the button to a scoop.
pub(crate) fn flavour_image(flavor: u8) -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const SIDE: usize = 128;
    let mut rgba = vec![0; SIDE * SIDE * 4];
    let contour = outline(flavor);
    let mut cuts = Vec::with_capacity(6);
    for (scale, tint) in [(54., INK), (40., WHITE)] {
        let [_, r, g, b] = tint.to_be_bytes();
        for row in 0..SIDE {
            let y = (63.5 - row as f32) / scale;
            cuts.clear();
            for edge in contour.windows(2) {
                let (a, b) = (edge[0], edge[1]);
                if (a.y > y) != (b.y > y) {
                    let x = a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y);
                    cuts.push((64. + x * scale).round() as usize);
                }
            }
            cuts.sort_unstable();
            for &[start, end] in cuts.as_chunks::<2>().0 {
                for column in start..end {
                    let i = 4 * (row * SIDE + column);
                    rgba[i..i + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            ..default()
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn scoop(flavor: u8) -> Mesh {
    let mut b = Batch::default();
    let base = FLAVORS[flavor as usize];
    // Height, radius and brightness of each ring, with a fluted edge.
    let rings = [
        (-0.51, 0.44, 0.55),
        (-0.41, 0.87, 0.63),
        (-0.28, 1., 0.88),
        (-0.1, 0.97, 0.96),
        (0.14, 0.92, 1.),
        (0.36, 0.76, 1.08),
        (0.54, 0.43, 1.27),
        (0.61, 0., 1.54),
    ];
    let point = |i: usize, (y, r, _): (f32, f32, f32)| {
        let angle = (i % 36) as f32 * TAU / 36.;
        let (s, c) = angle.sin_cos();
        let ridge = if y < -0.2 {
            (angle * 9.).cos() * 0.046
        } else {
            0.
        };
        Vec3::new((r + ridge) * s, y - ridge, r * c * 0.46)
    };
    for i in 0..36 {
        let light = 0.89 + 0.13 * (i as f32 * TAU / 36. + 0.49).cos();
        for ring in rings.windows(2) {
            let (a, c) = (ring[0], ring[1]);
            b.face(
                [point(i, a), point(i + 1, a), point(i + 1, c), point(i, c)],
                tint(base, a.2 * light),
                tint(base, c.2 * light),
            );
        }
    }
    b.oval(Vec3::new(-0.48, 0.275, 0.405), 0.103, 0.052, WHITE);
    b.oval(Vec3::new(-0.64, 0.154, 0.405), 0.042, 0.037, WHITE);
    badge(&mut b, flavor);
    b.finish()
}

pub(super) fn draw(b: &mut Brush, g: &Game) {
    let Some(s) = g.session.cream_state() else {
        return;
    };
    let v = Vec3::new;
    let next_y = FIRST + s.scoops as f32 * STEP;
    let slot = g.store.slot();
    let t = if slot.calm {
        0.
    } else {
        g.session.tick as f32 / rules::HZ as f32
    };
    b.at(Vec3::ZERO, ID);
    b.shape(Shape::Kiosk, Vec3::ZERO, ID, Vec3::ONE, 0);
    for (x, count) in [(-2., s.layers), (2., s.scoops)] {
        b.ball(v(x, 1.98, -0.07), v(1.76, 0.22, 0.28), 0xb35476);
        b.shape(Shape::Waffle, v(x, 1.94, 0.), ID, Vec3::ONE, 0);
        for (i, &flavor) in s.order.iter().take(count).enumerate() {
            let p = v(x, FIRST + i as f32 * STEP, 0.);
            b.shape(Shape::Scoop(flavor), p, ID, Vec3::ONE, 0);
        }
    }
    if s.target.is_some() {
        let pulse = (t * 4.).sin();
        // Always indicate the current row of the order. The optional
        // assistance lights the matching button in the HUD.
        let tip = v(-3.075 + 0.035 * pulse, next_y, 0.01);
        for (z, size, tint) in [(0., 0.197, INK), (0.12, 0.121, LEMON)] {
            for side in [-1., 1.] {
                let a = tip + Vec3::Z * z;
                b.limb(a, a + v(-0.24, side * 0.28, 0.), size, tint);
            }
        }
        for i in 0..14 {
            let a = TAU * i as f32 / 14.;
            let p = v(2. + 0.864 * a.cos(), next_y + 0.416 * a.sin(), 0.);
            b.ball(p, Vec3::splat(0.096 + 0.008 * pulse), WHITE);
        }
    } else if s.feedback > 0 {
        for side in [-1., 1.] {
            let p = v(2. + 1.31 * side, next_y - 1., 0.);
            b.ball(p, v(0.14, 0.62, 0.15), WHITE);
            b.ball(p, v(0.48, 0.14, 0.16), LEMON);
        }
    }
}
