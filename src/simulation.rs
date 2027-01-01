//! Fixed-step logistics, independent of cameras, input and rendering.
#[path = "booth_support.rs"]
pub(crate) mod booth_support;
#[path = "coastal_work.rs"]
mod coastal_work;
#[path = "homestead_work.rs"]
mod homestead_work;
use crate::calendar::Calendar;
use crate::farming::{CropPhase, FIELD_WORK, Farm, GrainLocation, SeedLocation, grain_position};
use crate::fishing::{CoastalTask, FishLocation, Fishery};
use crate::household::{HOME_DELIVERY, HOME_ID, Household};
use crate::livestock::{Flock, PASTURE_GATE, WOOL_PER_SHEEP, WoolLocation};
use crate::trade::{Barter, SaltLocation, TRADE_WORK};
use bevy::prelude::*;

pub const COASTAL_REST: Vec2 = Vec2::new(-3.2, 3.5);
pub const STOCKPILE: Vec2 = Vec2::new(-2.5, 3.5);
pub const BUILD_SITE: Vec2 = Vec2::new(-4.4, 1.5);
const BUILD_WORK: Vec2 = Vec2::new(-3.3, 1.5);
pub const TREE_POSITIONS: [Vec2; 3] = [
    Vec2::new(-5.0, -2.5),
    Vec2::new(-3.5, -4.5),
    Vec2::new(-1.7, -4.5),
];
pub const LOGS_PER_TREE: usize = 2;
pub const TOTAL_LOGS: usize = TREE_POSITIONS.len() * LOGS_PER_TREE;
pub const BUILD_COST: usize = 2;
pub(crate) const SPEED: f32 = 1.2;
const HANDLING_SECONDS: f32 = 0.8;
const FELL_SECONDS: f32 = 3.0;
const BUILD_SECONDS: f32 = 3.0;

pub struct SimulationPlugin;
impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settlement>()
            .init_resource::<SimulationClock>()
            .init_resource::<crate::session::Session>()
            .add_systems(Startup, spawn_worker)
            .add_systems(
                FixedUpdate,
                (invite_helper, crate::homestead::spawn_resident, simulate)
                    .chain()
                    .run_if(crate::session::running),
            );
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    pub ordered: bool,
    pub felled: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LogLocation {
    InTree,
    Ground,
    Carried,
    Stored,
    Installed,
    Homestead,
    BoothShelf,
    ExpansionReserved(u32),
    ExpansionCargo(u32),
    ExpansionBuilt(u32),
    WorkshopBuilt(u32),
    MetalTrade,
    EquipmentTrade,
    PoultryTrade(u32),
    SheepTrade(u32),
    CowTrade(u32),
    PigTrade(u32),
    GoatTrade(u32),
    GooseTrade(u32),
    Home(u32),
    Burned(u32),
}
#[derive(Debug, Default, serde::Serialize, serde::Deserialize, Clone)]
pub struct Construction {
    pub ordered: bool,
    pub complete: bool,
}
#[derive(Resource, Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct Settlement {
    pub trees: [Tree; TREE_POSITIONS.len()],
    pub logs: Vec<LogLocation>,
    pub construction: Construction,
    #[serde(default)]
    pub forestry: crate::forestry::Forestry,
    pub farm: Farm,
    pub flock: Flock,
    pub household: Household,
    #[serde(default)]
    pub people: crate::people::People,
    #[serde(default)]
    pub homestead: crate::homestead::Homestead,
    #[serde(default, skip_serializing_if = "crate::expansion::Expansion::is_idle")]
    pub expansion: crate::expansion::Expansion,
    pub barter: Barter,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub booth_support_ordered: bool,
    pub calendar: Calendar,
    pub fishery: Fishery,
    #[serde(default)]
    pub shore_cycles: crate::shore_cycles::ShoreCycles,
    #[serde(default)]
    pub voyage: crate::shipping::Voyage,
    pub helper_requested: bool,
    pub coastal_assigned: bool,
    pub coastal_owner: Option<u32>,
    #[serde(default, skip_serializing_if = "HelperDuty::is_coastal")]
    pub helper_duty: HelperDuty,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub household_routine: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poultry: Option<crate::poultry::Poultry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dairy: Option<crate::dairy::Dairy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunt: Option<crate::hunting::Hunt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_family: Option<crate::remote_farm::family::Family>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_remote_family: Option<crate::remote_farm::family::Family>,
}
impl Default for Settlement {
    fn default() -> Self {
        Self {
            trees: [Tree::default(); TREE_POSITIONS.len()],
            logs: vec![LogLocation::InTree; TOTAL_LOGS],
            construction: Construction::default(),
            forestry: crate::forestry::Forestry::default(),
            farm: Farm::default(),
            flock: Flock::default(),
            household: Household::default(),
            people: crate::people::People::founder(),
            homestead: crate::homestead::Homestead::default(),
            expansion: Default::default(),
            barter: Barter::default(),
            booth_support_ordered: false,
            calendar: Calendar::default(),
            fishery: Fishery::default(),
            shore_cycles: crate::shore_cycles::ShoreCycles::default(),
            voyage: crate::shipping::Voyage::default(),
            helper_requested: false,
            coastal_assigned: false,
            coastal_owner: None,
            helper_duty: HelperDuty::Coastal,
            household_routine: false,
            poultry: None,
            dairy: None,
            hunt: None,
            remote_family: None,
            second_remote_family: None,
        }
    }
}
impl Settlement {
    pub fn independent_family(
        &self,
        site: crate::remote_farm::Site,
    ) -> Option<&crate::remote_farm::family::Family> {
        match site {
            crate::remote_farm::Site::Lind => self.remote_family.as_ref(),
            crate::remote_farm::Site::Alva => self.second_remote_family.as_ref(),
        }
    }
    pub fn independent_resident(&self, id: u32) -> Option<&crate::remote_farm::family::Family> {
        self.independent_family(crate::remote_farm::family::site_for(id)?)
    }

    pub fn playable() -> Self {
        let mut settlement = Self {
            household_routine: true,
            ..Self::default()
        };
        settlement.establish_yard();
        settlement.establish_hunter();
        settlement
    }

    /// Fresh worlds have poultry. Older saves opt in without rewriting their existing people.
    pub fn establish_poultry(&mut self) {
        if self.poultry.is_none() {
            self.poultry = Some(default());
            self.people.register_poultry_child(self.calendar.year);
        }
    }

    pub fn establish_yard(&mut self) {
        self.establish_poultry();
        if self.dairy.is_none() {
            self.dairy = Some(default());
            self.people.register_dairy_resident(self.calendar.year);
        }
    }

    pub fn establish_hunter(&mut self) {
        if self.hunt.is_none() {
            self.hunt = Some(default());
            self.people.register_hunter(self.calendar.year);
        }
    }

    pub fn chore_residents(&self) -> impl Iterator<Item = u32> {
        self.poultry
            .iter()
            .map(|_| crate::poultry::CHILD)
            .chain(self.dairy.iter().map(|_| crate::dairy::MILKER))
            .chain(self.hunt.iter().map(|_| crate::hunting::HUNTER))
    }

    pub fn additional_residents(&self) -> impl Iterator<Item = u32> {
        self.chore_residents()
            .chain(self.home_two_family_ids())
            .chain(self.expansion.residents())
    }

    pub(super) fn wanted_seed_sack(&self) -> Option<usize> {
        self.farm.seed_candidate().or_else(|| {
            if self.household_routine {
                self.farm.available_seed_sack()
            } else {
                None
            }
        })
    }

