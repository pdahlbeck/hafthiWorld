//! Occasional visitors ask for independent farmsteads and build them with real shared timber.
pub(crate) mod fields;
mod foresters;
pub(crate) mod herds;
mod hunters;
pub(crate) mod journey;
pub(crate) mod pastures;
pub(crate) mod poultry;
pub(crate) mod salting;
mod skiffs;
mod skills;
mod smithy;
mod supplies;
pub(crate) mod textiles;
pub(crate) mod visit;
pub(crate) mod water;
pub(crate) mod workshops;
pub(crate) use smithy::install as install_smithy;
pub(crate) use supplies::SupplyOrder;

pub(crate) use skills::Skill;

use supplies::Supplies;
pub(crate) use supplies::{Cargo, advance_needs, cargo, carrier, is_carrying, valid_supplies};
pub use supplies::{fuel_position, pantry_position, stores};

use crate::{
    homestead::{DOOR, TIMBER_COST},
    settlers::{FamilyYard, Pose},
    simulation::{LogLocation, STOCKPILE, Settlement},
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

// Keep earlier slots stable: site index defines the permanent household ID.
pub const SITES: [Vec2; 8] = [
    Vec2::new(-16.5, -0.5),
    Vec2::new(-21.0, -4.5),
    Vec2::new(-26.6, -8.0),
    // The eastern meadow is outside the original workshop search area.
    Vec2::new(13.9, -4.7),
    Vec2::new(25.8, -7.0),
    Vec2::new(30.8, -2.7),
    Vec2::new(36.8, -8.8),
    Vec2::new(42.0, -5.7),
];
const WAIT: [f64; SITES.len()] = [42., 118., 171., 78., 93., 110., 123., 137.];
const ASSEMBLY: f64 = 10.;
const SPEED: f32 = 1.15;
pub const VISITOR_STOP: Vec2 = Vec2::new(-10.2, 2.8);
const ENTRY: Vec2 = Vec2::new(-14.1, 4.25);
pub const IDS: [[u32; 3]; SITES.len()] = [
    [9, 10, 11],
    [12, 13, 14],
    [17, 18, 19],
    [29, 30, 31],
    [32, 33, 34],
    [35, 36, 37],
    [38, 39, 40],
    [41, 42, 43],
];
pub const NAMES: [[&str; 3]; SITES.len()] = [
    ["Asgaut", "Inga", "Tove"],
    ["Hallvard", "Alva", "Gorm"],
    ["Botulf", "Astrid", "Ulf"],
    ["Björn", "Signe", "Tora"],
    ["Arne", "Gunhild", "Styr"],
    ["Kettil", "Ingrid", "Asa"],
    ["Vigmund", "Gudrun", "Ivar"],
    ["Ragnfast", "Sif", "Freydis"],
];

pub fn id_for(slot: usize) -> u32 {
    3 + slot as u32
}
pub fn slot_for(home: u32) -> Option<usize> {
    let slot = home.checked_sub(id_for(0))? as usize;
    (slot < SITES.len()).then_some(slot)
}
pub fn door(slot: usize) -> Vec2 {
    SITES[slot] + Vec2::new(0., 2.7)
}
const ALTERNATE_IDS: [[u32; 3]; SITES.len()] = [
    [20, 21, 22],
    [23, 24, 25],
    [26, 27, 28],
    [44, 45, 46],
    [47, 48, 49],
    [50, 51, 52],
    [53, 54, 55],
    [56, 57, 58],
];
const ALTERNATE_NAMES: [[&str; 3]; SITES.len()] = [
    ["Sten", "Sigrid", "Åke"],
    ["Tore", "Yrsa", "Gunn"],
    ["Einar", "Runa", "Kåre"],
    ["Tjälve", "Borghild", "Vera"],
    ["Knut", "Alda", "Harald"],
    ["Gisle", "Frida", "Helga"],
    ["Ulfar", "Ragna", "Birk"],
    ["Sigfast", "Tyra", "Disa"],
];
const REPLACEMENT_WAIT: f64 = 36.;

pub(crate) fn alternate_resident_ids() -> impl Iterator<Item = u32> {
    ALTERNATE_IDS.into_iter().flatten()
}

pub(crate) fn candidate(slot: usize, alternate: bool) -> ([u32; 3], [&'static str; 3]) {
    if alternate {
        (ALTERNATE_IDS[slot], ALTERNATE_NAMES[slot])
    } else {
        (IDS[slot], NAMES[slot])
    }
}

pub(crate) fn kin_group(id: u32) -> Option<([u32; 3], usize)> {
    let (slot, offset) = member(id)?;
    let group = if IDS[slot][offset] == id {
        IDS[slot]
    } else {
        ALTERNATE_IDS[slot]
    };
    Some((group, offset))
}

pub fn member(id: u32) -> Option<(usize, usize)> {
    IDS.iter()
        .chain(&ALTERNATE_IDS)
        .enumerate()
        .find_map(|(i, members)| {
            members
                .iter()
                .position(|&v| v == id)
                .map(|offset| (i % SITES.len(), offset))
        })
}

fn no_declines(value: &u16) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Expansion {
    pub families: Vec<Family>,
    wait: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skill_seed: Option<u64>,
    #[serde(default, skip_serializing_if = "no_declines")]
    declined: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    salter: Option<salting::Salter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    named_salting: Option<salting::NamedOrder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    workshops: Vec<workshops::Workshop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preparation: Option<textiles::Preparation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    skiffs: Vec<skiffs::Skiff>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hunters: Vec<hunters::Hunter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    foresters: Vec<foresters::Forester>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smithy: Option<smithy::Smithy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    local_poultry: Vec<poultry::LocalPoultry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pastures: Vec<pastures::Pasture>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    water: Vec<water::WaterHome>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    herds: Vec<herds::Herd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) journey: Option<journey::Journey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) visit: Option<visit::Visit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) visits: Vec<visit::VisitRecord>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Family {
    pub phase: Phase,
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    pub facing: f32,
    route: Option<Route>,
    pub cargo: Option<usize>,
    pub reached_site: bool,
    elapsed: f64,
    pub yard: FamilyYard,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplies: Option<Supplies>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<fields::LocalField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skills: Option<[Skill; 2]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Approaching,
    Asking,
    Departing,
    ToSite,
    ToStore,
    CarryingWood,
    Assembling,
    Settled,
}
impl Phase {
    pub fn visiting(self) -> bool {
        matches!(self, Self::Asking | Self::Approaching | Self::Departing)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Approaching => "Arriving from the shore path",
            Self::Asking => "Waiting for permission to settle (G)",
            Self::Departing => "Leaving along the shore path",
            Self::ToSite => "Walking to the new farmstead",
            Self::ToStore => "Walking to fetch timber",
            Self::CarryingWood => "Carrying building timber",
            Self::Assembling => "Assembling the house",
            Self::Settled => "Living at the new farmstead",
        }
    }
}

impl Expansion {
    fn alternate(&self, slot: usize) -> bool {
        self.declined & (1 << slot) != 0
    }

    pub(crate) fn member_ids(&self, slot: usize) -> [u32; 3] {
        candidate(slot, self.alternate(slot)).0
    }

    pub(crate) fn can_decline(&self) -> bool {
        self.ready().is_some_and(|slot| !self.alternate(slot))
    }

    fn wait_limit(&self, slot: usize) -> f64 {
        WAIT.get(slot).copied().map_or(1., |initial| {
            if self.alternate(slot) {
                REPLACEMENT_WAIT
            } else {
                initial
            }
        })
    }

    pub(crate) fn set_new_game_skill_seed(&mut self, seed: u64) {
        self.skill_seed = Some(seed);
    }

    pub(crate) fn resident_adult_slot(&self, id: u32) -> Option<(usize, usize)> {
        let (slot, offset) = member(id)?;
        let family = self.families.get(slot)?;
        (offset < 2 && self.member_ids(slot)[offset] == id && family.phase == Phase::Settled)
            .then_some((slot, offset))
    }

    fn resident_grower_slot(&self, id: u32) -> Option<usize> {
        self.resident_adult_slot(id)
            .and_then(|(slot, offset)| (offset == 0).then_some(slot))
    }

    pub(crate) fn can_order_supplies(&self, id: u32) -> bool {
        self.resident_adult_slot(id).is_some()
    }

    pub(crate) fn can_order_craft(&self, id: u32) -> bool {
        self.resident_adult_slot(id).is_some() && self.skill_of(id) == Some(Skill::Weaving)
    }

    pub(crate) fn order_supplies(&mut self, id: u32, order: supplies::SupplyOrder) -> bool {
        let Some((slot, offset)) = self.resident_adult_slot(id) else {
            return false;
        };
        if order == SupplyOrder::CraftWool && !self.can_order_craft(id) {
            return false;
        }
        self.families[slot]
            .supplies
            .get_or_insert_with(|| Supplies::new(id_for(slot)))
            .queue(order, offset == 1)
    }

    pub(crate) fn can_order_own_sowing(&self, id: u32) -> bool {
        self.resident_grower_slot(id)
            .is_some_and(|slot| self.families[slot].field.is_some())
    }

    pub(crate) fn order_own_sowing(&mut self, id: u32) -> bool {
        self.resident_grower_slot(id)
            .and_then(|slot| self.families[slot].field.as_mut())
            .is_some_and(fields::LocalField::queue_sowing)
    }

    pub(crate) fn order_own_harvest(&mut self, id: u32) -> bool {
        self.resident_grower_slot(id)
            .and_then(|slot| self.families[slot].field.as_mut())
            .is_some_and(fields::LocalField::queue_harvest)
    }

