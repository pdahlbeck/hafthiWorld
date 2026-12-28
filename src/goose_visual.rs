//! A paid pair of domestic geese. The visible birds sample the same two
//! persistent feeding paths in either camera mode, not a decorative particle.
use crate::simulation::Settlement;
use bevy::prelude::*;

pub struct GooseVisualPlugin;
impl Plugin for GooseVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}
#[derive(Component)]
struct GoosePart {
    slot: usize,
    bird: usize,
    part: Part,
}
#[derive(Clone, Copy)]
enum Part {
    Body,
    Neck,
    Leg(f32),
}
#[derive(Clone)]
struct Shape(Handle<Mesh>, Handle<StandardMaterial>);
impl Shape {
    fn at(&self, p: Vec3, s: Vec3) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform) {
        self.moved(Transform::from_translation(p).with_scale(s))
    }
    fn moved(&self, t: Transform) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform) {
        (Mesh3d(self.0.clone()), MeshMaterial3d(self.1.clone()), t)
    }
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let ball = meshes.add(Sphere::new(1.).mesh().uv(20, 14));
    let mut mat = |color| {
        Shape(
            ball.clone(),
            materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.94,
                ..default()
            }),
        )
    };
    let coats = [
        (
            mat(Color::srgb(0.84, 0.82, 0.73)),
            mat(Color::srgb(0.72, 0.70, 0.63)),
            mat(Color::srgb(0.92, 0.89, 0.80)),
        ),
        (
            mat(Color::srgb(0.54, 0.53, 0.48)),
            mat(Color::srgb(0.41, 0.40, 0.36)),
            mat(Color::srgb(0.66, 0.65, 0.59)),
        ),
    ];
    let bill = mat(Color::srgb(0.87, 0.48, 0.14));
    let feet = mat(Color::srgb(0.73, 0.35, 0.12));
    let eye = mat(Color::srgb(0.13, 0.10, 0.08));
    for slot in 0..crate::expansion::SITES.len() {
        for bird in 0..2 {
            let (coat, wing, chest) = &coats[(bird + slot) % 2];
            let part = |part| GoosePart { slot, bird, part };
            commands
                .spawn((
                    Name::new(format!(
                        "Farmstead {} goose {}",
                        crate::expansion::id_for(slot),
                        bird + 1
                    )),
                    part(Part::Body),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|g| {
                    g.spawn(coat.at(Vec3::new(0., 0.33, -0.035), Vec3::new(0.175, 0.19, 0.325)));
                    g.spawn(chest.at(Vec3::new(0., 0.33, 0.18), Vec3::new(0.145, 0.17, 0.16)));
                    // Layered folded flight feathers, narrow raised tail, and
                    // a broad body distinguish these geese from the hens.
                    for side in [-1., 1.] {
                        g.spawn(
                            wing.moved(
                                Transform::from_xyz(side * 0.125, 0.38, -0.055)
                                    .with_rotation(Quat::from_rotation_x(-0.15))
                                    .with_scale(Vec3::new(0.072, 0.13, 0.246)),
                            ),
                        );
                        for i in 0..4 {
                            g.spawn(
                                coat.moved(
                                    Transform::from_xyz(
                                        side * (0.151 - i as f32 * 0.009),
                                        0.36 + i as f32 * 0.026,
                                        -0.15 - i as f32 * 0.022,
                                    )
                                    .with_rotation(Quat::from_rotation_x(-0.18))
                                    .with_scale(Vec3::new(0.044, 0.034, 0.13)),
                                ),
                            );
                        }
                        g.spawn((
                            part(Part::Leg(side)),
                            Transform::default(),
                            Visibility::Inherited,
                        ))
                        .with_children(|l| {
                            l.spawn(
                                feet.at(Vec3::new(0., -0.076, 0.), Vec3::new(0.018, 0.082, 0.022)),
                            );
                            // A flat web with three overlapping toe lobes.
                            l.spawn(
                                feet.at(
                                    Vec3::new(0., -0.145, 0.045),
                                    Vec3::new(0.055, 0.018, 0.072),
                                ),
                            );
                            for toe in [-1., 0., 1.] {
                                l.spawn(
                                    feet.moved(
                                        Transform::from_xyz(toe * 0.035, -0.145, 0.081)
                                            .with_rotation(Quat::from_rotation_y(toe * 0.27))
                                            .with_scale(Vec3::new(0.019, 0.014, 0.049)),
                                    ),
                                );
                            }
                        });
                    }
                    g.spawn(
                        wing.moved(
                            Transform::from_xyz(0., 0.41, -0.32)
                                .with_rotation(Quat::from_rotation_x(0.27))
                                .with_scale(Vec3::new(0.105, 0.065, 0.16)),
                        ),
                    );
                    g.spawn((
                        part(Part::Neck),
                        Transform::default(),
                        Visibility::Inherited,
                    ))
                    .with_children(|n| {
                        // Closely overlapping tapered sections form the
                        // characteristic continuous S-shaped goose neck.
                        for (y, z, r, ry, angle) in [
                            (0.05, 0.035, 0.092, 0.13, -0.48),
                            (0.19, 0.091, 0.065, 0.12, -0.20),
                            (0.31, 0.093, 0.049, 0.105, 0.12),
                            (0.41, 0.091, 0.041, 0.095, -0.19),
                        ] {
                            n.spawn(
                                chest.moved(
                                    Transform::from_xyz(0., y, z)
                                        .with_rotation(Quat::from_rotation_x(angle))
                                        .with_scale(Vec3::new(r, ry, r)),
                                ),
                            );
                        }
                        n.spawn(coat.at(Vec3::new(0., 0.49, 0.13), Vec3::new(0.067, 0.074, 0.088)));
                        n.spawn(
                            bill.at(Vec3::new(0., 0.474, 0.218), Vec3::new(0.044, 0.022, 0.072)),
                        );
                        n.spawn(
                            bill.at(Vec3::new(0., 0.462, 0.268), Vec3::new(0.032, 0.013, 0.034)),
                        );
                        for side in [-1., 1.] {
                            n.spawn(eye.at(
                                Vec3::new(side * 0.058, 0.51, 0.163),
                                Vec3::new(0.009, 0.013, 0.013),
                            ));
                        }
                    });
                });
        }
    }
}
fn sync(s: Res<Settlement>, mut parts: Query<(&GoosePart, &mut Transform, &mut Visibility)>) {
    for (part, mut t, mut visible) in &mut parts {
        let Some(h) = s.expansion.local_geese(part.slot) else {
            *visible = Visibility::Hidden;
            continue;
        };
        let Some(p) = h.goose(part.bird) else {
            *visible = Visibility::Hidden;
            continue;
        };
        *visible = Visibility::Inherited;
        let clock = h.goose_clock() as f32 + part.bird as f32 * 1.1;
        match part.part {
            Part::Body => {
                *t = Transform::from_xyz(
                    p.position.x,
                    crate::landscape::height(p.position) + p.step.abs() * 0.018,
                    p.position.y,
                )
                .with_rotation(Quat::from_rotation_y(p.yaw))
                .with_scale(Vec3::splat(if part.bird == 0 { 1. } else { 0.93 }));
            }
            Part::Neck => {
                // Reach the ground with the head, not by rolling the whole body.
                let dip = (p.lower_head * (1.72 + 0.11 * (clock * 7.1).sin())).min(1.62);
                *t = Transform::from_xyz(0., 0.32, 0.19).with_rotation(
                    Quat::from_rotation_y(p.lower_head * 0.12 * (clock * 2.1).sin())
                        * Quat::from_rotation_x(dip + p.step * 0.17),
                );
            }
            Part::Leg(side) => {
                *t = Transform::from_xyz(side * 0.075, 0.163, 0.012)
                    .with_rotation(Quat::from_rotation_x(p.step * side * 1.5));
            }
        }
    }
}
