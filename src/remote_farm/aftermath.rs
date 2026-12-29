//! Stylized, non-graphic fictional aftermath. The saved event owns the clock;
//! these meshes are presentation only and never affect movement or resources.
use super::family::AFTERMATH_SECONDS;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
const ROOF_SECONDS: f32 = 8.;
const WALL_SECONDS: f32 = 12.;

fn soft_sprite(glow: bool) -> Image {
    // An original painted alpha shape: a tapered warm lick or soft grey
    // overlapping puffs with feathered edges, never an opaque sphere.
    let side = 96u32;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let p = Vec2::new(
                (x as f32 + 0.5) / side as f32,
                (y as f32 + 0.5) / side as f32,
            );
            let q = p * 2. - Vec2::ONE;
            if glow {
                let v = 1. - p.y;
                let width = (0.62 * (1. - v).powf(0.7)).max(0.035);
                let lean = (v * 5.3).sin() * v * 0.18;
                let edge = (1. - ((q.x - lean) / width).abs()).clamp(0., 1.);
                let alpha = (edge * (v * 12.).min(1.) * ((1. - v) * 7.).min(1.)).powf(0.65);
                pixels.extend_from_slice(&[
                    255,
                    (88. + 152. * edge * (1. - v)) as u8,
                    (16. + 76. * edge * (1. - v)) as u8,
                    (alpha * 225.) as u8,
                ]);
            } else {
                let mut a = 0.0_f32;
                for (center, width) in [
                    (Vec2::new(-0.2, 0.12), 0.72),
                    (Vec2::new(0.34, -0.05), 0.55),
                    (Vec2::new(-0.17, -0.31), 0.55),
                    (Vec2::new(0.12, 0.39), 0.51),
                ] {
                    a = a.max((1. - q.distance(center) / width).clamp(0., 1.).powf(1.45));
                }
                let vignette = (1. - q.length()).clamp(0., 1.).sqrt();
                let mottled = 0.88 + 0.12 * (q.x * 17. + q.y * 11.).sin() * (q.y * 21.).cos();
                let alpha = (a * vignette * mottled * 0.93).clamp(0., 1.);
                pixels.extend_from_slice(&[68, 64, 59, (alpha * 255.) as u8]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

#[derive(Component)]
pub(crate) enum Intact {
    Roof,
    Wall,
}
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
    images: &mut Assets<Image>,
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
    commands.spawn((
        Name::new("Darkened floor within the ruined foundation"),
        Mesh3d(block.clone()),
        MeshMaterial3d(rubble.clone()),
        Transform::from_xyz(0., 0.306, 0.).with_scale(Vec3::new(3.55, 0.08, 5.75)),
        Visibility::Hidden,
        Remains::Ruin,
        ChildOf(root),
    ));
    for i in 0..20 {
        let n = 93300 + i * 5;
        let z = -2.72 + (i % 10) as f32 * 0.56;
        let x = if i < 10 { -1.65 } else { 1.65 };
        let h = 0.16 + super::noise(n) * 0.52;
        if i % 4 == 2 {
            continue;
        }
        commands.spawn((
            Name::new("Uneven surviving wall fragment"),
            Mesh3d(block.clone()),
            MeshMaterial3d(if i % 3 == 0 {
                weathered.clone()
            } else {
                rubble.clone()
            }),
            Transform::from_xyz(x, 0.31 + h * 0.5, z)
                .with_rotation(Quat::from_rotation_y(super::noise(n + 1) * 0.28 - 0.14))
                .with_scale(Vec3::new(
                    0.22 + super::noise(n + 2) * 0.13,
                    h,
                    0.49 + super::noise(n + 3) * 0.16,
                )),
            Visibility::Hidden,
            Remains::Ruin,
            ChildOf(root),
        ));
    }
    let glow_mesh = meshes.add(Rectangle::new(1., 1.));
    let glow = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(soft_sprite(true))),
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let smoke_mesh = meshes.add(Rectangle::new(1., 1.));
    let smoke = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(soft_sprite(false))),
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    for (i, p) in [
        Vec3::new(-0.7, 0.78, -1.6),
        Vec3::new(0.7, 0.9, -0.5),
        Vec3::new(-0.45, 0.8, 1.4),
        Vec3::new(0.95, 0.75, 1.5),
        Vec3::new(-1.28, 0.74, 0.6),
        Vec3::new(0.45, 0.72, -2.0),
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
    for i in 0..18 {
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
                phase: i as f32 / 18.,
            },
            bevy::light::NotShadowCaster,
            ChildOf(root),
        ));
    }
}

pub(crate) fn sync(
    s: Res<crate::simulation::Settlement>,
    camera: Query<&Transform, (With<Camera3d>, Without<Remains>)>,
    mut intact: Query<(&Intact, &mut Visibility), Without<Remains>>,
    mut remains: Query<(&Remains, &mut Visibility, &mut Transform), Without<Intact>>,
) {
    let after = s.remote_family.as_ref().and_then(|f| f.aftermath.as_ref());
    let facing = camera.single().map_or(Quat::IDENTITY, |c| c.rotation);
    for (part, mut visibility) in &mut intact {
        let threshold = match part {
            Intact::Roof => ROOF_SECONDS,
            Intact::Wall => WALL_SECONDS,
        };
        *visibility = if after.is_some_and(|a| a.elapsed as f32 >= threshold) {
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
            Remains::Ruin if t >= ROOF_SECONDS => *visibility = Visibility::Inherited,
            Remains::Glow { base, phase } if fade > 0.15 => {
                *visibility = Visibility::Inherited;
                let flicker = 0.8 + (t * 6. + phase).sin() * 0.16;
                let rise = if t < ROOF_SECONDS {
                    2.6
                } else if t < WALL_SECONDS {
                    1.0
                } else {
                    0.
                };
                tr.translation = base + Vec3::Y * rise;
                tr.scale = Vec3::new(1.0, 2.1 * flicker * fade.sqrt(), 1.);
                tr.rotation = facing * Quat::from_rotation_z((t * 3. + phase).sin() * 0.16);
            }
            Remains::Smoke { base, phase } if fade > 0. => {
                let u = (phase + t * 0.19).fract();
                let size = (1.8 + u * 2.6) * fade.sqrt();
                *visibility = Visibility::Inherited;
                tr.translation = base
                    + Vec3::new(
                        u * 1.65,
                        u * 5.0 + if t < ROOF_SECONDS { 1.8 } else { 0. },
                        (phase * 9. + t * 0.5).sin() * u * 0.68,
                    );
                tr.scale = Vec3::new(size * 1.2, size * 1.1, 1.);
                tr.rotation = facing * Quat::from_rotation_z(phase * 6.28);
            }
            _ => {}
        }
    }
}
