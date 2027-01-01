//! An owned field uses the same grain and seed rules as the founding field.
//! Its sacks never enter the shared store or another household's inventory.
use super::{Family, SITES, Skill, door, id_for, pantry_position};
use crate::{
    farming::{CropPhase, Farm, GRAIN_UNITS, GrainLocation, SeedLocation},
    simulation::Settlement,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

// Plot geometry is derived from the permanent household slot, not the save.
pub(crate) const CENTERS: [Vec2; SITES.len()] = [
    Vec2::new(-16.15, 4.65),
    Vec2::new(-22.50, 1.80),
    Vec2::new(-27.05, -2.95),
    Vec2::new(14.25, 0.45),
    Vec2::new(25.20, -1.75),
    Vec2::new(31.15, 2.45),
    Vec2::new(37.30, -3.55),
    Vec2::new(42.45, -0.45),
];
pub(super) const WORK: [Vec2; SITES.len()] = [
    Vec2::new(-16.15, 3.78),
    Vec2::new(-22.50, 0.93),
    Vec2::new(-27.05, -3.82),
    Vec2::new(14.25, -0.42),
    Vec2::new(25.20, -2.62),
    Vec2::new(31.15, 1.58),
    Vec2::new(37.30, -4.42),
    Vec2::new(42.45, -1.32),
];
const HANDLING: f64 = 2.0;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
enum Job {
    #[default]
    Idle,
    FetchSeed,
    Sow,
    ReturnSeed,
    Reap,
    PickUp(usize),
    Haul(usize),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LocalField {
    pub farm: Farm,
    job: Job,
    elapsed: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    named_sowing: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    named_harvest: bool,
}

impl LocalField {
    fn seed_ready(&self) -> bool {
        matches!(self.farm.phase, CropPhase::Fallow | CropPhase::Harvested)
            && self.farm.seeds == SeedLocation::Stored
            && self.farm.previous_grain_resolved()
    }

    pub(super) fn queue_sowing(&mut self) -> bool {
        if self.named_sowing || !self.seed_ready() || self.job != Job::Idle {
            return false;
        }
        self.named_sowing = true;
        true
    }

    pub(super) fn queue_harvest(&mut self) -> bool {
        if self.named_harvest || !matches!(self.farm.phase, CropPhase::Growing | CropPhase::Ripe) {
            return false;
        }
        self.named_harvest = true;
        true
    }

    fn next_ground_grain(&self) -> Option<usize> {
        self.farm
            .grain
            .iter()
            .position(|g| *g == GrainLocation::Ground)
    }

    pub fn activity(&self) -> Option<&'static str> {
        Some(match self.job {
            Job::Idle => return None,
            Job::FetchSeed => "Fetching seed from their own pantry",
            Job::Sow => "Sowing their own field",
            Job::ReturnSeed => "Returning seed outside planting season",
            Job::Reap => "Reaping their own field",
            Job::PickUp(_) => "Picking up their own harvested grain",
            Job::Haul(_) => "Carrying their own grain home",
        })
    }

    pub(super) fn queued_work(&self, calendar: &crate::calendar::Calendar) -> Option<&'static str> {
        if self.named_sowing {
            return match self.job {
                Job::Idle | Job::ReturnSeed if calendar.can_sow() => Some("sow own field"),
                Job::Idle | Job::ReturnSeed => Some("sow when planting season opens"),
                _ => None,
            };
        }
        if !self.named_harvest {
            return None;
        }
        match (self.farm.phase, self.job) {
            (CropPhase::Growing, _) if calendar.season() == crate::calendar::Season::Winter => {
                Some("harvest after winter, when grain ripens")
            }
            (CropPhase::Growing, _) => Some("harvest when grain ripens"),
            (CropPhase::Ripe, Job::Idle) => Some("harvest own field"),
            (CropPhase::Harvested, Job::Idle) => Some("collect remaining grain"),
            // Current work is already shown as Now; do not repeat it below.
            _ => None,
        }
    }

    pub fn carrying(&self) -> bool {
        matches!(self.job, Job::Sow | Job::ReturnSeed | Job::Haul(_))
    }

    pub fn food(&self, home: u32) -> usize {
        self.farm.count(GrainLocation::Home(home))
    }

    pub(super) fn work(
        &mut self,
        f: &mut Family,
        slot: usize,
        dt: f64,
        s: &mut Settlement,
        grower: u32,
        gather_craft_or_gift_surplus: bool,
        blocked: &impl Fn(Vec2) -> bool,
    ) -> bool {
        let home = id_for(slot);
        if self.job == Job::Idle {
            if self.named_sowing && s.calendar.can_sow() {
                self.job = Job::FetchSeed;
            } else if self.named_harvest {
                self.job = match self.farm.phase {
                    CropPhase::Ripe => Job::Reap,
                    CropPhase::Harvested => {
                        Job::PickUp(self.next_ground_grain().expect("pending crop sacks"))
                    }
                    _ => return false,
                };
            } else if !s.household_routine || self.named_sowing {
                return false;
            } else if let Some(i) = self
                .farm
                .grain
                .iter()
                .position(|g| *g == GrainLocation::Ground)
                && (self.farm.seeds == SeedLocation::Sown
                    || (gather_craft_or_gift_surplus && self.food(home) < 2)
                    || self.food(home)
                        + s.farm.count(GrainLocation::Home(home))
                        + s.fishery.count(crate::fishing::FishLocation::Home(home))
                        == 0)
            {
                self.job = Job::PickUp(i);
            } else if self.farm.phase == CropPhase::Ripe && self.farm.previous_grain_resolved() {
                self.job = Job::Reap;
            } else if s.calendar.can_sow() && self.seed_ready() {
                self.job = Job::FetchSeed;
            } else {
                return false;
            }
        }
        let target = match self.job {
            Job::FetchSeed | Job::ReturnSeed | Job::Haul(_) => door(slot),
            Job::Sow | Job::Reap => WORK[slot],
            Job::PickUp(i) => grain_at(slot, i),
            Job::Idle => unreachable!(),
        };
        if !f.walk_to(target, dt, blocked) {
            return true;
        }
        self.elapsed += dt;
        let handling = if matches!(self.job, Job::Sow | Job::Reap)
            && f.has_foremost_skill(Skill::CropGrowing)
        {
            HANDLING * 0.8
        } else {
            HANDLING
        };
        if self.elapsed < handling {
            return true;
        }
        self.elapsed = 0.0;
        self.job = match self.job {
            Job::FetchSeed if s.calendar.can_sow() => {
                self.farm.seeds = SeedLocation::Carried;
                Job::Sow
            }
            Job::FetchSeed => Job::Idle,
            Job::ReturnSeed => {
                self.farm.seeds = SeedLocation::Stored;
                Job::Idle
            }
            Job::Sow if s.calendar.can_sow() => {
                self.farm.seeds = SeedLocation::Stored;
                assert!(self.farm.request_sow());
                self.farm.seeds = SeedLocation::Sown;
                self.farm.phase = CropPhase::Growing;
                if std::mem::take(&mut self.named_sowing) {
                    s.people.record(
                        grower,
                        s.calendar.date(),
                        crate::people::DeedKind::SowedOwnField,
                    );
                }
                Job::Idle
            }
            Job::Sow => Job::ReturnSeed,
            Job::Reap => {
                assert!(self.farm.request_reap() && self.farm.reap());
                if self.named_harvest {
                    s.people.record(
                        grower,
                        s.calendar.date(),
                        crate::people::DeedKind::ReapedOwnField,
                    );
                }
                Job::Idle
            }
            Job::PickUp(i) => {
                self.farm.grain[i] = GrainLocation::Carried;
                Job::Haul(i)
            }
            Job::Haul(i) => {
                if self.farm.seeds == SeedLocation::Sown {
                    self.farm.grain[i] = GrainLocation::Stored;
                    assert!(self.farm.save_committed_seed(i));
                } else {
                    self.farm.grain[i] = GrainLocation::Home(home);
                }
                if self.next_ground_grain().is_none() {
                    self.named_harvest = false;
                }
                Job::Idle
            }
            Job::Idle => unreachable!(),
        };
        true
    }

    pub fn valid(&self, home: u32) -> bool {
        let f = &self.farm;
        (!self.named_harvest
            || match f.phase {
                CropPhase::Growing | CropPhase::Ripe => true,
                CropPhase::Harvested => {
                    self.next_ground_grain().is_some() || matches!(self.job, Job::Haul(_))
                }
                _ => false,
            })
            && (!self.named_sowing
                || ((matches!(self.job, Job::Idle | Job::FetchSeed) && self.seed_ready())
                    || matches!(self.job, Job::Sow | Job::ReturnSeed)))
            && (0.0..HANDLING).contains(&self.elapsed)
            && (self.job != Job::Idle || self.elapsed == 0.0)
            && (0.0..=crate::farming::GROW_SECONDS).contains(&f.growth)
            && match f.phase {
                CropPhase::Fallow => {
                    f.harvests == 0
                        && f.growth == 0.0
                        && !f.grain.iter().any(|g| *g != GrainLocation::Unproduced)
                }
                CropPhase::SowOrdered => false,
                CropPhase::Growing => {
                    f.seeds == SeedLocation::Sown
                        && f.growth < crate::farming::GROW_SECONDS
                        && f.previous_grain_resolved()
                }
                CropPhase::Ripe => {
                    f.seeds == SeedLocation::Sown
                        && f.growth == crate::farming::GROW_SECONDS
                        && f.previous_grain_resolved()
                }
                CropPhase::Harvested => {
                    f.harvests > 0
                        && f.growth == crate::farming::GROW_SECONDS
                        && f.grain.iter().all(|g| *g != GrainLocation::Unproduced)
                }
            }
            && !f.harvest_ordered
            && !f.reserve_ordered
            && f.seed_batches_saved
                == if f.phase == CropPhase::Harvested && f.seeds == SeedLocation::Sown {
                    f.harvests.saturating_sub(1)
                } else {
                    f.harvests
                }
            && f.count(GrainLocation::SavedSeed)
                == usize::from(
                    f.harvests > 0
                        && !(f.phase == CropPhase::Harvested && f.seeds == SeedLocation::Sown),
                )
            && (f.seeds == SeedLocation::Carried) == matches!(self.job, Job::Sow | Job::ReturnSeed)
            && f.grain.iter().enumerate().all(|(i, g)| match *g {
                GrainLocation::Home(id)
                | GrainLocation::Consumed(id)
                | GrainLocation::Brewed(id) => id == home,
                GrainLocation::Carried => self.job == Job::Haul(i),
                GrainLocation::Stored | GrainLocation::Taxed => false,
                _ => true,
            })
            && match self.job {
                Job::FetchSeed => {
                    f.seeds == SeedLocation::Stored
                        && matches!(f.phase, CropPhase::Fallow | CropPhase::Harvested)
                        && f.previous_grain_resolved()
                }
                Job::Sow | Job::ReturnSeed => {
                    matches!(f.phase, CropPhase::Fallow | CropPhase::Harvested)
                        && f.previous_grain_resolved()
                }
                Job::Reap => f.phase == CropPhase::Ripe,
                Job::PickUp(i) => {
                    f.phase == CropPhase::Harvested
                        && f.grain.get(i) == Some(&GrainLocation::Ground)
                }
                Job::Haul(i) => {
                    f.phase == CropPhase::Harvested
                        && f.grain.get(i) == Some(&GrainLocation::Carried)
                }
                Job::Idle => true,
            }
    }
}

