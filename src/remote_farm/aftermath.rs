//! Stylized, non-graphic fictional aftermath. The saved event owns the clock;
//! these meshes are presentation only and never affect movement or resources.
use super::family::AFTERMATH_SECONDS;
use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct Intact;
#[derive(Component)]
pub(crate) enum Remains {
    Ruin,
    Glow { base: Vec3, phase: f32 },
    Smoke { base: Vec3, phase: f32 },
}

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    root: Entity,
    block: &Handle<Mesh>,
) {
    let charred = materials.add(Color::srgb(0.13, 0.095, 0.075));
    let weathered = materials.add(Color::srgb(0.25, 0.18, 0.13));
    let rubble = materials.add(Color::srgb(0.33, 0.29, 0.23));
    // Leave the original foundation; the roof silhouette is permanently
    // replaced with uneven surviving beams and scattered collapsed boards.
    for (x, z, h, lean) in [
        (-1.72, -2.72, 1.6, -0.15),
        (1.72, -2.72, 0.85, 0.18),
        (-1.7, -0.95, 1.2, 0.09),
        (1.72, 0.8, 1.9, -0.10),
        (-1.68, 2.67, 1.5, 0.13),
        (1.67, 2.75, 0.65, -0.16),
    ] {
        commands.spawn((
            Name::new("Surviving charred post"),
            Mesh3d(block.clone()),
            MeshMaterial3d(charred.clone()),
            Transform::from_xyz(x, 0.27 + h * 0.5, z)
                .with_rotation(Quat::from_rotation_z(lean))
                .with_scale(Vec3::new(0.19, h, 0.20)),
            Visibility::Hidden,
            Remains::Ruin,
            ChildOf(root),
        ));
    }
    for i in 0..15 {
        let n = i as u32 * 7 + 84500;
        let x = super::noise(n) * 2.7 - 1.35;
        let z = super::noise(n + 1) * 4.9 - 2.45;
        let y = 0.38 + super::noise(n + 2) * 0.28;
        let tint = if i % 3 == 0 {
            rubble.clone()
        } else if i % 2 == 0 {
            charred.clone()
        } else {
            weathered.clone()
        };
        commands.spawn((
            Name::new("Collapsed house debris"),
            Mesh3d(block.clone()),
            MeshMaterial3d(tint),
            Transform::from_xyz(x, y, z)
                .with_rotation(
                    Quat::from_rotation_y(super::noise(n + 3) * 6.28)
                        * Quat::from_rotation_x(super::noise(n + 4) * 0.18 - 0.09),
                )
                .with_scale(Vec3::new(
                    0.18 + super::noise(n + 5) * 0.35,
                    0.13,
                    0.7 + super::noise(n + 6) * 1.45,
                )),
            Visibility::Hidden,
            Remains::Ruin,
            ChildOf(root),
        ));
    }
    let glow_mesh = meshes.add(Cone::new(0.42, 1.5));
    let glow = materials.add(StandardMaterial {
        base_color: Color::srgb(1., 0.34, 0.065),
        emissive: LinearRgba::new(2.4, 0.62, 0.12, 1.),
        unlit: true,
        ..default()
    });
    let smoke_mesh = meshes.add(Sphere::new(1.).mesh().ico(2).expect("smoke silhouette"));
    let smoke = materials.add(StandardMaterial {
        base_color: Color::srgba(0.19, 0.18, 0.17, 0.62),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for (i, p) in [
        Vec3::new(-0.7, 0.78, -1.6),
        Vec3::new(0.7, 0.9, -0.5),
        Vec3::new(-0.45, 0.8, 1.4),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((
            Name::new("Fictional aftermath glow"),
            Mesh3d(glow_mesh.clone()),
            MeshMaterial3d(glow.clone()),
            Transform::from_translation(p),
            Visibility::Hidden,
            Remains::Glow {
                base: p,
                phase: i as f32 * 2.1,
            },
            bevy::light::NotShadowCaster,
            ChildOf(root),
        ));
    }
    for i in 0..10 {
        let p = Vec3::new(
            -0.3 + (i % 3) as f32 * 0.25,
            1.25,
            (i % 4) as f32 * 0.45 - 0.65,
        );
        commands.spawn((
            Name::new("Stylized smoke"),
            Mesh3d(smoke_mesh.clone()),
            MeshMaterial3d(smoke.clone()),
            Transform::from_translation(p),
            Visibility::Hidden,
            Remains::Smoke {
                base: p,
                phase: i as f32 / 10.,
            },
            bevy::light::NotShadowCaster,
            ChildOf(root),
        ));
    }
}

pub(crate) fn sync(
    s: Res<crate::simulation::Settlement>,
    mut intact: Query<&mut Visibility, (With<Intact>, Without<Remains>)>,
    mut remains: Query<(&Remains, &mut Visibility, &mut Transform), Without<Intact>>,
) {
    let after = s.remote_family.as_ref().and_then(|f| f.aftermath.as_ref());
    for mut visibility in &mut intact {
        *visibility = if after.is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for (part, mut visibility, mut tr) in &mut remains {
        *visibility = Visibility::Hidden;
        let Some(a) = after else {
            continue;
        };
        let t = a.elapsed as f32;
        let fade = (1. - t / AFTERMATH_SECONDS as f32).clamp(0., 1.);
        match *part {
            Remains::Ruin => *visibility = Visibility::Inherited,
            Remains::Glow { base, phase } if fade > 0.15 => {
                *visibility = Visibility::Inherited;
                let flicker = 0.8 + (t * 6. + phase).sin() * 0.16;
                tr.translation = base;
                tr.scale = Vec3::new(0.85, flicker * fade.sqrt(), 0.8);
                tr.rotation = Quat::from_rotation_z((t * 3. + phase).sin() * 0.16);
            }
            Remains::Smoke { base, phase } if fade > 0. => {
                let u = (phase + t * 0.19).fract();
                let size = (0.32 + u * 0.75) * fade.sqrt();
                *visibility = Visibility::Inherited;
                tr.translation =
                    base + Vec3::new(u * 1.35, u * 4.6, (phase * 9. + t * 0.5).sin() * u * 0.48);
                tr.scale = Vec3::new(size * 1.2, size * 1.1, size);
                tr.rotation = Quat::from_rotation_y(phase * 6.28);
            }
            _ => {}
        }
    }
}
