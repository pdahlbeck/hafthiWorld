//! One shared well and reusable, individually tracked water vessels in both views.
use crate::{
    expansion::water::{CAPACITY, CENTER},
    simulation::Settlement,
};
use bevy::prelude::*;

pub struct WellVisualPlugin;
impl Plugin for WellVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}
#[derive(Component)]
enum Piece {
    Vessel(usize, usize),
    Liquid(usize, usize),
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.65, 0.49, 0.30),
        ..crate::coast::material(&server, "wood")
    });
    let rock = materials.add(crate::coast::material(&server, "limestone"));
    let dark = materials.add(Color::srgb(0.16, 0.12, 0.075));
    let water = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.43, 0.45),
        perceptual_roughness: 0.22,
        reflectance: 0.53,
        ..default()
    });
    let hoop = materials.add(Color::srgb(0.28, 0.21, 0.14));
    let rope = materials.add(Color::srgb(0.58, 0.47, 0.29));
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.04));
    let cylinder = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24));
    let origin = Vec3::new(CENTER.x, crate::landscape::height(CENTER), CENTER.y);
    let well = commands
        .spawn((
            Name::new("Village limestone well"),
            Transform::from_translation(origin),
            Visibility::Inherited,
        ))
        .id();
    // Two roughly laid limestone courses, each stone slightly different. The
    // opening is real; no solid cylinder obscures the shaft.
    for row in 0..3 {
        for i in 0..15 {
            let seed = 91000 + row * 31 + i;
            let a = (i as f32 + row as f32 * 0.49) * std::f32::consts::TAU / 15.0;
            let r = 0.52 + crate::world::noise(seed) * 0.035;
            let mesh = meshes.add(crate::coast::rock(seed));
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(rock.clone()),
                Transform::from_xyz(a.cos() * r, 0.085 + row as f32 * 0.17, a.sin() * r)
                    .with_rotation(Quat::from_rotation_y(-a))
                    .with_scale(Vec3::new(0.17, 0.42, 0.19)),
                ChildOf(well),
            ));
        }
    }
    // A dark inner pool, rough oak posts and a horizontal wooden windlass.
    commands.spawn((
        Mesh3d(cylinder.clone()),
        MeshMaterial3d(dark.clone()),
        Transform::from_xyz(0., 0.025, 0.).with_scale(Vec3::new(0.40, 0.04, 0.40)),
        ChildOf(well),
    ));
    commands.spawn((
        Mesh3d(cylinder.clone()),
        MeshMaterial3d(water.clone()),
        Transform::from_xyz(0., 0.052, 0.).with_scale(Vec3::new(0.35, 0.012, 0.35)),
        ChildOf(well),
    ));
    for z in [-0.60, 0.60] {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(wood.clone()),
            Transform::from_xyz(0., 0.85, z).with_scale(Vec3::new(0.14, 1.7, 0.14)),
            ChildOf(well),
        ));
    }
    commands.spawn((
        Mesh3d(cylinder.clone()),
        MeshMaterial3d(wood.clone()),
        Transform::from_xyz(0., 1.43, 0.)
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(0.082, 1.40, 0.082)),
        ChildOf(well),
    ));
    commands.spawn((
        Mesh3d(cylinder.clone()),
        MeshMaterial3d(rope.clone()),
        Transform::from_xyz(0., 0.87, 0.).with_scale(Vec3::new(0.013, 1.0, 0.013)),
        ChildOf(well),
    ));
    let crank = meshes.add(crate::art::tube(
        &[
            Vec3::new(0., 1.43, 0.68),
            Vec3::new(0.22, 1.43, 0.68),
            Vec3::new(0.22, 1.43, 0.88),
        ],
        0.028,
    ));
    commands.spawn((
        Mesh3d(crank),
        MeshMaterial3d(wood.clone()),
        Transform::default(),
        ChildOf(well),
    ));
    // Two physical reusable vessels per household. The same entity moves
    // from the actor's hand to the shaft and back to the home store.
    let handle_points: Vec<_> = (0..=16)
        .map(|i| {
            let a = i as f32 * std::f32::consts::PI / 16.;
            Vec3::new(a.cos() * 0.13, 0.25 + a.sin() * 0.12, 0.)
        })
        .collect();
    let handle = meshes.add(crate::art::tube(&handle_points, 0.012));
    for slot in 0..crate::expansion::water::HOME_COUNT {
        for vessel in 0..CAPACITY {
            let root = commands
                .spawn((
                    Name::new(format!(
                        "Farmstead {} water bucket {}",
                        crate::expansion::water::household(slot),
                        vessel + 1
                    )),
                    Piece::Vessel(slot, vessel),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            for (mat, y, size) in [
                (wood.clone(), 0.125, Vec3::new(0.13, 0.25, 0.13)),
                (hoop.clone(), 0.043, Vec3::new(0.138, 0.022, 0.138)),
                (hoop.clone(), 0.219, Vec3::new(0.138, 0.022, 0.138)),
                (dark.clone(), 0.252, Vec3::new(0.116, 0.008, 0.116)),
            ] {
                commands.spawn((
                    Mesh3d(cylinder.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_xyz(0., y, 0.).with_scale(size),
                    ChildOf(root),
                ));
            }
            commands.spawn((
                Mesh3d(cylinder.clone()),
                MeshMaterial3d(water.clone()),
                Piece::Liquid(slot, vessel),
                Visibility::Hidden,
                Transform::from_xyz(0., 0.259, 0.).with_scale(Vec3::new(0.104, 0.006, 0.104)),
                ChildOf(root),
            ));
            commands.spawn((
                Mesh3d(handle.clone()),
                MeshMaterial3d(hoop.clone()),
                Transform::default(),
                ChildOf(root),
            ));
        }
    }
}

fn sync(s: Res<Settlement>, mut pieces: Query<(&Piece, &mut Transform, &mut Visibility)>) {
    for (piece, mut t, mut visible) in &mut pieces {
        let (slot, vessel) = match *piece {
            Piece::Vessel(s, v) | Piece::Liquid(s, v) => (s, v),
        };
        let view = s.expansion.water_vessel(slot, vessel);
        match *piece {
            Piece::Vessel(..) => {
                if let Some((at, _)) = view {
                    *t = at;
                    *visible = Visibility::Inherited;
                } else {
                    *visible = Visibility::Hidden;
                }
            }
            Piece::Liquid(..) => {
                *visible = if view.is_some_and(|(_, full)| full) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}