    pub(super) fn needs_pantry_delivery(&self, home: &Household) -> bool {
        home.supply_ordered
            || (self.household_routine && crate::homestead::delivered_food(self, home.id) == 0)
    }
    pub fn request_helper(&mut self) -> bool {
        if self.helper_requested {
            return false;
        }
        self.helper_requested = true;
        true
    }
    /// Change the helper's next job, never the material already in his hands.
    pub fn assign_helper(&mut self, duty: HelperDuty) {
        if self.helper_duty == HelperDuty::Woodland && duty != HelperDuty::Woodland {
            self.stop_woodland();
        }
        self.helper_duty = duty;
    }
    fn advance_environment(&mut self, seconds: f64) {
        self.voyage
            .advance(seconds, &mut self.flock.wool, &self.barter.salt);
        let previous_year = self.calendar.year;
        let growth_seconds = self.calendar.advance(seconds);
        self.advance_first_birth(previous_year);
        self.farm.grow(growth_seconds);
        if seconds > 0.0 && seconds.is_finite() {
            let family = self
                .remote_family
                .get_or_insert_with(|| crate::remote_farm::family::Family::new(self.calendar.year));
            family.advance(seconds, growth_seconds, &self.calendar);
            let second = self.second_remote_family.get_or_insert_with(|| {
                crate::remote_farm::family::Family::new_at(
                    crate::remote_farm::Site::Alva,
                    self.calendar.year,
                )
            });
            second.advance(seconds, growth_seconds, &self.calendar);
        }
        self.forestry.advance(growth_seconds, &mut self.trees);
        self.household.hearth.advance(
            (seconds - growth_seconds).max(0.0),
            self.household.id,
            &mut self.logs,
        );
        if self.homestead.arrived {
            if let Some(family) = self.homestead.family.as_mut() {
                family.advance_with_mother(
                    seconds,
                    self.expansion
                        .water_active(crate::settlers::HOME_TWO_PARTNER),
                );
            }
            self.homestead.household.hearth.advance(
                (seconds - growth_seconds).max(0.0),
                2,
                &mut self.logs,
            );
            self.homestead.household.advance_food(
                seconds,
                &mut self.farm.grain,
                &mut self.fishery.fish,
            );
        }
        crate::expansion::advance_needs(self, seconds, (seconds - growth_seconds).max(0.0));
        self.flock.graze(seconds);
        if let Some(poultry) = &mut self.poultry {
            poultry.advance(seconds, self.household_routine);
        }
        let water_active = self.expansion.water_active(crate::dairy::MILKER);
        let water_queued = self.expansion.water_queued(crate::dairy::MILKER);
        if let Some(dairy) = &mut self.dairy {
            if water_active {
                dairy.advance_with_lock(seconds, false, true);
            } else {
                dairy.advance(seconds, self.household_routine && !water_queued);
            }
        }
        if let Some(h) = &mut self.hunt {
            h.advance(
                seconds,
                self.household_routine,
                self.calendar.season() != crate::calendar::Season::Winter,
                |p| crate::expansion::blocks(p, &self.expansion),
            );
        }
        self.household.advance_food_with_fresh(
            seconds,
            &mut self.farm.grain,
            &mut self.fishery.fish,
            self.poultry.as_mut(),
            self.dairy.as_mut(),
            self.hunt.as_mut(),
            self.fishery.fresh.as_mut(),
        );
    }
    pub fn count(&self, location: LogLocation) -> usize {
        self.logs.iter().filter(|&&v| v == location).count()
    }
    pub fn stored(&self) -> usize {
        self.count(LogLocation::Stored)
    }
    pub fn installed(&self) -> usize {
        self.count(LogLocation::Installed)
    }
    pub fn request_harvest(&mut self, tree: usize) -> bool {
        let room = self.harvest_room();
        let space = self.timber_space();
        let Some(t) = self.trees.get_mut(tree) else {
            return false;
        };
        if t.ordered
            || t.felled
            || space < LOGS_PER_TREE
            || (self.forestry.plots[tree].generation > 0 && !room)
        {
            return false;
        }
        t.ordered = true;
        true
    }
    pub fn request_build(&mut self) -> bool {
        if self.construction.ordered {
            return false;
        }
        self.construction.ordered = true;
        true
    }
}
pub fn ground_log_position(log: usize) -> Vec2 {
    TREE_POSITIONS[log / LOGS_PER_TREE]
        + Vec2::new((log % LOGS_PER_TREE) as f32 * 0.45 - 0.225, 0.5)
}
#[derive(Resource, Default, serde::Serialize, serde::Deserialize, Clone)]
pub struct SimulationClock(pub f64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Task {
    ToPlant,
    Planting,
    NewHome(crate::homestead::Job, crate::homestead::Phase),
    Coastal(CoastalTask),
    BoothSupport(booth_support::Phase),
    ToCrewRest,
    Idle,
    ToTree,
    FromWoodland,
    Felling,
    ToLog,
    Loading,
    ToStockpile,
    Unloading,
    ToSite,
    Installing,
    Assembling,
    ToFarmGateway,
    LoadingSeeds,
    ToSeedStore,
    PreparingSeeds,
    ToField,
    Sowing,
    Reaping,
    LoadingGrain,
    DeliveringGrain,
    StoringGrain,
    FromField,
    ToPastureGateway,
    ToPastureEdge,
    ToPasture,
    ToSheep,
    Shearing,
    ToWool,
    LoadingWool,
    FromPasture,
    FromPastureEdge,
    DeliveringWool,
    StoringWool,
    ToFoodStore,
    LoadingFood,
    ToHome,
    UnloadingFood,
    FromHome,
    ToFuelStore,
    LoadingFuel,
    ToFuelHome,
    UnloadingFuel,
    ToTradeStore,
    LoadingTradeWool,
    ToTrader,
    HandingTradeWool,
    LoadingSalt,
    ToCollectPaidSalt,
    FromTrader,
    StoringSalt,
}
impl Task {
    pub fn trading(self) -> bool {
        matches!(
            self,
            Self::ToTradeStore
                | Self::LoadingTradeWool
                | Self::ToTrader
                | Self::HandingTradeWool
                | Self::LoadingSalt
                | Self::ToCollectPaidSalt
                | Self::FromTrader
                | Self::StoringSalt
        )
    }
    pub fn tending_sheep(self) -> bool {
        matches!(
            self,
            Self::ToPastureGateway
                | Self::ToPastureEdge
                | Self::ToPasture
                | Self::ToSheep
                | Self::Shearing
                | Self::ToWool
                | Self::LoadingWool
                | Self::FromPasture
                | Self::FromPastureEdge
                | Self::DeliveringWool
                | Self::StoringWool
        )
    }
}
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
enum FarmJob {
    Sow,
    Reap,
    Haul,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum WorkerRole {
    #[default]
    General,
    Coastal,
}
/// One named manual assignment for the original household's helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum HelperDuty {
    #[default]
    Coastal,
    Woodland,
    Sheep,
    Food,
    Fuel,
    Field,
}
impl HelperDuty {
    pub fn is_coastal(&self) -> bool {
        *self == Self::Coastal
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Coastal => "coastal work",
            Self::Woodland => "woodland",
            Self::Sheep => "shearing",
            Self::Food => "home food",
            Self::Fuel => "home firewood",
            Self::Field => "field work",
        }
    }
}

#[derive(Component, Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct Worker {
    pub id: crate::people::PersonId,
    pub role: WorkerRole,
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    #[serde(default)]
    pub facing: f32,
    pub home_id: u32,
    pub task: Task,
    pub carrying: Option<usize>,
    pub carrying_grain: Option<usize>,
    pub carrying_wool: Option<usize>,
    pub carrying_salt: Option<usize>,
    pub carrying_fish: Option<usize>,
    sheep_hauling: bool,
    farm_job: FarmJob,
    target: usize,
    handling: f32,
    building_delivery: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    woodland_route: Option<crate::woodland::Route>,
}
impl Default for Worker {
    fn default() -> Self {
        Self {
            id: 1,
            role: WorkerRole::General,
            position: STOCKPILE,
            facing: 0.0,
            home_id: HOME_ID,
            task: Task::Idle,
            carrying: None,
            carrying_grain: None,
            carrying_wool: None,
            carrying_salt: None,
            carrying_fish: None,
            sheep_hauling: false,
            farm_job: FarmJob::Sow,
            target: 0,
            handling: 0.0,
            building_delivery: false,
            woodland_route: None,
        }
    }
}
impl Worker {
    pub(crate) fn smithy_available(&self) -> bool {
        self.task == Task::Idle
            && self.carrying.is_none()
            && self.carrying_grain.is_none()
            && self.carrying_wool.is_none()
            && self.carrying_salt.is_none()
            && self.carrying_fish.is_none()
            && self.woodland_route.is_none()
    }
    pub(crate) fn valid_snapshot(&self, log_count: usize) -> bool {
        let limit = match self.task {
            Task::NewHome(crate::homestead::Job::Grain | crate::homestead::Job::Fish, _) => {
                crate::farming::GRAIN_UNITS
            }
            Task::ToTree | Task::Felling => TREE_POSITIONS.len() + crate::landscape::TREE_COUNT,
            Task::ToPlant | Task::Planting => TREE_POSITIONS.len(),
            Task::ToSheep | Task::Shearing => crate::livestock::SHEEP_COUNT,
            Task::LoadingSalt | Task::ToCollectPaidSalt => crate::trade::SALT_UNITS,
            Task::Coastal(
                crate::fishing::CoastalTask::ToExportPile
                | crate::fishing::CoastalTask::LoadingExportWool
                | crate::fishing::CoastalTask::ToBoat
                | crate::fishing::CoastalTask::UnloadingExportWool
                | crate::fishing::CoastalTask::ReturnFromBoat,
            ) => crate::livestock::WOOL_UNITS,
            Task::Coastal(crate::fishing::CoastalTask::LoadingBrineSalt) => {
                crate::trade::SALT_UNITS
            }
            Task::Coastal(_) if self.fresh_fishing_trip() => crate::fishing::FRESH_SLOT + 1,
            Task::Coastal(_) => crate::fishing::FISH_UNITS,
            Task::ToWool | Task::LoadingWool | Task::ToTradeStore | Task::LoadingTradeWool => {
                crate::livestock::WOOL_UNITS
            }
            Task::LoadingGrain | Task::ToFoodStore | Task::LoadingFood | Task::PreparingSeeds => {
                crate::farming::GRAIN_UNITS
            }
            _ => log_count,
        };
        self.target < limit
            && self.position.is_finite()
            && self.facing.is_finite()
            && self.handling.is_finite()
            && self.handling >= 0.0
            && (self.home_id == HOME_ID || (self.id == 3 && self.home_id == 2))
            && [
                self.carrying,
                self.carrying_grain,
                self.carrying_wool,
                self.carrying_salt,
                self.carrying_fish,
            ]
            .iter()
            .filter(|v| v.is_some())
            .count()
                <= 1
    }

