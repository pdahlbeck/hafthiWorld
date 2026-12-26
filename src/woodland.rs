//! Standing woodland order, sparse regrowth state, and deterministic foot routes.
use crate::{
    forestry::GROW_SECONDS,
    landscape::{TREE_COUNT, tree},
    simulation::{STOCKPILE, TREE_POSITIONS},
    world::walkable,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

pub const FIRST_TREE: usize = TREE_POSITIONS.len();
pub const TIMBER_CAPACITY: usize = 18;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Off,
    Gather,
    Full,
    NoRoute,
}

impl Order {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Gather => "gathering",
            Self::Full => "no room for another tree",
            Self::NoRoute => "no reachable mature tree",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Woodland {
    pub order: Order,
    pub target: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_target: Option<usize>,
    /// Missing entries are full-grown. A new cut starts at zero.
    cuts: BTreeMap<usize, f64>,
    /// Spread one assignment across the woods even if its first trees regrow.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub worked: BTreeSet<usize>,
}

impl Woodland {
    pub fn is_default(&self) -> bool {
        self.order == Order::Off
            && self.target.is_none()
            && self.named_target.is_none()
            && self.cuts.is_empty()
            && self.worked.is_empty()
    }

    pub fn growth(&self, index: usize) -> Option<f32> {
        self.cuts
            .get(&index)
            .map(|elapsed| (*elapsed / GROW_SECONDS) as f32)
    }

    pub fn fell(&mut self, index: usize) {
        self.cuts.insert(index, 0.0);
        self.worked.insert(index);
    }

    pub fn advance(&mut self, seconds: f64) {
        self.cuts.retain(|_, elapsed| {
            *elapsed += seconds;
            *elapsed < GROW_SECONDS
        });
    }

    pub fn valid(&self) -> bool {
        self.target.is_none_or(|id| {
            let Some(index) = id.checked_sub(FIRST_TREE) else {
                return false;
            };
            index < TREE_COUNT
                && !self.cuts.contains_key(&index)
                && !self.worked.contains(&index)
                && matches!(self.order, Order::Gather | Order::Off)
        }) && self.named_target.is_none_or(|id| {
            id.checked_sub(FIRST_TREE)
                .is_some_and(|i| i < TREE_COUNT && !self.cuts.contains_key(&i))
                && self.target != Some(id)
        }) && self.worked.iter().all(|&index| index < TREE_COUNT)
            && self.cuts.iter().all(|(&index, &growth)| {
                index < TREE_COUNT && (0.0..GROW_SECONDS).contains(&growth)
            })
    }

    pub fn named_candidates(&self, start: Vec2) -> Vec<usize> {
        let mut ids: Vec<_> = (0..TREE_COUNT)
            .filter(|i| {
                !self.cuts.contains_key(i)
                    && self.target != Some(FIRST_TREE + i)
                    && self.named_target != Some(FIRST_TREE + i)
            })
            .collect();
        ids.sort_by(|&a, &b| {
            approach(a)
                .distance_squared(start)
                .total_cmp(&approach(b).distance_squared(start))
                .then_with(|| a.cmp(&b))
        });
        ids.into_iter().map(|i| i + FIRST_TREE).collect()
    }
    pub fn nearest(&self, start: Vec2) -> Option<(usize, Route)> {
        let mut candidates: Vec<_> = (0..TREE_COUNT)
            .filter(|i| {
                !self.cuts.contains_key(i)
                    && !self.worked.contains(i)
                    && self.named_target != Some(FIRST_TREE + i)
            })
            .map(|i| (i, tree(i as u32).0))
            .collect();
        candidates.sort_by(|(ai, a), (bi, b)| {
            a.distance_squared(STOCKPILE)
                .total_cmp(&b.distance_squared(STOCKPILE))
                .then_with(|| ai.cmp(bi))
        });
        candidates.into_iter().find_map(|(i, _)| {
            let goal = approach(i);
            Route::plan(start, goal).map(|route| (FIRST_TREE + i, route))
        })
    }
}

pub fn approach(index: usize) -> Vec2 {
    let p = tree(index as u32).0;
    p + (STOCKPILE - p).normalize_or_zero() * 0.85
}

/// Waypoints (in reverse order) are saved with the worker, not with the camera.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Route(Vec<[f32; 2]>);

impl Route {
    pub fn next(&self) -> Option<Vec2> {
        self.0.last().copied().map(Vec2::from_array)
    }

    pub fn arrive(&mut self) {
        self.0.pop();
    }

    pub fn valid(&self) -> bool {
        !self.0.is_empty()
            && self.0.len() <= 1500
            && self.0.iter().all(|&p| walkable(Vec2::from_array(p)))
    }

