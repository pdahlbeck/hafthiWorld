//! Named village crafts. Basic boats are a general adult job; a specialist
//! builds faster. Workshops and their products retain independent material IDs.
use super::{Expansion, Skill, blocks, door, id_for, member, walk_actor};
use crate::{
    farming::{GrainLocation as G, SeedLocation},
    people::DeedKind,
    settlers::Pose,
    simulation::{LogLocation as L, STOCKPILE, Settlement},
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const TIMBER: usize = 2;
const BUILD_TIME: f64 = 10.;
const BASIC_BUILD_TIME: f64 = 16.;
// Original specialist projects retain their person-ID keys in old saves.
// A basic hull has its own ledger key so it cannot consume a brewer's
// workshop slot or collide with the timber already installed there.
const BASIC_BOAT_BASE: u32 = 1 << 16;
fn project_key(id: u32, kind: Trade, skill: Option<Skill>) -> u32 {
    if kind == Trade::Boat && skill != Some(Skill::Boatbuilding) {
        BASIC_BOAT_BASE + id
    } else {
        id
    }
}
const BREW_TIME: f64 = 12.;
pub(crate) const ALE_CAPACITY: usize = 3;
const ALE_OCCASION: f64 = 48.;
fn is_zero(v: &usize) -> bool {
    *v == 0
}
fn is_zero_time(v: &f64) -> bool {
    *v == 0.
}
pub fn ale_store_position(slot: usize) -> Vec2 {
    door(slot) + Vec2::new(0.55, 0.65)
}
// Stop next to the keg, not at its centre, when placing it on the ground.
fn ale_drop_access(slot: usize) -> Vec2 {
    ale_store_position(slot) + Vec2::new(0., 0.48)
}
fn is_false(value: &bool) -> bool {
    !*value
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) enum Trade {
    Boat,
    Brewery,
}
impl Trade {
    fn skill(self) -> Skill {
        match self {
            Self::Boat => Skill::Boatbuilding,
            Self::Brewery => Skill::Brewing,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Waiting,
    FetchWood,
    CarryWood,
    Assemble,
    Back,
    AwaitGrain,
    FetchGrain,
    CarryGrain,
    Brew,
    FetchAle,
    CarryAle,
    Done,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Workshop {
    pub id: u32,
    pub kind: Trade,
    #[serde(with = "crate::session::vector")]
    pub site: Vec2,
    leg: Leg,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    elapsed: f64,
    pub wood: usize,
    pub built: bool,
    pub beer: bool,
    timber_cargo: Option<usize>,
    // The local grain slot and actual harvest generation, not a created sack.
    grain: Option<(usize, u64)>,
    // The original batch keeps its legacy identity forever. Extra vessels
    // use distinct source slots/generations, including after a later harvest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra_ale: Vec<(usize, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repeat_grain: Option<(usize, u64)>,
    #[serde(default, skip_serializing_if = "is_false")]
    repeat_brew: bool,
    // FIFO batch indices into completed_grain: used < delivered < produced.
    // The active CarryAle leg owns exactly the next undelivered batch.
    #[serde(default, skip_serializing_if = "is_zero")]
    ale_delivered: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    ale_used: usize,
    #[serde(default, skip_serializing_if = "is_zero_time")]
    ale_elapsed: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    serve_ale: bool,
}
impl Workshop {
    pub(super) fn actor(&self) -> u32 {
        self.id.checked_sub(BASIC_BOAT_BASE).unwrap_or(self.id)
    }
    fn produced_ale(&self) -> usize {
        usize::from(self.beer) + self.extra_ale.len()
    }
    fn ale_count(&self) -> usize {
        self.produced_ale()
            .saturating_sub(self.ale_delivered)
            .saturating_sub(usize::from(self.leg == Leg::CarryAle))
    }
    fn outstanding_ale(&self) -> usize {
        self.produced_ale().saturating_sub(self.ale_used)
    }
    fn home_ale(&self) -> usize {
        self.ale_delivered.saturating_sub(self.ale_used)
    }
    fn pantry_reserved(&self) -> bool {
        self.home_ale() > 0 || matches!(self.leg, Leg::FetchAle | Leg::CarryAle)
    }
    fn ale_pickup(&self, e: &Expansion) -> Vec2 {
        let front = self.site + Vec2::new(0., 1.90);
        let blocked = |p| blocks(p, e) || super::water::footprint(p);
        if crate::world::walkable(front) && !blocked(front) {
            front
        } else {
            self.workpoint()
        }
    }
    fn consume_ale(&mut self, dt: f64) {
        if self.home_ale() == 0 {
            return;
        }
        self.ale_elapsed += dt;
        if self.ale_elapsed >= ALE_OCCASION {
            self.ale_used += 1;
            self.ale_elapsed = 0.;
        }
    }
    fn keg_batch(&self, n: u8) -> Option<usize> {
        (self.ale_used..self.produced_ale()).find(|i| i % ALE_CAPACITY == n as usize)
    }
    fn completed_grain(&self) -> impl Iterator<Item = (usize, u64)> + '_ {
        self.grain
            .filter(|_| self.beer)
            .into_iter()
            .chain(self.extra_ale.iter().copied())
    }
    fn carried_grain(&self) -> Option<(usize, u64)> {
        if self.beer {
            self.repeat_grain
        } else {
            self.grain
        }
    }
    fn wants_grain(&self) -> bool {
        self.kind == Trade::Brewery
            && self.built
            && (self.leg == Leg::AwaitGrain
                || (self.leg == Leg::Done
                    && self.repeat_brew
                    && self.outstanding_ale() < ALE_CAPACITY))
    }
    fn build_time(&self) -> f64 {
        if self.id >= BASIC_BOAT_BASE {
            BASIC_BUILD_TIME
        } else {
            BUILD_TIME
        }
    }
    pub(super) fn active(&self) -> bool {
        !matches!(self.leg, Leg::Waiting | Leg::AwaitGrain | Leg::Done)
    }
    fn workpoint(&self) -> Vec2 {
        self.site + Vec2::new(1.55, 0.)
    }
    fn walk(&mut self, to: Vec2, dt: f64, e: &Expansion) -> bool {
        let carrying_ale = matches!(self.leg, Leg::FetchAle | Leg::CarryAle);
        walk_actor(
            &mut self.position,
            &mut self.facing,
            &mut self.route,
            to,
            dt,
            &|p| {
                blocks(p, e)
                    || (carrying_ale && super::water::footprint(p))
                    || [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                        .iter()
                        .any(|d| !crate::world::walkable(p + *d * 0.075))
            },
        )
    }
    fn state(&mut self, leg: Leg) {
        self.leg = leg;
        self.elapsed = 0.;
        self.route = None;
    }
    fn status(&self) -> &'static str {
        match self.leg {
            Leg::Waiting if self.kind == Trade::Boat => "Queued: boat timber and a free worker",
            Leg::Waiting => "Queued: workshop timber and a free worker",
            Leg::FetchWood => "Walking to fetch workshop timber",
            Leg::CarryWood => "Carrying workshop timber",
            Leg::Assemble if self.kind == Trade::Boat => "Building the boat on trestles",
            Leg::Assemble => "Assembling the brew house",
            Leg::Back => "Returning from the workshop",
            Leg::AwaitGrain => "Brew house ready; waiting for surplus home grain",
            Leg::FetchGrain => "Fetching surplus grain at home",
            Leg::CarryGrain => "Carrying grain to the brew house",
            Leg::Brew => "Brewing a batch at the brew house",
            Leg::FetchAle => "Walking to collect a finished ale keg",
            Leg::CarryAle => "Carrying a finished ale keg home",
            Leg::Done if self.kind == Trade::Boat => "Boat complete on its trestles",
            Leg::Done if self.ale_count() == ALE_CAPACITY => "Brew house: ale store full",
            Leg::Done if self.outstanding_ale() == ALE_CAPACITY => {
                "Brew house: all ale vessels in use"
            }
            Leg::Done if self.serve_ale && self.home_ale() > 0 => {
                "Brew house: waiting for room at home"
            }
            Leg::Done if self.repeat_brew => "Brew house: waiting for surplus home grain",
            Leg::Done if self.ale_count() > 1 => "Brew house: ale batches ready",
            Leg::Done if self.ale_count() == 1 => "Brew house: one batch of ale ready",
            Leg::Done => "Brew house: waiting for another batch",
        }
    }
    pub(super) fn footprint(&self, p: Vec2) -> bool {
        let d = (p - self.site).abs();
        d.x < 1.05 && d.y < 1.7
    }
    pub(super) fn takes_space(&self) -> bool {
        self.wood > 0
    }
}
pub(super) fn spare_timber(s: &Settlement) -> bool {
    s.stored() > s.timber_build_need() + s.timber_winter_need()
}
fn local_grain(e: &Expansion, id: u32) -> Option<(usize, u64)> {
    let (slot, _) = member(id)?;
    let f = e.families.get(slot)?.field.as_ref()?;
    let home = id_for(slot);
    // Always retain one real food portion and the field's committed seed.
    if f.food(home) < 2 || f.farm.seeds != SeedLocation::Stored {
        return None;
    }
    let i = f.farm.grain.iter().position(|&g| g == G::Home(home))?;
    Some((i, f.farm.harvests))
}

pub(super) fn site_clear(e: &Expansion, site: Vec2) -> bool {
    // All future family plots and fields retain their room. Keep the two
    // existing landings, shared store, paths and other workshop sites clear.
    !super::water::reserved(site, 1.8)
        && !e.textile_site_reserved(site, 1.8)
        && !e.herd_site_reserved(site, 1.8)
        && !e.poultry_site_reserved(site)
        && !e.pasture_site_reserved(site, 1.8)
        && !super::SITES
            .iter()
            .any(|q| (site - *q).abs().x < 3.2 && (site - *q).abs().y < 3.8)
        && !super::fields::CENTERS
            .iter()
            .any(|q| (site - *q).abs().x < 3.0 && (site - *q).abs().y < 3.0)
        && ![
            STOCKPILE,
            crate::fishing_boat::PIER_START,
            crate::homestead::GATE,
            crate::trade::TRADE_WORK,
            super::VISITOR_STOP,
        ]
        .iter()
        .any(|q| q.distance(site) < 3.0)
        && !e.workshops.iter().any(|j| j.site.distance(site) < 4.0)
        && e.smithy
            .as_ref()
            .is_none_or(|j| j.site.distance(site) >= 4.)
        && (-2..=2).all(|x| {
            (-3..=3).all(|z| {
                let p = site + Vec2::new(x as f32 * 0.55, z as f32 * 0.55);
                crate::world::walkable(p) && !blocks(p, e)
            })
        })
        && crate::world::walkable(site + Vec2::new(1.55, 0.))
}
fn find_site(e: &Expansion, id: u32, kind: Trade) -> Option<Vec2> {
    let (slot, _) = member(id)?;
    let home = door(slot);
    let mut candidates = Vec::new();
    if kind == Trade::Boat {
        for x in (-34..=10).step_by(2) {
            let x = x as f32;
            candidates.push(Vec2::new(x, crate::landscape::shoreline(x) - 2.55));
        }
    } else {
        for x in -34..=-9 {
            for z in -11..=4 {
                candidates.push(Vec2::new(x as f32, z as f32));
            }
        }
    }
    candidates.sort_by(|a, b| {
        a.distance_squared(home)
            .total_cmp(&b.distance_squared(home))
    });
    candidates.into_iter().find(|&site| {
        if !site_clear(e, site) {
            return false;
        }
        let work = site + Vec2::new(1.55, 0.);
        let obstacle = |p: Vec2| {
            blocks(p, e) || {
                let d = (p - site).abs();
                d.x < 1.05 && d.y < 1.7
            }
        };
        Route::plan_avoiding(STOCKPILE, work, obstacle).is_some()
            && Route::plan_avoiding(work, home, obstacle).is_some()
    })
}

impl Expansion {
    pub(crate) fn can_order_workshop(&self, id: u32, kind: Trade) -> bool {
        self.resident_adult_slot(id).is_some()
            && (kind == Trade::Boat || self.skill_of(id) == Some(kind.skill()))
            && !self
                .workshops
                .iter()
                .any(|j| j.actor() == id && j.kind == kind)
    }
    pub(crate) fn order_workshop(&mut self, id: u32, kind: Trade) -> bool {
        if !self.can_order_workshop(id, kind) {
            return false;
        }
        let Some(site) = find_site(self, id, kind) else {
            return false;
        };
        let (slot, _) = member(id).unwrap();
        let home = door(slot);
        self.workshops.push(Workshop {
            id: project_key(id, kind, self.skill_of(id)),
            kind,
            site,
            leg: Leg::Waiting,
            position: home,
            home,
            facing: 0.,
            route: None,
            elapsed: 0.,
            wood: 0,
            built: false,
            beer: false,
            timber_cargo: None,
            grain: None,
            extra_ale: Vec::new(),
            repeat_grain: None,
            repeat_brew: false,
            ale_delivered: 0,
            ale_used: 0,
            ale_elapsed: 0.,
            serve_ale: false,
        });
        true
    }
    pub(crate) fn can_repeat_brew(&self, id: u32) -> bool {
        self.workshops.iter().any(|j| {
            j.actor() == id
                && j.kind == Trade::Brewery
                && j.beer
                && (j.outstanding_ale() < ALE_CAPACITY || j.serve_ale || j.repeat_brew)
        })
    }
    pub(crate) fn repeat_brewing(&mut self, id: u32) -> &'static str {
        if !self.can_repeat_brew(id) {
            return "A finished first batch and room for ale are required.";
        }
        let job = self
            .workshops
            .iter_mut()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery)
            .unwrap();
        job.repeat_brew = !job.repeat_brew;
        if job.repeat_brew {
            "Repeat brewing enabled; waits for actual surplus grain and a free brewer."
        } else {
            "Repeat brewing paused; the current load will be finished."
        }
    }
    pub(crate) fn pause_brew_repeat(&mut self, id: u32) {
        if let Some(j) = self
            .workshops
            .iter_mut()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery)
        {
            j.repeat_brew = false;
        }
    }
    pub(crate) fn can_serve_ale(&self, id: u32) -> bool {
        self.workshops
            .iter()
            .any(|j| j.actor() == id && j.kind == Trade::Brewery && j.beer)
    }
    pub(crate) fn serve_ale(&mut self, id: u32) -> &'static str {
        if !self.can_serve_ale(id) {
            return "A finished brew house and a named brewer are required.";
        }
        let j = self
            .workshops
            .iter_mut()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery)
            .unwrap();
        j.serve_ale = !j.serve_ale;
        if j.serve_ale {
            "Ale deliveries enabled; real stored kegs will be taken home one at a time."
        } else {
            "Ale deliveries paused; any keg already being collected will be delivered."
        }
    }
    pub(crate) fn pause_ale_deliveries(&mut self, id: u32) {
        if let Some(j) = self
            .workshops
            .iter_mut()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery)
        {
            j.serve_ale = false;
        }
    }
    pub(crate) fn ale_home_status(&self, id: u32) -> Option<(usize, usize, bool)> {
        self.workshops
            .iter()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery && j.built)
            .map(|j| (j.home_ale(), j.ale_used, j.serve_ale))
    }
    pub(crate) fn household_ale(&self, home: u32) -> (usize, usize) {
        self.workshops
            .iter()
            .filter(|j| member(j.actor()).is_some_and(|(slot, _)| id_for(slot) == home))
            .fold((0, 0), |(stored, used), j| {
                (stored + j.home_ale(), used + j.ale_used)
            })
    }
    pub(crate) fn ale_carrying(&self, id: u32) -> bool {
        self.workshops
            .iter()
            .any(|j| j.actor() == id && j.leg == Leg::CarryAle)
    }
    pub(crate) fn ale_stock(&self, id: u32) -> Option<(usize, bool)> {
        self.workshops
            .iter()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery && j.built)
            .map(|j| (j.ale_count(), j.repeat_brew))
    }
    pub(super) fn brew_surplus_needed(&self, slot: usize) -> bool {
        self.workshops
            .iter()
            .any(|j| j.wants_grain() && member(j.actor()).is_some_and(|(s, _)| s == slot))
    }
    pub(crate) fn workshop_status(&self, id: u32) -> Option<&'static str> {
        self.workshops
            .iter()
            .filter(|j| j.actor() == id)
            .min_by_key(|j| {
                if j.active() {
                    0
                } else if j.leg == Leg::Waiting {
                    1
                } else if j.leg != Leg::Done {
                    2
                } else {
                    3
                }
            })
            .map(|j| {
                if self.skiff_for_builder(j.id).is_some_and(|b| b.launched) {
                    "Built boat launched for fishing"
                } else {
                    j.status()
                }
            })
    }
    pub(crate) fn specialist_active(&self, id: u32) -> bool {
        self.water_active(id) || self.other_specialist_active(id)
    }
    pub(super) fn other_specialist_active(&self, id: u32) -> bool {
        self.textile_active(id)
            || self.gift_active(id)
            || self.visit_active(id)
            || self.herd_active(id)
            || self.pasture_active(id)
            || self.poultry_active(id)
            || self.smithy_active(id)
            || self.workshops.iter().any(|j| j.actor() == id && j.active())
    }
    pub(super) fn workshop_pose(&self, id: u32) -> Option<Pose> {
        let j = self
            .workshops
            .iter()
            .find(|j| j.actor() == id && j.active())?;
        let (_, offset) = member(id)?;
        Some(Pose {
            position: j.position,
            yaw: j.facing,
            scale: [1., super::PARTNER_SCALE][offset],
            stride: if j.route.is_some() {
                (j.position.x * 7. + j.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: j.status(),
        })
    }
    pub(crate) fn workshop_elapsed(&self, id: u32) -> Option<f32> {
        self.textile_elapsed(id)
            .or_else(|| self.smithy_motion(id))
            .or_else(|| {
                self.workshops
                    .iter()
                    .find(|j| j.actor() == id && matches!(j.leg, Leg::Assemble | Leg::Brew))
                    .map(|j| j.elapsed as f32)
            })
    }
    pub(crate) fn workshop_motion(&self, id: u32) -> bool {
        self.textile_elapsed(id).is_some()
            || self.smithy_motion(id).is_some()
            || self
                .workshops
                .iter()
                .any(|j| j.actor() == id && matches!(j.leg, Leg::Assemble | Leg::Brew))
    }
    pub(super) fn workshop_cargo(&self) -> impl Iterator<Item = super::Cargo> + '_ {
        self.workshops
            .iter()
            .filter_map(|j| j.timber_cargo.map(super::Cargo::Wood))
    }
    pub(super) fn workshop_timber_carrier(&self, log: usize) -> Option<(Vec2, f32, f32)> {
        let j = self
            .workshops
            .iter()
            .find(|j| j.timber_cargo == Some(log))?;
        let (_, offset) = member(j.actor())?;
        Some((j.position, j.facing, [1., super::PARTNER_SCALE][offset]))
    }
    pub(super) fn workshop_carries_log(&self, id: u32) -> bool {
        self.workshops
            .iter()
            .any(|j| j.actor() == id && j.timber_cargo.is_some())
    }
    pub(super) fn workshop_carrying(&self, id: u32) -> bool {
        self.workshops.iter().any(|j| {
            j.actor() == id
                && (j.timber_cargo.is_some() || matches!(j.leg, Leg::CarryGrain | Leg::CarryAle))
        })
    }
    pub(super) fn workshop_blocks(&self, p: Vec2) -> bool {
        self.workshops
            .iter()
            .any(|j| j.takes_space() && j.footprint(p))
    }
    pub(super) fn workshop_step(&self, from: Vec2, to: Vec2) -> bool {
        self.workshops.iter().all(|j| {
            if !j.takes_space() || !j.footprint(to) {
                return true;
            }
            if !j.footprint(from) {
                return false;
            }
            let inset = |p: Vec2| {
                let d = (p - j.site).abs();
                (1.05 - d.x).min(1.7 - d.y)
            };
            inset(to) <= inset(from)
        })
    }
    pub(super) fn grain_pose(&self, id: u32) -> Option<(Vec2, f32)> {
        let j = self
            .workshops
            .iter()
            .find(|j| j.actor() == id && j.kind == Trade::Brewery)?;
        match j.leg {
            Leg::CarryGrain => Some((j.position + Vec2::new(0.24, 0.19), 0.88)),
            Leg::Brew => Some((j.workpoint(), 0.18)),
            _ => None,
        }
    }
    pub(super) fn claim_workshops(&mut self, s: &Settlement) {
        for i in 0..self.workshops.len() {
            let j = &self.workshops[i];
            let (slot, offset) = member(j.actor()).expect("known specialist");
            let pantry_free = !self.workshops.iter().any(|k| {
                member(k.actor()).is_some_and(|(other, _)| other == slot) && k.pantry_reserved()
            });
            let next = match j.leg {
                Leg::Done
                    if j.kind == Trade::Brewery
                        && j.serve_ale
                        && j.ale_count() > 0
                        && pantry_free =>
                {
                    Leg::FetchAle
                }
                Leg::Waiting if spare_timber(s) => Leg::FetchWood,
                _ if j.wants_grain() && local_grain(self, j.id).is_some() => Leg::FetchGrain,
                _ => continue,
            };
            let f = &self.families[slot];
            if (offset == 0 && !f.free_for_salting())
                || (offset == 1 && f.supplies.as_ref().is_some_and(|p| p.partner_away()))
                || self.salter_id() == Some(j.actor())
                || self.skiff_active(j.actor())
                || self.hunt_active(j.actor())
                || self.forestry_active(j.actor())
                || self.specialist_active(j.actor())
            {
                continue;
            }
            let at = if offset == 0 {
                f.position
            } else {
                f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
            };
            if next == Leg::FetchAle {
                let obstacle = |p| blocks(p, self) || crate::expansion::water::footprint(p);
                if Route::plan_avoiding(at, j.ale_pickup(self), obstacle).is_none()
                    || Route::plan_avoiding(j.ale_pickup(self), ale_drop_access(slot), obstacle)
                        .is_none()
                    || Route::plan_avoiding(ale_drop_access(slot), at, obstacle).is_none()
                {
                    continue;
                }
            }
            let job = &mut self.workshops[i];
            job.home = at;
            job.position = at;
            job.facing = 0.;
            job.state(next);
        }
    }
    pub(super) fn advance_workshops(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.workshops.len() {
            let mut j = self.workshops[i].clone();
            let (slot, _) = member(j.actor()).unwrap();
            let home = id_for(slot);
            j.consume_ale(dt);
            match j.leg {
                Leg::Waiting | Leg::AwaitGrain | Leg::Done => {}
                Leg::FetchWood => {
                    if j.walk(STOCKPILE, dt, self) {
                        if spare_timber(s)
                            && let Some(log) = s.logs.iter().position(|&l| l == L::Stored)
                        {
                            s.logs[log] = L::Carried;
                            j.timber_cargo = Some(log);
                            j.state(Leg::CarryWood);
                        } else {
                            j.state(Leg::Back);
                        }
                    }
                }
                Leg::CarryWood => {
                    if j.walk(j.workpoint(), dt, self) {
                        let log = j.timber_cargo.take().expect("real workshop timber");
                        s.logs[log] = L::WorkshopBuilt(j.id);
                        j.wood += 1;
                        j.state(if j.wood == TIMBER {
                            Leg::Assemble
                        } else {
                            Leg::FetchWood
                        });
                    }
                }
                Leg::Assemble => {
                    j.elapsed += dt;
                    if j.elapsed >= j.build_time() {
                        j.built = true;
                        s.people.record(
                            j.actor(),
                            s.calendar.date(),
                            if j.kind == Trade::Boat {
                                DeedKind::BuiltBoat
                            } else {
                                DeedKind::BuiltBrewHouse
                            },
                        );
                        j.state(Leg::Back);
                    }
                }
                Leg::Back => {
                    if j.walk(j.home, dt, self) {
                        j.state(if !j.built {
                            Leg::Waiting
                        } else if j.kind == Trade::Brewery && !j.beer {
                            Leg::AwaitGrain
                        } else {
                            Leg::Done
                        });
                    }
                }
                Leg::FetchGrain => {
                    let pantry = super::pantry_position(home, 0);
                    if j.walk(pantry, dt, self) {
                        if let Some((index, harvest)) = local_grain(self, j.id) {
                            self.families[slot].field.as_mut().unwrap().farm.grain[index] =
                                G::Brewing(j.id);
                            if j.beer {
                                j.repeat_grain = Some((index, harvest));
                            } else {
                                j.grain = Some((index, harvest));
                            }
                            j.state(Leg::CarryGrain);
                        } else {
                            j.state(Leg::Back);
                        }
                    }
                }
                Leg::CarryGrain => {
                    if j.walk(j.workpoint(), dt, self) {
                        j.state(Leg::Brew);
                    }
                }
                Leg::FetchAle => {
                    if j.walk(j.ale_pickup(self), dt, self) {
                        debug_assert!(j.ale_count() > 0 && j.home_ale() == 0);
                        j.state(Leg::CarryAle);
                    }
                }
                Leg::CarryAle => {
                    if j.walk(ale_drop_access(slot), dt, self) {
                        j.ale_delivered += 1;
                        s.people
                            .record(j.actor(), s.calendar.date(), DeedKind::BroughtAleHome);
                        j.state(Leg::Back);
                    }
                }
                Leg::Brew => {
                    j.elapsed += dt;
                    if j.elapsed >= BREW_TIME {
                        let source = j.carried_grain().expect("actual barley batch");
                        let (index, _) = source;
                        self.families[slot].field.as_mut().unwrap().farm.grain[index] =
                            G::Brewed(home);
                        if j.beer {
                            j.extra_ale
                                .push(j.repeat_grain.take().expect("real repeat grain"));
                        } else {
                            j.beer = true;
                        }
                        if j.outstanding_ale() == ALE_CAPACITY && !j.serve_ale {
                            j.repeat_brew = false;
                        }
                        s.people
                            .record(j.id, s.calendar.date(), DeedKind::BrewedAle);
                        j.state(Leg::Back);
                    }
                }
            }
            self.workshops[i] = j;
        }
    }
    pub(crate) fn valid_workshops(&self, s: &Settlement) -> bool {
        self.workshops.iter().enumerate().all(|(i, j)| {
            let Some((slot, offset)) = self.resident_adult_slot(j.actor()) else {
                return false;
            };
            let f = &self.families[slot];
            let home = id_for(slot);
            (j.kind == Trade::Boat || self.skill_of(j.actor()) == Some(j.kind.skill()))
                && j.id == project_key(j.actor(), j.kind, self.skill_of(j.actor()))
                && !self.workshops[..i].iter().any(|k| {
                    k.id == j.id
                        || (k.actor() == j.actor()
                            && (k.kind == j.kind || (k.active() && j.active())))
                        || k.site.distance(j.site) < 4.
                })
                && crate::world::walkable(j.site)
                && crate::world::walkable(j.workpoint())
                && crate::world::walkable(j.position)
                && crate::world::walkable(j.home)
                && j.facing.is_finite()
                && j.route.as_ref().is_none_or(Route::valid)
                && j.wood <= TIMBER
                && s.count(L::WorkshopBuilt(j.id)) == j.wood
                && (!j.built || j.wood == TIMBER)
                && (j.leg != Leg::Assemble
                    || (j.wood == TIMBER && !j.built && (0.0..j.build_time()).contains(&j.elapsed)))
                && (!matches!(j.leg, Leg::FetchGrain | Leg::CarryGrain | Leg::Brew)
                    || (j.kind == Trade::Brewery && j.built && j.outstanding_ale() < ALE_CAPACITY))
                && (j.leg != Leg::Brew || (0.0..BREW_TIME).contains(&j.elapsed))
                && (matches!(j.leg, Leg::Assemble | Leg::Brew) || j.elapsed == 0.)
                && (j.timber_cargo.is_some() == (j.leg == Leg::CarryWood))
                && j.timber_cargo
                    .is_none_or(|log| s.logs.get(log) == Some(&L::Carried))
                && (j.kind == Trade::Brewery
                    || (!j.beer
                        && j.grain.is_none()
                        && j.extra_ale.is_empty()
                        && j.repeat_grain.is_none()
                        && !j.repeat_brew
                        && !j.serve_ale
                        && j.ale_delivered == 0
                        && j.ale_used == 0
                        && j.ale_elapsed == 0.
                        && !matches!(
                            j.leg,
                            Leg::AwaitGrain
                                | Leg::FetchGrain
                                | Leg::CarryGrain
                                | Leg::Brew
                                | Leg::FetchAle
                                | Leg::CarryAle
                        )))
                && (!j.beer || (j.built && j.grain.is_some()))
                && (j.leg != Leg::Done || (j.built && (j.kind == Trade::Boat || j.beer)))
                && (j.leg != Leg::AwaitGrain || (j.kind == Trade::Brewery && j.built && !j.beer))
                && j.ale_used <= j.ale_delivered
                && j.ale_delivered <= j.produced_ale()
                && j.home_ale() <= 1
                && j.outstanding_ale() <= ALE_CAPACITY
                && (0.0..ALE_OCCASION).contains(&j.ale_elapsed)
                && (j.home_ale() > 0 || j.ale_elapsed == 0.)
                && (!matches!(j.leg, Leg::FetchAle | Leg::CarryAle)
                    || (j.beer && j.ale_delivered < j.produced_ale() && j.home_ale() == 0))
                && (!j.pantry_reserved()
                    || !self.workshops[..i].iter().any(|k| {
                        k.pantry_reserved()
                            && member(k.actor()).is_some_and(|(other, _)| other == slot)
                    }))
                && (j.beer
                    || (j.extra_ale.is_empty()
                        && j.repeat_grain.is_none()
                        && !j.repeat_brew
                        && !j.serve_ale))
                && (j.carried_grain().is_some() == matches!(j.leg, Leg::CarryGrain | Leg::Brew))
                && j.completed_grain().all(|(index, harvest)| {
                    f.field.as_ref().is_some_and(|field| {
                        let farm = &field.farm;
                        harvest > 0
                            && harvest <= farm.harvests
                            && index < farm.grain.len()
                            && (harvest < farm.harvests || farm.grain[index] == G::Brewed(home))
                    })
                })
                && j.carried_grain().is_none_or(|(index, harvest)| {
                    f.field.as_ref().is_some_and(|field| {
                        let farm = &field.farm;
                        harvest > 0
                            && harvest == farm.harvests
                            && index < farm.grain.len()
                            && farm.grain[index] == G::Brewing(j.id)
                    })
                })
                && {
                    let sources: Vec<_> = j.completed_grain().chain(j.carried_grain()).collect();
                    sources.iter().enumerate().all(|(n, source)| {
                        !sources[..n].contains(source)
                            && !self.workshops[..i].iter().any(|k| {
                                member(k.actor()).is_some_and(|(other, _)| other == slot)
                                    && k.completed_grain()
                                        .chain(k.carried_grain())
                                        .any(|x| x == *source)
                            })
                    })
                }
                && s.people.get(j.actor()).is_some_and(|p| {
                    p.deeds
                        .iter()
                        .filter(|d| d.kind == DeedKind::BrewedAle)
                        .count()
                        == self
                            .workshops
                            .iter()
                            .filter(|k| k.actor() == j.actor())
                            .map(Workshop::produced_ale)
                            .sum::<usize>()
                        && p.deeds
                            .iter()
                            .filter(|d| d.kind == DeedKind::BroughtAleHome)
                            .count()
                            == self
                                .workshops
                                .iter()
                                .filter(|k| k.actor() == j.actor())
                                .map(|k| k.ale_delivered)
                                .sum::<usize>()
                })
                && (!j.active()
                    || (self.salter_id() != Some(j.actor())
                        && if offset == 0 {
                            f.free_for_salting()
                        } else {
                            f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                        }))
        }) && s.logs.iter().all(|l| match *l {
            L::WorkshopBuilt(id) => {
                (id == super::smithy::KEY && self.smithy.is_some())
                    || self.workshops.iter().any(|j| j.id == id)
            }
            _ => true,
        }) && self.families.iter().enumerate().all(|(slot, f)| {
            f.field.as_ref().is_none_or(|field| {
                field
                    .farm
                    .grain
                    .iter()
                    .enumerate()
                    .all(|(index, g)| match *g {
                        G::Brewing(id) => self.workshops.iter().any(|j| {
                            j.id == id
                                && member(id).is_some_and(|(s, _)| s == slot)
                                && j.carried_grain() == Some((index, field.farm.harvests))
                        }),
                        G::Brewed(home) => {
                            home == id_for(slot)
                                && self.workshops.iter().any(|j| {
                                    member(j.actor()).is_some_and(|(s, _)| s == slot)
                                        && j.completed_grain()
                                            .any(|source| source == (index, field.farm.harvests))
                                })
                        }
                        _ => true,
                    })
            })
        })
    }
}

