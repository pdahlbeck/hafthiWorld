//! An original small, open, clinker-inspired working boat. All motion is a view of
//! the saved worker task and simulation clock; there is no second crew or world.
use crate::{
    fishing::CoastalTask as C,
    landscape::WATER_LEVEL,
    simulation::{SimulationClock, Task, Worker},
};
use bevy::prelude::*;

pub const PIER_START: Vec2 = Vec2::new(-4.6, 7.30);
pub const BERTH: Vec2 = Vec2::new(-4.6, 10.02);
pub const GROUNDS: Vec2 = Vec2::new(-2.2, 15.0);
/// Supplemental meal trips travel well beyond the old shallow-water grounds.
const OUTER_GROUNDS: Vec2 = Vec2::new(1.16, 21.972);
pub fn grounds(worker: &Worker) -> Vec2 {
    if worker.fresh_fishing_trip() {
        OUTER_GROUNDS
    } else {
        GROUNDS
    }
}
pub const ROW_SPEED: f32 = 1.75;
const DECK_Y: f32 = 0.19;

pub fn shipboard(task: Task) -> bool {
    matches!(
        task,
        Task::Coastal(C::RowOut | C::FishingAfloat | C::RowBack)
    )
}

pub fn rowing(task: Task) -> bool {
    matches!(task, Task::Coastal(C::RowOut | C::RowBack))
}

pub fn wharf_task(task: Task) -> bool {
    matches!(task, Task::Coastal(C::BoardFishingBoat | C::LandCatch))
}

fn on_segment(p: Vec2, start: Vec2, end: Vec2) -> bool {
    let v = end - start;
    let t = ((p - start).dot(v) / v.length_squared()).clamp(0.0, 1.0);
    p.distance_squared(start + t * v) < 0.03_f32.powi(2)
}

pub fn valid_route(task: Task, p: Vec2) -> bool {
    match task {
        Task::Coastal(C::RowOut | C::RowBack) => on_segment(p, BERTH, OUTER_GROUNDS),
        Task::Coastal(C::FishingAfloat) => [GROUNDS, OUTER_GROUNDS]
            .into_iter()
            .any(|g| p.distance_squared(g) < 0.03_f32.powi(2)),
        Task::Coastal(C::BoardFishingBoat | C::LandCatch) => on_segment(p, PIER_START, BERTH),
        _ => false,
    }
}

pub fn valid_worker_route(worker: &Worker) -> bool {
    match worker.task {
        Task::Coastal(C::RowOut | C::RowBack) => {
            on_segment(worker.position, BERTH, grounds(worker))
        }
        Task::Coastal(C::FishingAfloat) => {
            worker.position.distance_squared(grounds(worker)) < 0.03_f32.powi(2)
        }
        _ => valid_route(worker.task, worker.position),
    }
}
pub fn route_heading() -> f32 {
    let offset = GROUNDS - BERTH;
    offset.x.atan2(offset.y)
}

pub fn seated_facing(task: Task) -> f32 {
    route_heading()
        + if task == Task::Coastal(C::RowBack) {
            0.0
        } else {
            std::f32::consts::PI
        }
}

fn root_height(clock: f64, afloat: bool) -> f32 {
    WATER_LEVEL
        + if afloat {
            (clock as f32 * 2.2).sin() * 0.022
        } else {
            0.0
        }
}

pub fn worker_height(worker: &Worker, clock: f64) -> f32 {
    if shipboard(worker.task) {
        root_height(clock, true) + 0.58
    } else if wharf_task(worker.task) {
        let t = ((worker.position.y - PIER_START.y) / (BERTH.y - PIER_START.y)).clamp(0., 1.);
        0.9 - t * 0.51
    } else {
        0.7 + crate::landscape::height(worker.position)
    }
}

fn boat_yaw(task: Task) -> f32 {
    seated_facing(task) + std::f32::consts::PI
}

pub(crate) fn oar_points(side: f32, clock: f64, active: bool) -> (Vec3, Vec3) {
    let t = clock as f32 * 5.2;
    let sweep = if active { t.sin() } else { 0.0 };
    let lift = if active { t.cos() } else { 0.5 };
    (
        Vec3::new(side * 0.27, 0.73, -0.02 + sweep * 0.23),
        Vec3::new(side * 1.94, 0.02 + lift * 0.16, 0.18 - sweep * 0.51),
    )
}

fn local_world(w: &Worker, clock: f64, local: Vec3) -> Vec3 {
    Vec3::new(w.position.x, root_height(clock, true), w.position.y)
        + Quat::from_rotation_y(boat_yaw(w.task)) * local
}

pub fn grip(w: &Worker, side: f32, clock: f64) -> Vec3 {
    local_world(w, clock, oar_points(-side, clock, true).0)
}

pub fn foot(w: &Worker, side: f32, clock: f64) -> Vec3 {
    local_world(w, clock, Vec3::new(-side * 0.14, DECK_Y + 0.11, -0.43))
}

pub(crate) fn tackle_points(clock: f64) -> (Vec3, Vec3, Vec3) {
    let tug = (clock as f32 * 2.0).sin() * 0.045;
    (
        Vec3::new(0.30, 0.73, -0.22),
        Vec3::new(1.46, 1.21 + tug, -0.75),
        Vec3::new(1.48, 0.01, -0.78),
    )
}

pub fn fishing_hand(w: &Worker, clock: f64) -> Vec3 {
    local_world(w, clock, tackle_points(clock).0)
}

