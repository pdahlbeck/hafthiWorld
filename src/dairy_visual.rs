//! The shared cow, milker and bucket entities are driven by Dairy, never by a camera.
use crate::{
    dairy::{CAPACITY, COWS, Chore, Milk, SHELF, SLOTS},
    simulation::{Settlement, SimulationClock},
};
use bevy::prelude::*;

pub struct DairyVisualPlugin;
impl Plugin for DairyVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (sync, sync_local));
    }
}

#[derive(Component)]
struct HerdSite(usize, crate::expansion::herds::Species);
use crate::expansion::herds::Species;
fn dairy_sites() -> impl Iterator<Item = (usize, Species)> {
    (0..crate::expansion::SITES.len())
        .flat_map(|slot| [(slot, Species::Cow), (slot, Species::Goat)])
}

#[derive(Component)]
enum Piece {
    Cow(usize),
    Head(usize),
    Leg(usize, f32, f32),
    Tail(usize),
    Resident,
    Torso,
    Arm(f32),
    Boot(f32),
    Vessel(usize),
    Liquid(usize),
    Shelf,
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
fn shaped(x: f32, y: f32, z: f32, s: Vec3, tilt: f32) -> Transform {
    Transform::from_xyz(x, y, z)
        .with_scale(s)
        .with_rotation(Quat::from_rotation_x(tilt))
}
fn land(p: Vec2) -> Vec3 {
    Vec3::new(p.x, crate::landscape::height(p), p.y)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let ball = meshes.add(Sphere::new(1.).mesh().uv(18, 12));
    let cone = meshes.add(Cone::new(1., 1.));
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.085));
    let cylinder = meshes.add(Cylinder::new(1., 1.).mesh().resolution(16));
    let mut mat = |handle: &Handle<Mesh>, color| {
        Shape(
            handle.clone(),
            materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.91,
                ..default()
            }),
        )
    };
    let cream = mat(&ball, Color::srgb(0.73, 0.64, 0.46));
    let auburn = mat(&ball, Color::srgb(0.54, 0.30, 0.19));
    let chestnut = mat(&ball, Color::srgb(0.32, 0.20, 0.14));
    let shoulder = mat(&ball, Color::srgb(0.69, 0.56, 0.39));
    let dark = mat(&ball, Color::srgb(0.15, 0.12, 0.11));
    let slate = mat(&ball, Color::srgb(0.26, 0.20, 0.19));
    let nose = mat(&ball, Color::srgb(0.57, 0.40, 0.33));
    let horns = mat(&cone, Color::srgb(0.68, 0.61, 0.46));
    let coat = mat(&ball, Color::srgb(0.38, 0.47, 0.32));
    let overdress = mat(&cone, Color::srgb(0.39, 0.24, 0.22));
    let apron = mat(&ball, Color::srgb(0.56, 0.38, 0.28));
    let linen = mat(&ball, Color::srgb(0.67, 0.61, 0.50));
    let skin = mat(&ball, Color::srgb(0.69, 0.47, 0.36));
    let hair = mat(&ball, Color::srgb(0.26, 0.16, 0.10));
    let trim = mat(&cube, Color::srgb(0.38, 0.26, 0.17));
    let wood = mat(&cylinder, Color::srgb(0.53, 0.36, 0.21));
    let pale_milk = mat(&ball, Color::srgb(0.93, 0.88, 0.72));
    let iron = mat(&ball, Color::srgb(0.27, 0.25, 0.20));
    let hoops = mat(&cylinder, Color::srgb(0.26, 0.18, 0.13));
    let pat = mat(&ball, Color::srgb(0.39, 0.23, 0.19));

    for (site, i) in (0..COWS)
        .map(|i| (None, i))
        .chain((0..crate::expansion::SITES.len()).map(|slot| (Some(slot), slot % 2)))
    {
        let (body, darker) = if i == 0 {
            (&auburn, &chestnut)
        } else {
            (&cream, &shoulder)
        };
        let mut root = commands.spawn((Piece::Cow(i), Visibility::Hidden, Transform::default()));
        if let Some(slot) = site {
            root.insert((
                HerdSite(slot, Species::Cow),
                Name::new(format!("Farmstead {} cow", crate::expansion::id_for(slot))),
            ));
        }
        root.with_children(|cow| {
            cow.spawn(body.at(Vec3::new(0., 0.88, -0.05), Vec3::new(0.37, 0.38, 0.71)));
            cow.spawn(body.at(Vec3::new(0., 0.91, 0.43), Vec3::new(0.30, 0.39, 0.32)));
            cow.spawn(darker.at(Vec3::new(0., 0.9, -0.47), Vec3::new(0.31, 0.34, 0.37)));
            cow.spawn(nose.at(Vec3::new(0., 0.57, -0.32), Vec3::new(0.143, 0.105, 0.17)));
            for side in [-1., 1.] {
                for fore in [-1., 1.] {
                    let mut leg = cow.spawn((
                        Piece::Leg(i, side, fore),
                        Transform::default(),
                        Visibility::Inherited,
                    ));
                    if let Some(slot) = site {
                        leg.insert(HerdSite(slot, Species::Cow));
                    }
                    leg.with_children(|leg| {
                        leg.spawn(
                            darker.at(Vec3::new(0., -0.155, 0.), Vec3::new(0.098, 0.22, 0.093)),
                        );
                        leg.spawn(
                            body.at(Vec3::new(0., -0.393, 0.02), Vec3::new(0.052, 0.155, 0.058)),
                        );
                        leg.spawn(
                            dark.at(Vec3::new(0., -0.507, 0.04), Vec3::new(0.067, 0.066, 0.086)),
                        );
                    });
                }
                if i == 1 {
                    cow.spawn(
                        pat.moved(
                            Transform::from_xyz(side * 0.326, 0.96, -0.02)
                                .with_scale(Vec3::new(0.06, 0.16, 0.25))
                                .with_rotation(Quat::from_rotation_x(side * 0.29)),
                        ),
                    );
                }
            }
            let mut head = cow.spawn((Piece::Head(i), Transform::default(), Visibility::Inherited));
            if let Some(slot) = site {
                head.insert(HerdSite(slot, Species::Cow));
            }
            head.with_children(|head| {
                head.spawn(darker.moved(shaped(
                    0.,
                    0.03,
                    0.16,
                    Vec3::new(0.20, 0.28, 0.33),
                    -0.35,
                )));
                head.spawn(body.moved(shaped(
                    0.,
                    0.069,
                    0.43,
                    Vec3::new(0.168, 0.173, 0.22),
                    0.44,
                )));
                head.spawn(slate.at(Vec3::new(0., -0.04, 0.594), Vec3::new(0.143, 0.079, 0.107)));
                head.spawn(nose.at(Vec3::new(0., -0.021, 0.661), Vec3::new(0.107, 0.056, 0.041)));
                for side in [-1., 1.] {
                    head.spawn(dark.at(
                        Vec3::new(side * 0.143, 0.109, 0.48),
                        Vec3::new(0.026, 0.021, 0.019),
                    ));
                    head.spawn(
                        darker.moved(
                            Transform::from_xyz(side * 0.193, 0.138, 0.36)
                                .with_scale(Vec3::new(0.096, 0.044, 0.045))
                                .with_rotation(Quat::from_rotation_y(side * 0.16)),
                        ),
                    );
                    head.spawn(
                        horns.moved(
                            Transform::from_xyz(side * 0.136, 0.237, 0.39)
                                .with_scale(Vec3::new(0.047, 0.158, 0.047))
                                .with_rotation(Quat::from_rotation_z(-side * 0.57)),
                        ),
                    );
                }
            });
            let mut tail = cow.spawn((Piece::Tail(i), Transform::default(), Visibility::Inherited));
            if let Some(slot) = site {
                tail.insert(HerdSite(slot, Species::Cow));
            }
            tail.with_children(|tail| {
                tail.spawn(body.moved(shaped(
                    0.,
                    -0.22,
                    -0.02,
                    Vec3::new(0.032, 0.24, 0.035),
                    0.10,
                )));
                tail.spawn(darker.at(Vec3::new(0., -0.43, -0.055), Vec3::new(0.049, 0.082, 0.047)));
            });
        });
    }

    commands
        .spawn((Piece::Resident, Visibility::Hidden, Transform::default()))
        .with_children(|actor| {
            for side in [-1., 1.] {
                actor
                    .spawn((
                        Piece::Boot(side),
                        Transform::default(),
                        Visibility::Inherited,
                    ))
                    .with_children(|boot| {
                        boot.spawn(
                            linen.at(Vec3::new(0., -0.19, 0.), Vec3::new(0.072, 0.245, 0.069)),
                        );
                        boot.spawn(
                            chestnut
                                .at(Vec3::new(0., -0.37, 0.046), Vec3::new(0.087, 0.069, 0.131)),
                        );
                    });
            }
            actor
                .spawn((Piece::Torso, Transform::default(), Visibility::Inherited))
                .with_children(|torso| {
                    torso.spawn(coat.at(Vec3::new(0., 0.32, 0.), Vec3::new(0.207, 0.257, 0.125)));
                    torso.spawn(overdress.at(Vec3::new(0., 0., 0.), Vec3::new(0.244, 0.69, 0.177)));
                    torso
                        .spawn(apron.at(Vec3::new(0., 0.08, 0.133), Vec3::new(0.139, 0.38, 0.058)));
                    torso.spawn(
                        linen.at(Vec3::new(0., 0.57, 0.026), Vec3::new(0.092, 0.094, 0.078)),
                    );
                    torso
                        .spawn(skin.at(Vec3::new(0., 0.70, 0.042), Vec3::new(0.113, 0.158, 0.104)));
                    torso.spawn(
                        hair.at(Vec3::new(0., 0.759, 0.012), Vec3::new(0.119, 0.118, 0.109)),
                    );
                    torso.spawn(linen.moved(shaped(
                        0.,
                        0.748,
                        -0.035,
                        Vec3::new(0.128, 0.14, 0.077),
                        -0.22,
                    )));
                    torso.spawn(
                        skin.at(Vec3::new(0., 0.696, 0.144), Vec3::new(0.025, 0.029, 0.025)),
                    );
                    for side in [-1., 1.] {
                        torso.spawn(dark.at(
                            Vec3::new(side * 0.041, 0.73, 0.136),
                            Vec3::new(0.010, 0.008, 0.006),
                        ));
                        torso.spawn(iron.at(
                            Vec3::new(side * 0.09, 0.36, 0.113),
                            Vec3::new(0.023, 0.030, 0.011),
                        ));
                        torso
                            .spawn((
                                Piece::Arm(side),
                                Transform::default(),
                                Visibility::Inherited,
                            ))
                            .with_children(|arm| {
                                arm.spawn(
                                    coat.at(
                                        Vec3::new(0., -0.14, 0.),
                                        Vec3::new(0.066, 0.181, 0.064),
                                    ),
                                );
                                arm.spawn(linen.at(
                                    Vec3::new(0., -0.267, 0.05),
                                    Vec3::new(0.052, 0.108, 0.05),
                                ));
                                arm.spawn(skin.at(
                                    Vec3::new(0., -0.34, 0.078),
                                    Vec3::new(0.043, 0.057, 0.044),
                                ));
                            });
                    }
                });
        });
    let handle_points: Vec<_> = (0..=14)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / 14.;
            Vec3::new(a.cos() * 0.13, 0.25 + a.sin() * 0.11, 0.)
        })
        .collect();
    let handle = meshes.add(crate::art::tube(&handle_points, 0.012));
    let handle_shape = Shape(handle, trim.1.clone());
    for (site, id) in (0..SLOTS).map(|id| (None, id)).chain(
        dairy_sites()
            .flat_map(|site| (0..crate::expansion::herds::VESSELS).map(move |id| (Some(site), id))),
    ) {
        let mut root =
            commands.spawn((Piece::Vessel(id), Transform::default(), Visibility::Hidden));
        if let Some((slot, species)) = site {
            root.insert((
                HerdSite(slot, species),
                Name::new(format!(
                    "Farmstead {} {:?} milk vessel {}",
                    crate::expansion::id_for(slot),
                    species,
                    id + 1
                )),
            ));
        }
        root.with_children(|bucket| {
            // Dark interior above a narrow milk surface; the vessel is the same entity
            // while empty, filled beside the cow, carried, and left on the shelf.
            bucket.spawn(wood.at(Vec3::new(0., 0.125, 0.), Vec3::new(0.131, 0.25, 0.131)));
            for y in [0.043, 0.219] {
                bucket.spawn(hoops.at(Vec3::new(0., y, 0.), Vec3::new(0.139, 0.023, 0.139)));
            }
            bucket.spawn(dark.at(Vec3::new(0., 0.252, 0.), Vec3::new(0.117, 0.008, 0.117)));
            let mut liquid = bucket.spawn((
                Piece::Liquid(id),
                Visibility::Hidden,
                pale_milk.at(Vec3::new(0., 0.257, 0.), Vec3::new(0.102, 0.006, 0.102)),
            ));
            if let Some((slot, species)) = site {
                liquid.insert(HerdSite(slot, species));
            }
            bucket.spawn(handle_shape.moved(Transform::default()));
        });
    }
    for site in std::iter::once(None).chain(dairy_sites().map(Some)) {
        let mut root = commands.spawn((
            Piece::Shelf,
            Transform::from_translation(land(SHELF)),
            Visibility::Hidden,
        ));
        if let Some((slot, species)) = site {
            root.insert(HerdSite(slot, species));
        }
        root.with_children(|shelf| {
            shelf.spawn(trim.at(Vec3::new(0., 0.19, 0.), Vec3::new(0.67, 0.085, 0.34)));
            for x in [-0.25, 0.25] {
                shelf.spawn(trim.at(Vec3::new(x, 0.078, 0.), Vec3::new(0.08, 0.18, 0.27)));
            }
        });
    }
}

