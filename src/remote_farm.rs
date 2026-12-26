//! Independent inland site, separate from player farm slots and all save IDs.
//! This is the geographical foundation: later journeys and economy use this site.
use crate::{landscape, world::noise};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

pub const ID: u32 = 1;
pub const NAME: &str = "Lind farm";
pub const CENTER: Vec2 = Vec2::new(11., -220.);
pub const YARD_HEIGHT: f32 = 3.;
pub const APPROACH: Vec2 = Vec2::new(11., -215.);
pub const HALF: Vec2 = Vec2::new(2.1, 3.2);
const GROVES: [Vec2; 8] = [
    Vec2::new(-34., -108.),
    Vec2::new(35., -113.),
    Vec2::new(-26., -155.),
    Vec2::new(42., -168.),
    Vec2::new(-40., -209.),
    Vec2::new(38., -241.),
    Vec2::new(-24., -278.),
    Vec2::new(19., -296.),
];

// A winding clearing between the groves, rather than a straight forest row.
pub fn trail_x(z: f32) -> f32 {
    11. + 6. * ((z - APPROACH.y) * 0.038).sin() + 2. * ((z - APPROACH.y) * 0.083).sin()
}

fn grove_tree(grove: usize, i: usize) -> Option<(usize, Vec2, f32)> {
    let n = grove * 14 + i;
    let seed = 77000 + n as u32 * 5;
    let angle = noise(seed) * std::f32::consts::TAU;
    let r = noise(seed + 1).sqrt() * 15.;
    let p = GROVES[grove] + Vec2::new(angle.cos(), angle.sin()) * r;
    (p.x.abs() < 56.
        && p.y > landscape::INLAND_MIN + 4.
        && p.distance(CENTER) > 18.
        && (p.x - trail_x(p.y)).abs() > 5.)
        .then_some((n, p, 3.8 + noise(seed + 2) * 4.))
}
pub fn trees() -> impl Iterator<Item = (usize, Vec2, f32)> {
    (0..GROVES.len()).flat_map(|g| (0..14).filter_map(move |i| grove_tree(g, i)))
}
pub fn blocks(p: Vec2) -> bool {
    if p.y >= landscape::MIN.y {
        return false;
    }
    let d = (p - CENTER).abs();
    if d.x < HALF.x && d.y < HALF.y {
        return true;
    }
    GROVES.iter().enumerate().any(|(g, q)| {
        p.distance_squared(*q) < 16.0_f32.powi(2)
            && (0..14)
                .filter_map(|i| grove_tree(g, i))
                .any(|(_, q, h)| p.distance_squared(q) < (h * 0.0195 + 0.12).powi(2))
    })
}
pub fn inspect_center() -> Vec3 {
    Vec3::new(CENTER.x, YARD_HEIGHT + 1.85, CENTER.y)
}
pub fn inspect_half() -> Vec3 {
    Vec3::new(HALF.x, 1.85, HALF.y)
}

