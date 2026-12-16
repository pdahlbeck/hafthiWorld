//! Settlement logistics for the people who actually live at the migrant farmsteads.
use super::{Expansion, Family, Phase, door};
use crate::{
    farming::GrainLocation,
    fishing::FishLocation,
    household::Household,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Leg {
    Home,
    FetchingFood,
    FetchingWood,
    Delivering(Cargo),
    ReturningEmpty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SupplyOrder {
    Food,
    Firewood,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Supplies {
    pub household: Household,
    leg: Leg,
    handling: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manual: Option<SupplyOrder>,
}

impl Supplies {
    pub(super) fn new(id: u32) -> Self {
        Self {
            household: Household::for_id(id),
            leg: Leg::Home,
            handling: 0.,
            manual: None,
        }
    }

    pub(super) fn queue(&mut self, order: SupplyOrder) -> bool {
        if self.manual == Some(order) {
            return false;
        }
        self.manual = Some(order);
        true
    }

    pub(super) fn ready_manual(&self, s: &Settlement, own_food: usize) -> bool {
        let home = self.household.id;
        self.idle()
            && match self.manual {
                Some(SupplyOrder::Food) => {
                    crate::homestead::delivered_food(s, home) + own_food < FOOD_TARGET
                        && Self::next_food(s).is_some()
                }
                Some(SupplyOrder::Firewood) => {
                    s.count(LogLocation::Home(home)) < WOOD_TARGET && Self::next_wood(s).is_some()
                }
                None => false,
            }
    }

    pub(super) fn idle(&self) -> bool {
        self.leg == Leg::Home
    }

    pub(super) fn activity(&self) -> &'static str {
        match self.leg {
            Leg::Home => "Tending their own farmstead",
            Leg::FetchingFood => "Fetching food from the shared stores",
            Leg::FetchingWood => "Fetching firewood from the shared stores",
            Leg::Delivering(Cargo::Grain(_)) => "Carrying grain to the home pantry",
            Leg::Delivering(Cargo::Fish(_)) => "Carrying preserved fish to the home pantry",
            Leg::Delivering(Cargo::Wood(_)) => "Carrying firewood to the home rack",
            Leg::ReturningEmpty => "Returning home without supplies",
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
    ) {
        let id = self.household.id;
        match self.leg {
            Leg::Home => {
                if self.ready_manual(s, own_food) {
                    self.leg = match self.manual.expect("ready manual order") {
                        SupplyOrder::Food => Leg::FetchingFood,
                        SupplyOrder::Firewood => Leg::FetchingWood,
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
            Leg::FetchingFood | Leg::FetchingWood => {
                if family.position != STOCKPILE && !family.walk_to(STOCKPILE, dt, blocked) {
                    return;
                }
                self.handling += dt;
                if self.handling < HANDLING {
                    return;
                }
                self.handling = 0.;
                // Stock may be taken by another resident while we walk: check the real
                // store and reserve again before removing a single physical item.
                let cargo = if self.leg == Leg::FetchingFood {
                    Self::next_food(s)
                } else {
                    Self::next_wood(s)
                };
                match cargo {
                    Some(Cargo::Grain(i)) => s.farm.grain[i] = GrainLocation::Carried,
                    Some(Cargo::Fish(i)) => s.fishery.fish[i] = FishLocation::CarriedPreserved,
                    Some(Cargo::Wood(i)) => s.logs[i] = LogLocation::Carried,
                    None => {}
                }
                if cargo.is_some()
                    && self.manual.is_some_and(|order| {
                        matches!(
                            (order, self.leg),
                            (SupplyOrder::Food, Leg::FetchingFood)
                                | (SupplyOrder::Firewood, Leg::FetchingWood)
                        )
                    })
                {
                    self.manual = None;
                }
                self.leg = cargo.map_or(Leg::ReturningEmpty, Leg::Delivering);
            }
            Leg::Delivering(cargo) => {
                if !family.walk_to(door(slot), dt, blocked) {
                    return;
                }
                match cargo {
                    Cargo::Grain(i) => s.farm.grain[i] = GrainLocation::Home(id),
                    Cargo::Fish(i) => s.fishery.fish[i] = FishLocation::Home(id),
                    Cargo::Wood(i) => s.place_log(i, LogLocation::Home(id)),
                }
                self.leg = Leg::Home;
            }
            Leg::ReturningEmpty => {
                if family.walk_to(door(slot), dt, blocked) {
                    self.leg = Leg::Home;
                }
            }
        }
    }

    pub(super) fn valid(&self, id: u32) -> bool {
        let home = &self.household;
        home.id == id
            && !home.supply_ordered
            && !home.hearth.ordered
            && home.eggs_used == 0
            && home.milk_used == 0
            && home.game_used == 0
            && home.fish_used <= home.food_used
            && (0.0..=crate::household::RATION_SECONDS).contains(&home.next_use())
            && (0.0..=crate::hearth::FUEL_SECONDS).contains(&home.hearth.next_use())
            && (0.0..HANDLING).contains(&self.handling)
            && (self.handling == 0. || matches!(self.leg, Leg::FetchingFood | Leg::FetchingWood))
    }
}

pub(crate) fn advance_needs(s: &mut Settlement, dt: f64, winter: f64) {
    for f in &mut s.expansion.families {
        if let Some(supply) = &mut f.supplies {
            let home = &mut supply.household;
            if let Some(field) = &mut f.field {
                use crate::farming::GRAIN_UNITS;
                field.farm.grow((dt - winter).max(0.0));
                let mut both = [GrainLocation::Unproduced; GRAIN_UNITS * 2];
                both[..GRAIN_UNITS].copy_from_slice(&field.farm.grain);
                both[GRAIN_UNITS..].copy_from_slice(&s.farm.grain);
                home.advance_food(dt, &mut both, &mut s.fishery.fish);
                field.farm.grain.copy_from_slice(&both[..GRAIN_UNITS]);
                s.farm.grain.copy_from_slice(&both[GRAIN_UNITS..]);
            } else {
                home.advance_food(dt, &mut s.farm.grain, &mut s.fishery.fish);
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
        _ => true,
    }) && s.fishery.fish.iter().all(|f| match *f {
        FishLocation::Home(id) | FishLocation::Eaten(id) => owned(id),
        _ => true,
    })
}

pub(crate) fn is_carrying(expansion: &Expansion, id: u32) -> bool {
    super::member(id).is_some_and(|(slot, offset)| {
        offset == 0
            && expansion.families.get(slot).is_some_and(|f| {
                f.supplies
                    .as_ref()
                    .is_some_and(|supply| supply.cargo().is_some())
                    || f.field
                        .as_ref()
                        .is_some_and(super::fields::LocalField::carrying)
            })
    })
}
