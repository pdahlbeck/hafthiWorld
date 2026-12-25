//! One small household flock, one young resident, and a physical egg ledger.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const CHILD: u32 = 4;
pub const HENS: usize = 2;
pub const SLOTS: usize = 7; // Two nests, four pantry slots, and one in transport.
pub const PANTRY_LIMIT: usize = 4;
const LEG_SPEED: f32 = 1.08;
const HANDLING: f64 = 0.65;
pub(crate) const REST: Vec2 = Vec2::new(1.95, 3.65);
pub(crate) const FEED_SPOT: Vec2 = Vec2::new(4.96, 2.45);
const FEED_REACH: Vec2 = Vec2::new(4.96, 2.91);
const TURN: Vec2 = Vec2::new(4.62, 3.42);
pub const NESTS: [Vec2; HENS] = [Vec2::new(5.09, 1.12), Vec2::new(5.69, 1.13)];
fn is_false(value: &bool) -> bool {
    !*value
}
fn reach(nest: usize) -> Vec2 {
    NESTS[nest] + Vec2::Y * 0.52
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Egg {
    #[default]
    Unlaid,
    Nest(usize),
    Carried,
    Pantry,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Chore {
    #[default]
    Rest,
    ToYard,
    ToNest,
    Pick,
    BackToYard,
    ToPantry,
    PutAway,
    ToFeedYard,
    ToFeedSpot,
    ScatterFeed,
    FromFeedSpot,
    FromFeedYard,
}
impl Chore {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rest => "By the pantry",
            Self::ToYard | Self::ToNest => "Walking to the hens",
            Self::Pick => "Picking up an egg",
            Self::BackToYard | Self::ToPantry => "Carrying an egg home",
            Self::PutAway => "Putting an egg in the pantry",
            Self::ToFeedYard | Self::ToFeedSpot => "Taking a handful to the hens",
            Self::ScatterFeed => "Scattering feed for the hens",
            Self::FromFeedSpot | Self::FromFeedYard => "Returning from the hens",
        }
    }
    pub fn walking(self) -> bool {
        matches!(
            self,
            Self::ToYard
                | Self::ToNest
                | Self::BackToYard
                | Self::ToPantry
                | Self::ToFeedYard
                | Self::ToFeedSpot
                | Self::FromFeedSpot
                | Self::FromFeedYard
        )
    }
    fn has_cargo(self) -> bool {
        matches!(self, Self::BackToYard | Self::ToPantry | Self::PutAway)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChildChore {
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    pub facing: f32,
    pub phase: Chore,
    pub egg: Option<usize>,
    pub nest: Option<usize>,
    handling: f64,
}
impl Default for ChildChore {
    fn default() -> Self {
        Self {
            position: REST,
            facing: std::f32::consts::FRAC_PI_2,
            phase: Chore::Rest,
            egg: None,
            nest: None,
            handling: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Poultry {
    pub eggs: [Egg; SLOTS],
    pub child: ChildChore,
    pub delivered: u64,
    pub laid: u64,
    hen_seconds: [f64; HENS],
    #[serde(default, skip_serializing_if = "is_false")]
    collect_ordered: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    feed_ordered: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub feed_at_spot: bool,
}
impl Default for Poultry {
    fn default() -> Self {
        Self {
            eggs: [Egg::Unlaid; SLOTS],
            child: ChildChore::default(),
            delivered: 0,
            laid: 0,
            hen_seconds: [0., 0.],
            collect_ordered: false,
            feed_ordered: false,
            feed_at_spot: false,
        }
    }
}

pub struct HenPose {
    pub position: Vec2,
    pub yaw: f32,
    pub peck: f32,
    pub gait: f32,
    pub settling: f32,
}

/// The hens feed at different times and take distinct paths around the yard.
const LOOP: [f64; HENS] = [39., 53.];
const LAY: [f64; HENS] = [23., 38.];
impl Poultry {
    pub fn order_collect(&mut self) -> bool {
        !std::mem::replace(&mut self.collect_ordered, true)
    }

    pub fn order_feed(&mut self) -> bool {
        if self.feed_at_spot
            || matches!(
                self.child.phase,
                Chore::ToFeedYard | Chore::ToFeedSpot | Chore::ScatterFeed
            )
        {
            return false;
        }
        !std::mem::replace(&mut self.feed_ordered, true)
    }

    pub fn pantry(&self) -> usize {
        self.eggs.iter().filter(|&&e| e == Egg::Pantry).count()
    }
    pub fn hen_pose(&self, i: usize) -> HenPose {
        let t = self.hen_seconds[i] as f32;
        let nest = NESTS[i];
        let (a, b) = if i == 0 {
            (Vec2::new(4.72, 0.28), FEED_SPOT)
        } else {
            (Vec2::new(6.77, 0.2), Vec2::new(6.55, 2.56))
        };
        let m = a.lerp(b, 0.54)
            + if i == 0 {
                Vec2::new(0.35, -0.07)
            } else {
                Vec2::new(0.5, 0.1)
            };
        let lay = LAY[i] as f32;
        let edge = |from: Vec2, to: Vec2, progress: f32| {
            let d = to - from;
            (
                from.lerp(to, progress.clamp(0., 1.)),
                d.x.atan2(d.y),
                t * 10.,
            )
        };
        let front = (m - nest).x.atan2((m - nest).y);
        let (position, yaw, gait, peck, settling) = if t < 5. {
            let (p, y, g) = edge(a, b, t / 5.);
            (p, y, g, 0., 0.)
        } else if t < lay - 7. {
            (
                b,
                (m - b).x.atan2((m - b).y),
                0.,
                (t * 6.2 + i as f32).sin().max(0.).powi(3),
                0.,
            )
        } else if t < lay - 1. {
            let (p, y, g) = edge(b, nest, (t - lay + 7.) / 6.);
            (p, y, g, 0., 0.)
        } else if t < lay + 2. {
            (nest, front, 0., 0., 1.)
        } else if t < lay + 6. {
            let (p, y, g) = edge(nest, m, (t - lay - 2.) / 4.);
            (p, y, g, 0., 0.)
        } else if t < LOOP[i] as f32 - 6. {
            (
                m,
                (a - m).x.atan2((a - m).y),
                0.,
                (t * 5.7).sin().max(0.).powi(3),
                0.,
            )
        } else {
            let (p, y, g) = edge(m, a, (t - LOOP[i] as f32 + 6.) / 6.);
            (p, y, g, 0., 0.)
        };
        HenPose {
            position,
            yaw,
            peck,
            gait,
            settling,
        }
    }

    /// The fixed world tick advances hens and the child, never the renderer.
    pub fn advance(&mut self, seconds: f64, allow_new_chores: bool) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        // Keep the same event order if given a debugger/test interval longer than a game tick.
        let mut left = seconds;
        while left > 0.0 {
            let dt = left.min(0.125);
            left -= dt;
            for i in 0..HENS {
                let t = self.hen_seconds[i];
                let end = t + dt;
                if i == 0 && self.feed_at_spot && t < 11. && end >= 11. {
                    // This is the existing pecking window on the first hen's route.
                    self.feed_at_spot = false;
                }
                if t < LAY[i]
                    && end >= LAY[i]
                    && !self.eggs.contains(&Egg::Nest(i))
                    && let Some(slot) = self.eggs.iter_mut().find(|egg| **egg == Egg::Unlaid)
                {
                    *slot = Egg::Nest(i);
                    self.laid = self.laid.saturating_add(1);
                }
                self.hen_seconds[i] = end % LOOP[i];
            }
            self.advance_child(dt, allow_new_chores);
        }
    }

    fn advance_child(&mut self, mut seconds: f64, allow_new: bool) {
        while seconds > 0.0 {
            match self.child.phase {
                Chore::Rest => {
                    if self.feed_ordered && !self.feed_at_spot {
                        self.feed_ordered = false;
                        self.child.phase = Chore::ToFeedYard;
                        continue;
                    }
                    if !(allow_new || self.collect_ordered) || self.pantry() >= PANTRY_LIMIT {
                        break;
                    }
                    let Some((index, Egg::Nest(nest))) = self
                        .eggs
                        .iter()
                        .copied()
                        .enumerate()
                        .find(|(_, egg)| matches!(egg, Egg::Nest(_)))
                    else {
                        break;
                    };
                    self.collect_ordered = false;
                    self.child.egg = Some(index);
                    self.child.nest = Some(nest);
                    self.child.phase = Chore::ToYard;
                }
                Chore::ToYard
                | Chore::ToNest
                | Chore::BackToYard
                | Chore::ToPantry
                | Chore::ToFeedYard
                | Chore::ToFeedSpot
                | Chore::FromFeedSpot
                | Chore::FromFeedYard => {
                    let child = &mut self.child;
                    let goal = match child.phase {
                        Chore::ToYard
                        | Chore::BackToYard
                        | Chore::ToFeedYard
                        | Chore::FromFeedSpot => TURN,
                        Chore::ToFeedSpot => FEED_REACH,
                        Chore::ToNest => reach(child.nest.expect("nest assignment")),
                        _ => REST,
                    };
                    let delta = goal - child.position;
                    if delta.length_squared() > 0.000001 {
                        child.facing = delta.x.atan2(delta.y);
                    }
                    let duration = f64::from(delta.length() / LEG_SPEED);
                    if duration > seconds {
                        child.position += delta.normalize_or_zero() * (LEG_SPEED * seconds as f32);
                        break;
                    }
                    child.position = goal;
                    seconds -= duration;
                    child.phase = match child.phase {
                        Chore::ToYard => Chore::ToNest,
                        Chore::ToNest => Chore::Pick,
                        Chore::BackToYard => Chore::ToPantry,
                        Chore::ToFeedYard => Chore::ToFeedSpot,
                        Chore::ToFeedSpot => {
                            let d = FEED_SPOT - FEED_REACH;
                            child.facing = d.x.atan2(d.y);
                            Chore::ScatterFeed
                        }
                        Chore::FromFeedSpot => Chore::FromFeedYard,
                        Chore::FromFeedYard => Chore::Rest,
                        _ => {
                            let d = crate::household::PANTRY - REST;
                            child.facing = d.x.atan2(d.y);
                            Chore::PutAway
                        }
                    };
                }
                Chore::Pick | Chore::PutAway | Chore::ScatterFeed => {
                    let child = &mut self.child;
                    let use_dt = seconds.min(HANDLING - child.handling);
                    child.handling += use_dt;
                    seconds -= use_dt;
                    if child.handling < HANDLING {
                        break;
                    }
                    child.handling = 0.;
                    if child.phase == Chore::ScatterFeed {
                        self.feed_at_spot = true;
                        child.phase = Chore::FromFeedSpot;
                        continue;
                    }
                    let index = child.egg.expect("assigned egg");
                    if child.phase == Chore::Pick {
                        debug_assert_eq!(self.eggs[index], Egg::Nest(child.nest.unwrap()));
                        self.eggs[index] = Egg::Carried;
                        child.phase = Chore::BackToYard;
                    } else {
                        debug_assert_eq!(self.eggs[index], Egg::Carried);
                        self.eggs[index] = Egg::Pantry;
                        self.delivered = self.delivered.saturating_add(1);
                        child.phase = Chore::Rest;
                        child.egg = None;
                        child.nest = None;
                    }
                }
            }
        }
    }

    /// Consume real pantry eggs only, after grain and preserved fish.
    pub fn eat(&mut self, mut needed: u64) -> u64 {
        let before = needed;
        for egg in &mut self.eggs {
            if needed > 0 && *egg == Egg::Pantry {
                *egg = Egg::Unlaid;
                needed -= 1;
            }
        }
        before - needed
    }

    pub fn valid(&self, eaten: u64) -> bool {
        let child = &self.child;
        let in_transit = self.eggs.iter().filter(|&&e| e == Egg::Carried).count();
        let in_nests = self
            .eggs
            .iter()
            .filter(|e| matches!(e, Egg::Nest(_)))
            .count();
        let owner = match (child.phase, child.egg, child.nest) {
            (Chore::Rest, None, None) => child.position == REST,
            (
                Chore::ToFeedYard
                | Chore::ToFeedSpot
                | Chore::ScatterFeed
                | Chore::FromFeedSpot
                | Chore::FromFeedYard,
                None,
                None,
            ) => true,
            (phase, Some(index), Some(nest)) if phase != Chore::Rest && nest < HENS => {
                self.eggs.get(index)
                    == Some(&if phase.has_cargo() {
                        Egg::Carried
                    } else {
                        Egg::Nest(nest)
                    })
            }
            _ => false,
        };
        owner
            && in_transit == usize::from(child.phase.has_cargo())
            && child.position.is_finite()
            && crate::world::walkable(child.position)
            && child.facing.is_finite()
            && (0.0..HANDLING).contains(&child.handling)
            && self
                .hen_seconds
                .iter()
                .zip(LOOP)
                .all(|(&t, loop_time)| (0.0..loop_time).contains(&t))
            && (0..HENS).all(|i| self.eggs.iter().filter(|&&e| e == Egg::Nest(i)).count() <= 1)
            && self
                .eggs
                .iter()
                .all(|e| !matches!(e, Egg::Nest(i) if *i >= HENS))
            && self.pantry() + usize::from(child.egg.is_some()) <= PANTRY_LIMIT
            && self.delivered == eaten.saturating_add(self.pantry() as u64)
            && self.laid
                == self
                    .delivered
                    .saturating_add((in_nests + in_transit) as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{household::Household, simulation::Settlement};

    #[test]
    fn explicit_child_chores_finish_without_routines_and_survive_a_save() {
        let mut p = Poultry::default();
        assert!(p.order_collect());
        assert!(!p.order_collect());
        assert!(p.order_feed());
        let mut saw_feed = false;
        let mut saw_scatter = false;
        let mut saw_pick = false;
        for i in 0..800 {
            p.advance(0.125, false);
            assert!(p.valid(0), "{:?} {:?}", p.child.position, p.child.phase);
            saw_feed |= p.feed_at_spot;
            saw_scatter |= p.child.phase == Chore::ScatterFeed;
            saw_pick |= p.child.phase == Chore::Pick;
            if i % 19 == 0 {
                let snapshot = serde_json::to_string(&p).unwrap();
                p = serde_json::from_str(&snapshot).unwrap();
                assert_eq!(serde_json::to_string(&p).unwrap(), snapshot);
            }
        }
        assert!(saw_feed && saw_scatter && saw_pick);
        assert!(!p.feed_at_spot && p.child.phase == Chore::Rest);
        assert_eq!(p.pantry(), 1);
    }

    #[test]
    fn hens_walk_peck_and_lay_before_a_child_can_pick_up_the_egg() {
        let mut p = Poultry::default();
        let start = p.hen_pose(0).position;
        p.advance(3., false);
        assert!(p.hen_pose(0).position.distance(start) > 0.6);
        for _ in 0..80 {
            p.advance(0.125, false);
            if p.hen_pose(0).peck > 0.7 {
                break;
            }
        }
        assert!(p.hen_pose(0).peck > 0.7);
        p.advance(24., false);
        assert!(p.eggs.contains(&Egg::Nest(0)));
        assert_eq!(p.pantry(), 0);
        assert_eq!(p.child.phase, Chore::Rest);
        p.advance(0.125, true);
        let id = p.child.egg.unwrap();
        assert_eq!(p.eggs[id], Egg::Nest(0));
        for _ in 0..800 {
            p.advance(0.05, true);
            assert!(crate::world::walkable(p.child.position));
            if p.eggs[id] == Egg::Carried {
                break;
            }
        }
        assert_eq!(p.eggs[id], Egg::Carried);
        assert_eq!(p.pantry(), 0);
        p.advance(15., false);
        assert_eq!(p.eggs[id], Egg::Pantry);
        assert_eq!(p.delivered, 1);
        assert_eq!(p.child.phase, Chore::Rest);
        assert!(p.valid(0));
    }

    #[test]
    fn full_pantry_blocks_new_collection_and_eggs_are_real_food() {
        let mut p = Poultry::default();
        p.advance(240., true);
        assert_eq!(p.pantry(), PANTRY_LIMIT);
        assert_eq!(p.delivered, PANTRY_LIMIT as u64);
        assert_eq!(p.child.phase, Chore::Rest);
        assert!(p.valid(0));
        let mut home = Household::default();
        home.advance_food_with_yard(
            crate::household::RATION_SECONDS,
            &mut [],
            &mut [],
            Some(&mut p),
            None,
            None,
        );
        assert_eq!(home.food_used, 1);
        assert_eq!(home.eggs_used, 1);
        assert_eq!(p.pantry(), PANTRY_LIMIT - 1);
        p.advance(30., true);
        assert_eq!(p.pantry(), PANTRY_LIMIT);
        assert!(p.valid(home.eggs_used));
    }

    #[test]
    fn fresh_game_has_a_named_child_but_old_state_has_no_extra_worker_or_member() {
        let mut s = Settlement::default();
        assert!(s.poultry.is_none() && s.people.get(CHILD).is_none());
        s.establish_poultry();
        s.establish_poultry();
        assert_eq!(s.chore_residents().count(), 1);
        let child = s.people.get(CHILD).unwrap();
        assert_eq!(child.parent, Some(1));
        assert_eq!(child.age(1), 8);
        assert!(s.people.valid_for(1, [1, CHILD].into_iter()));
        assert!(Settlement::playable().poultry.is_some());
        let mut old = Settlement::default();
        old.calendar.year = 30;
        old.establish_poultry();
        assert_eq!(old.people.get(CHILD).unwrap().age(30), 8);
    }
}
