//! A finite offer per coastal round: deliver wool, then carry paid salt home.
use crate::{
    livestock::WoolLocation,
    simulation::{STOCKPILE, Settlement, Worker},
};
use bevy::prelude::*;

const TRADE_STOCK: Vec2 = Vec2::new(-6.3, 4.4);
// Set the frame back from the path between the shared store and farmstead 2.
const BOOTH_SETBACK: f32 = 0.39;
const STALL_ORIGIN: Vec2 = Vec2::new(TRADE_STOCK.x, TRADE_STOCK.y + BOOTH_SETBACK);
const BACK_X: f32 = -1.08;
const NORTH_POST_X: f32 = 0.66;
const SOUTH_POST_X: f32 = 0.45;
const FRAME_Z: f32 = 1.08;

/// Only solid wood blocks movement; the open front and the stock are accessible.
pub fn booth_blocks(p: Vec2) -> bool {
    let p = p - STALL_ORIGIN;
    ((p.x - BACK_X).abs() < 0.15 && p.y.abs() < FRAME_Z + 0.12)
        || [-FRAME_Z, FRAME_Z]
            .into_iter()
            .any(|z| (p.x - front_post_x(z)).abs() < 0.14 && (p.y - z).abs() < 0.14)
}

fn front_post_x(z: f32) -> f32 {
    if z < 0. { NORTH_POST_X } else { SOUTH_POST_X }
}
pub const TRADE_WORK: Vec2 = Vec2::new(-5.65, 4.4);
pub const WOOL_PRICE: usize = 2;
pub const SALT_UNITS: usize = 2;
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SaltLocation {
    Offered,
    Paid,
    Carried,
    Stored,
    AtSalting,
    Consumed,
}
#[derive(Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct Barter {
    pub ordered: bool,
    pub salt: [SaltLocation; SALT_UNITS],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_pickup: Option<usize>,
}
impl Default for Barter {
    fn default() -> Self {
        Self {
            ordered: false,
            salt: [SaltLocation::Offered; SALT_UNITS],
            crew_pickup: None,
        }
    }
}
impl Barter {
    pub fn request(&mut self) -> bool {
        if self.ordered || !self.salt.contains(&SaltLocation::Offered) {
            return false;
        }
        self.ordered = true;
        true
    }
    pub fn count(&self, location: SaltLocation) -> usize {
        self.salt.iter().filter(|&&s| s == location).count()
    }
    pub(crate) fn remaining_wool_price(&self, wool: &[WoolLocation]) -> usize {
        let delivered = wool.iter().filter(|&&w| w == WoolLocation::Trader).count();
        WOOL_PRICE - delivered % WOOL_PRICE
    }

    pub fn wool_candidate(&self, wool: &[WoolLocation]) -> Option<usize> {
        if !self.ordered
            || self.count(SaltLocation::Offered) == 0
            || self.count(SaltLocation::Paid) + self.count(SaltLocation::Carried) > 0
        {
            return None;
        }
        let needed = self.remaining_wool_price(wool);
        // Do not start a new payment with less than its full remaining price in storage.
        if wool.iter().filter(|&&w| w == WoolLocation::Stored).count() < needed {
            return None;
        }
        wool.iter().position(|&w| w == WoolLocation::Stored)
    }
    pub fn deliver_wool(&mut self, index: usize, wool: &mut [WoolLocation]) -> bool {
        if !self.ordered
            || wool.get(index) != Some(&WoolLocation::Carried)
            || self.count(SaltLocation::Offered) == 0
            || self.count(SaltLocation::Paid) + self.count(SaltLocation::Carried) > 0
        {
            return false;
        }
        wool[index] = WoolLocation::Trader;
        let delivered = wool.iter().filter(|&&w| w == WoolLocation::Trader).count();
        if delivered.is_multiple_of(WOOL_PRICE) {
            let salt = self
                .salt
                .iter_mut()
                .find(|s| **s == SaltLocation::Offered)
                .expect("offer checked above");
            *salt = SaltLocation::Paid;
        }
        true
    }
    pub fn paid_salt(&self) -> Option<usize> {
        self.salt.iter().position(|&s| s == SaltLocation::Paid)
    }
}
pub fn wool_position(index: usize) -> Vec2 {
    TRADE_STOCK + Vec2::new(-0.45 + index as f32 * 0.28, -0.65)
}
pub fn salt_position(index: usize) -> Vec2 {
    TRADE_STOCK + Vec2::new(-0.25 + index as f32 * 0.5, 0.7)
}