    pub(crate) fn woodland_felling(&self) -> bool {
        matches!(self.task, Task::ToTree | Task::Felling)
            && self.target >= crate::woodland::FIRST_TREE
    }
    pub fn valid_woodland_snapshot(&self, s: &Settlement) -> bool {
        let felling = self.woodland_felling();
        let requires_route = match self.task {
            Task::ToTree => felling,
            Task::FromWoodland
            | Task::BoothSupport(booth_support::Phase::Fetch | booth_support::Phase::Carry) => true,
            Task::ToLog => !self.building_delivery && s.woodland_log(self.target),
            Task::ToStockpile => self.carrying.is_some_and(|i| s.woodland_log(i)),
            _ => false,
        };
        (!felling || (matches!(self.id, 1 | 2) && s.forestry.woodland.target == Some(self.target)))
            && match &self.woodland_route {
                Some(route) => requires_route && matches!(self.id, 1 | 2) && route.valid(),
                None => !requires_route,
            }
    }

    pub fn valid_fishing_boat_snapshot(&self, s: &Settlement) -> bool {
        use CoastalTask as C;
        let fresh = self.fresh_fishing_trip();
        if self.carrying_fish == Some(crate::fishing::FRESH_SLOT) && !fresh {
            return false;
        }
        if fresh {
            let Some(extra) = s.fishery.fresh.as_ref() else {
                return false;
            };
            let carrying = matches!(
                self.task,
                Task::Coastal(
                    C::RowBack
                        | C::LandCatch
                        | C::ReturningFresh
                        | C::StoringFresh
                        | C::ToFishHome
                        | C::UnloadingMeal
                )
            );
            if s.coastal_owner != Some(self.id)
                || self.home_id != 1
                || !extra.valid()
                || self.carrying.is_some()
                || self.carrying_grain.is_some()
                || self.carrying_wool.is_some()
                || self.carrying_salt.is_some()
                || if carrying {
                    extra.location != FishLocation::CarriedRaw
                        || self.carrying_fish != Some(crate::fishing::FRESH_SLOT)
                } else {
                    extra.location != FishLocation::Uncaught || self.carrying_fish.is_some()
                }
            {
                return false;
            }
        }
        if !crate::fishing_boat::shipboard(self.task) && !crate::fishing_boat::wharf_task(self.task)
        {
            return true;
        }
        let Some(location) = s.fishery.location(self.target) else {
            return false;
        };
        s.coastal_owner == Some(self.id)
            && (fresh || s.fishery.fishing_ordered)
            && crate::fishing_boat::valid_worker_route(self)
            && match self.task {
                Task::Coastal(C::RowBack | C::LandCatch) => {
                    self.carrying_fish == Some(self.target) && location == FishLocation::CarriedRaw
                }
                _ => {
                    self.carrying.is_none()
                        && self.carrying_fish.is_none()
                        && self.carrying_grain.is_none()
                        && self.carrying_wool.is_none()
                        && self.carrying_salt.is_none()
                        && location == FishLocation::Uncaught
                        && (self.task != Task::Coastal(C::FishingAfloat) || self.handling <= 8.0)
                }
            }
    }

    pub fn fresh_fishing_trip(&self) -> bool {
        use CoastalTask as C;
        self.target == crate::fishing::FRESH_SLOT
            && matches!(
                self.task,
                Task::Coastal(
                    C::ToFishingSpot
                        | C::ToFishingPier
                        | C::BoardFishingBoat
                        | C::RowOut
                        | C::FishingAfloat
                        | C::RowBack
                        | C::LandCatch
                        | C::ReturningFresh
                        | C::StoringFresh
                        | C::ToFishHome
                        | C::UnloadingMeal
                )
            )
    }

    pub fn for_home(home_id: u32) -> Self {
        Self {
            home_id,
            ..Self::default()
        }
    }
    fn start(&mut self, task: Task) {
        self.task = task;
        self.handling = 0.0;
        self.woodland_route = None;
    }
    fn can_take_coastal(&self, s: &Settlement) -> bool {
        (!s.coastal_assigned || self.role == WorkerRole::Coastal)
            && (s.coastal_owner.is_none() || s.coastal_owner == Some(self.id))
    }
    fn coastal_job(&mut self, s: &mut Settlement, target: usize, task: CoastalTask) -> bool {
        s.coastal_owner = Some(self.id);
        self.target = target;
        self.start(Task::Coastal(task));
        true
    }
    fn choose_coastal_supply(&mut self, s: &mut Settlement) -> bool {
        if self.can_take_coastal(s)
            && s.first_home_food_room()
            && s.needs_pantry_delivery(&s.household)
            && self.home_id == s.household.id
            && let Some(fish) = s.fishery.first(FishLocation::PreservedStored)
        {
            return self.coastal_job(s, fish, CoastalTask::ToMealStore);
        }
        false
    }
    fn choose_salting(&mut self, s: &mut Settlement) -> bool {
        if !self.can_take_coastal(s) {
            return false;
        }
        if let Some(fish) = s.fishery.first(FishLocation::PreservedAtTable) {
            return self.coastal_job(s, fish, CoastalTask::ToPickPreserved);
        }
        if let Some(salt) = s
            .fishery
            .salting_salt_for(&s.barter.salt, s.expansion.pending_salting().is_some())
        {
            s.expansion.stage_salting_order();
            return self.coastal_job(s, salt, CoastalTask::ToBrineStore);
        }
        false
    }
    fn choose_fishing(&mut self, s: &mut Settlement) -> bool {
        if !self.can_take_coastal(s) {
            return false;
        }
        if s.fishery.fishing_ordered
            && let Some(fish) = s.fishery.first(FishLocation::Uncaught)
        {
            return self.coastal_job(s, fish, CoastalTask::ToFishingSpot);
        }
        // Older ordered, autonomous settlements with a helper can use the new
        // trips without reissuing P. Explicit P off always takes precedence.
        let legacy_routine = s.household_routine && s.coastal_assigned && s.fishery.fishing_ordered;
        if self.home_id == 1
            && s.fishery.fresh.as_ref().map_or(legacy_routine, |f| {
                f.ordered && f.location == FishLocation::Uncaught && f.caught < u64::MAX
            })
        {
            s.fishery.fresh.get_or_insert_with(Default::default);
            return self.coastal_job(s, crate::fishing::FRESH_SLOT, CoastalTask::ToFishingSpot);
        }
        false
    }
    fn choose_shipment(&mut self, s: &mut Settlement) -> bool {
        if self.can_take_coastal(s)
            && s.voyage.phase == crate::shipping::VoyagePhase::Loading
            && let Some(wool) = s.flock.wool.iter().position(|&w| w == WoolLocation::Trader)
        {
            return self.coastal_job(s, wool, CoastalTask::ToExportPile);
        }
        false
    }
    fn choose_paid_salt_pickup(&mut self, s: &mut Settlement) -> bool {
        if self.id != 2 || !self.can_take_coastal(s) {
            return false;
        }
        let Some(salt) = s.barter.crew_pickup else {
            return false;
        };
        s.coastal_owner = Some(self.id);
        self.target = salt;
        self.start(Task::ToCollectPaidSalt);
        true
    }

    pub(crate) fn valid_pickup(&self, s: &Settlement) -> bool {
        match (self.task, self.id) {
            (Task::ToCollectPaidSalt | Task::LoadingSalt, 2) => {
                s.coastal_owner == Some(2)
                    && s.barter.crew_pickup == Some(self.target)
                    && self.carrying_salt.is_none()
            }
            (Task::LoadingSalt, _) => s.barter.crew_pickup.is_none(),
            (Task::ToCollectPaidSalt, _) => false,
            _ => true,
        }
    }