pub(super) fn grain_at(slot: usize, i: usize) -> Vec2 {
    WORK[slot] + Vec2::new((i as f32 - 1.5) * 0.43, 0.18)
}

enum Part {
    Bed,
    Plant,
    Seed,
    Sack(usize),
}

#[derive(Component)]
struct FieldVisual {
    slot: usize,
    part: Part,
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync);
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let bed = meshes.add(crate::art::softened_box(Vec3::ONE, 0.08));
    let soil = materials.add(Color::srgb(0.30, 0.20, 0.12));
    let crop = meshes.add(crate::art::cereal_plot(4, 9, 0.25, 0.33));
    let crop_material = |base_color| StandardMaterial {
        base_color,
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.96,
        ..default()
    };
    let green = materials.add(crop_material(Color::srgb(0.35, 0.53, 0.22)));
    let gold = materials.add(crop_material(Color::srgb(0.88, 0.69, 0.35)));
    commands.insert_resource(PlotColors {
        green: green.clone(),
        gold,
    });
    let sack = meshes.add(crate::art::grain_sack());
    let cloth = materials.add(Color::srgb(0.62, 0.48, 0.29));
    for (slot, center) in CENTERS.into_iter().enumerate() {
        for row in 0..4 {
            let at = center + Vec2::new(0., row as f32 * 0.33 - 0.5);
            let ground_rotation = if slot < 3 {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_arc(Vec3::Y, crate::landscape::normal(at))
            };
            commands.spawn((
                Mesh3d(bed.clone()),
                MeshMaterial3d(soil.clone()),
                FieldVisual {
                    slot,
                    part: Part::Bed,
                },
                Transform::from_xyz(at.x, crate::landscape::height(at) + 0.035, at.y)
                    .with_rotation(ground_rotation)
                    .with_scale(Vec3::new(2.40, 0.065, 0.29)),
                Visibility::Hidden,
            ));
        }
        let at = center - Vec2::Y * 0.005;
        commands.spawn((
            Mesh3d(crop.clone()),
            MeshMaterial3d(green.clone()),
            FieldVisual {
                slot,
                part: Part::Plant,
            },
            Transform::from_xyz(at.x, crate::landscape::height(at) + 0.07, at.y).with_rotation(
                if slot < 3 {
                    Quat::IDENTITY
                } else {
                    Quat::from_rotation_arc(Vec3::Y, crate::landscape::normal(at))
                },
            ),
            Visibility::Hidden,
        ));
        for part in (0..GRAIN_UNITS).map(Part::Sack).chain([Part::Seed]) {
            commands.spawn((
                Mesh3d(sack.clone()),
                MeshMaterial3d(cloth.clone()),
                Transform::default(),
                Visibility::Hidden,
                FieldVisual { slot, part },
            ));
        }
    }
}

