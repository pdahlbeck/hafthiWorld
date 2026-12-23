//! A fictional, off-camera catch outcome and physical transport to the pantry.
//! The outing models travel, time and food, not any real hunting method.
use crate::{settlers::Pose, woodland::Route};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const HUNTER: u32 = 15;
pub const SHELF: Vec2 = Vec2::new(1.48, 3.78);
const HOME: Vec2 = Vec2::new(3.92, 3.92);
const SITES: [Vec2; 3] = [
    Vec2::new(4.5, -12.4),
    Vec2::new(2.4, -15.0),
    Vec2::new(6.6, -13.6),
];
const SEARCH: f64 = 6.0;
const SPEED: f32 = 1.24;
const INITIAL_DELAY: f64 = 12.0;
const REST: f64 = 31.0;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    AtHome,
    Outbound,
    Looking,
    Returning,
    PuttingAway,
    BackToYard,
}
impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::AtHome => "Resting between outings",
            Self::Outbound => "Walking out to the woodland",
            Self::Looking => "Out in the woodland",
            Self::Returning => "Returning from the woodland",
            Self::PuttingAway => "Putting the catch on the shelf",
            Self::BackToYard => "Walking back to the yard",
        }
    }

    fn walking(self) -> bool {
        matches!(self, Self::Outbound | Self::Returning | Self::BackToYard)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Catch {
    #[default]
    None,
    Carried(u64),
    Pantry(u64),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hunt {
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    pub facing: f32,
    pub phase: Phase,
    pub catch: Catch,
    pub attempts: u64,
    pub caught: u64,
    pub delivered: u64,
    site: usize,
    route: Option<Route>,
    wait: f64,
    strides: f32,
    #[serde(default, skip_serializing_if = "is_false")]
    manual_trip: bool,
}
impl Default for Hunt {
    fn default() -> Self {
        Self {
            position: HOME,
            facing: -1.02,
            phase: Phase::AtHome,
            catch: Catch::None,
            attempts: 0,
            caught: 0,
            delivered: 0,
            site: 0,
            route: None,
            wait: INITIAL_DELAY,
            strides: 0.0,
            manual_trip: false,
        }
    }
}

impl Hunt {
    pub fn order_trip(&mut self) -> bool {
        !std::mem::replace(&mut self.manual_trip, true)
    }

    pub fn trip_queued(&self) -> bool {
        self.manual_trip
    }

    pub fn pantry(&self) -> usize {
        usize::from(matches!(self.catch, Catch::Pantry(_)))
    }

    pub fn eat(&mut self, max: u64) -> u64 {
        if max > 0 && self.pantry() == 1 {
            self.catch = Catch::None;
            1
        } else {
            0
        }
    }

    fn begin_walk(&mut self, to: Vec2, phase: Phase, blocked: &impl Fn(Vec2) -> bool) -> bool {
        let Some(route) = Route::plan_avoiding(self.position, to, blocked) else {
            return false;
        };
        self.route = Some(route);
        self.phase = phase;
        self.wait = 0.0;
        true
    }

    fn walk(&mut self, mut seconds: f64) -> Option<f64> {
        let route = self.route.as_mut()?;
        while let Some(goal) = route.next() {
            let delta = goal - self.position;
            let distance = delta.length();
            if distance > 0.0001 {
                self.facing = delta.x.atan2(delta.y);
            }
            let moved = distance.min(SPEED * seconds as f32);
            self.strides = (self.strides + moved * 10.1).rem_euclid(std::f32::consts::TAU);
            if moved < distance {
                self.position += delta.normalize_or_zero() * moved;
                return None;
            }
            self.position = goal;
            route.arrive();
            seconds = (seconds - f64::from(distance / SPEED)).max(0.0);
        }
        self.route = None;
        Some(seconds)
    }

    pub fn advance(
        &mut self,
        seconds: f64,
        routine: bool,
        in_season: bool,
        blocked: impl Fn(Vec2) -> bool,
    ) {
        self.advance_at(seconds, routine, in_season, HOME, SHELF, &blocked);
    }

    pub(crate) fn for_resident(at: Vec2) -> Self {
        Self {
            position: at,
            wait: 0.,
            ..Self::default()
        }
    }

    pub(crate) fn ready(&mut self, dt: f64) -> bool {
        if self.phase != Phase::AtHome {
            return false;
        }
        self.wait = (self.wait - dt).max(0.);
        self.wait == 0. && self.catch == Catch::None
    }

    pub(crate) fn defer_named(&mut self) {
        self.wait = REST;
    }

    pub(crate) fn start_named(
        &mut self,
        at: Vec2,
        site: Vec2,
        blocked: &impl Fn(Vec2) -> bool,
    ) -> bool {
        if self.phase != Phase::AtHome || self.catch != Catch::None || self.wait != 0. {
            return false;
        }
        self.position = at;
        self.begin_walk(site, Phase::Outbound, blocked)
    }

    pub(crate) fn advance_named(
        &mut self,
        seconds: f64,
        home: Vec2,
        pantry: Vec2,
        blocked: &impl Fn(Vec2) -> bool,
    ) {
        // A named job is claimed by the expansion scheduler, not here.
        self.advance_at(seconds, false, false, home, pantry, blocked);
    }

    fn advance_at(
        &mut self,
        mut seconds: f64,
        routine: bool,
        in_season: bool,
        home: Vec2,
        shelf: Vec2,
        blocked: &impl Fn(Vec2) -> bool,
    ) {
        if seconds <= 0.0 || !seconds.is_finite() {
            return;
        }
        while seconds > 0.0 {
            let passed = seconds.min(self.wait);
            self.wait -= passed;
            seconds -= passed;
            if self.wait > 0.0 {
                break;
            }
            match self.phase {
                Phase::AtHome => {
                    if !in_season || !(routine || self.manual_trip) || self.catch != Catch::None {
                        break;
                    }
                    // Select a reachable fictional activity destination; hold off otherwise.
                    self.site = self.attempts as usize % SITES.len();
                    if !self.begin_walk(SITES[self.site], Phase::Outbound, blocked) {
                        self.wait = REST;
                        break;
                    }
                    self.manual_trip = false;
                }
                Phase::Outbound | Phase::Returning | Phase::BackToYard => {
                    let Some(remaining) = self.walk(seconds) else {
                        break;
                    };
                    seconds = remaining;
                    match self.phase {
                        Phase::Outbound => {
                            self.phase = Phase::Looking;
                            self.wait = SEARCH;
                        }
                        Phase::Returning if matches!(self.catch, Catch::Carried(_)) => {
                            self.phase = Phase::PuttingAway;
                            self.wait = 1.35;
                        }
                        _ => {
                            self.phase = Phase::AtHome;
                            self.wait = REST;
                        }
                    }
                }
                Phase::Looking => {
                    let found = self.attempts % 3 != 1 && self.caught < u64::MAX;
                    let dest = if found { shelf } else { home };
                    if !self.begin_walk(dest, Phase::Returning, blocked) {
                        self.wait = SEARCH;
                        break;
                    }
                    self.attempts = self.attempts.saturating_add(1);
                    if found {
                        self.caught += 1;
                        self.catch = Catch::Carried(self.caught);
                    }
                }
                Phase::PuttingAway => {
                    if !self.begin_walk(home, Phase::BackToYard, blocked) {
                        self.wait = 1.35;
                        break;
                    }
                    if let Catch::Carried(id) = self.catch {
                        self.catch = Catch::Pantry(id);
                        self.delivered += 1;
                    }
                }
            }
        }
    }

    pub fn valid(&self, used: u64) -> bool {
        let carry = u64::from(matches!(self.catch, Catch::Carried(_)));
        let correct_phase = match self.catch {
            Catch::None => self.phase != Phase::PuttingAway,
            Catch::Carried(id) => {
                id == self.caught && matches!(self.phase, Phase::Returning | Phase::PuttingAway)
            }
            Catch::Pantry(id) => {
                id == self.delivered && matches!(self.phase, Phase::AtHome | Phase::BackToYard)
            }
        };
        correct_phase
            && self.position.is_finite()
            && crate::world::walkable(self.position)
            && self.facing.is_finite()
            && self.strides.is_finite()
            && self.site < SITES.len()
            && self.wait.is_finite()
            && (0.0..=REST).contains(&self.wait)
            && self.phase.walking() == self.route.is_some()
            && self.route.as_ref().is_none_or(Route::valid)
            && self.caught <= self.attempts
            && self.caught.checked_sub(self.delivered) == Some(carry)
            && self.delivered.checked_sub(used) == Some(self.pantry() as u64)
    }

    pub fn pose(&self) -> Pose {
        Pose {
            position: self.position,
            yaw: self.facing,
            stride: if self.phase.walking() {
                self.strides.sin() * 0.43
            } else {
                0.0
            },
            scale: 1.04,
            activity: self.phase.label(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_hunt_waits_for_spring_then_finishes_once_without_routines() {
        let mut h = Hunt::default();
        assert!(h.order_trip());
        assert!(!h.order_trip());
        h.advance(200., false, false, |_| false);
        assert_eq!(h.phase, Phase::AtHome);
        assert!(h.trip_queued());
        let serialized = serde_json::to_string(&h).unwrap();
        let mut h: Hunt = serde_json::from_str(&serialized).unwrap();
        h.advance(0.125, false, true, |_| false);
        assert_eq!(h.phase, Phase::Outbound);
        assert!(!h.trip_queued());
        h.advance(200., false, false, |_| false);
        assert_eq!(h.catch, Catch::Pantry(1));
        assert_eq!(h.eat(1), 1);
        h.advance(200., false, true, |_| false);
        assert_eq!(h.attempts, 1);
        assert!(h.valid(1));
    }

    #[test]
    fn actual_outings_can_fail_and_do_not_create_other_cargo_or_duplicate_food() {
        let mut h = Hunt::default();
        for p in [HOME, SHELF].into_iter().chain(SITES) {
            assert!(crate::world::walkable(p), "{p}");
        }
        h.advance(60., false, true, |_| false);
        assert_eq!(h.position, HOME);
        let mut used = 0;
        let mut saw_travel = false;
        let mut exact_pantry = false;
        for _ in 0..3400 {
            h.advance(0.125, true, true, |_| false);
            assert!(h.valid(used), "{h:?}");
            saw_travel |= h.phase == Phase::Outbound && h.position.distance(HOME) > 8.0;
            if h.catch == Catch::Pantry(1) {
                exact_pantry = true;
                h.advance(0.125, false, true, |_| false);
            }
            used += h.eat(1);
            if used == 2 && h.phase == Phase::AtHome {
                break;
            }
        }
        assert!(saw_travel && exact_pantry);
        assert_eq!((h.attempts, h.caught, h.delivered, used), (3, 2, 2, 2));
    }

    #[test]
    fn holding_routines_does_not_cancel_a_real_delivery_and_pantry_limits_new_work() {
        let mut h = Hunt::default();
        for _ in 0..1200 {
            h.advance(0.125, true, true, |_| false);
            if h.catch == Catch::Carried(1) {
                break;
            }
        }
        assert_eq!(h.catch, Catch::Carried(1));
        h.advance(200., false, true, |_| false);
        assert_eq!(h.catch, Catch::Pantry(1));
        h.advance(200., true, true, |_| false);
        assert_eq!(h.attempts, 1);
        assert_eq!(h.eat(1), 1);
        assert_eq!(h.eat(1), 0);
        assert!(h.valid(1));
    }
}
