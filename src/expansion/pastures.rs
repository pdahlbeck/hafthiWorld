//! Paid, household-owned pastures. Unlike the founding trade flock, wool
//! remains at its own farm. The shared acquisition and yard rules can support
//! other pasture animals without touching the coastal trade round.
use super::{Expansion, blocks, door, id_for, member, walk_actor};
use crate::{
    livestock::{Flock, PASTURE_GATE, SHEEP_COUNT, WOOL_PER_SHEEP, WoolLocation as W},
    people::DeedKind,
    settlers::Pose,
    simulation::{LogLocation as L, STOCKPILE, Settlement},
    trade::TRADE_WORK,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const CENTRE: Vec2 = Vec2::new(6.8, -3.2);
const RADIUS: f32 = 2.45;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Queued,
    Fetch,
    Pay,
    LeadSheep,
    ReturnHome,
    ReturnEmpty,
    Ready,
    ShearQueued,
    Approach,
    Clip,
    Pickup,
    Store,
    ReturnShear,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Pasture {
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
    pub flock: Option<Flock>,
    target: Option<usize>,
    bundle: Option<usize>,
    work: f64,
}
impl Pasture {
    pub fn angle(&self) -> f32 {
        self.turn as f32 * std::f32::consts::FRAC_PI_2
    }
    pub fn map(&self, p: Vec2) -> Vec2 {
        let v = p - CENTRE;
        let (sin, cos) = self.angle().sin_cos();
        self.centre + Vec2::new(cos * v.x + sin * v.y, -sin * v.x + cos * v.y)
    }
    fn active(&self) -> bool {
        !matches!(self.leg, Leg::Queued | Leg::Ready | Leg::ShearQueued)
    }
    pub fn leading(&self) -> Option<(Vec2, f32)> {
        (self.leg == Leg::LeadSheep).then_some((self.position, self.facing))
    }
    pub fn bundle_pose(&self, i: usize) -> Option<(Vec2, f32)> {
        let f = self.flock.as_ref()?;
        match f.wool[i] {
            W::Ground => Some((self.map(f.ground[i]), 0.)),
            W::Carried if self.bundle == Some(i) => {
                let front = Vec2::new(self.facing.sin(), self.facing.cos());
                Some((self.position + front * 0.38, self.scale() * 0.98))
            }
            W::Stored => Some((self.storage(i), 0.18)),
            _ => None,
        }
    }
    pub(crate) fn rack_position(&self) -> Vec2 {
        self.map(Vec2::new(6.37, -1.65))
    }
    fn storage(&self, i: usize) -> Vec2 {
        // Four distinct positions at the home side of the pasture.
        self.map(Vec2::new(5.65 + i as f32 * 0.48, -1.65))
    }
    fn status(&self) -> &'static str {
        match self.leg {
            Leg::Queued => "Sheep ordered: waiting for surplus timber and a free adult",
            Leg::Fetch => "Fetching a timber payment for sheep",
            Leg::Pay => "Carrying timber to the shore booth",
            Leg::LeadSheep => "Leading two sheep to the household pasture",
            Leg::ReturnHome => "Returning from the new pasture",
            Leg::ReturnEmpty => "Returning; no spare timber",
            Leg::Ready => "Own pasture ready",
            Leg::ShearQueued => "Own shearing queued; waiting for a free adult",
            Leg::Approach => "Walking to the household sheep",
            Leg::Clip => "Shearing the household sheep",
            Leg::Pickup => "Collecting the clipped fleece",
            Leg::Store => "Carrying fleece to the household wool rack",
            Leg::ReturnShear => "Returning from the household wool rack",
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
    fn safe(&self, e: &Expansion) -> bool {
        self.turn < 4
            && self.centre.distance(door(self.slot)) <= 15.
            && !e
                .pastures
                .iter()
                .any(|q| q.slot != self.slot && q.centre.distance(self.centre) < RADIUS * 2.)
            && !e.poultry_clearance(self.centre, RADIUS)
            && !e
                .workshops
                .iter()
                .any(|w| w.site.distance(self.centre) < RADIUS + 1.8)
            && e.smithy
                .as_ref()
                .is_none_or(|j| j.site.distance(self.centre) >= RADIUS + 1.8)
            && (0..=7).all(|x| {
                (0..=7).all(|z| {
                    let p = self.map(Vec2::new(5.1 + x as f32 * 0.5, -4.7 + z as f32 * 0.5));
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
                        && super::SITES
                            .iter()
                            .enumerate()
                            .all(|(slot, _)| p.distance(door(slot)) > 0.8)
                })
            })
    }
}
impl Expansion {
    pub(crate) fn local_pasture(&self, slot: usize) -> Option<&Pasture> {
        self.pastures.iter().find(|p| p.slot == slot)
    }
    pub(crate) fn pasture_site_reserved(&self, pos: Vec2, margin: f32) -> bool {
        self.pastures
            .iter()
            .any(|p| p.centre.distance(pos) < RADIUS + margin)
    }
    pub(crate) fn can_order_sheep(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(slot, _)| self.local_pasture(slot).is_none())
    }
    pub(crate) fn order_sheep(&mut self, id: u32) -> bool {
        if !self.can_order_sheep(id) {
            return false;
        }
        let (slot, _) = member(id).unwrap();
        let home = door(slot);
        let mut candidates: Vec<_> = (-13..=13)
            .flat_map(|x| (-13..=13).map(move |z| home + Vec2::new(x as f32, z as f32)))
            .collect();
        candidates.sort_by(|a, b| {
            a.distance_squared(home)
                .total_cmp(&b.distance_squared(home))
        });
        let Some(p) = candidates
            .into_iter()
            .flat_map(|centre| {
                (0..4).map(move |turn| Pasture {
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
                    target: None,
                    bundle: None,
                    work: 0.,
                })
            })
            .find(|p| {
                !super::water::reserved(p.centre, RADIUS)
                    && !self.textile_site_reserved(p.centre, RADIUS)
                    && !self.herd_site_reserved(p.centre, RADIUS)
                    && p.safe(self)
                    && Route::plan_avoiding(TRADE_WORK, p.map(PASTURE_GATE), |q| blocks(q, self))
                        .is_some()
                    && Route::plan_avoiding(p.map(PASTURE_GATE), home, |q| blocks(q, self))
                        .is_some()
            })
        else {
            return false;
        };
        self.pastures.push(p);
        true
    }
    pub(crate) fn can_shear_own(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .and_then(|(slot, _)| self.local_pasture(slot))
            .is_some_and(|p| {
                p.leg == Leg::Ready
                    && p.flock
                        .as_ref()
                        .is_some_and(|f| f.wool.contains(&W::Fleece))
            })
    }
    pub(crate) fn order_shear_own(&mut self, id: u32) -> bool {
        if !self.can_shear_own(id) {
            return false;
        }
        let (slot, _) = member(id).unwrap();
        let p = self.pastures.iter_mut().find(|p| p.slot == slot).unwrap();
        p.actor = id;
        p.state(Leg::ShearQueued);
        true
    }
    pub(crate) fn pasture_active(&self, id: u32) -> bool {
        self.pastures.iter().any(|p| p.actor == id && p.active())
    }
    pub(crate) fn pasture_status(&self, id: u32) -> Option<&'static str> {
        let (slot, _) = member(id)?;
        let p = self.local_pasture(slot)?;
        (p.actor == id || p.flock.is_some()).then(|| p.status())
    }
    pub(super) fn pasture_pose(&self, id: u32) -> Option<Pose> {
        let p = self.pastures.iter().find(|p| p.actor == id && p.active())?;
        Some(Pose {
            position: p.position,
            yaw: p.facing,
            scale: p.scale(),
            stride: if p.route.is_some() {
                (p.position.x * 7. + p.position.y * 5.).sin() * 0.35
            } else if p.leg == Leg::Clip {
                (p.work as f32 * 6.).sin() * 0.08
            } else {
                0.
            },
            activity: p.status(),
        })
    }
    pub(crate) fn pasture_motion(&self, id: u32) -> Option<f32> {
        self.pastures
            .iter()
            .find(|p| p.actor == id && p.leg == Leg::Clip)
            .map(|p| p.work as f32)
    }
    pub(crate) fn pasture_carries_log(&self, id: u32) -> bool {
        self.pastures
            .iter()
            .any(|p| p.actor == id && p.timber.is_some())
    }
    pub(crate) fn pasture_carrying(&self, id: u32) -> bool {
        self.pastures
            .iter()
            .any(|p| p.actor == id && (p.timber.is_some() || p.bundle.is_some()))
    }
    pub(super) fn pasture_carrier(&self, log: usize) -> Option<(Vec2, f32, f32)> {
        let p = self.pastures.iter().find(|p| p.timber == Some(log))?;
        Some((p.position, p.facing, p.scale()))
    }
    pub(super) fn pasture_cargo(&self) -> impl Iterator<Item = super::Cargo> + '_ {
        self.pastures
            .iter()
            .filter_map(|p| p.timber.map(super::Cargo::Wood))
    }
    pub(super) fn claim_pastures(&mut self, s: &Settlement) {
        for i in 0..self.pastures.len() {
            let p = &self.pastures[i];
            if !(p.leg == Leg::ShearQueued
                || p.leg == Leg::Queued && super::workshops::spare_timber(s))
            {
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
            let gate = p.map(PASTURE_GATE);
            let task = if p.leg == Leg::Queued {
                STOCKPILE
            } else {
                gate
            };
            if Route::plan_avoiding(at, task, |q| blocks(q, self)).is_none()
                || Route::plan_avoiding(gate, at, |q| blocks(q, self)).is_none()
            {
                continue;
            }
            let p = &mut self.pastures[i];
            p.home = at;
            p.position = at;
            p.facing = 0.;
            if p.leg == Leg::Queued {
                p.state(Leg::Fetch);
            } else {
                p.target = p
                    .flock
                    .as_ref()
                    .unwrap()
                    .sheep
                    .iter()
                    .position(|q| !q.shorn);
                p.flock.as_mut().unwrap().sheep[p.target.unwrap()].ordered = true;
                p.state(Leg::Approach);
            }
        }
    }
    pub(super) fn advance_pastures(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.pastures.len() {
            let mut p = self.pastures[i].clone();
            let home = id_for(p.slot);
            match p.leg {
                Leg::Queued | Leg::Ready | Leg::ShearQueued => {}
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
                        s.logs[log] = L::SheepTrade(home);
                        p.payment = Some(log);
                        p.state(Leg::LeadSheep);
                    }
                }
                Leg::LeadSheep => {
                    if p.walk(p.map(PASTURE_GATE), dt, self) {
                        p.flock = Some(Flock::default());
                        s.people
                            .record(p.actor, s.calendar.date(), DeedKind::AcquiredSheep);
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
                Leg::Approach => {
                    let at = p.map(p.flock.as_ref().unwrap().sheep[p.target.unwrap()].position);
                    if p.walk(at + Vec2::new(0.35, 0.), dt, self) {
                        let delta = at - p.position;
                        p.facing = delta.x.atan2(delta.y);
                        p.work = 0.;
                        p.state(Leg::Clip);
                    }
                }
                Leg::Clip => {
                    p.work += dt;
                    if p.work >= 4.0 {
                        let which = p.target.take().unwrap();
                        assert!(p.flock.as_mut().unwrap().clip_local(which));
                        p.work = 0.;
                        p.state(Leg::Pickup);
                    }
                }
                Leg::Pickup => {
                    let f = p.flock.as_ref().unwrap();
                    if let Some(j) = f.wool.iter().position(|&w| w == W::Ground) {
                        let dest = p.map(f.ground[j]);
                        if p.walk(dest, dt, self) {
                            p.flock.as_mut().unwrap().wool[j] = W::Carried;
                            p.bundle = Some(j);
                            p.state(Leg::Store);
                        }
                    } else if let Some(j) = f.sheep.iter().position(|s| !s.shorn) {
                        p.target = Some(j);
                        p.flock.as_mut().unwrap().sheep[j].ordered = true;
                        p.state(Leg::Approach);
                    } else {
                        s.people
                            .record(p.actor, s.calendar.date(), DeedKind::StoredOwnWool);
                        p.state(Leg::ReturnShear);
                    }
                }
                Leg::Store => {
                    let j = p.bundle.unwrap();
                    if p.walk(p.storage(j), dt, self) {
                        p.flock.as_mut().unwrap().wool[j] = W::Stored;
                        p.bundle = None;
                        p.state(Leg::Pickup);
                    }
                }
                Leg::ReturnShear => {
                    if p.walk(p.home, dt, self) {
                        p.state(Leg::Ready);
                    }
                }
            }
            if let Some(f) = &mut p.flock {
                f.graze(dt);
            }
            self.pastures[i] = p;
        }
    }
    pub(crate) fn valid_pastures(&self, s: &Settlement) -> bool {
        self.pastures.iter().enumerate().all(|(i, p)| {
            let Some((slot, offset)) = self.resident_adult_slot(p.actor) else {
                return false;
            };
            let f = &self.families[slot];
            p.slot == slot
                && !self.pastures[..i].iter().any(|q| q.slot == slot)
                && p.safe(self)
                && crate::world::walkable(p.position)
                && crate::world::walkable(p.home)
                && p.facing.is_finite()
                && p.route.as_ref().is_none_or(Route::valid)
                && p.work.is_finite()
                && p.work >= 0.
                && p.work < 4.0
                && (p.timber.is_some() == (p.leg == Leg::Pay))
                && p.timber
                    .is_none_or(|log| s.logs.get(log) == Some(&L::Carried))
                && (p.payment.is_some()
                    == !matches!(
                        p.leg,
                        Leg::Queued | Leg::Fetch | Leg::Pay | Leg::ReturnEmpty
                    ))
                && p.payment
                    .is_none_or(|log| s.logs.get(log) == Some(&L::SheepTrade(id_for(slot))))
                && (p.flock.is_some()
                    == matches!(
                        p.leg,
                        Leg::ReturnHome
                            | Leg::Ready
                            | Leg::ShearQueued
                            | Leg::Approach
                            | Leg::Clip
                            | Leg::Pickup
                            | Leg::Store
                            | Leg::ReturnShear
                    ))
                && (p.target.is_some() == matches!(p.leg, Leg::Approach | Leg::Clip))
                && (p.bundle.is_some() == (p.leg == Leg::Store))
                && p.flock.as_ref().is_none_or(|flock| {
                    flock.valid_local_state()
                        && flock.craft_location().is_none()
                        && flock.sheep.iter().enumerate().all(|(j, sheep)| {
                            crate::world::walkable(p.map(sheep.position))
                                && sheep.yaw.is_finite()
                                && (sheep.ordered && !sheep.shorn) == (p.target == Some(j))
                                && flock.wool[j * WOOL_PER_SHEEP..(j + 1) * WOOL_PER_SHEEP]
                                    .iter()
                                    .all(|w| (*w == W::Fleece) == !sheep.shorn)
                        })
                        && p.target.is_none_or(|j| {
                            j < SHEEP_COUNT && flock.sheep[j].ordered && !flock.sheep[j].shorn
                        })
                        && flock.wool.iter().enumerate().all(|(j, w)| {
                            matches!(w, W::Fleece | W::Ground | W::Carried | W::Stored)
                                && (*w == W::Carried) == (p.bundle == Some(j))
                                && (*w != W::Ground
                                    || crate::world::walkable(p.map(flock.ground[j])))
                        })
                        && p.bundle
                            .is_none_or(|j| flock.wool.get(j) == Some(&W::Carried))
                })
                && (!p.active()
                    || (!self.poultry_active(p.actor)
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
        }) && s.logs.iter().enumerate().all(|(i, l)| match *l {
            L::SheepTrade(home) => self
                .pastures
                .iter()
                .any(|p| id_for(p.slot) == home && p.payment == Some(i)),
            _ => true,
        })
    }
}
