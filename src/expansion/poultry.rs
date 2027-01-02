//! Household-local poultry uses the founding hens' deterministic cycles and
//! egg ledger, but a separate paid acquisition and permanent farmyard.
use super::{Expansion, blocks, door, id_for, member, walk_actor};
use crate::{
    people::DeedKind,
    poultry::{Egg, Poultry},
    settlers::Pose,
    simulation::{LogLocation as L, STOCKPILE, Settlement},
    trade::TRADE_WORK,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const CENTRE: Vec2 = Vec2::new(4.10, 1.90);
const SCALE: f32 = 0.66;
const RADIUS: f32 = 2.45;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Queued,
    Fetch,
    Pay,
    BringHens,
    ReturnHome,
    ReturnEmpty,
    Ready,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct LocalPoultry {
    pub slot: usize,
    actor: u32,
    #[serde(with = "crate::session::vector")]
    centre: Vec2,
    turn: u8,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    leg: Leg,
    timber: Option<usize>,
    payment: Option<usize>,
    pub flock: Option<Poultry>,
}
impl LocalPoultry {
    pub fn angle(&self) -> f32 {
        self.turn as f32 * std::f32::consts::FRAC_PI_2
    }
    pub fn map(&self, p: Vec2) -> Vec2 {
        let v = (p - CENTRE) * SCALE;
        let (sin, cos) = self.angle().sin_cos();
        self.centre + Vec2::new(cos * v.x + sin * v.y, -sin * v.x + cos * v.y)
    }
    fn active(&self) -> bool {
        !matches!(self.leg, Leg::Queued | Leg::Ready)
    }
    fn status(&self) -> &'static str {
        match self.leg {
            Leg::Queued => "Hens ordered: waiting for surplus timber and a free adult",
            Leg::Fetch => "Fetching a timber payment for hens",
            Leg::Pay => "Carrying timber to the shore booth",
            Leg::BringHens => "Bringing the household's two hens home",
            Leg::ReturnHome => "Returning from the new hen yard",
            Leg::ReturnEmpty => "Returning; no spare timber",
            Leg::Ready => "Own hen yard ready",
        }
    }
    fn state(&mut self, leg: Leg) {
        self.leg = leg;
        self.route = None;
    }
    fn walk(&mut self, target: Vec2, dt: f64, e: &Expansion) -> bool {
        walk_actor(
            &mut self.position,
            &mut self.facing,
            &mut self.route,
            target,
            dt,
            &|p| blocks(p, e),
        )
    }
    fn scale(&self) -> f32 {
        [1., super::PARTNER_SCALE][member(self.actor).unwrap().1]
    }
    pub fn crate_pose(&self) -> Option<(Vec2, f32, f32)> {
        (self.leg == Leg::BringHens).then(|| (self.position, self.facing, self.scale()))
    }
    fn safe(&self, e: &Expansion) -> bool {
        self.turn < 4
            && !e.pasture_site_reserved(self.centre, RADIUS)
            && self.centre.distance(door(self.slot)) <= 10.
            && !e
                .local_poultry
                .iter()
                .any(|q| q.slot != self.slot && q.centre.distance(self.centre) < RADIUS * 2.)
            && !e
                .workshops
                .iter()
                .any(|w| w.site.distance(self.centre) < RADIUS + 1.8)
            && e.smithy
                .as_ref()
                .is_none_or(|j| j.site.distance(self.centre) >= RADIUS + 1.8)
            && (0..=12).all(|x| {
                (0..=8).all(|z| {
                    let p = self.map(Vec2::new(1.1 + x as f32 * 0.5, -0.1 + z as f32 * 0.5));
                    crate::world::walkable(p)
                        && !blocks(p, e)
                        && !super::SITES.iter().any(|q| {
                            let d = (p - *q).abs();
                            d.x < 1.85 && d.y < 2.4
                        })
                        && !super::fields::CENTERS.iter().any(|q| {
                            let d = (p - *q).abs();
                            d.x < 1.65 && d.y < 1.5
                        })
                        && p.distance(door(self.slot)) > 0.65
                })
            })
    }
}
impl Expansion {
    pub(crate) fn local_hens(&self, slot: usize) -> Option<&LocalPoultry> {
        self.local_poultry.iter().find(|p| p.slot == slot)
    }
    pub(crate) fn egg_food(&self, home: u32) -> usize {
        super::slot_for(home)
            .and_then(|slot| self.local_hens(slot))
            .and_then(|p| p.flock.as_ref())
            .map_or(0, Poultry::pantry)
    }
    pub(crate) fn can_order_hens(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(slot, _)| self.local_hens(slot).is_none())
    }
    pub(crate) fn order_hens(&mut self, id: u32) -> bool {
        if !self.can_order_hens(id) {
            return false;
        }
        let (slot, _) = member(id).unwrap();
        let home = door(slot);
        let mut candidates: Vec<_> = (-8..=8)
            .flat_map(|x| (-8..=8).map(move |z| home + Vec2::new(x as f32, z as f32)))
            .collect();
        candidates.sort_by(|a, b| {
            a.distance_squared(home)
                .total_cmp(&b.distance_squared(home))
        });
        let Some(p) = candidates
            .into_iter()
            .flat_map(|centre| {
                (0..4).map(move |turn| LocalPoultry {
                    slot,
                    actor: id,
                    centre,
                    turn,
                    position: home,
                    home,
                    facing: 0.,
                    route: None,
                    leg: Leg::Queued,
                    timber: None,
                    payment: None,
                    flock: None,
                })
            })
            .find(|p| {
                !super::water::reserved(p.centre, RADIUS)
                    && !self.textile_site_reserved(p.centre, RADIUS)
                    && !self.herd_site_reserved(p.centre, RADIUS)
                    && p.safe(self)
                    && Route::plan_avoiding(TRADE_WORK, p.map(crate::poultry::REST), |q| {
                        blocks(q, self)
                    })
                    .is_some()
                    && Route::plan_avoiding(p.map(crate::poultry::REST), home, |q| blocks(q, self))
                        .is_some()
            })
        else {
            return false;
        };
        self.local_poultry.push(p);
        true
    }
    pub(crate) fn poultry_site_reserved(&self, pos: Vec2) -> bool {
        self.poultry_clearance(pos, 1.8)
    }
    pub(crate) fn poultry_clearance(&self, pos: Vec2, margin: f32) -> bool {
        self.local_poultry
            .iter()
            .any(|p| p.centre.distance(pos) < RADIUS + margin)
    }
    pub(crate) fn poultry_active(&self, id: u32) -> bool {
        self.local_poultry
            .iter()
            .any(|p| p.actor == id && p.active())
    }
    pub(crate) fn poultry_status(&self, id: u32) -> Option<&'static str> {
        let (slot, _) = member(id)?;
        let p = self.local_hens(slot)?;
        (p.actor == id || p.flock.is_some()).then(|| p.status())
    }
    pub(crate) fn local_child(&self, id: u32) -> Option<&LocalPoultry> {
        let (slot, offset) = member(id)?;
        (offset == 2 && self.member_ids(slot)[2] == id).then_some(())?;
        self.local_hens(slot).filter(|p| p.flock.is_some())
    }
    pub(crate) fn local_egg_order(&mut self, id: u32, feed: bool) -> bool {
        if self.local_child(id).is_none() {
            return false;
        }
        let (slot, _) = member(id).unwrap();
        let p = self
            .local_poultry
            .iter_mut()
            .find(|p| p.slot == slot)
            .unwrap()
            .flock
            .as_mut()
            .unwrap();
        if feed {
            p.order_feed()
        } else {
            p.order_collect()
        }
    }
    pub(super) fn poultry_pose(&self, id: u32) -> Option<Pose> {
        if let Some(p) = self.local_child(id) {
            let child = &p.flock.as_ref()?.child;
            let position = p.map(child.position);
            return Some(Pose {
                position,
                yaw: child.facing + p.angle(),
                scale: 0.58,
                stride: if child.phase.walking() {
                    (child.position.x * 8. + child.position.y * 5.).sin() * 0.32
                } else {
                    0.
                },
                activity: child.phase.label(),
            });
        }
        let p = self
            .local_poultry
            .iter()
            .find(|p| p.actor == id && p.active())?;
        Some(Pose {
            position: p.position,
            yaw: p.facing,
            scale: p.scale(),
            stride: if p.route.is_some() {
                (p.position.x * 7. + p.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: p.status(),
        })
    }
    pub(crate) fn poultry_carries_log(&self, id: u32) -> bool {
        self.local_poultry
            .iter()
            .any(|p| p.actor == id && p.timber.is_some())
    }
    pub(crate) fn poultry_carrying(&self, id: u32) -> bool {
        self.local_poultry
            .iter()
            .any(|p| p.actor == id && (p.timber.is_some() || p.leg == Leg::BringHens))
            || self
                .local_child(id)
                .is_some_and(|p| p.flock.as_ref().unwrap().eggs.contains(&Egg::Carried))
    }
    pub(super) fn poultry_carrier(&self, log: usize) -> Option<(Vec2, f32, f32)> {
        let p = self.local_poultry.iter().find(|p| p.timber == Some(log))?;
        Some((p.position, p.facing, p.scale()))
    }
    pub(super) fn poultry_cargo(&self) -> impl Iterator<Item = super::Cargo> + '_ {
        self.local_poultry
            .iter()
            .filter_map(|p| p.timber.map(super::Cargo::Wood))
    }
    pub(super) fn claim_poultry(&mut self, s: &Settlement) {
        if !super::workshops::spare_timber(s) {
            return;
        }
        for i in 0..self.local_poultry.len() {
            let p = &self.local_poultry[i];
            if p.leg != Leg::Queued {
                continue;
            }
            let id = p.actor;
            let (slot, offset) = member(id).unwrap();
            let f = &self.families[slot];
            if self.specialist_active(id)
                || self.skiff_active(id)
                || self.hunt_active(id)
                || self.forestry_active(id)
                || self.salter_id() == Some(id)
                || (offset == 0 && !f.free_for_salting())
                || (offset == 1 && f.supplies.as_ref().is_some_and(|p| p.partner_away()))
            {
                continue;
            }
            let at = if offset == 0 {
                f.position
            } else {
                f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
            };
            let yard = p.map(crate::poultry::REST);
            if Route::plan_avoiding(at, STOCKPILE, |q| blocks(q, self)).is_none()
                || Route::plan_avoiding(yard, at, |q| blocks(q, self)).is_none()
            {
                continue;
            }
            let p = &mut self.local_poultry[i];
            p.home = at;
            p.position = at;
            p.facing = 0.;
            p.state(Leg::Fetch);
        }
    }
    pub(super) fn advance_poultry(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.local_poultry.len() {
            let mut p = self.local_poultry[i].clone();
            let home = id_for(p.slot);
            match p.leg {
                Leg::Queued | Leg::Ready => {}
                Leg::Fetch => {
                    if p.walk(STOCKPILE, dt, self) {
                        if super::workshops::spare_timber(s)
                            && let Some(log) = s.logs.iter().position(|&l| l == L::Stored)
                        {
                            s.logs[log] = L::Carried;
                            p.timber = Some(log);
                            p.state(Leg::Pay);
                        } else {
                            p.state(Leg::ReturnEmpty);
                        }
                    }
                }
                Leg::Pay => {
                    if p.walk(TRADE_WORK, dt, self) {
                        let log = p.timber.take().unwrap();
                        s.logs[log] = L::PoultryTrade(home);
                        p.payment = Some(log);
                        p.state(Leg::BringHens);
                    }
                }
                Leg::BringHens => {
                    if p.walk(p.map(crate::poultry::REST), dt, self) {
                        p.flock = Some(Poultry::default());
                        s.people
                            .record(p.actor, s.calendar.date(), DeedKind::AcquiredHens);
                        p.state(Leg::ReturnHome);
                    }
                }
                Leg::ReturnHome | Leg::ReturnEmpty => {
                    if p.walk(p.home, dt, self) {
                        p.state(if p.flock.is_some() {
                            Leg::Ready
                        } else {
                            Leg::Queued
                        });
                    }
                }
            }
            if let Some(f) = &mut p.flock {
                f.advance(dt, s.household_routine);
            }
            self.local_poultry[i] = p;
        }
    }
    pub(crate) fn valid_local_poultry(&self, s: &Settlement) -> bool {
        self.local_poultry.iter().enumerate().all(|(i, p)| {
            let Some((slot, offset)) = self.resident_adult_slot(p.actor) else {
                return false;
            };
            let f = &self.families[slot];
            p.slot == slot
                && !self.local_poultry[..i].iter().any(|q| q.slot == slot)
                && p.safe(self)
                && crate::world::walkable(p.position)
                && crate::world::walkable(p.home)
                && p.facing.is_finite()
                && p.route.as_ref().is_none_or(Route::valid)
                && (p.timber.is_some() == (p.leg == Leg::Pay))
                && p.timber
                    .is_none_or(|log| s.logs.get(log) == Some(&L::Carried))
                && (p.payment.is_some()
                    == matches!(p.leg, Leg::BringHens | Leg::ReturnHome | Leg::Ready))
                && p.payment
                    .is_none_or(|log| s.logs.get(log) == Some(&L::PoultryTrade(id_for(slot))))
                && (p.flock.is_some() == matches!(p.leg, Leg::ReturnHome | Leg::Ready))
                && p.flock.as_ref().is_none_or(|flock| {
                    flock.valid(f.supplies.as_ref().map_or(0, |p| p.household.eggs_used))
                        && crate::world::walkable(p.map(flock.child.position))
                        && !blocks(p.map(flock.child.position), self)
                })
                && (!p.active()
                    || (!self.pasture_active(p.actor)
                        && !self.smithy_active(p.actor)
                        && !self
                            .workshops
                            .iter()
                            .any(|w| w.actor() == p.actor && w.active())
                        && !self.skiff_active(p.actor)
                        && !self.hunt_active(p.actor)
                        && !self.forestry_active(p.actor)
                        && self.salter_id() != Some(p.actor)
                        && if offset == 0 {
                            f.free_for_salting()
                        } else {
                            f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                        }))
        }) && self.families.iter().enumerate().all(|(slot, f)| {
            f.supplies.as_ref().is_none_or(|supply| {
                let used = supply.household.eggs_used;
                let local = self.local_hens(slot).and_then(|p| p.flock.as_ref());
                local.map_or(used == 0, |p| p.valid(used))
            })
        }) && s.logs.iter().enumerate().all(|(i, l)| match *l {
            L::PoultryTrade(home) => self
                .local_poultry
                .iter()
                .any(|p| id_for(p.slot) == home && p.payment == Some(i)),
            _ => true,
        })
    }
}
