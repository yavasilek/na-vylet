//! Static coloured geometry batched at scene setup, shared by the three front-facing arenas.
use super::color;
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

#[derive(Default)]
pub(super) struct Batch {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Batch {
    pub(super) fn face(&mut self, points: [Vec3; 4], low: u32, high: u32) {
        let base = self.points.len() as u32;
        self.colors
            .extend([low, low, high, high].map(|c| color(c).to_linear().to_f32_array()));
        self.points.extend(points.map(|p| p.to_array()));
        self.indices.extend([base, base + 1, base + 2]);
        if points[2] != points[3] {
            self.indices.extend([base, base + 2, base + 3]);
        }
    }

    pub(super) fn panel(&mut self, p: Vec3, w: f32, h: f32, low: u32, high: u32) {
        let x = Vec3::X * (w * 0.5);
        let y = Vec3::Y * (h * 0.5);
        self.face([p - x - y, p + x - y, p + x + y, p - x + y], low, high);
    }

    pub(super) fn oval(&mut self, p: Vec3, rx: f32, ry: f32, tint: u32) {
        let point = |i: u8| {
            let (s, c) = (std::f32::consts::TAU * f32::from(i % 24) / 24.).sin_cos();
            p + Vec3::new(c * rx, s * ry, 0.)
        };
        for i in 0..24 {
            self.face([point(i), point(i + 1), p, p], tint, tint);
        }
    }

    pub(super) fn finish(self) -> Mesh {
        // Reuse the prewarmed vertex layout of the stadium and numbers.
        // Adding unused UVs here creates a separate coloured PBR pipeline.
        let normals = vec![[0., 0., 1.]; self.points.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