fn sync(
    settlement: Res<Settlement>,
    clock: Res<SimulationClock>,
    mut pieces: Query<(&Piece, &mut Visibility, &mut Transform), Without<HerdSite>>,
) {
    let Some(d) = &settlement.dairy else {
        for (piece, mut vis, _) in &mut pieces {
            if matches!(
                piece,
                Piece::Cow(_) | Piece::Resident | Piece::Vessel(_) | Piece::Shelf
            ) && *vis != Visibility::Hidden
            {
                *vis = Visibility::Hidden;
            }
        }
        return;
    };
    let cows = std::array::from_fn::<_, COWS, _>(|i| d.cow(i));
    let m = &d.milker;
    let t = clock.0 as f32;
    let water_pose = settlement.expansion.water_pose(crate::dairy::MILKER);
    let water_held = settlement
        .expansion
        .water_holds_bucket(crate::dairy::MILKER);
    let water_draw = settlement.expansion.water_motion(crate::dairy::MILKER);
    let walking = if let Some(pose) = &water_pose {
        pose.stride / 0.35
    } else if m.phase.walking() {
        (t * 13.0).sin()
    } else {
        0.
    };
    let crouch = if m.phase == Chore::Milking { 1. } else { 0. };
    let handling = if m.phase == Chore::Deposit { 1. } else { 0. };
    let yaw = Quat::from_rotation_y(water_pose.as_ref().map_or(m.facing, |p| p.yaw));
    let at = land(water_pose.as_ref().map_or(m.position, |p| p.position));
    for (piece, mut visibility, mut tr) in &mut pieces {
        let shown =
            match *piece {
                Piece::Cow(i) => {
                    let p = cows[i];
                    *tr = Transform::from_translation(land(p.position))
                        .with_rotation(Quat::from_rotation_y(p.yaw));
                    true
                }
                Piece::Head(i) => {
                    *tr = Transform::from_xyz(0., 1.02, 0.49)
                        .with_rotation(Quat::from_rotation_x(0.22 + 0.73 * cows[i].lower_head));
                    true
                }
                Piece::Leg(i, side, fore) => {
                    *tr = Transform::from_xyz(side * 0.21, 0.56, fore * 0.42)
                        .with_rotation(Quat::from_rotation_x(side * fore * cows[i].step));
                    true
                }
                Piece::Tail(i) => {
                    *tr = Transform::from_xyz(0., 1.07, -0.73).with_rotation(
                        Quat::from_rotation_z((t * 1.6 + i as f32 * 2.).sin() * 0.16),
                    );
                    true
                }
                Piece::Resident => {
                    *tr = Transform::from_translation(at).with_rotation(yaw);
                    true
                }
                Piece::Torso => {
                    *tr = Transform::from_xyz(0., 0.65 + walking.abs() * 0.012 - crouch * 0.24, 0.)
                        .with_rotation(Quat::from_rotation_x(crouch * 0.42 + handling * 0.35));
                    true
                }
                Piece::Boot(side) => {
                    *tr = Transform::from_xyz(side * 0.096, 0.44, 0.)
                        .with_rotation(Quat::from_rotation_x(walking * side * 0.31));
                    true
                }
                Piece::Arm(side) => {
                    let swing = if let Some(work) = water_draw {
                        -0.75 + (work * 6. + side).sin() * 0.2
                    } else if side > 0. && water_held {
                        -0.32
                    } else if crouch > 0. {
                        -0.87 + (t * 11. + side).sin() * 0.20
                    } else if side > 0. && m.slot.is_some() {
                        -0.15
                    } else {
                        walking * side * 0.33
                    };
                    *tr = Transform::from_xyz(side * 0.21, 0.39, 0.01)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, swing, 0., side * 0.105));
                    true
                }
                Piece::Vessel(i) => {
                    if let Milk::Pantry(_) = d.milk[i] {
                        let j = d.milk[..i]
                            .iter()
                            .filter(|x| matches!(x, Milk::Pantry(_)))
                            .count();
                        debug_assert!(j < CAPACITY);
                        *tr = Transform::from_translation(
                            land(SHELF) + Vec3::new((j as f32 - 0.5) * 0.29, 0.234, 0.),
                        );
                        true
                    } else if m.slot == Some(i) {
                        let offset = if crouch > 0. {
                            Vec3::new(0., 0.02, 0.39)
                        } else if handling > 0. {
                            Vec3::new(0.21, 0.23, 0.16)
                        } else {
                            Vec3::new(0.24, 0.365 + walking.abs() * 0.01, 0.13)
                        };
                        *tr = Transform::from_translation(at + yaw * offset).with_rotation(yaw);
                        true
                    } else {
                        false
                    }
                }
                Piece::Liquid(i) => !matches!(d.milk[i], Milk::Empty),
                Piece::Shelf => true,
            };
        let intended = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != intended {
            *visibility = intended;
        }
    }
}

