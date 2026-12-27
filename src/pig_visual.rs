//! Distinct domestic pig silhouette and low, stop-and-go foraging motion.
//! The root follows the paid household animal, not the camera or a looping walk.
use crate::simulation::Settlement;
use bevy::prelude::*;

pub struct PigVisualPlugin;
impl Plugin for PigVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}
#[derive(Component)]
struct PigPart {
    slot: usize,
    kind: Part,
}
#[derive(Clone, Copy)]
enum Part {
    Body,
    Head,
    Leg(f32, f32),
    Tail,
    RootedGround(usize),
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
    let ball = meshes.add(Sphere::new(1.).mesh().uv(18, 12));
    let cone = meshes.add(Cone::new(1., 1.));
    let flat = meshes.add(crate::art::softened_box(Vec3::ONE, 0.07));
    let mut mat = |mesh: &Handle<Mesh>, color| {
        Shape(
            mesh.clone(),
            materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.94,
                ..default()
            }),
        )
    };
    let coats = [
        mat(&ball, Color::srgb(0.39, 0.265, 0.185)),
        mat(&ball, Color::srgb(0.53, 0.405, 0.31)),
        mat(&ball, Color::srgb(0.28, 0.225, 0.19)),
    ];
    let dark = mat(&ball, Color::srgb(0.18, 0.13, 0.105));
    let muzzle = mat(&ball, Color::srgb(0.52, 0.34, 0.30));
    let snout = mat(&ball, Color::srgb(0.65, 0.45, 0.38));
    let eyes = mat(&ball, Color::srgb(0.065, 0.045, 0.035));
    let ear = mat(&cone, Color::srgb(0.41, 0.27, 0.21));
    let bristle = mat(&cone, Color::srgb(0.15, 0.105, 0.08));
    let dirt = mat(&flat, Color::srgb(0.35, 0.24, 0.14));
    for slot in 0..crate::expansion::SITES.len() {
        let coat = &coats[slot % coats.len()];
        commands
            .spawn((
                Name::new(format!("Farmstead {} pig", crate::expansion::id_for(slot))),
                PigPart {
                    slot,
                    kind: Part::Body,
                },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|c| {
                // Narrower shoulders, deeper chest and tapered haunches.
                c.spawn(coat.at(Vec3::new(0., 0.46, -0.045), Vec3::new(0.255, 0.27, 0.47)));
                c.spawn(coat.at(Vec3::new(0., 0.48, 0.225), Vec3::new(0.22, 0.28, 0.28)));
                c.spawn(coat.at(Vec3::new(0., 0.425, -0.33), Vec3::new(0.221, 0.225, 0.23)));
                c.spawn(dark.at(Vec3::new(0., 0.665, 0.11), Vec3::new(0.12, 0.065, 0.35)));
                // A sparse ridge of dark guard hair, integrated with the matte coat.
                for i in 0..8 {
                    c.spawn(
                        bristle.moved(
                            Transform::from_xyz(0., 0.71, 0.27 - i as f32 * 0.066)
                                .with_rotation(Quat::from_rotation_x(-0.4))
                                .with_scale(Vec3::new(0.019, 0.075, 0.022)),
                        ),
                    );
                }
                for side in [-1., 1.] {
                    for fore in [-1., 1.] {
                        c.spawn((
                            PigPart {
                                slot,
                                kind: Part::Leg(side, fore),
                            },
                            Transform::default(),
                            Visibility::Inherited,
                        ))
                        .with_children(|leg| {
                            leg.spawn(
                                coat.at(Vec3::new(0., -0.09, 0.), Vec3::new(0.077, 0.143, 0.075)),
                            );
                            leg.spawn(
                                dark.at(
                                    Vec3::new(0., -0.222, 0.018),
                                    Vec3::new(0.043, 0.093, 0.05),
                                ),
                            );
                            leg.spawn(
                                dark.at(
                                    Vec3::new(0., -0.29, 0.038),
                                    Vec3::new(0.054, 0.045, 0.065),
                                ),
                            );
                        });
                    }
                }
                c.spawn((
                    PigPart {
                        slot,
                        kind: Part::Head,
                    },
                    Transform::default(),
                    Visibility::Inherited,
                ))
                .with_children(|head| {
                    head.spawn(coat.at(Vec3::new(0., 0.025, 0.115), Vec3::new(0.178, 0.175, 0.20)));
                    // Distinct elongated, tapered snout with a flattened nose disk.
                    head.spawn(
                        coat.moved(
                            Transform::from_xyz(0., -0.055, 0.27)
                                .with_rotation(Quat::from_rotation_x(0.30))
                                .with_scale(Vec3::new(0.126, 0.109, 0.195)),
                        ),
                    );
                    head.spawn(
                        muzzle.at(Vec3::new(0., -0.088, 0.378), Vec3::new(0.106, 0.075, 0.09)),
                    );
                    head.spawn(
                        snout.at(Vec3::new(0., -0.09, 0.447), Vec3::new(0.111, 0.077, 0.029)),
                    );
                    for side in [-1., 1.] {
                        head.spawn(dark.at(
                            Vec3::new(side * 0.043, -0.078, 0.47),
                            Vec3::new(0.025, 0.02, 0.012),
                        ));
                        head.spawn(eyes.at(
                            Vec3::new(side * 0.152, 0.065, 0.17),
                            Vec3::new(0.023, 0.02, 0.025),
                        ));
                        head.spawn(
                            ear.moved(
                                Transform::from_xyz(side * 0.119, 0.183, 0.055)
                                    .with_rotation(
                                        Quat::from_rotation_z(-side * 0.48)
                                            * Quat::from_rotation_x(-0.34),
                                    )
                                    .with_scale(Vec3::new(0.070, 0.215, 0.035)),
                            ),
                        );
                    }
                });
                c.spawn((
                    PigPart {
                        slot,
                        kind: Part::Tail,
                    },
                    Transform::default(),
                    Visibility::Inherited,
                ))
                .with_children(|tail| {
                    tail.spawn(
                        coat.moved(
                            Transform::from_xyz(0., 0.04, -0.09)
                                .with_rotation(Quat::from_rotation_x(-0.55))
                                .with_scale(Vec3::new(0.027, 0.028, 0.11)),
                        ),
                    );
                    tail.spawn(
                        coat.moved(
                            Transform::from_xyz(0.033, 0.107, -0.17)
                                .with_rotation(Quat::from_rotation_z(-0.63))
                                .with_scale(Vec3::new(0.024, 0.075, 0.026)),
                        ),
                    );
                    tail.spawn(coat.at(
                        Vec3::new(0.063, 0.15, -0.15),
                        Vec3::new(0.028, 0.033, 0.032),
                    ));
                });
            });
        // Three irregular soil patches where the pig has actually been rooting;
        // the worn ground appearance does not create food or inventory.
        for i in 0..3 {
            commands.spawn((
                Name::new("Pig rooting ground"),
                PigPart {
                    slot,
                    kind: Part::RootedGround(i),
                },
                dirt.at(Vec3::ZERO, Vec3::ONE),
                Visibility::Hidden,
            ));
        }
    }
}
fn sync(s: Res<Settlement>, mut parts: Query<(&PigPart, &mut Transform, &mut Visibility)>) {
    for (part, mut t, mut visible) in &mut parts {
        let Some(h) = s.expansion.local_pig(part.slot) else {
            *visible = Visibility::Hidden;
            continue;
        };
        let Some(p) = h.pig() else {
            *visible = Visibility::Hidden;
            continue;
        };
        *visible = Visibility::Inherited;
        let clock = h.pig_clock() as f32;
        let resting = h.pig_resting();
        match part.kind {
            Part::Body => {
                *t = Transform::from_xyz(
                    p.position.x,
                    crate::landscape::height(p.position) - if resting { 0.11 } else { 0. },
                    p.position.y,
                )
                .with_rotation(Quat::from_rotation_y(p.yaw));
            }
            Part::Head => {
                *t = Transform::from_xyz(0., 0.435, 0.295).with_rotation(
                    Quat::from_rotation_y(p.lower_head * 0.16 * (clock * 3.4).sin())
                        * Quat::from_rotation_x(
                            p.lower_head * 0.99 + if resting { 0.22 } else { 0. },
                        ),
                );
            }
            Part::Leg(side, fore) => {
                *t = Transform::from_xyz(side * 0.153, 0.325, fore * 0.27).with_rotation(
                    Quat::from_rotation_x(if resting {
                        fore * 0.43
                    } else {
                        p.step * side * fore * 0.84
                    }),
                );
            }
            Part::Tail => {
                *t = Transform::from_xyz(0., 0.48, -0.49).with_rotation(Quat::from_rotation_y(
                    (clock * 2.7).sin() * if resting { 0.08 } else { 0.22 },
                ));
            }
            Part::RootedGround(i) => {
                let Some(at) = h.pig_rooted_ground(i) else {
                    *visible = Visibility::Hidden;
                    continue;
                };
                *t = Transform::from_xyz(at.x, crate::landscape::height(at) + 0.014, at.y)
                    .with_rotation(Quat::from_rotation_arc(
                        Vec3::Y,
                        crate::landscape::normal(at),
                    ))
                    .with_scale(Vec3::new(
                        0.72 + i as f32 * 0.1,
                        0.025,
                        0.47 + i as f32 * 0.08,
                    ));
            }
        }
    }
}
