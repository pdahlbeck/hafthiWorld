//! One named farm resident at a time takes a complete two-log woodland batch.
//! The original crew can continue their own, separately reserved woodland work.
use super::{Expansion, Skill, blocks, door, member};
use crate::{
    settlers::Pose,
    simulation::{LOGS_PER_TREE, LogLocation, STOCKPILE, Settlement},
    woodland::{FIRST_TREE, Route, approach},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Leg {
    ToTree,
    Felling,
    First,
    SecondPickup,
    Second,
    Home,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Trip {
    tree: usize,
    leg: Leg,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    facing: f32,
    route: Option<Route>,
    to_stock: Route,
    to_tree: Route,
    to_home: Route,
    first: Option<usize>,
    elapsed: f64,
}
impl Trip {
    fn cargo(&self) -> Option<usize> {
        match self.leg {
            Leg::First => self.first,
            Leg::Second => self.first.map(|i| i + 1),
            _ => None,
        }
    }
    fn activity(&self) -> &'static str {
        match self.leg {
            Leg::ToTree => "Walking to a mature tree",
            Leg::Felling => "Felling a woodland tree",
            Leg::First | Leg::Second => "Carrying timber to the shared stockpile",
            Leg::SecondPickup => "Returning for the second cut log",
            Leg::Home => "Returning from the woods",
        }
    }
    fn walk(&mut self, seconds: f64) -> bool {
        let Some(route) = &mut self.route else {
            return true;
        };
        let mut distance = super::SPEED * seconds as f32;
        while let Some(next) = route.next() {
            let delta = next - self.position;
            let length = delta.length();
            if length > 0.0001 {
                self.facing = delta.x.atan2(delta.y);
            }
            if length <= distance {
                self.position = next;
                distance -= length;
                route.arrive();
            } else {
                self.position += delta / length * distance;
                return false;
            }
        }
        self.route = None;
        true
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Forester {
    id: u32,
    ordered: bool,
    trip: Option<Trip>,
    full: bool,
    no_route: bool,
}
impl Expansion {
    pub(crate) fn can_order_forestry(&self, id: u32) -> bool {
        self.resident_adult_slot(id).is_some()
    }
    pub(crate) fn order_forestry(&mut self, id: u32) -> &'static str {
        if !self.can_order_forestry(id) {
            return "Only settled adults can gather timber.";
        }
        if let Some(j) = self.foresters.iter_mut().find(|j| j.id == id) {
            j.ordered = !j.ordered;
            j.full = false;
            j.no_route = false;
            return if j.ordered {
                "Woodland ordered."
            } else {
                "Woodland paused; the current two-log batch will be finished."
            };
        }
        self.foresters.push(Forester {
            id,
            ordered: true,
            trip: None,
            full: false,
            no_route: false,
        });
        "Woodland ordered; waits for a free worker and room in the shared stockpile."
    }
    pub(crate) fn pause_forestry(&mut self, id: u32) {
        if let Some(j) = self.foresters.iter_mut().find(|j| j.id == id) {
            j.ordered = false;
            j.full = false;
            j.no_route = false;
        }
    }
    pub(crate) fn forestry_active(&self, id: u32) -> bool {
        self.foresters
            .iter()
            .any(|j| j.id == id && j.trip.is_some())
    }
    pub(crate) fn forestry_felling(&self, id: u32) -> bool {
        self.foresters
            .iter()
            .any(|j| j.id == id && j.trip.as_ref().is_some_and(|t| t.leg == Leg::Felling))
    }
    pub(crate) fn forestry_status(&self, id: u32) -> Option<&'static str> {
        let j = self.foresters.iter().find(|j| j.id == id)?;
        Some(if j.full {
            "Woodland finished: stockpile has no space for another tree"
        } else if j.no_route {
            "Woodland stopped: no reachable mature tree"
        } else if j.ordered {
            "Woodland ordered; waiting for a free worker"
        } else {
            "Woodland paused"
        })
    }
    pub(crate) fn forester_claims(&self, log: usize) -> bool {
        // The second log stays physically at the cut until the same worker returns.
        self.foresters.iter().any(|j| {
            j.trip.as_ref().is_some_and(|t| {
                matches!(t.leg, Leg::First | Leg::SecondPickup)
                    && t.first.is_some_and(|i| i + 1 == log)
            })
        })
    }
    pub(super) fn forester_carries_log(&self, id: u32) -> bool {
        self.foresters
            .iter()
            .any(|j| j.id == id && j.trip.as_ref().and_then(Trip::cargo).is_some())
    }
    pub(super) fn forester_carrier(&self, log: usize) -> Option<(Vec2, f32, f32)> {
        self.foresters.iter().find_map(|j| {
            let t = j.trip.as_ref()?;
            (t.cargo() == Some(log)).then(|| {
                (
                    t.position,
                    t.facing,
                    [1., super::PARTNER_SCALE][member(j.id).unwrap().1],
                )
            })
        })
    }
    pub(super) fn forester_cargo(&self) -> impl Iterator<Item = super::Cargo> + '_ {
        self.foresters
            .iter()
            .filter_map(|j| j.trip.as_ref()?.cargo().map(super::Cargo::Wood))
    }
    pub(super) fn forester_pose(&self, id: u32) -> Option<Pose> {
        let j = self.foresters.iter().find(|j| j.id == id)?;
        let t = j.trip.as_ref()?;
        Some(Pose {
            position: t.position,
            yaw: t.facing,
            scale: [1., super::PARTNER_SCALE][member(id)?.1],
            stride: if t.leg == Leg::Felling {
                0.
            } else {
                (t.position.x * 7. + t.position.y * 5.).sin() * 0.35
            },
            activity: t.activity(),
        })
    }
    pub(super) fn claim_foresters(&mut self, s: &mut Settlement) {
        if self.foresters.iter().any(|j| j.trip.is_some()) {
            return;
        }
        for i in 0..self.foresters.len() {
            let j = &self.foresters[i];
            if !j.ordered {
                continue;
            }
            let id = j.id;
            let (slot, offset) = member(id).unwrap();
            let f = &self.families[slot];
            if self.specialist_active(id)
                || self.skiff_active(id)
                || self.hunt_active(id)
                || self.salter_id() == Some(id)
                || (offset == 0 && !f.free_for_salting())
                || (offset == 1 && f.supplies.as_ref().is_some_and(|p| p.partner_away()))
            {
                continue;
            }
            if s.timber_space() < LOGS_PER_TREE || !s.harvest_room() {
                self.foresters[i].ordered = false;
                self.foresters[i].full = true;
                continue;
            }
            let at = if offset == 0 {
                f.position
            } else {
                f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
            };
            let blocked = |p| blocks(p, self);
            let Some(to_home) = Route::plan_avoiding(STOCKPILE, at, blocked) else {
                self.foresters[i].ordered = false;
                self.foresters[i].no_route = true;
                continue;
            };
            let trip = s
                .forestry
                .woodland
                .named_candidates(at)
                .into_iter()
                .find_map(|tree| {
                    let goal = approach(tree - FIRST_TREE);
                    Some(Trip {
                        tree,
                        leg: Leg::ToTree,
                        position: at,
                        facing: f.facing,
                        route: Some(Route::plan_avoiding(at, goal, blocked)?),
                        to_stock: Route::plan_avoiding(goal, STOCKPILE, blocked)?,
                        to_tree: Route::plan_avoiding(STOCKPILE, goal, blocked)?,
                        to_home: to_home.clone(),
                        first: None,
                        elapsed: 0.,
                    })
                });
            if let Some(t) = trip {
                s.forestry.woodland.named_target = Some(t.tree);
                self.foresters[i].trip = Some(t);
                return;
            }
            self.foresters[i].ordered = false;
            self.foresters[i].no_route = true;
        }
    }
    pub(super) fn advance_foresters(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.foresters.len() {
            let id = self.foresters[i].id;
            let fast = self.skill_of(id) == Some(Skill::Woodcutting);
            let time = (if fast { 2. } else { 3. }) * if self.has_toolkit(id) { 0.75 } else { 1. };
            let Some(t) = &mut self.foresters[i].trip else {
                continue;
            };
            if t.leg == Leg::Felling {
                t.elapsed += dt;
                if t.elapsed >= time {
                    let first = s.fell_named_woodland(t.tree).expect("reserved tree");
                    t.first = Some(first);
                    s.logs[first] = LogLocation::Carried;
                    t.leg = Leg::First;
                    t.route = Some(t.to_stock.clone());
                    t.elapsed = 0.;
                }
            } else if t.walk(dt) {
                match t.leg {
                    Leg::ToTree => {
                        t.leg = Leg::Felling;
                        let delta =
                            crate::landscape::tree((t.tree - FIRST_TREE) as u32).0 - t.position;
                        t.facing = delta.x.atan2(delta.y);
                    }
                    Leg::First => {
                        s.place_log(t.first.unwrap(), LogLocation::Stored);
                        t.leg = Leg::SecondPickup;
                        t.route = Some(t.to_tree.clone());
                    }
                    Leg::SecondPickup => {
                        s.logs[t.first.unwrap() + 1] = LogLocation::Carried;
                        t.leg = Leg::Second;
                        t.route = Some(t.to_stock.clone());
                    }
                    Leg::Second => {
                        s.place_log(t.first.unwrap() + 1, LogLocation::Stored);
                        s.people.record(
                            id,
                            s.calendar.date(),
                            crate::people::DeedKind::GatheredTimber,
                        );
                        t.leg = Leg::Home;
                        t.route = Some(t.to_home.clone());
                    }
                    Leg::Home => {
                        self.foresters[i].trip = None;
                        // Move this finished batch behind other queued adults.
                        self.foresters[i..].rotate_left(1);
                        break;
                    }
                    Leg::Felling => unreachable!(),
                }
            }
        }
    }
    pub(crate) fn valid_foresters(&self, s: &Settlement) -> bool {
        let active = self
            .foresters
            .iter()
            .filter_map(|j| j.trip.as_ref())
            .count();
        let target = self
            .foresters
            .iter()
            .filter_map(|j| j.trip.as_ref())
            .find(|t| matches!(t.leg, Leg::ToTree | Leg::Felling))
            .map(|t| t.tree);
        active <= 1
            && target == s.forestry.woodland.named_target
            && self.foresters.iter().enumerate().all(|(i, j)| {
                let Some((slot, offset)) = self.resident_adult_slot(j.id) else {
                    return false;
                };
                let f = &self.families[slot];
                !self.foresters[..i].iter().any(|a| a.id == j.id)
                    && !(j.full && j.no_route)
                    && (!(j.full || j.no_route) || !j.ordered)
                    && j.trip.as_ref().is_none_or(|t| {
                        !self.specialist_active(j.id)
                            && !self.skiff_active(j.id)
                            && !self.hunt_active(j.id)
                            && self.salter_id() != Some(j.id)
                            && (if offset == 0 {
                                f.free_for_salting()
                            } else {
                                f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                            })
                            && t.tree
                                .checked_sub(FIRST_TREE)
                                .is_some_and(|i| i < crate::landscape::TREE_COUNT)
                            && crate::world::walkable(t.position)
                            && t.facing.is_finite()
                            && t.elapsed.is_finite()
                            && (0. ..=3.).contains(&t.elapsed)
                            && (t.leg == Leg::Felling || t.elapsed == 0.)
                            && (if t.leg == Leg::Felling {
                                t.route.is_none()
                            } else {
                                t.route.as_ref().is_some_and(Route::valid)
                            })
                            && t.to_stock.valid()
                            && t.to_tree.valid()
                            && t.to_home.valid()
                            && (match t.leg {
                                Leg::ToTree | Leg::Felling => t.first.is_none(),
                                _ => t.first.is_some_and(|i| {
                                    i.checked_add(1).is_some_and(|k| {
                                        k < s.logs.len()
                                            && s.forestry.origins.get(i) == Some(&t.tree)
                                            && s.forestry.origins.get(k) == Some(&t.tree)
                                            && match t.leg {
                                                Leg::First => {
                                                    s.logs[i] == LogLocation::Carried
                                                        && s.logs[k] == LogLocation::Ground
                                                }
                                                Leg::SecondPickup => {
                                                    s.logs[k] == LogLocation::Ground
                                                        && s.logs[i] != LogLocation::Ground
                                                }
                                                Leg::Second => {
                                                    s.logs[k] == LogLocation::Carried
                                                        && s.logs[i] != LogLocation::Ground
                                                }
                                                Leg::Home => {
                                                    s.logs[i] != LogLocation::Ground
                                                        && s.logs[k] != LogLocation::Ground
                                                }
                                                _ => false,
                                            }
                                    })
                                }),
                            })
                    })
            })
    }
}
