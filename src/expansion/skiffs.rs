//! A completed specialist hull becomes a persistent working skiff. Each boat
//! has its own landing, named crew member, route and one renewable meal catch.
//! The founding four trade fish and its extra food slot are never touched.
use super::{Expansion, blocks, door, id_for, member, walk_actor, workshops::Trade};
use crate::settlers::Pose;
use crate::{fishing::FishLocation, simulation::Settlement, woodland::Route};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const ROW: f32 = 1.75;
const FISH_TIME: f64 = 6.;
const BOARD: f32 = 0.9;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(super) enum Leg {
    Idle,
    ToYard,
    LaunchLand,
    LaunchWater,
    ToLanding,
    Board,
    RowOut,
    Fishing,
    RowBack,
    Unboard,
    Deliver,
    Return,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(super) enum Catch {
    Empty,
    Aboard,
    Carrying,
    Home(u32),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Skiff {
    pub builder: u32,
    pub operator: u32,
    pub ordered: bool,
    pub launched: bool,
    pub leg: Leg,
    #[serde(with = "crate::session::vector")]
    pub landing: Vec2,
    #[serde(with = "crate::session::vector")]
    pub boat: Vec2,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    elapsed: f64,
    pub catch: Catch,
    pub caught: u64,
    pub eaten: u64,
}

fn step(p: &mut Vec2, dest: Vec2, dt: f64, speed: f32) -> bool {
    let v = dest - *p;
    let budget = dt as f32 * speed;
    if v.length() <= budget {
        *p = dest;
        true
    } else {
        *p += v.normalize_or_zero() * budget;
        false
    }
}
fn on_segment(p: Vec2, a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
    p.distance(a + d * t) < 0.035
}

impl Skiff {
    pub(super) fn berth(&self) -> Vec2 {
        Vec2::new(
            self.landing.x,
            crate::landscape::shoreline(self.landing.x) + 2.0,
        )
    }
    fn grounds(&self) -> Vec2 {
        Vec2::new(self.landing.x, 25.0)
    }
    pub(super) fn active(&self) -> bool {
        self.leg != Leg::Idle
    }
    pub(super) fn afloat(&self) -> bool {
        matches!(self.leg, Leg::RowOut | Leg::Fishing | Leg::RowBack)
    }
    pub(super) fn rowing(&self) -> bool {
        matches!(self.leg, Leg::RowOut | Leg::RowBack)
    }
    pub(super) fn boat_yaw(&self) -> f32 {
        if self.leg == Leg::RowBack {
            std::f32::consts::PI
        } else {
            0.
        }
    }
    pub(super) fn boat_floor(&self, clock: f64) -> f32 {
        if self.launched || self.leg == Leg::LaunchWater {
            let afloat = crate::landscape::WATER_LEVEL
                + if self.afloat() {
                    (clock as f32 * 2.2).sin() * 0.022
                } else {
                    0.
                };
            if self.leg == Leg::LaunchWater {
                let t = ((self.boat.y - self.landing.y) / (self.berth().y - self.landing.y))
                    .clamp(0., 1.);
                crate::landscape::height(self.landing).lerp(afloat, t)
            } else {
                afloat
            }
        } else {
            crate::landscape::height(self.boat)
        }
    }
    pub(super) fn moving_hull(&self) -> bool {
        self.launched || matches!(self.leg, Leg::LaunchLand | Leg::LaunchWater)
    }
    pub(super) fn local(&self, clock: f64, p: Vec3) -> Vec3 {
        Vec3::new(self.boat.x, self.boat_floor(clock), self.boat.y)
            + Quat::from_rotation_y(self.boat_yaw()) * p
    }
    fn owner_home(&self) -> u32 {
        id_for(member(self.operator).expect("settled skiff crew").0)
    }
    fn state(&mut self, leg: Leg) {
        self.leg = leg;
        self.elapsed = 0.;
        self.route = None;
    }
    fn status(&self) -> &'static str {
        match self.leg {
            Leg::Idle if !self.ordered => "Extra fishing paused",
            Leg::Idle if self.catch != Catch::Empty => {
                "Fishing waits for the household to eat the catch"
            }
            Leg::Idle => "Fishing queued; waiting for a free worker",
            Leg::ToYard => "Walking to the built boat",
            Leg::LaunchLand => "Pulling the boat down to the shore",
            Leg::LaunchWater => "Launching the boat",
            Leg::ToLanding => "Walking to the extra fishing landing",
            Leg::Board => "Boarding the built boat",
            Leg::RowOut => "Rowing the built boat out to sea",
            Leg::Fishing => "Fishing offshore",
            Leg::RowBack => "Rowing back with a fresh catch",
            Leg::Unboard => "Landing the fresh catch",
            Leg::Deliver => "Carrying fresh fish to their own pantry",
            Leg::Return => "Returning to the farmyard",
        }
    }
    fn walk(&mut self, dest: Vec2, dt: f64, e: &Expansion) -> bool {
        walk_actor(
            &mut self.position,
            &mut self.facing,
            &mut self.route,
            dest,
            dt,
            &|p| blocks(p, e),
        )
    }
    fn actor_floor(&self, clock: f64) -> f32 {
        if self.afloat() {
            // Lower the hips to the central bench. The detailed rig's hands
            // and feet are seated against the same hull and oar coordinates.
            self.boat_floor(clock) + 0.33
                - 0.67 * [1., super::PARTNER_SCALE][member(self.operator).unwrap().1]
        } else if matches!(self.leg, Leg::LaunchWater | Leg::Board | Leg::Unboard) {
            let t = ((self.position.y - self.landing.y) / (self.berth().y - self.landing.y))
                .clamp(0., 1.);
            crate::landscape::height(self.landing).lerp(0.10, t)
        } else {
            crate::landscape::height(self.position)
        }
    }
}

fn lane(e: &Expansion, site: Vec2, actor: Vec2, builder: u32) -> Option<Vec2> {
    // Separate routes west or east of both original fishing and trade lanes.
    let mut xs = [
        -46., -40., -34., -28., -22., 7., 13., 19., 25., 31., 37., 43., 49.,
    ];
    xs.sort_by(|a, b| (*a - site.x).abs().total_cmp(&(*b - site.x).abs()));
    xs.into_iter().find_map(|x| {
        let p = Vec2::new(x, crate::landscape::shoreline(x) - 1.10);
        let yard = site + Vec2::new(1.55, 0.);
        (!e.skiffs.iter().any(|b| (b.landing.x - x).abs() < 4.)
            && !e
                .workshops
                .iter()
                .any(|j| j.id != builder && j.footprint(p))
            && crate::world::walkable(p)
            && !blocks(p, e)
            && Route::plan_avoiding(actor, yard, |p| blocks(p, e)).is_some()
            && Route::plan_avoiding(yard, p, |p| blocks(p, e)).is_some()
            && Route::plan_avoiding(p, actor, |p| blocks(p, e)).is_some())
        .then_some(p)
    })
}
impl Expansion {
    pub(crate) fn can_order_skiff(&self, id: u32) -> bool {
        self.resident_adult_slot(id).is_some()
            && self
                .workshops
                .iter()
                .any(|j| j.kind == Trade::Boat && j.built && !j.active())
    }
    pub(crate) fn order_skiff(&mut self, id: u32) -> &'static str {
        if !self.can_order_skiff(id) {
            return "A finished boat and settled adult are needed.";
        }
        if let Some(b) = self.skiffs.iter_mut().find(|b| b.operator == id) {
            b.ordered = !b.ordered;
            return if b.ordered {
                "Extra fishing ordered."
            } else {
                "Extra fishing paused; the current trip will finish."
            };
        }
        let (slot, _) = member(id).unwrap();
        let home = door(slot);
        if let Some(b) = self
            .skiffs
            .iter_mut()
            .find(|b| !b.ordered && !b.active() && b.catch == Catch::Empty)
        {
            b.operator = id;
            b.home = home;
            b.position = home;
            b.ordered = true;
            return "Extra fishing ordered with the available boat.";
        }
        let mut boats: Vec<_> = self
            .workshops
            .iter()
            .filter(|j| {
                j.kind == Trade::Boat
                    && j.built
                    && !j.active()
                    && !self.skiffs.iter().any(|b| b.builder == j.id)
            })
            .collect();
        boats.sort_by(|a, b| {
            a.site
                .distance_squared(home)
                .total_cmp(&b.site.distance_squared(home))
        });
        for j in boats {
            if let Some(landing) = lane(self, j.site, home, j.id) {
                self.skiffs.push(Skiff {
                    builder: j.id,
                    operator: id,
                    ordered: true,
                    launched: false,
                    leg: Leg::Idle,
                    landing,
                    boat: j.site,
                    position: home,
                    home,
                    facing: 0.,
                    route: None,
                    elapsed: 0.,
                    catch: Catch::Empty,
                    caught: 0,
                    eaten: 0,
                });
                return "Fishing ordered; the worker will launch the built boat.";
            }
        }
        "No free boat and clear landing yet. Pause another fisher or build a boat."
    }
    /// Reassignment never interrupts a launch, rowing trip or cargo delivery.
    pub(crate) fn pause_skiff(&mut self, id: u32) {
        if let Some(b) = self.skiffs.iter_mut().find(|b| b.operator == id) {
            b.ordered = false;
        }
    }
    pub(crate) fn skiff_active(&self, id: u32) -> bool {
        self.skiffs.iter().any(|b| b.operator == id && b.active())
    }
    pub(crate) fn skiff_status(&self, id: u32) -> Option<&'static str> {
        self.skiffs
            .iter()
            .find(|b| b.operator == id)
            .map(Skiff::status)
    }
    pub(super) fn skiff_for_builder(&self, id: u32) -> Option<&Skiff> {
        self.skiffs.iter().find(|b| b.builder == id)
    }
    pub(crate) fn skiff_floor(&self, id: u32, clock: f64) -> Option<f32> {
        self.skiffs
            .iter()
            .find(|b| b.operator == id && b.active())
            .map(|b| b.actor_floor(clock))
    }
    pub(crate) fn skiff_afloat(&self, id: u32) -> bool {
        self.skiffs.iter().any(|b| b.operator == id && b.afloat())
    }
    pub(crate) fn skiff_rowing(&self, id: u32) -> bool {
        self.skiffs.iter().any(|b| b.operator == id && b.rowing())
    }
    pub(crate) fn skiff_foot(&self, id: u32, side: f32, clock: f64) -> Option<Vec3> {
        let b = self
            .skiffs
            .iter()
            .find(|b| b.operator == id && b.afloat())?;
        Some(b.local(clock, Vec3::new(-side * 0.14, 0.28, -0.43)))
    }
    pub(crate) fn skiff_grip(&self, id: u32, side: f32, clock: f64) -> Option<Vec3> {
        let b = self
            .skiffs
            .iter()
            .find(|b| b.operator == id && b.afloat())?;
        let grip = if b.rowing() {
            crate::fishing_boat::oar_points(-side, clock, true).0
        } else {
            crate::fishing_boat::tackle_points(clock).0
        };
        Some(b.local(clock, grip))
    }
    pub(super) fn skiff_pose(&self, id: u32) -> Option<Pose> {
        let b = self
            .skiffs
            .iter()
            .find(|b| b.operator == id && b.active())?;
        let (_, offset) = member(id)?;
        Some(Pose {
            position: b.position,
            scale: [1., super::PARTNER_SCALE][offset],
            yaw: if b.afloat() {
                b.boat_yaw() + std::f32::consts::PI
            } else {
                b.facing
            },
            stride: if b.route.is_some() {
                (b.position.x * 7. + b.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: b.status(),
        })
    }
    pub(crate) fn skiff_carrying(&self, id: u32) -> bool {
        self.skiffs
            .iter()
            .any(|b| b.operator == id && b.catch == Catch::Carrying)
    }
    pub(crate) fn skiff_food(&self, home: u32) -> usize {
        self.skiffs
            .iter()
            .filter(|b| b.catch == Catch::Home(home))
            .count()
    }
    pub(super) fn claim_skiffs(&mut self) {
        for i in 0..self.skiffs.len() {
            let b = &self.skiffs[i];
            if b.active() || !b.ordered || b.catch != Catch::Empty || b.caught == u64::MAX {
                continue;
            }
            let id = b.operator;
            let (slot, offset) = member(id).unwrap();
            let f = &self.families[slot];
            if self.specialist_active(id)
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
            let job = &mut self.skiffs[i];
            job.home = at;
            job.position = at;
            job.state(if job.launched {
                Leg::ToLanding
            } else {
                Leg::ToYard
            });
        }
    }
    pub(super) fn advance_skiffs(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.skiffs.len() {
            let mut b = self.skiffs[i].clone();
            let site = self
                .workshops
                .iter()
                .find(|j| j.id == b.builder)
                .unwrap()
                .site;
            let yard = site + Vec2::new(1.55, 0.);
            let berth = b.berth();
            let grounds = b.grounds();
            let land = b.landing;
            match b.leg {
                Leg::Idle => continue,
                Leg::ToYard => {
                    if b.walk(yard, dt, self) {
                        b.state(Leg::LaunchLand);
                    }
                }
                Leg::LaunchLand => {
                    let done = b.walk(land, dt, self);
                    let ratio =
                        (b.position.distance(land) / yard.distance(land).max(0.1)).clamp(0., 1.);
                    b.boat = b.position - Vec2::X * 1.55 * ratio;
                    if done {
                        b.boat = land;
                        b.state(Leg::LaunchWater);
                    }
                }
                Leg::LaunchWater => {
                    let done = step(&mut b.boat, berth, dt, BOARD);
                    b.position = b.boat;
                    if done {
                        b.launched = true;
                        b.state(Leg::RowOut);
                    }
                }
                Leg::ToLanding => {
                    if b.walk(land, dt, self) {
                        b.state(Leg::Board);
                    }
                }
                Leg::Board => {
                    if step(&mut b.position, berth, dt, BOARD) {
                        b.state(Leg::RowOut);
                    }
                }
                Leg::RowOut => {
                    if step(&mut b.boat, grounds, dt, ROW) {
                        b.state(Leg::Fishing);
                    }
                    b.position = b.boat;
                }
                Leg::Fishing => {
                    b.elapsed += dt;
                    if b.elapsed >= FISH_TIME {
                        b.catch = Catch::Aboard;
                        b.caught = b.caught.saturating_add(1);
                        b.state(Leg::RowBack);
                    }
                }
                Leg::RowBack => {
                    if step(&mut b.boat, berth, dt, ROW) {
                        b.catch = Catch::Carrying;
                        b.state(Leg::Unboard);
                    }
                    b.position = b.boat;
                }
                Leg::Unboard => {
                    if step(&mut b.position, land, dt, BOARD) {
                        b.state(Leg::Deliver);
                    }
                }
                Leg::Deliver => {
                    let home = b.owner_home();
                    if b.walk(super::pantry_position(home, 2), dt, self) {
                        b.catch = Catch::Home(home);
                        s.people.record(
                            b.operator,
                            s.calendar.date(),
                            crate::people::DeedKind::BroughtFreshFish,
                        );
                        b.state(Leg::Return);
                    }
                }
                Leg::Return => {
                    let home = b.home;
                    if b.walk(home, dt, self) {
                        b.state(Leg::Idle);
                    }
                }
            }
            self.skiffs[i] = b;
        }
    }
    pub(crate) fn valid_skiffs(&self) -> bool {
        self.skiffs.iter().enumerate().all(|(i, b)| {
            let Some((slot, offset)) = self.resident_adult_slot(b.operator) else {
                return false;
            };
            let Some(j) = self
                .workshops
                .iter()
                .find(|j| j.id == b.builder && j.kind == Trade::Boat && j.built && !j.active())
            else {
                return false;
            };
            let home = id_for(slot);
            let f = &self.families[slot];
            let berth = b.berth();
            let grounds = b.grounds();
            let land = b.landing;
            !self.skiffs[..i].iter().any(|a| {
                a.builder == b.builder
                    || a.operator == b.operator
                    || (a.landing.x - land.x).abs() < 4.
            }) && land.is_finite()
                && crate::world::walkable(land)
                && ((land.x <= -22. && land.x >= -46.) || (land.x >= 7. && land.x <= 49.))
                && (land.y - (crate::landscape::shoreline(land.x) - 1.10)).abs() < 0.01
                && b.position.is_finite()
                && b.boat.is_finite()
                && b.home.is_finite()
                && crate::world::walkable(b.home)
                && b.facing.is_finite()
                && b.route.as_ref().is_none_or(Route::valid)
                && (if b.leg == Leg::Fishing {
                    b.route.is_none() && (0.0..FISH_TIME).contains(&b.elapsed)
                } else {
                    b.elapsed == 0.
                })
                && (b.launched || (b.caught == 0 && b.catch == Catch::Empty))
                && (matches!(
                    b.leg,
                    Leg::ToYard | Leg::LaunchLand | Leg::ToLanding | Leg::Deliver | Leg::Return
                ) || b.route.is_none())
                && b.eaten.checked_add(u64::from(b.catch != Catch::Empty)) == Some(b.caught)
                && match b.catch {
                    Catch::Aboard => b.leg == Leg::RowBack,
                    Catch::Carrying => matches!(b.leg, Leg::Unboard | Leg::Deliver),
                    Catch::Home(id) => id == home && matches!(b.leg, Leg::Return | Leg::Idle),
                    Catch::Empty => !matches!(b.leg, Leg::RowBack | Leg::Unboard | Leg::Deliver),
                }
                && (!b.active()
                    || (!self.specialist_active(b.operator)
                        && self.salter_id() != Some(b.operator)
                        && if offset == 0 {
                            f.free_for_salting()
                        } else {
                            f.supplies.as_ref().is_none_or(|p| !p.partner_away())
                        }))
                && match b.leg {
                    Leg::Idle => {
                        crate::world::walkable(b.position)
                            && b.route.is_none()
                            && b.boat == if b.launched { berth } else { j.site }
                    }
                    Leg::ToYard => {
                        !b.launched && b.boat == j.site && crate::world::walkable(b.position)
                    }
                    Leg::LaunchLand => !b.launched && crate::world::walkable(b.position),
                    Leg::LaunchWater => {
                        !b.launched && b.position == b.boat && on_segment(b.boat, land, berth)
                    }
                    Leg::ToLanding | Leg::Deliver | Leg::Return => {
                        b.launched && b.boat == berth && crate::world::walkable(b.position)
                    }
                    Leg::Board | Leg::Unboard => {
                        b.launched && b.boat == berth && on_segment(b.position, land, berth)
                    }
                    Leg::RowOut | Leg::RowBack => {
                        b.launched && b.position == b.boat && on_segment(b.boat, berth, grounds)
                    }
                    Leg::Fishing => b.launched && b.position == grounds && b.boat == grounds,
                }
        }) && self
            .skiffs
            .iter()
            .try_fold(0u64, |sum, b| sum.checked_add(b.eaten))
            .is_some_and(|eaten| {
                eaten
                    <= self
                        .families
                        .iter()
                        .filter_map(|f| f.supplies.as_ref())
                        .fold(0u64, |sum, f| sum.saturating_add(f.household.fish_used))
            })
    }
    pub(super) fn catch_transform(&self, b: &Skiff, clock: f64) -> Option<Transform> {
        let p = match b.catch {
            Catch::Empty => return None,
            Catch::Aboard => b.local(clock, Vec3::new(0.24, 0.25, 0.88)),
            Catch::Carrying => {
                let at = b.position;
                Vec3::new(at.x, b.actor_floor(clock) + 0.91, at.y)
                    + Quat::from_rotation_y(b.facing) * Vec3::new(0.23, 0., 0.27)
            }
            Catch::Home(home) => {
                let p = super::pantry_position(home, 2);
                Vec3::new(p.x, crate::landscape::height(p) + 0.26, p.y)
            }
        };
        Some(Transform::from_translation(p).with_scale(Vec3::new(0.11, 0.10, 0.25)))
    }
}
// Keep the four shared fish first, then the separate skiff catches. Every
// ration advances the existing household clock exactly once.
pub(super) fn eat_home(
    home: &mut crate::household::Household,
    dt: f64,
    grain: &mut [crate::farming::GrainLocation],
    fish: &mut [FishLocation],
    skiffs: &mut [Skiff],
    hunters: &mut [super::hunters::Hunter],
    poultry: Option<&mut crate::poultry::Poultry>,
    dairy: &mut dyn crate::dairy::MilkPantry,
    visits: &mut [super::visit::VisitRecord],
) {
    // Eat a delivered tax sack first, exactly as Lind eats a donated sack
    // first. A well-fed household must not strand the single tax slot forever.
    let mut physical_grain = Vec::new();
    let mut tax_ids = Vec::new();
    for (i, visit) in visits.iter().enumerate() {
        if let Some(super::visit::TaxDecision::Paid(g)) = &visit.tax
            && g.home == home.id
            && !g.eaten
        {
            tax_ids.push(i);
            physical_grain.push(crate::farming::GrainLocation::Home(home.id));
        }
    }
    let tax_count = physical_grain.len();
    physical_grain.extend_from_slice(grain);
    let mut physical = fish.to_vec();
    let mut ids = Vec::new();
    for (i, b) in skiffs.iter().enumerate() {
        if b.catch == Catch::Home(home.id) {
            ids.push(i);
            physical.push(FishLocation::Home(home.id));
        }
    }
    let mut game: Vec<_> = hunters
        .iter_mut()
        .filter(|h| h.household() == home.id)
        .map(|h| &mut h.hunt)
        .collect();
    home.advance_food_with_hunts(
        dt,
        &mut physical_grain,
        &mut physical,
        poultry,
        Some(dairy),
        None,
        None,
        &mut game,
    );
    grain.copy_from_slice(&physical_grain[tax_count..]);
    for (offset, i) in tax_ids.into_iter().enumerate() {
        if physical_grain[offset] == crate::farming::GrainLocation::Consumed(home.id)
            && let Some(super::visit::TaxDecision::Paid(g)) = &mut visits[i].tax
        {
            g.eaten = true;
            home.tax_used += 1;
        }
    }
    let shared = fish.len();
    fish.copy_from_slice(&physical[..shared]);
    for (index, i) in ids.into_iter().enumerate() {
        if physical[fish.len() + index] == FishLocation::Eaten(home.id) {
            let b = &mut skiffs[i];
            b.catch = Catch::Empty;
            b.eaten += 1;
        }
    }
}

#[cfg(test)]
mod tax_tests {
    use super::*;
    use crate::{
        expansion::visit::{TaxDecision, TaxGrain, TaxSource, VisitRecord},
        farming::GrainLocation,
        household::Household,
    };
    #[test]
    fn agreed_tax_feeds_one_existing_ration_before_owned_grain() {
        let mut home = Household::for_id(3);
        let mut grain = [GrainLocation::Home(3)];
        let mut visits = [VisitRecord {
            destination: crate::remote_farm::Site::Lind,
            raid_date: None,
            members: vec![9, 12],
            date: crate::calendar::Calendar::default().date(),
            outbound_seconds: 200.,
            roundtrip_seconds: 420.,
            tax: Some(TaxDecision::Paid(TaxGrain {
                source: TaxSource {
                    harvest: 1,
                    index: 1,
                },
                carrier: 9,
                home: 3,
                eaten: false,
            })),
        }];
        let mut dairy = super::super::herds::OwnedMilk {
            herds: &mut [],
            home: 3,
        };
        eat_home(
            &mut home,
            crate::household::RATION_SECONDS,
            &mut grain,
            &mut [],
            &mut [],
            &mut [],
            None,
            &mut dairy,
            &mut visits,
        );
        assert_eq!(home.food_used, 1);
        assert_eq!(home.tax_used, 1);
        assert_eq!(grain, [GrainLocation::Home(3)]);
        assert!(matches!(visits[0].tax, Some(TaxDecision::Paid(ref g)) if g.eaten));
        eat_home(
            &mut home,
            crate::household::RATION_SECONDS,
            &mut grain,
            &mut [],
            &mut [],
            &mut [],
            None,
            &mut dairy,
            &mut visits,
        );
        assert_eq!(home.food_used, 2);
        assert_eq!(home.tax_used, 1);
        assert_eq!(grain, [GrainLocation::Consumed(3)]);
    }
}