pub struct TradePlugin;
impl Plugin for TradePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (sync, shelf_visibility));
    }
}
#[derive(Component)]
struct ShoreTradeBooth;
#[derive(Component)]
struct SharedBoothShelf;

fn shelf_visibility(s: Res<Settlement>, mut parts: Query<&mut Visibility, With<SharedBoothShelf>>) {
    for mut visibility in &mut parts {
        *visibility = if s.booth_supported() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
#[derive(Component)]
struct SaltVisual(usize);
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Option<Res<AssetServer>>,
) {
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.035));
    let timber = materials.add(Color::srgb(0.31, 0.20, 0.12));
    let boards = [
        materials.add(Color::srgb(0.40, 0.28, 0.17)),
        materials.add(Color::srgb(0.47, 0.33, 0.20)),
        materials.add(Color::srgb(0.43, 0.31, 0.19)),
    ];
    let roof = meshes.add(crate::art::booth_roof(BACK_X));
    let weathered_wood = materials.add(StandardMaterial {
        base_color_texture: server
            .as_deref()
            .map(|s| crate::coast::texture(s, "wood-color", true)),
        perceptual_roughness: 0.96,
        ..default()
    });
    let limestone = materials.add(Color::srgb(0.58, 0.55, 0.49));
    let cloth = materials.add(Color::srgb(0.46, 0.22, 0.15));
    let pale = materials.add(Color::srgb(0.85, 0.83, 0.74));
    commands
        .spawn((
            ShoreTradeBooth,
            Name::new("Shore trade booth"),
            Transform::from_xyz(
                STALL_ORIGIN.x,
                crate::landscape::height(STALL_ORIGIN),
                STALL_ORIGIN.y,
            ),
            Visibility::Inherited,
        ))
        .with_children(|stall| {
            let mut board = |name, material: &Handle<StandardMaterial>, at, size, orientation| {
                stall.spawn((
                    Name::new(name),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(at)
                        .with_scale(size)
                        .with_rotation(orientation),
                ));
            };
            // Open to the existing work point, with a timber back against the shore wind.
            for front in [false, true] {
                let top = if front { 2.16 } else { 1.68 };
                for z in [-FRAME_Z, FRAME_Z] {
                    // The northern post clears the wool mat; the southern post
                    // stays back from the existing fishing path.
                    let x = if front { front_post_x(z) } else { BACK_X };
                    board(
                        "Limestone post footing",
                        &limestone,
                        Vec3::new(x, 0.025, z),
                        Vec3::new(0.27, 0.12, 0.28),
                        Quat::IDENTITY,
                    );
                    board(
                        "Squared booth post",
                        &timber,
                        Vec3::new(x, top * 0.5, z),
                        Vec3::new(0.18, top, 0.18),
                        Quat::IDENTITY,
                    );
                    board(
                        "Eaves cleat",
                        &boards[0],
                        Vec3::new(x, top - 0.29, z - z.signum() * 0.15),
                        Vec3::new(0.10, 0.49, 0.11),
                        Quat::IDENTITY,
                    );
                }
                let (x, yaw) = if front {
                    (
                        (NORTH_POST_X + SOUTH_POST_X) * 0.5,
                        ((SOUTH_POST_X - NORTH_POST_X) / (2. * FRAME_Z)).atan(),
                    )
                } else {
                    (BACK_X, 0.)
                };
                board(
                    "Eaves beam",
                    &timber,
                    Vec3::new(x, top, 0.),
                    Vec3::new(0.17, 0.13, 2.32),
                    Quat::from_rotation_y(yaw),
                );
            }
            for i in 0..12 {
                board(
                    "Split back board",
                    &boards[i % boards.len()],
                    Vec3::new(BACK_X - 0.015, 0.78, (i as f32 - 5.5) * 0.172),
                    Vec3::new(0.084, 1.45 + 0.04 * (i % 3) as f32, 0.169),
                    Quat::IDENTITY,
                );
            }
            // Paid wool and offered salt remain the actual existing cargo meshes,
            // on separate low mats so both are visible through the open front.
            for (z, material) in [(-0.65, &boards[1]), (0.7, &cloth)] {
                board(
                    "Stock pallet",
                    &timber,
                    Vec3::new(-0.05, 0.025, z - BOOTH_SETBACK),
                    Vec3::new(1.34, 0.075, 0.56),
                    Quat::IDENTITY,
                );
                board(
                    "Stock display",
                    material,
                    Vec3::new(-0.05, 0.065, z - BOOTH_SETBACK),
                    Vec3::new(1.28, 0.022, 0.50),
                    Quat::IDENTITY,
                );
            }
            stall.spawn((
                Name::new("Trade booth hand-split roof"),
                Mesh3d(roof),
                MeshMaterial3d(weathered_wood),
                Transform::default(),
            ));
        });
    // A wall-hung shelf in the existing booth footprint. It does not change
    // cargo locations, offer quantities, or block the open approach.
    for (offset, size) in [
        (Vec3::new(-0.88, 0.79, 0.), Vec3::new(0.34, 0.07, 0.88)),
        (Vec3::new(-0.91, 0.69, -0.29), Vec3::new(0.20, 0.19, 0.09)),
        (Vec3::new(-0.91, 0.69, 0.29), Vec3::new(0.20, 0.19, 0.09)),
    ] {
        commands.spawn((
            SharedBoothShelf,
            Name::new("Household-funded trade shelf"),
            Mesh3d(cube.clone()),
            MeshMaterial3d(boards[1].clone()),
            Transform::from_xyz(
                STALL_ORIGIN.x + offset.x,
                offset.y,
                STALL_ORIGIN.y + offset.z,
            )
            .with_scale(size),
            Visibility::Hidden,
        ));
    }
    let pouch = meshes.add(crate::art::grain_sack());
    for i in 0..SALT_UNITS {
        commands.spawn((
            SaltVisual(i),
            Name::new(format!("Salt pouch {}", i + 1)),
            Mesh3d(pouch.clone()),
            MeshMaterial3d(pale.clone()),
            Transform::default(),
            Visibility::Visible,
        ));
    }
}
fn sync(
    settlement: Res<Settlement>,
    workers: Query<&Worker>,
    mut salt: Query<(&SaltVisual, &mut Transform, &mut Visibility)>,
) {
    for (visual, mut transform, mut visibility) in &mut salt {
        if settlement.barter.salt[visual.0] == SaltLocation::Consumed {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Visible;
        let (p, y) = match settlement.barter.salt[visual.0] {
            SaltLocation::Consumed => unreachable!(),
            SaltLocation::AtSalting => {
                (crate::fishing::TABLE_SALT, crate::fishing::TABLETOP + 0.152)
            }
            SaltLocation::Paid if settlement.barter.crew_pickup == Some(visual.0) => {
                (STALL_ORIGIN + Vec2::new(-0.88, 0.), 0.91)
            }
            SaltLocation::Offered | SaltLocation::Paid => (salt_position(visual.0), 0.4),
            SaltLocation::Carried => {
                let Some(worker) = workers.iter().find(|w| w.carrying_salt == Some(visual.0))
                else {
                    *visibility = Visibility::Hidden;
                    continue;
                };
                (worker.position + Vec2::new(0.3, 0.0), 1.0)
            }
            SaltLocation::Stored => (STOCKPILE + Vec2::new(visual.0 as f32 * 0.45, 1.25), 0.4),
        };
        transform.translation = Vec3::new(p.x, y, p.y);
        transform.scale = Vec3::splat(0.82);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::CameraRig,
        farming::{CropPhase, GRAIN_UNITS, GrainLocation},
        livestock::{LivestockPlugin, WOOL_UNITS},
        simulation::{BUILD_COST, SimulationPlugin, TOTAL_LOGS, Task},
    };
    fn balance(s: &Settlement, w: &Worker) {
        assert_eq!(s.flock.wool.len(), WOOL_UNITS);
        assert_eq!(
            [
                WoolLocation::Fleece,
                WoolLocation::Ground,
                WoolLocation::Carried,
                WoolLocation::Stored,
                WoolLocation::Trader
            ]
            .iter()
            .map(|&l| s.flock.count(l))
            .sum::<usize>(),
            WOOL_UNITS
        );
        assert_eq!(
            s.flock.count(WoolLocation::Carried),
            usize::from(w.carrying_wool.is_some())
        );
        assert_eq!(
            s.barter.count(SaltLocation::Carried),
            usize::from(w.carrying_salt.is_some())
        );
        assert_eq!(
            [
                SaltLocation::Offered,
                SaltLocation::Paid,
                SaltLocation::Carried,
                SaltLocation::Stored
            ]
            .iter()
            .map(|&l| s.barter.count(l))
            .sum::<usize>(),
            SALT_UNITS
        );
        assert_eq!(
            s.flock.count(WoolLocation::Trader) / WOOL_PRICE,
            SALT_UNITS - s.barter.count(SaltLocation::Offered)
        );
        assert!(
            usize::from(w.carrying.is_some())
                + usize::from(w.carrying_grain.is_some())
                + usize::from(w.carrying_wool.is_some())
                + usize::from(w.carrying_salt.is_some())
                <= 1
        );
        assert!(
            crate::world::walkable(w.position),
            "blocked {:?} at {:?}",
            w.task,
            w.position
        );
    }
    #[test]
    fn offer_requires_an_order_and_full_physical_payment_before_releasing_salt() {
        let mut b = Barter::default();
        let mut wool = [WoolLocation::Stored; WOOL_UNITS];
        assert_eq!(b.wool_candidate(&wool), None);
        assert!(!b.deliver_wool(0, &mut wool));
        assert!(b.request());
        assert!(!b.request());
        assert_eq!(b.count(SaltLocation::Offered), 2);
        assert!(!b.deliver_wool(usize::MAX, &mut wool));
        assert!(!b.deliver_wool(0, &mut wool)); // Shared store is not physical handover.
        wool[0] = WoolLocation::Carried;
        assert!(b.deliver_wool(0, &mut wool));
        assert!(!b.deliver_wool(0, &mut wool));
        assert_eq!(b.paid_salt(), None);
        assert_eq!(b.count(SaltLocation::Offered), 2);
        wool[1] = WoolLocation::Carried;
        assert!(b.deliver_wool(1, &mut wool));
        assert_eq!(b.paid_salt(), Some(0));
        assert_eq!(b.count(SaltLocation::Offered), 1);
        assert_eq!(b.wool_candidate(&wool), None); // Retrieve the paid salt first.
        b.salt[0] = SaltLocation::Stored;
        assert_eq!(b.wool_candidate(&wool), Some(2));
    }
    #[test]
    fn standing_order_waits_for_two_real_stored_wool_without_taking_a_partial_price() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.barter.request();
        w.advance(100.0, &mut s);
        assert_eq!(w.task, Task::Idle);
        assert_eq!(s.barter.count(SaltLocation::Offered), 2);
        s.flock.wool[0] = WoolLocation::Stored;
        w.advance(100.0, &mut s);
        assert_eq!(s.flock.count(WoolLocation::Stored), 1);
        assert_eq!(s.flock.count(WoolLocation::Trader), 0);
        s.flock.wool[1] = WoolLocation::Stored;
        w.advance(0.1, &mut s);
        assert_eq!(w.task, Task::LoadingTradeWool);
        assert_eq!(s.flock.count(WoolLocation::Stored), 2); // Still there until pickup completes.
        w.advance(1.0, &mut s);
        assert_eq!(w.task, Task::ToTrader);
        assert_eq!(s.flock.count(WoolLocation::Carried), 1);
        assert_eq!(s.barter.count(SaltLocation::Offered), 2);
    }
    #[test]
    fn shearing_and_trade_deliver_two_finite_salt_pouches_over_clear_routes() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.barter.request();
        s.flock.request_shear();
        let mut carried_wool = false;
        let mut carried_salt = false;
        let mut partial_payment = false;
        for _ in 0..4000 {
            w.advance(0.1, &mut s);
            balance(&s, &w);
            carried_wool |= w.task == Task::ToTrader && w.carrying_wool.is_some();
            carried_salt |= w.task == Task::FromTrader && w.carrying_salt.is_some();
            partial_payment |= s.flock.count(WoolLocation::Trader) == 1
                && s.barter.count(SaltLocation::Offered) == 2;
        }
        assert!(carried_wool && carried_salt && partial_payment);
        assert_eq!(s.flock.count(WoolLocation::Trader), WOOL_UNITS);
        assert_eq!(s.flock.count(WoolLocation::Stored), 0);
        assert_eq!(s.barter.count(SaltLocation::Stored), SALT_UNITS);
        assert_eq!(w.task, Task::Idle);
        for _ in 0..10 {
            assert!(!s.barter.request());
            assert!(!s.flock.request_shear());
            w.advance(100.0, &mut s);
        }
        balance(&s, &w);
        assert_eq!(s.barter.count(SaltLocation::Stored), SALT_UNITS);
    }
    #[test]
    fn no_trade_order_preserves_wool_and_trade_is_stable_across_frame_partitions() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.flock.request_shear();
        w.advance(250.0, &mut s);
        assert_eq!(s.flock.count(WoolLocation::Stored), WOOL_UNITS);
        assert_eq!(s.barter.count(SaltLocation::Offered), SALT_UNITS);
        let mut a = Settlement::default();
        let mut b = Settlement::default();
        a.flock.wool.fill(WoolLocation::Stored);
        b.flock.wool.fill(WoolLocation::Stored);
        a.barter.request();
        b.barter.request();
        let mut wa = Worker::default();
        let mut wb = Worker::default();
        wa.advance(100.0, &mut a);
        for _ in 0..1000 {
            wb.advance(0.1, &mut b);
        }
        assert_eq!(a.flock.wool, b.flock.wool);
        assert_eq!(a.barter.salt, b.barter.salt);
        assert_eq!(wa.task, wb.task);
        assert!(wa.position.distance(wb.position) < 0.001);
        assert_eq!(a.barter.count(SaltLocation::Stored), SALT_UNITS);
    }
    #[test]
    fn barter_coexists_with_timbers_sheep_seed_saving_and_two_food_harvests() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.barter.request();
        s.flock.request_shear();
        s.farm.request_reserve();
        s.household.request_supply();
        s.request_build();
        for i in 0..3 {
            s.request_harvest(i);
        }
        for _ in 0..12000 {
            if s.farm.harvests < 2 {
                if matches!(s.farm.phase, CropPhase::Fallow | CropPhase::Harvested) {
                    s.farm.request_sow();
                }
                s.farm.request_reap();
            }
            w.advance(0.1, &mut s);
            balance(&s, &w);
            let live = s
                .farm
                .grain
                .iter()
                .filter(|g| {
                    matches!(
                        g,
                        GrainLocation::Ground
                            | GrainLocation::Carried
                            | GrainLocation::Stored
                            | GrainLocation::Home(_)
                    )
                })
                .count();
            assert_eq!(
                s.farm.harvests * GRAIN_UNITS as u64,
                live as u64 + s.household.food_used + s.farm.seed_batches_saved
            );
        }
        assert!(s.construction.complete);
        assert_eq!(s.installed(), BUILD_COST);
        assert_eq!(s.stored(), TOTAL_LOGS - BUILD_COST);
        assert_eq!(s.farm.harvests, 2);
        assert_eq!(s.household.food_used, 6);
        assert_eq!(s.farm.seed_batches_saved, 2);
        assert_eq!(s.barter.count(SaltLocation::Stored), SALT_UNITS);
    }
    #[test]
    fn booth_leaves_barter_shipping_fishing_and_farmstead_approaches_clear() {
        let landing = crate::shipping::LANDING_WORK;
        for i in 0..=100 {
            let t = i as f32 / 100.;
            assert!(crate::world::walkable(TRADE_WORK.lerp(landing, t)));
            assert!(crate::world::walkable(
                STOCKPILE.lerp(crate::homestead::GATE, t)
            ));
            assert!(crate::world::walkable(
                STOCKPILE.lerp(crate::fishing::FISHING_SPOT, t)
            ));
            assert!(crate::world::walkable(
                crate::simulation::COASTAL_REST.lerp(crate::fishing::FISHING_SPOT, t)
            ));
        }
        assert!(!crate::world::walkable(
            STALL_ORIGIN + Vec2::new(BACK_X, 0.)
        ));
        assert!(!crate::world::walkable(
            STALL_ORIGIN + Vec2::new(SOUTH_POST_X, FRAME_Z)
        ));
        for i in 0..WOOL_UNITS {
            assert!(crate::world::walkable(wool_position(i)));
        }
        for i in 0..SALT_UNITS {
            assert!(crate::world::walkable(salt_position(i)));
        }
    }

    #[test]
    fn booth_wool_salt_and_worker_entities_persist_in_both_camera_modes() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<CameraRig>()
            .add_plugins((SimulationPlugin, LivestockPlugin, TradePlugin));
        app.update();
        let booth = app
            .world_mut()
            .query_filtered::<Entity, With<ShoreTradeBooth>>()
            .single(app.world())
            .unwrap();
        let roof: Vec<_> = app
            .world()
            .get::<Children>(booth)
            .unwrap()
            .iter()
            .filter(|&entity| {
                app.world()
                    .get::<Name>(entity)
                    .is_some_and(|name| name.as_str() == "Trade booth hand-split roof")
            })
            .collect();
        assert_eq!(roof.len(), 1);
        assert!(app.world().get::<Mesh3d>(roof[0]).is_some());
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<crate::resident::StaticHuman>>()
                .iter(app.world())
                .count(),
            0
        );
        let worker = app
            .world_mut()
            .query_filtered::<Entity, With<Worker>>()
            .single(app.world())
            .unwrap();
        let salt: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<SaltVisual>>()
            .iter(app.world())
            .collect();
        assert_eq!(salt.len(), SALT_UNITS);
        let entity_count = app.world().entities().len();
        {
            let mut s = app.world_mut().resource_mut::<Settlement>();
            s.barter.request();
            s.flock.request_shear();
        }
        for frame in 0..4000 {
            if frame % 11 == 0 {
                app.world_mut().resource_mut::<CameraRig>().toggle();
            }
            app.update();
            balance(
                app.world().resource::<Settlement>(),
                app.world().get::<Worker>(worker).unwrap(),
            );
        }
        assert!(app.world().get::<ShoreTradeBooth>(booth).is_some());
        assert!(app.world().get::<Mesh3d>(roof[0]).is_some());
        assert_eq!(app.world().entities().len(), entity_count);
        assert_eq!(
            app.world()
                .resource::<Settlement>()
                .barter
                .count(SaltLocation::Stored),
            SALT_UNITS
        );
        for id in salt {
            let i = app.world().get::<SaltVisual>(id).unwrap().0;
            let p = STOCKPILE + Vec2::new(i as f32 * 0.45, 1.25);
            assert_eq!(
                app.world().get::<Transform>(id).unwrap().translation,
                Vec3::new(p.x, 0.4, p.y)
            );
        }
    }
}