// A bank of compacted earth follows the shared height field. No stored stock
// or harvest credit is attached to scenery.
fn track() -> Mesh {
    let mut pos = Vec::new();
    let mut uv = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    for i in 0..=270 {
        let z = -80. - i as f32 * 0.5;
        let x = trail_x(z);
        let width = 0.46 + 0.15 * (z * 0.61).sin();
        for sign in [-1., 1.] {
            let p = Vec2::new(x + sign * width, z);
            pos.push([p.x, landscape::height(p) + 0.04, p.y]);
            uv.push([(sign + 1.) * 0.5, i as f32 * 0.3]);
            normals.push(landscape::normal(p).to_array());
            let tone = 0.76 + 0.22 * noise(79000 + i);
            colors.push([tone, tone, tone, 1.]);
        }
    }
    let mut indices = Vec::new();
    for i in 0..270u32 {
        let a = i * 2;
        indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

#[derive(Component)]
pub struct IndependentFarm;

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
) {
    let root = commands
        .spawn((
            Name::new(NAME),
            IndependentFarm,
            Transform::from_xyz(CENTER.x, YARD_HEIGHT, CENTER.y),
            Visibility::default(),
        ))
        .id();
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.035));
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.64, 0.52, 0.36),
        ..crate::coast::material(server, "wood")
    });
    let clay = materials.add(StandardMaterial {
        base_color: Color::srgb(0.83, 0.69, 0.46),
        ..crate::coast::material(server, "limestone")
    });
    let stone = materials.add(crate::coast::material(server, "limestone"));
    let roof = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.71, 0.49),
        base_color_texture: Some(crate::coast::texture(server, "thatch-color", true)),
        normal_map_texture: Some(crate::coast::texture(server, "thatch-normal", false)),
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    });
    let dim = materials.add(Color::srgb(0.10, 0.075, 0.045));
    let mut part = |p: Vec3, size: Vec3, material: Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(p).with_scale(size),
            ChildOf(root),
        ));
    };
    part(Vec3::new(0., 0.12, 0.), Vec3::new(3.8, 0.35, 6.1), stone);
    for x in [-1.77, 1.77] {
        part(
            Vec3::new(x, 1.25, 0.),
            Vec3::new(0.16, 2.1, 6.),
            clay.clone(),
        );
        for z in [-2.95, -1.45, 0.05, 1.55, 2.95] {
            part(
                Vec3::new(x, 1.27, z),
                Vec3::new(0.16, 2.2, 0.15),
                wood.clone(),
            );
        }
        part(
            Vec3::new(x, 2.21, 0.),
            Vec3::new(0.2, 0.18, 6.15),
            wood.clone(),
        );
    }
    part(
        Vec3::new(0., 1.25, -2.95),
        Vec3::new(3.6, 2.15, 0.15),
        wood.clone(),
    );
    for x in [-1.17, 1.17] {
        part(
            Vec3::new(x, 1.25, 2.95),
            Vec3::new(1.22, 2.15, 0.15),
            clay.clone(),
        );
    }
    part(Vec3::new(0., 1.02, 2.92), Vec3::new(1.04, 1.8, 0.10), dim);
    for x in [-0.58, 0.58] {
        part(
            Vec3::new(x, 1.21, 3.04),
            Vec3::new(0.16, 2.05, 0.18),
            wood.clone(),
        );
    }
    part(
        Vec3::new(0., 2.05, 3.04),
        Vec3::new(1.34, 0.18, 0.22),
        wood.clone(),
    );
    // Stacked tapering boards close both gables under the bowed roof.
    for z in [-2.96, 2.96] {
        for i in 0..8 {
            let y = 2.27 + i as f32 * 0.145;
            let w = (3.5 * (3.52 - y) / 1.25).max(0.25);
            part(Vec3::new(0., y, z), Vec3::new(w, 0.16, 0.13), wood.clone());
        }
    }
    for mesh in [crate::art::thatch_roof(), crate::art::thatch_ends()] {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(roof.clone()),
            Transform::from_scale(Vec3::new(1., 1., 1.15)),
            ChildOf(root),
        ));
    }
    let path_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.255, 0.15),
        perceptual_roughness: 1.,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Name::new("Inland foot track"),
        Mesh3d(meshes.add(track())),
        MeshMaterial3d(path_mat),
        Transform::default(),
        bevy::light::NotShadowCaster,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_inland_footpath_is_walkable_and_house_has_collision() {
        assert!(CENTER.distance(Vec2::new(2., 0.)) > 200.);
        let trees: Vec<_> = trees().collect();
        assert!(trees.len() >= 80);
        for (_, p, _) in trees {
            assert!(landscape::dry(p));
            assert!(!crate::world::walkable(p));
        }
        let mut p = Vec2::new(trail_x(-80.), -80.);
        assert!(crate::world::walkable(p));
        // Plan through the original forest only, then follow the separate
        // new track; no whole-world grid search is needed for future travel.
        let mut start = Vec2::new(-2.5, 6.5);
        let mut route = crate::woodland::Route::plan(start, p).expect("old coast to new trail");
        assert!(route.valid());
        while let Some(next) = route.next() {
            start = crate::world::slide(start, next - start);
            assert!(start.distance(next) < 0.002);
            route.arrive();
        }
        assert!(start.distance(p) < 0.002);
        for i in 1..=270 {
            let z = -80. - i as f32 * 0.5;
            let next = Vec2::new(trail_x(z), z);
            assert!(crate::world::walkable(next));
            p = crate::world::slide(p, next - p);
            assert!(p.distance(next) < 0.001);
        }
        assert!(p.distance(APPROACH) < 0.001);
        let stopped = crate::world::slide(p, CENTER - p);
        assert!(stopped.distance(CENTER) >= HALF.y);
        assert!(stopped.distance(p) > 1.);
        assert!(!crate::world::walkable(CENTER));
        assert!(crate::world::walkable(APPROACH));
    }
}