    pub(crate) fn queued_field_work(
        &self,
        id: u32,
        calendar: &crate::calendar::Calendar,
    ) -> Option<&'static str> {
        let slot = self.resident_grower_slot(id)?;
        self.families[slot].field.as_ref()?.queued_work(calendar)
    }

    pub(crate) fn queued_supply_work(
        &self,
        id: u32,
        s: &Settlement,
    ) -> Option<(&'static str, Option<&'static str>)> {
        let (slot, offset) = self.resident_adult_slot(id)?;
        let family = &self.families[slot];
        let [grower, partner, _] = self.member_ids(slot);
        let salter = self.salter_id();
        let own_food = family
            .field
            .as_ref()
            .map_or(0, |field| field.food(id_for(slot)))
            + self.skiff_food(id_for(slot))
            + self.hunt_food(id_for(slot));
        let field_work = family
            .field
            .as_ref()
            .is_some_and(|field| field.activity().is_some());
        family.supplies.as_ref()?.queued_work(
            s,
            own_food,
            offset == 1,
            salter == Some(grower),
            salter != Some(partner),
            field_work,
        )
    }

    pub(crate) fn skill_of(&self, id: u32) -> Option<Skill> {
        let (slot, offset) = member(id)?;
        let family = self.families.get(slot)?;
        (self.member_ids(slot)[offset] == id)
            .then_some(family.skills?)?
            .get(offset)
            .copied()
    }

    pub(crate) fn arrival_preview(&self, people: &crate::people::People) -> Option<String> {
        let slot = self.ready()?;
        let [first, second, _] = self.member_ids(slot);
        let first = people.get(first)?.name.as_str();
        let second = people.get(second)?.name.as_str();
        let text = if let Some([a, b]) = self.families[slot].skills {
            format!("{first}: {} | {second}: {}", a.label(), b.label())
        } else {
            format!("{first} and {second}")
        };
        Some(text)
    }

    fn arrive(&mut self, people: &mut crate::people::People, year: u64) {
        let slot = self.families.len();
        let alternate = self.alternate(slot);
        self.wait = 0.;
        self.families.push(Family {
            phase: Phase::Approaching,
            position: ENTRY,
            facing: 0.4,
            route: None,
            cargo: None,
            reached_site: false,
            elapsed: 0.,
            yard: default(),
            supplies: None,
            field: None,
            skills: Some(skills::roll(
                self.skill_seed.unwrap_or(0x7722f91e93382ab6),
                // Keep both original offer streams stable for older saves.
                if slot < 3 {
                    slot + usize::from(alternate) * 3
                } else {
                    6 + (slot - 3) * 2 + usize::from(alternate)
                },
            )),
        });
        people.register_expansion(slot, alternate, year);
    }

    pub fn is_idle(&self) -> bool {
        self.families.is_empty()
            && self.wait == 0.
            && self.skill_seed.is_none()
            && self.declined == 0
            && self.water.is_empty()
    }
    pub fn ready(&self) -> Option<usize> {
        self.families.iter().position(|f| f.phase == Phase::Asking)
    }

    fn advance(&mut self, seconds: f64, s: &mut Settlement) {
        if !seconds.is_finite() || seconds <= 0. {
            return;
        }
        let count = self.families.len();
        if count < SITES.len()
            && self
                .families
                .last()
                .is_none_or(|f| f.phase == Phase::Settled)
        {
            self.wait += seconds;
            if self.wait >= self.wait_limit(count) {
                self.arrive(&mut s.people, s.calendar.year);
            }
        }
        self.claim_journey(s);
        self.claim_visit();
        self.claim_poultry(s);
        self.claim_pastures(s);
        self.claim_smithy(s);
        self.claim_workshops(s);
        self.claim_skiffs();
        self.claim_hunts(s, seconds);
        self.claim_foresters(s);
        self.claim_herds(s);
        self.claim_textile(s);
        self.claim_water(s);
        let active: Vec<u32> = self
            .residents()
            .filter(|&id| {
                self.specialist_active(id)
                    || self.skiff_active(id)
                    || self.hunt_active(id)
                    || self.forestry_active(id)
            })
            .collect();
        let workshop_sites = self.workshops.clone();
        let smithy = self.smithy.clone();
        let blocked: [bool; SITES.len()] = std::array::from_fn(|slot| {
            self.families.get(slot).is_some_and(|f| !f.phase.visiting())
        });
        let obstacle = |p| {
            blocked
                .iter()
                .enumerate()
                .any(|(slot, &blocked)| blocked && in_footprint(slot, p))
                || smithy.as_ref().is_some_and(|j| j.blocks(p))
                || workshop_sites
                    .iter()
                    .any(|j| j.takes_space() && j.footprint(p))
        };
        // A single supply trip can claim the surplus at a time. When several
        // pantries are empty, give the less-fed household the next chance,
        // not whichever house happens to be closer to the stockpile.
        let food_turn = self
            .families
            .iter()
            .enumerate()
            .filter(|(slot, f)| {
                f.phase == Phase::Settled
                    && self.salter_id() != Some(self.member_ids(*slot)[0])
                    && !active.contains(&self.member_ids(*slot)[0])
                    && crate::homestead::delivered_food(s, id_for(*slot))
                        + self.skiff_food(id_for(*slot))
                        + self.hunt_food(id_for(*slot))
                        + self.egg_food(id_for(*slot))
                        + self.milk_food(id_for(*slot))
                        + self.tax_food(id_for(*slot))
                        == 0
                    && f.field
                        .as_ref()
                        .is_none_or(|field| field.food(id_for(*slot)) == 0)
            })
            .min_by_key(|(slot, f)| {
                (
                    f.supplies.as_ref().map_or(0, |p| p.household.food_used),
                    *slot,
                )
            })
            .map(|(slot, _)| slot);
        let external_food: Vec<_> = (0..self.families.len())
            .map(|slot| {
                self.skiff_food(id_for(slot))
                    + self.hunt_food(id_for(slot))
                    + self.egg_food(id_for(slot))
                    + self.milk_food(id_for(slot))
                    + self.tax_food(id_for(slot))
            })
            .collect();
        let mut left = None;
        let salter = self.salter_id();
        let gift_slot = self
            .journey
            .as_ref()
            .and_then(journey::Journey::queued_slot);
        let brew_surplus: [bool; SITES.len()] =
            std::array::from_fn(|slot| self.brew_surplus_needed(slot));
        for (slot, f) in self.families.iter_mut().enumerate() {
            let home_id = id_for(slot);
            match f.phase {
                Phase::Approaching => {
                    if f.walk_to(VISITOR_STOP, seconds, &obstacle) {
                        f.phase = Phase::Asking;
                    }
                }
                Phase::Asking => {}
                Phase::Departing => {
                    if f.walk_to(ENTRY, seconds, &obstacle) {
                        left = Some(slot);
                    }
                }
                Phase::ToSite => {
                    if f.walk_to(door(slot), seconds, &obstacle) {
                        f.reached_site = true;

                        f.phase = Phase::ToStore;
                    }
                }
                Phase::ToStore => {
                    if f.walk_to(STOCKPILE, seconds, &obstacle) {
                        if let Some(log) = s
                            .logs
                            .iter()
                            .position(|&l| l == LogLocation::ExpansionReserved(home_id))
                        {
                            s.logs[log] = LogLocation::ExpansionCargo(home_id);
                            f.cargo = Some(log);
                            f.phase = Phase::CarryingWood;
                        } else {
                            f.phase = Phase::ToSite;
                        }
                    }
                }
                Phase::CarryingWood => {
                    if f.walk_to(door(slot), seconds, &obstacle) {
                        let log = f.cargo.take().expect("assigned physical timber");
                        s.logs[log] = LogLocation::ExpansionBuilt(home_id);
                        f.phase = if s.count(LogLocation::ExpansionBuilt(home_id)) == TIMBER_COST {
                            Phase::Assembling
                        } else {
                            Phase::ToStore
                        };
                    }
                }
                Phase::Assembling => {
                    f.elapsed += seconds;
                    if f.elapsed >= f.assembly_seconds() {
                        f.phase = Phase::Settled;
                        f.elapsed = 0.;
                        s.people.record(
                            candidate(slot, self.declined & (1 << slot) != 0).0[0],
                            s.calendar.date(),
                            crate::people::DeedKind::FinishedOwnFarmstead,
                        );
                    }
                }
                Phase::Settled => {
                    let [grower, partner, _] = candidate(slot, self.declined & (1 << slot) != 0).0;
                    if f.supplies
                        .as_ref()
                        .is_none_or(|supply| !supply.partner_away())
                        && !active.contains(&partner)
                    {
                        f.yard.advance(seconds);
                    }
                    let partner_available = salter != Some(partner) && !active.contains(&partner);
                    if salter == Some(grower) || active.contains(&grower) {
                        // Sowing, hauling and salting cannot use the same person.
                        continue;
                    }
                    let mut supplies = f.supplies.take().unwrap_or_else(|| Supplies::new(home_id));
                    if f.field.is_none() && s.household_routine && s.calendar.can_sow() {
                        f.field = Some(Default::default());
                    }
                    let own_food = f.field.as_ref().map_or(0, |field| field.food(home_id))
                        + external_food[slot];
                    let field_on_job = if let Some(mut field) = f.field.take() {
                        let working = supplies.idle()
                            && (field.activity().is_some()
                                || !supplies.ready_manual(s, own_food, partner_available))
                            && field.work(
                                f,
                                slot,
                                seconds,
                                s,
                                grower,
                                gift_slot == Some(slot) || brew_surplus[slot],
                                &obstacle,
                            );
                        f.field = Some(field);
                        working
                    } else {
                        false
                    };
                    if !field_on_job {
                        supplies.advance(
                            f,
                            slot,
                            seconds,
                            s,
                            &obstacle,
                            food_turn == Some(slot),
                            own_food,
                            partner_available.then_some(partner),
                        );
                    }
                    f.supplies = Some(supplies);
                }
            }
        }
        if let Some(slot) = left {
            debug_assert_eq!(slot + 1, self.families.len());
            s.people.remove_visitors(self.member_ids(slot));
            self.families.pop();
            self.declined |= 1 << slot;
            self.wait = 0.;
        }
        self.advance_salter(s, seconds);
        self.advance_workshops(s, seconds);
        self.advance_textile(s, seconds);
        self.advance_smithy(s, seconds);
        self.advance_skiffs(s, seconds);
        self.advance_hunts(s, seconds);
        self.advance_foresters(s, seconds);
        self.advance_poultry(s, seconds);
        self.advance_pastures(s, seconds);
        self.advance_herds(s, seconds);
        self.advance_water(s, seconds);
        self.advance_journey(s, seconds);
        self.advance_visit(s, seconds);
    }

    pub fn valid(&self, logs: &[LogLocation], eligible: bool) -> bool {
        self.families.len() <= SITES.len()
            && self.wait.is_finite()
            && self.wait >= 0.
            && self.wait < self.wait_limit(self.families.len())
            && self.declined >> (self.families.len() + 1).min(SITES.len()) == 0
            && (eligible || (self.families.is_empty() && self.declined == 0))
            && self.families.iter().enumerate().all(|(slot, f)| {
                let id = id_for(slot);
                let built = logs
                    .iter()
                    .filter(|&&log| log == LogLocation::ExpansionBuilt(id))
                    .count();
                let carries: Vec<_> = logs
                    .iter()
                    .enumerate()
                    .filter(|&(_, &l)| l == LogLocation::ExpansionCargo(id))
                    .map(|(i, _)| i)
                    .collect();
                let reserved = logs
                    .iter()
                    .filter(|&&log| log == LogLocation::ExpansionReserved(id))
                    .count();
                let registered = !f.phase.visiting();
                let complete_wood = matches!(f.phase, Phase::Assembling | Phase::Settled);
                let assigned = f.phase == Phase::CarryingWood;
                f.position.is_finite()
                    && crate::world::walkable(f.position)
                    && f.facing.is_finite()
                    && f.route.as_ref().is_none_or(Route::valid)
                    && f.elapsed.is_finite()
                    && (0.0..f.assembly_seconds()).contains(&f.elapsed)
                    && f.skills.is_none_or(|[a, b]| a != b)
                    && (f.elapsed == 0. || f.phase == Phase::Assembling)
                    && f.yard.valid()
                    && f.supplies.as_ref().is_none_or(|supply| {
                        f.phase == Phase::Settled && supply.valid(id) && supply.craft_work_valid(f)
                    })
                    && f.field.as_ref().is_none_or(|field| {
                        f.phase == Phase::Settled
                            && field.valid(id)
                            && f.supplies
                                .as_ref()
                                .is_some_and(|s| s.idle() || field.activity().is_none())
                    })
                    && carries.as_slice() == f.cargo.as_slice()
                    && assigned == f.cargo.is_some()
                    && reserved + built + carries.len()
                        == (if registered { TIMBER_COST } else { 0 })
                    && (if complete_wood {
                        built == TIMBER_COST
                    } else {
                        built < TIMBER_COST
                    })
                    && (!f.phase.visiting() || (built == 0 && !f.reached_site))
                    && (f.phase != Phase::Departing || !self.alternate(slot))
                    && (!matches!(
                        f.phase,
                        Phase::ToStore | Phase::CarryingWood | Phase::Assembling | Phase::Settled
                    ) || f.reached_site)
                    && (slot + 1 == self.families.len() || f.phase == Phase::Settled)
            })
            && logs.iter().all(|l| match l {
                LogLocation::ExpansionReserved(id)
                | LogLocation::ExpansionCargo(id)
                | LogLocation::ExpansionBuilt(id) => {
                    (3..3 + self.families.len() as u32).contains(id)
                }
                _ => true,
            })
    }

    pub fn residents(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.families.len()).flat_map(|slot| self.member_ids(slot))
    }
}
impl Family {
    fn free_for_salting(&self) -> bool {
        self.route.is_none()
            && self.supplies.as_ref().is_some_and(Supplies::idle)
            && self
                .field
                .as_ref()
                .is_none_or(|field| field.activity().is_none())
    }