fn sync_local(
    settlement: Res<Settlement>,
    clock: Res<SimulationClock>,
    mut pieces: Query<(&Piece, &HerdSite, &mut Visibility, &mut Transform)>,
) {
    for (piece, site, mut visibility, mut tr) in &mut pieces {
        let Some(h) = (match site.1 {
            Species::Cow => settlement.expansion.local_herd(site.0),
            Species::Goat => settlement.expansion.local_goat(site.0),
            Species::Pig | Species::Goose => None,
        }) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let cow = h.cow();
        let show = match *piece {
            Piece::Cow(_) => {
                if let Some(p) = cow {
                    *tr = Transform::from_translation(land(p.position))
                        .with_rotation(Quat::from_rotation_y(p.yaw));
                    true
                } else {
                    false
                }
            }
            Piece::Head(_) => {
                if let Some(p) = cow {
                    *tr = Transform::from_xyz(0., 1.02, 0.49)
                        .with_rotation(Quat::from_rotation_x(0.22 + 0.73 * p.lower_head));
                    true
                } else {
                    false
                }
            }
            Piece::Leg(_, side, fore) => {
                if let Some(p) = cow {
                    *tr = Transform::from_xyz(side * 0.21, 0.56, fore * 0.42)
                        .with_rotation(Quat::from_rotation_x(side * fore * p.step));
                    true
                } else {
                    false
                }
            }
            Piece::Tail(_) => {
                if cow.is_some() {
                    *tr =
                        Transform::from_xyz(0., 1.07, -0.73).with_rotation(Quat::from_rotation_z(
                            (clock.0 as f32 * 1.6 + site.0 as f32 * 2.).sin() * 0.16,
                        ));
                    true
                } else {
                    false
                }
            }
            Piece::Vessel(i) => {
                if let Some((pose, _)) = h.vessel_pose(i) {
                    *tr = pose;
                    true
                } else {
                    false
                }
            }
            Piece::Liquid(i) => h.vessel_pose(i).is_some_and(|(_, full)| full),
            Piece::Shelf => {
                if h.owned() {
                    *tr = Transform::from_translation(land(h.shelf()));
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        *visibility = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::CameraRig;

    #[test]
    fn one_vessel_survives_the_trip_and_camera_change() {
        let mut app = App::new();
        app.init_resource::<CameraRig>()
            .init_resource::<SimulationClock>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Settlement::playable())
            .add_plugins(DairyVisualPlugin);
        app.update();
        let advance = |app: &mut App, seconds: f64, allow: bool| {
            app.world_mut()
                .resource_mut::<Settlement>()
                .dairy
                .as_mut()
                .unwrap()
                .advance(seconds, allow);
            app.world_mut().resource_mut::<SimulationClock>().0 += seconds;
            app.update();
        };
        let vessel = app
            .world_mut()
            .query_filtered::<(Entity, &Piece), Without<HerdSite>>()
            .iter(app.world())
            .find_map(|(e, p)| matches!(p, Piece::Vessel(0)).then_some(e))
            .unwrap();
        let milk_mesh = app
            .world_mut()
            .query_filtered::<(Entity, &Piece), Without<HerdSite>>()
            .iter(app.world())
            .find_map(|(e, p)| matches!(p, Piece::Liquid(0)).then_some(e))
            .unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(vessel).unwrap(),
            Visibility::Hidden
        );
        advance(&mut app, 10., true);
        let empty = app.world().get::<Transform>(vessel).unwrap().translation;
        assert_eq!(
            *app.world().get::<Visibility>(vessel).unwrap(),
            Visibility::Inherited
        );
        assert_eq!(
            *app.world().get::<Visibility>(milk_mesh).unwrap(),
            Visibility::Hidden
        );
        advance(&mut app, 22., true);
        let carry = *app.world().get::<Transform>(vessel).unwrap();
        assert!(carry.translation.distance(empty) > 5.);
        assert_eq!(
            *app.world().get::<Visibility>(milk_mesh).unwrap(),
            Visibility::Inherited
        );
        app.world_mut().resource_mut::<CameraRig>().toggle();
        app.update();
        assert_eq!(*app.world().get::<Transform>(vessel).unwrap(), carry);
        advance(&mut app, 36., false);
        assert_eq!(
            app.world()
                .resource::<Settlement>()
                .dairy
                .as_ref()
                .unwrap()
                .milk[0],
            Milk::Pantry(0)
        );
        let p = app.world().get::<Transform>(vessel).unwrap().translation;
        assert!(p.distance(land(SHELF)) < 0.3);
        assert_eq!(
            *app.world().get::<Visibility>(milk_mesh).unwrap(),
            Visibility::Inherited
        );
    }
}