    pub fn plan(from: Vec2, to: Vec2) -> Option<Self> {
        Self::plan_avoiding(from, to, |_| false)
    }

    pub fn plan_avoiding(from: Vec2, to: Vec2, blocked: impl Fn(Vec2) -> bool) -> Option<Self> {
        let already_inside = crate::expansion::water::footprint(from);
        let open = |p| {
            walkable(p)
                && !blocked(p)
                && (!crate::expansion::water::footprint(p)
                    || (already_inside && p.distance(from) < 1.4))
        };
        if clear(from, to, &open) {
            return Some(Self(vec![to.to_array()]));
        }
        let start = bridge(from, &open)?;
        let end = bridge(to, &open)?;
        let mut queue = BinaryHeap::from([(0i32, start)]);
        let mut costs = HashMap::from([(start, (0i32, start))]);
        while let Some((score, key)) = queue.pop() {
            if key == end {
                let mut backward = vec![to.to_array()];
                let mut current = end;
                loop {
                    backward.push(point(current).to_array());
                    if current == start {
                        return Some(Self(backward));
                    }
                    current = costs[&current].1;
                }
            }
            let cost = costs[&key].0;
            if score != 0 && -score != cost + heuristic(key, end) {
                continue;
            }
            for (dx, dy) in [
                (-1, 0),
                (0, -1),
                (0, 1),
                (1, 0),
                (-1, -1),
                (-1, 1),
                (1, -1),
                (1, 1),
            ] {
                let next = (key.0 + dx, key.1 + dy);
                let next_cost = cost + if dx == 0 || dy == 0 { 10 } else { 14 };
                if costs.get(&next).is_some_and(|&(c, _)| c <= next_cost)
                    || !clear(point(key), point(next), &open)
                {
                    continue;
                }
                costs.insert(next, (next_cost, key));
                queue.push((-(next_cost + heuristic(next, end)), next));
            }
        }
        None
    }
}
type Cell = (i32, i32);
const GRID: f32 = 0.75;
fn point(c: Cell) -> Vec2 {
    Vec2::new(c.0 as f32 * GRID, c.1 as f32 * GRID)
}
fn heuristic(a: Cell, b: Cell) -> i32 {
    let (x, y) = ((a.0 - b.0).abs(), (a.1 - b.1).abs());
    10 * x.max(y) + 4 * x.min(y)
}
fn clear(a: Vec2, b: Vec2, open: &impl Fn(Vec2) -> bool) -> bool {
    let steps = (a.distance(b) / 0.10).ceil().max(1.0) as u32;
    (0..=steps).all(|i| open(a.lerp(b, i as f32 / steps as f32)))
}
fn bridge(p: Vec2, open: &impl Fn(Vec2) -> bool) -> Option<Cell> {
    let grid = (p / GRID).round().as_ivec2();
    let mut nearby: Vec<_> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |y| (grid.x + x, grid.y + y)))
        .collect();
    nearby.sort_by(|&a, &b| {
        point(a)
            .distance_squared(p)
            .total_cmp(&point(b).distance_squared(p))
    });
    nearby.into_iter().find(|&c| clear(p, point(c), open))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::{LogLocation, Settlement, TOTAL_LOGS, Task, Worker};

    #[test]
    fn named_and_original_reservations_cannot_claim_the_same_tree_or_space() {
        let mut s = Settlement::default();
        let tree = s.forestry.woodland.named_candidates(STOCKPILE)[0];
        s.forestry.woodland.named_target = Some(tree);
        assert!(s.forestry.woodland.valid());
        assert_eq!(s.timber_space(), TIMBER_CAPACITY - 2);
        s.toggle_woodland();
        let mut worker = Worker::default();
        worker.advance(0.25, &mut s);
        assert!(s.forestry.woodland.target.is_some());
        assert_ne!(s.forestry.woodland.target, Some(tree));
        assert_eq!(s.timber_space(), TIMBER_CAPACITY - 4);
        assert!(s.forestry.woodland.valid());
        let original = s.forestry.woodland.target.unwrap();
        assert!(
            !s.forestry
                .woodland
                .named_candidates(STOCKPILE)
                .contains(&original)
        );
        let first = s.fell_named_woodland(tree).unwrap();
        assert_eq!(&s.logs[first..], &[LogLocation::Ground; 2]);
        assert_eq!(s.timber_space(), TIMBER_CAPACITY - 4);
        assert!(s.fell_named_woodland(tree).is_none());
        assert!(s.forestry.woodland.valid());
    }

    #[test]
    fn one_order_harvests_the_nearest_visible_trees_and_fills_real_slots() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        let (first, _) = s.forestry.woodland.nearest(STOCKPILE).unwrap();
        assert!(s.toggle_woodland());
        for _ in 0..80000 {
            w.advance(0.0625, &mut s);
            assert!(s.stored() <= TIMBER_CAPACITY);
            if matches!(
                w.task,
                Task::ToTree | Task::Felling | Task::ToLog | Task::ToStockpile
            ) {
                assert!(walkable(w.position), "{:?} at {}", w.task, w.position);
            }
            if s.forestry.woodland.order != Order::Gather {
                break;
            }
        }
        assert_eq!(s.forestry.woodland.order, Order::Full);
        assert_eq!(s.stored(), TIMBER_CAPACITY);
        assert_eq!(s.forestry.origins[TOTAL_LOGS], first);
        let origins = &s.forestry.origins[TOTAL_LOGS..];
        assert_eq!(origins.len(), TIMBER_CAPACITY);
        assert!(
            origins
                .chunks_exact(2)
                .all(|o| o[0] == o[1] && o[0] >= FIRST_TREE)
        );
        assert_eq!(
            origins
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            9
        );
        assert_eq!(s.count(LogLocation::InTree), TOTAL_LOGS);
        assert!(s.forestry.valid(&s.logs, &s.trees));
    }

    #[test]
    fn stopping_cancels_the_reserved_cut_but_never_discards_cut_timber() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.toggle_woodland();
        w.advance(1.0, &mut s);
        assert_eq!(s.timber_space(), TIMBER_CAPACITY - 2);
        s.toggle_woodland();
        w.advance(30., &mut s);
        assert_eq!(s.logs.len(), TOTAL_LOGS);
        assert_eq!(s.timber_space(), TIMBER_CAPACITY);
        s.toggle_woodland();
        for _ in 0..1000 {
            w.advance(0.25, &mut s);
            if w.carrying.is_some() {
                break;
            }
        }
        assert!(w.carrying.is_some());
        assert_eq!(s.count(LogLocation::Ground), 1);
        s.toggle_woodland();
        w.advance(100., &mut s);
        assert_eq!(s.logs.len(), TOTAL_LOGS + 2);
        assert_eq!(s.stored(), 2);
        assert!(s.forestry.woodland.target.is_none());
    }

    #[test]
    fn shearing_replaces_woodland_after_the_current_real_load() {
        use crate::orders::{OrderButton, OrderState, apply};
        let mut s = Settlement::default();
        let mut w = Worker::default();
        assert!(s.toggle_woodland());
        for _ in 0..1000 {
            w.advance(0.25, &mut s);
            if w.carrying.is_some() {
                break;
            }
        }
        let id = w.carrying.expect("real cut timber in transit");
        assert_eq!(s.count(LogLocation::Ground), 1);
        apply(OrderButton::Shear, &mut OrderState::default(), &mut s);
        assert_eq!(s.forestry.woodland.order, Order::Off);
        for _ in 0..1000 {
            w.advance(0.125, &mut s);
            if w.task == Task::Shearing {
                break;
            }
        }
        assert_eq!(w.task, Task::Shearing);
        assert_eq!(s.logs[id], LogLocation::Stored);
        assert_eq!(s.count(LogLocation::Ground), 1);
        assert_eq!(s.logs.len(), TOTAL_LOGS + 2);
    }

    #[test]
    fn one_remaining_slot_does_not_allow_a_two_log_commitment() {
        let mut s = Settlement::default();
        s.logs.resize(TIMBER_CAPACITY - 1, LogLocation::Stored);
        s.logs[..TOTAL_LOGS].fill(LogLocation::Stored);
        s.toggle_woodland();
        Worker::default().advance(1., &mut s);
        assert_eq!(s.forestry.woodland.order, Order::Full);
        assert_eq!(s.timber_space(), 1);
        assert!(s.forestry.woodland.target.is_none());
    }

    #[test]
    fn cut_tree_clears_the_trunk_footprint_and_regrowth_restores_it() {
        let mut woods = Woodland::default();
        let index = 0;
        let (p, _) = tree(index);
        assert!(crate::landscape::tree_blocks_with(p, Some(&woods)));
        woods.fell(index as usize);
        assert!(!crate::landscape::tree_blocks_with(p, Some(&woods)));
        woods.advance(GROW_SECONDS * 0.5);
        assert!(crate::landscape::tree_blocks_with(p, Some(&woods)));
        woods.advance(GROW_SECONDS * 0.5);
        assert!(woods.growth(index as usize).is_none());
    }

    #[test]
    fn route_goes_around_existing_stone_wall() {
        let (start, end) = (Vec2::new(8., -10.), Vec2::new(14., -10.));
        assert!(!clear(start, end, &walkable));
        let mut route = Route::plan(start, end).unwrap();
        let mut p = start;
        while let Some(next) = route.next() {
            assert!(clear(p, next, &walkable));
            route.arrive();
            p = next;
        }
        assert_eq!(p, end);
    }
}