    fn has_foremost_skill(&self, skill: Skill) -> bool {
        self.skills.is_some_and(|skills| skills[0] == skill)
    }

    fn assembly_seconds(&self) -> f64 {
        if self.has_foremost_skill(Skill::TimberFraming) {
            ASSEMBLY * 0.8
        } else {
            ASSEMBLY
        }
    }

    fn walk_to(
        &mut self,
        destination: Vec2,
        seconds: f64,
        blocked: &impl Fn(Vec2) -> bool,
    ) -> bool {
        walk_actor(
            &mut self.position,
            &mut self.facing,
            &mut self.route,
            destination,
            seconds,
            blocked,
        )
    }
}

fn walk_actor(
    position: &mut Vec2,
    facing: &mut f32,
    route_slot: &mut Option<Route>,
    destination: Vec2,
    seconds: f64,
    blocked: &impl Fn(Vec2) -> bool,
) -> bool {
    if route_slot.is_none() {
        *route_slot = Route::plan_avoiding(*position, destination, blocked);
    }
    let Some(route) = route_slot.as_mut() else {
        return false;
    };
    let mut budget = SPEED * seconds as f32;
    while let Some(goal) = route.next() {
        let delta = goal - *position;
        let distance = delta.length();
        if distance > 0.0001 {
            *facing = delta.x.atan2(delta.y);
        }
        if distance > budget {
            *position += delta.normalize_or_zero() * budget;
            return false;
        }
        *position = goal;
        budget -= distance;
        route.arrive();
    }
    *route_slot = None;
    true
}

pub fn decline_request(s: &mut Settlement) -> &'static str {
    let Some(slot) = s.expansion.ready() else {
        return "No family is waiting for an answer.";
    };
    if !s.expansion.can_decline() {
        return "This is the last offer for this plot. Welcome them with G or leave the plot empty.";
    }
    let family = &mut s.expansion.families[slot];
    family.phase = Phase::Departing;
    family.route = None;
    "Family declined. They will leave, and another family may visit later."
}

pub fn receive_request(s: &mut Settlement) -> &'static str {
    let Some(slot) = s.expansion.ready() else {
        return "No family is asking for a new farmstead today.";
    };
    let winter = if s.forestry.priority == crate::forestry::TimberPriority::Winter {
        s.timber_winter_need()
    } else {
        0
    };
    if s.stored() < TIMBER_COST + s.timber_build_need() + winter {
        return "The visiting family needs two unreserved timber units before it can settle.";
    }
    if !site_clear(slot, &s.expansion) {
        return "The visiting family is waiting for a clear plot.";
    }
    let id = id_for(slot);
    for log in s
        .logs
        .iter_mut()
        .filter(|l| **l == LogLocation::Stored)
        .take(TIMBER_COST)
    {
        *log = LogLocation::ExpansionReserved(id);
    }
    s.expansion.families[slot].phase = Phase::ToSite;
    "Family welcomed. They will carry the building timber and assemble their own farmstead."
}

pub fn blocks(p: Vec2, expansion: &Expansion) -> bool {
    expansion.smithy_blocks(p)
        || expansion.workshop_blocks(p)
        || expansion.families.iter().enumerate().any(|(slot, f)| {
            matches!(f.phase, Phase::Assembling | Phase::Settled) && in_footprint(slot, p)
        })
}

// If construction completes while a camera is standing in the plot, allow
// walking towards the closest edge but never walking deeper into the walls.
pub fn can_step(from: Vec2, to: Vec2, expansion: &Expansion) -> bool {
    expansion.smithy_step(from, to)
        && expansion.workshop_step(from, to)
        && expansion.families.iter().enumerate().all(|(slot, f)| {
            if !matches!(f.phase, Phase::Assembling | Phase::Settled) || !in_footprint(slot, to) {
                return true;
            }
            if !in_footprint(slot, from) {
                return false;
            }
            let inset = |p: Vec2| {
                let d = (p - SITES[slot]).abs();
                (1.6 - d.x).min(2.1 - d.y)
            };
            inset(to) <= inset(from)
        })
}

fn in_footprint(slot: usize, p: Vec2) -> bool {
    let d = (p - SITES[slot]).abs();
    d.x < 1.6 && d.y < 2.1
}

fn site_clear(slot: usize, expansion: &Expansion) -> bool {
    let center = SITES[slot];
    (-3..=3).all(|x| {
        (-4..=4).all(|z| {
            let point = center + Vec2::new(0.5 * x as f32, 0.5 * z as f32);
            crate::world::walkable(point) && !blocks(point, expansion)
        })
    }) && Route::plan_avoiding(VISITOR_STOP, door(slot), |p| {
        blocks(p, expansion) || in_footprint(slot, p)
    })
    .is_some()
        && Route::plan_avoiding(STOCKPILE, door(slot), |p| {
            blocks(p, expansion) || in_footprint(slot, p)
        })
        .is_some()
}

pub fn advance(s: &mut Settlement, seconds: f64) {
    if !s.homestead.arrived {
        if seconds.is_finite() && seconds > 0. {
            let mut growth = std::mem::take(&mut s.expansion);
            growth.claim_founding_water(s);
            growth.advance_water(s, seconds);
            s.expansion = growth;
        }
        return;
    }
    salting::claim_named(s);
    let mut growth = std::mem::take(&mut s.expansion);
    growth.advance(seconds, s);
    s.expansion = growth;
}

pub(crate) fn carries_log(expansion: &Expansion, id: u32) -> bool {
    expansion.herd_carries_log(id)
        || expansion.pasture_carries_log(id)
        || expansion.poultry_carries_log(id)
        || expansion.smithy_carries_log(id)
        || expansion.workshop_carries_log(id)
        || expansion.forester_carries_log(id)
        || member(id).is_some_and(|(slot, offset)| {
            expansion.member_ids(slot)[offset] == id
                && expansion.families.get(slot).is_some_and(|f| {
                    (offset == 0 && f.cargo.is_some())
                        || f.supplies.as_ref().is_some_and(|s| {
                            s.carrier_offset() == offset
                                && matches!(s.cargo(), Some(Cargo::Wood(_)))
                        })
                })
        })
}

const PARTNER_SCALE: f32 = 0.72;

pub(crate) fn fuel_carrier(expansion: &Expansion, log: usize) -> Option<(Vec2, f32, f32)> {
    if let Some(pose) = expansion.herd_carrier(log) {
        return Some(pose);
    }
    if let Some(pose) = expansion.pasture_carrier(log) {
        return Some(pose);
    }
    if let Some(pose) = expansion.poultry_carrier(log) {
        return Some(pose);
    }
    if let Some(pose) = expansion.smithy_carrier(log) {
        return Some(pose);
    }
    if let Some(pose) = expansion.forester_carrier(log) {
        return Some(pose);
    }
    if let Some(pose) = expansion.workshop_timber_carrier(log) {
        return Some(pose);
    }
    expansion.families.iter().find_map(|f| {
        let supply = f.supplies.as_ref()?;
        (supply.cargo() == Some(Cargo::Wood(log))).then(|| {
            let (at, yaw) = supply.actor_at(f);
            let scale = if supply.partner_away() {
                PARTNER_SCALE
            } else {
                1.0
            };
            (at, yaw, scale)
        })
    })
}

