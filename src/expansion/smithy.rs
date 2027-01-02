//! A single shared village workplace with an independently accounted import.
//! These are fictional game goods and timings, not metalworking instructions.
use super::{Expansion, Skill, blocks, door, member, walk_actor};
use crate::{
    people::DeedKind,
    settlers::Pose,
    simulation::{LogLocation as L, STOCKPILE, Settlement, Worker},
    trade::TRADE_WORK,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub(super) const KEY: u32 = 1 << 24;
const TIMBER: usize = 2;
const TOOL_CAPACITY: usize = 3;
const EQUIPMENT_CAPACITY: usize = 4;
const EQUIPMENT_HOMES: usize = 8;
const BUILD_TIME: f64 = 14.;
const WORK_TIME: f64 = 15.;
const SKILLED_TIME: f64 = 9.;
const METAL_STOCK: Vec2 = Vec2::new(-5.65, 4.85);
const TOOL_STOCK: Vec2 = Vec2::new(-2.10, 3.08);
const EQUIPMENT_STOCK: Vec2 = Vec2::new(-3.35, 3.65);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    BuildQueued,
    FetchTimber,
    CarryTimber,
    Assemble,
    ReturnBuild,
    Idle,
    WorkQueued,
    FetchPayment,
    CarryPayment,
    CarryMetal,
    Work,
    CarryTools,
    CarryEquipment,
    ReturnEquipment,
    ReturnWork,
    ReturnPause,
    ToolQueued,
    FetchKit,
    CarryKit,
    EquipmentQueued,
    FetchEquipment,
    CarryIssuedEquipment,
    Done,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Goods {
    Offered,
    MetalCarried,
    AtForge,
    ToolsCarried,
    ToolsStored,
    EquipmentCarried,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Smithy {
    pub actor: u32,
    #[serde(with = "crate::session::vector")]
    pub site: Vec2,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    elapsed: f64,
    leg: Leg,
    wood: usize,
    built: bool,
    timber_cargo: Option<usize>,
    goods: Goods,
    payment: Option<usize>,
    // Completed batches stay in the shared store when a new one begins.
    // The unique physical payment log is also the batch's stable identity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stored_payments: Vec<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    repeat: bool,
    // Each issued kit keeps the identity of the physical metal payment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    equipped: Vec<(u32, usize)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kit_cargo: Option<usize>,
    // Abstract game-only equipment inventory; no weapon type, recipe or stats.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    equipment_order: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    equipment_payments: Vec<usize>,
    // Issued abstract game sets retain the unique paid crate identity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    issued_equipment: Vec<(u32, usize)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    issued_cargo: Option<usize>,
}
impl Smithy {
    fn active(&self) -> bool {
        !matches!(
            self.leg,
            Leg::BuildQueued
                | Leg::Idle
                | Leg::WorkQueued
                | Leg::ToolQueued
                | Leg::EquipmentQueued
                | Leg::Done
        )
    }
    fn stored_count(&self) -> usize {
        self.stored_payments.len() + usize::from(self.goods == Goods::ToolsStored)
    }
    fn has_room(&self) -> bool {
        self.stored_count() < TOOL_CAPACITY
    }
    fn ready_for_batch(&self) -> bool {
        self.built
            && self.has_room()
            && matches!(
                (self.leg, self.goods),
                (Leg::Idle, Goods::Offered) | (Leg::Done, Goods::ToolsStored)
            )
    }
    fn work_in_progress(&self) -> bool {
        !self.equipment_order
            && matches!(
                self.leg,
                Leg::WorkQueued
                    | Leg::FetchPayment
                    | Leg::CarryPayment
                    | Leg::CarryMetal
                    | Leg::Work
                    | Leg::CarryTools
                    | Leg::ReturnWork
            )
    }
    fn begin_batch(&mut self) {
        debug_assert!(self.has_room());
        if self.goods == Goods::ToolsStored {
            self.stored_payments
                .push(self.payment.take().expect("paid stored tool batch"));
        }
        self.goods = Goods::Offered;
        self.equipment_order = false;
        self.state(Leg::WorkQueued);
    }
    fn workpoint(&self) -> Vec2 {
        self.site + Vec2::new(1.55, 0.)
    }
    pub(super) fn blocks(&self, p: Vec2) -> bool {
        self.wood > 0 && self.footprint(p)
    }
    fn footprint(&self, p: Vec2) -> bool {
        let d = (p - self.site).abs();
        d.x < 1.05 && d.y < 1.7
    }
    fn state(&mut self, next: Leg) {
        self.leg = next;
        self.route = None;
        self.elapsed = 0.;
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
    fn status(&self) -> &'static str {
        if self.equipment_order {
            return match self.leg {
                Leg::WorkQueued => "Weapon equipment queued: waiting for surplus and a free adult",
                Leg::FetchPayment => "Fetching a workshop-trade payment",
                Leg::CarryPayment => "Delivering payment at the shore booth",
                Leg::CarryMetal => "Carrying a sealed workshop parcel",
                Leg::Work => "Working at the shared smithy",
                Leg::CarryEquipment => "Carrying finished weapon equipment to the shared store",
                Leg::ReturnEquipment => "Returning from the equipment store",
                Leg::ReturnWork => "Returning; no spare timber for equipment",
                _ => "Weapon equipment ordered",
            };
        }
        match self.leg {
            Leg::BuildQueued => "Smithy queued: spare timber and a free worker",
            Leg::FetchTimber => "Fetching timber for the shared smithy",
            Leg::CarryTimber => "Carrying timber to the shared smithy",
            Leg::Assemble => "Assembling the shared smithy",
            Leg::ReturnBuild => "Returning from the smithy build",
            Leg::Idle => "Shared smithy ready; choose an adult to work",
            Leg::WorkQueued => "Smithy work queued: spare timber for imported metal",
            Leg::FetchPayment => "Fetching the metal-trade payment",
            Leg::CarryPayment => "Carrying trade timber to the shore booth",
            Leg::CarryMetal => "Carrying imported metal to the smithy",
            Leg::Work => "Working at the shared smithy",
            Leg::CarryTools => "Carrying finished tools to the shared store",
            Leg::CarryEquipment | Leg::ReturnEquipment => "Delivering game equipment",
            Leg::ReturnWork => "Returning from the shared smithy",
            Leg::ReturnPause => "Returning; repeat paused before payment",
            Leg::ToolQueued => "Tool collection queued: finishing current work first",
            Leg::FetchKit => "Walking to the shared tool store",
            Leg::CarryKit => "Carrying a toolkit back to the work area",
            Leg::EquipmentQueued => "Equipment collection queued: finishing current work first",
            Leg::FetchEquipment => "Walking to the shared equipment store",
            Leg::CarryIssuedEquipment => "Carrying collected equipment back",
            Leg::Done if !self.has_room() => "Smithy: shared tool store full",
            Leg::Done => "Smithy: tool batch stored; ready for next batch",
        }
    }
}

fn site_for(e: &Expansion, home: Vec2) -> Option<Vec2> {
    // Keep the founding yard and its authored fixed work routes unobstructed.
    let mut candidates: Vec<_> = (-44..=-13)
        .chain(13..=44)
        .flat_map(|x| (-15..=4).map(move |z| Vec2::new(x as f32, z as f32)))
        .collect();
    candidates.sort_by(|a, b| {
        a.distance_squared(STOCKPILE)
            .total_cmp(&b.distance_squared(STOCKPILE))
    });
    candidates.into_iter().find(|&site| {
        if !super::workshops::site_clear(e, site)
            || site.distance(super::ENTRY) < 3.2
            || super::SITES.iter().any(|q| {
                let d = (site - *q).abs();
                d.x < 3.8 && d.y < 3.8
            })
            || !(0..=4).all(|x| {
                (-2..=2).all(|z| {
                    let p = site + Vec2::new(x as f32 * 0.49, z as f32 * 0.55);
                    crate::world::walkable(p) && !blocks(p, e)
                })
            })
        {
            return false;
        }
        let work = site + Vec2::new(1.55, 0.);
        let blocked = |p: Vec2| {
            let d = (p - site).abs();
            blocks(p, e) || (d.x < 1.05 && d.y < 1.7)
        };
        Route::plan_avoiding(STOCKPILE, work, blocked).is_some()
            && Route::plan_avoiding(work, home, blocked).is_some()
            && Route::plan_avoiding(STOCKPILE, TRADE_WORK, blocked).is_some()
            && Route::plan_avoiding(TRADE_WORK, work, blocked).is_some()
    })
}

fn founding(id: u32) -> bool {
    matches!(id, 1..=3)
}
fn actor_scale(id: u32) -> f32 {
    if founding(id) {
        1.
    } else {
        [1., super::PARTNER_SCALE][member(id).expect("adult smithy actor").1]
    }
}

impl Expansion {
    fn smithy_adult(&self, id: u32) -> bool {
        self.resident_adult_slot(id).is_some()
            || (founding(id)
                && self
                    .families
                    .iter()
                    .any(|f| f.phase == super::Phase::Settled))
    }
    pub(crate) fn can_build_smithy(&self, id: u32) -> bool {
        // The two founding households plus at least one settled migrant.
        self.smithy.is_none() && self.smithy_adult(id)
    }
    pub(crate) fn can_work_smithy(&self, id: u32) -> bool {
        self.smithy_adult(id) && self.smithy.as_ref().is_some_and(Smithy::ready_for_batch)
    }
    pub(crate) fn order_smithy(&mut self, id: u32, work: bool) -> bool {
        if work {
            if !self.can_work_smithy(id) {
                return false;
            }
            let j = self.smithy.as_mut().unwrap();
            j.actor = id;
            j.repeat = false;
            j.begin_batch();
            return true;
        }
        if !self.can_build_smithy(id) {
            return false;
        }
        let home = if founding(id) {
            STOCKPILE
        } else {
            door(member(id).unwrap().0)
        };
        let Some(site) = site_for(self, home) else {
            return false;
        };
        self.smithy = Some(Smithy {
            actor: id,
            site,
            position: home,
            home,
            facing: 0.,
            route: None,
            elapsed: 0.,
            leg: Leg::BuildQueued,
            wood: 0,
            built: false,
            timber_cargo: None,
            goods: Goods::Offered,
            payment: None,
            stored_payments: Vec::new(),
            repeat: false,
            equipped: Vec::new(),
            kit_cargo: None,
            equipment_order: false,
            equipment_payments: Vec::new(),
            issued_equipment: Vec::new(),
            issued_cargo: None,
        });
        true
    }
    // Expansion starts only after the founding second household arrives.
    // Count occupied homes, not outbuildings or an invited family in transit.
    pub(crate) fn completed_homes(&self) -> usize {
        2 + self
            .families
            .iter()
            .filter(|f| f.phase == super::Phase::Settled)
            .count()
    }
    pub(crate) fn can_order_equipment(&self, id: u32) -> bool {
        self.completed_homes() >= EQUIPMENT_HOMES
            && self.smithy_adult(id)
            && self.smithy.as_ref().is_some_and(|j| {
                j.built
                    && j.equipment_payments.len() < EQUIPMENT_CAPACITY
                    && matches!(j.leg, Leg::Idle | Leg::Done)
            })
    }
    pub(crate) fn order_equipment(&mut self, id: u32) -> bool {
        if !self.can_order_equipment(id) {
            return false;
        }
        let j = self.smithy.as_mut().unwrap();
        // Preserve the full old tool store, even if its most recent tray
        // has not yet been archived into stored_payments.
        if j.goods == Goods::ToolsStored {
            j.stored_payments
                .push(j.payment.take().expect("paid tool tray"));
        }
        j.goods = Goods::Offered;
        j.actor = id;
        j.repeat = false;
        j.equipment_order = true;
        j.state(Leg::WorkQueued);
        true
    }
    pub(crate) fn equipment_inventory(&self, id: u32) -> Option<String> {
        let j = self
            .smithy
            .as_ref()
            .filter(|j| j.built && self.smithy_adult(id))?;
        let homes = self.completed_homes();
        Some(if homes < EQUIPMENT_HOMES {
            format!("Weapons locked: {homes}/{EQUIPMENT_HOMES} completed homes")
        } else {
            format!(
                "Weapon equipment: {}/{} stored",
                j.equipment_payments.len(),
                EQUIPMENT_CAPACITY
            )
        })
    }
    pub(crate) fn has_equipment(&self, id: u32) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.issued_equipment.iter().any(|&(actor, _)| actor == id))
    }
    pub(crate) fn can_collect_equipment(&self, id: u32) -> bool {
        self.completed_homes() >= EQUIPMENT_HOMES
            && self.smithy_adult(id)
            && !self.has_equipment(id)
            && self.smithy.as_ref().is_some_and(|j| {
                j.built
                    && !j.equipment_payments.is_empty()
                    && matches!(j.leg, Leg::Idle | Leg::Done)
            })
    }
    pub(crate) fn order_collect_equipment(&mut self, id: u32) -> bool {
        if !self.can_collect_equipment(id) {
            return false;
        }
        let j = self.smithy.as_mut().unwrap();
        if j.goods == Goods::ToolsStored {
            j.stored_payments
                .push(j.payment.take().expect("paid stored tool tray"));
        }
        j.goods = Goods::Offered;
        j.actor = id;
        j.repeat = false;
        j.equipment_order = false;
        j.state(Leg::EquipmentQueued);
        true
    }
    pub(crate) fn cancel_queued_collection(&mut self, id: u32) {
        if let Some(j) = self
            .smithy
            .as_mut()
            .filter(|j| j.actor == id && j.leg == Leg::EquipmentQueued)
        {
            j.state(Leg::Idle);
        }
    }
    pub(crate) fn cancel_queued_equipment(&mut self, id: u32) {
        if let Some(j) = self
            .smithy
            .as_mut()
            .filter(|j| j.actor == id && j.equipment_order && j.leg == Leg::WorkQueued)
        {
            j.equipment_order = false;
            j.state(Leg::Idle);
        }
    }
    pub(crate) fn has_toolkit(&self, id: u32) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.equipped.iter().any(|&(actor, _)| actor == id))
    }
    // Only completed trays are distributed. The single workshop dispatcher
    // serializes collection and production, never both for the same tray.
    pub(crate) fn can_collect_tools(&self, id: u32) -> bool {
        self.smithy_adult(id)
            && !self.has_toolkit(id)
            && self.smithy.as_ref().is_some_and(|j| {
                j.built && j.stored_count() > 0 && matches!(j.leg, Leg::Idle | Leg::Done)
            })
    }
    pub(crate) fn order_collect_tools(&mut self, id: u32) -> bool {
        if !self.can_collect_tools(id) {
            return false;
        }
        let j = self.smithy.as_mut().unwrap();
        if j.goods == Goods::ToolsStored {
            j.stored_payments
                .push(j.payment.take().expect("paid stored tray"));
        }
        j.goods = Goods::Offered;
        j.actor = id;
        j.repeat = false;
        j.state(Leg::ToolQueued);
        true
    }
    pub(crate) fn cancel_queued_tools(&mut self, id: u32) {
        if let Some(j) = self
            .smithy
            .as_mut()
            .filter(|j| j.actor == id && j.leg == Leg::ToolQueued)
        {
            j.state(Leg::Idle);
        }
    }
    pub(crate) fn can_repeat_smithy(&self, id: u32) -> bool {
        self.smithy_adult(id)
            && self.smithy.as_ref().is_some_and(|j| {
                j.ready_for_batch()
                    || (j.actor == id && j.work_in_progress() && (j.repeat || j.has_room()))
            })
    }
    pub(crate) fn repeat_smithy(&mut self, id: u32) -> &'static str {
        if !self.can_repeat_smithy(id) {
            return "The shared smithy is busy or its tool store is full.";
        }
        let j = self.smithy.as_mut().unwrap();
        if j.repeat {
            self.pause_smithy_repeat(id);
            return "Smithy repeat paused; a batch already underway will finish.";
        }
        if j.ready_for_batch() {
            j.actor = id;
            j.begin_batch();
        }
        j.repeat = true;
        "Smithy repeat ordered; new batches wait for spare timber and store room."
    }
    pub(crate) fn pause_smithy_repeat(&mut self, id: u32) {
        let Some(j) = self.smithy.as_mut().filter(|j| j.actor == id && j.repeat) else {
            return;
        };
        j.repeat = false;
        // A queued batch has not yet reserved a physical payment.
        if j.leg == Leg::WorkQueued {
            j.state(Leg::Idle);
        } else if j.leg == Leg::FetchPayment
            || (j.leg == Leg::ReturnWork && j.goods == Goods::Offered)
        {
            // No log has been reserved; return without starting this batch.
            j.state(Leg::ReturnPause);
        }
    }
    pub(crate) fn smithy_inventory(&self, id: u32) -> Option<String> {
        let j = self
            .smithy
            .as_ref()
            .filter(|j| j.built && self.smithy_adult(id))?;
        let repeat = if j.repeat && j.actor == id {
            " | repeat on"
        } else {
            ""
        };
        Some(format!(
            "Tools: {}/{} trays stored{repeat}",
            j.stored_count(),
            TOOL_CAPACITY
        ))
    }
    pub(crate) fn smithy_active(&self, id: u32) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.actor == id && j.active())
    }
    pub(crate) fn smithy_status(&self, id: u32) -> Option<&'static str> {
        let j = self.smithy.as_ref()?;
        (self.smithy_adult(id) && (j.actor == id || matches!(j.leg, Leg::Idle | Leg::Done)))
            .then(|| j.status())
    }
    pub(crate) fn smithy_pose(&self, id: u32) -> Option<Pose> {
        let j = self
            .smithy
            .as_ref()
            .filter(|j| j.actor == id && j.active())?;
        Some(Pose {
            position: j.position,
            yaw: j.facing,
            scale: actor_scale(id),
            stride: if j.route.is_some() {
                (j.position.x * 7. + j.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: j.status(),
        })
    }
    pub(crate) fn smithy_striking(&self, id: u32) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.actor == id && j.leg == Leg::Work)
    }
    pub(super) fn smithy_motion(&self, id: u32) -> Option<f32> {
        self.smithy
            .as_ref()
            .filter(|j| j.actor == id && matches!(j.leg, Leg::Assemble | Leg::Work))
            .map(|j| j.elapsed as f32)
    }
    pub(crate) fn smithy_carries_log(&self, id: u32) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.actor == id && j.timber_cargo.is_some())
    }
    pub(crate) fn equipment_carrying(&self, id: u32) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.actor == id && j.issued_cargo.is_some())
    }
    pub(crate) fn smithy_carrying(&self, id: u32) -> bool {
        self.smithy.as_ref().is_some_and(|j| {
            j.actor == id
                && (j.timber_cargo.is_some()
                    || j.kit_cargo.is_some()
                    || j.issued_cargo.is_some()
                    || matches!(
                        j.goods,
                        Goods::MetalCarried | Goods::ToolsCarried | Goods::EquipmentCarried
                    ))
        })
    }
    pub(crate) fn smithy_cargo_label(&self, id: u32) -> Option<String> {
        let j = self
            .smithy
            .as_ref()
            .filter(|j| j.actor == id && j.active())?;
        if let Some(log) = j.timber_cargo {
            return Some(format!("timber #{}", log + 1));
        }
        if j.issued_cargo.is_some() {
            return Some("personal equipment crate".into());
        }
        if j.kit_cargo.is_some() {
            return Some("personal toolkit".into());
        }
        match j.goods {
            Goods::MetalCarried if j.equipment_order => Some("sealed workshop parcel".into()),
            Goods::MetalCarried => Some("imported metal parcel".into()),
            Goods::EquipmentCarried => Some("weapon equipment crate".into()),
            Goods::ToolsCarried => Some("finished tool tray".into()),
            _ => None,
        }
    }
    pub(super) fn smithy_carrier(&self, log: usize) -> Option<(Vec2, f32, f32)> {
        let j = self
            .smithy
            .as_ref()
            .filter(|j| j.timber_cargo == Some(log))?;
        Some((j.position, j.facing, actor_scale(j.actor)))
    }
    pub(super) fn smithy_cargo(&self) -> impl Iterator<Item = super::Cargo> + '_ {
        self.smithy
            .iter()
            .filter_map(|j| j.timber_cargo.map(super::Cargo::Wood))
    }
    pub(super) fn smithy_blocks(&self, p: Vec2) -> bool {
        self.smithy
            .as_ref()
            .is_some_and(|j| j.wood > 0 && j.footprint(p))
    }
    pub(super) fn smithy_step(&self, from: Vec2, to: Vec2) -> bool {
        let Some(j) = self.smithy.as_ref() else {
            return true;
        };
        if j.wood == 0 || !j.footprint(to) {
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
    }
    // The existing ECS worker yields only at an idle, empty-handed boundary.
    // Keep its single entity and mirror the workshop route into its actual position.
    pub(crate) fn founding_smithy_ready(&self, w: &Worker, s: &Settlement) -> bool {
        let Some(j) = &self.smithy else {
            return false;
        };
        let collecting = matches!(j.leg, Leg::ToolQueued | Leg::EquipmentQueued);
        let target = if j.leg == Leg::EquipmentQueued {
            EQUIPMENT_STOCK
        } else {
            STOCKPILE
        };
        founding(w.id)
            && j.actor == w.id
            && matches!(
                j.leg,
                Leg::BuildQueued | Leg::WorkQueued | Leg::ToolQueued | Leg::EquipmentQueued
            )
            && w.smithy_available()
            && crate::world::walkable(w.position)
            && !blocks(w.position, self)
            && (collecting || super::workshops::spare_timber(s))
            && Route::plan_avoiding(w.position, target, |p| blocks(p, self)).is_some()
            && if collecting {
                Route::plan_avoiding(target, w.position, |p| blocks(p, self)).is_some()
            } else {
                Route::plan_avoiding(j.workpoint(), w.position, |p| {
                    blocks(p, self) || j.footprint(p)
                })
                .is_some()
            }
    }
    pub(crate) fn claim_founding_smithy(&mut self, w: &Worker) {
        let j = self.smithy.as_mut().expect("ready founding smithy");
        j.home = w.position;
        j.position = w.position;
        j.facing = w.facing;
        j.state(match j.leg {
            Leg::BuildQueued => Leg::FetchTimber,
            Leg::ToolQueued => Leg::FetchKit,
            Leg::EquipmentQueued => Leg::FetchEquipment,
            _ => Leg::FetchPayment,
        });
    }
    pub(crate) fn sync_founding_smithy(&self, w: &mut Worker) {
        if let Some(j) = self
            .smithy
            .as_ref()
            .filter(|j| founding(w.id) && j.actor == w.id)
        {
            w.position = j.position;
            w.facing = j.facing;
        }
    }
    pub(crate) fn valid_founding_smithy(&self, workers: &[Worker]) -> bool {
        self.smithy
            .as_ref()
            .filter(|j| founding(j.actor))
            .is_none_or(|j| {
                workers.iter().find(|w| w.id == j.actor).is_some_and(|w| {
                    !j.active()
                        || (w.smithy_available()
                            && w.position == j.position
                            && w.facing == j.facing)
                })
            })
    }
    pub(super) fn claim_smithy(&mut self, s: &Settlement) {
        let Some(j) = &self.smithy else {
            return;
        };
        let next = match j.leg {
            Leg::BuildQueued if super::workshops::spare_timber(s) => Leg::FetchTimber,
            Leg::WorkQueued if super::workshops::spare_timber(s) => Leg::FetchPayment,
            Leg::ToolQueued => Leg::FetchKit,
            Leg::EquipmentQueued => Leg::FetchEquipment,
            _ => return,
        };
        let id = j.actor;
        if founding(id) {
            return;
        }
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
            return;
        }
        let at = if offset == 0 {
            f.position
        } else {
            f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
        };
        let target = if next == Leg::FetchEquipment {
            EQUIPMENT_STOCK
        } else {
            STOCKPILE
        };
        if matches!(next, Leg::FetchKit | Leg::FetchEquipment)
            && (Route::plan_avoiding(at, target, |p| blocks(p, self)).is_none()
                || Route::plan_avoiding(target, at, |p| blocks(p, self)).is_none())
        {
            return;
        }
        let j = self.smithy.as_mut().unwrap();
        j.home = at;
        j.position = at;
        j.facing = 0.;
        j.state(next);
    }
    pub(super) fn advance_smithy(&mut self, s: &mut Settlement, dt: f64) {
        let Some(mut j) = self.smithy.clone() else {
            return;
        };
        match j.leg {
            Leg::BuildQueued
            | Leg::Idle
            | Leg::WorkQueued
            | Leg::ToolQueued
            | Leg::EquipmentQueued
            | Leg::Done => return,
            Leg::FetchTimber | Leg::FetchPayment => {
                if j.walk(STOCKPILE, dt, self) {
                    let build = j.leg == Leg::FetchTimber;
                    if super::workshops::spare_timber(s)
                        && let Some(log) = s.logs.iter().position(|&l| l == L::Stored)
                    {
                        s.logs[log] = L::Carried;
                        j.timber_cargo = Some(log);
                        j.state(if build {
                            Leg::CarryTimber
                        } else {
                            Leg::CarryPayment
                        });
                    } else {
                        j.state(if build {
                            Leg::ReturnBuild
                        } else {
                            Leg::ReturnWork
                        });
                    }
                }
            }
            Leg::FetchKit => {
                if j.walk(STOCKPILE, dt, self) {
                    j.kit_cargo = Some(j.stored_payments.remove(0));
                    j.state(Leg::CarryKit);
                }
            }
            Leg::CarryKit => {
                if j.walk(j.home, dt, self) {
                    let payment = j.kit_cargo.take().expect("real toolkit cargo");
                    j.equipped.push((j.actor, payment));
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::CollectedTools);
                    j.state(Leg::Idle);
                }
            }
            Leg::FetchEquipment => {
                if j.walk(EQUIPMENT_STOCK, dt, self) {
                    j.issued_cargo = Some(j.equipment_payments.remove(0));
                    j.state(Leg::CarryIssuedEquipment);
                }
            }
            Leg::CarryIssuedEquipment => {
                if j.walk(j.home, dt, self) {
                    let payment = j.issued_cargo.take().expect("real collected equipment");
                    j.issued_equipment.push((j.actor, payment));
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::CollectedEquipment);
                    j.state(Leg::Idle);
                }
            }
            Leg::CarryTimber => {
                if j.walk(j.workpoint(), dt, self) {
                    let log = j.timber_cargo.take().expect("real smithy timber");
                    s.logs[log] = L::WorkshopBuilt(KEY);
                    j.wood += 1;
                    j.state(if j.wood == TIMBER {
                        Leg::Assemble
                    } else {
                        Leg::FetchTimber
                    });
                }
            }
            Leg::Assemble => {
                j.elapsed += dt;
                if j.elapsed >= BUILD_TIME {
                    j.built = true;
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::BuiltSmithy);
                    j.state(Leg::ReturnBuild);
                }
            }
            Leg::ReturnBuild => {
                if j.walk(j.home, dt, self) {
                    j.state(if j.built { Leg::Idle } else { Leg::BuildQueued });
                }
            }
            Leg::CarryPayment => {
                if j.walk(TRADE_WORK, dt, self) {
                    let log = j.timber_cargo.take().expect("real metal payment");
                    // Separate physical payment; salt and wool ledgers remain untouched.
                    s.logs[log] = if j.equipment_order {
                        L::EquipmentTrade
                    } else {
                        L::MetalTrade
                    };
                    j.payment = Some(log);
                    j.goods = Goods::MetalCarried;
                    j.state(Leg::CarryMetal);
                }
            }
            Leg::CarryMetal => {
                if j.walk(j.workpoint(), dt, self) {
                    j.goods = Goods::AtForge;
                    j.state(Leg::Work);
                }
            }
            Leg::Work => {
                j.elapsed += dt;
                let time = if self.skill_of(j.actor) == Some(Skill::Blacksmithing) {
                    SKILLED_TIME
                } else {
                    WORK_TIME
                };
                if j.elapsed >= time {
                    if j.equipment_order {
                        j.goods = Goods::EquipmentCarried;
                        j.state(Leg::CarryEquipment);
                    } else {
                        j.goods = Goods::ToolsCarried;
                        j.state(Leg::CarryTools);
                    }
                }
            }
            Leg::CarryTools => {
                if j.walk(STOCKPILE, dt, self) {
                    j.goods = Goods::ToolsStored;
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::DeliveredTools);
                    j.state(Leg::ReturnWork);
                }
            }
            Leg::CarryEquipment => {
                if j.walk(STOCKPILE, dt, self) {
                    let payment = j.payment.take().expect("paid equipment crate");
                    j.equipment_payments.push(payment);
                    j.goods = Goods::Offered;
                    s.people
                        .record(j.actor, s.calendar.date(), DeedKind::StoredWeaponEquipment);
                    j.state(Leg::ReturnEquipment);
                }
            }
            Leg::ReturnEquipment => {
                if j.walk(j.home, dt, self) {
                    j.equipment_order = false;
                    j.state(Leg::Idle);
                }
            }
            Leg::ReturnPause => {
                if j.walk(j.home, dt, self) {
                    j.state(Leg::Idle);
                }
            }
            Leg::ReturnWork => {
                if j.walk(j.home, dt, self) {
                    if j.goods == Goods::ToolsStored {
                        if j.repeat && j.has_room() {
                            j.begin_batch();
                        } else {
                            j.repeat = false;
                            j.state(Leg::Done);
                        }
                    } else {
                        j.state(Leg::WorkQueued);
                    }
                }
            }
        }
        self.smithy = Some(j);
    }
    pub(crate) fn valid_smithy(&self, s: &Settlement) -> bool {
        let installed = s.count(L::WorkshopBuilt(KEY));
        let paid = s.count(L::MetalTrade);
        let equipment_paid = s.count(L::EquipmentTrade);
        let Some(j) = &self.smithy else {
            return installed == 0
                && paid == 0
                && equipment_paid == 0
                && s.people.iter().all(|(_, p)| {
                    p.deeds
                        .iter()
                        .all(|d| d.kind != DeedKind::CollectedEquipment)
                });
        };
        if !self.smithy_adult(j.actor) || (j.actor == 2 && !s.coastal_assigned) {
            return false;
        }
        let migrant_free = self
            .resident_adult_slot(j.actor)
            .is_some_and(|(slot, offset)| {
                let f = &self.families[slot];
                if offset == 0 {
                    f.free_for_salting()
                } else {
                    f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                }
            });
        let building = matches!(
            j.leg,
            Leg::BuildQueued
                | Leg::FetchTimber
                | Leg::CarryTimber
                | Leg::Assemble
                | Leg::ReturnBuild
        );
        installed == j.wood
            && j.wood <= TIMBER
            && (!j.built || j.wood == TIMBER)
            && (building || j.built)
            && (!j.built
                || !matches!(
                    j.leg,
                    Leg::BuildQueued | Leg::FetchTimber | Leg::CarryTimber | Leg::Assemble
                ))
            && (!building || j.goods == Goods::Offered)
            && (j.leg != Leg::Assemble
                || (j.wood == TIMBER && (0. ..BUILD_TIME).contains(&j.elapsed)))
            && (j.leg != Leg::Work
                || (0. ..if self.skill_of(j.actor) == Some(Skill::Blacksmithing) {
                    SKILLED_TIME
                } else {
                    WORK_TIME
                })
                    .contains(&j.elapsed))
            && (matches!(j.leg, Leg::Assemble | Leg::Work) || j.elapsed == 0.)
            && j.elapsed.is_finite()
            && j.facing.is_finite()
            && [j.site, j.workpoint(), j.position, j.home]
                .into_iter()
                .all(crate::world::walkable)
            && j.route.as_ref().is_none_or(Route::valid)
            && (j.timber_cargo.is_some() == matches!(j.leg, Leg::CarryTimber | Leg::CarryPayment))
            && j.timber_cargo
                .is_none_or(|i| s.logs.get(i) == Some(&L::Carried))
            && j.stored_count() <= TOOL_CAPACITY
            && (j.equipment_order
                || j.goods == Goods::Offered
                || j.stored_payments.len() < TOOL_CAPACITY)
            && j.equipment_payments.len() <= EQUIPMENT_CAPACITY
            && (j.equipment_payments.is_empty()
                || (j.built && self.completed_homes() >= EQUIPMENT_HOMES))
            && (!j.equipment_order
                || (j.built
                    && self.completed_homes() >= EQUIPMENT_HOMES
                    && !j.repeat
                    && matches!(
                        j.leg,
                        Leg::WorkQueued
                            | Leg::FetchPayment
                            | Leg::CarryPayment
                            | Leg::CarryMetal
                            | Leg::Work
                            | Leg::CarryEquipment
                            | Leg::ReturnWork
                            | Leg::ReturnEquipment
                    )
                    && (j.leg == Leg::ReturnEquipment
                        || j.equipment_payments.len() < EQUIPMENT_CAPACITY)))
            && (!matches!(j.leg, Leg::CarryEquipment | Leg::ReturnEquipment) || j.equipment_order)
            && (j.leg != Leg::ReturnEquipment
                || (!j.equipment_payments.is_empty() && j.goods == Goods::Offered))
            && equipment_paid
                == j.equipment_payments.len()
                    + j.issued_equipment.len()
                    + usize::from(j.issued_cargo.is_some())
                    + usize::from(j.equipment_order && j.payment.is_some())
            && j.equipment_payments.iter().enumerate().all(|(n, &i)| {
                s.logs.get(i) == Some(&L::EquipmentTrade)
                    && j.payment != Some(i)
                    && j.issued_cargo != Some(i)
                    && !j.issued_equipment.iter().any(|&(_, batch)| batch == i)
                    && !j.equipment_payments[..n].contains(&i)
            })
            && j.issued_cargo.is_some() == (j.leg == Leg::CarryIssuedEquipment)
            && (!matches!(j.leg, Leg::EquipmentQueued | Leg::FetchEquipment)
                || !j.equipment_payments.is_empty())
            && (!matches!(
                j.leg,
                Leg::EquipmentQueued | Leg::FetchEquipment | Leg::CarryIssuedEquipment
            ) || (j.goods == Goods::Offered
                && !j.equipment_order
                && !j.repeat
                && self.completed_homes() >= EQUIPMENT_HOMES
                && !self.has_equipment(j.actor)))
            && (j.issued_equipment.is_empty()
                || (j.built && self.completed_homes() >= EQUIPMENT_HOMES))
            && j.issued_cargo.is_none_or(|i| {
                s.logs.get(i) == Some(&L::EquipmentTrade)
                    && j.payment != Some(i)
                    && !j.issued_equipment.iter().any(|&(_, batch)| batch == i)
            })
            && j.issued_equipment
                .iter()
                .enumerate()
                .all(|(n, &(actor, i))| {
                    self.smithy_adult(actor)
                        && (actor != 2 || s.coastal_assigned)
                        && s.logs.get(i) == Some(&L::EquipmentTrade)
                        && j.payment != Some(i)
                        && !j.issued_equipment[..n]
                            .iter()
                            .any(|&(a, b)| a == actor || b == i)
                        && s.people.get(actor).is_some_and(|p| {
                            p.deeds
                                .iter()
                                .filter(|d| d.kind == DeedKind::CollectedEquipment)
                                .count()
                                == 1
                        })
                })
            && s.people.iter().all(|(id, p)| {
                p.deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::CollectedEquipment)
                    .count()
                    == usize::from(self.has_equipment(id))
            })
            && (j.kit_cargo.is_some() == (j.leg == Leg::CarryKit))
            && (!matches!(j.leg, Leg::ToolQueued | Leg::FetchKit) || !j.stored_payments.is_empty())
            && (!matches!(j.leg, Leg::ToolQueued | Leg::FetchKit | Leg::CarryKit)
                || (j.goods == Goods::Offered && !self.has_toolkit(j.actor)))
            && (!building || (j.equipped.is_empty() && j.kit_cargo.is_none()))
            && j.kit_cargo.is_none_or(|i| {
                s.logs.get(i) == Some(&L::MetalTrade)
                    && !j.stored_payments.contains(&i)
                    && j.payment != Some(i)
                    && !j.equipped.iter().any(|&(_, batch)| batch == i)
            })
            && j.equipped.iter().enumerate().all(|(n, &(actor, i))| {
                self.smithy_adult(actor)
                    && (actor != 2 || s.coastal_assigned)
                    && s.logs.get(i) == Some(&L::MetalTrade)
                    && !j.stored_payments.contains(&i)
                    && j.payment != Some(i)
                    && !j.equipped[..n].iter().any(|&(a, b)| a == actor || b == i)
            })
            && (!building || j.stored_payments.is_empty())
            && (!j.repeat || j.work_in_progress())
            && (!j.work_in_progress() || j.goods == Goods::ToolsStored || j.has_room())
            && paid
                == j.stored_payments.len()
                    + usize::from(!j.equipment_order && j.goods != Goods::Offered)
                    + j.equipped.len()
                    + usize::from(j.kit_cargo.is_some())
            && (j.payment.is_some() == (j.goods != Goods::Offered))
            && j.payment.is_none_or(|i| {
                s.logs.get(i)
                    == Some(&if j.equipment_order {
                        L::EquipmentTrade
                    } else {
                        L::MetalTrade
                    })
                    && !j.stored_payments.contains(&i)
            })
            && j.stored_payments.iter().enumerate().all(|(n, &i)| {
                s.logs.get(i) == Some(&L::MetalTrade) && !j.stored_payments[..n].contains(&i)
            })
            && (match j.goods {
                Goods::Offered => !matches!(
                    j.leg,
                    Leg::CarryMetal | Leg::Work | Leg::CarryTools | Leg::CarryEquipment | Leg::Done
                ),
                Goods::MetalCarried => j.leg == Leg::CarryMetal,
                Goods::AtForge => j.leg == Leg::Work,
                Goods::ToolsCarried => !j.equipment_order && j.leg == Leg::CarryTools,
                Goods::EquipmentCarried => j.equipment_order && j.leg == Leg::CarryEquipment,
                Goods::ToolsStored => {
                    !j.equipment_order && matches!(j.leg, Leg::ReturnWork | Leg::Done)
                }
            })
            && !self.workshops.iter().any(|w| w.site.distance(j.site) < 4.)
            && (!j.active()
                || (!self
                    .workshops
                    .iter()
                    .any(|w| w.actor() == j.actor && w.active())
                    && !self.visit_active(j.actor)
                    && !self.gift_active(j.actor)
                    && !self.herd_active(j.actor)
                    && !self.water_active(j.actor)
                    && !self.pasture_active(j.actor)
                    && !self.poultry_active(j.actor)
                    && !self.skiff_active(j.actor)
                    && !self.hunt_active(j.actor)
                    && !self.forestry_active(j.actor)
                    && self.salter_id() != Some(j.actor)
                    && (founding(j.actor) || migrant_free)
                    && s.coastal_owner != Some(j.actor)))
    }
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync);
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Floor,
    Frame,
    Wall,
    Roof,
    Hearth,
    Bench,
    Metal,
    Tools,
    StoredTools(usize),
    EquipmentParcel,
    StoredEquipment(usize),
}
#[derive(Component)]
struct Visual {
    part: Part,
    local: Transform,
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Option<Res<AssetServer>>,
) {
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.055));
    let roof = meshes.add(crate::art::thatch_roof());
    let wood = |base_color| StandardMaterial {
        base_color,
        ..server
            .as_deref()
            .map(|s| crate::coast::material(s, "wood"))
            .unwrap_or_default()
    };
    let dark = materials.add(wood(Color::srgb(0.36, 0.25, 0.15)));
    let timber = materials.add(wood(Color::srgb(0.50, 0.36, 0.22)));
    let clay = materials.add(Color::srgb(0.52, 0.39, 0.26));
    let stone = materials.add(Color::srgb(0.48, 0.47, 0.42));
    let metal = materials.add(Color::srgb(0.33, 0.36, 0.37));
    let thatch = materials.add(StandardMaterial {
        base_color: Color::srgb(0.61, 0.53, 0.36),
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
    let mut add =
        |part: Part, mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, local: Transform| {
            commands.spawn((
                Name::new("Shared smithy part"),
                Visual { part, local },
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                Transform::default(),
                Visibility::Hidden,
            ));
        };
    add(
        Part::Floor,
        cube.clone(),
        clay.clone(),
        Transform::from_xyz(0.20, 0.04, 0.).with_scale(Vec3::new(2.6, 0.08, 2.4)),
    );
    for x in [-0.88, 0.88] {
        for z in [-1.10, 1.10] {
            add(
                Part::Frame,
                cube.clone(),
                dark.clone(),
                Transform::from_xyz(x, 0.80, z).with_scale(Vec3::new(0.14, 1.60, 0.14)),
            );
        }
    }
    for n in 0..6 {
        let y = 0.16 + 0.24 * n as f32;
        add(
            Part::Wall,
            cube.clone(),
            timber.clone(),
            Transform::from_xyz(-0.88, y, 0.).with_scale(Vec3::new(0.12, 0.23, 2.15)),
        );
        add(
            Part::Wall,
            cube.clone(),
            dark.clone(),
            Transform::from_xyz(0., y, -1.10).with_scale(Vec3::new(1.70, 0.23, 0.12)),
        );
    }
    add(
        Part::Roof,
        roof,
        thatch.clone(),
        Transform::from_xyz(0., 0.27, 0.).with_scale(Vec3::new(0.51, 0.48, 0.48)),
    );
    // A lower, open working awning, visually distinct from the brewery.
    for z in [-0.91, 0.91] {
        add(
            Part::Frame,
            cube.clone(),
            dark.clone(),
            Transform::from_xyz(1.75, 0.79, z).with_scale(Vec3::new(0.11, 1.55, 0.11)),
        );
    }
    add(
        Part::Roof,
        cube.clone(),
        thatch,
        Transform::from_xyz(1.34, 1.61, 0.)
            .with_rotation(Quat::from_rotation_z(-0.18))
            .with_scale(Vec3::new(1.30, 0.09, 2.08)),
    );
    // Decorative workplace elements, not a reconstruction or instructions.
    add(
        Part::Hearth,
        cube.clone(),
        stone.clone(),
        Transform::from_xyz(0.12, 0.22, -0.55).with_scale(Vec3::new(0.82, 0.44, 0.72)),
    );
    add(
        Part::Hearth,
        cube.clone(),
        dark.clone(),
        Transform::from_xyz(0.12, 0.46, -0.55).with_scale(Vec3::new(0.54, 0.05, 0.46)),
    );
    add(
        Part::Bench,
        cube.clone(),
        dark.clone(),
        Transform::from_xyz(0.87, 0.31, 0.42).with_scale(Vec3::new(0.48, 0.62, 0.48)),
    );
    add(
        Part::Bench,
        cube.clone(),
        metal.clone(),
        Transform::from_xyz(0.87, 0.69, 0.42).with_scale(Vec3::new(0.56, 0.14, 0.38)),
    );
    add(
        Part::Metal,
        cube.clone(),
        timber.clone(),
        Transform::from_scale(Vec3::new(0.40, 0.16, 0.29)),
    );
    for x in [-0.11, 0., 0.11] {
        add(
            Part::Metal,
            cube.clone(),
            metal.clone(),
            Transform::from_xyz(x, 0.11, 0.).with_scale(Vec3::new(0.075, 0.07, 0.24)),
        );
    }
    // A cloth-lined tool tray with a stylized hammer and tongs, distinct
    // from the imported bundle. These are symbolic gameplay props.
    for part in std::iter::once(Part::Tools).chain((0..TOOL_CAPACITY).map(Part::StoredTools)) {
        add(
            part,
            cube.clone(),
            timber.clone(),
            Transform::from_scale(Vec3::new(0.45, 0.10, 0.32)),
        );
        add(
            part,
            cube.clone(),
            dark.clone(),
            Transform::from_xyz(-0.09, 0.08, -0.01).with_scale(Vec3::new(0.035, 0.035, 0.25)),
        );
        add(
            part,
            cube.clone(),
            metal.clone(),
            Transform::from_xyz(-0.09, 0.095, 0.10).with_scale(Vec3::new(0.15, 0.065, 0.07)),
        );
        for angle in [-0.13_f32, 0.13] {
            add(
                part,
                cube.clone(),
                metal.clone(),
                Transform::from_xyz(0.11 + angle * 0.12, 0.08, -0.01)
                    .with_rotation(Quat::from_rotation_y(angle))
                    .with_scale(Vec3::new(0.025, 0.026, 0.29)),
            );
        }
    }
    // Closed, corded symbolic crates; no depicted weapon components.
    let cloth = materials.add(Color::srgb(0.35, 0.27, 0.19));
    for part in std::iter::once(Part::EquipmentParcel)
        .chain((0..EQUIPMENT_CAPACITY).map(Part::StoredEquipment))
    {
        add(
            part,
            cube.clone(),
            timber.clone(),
            Transform::from_scale(Vec3::new(0.54, 0.25, 0.37)),
        );
        add(
            part,
            cube.clone(),
            cloth.clone(),
            Transform::from_xyz(0., 0.135, 0.).with_scale(Vec3::new(0.52, 0.03, 0.36)),
        );
        for x in [-0.16, 0.16] {
            add(
                part,
                cube.clone(),
                dark.clone(),
                Transform::from_xyz(x, 0.145, 0.).with_scale(Vec3::new(0.05, 0.035, 0.37)),
            );
        }
    }
}
fn sync(s: Res<Settlement>, mut q: Query<(&Visual, &mut Transform, &mut Visibility)>) {
    for (v, mut t, mut visible) in &mut q {
        let Some(j) = &s.expansion.smithy else {
            *visible = Visibility::Hidden;
            continue;
        };
        let show = match v.part {
            Part::Floor | Part::Frame => j.wood >= 1,
            Part::Wall => j.wood >= 2,
            Part::Roof | Part::Hearth | Part::Bench => j.built,
            Part::Metal => {
                j.built
                    && !j.equipment_order
                    && matches!(
                        j.goods,
                        Goods::Offered | Goods::MetalCarried | Goods::AtForge
                    )
            }
            Part::Tools => j.goods == Goods::ToolsCarried || j.kit_cargo.is_some(),
            Part::StoredTools(slot) => slot < j.stored_count(),
            Part::EquipmentParcel => {
                j.issued_cargo.is_some()
                    || (j.equipment_order
                        && matches!(
                            j.goods,
                            Goods::MetalCarried | Goods::AtForge | Goods::EquipmentCarried
                        ))
            }
            Part::StoredEquipment(slot) => slot < j.equipment_payments.len(),
        };
        *visible = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if !show {
            continue;
        }
        let origin = |p: Vec2| Vec3::new(p.x, crate::landscape::height(p), p.y);
        *t = v.local;
        if let Part::StoredTools(slot) = v.part {
            let slot = slot as f32;
            let root = Transform::from_translation(
                origin(TOOL_STOCK) + Vec3::new(slot * 0.06, 0.17 + slot * 0.16, -slot * 0.035),
            );
            *t = root.mul_transform(v.local);
        } else if let Part::StoredEquipment(slot) = v.part {
            let root = Transform::from_translation(
                origin(EQUIPMENT_STOCK)
                    + Vec3::new(
                        (slot % 2) as f32 * 0.58,
                        0.15 + (slot / 2) as f32 * 0.28,
                        0.,
                    ),
            );
            *t = root.mul_transform(v.local);
        } else if matches!(v.part, Part::Metal | Part::Tools | Part::EquipmentParcel) {
            let root = match (
                j.goods,
                (v.part == Part::Tools && j.kit_cargo.is_some())
                    || (v.part == Part::EquipmentParcel && j.issued_cargo.is_some()),
            ) {
                (_, true) => {
                    let scale = actor_scale(j.actor);
                    let rot = Quat::from_rotation_y(j.facing);
                    let offset = if v.part == Part::EquipmentParcel && j.issued_cargo.is_some() {
                        Vec3::new(0., 0.93, 0.36)
                    } else {
                        Vec3::new(0.26, 0.93, 0.32)
                    };
                    Transform::from_translation(origin(j.position) + rot * offset * scale)
                        .with_rotation(rot)
                        .with_scale(Vec3::splat(scale))
                }
                (Goods::Offered, false) => {
                    Transform::from_translation(origin(METAL_STOCK) + Vec3::Y * 0.16)
                }
                (Goods::MetalCarried | Goods::ToolsCarried | Goods::EquipmentCarried, false) => {
                    let scale = actor_scale(j.actor);
                    let rot = Quat::from_rotation_y(j.facing);
                    Transform::from_translation(
                        origin(j.position) + rot * Vec3::new(0.26, 0.93, 0.32) * scale,
                    )
                    .with_rotation(rot)
                    .with_scale(Vec3::splat(scale))
                }
                (Goods::AtForge, false) => Transform::from_translation(
                    origin(j.site + Vec2::new(0.87, 0.42)) + Vec3::Y * 0.82,
                ),
                (Goods::ToolsStored, false) => {
                    Transform::from_translation(origin(TOOL_STOCK) + Vec3::Y * 0.17)
                }
            };
            *t = root.mul_transform(v.local);
        } else {
            t.translation += origin(j.site);
        }
    }
}