pub fn stowed_catch(w: &Worker, clock: f64) -> Vec3 {
    local_world(w, clock, Vec3::new(0.24, DECK_Y + 0.09, 0.88))
}

pub struct FishingBoatPlugin;
impl Plugin for FishingBoatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}

#[derive(Component)]
struct Skiff;
#[derive(Component)]
struct Oar {
    side: f32,
    blade: bool,
}
#[derive(Component)]
struct Tackle {
    line: bool,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Option<Res<AssetServer>>,
) {
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.66, 0.58, 0.46),
        perceptual_roughness: 0.95,
        ..server
            .as_deref()
            .map(|s| crate::coast::material(s, "wood"))
            .unwrap_or_default()
    });
    let edge = materials.add(Color::srgb(0.36, 0.24, 0.126));
    let bench = materials.add(Color::srgb(0.48, 0.35, 0.21));
    let block = meshes.add(crate::art::softened_box(Vec3::ONE, 0.08));
    commands
        .spawn((
            Skiff,
            Name::new("Fishing rowboat"),
            Transform::default(),
            Visibility::Inherited,
        ))
        .with_children(|boat| {
            for inner in [false, true] {
                boat.spawn((
                    Mesh3d(meshes.add(crate::art::boat_hull(inner))),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_scale(Vec3::new(0.77, 0.74, 0.84)),
                ));
            }
            boat.spawn((
                Mesh3d(meshes.add(crate::art::boat_deck())),
                MeshMaterial3d(bench.clone()),
                Transform::from_xyz(0., DECK_Y - 0.15, 0.).with_scale(Vec3::new(0.70, 0.68, 0.78)),
            ));
            for line in [false, true] {
                boat.spawn((
                    Tackle { line },
                    Mesh3d(block.clone()),
                    MeshMaterial3d(if line { edge.clone() } else { bench.clone() }),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
            for z in [0.0, 0.83, -0.84] {
                boat.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(bench.clone()),
                    Transform::from_xyz(0., 0.33, z).with_scale(Vec3::new(
                        if z == 0. { 1.02 } else { 0.80 },
                        0.08,
                        0.26,
                    )),
                ));
            }
            for side in [-1.0, 1.0] {
                let rail: Vec<_> = (0..49)
                    .map(|i| {
                        let z = -2.0 + i as f32 / 12.0;
                        let half = 0.75 * (1.0 - (z / 2.04).powi(2)).max(0.025).powf(0.65);
                        Vec3::new(
                            side * 0.77 * half,
                            0.74 * (0.43 + 0.25 * (z / 2.).powi(4)),
                            z * 0.84,
                        )
                    })
                    .collect();
                boat.spawn((
                    Mesh3d(meshes.add(crate::art::tube(&rail, 0.035))),
                    MeshMaterial3d(edge.clone()),
                    Transform::default(),
                ));
                for blade in [false, true] {
                    boat.spawn((
                        Oar { side, blade },
                        Mesh3d(block.clone()),
                        MeshMaterial3d(if blade { bench.clone() } else { edge.clone() }),
                        Transform::default(),
                        Visibility::Inherited,
                    ));
                }
            }
        });
    commands.spawn((
        Name::new("Low timber fishing landing"),
        Mesh3d(meshes.add(crate::art::fishing_landing(PIER_START))),
        MeshMaterial3d(wood),
        Transform::from_xyz(PIER_START.x, 0., PIER_START.y),
    ));
}

fn sync(
    clock: Res<SimulationClock>,
    workers: Query<&Worker>,
    mut boat: Query<&mut Transform, With<Skiff>>,
    mut oars: Query<(&Oar, &mut Transform, &mut Visibility), (Without<Skiff>, Without<Tackle>)>,
    mut tackle: Query<(&Tackle, &mut Transform, &mut Visibility), (Without<Skiff>, Without<Oar>)>,
) {
    let active = workers.iter().find(|w| shipboard(w.task));
    let Ok(mut hull) = boat.single_mut() else {
        return;
    };
    let task = active.map_or(Task::Coastal(C::RowOut), |w| w.task);
    let at = active.map_or(BERTH, |w| w.position);
    hull.translation = Vec3::new(at.x, root_height(clock.0, active.is_some()), at.y);
    hull.rotation = Quat::from_rotation_y(boat_yaw(task));
    for (oar, mut t, mut visibility) in &mut oars {
        let (grip, tip) = oar_points(oar.side, clock.0, active.is_some_and(|w| rowing(w.task)));
        *visibility = if active.is_some_and(|w| rowing(w.task)) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let direction = tip - grip;
        let length = direction.length();
        t.rotation = Quat::from_rotation_arc(Vec3::Z, direction.normalize());
        if oar.blade {
            t.translation = grip + direction * 0.91;
            t.scale = Vec3::new(0.15, 0.035, length * 0.22);
        } else {
            t.translation = grip + direction * 0.46;
            t.scale = Vec3::new(0.043, 0.043, length * 0.92);
        }
    }
    let (hand, tip, water) = tackle_points(clock.0);
    for (item, mut t, mut visible) in &mut tackle {
        *visible = if task == Task::Coastal(C::FishingAfloat) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let (a, b, diameter) = if item.line {
            (tip, water, 0.013)
        } else {
            (hand, tip, 0.029)
        };
        let vector = b - a;
        t.translation = a.lerp(b, 0.5);
        t.rotation = Quat::from_rotation_arc(Vec3::Z, vector.normalize());
        t.scale = Vec3::new(diameter, diameter, vector.length());
    }
}