pub(crate) fn craft_home_position(home: u32) -> Option<Vec2> {
    Some(door(slot_for(home)?) + Vec2::new(0.35, 0.66))
}

pub(crate) fn craft_carrier(expansion: &Expansion, home: u32) -> Option<Vec3> {
    let family = expansion.families.get(slot_for(home)?)?;
    let supply = family.supplies.as_ref()?;
    if supply.cargo() != Some(Cargo::CraftWool) {
        return None;
    }
    let (at, yaw) = supply.actor_at(family);
    let scale = if supply.partner_away() {
        PARTNER_SCALE
    } else {
        1.0
    };
    let p = at + Vec2::new(yaw.sin(), yaw.cos()) * 0.38 * scale;
    Some(Vec3::new(
        p.x,
        crate::landscape::height(at) + scale * 1.05,
        p.y,
    ))
}

pub fn pose(s: &Settlement, id: u32) -> Option<Pose> {
    let (slot, offset) = member(id)?;
    let f = s.expansion.families.get(slot)?;
    if s.expansion.member_ids(slot)[offset] != id {
        return None;
    }
    if let Some(pose) = s.expansion.visit_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.gift_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.herd_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.water_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.pasture_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.poultry_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.smithy_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.forester_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.hunt_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.skiff_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.textile_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.workshop_pose(id) {
        return Some(pose);
    }
    if let Some(pose) = s.expansion.salter_pose(id) {
        return Some(pose);
    }
    if f.phase == Phase::Settled {
        if offset == 1
            && let Some(pose) = f.supplies.as_ref().and_then(Supplies::partner_pose)
        {
            return Some(pose);
        }
        if offset == 0
            && let Some(supply) = &f.supplies
        {
            let at = f.position;
            return Some(Pose {
                position: at,
                scale: 1.0,
                yaw: f.facing,
                stride: if f.route.is_some() {
                    (at.x * 7. + at.y * 5.).sin() * 0.35
                } else {
                    0.
                },
                activity: f
                    .field
                    .as_ref()
                    .and_then(fields::LocalField::activity)
                    .unwrap_or_else(|| {
                        if supply.partner_away() {
                            "Tending their own farmstead"
                        } else {
                            supply.activity()
                        }
                    }),
            });
        }
        let mut pose = f.yard.pose(offset);
        pose.position += door(slot) - DOOR;
        return Some(pose);
    }
    let leader = offset == 0;
    let walking = matches!(
        f.phase,
        Phase::Approaching
            | Phase::Departing
            | Phase::ToSite
            | Phase::ToStore
            | Phase::CarryingWood
    );
    let at = if leader {
        f.position
    } else {
        let beside = Vec2::new(0.52 * offset as f32, 0.26 * offset as f32);
        if f.reached_site {
            door(slot) + beside
        } else {
            // The followers take a side step where there is room rather than
            // walking through a tree or an already built farmstead.
            let side = f.position + beside;
            if crate::world::walkable(side) && !blocks(side, &s.expansion) {
                side
            } else {
                f.position
            }
        }
    };
    Some(Pose {
        position: at,
        scale: [1.0, 0.94, 0.66][offset],
        yaw: f.facing,
        stride: if walking && (leader || !f.reached_site) {
            (at.x * 7. + at.y * 5.).sin() * 0.35
        } else {
            0.
        },
        activity: if leader || !f.reached_site {
            f.phase.label()
        } else {
            "Waiting beside the new farmstead"
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{forestry::TimberPriority, simulation::Worker};

    fn test_village() -> (Settlement, Worker) {
        let mut s = Settlement::default();
        for i in 0..3 {
            s.request_harvest(i);
        }
        let mut worker = Worker::default();
        s.order_homestead();
        worker.advance(300., &mut s);
        assert!(s.homestead.complete);
        assert_eq!(s.stored(), 4);
        s.homestead.invited = true;
        s.homestead.arrived = true;
        s.people.register(3);
        s.homestead.family = Some(Default::default());
        s.people.register_home_two(s.calendar.year);
        (s, worker)
    }

    fn add_woodland_surplus(s: &mut Settlement, stored_target: usize) {
        let mut worker = Worker::default();
        s.toggle_woodland();
        for _ in 0..12_000 {
            worker.advance(0.0625, s);
            if s.stored() == stored_target {
                break;
            }
        }
        s.toggle_woodland();
        assert_eq!(s.stored(), stored_target);
    }

    fn wait_for(s: &mut Settlement, mut pred: impl FnMut(&Settlement) -> bool) {
        for _ in 0..3000 {
            advance(s, 0.125);
            assert!(s.expansion.valid(&s.logs, s.homestead.arrived));
            if pred(s) {
                return;
            }
        }
        panic!("request never reached expected phase: {:?}", s.expansion);
    }

    #[test]
    fn named_preserving_uses_one_real_batch_with_routines_and_standing_order_off() {
        use crate::{fishing::FishLocation as Fish, people::DeedKind, trade::SaltLocation as Salt};
        let (mut s, _) = test_village();
        let seed = (0..1000)
            .find(|&seed| skills::roll(seed, 0)[1] == Skill::FishPreserving)
            .unwrap();
        s.expansion.set_new_game_skill_seed(seed);
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        s.household.supply_ordered = false;
        s.homestead.household.supply_ordered = false;
        let id = IDS[0][1];
        assert!(!s.expansion.order_preserving(IDS[0][2]));
        assert!(s.expansion.order_preserving(id));
        assert!(!s.expansion.order_preserving(id));
        s.fishery.fish.fill(Fish::RawStored);
        let mut crew = Worker::default();
        for _ in 0..50 {
            crew.advance(0.125, &mut s);
        }
        assert!(!s.expansion.named_batch_staged());
        s.barter.salt.fill(Salt::Stored);
        let mut handed_off = false;
        for _ in 0..2600 {
            crew.advance(0.125, &mut s);
            advance(&mut s, 0.125);
            assert_ne!(
                crew.task,
                crate::simulation::Task::Coastal(crate::fishing::CoastalTask::Salting)
            );
            assert!(s.expansion.valid_salter(&s));
            if s.expansion.salter_id() == Some(id) && !handed_off {
                assert_eq!(s.fishery.count(Fish::RawAtTable), 2);
                assert_eq!(s.expansion.pending_salting(), None);
                let payload = serde_json::to_string(&s).unwrap();
                s = serde_json::from_str(&payload).unwrap();
                assert_eq!(serde_json::to_string(&s).unwrap(), payload);
                handed_off = true;
            }
        }
        assert!(handed_off);
        assert!(!s.fishery.salting_ordered);
        assert_eq!(s.fishery.count(Fish::RawStored), 2);
        assert_eq!(
            s.fishery.count(Fish::PreservedStored),
            2,
            "{:?}, {:?}, {:?}",
            s.fishery,
            crew.task,
            s.expansion.salter
        );
        assert_eq!(s.barter.salt, [Salt::Consumed, Salt::Stored]);
        assert_eq!(s.fishery.batches, 1);
        assert_eq!(s.people.get(id).unwrap().deeds.len(), 1);
        assert_eq!(
            s.people.get(id).unwrap().deeds[0].kind,
            DeedKind::PreservedFishBatch
        );
    }

    #[test]
    fn settled_specialist_walks_and_preserves_a_real_batch_while_crew_can_work() {
        use crate::{fishing::FishLocation as Fish, people::DeedKind, trade::SaltLocation as Salt};
        let (mut s, _) = test_village();
        let seed = (0..1000)
            .find(|&seed| skills::roll(seed, 0)[1] == Skill::FishPreserving)
            .unwrap();
        s.expansion.set_new_game_skill_seed(seed);
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = true;
        let id = IDS[0][1];
        s.fishery.request_salting();
        s.fishery.fish[0] = Fish::RawAtTable;
        s.fishery.fish[1] = Fish::CarriedRaw;
        s.barter.salt[0] = Salt::AtSalting;
        let mut crew = Worker::default();
        crew.position = crate::fishing::SALTING_WORK;
        crew.task = crate::simulation::Task::Coastal(crate::fishing::CoastalTask::DepositRaw);
        crew.carrying_fish = Some(1);
        s.coastal_owner = Some(crew.id);
        for _ in 0..15 {
            crew.advance(0.125, &mut s);
            if s.expansion.salter_id() == Some(id) {
                break;
            }
        }
        assert_eq!(s.expansion.salter_id(), Some(id));
        assert_eq!(s.fishery.count(Fish::RawAtTable), 2);
        assert!(s.people.get(id).unwrap().deeds.is_empty());
        assert!(!salting::claim(&mut s));
        let start = pose(&s, id).unwrap().position;
        s.household_routine = false;
        advance(&mut s, 0.125);
        assert_ne!(pose(&s, id).unwrap().position, start);
        assert!(s.expansion.valid_salter(&s));
        let payload = serde_json::to_string(&s).unwrap();
        let mut s: Settlement = serde_json::from_str(&payload).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), payload);
        wait_for(&mut s, |s| s.expansion.salting_motion(id).is_some());
        assert_eq!(s.barter.salt[0], Salt::AtSalting);
        assert_eq!(s.fishery.batches, 0);
        wait_for(&mut s, |s| s.fishery.count(Fish::PreservedAtTable) == 2);
        assert_eq!(s.barter.salt[0], Salt::Consumed);
        assert_eq!(
            s.people.get(id).unwrap().deeds[0].kind,
            DeedKind::PreservedFishBatch
        );
        for _ in 0..1600 {
            crew.advance(0.125, &mut s);
            advance(&mut s, 0.125);
            assert!(s.expansion.valid_salter(&s));
            if s.expansion.salter_id().is_none() && s.fishery.count(Fish::PreservedStored) == 2 {
                break;
            }
        }
        assert!(s.expansion.salter_id().is_none());
        assert_eq!(s.fishery.count(Fish::PreservedStored), 2);
        assert_eq!(s.fishery.batches, 1);
        assert_eq!(s.people.get(id).unwrap().deeds.len(), 1);
    }

    #[test]
    fn declined_family_walks_away_before_a_distinct_offer_claims_the_same_plot() {
        let (mut s, _) = test_village();
        let goods = s.logs.clone();
        let original_roster = s.people.clone();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let welcome = s.expansion.arrival_preview(&s.people).unwrap();
        assert_eq!(s.expansion.member_ids(0), IDS[0]);
        assert!(s.expansion.can_decline());
        assert!(decline_request(&mut s).contains("Family declined"));
        assert!(receive_request(&mut s).contains("No family"));
        let start = s.expansion.families[0].position;
        advance(&mut s, 0.125);
        assert_ne!(s.expansion.families[0].position, start);
        assert_eq!(s.expansion.families[0].phase, Phase::Departing);
        assert_eq!(s.logs, goods);
        let departing = serde_json::to_string(&s).unwrap();
        let mut s: Settlement = serde_json::from_str(&departing).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), departing);
        assert!(pose(&s, IDS[0][0]).is_some());
        assert!(pose(&s, ALTERNATE_IDS[0][0]).is_none());
        wait_for(&mut s, |s| s.expansion.families.is_empty());
        assert_eq!(s.people, original_roster);
        assert!(pose(&s, IDS[0][0]).is_none());
        assert_eq!(s.logs, goods);
        advance(&mut s, REPLACEMENT_WAIT - 0.125);
        assert!(s.expansion.families.is_empty());
        let waiting = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&waiting).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), waiting);
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let [head, partner, child] = ALTERNATE_IDS[0];
        assert!(!s.expansion.can_decline());
        assert!(decline_request(&mut s).contains("last offer"));
        assert_eq!(s.expansion.member_ids(0), [head, partner, child]);
        assert_ne!(s.expansion.arrival_preview(&s.people).unwrap(), welcome);
        assert_eq!(
            s.people
                .parents_of(child)
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            [head, partner]
        );
        assert!(pose(&s, head).is_some());
        assert!(pose(&s, IDS[0][0]).is_none());
        assert_eq!(s.logs, goods);
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        assert_eq!(s.count(LogLocation::ExpansionBuilt(3)), TIMBER_COST);
        assert_eq!(s.people.get(head).unwrap().deeds.len(), 1);
        assert!(s.people.get(IDS[0][0]).is_none());
        assert!(s.people.valid_for(
            s.calendar.year,
            [1, 3].into_iter().chain(s.additional_residents())
        ));
    }

    #[test]
    fn migrant_offer_survives_saving_before_arrival_and_after_welcome() {
        let (mut original, _) = test_village();
        let seed = (0..1000)
            .find(|&seed| skills::roll(seed, 0)[0] == Skill::TimberFraming)
            .unwrap();
        original.expansion.set_new_game_skill_seed(seed);
        let payload = serde_json::to_string(&original).unwrap();
        let mut s: Settlement = serde_json::from_str(&payload).unwrap();
        wait_for(&mut original, |s| s.expansion.ready() == Some(0));
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let [first, second, child] = IDS[0];
        let before = s.expansion.arrival_preview(&s.people).unwrap();
        assert_eq!(
            original
                .expansion
                .arrival_preview(&original.people)
                .unwrap(),
            before
        );
        assert!(before.contains(Skill::TimberFraming.label()));
        assert_eq!(s.expansion.skill_of(first), Some(Skill::TimberFraming));
        let partner = s.expansion.skill_of(second).unwrap();
        assert_ne!(partner, Skill::TimberFraming);
        assert_eq!(s.expansion.skill_of(child), None);
        let waiting = serde_json::to_string(&s).unwrap();
        let mut s: Settlement = serde_json::from_str(&waiting).unwrap();
        assert_eq!(s.expansion.arrival_preview(&s.people).unwrap(), before);
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| {
            s.expansion.families[0].phase == Phase::Assembling
        });
        assert_eq!(s.count(LogLocation::ExpansionBuilt(3)), TIMBER_COST);
        assert_eq!(s.expansion.families[0].assembly_seconds(), 8.);
        advance(&mut s, 8.);
        assert_eq!(s.expansion.families[0].phase, Phase::Settled);
        assert_eq!(s.expansion.skill_of(first), Some(Skill::TimberFraming));
        assert_eq!(s.expansion.skill_of(second), Some(partner));

        // Old arrivals did not have these optional specialties. Loading and
        // advancing must not assign them to residents already in the world.
        let mut old: serde_json::Value = serde_json::to_value(&s).unwrap();
        old["expansion"]["families"][0]
            .as_object_mut()
            .unwrap()
            .remove("skills");
        let mut old: Settlement = serde_json::from_value(old).unwrap();
        advance(&mut old, 0.125);
        assert!(old.expansion.skill_of(first).is_none());
        assert_eq!(old.expansion.families[0].assembly_seconds(), ASSEMBLY);
    }

    #[test]
    fn sporadic_families_physically_build_eight_distinct_houses_on_clear_ground() {
        let (mut s, _) = test_village();
        assert!(crate::world::walkable(ENTRY));
        add_woodland_surplus(&mut s, 2 * SITES.len());
        let initial_inventory = s.logs.len();
        for slot in 0..SITES.len() {
            assert!(
                site_clear(slot, &s.expansion),
                "plot #{} unavailable",
                slot + 3
            );
            // Arrivals from beyond the yard are real, but do not change ownership
            // before a player accepts a proposal.
            wait_for(&mut s, |s| s.expansion.ready() == Some(slot));
            if slot + 1 == SITES.len() {
                let first = s.expansion.member_ids(slot);
                assert!(decline_request(&mut s).contains("Family declined"));
                wait_for(&mut s, |s| s.expansion.families.len() == slot);
                let payload = serde_json::to_string(&s).unwrap();
                s = serde_json::from_str(&payload).unwrap();
                wait_for(&mut s, |s| s.expansion.ready() == Some(slot));
                assert_eq!(s.expansion.member_ids(slot), ALTERNATE_IDS[slot]);
                assert!(!s.expansion.can_decline());
                assert!(first.iter().all(|&id| s.people.get(id).is_none()));
            }
            let home_id = id_for(slot);
            assert_eq!(s.count(LogLocation::ExpansionCargo(home_id)), 0);
            let held_inventory = s.logs.clone();
            for _ in 0..100 {
                advance(&mut s, 0.125);
            }
            assert_eq!(s.logs, held_inventory);
            s.forestry.priority = TimberPriority::Winter;
            s.household.hearth.request();
            if slot + 1 == SITES.len() {
                assert!(receive_request(&mut s).contains("unreserved"));
                assert_eq!(s.expansion.ready(), Some(slot));
            }
            s.household.hearth.ordered = false;
            assert!(receive_request(&mut s).contains("welcomed"));
            assert_eq!(
                s.count(LogLocation::ExpansionReserved(home_id)),
                TIMBER_COST
            );
            assert!(receive_request(&mut s).contains("No family"));
            wait_for(&mut s, |s| {
                s.expansion.families[slot].phase == Phase::CarryingWood
            });
            let log = s.expansion.families[slot].cargo.unwrap();
            assert_eq!(s.logs[log], LogLocation::ExpansionCargo(home_id));
            let json = serde_json::to_string(&s).unwrap();
            let saved = serde_json::from_str::<Settlement>(&json).unwrap();
            assert_eq!(serde_json::to_string(&saved).unwrap(), json);
            s = saved;
            wait_for(&mut s, |s| {
                s.expansion.families[slot].phase == Phase::Settled
            });
            assert_eq!(s.logs[log], LogLocation::ExpansionBuilt(home_id));
            assert_eq!(s.count(LogLocation::ExpansionBuilt(home_id)), TIMBER_COST);
            assert!(blocks(SITES[slot], &s.expansion));
            for _ in 0..160 {
                advance(&mut s, 0.1);
                for id in s.expansion.member_ids(slot) {
                    let p = pose(&s, id).unwrap().position;
                    assert!(crate::world::walkable(p) && !blocks(p, &s.expansion));
                }
            }
        }
        assert_eq!(s.stored(), 0);
        assert_eq!(s.logs.len(), initial_inventory);
        assert_eq!(s.count(LogLocation::Homestead), 2);
        assert_eq!(s.expansion.residents().count(), 3 * SITES.len());
        assert_eq!(id_for(SITES.len() - 1), 10);
        let all: Vec<_> = s.expansion.residents().collect();
        for _ in 0..2000 {
            advance(&mut s, 0.125);
        }
        assert_eq!(s.expansion.residents().collect::<Vec<_>>(), all);
        assert!(s.expansion.ready().is_none());
        assert!(s.expansion.valid(&s.logs, s.homestead.arrived));
        assert!(s.people.valid_for(
            s.calendar.year,
            [1, 3].into_iter().chain(s.additional_residents())
        ));
    }

    #[test]
    fn only_the_builder_records_completion_of_each_new_farmstead() {
        use crate::people::{Deed, DeedKind};
        let (mut s, _) = test_village();
        add_woodland_surplus(&mut s, 2 * SITES.len());
        for (slot, &[builder, partner, child]) in IDS.iter().enumerate() {
            wait_for(&mut s, |s| s.expansion.ready() == Some(slot));
            assert!(s.people.get(builder).unwrap().deeds.is_empty());
            assert!(receive_request(&mut s).contains("welcomed"));
            wait_for(&mut s, |s| {
                s.expansion.families[slot].phase == Phase::Assembling
            });
            assert!(s.people.get(builder).unwrap().deeds.is_empty());
            let assembly_seconds = s.expansion.families[slot].assembly_seconds();
            advance(&mut s, assembly_seconds - 0.125);
            assert_eq!(s.expansion.families[slot].phase, Phase::Assembling);
            assert!(s.people.get(builder).unwrap().deeds.is_empty());

            let saved = serde_json::to_string(&s).unwrap();
            s = serde_json::from_str(&saved).unwrap();
            s.calendar.advance(90.);
            let date = s.calendar.date();
            advance(&mut s, 0.125);
            assert_eq!(s.expansion.families[slot].phase, Phase::Settled);
            let expected = [Deed {
                date,
                kind: DeedKind::FinishedOwnFarmstead,
            }];
            assert_eq!(s.people.get(builder).unwrap().deeds, expected);
            assert!(s.people.get(partner).unwrap().deeds.is_empty());
            assert!(s.people.get(child).unwrap().deeds.is_empty());

            let completed = serde_json::to_string(&s).unwrap();
            s = serde_json::from_str(&completed).unwrap();
            advance(&mut s, 0.125);
            assert_eq!(s.people.get(builder).unwrap().deeds, expected);

            // A completed home in a pre-deed save never receives a backfill.
            let mut older: serde_json::Value = serde_json::from_str(&completed).unwrap();
            older["people"][builder.to_string()]
                .as_object_mut()
                .unwrap()
                .remove("deeds");
            let mut older: Settlement = serde_json::from_value(older).unwrap();
            advance(&mut older, 0.125);
            assert!(older.people.get(builder).unwrap().deeds.is_empty());
        }
    }

    #[test]
    fn partner_takes_their_own_named_supply_trip_and_keeps_cargo_on_resume() {
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let [head, partner, child] = s.expansion.member_ids(0);
        assert!(!s.expansion.can_order_supplies(partner));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        assert!(!s.expansion.can_order_supplies(child));
        advance(&mut s, 0.125); // Initialize the settled head pose before comparing it.
        let at = pose(&s, head).unwrap().position;
        assert!(s.expansion.order_supplies(partner, SupplyOrder::Firewood));
        assert!(!s.expansion.order_supplies(partner, SupplyOrder::Firewood));
        wait_for(&mut s, |s| carries_log(&s.expansion, partner));
        assert!(!carries_log(&s.expansion, head));
        assert_eq!(pose(&s, head).unwrap().position, at);
        assert_eq!(
            pose(&s, partner).unwrap().activity,
            "Carrying firewood to the home rack"
        );
        let log = match cargo(&s.expansion).next().unwrap() {
            Cargo::Wood(i) => i,
            _ => panic!("wrong cargo"),
        };
        assert_eq!(
            fuel_carrier(&s.expansion, log).unwrap().0,
            pose(&s, partner).unwrap().position
        );
        assert!(valid_supplies(&s));
        let snap = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&snap).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), snap);
        wait_for(&mut s, |s| {
            s.expansion.families[0].supplies.as_ref().unwrap().idle()
        });
        assert_eq!(s.logs[log], LogLocation::Home(3));
        assert_eq!(s.count(LogLocation::Home(3)), 1);
        assert_eq!(pose(&s, head).unwrap().position, at);
        let delivered = |id| {
            s.people
                .get(id)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == crate::people::DeedKind::BroughtHomeSupplies)
                .count()
        };
        assert_eq!(delivered(partner), 1);
        assert_eq!(delivered(head), 0);
    }

    #[test]
    fn named_migrant_supply_trip_waits_for_real_surplus_with_routines_off() {
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let [worker, partner, child] = s.expansion.member_ids(0);
        assert!(!s.expansion.order_supplies(worker, SupplyOrder::Firewood));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;

        assert!(!s.expansion.order_supplies(child, SupplyOrder::Firewood));
        assert!(s.expansion.can_order_supplies(partner));
        assert!(s.expansion.order_supplies(worker, SupplyOrder::Food));
        assert!(!s.expansion.order_supplies(worker, SupplyOrder::Food));
        for _ in 0..160 {
            advance(&mut s, 0.125);
        }
        assert_eq!(crate::homestead::delivered_food(&s, 3), 0);
        let json = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&json).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), json);
        assert!(s.expansion.order_supplies(worker, SupplyOrder::Firewood));

        use crate::simulation::LogLocation as Log;
        let mut carried = None;
        for _ in 0..1600 {
            advance(&mut s, 0.125);
            assert!(valid_supplies(&s));
            if let Some(supplies::Cargo::Wood(id)) = supplies::cargo(&s.expansion).next() {
                assert_eq!(s.logs[id], Log::Carried);
                carried = Some(id);
            }
            if s.count(Log::Home(3)) == 1 {
                break;
            }
        }
        let id = carried.expect("a resident personally carried a log");
        assert_eq!(s.logs[id], Log::Home(3));
        assert_eq!(s.count(Log::Home(3)), 1);
        assert_eq!(s.count(Log::Home(4)), 0);
        assert!(!s.household_routine);
    }

    #[test]
    fn saved_supply_queue_follows_owner_surplus_and_physical_trip() {
        use crate::simulation::LogLocation as Log;
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        let [head, partner, child] = s.expansion.member_ids(0);
        let status = |s: &Settlement, id| s.expansion.queued_supply_work(id, s);
        assert!(s.expansion.order_supplies(partner, SupplyOrder::Food));
        assert_eq!(
            status(&s, partner),
            Some(("bring food", Some("no shared food surplus")))
        );
        assert_eq!(status(&s, head), None);
        assert_eq!(status(&s, child), None);
        let saved = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&saved).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), saved);
        assert_eq!(
            status(&s, partner),
            Some(("bring food", Some("no shared food surplus")))
        );

        assert!(s.expansion.order_supplies(partner, SupplyOrder::Firewood));
        assert_eq!(status(&s, partner), Some(("bring firewood", None)));
        advance(&mut s, 0.125);
        assert_eq!(
            pose(&s, partner).unwrap().activity,
            "Fetching firewood from the shared stores"
        );
        assert_eq!(status(&s, partner), None);

        // A different adult's order for the same supply must not be hidden
        // or consumed by the outgoing partner's trip.
        assert!(s.expansion.order_supplies(head, SupplyOrder::Firewood));
        assert_eq!(
            status(&s, head),
            Some(("bring firewood", Some("supply trip in progress")))
        );
        assert_eq!(status(&s, partner), None);
        wait_for(&mut s, |s| carries_log(&s.expansion, partner));
        let Cargo::Wood(log) = cargo(&s.expansion).next().unwrap() else {
            panic!("expected a physical log");
        };
        assert_eq!(s.logs[log], Log::Carried);
        wait_for(&mut s, |s| {
            s.expansion.families[0].supplies.as_ref().unwrap().idle()
        });
        assert_eq!(s.logs[log], Log::Home(3));
        assert_eq!(
            status(&s, head),
            Some(("bring firewood", Some("home wood rack stocked")))
        );
        assert_eq!(status(&s, partner), None);
        assert!(!s.household_routine);
    }

    #[test]
    fn both_boatbuilder_and_brewer_construct_real_workplaces_and_brew_surplus_grain() {
        use crate::{
            farming::{CropPhase, GrainLocation},
            people::DeedKind,
        };
        use workshops::Trade;
        let (mut s, mut worker) = test_village();
        let seed = (0..20000)
            .find(|&seed| skills::roll(seed, 0) == [Skill::Brewing, Skill::Boatbuilding])
            .unwrap();
        s.expansion.set_new_game_skill_seed(seed);
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let [brewer, builder, child] = s.expansion.member_ids(0);
        assert!(!s.expansion.can_order_workshop(brewer, Trade::Brewery));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        add_woodland_surplus(&mut s, 4);
        assert!(s.expansion.can_order_workshop(builder, Trade::Boat));
        assert!(!s.expansion.order_workshop(child, Trade::Boat));
        assert!(s.expansion.can_order_workshop(brewer, Trade::Boat));
        assert!(s.expansion.order_workshop(builder, Trade::Boat));
        assert!(s.expansion.order_workshop(brewer, Trade::Brewery));
        assert!(!s.expansion.order_workshop(builder, Trade::Boat));
        let mut saw_carry = false;
        for _ in 0..8000 {
            advance(&mut s, 0.125);
            assert!(
                s.expansion.valid_workshops(&s),
                "workshops={:?} families={:?} logs={:?}",
                s.expansion.workshops,
                s.expansion.families,
                s.logs
            );
            if s.expansion.workshop_carrying(builder) {
                if !saw_carry {
                    let snap = serde_json::to_string(&s).unwrap();
                    s = serde_json::from_str(&snap).unwrap();
                    assert_eq!(serde_json::to_string(&s).unwrap(), snap);
                }
                saw_carry = true;
            }
            if s.expansion.workshops.iter().all(|j| j.built && !j.active()) {
                break;
            }
        }
        assert!(saw_carry);
        assert!(
            s.expansion.workshops.iter().all(|j| j.built && !j.active()),
            "{:?}",
            s.expansion.workshops
        );
        assert_eq!(s.count(LogLocation::WorkshopBuilt(builder)), 2);
        assert_eq!(s.count(LogLocation::WorkshopBuilt(brewer)), 2);
        assert_eq!(
            s.people
                .get(builder)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BuiltBoat)
                .count(),
            1
        );
        assert!(!s.expansion.workshops.iter().any(|j| j.beer));
        // Start a real crop after the workshop exists. The first sack becomes
        // seed; at least one of the remaining home sacks stays available as food.
        s.expansion.families[0].field = Some(Default::default());
        assert!(s.expansion.order_own_sowing(brewer));
        for _ in 0..8000 {
            worker.advance(0.125, &mut s);
            advance(&mut s, 0.125);
            if s.expansion.families[0].field.as_ref().unwrap().farm.phase == CropPhase::Ripe {
                break;
            }
        }
        assert!(s.expansion.order_own_harvest(brewer));
        let mut carried_grain = false;
        for _ in 0..8000 {
            worker.advance(0.125, &mut s);
            advance(&mut s, 0.125);
            assert!(
                s.expansion.valid_workshops(&s),
                "{:?}",
                s.expansion.workshops
            );
            if s.expansion.families[0]
                .field
                .as_ref()
                .unwrap()
                .farm
                .grain
                .contains(&GrainLocation::Brewing(brewer))
            {
                carried_grain = true;
            }
            if s.expansion.workshops.iter().any(|j| j.beer) {
                break;
            }
        }
        assert!(
            carried_grain,
            "the brewer brings a real own grain sack {:?}",
            s.expansion.workshops
        );
        assert!(s.expansion.workshops.iter().any(|j| j.beer));
        let farm = &s.expansion.families[0].field.as_ref().unwrap().farm;
        assert!(farm.grain.contains(&GrainLocation::SavedSeed));
        assert!(farm.grain.contains(&GrainLocation::Brewed(3)));
        assert_eq!(
            s.people
                .get(brewer)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BrewedAle)
                .count(),
            1
        );
    }

    #[test]
    fn named_weaver_fetches_the_same_real_wool_and_preserves_trade() {
        use crate::livestock::{CraftLocation, WoolLocation};
        for (seed, offset) in [(56, 0), (31, 1)] {
            let (mut s, mut worker) = test_village();
            s.expansion.set_new_game_skill_seed(seed);
            wait_for(&mut s, |s| s.expansion.ready() == Some(0));
            let ids = s.expansion.member_ids(0);
            let weaver = ids[offset];
            assert!(!s.expansion.can_order_craft(weaver));
            assert!(receive_request(&mut s).contains("welcomed"));
            wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
            s.household_routine = false;
            assert!(s.expansion.can_order_craft(weaver));
            for wrong in [ids[1 - offset], ids[2]] {
                assert!(!s.expansion.order_supplies(wrong, SupplyOrder::CraftWool));
            }
            assert!(s.expansion.order_supplies(weaver, SupplyOrder::CraftWool));
            assert_eq!(
                s.expansion.queued_supply_work(weaver, &s),
                Some(("gather craft wool", Some("waiting for sheep shearing")))
            );
            assert!(s.flock.craft_location().is_none());
            s.flock.request_shear();
            for _ in 0..1800 {
                worker.advance(0.125, &mut s);
                if s.flock.craft_wool_at().is_some() {
                    break;
                }
            }
            let original = s.flock.craft_wool_at().expect("real clipped raw material");
            wait_for(&mut s, |s| {
                s.flock.craft_location() == Some(CraftLocation::Reserved(3))
            });
            assert_eq!(s.flock.craft_wool_at(), Some(original));
            assert!(!s.flock.reserve_craft(4));
            assert!(!s.flock.pickup_craft(4));
            assert!(valid_supplies(&s));
            wait_for(&mut s, |s| {
                s.flock.craft_location() == Some(CraftLocation::Carried(3))
            });
            assert!(is_carrying(&s.expansion, weaver));
            assert!(!is_carrying(&s.expansion, ids[1 - offset]));
            assert!(valid_supplies(&s));
            let p = craft_carrier(&s.expansion, 3).unwrap();
            assert!(Vec2::new(p.x, p.z).distance(pose(&s, weaver).unwrap().position) < 0.6);
            let snap = serde_json::to_string(&s).unwrap();
            s = serde_json::from_str(&snap).unwrap();
            assert_eq!(serde_json::to_string(&s).unwrap(), snap);
            wait_for(&mut s, |s| {
                s.flock.craft_location() == Some(CraftLocation::Home(3))
            });
            assert!(valid_supplies(&s));
            assert!(crate::world::walkable(craft_home_position(3).unwrap()));
            assert!(!is_carrying(&s.expansion, weaver));
            assert!(s.flock.craft_wool_at().is_none());
            worker.advance(160., &mut s);
            assert_eq!(s.flock.wool, [WoolLocation::Stored; 4]);
        }
    }

    #[test]
    fn queued_field_status_follows_season_and_crop_for_the_saved_grower_only() {
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        s.expansion.families[0].field = Some(Default::default());
        let [grower, partner, child] = s.expansion.member_ids(0);
        let status = |s: &Settlement, id| s.expansion.queued_field_work(id, &s.calendar);
        s.calendar = Default::default();
        s.calendar.advance(360.);
        assert!(s.expansion.order_own_sowing(grower));
        assert_eq!(status(&s, grower), Some("sow when planting season opens"));
        for id in [partner, child] {
            assert_eq!(status(&s, id), None);
        }
        let saved = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&saved).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), saved);
        assert_eq!(status(&s, grower), Some("sow when planting season opens"));
        s.calendar.advance(120.);
        assert_eq!(status(&s, grower), Some("sow own field"));
        wait_for(&mut s, |s| {
            s.expansion.families[0].field.as_ref().unwrap().farm.phase
                == crate::farming::CropPhase::Growing
        });
        assert_eq!(status(&s, grower), None);

        assert!(s.expansion.order_own_harvest(grower));
        assert_eq!(status(&s, grower), Some("harvest when grain ripens"));
        s.calendar.advance(360.);
        assert_eq!(
            status(&s, grower),
            Some("harvest after winter, when grain ripens")
        );
        assert_eq!(status(&s, partner), None);
        assert_eq!(status(&s, child), None);
        s.calendar.advance(120.);
        let field = s.expansion.families[0].field.as_mut().unwrap();
        field.farm.grow(crate::farming::GROW_SECONDS);
        assert_eq!(status(&s, grower), Some("harvest own field"));
        advance(&mut s, 0.125);
        assert_eq!(status(&s, grower), None);
    }

    #[test]
    fn named_harvest_delivers_seed_and_all_local_sacks_without_routines() {
        use crate::{
            farming::{CropPhase, GrainLocation as G, SeedLocation},
            people::DeedKind,
        };
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        s.expansion.families[0].field = Some(Default::default());
        let [grower, partner, child] = s.expansion.member_ids(0);
        if !s.calendar.can_sow() {
            s.calendar
                .advance(crate::calendar::YEAR_SECONDS - f64::from(s.calendar.date().second));
        }
        assert!(s.expansion.order_own_sowing(grower));
        wait_for(&mut s, |s| {
            s.expansion.families[0].field.as_ref().unwrap().farm.phase == CropPhase::Growing
        });
        assert!(!s.expansion.order_own_harvest(partner));
        assert!(!s.expansion.order_own_harvest(child));
        assert!(s.expansion.order_own_harvest(grower));
        assert!(!s.expansion.order_own_harvest(grower));
        let shared = s.farm.grain;
        let mut carried = [false; crate::farming::GRAIN_UNITS];
        for _ in 0..1800 {
            advance_needs(&mut s, 0.125, 0.);
            advance(&mut s, 0.125);
            assert!(s.expansion.valid(&s.logs, s.homestead.arrived));
            assert!(valid_supplies(&s));
            let field = s.expansion.families[0].field.as_ref().unwrap();
            let at = field.farm.grain.iter().position(|g| *g == G::Carried);
            if let Some(i) = at
                && !std::mem::replace(&mut carried[i], true)
            {
                let snapshot = serde_json::to_string(&s).unwrap();
                s = serde_json::from_str(&snapshot).unwrap();
                assert_eq!(serde_json::to_string(&s).unwrap(), snapshot);
            }
        }
        let farm = &s.expansion.families[0].field.as_ref().unwrap().farm;
        assert!(carried.into_iter().all(|seen| seen));
        assert_eq!(farm.harvests, 1);
        assert_eq!(farm.seeds, SeedLocation::Stored);
        assert_eq!(farm.count(G::SavedSeed), 1);
        assert_eq!(farm.count(G::Home(3)) + farm.count(G::Consumed(3)), 3);
        assert_eq!(s.farm.grain, shared);
        assert_eq!(
            s.people
                .get(grower)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::ReapedOwnField)
                .count(),
            1
        );
    }

    #[test]
    fn named_sowing_returns_the_same_seed_when_the_season_closes() {
        use crate::{
            farming::{CropPhase, SeedLocation},
            people::DeedKind,
        };
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        let [grower, partner, child] = s.expansion.member_ids(0);
        assert!(!s.expansion.order_own_sowing(grower));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        s.household_routine = false;
        s.expansion.families[0].field = Some(Default::default());
        let local = |s: &Settlement| s.expansion.families[0].field.as_ref().unwrap().farm.seeds;
        let shared = serde_json::to_string(&s.farm).unwrap();
        assert!(!s.expansion.order_own_sowing(partner));
        assert!(!s.expansion.order_own_sowing(child));
        assert!(s.expansion.order_own_sowing(grower));
        assert!(!s.expansion.order_own_sowing(grower));

        s.calendar = Default::default();
        for _ in 0..800 {
            advance(&mut s, 0.125);
            if local(&s) == SeedLocation::Carried {
                break;
            }
        }
        assert_eq!(local(&s), SeedLocation::Carried);
        let saved = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&saved).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), saved);
        assert!(s.expansion.valid(&s.logs, s.homestead.arrived));
        s.calendar.advance(240.);
        for _ in 0..800 {
            advance(&mut s, 0.125);
        }
        assert_eq!(local(&s), SeedLocation::Stored);
        assert!(!s.expansion.order_own_sowing(grower));
        let completed = |s: &Settlement, id| {
            s.people
                .get(id)
                .unwrap()
                .deeds
                .iter()
                .filter(|deed| deed.kind == DeedKind::SowedOwnField)
                .count()
        };
        assert_eq!(completed(&s, grower), 0);
        s.calendar.advance(240.);
        for _ in 0..800 {
            advance(&mut s, 0.125);
        }
        assert_eq!(local(&s), SeedLocation::Sown);
        let field = s.expansion.families[0].field.as_ref().unwrap();
        assert_eq!(field.farm.phase, CropPhase::Growing);
        assert_eq!(field.farm.harvests, 0);
        assert_eq!(completed(&s, grower), 1);
        assert_eq!(completed(&s, partner), 0);
        assert_eq!(completed(&s, child), 0);
        assert_eq!(serde_json::to_string(&s.farm).unwrap(), shared);
        assert!(!s.expansion.order_own_sowing(grower));
    }

    #[test]
    fn own_crop_moves_a_real_sack_to_the_home_and_keeps_seed_for_the_next_crop() {
        use crate::farming::{CropPhase, GrainLocation as Grain, SeedLocation};
        let (mut s, _) = test_village();
        wait_for(&mut s, |s| s.expansion.ready() == Some(0));
        assert!(receive_request(&mut s).contains("welcomed"));
        wait_for(&mut s, |s| s.expansion.families[0].phase == Phase::Settled);
        assert!(s.expansion.families[0].field.is_none());
        for x in -2..=2 {
            for y in -1..=1 {
                let p = fields::CENTERS[0] + Vec2::new(x as f32 * 0.6, y as f32 * 0.65);
                assert!(crate::world::walkable(p) && !blocks(p, &s.expansion), "{p}");
            }
        }
        let shared = s.farm.grain;
        s.household_routine = true;
        let dt = 0.125;
        let mut seed_carried = false;
        let mut food_carried = false;
        let mut exact_roundtrip = false;
        for _ in 0..7200 {
            let winter = dt - s.calendar.advance(dt);
            advance_needs(&mut s, dt, winter);
            advance(&mut s, dt);
            assert!(s.expansion.valid(&s.logs, s.homestead.arrived));
            assert!(valid_supplies(&s));
            let Some(field) = s.expansion.families[0].field.as_ref() else {
                assert!(!s.calendar.can_sow());
                continue;
            };
            seed_carried |= field.farm.seeds == SeedLocation::Carried;
            if field.farm.seed_batches_saved > 0 && field.farm.count(Grain::Carried) == 1 {
                food_carried = true;
                if !exact_roundtrip {
                    let before = serde_json::to_string(&s).unwrap();
                    s = serde_json::from_str(&before).unwrap();
                    assert_eq!(serde_json::to_string(&s).unwrap(), before);
                    exact_roundtrip = true;
                    // F8 off finishes the sack already picked up; no new work until re-enabled.
                    s.household_routine = false;
                }
            }
            if exact_roundtrip
                && !s.household_routine
                && stores(&s.expansion, 3).unwrap().food_used == 1
            {
                assert_eq!(
                    s.expansion.families[0]
                        .field
                        .as_ref()
                        .unwrap()
                        .farm
                        .count(Grain::Consumed(3)),
                    1
                );
                s.household_routine = true;
            }
            if s.expansion.families[0]
                .field
                .as_ref()
                .unwrap()
                .farm
                .harvests
                >= 2
            {
                break;
            }
        }
        let field = s.expansion.families[0].field.as_ref().unwrap();
        assert!(seed_carried && food_carried && exact_roundtrip);
        assert_eq!(s.farm.grain, shared);
        assert_eq!(stores(&s.expansion, 3).unwrap().food_used, 3);
        assert_eq!(field.farm.harvests, 2, "{field:?}");
        assert_eq!(field.farm.phase, CropPhase::Harvested);
        assert_eq!(field.farm.seed_batches_saved, 1);
    }

    #[test]
    fn all_migrant_farms_reuse_fields_without_sharing_seed_grain_or_routes() {
        use crate::farming::{GRAIN_UNITS, GrainLocation as Grain, SeedLocation};
        let (mut s, _) = test_village();
        add_woodland_surplus(&mut s, 2 * SITES.len());
        for slot in 0..SITES.len() {
            wait_for(&mut s, |s| s.expansion.ready() == Some(slot));
            assert!(receive_request(&mut s).contains("welcomed"));
            wait_for(&mut s, |s| {
                s.expansion.families[slot].phase == Phase::Settled
            });
        }
        let clear = |p| !blocks(p, &s.expansion);
        for (i, a) in fields::CENTERS.iter().enumerate() {
            for b in &fields::CENTERS[..i] {
                assert!(a.distance(*b) > 3.0);
            }
        }
        for slot in 0..SITES.len() {
            for x in -2..=2 {
                for y in -1..=1 {
                    let p = fields::CENTERS[slot] + Vec2::new(x as f32 * 0.6, y as f32 * 0.65);
                    assert!(crate::world::walkable(p) && clear(p), "plot {slot} at {p}");
                }
            }
            for p in (0..GRAIN_UNITS)
                .map(|i| fields::grain_at(slot, i))
                .chain([fields::WORK[slot]])
            {
                assert!(
                    Route::plan_avoiding(door(slot), p, &|p| !clear(p)).is_some()
                        && Route::plan_avoiding(p, door(slot), &|p| !clear(p)).is_some(),
                    "plot {slot} at {p}"
                );
            }
        }
        let founding_grain = s.farm.grain;
        let mut saw_seed_on_road = [false; SITES.len()];
        let mut saw_food_on_road = [false; SITES.len()];
        let mut exact_roundtrip = false;
        s.household_routine = true;
        let dt = 0.125;
        for _ in 0..9500 {
            let winter = dt - s.calendar.advance(dt);
            advance_needs(&mut s, dt, winter);
            advance(&mut s, dt);
            assert!(s.expansion.valid(&s.logs, s.homestead.arrived));
            assert!(valid_supplies(&s));
            for (slot, f) in s.expansion.families.iter().enumerate() {
                if let Some(field) = &f.field {
                    assert!(field.valid(id_for(slot)));
                    saw_seed_on_road[slot] |= field.farm.seeds == SeedLocation::Carried;
                    saw_food_on_road[slot] |=
                        field.farm.seed_batches_saved > 0 && field.farm.count(Grain::Carried) > 0;
                }
            }
            if saw_food_on_road.iter().all(|seen| *seen) && !exact_roundtrip {
                let payload = serde_json::to_string(&s).unwrap();
                s = serde_json::from_str(&payload).unwrap();
                assert_eq!(serde_json::to_string(&s).unwrap(), payload);
                exact_roundtrip = true;
            }
            if s.expansion.families.iter().all(|f| {
                f.field
                    .as_ref()
                    .is_some_and(|field| field.farm.harvests >= 2)
            }) {
                break;
            }
        }
        assert!(exact_roundtrip && saw_seed_on_road.iter().all(|seen| *seen));
        assert_eq!(s.farm.grain, founding_grain);
        for (slot, f) in s.expansion.families.iter().enumerate() {
            let field = f.field.as_ref().unwrap();
            let id = id_for(slot);
            assert!(field.farm.harvests >= 2, "{field:?}");
            assert!(field.farm.seed_batches_saved >= 1);
            assert!(stores(&s.expansion, id).unwrap().food_used >= 3);
            // Equal small sack indices in two plots are not interchangeable.
            let mut corrupted = field.clone();
            corrupted.farm.grain[1] = Grain::Home(id_for((slot + 1) % SITES.len()));
            assert!(!corrupted.valid(id));
        }
    }

    #[test]
    fn both_settled_families_carry_owned_food_and_winter_fuel_without_taking_reserves() {
        use crate::{farming::GrainLocation as Grain, fishing::FishLocation as Fish};
        let (mut s, _) = test_village();
        for slot in 0..2 {
            wait_for(&mut s, |s| s.expansion.ready() == Some(slot));
            assert!(receive_request(&mut s).contains("welcomed"));
            wait_for(&mut s, |s| {
                s.expansion.families[slot].phase == Phase::Settled
            });
        }
        let residents = s.people.clone();
        let houses = s.logs.clone();
        let room = s.farm.grain.len();
        assert_eq!(room, 4);
        s.farm.grain = [Grain::Stored, Grain::Stored, Grain::Stored, Grain::Home(1)];
        s.fishery.fish[0] = Fish::PreservedStored;
        s.farm.harvests = 1;
        s.farm.seeds = crate::farming::SeedLocation::Sown;
        s.household_routine = true;
        wait_for(&mut s, |s| {
            crate::homestead::delivered_food(s, 3) == 1
                || s.expansion.families.iter().any(|f| f.supplies.is_some())
                    && s.farm.count(Grain::Carried) > 0
        });
        assert!(cargo(&s.expansion).any(|c| matches!(c, Cargo::Grain(_))));
        let payload = serde_json::to_string(&s).unwrap();
        s = serde_json::from_str(&payload).unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), payload);
        assert!(valid_supplies(&s));
        for slot in 0..2 {
            wait_for(&mut s, |s| {
                crate::homestead::delivered_food(s, id_for(slot)) == 1
            });
        }
        assert_eq!(s.farm.grain[0], Grain::Stored); // seed sack
        assert_eq!(s.farm.grain[3], Grain::Home(1)); // somebody else's pantry
        assert_eq!(s.fishery.fish[0], Fish::PreservedStored); // shared reserve
        s.household_routine = false;
        advance_needs(&mut s, 40., 0.);
        for id in 3..=4 {
            assert_eq!(s.farm.count(Grain::Consumed(id)), 1);
            assert_eq!(stores(&s.expansion, id).unwrap().food_used, 1);
        }
        assert_eq!(s.logs, houses);

        // Replenished stocks are real numbered logs from a legal woodland round.
        let mut worker = Worker::default();
        s.toggle_woodland();
        for _ in 0..12_000 {
            worker.advance(0.0625, &mut s);
            if s.stored() >= 5 {
                break;
            }
        }
        assert!(s.stored() >= 5);
        s.toggle_woodland();
        s.household.hearth.request();
        for _ in 0..30 {
            advance(&mut s, 0.125);
        }
        assert_eq!(cargo(&s.expansion).count(), 0); // F8 off
        s.household_routine = true;
        for id in 3..=4 {
            wait_for(&mut s, |s| s.count(LogLocation::Home(id)) == 1);
        }
        assert!(s.stored() >= s.timber_winter_need());
        advance_needs(&mut s, 0.125, 0.0);
        for id in 3..=4 {
            assert_eq!(s.count(LogLocation::Home(id)), 1);
        }
        advance_needs(&mut s, 40., 40.);
        for id in 3..=4 {
            assert_eq!(s.count(LogLocation::Burned(id)), 1);
            assert_eq!(stores(&s.expansion, id).unwrap().hearth.burned, 1);
        }
        assert!(valid_supplies(&s));
        let mut final_roster = serde_json::to_value(&s.people).unwrap();
        let birth = final_roster
            .as_object_mut()
            .unwrap()
            .remove(&crate::settlers::HOME_TWO_BORN.to_string())
            .unwrap();
        assert_eq!(birth["birth_year"], 2);
        // F8 enables water fetching for both founding farmstead 2 and
        // settled migrant partners. No other history or identity may change.
        for (slot, id) in (0..2)
            .map(|slot| (slot, s.expansion.member_ids(slot)[1]))
            .chain(std::iter::once((
                water::SECOND_HOME,
                crate::settlers::HOME_TWO_PARTNER,
            )))
        {
            let h = s
                .expansion
                .water_home(slot)
                .expect("automatic water record");
            assert!(h.delivered > 0);
            let person = &mut final_roster[id.to_string()];
            let deeds = person["deeds"].as_array_mut().expect("water deed");
            let before = deeds.len();
            deeds.retain(|d| d["kind"] != "BroughtWaterHome");
            assert_eq!(before, deeds.len() + 1);
            if deeds.is_empty() {
                person.as_object_mut().unwrap().remove("deeds");
            }
        }
        assert_eq!(final_roster, serde_json::to_value(&residents).unwrap());
    }
}
