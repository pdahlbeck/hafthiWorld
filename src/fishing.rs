//! Bounded catch per coastal round, physical salting and preserved fish for the home.
use crate::{
    simulation::{STOCKPILE, Settlement, Worker},
    trade::SaltLocation,
};
use bevy::prelude::*;
pub const FISH_UNITS: usize = 4;
pub const BATCH_SIZE: usize = 2;
/// The ordinary household catch is separate from the four coastal-round fish.
pub const FRESH_SLOT: usize = FISH_UNITS;
pub const FISHING_SPOT: Vec2 = Vec2::new(-5.7, 6.0);
pub const SALTING_TABLE: Vec2 = Vec2::new(-3.9, 4.75);
pub(crate) const TABLETOP: f32 = 0.875;
pub(crate) const TABLE_SALT: Vec2 = Vec2::new(SALTING_TABLE.x + 0.51, SALTING_TABLE.y - 0.22);
pub const SALTING_WORK: Vec2 = Vec2::new(-3.9, 4.1);
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FishLocation {
    Uncaught,
    FreshAtShore,
    CarriedRaw,
    RawStored,
    RawAtTable,
    PreservedAtTable,
    CarriedPreserved,
    PreservedStored,
    Home(u32),
    Eaten(u32),
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FreshCatch {
    pub ordered: bool,
    pub location: FishLocation,
    pub caught: u64,
    pub eaten: u64,
}
impl Default for FreshCatch {
    fn default() -> Self {
        Self {
            ordered: true,
            location: FishLocation::Uncaught,
            caught: 0,
            eaten: 0,
        }
    }
}
impl FreshCatch {
    pub fn pantry(&self) -> usize {
        usize::from(self.location == FishLocation::Home(1))
    }
    pub fn eat(&mut self, max: u64) -> u64 {
        if max > 0 && self.pantry() == 1 {
            self.location = FishLocation::Uncaught;
            self.eaten += 1;
            1
        } else {
            0
        }
    }
    pub fn valid(&self) -> bool {
        matches!(
            self.location,
            FishLocation::Uncaught | FishLocation::CarriedRaw | FishLocation::Home(1)
        ) && self
            .eaten
            .checked_add(u64::from(self.location != FishLocation::Uncaught))
            == Some(self.caught)
    }
}
#[derive(Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct Fishery {
    pub fishing_ordered: bool,
    pub salting_ordered: bool,
    pub fish: [FishLocation; FISH_UNITS],
    pub batches: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fresh: Option<FreshCatch>,
}
impl Default for Fishery {
    fn default() -> Self {
        Self {
            fishing_ordered: false,
            salting_ordered: false,
            fish: [FishLocation::Uncaught; FISH_UNITS],
            batches: 0,
            fresh: None,
        }
    }
}
impl Fishery {
    pub fn request_fishing(&mut self) -> bool {
        if self.fishing_ordered || !self.fish.contains(&FishLocation::Uncaught) {
            return false;
        }
        self.fishing_ordered = true;
        true
    }
    /// P keeps the original salt-processing allowance and toggles only the
    /// supplemental fresh-food trips. Already caught cargo is always delivered.
    pub fn order_household_fishing(&mut self) -> bool {
        self.request_fishing();
        if let Some(fresh) = self.fresh.as_mut() {
            fresh.ordered = !fresh.ordered;
            fresh.ordered
        } else {
            self.fresh = Some(FreshCatch::default());
            true
        }
    }
    pub fn location(&self, index: usize) -> Option<FishLocation> {
        if index == FRESH_SLOT {
            self.fresh.as_ref().map(|f| f.location)
        } else {
            self.fish.get(index).copied()
        }
    }
    pub fn fresh_pantry(&self) -> usize {
        self.fresh.as_ref().map_or(0, FreshCatch::pantry)
    }
    pub fn request_salting(&mut self) -> bool {
        if self.salting_ordered {
            return false;
        }
        self.salting_ordered = true;
        true
    }
    pub fn count(&self, location: FishLocation) -> usize {
        self.fish.iter().filter(|&&f| f == location).count()
    }
    pub fn first(&self, location: FishLocation) -> Option<usize> {
        self.fish.iter().position(|&f| f == location)
    }
    pub fn catch(&mut self, index: usize) -> bool {
        self.take_catch(index, FishLocation::FreshAtShore)
    }
    pub fn catch_aboard(&mut self, index: usize) -> bool {
        self.take_catch(index, FishLocation::CarriedRaw)
    }
    fn take_catch(&mut self, index: usize, destination: FishLocation) -> bool {
        if !self.fishing_ordered || self.fish.get(index) != Some(&FishLocation::Uncaught) {
            return false;
        }
        self.fish[index] = destination;
        true
    }
    #[cfg(test)]
    pub(crate) fn salting_salt(&self, salt: &[SaltLocation]) -> Option<usize> {
        self.salting_salt_for(salt, false)
    }
    pub(crate) fn salting_salt_for(&self, salt: &[SaltLocation], named: bool) -> Option<usize> {
        if !(self.salting_ordered || named)
            || self.count(FishLocation::RawStored) < BATCH_SIZE
            || self.count(FishLocation::RawAtTable) + self.count(FishLocation::PreservedAtTable) > 0
            || salt.contains(&SaltLocation::AtSalting)
        {
            return None;
        }
        salt.iter().position(|&s| s == SaltLocation::Stored)
    }
    pub fn preserve(&mut self, salt: &mut [SaltLocation]) -> bool {
        self.preserve_for(salt, false)
    }
    pub(crate) fn preserve_for(&mut self, salt: &mut [SaltLocation], named: bool) -> bool {
        if !(self.salting_ordered || named)
            || self.count(FishLocation::RawAtTable) != BATCH_SIZE
            || salt
                .iter()
                .filter(|&&s| s == SaltLocation::AtSalting)
                .count()
                != 1
        {
            return false;
        }
        for fish in &mut self.fish {
            if *fish == FishLocation::RawAtTable {
                *fish = FishLocation::PreservedAtTable;
            }
        }
        *salt
            .iter_mut()
            .find(|s| **s == SaltLocation::AtSalting)
            .unwrap() = SaltLocation::Consumed;
        self.batches += 1;
        true
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CoastalTask {
    ToExportPile,
    LoadingExportWool,
    ToBoat,
    UnloadingExportWool,
    ReturnFromBoat,
    ToFishingSpot,
    ToFishingPier,
    BoardFishingBoat,
    RowOut,
    FishingAfloat,
    RowBack,
    LandCatch,
    // These two phases are retained so version-one saves can finish old work.
    Fishing,
    LoadingFresh,
    ReturningFresh,
    StoringFresh,
    ToBrineStore,
    LoadingBrineSalt,
    ToTableWithSalt,
    DepositSalt,
    BackForRaw,
    LoadingRaw,
    ToTableWithRaw,
    DepositRaw,
    Salting,
    LoadingPreserved,
    BackWithPreserved,
    StoringPreserved,
    ToPickPreserved,
    ToMealStore,
    LoadingMeal,
    ToFishHome,
    UnloadingMeal,
}
pub fn table_position(index: usize) -> Vec2 {
    SALTING_TABLE + Vec2::new(-0.35 + index as f32 * 0.24, 0.0)
}
fn fish_position(location: FishLocation, index: usize, carrier: Vec2) -> (Vec2, f32) {
    match location {
        FishLocation::FreshAtShore => (FISHING_SPOT + Vec2::new(-0.3, 0.35), 0.4),
        FishLocation::RawStored => (STOCKPILE + Vec2::new(-0.8 + index as f32 * 0.26, 1.7), 0.36),
        FishLocation::RawAtTable | FishLocation::PreservedAtTable => (table_position(index), 0.92),
        FishLocation::CarriedRaw | FishLocation::CarriedPreserved => {
            (carrier + Vec2::new(0.3, 0.0), 1.0)
        }
        FishLocation::PreservedStored => {
            (STOCKPILE + Vec2::new(-0.8 + index as f32 * 0.26, 2.1), 0.36)
        }
        FishLocation::Home(2) => (crate::homestead::pantry(index), 0.36),
        FishLocation::Home(id) if crate::expansion::slot_for(id).is_some() => (
            crate::expansion::pantry_position(id, index) + Vec2::new(0., 0.35),
            0.36,
        ),
        FishLocation::Home(_) => (
            crate::household::PANTRY + Vec2::new(-0.5 + index as f32 * 0.3, 0.42),
            0.4,
        ),
        _ => (Vec2::ZERO, 0.0),
    }
}
pub struct FishingPlugin;
impl Plugin for FishingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::fishing_boat::FishingBoatPlugin)
            .add_systems(Startup, setup)
            .add_systems(Update, sync);
    }
}
#[derive(Component)]
struct FishVisual(usize);
#[derive(Resource)]
struct FishColors {
    fresh: Handle<StandardMaterial>,
    preserved: Handle<StandardMaterial>,
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Option<Res<AssetServer>>,
) {
    let wood = materials.add(StandardMaterial {
        // Geometry-only simulation harnesses do not need an asset server.
        base_color_texture: server
            .as_deref()
            .map(|server| crate::coast::texture(server, "wood-color", true)),
        perceptual_roughness: 0.95,
        ..default()
    });
    let fresh = materials.add(Color::srgb(0.47, 0.63, 0.64));
    let preserved = materials.add(Color::srgb(0.65, 0.48, 0.29));
    commands.spawn((
        Name::new("Salting work table"),
        Mesh3d(meshes.add(crate::art::salting_bench())),
        MeshMaterial3d(wood),
        Transform::from_xyz(SALTING_TABLE.x, 0., SALTING_TABLE.y),
        Visibility::Inherited,
    ));
    let body = meshes.add(crate::art::shore_fish());
    for i in 0..=FRESH_SLOT {
        commands.spawn((
            FishVisual(i),
            Name::new(format!("Fish {}", i)),
            Mesh3d(body.clone()),
            MeshMaterial3d(fresh.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    commands.insert_resource(FishColors { fresh, preserved });
}
fn sync(
    s: Res<Settlement>,
    workers: Query<&Worker>,
    clock: Res<crate::simulation::SimulationClock>,
    colors: Res<FishColors>,
    mut visuals: Query<(
        &FishVisual,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (visual, mut transform, mut visibility, mut material) in &mut visuals {
        let Some(location) = s.fishery.location(visual.0) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        if matches!(location, FishLocation::Uncaught | FishLocation::Eaten(_)) {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Visible;
        let carrier = workers.iter().find(|w| w.carrying_fish == Some(visual.0));
        transform.translation = if let Some(w) =
            carrier.filter(|w| crate::fishing_boat::shipboard(w.task))
        {
            crate::fishing_boat::stowed_catch(w, clock.0)
        } else {
            let (mut p, y) = fish_position(
                location,
                visual.0,
                carrier
                    .map(|w| w.position)
                    .or_else(|| {
                        crate::expansion::carrier(
                            &s.expansion,
                            crate::expansion::Cargo::Fish(visual.0),
                        )
                    })
                    .unwrap_or(STOCKPILE),
            );
            if visual.0 == FRESH_SLOT && location == FishLocation::Home(1) {
                p = crate::household::PANTRY + Vec2::new(0.55, -0.02);
            }
            Vec3::new(
                p.x,
                if let Some(w) = carrier.filter(|w| crate::fishing_boat::wharf_task(w.task)) {
                    crate::fishing_boat::worker_height(w, clock.0) + 0.1
                } else if matches!(location, FishLocation::Home(id) if crate::expansion::slot_for(id).is_some())
                    || crate::expansion::carrier(
                        &s.expansion,
                        crate::expansion::Cargo::Fish(visual.0),
                    )
                    .is_some()
                {
                    y + crate::landscape::height(p)
                } else {
                    y
                },
                p.y,
            )
        };
        transform.scale = Vec3::new(0.12, 0.07, 0.30);
        let handle = if visual.0 != FRESH_SLOT
            && matches!(
                location,
                FishLocation::PreservedAtTable
                    | FishLocation::CarriedPreserved
                    | FishLocation::PreservedStored
                    | FishLocation::Home(_)
            ) {
            &colors.preserved
        } else {
            &colors.fresh
        };
        if material.0 != *handle {
            material.0 = handle.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::CameraRig,
        farming::{CropPhase, GRAIN_UNITS, GrainLocation},
        household::{Household, RATION_SECONDS},
        livestock::{LivestockPlugin, WOOL_UNITS, WoolLocation},
        simulation::{BUILD_COST, LogLocation, SimulationPlugin, TOTAL_LOGS, Task},
        trade::{SALT_UNITS, TradePlugin},
    };
    fn order_chain(s: &mut Settlement) {
        s.fishery.request_fishing();
        s.fishery.request_salting();
        s.household.request_supply();
        s.flock.request_shear();
        s.barter.request();
    }
    fn balance(s: &Settlement, w: &Worker) {
        let f = &s.fishery;
        assert_eq!(
            [
                FishLocation::Uncaught,
                FishLocation::FreshAtShore,
                FishLocation::CarriedRaw,
                FishLocation::RawStored,
                FishLocation::RawAtTable,
                FishLocation::PreservedAtTable,
                FishLocation::CarriedPreserved,
                FishLocation::PreservedStored,
                FishLocation::Home(1),
                FishLocation::Eaten(1)
            ]
            .iter()
            .map(|&l| f.count(l))
            .sum::<usize>(),
            FISH_UNITS
        );
        assert_eq!(
            f.count(FishLocation::CarriedRaw) + f.count(FishLocation::CarriedPreserved),
            usize::from(w.carrying_fish.is_some())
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
                SaltLocation::Stored,
                SaltLocation::AtSalting,
                SaltLocation::Consumed
            ]
            .iter()
            .map(|&l| s.barter.count(l))
            .sum::<usize>(),
            SALT_UNITS
        );
        assert_eq!(s.barter.count(SaltLocation::Consumed) as u64, f.batches);
        assert_eq!(
            f.count(FishLocation::PreservedAtTable)
                + f.count(FishLocation::CarriedPreserved)
                + f.count(FishLocation::PreservedStored)
                + f.count(FishLocation::Home(1))
                + f.count(FishLocation::Eaten(1)),
            f.batches as usize * BATCH_SIZE
        );
        assert_eq!(
            s.household.fish_used as usize,
            f.count(FishLocation::Eaten(1))
        );
        assert!(
            usize::from(w.carrying.is_some())
                + usize::from(w.carrying_grain.is_some())
                + usize::from(w.carrying_wool.is_some())
                + usize::from(w.carrying_salt.is_some())
                + usize::from(w.carrying_fish.is_some())
                <= 1
        );
        assert!(
            crate::world::walkable(w.position)
                || crate::fishing_boat::valid_route(w.task, w.position),
            "blocked {:?} at {:?}",
            w.task,
            w.position
        );
    }
    #[test]
    fn catch_is_ordered_finite_and_duplicate_safe() {
        let mut f = Fishery::default();
        assert!(!f.catch(0));
        assert!(f.request_fishing());
        assert!(!f.request_fishing());
        assert!(!f.catch(usize::MAX));
        for i in 0..FISH_UNITS {
            assert!(f.catch(i));
            assert!(!f.catch(i));
        }
        assert!(!f.request_fishing());
        assert_eq!(f.count(FishLocation::FreshAtShore), 4);
    }
    #[test]
    fn preservation_requires_order_and_both_raw_fish_and_actual_table_salt() {
        let mut f = Fishery::default();
        let mut salt = [SaltLocation::Stored; SALT_UNITS];
        f.fish[0] = FishLocation::RawStored;
        f.fish[1] = FishLocation::RawStored;
        assert_eq!(f.salting_salt(&salt), None);
        assert!(f.request_salting());
        assert!(!f.request_salting());
        assert_eq!(f.salting_salt(&salt), Some(0));
        for unavailable in [
            SaltLocation::Offered,
            SaltLocation::Paid,
            SaltLocation::Carried,
            SaltLocation::Consumed,
        ] {
            salt.fill(unavailable);
            assert_eq!(f.salting_salt(&salt), None);
            assert!(!f.preserve(&mut salt));
        }
        salt[0] = SaltLocation::AtSalting;
        assert!(!f.preserve(&mut salt)); // Stored raw fish are not at the table.
        f.fish[0] = FishLocation::RawAtTable;
        assert!(!f.preserve(&mut salt));
        f.fish[1] = FishLocation::RawAtTable;
        assert!(f.preserve(&mut salt));
        assert!(!f.preserve(&mut salt));
        assert_eq!(f.batches, 1);
        assert_eq!(f.count(FishLocation::PreservedAtTable), BATCH_SIZE);
        assert_eq!(salt[0], SaltLocation::Consumed);
    }
    #[test]
    fn fishing_salt_and_home_orders_wait_for_their_own_physical_inputs() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.fishery.request_fishing();
        for _ in 0..3000 {
            w.advance(0.1, &mut s);
            balance(&s, &w);
        }
        assert_eq!(s.fishery.count(FishLocation::RawStored), 4);
        s.fishery.request_salting();
        s.household.request_supply();
        w.advance(100.0, &mut s);
        assert_eq!(s.household.food_used, 0);
        assert!(!s.household.started);
        assert_eq!(s.fishery.count(FishLocation::RawStored), 4);
        s.household.supply_ordered = false; // Isolate output storage before a later delivery order.
        s.barter.salt.fill(SaltLocation::Stored);
        for _ in 0..1500 {
            w.advance(0.1, &mut s);
            balance(&s, &w);
        }
        assert_eq!(s.fishery.count(FishLocation::PreservedStored), 4);
        assert_eq!(s.household.food_used, 0);
        s.household.request_supply();
        w.advance(250.0, &mut s);
        assert_eq!(s.household.food_used, 4);
        assert_eq!(s.household.fish_used, 4);
        assert_eq!(s.fishery.count(FishLocation::Eaten(1)), 4);
        assert!(!s.fishery.request_fishing());
    }
    #[test]
    fn ingredients_are_carried_separately_and_spent_only_after_actual_processing() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.fishery.fish[0] = FishLocation::RawStored;
        s.fishery.fish[1] = FishLocation::RawStored;
        s.barter.salt[0] = SaltLocation::Stored;
        s.fishery.request_salting();
        w.advance(0.1, &mut s);
        assert_eq!(s.barter.salt[0], SaltLocation::Stored);
        w.advance(1.0, &mut s);
        assert_eq!(s.barter.salt[0], SaltLocation::Carried);
        assert_eq!(s.fishery.count(FishLocation::RawStored), 2);
        let mut carried_raw = false;
        for _ in 0..1000 {
            w.advance(0.1, &mut s);
            balance(&s, &w);
            carried_raw |=
                s.barter.count(SaltLocation::AtSalting) == 1 && w.carrying_fish.is_some();
            if w.task == Task::Coastal(CoastalTask::Salting) {
                break;
            }
        }
        assert!(carried_raw);
        assert_eq!(w.task, Task::Coastal(CoastalTask::Salting));
        assert_eq!(s.fishery.count(FishLocation::RawAtTable), 2);
        assert_eq!(s.barter.count(SaltLocation::Consumed), 0);
        w.advance(5.0, &mut s);
        assert_eq!(s.barter.count(SaltLocation::Consumed), 0);
        w.advance(1.2, &mut s);
        assert_eq!(s.barter.count(SaltLocation::Consumed), 1);
        assert_eq!(s.fishery.batches, 1);
    }
    #[test]
    fn grain_and_owned_fish_share_one_ration_clock_without_eating_raw_or_other_owned_stock() {
        let mut h = Household::default();
        let mut grain = [GrainLocation::Stored];
        let mut fish = [
            FishLocation::RawStored,
            FishLocation::CarriedPreserved,
            FishLocation::PreservedStored,
            FishLocation::Home(2),
        ];
        h.advance_food(100.0, &mut grain, &mut fish);
        assert!(!h.started);
        grain[0] = GrainLocation::Home(1);
        fish[1] = FishLocation::Home(1);
        fish[2] = FishLocation::Home(1);
        h.advance_food(RATION_SECONDS, &mut grain, &mut fish);
        assert_eq!(h.food_used, 1);
        assert_eq!(h.fish_used, 0);
        h.advance_food(2.0 * RATION_SECONDS, &mut grain, &mut fish);
        assert_eq!(h.food_used, 3);
        assert_eq!(h.fish_used, 2);
        h.advance_food(RATION_SECONDS, &mut grain, &mut fish);
        assert_eq!(h.missed_rations, 1);
        assert_eq!(fish[0], FishLocation::RawStored);
        assert_eq!(fish[3], FishLocation::Home(2));
    }
    #[test]
    fn coastal_work_is_frame_partition_stable_and_home_supply_respects_membership() {
        let mut a = Settlement::default();
        let mut b = Settlement::default();
        for s in [&mut a, &mut b] {
            s.barter.salt.fill(SaltLocation::Stored);
            s.fishery.request_fishing();
            s.fishery.request_salting();
            s.household.request_supply();
        }
        let mut wa = Worker::default();
        let mut wb = Worker::default();
        wa.advance(600.0, &mut a);
        for _ in 0..6000 {
            wb.advance(0.1, &mut b);
            balance(&b, &wb);
        }
        assert_eq!(a.fishery.fish, b.fishery.fish);
        assert_eq!(a.barter.salt, b.barter.salt);
        assert_eq!(a.household.food_used, 4);
        assert_eq!(b.household.food_used, 4);
        assert_eq!(a.household.missed_rations, b.household.missed_rations);
        assert!(wa.position.distance(wb.position) < 0.001);
        let mut other = Settlement::default();
        other.household.request_supply();
        other.fishery.fish.fill(FishLocation::PreservedStored);
        let mut outsider = Worker::for_home(2);
        outsider.advance(100.0, &mut other);
        assert_eq!(other.fishery.count(FishLocation::PreservedStored), 4);
        assert_eq!(other.household.food_used, 0);
    }
    #[test]
    fn full_real_trade_catch_salting_and_meals_conserve_every_chain_over_two_winters() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        order_chain(&mut s);
        s.household.hearth.request();
        s.request_build();
        s.farm.request_reserve();
        for i in 0..3 {
            s.request_harvest(i);
        }
        for _ in 0..15000 {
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
                live as u64 + s.household.food_used - s.household.fish_used
                    + s.farm.seed_batches_saved
            );
            assert_eq!(
                [
                    LogLocation::InTree,
                    LogLocation::Ground,
                    LogLocation::Carried,
                    LogLocation::Stored,
                    LogLocation::Installed,
                    LogLocation::Home(1),
                    LogLocation::Burned(1)
                ]
                .iter()
                .map(|&l| s.count(l))
                .sum::<usize>(),
                TOTAL_LOGS
            );
            assert_eq!(
                s.flock.count(WoolLocation::Trader) / 2,
                SALT_UNITS - s.barter.count(SaltLocation::Offered)
            );
        }
        assert_eq!(s.installed(), BUILD_COST);
        assert!(s.construction.complete);
        assert_eq!(s.household.hearth.burned as usize, TOTAL_LOGS - BUILD_COST);
        assert_eq!(s.flock.count(WoolLocation::Trader), WOOL_UNITS);
        assert_eq!(s.barter.count(SaltLocation::Consumed), SALT_UNITS);
        assert_eq!(s.fishery.batches, 2);
        assert_eq!(s.household.fish_used, 4);
        assert_eq!(s.farm.harvests, 2);
        assert_eq!(s.household.food_used, 10);
        assert_eq!(w.task, Task::Idle);
    }
    #[test]
    fn fish_only_home_rations_are_stable_across_time_partitions() {
        let mut a = Household::default();
        let mut b = Household::default();
        let mut fa = [FishLocation::Home(1); 4];
        let mut fb = fa;
        a.advance_food(200.0, &mut [], &mut fa);
        for _ in 0..800 {
            b.advance_food(0.25, &mut [], &mut fb);
        }
        assert_eq!(fa, fb);
        assert_eq!(a.food_used, 4);
        assert_eq!(a.fish_used, 4);
        assert_eq!(a.food_used, b.food_used);
        assert_eq!(a.missed_rations, b.missed_rations);
    }
    #[test]
    fn actual_fish_salt_worker_and_visitor_entities_persist_through_both_views_and_meals() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<CameraRig>()
            .add_plugins((
                SimulationPlugin,
                FishingPlugin,
                LivestockPlugin,
                TradePlugin,
            ));
        crate::art_assets::register(&mut app);
        app.update();
        let fish: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<FishVisual>>()
            .iter(app.world())
            .collect();
        let worker = app
            .world_mut()
            .query_filtered::<Entity, With<Worker>>()
            .single(app.world())
            .unwrap();
        let salt: Vec<_> = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .filter_map(|(e, n)| n.as_str().starts_with("Salt pouch ").then_some(e))
            .collect();
        assert_eq!(fish.len(), FISH_UNITS + 1);
        assert_eq!(salt.len(), SALT_UNITS);
        let boat = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find_map(|(id, name)| (name.as_str() == "Fishing rowboat").then_some(id))
            .unwrap();
        let mut row_in_views = [false; 2];
        let mut saw_staged_salt = false;
        let mut saw_raw_and_preserved = [false; 2];
        let count = app.world().entities().len();
        order_chain(&mut app.world_mut().resource_mut::<Settlement>());
        for frame in 0..6500 {
            if frame % 11 == 0 {
                app.world_mut().resource_mut::<CameraRig>().toggle();
            }
            app.update();
            let resident = app.world().get::<Worker>(worker).unwrap();
            if crate::fishing_boat::rowing(resident.task) {
                let transform = app.world().get::<Transform>(boat).unwrap();
                assert_eq!(transform.translation.xz(), resident.position);
                let first_person = app.world().resource::<CameraRig>().mode
                    == crate::camera::CameraMode::FirstPerson;
                row_in_views[usize::from(first_person)] = true;
            }
            let world = app.world();
            let state = world.resource::<Settlement>();
            let colors = world.resource::<FishColors>();
            for &id in &fish {
                let index = world.get::<FishVisual>(id).unwrap().0;
                let Some(location) = state.fishery.location(index) else {
                    assert_eq!(*world.get::<Visibility>(id).unwrap(), Visibility::Hidden);
                    continue;
                };
                if matches!(
                    location,
                    FishLocation::RawAtTable | FishLocation::PreservedAtTable
                ) {
                    let cured = location == FishLocation::PreservedAtTable;
                    saw_raw_and_preserved[usize::from(cured)] = true;
                    assert_eq!(
                        world.get::<Transform>(id).unwrap().translation.xz(),
                        table_position(index)
                    );
                    assert_eq!(*world.get::<Visibility>(id).unwrap(), Visibility::Visible);
                    let material = world.get::<MeshMaterial3d<StandardMaterial>>(id).unwrap();
                    assert_eq!(
                        material.0,
                        if cured {
                            &colors.preserved
                        } else {
                            &colors.fresh
                        }
                        .clone()
                    );
                }
            }
            if state.barter.count(SaltLocation::AtSalting) == 1 {
                saw_staged_salt = true;
                assert_eq!(
                    salt.iter()
                        .filter(|&&id| world.get::<Transform>(id).unwrap().translation.xz()
                            == TABLE_SALT
                            && *world.get::<Visibility>(id).unwrap() == Visibility::Visible)
                        .count(),
                    1
                );
            }
            balance(
                app.world().resource::<Settlement>(),
                app.world().get::<Worker>(worker).unwrap(),
            );
        }
        assert_eq!(row_in_views, [true; 2]);
        assert!(saw_staged_salt);
        assert_eq!(saw_raw_and_preserved, [true; 2]);
        assert_eq!(app.world().resource::<Settlement>().household.fish_used, 4);
        assert_eq!(
            app.world()
                .resource::<Settlement>()
                .barter
                .count(SaltLocation::Consumed),
            SALT_UNITS
        );
        assert_eq!(app.world().entities().len(), count);
        for id in fish.into_iter().chain(salt) {
            assert_eq!(
                *app.world().get::<Visibility>(id).unwrap(),
                Visibility::Hidden
            );
        }
    }
}
