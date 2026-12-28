//! Small shaggy domestic goats: a high chest, angular face, swept horns,
//! cloven hooves and an upright tail. All motion samples the owned animal.
use crate::simulation::Settlement;
use bevy::prelude::*;

pub struct GoatVisualPlugin;
impl Plugin for GoatVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}
#[derive(Component)]
struct GoatPart {
    slot: usize,
    part: Part,
}
#[derive(Clone, Copy)]
enum Part {
    Body,
    Head,
    Leg(f32, f32),
    Tail,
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
    let mut mat = |mesh: &Handle<Mesh>, color| {
        Shape(
            mesh.clone(),
            materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.96,
                ..default()
            }),
        )
    };
    let coats = [
        mat(&ball, Color::srgb(0.73, 0.67, 0.54)),
        mat(&ball, Color::srgb(0.47, 0.32, 0.21)),
        mat(&ball, Color::srgb(0.45, 0.44, 0.40)),
    ];
    let dark = mat(&ball, Color::srgb(0.19, 0.16, 0.13));
    let muzzle = mat(&ball, Color::srgb(0.50, 0.43, 0.37));
    let horn = mat(&cone, Color::srgb(0.48, 0.44, 0.35));
    let pale = mat(&ball, Color::srgb(0.74, 0.59, 0.34));
    let beard = mat(&cone, Color::srgb(0.33, 0.29, 0.23));
    for slot in 0..crate::expansion::SITES.len() {
        let c = &coats[slot % coats.len()];
        commands
            .spawn((
                Name::new(format!("Farmstead {} goat", crate::expansion::id_for(slot))),
                GoatPart {
                    slot,
                    part: Part::Body,
                },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|g| {
                g.spawn(c.at(Vec3::new(0., 0.59, -0.05), Vec3::new(0.19, 0.22, 0.365)));
                g.spawn(c.at(Vec3::new(0., 0.63, 0.24), Vec3::new(0.17, 0.24, 0.23)));
                g.spawn(c.at(Vec3::new(0., 0.60, -0.30), Vec3::new(0.16, 0.19, 0.19)));
                // Uneven hanging coat tips under the chest and belly.
                for i in 0..6 {
                    g.spawn(c.at(
                        Vec3::new(0., 0.42, -0.27 + i as f32 * 0.095),
                        Vec3::new(0.13, 0.075 + 0.017 * (i % 3) as f32, 0.085),
                    ));
                }
                for side in [-1., 1.] {
                    for fore in [-1., 1.] {
                        g.spawn((
                            GoatPart {
                                slot,
                                part: Part::Leg(side, fore),
                            },
                            Transform::default(),
                            Visibility::Inherited,
                        ))
                        .with_children(|l| {
                            l.spawn(c.at(Vec3::new(0., -0.09, 0.), Vec3::new(0.056, 0.145, 0.067)));
                            l.spawn(dark.at(
                                Vec3::new(0., -0.25, if fore > 0. { 0.015 } else { -0.028 }),
                                Vec3::new(0.026, 0.13, 0.035),
                            ));
                            for toe in [-1., 1.] {
                                l.spawn(dark.at(
                                    Vec3::new(toe * 0.022, -0.385, 0.028),
                                    Vec3::new(0.021, 0.038, 0.06),
                                ));
                            }
                        });
                    }
                }
                g.spawn((
                    GoatPart {
                        slot,
                        part: Part::Head,
                    },
                    Transform::default(),
                    Visibility::Inherited,
                ))
                .with_children(|h| {
                    h.spawn(
                        c.moved(
                            Transform::from_xyz(0., 0.105, 0.095)
                                .with_scale(Vec3::new(0.104, 0.185, 0.155))
                                .with_rotation(Quat::from_rotation_x(-0.49)),
                        ),
                    );
                    h.spawn(c.at(Vec3::new(0., 0.23, 0.22), Vec3::new(0.117, 0.126, 0.143)));
                    h.spawn(
                        c.moved(
                            Transform::from_xyz(0., 0.15, 0.34)
                                .with_rotation(Quat::from_rotation_x(0.54))
                                .with_scale(Vec3::new(0.078, 0.082, 0.156)),
                        ),
                    );
                    h.spawn(muzzle.at(Vec3::new(0., 0.11, 0.438), Vec3::new(0.079, 0.051, 0.057)));
                    h.spawn(
                        beard.moved(
                            Transform::from_xyz(0., 0.005, 0.36)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::PI))
                                .with_scale(Vec3::new(0.048, 0.17, 0.04)),
                        ),
                    );
                    for side in [-1., 1.] {
                        h.spawn(pale.at(
                            Vec3::new(side * 0.102, 0.245, 0.27),
                            Vec3::new(0.022, 0.022, 0.026),
                        ));
                        h.spawn(dark.at(
                            Vec3::new(side * 0.118, 0.245, 0.277),
                            Vec3::new(0.008, 0.008, 0.018),
                        ));
                        h.spawn(
                            c.moved(
                                Transform::from_xyz(side * 0.155, 0.257, 0.16)
                                    .with_rotation(Quat::from_rotation_z(-side * 0.55))
                                    .with_scale(Vec3::new(0.102, 0.035, 0.052)),
                            ),
                        );
                        // Two tapered segments follow the horn's backward sweep.
                        h.spawn(
                            horn.moved(
                                Transform::from_xyz(side * 0.073, 0.385, 0.185)
                                    .with_rotation(
                                        Quat::from_rotation_x(-0.34)
                                            * Quat::from_rotation_z(-side * 0.11),
                                    )
                                    .with_scale(Vec3::new(0.052, 0.18, 0.052)),
                            ),
                        );
                        h.spawn(
                            horn.moved(
                                Transform::from_xyz(side * 0.087, 0.49, 0.115)
                                    .with_rotation(Quat::from_rotation_x(-0.84))
                                    .with_scale(Vec3::new(0.033, 0.16, 0.033)),
                            ),
                        );
                    }
                });
                g.spawn((
                    GoatPart {
                        slot,
                        part: Part::Tail,
                    },
                    Transform::default(),
                    Visibility::Inherited,
                ))
                .with_children(|t| {
                    t.spawn(
                        c.moved(
                            Transform::from_xyz(0., 0.085, -0.06)
                                .with_rotation(Quat::from_rotation_x(-0.62))
                                .with_scale(Vec3::new(0.049, 0.125, 0.047)),
                        ),
                    );
                });
            });
    }
}
fn sync(s: Res<Settlement>, mut parts: Query<(&GoatPart, &mut Transform, &mut Visibility)>) {
    for (part, mut t, mut visible) in &mut parts {
        let Some(h) = s.expansion.local_goat(part.slot) else {
            *visible = Visibility::Hidden;
            continue;
        };
        let Some(p) = h.goat() else {
            *visible = Visibility::Hidden;
            continue;
        };
        *visible = Visibility::Inherited;
        let clock = h.goat_clock() as f32;
        match part.part {
            Part::Body => {
                *t = Transform::from_xyz(
                    p.position.x,
                    crate::landscape::height(p.position),
                    p.position.y,
                )
                .with_rotation(Quat::from_rotation_y(p.yaw))
            }
            Part::Head => {
                let browse = if h.goat_browsing_high() {
                    -0.22 + 0.12 * (clock * 2.9).sin()
                } else {
                    p.lower_head * 1.25
                };
                *t = Transform::from_xyz(0., 0.65, 0.25).with_rotation(
                    Quat::from_rotation_y(p.lower_head * 0.13 * (clock * 2.4).sin())
                        * Quat::from_rotation_x(browse),
                );
            }
            Part::Leg(side, fore) => {
                *t = Transform::from_xyz(side * 0.12, 0.425, fore * 0.25)
                    .with_rotation(Quat::from_rotation_x(p.step * side * fore * 1.12))
            }
            Part::Tail => {
                *t = Transform::from_xyz(0., 0.72, -0.43)
                    .with_rotation(Quat::from_rotation_z((clock * 3.1).sin() * 0.22))
            }
        }
    }
}
