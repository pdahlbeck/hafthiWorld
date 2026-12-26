//! Renewable well water is fetched by actual settled household members.
//! Separate vessels and records avoid changing the existing food or wood ledger.
use super::{Expansion, Phase, blocks, door, member, walk_actor};
use crate::{settlers::Pose, simulation::Settlement, woodland::Route};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const CAPACITY: usize = 2;
const FILL_SECONDS: f64 = 2.8;
const USE_SECONDS: f64 = 38.;
pub const CENTER: Vec2 = Vec2::new(3.3, -5.7);
pub const DRAW: Vec2 = Vec2::new(2.35, -5.7);
const QUEUE: [Vec2; super::SITES.len()] = [
    Vec2::new(2.35, -4.25),
    Vec2::new(1.45, -5.12),
    Vec2::new(1.55, -6.0),
    Vec2::new(2.2, -6.7),
    Vec2::new(3.3, -7.0),
    Vec2::new(4.35, -6.6),
    Vec2::new(4.5, -5.65),
    Vec2::new(3.9, -4.25),
];
pub fn footprint(p: Vec2) -> bool {
    p.distance_squared(CENTER) < 0.69_f32.powi(2)
}
pub(super) fn reserved(p: Vec2, radius: f32) -> bool {
    p.distance(CENTER) < radius + 1.65 || QUEUE.iter().any(|q| p.distance(*q) < radius + 0.45)
}
pub fn store_position(slot: usize, vessel: usize) -> Vec2 {
    door(slot) + Vec2::new(-0.42 + vessel as f32 * 0.27, 0.78)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    ToQueue,
    Waiting,
    ToWell,
    Filling,
    Carry,
    ReturnYard,
}
impl Leg {
    fn label(self) -> &'static str {
        match self {
            Self::ToQueue => "Walking to the village well with an empty bucket",
            Self::Waiting => "Waiting for a turn at the well",
            Self::ToWell => "Walking up to the well",
            Self::Filling => "Drawing water at the well",
            Self::Carry => "Carrying a full water bucket home",
            Self::ReturnYard => "Returning to the farmyard after storing water",
        }
    }
    fn occupies_well(self) -> bool {
        matches!(self, Self::ToWell | Self::Filling)
    }
    fn walking(self) -> bool {
        matches!(
            self,
            Self::ToQueue | Self::ToWell | Self::Carry | Self::ReturnYard
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Trip {
    actor: u32,
    vessel: usize,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    leg: Leg,
    work: f64,
}
impl Trip {
    fn state(&mut self, leg: Leg) {
        self.leg = leg;
        self.route = None;
        self.work = 0.;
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
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct WaterHome {
    pub slot: usize,
    pub stock: [bool; CAPACITY],
    pub drawn: u64,
    pub delivered: u64,
    pub used: u64,
    pub missed: u64,
    use_elapsed: f64,
    queued: bool,
    trip: Option<Trip>,
}
impl WaterHome {
    fn new(slot: usize) -> Self {
        Self {
            slot,
            stock: [false; CAPACITY],
            drawn: 0,
            delivered: 0,
            used: 0,
            missed: 0,
            use_elapsed: 0.,
            queued: false,
            trip: None,
        }
    }
    pub fn stored(&self) -> usize {
        self.stock.iter().filter(|&&b| b).count()
    }
    fn consume(&mut self, dt: f64) {
        // Old saves do not acquire a fictional history of thirst before the
        // new water system has delivered its first real bucket.
        if self.delivered == 0 {
            return;
        }
        self.use_elapsed += dt;
        while self.use_elapsed >= USE_SECONDS {
            self.use_elapsed -= USE_SECONDS;
            if let Some(i) = self.stock.iter().position(|&b| b) {
                self.stock[i] = false;
                self.used += 1;
            } else {
                self.missed += 1;
            }
        }
    }
}

impl Expansion {
    pub(crate) fn water_home(&self, slot: usize) -> Option<&WaterHome> {
        self.water.iter().find(|h| h.slot == slot)
    }
    pub(crate) fn can_order_water(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(_, offset)| offset == 1)
    }
    pub(crate) fn order_water(&mut self, id: u32) -> bool {
        if !self.can_order_water(id) {
            return false;
        }
        let (slot, _) = member(id).unwrap();
        let h = self
            .water
            .iter()
            .position(|h| h.slot == slot)
            .unwrap_or_else(|| {
                self.water.push(WaterHome::new(slot));
                self.water.len() - 1
            });
        let h = &mut self.water[h];
        if h.queued || h.trip.is_some() {
            return false;
        }
        h.queued = true;
        true
    }
    pub(crate) fn cancel_queued_water(&mut self, id: u32) {
        if !self.can_order_water(id) {
            return;
        }
        let (slot, _) = member(id).unwrap();
        if let Some(h) = self.water.iter_mut().find(|h| h.slot == slot) {
            h.queued = false;
        }
    }
    pub(crate) fn water_active(&self, id: u32) -> bool {
        self.water
            .iter()
            .any(|h| h.trip.as_ref().is_some_and(|t| t.actor == id))
    }
    pub(crate) fn water_holds_bucket(&self, id: u32) -> bool {
        self.water.iter().any(|h| {
            h.trip
                .as_ref()
                .is_some_and(|t| t.actor == id && !matches!(t.leg, Leg::Filling | Leg::ReturnYard))
        })
    }
    pub(crate) fn water_motion(&self, id: u32) -> Option<f32> {
        self.water.iter().find_map(|h| {
            h.trip
                .as_ref()
                .filter(|t| t.actor == id && t.leg == Leg::Filling)
                .map(|t| t.work as f32)
        })
    }
    pub(super) fn water_pose(&self, id: u32) -> Option<Pose> {
        let t = self
            .water
            .iter()
            .find_map(|h| h.trip.as_ref().filter(|t| t.actor == id))?;
        Some(Pose {
            position: t.position,
            yaw: t.facing,
            scale: super::PARTNER_SCALE,
            stride: if t.leg.walking() {
                (t.position.x * 7. + t.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: t.leg.label(),
        })
    }
    pub(crate) fn water_status(&self, id: u32) -> Option<String> {
        if !self.can_order_water(id) {
            return None;
        }
        let (slot, _) = member(id)?;
        let h = self.water_home(slot)?;
        let mut status = format!(
            "Water: {}/{} buckets | {} used",
            h.stored(),
            CAPACITY,
            h.used
        );
        if h.queued {
            status.push_str(if h.stored() == CAPACITY {
                " | queued: pantry full"
            } else {
                " | queued: waits for current work"
            });
        }
        Some(status)
    }
    pub(crate) fn well_summary(&self) -> (u64, usize, usize) {
        (
            self.water
                .iter()
                .fold(0u64, |sum, h| sum.saturating_add(h.drawn)),
            self.water.iter().filter(|h| h.trip.is_some()).count(),
            self.water
                .iter()
                .filter(|h| h.trip.as_ref().is_some_and(|t| t.leg == Leg::Waiting))
                .count(),
        )
    }
    pub(super) fn claim_water(&mut self, s: &Settlement) {
        // The user can order water while routines are disabled. Automatic
        // water comes after other job claims and never displaces a real load.
        for slot in 0..self.families.len() {
            if self.families[slot].phase != Phase::Settled {
                continue;
            }
            let actor = self.member_ids(slot)[1];
            let h = self.water_home(slot);
            if h.is_some_and(|h| h.trip.is_some() || h.stored() == CAPACITY)
                || (!s.household_routine && !h.is_some_and(|h| h.queued))
            {
                continue;
            }
            if self.specialist_active(actor)
                || self.skiff_active(actor)
                || self.hunt_active(actor)
                || self.forestry_active(actor)
                || self.salter_id() == Some(actor)
            {
                continue;
            }
            let f = &self.families[slot];
            if f.supplies
                .as_ref()
                .is_some_and(|p| p.partner_away() || p.manual_partner_pending())
            {
                continue;
            }
            let start = f.yard.pose(1).position + door(slot) - crate::homestead::DOOR;
            let blocked = |p| blocks(p, self);
            let Some(route) = Route::plan_avoiding(start, QUEUE[slot], blocked) else {
                continue;
            };
            if Route::plan_avoiding(QUEUE[slot], DRAW, blocked).is_none() {
                continue;
            }
            let i = self
                .water
                .iter()
                .position(|h| h.slot == slot)
                .unwrap_or_else(|| {
                    self.water.push(WaterHome::new(slot));
                    self.water.len() - 1
                });
            let h = &mut self.water[i];
            let vessel = h.stock.iter().position(|b| !*b).unwrap();
            h.queued = false;
            h.trip = Some(Trip {
                actor,
                vessel,
                position: start,
                home: start,
                facing: 0.,
                route: Some(route),
                leg: Leg::ToQueue,
                work: 0.,
            });
        }
    }
    pub(super) fn advance_water(&mut self, s: &mut Settlement, dt: f64) {
        let mut occupied = self
            .water
            .iter()
            .any(|h| h.trip.as_ref().is_some_and(|t| t.leg.occupies_well()));
        for i in 0..self.water.len() {
            self.water[i].consume(dt);
            let Some(mut t) = self.water[i].trip.take() else {
                continue;
            };
            let slot = self.water[i].slot;
            match t.leg {
                Leg::ToQueue => {
                    if t.walk(QUEUE[slot], dt, self) {
                        t.state(Leg::Waiting);
                    }
                }
                Leg::Waiting => {
                    if !occupied {
                        occupied = true;
                        t.state(Leg::ToWell);
                    }
                }
                Leg::ToWell => {
                    if t.walk(DRAW, dt, self) {
                        t.facing = std::f32::consts::FRAC_PI_2;
                        t.state(Leg::Filling);
                    }
                }
                Leg::Filling => {
                    t.work += dt;
                    if t.work >= FILL_SECONDS {
                        self.water[i].drawn += 1;
                        t.state(Leg::Carry);
                    }
                }
                Leg::Carry => {
                    if t.walk(door(slot), dt, self) {
                        let h = &mut self.water[i];
                        debug_assert!(!h.stock[t.vessel]);
                        h.stock[t.vessel] = true;
                        h.delivered += 1;
                        // Record the first delivery; repeat use is tracked by
                        // the water ledger rather than bloating person history.
                        if h.delivered == 1 {
                            s.people.record(
                                t.actor,
                                s.calendar.date(),
                                crate::people::DeedKind::BroughtWaterHome,
                            );
                        }
                        t.state(Leg::ReturnYard);
                    }
                }
                Leg::ReturnYard => {
                    if t.walk(t.home, dt, self) {
                        continue;
                    }
                }
            }
            self.water[i].trip = Some(t);
        }
    }
    pub(crate) fn valid_water(&self) -> bool {
        self.water.len() <= super::SITES.len()
            && self
                .water
                .iter()
                .filter(|h| h.trip.as_ref().is_some_and(|t| t.leg.occupies_well()))
                .count()
                <= 1
            && self.water.iter().enumerate().all(|(i, h)| {
                let Some(f) = self.families.get(h.slot) else {
                    return false;
                };
                f.phase == Phase::Settled
                    && self.water[..i].iter().all(|q| q.slot != h.slot)
                    && h.used.checked_add(h.stored() as u64) == Some(h.delivered)
                    && h.delivered.checked_add(u64::from(
                        h.trip.as_ref().is_some_and(|t| t.leg == Leg::Carry),
                    )) == Some(h.drawn)
                    && (0.0..USE_SECONDS).contains(&h.use_elapsed)
                    && (h.delivered > 0 || (h.use_elapsed == 0. && h.missed == 0))
                    && h.trip.as_ref().is_none_or(|t| {
                        t.actor == self.member_ids(h.slot)[1]
                            && !h.queued
                            && t.vessel < CAPACITY
                            && (t.leg == Leg::ReturnYard || !h.stock[t.vessel])
                            && !self.other_specialist_active(t.actor)
                            && !self.hunt_active(t.actor)
                            && !self.skiff_active(t.actor)
                            && !self.forestry_active(t.actor)
                            && self.salter_id() != Some(t.actor)
                            && f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                            && crate::world::walkable(t.home)
                            && crate::world::walkable(t.position)
                            && !footprint(t.position)
                            && t.facing.is_finite()
                            && t.route.as_ref().is_none_or(Route::valid)
                            && (0.0..FILL_SECONDS).contains(&t.work)
                            && (t.leg == Leg::Filling || t.work == 0.)
                            && (t.leg != Leg::Filling
                                || (t.position.distance(DRAW) < 0.001 && t.route.is_none()))
                            && (t.leg != Leg::Waiting
                                || (t.position.distance(QUEUE[h.slot]) < 0.001
                                    && t.route.is_none()))
                    })
            })
    }
    pub(crate) fn water_vessel(&self, slot: usize, vessel: usize) -> Option<(Transform, bool)> {
        let h = self.water_home(slot)?;
        if h.stock[vessel] {
            let at = store_position(slot, vessel);
            return Some((
                Transform::from_xyz(at.x, crate::landscape::height(at) + 0.01, at.y),
                true,
            ));
        }
        let t = h
            .trip
            .as_ref()
            .filter(|t| t.vessel == vessel && t.leg != Leg::ReturnYard)?;
        let full = t.leg == Leg::Carry;
        if t.leg == Leg::Filling {
            let u = (t.work / FILL_SECONDS) as f32;
            let y = 0.46 - 0.60 * (std::f32::consts::PI * u).sin();
            return Some((
                Transform::from_xyz(CENTER.x, crate::landscape::height(CENTER) + y, CENTER.y),
                false,
            ));
        }
        let q = Quat::from_rotation_y(t.facing);
        let scale = super::PARTNER_SCALE;
        let origin = Vec3::new(
            t.position.x,
            crate::landscape::height(t.position),
            t.position.y,
        );
        // Same right-hand pose as the settler's generic forward carry.
        Some((
            Transform::from_translation(origin + q * Vec3::new(0.255, 0.42, 0.32) * scale)
                .with_rotation(q)
                .with_scale(Vec3::splat(scale)),
            full,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn well_and_queue_clear_existing_ground_and_all_future_farms() {
        assert!(crate::world::walkable(CENTER));
        assert!(crate::world::walkable(DRAW) && !footprint(DRAW));
        let stop = crate::world::slide(DRAW, CENTER - DRAW);
        assert!(!footprint(stop));
        assert!(stop.distance(CENTER) < DRAW.distance(CENTER));
        assert!(!footprint(crate::world::slide(CENTER, DRAW - CENTER)));
        for (i, p) in QUEUE.iter().enumerate() {
            assert!(crate::world::walkable(*p) && !footprint(*p), "{i} {p}");
            assert!(QUEUE[..i].iter().all(|q| q.distance(*p) > 0.6));
            assert!(Route::plan(door(i), *p).is_some());
            assert!(Route::plan(*p, DRAW).is_some());
            for n in 0..CAPACITY {
                assert!(crate::world::walkable(store_position(i, n)));
            }
        }
    }
}
