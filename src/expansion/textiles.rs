//! One physically owned craft-wool batch, independent of the four trade rolls.
use super::{Expansion, Pose, Skill, door, id_for, member, walk_actor};
use crate::{livestock::CraftLocation, people::DeedKind, simulation::Settlement, woodland::Route};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const WORK_TIME: f64 = 8.;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Leg {
    Queued,
    Fetch,
    Carry,
    Prepare,
    Back,
    Done,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Preparation {
    actor: u32,
    leg: Leg,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    origin: Vec2,
    facing: f32,
    route: Option<Route>,
    elapsed: f64,
}
impl Preparation {
    fn active(&self) -> bool {
        !matches!(self.leg, Leg::Queued | Leg::Done)
    }
    fn slot(&self) -> usize {
        member(self.actor).unwrap().0
    }
    fn home(&self) -> u32 {
        id_for(self.slot())
    }
    fn scale(&self) -> f32 {
        if member(self.actor).unwrap().1 == 0 {
            1.
        } else {
            super::PARTNER_SCALE
        }
    }
    fn status(&self) -> &'static str {
        match self.leg {
            Leg::Queued => "Queued: prepare the family's craft wool",
            Leg::Fetch => "Fetching raw wool from the home rack",
            Leg::Carry => "Carrying raw wool to the workbench",
            Leg::Prepare => "Separating and preparing wool fibres",
            Leg::Back => "Returning from the wool workbench",
            Leg::Done => "Prepared wool: one batch ready for spinning",
        }
    }
    fn walk(&mut self, to: Vec2, dt: f64, e: &Expansion) -> bool {
        walk_actor(
            &mut self.position,
            &mut self.facing,
            &mut self.route,
            to,
            dt,
            &|p| obstacle(p, e),
        )
    }
}
fn obstacle(p: Vec2, e: &Expansion) -> bool {
    super::blocks(p, e) || super::water::footprint(p)
}
fn pickup(slot: usize) -> Vec2 {
    door(slot) + Vec2::new(0.35, 1.12)
}
pub(crate) fn bench(slot: usize) -> Vec2 {
    let side = if super::fields::CENTERS[slot].x < door(slot).x {
        1.
    } else {
        -1.
    };
    door(slot) + Vec2::new(side * 1.85, 1.50)
}
fn workpoint(slot: usize) -> Vec2 {
    bench(slot) + Vec2::new(0., 0.62)
}

