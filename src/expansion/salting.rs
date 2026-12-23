//! A resident walks to an already supplied batch. Only the normal fishery
//! converts the two existing fish and salt; the coastal crew collect output.
use super::{Expansion, Phase, Skill, blocks, door, member};
use crate::{
    fishing::{BATCH_SIZE, FishLocation, SALTING_TABLE},
    homestead::DOOR,
    people::DeedKind,
    settlers::Pose,
    simulation::Settlement,
    trade::SaltLocation,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const BENCH: Vec2 = Vec2::new(-4.52, 4.65);
const WORK: f64 = 4.5;
const SPEED: f32 = 1.15;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct NamedOrder {
    id: u32,
    staged: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Out,
    Work,
    Back,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Salter {
    id: u32,
    leg: Leg,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    elapsed: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    named: bool,
}

fn ready(s: &Settlement) -> bool {
    s.fishery.count(FishLocation::RawAtTable) == BATCH_SIZE
        && s.barter.count(SaltLocation::AtSalting) == 1
}

impl Expansion {
    pub(crate) fn can_order_preserving(&self, id: u32) -> bool {
        member(id).is_some_and(|(slot, offset)| {
            offset < 2
                && self
                    .families
                    .get(slot)
                    .is_some_and(|f| f.phase == Phase::Settled)
                && self.member_ids(slot)[offset] == id
                && self.skill_of(id) == Some(Skill::FishPreserving)
        })
    }

    pub(crate) fn order_preserving(&mut self, id: u32) -> bool {
        if !self.can_order_preserving(id) || self.named_salting.is_some() {
            return false;
        }
        self.named_salting = Some(NamedOrder { id, staged: false });
        true
    }

    pub(crate) fn pending_salting(&self) -> Option<u32> {
        self.named_salting.as_ref().map(|order| order.id)
    }

    pub(crate) fn stage_salting_order(&mut self) {
        if let Some(order) = &mut self.named_salting {
            order.staged = true;
        }
    }

    pub(crate) fn named_batch_staged(&self) -> bool {
        self.named_salting
            .as_ref()
            .is_some_and(|order| order.staged)
    }

    pub(super) fn salter_id(&self) -> Option<u32> {
        self.salter.as_ref().map(|job| job.id)
    }

    pub(super) fn salter_pose(&self, id: u32) -> Option<Pose> {
        let j = self.salter.as_ref().filter(|j| j.id == id)?;
        let (_, offset) = member(id)?;
        Some(Pose {
            position: j.position,
            yaw: j.facing,
            scale: [1., 0.94][offset],
            stride: if j.leg == Leg::Work {
                0.
            } else {
                (j.position.x * 7. + j.position.y * 5.).sin() * 0.35
            },
            activity: match j.leg {
                Leg::Out => "Walking to the salting table",
                Leg::Work => "Preserving fish at the table",
                Leg::Back => "Returning from the salting table",
            },
        })
    }

    pub(crate) fn salting_motion(&self, id: u32) -> Option<f32> {
        let job = self
            .salter
            .as_ref()
            .filter(|j| j.id == id && j.leg == Leg::Work)?;
        Some(job.elapsed as f32)
    }

    pub(super) fn advance_salter(&mut self, s: &mut Settlement, dt: f64) {
        let Some(mut j) = self.salter.take() else {
            return;
        };
        match j.leg {
            Leg::Out | Leg::Back => {
                let to = if j.leg == Leg::Out { BENCH } else { j.home };
                if j.route.is_none() {
                    j.route = Route::plan_avoiding(j.position, to, |p| blocks(p, self));
                }
                if let Some(route) = &mut j.route {
                    let mut remaining = SPEED * dt as f32;
                    while let Some(goal) = route.next() {
                        let delta = goal - j.position;
                        let length = delta.length();
                        if length > 0.0001 {
                            j.facing = delta.x.atan2(delta.y);
                        }
                        if length > remaining {
                            j.position += delta.normalize_or_zero() * remaining;
                            break;
                        }
                        j.position = goal;
                        route.arrive();
                        remaining -= length;
                    }
                    if route.next().is_none() {
                        if j.leg == Leg::Back {
                            return;
                        }
                        j.leg = Leg::Work;
                        j.route = None;
                        let toward = SALTING_TABLE - BENCH;
                        j.facing = toward.x.atan2(toward.y);
                    }
                }
            }
            Leg::Work => {
                j.elapsed += dt;
                if j.elapsed >= WORK {
                    if s.fishery.preserve_for(&mut s.barter.salt, j.named) {
                        s.people
                            .record(j.id, s.calendar.date(), DeedKind::PreservedFishBatch);
                    }
                    j.elapsed = 0.;
                    j.leg = Leg::Back;
                }
            }
        }
        self.salter = Some(j);
    }

    pub(crate) fn salter_has_batch(&self) -> bool {
        self.salter.as_ref().is_some_and(|job| job.leg != Leg::Back)
    }

    pub(crate) fn valid_salter(&self, s: &Settlement) -> bool {
        self.pending_salting()
            .is_none_or(|id| self.can_order_preserving(id))
            && self.salter.as_ref().is_none_or(|j| {
                member(j.id).is_some_and(|(slot, offset)| {
                    self.families.get(slot).is_some_and(|f| {
                        f.phase == Phase::Settled
                            && if offset == 0 {
                                f.free_for_salting()
                            } else {
                                f.supplies
                                    .as_ref()
                                    .is_none_or(|supply| !supply.partner_away())
                            }
                    })
                }) && self.skill_of(j.id) == Some(Skill::FishPreserving)
                    && crate::world::walkable(j.position)
                    && crate::world::walkable(j.home)
                    && !blocks(j.position, self)
                    && !blocks(j.home, self)
                    && j.facing.is_finite()
                    && j.route.as_ref().is_none_or(Route::valid)
                    && (if j.leg == Leg::Work {
                        j.position == BENCH && j.route.is_none() && (0.0..WORK).contains(&j.elapsed)
                    } else {
                        j.elapsed == 0.
                    })
                    && (j.leg == Leg::Back || ((j.named || s.fishery.salting_ordered) && ready(s)))
            })
    }
}

fn start(s: &mut Settlement, id: u32, named: bool) -> bool {
    if !s.expansion.can_order_preserving(id)
        || s.expansion.skiff_active(id)
        || s.expansion.hunt_active(id)
        || s.expansion.forestry_active(id)
        || s.expansion.specialist_active(id)
    {
        return false;
    }
    let (slot, offset) = member(id).expect("known settled specialist");
    let expansion = &s.expansion;
    let f = &expansion.families[slot];
    if (offset == 0 && !f.free_for_salting())
        || (offset == 1
            && f.supplies
                .as_ref()
                .is_some_and(|supply| supply.partner_away()))
    {
        return false;
    }
    let at = if offset == 0 {
        f.position
    } else {
        f.yard.pose(offset).position + door(slot) - DOOR
    };
    let obstacle = |p| blocks(p, expansion);
    let Some(route) = Route::plan_avoiding(at, BENCH, obstacle) else {
        return false;
    };
    if Route::plan_avoiding(BENCH, at, obstacle).is_none() {
        return false;
    }
    s.expansion.salter = Some(Salter {
        id,
        leg: Leg::Out,
        position: at,
        home: at,
        facing: 0.,
        route: Some(route),
        elapsed: 0.,
        named,
    });
    true
}

// Only the new batch marked by the crew when it begins sourcing ingredients
// can wait for a named worker. No reassignment of an older ongoing batch.
pub(crate) fn claim_named(s: &mut Settlement) -> bool {
    if !s.expansion.named_batch_staged() || !ready(s) || s.expansion.salter.is_some() {
        return false;
    }
    if start(
        s,
        s.expansion.pending_salting().expect("staged order"),
        true,
    ) {
        s.expansion.named_salting = None;
        return true;
    }
    false
}

/// Ordinary automatic handoff runs only at the final physical delivery.
pub(crate) fn claim(s: &mut Settlement) -> bool {
    if !s.household_routine
        || !s.fishery.salting_ordered
        || !ready(s)
        || s.expansion.salter.is_some()
    {
        return false;
    }
    for slot in 0..s.expansion.families.len() {
        let [head, partner, _] = s.expansion.member_ids(slot);
        // Prefer leaving the main farm worker on their farm.
        for id in [partner, head] {
            if start(s, id, false) {
                return true;
            }
        }
    }
    false
}