/// Procedural visuals, independently persistent from either camera.
pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync);
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Trestle,
    Keel,
    Hull,
    Inner,
    Bench,
    Deck,
    Oar { side: i8, blade: bool },
    Tackle { line: bool },
    FishingCatch,
    LandingBoard(u8),
    LandingPost(u8),
    Foundation,
    Post,
    Wall,
    Roof,
    Vat,
    Ale(u8),
}
#[derive(Component)]
struct Visual {
    slot: usize,
    offset: usize,
    part: Part,
    local: Transform,
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Option<Res<AssetServer>>,
) {
    let box_mesh = meshes.add(crate::art::softened_box(Vec3::ONE, 0.055));
    let hull = meshes.add(crate::art::boat_hull(false));
    let inner = meshes.add(crate::art::boat_hull(true));
    let roof = meshes.add(crate::art::thatch_roof());
    let cylinder = meshes.add(Cylinder::new(0.5, 1.));
    let wood = |base_color| StandardMaterial {
        base_color,
        ..server
            .as_deref()
            .map(|s| crate::coast::material(s, "wood"))
            .unwrap_or_default()
    };
    let lumber = materials.add(wood(Color::srgb(0.58, 0.42, 0.27)));
    let weathered = materials.add(wood(Color::srgb(0.40, 0.29, 0.19)));
    let plank = materials.add(wood(Color::srgb(0.72, 0.53, 0.36)));
    let fish_mesh = meshes.add(crate::art::shore_fish());
    let fish_mat = materials.add(Color::srgb(0.56, 0.65, 0.65));
    let deck_mesh = meshes.add(crate::art::boat_deck());
    let thatch = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.65, 0.43),
        base_color_texture: server
            .as_deref()
            .map(|s| crate::coast::texture(s, "thatch-color", true)),
        normal_map_texture: server
            .as_deref()
            .map(|s| crate::coast::texture(s, "thatch-normal", false)),
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    });
    let beer = materials.add(Color::srgb(0.78, 0.43, 0.13));
    let hoop = materials.add(Color::srgb(0.26, 0.19, 0.12));
    for slot in 0..super::SITES.len() {
        for offset in 0..2 {
            let mut add = |part: Part,
                           mesh: Handle<Mesh>,
                           mat: Handle<StandardMaterial>,
                           local: Transform| {
                commands.spawn((
                    Name::new("Specialist workshop part"),
                    Visual {
                        slot,
                        offset,
                        part,
                        local,
                    },
                    Mesh3d(mesh),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            };
            for z in [-0.95, 0.95] {
                add(
                    Part::Trestle,
                    box_mesh.clone(),
                    weathered.clone(),
                    Transform::from_xyz(0., 0.11, z).with_scale(Vec3::new(1.6, 0.22, 0.23)),
                );
            }
            add(
                Part::Keel,
                box_mesh.clone(),
                lumber.clone(),
                Transform::from_xyz(0., 0.32, 0.).with_scale(Vec3::new(0.13, 0.17, 3.15)),
            );
            for (p, m) in [(Part::Hull, hull.clone()), (Part::Inner, inner.clone())] {
                add(
                    p,
                    m,
                    plank.clone(),
                    Transform::from_xyz(0., 0.51, 0.).with_scale(Vec3::new(0.78, 0.75, 0.80)),
                );
            }
            for z in [-0.85, 0., 0.85] {
                add(
                    Part::Bench,
                    box_mesh.clone(),
                    lumber.clone(),
                    Transform::from_xyz(0., 0.72, z).with_scale(Vec3::new(0.96, 0.09, 0.25)),
                );
            }
            add(
                Part::Deck,
                deck_mesh.clone(),
                lumber.clone(),
                Transform::from_xyz(0., 0.04, 0.).with_scale(Vec3::new(0.70, 0.68, 0.78)),
            );
            for side in [-1, 1] {
                for blade in [false, true] {
                    add(
                        Part::Oar { side, blade },
                        box_mesh.clone(),
                        if blade {
                            lumber.clone()
                        } else {
                            weathered.clone()
                        },
                        Transform::default(),
                    );
                }
            }
            for line in [false, true] {
                add(
                    Part::Tackle { line },
                    box_mesh.clone(),
                    weathered.clone(),
                    Transform::default(),
                );
            }
            add(
                Part::FishingCatch,
                fish_mesh.clone(),
                fish_mat.clone(),
                Transform::default(),
            );
            for n in 0..10 {
                add(
                    Part::LandingBoard(n),
                    box_mesh.clone(),
                    if n % 3 == 0 {
                        weathered.clone()
                    } else {
                        lumber.clone()
                    },
                    Transform::default(),
                );
            }
            for n in 0..4 {
                add(
                    Part::LandingPost(n),
                    box_mesh.clone(),
                    weathered.clone(),
                    Transform::default(),
                );
            }
            add(
                Part::Foundation,
                box_mesh.clone(),
                weathered.clone(),
                Transform::from_xyz(0., 0.10, 0.).with_scale(Vec3::new(1.86, 0.2, 2.50)),
            );
            for x in [-0.83, 0.83] {
                for z in [-1.12, 1.12] {
                    add(
                        Part::Post,
                        box_mesh.clone(),
                        lumber.clone(),
                        Transform::from_xyz(x, 0.98, z).with_scale(Vec3::new(0.16, 1.8, 0.16)),
                    );
                }
            }
            // Open-front timber shelter; deliberately a small working building.
            for x in [-0.84, 0.84] {
                for k in 0..5 {
                    add(
                        Part::Wall,
                        box_mesh.clone(),
                        plank.clone(),
                        Transform::from_xyz(x, 0.26 + 0.29 * k as f32, -0.05)
                            .with_scale(Vec3::new(0.12, 0.27, 2.18)),
                    );
                }
            }
            for k in 0..5 {
                add(
                    Part::Wall,
                    box_mesh.clone(),
                    weathered.clone(),
                    Transform::from_xyz(0., 0.26 + 0.29 * k as f32, -1.10)
                        .with_scale(Vec3::new(1.65, 0.27, 0.12)),
                );
            }
            add(
                Part::Roof,
                roof.clone(),
                thatch.clone(),
                Transform::from_xyz(0., 0.40, 0.).with_scale(Vec3::new(0.51, 0.56, 0.56)),
            );
            add(
                Part::Vat,
                cylinder.clone(),
                lumber.clone(),
                Transform::from_xyz(-0.25, 0.51, 0.37).with_scale(Vec3::new(0.80, 0.82, 0.80)),
            );
            for y in [0.26, 0.74] {
                add(
                    Part::Vat,
                    cylinder.clone(),
                    hoop.clone(),
                    Transform::from_xyz(-0.25, y, 0.37).with_scale(Vec3::new(0.83, 0.08, 0.83)),
                );
            }
            // One distinct visible keg per actual completed batch.
            for n in 0..ALE_CAPACITY as u8 {
                let x = 0.43 - 0.53 * n as f32;
                add(
                    Part::Ale(n),
                    cylinder.clone(),
                    lumber.clone(),
                    Transform::from_xyz(x, 0.33, 1.0).with_scale(Vec3::new(0.44, 0.54, 0.44)),
                );
                for y in [0.17, 0.48] {
                    add(
                        Part::Ale(n),
                        cylinder.clone(),
                        hoop.clone(),
                        Transform::from_xyz(x, y, 1.0).with_scale(Vec3::new(0.46, 0.06, 0.46)),
                    );
                }
                add(
                    Part::Ale(n),
                    cylinder.clone(),
                    beer.clone(),
                    Transform::from_xyz(x, 0.607, 1.0).with_scale(Vec3::new(0.35, 0.025, 0.35)),
                );
            }
        }
    }
}
fn sync(
    s: Res<Settlement>,
    clock: Res<crate::simulation::SimulationClock>,
    mut q: Query<(&Visual, &mut Transform, &mut Visibility)>,
) {
    for (v, mut t, mut visible) in &mut q {
        let id = s.expansion.member_ids(v.slot)[v.offset];
        let kind = match v.part {
            Part::Foundation | Part::Post | Part::Wall | Part::Roof | Part::Vat | Part::Ale(_) => {
                Trade::Brewery
            }
            _ => Trade::Boat,
        };
        let Some(j) = s
            .expansion
            .workshops
            .iter()
            .find(|j| j.actor() == id && j.kind == kind)
        else {
            *visible = Visibility::Hidden;
            continue;
        };
        let boat = s.expansion.skiff_for_builder(j.id);
        let moving = boat.is_some_and(|b| b.moving_hull());
        let launched = boat.is_some_and(|b| b.launched);
        let fishing = boat.is_some_and(|b| b.leg == super::skiffs::Leg::Fishing);
        let show = match v.part {
            Part::Trestle => j.kind == Trade::Boat && j.wood >= 1,
            Part::Keel => j.kind == Trade::Boat && j.wood >= 1 && !moving,
            Part::Hull | Part::Inner => j.kind == Trade::Boat && j.wood >= 2,
            Part::Bench => j.kind == Trade::Boat && j.built,
            Part::Deck => moving,
            Part::Oar { .. } => boat.is_some_and(|b| b.rowing()),
            Part::Tackle { .. } => fishing,
            Part::FishingCatch => boat.is_some_and(|b| b.catch != super::skiffs::Catch::Empty),
            Part::LandingBoard(_) | Part::LandingPost(_) => {
                launched || boat.is_some_and(|b| b.leg == super::skiffs::Leg::LaunchWater)
            }
            Part::Foundation | Part::Post => j.kind == Trade::Brewery && j.wood >= 1,
            Part::Wall => j.kind == Trade::Brewery && j.wood >= 2,
            Part::Roof | Part::Vat => j.kind == Trade::Brewery && j.built,
            Part::Ale(n) => j.kind == Trade::Brewery && j.keg_batch(n).is_some(),
        };
        *visible = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        *t = v.local;
        t.translation += Vec3::new(j.site.x, crate::landscape::height(j.site), j.site.y);
        if !show {
            continue;
        }
        if let Part::Ale(n) = v.part {
            let batch = j.keg_batch(n).expect("visible real batch");
            let mut local = v.local;
            local.translation -= Vec3::new(0.43 - 0.53 * n as f32, 0., 1.0);
            if batch < j.ale_delivered {
                let p = ale_store_position(v.slot);
                *t =
                    Transform::from_xyz(p.x, crate::landscape::height(p), p.y).mul_transform(local);
            } else if batch == j.ale_delivered && j.leg == Leg::CarryAle {
                let p = j.position;
                let scale = [1., super::PARTNER_SCALE][v.offset];
                let rotation = Quat::from_rotation_y(j.facing);
                let root = Transform::from_translation(
                    Vec3::new(p.x, crate::landscape::height(p), p.y)
                        + rotation * Vec3::new(0., 0.58, 0.37) * scale,
                )
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale));
                *t = root.mul_transform(local);
            }
        }
        if let Some(b) = boat {
            let root =
                Transform::from_translation(Vec3::new(b.boat.x, b.boat_floor(clock.0), b.boat.y))
                    .with_rotation(Quat::from_rotation_y(b.boat_yaw()));
            match v.part {
                Part::Hull | Part::Inner | Part::Bench | Part::Deck if moving => {
                    let mut local = v.local;
                    if v.part != Part::Deck {
                        local.translation.y -= 0.51;
                    }
                    if v.part == Part::Bench {
                        local.translation.y = 0.33;
                    }
                    *t = root.mul_transform(local);
                }
                Part::Oar { side, blade } => {
                    let (grip, tip) = crate::fishing_boat::oar_points(side as f32, clock.0, true);
                    let d = tip - grip;
                    let length = d.length();
                    let local =
                        Transform::from_translation(grip + d * if blade { 0.91 } else { 0.46 })
                            .with_rotation(Quat::from_rotation_arc(Vec3::Z, d.normalize()))
                            .with_scale(if blade {
                                Vec3::new(0.15, 0.035, length * 0.22)
                            } else {
                                Vec3::new(0.043, 0.043, length * 0.92)
                            });
                    *t = root.mul_transform(local);
                }
                Part::Tackle { line } => {
                    let (hand, tip, water) = crate::fishing_boat::tackle_points(clock.0);
                    let (a, c, diameter) = if line {
                        (tip, water, 0.013)
                    } else {
                        (hand, tip, 0.029)
                    };
                    let d = c - a;
                    *t = root.mul_transform(
                        Transform::from_translation(a.lerp(c, 0.5))
                            .with_rotation(Quat::from_rotation_arc(Vec3::Z, d.normalize()))
                            .with_scale(Vec3::new(diameter, diameter, d.length())),
                    );
                }
                Part::FishingCatch => {
                    if let Some(catch) = s.expansion.catch_transform(b, clock.0) {
                        *t = catch;
                    }
                }
                Part::LandingBoard(n) => {
                    let p = b.landing.lerp(b.berth(), (n as f32 + 0.5) * 0.081);
                    *t = Transform::from_xyz(p.x, 0.06, p.y).with_scale(Vec3::new(
                        0.98 + 0.08 * (n % 3) as f32,
                        0.12,
                        0.24,
                    ));
                }
                Part::LandingPost(n) => {
                    let p = b.landing.lerp(b.berth(), if n < 2 { 0.22 } else { 0.74 })
                        + Vec2::X * if n % 2 == 0 { -0.43 } else { 0.43 };
                    *t = Transform::from_xyz(p.x, -0.27, p.y)
                        .with_scale(Vec3::new(0.13, 0.85, 0.13));
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_ale_pantry_positions_are_clear_of_existing_supplies() {
        for slot in 0..super::super::SITES.len() {
            let at = ale_store_position(slot);
            assert!(crate::world::walkable(at));
            assert!(Route::plan(door(slot), at).is_some());
            assert!(crate::world::walkable(ale_drop_access(slot)));
            assert!(Route::plan(door(slot), ale_drop_access(slot)).is_some());
            assert!(at.distance(ale_drop_access(slot)) >= 0.47);
            for n in 0..super::super::water::CAPACITY {
                assert!(at.distance(super::super::water::store_position(slot, n)) > 0.5);
            }
            for n in 0..3 {
                assert!(at.distance(super::super::pantry_position(id_for(slot), n)) > 0.5);
                assert!(at.distance(super::super::fuel_position(id_for(slot), n).xz()) > 0.5);
            }
        }
    }
}
