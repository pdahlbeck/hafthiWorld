//! An independent western farm; original art, not a reconstruction of Alva.
use super::{
    SECOND_CENTER as CENTER, SECOND_HALF as HALF, SECOND_NAME as NAME, SECOND_YARD_HEIGHT as HEIGHT,
};
use crate::{landscape, world::noise};
use bevy::prelude::*;

const FENCE: [(Vec2, Vec2, u32); 3] = [
    (Vec2::new(-41.1, -288.5), Vec2::new(-40.6, -281.4), 9),
    (Vec2::new(-40.6, -281.4), Vec2::new(-38.3, -278.8), 4),
    (Vec2::new(-41.1, -288.5), Vec2::new(-37.9, -290.1), 5),
];

pub(super) fn blocks(p: Vec2) -> bool {
    let d = (p - CENTER).abs();
    d.x < HALF.x && d.y < HALF.y
        || FENCE
            .iter()
            .any(|(a, b, _)| landscape::distance_to_segment(p, *a, *b) < 0.20)
}

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
) {
    let root = commands
        .spawn((
            Name::new(NAME),
            Transform::from_xyz(CENTER.x, HEIGHT, CENTER.y),
            Visibility::Inherited,
        ))
        .id();
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.035));
    let timber = materials.add(StandardMaterial {
        base_color: Color::srgb(0.52, 0.42, 0.29),
        ..crate::coast::material(server, "wood")
    });
    let infill = materials.add(StandardMaterial {
        base_color: Color::srgb(0.70, 0.57, 0.34),
        ..crate::coast::material(server, "limestone")
    });
    let stone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.75, 0.65),
        ..crate::coast::material(server, "limestone")
    });
    let door = materials.add(StandardMaterial {
        base_color: Color::srgb(0.40, 0.32, 0.21),
        ..crate::coast::material(server, "wood")
    });
    let roof = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.62, 0.44),
        base_color_texture: Some(crate::coast::texture(server, "thatch-color", true)),
        normal_map_texture: Some(crate::coast::texture(server, "thatch-normal", false)),
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 1.,
        ..default()
    });
    // Lower, compact and more weathered than Lind's longhouse. A masonry
    // plinth supports timber framing rather than another identical facade.
    let mut part = |p: Vec3, size: Vec3, mat: &Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(p).with_scale(size),
            ChildOf(root),
        ));
    };
    part(Vec3::new(0., 0.17, 0.), Vec3::new(3.9, 0.40, 5.15), &stone);
    for side in [-1., 1.] {
        part(
            Vec3::new(side * 1.80, 1.13, 0.),
            Vec3::new(0.13, 1.8, 4.9),
            &infill,
        );
        for z in [-2.46, -0.97, 0.63, 2.46] {
            part(
                Vec3::new(side * 1.85, 1.15, z),
                Vec3::new(0.16, 1.9, 0.15),
                &timber,
            );
        }
        for y in [0.46, 1.28, 1.99] {
            part(
                Vec3::new(side * 1.87, y, 0.),
                Vec3::new(0.13, 0.12, 5.0),
                &timber,
            );
        }
    }
    part(
        Vec3::new(0., 1.14, -2.46),
        Vec3::new(3.6, 1.8, 0.13),
        &timber,
    );
    for x in [-1.12, 1.12] {
        part(
            Vec3::new(x, 1.13, 2.46),
            Vec3::new(1.33, 1.8, 0.14),
            &infill,
        );
    }
    part(
        Vec3::new(0., 1.20, 2.47),
        Vec3::new(0.96, 1.60, 0.10),
        &door,
    );
    for x in [-0.56, 0.56] {
        part(
            Vec3::new(x, 1.14, 2.55),
            Vec3::new(0.15, 1.85, 0.15),
            &timber,
        );
    }
    part(
        Vec3::new(0., 1.99, 2.55),
        Vec3::new(1.36, 0.15, 0.18),
        &timber,
    );
    // A small weathered seat just beneath the front eave; only scenery,
    // kept entirely inside the original building's collision envelope.
    part(
        Vec3::new(-1.28, 0.59, 2.77),
        Vec3::new(0.85, 0.10, 0.38),
        &timber,
    );
    for x in [-1.57, -1.00] {
        part(
            Vec3::new(x, 0.28, 2.77),
            Vec3::new(0.10, 0.50, 0.29),
            &timber,
        );
    }
    // Fitted overlapping gable planks, independently shaped from Lind.
    for z in [-2.47, 2.47] {
        for i in 0..15 {
            let x = (i as f32 - 7.) * 0.24;
            let peak = crate::art::roof_height(x.abs() + 0.12, z / 0.93) * 0.85 - 0.05;
            part(
                Vec3::new(x, (1.98 + peak) * 0.5, z),
                Vec3::new(0.232, peak - 1.98, 0.12),
                &timber,
            );
        }
    }
    let accent = materials.add(StandardMaterial {
        perceptual_roughness: 0.98,
        ..default()
    });
    for (mesh, mat) in crate::art::small_thatch(5)
        .into_iter()
        .zip([roof, timber, accent])
    {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat),
            Transform::from_scale(Vec3::new(1., 0.85, 0.93)),
            ChildOf(root),
        ));
    }
    let front = commands
        .spawn((
            Name::new("Alva carved doorway"),
            Transform::from_xyz(0., 1.25, 2.57),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    crate::farmstead_detail::decorate(commands, materials, server, front, &cube, 8);
    let fence = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.,
        ..default()
    });
    commands.spawn((
        Name::new("Alva woven yard edge"),
        Mesh3d(meshes.add(crate::art::wattle(&FENCE))),
        MeshMaterial3d(fence),
        Transform::default(),
    ));
    // A few uneven meadow patches beyond the work strip, not another row.
    let grass = meshes.add(crate::world::grass_mesh());
    let meadow = materials.add(StandardMaterial {
        base_color: Color::srgb(0.65, 0.72, 0.53),
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    });
    for i in 0..45 {
        let seed = 91000 + i * 4;
        let a = noise(seed) * std::f32::consts::TAU;
        let p = CENTER + Vec2::new(a.cos(), a.sin()) * (5. + noise(seed + 1) * 8.);
        let relative = p - CENTER;
        if super::blocks(p)
            || super::branch_near(p, 1.0)
            || (relative.x > -2. && relative.x < 6.6 && relative.y > 2.8 && relative.y < 6.5)
        {
            continue;
        }
        commands.spawn((
            Mesh3d(grass.clone()),
            MeshMaterial3d(meadow.clone()),
            Transform::from_xyz(p.x, landscape::height(p), p.y)
                .with_rotation(Quat::from_rotation_y(
                    noise(seed + 2) * std::f32::consts::TAU,
                ))
                .with_scale(Vec3::splat(0.55 + noise(seed + 3) * 0.50)),
            crate::world::SeasonalSurface::Grass,
            bevy::light::NotShadowCaster,
        ));
    }
}
