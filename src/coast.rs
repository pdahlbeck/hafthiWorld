//! Continuous coastal surface and original tiled PBR materials. No simulation state.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

pub fn material(server: &AssetServer, kind: &str) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(texture(server, &format!("{kind}-color"), true)),
        normal_map_texture: Some(texture(server, &format!("{kind}-normal"), false)),
        metallic_roughness_texture: Some(texture(server, &format!("{kind}-orm"), false)),
        perceptual_roughness: 1.,
        ..default()
    }
}
pub fn texture(server: &AssetServer, name: &str, srgb: bool) -> Handle<Image> {
    server
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| {
            s.is_srgb = srgb;
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(format!("embedded://hafthi_world/materials/{name}.png"))
}
fn hash(i: u32) -> f32 {
    crate::world::noise(i)
}
/// Broken limestone beds, with angular ledges rather than inflated ellipsoids.
pub fn rock(seed: u32) -> Mesh {
    let mut v = Vec::new();
    let mut uv = Vec::new();
    let mut colors = Vec::new();
    let mut idx = Vec::new();
    let levels = [
        (-0.22, 0.68),
        (-0.16, 1.),
        (-0.08, 0.94),
        (-0.055, 1.02),
        (0.05, 0.81),
        (0.075, 0.86),
        (0.18, 0.67),
        (0.21, 0.45),
    ];
    for (k, (height, radius)) in levels.into_iter().enumerate() {
        for j in 0..=16 {
            let a = j as f32 / 16. * std::f32::consts::TAU;
            let radius = radius * (0.85 + hash(seed + (j % 16) as u32) * 0.25);
            let p = Vec3::new(
                a.cos() * radius,
                height + hash(seed + 100 + (j % 16) as u32) * 0.035,
                a.sin() * radius * 0.64,
            );
            v.push(p.to_array());
            uv.push([j as f32 / 8., k as f32 * 0.12]);
            let shade = 0.76 + k as f32 * 0.025 + hash(seed + j as u32) * 0.06;
            colors.push([shade, shade, shade, 1.]);
        }
    }
    for k in 0..7 {
        for j in 0..16 {
            let a = (k * 17 + j) as u32;
            idx.extend([a, a + 17, a + 18, a, a + 18, a + 1]);
        }
    }
    for j in 1..15 {
        idx.extend([119, 119 + j + 1, 119 + j]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, v)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(idx));
    m.compute_smooth_normals();
    m.generate_tangents()
        .expect("authored surface has UVs and normals");
    m
}
/// Independent limestone silhouettes rather than one rescaled column.
#[derive(Clone, Copy)]
pub enum Rauk {
    Bluff,
    Leaning,
    Overhang,
    Shelf,
}
impl Rauk {
    fn profile(self) -> ([f32; 9], [f32; 9]) {
        match self {
            Self::Bluff => (
                [0.98, 1.0, 0.86, 0.85, 0.87, 0.75, 0.72, 0.53, 0.31],
                [0., 0., -0.02, 0., 0.04, 0.16, 0.22, 0.29, 0.32],
            ),
            Self::Leaning => (
                [0.80, 0.79, 0.65, 0.58, 0.65, 0.60, 0.59, 0.43, 0.30],
                [0., 0., 0.08, 0.16, 0.16, 0.24, 0.34, 0.48, 0.45],
            ),
            Self::Overhang => (
                [0.77, 0.75, 0.58, 0.49, 0.55, 0.82, 0.90, 0.76, 0.53],
                [0., 0., 0.01, 0.04, 0.09, 0.23, 0.30, 0.23, 0.20],
            ),
            Self::Shelf => (
                [0.90, 1., 0.93, 0.84, 0.82, 0.79, 0.67, 0.45, 0.25],
                [0., 0., -0.03, -0.06, -0.10, -0.06, 0.01, 0.10, 0.22],
            ),
        }
    }
}

/// Chip-like ledges and an off-axis shoulder use the same limestone material as the shore.
pub fn limestone_stack(shape: Rauk, seed: u32) -> Mesh {
    let (widths, lean) = shape.profile();
    let heights: [f32; 9] = [-0.24, 0.02, 0.19, 0.33, 0.47, 0.53, 0.72, 0.87, 1.0];
    let mut pos = Vec::new();
    let mut uv = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    const SIDES: usize = 14;
    const STRIDE: usize = SIDES + 1;
    for (row, &h) in heights.iter().enumerate() {
        for j in 0..=SIDES {
            let k = (j % SIDES) as u32;
            let a = (k as f32 + 0.40 * (hash(seed + k * 5) - 0.5)) * std::f32::consts::TAU
                / SIDES as f32;
            let fault = 0.11 * (a * 3. + row as f32 * 0.69).sin();
            let r = widths[row] * (0.78 + hash(seed + 13 + k * 9) * 0.32 + fault);
            let broken_top = 0.035 + 0.082 * h.max(0.);
            let p = Vec3::new(
                lean[row] + r * a.cos(),
                h + (hash(seed + k * 17 + 65) - 0.5) * broken_top,
                r * a.sin() + 0.09 * h,
            );
            pos.push(p.to_array());
            uv.push([j as f32 / 5., (h + 0.24) * 2.5]);
            let dry = (h * 2.2 + 0.19).clamp(0., 1.);
            let shade = (0.55 + dry * 0.39) * (0.85 + hash(seed + k + row as u32 * 32) * 0.15);
            colors.push([shade, shade * (0.99 + dry * 0.02), shade * 0.91, 1.]);
        }
    }
    for i in 0..heights.len() - 1 {
        for j in 0..SIDES {
            let a = (i * STRIDE + j) as u32;
            let b = a + STRIDE as u32;
            indices.extend([a, b, b + 1, a, b + 1, a + 1]);
        }
    }
    let top = ((heights.len() - 1) * STRIDE) as u32;
    // Give the irregular cap its own non-collinear UVs and outward (upward) faces.
    let cap = pos.len() as u32;
    for i in top as usize..top as usize + SIDES {
        let p = pos[i];
        pos.push(p);
        uv.push([p[0] * 1.3, p[2] * 1.3]);
        colors.push(colors[i]);
    }
    for j in 1..SIDES as u32 - 1 {
        indices.extend([cap, cap + j + 1, cap + j]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    m.compute_smooth_normals();
    m.generate_tangents().expect("limestone relief UVs");
    m
}
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    #[test]
    fn terrain_and_strata_have_finite_vertices_normals_and_nonconstant_uvs() {
        for mesh in [
            crate::landscape::chunk(Vec2::new(-12., -12.), 12),
            rock(901),
            limestone_stack(Rauk::Bluff, 901),
            limestone_stack(Rauk::Leaning, 902),
            limestone_stack(Rauk::Overhang, 903),
            limestone_stack(Rauk::Shelf, 904),
        ] {
            for attribute in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
                let Some(VertexAttributeValues::Float32x3(v)) = mesh.attribute(attribute) else {
                    panic!("missing attribute")
                };
                assert!(v.iter().flatten().all(|x| x.is_finite()));
            }
            let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("uv")
            };
            assert!(uv.windows(2).any(|v| v[0] != v[1]));
        }
    }
}