impl Expansion {
    pub(crate) fn can_prepare_wool(&self, id: u32, loc: Option<CraftLocation>) -> bool {
        self.can_order_craft(id)
            && self
                .resident_adult_slot(id)
                .is_some_and(|(slot, _)| loc == Some(CraftLocation::Home(id_for(slot))))
            && self.preparation.is_none()
    }
    pub(crate) fn order_prepare_wool(&mut self, id: u32, loc: Option<CraftLocation>) -> bool {
        if !self.can_prepare_wool(id, loc) {
            return false;
        }
        let (slot, _) = self.resident_adult_slot(id).unwrap();
        self.preparation = Some(Preparation {
            actor: id,
            leg: Leg::Queued,
            position: pickup(slot),
            origin: pickup(slot),
            facing: 0.,
            route: None,
            elapsed: 0.,
        });
        true
    }
    pub(crate) fn cancel_queued_preparation(&mut self, id: u32) {
        if self
            .preparation
            .as_ref()
            .is_some_and(|j| j.actor == id && j.leg == Leg::Queued)
        {
            self.preparation = None;
        }
    }
    pub(crate) fn textile_active(&self, id: u32) -> bool {
        self.preparation
            .as_ref()
            .is_some_and(|j| j.actor == id && j.active())
    }
    pub(crate) fn textile_carrying(&self, id: u32) -> bool {
        self.preparation
            .as_ref()
            .is_some_and(|j| j.actor == id && j.leg == Leg::Carry)
    }
    pub(crate) fn textile_elapsed(&self, id: u32) -> Option<f32> {
        self.preparation
            .as_ref()
            .filter(|j| j.actor == id && j.leg == Leg::Prepare)
            .map(|j| j.elapsed as f32)
    }
    pub(crate) fn textile_status(&self, id: u32) -> Option<&'static str> {
        self.preparation
            .as_ref()
            .filter(|j| j.actor == id)
            .map(Preparation::status)
    }
    pub(super) fn textile_pose(&self, id: u32) -> Option<Pose> {
        let j = self
            .preparation
            .as_ref()
            .filter(|j| j.actor == id && j.active())?;
        Some(Pose {
            position: j.position,
            yaw: j.facing,
            scale: j.scale(),
            stride: if j.route.is_some() {
                (j.position.x * 7. + j.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: j.status(),
        })
    }
    pub(crate) fn wool_prepared(&self) -> bool {
        self.preparation
            .as_ref()
            .is_some_and(|j| matches!(j.leg, Leg::Back | Leg::Done))
    }
    pub(crate) fn textile_bench(&self) -> Option<Vec2> {
        self.preparation
            .as_ref()
            .filter(|j| j.leg != Leg::Queued)
            .map(|j| bench(j.slot()))
    }
    // The Flock retains the batch's unique clipped source and household ownership.
    // These phases give that same physical batch a new position, never a second item.
    pub(crate) fn textile_wool_position(&self) -> Option<Vec3> {
        let j = self.preparation.as_ref()?;
        match j.leg {
            Leg::Carry => {
                let p = j.position + Vec2::new(j.facing.sin(), j.facing.cos()) * 0.36 * j.scale();
                Some(Vec3::new(
                    p.x,
                    crate::landscape::height(j.position) + 0.96 * j.scale(),
                    p.y,
                ))
            }
            Leg::Prepare | Leg::Back | Leg::Done => {
                let p = bench(j.slot());
                Some(Vec3::new(p.x, crate::landscape::height(p) + 0.71, p.y))
            }
            _ => None,
        }
    }
    pub(super) fn claim_textile(&mut self, s: &Settlement) {
        let Some(mut j) = self.preparation.clone().filter(|j| j.leg == Leg::Queued) else {
            return;
        };
        let Some((slot, offset)) = self.resident_adult_slot(j.actor) else {
            return;
        };
        let f = &self.families[slot];
        if s.flock.craft_location() != Some(CraftLocation::Home(j.home()))
            || self.specialist_active(j.actor)
            || self.salter_id() == Some(j.actor)
            || self.skiff_active(j.actor)
            || self.hunt_active(j.actor)
            || self.forestry_active(j.actor)
            || (offset == 0 && !f.free_for_salting())
            || (offset == 1 && f.supplies.as_ref().is_some_and(|p| p.partner_away()))
        {
            return;
        }
        let at = if offset == 0 {
            f.position
        } else {
            f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
        };
        let blocked = |p| obstacle(p, self);
        if blocked(bench(slot))
            || !crate::world::walkable(bench(slot))
            || Route::plan_avoiding(at, pickup(slot), blocked).is_none()
            || Route::plan_avoiding(pickup(slot), workpoint(slot), blocked).is_none()
            || Route::plan_avoiding(workpoint(slot), at, blocked).is_none()
        {
            return;
        }
        j.origin = at;
        j.position = at;
        j.leg = Leg::Fetch;
        self.preparation = Some(j);
    }
    pub(super) fn advance_textile(&mut self, s: &mut Settlement, dt: f64) {
        let Some(mut j) = self.preparation.clone().filter(Preparation::active) else {
            return;
        };
        let slot = j.slot();
        match j.leg {
            Leg::Fetch => {
                if j.walk(pickup(slot), dt, self) {
                    j.leg = Leg::Carry;
                }
            }
            Leg::Carry => {
                if j.walk(workpoint(slot), dt, self) {
                    j.leg = Leg::Prepare;
                    j.facing = std::f32::consts::PI;
                }
            }
            Leg::Prepare => {
                j.elapsed += dt;
                if j.elapsed >= WORK_TIME {
                    j.elapsed = 0.;
                    j.leg = Leg::Back;
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::PreparedWool);
                }
            }
            Leg::Back => {
                if j.walk(j.origin, dt, self) {
                    j.leg = Leg::Done;
                }
            }
            _ => {}
        }
        self.preparation = Some(j);
    }
    pub(crate) fn valid_textile(&self, s: &Settlement) -> bool {
        let deeds: Vec<_> = s
            .people
            .iter()
            .flat_map(|(id, p)| {
                p.deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::PreparedWool)
                    .map(move |_| id)
            })
            .collect();
        let Some(j) = &self.preparation else {
            return deeds.is_empty();
        };
        let Some((slot, offset)) = self.resident_adult_slot(j.actor) else {
            return false;
        };
        let f = &self.families[slot];
        self.skill_of(j.actor) == Some(Skill::Weaving)
            && s.flock.craft_location() == Some(CraftLocation::Home(id_for(slot)))
            && crate::world::walkable(j.position)
            && crate::world::walkable(j.origin)
            && j.facing.is_finite()
            && j.route.as_ref().is_none_or(Route::valid)
            && (0.0..WORK_TIME).contains(&j.elapsed)
            && (j.leg == Leg::Prepare || j.elapsed == 0.)
            && (!matches!(j.leg, Leg::Queued | Leg::Prepare | Leg::Done) || j.route.is_none())
            && (j.leg != Leg::Prepare || j.position == workpoint(slot))
            && (!j.active()
                || (if offset == 0 {
                    f.free_for_salting()
                } else {
                    f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                }) && self.salter_id() != Some(j.actor)
                    && !self.skiff_active(j.actor)
                    && !self.hunt_active(j.actor)
                    && !self.forestry_active(j.actor)
                    && !self.water_active(j.actor)
                    && !self.gift_active(j.actor)
                    && !self.visit_active(j.actor)
                    && !self.herd_active(j.actor)
                    && !self.pasture_active(j.actor)
                    && !self.poultry_active(j.actor)
                    && !self.smithy_active(j.actor)
                    && !self
                        .workshops
                        .iter()
                        .any(|w| w.actor() == j.actor && w.active()))
            && if self.wool_prepared() {
                deeds.as_slice() == [j.actor]
            } else {
                deeds.is_empty()
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bench_and_worker_clear_all_authored_fields_and_houses() {
        for slot in 0..super::super::SITES.len() {
            let b = bench(slot);
            let work = workpoint(slot);
            for p in [
                b,
                work,
                pickup(slot),
                b + Vec2::new(-0.45, 0.31),
                b + Vec2::new(0.45, -0.31),
            ] {
                assert!(crate::world::walkable(p), "slot {slot}: {p:?}");
                assert!(
                    super::super::SITES.iter().all(|site| {
                        let d = (p - *site).abs();
                        d.x >= 1.6 || d.y >= 2.1
                    }),
                    "slot {slot}: intersects house {p:?}"
                );
            }
            assert!(
                super::super::fields::CENTERS.iter().all(|c| {
                    let d = (b - *c).abs();
                    d.x > 1.68 || d.y > 0.97
                }),
                "slot {slot}: bench intersects crops"
            );
            assert!(
                super::super::fields::CENTERS.iter().all(|c| {
                    let d = (work - *c).abs();
                    d.x > 1.44 || d.y > 0.90
                }),
                "slot {slot}: worker intersects crops"
            );
        }
    }
}
