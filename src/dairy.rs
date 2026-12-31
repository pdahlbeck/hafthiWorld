//! A small grazing herd and one persistent, physical milk delivery at a time.
use crate::grazing::{Patch, sample};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const MILKER: u32 = 5;
pub const COWS: usize = 2;
pub const SLOTS: usize = 3;
pub const CAPACITY: usize = 2;

pub const THRESHOLD_X: f32 = 2.0;
pub(crate) const START: Vec2 = Vec2::new(THRESHOLD_X, 1.92);
const ROUTE: [Vec2; 5] = [
    Vec2::new(THRESHOLD_X, 3.40),
    Vec2::new(4.65, 3.40),
    Vec2::new(4.65, -1.65),
    Vec2::new(9.20, -1.65),
    Vec2::new(9.20, -5.85),
];
pub const SHELF: Vec2 = Vec2::new(0.78, 3.73);
const PANTRY_STOP: Vec2 = Vec2::new(1.38, 3.55);
const COW_CENTRES: [Vec2; COWS] = [Vec2::new(7.10, -6.94), Vec2::new(9.23, -8.13)];
const PERIOD: [f64; COWS] = [24.0, 29.0];
const PATCHES: [[Patch; 4]; COWS] = [
    [
        Patch::new(7.05, -6.94, 3.8),
        Patch::new(7.95, -6.56, 9.0),
        Patch::new(7.73, -7.63, 10.1),
        Patch::new(6.52, -7.54, 6.7),
    ],
    [
        // Leave room for the milker between either flank and the wall at x=11.
        Patch::new(9.07, -8.13, 5.7),
        Patch::new(9.55, -6.87, 10.4),
        Patch::new(9.92, -8.37, 8.2),
        Patch::new(9.33, -9.19, 7.3),
    ],
];