#[derive(Resource)]
struct PlotColors {
    green: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
}

fn sync(
    s: Res<Settlement>,
    colors: Res<PlotColors>,
    mut query: Query<(
        &FieldVisual,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (visual, mut tr, mut visible, mut material) in &mut query {
        *visible = Visibility::Hidden;
        let slot = visual.slot;
        let Some((family, field)) = s
            .expansion
            .families
            .get(slot)
            .and_then(|f| f.field.as_ref().map(|field| (f, field)))
        else {
            continue;
        };
        let farm = &field.farm;
        let origin = family.position;
        let held = origin + Vec2::new(0.24, 0.19);
        let location = match visual.part {
            Part::Bed => {
                *visible = Visibility::Inherited;
                continue;
            }
            Part::Plant => {
                if matches!(farm.phase, CropPhase::Growing | CropPhase::Ripe) {
                    tr.scale.y = 0.15 + 0.85 * farm.progress();
                    let color = if farm.progress() >= 0.8 {
                        &colors.gold
                    } else {
                        &colors.green
                    };
                    if material.0 != *color {
                        material.0 = color.clone();
                    }
                    *visible = Visibility::Inherited;
                }
                continue;
            }
            Part::Seed => match farm.seeds {
                SeedLocation::Stored => {
                    Some((pantry_position(id_for(slot), 3) - Vec2::X * 0.25, 0.19))
                }
                SeedLocation::Carried => Some((held, 0.88)),
                SeedLocation::Sown => None,
            },
            Part::Sack(i) => match farm.grain[i] {
                GrainLocation::Ground => Some((grain_at(slot, i), 0.13)),
                GrainLocation::Carried => Some((held, 0.88)),
                GrainLocation::Home(id) => Some((pantry_position(id, i), 0.19)),
                GrainLocation::Brewing(id) => s.expansion.grain_pose(id),
                GrainLocation::GiftCarried(id) => s.expansion.gift_sack_pose(slot, i, id),
                _ => None,
            },
        };
        if let Some((at, offset)) = location {
            *visible = Visibility::Inherited;
            tr.translation = Vec3::new(at.x, crate::landscape::height(at) + offset, at.y);
            tr.scale = Vec3::splat(0.82);
        }
    }
}
