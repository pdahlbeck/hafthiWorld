//! Visits, consensual tax requests and a fictional persistent loss event. Each person finishes their own work,
//! walks to the meeting point, visits an independent farm together, and walks home.
use super::journey::{gift_trail, steps};
use super::{Expansion, blocks, door, member, walk_actor};
use crate::{
    people::DeedKind, remote_farm::Site, settlers::Pose, simulation::Settlement, woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const MIN: usize = 2;
const MAX: usize = 4;
const HOMES: usize = 8;
const MEETING: f64 = 12.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    Draft,
    Gathering,
    Outbound,
    Meeting,
    Collecting,
    Returning,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Leg {
    Waiting,
    ToSeam,
    Staged,
    TrailOut,
    Arrived,
    TaxShelf,
    TaxReturn,
    TrailBack,
    ToHome,
    Home,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Traveler {
    id: u32,
    leg: Leg,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    waypoint: u16,
    away: f64,
}
impl Traveler {
    fn new(id: u32) -> Self {
        let home = door(member(id).unwrap().0);
        Self {
            id,
            leg: Leg::Waiting,
            position: home,
            home,
            facing: 0.,
            route: None,
            waypoint: 0,
            away: 0.,
        }
    }
    fn active(&self) -> bool {
        self.leg != Leg::Waiting
    }
    fn status(&self, site: Site) -> &'static str {
        if !site.is_lind() {
            match self.leg {
                Leg::Waiting => return "Waiting to join an Alva visit",
                Leg::TrailOut => return "Walking together to Alva farm",
                Leg::Arrived => return "Visiting Alva farm",
                Leg::TaxShelf => return "Walking to Alva's grain rack",
                Leg::TrailBack => return "Walking home from Alva farm",
                _ => {}
            }
        }
        match self.leg {
            Leg::Waiting => "Waiting to join a Lind visit",
            Leg::ToSeam => "Walking to meet the other visitors",
            Leg::Staged => "Waiting for the others at the trail",
            Leg::TrailOut => "Walking together to Lind farm",
            Leg::Arrived => "Visiting Lind farm",
            Leg::TaxShelf => "Walking to Lind's grain rack",
            Leg::TaxReturn => "Returning to the visiting group",
            Leg::TrailBack => "Walking home from Lind farm",
            Leg::ToHome => "Returning to household after visiting",
            Leg::Home => "Home again; waiting for the others",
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
    fn walk_trail(&mut self, dt: f64, site: Site, lane: usize, outbound: bool) -> bool {
        let mut budget = super::SPEED * dt as f32;
        loop {
            let at = lane_point(site, lane, self.waypoint);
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
            if (outbound && self.waypoint == steps(site)) || (!outbound && self.waypoint == 0) {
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
// Personal space on the shared, clear pedestrian track: no coincident models.
fn lane_point(site: Site, lane: usize, step: u16) -> Vec2 {
    // Slightly staggered pairs rather than four overlapping or perfectly
    // aligned character silhouettes. Sample the curve at each person's z.
    let offset = [
        Vec2::new(-0.54, 0.),
        Vec2::new(0.52, 0.33),
        Vec2::new(-0.38, 1.24),
        Vec2::new(0.66, 1.59),
    ][lane];
    let z = gift_trail(site, step).y + offset.y;
    let x = if !site.is_lind() && z < -175. {
        crate::remote_farm::branch_x(z)
    } else {
        crate::remote_farm::trail_x(z)
    };
    Vec2::new(x + offset.x, z)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct TaxSource {
    pub harvest: u64,
    pub index: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct TaxGrain {
    pub source: TaxSource,
    pub carrier: u32,
    pub home: u32,
    pub eaten: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum TaxDecision {
    RefusedRelations,
    RefusedFood,
    Paid(TaxGrain),
}
impl TaxDecision {
    fn label(&self, site: Site) -> &'static str {
        match self {
            Self::RefusedRelations => "Refused: no established friendship",
            Self::RefusedFood if site.is_lind() => "Refused: Lind needs its grain",
            Self::RefusedFood => "Refused: Alva needs its grain",
            Self::Paid(_) => "Agreed: one surplus grain sack",
        }
    }
    fn grain(&self) -> Option<&TaxGrain> {
        match self {
            Self::Paid(g) => Some(g),
            _ => None,
        }
    }
}
fn is_false(value: &bool) -> bool {
    !*value
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Visit {
    #[serde(default, skip_serializing_if = "Site::is_lind")]
    pub destination: Site,
    members: Vec<Traveler>,
    phase: Phase,
    elapsed: f64,
    met_at: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    tax_request: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    raid_request: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raid_date: Option<crate::calendar::Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tax: Option<TaxDecision>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct VisitRecord {
    #[serde(default, skip_serializing_if = "Site::is_lind")]
    pub destination: Site,
    pub members: Vec<u32>,
    pub date: crate::calendar::Date,
    pub outbound_seconds: f64,
    pub roundtrip_seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax: Option<TaxDecision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raid_date: Option<crate::calendar::Date>,
}
impl Visit {
    fn begin_return(&mut self) {
        self.phase = Phase::Returning;
        for t in &mut self.members {
            t.leg = Leg::TrailBack;
            t.waypoint = steps(self.destination) - 1;
        }
    }
}
impl Expansion {
    pub(crate) fn visit_editable(&self, remote: bool) -> bool {
        self.visit_editable_at(remote, Site::Lind)
    }
    pub(crate) fn visit_editable_at(&self, remote: bool, site: Site) -> bool {
        self.completed_homes() >= HOMES
            && self.journey.is_none()
            && remote
            && self
                .visit
                .as_ref()
                .is_none_or(|v| v.phase == Phase::Draft && v.destination == site)
    }
    pub(crate) fn visit_destination(&self) -> Option<Site> {
        self.visit.as_ref().map(|v| v.destination)
    }
    pub(crate) fn tax_requested(&self) -> bool {
        self.visit.as_ref().is_some_and(|v| v.tax_request)
    }
    pub(crate) fn can_request_tax(&self, remote: bool) -> bool {
        self.can_request_tax_at(remote, Site::Lind)
    }
    pub(crate) fn can_request_tax_at(&self, remote: bool, site: Site) -> bool {
        self.visit_editable_at(remote, site) && self.visit.is_none() && self.tax_stock() == 0
    }
    pub(crate) fn request_tax(&mut self, remote: bool) -> bool {
        self.request_tax_at(remote, Site::Lind)
    }
    pub(crate) fn request_tax_at(&mut self, remote: bool, site: Site) -> bool {
        if !self.can_request_tax_at(remote, site) {
            return false;
        }
        self.visit = Some(Visit {
            destination: site,
            members: Vec::new(),
            phase: Phase::Draft,
            elapsed: 0.,
            met_at: None,
            tax_request: true,
            raid_request: false,
            raid_date: None,
            tax: None,
        });
        true
    }
    pub(crate) fn raid_requested(&self) -> bool {
        self.visit.as_ref().is_some_and(|v| v.raid_request)
    }
    pub(crate) fn can_request_raid(&self, remote: bool) -> bool {
        self.visit_editable(remote)
            && self.visit.is_none()
            && self
                .residents()
                .filter(|&id| self.resident_adult_slot(id).is_some() && self.has_equipment(id))
                .count()
                >= MIN
    }
    pub(crate) fn request_raid(&mut self, remote: bool) -> bool {
        if !self.can_request_raid(remote) {
            return false;
        }
        self.visit = Some(Visit {
            destination: Site::Lind,
            members: Vec::new(),
            phase: Phase::Draft,
            elapsed: 0.,
            met_at: None,
            tax_request: false,
            raid_request: true,
            raid_date: None,
            tax: None,
        });
        true
    }
    fn friendly(&self, family: &crate::remote_farm::family::Family) -> bool {
        !family.gifts.is_empty()
            || self
                .visits
                .iter()
                .any(|r| r.destination == family.site && r.tax.is_none() && r.raid_date.is_none())
    }
    pub(crate) fn relationship(&self, family: &crate::remote_farm::family::Family) -> &'static str {
        if family.aftermath.is_some() {
            "Broken: home destroyed"
        } else if self.friendly(family) {
            "Friendly"
        } else {
            "Unacquainted"
        }
    }
    pub(crate) fn tax_sources(&self) -> Vec<TaxSource> {
        self.tax_sources_at(Site::Lind)
    }
    pub(crate) fn tax_sources_at(&self, site: Site) -> Vec<TaxSource> {
        self.visits
            .iter()
            .filter(|r| r.destination == site)
            .filter_map(|r| r.tax.as_ref()?.grain())
            .chain(
                self.visit
                    .as_ref()
                    .filter(|v| v.destination == site)
                    .and_then(|v| v.tax.as_ref()?.grain()),
            )
            .map(|g| g.source)
            .collect()
    }
    pub(crate) fn tax_food(&self, home: u32) -> usize {
        self.visits
            .iter()
            .filter_map(|r| r.tax.as_ref()?.grain())
            .filter(|g| !g.eaten && g.home == home)
            .count()
    }
    fn tax_stock(&self) -> usize {
        self.visits
            .iter()
            .filter_map(|r| r.tax.as_ref()?.grain())
            .filter(|g| !g.eaten)
            .count()
    }
    pub(crate) fn tax_carrying(&self, id: u32) -> bool {
        self.visit
            .as_ref()
            .and_then(|v| v.tax.as_ref()?.grain())
            .is_some_and(|g| g.carrier == id)
    }
    pub(crate) fn tax_pose(&self) -> Option<(Vec2, f32, f32)> {
        if let Some(g) = self.visit.as_ref().and_then(|v| v.tax.as_ref()?.grain()) {
            let p = self.visit_pose(g.carrier)?;
            return Some((
                p.position + Vec2::new(p.yaw.sin(), p.yaw.cos()) * 0.34 * p.scale,
                0.96 * p.scale,
                0.72 * p.scale,
            ));
        }
        let g = self
            .visits
            .iter()
            .filter_map(|r| r.tax.as_ref()?.grain())
            .find(|g| !g.eaten)?;
        let p = door(super::slot_for(g.home)?) + Vec2::new(-0.74, 0.78);
        Some((p, 0.19, 0.72))
    }
    pub(crate) fn tax_summary(&self, site: Site) -> String {
        let paid = self
            .visits
            .iter()
            .filter(|r| r.destination == site)
            .filter(|r| r.tax.as_ref().and_then(TaxDecision::grain).is_some())
            .count();
        let refused = self
            .visits
            .iter()
            .filter(|r| r.destination == site)
            .filter(|r| {
                matches!(
                    r.tax,
                    Some(TaxDecision::RefusedRelations | TaxDecision::RefusedFood)
                )
            })
            .count();
        let active = self
            .visit
            .as_ref()
            .filter(|v| v.destination == site)
            .and_then(|v| v.tax.as_ref());
        let last = active.or_else(|| {
            self.visits
                .iter()
                .rev()
                .filter(|r| r.destination == site)
                .find_map(|r| r.tax.as_ref())
        });
        format!(
            "Tax: {paid} paid / {refused} refused\n{}",
            last.map_or("No tax decision yet", |d| d.label(site))
        )
    }
    pub(crate) fn visit_members(&self) -> Vec<u32> {
        self.visit
            .as_ref()
            .map_or_else(Vec::new, |v| v.members.iter().map(|t| t.id).collect())
    }
    pub(crate) fn toggle_visit_member(&mut self, id: u32, remote: bool) -> bool {
        self.toggle_visit_member_at(id, remote, Site::Lind)
    }
    pub(crate) fn toggle_visit_member_at(&mut self, id: u32, remote: bool, site: Site) -> bool {
        if !self.visit_editable_at(remote, site)
            || self.resident_adult_slot(id).is_none()
            || (self.raid_requested() && !self.has_equipment(id))
        {
            return false;
        }
        let v = self.visit.get_or_insert_with(|| Visit {
            destination: site,
            members: vec![],
            phase: Phase::Draft,
            elapsed: 0.,
            met_at: None,
            tax_request: false,
            raid_request: false,
            raid_date: None,
            tax: None,
        });
        if let Some(i) = v.members.iter().position(|t| t.id == id) {
            v.members.remove(i);
            if v.members.is_empty() && !v.tax_request && !v.raid_request {
                self.visit = None;
            }
            return true;
        }
        if v.members.len() >= MAX {
            return false;
        }
        v.members.push(Traveler::new(id));
        true
    }
    pub(crate) fn can_start_visit(&self, remote: bool) -> bool {
        self.can_start_visit_at(remote, Site::Lind)
    }
    pub(crate) fn can_start_visit_at(&self, remote: bool, site: Site) -> bool {
        self.visit_editable_at(remote, site)
            && self
                .visit
                .as_ref()
                .is_some_and(|v| (MIN..=MAX).contains(&v.members.len()))
    }
    pub(crate) fn start_visit(&mut self, remote: bool) -> bool {
        self.start_visit_at(remote, Site::Lind)
    }
    pub(crate) fn start_visit_at(&mut self, remote: bool, site: Site) -> bool {
        if !self.can_start_visit_at(remote, site) || self.raid_requested() {
            return false;
        }
        self.visit.as_mut().unwrap().phase = Phase::Gathering;
        true
    }
    pub(crate) fn confirm_raid(&mut self, remote: bool) -> bool {
        if !self.raid_requested()
            || !self.can_start_visit(remote)
            || self
                .visit_members()
                .iter()
                .any(|&id| !self.has_equipment(id))
        {
            return false;
        }
        self.visit.as_mut().unwrap().phase = Phase::Gathering;
        true
    }
    pub(crate) fn visit_cancelable(&self) -> bool {
        self.visit.as_ref().is_some_and(|v| {
            v.phase == Phase::Draft
                || (v.phase == Phase::Gathering && v.members.iter().all(|t| !t.active()))
        })
    }
    pub(crate) fn cancel_visit(&mut self) -> bool {
        if self.visit.as_ref().is_some_and(|v| {
            v.phase == Phase::Draft
                || (v.phase == Phase::Gathering && v.members.iter().all(|t| !t.active()))
        }) {
            self.visit = None;
            true
        } else {
            false
        }
    }
    pub(crate) fn visit_active(&self, id: u32) -> bool {
        self.visit
            .as_ref()
            .is_some_and(|v| v.members.iter().any(|t| t.id == id && t.active()))
    }
    pub(crate) fn visit_status(&self, id: u32) -> Option<String> {
        let v = self.visit.as_ref()?;
        let t = v.members.iter().find(|t| t.id == id)?;
        Some(if v.phase == Phase::Draft {
            if v.raid_request {
                "Selected for the raid".into()
            } else if v.tax_request {
                "Selected for a tax request".into()
            } else {
                format!("Selected for a possible {} visit", v.destination.name())
            }
        } else if !t.active() {
            "Visit queued: finish current work first".into()
        } else {
            if v.raid_request {
                format!("Raid journey: {:.0}s away", t.away)
            } else if v.tax_request {
                format!(
                    "Tax visit: {:.0}s away{}",
                    t.away,
                    if self.tax_carrying(id) {
                        " | Carrying tax grain"
                    } else {
                        ""
                    }
                )
            } else {
                format!("{} visit: {:.0}s away", v.destination.name(), t.away)
            }
        })
    }
    pub(crate) fn visit_summary(&self, s: &Settlement, site: Site) -> String {
        let history = self
            .visits
            .iter()
            .filter(|r| r.destination == site && r.raid_date.is_none())
            .count();
        let raids = self
            .visits
            .iter()
            .filter(|r| r.destination == site && r.raid_date.is_some())
            .count();
        if let Some(v) = self.visit.as_ref().filter(|v| v.destination == site) {
            let phase = match v.phase {
                Phase::Draft => "Selecting visitors",
                Phase::Gathering => "Gathering at trail",
                Phase::Outbound => {
                    if site.is_lind() {
                        "Walking to Lind"
                    } else {
                        "Walking to Alva"
                    }
                }
                Phase::Meeting => {
                    if v.raid_request {
                        "At Lind (raid)"
                    } else if v.tax_request {
                        "Discussing tax"
                    } else {
                        if site.is_lind() {
                            "Visiting Lind"
                        } else {
                            "Visiting Alva"
                        }
                    }
                }
                Phase::Collecting => "Collecting agreed grain",
                Phase::Returning => "Walking home",
            };
            let prefix = if v.raid_request { "Raid: " } else { "" };
            format!(
                "{prefix}{phase}: {}/{}\n{}\nVisits completed: {history}",
                if v.phase == Phase::Draft {
                    v.members.len()
                } else {
                    v.members.iter().filter(|t| t.active()).count()
                },
                v.members.len(),
                v.members
                    .iter()
                    .filter_map(|t| s.people.get(t.id).map(|p| p.name.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else if self.visit.is_some() {
            format!("Another journey is underway | Visits completed: {history}")
        } else if raids > 0 {
            format!("Visits completed: {history} | Raid completed")
        } else {
            format!("Group visits completed: {history}")
        }
    }
    pub(super) fn visit_pose(&self, id: u32) -> Option<Pose> {
        let v = self.visit.as_ref()?;
        let t = v.members.iter().find(|t| t.id == id && t.active())?;
        let moving = matches!(
            t.leg,
            Leg::ToSeam
                | Leg::TrailOut
                | Leg::TaxShelf
                | Leg::TaxReturn
                | Leg::TrailBack
                | Leg::ToHome
        );
        Some(Pose {
            position: t.position,
            yaw: t.facing,
            scale: [1., super::PARTNER_SCALE][member(id)?.1],
            stride: if moving {
                (t.position.x * 7. + t.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: if self.raid_requested() && t.leg == Leg::Arrived {
                "At Lind during the raid"
            } else {
                t.status(v.destination)
            },
        })
    }
    fn visit_free(&self, id: u32) -> bool {
        let Some((slot, offset)) = self.resident_adult_slot(id) else {
            return false;
        };
        let f = &self.families[slot];
        !self.specialist_active(id)
            && !self.skiff_active(id)
            && !self.hunt_active(id)
            && !self.forestry_active(id)
            && self.salter_id() != Some(id)
            && if offset == 0 {
                f.free_for_salting()
            } else {
                f.supplies.as_ref().is_none_or(|p| !p.partner_away())
            }
    }
    fn visit_origin(&self, id: u32) -> (Vec2, f32) {
        let (slot, offset) = member(id).unwrap();
        let f = &self.families[slot];
        if offset == 0 {
            (f.position, f.facing)
        } else {
            let p = f.yard.pose(offset);
            (p.position + door(slot) - crate::homestead::DOOR, p.yaw)
        }
    }
    pub(super) fn claim_visit(&mut self) {
        if self
            .visit
            .as_ref()
            .is_none_or(|v| v.phase != Phase::Gathering)
        {
            return;
        }
        let site = self.visit.as_ref().unwrap().destination;
        let candidates = self.visit_members();
        for (i, id) in candidates.into_iter().enumerate() {
            if self.visit_active(id) || !self.visit_free(id) {
                continue;
            }
            let (at, yaw) = self.visit_origin(id);
            let Some(route) = Route::plan_avoiding(at, lane_point(site, i, 0), |p| blocks(p, self))
            else {
                continue;
            };
            let t = &mut self.visit.as_mut().unwrap().members[i];
            t.position = at;
            t.home = at;
            t.facing = yaw;
            t.route = Some(route);
            t.leg = Leg::ToSeam;
        }
    }
    pub(super) fn advance_visit(&mut self, s: &mut Settlement, dt: f64) {
        let Some(mut v) = self.visit.take() else {
            return;
        };
        if v.phase == Phase::Draft {
            self.visit = Some(v);
            return;
        }
        v.elapsed += dt;
        let site = v.destination;
        for (i, t) in v.members.iter_mut().enumerate() {
            if !t.active() {
                continue;
            }
            t.away += dt;
            match t.leg {
                Leg::TaxShelf | Leg::TaxReturn => {
                    let target = if t.leg == Leg::TaxShelf {
                        crate::remote_farm::family::SHELF_ACCESS + site.offset()
                    } else {
                        lane_point(site, i, steps(site))
                    };
                    let d = target - t.position;
                    let step = super::SPEED * dt as f32;
                    if d.length_squared() > 0.000001 {
                        t.facing = d.x.atan2(d.y);
                    }
                    if d.length() <= step {
                        t.position = target;
                        if t.leg == Leg::TaxShelf {
                            let family = match site {
                                Site::Lind => &mut s.remote_family,
                                Site::Alva => &mut s.second_remote_family,
                            }
                            .as_mut()
                            .expect("Destination family");
                            v.tax = Some(if let Some(source) = family.give_tax() {
                                TaxDecision::Paid(TaxGrain {
                                    source,
                                    carrier: t.id,
                                    home: super::id_for(member(t.id).unwrap().0),
                                    eaten: false,
                                })
                            } else {
                                TaxDecision::RefusedFood
                            });
                            t.leg = Leg::TaxReturn;
                        } else {
                            t.leg = Leg::Arrived;
                        }
                    } else {
                        t.position += d.normalize_or_zero() * step;
                    }
                }
                Leg::ToSeam => {
                    if t.walk(lane_point(site, i, 0), dt, self) {
                        t.leg = Leg::Staged;
                    }
                }
                Leg::TrailOut => {
                    if t.walk_trail(dt, site, i, true) {
                        t.leg = Leg::Arrived;
                        t.facing = std::f32::consts::PI;
                    }
                }
                Leg::TrailBack => {
                    if t.walk_trail(dt, site, i, false) {
                        t.leg = Leg::ToHome;
                    }
                }
                Leg::ToHome => {
                    if t.walk(t.home, dt, self) {
                        t.leg = Leg::Home;
                    }
                }
                _ => {}
            }
        }
        match v.phase {
            Phase::Gathering if v.members.iter().all(|t| t.leg == Leg::Staged) => {
                v.phase = Phase::Outbound;
                for t in &mut v.members {
                    t.leg = Leg::TrailOut;
                    t.waypoint = 1;
                }
            }
            Phase::Outbound if v.members.iter().all(|t| t.leg == Leg::Arrived) => {
                v.phase = Phase::Meeting;
                v.met_at = Some(v.elapsed);
            }
            Phase::Meeting if v.elapsed - v.met_at.unwrap() >= MEETING => {
                if v.raid_request {
                    // Resolve only the fictional consequence, once, at the end
                    // of an actual group journey. No combat or fire mechanics.
                    let date = s.calendar.date();
                    let family = s.remote_family.as_mut().expect("Lind family");
                    assert!(family.ruin(date));
                    v.raid_date = Some(date);
                } else if v.tax_request {
                    let family = s.independent_family(site).expect("Destination family");
                    if !self.friendly(family) {
                        v.tax = Some(TaxDecision::RefusedRelations);
                    } else if family.pantry() < 2 {
                        v.tax = Some(TaxDecision::RefusedFood);
                    } else {
                        // One named visitor physically walks to the rack.
                        // Recheck surplus at pickup; the family keeps seed and food.
                        v.phase = Phase::Collecting;
                        v.members[0].leg = Leg::TaxShelf;
                    }
                }
                if v.phase != Phase::Collecting {
                    v.begin_return();
                }
            }
            Phase::Collecting if v.members.iter().all(|t| t.leg == Leg::Arrived) => {
                v.begin_return();
            }
            Phase::Returning if v.members.iter().all(|t| t.leg == Leg::Home) => {
                let members = v.members.iter().map(|t| t.id).collect::<Vec<_>>();
                let date = s.calendar.date();
                for &id in &members {
                    s.people.record(
                        id,
                        date,
                        if v.raid_request {
                            DeedKind::ReturnedFromLindRaid
                        } else if site.is_lind() {
                            DeedKind::VisitedLind
                        } else {
                            DeedKind::VisitedAlva
                        },
                    );
                }
                if let Some(TaxDecision::Paid(g)) = &v.tax {
                    s.people.record(
                        g.carrier,
                        date,
                        if site.is_lind() {
                            DeedKind::BroughtLindTax
                        } else {
                            DeedKind::BroughtAlvaTax
                        },
                    );
                }
                self.visits.push(VisitRecord {
                    destination: site,
                    members,
                    date,
                    outbound_seconds: v.met_at.unwrap(),
                    roundtrip_seconds: v.elapsed,
                    tax: v.tax,
                    raid_date: v.raid_date,
                });
                return;
            }
            _ => {}
        }
        self.visit = Some(v);
    }
    pub(crate) fn valid_visit(&self, s: &Settlement) -> bool {
        let roster_valid = |ids: &[u32]| {
            ids.len() <= MAX
                && ids.iter().enumerate().all(|(i, id)| {
                    self.resident_adult_slot(*id).is_some() && !ids[..i].contains(id)
                })
        };
        let current = s.calendar.date();
        let raid_dates: Vec<_> = self
            .visits
            .iter()
            .filter_map(|r| r.raid_date)
            .chain(self.visit.as_ref().and_then(|v| v.raid_date))
            .collect();
        let aftermath = s.remote_family.as_ref().and_then(|f| f.aftermath.as_ref());
        if raid_dates.len() > 1
            || raid_dates.first().copied() != aftermath.map(|a| a.date)
            || raid_dates.iter().any(|d| !d.valid_through(current))
            || aftermath.is_some()
                && self
                    .journey
                    .as_ref()
                    .is_some_and(|j| j.destination.is_lind())
        {
            return false;
        }
        if let Some(a) = aftermath {
            // The visual aftermath cannot be replayed by a malformed save.
            // Dates have one-second resolution, so permit that rounding only.
            let since = (current.year - a.date.year) as f64 * crate::calendar::YEAR_SECONDS
                + f64::from(current.second)
                - f64::from(a.date.second);
            let expected = since.min(crate::remote_farm::family::AFTERMATH_SECONDS);
            if (a.elapsed - expected).abs() > 1.01
                || self.visits.iter().any(|r| r.raid_date.is_some())
                    && a.elapsed != crate::remote_farm::family::AFTERMATH_SECONDS
            {
                return false;
            }
        }
        if self.visits.iter().enumerate().any(|(i, r)| {
            r.members.len() < MIN
                || !roster_valid(&r.members)
                || s.independent_family(r.destination).is_none()
                || (!r.destination.is_lind() && r.raid_date.is_some())
                || r.raid_date.is_some_and(|d| {
                    d > r.date
                        || self.visits[i + 1..].iter().any(|q| q.destination.is_lind())
                        || r.tax.is_some()
                        || r.members.iter().any(|&id| !self.has_equipment(id))
                })
                || !r.date.valid_through(s.calendar.date())
                || i > 0 && self.visits[i - 1].date > r.date
                || !r.outbound_seconds.is_finite()
                || r.outbound_seconds
                    < f64::from(steps(r.destination)) * 0.5 / f64::from(super::SPEED)
                || r.tax
                    .as_ref()
                    .and_then(TaxDecision::grain)
                    .is_some_and(|g| {
                        r.members.first() != Some(&g.carrier)
                            || member(g.carrier)
                                .is_none_or(|(slot, _)| super::id_for(slot) != g.home)
                    })
                || !r.roundtrip_seconds.is_finite()
                || r.roundtrip_seconds
                    < r.outbound_seconds
                        + MEETING
                        + f64::from(steps(r.destination)) * 0.5 / f64::from(super::SPEED)
        }) {
            return false;
        }
        for site in Site::ALL {
            if self.residents().any(|id| {
                self.visits
                    .iter()
                    .filter(|r| {
                        r.destination == site && r.raid_date.is_none() && r.members.contains(&id)
                    })
                    .map(|r| r.date)
                    .collect::<Vec<_>>()
                    != s.people
                        .get(id)
                        .into_iter()
                        .flat_map(|p| p.deeds.iter())
                        .filter(|d| {
                            d.kind
                                == if site.is_lind() {
                                    DeedKind::VisitedLind
                                } else {
                                    DeedKind::VisitedAlva
                                }
                        })
                        .map(|d| d.date)
                        .collect::<Vec<_>>()
            }) {
                return false;
            }
        }
        if self.residents().any(|id| {
            self.visits
                .iter()
                .filter(|r| r.raid_date.is_some() && r.members.contains(&id))
                .map(|r| r.date)
                .collect::<Vec<_>>()
                != s.people
                    .get(id)
                    .into_iter()
                    .flat_map(|p| p.deeds.iter())
                    .filter(|d| d.kind == DeedKind::ReturnedFromLindRaid)
                    .map(|d| d.date)
                    .collect::<Vec<_>>()
        }) {
            return false;
        }
        if self.tax_stock() > 1 {
            return false;
        }
        for site in Site::ALL {
            if s.independent_family(site).is_none() && !self.tax_sources_at(site).is_empty() {
                return false;
            }
            if self.residents().any(|id| {
                self.visits
                    .iter()
                    .filter(|r| r.destination == site)
                    .filter(|r| {
                        r.tax
                            .as_ref()
                            .and_then(TaxDecision::grain)
                            .is_some_and(|g| g.carrier == id)
                    })
                    .map(|r| r.date)
                    .collect::<Vec<_>>()
                    != s.people
                        .get(id)
                        .into_iter()
                        .flat_map(|p| p.deeds.iter())
                        .filter(|d| {
                            d.kind
                                == if site.is_lind() {
                                    DeedKind::BroughtLindTax
                                } else {
                                    DeedKind::BroughtAlvaTax
                                }
                        })
                        .map(|d| d.date)
                        .collect::<Vec<_>>()
            }) {
                return false;
            }
        }
        if s.household.tax_used != 0
            || s.homestead.household.tax_used != 0
            || self
                .families
                .iter()
                .filter_map(|f| f.supplies.as_ref())
                .any(|p| {
                    let home = &p.household;
                    home.tax_used
                        != self
                            .visits
                            .iter()
                            .filter_map(|r| r.tax.as_ref()?.grain())
                            .filter(|g| g.home == home.id && g.eaten)
                            .count() as u64
                })
        {
            return false;
        }
        let Some(v) = &self.visit else {
            return true;
        };
        let ids = self.visit_members();
        let site = v.destination;
        if self.completed_homes() < HOMES
            || self.journey.is_some()
            || s.independent_family(site).is_none()
            || (!site.is_lind() && (v.raid_request || v.raid_date.is_some()))
            || (ids.is_empty() && !((v.tax_request || v.raid_request) && v.phase == Phase::Draft))
            || (v.raid_request && (v.tax_request || ids.iter().any(|&id| !self.has_equipment(id))))
            || (v.raid_date.is_some() != (v.raid_request && v.phase == Phase::Returning))
            || site.is_lind() && aftermath.is_some() && v.raid_date.is_none()
            || !roster_valid(&ids)
            || (v.phase != Phase::Draft && ids.len() < MIN)
            || !v.elapsed.is_finite()
            || v.elapsed < 0.
            || (v.phase == Phase::Draft && v.elapsed != 0.)
            || v.met_at.is_some()
                != matches!(
                    v.phase,
                    Phase::Meeting | Phase::Collecting | Phase::Returning
                )
            || (!v.tax_request && (v.tax.is_some() || v.phase == Phase::Collecting))
            || (v.tax_request && self.tax_stock() != 0)
            || (v.tax_request && v.phase == Phase::Returning && v.tax.is_none())
            || (v.tax.is_some() && !matches!(v.phase, Phase::Collecting | Phase::Returning))
            || v.tax
                .as_ref()
                .and_then(TaxDecision::grain)
                .is_some_and(|g| {
                    g.eaten
                        || ids.first() != Some(&g.carrier)
                        || member(g.carrier).is_none_or(|(slot, _)| super::id_for(slot) != g.home)
                })
            || v.met_at.is_some_and(|t| {
                !t.is_finite()
                    || t < f64::from(steps(site)) * 0.5 / f64::from(super::SPEED)
                    || t > v.elapsed
            })
        {
            return false;
        }
        v.members.iter().enumerate().all(|(i, t)| {
            let allowed = match v.phase {
                Phase::Draft => t.leg == Leg::Waiting,
                Phase::Gathering => matches!(t.leg, Leg::Waiting | Leg::ToSeam | Leg::Staged),
                Phase::Outbound => matches!(t.leg, Leg::TrailOut | Leg::Arrived),
                Phase::Meeting => t.leg == Leg::Arrived,
                Phase::Collecting => {
                    if i == 0 {
                        matches!(t.leg, Leg::TaxShelf | Leg::TaxReturn)
                            && (t.leg == Leg::TaxReturn) == v.tax.is_some()
                    } else {
                        t.leg == Leg::Arrived
                    }
                }
                Phase::Returning => matches!(t.leg, Leg::TrailBack | Leg::ToHome | Leg::Home),
            };
            let on_leg = match t.leg {
                Leg::Waiting => t.position == t.home && t.away == 0.,
                Leg::Staged => t.position.distance(lane_point(site, i, 0)) < 0.015,
                Leg::Arrived => t.position.distance(lane_point(site, i, steps(site))) < 0.015,
                Leg::TaxShelf | Leg::TaxReturn => {
                    crate::landscape::distance_to_segment(
                        t.position,
                        lane_point(site, i, steps(site)),
                        crate::remote_farm::family::SHELF_ACCESS + site.offset(),
                    ) < 0.015
                }
                Leg::TrailOut if t.waypoint > 0 && t.waypoint <= steps(site) => {
                    crate::landscape::distance_to_segment(
                        t.position,
                        lane_point(site, i, t.waypoint - 1),
                        lane_point(site, i, t.waypoint),
                    ) < 0.015
                }
                Leg::TrailBack if t.waypoint < steps(site) => {
                    crate::landscape::distance_to_segment(
                        t.position,
                        lane_point(site, i, t.waypoint + 1),
                        lane_point(site, i, t.waypoint),
                    ) < 0.015
                }
                Leg::TrailOut | Leg::TrailBack => false,
                Leg::Home => t.position.distance(t.home) < 0.015,
                _ => t.position.y >= -82.,
            };
            allowed
                && on_leg
                && crate::world::walkable(t.position)
                && crate::world::walkable(t.home)
                && t.facing.is_finite()
                && t.away.is_finite()
                && t.away >= 0.
                && t.away <= v.elapsed + 0.001
                && t.waypoint <= steps(site)
                && t.route.as_ref().is_none_or(Route::valid)
                && (!matches!(
                    t.leg,
                    Leg::TrailOut
                        | Leg::TrailBack
                        | Leg::Waiting
                        | Leg::Staged
                        | Leg::Arrived
                        | Leg::TaxShelf
                        | Leg::TaxReturn
                        | Leg::Home
                ) || t.route.is_none())
                && (!t.active()
                    || (t.home.distance(self.visit_origin(t.id).0) < 0.001
                        && t.position.distance(t.home) <= t.away as f32 * super::SPEED + 0.15
                        && !self.gift_active(t.id)
                        && !self.herd_active(t.id)
                        && !self.water_active(t.id)
                        && !self.pasture_active(t.id)
                        && !self.poultry_active(t.id)
                        && !self.smithy_active(t.id)
                        && !self
                            .workshops
                            .iter()
                            .any(|w| w.actor() == t.id && w.active())
                        && !self.skiff_active(t.id)
                        && !self.hunt_active(t.id)
                        && !self.forestry_active(t.id)
                        && self.salter_id() != Some(t.id)
                        && {
                            let (slot, offset) = member(t.id).unwrap();
                            let f = &self.families[slot];
                            if offset == 0 {
                                f.free_for_salting()
                            } else {
                                f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                            }
                        }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_racks_have_walkable_access_from_the_first_visitor_lane() {
        for site in Site::ALL {
            let from = lane_point(site, 0, steps(site));
            let to = crate::remote_farm::family::SHELF_ACCESS + site.offset();
            for i in 0..=50 {
                assert!(
                    crate::world::walkable(from.lerp(to, i as f32 / 50.)),
                    "{site:?} {i}"
                );
            }
        }
    }

    #[test]
    fn four_alva_lanes_follow_the_clear_branch_with_personal_space() {
        for site in Site::ALL {
            for i in 0..=steps(site) {
                for lane in 0..MAX {
                    let p = lane_point(site, lane, i);
                    assert!(crate::world::walkable(p), "{site:?} {lane} {i} {p:?}");
                    for other in 0..lane {
                        assert!(p.distance(lane_point(site, other, i)) > 0.55);
                    }
                    if i > 0 {
                        let previous = lane_point(site, lane, i - 1);
                        let mid = (previous + p) * 0.5;
                        assert!(crate::world::walkable(mid), "{site:?} {lane} {i}");
                    }
                }
            }
        }
    }
}
