//! Shared-world meshes for the household poultry, their eggs, and the child.
#[cfg(test)]
use crate::poultry::HENS;
use crate::{
    poultry::{Chore, Egg, NESTS, SLOTS},
    simulation::{Settlement, SimulationClock},
};
use bevy::prelude::*;

pub struct PoultryVisualPlugin;
impl Plugin for PoultryVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}

#[derive(Component)]
enum Piece {
    Hen(usize),
    Head(usize),
    HenLeg(usize, f32),
    Child,
    ChildTorso,
    ChildLeg(f32),
    Basket,
    Yard(Vec2),
    Feed,
    Crate,
    Egg(usize),
}
#[derive(Component)]
struct Site(usize); // 0 is the founding farm; 1.. are permanent migrant slots.
#[derive(Clone)]
struct Shape {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

impl Shape {
    fn mesh(&self, transform: Transform) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform) {
        (
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            transform,
        )
    }

    fn scaled(
        &self,
        p: (f32, f32, f32),
        scale: (f32, f32, f32),
    ) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform) {
        self.mesh(
            Transform::from_xyz(p.0, p.1, p.2).with_scale(Vec3::new(scale.0, scale.1, scale.2)),
        )
    }
}

const CHILD_SCALE: f32 = 1.16;

fn base(p: Vec2) -> Vec3 {
    Vec3::new(p.x, crate::landscape::height(p), p.y)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let sphere = meshes.add(Sphere::new(1.0).mesh().uv(18, 12));
    let cone = meshes.add(Cone::new(1., 1.));
    let box_mesh = meshes.add(crate::art::softened_box(Vec3::ONE, 0.085));
    let mut paint = |mesh: &Handle<Mesh>, rgb: (f32, f32, f32)| Shape {
        mesh: mesh.clone(),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(rgb.0, rgb.1, rgb.2),
            perceptual_roughness: 0.9,
            ..default()
        }),
    };
    let slate = paint(&sphere, (0.25, 0.24, 0.24));
    let cream = paint(&sphere, (0.79, 0.69, 0.53));
    let amber = paint(&sphere, (0.68, 0.40, 0.20));
    let dark = paint(&sphere, (0.19, 0.12, 0.11));
    let scarlet = paint(&sphere, (0.62, 0.18, 0.14));
    let gold = paint(&cone, (0.76, 0.49, 0.17));
    let legs = paint(&sphere, (0.63, 0.45, 0.28));
    let eye = paint(&sphere, (0.075, 0.057, 0.037));
    let egg = paint(&sphere, (0.91, 0.82, 0.65));
    let straw = paint(&sphere, (0.49, 0.37, 0.20));
    let wood = paint(&box_mesh, (0.34, 0.25, 0.17));
    let skin = paint(&sphere, (0.69, 0.49, 0.36));
    let hair = paint(&sphere, (0.26, 0.16, 0.09));
    let tunic = paint(&sphere, (0.29, 0.43, 0.48));
    let skirt = paint(&cone, (0.25, 0.38, 0.43));
    let belt = paint(&sphere, (0.34, 0.25, 0.16));
    let trousers = paint(&sphere, (0.38, 0.32, 0.22));
    let boots = paint(&sphere, (0.21, 0.17, 0.13));
    let basket = paint(&sphere, (0.64, 0.43, 0.23));

    for site in 0..=crate::expansion::SITES.len() {
        for (i, nest) in NESTS.into_iter().enumerate() {
            let (body, wings) = if i == 0 {
                (&amber, &dark)
            } else {
                (&cream, &slate)
            };
            commands
                .spawn((
                    Site(site),
                    Piece::Hen(i),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|hen| {
                    hen.spawn(body.scaled((0., 0.26, 0.), (0.13, 0.147, 0.205)));
                    hen.spawn(body.scaled((0., 0.284, 0.105), (0.112, 0.137, 0.133)));
                    for side in [-1., 1.] {
                        hen.spawn(
                            wings.mesh(
                                Transform::from_xyz(side * 0.104, 0.267, -0.024)
                                    .with_scale(Vec3::new(0.038, 0.087, 0.147))
                                    .with_rotation(Quat::from_rotation_x(-0.15)),
                            ),
                        );
                        hen.spawn((
                            Site(site),
                            Piece::HenLeg(i, side),
                            Transform::default(),
                            Visibility::Inherited,
                        ))
                        .with_children(|leg| {
                            leg.spawn(legs.scaled((0., -0.066, 0.), (0.013, 0.073, 0.013)));
                            for toe in [-1.0, 0.0, 1.0] {
                                leg.spawn(
                                    legs.mesh(
                                        Transform::from_xyz(toe * 0.012, -0.126, 0.029)
                                            .with_scale(Vec3::new(0.006, 0.006, 0.033))
                                            .with_rotation(Quat::from_rotation_y(toe * 0.34)),
                                    ),
                                );
                            }
                        });
                    }
                    for (j, x) in [-0.08, -0.026, 0.026, 0.08].into_iter().enumerate() {
                        hen.spawn(
                            wings.mesh(
                                Transform::from_xyz(x, 0.37 + (j % 2) as f32 * 0.012, -0.196)
                                    .with_scale(Vec3::new(0.031, 0.123, 0.032))
                                    .with_rotation(Quat::from_euler(
                                        EulerRot::XYZ,
                                        -0.68,
                                        0.,
                                        -x * 3.2,
                                    )),
                            ),
                        );
                    }
                    hen.spawn((
                        Site(site),
                        Piece::Head(i),
                        Transform::default(),
                        Visibility::Inherited,
                    ))
                    .with_children(|head| {
                        head.spawn(
                            body.mesh(
                                Transform::from_xyz(0., 0.075, 0.01)
                                    .with_scale(Vec3::new(0.062, 0.105, 0.063))
                                    .with_rotation(Quat::from_rotation_x(0.22)),
                            ),
                        );
                        head.spawn(body.scaled((0., 0.15, 0.041), (0.064, 0.061, 0.075)));
                        head.spawn(scarlet.scaled((0., 0.106, 0.097), (0.026, 0.031, 0.022)));
                        for (step, height) in [(0., 0.019), (0.023, 0.023), (0.046, 0.018)] {
                            head.spawn(
                                scarlet.scaled((0., 0.205, 0.021 + step), (0.018, height, 0.020)),
                            );
                        }
                        for side in [-1., 1.] {
                            head.spawn(
                                eye.scaled((side * 0.058, 0.157, 0.064), (0.009, 0.011, 0.011)),
                            );
                        }
                        head.spawn(
                            gold.mesh(
                                Transform::from_xyz(0., 0.139, 0.126)
                                    .with_scale(Vec3::new(0.030, 0.056, 0.022))
                                    .with_rotation(Quat::from_rotation_x(
                                        std::f32::consts::FRAC_PI_2,
                                    )),
                            ),
                        );
                    });
                });
            commands
                .spawn((
                    Site(site),
                    Piece::Yard(nest),
                    Transform::from_translation(base(nest)),
                    Visibility::Hidden,
                ))
                .with_children(|n| {
                    n.spawn(straw.scaled((0., 0.044, 0.), (0.213, 0.046, 0.18)));
                    for angle in (0..13).map(|k| k as f32 * std::f32::consts::TAU / 13.) {
                        n.spawn(
                            straw.mesh(
                                Transform::from_xyz(
                                    angle.cos() * 0.188,
                                    0.066,
                                    angle.sin() * 0.147,
                                )
                                .with_scale(Vec3::new(0.080, 0.034, 0.034))
                                .with_rotation(Quat::from_rotation_y(-angle + 1.3)),
                            ),
                        );
                    }
                    n.spawn(wood.scaled((0., 0.114, -0.237), (0.46, 0.22, 0.07)));
                    for side in [-1., 1.] {
                        n.spawn(wood.scaled((side * 0.236, 0.075, -0.076), (0.064, 0.14, 0.32)));
                    }
                });
        }
        commands
            .spawn((
                Site(site),
                Piece::Feed,
                Transform::from_translation(base(crate::poultry::FEED_SPOT)),
                Visibility::Hidden,
            ))
            .with_children(|feed| {
                for i in 0..11 {
                    let angle = i as f32 * 2.4;
                    let radius = 0.025 + i as f32 * 0.011;
                    feed.spawn(straw.scaled(
                        (radius * angle.cos(), 0.018, radius * angle.sin()),
                        (0.023, 0.013, 0.014),
                    ));
                }
            });
        let pantry = crate::household::PANTRY;
        commands
            .spawn((
                Site(site),
                Piece::Yard(pantry),
                Transform::from_translation(base(pantry)),
                Visibility::Hidden,
            ))
            .with_children(|b| {
                b.spawn(basket.scaled((0.55, 0.10, -0.18), (0.24, 0.05, 0.16)));
                for x in [0.32, 0.78] {
                    b.spawn(basket.scaled((x, 0.14, -0.18), (0.040, 0.052, 0.15)));
                }
            });
        if site == 0 {
            commands
                .spawn((
                    Site(site),
                    Piece::Child,
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|child| {
                    for side in [-1., 1.] {
                        child
                            .spawn((
                                Site(site),
                                Piece::ChildLeg(side),
                                Transform::default(),
                                Visibility::Inherited,
                            ))
                            .with_children(|leg| {
                                leg.spawn(trousers.scaled((0., -0.137, 0.), (0.057, 0.177, 0.054)));
                                leg.spawn(boots.scaled((0., -0.270, 0.039), (0.065, 0.049, 0.096)));
                            });
                    }
                    child
                        .spawn((
                            Site(site),
                            Piece::ChildTorso,
                            Transform::default(),
                            Visibility::Inherited,
                        ))
                        .with_children(|body| {
                            body.spawn(tunic.scaled((0., 0.143, 0.), (0.178, 0.216, 0.102)));
                            body.spawn(skirt.scaled((0., -0.029, 0.), (0.174, 0.24, 0.101)));
                            body.spawn(belt.scaled((0., 0.062, 0.), (0.166, 0.027, 0.105)));
                            body.spawn(skin.scaled((0., 0.326, 0.008), (0.046, 0.062, 0.044)));
                            body.spawn(skin.scaled((0., 0.449, 0.020), (0.099, 0.122, 0.092)));
                            body.spawn(hair.scaled((0., 0.491, -0.009), (0.104, 0.103, 0.093)));
                            body.spawn(skin.scaled((0., 0.446, 0.112), (0.021, 0.025, 0.024)));
                            for side in [-1., 1.] {
                                body.spawn(
                                    skin.scaled(
                                        (side * 0.094, 0.442, 0.022),
                                        (0.016, 0.026, 0.022),
                                    ),
                                );
                                body.spawn(
                                    eye.scaled((side * 0.036, 0.467, 0.099), (0.008, 0.007, 0.006)),
                                );
                                body.spawn(
                                    tunic.mesh(
                                        Transform::from_xyz(side * 0.155, 0.143, 0.066)
                                            .with_scale(Vec3::new(0.052, 0.138, 0.052))
                                            .with_rotation(Quat::from_euler(
                                                EulerRot::XYZ,
                                                -0.59,
                                                0.,
                                                side * 0.27,
                                            )),
                                    ),
                                );
                                body.spawn(
                                    skin.scaled((side * 0.139, 0.14, 0.236), (0.035, 0.042, 0.043)),
                                );
                            }
                            body.spawn((
                                Site(site),
                                Piece::Basket,
                                Transform::default(),
                                Visibility::Hidden,
                            ))
                            .with_children(|b| {
                                b.spawn(basket.scaled((0., -0.024, 0.), (0.169, 0.034, 0.12)));
                                for (x, z) in [(0.15, 0.), (-0.15, 0.), (0., 0.105), (0., -0.105)] {
                                    b.spawn(basket.scaled(
                                        (x, 0.02, z),
                                        (
                                            if x == 0. { 0.146 } else { 0.024 },
                                            0.044,
                                            if z == 0. { 0.112 } else { 0.023 },
                                        ),
                                    ));
                                }
                            });
                        });
                });
        } else {
            // The acquired pair travels in a small slatted transport basket.
            commands
                .spawn((
                    Site(site),
                    Piece::Crate,
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|c| {
                    c.spawn(wood.scaled((0., -0.12, 0.), (0.52, 0.07, 0.38)));
                    for x in [-0.24, 0.24] {
                        c.spawn(wood.scaled((x, 0.02, 0.), (0.055, 0.30, 0.38)));
                    }
                    for z in [-0.17, 0.17] {
                        for y in [-0.06, 0.04, 0.14] {
                            c.spawn(wood.scaled((0., y, z), (0.52, 0.045, 0.055)));
                        }
                    }
                    c.spawn(amber.scaled((-0.13, 0.10, 0.), (0.09, 0.13, 0.13)));
                    c.spawn(cream.scaled((0.13, 0.10, 0.), (0.09, 0.13, 0.13)));
                });
        }
        for i in 0..SLOTS {
            commands.spawn((
                Site(site),
                Piece::Egg(i),
                Visibility::Hidden,
                egg.scaled((0., 0., 0.), (0.042, 0.033, 0.055)),
            ));
        }
    }
}

fn sync(
    settlement: Res<Settlement>,
    clock: Res<SimulationClock>,
    mut meshes: Query<(&Site, &Piece, &mut Visibility, &mut Transform)>,
) {
    for (site, piece, mut vis, mut tr) in &mut meshes {
        let local = site
            .0
            .checked_sub(1)
            .and_then(|slot| settlement.expansion.local_hens(slot));
        if matches!(piece, Piece::Crate) {
            if let Some((at, yaw, scale)) = local.and_then(|p| p.crate_pose()) {
                let rot = Quat::from_rotation_y(yaw);
                *tr = Transform::from_translation(
                    base(at) + rot * Vec3::new(0.22, 0.95, 0.34) * scale,
                )
                .with_rotation(rot)
                .with_scale(Vec3::splat(scale));
                *vis = Visibility::Inherited;
            } else {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        let flock = if site.0 == 0 {
            settlement.poultry.as_ref()
        } else {
            local.and_then(|p| p.flock.as_ref())
        };
        let Some(p) = flock else {
            // Hidden root meshes already hide their descendants.
            if matches!(
                piece,
                Piece::Hen(_) | Piece::Yard(_) | Piece::Feed | Piece::Child | Piece::Egg(_)
            ) {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        let map = |v: Vec2| local.map_or(v, |q| q.map(v));
        let turn = local.map_or(0., |q| q.angle());
        let child = &p.child;
        let t = clock.0 as f32;
        let step = if child.phase.walking() {
            (t * 13.).sin()
        } else {
            0.
        };
        let lean = match child.phase {
            Chore::Pick | Chore::ScatterFeed => 0.58,
            Chore::PutAway => 0.26,
            _ => 0.05,
        };
        let carry_root = Vec3::new(0., 0.385 + step.abs() * 0.019, 0.);
        let basket_pos = Vec3::new(0., 0.14, 0.24);
        let tilt = Quat::from_rotation_x(lean);
        let yaw = Quat::from_rotation_y(child.facing + turn);
        let shown = match *piece {
            Piece::Yard(at) => {
                *tr = Transform::from_translation(base(map(at)))
                    .with_rotation(Quat::from_rotation_y(turn));
                true
            }
            Piece::Feed => {
                *tr = Transform::from_translation(base(map(crate::poultry::FEED_SPOT)))
                    .with_rotation(Quat::from_rotation_y(turn));
                p.feed_at_spot
            }
            Piece::Hen(i) => {
                let pose = p.hen_pose(i);
                let at = base(map(pose.position))
                    + Vec3::Y * (pose.gait.sin().abs() * 0.015 - pose.settling * 0.041);
                *tr = Transform::from_translation(at)
                    .with_rotation(Quat::from_rotation_y(pose.yaw + turn));
                true
            }
            Piece::Head(i) => {
                let pose = p.hen_pose(i);
                *tr = Transform::from_xyz(
                    0.,
                    0.264 - pose.peck * 0.052,
                    0.123 + pose.gait.sin() * 0.012,
                )
                .with_rotation(Quat::from_rotation_x(
                    0.14 + pose.peck * 1.37 + pose.settling * 0.18,
                ));
                true
            }
            Piece::HenLeg(i, side) => {
                let pose = p.hen_pose(i);
                *tr = Transform::from_xyz(side * 0.061, 0.135, 0.012)
                    .with_rotation(Quat::from_rotation_x(pose.gait.sin() * side * 0.4));
                true
            }
            Piece::Child => {
                *tr = Transform::from_translation(base(child.position))
                    .with_rotation(yaw)
                    .with_scale(Vec3::splat(CHILD_SCALE));
                true
            }
            Piece::ChildTorso => {
                *tr = Transform::from_translation(carry_root).with_rotation(tilt);
                true
            }
            Piece::ChildLeg(side) => {
                *tr = Transform::from_xyz(side * 0.075, 0.320, 0.)
                    .with_rotation(Quat::from_rotation_x(step * side * 0.41));
                true
            }
            Piece::Basket => {
                tr.translation = basket_pos;
                true
            }
            Piece::Crate => false,
            Piece::Egg(i) => {
                match p.eggs[i] {
                    Egg::Unlaid => {}
                    Egg::Nest(nest) => tr.translation = base(map(NESTS[nest])) + Vec3::Y * 0.097,
                    Egg::Carried => {
                        tr.translation = if local.is_some() {
                            base(map(child.position)) + yaw * Vec3::new(-0.15, 0.56, 0.22)
                        } else {
                            base(child.position)
                                + yaw * (carry_root + tilt * (basket_pos + Vec3::Y * 0.040))
                        };
                    }
                    Egg::Pantry => {
                        let j = p.eggs[..i].iter().filter(|&&e| e == Egg::Pantry).count();
                        tr.translation = base(map(crate::household::PANTRY))
                            + Quat::from_rotation_y(turn)
                                * Vec3::new(
                                    0.44 + (j % 2) as f32 * 0.15,
                                    0.141,
                                    -0.24 + (j / 2) as f32 * 0.126,
                                );
                    }
                }
                p.eggs[i] != Egg::Unlaid
            }
        };
        *vis = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera::CameraRig, poultry::Poultry};

    #[test]
    fn one_egg_mesh_moves_between_nest_basket_and_pantry_in_the_shared_scene() {
        let mut app = App::new();
        app.init_resource::<CameraRig>()
            .init_resource::<SimulationClock>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Settlement::playable())
            .add_plugins(PoultryVisualPlugin);
        app.update();
        let eid = app
            .world_mut()
            .query::<(Entity, &Piece, &Site)>()
            .iter(app.world())
            .find_map(|(e, p, site)| (site.0 == 0 && matches!(p, Piece::Egg(0))).then_some(e))
            .unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(eid).unwrap(),
            Visibility::Hidden
        );
        let hen = app
            .world_mut()
            .query::<(Entity, &Piece, &Site)>()
            .iter(app.world())
            .find_map(|(e, p, site)| (site.0 == 0 && matches!(p, Piece::Hen(0))).then_some(e))
            .unwrap();
        let initial = app.world().get::<Transform>(hen).unwrap().translation;
        let advance = |app: &mut App, seconds: f64, allow: bool| {
            app.world_mut()
                .resource_mut::<Settlement>()
                .poultry
                .as_mut()
                .unwrap()
                .advance(seconds, allow);
            app.world_mut().resource_mut::<SimulationClock>().0 += seconds;
            app.update();
        };
        advance(&mut app, 24., false);
        assert!(
            app.world()
                .get::<Transform>(hen)
                .unwrap()
                .translation
                .distance(initial)
                > 0.3
        );
        assert_eq!(
            *app.world().get::<Visibility>(eid).unwrap(),
            Visibility::Inherited
        );
        let nest = app.world().get::<Transform>(eid).unwrap().translation;
        for _ in 0..100 {
            advance(&mut app, 0.125, true);
            if app
                .world()
                .resource::<Settlement>()
                .poultry
                .as_ref()
                .unwrap()
                .eggs[0]
                == Egg::Carried
            {
                break;
            }
        }
        let basket = *app.world().get::<Transform>(eid).unwrap();
        assert!(basket.translation.y > nest.y + 0.2);
        app.world_mut().resource_mut::<CameraRig>().toggle();
        app.update();
        assert_eq!(*app.world().get::<Transform>(eid).unwrap(), basket);
        advance(&mut app, 8., false);
        let pantry = app.world().get::<Transform>(eid).unwrap().translation;
        assert!(pantry.distance(basket.translation) > 1.0);
        *app.world_mut().resource_mut::<Settlement>() = Settlement::default();
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(eid).unwrap(),
            Visibility::Hidden
        );
        assert!(app.world().get::<Piece>(hen).is_some());
        // Establishing the animals again does not spawn duplicates.
        app.world_mut().resource_mut::<Settlement>().poultry = Some(Poultry::default());
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<(&Piece, &Site, &Visibility)>()
                .iter(app.world())
                .filter(|(p, site, visibility)| matches!(p, Piece::Hen(_))
                    && site.0 == 0
                    && **visibility == Visibility::Inherited)
                .count(),
            HENS
        );
        assert_eq!(
            app.world_mut()
                .query::<(&Piece, &Visibility)>()
                .iter(app.world())
                .filter(|(p, v)| matches!(p, Piece::Hen(_)) && **v == Visibility::Inherited)
                .count(),
            HENS
        );
    }
}
