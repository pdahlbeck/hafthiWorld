//! A small independent household. Own crop and received physical gifts have separate ledgers.
use super::Site;
use crate::{
    calendar::Calendar,
    farming::{CropPhase, Farm, GRAIN_UNITS, GrainLocation as Grain, SeedLocation as Seed},
    settlers::Pose,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const GROWER: u32 = 1001;
pub const PARTNER: u32 = 1002;
pub const CHILD: u32 = 1003;
pub const MEMBERS: [u32; 3] = [GROWER, PARTNER, CHILD];
const HOME: u32 = 1001;
pub const SECOND_GROWER: u32 = 1004;
pub const SECOND_PARTNER: u32 = 1005;
pub const SECOND_CHILD: u32 = 1006;
pub const SECOND_MEMBERS: [u32; 3] = [SECOND_GROWER, SECOND_PARTNER, SECOND_CHILD];
pub fn site_for(id: u32) -> Option<Site> {
    Site::ALL
        .into_iter()
        .find(|site| site.members().contains(&id))
}
const DOOR: Vec2 = Vec2::new(11.9, -215.9);
const SHELF: Vec2 = Vec2::new(13.6, -215.8);
pub const GIFT_ACCESS: Vec2 = Vec2::new(14.55, -215.25);
pub(crate) const SHELF_ACCESS: Vec2 = Vec2::new(13.6, -215.25);
const FIELD: Vec2 = Vec2::new(16., -216.5);
const WORK: Vec2 = Vec2::new(15.7, -215.45);
const REST: Vec2 = Vec2::new(13.3, -214.1);
const MEAL_SECONDS: f64 = 74.;
const HANDLE: f64 = 2.4;
// A presentation clock for the fictional aftermath, not a fire simulation.
pub(crate) const AFTERMATH_SECONDS: f64 = 36.;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Aftermath {
    pub date: crate::calendar::Date,
    pub unavailable_grain: usize,
    pub unavailable_gifts: usize,
    pub elapsed: f64,
}

fn ground_sack(i: usize) -> Vec2 {
    WORK + Vec2::new(0.42 * (i as f32 - 1.5), 0.1)
}
fn shelf_sack(i: usize) -> Vec2 {
    SHELF + Vec2::new(0.25 * (i as f32 - 1.5), 0.)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
enum Job {
    #[default]
    Rest,
    FetchSeed,
    Sow,
    ReturnSeed,
    Reap,
    PickUp(usize),
    Haul(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Family {
    // Omit Lind's original implicit site from old and new Lind saves.
    #[serde(default, skip_serializing_if = "Site::is_lind")]
    pub site: Site,
    pub established_year: u64,
    pub farm: Farm,
    position: Vec2,
    yaw: f32,
    moving: bool,
    stride_clock: f32,
    job: Job,
    elapsed: f64,
    yard_clock: f64,
    meal_clock: f64,
    pub meals: u64,
    pub missed: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gifts: Vec<crate::expansion::journey::Gift>,
    // The pre-loss farm and gift ledgers remain intact as history. They no
    // longer represent available goods, and cannot produce new resources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) aftermath: Option<Aftermath>,
}

pub fn name(id: u32) -> Option<&'static str> {
    match id {
        GROWER => Some("Torsten"),
        PARTNER => Some("Sigrid"),
        CHILD => Some("Yrsa"),
        SECOND_GROWER => Some("Arvid"),
        SECOND_PARTNER => Some("Ragna"),
        SECOND_CHILD => Some("Disa"),
        _ => None,
    }
}
impl Family {
    pub fn new(year: u64) -> Self {
        Self::new_at(Site::Lind, year)
    }
    pub fn new_at(site: Site, year: u64) -> Self {
        Self {
            site,
            established_year: year,
            farm: Farm::default(),
            position: REST + site.offset(),
            yaw: 0.,
            moving: false,
            stride_clock: 0.,
            job: Job::Rest,
            elapsed: 0.,
            yard_clock: if site.is_lind() { 0. } else { 5. },
            meal_clock: 0.,
            meals: 0,
            missed: 0,
            gifts: Vec::new(),
            aftermath: None,
        }
    }

    fn home(&self) -> u32 {
        if self.site.is_lind() {
            HOME
        } else {
            SECOND_GROWER
        }
    }
    fn meal_interval(&self) -> f64 {
        if self.site.is_lind() {
            MEAL_SECONDS
        } else {
            81.
        }
    }
    fn handling_interval(&self) -> f64 {
        if self.site.is_lind() { HANDLE } else { 2.8 }
    }
    pub(crate) fn ruin(&mut self, date: crate::calendar::Date) -> bool {
        if !self.site.is_lind() || self.aftermath.is_some() {
            return false;
        }
        self.aftermath = Some(Aftermath {
            date,
            unavailable_grain: self.raw_grain(),
            unavailable_gifts: self.raw_gifts(),
            elapsed: 0.,
        });
        true
    }

    fn raw_grain(&self) -> usize {
        self.farm
            .grain
            .iter()
            .filter(|g| matches!(g, Grain::Home(_) | Grain::Ground | Grain::Carried))
            .count()
    }
    fn raw_gifts(&self) -> usize {
        self.gifts.iter().filter(|g| !g.eaten).count()
    }
    pub fn gift_stock(&self) -> usize {
        if self.aftermath.is_some() {
            0
        } else {
            self.raw_gifts()
        }
    }
    pub fn gift_meals(&self) -> usize {
        self.gifts.iter().filter(|g| g.eaten).count()
    }
    pub fn pantry(&self) -> usize {
        if self.aftermath.is_some() {
            0
        } else {
            self.farm.count(Grain::Home(self.home()))
        }
    }

    pub(crate) fn give_tax(&mut self) -> Option<crate::expansion::visit::TaxSource> {
        if !self.site.is_lind() || self.pantry() < 2 {
            return None;
        }
        let index = self
            .farm
            .grain
            .iter()
            .position(|g| *g == Grain::Home(self.home()))?;
        self.farm.grain[index] = Grain::Taxed;
        Some(crate::expansion::visit::TaxSource {
            harvest: self.farm.harvests,
            index,
        })
    }

    pub fn age(&self, id: u32, year: u64) -> u64 {
        let start: u64 = match id {
            GROWER => 34,
            PARTNER => 31,
            SECOND_GROWER => 38,
            SECOND_PARTNER => 33,
            SECOND_CHILD => 7,
            _ => 8,
        };
        start.saturating_add(year.saturating_sub(self.established_year))
    }

    pub fn carrying(&self, id: u32) -> bool {
        self.aftermath.is_none()
            && id == self.home()
            && matches!(self.job, Job::Sow | Job::ReturnSeed | Job::Haul(_))
    }

    pub fn field_motion(&self, id: u32) -> bool {
        self.aftermath.is_none()
            && id == self.home()
            && !self.moving
            && matches!(self.job, Job::Sow | Job::Reap)
    }

    fn target(&self) -> Vec2 {
        self.site.offset()
            + match self.job {
                Job::Rest => REST,
                Job::FetchSeed | Job::ReturnSeed | Job::Haul(_) => SHELF_ACCESS,
                Job::Sow | Job::Reap => WORK,
                Job::PickUp(i) => ground_sack(i),
            }
    }

    fn activity(&self) -> &'static str {
        match self.job {
            Job::Rest if self.moving => "Returning to the yard",
            Job::Rest => "Resting between farm chores",
            Job::FetchSeed => "Fetching stored seed",
            Job::Sow => "Sowing the field",
            Job::ReturnSeed => "Returning seed until planting season",
            Job::Reap => "Harvesting the field",
            Job::PickUp(_) => "Picking up harvested grain",
            Job::Haul(_) => "Carrying grain to the family pantry",
        }
    }

    pub fn pose(&self, id: u32) -> Option<Pose> {
        let [grower, partner, child] = self.site.members();
        if id == grower {
            if self.aftermath.is_some() {
                return None;
            }
            return Some(Pose {
                position: self.position,
                yaw: self.yaw,
                scale: 1.,
                stride: if self.moving {
                    0.3 + self.stride_clock.sin() * 0.1
                } else {
                    0.
                },
                activity: self.activity(),
            });
        }
        let (points, clock, scale) = match id {
            id if id == partner => (
                [
                    DOOR,
                    DOOR + Vec2::new(0.55, 1.05),
                    DOOR + Vec2::new(0.1, 1.7),
                ],
                self.yard_clock,
                1.,
            ),
            id if id == child => (
                [
                    Vec2::new(9.2, -215.2),
                    Vec2::new(9.3, -213.9),
                    Vec2::new(10.3, -214.2),
                ],
                (self.yard_clock + 7.) % 24.,
                0.59,
            ),
            _ => return None,
        };
        let leg = (clock / 8.) as usize;
        let t = (clock % 8.) as f32;
        let from = points[leg];
        let to = points[(leg + 1) % 3];
        let d = to - from;
        let moving = t < 3.;
        let position = from.lerp(to, (t / 3.).min(1.)) + self.site.offset();
        let can_pace = self
            .aftermath
            .as_ref()
            .is_none_or(|a| a.elapsed >= AFTERMATH_SECONDS);
        let facing = if self.aftermath.is_some() && !(can_pace && moving) {
            self.site.center() - position
        } else {
            d
        };
        Some(Pose {
            position,
            yaw: facing.x.atan2(facing.y),
            scale,
            stride: if moving && can_pace {
                (t * 6.).sin() * if self.aftermath.is_some() { 0.22 } else { 0.32 }
            } else {
                0.
            },
            activity: if self.aftermath.is_some() {
                if id == child {
                    "Displaced; staying near the ruined home"
                } else {
                    "Mourning Torsten; home lost"
                }
            } else {
                match (id == child, moving) {
                    (true, true) => "Playing in the yard",
                    (true, false) => "Resting between games",
                    (_, true) => "Walking around the family home",
                    _ => "Resting in the yard",
                }
            },
        })
    }

    pub fn advance(&mut self, dt: f64, growth: f64, calendar: &Calendar) {
        if dt <= 0. || !dt.is_finite() {
            return;
        }
        if let Some(after) = &mut self.aftermath {
            let quiet_seconds = (after.elapsed + dt - AFTERMATH_SECONDS).clamp(0., dt);
            after.elapsed = (after.elapsed + dt).min(AFTERMATH_SECONDS);
            // After the smoke clears, the survivors can pace their old yard.
            // No new work, food, restored house or dead resident is created.
            self.yard_clock = (self.yard_clock + quiet_seconds * 0.4) % 24.;
            return;
        }
        let home = self.home();
        self.yard_clock = (self.yard_clock + dt) % 24.;
        self.farm.grow(growth);
        self.meal_clock += dt;
        let interval = self.meal_interval();
        while self.meal_clock >= interval {
            self.meal_clock -= interval;
            if let Some(gift) = self.gifts.iter_mut().find(|g| !g.eaten) {
                gift.eaten = true;
            } else if let Some(g) = self
                .farm
                .grain
                .iter_mut()
                .find(|g| **g == Grain::Home(home))
            {
                *g = Grain::Consumed(home);
                self.meals += 1;
            } else {
                self.missed += 1;
            }
        }
        if self.job == Job::Rest {
            self.job = if let Some(i) = self.farm.grain.iter().position(|g| *g == Grain::Ground) {
                Job::PickUp(i)
            } else if self.farm.phase == CropPhase::Ripe && self.farm.previous_grain_resolved() {
                Job::Reap
            } else if calendar.can_sow()
                && matches!(self.farm.phase, CropPhase::Fallow | CropPhase::Harvested)
                && self.farm.seeds == Seed::Stored
            {
                Job::FetchSeed
            } else {
                Job::Rest
            };
        }
        let target = self.target();
        let delta = target - self.position;
        let speed = if self.site.is_lind() { 1.05 } else { 0.96 };
        let step = (dt as f32 * speed).min(delta.length());
        self.moving = delta.length() > 0.001;
        if self.moving {
            self.yaw = delta.x.atan2(delta.y);
            // The authored field, shelf and yard are all in a single clear
            // strip in front of the house; no remote global path search.
            self.position += delta.normalize_or_zero() * step;
            self.stride_clock = (self.stride_clock + dt as f32 * 6.) % std::f32::consts::TAU;
            if self.position.distance(target) > 0.001 {
                return;
            }
        }
        self.position = target;
        self.moving = false;
        if self.job == Job::Rest {
            return;
        }
        self.elapsed += dt;
        if self.elapsed < self.handling_interval() {
            return;
        }
        self.elapsed = 0.;
        self.job = match self.job {
            Job::FetchSeed if calendar.can_sow() => {
                self.farm.seeds = Seed::Carried;
                Job::Sow
            }
            Job::FetchSeed => Job::Rest,
            Job::Sow if calendar.can_sow() => {
                self.farm.seeds = Seed::Stored;
                assert!(self.farm.request_sow());
                self.farm.seeds = Seed::Sown;
                self.farm.phase = CropPhase::Growing;
                Job::Rest
            }
            Job::Sow => Job::ReturnSeed,
            Job::ReturnSeed => {
                self.farm.seeds = Seed::Stored;
                Job::Rest
            }
            Job::Reap => {
                assert!(self.farm.request_reap() && self.farm.reap());
                Job::Rest
            }
            Job::PickUp(i) => {
                self.farm.grain[i] = Grain::Carried;
                Job::Haul(i)
            }
            Job::Haul(i) => {
                if self.farm.seeds == Seed::Sown {
                    self.farm.grain[i] = Grain::Stored;
                    assert!(self.farm.save_committed_seed(i));
                } else {
                    self.farm.grain[i] = Grain::Home(home);
                }
                Job::Rest
            }
            Job::Rest => unreachable!(),
        };
    }

    pub fn valid(&self, year: u64, taxes: &[crate::expansion::visit::TaxSource]) -> bool {
        let f = &self.farm;
        let p = self.position - self.site.offset();
        let home = self.home();
        (self.site.is_lind() || (self.aftermath.is_none() && taxes.is_empty()))
            && self.established_year > 0
            && self.established_year <= year
            && self.aftermath.as_ref().is_none_or(|a| {
                a.date.year >= self.established_year
                    && a.date.valid_through(crate::calendar::Date {
                        year,
                        second: (crate::calendar::YEAR_SECONDS - 1.) as u16,
                    })
                    && (0. ..=AFTERMATH_SECONDS).contains(&a.elapsed)
                    && a.unavailable_grain == self.raw_grain()
                    && a.unavailable_gifts == self.raw_gifts()
            })
            && p.is_finite()
            && p.x >= 13.2 - 0.001
            && p.x <= 16.4 + 0.001
            && p.y >= -215.9 - 0.001
            && p.y <= -214. + 0.001
            && self.yaw.is_finite()
            && (0. ..=std::f32::consts::TAU).contains(&self.stride_clock)
            && (0. ..24.).contains(&self.yard_clock)
            && (0. ..self.meal_interval()).contains(&self.meal_clock)
            && (0. ..self.handling_interval()).contains(&self.elapsed)
            && (self.job != Job::Rest || self.elapsed == 0.)
            && (0. ..=crate::farming::GROW_SECONDS).contains(&f.growth)
            && !f.harvest_ordered
            && !f.reserve_ordered
            && f.seed_batches_saved <= f.harvests
            && f.harvests - f.seed_batches_saved
                == u64::from(f.phase == CropPhase::Harvested && f.seeds == Seed::Sown)
            && f.count(Grain::SavedSeed)
                == usize::from(f.seed_batches_saved != 0 && f.seed_batches_saved == f.harvests)
            && f.count(Grain::Carried) == usize::from(matches!(self.job, Job::Haul(_)))
            && f.grain.iter().enumerate().all(|(i, g)| match g {
                Grain::Home(id) | Grain::Consumed(id) => *id == home,
                Grain::Carried => self.job == Job::Haul(i),
                Grain::Stored
                | Grain::Brewing(_)
                | Grain::Brewed(_)
                | Grain::GiftCarried(_)
                | Grain::Gifted(_) => false,
                _ => true,
            })
            && taxes.iter().enumerate().all(|(i, t)| {
                t.harvest > 0
                    && t.harvest <= f.harvests
                    && t.index < GRAIN_UNITS
                    && !taxes[..i].contains(t)
                    && (t.harvest != f.harvests || f.grain[t.index] == Grain::Taxed)
            })
            && f.grain.iter().enumerate().all(|(i, g)| {
                *g != Grain::Taxed
                    || taxes
                        .iter()
                        .any(|t| t.harvest == f.harvests && t.index == i)
            })
            && self.meals.checked_add(taxes.len() as u64)
                == f.harvests
                    .saturating_sub(1)
                    .checked_mul(3)
                    .and_then(|past| {
                        past.checked_add(
                            f.count(Grain::Consumed(home)) as u64 + f.count(Grain::Taxed) as u64,
                        )
                    })
            && (f.seeds == Seed::Carried) == matches!(self.job, Job::Sow | Job::ReturnSeed)
            && match f.phase {
                CropPhase::Fallow => {
                    f.harvests == 0 && f.growth == 0. && f.count(Grain::Unproduced) == GRAIN_UNITS
                }
                CropPhase::SowOrdered => false,
                CropPhase::Growing => {
                    f.seeds == Seed::Sown
                        && f.growth < crate::farming::GROW_SECONDS
                        && f.count(Grain::Ground) == 0
                        && f.count(Grain::Carried) == 0
                }
                CropPhase::Ripe => {
                    f.seeds == Seed::Sown
                        && f.growth == crate::farming::GROW_SECONDS
                        && f.count(Grain::Ground) == 0
                        && f.count(Grain::Carried) == 0
                }
                CropPhase::Harvested => {
                    f.harvests > 0
                        && f.growth == crate::farming::GROW_SECONDS
                        && f.count(Grain::Unproduced) == 0
                }
            }
            && match self.job {
                Job::FetchSeed => {
                    f.seeds == Seed::Stored
                        && matches!(f.phase, CropPhase::Fallow | CropPhase::Harvested)
                }
                Job::Sow | Job::ReturnSeed => {
                    matches!(f.phase, CropPhase::Fallow | CropPhase::Harvested)
                }
                Job::Reap => f.phase == CropPhase::Ripe && f.previous_grain_resolved(),
                Job::PickUp(i) => {
                    f.phase == CropPhase::Harvested && f.grain.get(i) == Some(&Grain::Ground)
                }
                Job::Haul(i) => {
                    f.phase == CropPhase::Harvested && f.grain.get(i) == Some(&Grain::Carried)
                }
                Job::Rest => true,
            }
    }
}

#[derive(Clone, Copy)]
enum Part {
    Bed,
    Shelf,
    Crop,
    Seed,
    Sack(usize),
    Gift,
    Tax,
}
#[derive(Component)]
struct FarmPart(Site, Part);
#[derive(Resource)]
struct Colors {
    green: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
}

pub fn install(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync);
}
fn at(p: Vec2, offset: f32) -> Transform {
    Transform::from_xyz(p.x, crate::landscape::height(p) + offset, p.y)
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let bed = meshes.add(crate::art::softened_box(Vec3::ONE, 0.08));
    let soil = materials.add(Color::srgb(0.30, 0.20, 0.12));
    let wood = materials.add(Color::srgb(0.39, 0.26, 0.15));
    let crop = meshes.add(crate::art::cereal_plot(4, 9, 0.25, 0.33));
    let pigment = |base_color| StandardMaterial {
        base_color,
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.96,
        ..default()
    };
    let green = materials.add(pigment(Color::srgb(0.35, 0.53, 0.22)));
    let gold = materials.add(pigment(Color::srgb(0.88, 0.69, 0.35)));
    commands.insert_resource(Colors {
        green: green.clone(),
        gold,
    });
    let sack = meshes.add(crate::art::grain_sack());
    let cloth = materials.add(Color::srgb(0.62, 0.48, 0.29));
    for site in Site::ALL {
        let offset = site.offset();
        for row in 0..4 {
            let p = FIELD + offset + Vec2::new(0., row as f32 * 0.33 - 0.5);
            commands.spawn((
                Name::new(format!("{} soil", site.name())),
                Mesh3d(bed.clone()),
                MeshMaterial3d(soil.clone()),
                at(p, 0.035).with_scale(Vec3::new(2.4, 0.065, 0.29)),
                Visibility::Hidden,
                FarmPart(site, Part::Bed),
            ));
        }
        for (p, size, height) in [
            (SHELF, Vec3::new(1.45, 0.11, 0.63), 0.18),
            (SHELF - Vec2::X * 0.52, Vec3::new(0.15, 0.18, 0.49), 0.09),
            (SHELF + Vec2::X * 0.52, Vec3::new(0.15, 0.18, 0.49), 0.09),
        ] {
            commands.spawn((
                Name::new(format!("{} grain rack", site.name())),
                Mesh3d(bed.clone()),
                MeshMaterial3d(wood.clone()),
                at(p + offset, height).with_scale(size),
                Visibility::Hidden,
                FarmPart(site, Part::Shelf),
            ));
        }
        commands.spawn((
            Name::new(format!("{} barley", site.name())),
            Mesh3d(crop.clone()),
            MeshMaterial3d(green.clone()),
            at(FIELD + offset, 0.07),
            Visibility::Hidden,
            FarmPart(site, Part::Crop),
        ));
        let extra = [Part::Gift, Part::Tax]
            .into_iter()
            .filter(|part| site.is_lind() || matches!(part, Part::Gift));
        for part in (0..GRAIN_UNITS)
            .map(Part::Sack)
            .chain([Part::Seed])
            .chain(extra)
        {
            commands.spawn((
                Name::new(format!("{} household grain", site.name())),
                Mesh3d(sack.clone()),
                MeshMaterial3d(cloth.clone()),
                Transform::default(),
                Visibility::Hidden,
                FarmPart(site, part),
            ));
        }
    }
}
fn sync(
    s: Res<crate::simulation::Settlement>,
    colors: Res<Colors>,
    mut query: Query<(
        &FarmPart,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (&FarmPart(site, part), mut tr, mut vis, mut material) in &mut query {
        *vis = Visibility::Hidden;
        let Some(f) = s.independent_family(site) else {
            continue;
        };
        // Tax already delivered to a player remains a real surviving stock.
        // All other goods at the ruined independent farm are inaccessible.
        if f.aftermath.is_some() && !matches!(part, Part::Bed | Part::Tax) {
            continue;
        }
        let offset = site.offset();
        let held = f.position + Vec2::new(f.yaw.sin(), f.yaw.cos()) * 0.34;
        let location = match part {
            Part::Bed | Part::Shelf => {
                *vis = Visibility::Inherited;
                continue;
            }
            Part::Crop => {
                if matches!(f.farm.phase, CropPhase::Growing | CropPhase::Ripe) {
                    *vis = Visibility::Inherited;
                    tr.scale.y = 0.15 + f.farm.progress() * 0.85;
                    material.0 = if f.farm.progress() >= 0.8 {
                        colors.gold.clone()
                    } else {
                        colors.green.clone()
                    };
                }
                continue;
            }
            Part::Seed => match f.farm.seeds {
                Seed::Stored => Some((SHELF + offset - Vec2::X * 0.55, 0.35)),
                Seed::Carried => Some((held, 0.96)),
                Seed::Sown => None,
            },
            Part::Gift => (f.gift_stock() > 0).then_some((SHELF + offset + Vec2::X * 0.95, 0.14)),
            Part::Tax => {
                if let Some((p, y, scale)) = s.expansion.tax_pose() {
                    *vis = Visibility::Inherited;
                    *tr = at(p, y).with_scale(Vec3::splat(scale));
                }
                continue;
            }
            Part::Sack(i) => match f.farm.grain[i] {
                Grain::Ground => Some((ground_sack(i) + offset, 0.13)),
                Grain::Carried => Some((held, 0.96)),
                Grain::Home(_) => Some((shelf_sack(i) + offset, 0.35)),
                _ => None,
            },
        };
        if let Some((p, y)) = location {
            *vis = Visibility::Inherited;
            *tr = at(p, y).with_scale(Vec3::splat(0.72));
        }
    }
}

#[cfg(test)]
pub(crate) fn check_gift_visuals(world: &mut World, visible: Site, expected: bool) {
    let mut query = world.query::<(&FarmPart, &Transform, &Visibility)>();
    let mut count = 0;
    for (&FarmPart(site, part), transform, visibility) in query.iter(world) {
        if matches!(part, Part::Gift) {
            count += 1;
            let shown = site == visible && expected;
            assert_eq!(*visibility == Visibility::Inherited, shown);
            if shown {
                let p = SHELF + site.offset() + Vec2::X * 0.95;
                assert!(transform.translation.distance(at(p, 0.14).translation) < 0.001);
            }
        }
    }
    assert_eq!(count, Site::ALL.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_families_walk_and_replant_without_sharing_grain_or_clocks() {
        let mut cal = Calendar::default();
        let mut lind = Family::new(1);
        let mut alva = Family::new_at(Site::Alva, 1);
        let mut alva_carry = false;
        let mut distinct = false;
        for _ in 0..18000 {
            let growth = cal.advance(0.1);
            let old = alva.position;
            lind.advance(0.1, growth, &cal);
            alva.advance(0.1, growth, &cal);
            assert!(lind.valid(cal.year, &[]));
            assert!(alva.valid(cal.year, &[]), "{alva:?}");
            assert!(old.distance(alva.position) < 0.098);
            for id in SECOND_MEMBERS {
                let pose = alva.pose(id).unwrap();
                assert!(
                    crate::world::walkable(pose.position),
                    "{id} {:?}",
                    pose.position
                );
                assert!(lind.pose(id).is_none());
            }
            assert!(alva.pose(GROWER).is_none());
            alva_carry |= alva.farm.count(Grain::Carried) == 1;
            distinct |= lind.farm.phase != alva.farm.phase || lind.meals != alva.meals;
        }
        assert!(alva_carry && distinct && alva.farm.harvests >= 5 && alva.meals >= 12);
        assert_eq!(
            alva.meals,
            alva.farm.harvests.saturating_sub(1) * 3
                + alva.farm.count(Grain::Consumed(SECOND_GROWER)) as u64
        );
        let mut forged = alva.clone();
        forged.farm.grain[1] = Grain::Home(GROWER);
        assert!(!forged.valid(cal.year, &[]));
    }
    #[test]
    fn yard_and_work_routes_stay_clear_and_family_replants_with_real_seed() {
        let mut cal = Calendar::default();
        let mut f = Family::new(1);
        let mut saw_seed = false;
        let mut saw_sack = false;
        let mut max_pantry = 0;
        for _ in 0..18000 {
            let growth = cal.advance(0.1);
            let old = f.position;
            f.advance(0.1, growth, &cal);
            assert!(f.valid(cal.year, &[]), "{f:?}");
            assert!(old.distance(f.position) < 0.107);
            for id in MEMBERS {
                let p = f.pose(id).unwrap().position;
                assert!(crate::world::walkable(p), "{id} {p}");
            }
            saw_seed |= f.farm.seeds == Seed::Carried;
            saw_sack |= f.farm.count(Grain::Carried) == 1;
            max_pantry = max_pantry.max(f.pantry());
        }
        assert!(saw_seed && saw_sack && max_pantry >= 2);
        assert!(f.farm.harvests >= 5 && f.meals >= 12, "{f:?}");
        assert_eq!(
            f.farm.harvests.saturating_sub(1) * 3 + f.farm.count(Grain::Consumed(HOME)) as u64,
            f.meals
        );
        let mut forged = f.clone();
        forged.farm.grain[0] = Grain::Home(1);
        assert!(!forged.valid(cal.year, &[]));
        let mut forged = f.clone();
        forged.meals += 1;
        assert!(!forged.valid(cal.year, &[]));
    }
}
