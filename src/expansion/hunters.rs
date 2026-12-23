//! Named resident outings reuse the existing fictional catch and transport
//! state machine; every resident's catch remains independent and feeds home.
use super::{Expansion, Skill, blocks, door, id_for, member, pantry_position};
use crate::{
    hunting::{Catch, Hunt, Phase},
    settlers::Pose,
    simulation::Settlement,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Hunter {
    pub id: u32,
    ordered: bool,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    #[serde(with = "crate::session::vector")]
    site: Vec2,
    pub hunt: Hunt,
}
impl Hunter {
    fn active(&self) -> bool {
        self.hunt.phase != Phase::AtHome
    }
    pub(super) fn household(&self) -> u32 {
        id_for(member(self.id).expect("known resident").0)
    }
    fn shelf(&self) -> Vec2 {
        // Distinct positions on the existing home shelf, separate from fresh fish.
        pantry_position(self.household(), member(self.id).unwrap().1)
    }
}

fn destination(e: &Expansion, id: u32, at: Vec2, shelf: Vec2) -> Option<Vec2> {
    let (slot, _) = member(id)?;
    let blocked = |p| blocks(p, e);
    let mut candidates: Vec<_> = (-46..=46)
        .step_by(2)
        .flat_map(|x| [-16., -19., -22.].map(move |y| Vec2::new(x as f32, y)))
        .filter(|&p| {
            crate::world::walkable(p)
                && !blocked(p)
                && !e
                    .hunters
                    .iter()
                    .any(|h| h.id != id && h.active() && h.site.distance(p) < 2.5)
        })
        .collect();
    candidates.sort_by(|a, b| {
        a.distance_squared(door(slot))
            .total_cmp(&b.distance_squared(door(slot)))
    });
    candidates.into_iter().find(|&p| {
        Route::plan_avoiding(at, p, blocked).is_some()
            && Route::plan_avoiding(p, shelf, blocked).is_some()
    })
}

impl Expansion {
    pub(crate) fn can_order_hunt(&self, id: u32) -> bool {
        self.resident_adult_slot(id).is_some()
    }
    pub(crate) fn order_hunt(&mut self, id: u32) -> &'static str {
        let Some((slot, _)) = self.resident_adult_slot(id) else {
            return "Only settled adults can hunt.";
        };
        if let Some(j) = self.hunters.iter_mut().find(|h| h.id == id) {
            j.ordered = !j.ordered;
            return if j.ordered {
                "Hunting ordered."
            } else {
                "Hunting paused; finish the current outing."
            };
        }
        let at = door(slot);
        self.hunters.push(Hunter {
            id,
            ordered: true,
            home: at,
            site: at,
            hunt: Hunt::for_resident(at),
        });
        "Hunting ordered for this resident; waits for a free worker and pantry room."
    }
    pub(crate) fn pause_hunt(&mut self, id: u32) {
        if let Some(j) = self.hunters.iter_mut().find(|h| h.id == id) {
            j.ordered = false;
        }
    }
    pub(crate) fn hunt_active(&self, id: u32) -> bool {
        self.hunters.iter().any(|h| h.id == id && h.active())
    }
    pub(crate) fn hunt_status(&self, id: u32, winter: bool) -> Option<&'static str> {
        let j = self.hunters.iter().find(|h| h.id == id)?;
        Some(if j.active() {
            j.hunt.phase.label()
        } else if !j.ordered {
            "Hunting paused"
        } else if winter {
            "Hunting waits for winter to end"
        } else if j.hunt.pantry() > 0 {
            "Hunting waits for the household to eat the catch"
        } else {
            "Hunting ordered; waiting for rest and a free worker"
        })
    }
    pub(super) fn hunt_pose(&self, id: u32) -> Option<Pose> {
        let j = self.hunters.iter().find(|h| h.id == id && h.active())?;
        let mut pose = j.hunt.pose();
        pose.scale = [1., super::PARTNER_SCALE][member(id)?.1];
        if matches!(j.hunt.catch, Catch::Carried(_)) && j.hunt.phase == Phase::Returning {
            pose.activity = "Carrying game to their own pantry";
        }
        Some(pose)
    }
    pub(crate) fn hunt_carrying(&self, id: u32) -> bool {
        self.hunters
            .iter()
            .any(|h| h.id == id && matches!(h.hunt.catch, Catch::Carried(_)))
    }
    pub(crate) fn hunt_food(&self, home: u32) -> usize {
        self.hunters
            .iter()
            .filter(|h| h.household() == home)
            .map(|h| h.hunt.pantry())
            .sum()
    }
    pub(super) fn claim_hunts(&mut self, s: &Settlement, dt: f64) {
        for i in 0..self.hunters.len() {
            let rest = if self.skill_of(self.hunters[i].id) == Some(Skill::Hunting) {
                dt * 1.5
            } else {
                dt
            };
            let ready = self.hunters[i].hunt.ready(rest);
            let j = &self.hunters[i];
            if !ready || !j.ordered || s.calendar.season() == crate::calendar::Season::Winter {
                continue;
            }
            let id = j.id;
            let (slot, offset) = member(id).unwrap();
            let f = &self.families[slot];
            if self.specialist_active(id)
                || self.skiff_active(id)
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
            let Some(site) = destination(self, id, at, j.shelf()) else {
                self.hunters[i].hunt.defer_named();
                continue;
            };
            let mut j = self.hunters[i].clone();
            if j.hunt.start_named(at, site, &|p| blocks(p, self)) {
                j.home = at;
                j.site = site;
                self.hunters[i] = j;
            } else {
                self.hunters[i].hunt.defer_named();
            }
        }
    }
    pub(super) fn advance_hunts(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.hunters.len() {
            if !self.hunters[i].active() {
                continue;
            }
            let mut j = self.hunters[i].clone();
            let previous = j.hunt.delivered;
            let shelf = j.shelf();
            j.hunt
                .advance_named(dt, j.home, shelf, &|p| blocks(p, self));
            if j.hunt.delivered > previous {
                s.people.record(
                    j.id,
                    s.calendar.date(),
                    crate::people::DeedKind::BroughtGameHome,
                );
            }
            self.hunters[i] = j;
        }
    }
    pub(crate) fn valid_hunts(&self) -> bool {
        self.hunters.iter().enumerate().all(|(i, j)| {
            let Some((slot, offset)) = self.resident_adult_slot(j.id) else {
                return false;
            };
            let f = &self.families[slot];
            !self.hunters[..i].iter().any(|h| {
                h.id == j.id || (h.active() && j.active() && h.site.distance(j.site) < 2.5)
            }) && crate::world::walkable(j.home)
                && crate::world::walkable(j.site)
                && !j.hunt.trip_queued()
                && j.hunt
                    .delivered
                    .checked_sub(j.hunt.pantry() as u64)
                    .is_some_and(|used| j.hunt.valid(used))
                && (!j.active()
                    || (!self.specialist_active(j.id)
                        && !self.skiff_active(j.id)
                        && self.salter_id() != Some(j.id)
                        && if offset == 0 {
                            f.free_for_salting()
                        } else {
                            f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                        }))
        }) && self.families.iter().enumerate().all(|(slot, f)| {
            let used = self
                .hunters
                .iter()
                .filter(|j| j.household() == id_for(slot))
                .try_fold(0u64, |sum, j| {
                    sum.checked_add(j.hunt.delivered.checked_sub(j.hunt.pantry() as u64)?)
                });
            used == Some(f.supplies.as_ref().map_or(0, |p| p.household.game_used))
        })
    }
    pub(crate) fn game_bundle(&self, id: u32) -> Option<Transform> {
        let j = self.hunters.iter().find(|h| h.id == id)?;
        match j.hunt.catch {
            Catch::None => None,
            Catch::Carried(_) => {
                let p = j.hunt.position;
                let scale = [1., super::PARTNER_SCALE][member(id)?.1];
                let rotation = Quat::from_rotation_y(j.hunt.facing);
                let origin = Vec3::new(p.x, crate::landscape::height(p), p.y);
                Some(
                    Transform::from_translation(
                        origin + rotation * Vec3::new(0.27, 0.93, 0.28) * scale,
                    )
                    .with_rotation(rotation),
                )
            }
            Catch::Pantry(_) => {
                let p = j.shelf();
                Some(Transform::from_xyz(
                    p.x,
                    crate::landscape::height(p) + 0.40,
                    p.y,
                ))
            }
        }
    }
}
