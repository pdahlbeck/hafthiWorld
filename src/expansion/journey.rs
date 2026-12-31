//! A peaceful journey to an independent farm. One named adult and one real local grain sack.
//! Observer speed/F10 are entirely separate from the walking simulation.
use super::{Expansion, blocks, door, id_for, member, pantry_position, walk_actor};
use crate::{
    farming::{GRAIN_UNITS, GrainLocation as Grain},
    remote_farm::{self, Site, family::GIFT_ACCESS},
    settlers::Pose,
    simulation::Settlement,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub(super) const STEPS: u16 = 270;
const REQUIRED_HOMES: usize = 8;
pub(super) fn trail(i: u16) -> Vec2 {
    let z = -80. - i as f32 * 0.5;
    Vec2::new(remote_farm::trail_x(z), z)
}

const BRANCH_STEP: u16 = 190;
pub(super) fn steps(site: Site) -> u16 {
    if site.is_lind() { STEPS } else { 398 }
}
pub(super) fn gift_trail(site: Site, i: u16) -> Vec2 {
    if site.is_lind() || i <= BRANCH_STEP {
        trail(i)
    } else {
        let z = -80. - i as f32 * 0.5;
        Vec2::new(remote_farm::branch_x(z), z)
    }
}
fn access(site: Site) -> Vec2 {
    GIFT_ACCESS + site.offset()
}
fn approach(site: Site) -> Vec2 {
    remote_farm::APPROACH + site.offset()
}
fn deed(site: Site) -> crate::people::DeedKind {
    use crate::people::DeedKind::*;
    if site.is_lind() {
        DeliveredFoodGift
    } else {
        DeliveredAlvaFoodGift
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Source {
    pub home: u32,
    pub harvest: u64,
    pub index: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gift {
    pub source: Source,
    pub donor: u32,
    pub date: crate::calendar::Date,
    pub outbound_seconds: f64,
    pub eaten: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Queued,
    Fetch,
    ToSeam,
    TrailOut,
    ToShelf,
    ToApproach,
    TrailBack,
    ReturnHome,
    ReturnEmpty,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Journey {
    pub actor: u32,
    #[serde(default, skip_serializing_if = "Site::is_lind")]
    pub destination: Site,
    slot: usize,
    leg: Leg,
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    waypoint: u16,
    pub source: Option<Source>,
    pub elapsed: f64,
}
impl Journey {
    pub(super) fn queued_slot(&self) -> Option<usize> {
        (self.leg == Leg::Queued).then_some(self.slot)
    }
    fn active(&self) -> bool {
        self.leg != Leg::Queued
    }
    fn carrying(&self) -> bool {
        matches!(self.leg, Leg::ToSeam | Leg::TrailOut | Leg::ToShelf)
    }
    fn delivered(&self) -> bool {
        matches!(self.leg, Leg::ToApproach | Leg::TrailBack | Leg::ReturnHome)
    }
    fn state(&mut self, leg: Leg) {
        self.leg = leg;
        self.route = None;
    }
    fn status(&self) -> &'static str {
        if !self.destination.is_lind() {
            return match self.leg {
                Leg::Queued => "Food gift queued for Alva",
                Leg::Fetch => "Fetching a grain sack for Alva",
                Leg::ToSeam | Leg::TrailOut => "Walking to Alva with a food gift",
                Leg::ToShelf => "Delivering food to Alva farm",
                Leg::ToApproach | Leg::TrailBack | Leg::ReturnHome => "Returning from Alva farm",
                Leg::ReturnEmpty => "Returning; no spare grain",
            };
        }
        match self.leg {
            Leg::Queued => "Food gift queued",
            Leg::Fetch => "Fetching a grain sack for Lind",
            Leg::ToSeam | Leg::TrailOut => "Walking to Lind with a food gift",
            Leg::ToShelf => "Delivering food to Lind farm",
            Leg::ToApproach | Leg::TrailBack | Leg::ReturnHome => "Returning from Lind farm",
            Leg::ReturnEmpty => "Returning; no spare grain",
        }
    }
    fn walk(&mut self, to: Vec2, dt: f64, e: &Expansion) -> bool {
        walk_actor(
            &mut self.position,
            &mut self.facing,
            &mut self.route,
            to,
            dt,
            &|p| blocks(p, e),
        )
    }
    // Bounded trails in half-metre segments. No repeated huge A*
    // search and no camera shortcut, even if the player is watching elsewhere.
    fn walk_trail(&mut self, dt: f64, outbound: bool) -> bool {
        let mut budget = super::SPEED * dt as f32;
        loop {
            let at = gift_trail(self.destination, self.waypoint);
            let d = at - self.position;
            let len = d.length();
            if len > 0.0001 {
                self.facing = d.x.atan2(d.y);
            }
            if len > budget {
                self.position += d.normalize_or_zero() * budget;
                return false;
            }
            self.position = at;
            budget -= len;
            if (outbound && self.waypoint == steps(self.destination))
                || (!outbound && self.waypoint == 0)
            {
                return true;
            }
            if outbound {
                self.waypoint += 1;
            } else {
                self.waypoint -= 1;
            }
        }
    }
}
impl Expansion {
    pub(crate) fn can_order_gift(&self, id: u32, s: &Settlement) -> bool {
        self.can_order_gift_at(id, s, Site::Lind)
    }
    pub(crate) fn can_order_gift_at(&self, id: u32, s: &Settlement, site: Site) -> bool {
        self.completed_homes() >= REQUIRED_HOMES
            && self.resident_adult_slot(id).is_some()
            && self.journey.is_none()
            && self.visit.is_none()
            && s.independent_family(site)
                .is_some_and(|f| f.aftermath.is_none() && f.gift_stock() == 0)
    }
    pub(crate) fn order_gift(&mut self, id: u32, destination: Site) -> bool {
        if self.completed_homes() < REQUIRED_HOMES || self.journey.is_some() || self.visit.is_some()
        {
            return false;
        }
        let Some((slot, _)) = self.resident_adult_slot(id) else {
            return false;
        };
        let home = door(slot);
        self.journey = Some(Journey {
            actor: id,
            destination,
            slot,
            leg: Leg::Queued,
            position: home,
            home,
            facing: 0.,
            route: None,
            waypoint: 0,
            source: None,
            elapsed: 0.,
        });
        true
    }
    pub(crate) fn can_cancel_gift(&self, id: u32) -> bool {
        self.journey
            .as_ref()
            .is_some_and(|j| j.actor == id && !j.active())
    }
    pub(crate) fn cancel_gift(&mut self, id: u32) -> bool {
        if !self.can_cancel_gift(id) {
            return false;
        }
        self.journey = None;
        true
    }
    fn spare_grain(&self, slot: usize) -> Option<Source> {
        let f = &self.families.get(slot)?.field.as_ref()?.farm;
        let home = id_for(slot);
        // Keep one real food ration at home; the actual next-seed sack is
        // SavedSeed, never Home, and cannot be donated.
        if f.count(Grain::Home(home)) < 2 {
            return None;
        }
        let index = f.grain.iter().position(|g| *g == Grain::Home(home))?;
        Some(Source {
            home,
            harvest: f.harvests,
            index,
        })
    }
    pub(crate) fn gift_active(&self, id: u32) -> bool {
        self.journey
            .as_ref()
            .is_some_and(|j| j.actor == id && j.active())
    }
    pub(crate) fn gift_carrying(&self, id: u32) -> bool {
        self.journey
            .as_ref()
            .is_some_and(|j| j.actor == id && j.carrying())
    }
    pub(crate) fn gift_status(&self, id: u32, s: &Settlement) -> Option<String> {
        let j = self.journey.as_ref().filter(|j| j.actor == id)?;
        Some(if j.leg == Leg::Queued {
            if s.independent_family(j.destination)
                .is_none_or(|f| f.aftermath.is_some() || f.gift_stock() != 0)
            {
                format!("Gift queued: waiting for room at {}", j.destination.name())
            } else if self.spare_grain(j.slot).is_none() {
                format!(
                    "Gift to {}: needs two own grain sacks",
                    j.destination.name()
                )
            } else {
                format!("Gift to {}: waiting for a free adult", j.destination.name())
            }
        } else {
            format!("{} journey: {:.0}s away", j.destination.name(), j.elapsed)
        })
    }
    pub(crate) fn journey_summary(&self, s: &Settlement, site: Site) -> String {
        if let Some(j) = &self.journey {
            let name = s
                .people
                .get(j.actor)
                .map_or("Resident", |p| p.name.as_str());
            if j.leg == Leg::Queued {
                format!(
                    "{name}: {}",
                    self.gift_status(j.actor, s).unwrap_or_default()
                )
            } else {
                format!("{name}: {} ({:.0}s)", j.status(), j.elapsed)
            }
        } else if self.raid_requested() {
            "Food gifts suspended for the raid".into()
        } else if self.visit.is_some() {
            "Food gift available after the group visit".into()
        } else if self.completed_homes() < REQUIRED_HOMES {
            format!("Gifts unlock at 8 homes ({}/8)", self.completed_homes())
        } else if s
            .independent_family(site)
            .is_some_and(|f| f.gift_stock() != 0)
        {
            format!("Gift in {} pantry", site.name())
        } else {
            if site.is_lind() {
                "Select an adult: Donate food to Lind".into()
            } else {
                "Select an adult: Donate food to Alva".into()
            }
        }
    }
    pub(super) fn gift_pose(&self, id: u32) -> Option<Pose> {
        let j = self
            .journey
            .as_ref()
            .filter(|j| j.actor == id && j.active())?;
        let scale = [1., super::PARTNER_SCALE][member(id)?.1];
        Some(Pose {
            position: j.position,
            yaw: j.facing,
            scale,
            stride: (j.position.x * 7. + j.position.y * 5.).sin() * 0.35,
            activity: j.status(),
        })
    }
    pub(super) fn gift_sack_pose(&self, slot: usize, index: usize, id: u32) -> Option<(Vec2, f32)> {
        let j = self.journey.as_ref().filter(|j| {
            j.slot == slot
                && j.actor == id
                && j.carrying()
                && j.source.is_some_and(|s| s.index == index)
        })?;
        let scale = [1., super::PARTNER_SCALE][member(id)?.1];
        Some((
            j.position + Vec2::new(j.facing.sin(), j.facing.cos()) * 0.34 * scale,
            0.96 * scale,
        ))
    }
    pub(super) fn claim_journey(&mut self, s: &Settlement) {
        let Some(j) = self.journey.as_ref() else {
            return;
        };
        if j.active()
            || self.spare_grain(j.slot).is_none()
            || s.independent_family(j.destination)
                .is_none_or(|f| f.aftermath.is_some() || f.gift_stock() != 0)
        {
            return;
        }
        let id = j.actor;
        let Some((slot, offset)) = self.resident_adult_slot(id) else {
            return;
        };
        let f = &self.families[slot];
        if self.specialist_active(id)
            || self.skiff_active(id)
            || self.hunt_active(id)
            || self.forestry_active(id)
            || self.salter_id() == Some(id)
            || (offset == 0 && !f.free_for_salting())
            || (offset == 1 && f.supplies.as_ref().is_some_and(|p| p.partner_away()))
        {
            return;
        }
        let start = if offset == 0 {
            f.position
        } else {
            f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
        };
        let source = self.spare_grain(slot).unwrap();
        let target = pantry_position(source.home, 0);
        let Some(route) = Route::plan_avoiding(start, target, |p| blocks(p, self)) else {
            return;
        };
        // Check the two local endpoints before taking an actual sack.
        if Route::plan_avoiding(target, trail(0), |p| blocks(p, self)).is_none() {
            return;
        }
        let j = self.journey.as_mut().unwrap();
        j.position = start;
        j.home = start;
        j.facing = if offset == 0 {
            self.families[slot].facing
        } else {
            f.yard.pose(offset).yaw
        };
        j.state(Leg::Fetch);
        j.route = Some(route);
    }
    pub(super) fn advance_journey(&mut self, s: &mut Settlement, dt: f64) {
        let Some(mut j) = self.journey.take() else {
            return;
        };
        if !j.active() {
            self.journey = Some(j);
            return;
        }
        j.elapsed += dt;
        match j.leg {
            Leg::Queued => unreachable!(),
            Leg::Fetch => {
                // Use the same pantry-side access for the current candidate.
                let Some(source) = self.spare_grain(j.slot) else {
                    j.state(Leg::ReturnEmpty);
                    self.journey = Some(j);
                    return;
                };
                if j.walk(pantry_position(source.home, 0), dt, self) {
                    if let Some(source) = self.spare_grain(j.slot) {
                        let f = &mut self.families[j.slot].field.as_mut().unwrap().farm;
                        f.grain[source.index] = Grain::GiftCarried(j.actor);
                        j.source = Some(source);
                        j.state(Leg::ToSeam);
                    } else {
                        j.state(Leg::ReturnEmpty);
                    }
                }
            }
            Leg::ToSeam => {
                if j.walk(trail(0), dt, self) {
                    j.waypoint = 1;
                    j.state(Leg::TrailOut);
                }
            }
            Leg::TrailOut => {
                if j.walk_trail(dt, true) {
                    j.state(Leg::ToShelf);
                }
            }
            Leg::ToShelf => {
                if j.walk(access(j.destination), dt, self) {
                    let source = j.source.expect("actual carried gift");
                    let family = match j.destination {
                        Site::Lind => &mut s.remote_family,
                        Site::Alva => &mut s.second_remote_family,
                    };
                    let Some(f) = family.as_mut() else {
                        self.journey = Some(j);
                        return;
                    };
                    if f.aftermath.is_some() || f.gift_stock() != 0 {
                        self.journey = Some(j);
                        return;
                    }
                    let farm = &mut self.families[j.slot].field.as_mut().unwrap().farm;
                    assert_eq!(farm.grain[source.index], Grain::GiftCarried(j.actor));
                    farm.grain[source.index] = Grain::Gifted(source.home);
                    f.gifts.push(Gift {
                        source,
                        donor: j.actor,
                        date: s.calendar.date(),
                        outbound_seconds: j.elapsed,
                        eaten: false,
                    });
                    s.people
                        .record(j.actor, s.calendar.date(), deed(j.destination));
                    j.state(Leg::ToApproach);
                }
            }
            Leg::ToApproach => {
                if j.walk(approach(j.destination), dt, self) {
                    j.waypoint = steps(j.destination) - 1;
                    j.state(Leg::TrailBack);
                }
            }
            Leg::TrailBack => {
                if j.walk_trail(dt, false) {
                    j.state(Leg::ReturnHome);
                }
            }
            Leg::ReturnHome => {
                if j.walk(j.home, dt, self) {
                    return;
                }
            }
            Leg::ReturnEmpty => {
                if j.walk(j.home, dt, self) {
                    j.state(Leg::Queued);
                    j.elapsed = 0.;
                }
            }
        }
        self.journey = Some(j);
    }

    pub(crate) fn valid_journey(&self, s: &Settlement) -> bool {
        let history = |site| {
            s.independent_family(site)
                .map_or(&[][..], |f| f.gifts.as_slice())
        };
        for site in Site::ALL {
            let history = history(site);
            if history.iter().enumerate().any(|(i, g)| {
                !g.date.valid_through(s.calendar.date())
                    || !g.outbound_seconds.is_finite()
                    || super::slot_for(g.source.home).is_none()
                    || g.outbound_seconds + 2.
                        < f64::from(
                            access(site).distance(pantry_position(g.source.home, 0)) / super::SPEED,
                        )
                    || g.source.index >= GRAIN_UNITS
                    || g.source.harvest == 0
                    || history[..i]
                        .iter()
                        .any(|q| q.source == g.source || q.date > g.date)
                    || self
                        .resident_adult_slot(g.donor)
                        .is_none_or(|(slot, _)| id_for(slot) != g.source.home)
                    || super::slot_for(g.source.home)
                        .and_then(|slot| self.families.get(slot))
                        .and_then(|f| f.field.as_ref())
                        .is_none_or(|f| {
                            f.farm.harvests < g.source.harvest
                                || (f.farm.harvests == g.source.harvest
                                    && f.farm.grain[g.source.index] != Grain::Gifted(g.source.home))
                        })
            }) {
                return false;
            }
            if self.residents().any(|id| {
                let from_history: Vec<_> = history
                    .iter()
                    .filter(|g| g.donor == id)
                    .map(|g| g.date)
                    .collect();
                let from_deeds: Vec<_> = s
                    .people
                    .get(id)
                    .into_iter()
                    .flat_map(|p| p.deeds.iter())
                    .filter(|d| d.kind == deed(site))
                    .map(|d| d.date)
                    .collect();
                from_history != from_deeds
            }) {
                return false;
            }
            if history.iter().filter(|g| !g.eaten).count() > 1 {
                return false;
            }
        }
        if history(Site::Lind)
            .iter()
            .any(|g| history(Site::Alva).iter().any(|q| q.source == g.source))
        {
            return false;
        }
        let j = self.journey.as_ref();
        if self.families.iter().enumerate().any(|(slot, f)| {
            f.field.as_ref().is_some_and(|f| {
                f.farm
                    .grain
                    .iter()
                    .enumerate()
                    .any(|(index, grain)| match *grain {
                        Grain::GiftCarried(id) => j.is_none_or(|j| {
                            !j.carrying()
                                || j.actor != id
                                || j.source
                                    != Some(Source {
                                        home: id_for(slot),
                                        harvest: f.farm.harvests,
                                        index,
                                    })
                        }),
                        Grain::Gifted(home) => {
                            home != id_for(slot)
                                || !Site::ALL
                                    .into_iter()
                                    .flat_map(|site| history(site))
                                    .any(|g| {
                                        g.source
                                            == Source {
                                                home,
                                                harvest: f.farm.harvests,
                                                index,
                                            }
                                    })
                        }
                        _ => false,
                    })
            })
        }) {
            return false;
        }
        if s.farm
            .grain
            .iter()
            .any(|g| matches!(g, Grain::GiftCarried(_) | Grain::Gifted(_)))
        {
            return false;
        }
        let Some(j) = j else {
            return true;
        };
        let Some((slot, offset)) = self.resident_adult_slot(j.actor) else {
            return false;
        };
        let f = &self.families[slot];
        let saved_home = if offset == 0 {
            f.position
        } else {
            f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
        };
        let on_trail = match j.leg {
            Leg::TrailOut if j.waypoint > 0 && j.waypoint <= steps(j.destination) => {
                crate::landscape::distance_to_segment(
                    j.position,
                    gift_trail(j.destination, j.waypoint - 1),
                    gift_trail(j.destination, j.waypoint),
                ) < 0.015
            }
            Leg::TrailBack if j.waypoint < steps(j.destination) => {
                crate::landscape::distance_to_segment(
                    j.position,
                    gift_trail(j.destination, j.waypoint + 1),
                    gift_trail(j.destination, j.waypoint),
                ) < 0.015
            }
            Leg::TrailOut | Leg::TrailBack => false,
            Leg::ToShelf | Leg::ToApproach => j.position.distance(approach(j.destination)) < 10.,
            _ => j.position.y >= -82.,
        };
        self.completed_homes() >= REQUIRED_HOMES
            && s.independent_family(j.destination)
                .is_some_and(|f| f.aftermath.is_none())
            && j.slot == slot
            && crate::world::walkable(j.position)
            && crate::world::walkable(j.home)
            && j.facing.is_finite()
            && j.elapsed.is_finite()
            && j.elapsed >= 0.
            && on_trail
            && (!j.active()
                || (j.home.distance(saved_home) < 0.001
                    && j.position.distance(j.home) <= j.elapsed as f32 * super::SPEED + 0.15))
            && j.route.as_ref().is_none_or(Route::valid)
            && j.waypoint <= steps(j.destination)
            && (!matches!(j.leg, Leg::TrailOut | Leg::TrailBack) || j.route.is_none())
            && (j.leg != Leg::Queued || (j.elapsed == 0. && j.route.is_none()))
            && j.source.is_some() == (j.carrying() || j.delivered())
            && j.source.is_none_or(|source| {
                source.home == id_for(slot)
                    && source.index < GRAIN_UNITS
                    && source.harvest > 0
                    && f.field.as_ref().is_some_and(|f| {
                        if j.carrying() {
                            f.farm.harvests == source.harvest
                                && f.farm.grain[source.index] == Grain::GiftCarried(j.actor)
                        } else {
                            history(j.destination).iter().any(|g| {
                                g.source == source
                                    && g.donor == j.actor
                                    && j.elapsed >= g.outbound_seconds
                                    && j.position.distance(access(j.destination))
                                        <= (j.elapsed - g.outbound_seconds) as f32 * super::SPEED
                                            + 0.15
                            })
                        }
                    })
            })
            && (!j.active()
                || (!self.herd_active(j.actor)
                    && !self.water_active(j.actor)
                    && !self.pasture_active(j.actor)
                    && !self.poultry_active(j.actor)
                    && !self.smithy_active(j.actor)
                    && !self
                        .workshops
                        .iter()
                        .any(|w| w.actor() == j.actor && w.active())
                    && !self.skiff_active(j.actor)
                    && !self.hunt_active(j.actor)
                    && !self.forestry_active(j.actor)
                    && self.salter_id() != Some(j.actor)
                    && if offset == 0 {
                        f.free_for_salting()
                    } else {
                        f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                    }))
    }
}
