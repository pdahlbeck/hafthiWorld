//! Optional A/B renderer setup. Normal play never enters this code path.
use crate::{camera::WorldCamera, performance::Renderer};
use bevy::{
    camera::{CameraMainTextureUsages, Hdr},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::{render_resource::TextureUsages, renderer::RenderDevice},
    solari::prelude::{RaytracingMesh3d, SolariLighting, SolariPlugins},
};
use std::collections::HashMap;

pub fn configure(app: &mut App, renderer: Renderer) {
    match renderer {
        Renderer::Default => {}
        Renderer::Raster => {
            app.add_systems(PostStartup, raster);
        }
        Renderer::Solari => {
            app.add_plugins(SolariPlugins)
                .add_systems(PostStartup, solari);
        }
    }
}

fn raster(mut commands: Commands, cameras: Query<Entity, With<WorldCamera>>) {
    for entity in &cameras {
        commands.entity(entity).insert((Msaa::Off, Hdr));
    }
}

fn solari(
    mut commands: Commands,
    device: Option<Res<RenderDevice>>,
    mut meshes: ResMut<Assets<Mesh>>,
    objects: Query<(Entity, &Mesh3d), With<MeshMaterial3d<StandardMaterial>>>,
    cameras: Query<Entity, With<WorldCamera>>,
    mut sun: Query<&mut DirectionalLight>,
    mut exit: MessageWriter<AppExit>,
) {
    if !device.is_some_and(|d| {
        d.features()
            .contains(SolariPlugins::required_wgpu_features())
    }) {
        eprintln!("SOLARI_UNSUPPORTED: this graphics adapter lacks Bevy Solari features");
        exit.write(AppExit::error());
        return;
    }
    let mut copies = HashMap::new();
    let mut attached = 0;
    for (entity, mesh) in &objects {
        let handle = copies.entry(mesh.0.id()).or_insert_with(|| {
            meshes
                .get(&mesh.0)
                .and_then(ray_mesh)
                .map(|mesh| meshes.add(mesh))
        });
        if let Some(handle) = handle {
            commands
                .entity(entity)
                .insert(RaytracingMesh3d(handle.clone()));
            attached += 1;
        }
    }
    let Ok(camera) = cameras.single() else {
        eprintln!("SOLARI_SETUP_FAILED: expected exactly one world camera");
        exit.write(AppExit::error());
        return;
    };
    if attached == 0 {
        eprintln!("SOLARI_SETUP_FAILED: no compatible world meshes");
        exit.write(AppExit::error());
        return;
    }
    for mut light in &mut sun {
        light.shadow_maps_enabled = false;
    }
    commands.entity(camera).insert((
        Msaa::Off,
        CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
        SolariLighting::default(),
    ));
    println!(
        "SOLARI_CONFIGURED: {attached} instances, {} mesh assets",
        copies.values().flatten().count()
    );
}

fn ray_mesh(source: &Mesh) -> Option<Mesh> {
    if source.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    // Keep the raster asset untouched. Solari requires exactly pos/normal/UV0/tangent and u32 indices.
    let mut mesh = Mesh::new(source.primitive_topology(), source.asset_usage);
    for attribute in [
        Mesh::ATTRIBUTE_POSITION,
        Mesh::ATTRIBUTE_NORMAL,
        Mesh::ATTRIBUTE_UV_0,
    ] {
        mesh.insert_attribute(attribute, source.attribute(attribute)?.clone());
    }
    let count = u32::try_from(mesh.count_vertices()).ok()?;
    let indices = match source.indices() {
        Some(Indices::U32(indices)) => indices.clone(),
        Some(Indices::U16(indices)) => indices.iter().copied().map(u32::from).collect(),
        None => (0..count).collect(),
    };
    if indices.is_empty() || indices.len() % 3 != 0 {
        return None;
    }
    mesh.insert_indices(Indices::U32(indices));
    let usable_tangents = |m: &Mesh| {
        matches!(m.attribute(Mesh::ATTRIBUTE_TANGENT),
        Some(VertexAttributeValues::Float32x4(v)) if v.iter().all(|t| t.iter().all(|x| x.is_finite())))
    };
    if let Some(tangents) = source.attribute(Mesh::ATTRIBUTE_TANGENT) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents.clone());
    } else {
        let _ = mesh.generate_tangents();
    }
    if !usable_tangents(&mesh) {
        // The procedural shoreline has intentionally flat UVs and no normal map.
        let VertexAttributeValues::Float32x3(normals) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?
        else {
            return None;
        };
        let tangents: Vec<_> = normals
            .iter()
            .map(|n| {
                let n = Vec3::from_array(*n).normalize_or_zero();
                let axis = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
                let t = n.cross(axis).normalize_or_zero();
                [t.x, t.y, t.z, 1.0]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    }
    mesh.enable_raytracing = true;
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;

    #[test]
    fn procedural_unindexed_mesh_is_copied_with_tangents_and_u32_indices() {
        let src = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; 3]);
        let copy = ray_mesh(&src).unwrap();
        assert!(src.indices().is_none());
        assert_eq!(copy.count_vertices(), 3);
        assert!(matches!(copy.indices(), Some(Indices::U32(i)) if i == &[0, 1, 2]));
        assert!(copy.contains_attribute(Mesh::ATTRIBUTE_TANGENT));
        assert!(copy.enable_raytracing);
    }
}