    pub(crate) fn active_land_duty(&self) -> Option<HelperDuty> {
        use HelperDuty as D;
        use Task::*;
        match self.task {
            ToTree | Felling | FromWoodland | ToPlant | Planting | ToStockpile | Unloading => {
                Some(D::Woodland)
            }
            ToLog | Loading if !self.building_delivery => Some(D::Woodland),
            ToFuelStore | LoadingFuel | ToFuelHome | UnloadingFuel => Some(D::Fuel),
            ToFoodStore | LoadingFood | ToHome | UnloadingFood => Some(D::Food),
            ToFarmGateway | LoadingSeeds | ToSeedStore | PreparingSeeds | ToField | Sowing
            | Reaping | LoadingGrain | DeliveringGrain | StoringGrain | FromField => Some(D::Field),
            t if t.tending_sheep() => Some(D::Sheep),
            _ => None,
        }
    }
    fn choose_task(&mut self, settlement: &mut Settlement, other_duty: Option<HelperDuty>) -> bool {
        if settlement.coastal_owner == Some(self.id) {
            settlement.coastal_owner = None;
        }
        if settlement.expansion.smithy_active(self.id) {
            return false;
        }
        if settlement.expansion.founding_smithy_ready(self, settlement) {
            settlement.expansion.claim_founding_smithy(self);
            return false;
        }
        if self.id == 3 && self.home_id == 2 {
            return self.choose_new_home(settlement);
        }
        let assigned = settlement.helper_duty;
        if self.role == WorkerRole::Coastal {
            // Complete prior trips before switching. Paid salt is already
            // committed by the shore exchange and must not be stranded.
            if assigned != HelperDuty::Coastal {
                if self.choose_paid_salt_pickup(settlement) {
                    return true;
                }
                if other_duty == Some(assigned) {
                    return false;
                }
                return match assigned {
                    HelperDuty::Woodland => self.choose_woodland_task(settlement),
                    HelperDuty::Sheep => self.choose_sheep_task(settlement),
                    HelperDuty::Food => {
                        self.choose_home_food(settlement) || self.choose_coastal_supply(settlement)
                    }
                    HelperDuty::Fuel => self.choose_home_fuel(settlement),
                    HelperDuty::Field => self.choose_field_task(settlement),
                    HelperDuty::Coastal => unreachable!(),
                };
            }
            if self.choose_paid_salt_pickup(settlement)
                || self.choose_coastal_supply(settlement)
                || self.choose_salting(settlement)
                || self.choose_shipment(settlement)
                || self.choose_fishing(settlement)
            {
                return true;
            }
            if self.position.distance_squared(COASTAL_REST) > 0.0001 {
                self.start(Task::ToCrewRest);
                return true;
            }
            return false;
        }
        let allowed = |d: HelperDuty| assigned != d && other_duty != Some(d);
        if self.id == 1
            && settlement.forestry.priority == crate::forestry::TimberPriority::Building
            && (self.choose_new_build(settlement) || self.choose_rack(settlement))
        {
            return true;
        }
        if allowed(HelperDuty::Fuel) && self.choose_home_fuel(settlement) {
            return true;
        }
        if allowed(HelperDuty::Field)
            && let Some(grain) = settlement.wanted_seed_sack()
        {
            self.target = grain;
            self.start(Task::ToSeedStore);
            return true;
        }
        if allowed(HelperDuty::Food) && self.choose_home_food(settlement) {
            return true;
        }
        if self.choose_coastal_supply(settlement)
            || self.choose_salting(settlement)
            || self.choose_shipment(settlement)
        {
            return true;
        }
        if self.choose_new_build(settlement) || self.choose_booth_support(settlement) {
            return true;
        }
        if let Some(wool) = settlement.barter.wool_candidate(&settlement.flock.wool) {
            self.target = wool;
            self.start(Task::ToTradeStore);
            return true;
        }
        if self.choose_rack(settlement) {
            return true;
        }
        // A stopped woodland order must not turn every loose log into more
        // prerequisite work. The currently carried log is handled before Idle.
        if allowed(HelperDuty::Woodland)
            && settlement.forestry.woodland.order == crate::woodland::Order::Off
            && settlement.flock.shearing_pending()
            && settlement
                .logs
                .iter()
                .enumerate()
                .any(|(i, log)| *log == LogLocation::Ground && settlement.woodland_log(i))
        {
            if allowed(HelperDuty::Sheep) && self.choose_sheep_task(settlement) {
                return true;
            }
        }
        if allowed(HelperDuty::Woodland) && self.choose_woodland_task(settlement) {
            return true;
        }
        if allowed(HelperDuty::Field) && self.choose_explicit_field(settlement) {
            return true;
        }
        (allowed(HelperDuty::Sheep) && self.choose_sheep_task(settlement))
            || self.choose_fishing(settlement)
            || (allowed(HelperDuty::Field) && self.choose_household_field(settlement))
    }
    fn choose_home_fuel(&mut self, settlement: &Settlement) -> bool {
        if settlement.household.hearth.ordered
            && settlement.timber_for_fuel()
            && self.home_id == settlement.household.id
            && settlement.count(LogLocation::Home(self.home_id))
                < settlement.first_home_fuel_limit()
            && let Some(log) = settlement
                .logs
                .iter()
                .position(|&l| l == LogLocation::Stored)
        {
            self.target = log;
            self.start(Task::ToFuelStore);
            return true;
        }
        false
    }
    fn choose_home_food(&mut self, settlement: &Settlement) -> bool {
        if settlement.needs_pantry_delivery(&settlement.household)
            && settlement.first_home_food_room()
            && self.home_id == settlement.household.id
            && let Some(grain) = settlement
                .farm
                .grain
                .iter()
                .enumerate()
                .find_map(|(i, &g)| {
                    (g == GrainLocation::Stored && settlement.wanted_seed_sack() != Some(i))
                        .then_some(i)
                })
        {
            self.target = grain;
            self.start(Task::ToFoodStore);
            return true;
        }
        false
    }
    fn choose_woodland_task(&mut self, settlement: &mut Settlement) -> bool {
        for (log, &location) in settlement.logs.iter().enumerate() {
            if location != LogLocation::Ground || settlement.expansion.forester_claims(log) {
                continue;
            }
            let route = if settlement.woodland_log(log) {
                let goal = settlement.woodland_approach(log);
                let Some(route) = crate::woodland::Route::plan(self.position, goal) else {
                    continue;
                };
                Some(route)
            } else {
                None
            };
            self.target = log;
            self.building_delivery = false;
            self.start(Task::ToLog);
            self.woodland_route = route;
            return true;
        }
        if let Some(tree) = settlement.forestry.plots.iter().position(|p| p.ordered) {
            self.target = tree;
            self.start(Task::ToPlant);
            return true;
        }
        if let Some(tree) = settlement.trees.iter().position(|t| t.ordered && !t.felled) {
            self.target = tree;
            self.start(Task::ToTree);
            return true;
        }
        if settlement.forestry.woodland.order == crate::woodland::Order::Gather {
            if settlement.timber_space() < LOGS_PER_TREE || !settlement.harvest_room() {
                settlement.forestry.woodland.order = crate::woodland::Order::Full;
                settlement.forestry.woodland.worked.clear();
            } else if let Some((tree, route)) = settlement.forestry.woodland.nearest(self.position)
            {
                settlement.forestry.woodland.target = Some(tree);
                self.target = tree;
                self.start(Task::ToTree);
                self.woodland_route = Some(route);
                return true;
            } else {
                settlement.forestry.woodland.order = crate::woodland::Order::NoRoute;
                settlement.forestry.woodland.worked.clear();
            }
        }
        false
    }
    fn choose_field_task(&mut self, settlement: &mut Settlement) -> bool {
        if let Some(grain) = settlement.wanted_seed_sack() {
            self.target = grain;
            self.start(Task::ToSeedStore);
            return true;
        }
        self.choose_explicit_field(settlement) || self.choose_household_field(settlement)
    }
    fn choose_explicit_field(&mut self, settlement: &Settlement) -> bool {
        let farm = &settlement.farm;
        if let Some(grain) = farm.grain.iter().position(|&g| g == GrainLocation::Ground) {
            self.target = grain;
            self.farm_job = FarmJob::Haul;
        } else if farm.phase == CropPhase::SowOrdered
            && farm.seeds == SeedLocation::Stored
            && settlement.calendar.can_sow()
        {
            self.farm_job = FarmJob::Sow;
        } else if farm.phase == CropPhase::Ripe && farm.harvest_ordered {
            self.farm_job = FarmJob::Reap;
        } else {
            return false;
        }
        self.start(Task::ToFarmGateway);
        true
    }
    fn choose_household_field(&mut self, s: &mut Settlement) -> bool {
        if !s.household_routine {
            return false;
        }
        if s.farm.request_reap() {
            self.farm_job = FarmJob::Reap;
        } else if s.calendar.can_sow() && s.farm.request_sow() {
            self.farm_job = FarmJob::Sow;
        } else {
            return false;
        }
        self.start(Task::ToFarmGateway);
        true
    }

