//! One physically owned craft-wool batch, independent of the four trade rolls.
use super::{Expansion, Pose, Skill, door, id_for, member, walk_actor};
use crate::{livestock::CraftLocation, people::DeedKind, simulation::Settlement, woodland::Route};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const WORK_TIME: f64 = 8.;
const SPIN_TIME: f64 = 12.;
const WEAVE_TIME: f64 = 16.;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Leg {
    Queued,
    Fetch,
    Carry,
    Prepare,
    Back,
    Done,
    SpinQueued,
    FetchPrepared,
    CarryPrepared,
    Spin,
    CarryYarn,
    SpinBack,
    Spun,
    WeaveQueued,
    FetchYarn,
    CarryToLoom,
    Weave,
    CarryCloth,
    WeaveBack,
    Woven,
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
    // Optional only for new weaving orders, so older save payloads are exact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    loom_site: Option<[f32; 2]>,
}
impl Preparation {
    fn active(&self) -> bool {
        !matches!(
            self.leg,
            Leg::Queued | Leg::Done | Leg::SpinQueued | Leg::Spun | Leg::WeaveQueued | Leg::Woven
        )
    }
    fn prepared(&self) -> bool {
        matches!(
            self.leg,
            Leg::Back
                | Leg::Done
                | Leg::SpinQueued
                | Leg::FetchPrepared
                | Leg::CarryPrepared
                | Leg::Spin
        )
    }
    fn spun(&self) -> bool {
        matches!(
            self.leg,
            Leg::CarryYarn
                | Leg::SpinBack
                | Leg::Spun
                | Leg::WeaveQueued
                | Leg::FetchYarn
                | Leg::CarryToLoom
                | Leg::Weave
        )
    }
    fn woven(&self) -> bool {
        matches!(self.leg, Leg::CarryCloth | Leg::WeaveBack | Leg::Woven)
    }
    fn placed_loom(&self) -> Option<Vec2> {
        self.loom_site.map(Vec2::from_array)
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
            Leg::SpinQueued => "Queued: spin the prepared wool",
            Leg::FetchPrepared => "Fetching prepared wool from the bench",
            Leg::CarryPrepared => "Carrying prepared wool to the spinning spot",
            Leg::Spin => "Spinning wool with a hand spindle",
            Leg::CarryYarn => "Carrying spun yarn back to the bench",
            Leg::SpinBack => "Returning from spinning",
            Leg::Spun => "Spun yarn: one skein ready at the bench",
            Leg::WeaveQueued => "Queued: weave the family's yarn",
            Leg::FetchYarn => "Fetching yarn from the bench",
            Leg::CarryToLoom => "Carrying yarn to the loom",
            Leg::Weave => "Weaving a small wool cloth",
            Leg::CarryCloth => "Carrying woven cloth back to the bench",
            Leg::WeaveBack => "Returning from the loom",
            Leg::Woven => "Woven cloth: one small piece ready at the bench",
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
    super::blocks(p, e)
        || super::water::footprint(p)
        || e.textile_loom().is_some_and(|at| loom_blocks(at, p))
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

// Just beyond the original bench workpoint, so the suspended spindle is
// clear of the bench and the weaver can return the finished skein.
fn spinning_point(slot: usize) -> Vec2 {
    workpoint(slot) + Vec2::new(0., 0.52)
}

// Set the upright frame beyond the spindle spot, with its face toward a
// separate working position, outside the adjacent field.
fn loom(slot: usize) -> Vec2 {
    bench(slot) + Vec2::new(0., 1.65)
}
fn loom_blocks(at: Vec2, p: Vec2) -> bool {
    let d = (p - at).abs();
    d.x < 0.53 && d.y < 0.33
}
fn loom_worker(at: Vec2) -> Vec2 {
    at + Vec2::new(0., 0.55)
}

// Prefer the authored yard location, but respect earlier livestock and
// workshop reservations in existing villages. The chosen site is persisted.
fn loom_site_clear(e: &Expansion, at: Vec2) -> bool {
    !super::water::reserved(at, 0.9)
        && !e.herd_site_reserved(at, 0.9)
        && !e.poultry_clearance(at, 0.9)
        && !e.pasture_site_reserved(at, 0.9)
        && [
            at,
            loom_worker(at),
            at + Vec2::new(-0.49, -0.22),
            at + Vec2::new(0.49, 0.22),
        ]
        .iter()
        .all(|&p| {
            crate::world::walkable(p)
                && !super::blocks(p, e)
                && super::SITES.iter().all(|q| {
                    let d = (p - *q).abs();
                    d.x >= 1.6 || d.y >= 2.1
                })
        })
        && super::fields::CENTERS.iter().all(|q| {
            let d = (at - *q).abs();
            d.x > 1.72 || d.y > 1.05
        })
        && super::fields::CENTERS.iter().all(|q| {
            let d = (loom_worker(at) - *q).abs();
            d.x > 1.44 || d.y > 0.90
        })
}

fn find_loom(e: &Expansion, slot: usize) -> Option<Vec2> {
    let b = bench(slot);
    let preferred = loom(slot);
    let side = (b.x - door(slot).x).signum();
    let mut candidates = vec![preferred];
    // Try nearby spaces away from adjoining fields, not another household's yard.
    for z in [1.65, 0.65, -0.55, 2.65] {
        for x in [1.1, 2.1, 3.1] {
            candidates.push(b + Vec2::new(side * x, z));
        }
    }
    candidates.into_iter().find(|&at| {
        loom_site_clear(e, at)
            && Route::plan_avoiding(workpoint(slot), loom_worker(at), |p| {
                obstacle(p, e) || loom_blocks(at, p)
            })
            .is_some()
    })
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
            loom_site: None,
        });
        true
    }
    pub(crate) fn can_spin_wool(&self, id: u32) -> bool {
        self.can_order_craft(id)
            && self
                .preparation
                .as_ref()
                .is_some_and(|j| j.actor == id && j.leg == Leg::Done)
    }
    pub(crate) fn order_spin_wool(&mut self, id: u32) -> bool {
        if !self.can_spin_wool(id) {
            return false;
        }
        self.preparation.as_mut().unwrap().leg = Leg::SpinQueued;
        true
    }
    pub(crate) fn can_weave_cloth(&self, id: u32) -> bool {
        self.can_order_craft(id)
            && self
                .preparation
                .as_ref()
                .is_some_and(|j| j.actor == id && j.leg == Leg::Spun)
    }
    pub(crate) fn order_weave_cloth(&mut self, id: u32) -> bool {
        if !self.can_weave_cloth(id) {
            return false;
        }
        let slot = self.preparation.as_ref().unwrap().slot();
        let Some(at) = find_loom(self, slot) else {
            return false;
        };
        let j = self.preparation.as_mut().unwrap();
        j.loom_site = Some(at.to_array());
        j.leg = Leg::WeaveQueued;
        true
    }
    pub(crate) fn cancel_queued_weaving(&mut self, id: u32) {
        if let Some(j) = self
            .preparation
            .as_mut()
            .filter(|j| j.actor == id && j.leg == Leg::WeaveQueued)
        {
            j.leg = Leg::Spun;
            j.loom_site = None;
        }
    }
    pub(crate) fn cancel_queued_spinning(&mut self, id: u32) {
        if let Some(j) = self
            .preparation
            .as_mut()
            .filter(|j| j.actor == id && j.leg == Leg::SpinQueued)
        {
            j.leg = Leg::Done;
        }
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
        self.preparation.as_ref().is_some_and(|j| {
            j.actor == id
                && matches!(
                    j.leg,
                    Leg::Carry
                        | Leg::CarryPrepared
                        | Leg::CarryYarn
                        | Leg::CarryToLoom
                        | Leg::CarryCloth
                )
        })
    }
    pub(crate) fn textile_elapsed(&self, id: u32) -> Option<f32> {
        self.preparation
            .as_ref()
            .filter(|j| j.actor == id && matches!(j.leg, Leg::Prepare | Leg::Spin | Leg::Weave))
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
        self.preparation.as_ref().is_some_and(Preparation::prepared)
    }
    pub(crate) fn wool_spun(&self) -> bool {
        self.preparation.as_ref().is_some_and(Preparation::spun)
    }
    pub(crate) fn wool_woven(&self) -> bool {
        self.preparation.as_ref().is_some_and(Preparation::woven)
    }
    pub(crate) fn weaving_elapsed(&self, id: u32) -> Option<f32> {
        self.preparation
            .as_ref()
            .filter(|j| j.actor == id && j.leg == Leg::Weave)
            .map(|j| j.elapsed as f32)
    }
    pub(crate) fn weaving_grip(side: f32, t: f32) -> Vec3 {
        Vec3::new(
            side * (0.18 + (t * 5. + side).sin() * 0.09),
            1.17 - 0.23 * (t / WEAVE_TIME as f32).clamp(0., 1.) + (t * 4.).sin() * 0.025,
            0.41,
        )
    }
    pub(crate) fn textile_loom(&self) -> Option<Vec2> {
        self.preparation
            .as_ref()
            .filter(|j| {
                matches!(
                    j.leg,
                    Leg::FetchYarn
                        | Leg::CarryToLoom
                        | Leg::Weave
                        | Leg::CarryCloth
                        | Leg::WeaveBack
                        | Leg::Woven
                )
            })
            .and_then(Preparation::placed_loom)
    }
    pub(super) fn textile_site_reserved(&self, p: Vec2, radius: f32) -> bool {
        self.preparation
            .as_ref()
            .and_then(Preparation::placed_loom)
            .is_some_and(|at| p.distance(at) < radius + 0.9)
    }
    // The single craft entity becomes the growing panel while on the loom.
    pub(crate) fn weaving_progress(&self) -> Option<f32> {
        self.preparation
            .as_ref()
            .filter(|j| j.leg == Leg::Weave)
            .map(|j| (j.elapsed / WEAVE_TIME) as f32)
    }
    pub(crate) fn spinning_elapsed(&self, id: u32) -> Option<f32> {
        self.preparation
            .as_ref()
            .filter(|j| j.actor == id && j.leg == Leg::Spin)
            .map(|j| j.elapsed as f32)
    }
    // Shared local grips for mesh placement and the detailed resident's IK.
    pub(crate) fn spinning_grip(side: f32, t: f32) -> Vec3 {
        if side > 0. {
            Vec3::new(0.18, 0.87 + (t * 5.).sin() * 0.06, 0.38)
        } else {
            Vec3::new(-0.15, 1.04 + (t * 2.7).sin() * 0.04, 0.34)
        }
    }
    pub(crate) fn spindle_transform(&self) -> Option<Transform> {
        let j = self.preparation.as_ref().filter(|j| j.leg == Leg::Spin)?;
        let t = j.elapsed as f32;
        let rotation = Quat::from_rotation_y(j.facing);
        let origin = Vec3::new(
            j.position.x,
            crate::landscape::height(j.position),
            j.position.y,
        );
        let top = Self::spinning_grip(1., t);
        Some(
            Transform::from_translation(origin + rotation * (top - Vec3::Y * 0.28) * j.scale())
                .with_rotation(Quat::from_rotation_y(j.facing + t * 15.))
                .with_scale(Vec3::splat(j.scale())),
        )
    }
    pub(crate) fn textile_bench(&self) -> Option<Vec2> {
        self.preparation
            .as_ref()
            .filter(|j| j.leg != Leg::Queued)
            .map(|j| bench(j.slot()))
    }
    // The Flock retains the batch's unique clipped source and household ownership.
    // These phases give that same physical batch a new position, never a second item.
    pub(crate) fn textile_wool_rotation(&self) -> Quat {
        let Some(j) = self.preparation.as_ref() else {
            return Quat::IDENTITY;
        };
        match j.leg {
            Leg::Spin => Quat::from_rotation_y(j.facing) * Quat::from_rotation_z(-0.75),
            Leg::CarryPrepared | Leg::CarryYarn | Leg::CarryToLoom | Leg::CarryCloth => {
                Quat::from_rotation_y(j.facing)
            }
            _ => Quat::IDENTITY,
        }
    }
    pub(crate) fn textile_wool_position(&self) -> Option<Vec3> {
        let j = self.preparation.as_ref()?;
        match j.leg {
            Leg::Carry
            | Leg::CarryPrepared
            | Leg::CarryYarn
            | Leg::CarryToLoom
            | Leg::CarryCloth => {
                let p = j.position + Vec2::new(j.facing.sin(), j.facing.cos()) * 0.36 * j.scale();
                Some(Vec3::new(
                    p.x,
                    crate::landscape::height(j.position) + 0.96 * j.scale(),
                    p.y,
                ))
            }
            Leg::Weave => {
                let p = j.placed_loom()?;
                Some(Vec3::new(
                    p.x,
                    crate::landscape::height(p) + 1.28,
                    p.y + 0.045,
                ))
            }
            Leg::Spin => {
                let grip = Self::spinning_grip(-1., j.elapsed as f32);
                let origin = Vec3::new(
                    j.position.x,
                    crate::landscape::height(j.position),
                    j.position.y,
                );
                Some(origin + Quat::from_rotation_y(j.facing) * grip * j.scale())
            }
            Leg::Prepare
            | Leg::Back
            | Leg::Done
            | Leg::SpinQueued
            | Leg::FetchPrepared
            | Leg::SpinBack
            | Leg::Spun
            | Leg::WeaveQueued
            | Leg::FetchYarn
            | Leg::WeaveBack
            | Leg::Woven => {
                let p = bench(j.slot());
                Some(Vec3::new(p.x, crate::landscape::height(p) + 0.71, p.y))
            }
            _ => None,
        }
    }
    pub(super) fn claim_textile(&mut self, s: &Settlement) {
        let Some(mut j) = self
            .preparation
            .clone()
            .filter(|j| matches!(j.leg, Leg::Queued | Leg::SpinQueued | Leg::WeaveQueued))
        else {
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
        let spin = j.leg == Leg::SpinQueued;
        let weave = j.leg == Leg::WeaveQueued;
        let selected = j.placed_loom();
        let blocked = |p| obstacle(p, self) || selected.is_some_and(|at| loom_blocks(at, p));
        let returns_to_bench = spin || weave;
        let start = if returns_to_bench {
            workpoint(slot)
        } else {
            pickup(slot)
        };
        let work = if weave {
            loom_worker(selected.unwrap())
        } else if spin {
            spinning_point(slot)
        } else {
            workpoint(slot)
        };
        if blocked(bench(slot))
            || !crate::world::walkable(bench(slot))
            || Route::plan_avoiding(at, start, blocked).is_none()
            || Route::plan_avoiding(start, work, blocked).is_none()
            || (weave && selected.is_none_or(|at| !loom_site_clear(self, at)))
            || Route::plan_avoiding(work, if returns_to_bench { start } else { at }, blocked)
                .is_none()
            || (returns_to_bench && Route::plan_avoiding(start, at, blocked).is_none())
        {
            return;
        }
        j.origin = at;
        j.position = at;
        j.leg = if weave {
            Leg::FetchYarn
        } else if spin {
            Leg::FetchPrepared
        } else {
            Leg::Fetch
        };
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
            Leg::FetchPrepared => {
                if j.walk(workpoint(slot), dt, self) {
                    j.leg = Leg::CarryPrepared;
                }
            }
            Leg::CarryPrepared => {
                if j.walk(spinning_point(slot), dt, self) {
                    j.leg = Leg::Spin;
                    j.facing = std::f32::consts::PI;
                }
            }
            Leg::Spin => {
                j.elapsed += dt;
                if j.elapsed >= SPIN_TIME {
                    j.elapsed = 0.;
                    j.leg = Leg::CarryYarn;
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::SpunWool);
                }
            }
            Leg::CarryYarn => {
                if j.walk(workpoint(slot), dt, self) {
                    j.leg = Leg::SpinBack;
                }
            }
            Leg::SpinBack => {
                if j.walk(j.origin, dt, self) {
                    j.leg = Leg::Spun;
                }
            }
            Leg::FetchYarn => {
                if j.walk(workpoint(slot), dt, self) {
                    j.leg = Leg::CarryToLoom;
                }
            }
            Leg::CarryToLoom => {
                if j.walk(loom_worker(j.placed_loom().unwrap()), dt, self) {
                    j.leg = Leg::Weave;
                    j.facing = std::f32::consts::PI;
                }
            }
            Leg::Weave => {
                j.elapsed += dt;
                if j.elapsed >= WEAVE_TIME {
                    j.elapsed = 0.;
                    j.leg = Leg::CarryCloth;
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::WoveCloth);
                }
            }
            Leg::CarryCloth => {
                if j.walk(workpoint(slot), dt, self) {
                    j.leg = Leg::WeaveBack;
                }
            }
            Leg::WeaveBack => {
                if j.walk(j.origin, dt, self) {
                    j.leg = Leg::Woven;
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
        let spun: Vec<_> = s
            .people
            .iter()
            .flat_map(|(id, p)| {
                p.deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::SpunWool)
                    .map(move |_| id)
            })
            .collect();
        let woven: Vec<_> = s
            .people
            .iter()
            .flat_map(|(id, p)| {
                p.deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::WoveCloth)
                    .map(move |_| id)
            })
            .collect();
        let Some(j) = &self.preparation else {
            return deeds.is_empty() && spun.is_empty() && woven.is_empty();
        };
        let Some((slot, offset)) = self.resident_adult_slot(j.actor) else {
            return false;
        };
        let f = &self.families[slot];
        let weaving_stage = matches!(
            j.leg,
            Leg::WeaveQueued
                | Leg::FetchYarn
                | Leg::CarryToLoom
                | Leg::Weave
                | Leg::CarryCloth
                | Leg::WeaveBack
                | Leg::Woven
        );
        (if weaving_stage {
            j.placed_loom().is_some_and(|at| {
                at.is_finite() && at.distance(bench(slot)) < 5.0 && loom_site_clear(self, at)
            })
        } else {
            j.loom_site.is_none()
        }) && self.skill_of(j.actor) == Some(Skill::Weaving)
            && s.flock.craft_location() == Some(CraftLocation::Home(id_for(slot)))
            && crate::world::walkable(j.position)
            && crate::world::walkable(j.origin)
            && j.facing.is_finite()
            && j.route.as_ref().is_none_or(Route::valid)
            && (0.0..if j.leg == Leg::Weave {
                WEAVE_TIME
            } else if j.leg == Leg::Spin {
                SPIN_TIME
            } else {
                WORK_TIME
            })
                .contains(&j.elapsed)
            && (matches!(j.leg, Leg::Prepare | Leg::Spin | Leg::Weave) || j.elapsed == 0.)
            && (!matches!(
                j.leg,
                Leg::Queued
                    | Leg::Prepare
                    | Leg::Done
                    | Leg::SpinQueued
                    | Leg::Spin
                    | Leg::Spun
                    | Leg::WeaveQueued
                    | Leg::Weave
                    | Leg::Woven
            ) || j.route.is_none())
            && (j.leg != Leg::Prepare || j.position == workpoint(slot))
            && (j.leg != Leg::Spin || j.position == spinning_point(slot))
            && (j.leg != Leg::Weave
                || j.placed_loom()
                    .is_some_and(|at| j.position == loom_worker(at)))
            && (!matches!(
                j.leg,
                Leg::Done | Leg::SpinQueued | Leg::Spun | Leg::WeaveQueued | Leg::Woven
            ) || j.position == j.origin)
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
            && (if j.prepared() || j.spun() || j.woven() {
                deeds.as_slice() == [j.actor]
            } else {
                deeds.is_empty()
            })
            && (if j.spun() || j.woven() {
                spun.as_slice() == [j.actor]
            } else {
                spun.is_empty()
            })
            && (if j.woven() {
                woven.as_slice() == [j.actor]
            } else {
                woven.is_empty()
            })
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
                spinning_point(slot),
                loom(slot),
                loom_worker(loom(slot)),
                loom(slot) + Vec2::new(-0.49, -0.22),
                loom(slot) + Vec2::new(0.49, 0.22),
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
                    let d = (loom(slot) - *c).abs();
                    d.x > 1.72 || d.y > 1.05
                }),
                "slot {slot}: loom intersects crops"
            );
            assert!(
                super::super::fields::CENTERS.iter().all(|c| {
                    let d = (loom_worker(loom(slot)) - *c).abs();
                    d.x > 1.44 || d.y > 0.90
                }),
                "slot {slot}: weaver intersects crops"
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
