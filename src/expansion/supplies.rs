//! Settlement logistics for the people who actually live at the migrant farmsteads.
use super::{Expansion, Family, Phase, door, walk_actor};
use crate::{
    farming::GrainLocation,
    fishing::FishLocation,
    household::Household,
    livestock::CraftLocation,
    simulation::{LogLocation, STOCKPILE, Settlement},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const FOOD_TARGET: usize = 1;
// One bundle per new home provides a buffer without monopolizing village timber.
const WOOD_TARGET: usize = 1;
const HANDLING: f64 = 0.75;
const SHARED_FOOD_RESERVE: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Cargo {
    Grain(usize),
    Fish(usize),
    Wood(usize),
    CraftWool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Leg {
    Home,
    FetchingFood,
    FetchingWood,
    FetchingCraft,
    Delivering(Cargo),
    ReturningEmpty,
    ReturningToYard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SupplyOrder {
    Food,
    Firewood,
    CraftWool,
}

fn is_false(x: &bool) -> bool {
    !*x
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PartnerTrip {
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    facing: f32,
    route: Option<crate::woodland::Route>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Supplies {
    pub household: Household,
    leg: Leg,
    handling: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manual: Option<SupplyOrder>,
    #[serde(default, skip_serializing_if = "is_false")]
    manual_partner: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    partner: Option<PartnerTrip>,
}

impl Supplies {
    pub(super) fn new(id: u32) -> Self {
        Self {
            household: Household::for_id(id),
            leg: Leg::Home,
            handling: 0.,
            manual: None,
            manual_partner: false,
            partner: None,
        }
    }

    pub(super) fn queue(&mut self, order: SupplyOrder, partner: bool) -> bool {
        if self.manual == Some(order) && self.manual_partner == partner {
            return false;
        }
        self.manual = Some(order);
        self.manual_partner = partner;
        true
    }

    pub(super) fn ready_manual(
        &self,
        s: &Settlement,
        own_food: usize,
        partner_available: bool,
    ) -> bool {
        self.manual.is_some_and(|order| {
            self.manual_wait(order, s, own_food, partner_available)
                .is_none()
        })
    }

    fn manual_wait(
        &self,
        order: SupplyOrder,
        s: &Settlement,
        own_food: usize,
        partner_available: bool,
    ) -> Option<&'static str> {
        let home = self.household.id;
        if !self.idle() {
            return Some("supply trip in progress");
        }
        if self.manual_partner && !partner_available {
            return Some("fish salting in progress");
        }
        match order {
            SupplyOrder::Food
                if crate::homestead::delivered_food(s, home) + own_food >= FOOD_TARGET =>
            {
                Some("home pantry stocked")
            }
            SupplyOrder::Food if Self::next_food(s).is_none() => Some("no shared food surplus"),
            SupplyOrder::Firewood if s.count(LogLocation::Home(home)) >= WOOD_TARGET => {
                Some("home wood rack stocked")
            }
            SupplyOrder::Firewood if Self::next_wood(s).is_none() => Some("no spare firewood"),
            SupplyOrder::CraftWool => match s.flock.craft_location() {
                None => Some("waiting for sheep shearing"),
                Some(CraftLocation::Ground) => None,
                Some(CraftLocation::Reserved(_) | CraftLocation::Carried(_)) => {
                    Some("another craft wool trip underway")
                }
                Some(CraftLocation::Home(_)) => Some("craft wool already at a farm"),
            },
            _ => None,
        }
    }

    fn fetching_manual(&self) -> bool {
        self.manual_partner == self.partner_away()
            && matches!(
                (self.manual, self.leg),
                (Some(SupplyOrder::Food), Leg::FetchingFood)
                    | (Some(SupplyOrder::Firewood), Leg::FetchingWood)
                    | (Some(SupplyOrder::CraftWool), Leg::FetchingCraft)
            )
    }

    pub(super) fn queued_work(
        &self,
        s: &Settlement,
        own_food: usize,
        selected_partner: bool,
        salter_is_grower: bool,
        partner_available: bool,
        field_work: bool,
    ) -> Option<(&'static str, Option<&'static str>)> {
        let order = self.manual?;
        if self.manual_partner != selected_partner || self.fetching_manual() {
            return None;
        }
        let wait = if salter_is_grower {
            Some("fish salting in progress")
        } else if self.idle() && field_work {
            Some("farm field work in progress")
        } else {
            self.manual_wait(order, s, own_food, partner_available)
        };
        let label = match order {
            SupplyOrder::Food => "bring food",
            SupplyOrder::Firewood => "bring firewood",
            SupplyOrder::CraftWool => "gather craft wool",
        };
        Some((label, wait))
    }

    pub(super) fn idle(&self) -> bool {
        self.leg == Leg::Home
    }

    pub(super) fn manual_partner_pending(&self) -> bool {
        self.manual_partner && self.manual.is_some()
    }

    pub(super) fn partner_away(&self) -> bool {
        self.partner.is_some()
    }

    pub(super) fn carrier_offset(&self) -> usize {
        usize::from(self.partner_away())
    }

    pub(super) fn actor_at(&self, family: &Family) -> (Vec2, f32) {
        self.partner
            .as_ref()
            .map_or((family.position, family.facing), |p| (p.position, p.facing))
    }

    fn walk_to(
        &mut self,
        family: &mut Family,
        to: Vec2,
        dt: f64,
        blocked: &impl Fn(Vec2) -> bool,
    ) -> bool {
        if let Some(p) = &mut self.partner {
            walk_actor(
                &mut p.position,
                &mut p.facing,
                &mut p.route,
                to,
                dt,
                blocked,
            )
        } else {
            family.walk_to(to, dt, blocked)
        }
    }

    fn yard_position(family: &Family, slot: usize) -> Vec2 {
        family.yard.pose(1).position + door(slot) - crate::homestead::DOOR
    }

    pub(super) fn partner_pose(&self) -> Option<crate::settlers::Pose> {
        let p = self.partner.as_ref()?;
        Some(crate::settlers::Pose {
            position: p.position,
            yaw: p.facing,
            scale: super::PARTNER_SCALE,
            stride: if p.route.is_some() {
                (p.position.x * 7. + p.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: self.activity(),
        })
    }

    pub(super) fn activity(&self) -> &'static str {
        match self.leg {
            Leg::Home => "Tending their own farmstead",
            Leg::FetchingFood => "Fetching food from the shared stores",
            Leg::FetchingWood => "Fetching firewood from the shared stores",
            Leg::FetchingCraft => "Walking to the sheepfold for craft wool",
            Leg::Delivering(Cargo::Grain(_)) => "Carrying grain to the home pantry",
            Leg::Delivering(Cargo::Fish(_)) => "Carrying preserved fish to the home pantry",
            Leg::Delivering(Cargo::Wood(_)) => "Carrying firewood to the home rack",
            Leg::Delivering(Cargo::CraftWool) => "Carrying craft wool to the farm",
            Leg::ReturningEmpty => "Returning home without supplies",
            Leg::ReturningToYard => "Walking back to the yard",
        }
    }

    pub(super) fn cargo(&self) -> Option<Cargo> {
        match self.leg {
            Leg::Delivering(cargo) => Some(cargo),
            _ => None,
        }
    }

    fn next_food(s: &Settlement) -> Option<Cargo> {
        let grain = s
            .farm
            .grain
            .iter()
            .enumerate()
            .filter(|(i, g)| **g == GrainLocation::Stored && s.wanted_seed_sack() != Some(*i));
        let fish = s
            .fishery
            .fish
            .iter()
            .enumerate()
            .filter(|(_, f)| **f == FishLocation::PreservedStored);
        let mut available = grain
            .map(|(i, _)| Cargo::Grain(i))
            .chain(fish.map(|(i, _)| Cargo::Fish(i)));
        let first = available.next()?;
        (available.take(SHARED_FOOD_RESERVE).count() == SHARED_FOOD_RESERVE).then_some(first)
    }

    fn next_wood(s: &Settlement) -> Option<Cargo> {
        // Never take timber reserved for a building or the last bundle an older home requested.
        let reserve = s.timber_build_need() + s.timber_winter_need();
        if s.stored() <= reserve {
            return None;
        }
        s.logs
            .iter()
            .position(|&l| l == LogLocation::Stored)
            .map(Cargo::Wood)
    }

    pub(super) fn advance(
        &mut self,
        family: &mut Family,
        slot: usize,
        dt: f64,
        s: &mut Settlement,
        blocked: &impl Fn(Vec2) -> bool,
        food_turn: bool,
        own_food: usize,
        available_partner: Option<u32>,
    ) {
        let id = self.household.id;
        match self.leg {
            Leg::Home => {
                if self.ready_manual(s, own_food, available_partner.is_some()) {
                    if self.manual == Some(SupplyOrder::CraftWool) {
                        let at = if self.manual_partner {
                            Self::yard_position(family, slot)
                        } else {
                            family.position
                        };
                        let Some(drop) = s.flock.craft_wool_at() else {
                            return;
                        };
                        if crate::woodland::Route::plan_avoiding(at, drop, blocked).is_none()
                            || crate::woodland::Route::plan_avoiding(drop, door(slot), blocked)
                                .is_none()
                            || !s.flock.reserve_craft(id)
                        {
                            return;
                        }
                    }
                    if self.manual_partner {
                        let position = Self::yard_position(family, slot);
                        self.partner = Some(PartnerTrip {
                            position,
                            facing: family.yard.pose(1).yaw,
                            route: None,
                        });
                    }
                    self.leg = match self.manual.expect("ready manual order") {
                        SupplyOrder::Food => Leg::FetchingFood,
                        SupplyOrder::Firewood => Leg::FetchingWood,
                        SupplyOrder::CraftWool => Leg::FetchingCraft,
                    };
                    return;
                }
                if !s.household_routine {
                    return;
                }
                if food_turn && Self::next_food(s).is_some() {
                    self.leg = Leg::FetchingFood;
                } else if s.count(LogLocation::Home(id)) < WOOD_TARGET
                    && Self::next_wood(s).is_some()
                {
                    self.leg = Leg::FetchingWood;
                }
            }
            Leg::FetchingFood | Leg::FetchingWood | Leg::FetchingCraft => {
                let target = if self.leg == Leg::FetchingCraft {
                    s.flock
                        .craft_wool_at()
                        .expect("reserved craft wool remains at fold")
                } else {
                    STOCKPILE
                };
                if self.actor_at(family).0 != target && !self.walk_to(family, target, dt, blocked) {
                    return;
                }
                self.handling += dt;
                if self.handling < HANDLING {
                    return;
                }
                self.handling = 0.;
                // Stock may be taken by another resident while we walk: check the real
                // store and reserve again before removing a single physical item.
                let cargo = match self.leg {
                    Leg::FetchingFood => Self::next_food(s),
                    Leg::FetchingCraft => s.flock.pickup_craft(id).then_some(Cargo::CraftWool),
                    _ => Self::next_wood(s),
                };
                match cargo {
                    Some(Cargo::Grain(i)) => s.farm.grain[i] = GrainLocation::Carried,
                    Some(Cargo::Fish(i)) => s.fishery.fish[i] = FishLocation::CarriedPreserved,
                    Some(Cargo::Wood(i)) => s.logs[i] = LogLocation::Carried,
                    Some(Cargo::CraftWool) | None => {}
                }
                if cargo.is_some() && self.fetching_manual() {
                    self.manual = None;
                    self.manual_partner = false;
                }
                self.leg = cargo.map_or(Leg::ReturningEmpty, Leg::Delivering);
            }
            Leg::Delivering(cargo) => {
                if !self.walk_to(family, door(slot), dt, blocked) {
                    return;
                }
                match cargo {
                    Cargo::Grain(i) => s.farm.grain[i] = GrainLocation::Home(id),
                    Cargo::Fish(i) => s.fishery.fish[i] = FishLocation::Home(id),
                    Cargo::Wood(i) => s.place_log(i, LogLocation::Home(id)),
                    Cargo::CraftWool => s.flock.deliver_craft(id),
                }
                self.leg = if self.partner_away() {
                    if let Some(partner) = available_partner {
                        s.people.record(
                            partner,
                            s.calendar.date(),
                            crate::people::DeedKind::BroughtHomeSupplies,
                        );
                    }
                    Leg::ReturningToYard
                } else {
                    Leg::Home
                };
            }
            Leg::ReturningEmpty | Leg::ReturningToYard => {
                let to = if self.partner_away() {
                    Self::yard_position(family, slot)
                } else {
                    door(slot)
                };
                if self.walk_to(family, to, dt, blocked) {
                    self.leg = Leg::Home;
                    self.partner = None;
                }
            }
        }
    }

    pub(super) fn craft_work_valid(&self, family: &Family) -> bool {
        let weaving = |offset: usize| {
            family
                .skills
                .is_some_and(|skills| skills[offset] == super::Skill::Weaving)
        };
        (self.manual != Some(SupplyOrder::CraftWool) || weaving(usize::from(self.manual_partner)))
            && (!matches!(
                self.leg,
                Leg::FetchingCraft | Leg::Delivering(Cargo::CraftWool)
            ) || weaving(self.carrier_offset()))
    }

    pub(super) fn craft_claim(&self) -> Option<CraftLocation> {
        match self.leg {
            Leg::FetchingCraft => Some(CraftLocation::Reserved(self.household.id)),
            Leg::Delivering(Cargo::CraftWool) => Some(CraftLocation::Carried(self.household.id)),
            _ => None,
        }
    }

    pub(super) fn valid(&self, id: u32) -> bool {
        let home = &self.household;
        (!self.manual_partner || self.manual.is_some())
            && (self.leg != Leg::ReturningToYard || self.partner_away())
            && self.partner.as_ref().is_none_or(|p| {
                !self.idle()
                    && p.facing.is_finite()
                    && crate::world::walkable(p.position)
                    && p.route.as_ref().is_none_or(crate::woodland::Route::valid)
            })
            && home.id == id
            && !home.supply_ordered
            && !home.hearth.ordered
            && home
                .fish_used
                .saturating_add(home.game_used)
                .saturating_add(home.eggs_used)
                .saturating_add(home.milk_used)
                .saturating_add(home.tax_used)
                <= home.food_used
            && (0.0..=crate::household::RATION_SECONDS).contains(&home.next_use())
            && (0.0..=crate::hearth::FUEL_SECONDS).contains(&home.hearth.next_use())
            && (0.0..HANDLING).contains(&self.handling)
            && (self.handling == 0.
                || matches!(
                    self.leg,
                    Leg::FetchingFood | Leg::FetchingWood | Leg::FetchingCraft
                ))
    }
}

pub(crate) fn advance_needs(s: &mut Settlement, dt: f64, winter: f64) {
    for f in &mut s.expansion.families {
        if let Some(supply) = &mut f.supplies {
            let home = &mut supply.household;
            let poultry = s
                .expansion
                .local_poultry
                .iter_mut()
                .find(|p| super::id_for(p.slot) == home.id)
                .and_then(|p| p.flock.as_mut());
            let mut dairy = super::herds::OwnedMilk {
                herds: &mut s.expansion.herds,
                home: home.id,
            };
            if let Some(field) = &mut f.field {
                use crate::farming::GRAIN_UNITS;
                field.farm.grow((dt - winter).max(0.0));
                let mut both = [GrainLocation::Unproduced; GRAIN_UNITS * 2];
                both[..GRAIN_UNITS].copy_from_slice(&field.farm.grain);
                both[GRAIN_UNITS..].copy_from_slice(&s.farm.grain);
                super::skiffs::eat_home(
                    home,
                    dt,
                    &mut both,
                    &mut s.fishery.fish,
                    &mut s.expansion.skiffs,
                    &mut s.expansion.hunters,
                    poultry,
                    &mut dairy,
                    &mut s.expansion.visits,
                );
                field.farm.grain.copy_from_slice(&both[..GRAIN_UNITS]);
                s.farm.grain.copy_from_slice(&both[GRAIN_UNITS..]);
            } else {
                super::skiffs::eat_home(
                    home,
                    dt,
                    &mut s.farm.grain,
                    &mut s.fishery.fish,
                    &mut s.expansion.skiffs,
                    &mut s.expansion.hunters,
                    poultry,
                    &mut dairy,
                    &mut s.expansion.visits,
                );
            }
            home.hearth.advance(winter, home.id, &mut s.logs);
        }
    }
}

pub(crate) fn cargo(expansion: &Expansion) -> impl Iterator<Item = Cargo> + '_ {
    expansion
        .families
        .iter()
        .filter_map(|f| f.supplies.as_ref()?.cargo())
        .chain(expansion.workshop_cargo())
        .chain(expansion.forester_cargo())
        .chain(expansion.smithy_cargo())
        .chain(expansion.poultry_cargo())
        .chain(expansion.pasture_cargo())
        .chain(expansion.herd_cargo())
}

pub(crate) fn carrier(expansion: &Expansion, item: Cargo) -> Option<Vec2> {
    expansion
        .families
        .iter()
        .find_map(|f| (f.supplies.as_ref()?.cargo() == Some(item)).then_some(f.position))
}

pub fn stores(expansion: &Expansion, id: u32) -> Option<&Household> {
    let slot = super::slot_for(id)?;
    let f = expansion.families.get(slot)?;
    (f.phase == Phase::Settled).then_some(&f.supplies.as_ref()?.household)
}

pub fn pantry_position(id: u32, slot: usize) -> Vec2 {
    door(super::slot_for(id).expect("known migrant farmstead"))
        + Vec2::new(-1.28 + (slot % 3) as f32 * 0.26, 0.12)
}

pub fn fuel_position(id: u32, slot: usize) -> Vec3 {
    let p = door(super::slot_for(id).expect("known migrant farmstead"))
        + Vec2::new(1.0 + (slot % 3) as f32 * 0.25, 0.);
    Vec3::new(p.x, crate::landscape::height(p) + 0.28, p.y)
}

pub(crate) fn valid_supplies(s: &Settlement) -> bool {
    let owned = |id| id < 3 || stores(&s.expansion, id).is_some();
    let claims: Vec<_> = s
        .expansion
        .families
        .iter()
        .filter_map(|f| f.supplies.as_ref()?.craft_claim())
        .collect();
    let matches_craft = match s.flock.craft_location() {
        Some(loc @ (CraftLocation::Reserved(_) | CraftLocation::Carried(_))) => {
            claims.as_slice() == [loc]
        }
        Some(CraftLocation::Home(id)) => {
            claims.is_empty()
                && stores(&s.expansion, id).is_some()
                && super::slot_for(id).is_some_and(|slot| {
                    s.expansion.member_ids(slot)[..2]
                        .iter()
                        .any(|&person| s.expansion.can_order_craft(person))
                })
        }
        _ => claims.is_empty(),
    };
    if !matches_craft {
        return false;
    }
    for (slot, f) in s.expansion.families.iter().enumerate() {
        let id = super::id_for(slot);
        // The shared supply job has a one-portion target. Owned grain
        // does not occupy that delivery slot: a local crop can bring home
        // its three food sacks (the fourth is reserved as next seed).
        if crate::homestead::delivered_food(s, id) > FOOD_TARGET
            || f.field
                .as_ref()
                .is_some_and(|field| field.food(id) >= crate::farming::GRAIN_UNITS)
            || s.count(LogLocation::Home(id)) > WOOD_TARGET
        {
            return false;
        }
        if let Some(Cargo::Fish(i)) = f.supplies.as_ref().and_then(Supplies::cargo)
            && s.fishery.fish.get(i) != Some(&FishLocation::CarriedPreserved)
        {
            return false;
        }
    }
    s.logs.iter().all(|l| match *l {
        LogLocation::Home(id) | LogLocation::Burned(id) => owned(id),
        _ => true,
    }) && s.farm.grain.iter().all(|g| match *g {
        GrainLocation::Home(id) | GrainLocation::Consumed(id) => owned(id),
        GrainLocation::Brewing(_) | GrainLocation::Brewed(_) | GrainLocation::Taxed => false,
        _ => true,
    }) && s.fishery.fish.iter().all(|f| match *f {
        FishLocation::Home(id) | FishLocation::Eaten(id) => owned(id),
        _ => true,
    })
}

pub(crate) fn is_carrying(expansion: &Expansion, id: u32) -> bool {
    expansion.gift_carrying(id)
        || expansion.tax_carrying(id)
        || expansion.herd_holds_bucket(id)
        || expansion.herd_carries_log(id)
        || expansion.water_holds_bucket(id)
        || expansion.pasture_carrying(id)
        || expansion.poultry_carrying(id)
        || expansion.smithy_carrying(id)
        || expansion.hunt_carrying(id)
        || expansion.skiff_carrying(id)
        || expansion.textile_carrying(id)
        || expansion.workshop_carrying(id)
        || super::member(id).is_some_and(|(slot, offset)| {
            expansion.member_ids(slot)[offset] == id
                && expansion.families.get(slot).is_some_and(|f| {
                    f.supplies
                        .as_ref()
                        .is_some_and(|s| s.carrier_offset() == offset && s.cargo().is_some())
                        || (offset == 0
                            && f.field
                                .as_ref()
                                .is_some_and(super::fields::LocalField::carrying))
                })
        })
}