    fn choose_rack(&mut self, s: &Settlement) -> bool {
        if !s.construction.ordered || s.construction.complete {
            return false;
        }
        if s.installed() == BUILD_COST {
            self.start(Task::ToSite);
            return true;
        }
        if s.timber_for_build()
            && let Some(log) = s.logs.iter().position(|&l| l == LogLocation::Stored)
        {
            self.target = log;
            self.building_delivery = true;
            self.start(Task::ToLog);
            return true;
        }
        false
    }
    fn choose_sheep_task(&mut self, settlement: &mut Settlement) -> bool {
        if let Some(wool) = settlement
            .flock
            .wool
            .iter()
            .position(|&w| w == WoolLocation::Ground)
        {
            self.target = wool;
            self.sheep_hauling = true;
        } else if let Some(sheep) = settlement
            .flock
            .sheep
            .iter()
            .position(|s| s.ordered && !s.shorn)
        {
            self.target = sheep;
            self.sheep_hauling = false;
        } else {
            return false;
        }
        self.start(Task::ToPastureGateway);
        true
    }
    // Pure single-worker harness; the runtime advances the environment once per world tick.
    #[cfg(test)]
    pub fn advance(&mut self, mut seconds: f32, settlement: &mut Settlement) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        while seconds > 0.0 {
            if self.task == Task::Idle
                && !self.choose_task(settlement, None)
                && settlement.farm.phase != CropPhase::SowOrdered
            {
                settlement.advance_environment(seconds as f64);
                return;
            }
            let step = seconds.min(1.0 / 64.0);
            settlement.advance_environment(step as f64);
            self.advance_work(step, settlement);
            seconds -= step;
        }
    }
    #[cfg(test)]
    fn advance_work(&mut self, seconds: f32, settlement: &mut Settlement) {
        self.advance_with_peer(seconds, settlement, None);
    }
    fn advance_with_peer(
        &mut self,
        seconds: f32,
        settlement: &mut Settlement,
        other_duty: Option<HelperDuty>,
    ) {
        let previous = self.position;
        self.advance_work_inner(seconds, settlement, other_duty);
        let direction = self.position - previous;
        if direction.length_squared() > 0.00000001 {
            self.facing = direction.x.atan2(direction.y);
        }
    }
    fn advance_work_inner(
        &mut self,
        mut seconds: f32,
        settlement: &mut Settlement,
        other_duty: Option<HelperDuty>,
    ) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        while seconds > 0.0 {
            if matches!(self.task, Task::ToTree | Task::Felling)
                && self.target >= crate::woodland::FIRST_TREE
                && settlement.forestry.woodland.order != crate::woodland::Order::Gather
            {
                settlement.forestry.woodland.target = None;
                if let Some(route) = crate::woodland::Route::plan(self.position, STOCKPILE) {
                    self.target = 0;
                    self.start(Task::FromWoodland);
                    self.woodland_route = Some(route);
                } else {
                    self.start(Task::Idle);
                }
            }
            match self.task {
                Task::NewHome(job, phase) => {
                    self.advance_new_home(&mut seconds, settlement, job, phase)
                }
                Task::Coastal(task) => self.advance_coastal(&mut seconds, settlement, task),
                Task::BoothSupport(phase) => {
                    self.advance_booth_support(&mut seconds, settlement, phase)
                }
                Task::Idle => {
                    if !self.choose_task(settlement, other_duty) {
                        break;
                    }
                }
                Task::ToCrewRest
                | Task::ToTree
                | Task::FromWoodland
                | Task::ToPlant
                | Task::ToLog
                | Task::ToStockpile
                | Task::ToSite
                | Task::ToFarmGateway
                | Task::ToField
                | Task::DeliveringGrain
                | Task::FromField
                | Task::ToPastureGateway
                | Task::ToPastureEdge
                | Task::ToPasture
                | Task::ToSheep
                | Task::ToWool
                | Task::FromPasture
                | Task::FromPastureEdge
                | Task::DeliveringWool
                | Task::ToTradeStore
                | Task::ToTrader
                | Task::ToCollectPaidSalt
                | Task::FromTrader
                | Task::ToFuelStore
                | Task::ToFuelHome
                | Task::ToSeedStore
                | Task::ToFoodStore
                | Task::ToHome
                | Task::FromHome => {
                    let goal = if let Some(goal) =
                        self.woodland_route.as_ref().and_then(|r| r.next())
                    {
                        goal
                    } else {
                        match self.task {
                            Task::ToCrewRest => COASTAL_REST,
                            Task::ToTradeStore | Task::FromTrader => STOCKPILE,
                            Task::ToTrader | Task::ToCollectPaidSalt => TRADE_WORK,
                            Task::ToSeedStore | Task::ToFoodStore | Task::FromHome => STOCKPILE,
                            Task::ToFuelStore => STOCKPILE,
                            Task::ToHome | Task::ToFuelHome => HOME_DELIVERY,
                            Task::ToPastureGateway | Task::DeliveringWool => STOCKPILE,
                            Task::ToPastureEdge | Task::FromPastureEdge => FIELD_WORK,
                            Task::ToPasture | Task::FromPasture => PASTURE_GATE,
                            Task::ToSheep => {
                                settlement.flock.sheep[self.target].position + Vec2::new(0.0, 0.75)
                            }
                            Task::ToWool => settlement.flock.ground[self.target],
                            Task::ToTree | Task::ToPlant => {
                                TREE_POSITIONS[self.target] + Vec2::new(0.65, 0.45)
                            }
                            Task::ToLog if self.building_delivery => STOCKPILE,
                            Task::ToLog => settlement.log_ground_position(self.target),
                            Task::ToStockpile
                            | Task::ToFarmGateway
                            | Task::DeliveringGrain
                            | Task::FromField => STOCKPILE,
                            Task::ToField if matches!(self.farm_job, FarmJob::Haul) => {
                                grain_position(self.target)
                            }
                            Task::ToField => FIELD_WORK,
                            _ => BUILD_WORK,
                        }
                    };
                    let delta = goal - self.position;
                    let travel = delta.length() / SPEED;
                    if seconds < travel {
                        self.position += delta.normalize_or_zero() * SPEED * seconds;
                        break;
                    }
                    self.position = goal;
                    seconds -= travel;
                    if let Some(route) = &mut self.woodland_route {
                        route.arrive();
                        if route.next().is_some() {
                            continue;
                        }
                    }
                    self.start(match self.task {
                        Task::ToCrewRest | Task::FromWoodland => Task::Idle,
                        Task::ToTradeStore => Task::LoadingTradeWool,
                        Task::ToTrader => Task::HandingTradeWool,
                        Task::ToCollectPaidSalt => Task::LoadingSalt,
                        Task::FromTrader if self.carrying_salt.is_some() => Task::StoringSalt,
                        Task::FromTrader => Task::Idle,
                        Task::ToFuelStore => Task::LoadingFuel,
                        Task::ToFuelHome => Task::UnloadingFuel,
                        Task::ToSeedStore => Task::PreparingSeeds,
                        Task::ToFoodStore => Task::LoadingFood,
                        Task::ToHome => Task::UnloadingFood,
                        Task::FromHome => Task::Idle,
                        Task::ToPastureGateway => Task::ToPastureEdge,
                        Task::ToPastureEdge => Task::ToPasture,
                        Task::ToPasture if self.sheep_hauling => Task::ToWool,
                        Task::ToPasture => Task::ToSheep,
                        Task::ToSheep => Task::Shearing,
                        Task::ToWool => Task::LoadingWool,
                        Task::FromPasture => Task::FromPastureEdge,
                        Task::FromPastureEdge => Task::DeliveringWool,
                        Task::DeliveringWool => Task::StoringWool,
                        Task::ToFarmGateway if matches!(self.farm_job, FarmJob::Sow) => {
                            Task::LoadingSeeds
                        }
                        Task::ToFarmGateway => Task::ToField,
                        Task::ToField => match self.farm_job {
                            FarmJob::Sow => Task::Sowing,
                            FarmJob::Reap => Task::Reaping,
                            FarmJob::Haul => Task::LoadingGrain,
                        },
                        Task::DeliveringGrain => Task::StoringGrain,
                        Task::FromField => Task::Idle,
                        Task::ToTree => Task::Felling,
                        Task::ToPlant => Task::Planting,
                        Task::ToLog => Task::Loading,
                        Task::ToStockpile => Task::Unloading,
                        _ if self.carrying.is_some() => Task::Installing,
                        _ => Task::Assembling,
                    });
                }
                _ => {
                    let duration = match self.task {
                        Task::Felling if settlement.expansion.has_toolkit(self.id) => {
                            FELL_SECONDS * 0.75
                        }
                        Task::Felling => FELL_SECONDS,
                        Task::Assembling => BUILD_SECONDS,
                        Task::Planting
                        | Task::PreparingSeeds
                        | Task::Sowing
                        | Task::Reaping
                        | Task::Shearing => 4.0,
                        _ => HANDLING_SECONDS,
                    };
                    let used = seconds.min(duration - self.handling);
                    self.handling += used;
                    seconds -= used;
                    if self.handling < duration {
                        break;
                    }
                    match self.task {
                        Task::LoadingFuel => {
                            if !settlement.timber_for_fuel()
                                || settlement.logs[self.target] != LogLocation::Stored
                                || settlement.count(LogLocation::Home(self.home_id))
                                    >= crate::hearth::FUEL_TARGET
                            {
                                self.start(Task::Idle);
                                continue;
                            }
                            settlement.logs[self.target] = LogLocation::Carried;
                            self.carrying = Some(self.target);
                            self.start(Task::ToFuelHome);
                        }
                        Task::UnloadingFuel => {
                            let log = self.carrying.take().expect("fuel delivery requires a log");
                            settlement.place_log(log, LogLocation::Home(self.home_id));
                            self.start(Task::FromHome);
                        }
                        Task::LoadingTradeWool => {
                            if settlement.barter.wool_candidate(&settlement.flock.wool)
                                != Some(self.target)
                            {
                                self.start(Task::Idle);
                                continue;
                            }
                            settlement.flock.wool[self.target] = WoolLocation::Carried;
                            self.carrying_wool = Some(self.target);
                            self.start(Task::ToTrader);
                        }
                        Task::HandingTradeWool => {
                            let wool = self
                                .carrying_wool
                                .take()
                                .expect("trade delivery requires wool");
                            assert!(
                                settlement
                                    .barter
                                    .deliver_wool(wool, &mut settlement.flock.wool)
                            );
                            if let Some(salt) = settlement.barter.paid_salt() {
                                if self.id == 1
                                    && settlement.coastal_assigned
                                    && settlement.household_routine
                                    && settlement.booth_supported()
                                {
                                    settlement.barter.crew_pickup = Some(salt);
                                    self.start(Task::FromTrader);
                                } else {
                                    self.target = salt;
                                    self.start(Task::LoadingSalt);
                                }
                            } else {
                                self.start(Task::FromTrader);
                            }
                        }
                        Task::LoadingSalt => {
                            assert_eq!(settlement.barter.salt[self.target], SaltLocation::Paid);
                            settlement.barter.salt[self.target] = SaltLocation::Carried;
                            if self.id == 2 {
                                settlement.barter.crew_pickup = None;
                            }
                            self.carrying_salt = Some(self.target);
                            self.start(Task::FromTrader);
                        }
                        Task::StoringSalt => {
                            let salt = self
                                .carrying_salt
                                .take()
                                .expect("salt delivery requires cargo");
                            debug_assert_eq!(settlement.barter.salt[salt], SaltLocation::Carried);
                            settlement.barter.salt[salt] = SaltLocation::Stored;
                            settlement.people.record(
                                self.id,
                                settlement.calendar.date(),
                                crate::people::DeedKind::DeliveredSalt,
                            );
                            self.start(Task::Idle);
                        }
                        Task::PreparingSeeds => {
                            settlement.farm.save_committed_seed(self.target);
                            self.start(Task::Idle);
                        }
                        Task::LoadingFood => {
                            if settlement.farm.grain[self.target] != GrainLocation::Stored
                                || settlement.wanted_seed_sack() == Some(self.target)
                            {
                                self.start(Task::Idle);
                                continue;
                            }
                            settlement.farm.grain[self.target] = GrainLocation::Carried;
                            self.carrying_grain = Some(self.target);
                            self.start(Task::ToHome);
                        }
                        Task::UnloadingFood => {
                            let grain = self
                                .carrying_grain
                                .take()
                                .expect("home delivery requires cargo");
                            settlement.farm.grain[grain] = GrainLocation::Home(self.home_id);
                            self.start(Task::FromHome);
                        }
                        Task::Shearing => {
                            assert!(
                                settlement.flock.clip(self.target),
                                "ordered fleece must be available"
                            );
                            self.target *= WOOL_PER_SHEEP;
                            self.sheep_hauling = true;
                            self.start(Task::ToWool);
                        }
                        Task::LoadingWool => {
                            settlement.flock.wool[self.target] = WoolLocation::Carried;
                            self.carrying_wool = Some(self.target);
                            self.start(Task::FromPasture);
                        }
                        Task::StoringWool => {
                            let wool = self
                                .carrying_wool
                                .take()
                                .expect("wool delivery needs cargo");
                            settlement.flock.wool[wool] = WoolLocation::Stored;
                            self.start(Task::Idle);
                        }
                        Task::LoadingSeeds => {
                            settlement.farm.seeds = SeedLocation::Carried;
                            self.start(Task::ToField);
                        }
                        Task::Sowing => {
                            settlement.farm.seeds = SeedLocation::Sown;
                            settlement.farm.phase = CropPhase::Growing;
                            self.start(Task::FromField);
                        }
                        Task::Reaping => {
                            assert!(settlement.farm.reap(), "reaping cannot replace live grain");
                            self.target = 0;
                            self.farm_job = FarmJob::Haul;
                            self.start(Task::ToField);
                        }
                        Task::LoadingGrain => {
                            settlement.farm.grain[self.target] = GrainLocation::Carried;
                            self.carrying_grain = Some(self.target);
                            self.start(Task::DeliveringGrain);
                        }
                        Task::StoringGrain => {
                            let grain = self
                                .carrying_grain
                                .take()
                                .expect("grain delivery requires cargo");
                            settlement.farm.grain[grain] = GrainLocation::Stored;
                            self.start(Task::Idle);
                        }
                        Task::Planting => {
                            settlement.plant(self.target);
                            self.start(Task::Idle);
                        }
                        Task::Felling => {
                            if self.target < crate::woodland::FIRST_TREE {
                                settlement.fell(self.target);
                            } else {
                                let next_log = settlement.logs.len();
                                settlement.fell_woodland(self.target);
                                if settlement.logs.len() > next_log {
                                    self.target = next_log;
                                    self.building_delivery = false;
                                    self.start(Task::Loading);
                                    continue;
                                }
                            }
                            self.start(Task::Idle);
                        }
                        Task::Loading => {
                            let expected = if self.building_delivery {
                                LogLocation::Stored
                            } else {
                                LogLocation::Ground
                            };
                            if settlement.logs[self.target] != expected
                                || (self.building_delivery && !settlement.timber_for_build())
                            {
                                self.start(Task::Idle);
                                continue;
                            }
                            let route = if !self.building_delivery
                                && settlement.woodland_log(self.target)
                            {
                                let Some(route) =
                                    crate::woodland::Route::plan(self.position, STOCKPILE)
                                else {
                                    self.start(Task::Idle);
                                    break;
                                };
                                Some(route)
                            } else {
                                None
                            };
                            settlement.logs[self.target] = LogLocation::Carried;
                            self.carrying = Some(self.target);
                            self.start(if self.building_delivery {
                                Task::ToSite
                            } else {
                                Task::ToStockpile
                            });
                            self.woodland_route = route;
                        }
                        Task::Unloading | Task::Installing => {
                            let log = self
                                .carrying
                                .take()
                                .expect("delivery requires a carried log");
                            if self.task == Task::Installing {
                                settlement.logs[log] = LogLocation::Installed;
                            } else {
                                settlement.place_log(log, LogLocation::Stored);
                            }
                            self.start(Task::Idle);
                        }
                        Task::Assembling => {
                            settlement.construction.complete = true;
                            self.start(Task::Idle);
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
    }
}
fn spawn_worker(mut commands: Commands, settlement: Res<Settlement>) {
    commands.spawn(Worker::for_home(settlement.household.id));
}
fn invite_helper(mut commands: Commands, mut settlement: ResMut<Settlement>) {
    if settlement.helper_requested && !settlement.coastal_assigned {
        let mut helper = Worker::for_home(settlement.household.id);
        helper.id = 2;
        helper.role = WorkerRole::Coastal;
        helper.position = TRADE_WORK;
        helper.start(Task::FromHome); // Walk the clear shore-to-store approach before taking work.
        settlement.people.register(helper.id);
        commands.spawn(helper);
        settlement.coastal_assigned = true;
    }
}
fn simulate(
    time: Res<Time<Fixed>>,
    mut clock: ResMut<SimulationClock>,
    mut settlement: ResMut<Settlement>,
    mut workers: Query<&mut Worker>,
    session: Res<crate::session::Session>,
) {
    let mut crew: Vec<_> = workers.iter_mut().collect();
    crew.sort_by_key(|w| w.id);
    // Repeat ordinary fixed steps rather than enlarging dt: work, seasons and
    // consumption stay on the same simulation clock. Camera/lighting stay 1x.
    for _ in 0..if session.fast { 4 } else { 1 } {
        clock.0 += time.delta_secs_f64();
        settlement.advance_environment(time.delta_secs_f64());
        for i in 0..crew.len() {
            let other = match crew[i].id {
                1 => crew.iter().find(|w| w.id == 2),
                2 => crew.iter().find(|w| w.id == 1),
                _ => None,
            }
            .and_then(|w| w.active_land_duty());
            crew[i].advance_with_peer(time.delta_secs(), &mut settlement, other);
        }
        let smith = crew
            .iter()
            .position(|w| settlement.expansion.smithy_active(w.id));
        crate::expansion::advance(&mut settlement, time.delta_secs_f64());
        if let Some(i) = smith {
            settlement.expansion.sync_founding_smithy(&mut crew[i]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_household_works_the_field_and_eats_without_orders() {
        let mut s = Settlement::playable();
        let mut worker = Worker::default();
        for _ in 0..(300 * 16) {
            worker.advance(1.0 / 16.0, &mut s);
            if s.household.food_used > 0 && s.farm.harvests >= 2 {
                break;
            }
        }
        assert!(s.household.food_used > 0);
        assert!(s.farm.harvests >= 2);
        assert!(s.farm.seed_batches_saved >= 1);
        assert!(!s.household.supply_ordered);
        assert!(!s.farm.reserve_ordered);
    }

    #[test]
    fn routine_waits_for_sowing_season_and_preserves_a_manual_timber_order() {
        let mut s = Settlement::playable();
        let mut w = Worker::default();
        s.calendar.advance(360.0);
        w.advance(1.0, &mut s);
        assert_eq!(w.task, Task::Idle);
        assert_eq!(s.farm.phase, CropPhase::Fallow);
        s.calendar.advance(120.0);
        assert!(s.request_harvest(0));
        w.advance(1.0, &mut s);
        assert_eq!(w.task, Task::ToTree);
        assert_eq!(s.farm.phase, CropPhase::Fallow);
    }

    #[test]
    fn routine_setting_round_trips_and_old_saves_keep_manual_orders() {
        let mut legacy = Settlement::default();
        legacy.household.request_supply();
        let doc = serde_json::to_value(&legacy).unwrap();
        assert!(doc.get("household_routine").is_none());
        let restored: Settlement = serde_json::from_value(doc).unwrap();
        assert!(!restored.household_routine);
        assert!(restored.household.supply_ordered);
        let fresh: Settlement =
            serde_json::from_value(serde_json::to_value(Settlement::playable()).unwrap()).unwrap();
        assert!(fresh.household_routine);
    }

    #[test]
    fn disabling_routine_finishes_committed_sowing_but_starts_no_reaping() {
        let mut s = Settlement::playable();
        let mut w = Worker::default();
        w.advance(0.25, &mut s);
        assert_eq!(s.farm.phase, CropPhase::SowOrdered);
        s.household_routine = false;
        w.advance(95.0, &mut s);
        assert_eq!(s.farm.phase, CropPhase::Ripe);
        assert_eq!(w.task, Task::Idle);
    }

    #[test]
    fn actual_completions_credit_the_worker_once_and_never_credit_orders() {
        use crate::people::DeedKind::{DeliveredSalt, FinishedSecondFarmstead};
        let mut s = Settlement::default();
        let mut worker = Worker::default();
        s.people.register(2);
        s.order_homestead();
        s.barter.request();
        s.flock.request_shear();
        s.request_harvest(0);
        assert!(s.people.get(1).unwrap().deeds.is_empty());
        // Drive the same completed jobs and transitions as the runtime.
        for _ in 0..1100 {
            worker.advance(0.5, &mut s);
            assert_eq!(
                s.people
                    .get(1)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeliveredSalt)
                    .count(),
                s.barter.count(SaltLocation::Stored)
            );
            assert_eq!(
                s.people
                    .get(1)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == FinishedSecondFarmstead)
                    .count(),
                usize::from(s.homestead.complete)
            );
        }
        let deeds = &s.people.get(1).unwrap().deeds;
        assert_eq!(deeds.len(), 3); // One finished house and two physically delivered pouches.
        assert!(s.people.valid_history(s.calendar.date()));
        assert!(s.people.get(2).unwrap().deeds.is_empty());
        let before = deeds.clone();
        s.order_homestead(); // Invitation is not construction.
        worker.advance(60., &mut s);
        assert_eq!(s.people.get(1).unwrap().deeds, before);
    }

    fn assert_balance(s: &Settlement, w: &Worker) {
        assert_eq!(
            s.count(LogLocation::Carried),
            usize::from(w.carrying.is_some())
        );
        for (i, t) in s.trees.iter().enumerate() {
            let logs = &s.logs[i * LOGS_PER_TREE..(i + 1) * LOGS_PER_TREE];
            assert_eq!(
                logs.iter().filter(|&&l| l == LogLocation::InTree).count(),
                if t.felled { 0 } else { LOGS_PER_TREE }
            );
        }
        assert_eq!(
            [
                LogLocation::InTree,
                LogLocation::Ground,
                LogLocation::Carried,
                LogLocation::Stored,
                LogLocation::Installed
            ]
            .iter()
            .map(|&l| s.count(l))
            .sum::<usize>(),
            TOTAL_LOGS
        );
        assert!(s.installed() <= BUILD_COST);
        assert!(crate::world::walkable(w.position));
    }
    fn two_tick(s: &mut Settlement, a: &mut Worker, b: &mut Worker, dt: f32) {
        s.advance_environment(dt as f64);
        a.advance_with_peer(dt, s, b.active_land_duty());
        b.advance_with_peer(dt, s, a.active_land_duty());
        assert_eq!(
            s.fishery.count(FishLocation::CarriedRaw)
                + s.fishery.count(FishLocation::CarriedPreserved),
            usize::from(a.carrying_fish.is_some()) + usize::from(b.carrying_fish.is_some())
        );
        assert_eq!(
            s.barter.count(SaltLocation::Carried),
            usize::from(a.carrying_salt.is_some()) + usize::from(b.carrying_salt.is_some())
        );
        assert!(!(matches!(a.task, Task::Coastal(_)) && matches!(b.task, Task::Coastal(_))));
        for w in [&*a, &*b] {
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
    }
    #[test]
    fn two_households_racing_for_one_salted_fish_cannot_duplicate_or_panic() {
        use crate::homestead::{Job, Phase};
        for settler_first in [true, false] {
            let mut s = Settlement::default();
            s.fishery.fish[0] = FishLocation::PreservedStored;
            let mut coast = Worker {
                id: 2,
                role: WorkerRole::Coastal,
                task: Task::Coastal(CoastalTask::LoadingMeal),
                ..default()
            };
            let mut settler = Worker {
                id: 3,
                home_id: 2,
                task: Task::NewHome(Job::Fish, Phase::Load),
                ..default()
            };
            if settler_first {
                settler.advance_work(HANDLING_SECONDS, &mut s);
                coast.advance_work(HANDLING_SECONDS, &mut s);
            } else {
                coast.advance_work(HANDLING_SECONDS, &mut s);
                settler.advance_work(HANDLING_SECONDS, &mut s);
            }
            assert_eq!(
                usize::from(coast.carrying_fish.is_some())
                    + usize::from(settler.carrying_fish.is_some()),
                1
            );
            assert_eq!(s.fishery.count(FishLocation::CarriedPreserved), 1);
        }
    }
    #[test]
    fn inviting_a_resident_does_not_double_world_household_or_winter_clocks() {
        use bevy::time::TimeUpdateStrategy;
        fn app(invite: bool) -> App {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(TimeUpdateStrategy::ManualDuration(
                    std::time::Duration::from_millis(250),
                ))
                .add_plugins(SimulationPlugin);
            {
                let mut s = app.world_mut().resource_mut::<Settlement>();
                s.helper_requested = invite;
                s.farm.grain.fill(GrainLocation::Home(1));
                s.logs.fill(LogLocation::Home(1));
            }
            app
        }
        let mut single = app(false);
        let mut crew = app(true);
        for _ in 0..2001 {
            single.update();
            crew.update();
        }
        assert_eq!(
            single.world().resource::<SimulationClock>().0,
            crew.world().resource::<SimulationClock>().0
        );
        let a = single.world().resource::<Settlement>();
        let b = crew.world().resource::<Settlement>();
        assert_eq!(a.calendar.year, b.calendar.year);
        assert_eq!(a.calendar.remaining(), b.calendar.remaining());
        assert_eq!(a.household.food_used, b.household.food_used);
        assert_eq!(a.household.missed_rations, b.household.missed_rations);
        assert_eq!(a.household.hearth.burned, b.household.hearth.burned);
        assert_eq!(b.household.hearth.burned, 3);
        assert_eq!(a.logs, b.logs);
        assert_eq!(a.farm.grain, b.farm.grain);
        assert_eq!(
            crew.world_mut()
                .query::<&Worker>()
                .iter(crew.world())
                .count(),
            2
        );
        assert!(
            !crew
                .world_mut()
                .resource_mut::<Settlement>()
                .request_helper()
        );
        for _ in 0..10 {
            crew.update();
        }
        assert_eq!(
            crew.world_mut()
                .query::<&Worker>()
                .iter(crew.world())
                .count(),
            2
        );
    }
    #[test]
    fn supported_booth_hands_one_paid_pouch_to_the_existing_coastal_worker() {
        let mut s = Settlement::default();
        s.logs[0] = LogLocation::BoothShelf;
        s.coastal_assigned = true;
        s.household_routine = true;
        s.people.register(2);
        s.barter.request();
        s.flock.wool = [
            WoolLocation::Trader,
            WoolLocation::Carried,
            WoolLocation::Fleece,
            WoolLocation::Fleece,
        ];
        let mut founder = Worker {
            position: TRADE_WORK,
            task: Task::HandingTradeWool,
            carrying_wool: Some(1),
            ..default()
        };
        let mut helper = Worker {
            id: 2,
            role: WorkerRole::Coastal,
            ..default()
        };
        founder.advance(1., &mut s);
        assert_eq!(s.barter.crew_pickup, Some(0));
        assert_eq!(s.barter.salt[0], SaltLocation::Paid);
        assert_eq!(founder.carrying_salt, None);
        assert!(s.people.get(2).unwrap().deeds.is_empty());
        s.household_routine = false; // already-paid cargo is not abandoned.
        helper.advance(0.125, &mut s);
        assert_eq!(helper.task, Task::ToCollectPaidSalt);
        assert!(helper.valid_pickup(&s));
        let state = serde_json::to_string(&(s, founder, helper)).unwrap();
        let (mut s, mut founder, mut helper): (Settlement, Worker, Worker) =
            serde_json::from_str(&state).unwrap();
        for _ in 0..200 {
            founder.advance(0.125, &mut s);
            helper.advance(0.125, &mut s);
            assert!(helper.valid_pickup(&s));
            if s.barter.salt[0] == SaltLocation::Stored {
                break;
            }
        }
        assert_eq!(s.barter.salt, [SaltLocation::Stored, SaltLocation::Offered]);
        assert_eq!(s.barter.crew_pickup, None);
        assert!(s.people.get(1).unwrap().deeds.is_empty());
        let deeds = &s.people.get(2).unwrap().deeds;
        assert_eq!(deeds.len(), 1);
        assert_eq!(deeds[0].kind, crate::people::DeedKind::DeliveredSalt);
    }

    #[test]
    fn coastal_handoff_finishes_existing_catch_ingredients_processing_and_meal_transport() {
        for handoff in [
            CoastalTask::FishingAfloat,
            CoastalTask::ToTableWithRaw,
            CoastalTask::Salting,
            CoastalTask::ToFishHome,
        ] {
            let mut s = Settlement::default();
            let mut a = Worker::default();
            s.fishery.request_fishing();
            s.fishery.request_salting();
            s.household.request_supply();
            s.barter.salt.fill(SaltLocation::Stored);
            for _ in 0..5000 {
                a.advance(0.1, &mut s);
                if a.task == Task::Coastal(handoff) {
                    break;
                }
            }
            assert_eq!(a.task, Task::Coastal(handoff));
            assert_eq!(s.coastal_owner, Some(1));
            s.coastal_assigned = true;
            let mut b = Worker {
                id: 2,
                role: WorkerRole::Coastal,
                ..Worker::default()
            };
            let mut helper_worked = false;
            for _ in 0..6000 {
                let primary_still_owns = s.coastal_owner == Some(1);
                two_tick(&mut s, &mut a, &mut b, 0.1);
                if primary_still_owns && s.coastal_owner == Some(1) {
                    assert!(!matches!(b.task, Task::Coastal(_)));
                }
                helper_worked |= matches!(b.task, Task::Coastal(_));
                if s.coastal_owner == Some(2) {
                    assert!(!matches!(a.task, Task::Coastal(_)));
                }
            }
            assert!(helper_worked);
            assert_eq!(s.household.fish_used, 4);
            assert_eq!(s.fishery.batches, 2);
            assert_eq!(s.barter.count(SaltLocation::Consumed), 2);
            assert_eq!(a.task, Task::Idle);
            assert_eq!(b.task, Task::Idle);
            assert_eq!(b.position, COASTAL_REST);
            assert_eq!(s.coastal_owner, None);
        }
    }
    #[test]
    fn helper_is_once_only_and_takes_only_coastal_jobs() {
        let mut s = Settlement::default();
        assert!(s.request_helper());
        assert!(!s.request_helper());
        s.coastal_assigned = true;
        s.request_harvest(0);
        s.farm.request_sow();
        s.flock.request_shear();
        s.household.hearth.request();
        let mut a = Worker::default();
        let mut b = Worker {
            id: 2,
            role: WorkerRole::Coastal,
            ..Worker::default()
        };
        for _ in 0..1000 {
            two_tick(&mut s, &mut a, &mut b, 0.1);
        }
        assert_eq!(b.task, Task::Idle);
        assert_eq!(b.position, COASTAL_REST);
        assert!(!b.carrying.is_some() && !b.carrying_grain.is_some() && !b.carrying_wool.is_some());
        assert!(s.trees[0].felled);
        assert!(s.farm.phase != CropPhase::Fallow);
    }
    #[test]
    fn orders_are_required_and_repeated_orders_do_not_duplicate_material() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        w.advance(100.0, &mut s);
        assert_eq!(w.task, Task::Idle);
        assert_eq!(s.count(LogLocation::InTree), TOTAL_LOGS);
        assert!(!s.request_harvest(99));
        assert!(s.request_harvest(0));
        assert!(!s.request_harvest(0));
        w.advance(100.0, &mut s);
        assert_eq!(s.stored(), LOGS_PER_TREE);
        assert!(!s.request_harvest(0));
        assert_balance(&s, &w);
    }
    #[test]
    fn construction_waits_for_real_material_and_consumes_it_only_once() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        assert!(s.request_build());
        assert!(!s.request_build());
        w.advance(100.0, &mut s);
        assert!(!s.construction.complete);
        assert_eq!(s.installed(), 0);
        s.request_harvest(0);
        let mut carried_ground = false;
        let mut carried_stored = false;
        let mut assembling = false;
        for _ in 0..1600 {
            w.advance(0.1, &mut s);
            assert_balance(&s, &w);
            carried_ground |= w.task == Task::ToStockpile && w.carrying.is_some();
            carried_stored |= w.task == Task::ToSite && w.carrying.is_some();
            if w.task == Task::Assembling {
                assembling = true;
                assert!(!s.construction.complete);
                assert_eq!(s.installed(), BUILD_COST);
            }
        }
        assert!(carried_ground && carried_stored && assembling);
        assert!(s.construction.complete);
        assert_eq!(s.stored(), 0);
        assert_eq!(s.installed(), BUILD_COST);
        assert!(!s.request_build());
        w.advance(100.0, &mut s);
        assert_balance(&s, &w);
    }
    #[test]
    fn all_three_orders_preserve_material_and_stay_on_traversable_routes() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        for i in 0..TREE_POSITIONS.len() {
            s.request_harvest(i);
        }
        s.request_build();
        for _ in 0..2400 {
            w.advance(0.1, &mut s);
            assert_balance(&s, &w);
        }
        assert_eq!(s.stored(), TOTAL_LOGS - BUILD_COST);
        assert!(s.construction.complete);
    }
    #[test]
    fn frame_partition_and_camera_changes_do_not_reset_tasks_or_entities() {
        let mut a = Settlement::default();
        a.request_harvest(0);
        a.request_build();
        let mut wa = Worker::default();
        let mut b = Settlement::default();
        b.request_harvest(0);
        b.request_build();
        let mut wb = Worker::default();
        wa.advance(21.0, &mut a);
        for _ in 0..210 {
            wb.advance(0.1, &mut b);
        }
        assert_eq!(a.logs, b.logs);
        assert_eq!(wa.task, wb.task);
        assert!(wa.position.distance(wb.position) < 0.001);
        use crate::camera::CameraRig;
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .init_resource::<CameraRig>()
            .add_plugins(SimulationPlugin);
        app.update();
        let id = app
            .world_mut()
            .query_filtered::<Entity, With<Worker>>()
            .single(app.world())
            .unwrap();
        {
            let mut s = app.world_mut().resource_mut::<Settlement>();
            s.request_harvest(0);
            s.request_build();
        }
        for frame in 0..900 {
            if frame % 7 == 0 {
                app.world_mut().resource_mut::<CameraRig>().toggle();
            }
            app.update();
            assert!(app.world().get::<Worker>(id).is_some());
        }
        assert!(app.world().resource::<Settlement>().construction.complete);
        assert!(app.world().resource::<SimulationClock>().0 > 80.0);
    }
}
