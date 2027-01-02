//! Owned livestock yards, separate from the founding herd and the coastal wool
//! trade. Cow, pig, goat and goose acquisition use a single physical payment/actor loop,
//! while each species has distinct husbandry, visuals and reserved ground.
use super::{Expansion, blocks, door, id_for, member, walk_actor};
use crate::{
    dairy::{CowPose, Milk, MilkPantry},
    grazing::{Patch, sample},
    people::DeedKind,
    settlers::Pose,
    simulation::{LogLocation as L, STOCKPILE, Settlement},
    trade::TRADE_WORK,
    woodland::Route,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const RADIUS: f32 = 2.8;
const PIG_RADIUS: f32 = 2.1;
const GOAT_RADIUS: f32 = 2.0;
const GOOSE_RADIUS: f32 = 2.0;
pub const VESSELS: usize = 2;
const REFILL: f64 = 65.;
const MILKING: f64 = 3.5;
const PATCHES: [Patch; 4] = [
    Patch::new(-0.88, -0.73, 6.2),
    Patch::new(0.73, -0.91, 8.7),
    Patch::new(0.89, 0.73, 11.0),
    Patch::new(-0.71, 0.86, 7.6),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Species {
    Cow,
    Pig,
    Goat,
    Goose,
}
const PIG_PATCHES: [Patch; 5] = [
    Patch::new(-0.74, -0.62, 7.5),
    Patch::new(0.52, -0.83, 5.2),
    Patch::new(0.85, 0.22, 8.6),
    Patch::new(0.16, 0.79, 10.1),
    Patch::new(-0.76, 0.45, 4.8),
];
const GOAT_PATCHES: [Patch; 5] = [
    Patch::new(-0.67, -0.65, 5.2),
    Patch::new(0.61, -0.74, 3.8),
    Patch::new(0.81, 0.39, 7.6),
    Patch::new(-0.23, 0.71, 4.5),
    Patch::new(-0.77, 0.20, 6.3),
];
// Two disjoint feeding circuits: birds forage at their own pace and never
// occupy the same patch. Their clocks start together at the actual settlement
// positions, then drift because the patch durations and walking speeds differ.
const GOOSE_PATCHES: [[Patch; 4]; 2] = [
    [
        Patch::new(-0.74, -0.66, 4.3),
        Patch::new(-0.42, 0.82, 6.8),
        Patch::new(-1.06, 0.32, 3.2),
        Patch::new(-0.91, -0.28, 8.1),
    ],
    [
        Patch::new(0.73, -0.48, 7.7),
        Patch::new(1.02, 0.16, 3.5),
        Patch::new(0.45, 0.91, 5.2),
        Patch::new(0.83, -0.10, 4.6),
    ],
];
impl Species {
    fn dairy(self) -> bool {
        matches!(self, Self::Cow | Self::Goat)
    }
    fn refill(self) -> f64 {
        if self == Self::Goat { 82. } else { REFILL }
    }
    fn radius(self) -> f32 {
        match self {
            Self::Cow => RADIUS,
            Self::Pig => PIG_RADIUS,
            Self::Goat => GOAT_RADIUS,
            Self::Goose => GOOSE_RADIUS,
        }
    }
    fn patches(self) -> &'static [Patch] {
        match self {
            Self::Cow => &PATCHES,
            Self::Pig => &PIG_PATCHES,
            Self::Goat => &GOAT_PATCHES,
            Self::Goose => &GOOSE_PATCHES[0],
        }
    }
    fn payment(self, home: u32) -> L {
        match self {
            Self::Cow => L::CowTrade(home),
            Self::Pig => L::PigTrade(home),
            Self::Goat => L::GoatTrade(home),
            Self::Goose => L::GooseTrade(home),
        }
    }
    fn acquisition(self) -> DeedKind {
        match self {
            Self::Cow => DeedKind::AcquiredCow,
            Self::Pig => DeedKind::AcquiredPig,
            Self::Goat => DeedKind::AcquiredGoat,
            Self::Goose => DeedKind::AcquiredGeese,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Leg {
    Queued,
    Fetch,
    Pay,
    Lead,
    SettleCow,
    SettlePig,
    SettleGoat,
    SettleGeese,
    ReturnHome,
    ReturnEmpty,
    Ready,
    MilkQueued,
    Approach,
    Milking,
    CarryMilk,
    ReturnMilk,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Herd {
    pub slot: usize,
    pub species: Species,
    actor: u32,
    #[serde(with = "crate::session::vector")]
    centre: Vec2,
    turn: u8,
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(with = "crate::session::vector")]
    home: Vec2,
    facing: f32,
    route: Option<Route>,
    leg: Leg,
    timber: Option<usize>,
    payment: Option<usize>,
    // Grazing begins only after the actual paid cow arrives at its own yard.
    grazing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settling_cow: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settling_goose: Option<[f32; 2]>,
    ready_in: f64,
    pub milk: [Milk; VESSELS],
    pub produced: u64,
    pub delivered: u64,
    pub used: u64,
    vessel: Option<usize>,
    work: f64,
}
impl MilkPantry for Herd {
    fn pantry(&self) -> usize {
        self.milk
            .iter()
            .filter(|m| matches!(m, Milk::Pantry(_)))
            .count()
    }
    fn eat(&mut self, limit: u64) -> u64 {
        let mut fed = 0;
        for m in &mut self.milk {
            if fed < limit && matches!(m, Milk::Pantry(_)) {
                *m = Milk::Empty;
                fed += 1;
            }
        }
        self.used = self.used.saturating_add(fed);
        fed
    }
}
// One household ration clock draws from all of its actual dairy vessels.
pub(super) struct OwnedMilk<'a> {
    pub herds: &'a mut [Herd],
    pub home: u32,
}
impl MilkPantry for OwnedMilk<'_> {
    fn pantry(&self) -> usize {
        self.herds
            .iter()
            .filter(|h| h.species.dairy() && id_for(h.slot) == self.home)
            .map(Herd::pantry)
            .sum()
    }
    fn eat(&mut self, limit: u64) -> u64 {
        let mut fed = 0;
        for herd in self
            .herds
            .iter_mut()
            .filter(|h| h.species.dairy() && id_for(h.slot) == self.home)
        {
            fed += herd.eat(limit - fed);
        }
        fed
    }
}
impl Herd {
    pub fn pantry(&self) -> usize {
        MilkPantry::pantry(self)
    }
    pub fn owned(&self) -> bool {
        self.grazing.is_some()
    }
    fn held(&self) -> bool {
        matches!(self.leg, Leg::Approach | Leg::Milking)
    }
    fn active(&self) -> bool {
        !matches!(self.leg, Leg::Queued | Leg::Ready | Leg::MilkQueued)
    }
    fn angle(&self) -> f32 {
        self.turn as f32 * std::f32::consts::FRAC_PI_2
    }
    fn map(&self, v: Vec2) -> Vec2 {
        let (sin, cos) = self.angle().sin_cos();
        self.centre + Vec2::new(cos * v.x + sin * v.y, -sin * v.x + cos * v.y)
    }
    fn gate(&self) -> Vec2 {
        if self.species == Species::Cow {
            self.map(Vec2::new(-0.88, -1.7))
        } else {
            self.map(Vec2::new(-0.74, -1.35))
        }
    }
    pub fn cow(&self) -> Option<CowPose> {
        (self.species == Species::Cow)
            .then(|| self.animal_pose())
            .flatten()
    }
    pub fn pig(&self) -> Option<CowPose> {
        (self.species == Species::Pig)
            .then(|| self.animal_pose())
            .flatten()
    }
    pub fn goat(&self) -> Option<CowPose> {
        (self.species == Species::Goat)
            .then(|| self.animal_pose())
            .flatten()
    }
    pub fn goose_clock(&self) -> f64 {
        self.grazing.unwrap_or(0.)
    }
    pub fn goose(&self, bird: usize) -> Option<CowPose> {
        if self.species != Species::Goose || bird >= 2 {
            return None;
        }
        let sign = if bird == 0 { -1. } else { 1. };
        if self.leg == Leg::Lead {
            let front = Vec2::new(self.facing.sin(), self.facing.cos());
            let lateral = self.map(Vec2::new(sign * 0.47, 0.)) - self.centre;
            let position = self.position - front * 0.82 + lateral;
            return Some(CowPose {
                position,
                yaw: self.facing,
                step: if self.route.is_some() {
                    (position.x * 8. + position.y * 5. + bird as f32 * 1.2).sin() * 0.32
                } else {
                    0.
                },
                lower_head: 0.,
            });
        }
        let patches = &GOOSE_PATCHES[bird];
        let speed = if bird == 0 { 0.53 } else { 0.61 };
        if let Some(at) = if bird == 0 {
            self.settling_cow
        } else {
            self.settling_goose
        } {
            let position = Vec2::from_array(at);
            let d = self.map(patches[0].at) - position;
            return Some(CowPose {
                position,
                yaw: if d.length_squared() < 0.00001 {
                    sample(patches, speed, 0.).yaw + self.angle()
                } else {
                    d.x.atan2(d.y)
                },
                step: if d.length_squared() < 0.00001 {
                    0.
                } else {
                    (position.x * 8. + position.y * 5.).sin() * 0.32
                },
                lower_head: 0.,
            });
        }
        let p = sample(patches, speed, self.grazing?);
        Some(CowPose {
            position: self.map(p.position),
            yaw: p.yaw + self.angle(),
            step: p.step,
            lower_head: p.head_down,
        })
    }
    pub fn goat_clock(&self) -> f64 {
        self.grazing.unwrap_or(0.)
    }
    pub fn goat_browsing_high(&self) -> bool {
        self.species == Species::Goat
            && !self.held()
            && self.animal_pose().is_some_and(|p| {
                p.position.distance(self.map(GOAT_PATCHES[2].at)) < 0.005 && p.step == 0.
            })
    }
    pub fn pig_clock(&self) -> f64 {
        self.grazing.unwrap_or(0.)
    }
    pub fn pig_resting(&self) -> bool {
        self.species == Species::Pig
            && self.grazing.is_some()
            && self.animal_pose().is_some_and(|p| {
                p.position.distance(self.map(PIG_PATCHES[3].at)) < 0.005 && p.step == 0.
            })
    }
    #[cfg(test)]
    pub fn pig_yard(&self) -> Vec2 {
        self.centre
    }
    pub fn pig_rooted_ground(&self, i: usize) -> Option<Vec2> {
        if self.species != Species::Pig || i >= 3 {
            return None;
        }
        let clock = self.grazing?;
        let elapsed = (0..i)
            .map(|k| {
                PIG_PATCHES[k].eat_for
                    + 2.
                    + f64::from(PIG_PATCHES[k].at.distance(PIG_PATCHES[k + 1].at) / 0.52)
            })
            .sum::<f64>();
        (clock >= elapsed + 2.).then(|| {
            let at = PIG_PATCHES[i].at;
            let previous = PIG_PATCHES[(i + PIG_PATCHES.len() - 1) % PIG_PATCHES.len()].at;
            self.map(at + (at - previous).normalize_or_zero() * 0.49)
        })
    }
    fn animal_pose(&self) -> Option<CowPose> {
        if self.species == Species::Goose {
            return self.goose(0);
        }
        if self.leg == Leg::Lead {
            let front = Vec2::new(self.facing.sin(), self.facing.cos());
            return Some(CowPose {
                position: self.position
                    - front
                        * match self.species {
                            Species::Pig => 0.78,
                            Species::Goat => 0.82,
                            Species::Goose => 0.82,
                            Species::Cow => 1.05,
                        },
                yaw: self.facing,
                step: if self.route.is_some() {
                    (self.position.x * 8. + self.position.y * 5.).sin() * 0.32
                } else {
                    0.
                },
                lower_head: 0.,
            });
        }
        if let Some(at) = self.settling_cow {
            let position = Vec2::from_array(at);
            let d = self.map(self.species.patches()[0].at) - position;
            return Some(CowPose {
                position,
                yaw: d.x.atan2(d.y),
                step: (position.x * 8. + position.y * 5.).sin() * 0.32,
                lower_head: 0.,
            });
        }
        let p = sample(
            self.species.patches(),
            match self.species {
                Species::Pig => 0.52,
                Species::Goat => 0.69,
                Species::Goose => 0.53,
                Species::Cow => 0.41,
            },
            self.grazing?,
        );
        let resting =
            self.species == Species::Pig && p.position.distance(PIG_PATCHES[3].at) < 0.005;
        Some(CowPose {
            position: self.map(p.position),
            yaw: p.yaw + self.angle(),
            step: if self.held() { 0. } else { p.step },
            lower_head: if self.held() || resting {
                0.
            } else {
                p.head_down
            },
        })
    }
    fn approach(&self) -> Vec2 {
        let cow = self.animal_pose().expect("owned dairy animal");
        let side = Vec2::new(cow.yaw.cos(), -cow.yaw.sin())
            * if self.species == Species::Goat {
                0.47
            } else {
                0.68
            };
        let a = cow.position + side;
        let b = cow.position - side;
        if a.distance_squared(self.gate()) < b.distance_squared(self.gate()) {
            a
        } else {
            b
        }
    }
    pub fn shelf(&self) -> Vec2 {
        door(self.slot)
            + if self.species == Species::Goat {
                Vec2::new(-1.06, 1.16)
            } else {
                Vec2::new(0.52, 0.83)
            }
    }
    fn store(&self, i: usize) -> Vec2 {
        self.shelf() + Vec2::new((i as f32 - 0.5) * 0.29, 0.)
    }
    fn scale(&self) -> f32 {
        [1., super::PARTNER_SCALE][member(self.actor).unwrap().1]
    }
    fn status(&self) -> &'static str {
        if self.species == Species::Goose {
            return match self.leg {
                Leg::Queued => "Geese ordered: waiting for surplus timber and a free adult",
                Leg::Fetch => "Fetching timber payment for geese",
                Leg::Pay => "Carrying goose payment to the shore booth",
                Leg::Lead => "Leading two geese to the household yard",
                Leg::SettleGeese => "Settling both geese in their own yard",
                Leg::ReturnHome => "Returning from the goose yard",
                Leg::ReturnEmpty => "Returning; no spare timber",
                Leg::Ready => "Own geese forage and rest",
                _ => "Invalid goose chore",
            };
        }
        if self.species == Species::Pig {
            return match self.leg {
                Leg::Queued => "Pig ordered: waiting for surplus timber and a free adult",
                Leg::Fetch => "Fetching timber payment for a pig",
                Leg::Pay => "Carrying pig payment to the shore booth",
                Leg::Lead => "Leading a pig to the household yard",
                Leg::SettlePig => "Settling the pig at its own rooting ground",
                Leg::ReturnHome => "Returning from the new pig yard",
                Leg::ReturnEmpty => "Returning; no spare timber",
                Leg::Ready => "Own pig forages and rests",
                _ => "Invalid pig chore",
            };
        }
        if self.species == Species::Goat {
            return match self.leg {
                Leg::Queued => "Goat ordered: waiting for surplus timber and a free adult",
                Leg::Fetch => "Fetching timber payment for a goat",
                Leg::Pay => "Carrying goat payment to the shore booth",
                Leg::Lead => "Leading a goat to the household yard",
                Leg::SettleGoat => "Settling the goat at its own browsing ground",
                Leg::ReturnHome => "Returning from the new goat yard",
                Leg::ReturnEmpty => "Returning; no spare timber",
                Leg::Ready => "Own goat browses and grazes",
                Leg::MilkQueued => "Goat milking queued: waits for readiness and a free adult",
                Leg::Approach => "Walking to the household goat",
                Leg::Milking => "Milking the household goat",
                Leg::CarryMilk => "Carrying goat milk to the household pantry",
                Leg::ReturnMilk => "Returning from the goat milk shelf",
                _ => "Invalid goat chore",
            };
        }
        match self.leg {
            Leg::Queued => "Cow ordered: waiting for surplus timber and a free adult",
            Leg::Fetch => "Fetching timber payment for a cow",
            Leg::Pay => "Carrying cow payment to the shore booth",
            Leg::Lead => "Leading a cow to the household pasture",
            Leg::SettleCow => "Settling the cow at its new grazing patch",
            Leg::SettlePig | Leg::SettleGoat | Leg::SettleGeese => "Invalid cow chore",
            Leg::ReturnHome => "Returning from the new cow pasture",
            Leg::ReturnEmpty => "Returning; no spare timber",
            Leg::Ready => "Own cow pasture ready",
            Leg::MilkQueued => "Own milking queued: waits for a ready cow and a free adult",
            Leg::Approach => "Walking to the household cow",
            Leg::Milking => "Milking the household cow",
            Leg::CarryMilk => "Carrying milk to the household pantry",
            Leg::ReturnMilk => "Returning from the household milk shelf",
        }
    }
    fn state(&mut self, leg: Leg) {
        self.leg = leg;
        self.route = None;
        self.work = 0.;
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
    fn safe(&self, e: &Expansion) -> bool {
        let r = self.species.radius();
        let grid = if self.species == Species::Cow {
            0.45
        } else {
            0.32
        };
        self.turn < 4
            && self.centre.distance(door(self.slot)) <= 16.
            && (self.species == Species::Cow
                || (self.centre.distance(TRADE_WORK) > r + 3.2
                    && self.centre.distance(STOCKPILE) > r + 1.8
                    && self.centre.y < crate::landscape::shoreline(self.centre.x) - r - 1.2))
            && !super::water::reserved(self.centre, r)
            && !e.herds.iter().any(|q| {
                !(q.slot == self.slot && q.species == self.species)
                    && q.centre.distance(self.centre) < r + q.species.radius()
            })
            && !e.pasture_site_reserved(self.centre, r)
            && !e.poultry_clearance(self.centre, r)
            && !e
                .workshops
                .iter()
                .any(|w| w.site.distance(self.centre) < r + 1.8)
            && e.smithy
                .as_ref()
                .is_none_or(|j| j.site.distance(self.centre) >= r + 1.8)
            && self.centre.distance(Vec2::new(8.15, -7.55)) > r + 3.1
            && self.centre.distance(Vec2::new(6.8, -3.2)) > r + 2.45
            && self.centre.distance(Vec2::new(4.1, 1.9)) > r + 2.45
            && (-5..=5).all(|x| {
                (-5..=5).all(|z| {
                    let p = self.map(Vec2::new(x as f32 * grid, z as f32 * grid));
                    crate::world::walkable(p)
                        && !blocks(p, e)
                        && !super::SITES.iter().any(|q| {
                            let d = (p - *q).abs();
                            d.x < 1.85 && d.y < 2.4
                        })
                        && !super::fields::CENTERS.iter().any(|q| {
                            let d = (p - *q).abs();
                            d.x < 1.65 && d.y < 1.5
                        })
                        && super::SITES
                            .iter()
                            .enumerate()
                            .all(|(slot, _)| p.distance(door(slot)) > 0.8)
                })
            })
    }
    pub fn vessel_pose(&self, i: usize) -> Option<(Transform, bool)> {
        if matches!(self.milk[i], Milk::Pantry(_)) {
            let p = self.store(i);
            return Some((
                Transform::from_xyz(p.x, crate::landscape::height(p) + 0.234, p.y),
                true,
            ));
        }
        if self.vessel != Some(i) {
            return None;
        }
        let q = Quat::from_rotation_y(self.facing);
        let scale = self.scale();
        let at = Vec3::new(
            self.position.x,
            crate::landscape::height(self.position),
            self.position.y,
        );
        let offset = if self.leg == Leg::Milking {
            Vec3::new(0., 0.02, 0.39)
        } else {
            Vec3::new(0.255, 0.42, 0.32)
        };
        Some((
            Transform::from_translation(at + q * offset * scale)
                .with_rotation(q)
                .with_scale(Vec3::splat(scale)),
            matches!(self.milk[i], Milk::Carried(_)),
        ))
    }
}
impl Expansion {
    pub(crate) fn local_herd(&self, slot: usize) -> Option<&Herd> {
        self.herds
            .iter()
            .find(|h| h.slot == slot && h.species == Species::Cow)
    }
    pub(crate) fn local_pig(&self, slot: usize) -> Option<&Herd> {
        self.herds
            .iter()
            .find(|h| h.slot == slot && h.species == Species::Pig)
    }
    pub(crate) fn can_order_pig(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(slot, _)| self.local_pig(slot).is_none())
    }
    pub(crate) fn order_pig(&mut self, id: u32) -> bool {
        if !self.can_order_pig(id) {
            return false;
        }
        self.order_animal(id, Species::Pig)
    }
    pub(crate) fn local_goat(&self, slot: usize) -> Option<&Herd> {
        self.herds
            .iter()
            .find(|h| h.slot == slot && h.species == Species::Goat)
    }
    pub(crate) fn can_order_goat(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(slot, _)| self.local_goat(slot).is_none())
    }
    pub(crate) fn order_goat(&mut self, id: u32) -> bool {
        self.can_order_goat(id) && self.order_animal(id, Species::Goat)
    }
    pub(crate) fn local_geese(&self, slot: usize) -> Option<&Herd> {
        self.herds
            .iter()
            .find(|h| h.slot == slot && h.species == Species::Goose)
    }
    pub(crate) fn can_order_geese(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(slot, _)| self.local_geese(slot).is_none())
    }
    pub(crate) fn order_geese(&mut self, id: u32) -> bool {
        self.can_order_geese(id) && self.order_animal(id, Species::Goose)
    }
    pub(crate) fn herd_site_reserved(&self, p: Vec2, margin: f32) -> bool {
        self.herds
            .iter()
            .any(|h| h.centre.distance(p) < h.species.radius() + margin)
    }
    pub(crate) fn milk_food(&self, home: u32) -> usize {
        self.herds
            .iter()
            .filter(|h| h.species.dairy() && id_for(h.slot) == home)
            .map(Herd::pantry)
            .sum()
    }
    pub(crate) fn can_order_cow(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .is_some_and(|(slot, _)| self.local_herd(slot).is_none())
    }
    pub(crate) fn order_cow(&mut self, id: u32) -> bool {
        if !self.can_order_cow(id) {
            return false;
        }
        self.order_animal(id, Species::Cow)
    }
    fn order_animal(&mut self, id: u32, species: Species) -> bool {
        let (slot, _) = member(id).unwrap();
        let home = door(slot);
        let mut candidates: Vec<_> = (-14..=14)
            .flat_map(|x| (-14..=14).map(move |z| home + Vec2::new(x as f32, z as f32)))
            .collect();
        candidates.sort_by(|a, b| {
            a.distance_squared(home)
                .total_cmp(&b.distance_squared(home))
        });
        let Some(h) = candidates
            .into_iter()
            .flat_map(|centre| {
                (0..4).map(move |turn| Herd {
                    slot,
                    species,
                    actor: id,
                    centre,
                    turn,
                    position: home,
                    home,
                    facing: 0.,
                    route: None,
                    leg: Leg::Queued,
                    timber: None,
                    payment: None,
                    grazing: None,
                    settling_cow: None,
                    settling_goose: None,
                    ready_in: 0.,
                    milk: [Milk::Empty; VESSELS],
                    produced: 0,
                    delivered: 0,
                    used: 0,
                    vessel: None,
                    work: 0.,
                })
            })
            .find(|h| {
                h.safe(self)
                    && !self.textile_site_reserved(h.centre, h.species.radius())
                    && Route::plan_avoiding(TRADE_WORK, h.gate(), |p| blocks(p, self)).is_some()
                    && Route::plan_avoiding(h.gate(), home, |p| blocks(p, self)).is_some()
            })
        else {
            return false;
        };
        self.herds.push(h);
        true
    }
    pub(crate) fn can_order_milk(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .and_then(|(slot, _)| self.local_herd(slot))
            .is_some_and(|h| h.leg == Leg::Ready)
    }
    pub(crate) fn order_milk(&mut self, id: u32) -> bool {
        if !self.can_order_milk(id) {
            return false;
        }
        self.queue_milk(id, Species::Cow)
    }
    pub(crate) fn can_order_goat_milk(&self, id: u32) -> bool {
        self.resident_adult_slot(id)
            .and_then(|(slot, _)| self.local_goat(slot))
            .is_some_and(|h| h.leg == Leg::Ready)
    }
    pub(crate) fn order_goat_milk(&mut self, id: u32) -> bool {
        self.can_order_goat_milk(id) && self.queue_milk(id, Species::Goat)
    }
    fn queue_milk(&mut self, id: u32, species: Species) -> bool {
        self.cancel_queued_milk(id);
        let (slot, _) = member(id).unwrap();
        let h = self
            .herds
            .iter_mut()
            .find(|h| h.slot == slot && h.species == species)
            .unwrap();
        h.actor = id;
        h.state(Leg::MilkQueued);
        true
    }
    pub(crate) fn cancel_queued_milk(&mut self, id: u32) {
        for h in self
            .herds
            .iter_mut()
            .filter(|h| h.actor == id && h.leg == Leg::MilkQueued)
        {
            h.state(Leg::Ready);
        }
    }
    pub(crate) fn herd_active(&self, id: u32) -> bool {
        self.herds.iter().any(|h| h.actor == id && h.active())
    }
    pub(crate) fn herd_carries_log(&self, id: u32) -> bool {
        self.herds
            .iter()
            .any(|h| h.actor == id && h.timber.is_some())
    }
    pub(crate) fn herd_holds_bucket(&self, id: u32) -> bool {
        self.herds
            .iter()
            .any(|h| h.actor == id && matches!(h.leg, Leg::Approach | Leg::CarryMilk))
    }
    pub(crate) fn herd_motion(&self, id: u32) -> Option<f32> {
        self.herds
            .iter()
            .find(|h| h.actor == id && h.leg == Leg::Milking)
            .map(|h| h.work as f32)
    }
    pub(super) fn herd_carrier(&self, log: usize) -> Option<(Vec2, f32, f32)> {
        let h = self.herds.iter().find(|h| h.timber == Some(log))?;
        Some((h.position, h.facing, h.scale()))
    }
    pub(super) fn herd_cargo(&self) -> impl Iterator<Item = super::Cargo> + '_ {
        self.herds
            .iter()
            .filter_map(|h| h.timber.map(super::Cargo::Wood))
    }
    pub(crate) fn herd_status(&self, id: u32) -> Option<&'static str> {
        let (slot, _) = member(id)?;
        let h = self.local_herd(slot)?;
        (h.actor == id || h.owned()).then(|| h.status())
    }
    pub(crate) fn pig_status(&self, id: u32) -> Option<&'static str> {
        let (slot, _) = member(id)?;
        let h = self.local_pig(slot)?;
        (h.actor == id || h.owned()).then(|| h.status())
    }
    pub(crate) fn goat_status(&self, id: u32) -> Option<&'static str> {
        let (slot, _) = member(id)?;
        let h = self.local_goat(slot)?;
        (h.actor == id || h.owned()).then(|| h.status())
    }
    pub(crate) fn goose_status(&self, id: u32) -> Option<&'static str> {
        let (slot, _) = member(id)?;
        let h = self.local_geese(slot)?;
        (h.actor == id || h.owned()).then(|| h.status())
    }
    pub(super) fn herd_pose(&self, id: u32) -> Option<Pose> {
        let h = self.herds.iter().find(|h| h.actor == id && h.active())?;
        Some(Pose {
            position: h.position,
            yaw: h.facing,
            scale: h.scale(),
            stride: if h.route.is_some() {
                (h.position.x * 7. + h.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
            activity: h.status(),
        })
    }
    pub(super) fn claim_herds(&mut self, s: &Settlement) {
        for i in 0..self.herds.len() {
            let h = &self.herds[i];
            let auto = h.species.dairy() && h.leg == Leg::Ready && s.household_routine;
            let acquisition = h.leg == Leg::Queued;
            let milking =
                (auto || h.leg == Leg::MilkQueued) && h.ready_in == 0. && h.pantry() < VESSELS;
            if !(acquisition && super::workshops::spare_timber(s) || milking) {
                continue;
            }
            let id = if auto {
                self.member_ids(h.slot)[1]
            } else {
                h.actor
            };
            // Explicit milking orders take precedence over a different automatic dairy trip.
            if auto
                && self
                    .herds
                    .iter()
                    .any(|q| q.actor == id && q.leg == Leg::MilkQueued)
            {
                continue;
            }
            let (slot, offset) = member(id).unwrap();
            let f = &self.families[slot];
            if self.specialist_active(id)
                || self.skiff_active(id)
                || self.hunt_active(id)
                || self.forestry_active(id)
                || self.salter_id() == Some(id)
                || (offset == 0 && !f.free_for_salting())
                || (offset == 1
                    && f.supplies
                        .as_ref()
                        .is_some_and(|p| p.partner_away() || (auto && p.manual_partner_pending())))
            {
                continue;
            }
            let start = if offset == 0 {
                f.position
            } else {
                f.yard.pose(offset).position + door(slot) - crate::homestead::DOOR
            };
            let target = if acquisition { STOCKPILE } else { h.approach() };
            if Route::plan_avoiding(start, target, |p| blocks(p, self)).is_none() {
                continue;
            }
            let h = &mut self.herds[i];
            h.actor = id;
            h.home = start;
            h.position = start;
            h.facing = 0.;
            if acquisition {
                h.state(Leg::Fetch);
            } else {
                h.vessel = h.milk.iter().position(|m| *m == Milk::Empty);
                h.state(Leg::Approach);
            }
        }
    }
    pub(super) fn advance_herds(&mut self, s: &mut Settlement, dt: f64) {
        for i in 0..self.herds.len() {
            let mut h = self.herds[i].clone();
            let home = id_for(h.slot);
            match h.leg {
                Leg::Queued | Leg::Ready | Leg::MilkQueued => {}
                Leg::Fetch => {
                    if h.walk(STOCKPILE, dt, self) {
                        if super::workshops::spare_timber(s)
                            && let Some(log) = s.logs.iter().position(|&l| l == L::Stored)
                        {
                            s.logs[log] = L::Carried;
                            h.timber = Some(log);
                            h.state(Leg::Pay);
                        } else {
                            h.state(Leg::ReturnEmpty);
                        }
                    }
                }
                Leg::Pay => {
                    if h.walk(TRADE_WORK, dt, self) {
                        let log = h.timber.take().unwrap();
                        s.logs[log] = h.species.payment(home);
                        h.payment = Some(log);
                        h.state(Leg::Lead);
                    }
                }
                Leg::Lead => {
                    if h.walk(h.gate(), dt, self) {
                        // Keep the cow's last actual position, then walk it
                        // into its first patch before crediting acquisition.
                        h.settling_cow = Some(h.animal_pose().unwrap().position.to_array());
                        if h.species == Species::Goose {
                            h.settling_goose = Some(h.goose(1).unwrap().position.to_array());
                        }
                        h.state(match h.species {
                            Species::Cow => Leg::SettleCow,
                            Species::Pig => Leg::SettlePig,
                            Species::Goat => Leg::SettleGoat,
                            Species::Goose => Leg::SettleGeese,
                        });
                    }
                }
                Leg::SettleGeese => {
                    let mut arrived = true;
                    for (bird, patches) in GOOSE_PATCHES.iter().enumerate() {
                        let p = Vec2::from_array(if bird == 0 {
                            h.settling_cow.unwrap()
                        } else {
                            h.settling_goose.unwrap()
                        });
                        let to = h.map(patches[0].at);
                        let d = to - p;
                        let step = (if bird == 0 { 0.53 } else { 0.61 }) * dt as f32;
                        let at = if d.length() <= step {
                            to
                        } else {
                            arrived = false;
                            p + d.normalize() * step
                        };
                        if bird == 0 {
                            h.settling_cow = Some(at.to_array());
                        } else {
                            h.settling_goose = Some(at.to_array());
                        }
                    }
                    if arrived {
                        h.settling_cow = None;
                        h.settling_goose = None;
                        h.grazing = Some(0.);
                        s.people
                            .record(h.actor, s.calendar.date(), DeedKind::AcquiredGeese);
                        h.state(Leg::ReturnHome);
                    }
                }
                Leg::SettleCow | Leg::SettlePig | Leg::SettleGoat => {
                    let p = Vec2::from_array(h.settling_cow.unwrap());
                    let to = h.map(h.species.patches()[0].at);
                    let d = to - p;
                    let step = 0.65 * dt as f32;
                    if d.length() <= step {
                        h.settling_cow = None;
                        h.grazing = Some(0.);
                        h.ready_in = if h.species.dairy() { 15. } else { 0. };
                        s.people
                            .record(h.actor, s.calendar.date(), h.species.acquisition());
                        h.state(Leg::ReturnHome);
                    } else {
                        h.settling_cow = Some((p + d.normalize() * step).to_array());
                    }
                }
                Leg::ReturnHome | Leg::ReturnEmpty => {
                    if h.walk(h.home, dt, self) {
                        h.state(if h.owned() { Leg::Ready } else { Leg::Queued });
                    }
                }
                Leg::Approach => {
                    let at = h.approach();
                    if h.walk(at, dt, self) {
                        let d = h.animal_pose().unwrap().position - h.position;
                        h.facing = d.x.atan2(d.y);
                        h.state(Leg::Milking);
                    }
                }
                Leg::Milking => {
                    h.work += dt;
                    if h.work >= MILKING {
                        h.milk[h.vessel.unwrap()] = Milk::Carried(0);
                        h.produced += 1;
                        h.ready_in = h.species.refill();
                        h.state(Leg::CarryMilk);
                    }
                }
                Leg::CarryMilk => {
                    if h.walk(door(h.slot), dt, self) {
                        h.milk[h.vessel.take().unwrap()] = Milk::Pantry(0);
                        h.delivered += 1;
                        if h.delivered == 1 {
                            s.people.record(
                                h.actor,
                                s.calendar.date(),
                                if h.species == Species::Goat {
                                    DeedKind::BroughtGoatMilk
                                } else {
                                    DeedKind::BroughtOwnMilk
                                },
                            );
                        }
                        h.state(Leg::ReturnMilk);
                    }
                }
                Leg::ReturnMilk => {
                    if h.walk(h.home, dt, self) {
                        h.state(Leg::Ready);
                    }
                }
            }
            if h.owned() {
                h.ready_in = (h.ready_in - dt).max(0.);
                if !h.held() {
                    *h.grazing.as_mut().unwrap() += dt;
                }
            }
            self.herds[i] = h;
        }
    }
    pub(crate) fn valid_herds(&self, s: &Settlement) -> bool {
        self.herds.iter().enumerate().all(|(i, h)| {
            let Some((slot, offset)) = self.resident_adult_slot(h.actor) else {
                return false;
            };
            let family = &self.families[slot];
            let paid = !matches!(
                h.leg,
                Leg::Queued | Leg::Fetch | Leg::Pay | Leg::ReturnEmpty
            );
            let owned = paid
                && !matches!(
                    h.leg,
                    Leg::Lead
                        | Leg::SettleCow
                        | Leg::SettlePig
                        | Leg::SettleGoat
                        | Leg::SettleGeese
                );
            let carrying = h.leg == Leg::CarryMilk;
            h.slot == slot
                && !self.herds[..i]
                    .iter()
                    .any(|q| q.slot == slot && q.species == h.species)
                && !self.herds[..i]
                    .iter()
                    .any(|q| h.active() && q.active() && q.actor == h.actor)
                && match h.species {
                    Species::Cow => {
                        !matches!(h.leg, Leg::SettlePig | Leg::SettleGoat | Leg::SettleGeese)
                    }
                    Species::Goat => {
                        !matches!(h.leg, Leg::SettleCow | Leg::SettlePig | Leg::SettleGeese)
                    }
                    Species::Pig | Species::Goose => {
                        matches!(
                            h.leg,
                            Leg::Queued
                                | Leg::Fetch
                                | Leg::Pay
                                | Leg::Lead
                                | Leg::SettlePig
                                | Leg::SettleGeese
                                | Leg::ReturnHome
                                | Leg::ReturnEmpty
                                | Leg::Ready
                        ) && (h.leg != Leg::SettlePig || h.species == Species::Pig)
                            && (h.leg != Leg::SettleGeese || h.species == Species::Goose)
                            && h.ready_in == 0.
                            && h.produced == 0
                            && h.delivered == 0
                            && h.used == 0
                            && h.milk == [Milk::Empty; VESSELS]
                    }
                }
                && h.safe(self)
                && crate::world::walkable(h.position)
                && crate::world::walkable(h.home)
                && h.facing.is_finite()
                && h.route.as_ref().is_none_or(Route::valid)
                && (0.0..MILKING).contains(&h.work)
                && (h.leg == Leg::Milking || h.work == 0.)
                && (0.0..=h.species.refill()).contains(&h.ready_in)
                && h.timber.is_some() == (h.leg == Leg::Pay)
                && h.timber
                    .is_none_or(|log| s.logs.get(log) == Some(&L::Carried))
                && h.payment.is_some() == paid
                && h.payment
                    .is_none_or(|log| s.logs.get(log) == Some(&h.species.payment(id_for(slot))))
                && h.owned() == owned
                && h.settling_cow.is_some()
                    == matches!(
                        h.leg,
                        Leg::SettleCow | Leg::SettlePig | Leg::SettleGoat | Leg::SettleGeese
                    )
                && h.settling_cow.is_none_or(|p| {
                    let p = Vec2::from_array(p);
                    p.is_finite() && p.distance(h.centre) < 3.4
                })
                && h.settling_goose.is_some()
                    == (h.species == Species::Goose && h.leg == Leg::SettleGeese)
                && h.settling_goose.is_none_or(|p| {
                    let p = Vec2::from_array(p);
                    p.is_finite() && p.distance(h.centre) < 3.4
                })
                && (h.species != Species::Goose || {
                    let a = h.goose(0);
                    let b = h.goose(1);
                    s.people.get(h.actor).is_some_and(|p| {
                        p.deeds
                            .iter()
                            .filter(|d| d.kind == DeedKind::AcquiredGeese)
                            .count()
                            == usize::from(h.owned())
                    }) && match (a, b) {
                        (Some(a), Some(b)) => {
                            a.position.distance(b.position) >= 0.70
                                && (!h.owned()
                                    || (crate::world::walkable(a.position)
                                        && crate::world::walkable(b.position)))
                        }
                        (None, None) => !paid,
                        _ => false,
                    }
                })
                && h.grazing.is_none_or(|t| {
                    t.is_finite()
                        && t >= 0.
                        && crate::world::walkable(h.animal_pose().unwrap().position)
                })
                && h.vessel.is_some()
                    == matches!(h.leg, Leg::Approach | Leg::Milking | Leg::CarryMilk)
                && h.vessel.is_none_or(|j| {
                    h.milk.get(j)
                        == Some(&if carrying {
                            Milk::Carried(0)
                        } else {
                            Milk::Empty
                        })
                })
                && h.milk.iter().enumerate().all(|(j, m)| match m {
                    Milk::Carried(0) => carrying && h.vessel == Some(j),
                    Milk::Pantry(0) => owned,
                    Milk::Empty => true,
                    _ => false,
                })
                && h.used.checked_add(h.pantry() as u64) == Some(h.delivered)
                && h.delivered.checked_add(u64::from(carrying)) == Some(h.produced)
                && (!h.active()
                    || (!self.gift_active(h.actor)
                        && !self.water_active(h.actor)
                        && !self.pasture_active(h.actor)
                        && !self.poultry_active(h.actor)
                        && !self.smithy_active(h.actor)
                        && !self
                            .workshops
                            .iter()
                            .any(|w| w.actor() == h.actor && w.active())
                        && !self.skiff_active(h.actor)
                        && !self.hunt_active(h.actor)
                        && !self.forestry_active(h.actor)
                        && self.salter_id() != Some(h.actor)
                        && if offset == 0 {
                            family.free_for_salting()
                        } else {
                            family.supplies.as_ref().is_none_or(|p| !p.partner_away())
                        }))
        }) && self.families.iter().enumerate().all(|(slot, f)| {
            f.supplies.as_ref().is_none_or(|p| {
                self.herds
                    .iter()
                    .filter(|h| h.slot == slot && h.species.dairy())
                    .try_fold(0u64, |sum, h| sum.checked_add(h.used))
                    == Some(p.household.milk_used)
            })
        }) && s.logs.iter().enumerate().all(|(i, l)| match *l {
            L::CowTrade(home) | L::PigTrade(home) | L::GoatTrade(home) | L::GooseTrade(home) => {
                self.herds.iter().any(|h| {
                    id_for(h.slot) == home && h.species.payment(home) == *l && h.payment == Some(i)
                })
            }
            _ => true,
        })
    }
}