fn is_false(value: &bool) -> bool {
    !*value
}
const REFILL: [f64; COWS] = [65.0, 79.0];
const SPEED: f32 = 1.17;
const MILK_TIME: f64 = 3.5;
const SET_DOWN: f64 = 0.75;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Milk {
    #[default]
    Empty,
    Carried(usize), // The cow that filled this vessel.
    Pantry(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Chore {
    #[default]
    Inside,
    Outbound,
    Closing,
    Milking,
    Back,
    ToShelf,
    Deposit,
    Entering,
}
impl Chore {
    pub fn label(self) -> &'static str {
        match self {
            Self::Inside => "Inside the longhouse",
            Self::Outbound | Self::Closing => "Walking to the cows",
            Self::Milking => "Milking a cow",
            Self::Back | Self::ToShelf => "Carrying milk home",
            Self::Deposit => "Putting milk on the pantry shelf",
            Self::Entering => "Going back inside",
        }
    }

    pub fn walking(self) -> bool {
        matches!(
            self,
            Self::Outbound | Self::Closing | Self::Back | Self::ToShelf | Self::Entering
        )
    }
    fn has_cargo(self) -> bool {
        matches!(self, Self::Back | Self::ToShelf | Self::Deposit)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Milker {
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    pub facing: f32,
    pub phase: Chore,
    pub cow: Option<usize>,
    pub slot: Option<usize>,
    step: usize,
    handling: f64,
}
impl Default for Milker {
    fn default() -> Self {
        Self {
            position: START,
            facing: 0.,
            phase: Chore::Inside,
            cow: None,
            slot: None,
            step: 0,
            handling: 0.,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dairy {
    pub milker: Milker,
    pub milk: [Milk; SLOTS],
    pub produced: u64,
    pub delivered: u64,
    grazing: [f64; COWS],
    // Legacy cows keep their exact position while a saved milking approach
    // is in progress. Switch to the wider pasture only after that job leg.
    #[serde(default, skip_serializing_if = "is_false")]
    patch_grazing: bool,
    until_ready: [f64; COWS],
    #[serde(default, skip_serializing_if = "is_false")]
    manual_trip: bool,
}
impl Default for Dairy {
    fn default() -> Self {
        Self {
            milker: default(),
            milk: [Milk::Empty; SLOTS],
            produced: 0,
            delivered: 0,
            grazing: [3., 13.],
            patch_grazing: true,
            until_ready: [9., 25.],
            manual_trip: false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct CowPose {
    pub position: Vec2,
    pub yaw: f32,
    pub step: f32,
    pub lower_head: f32,
}

// Both founding and local dairies feed the same household ration clock.
pub(crate) trait MilkPantry {
    fn pantry(&self) -> usize;
    fn eat(&mut self, limit: u64) -> u64;
}
impl MilkPantry for Dairy {
    fn pantry(&self) -> usize {
        Dairy::pantry(self)
    }
    fn eat(&mut self, limit: u64) -> u64 {
        Dairy::eat(self, limit)
    }
}

impl Dairy {
    pub fn order_trip(&mut self) -> bool {
        !std::mem::replace(&mut self.manual_trip, true)
    }

    pub(crate) fn cancel_queued_trip(&mut self) {
        self.manual_trip = false;
    }

    pub fn trip_queued(&self) -> bool {
        self.manual_trip
    }

    pub fn pantry(&self) -> usize {
        self.milk
            .iter()
            .filter(|m| matches!(m, Milk::Pantry(_)))
            .count()
    }

    pub fn cow(&self, id: usize) -> CowPose {
        let waiting = self.waiting_for_milker(id);
        if self.patch_grazing {
            let pose = sample(&PATCHES[id], 0.40, self.grazing[id]);
            return CowPose {
                position: pose.position,
                yaw: pose.yaw,
                step: if waiting { 0.0 } else { pose.step },
                lower_head: if waiting { 0.0 } else { pose.head_down },
            };
        }
        let t = self.grazing[id] as f32;
        let angle = std::f32::consts::TAU * t / PERIOD[id] as f32;
        let position = COW_CENTRES[id] + Vec2::new(0.56 * angle.cos(), 0.35 * angle.sin());
        let tangent = Vec2::new(-0.56 * angle.sin(), 0.35 * angle.cos());
        CowPose {
            position,
            yaw: tangent.x.atan2(tangent.y),
            step: if waiting { 0. } else { (t * 3.0).sin() * 0.13 },
            lower_head: if waiting {
                0.0
            } else {
                0.25 + 0.75 * (t * 0.71).sin().max(0.)
            },
        }
    }

    fn waiting_for_milker(&self, id: usize) -> bool {
        self.milker.cow == Some(id) && matches!(self.milker.phase, Chore::Closing | Chore::Milking)
    }

    fn approach(&self, id: usize) -> Vec2 {
        let cow = self.cow(id);
        let side = Vec2::new(cow.yaw.cos(), -cow.yaw.sin());
        // The cow stands still during approach and milking. Pick the side
        // reachable from the common gateway rather than walking through her.
        let (a, b) = (cow.position + side * 0.70, cow.position - side * 0.70);
        if a.distance_squared(ROUTE[4]) < b.distance_squared(ROUTE[4]) {
            a
        } else {
            b
        }
    }

    pub fn advance(&mut self, seconds: f64, allow_new: bool) {
        self.advance_with_lock(seconds, allow_new, false);
    }
    pub(crate) fn advance_with_lock(&mut self, seconds: f64, allow_new: bool, actor_away: bool) {
        if !seconds.is_finite() || seconds <= 0. {
            return;
        }
        let mut left = seconds;
        while left > 0.0 {
            let dt = left.min(0.125);
            left -= dt;
            if !self.patch_grazing && !(0..COWS).any(|i| self.waiting_for_milker(i)) {
                self.patch_grazing = true;
            }
            for i in 0..COWS {
                self.until_ready[i] = (self.until_ready[i] - dt).max(0.0);
                if !self.waiting_for_milker(i) {
                    self.grazing[i] += dt;
                    if !self.patch_grazing {
                        self.grazing[i] %= PERIOD[i];
                    }
                }
            }
            if !actor_away {
                self.advance_milker(dt, allow_new);
            }
        }
    }

    fn advance_milker(&mut self, mut seconds: f64, allow_new: bool) {
        while seconds > 0.0 {
            let phase = self.milker.phase;
            match phase {
                Chore::Inside => {
                    if !(allow_new || self.manual_trip) || self.pantry() >= CAPACITY {
                        break;
                    }
                    // First ready cow in stable ID order; both replenish independently.
                    let Some(cow) = self.until_ready.iter().position(|&t| t == 0.) else {
                        break;
                    };
                    let Some(slot) = self.milk.iter().position(|v| *v == Milk::Empty) else {
                        break;
                    };
                    self.manual_trip = false;
                    self.milker.cow = Some(cow);
                    self.milker.slot = Some(slot);
                    self.milker.phase = Chore::Outbound;
                }
                Chore::Outbound
                | Chore::Closing
                | Chore::Back
                | Chore::ToShelf
                | Chore::Entering => {
                    let goal = match phase {
                        Chore::Outbound | Chore::Back => ROUTE[self.milker.step],
                        Chore::Closing => self.approach(self.milker.cow.expect("cow reserved")),
                        Chore::ToShelf => PANTRY_STOP,
                        _ if self.milker.step == 0 => ROUTE[0],
                        _ => START,
                    };
                    let m = &mut self.milker;
                    let delta = goal - m.position;
                    if delta.length_squared() > 0.000001 {
                        m.facing = delta.x.atan2(delta.y);
                    }
                    let needed = f64::from(delta.length() / SPEED);
                    if needed > seconds {
                        m.position += delta.normalize_or_zero() * (SPEED * seconds as f32);
                        break;
                    }
                    m.position = goal;
                    seconds -= needed;
                    match phase {
                        Chore::Outbound if m.step + 1 < ROUTE.len() => m.step += 1,
                        Chore::Outbound => {
                            m.phase = Chore::Closing;
                            m.step = 0;
                        }
                        Chore::Closing => {
                            let d = self.cow(self.milker.cow.unwrap()).position - goal;
                            self.milker.facing = d.x.atan2(d.y);
                            self.milker.phase = Chore::Milking;
                        }
                        Chore::Back if m.step > 0 => m.step -= 1,
                        Chore::Back => m.phase = Chore::ToShelf,
                        Chore::ToShelf => {
                            let d = SHELF - goal;
                            m.facing = d.x.atan2(d.y);
                            m.phase = Chore::Deposit;
                        }
                        Chore::Entering if m.step == 0 => m.step = 1,
                        _ => self.milker = Milker::default(),
                    }
                }
                Chore::Milking | Chore::Deposit => {
                    let duration = if phase == Chore::Milking {
                        MILK_TIME
                    } else {
                        SET_DOWN
                    };
                    let m = &mut self.milker;
                    let used = seconds.min(duration - m.handling);
                    seconds -= used;
                    m.handling += used;
                    if m.handling < duration {
                        break;
                    }
                    m.handling = 0.;
                    let slot = m.slot.expect("vessel reserved");
                    let cow = m.cow.expect("cow reserved");
                    if phase == Chore::Milking {
                        self.milk[slot] = Milk::Carried(cow);
                        self.produced = self.produced.saturating_add(1);
                        self.until_ready[cow] = REFILL[cow];
                        m.step = ROUTE.len() - 1;
                        m.phase = Chore::Back;
                    } else {
                        self.milk[slot] = Milk::Pantry(cow);
                        self.delivered = self.delivered.saturating_add(1);
                        m.slot = None;
                        m.cow = None;
                        m.phase = Chore::Entering;
                    }
                }
            }
        }
    }

    pub fn eat(&mut self, limit: u64) -> u64 {
        let mut fed = 0;
        for slot in &mut self.milk {
            if fed < limit && matches!(slot, Milk::Pantry(_)) {
                *slot = Milk::Empty;
                fed += 1;
            }
        }
        fed
    }

    pub fn valid(&self, used: u64) -> bool {
        let m = &self.milker;
        let in_transit = self
            .milk
            .iter()
            .filter(|m| matches!(m, Milk::Carried(_)))
            .count();
        let assignment = match (m.phase, m.cow, m.slot) {
            (Chore::Inside, None, None) => m.position == START,
            (Chore::Entering, None, None) => true,
            (phase, Some(cow), Some(slot))
                if !matches!(phase, Chore::Inside | Chore::Entering) && cow < COWS =>
            {
                self.milk.get(slot)
                    == Some(&if phase.has_cargo() {
                        Milk::Carried(cow)
                    } else {
                        Milk::Empty
                    })
            }
            _ => false,
        };
        let good_step = match m.phase {
            Chore::Outbound | Chore::Back => m.step < ROUTE.len(),
            Chore::Entering => m.step < 2,
            _ => m.step == 0,
        };
        let duration = match m.phase {
            Chore::Milking => MILK_TIME,
            Chore::Deposit => SET_DOWN,
            _ => 0.,
        };
        let door_lane = (m.position.x - THRESHOLD_X).abs() < 0.01
            && (START.y..=ROUTE[0].y).contains(&m.position.y);
        assignment
            && good_step
            && m.position.is_finite()
            && m.facing.is_finite()
            && (door_lane || crate::world::walkable(m.position))
            && m.handling.is_finite()
            && m.handling >= 0.0
            && m.handling <= duration
            && self
                .grazing
                .iter()
                .zip(PERIOD)
                .all(|(&t, period)| t.is_finite() && t >= 0.0 && (self.patch_grazing || t < period))
            && self
                .until_ready
                .iter()
                .zip(REFILL)
                .all(|(&t, max)| (0.0..=max).contains(&t))
            && self.milk.iter().all(|m| match m {
                Milk::Carried(i) | Milk::Pantry(i) => *i < COWS,
                _ => true,
            })
            && in_transit == usize::from(m.phase.has_cargo())
            && self.pantry() + usize::from(m.slot.is_some()) <= CAPACITY
            && self.delivered == used.saturating_add(self.pantry() as u64)
            && self.produced == self.delivered.saturating_add(in_transit as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{household::Household, simulation::Settlement};

    #[test]
    fn one_manual_milking_uses_the_existing_bucket_with_routines_off() {
        let mut d = Dairy::default();
        assert!(d.order_trip());
        assert!(!d.order_trip());
        let serialized = serde_json::to_string(&d).unwrap();
        let mut d: Dairy = serde_json::from_str(&serialized).unwrap();
        d.advance(8., false);
        assert!(d.trip_queued());
        d.advance(150., false);
        assert_eq!((d.produced, d.delivered, d.pantry()), (1, 1, 1));
        assert_eq!(d.milker.phase, Chore::Inside);
        assert!(!d.trip_queued() && d.valid(0));
    }

    #[test]
    fn milk_is_work_not_passive_food_and_finishes_after_routine_is_disabled() {
        let mut d = Dairy::default();
        let initial = d.cow(0).position;
        d.advance(6., false);
        assert!(d.cow(0).position.distance(initial) > 0.3);
        d.advance(1.0, false);
        assert!(d.cow(0).lower_head > 0.);
        d.advance(14., false);
        assert_eq!(d.milker.phase, Chore::Inside);
        assert_eq!(d.produced, 0);
        let mut outside = false;
        let mut milking = false;
        for _ in 0..1100 {
            d.advance(0.0625, true);
            assert!(d.valid(0), "{:?} at {}", d.milker, d.milker.position);
            outside |= d.milker.phase == Chore::Outbound && d.milker.position.y > 2.85;
            milking |= d.milker.phase == Chore::Milking;
            if d.produced > 0 {
                break;
            }
            assert_eq!(d.pantry(), 0);
        }
        let cow = d.milker.cow.expect("the first milk must come from a cow");
        let slot = d.milker.slot.unwrap();
        assert!(outside && milking);
        assert_eq!(d.milk[slot], Milk::Carried(cow));
        assert_eq!(d.pantry(), 0);
        for _ in 0..1024 {
            d.advance(0.0625, false);
            assert!(d.valid(0), "{:?}", d.milker);
        }
        assert_eq!(d.milk[slot], Milk::Pantry(cow));
        assert_eq!(d.delivered, 1);
        assert_eq!(d.milker.phase, Chore::Inside);
    }

    #[test]
    fn cow_routes_include_still_grazing_and_walkable_milking_approaches() {
        let mut d = Dairy::default();
        for cow in 0..COWS {
            let mut near = Vec2::splat(f32::INFINITY);
            let mut far = Vec2::splat(f32::NEG_INFINITY);
            let mut at_rest = false;
            for step in 0..1200 {
                d.grazing[cow] = f64::from(step) / 20.0;
                let pose = d.cow(cow);
                near = near.min(pose.position);
                far = far.max(pose.position);
                assert!(
                    crate::world::walkable(pose.position),
                    "cow {cow} at {}",
                    pose.position
                );
                let approach = d.approach(cow);
                for i in 0..=24 {
                    let p = ROUTE[4].lerp(approach, i as f32 / 24.0);
                    assert!(
                        crate::world::walkable(p),
                        "access to cow {cow} blocked at {p}, toward {approach}"
                    );
                }
                if pose.lower_head > 0.6 {
                    at_rest = true;
                    assert_eq!(pose.step, 0.0);
                }
            }
            assert!(at_rest && (far - near).max_element() > 1.15);
        }
    }

    #[test]
    fn held_cow_stays_at_the_legacy_position_until_old_milking_finishes() {
        let mut original = Dairy {
            patch_grazing: false,
            ..Dairy::default()
        };
        while original.milker.phase != Chore::Milking {
            original.advance(0.125, true);
            original.patch_grazing = false;
            for (clock, period) in original.grazing.iter_mut().zip(PERIOD) {
                *clock %= period;
            }
        }
        let cow = original.milker.cow.unwrap();
        let held = original.cow(cow);
        let before = serde_json::to_string(&original).unwrap();
        assert!(!before.contains("patch_grazing"));
        let mut restored: Dairy = serde_json::from_str(&before).unwrap();
        assert_eq!(serde_json::to_string(&restored).unwrap(), before);
        restored.advance(0.5, false);
        assert!(restored.valid(0));
        assert_eq!(restored.cow(cow).position, held.position);
        assert_eq!(restored.cow(cow).yaw, held.yaw);
        assert_eq!(restored.cow(cow).step, 0.0);
        restored.advance(60.0, false);
        assert!(restored.patch_grazing && restored.valid(0));
        assert_eq!(restored.delivered, 1);
    }

    #[test]
    fn pantry_limit_and_household_use_count_actual_buckets() {
        let mut d = Dairy::default();
        d.advance(240., true);
        assert_eq!(d.pantry(), CAPACITY);
        assert_eq!(d.delivered, CAPACITY as u64);
        assert!(d.milk.contains(&Milk::Pantry(0)) && d.milk.contains(&Milk::Pantry(1)));
        assert!(d.valid(0));
        let mut household = Household::default();
        household.advance_food_with_yard(
            crate::household::RATION_SECONDS,
            &mut [],
            &mut [],
            None,
            Some(&mut d),
            None,
        );
        assert_eq!(household.food_used, 1);
        assert_eq!(household.milk_used, 1);
        assert_eq!(d.pantry(), CAPACITY - 1);
        d.advance(90., true);
        assert_eq!(d.pantry(), CAPACITY);
        assert!(d.valid(household.milk_used));
    }

    #[test]
    fn opting_in_does_not_replace_a_poultry_resident_or_add_an_adult_worker() {
        let mut s = Settlement::default();
        s.calendar.year = 38;
        s.establish_poultry();
        let h = s.people.get(crate::poultry::CHILD).unwrap().clone();
        s.establish_yard();
        s.establish_yard();
        assert_eq!(*s.people.get(crate::poultry::CHILD).unwrap(), h);
        assert_eq!(s.people.get(MILKER).unwrap().age(38), 33);
        assert_eq!(
            s.chore_residents().collect::<Vec<_>>(),
            [crate::poultry::CHILD, MILKER]
        );
        assert!(
            s.people
                .valid_for(38, [1, crate::poultry::CHILD, MILKER].into_iter())
        );
    }
}
