//! Deterministic presentation poses from the real task, cargo and saved world clock.
use crate::{
    fishing::CoastalTask as C,
    simulation::{Settlement, Task, Worker},
};
use bevy::prelude::*;
pub fn walking(task: Task) -> bool {
    if let Task::NewHome(_, phase) = task {
        return phase.walking();
    }
    matches!(
        task,
        Task::ToPlant
            | Task::ToCrewRest
            | Task::ToTree
            | Task::FromWoodland
            | Task::ToLog
            | Task::ToStockpile
            | Task::ToSite
            | Task::ToFarmGateway
            | Task::ToSeedStore
            | Task::ToField
            | Task::DeliveringGrain
            | Task::FromField
            | Task::ToPastureGateway
            | Task::ToPastureEdge
            | Task::ToPasture
            | Task::ToSheep
            | Task::ToWool
            | Task::FromPasture
            | Task::FromPastureEdge
            | Task::DeliveringWool
            | Task::ToFoodStore
            | Task::ToHome
            | Task::FromHome
            | Task::ToFuelStore
            | Task::ToFuelHome
            | Task::ToTradeStore
            | Task::ToTrader
            | Task::ToCollectPaidSalt
            | Task::FromTrader
            | Task::BoothSupport(
                crate::simulation::booth_support::Phase::Fetch
                    | crate::simulation::booth_support::Phase::Carry
            )
            | Task::Coastal(
                C::ToExportPile
                    | C::ToBoat
                    | C::ReturnFromBoat
                    | C::ToFishingSpot
                    | C::ToFishingPier
                    | C::BoardFishingBoat
                    | C::LandCatch
                    | C::ReturningFresh
                    | C::ToBrineStore
                    | C::ToTableWithSalt
                    | C::BackForRaw
                    | C::ToTableWithRaw
                    | C::BackWithPreserved
                    | C::ToPickPreserved
                    | C::ToMealStore
                    | C::ToFishHome
            )
    )
}
// A short log lies lengthwise on the +X shoulder. All renderers use the same
// body-local centre, axis and forward grip, not a compass-fixed offset.
pub(crate) const LOG_RADIUS: f32 = 0.12;
pub(crate) const LOG_LENGTH: f32 = 0.85;
const LOG_CENTRE: Vec3 = Vec3::new(0.25, 1.48, 0.12);
pub(crate) const LOG_GRIP: Vec3 = Vec3::new(0.32, 1.39, 0.31);
pub(crate) const LOG_ELBOW: Vec3 = Vec3::new(0.32, 0.89, 0.05);
pub(crate) const WORKER_ROOT_HEIGHT: f32 = 0.7;

pub(crate) fn carried_log(feet: Vec3, facing: Quat) -> Transform {
    Transform::from_translation(feet + facing * LOG_CENTRE)
        .with_rotation(facing * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
}

pub(crate) fn bent_log_arm(shoulder: Vec3, upper: f32, lower: f32) -> (Quat, Quat) {
    let (joint, hand) = crate::character_motion::two_bone(
        shoulder,
        shoulder + Vec3::NEG_Y * upper,
        shoulder + Vec3::NEG_Y * (upper + lower),
        LOG_GRIP,
        LOG_ELBOW,
    )
    .expect("finite arm and timber grip");
    let arm = Quat::from_rotation_arc(Vec3::NEG_Y, (joint - shoulder).normalize());
    let forearm = Quat::from_rotation_arc(Vec3::NEG_Y, (hand - joint).normalize());
    (arm, arm.inverse() * forearm)
}

fn cargo(w: &Worker, s: &Settlement) -> Option<Vec3> {
    if w.carrying_grain.is_some()
        || w.carrying_wool.is_some()
        || w.carrying_salt.is_some()
        || w.carrying_fish.is_some()
        || (w.id == 1 && s.farm.seeds == crate::farming::SeedLocation::Carried)
    {
        Some(Vec3::new(0.3, 0.10, 0.))
    } else {
        None
    }
}
pub fn pose(w: &Worker, s: &Settlement, seconds: f64, side: f32, arm: bool) -> (Quat, Vec3) {
    let cycle = (seconds as f32 * 7.5 + w.id as f32 * 0.7).sin() * side;
    let smithing = s.expansion.smithy_pose(w.id);
    let walking = smithing.map_or(walking(w.task), |p| p.stride.abs() > 0.0001);
    if !arm {
        return (
            Quat::from_rotation_x(if walking { cycle * 0.60 } else { 0. }),
            Vec3::ONE,
        );
    }
    if (w.carrying.is_some() || s.expansion.smithy_carries_log(w.id)) && side > 0. {
        let shoulder = Vec3::new(side * 0.285, 0.34, 0.02);
        let delta = LOG_GRIP - Vec3::Y * WORKER_ROOT_HEIGHT - shoulder;
        return (
            Quat::from_rotation_arc(Vec3::NEG_Y, delta.normalize()),
            Vec3::new(1., delta.length() / 0.41, 1.),
        );
    }
    let cargo_local = if s.expansion.smithy_carrying(w.id) && !s.expansion.smithy_carries_log(w.id)
    {
        Some(Vec3::new(0.26, 0.93 - WORKER_ROOT_HEIGHT, 0.32))
    } else {
        cargo(w, s).map(|p| Quat::from_rotation_y(-w.facing) * p)
    };
    if let Some(local) = cargo_local {
        let shoulder = Vec3::new(side * 0.285, 0.34, 0.02);
        let delta = local + Vec3::new(side * 0.08, 0., 0.) - shoulder;
        let length = (delta.length() / 0.41).clamp(0.60, 1.15);
        return (
            Quat::from_rotation_arc(Vec3::NEG_Y, delta.normalize_or_zero()),
            Vec3::new(1., length, 1.),
        );
    }
    let action = match w.task {
        Task::Felling => {
            if side > 0. {
                -0.8 + (seconds as f32 * 9.).sin() * 0.55
            } else {
                -0.2
            }
        }
        Task::Planting
        | Task::Reaping
        | Task::Sowing
        | Task::Shearing
        | Task::PreparingSeeds
        | Task::BoothSupport(crate::simulation::booth_support::Phase::Fit)
        | Task::Coastal(C::Salting) => -0.65 + (seconds as f32 * 5.).sin() * 0.16,
        Task::Coastal(C::Fishing | C::FishingAfloat) => -0.48 + (seconds as f32 * 2.).sin() * 0.10,
        _ if s.expansion.workshop_elapsed(w.id).is_some() => {
            -0.65 + (seconds as f32 * 5.).sin() * 0.16
        }
        _ if walking => -cycle * 0.30,
        _ => 0.,
    };
    (
        Quat::from_rotation_z(side * 0.13) * Quat::from_rotation_x(action),
        Vec3::ONE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walking_swings_opposite_legs_and_loaded_arms_reach_towards_real_cargo() {
        let mut w = Worker::default();
        let s = Settlement::default();
        w.task = Task::ToTree;
        let left = pose(&w, &s, 0.17, -1., false).0;
        let right = pose(&w, &s, 0.17, 1., false).0;
        assert!((left * right).abs_diff_eq(Quat::IDENTITY, 0.00001));
        assert_ne!(left, Quat::IDENTITY);
        w.task = Task::Felling;
        assert_eq!(pose(&w, &s, 0.17, 1., false).0, Quat::IDENTITY);
        assert_ne!(
            pose(&w, &s, 0.17, 1., true).0,
            pose(&w, &s, 0.31, 1., true).0
        );
        for kind in 1..5 {
            let mut w = Worker::default();
            w.task = Task::ToStockpile;
            w.facing = 1.1;
            match kind {
                1 => w.carrying_grain = Some(0),
                2 => w.carrying_wool = Some(0),
                3 => w.carrying_salt = Some(0),
                _ => w.carrying_fish = Some(0),
            }
            let saved = serde_json::to_vec(&w).unwrap();
            let restored: Worker = serde_json::from_slice(&saved).unwrap();
            for side in [-1., 1.] {
                let (rotation, scale) = pose(&w, &s, 123.25, side, true);
                assert!(rotation.is_finite() && scale.is_finite());
                assert!((0.60..=1.15).contains(&scale.y));
                let delta = Quat::from_rotation_y(-w.facing) * cargo(&w, &s).unwrap()
                    + Vec3::new(side * 0.08, 0., 0.)
                    - Vec3::new(side * 0.285, 0.34, 0.02);
                assert!((rotation * Vec3::NEG_Y).dot(delta.normalize()) > 0.9999);
                assert_eq!(
                    pose(&w, &s, 123.25, side, true),
                    pose(&restored, &s, 123.25, side, true)
                );
                assert_eq!(
                    pose(&w, &s, 123.25, side, true),
                    pose(&w, &s, 234.0, side, true)
                );
            }
        }
    }
    #[test]
    fn shoulder_log_and_bent_grip_turn_together_on_every_heading() {
        let shoulder = Vec3::new(0.254, 1.20, 0.);
        let (arm, forearm) = bent_log_arm(shoulder, 0.24, 0.23);
        let elbow = shoulder + arm * (Vec3::NEG_Y * 0.24);
        let hand = elbow + arm * forearm * (Vec3::NEG_Y * 0.23);
        assert!(hand.abs_diff_eq(LOG_GRIP, 0.0001));
        assert!(elbow.y < shoulder.y && hand.y > elbow.y);
        assert!(hand.z > shoulder.z && elbow.z > -0.02);
        for i in 0..16 {
            let r = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 16.);
            let feet = Vec3::new(4., 0.31, -8.);
            let t = carried_log(feet, r);
            let log_axis = t.rotation * Vec3::Y;
            assert!(log_axis.abs_diff_eq(r * Vec3::Z, 0.0001));
            let offset = feet + r * hand - t.translation;
            let along = offset.dot(log_axis);
            assert!(along > 0. && along < LOG_LENGTH * 0.5);
            let radius = (offset - log_axis * along).length();
            assert!((radius - LOG_RADIUS).abs() < 0.01);
        }
    }

    #[test]
    fn older_resident_saves_default_facing_without_changing_job_or_cargo() {
        let mut w = Worker::default();
        w.facing = 2.0;
        w.carrying_wool = Some(2);
        w.task = Task::DeliveringWool;
        let mut old = serde_json::to_value(&w).unwrap();
        old.as_object_mut().unwrap().remove("facing");
        let restored: Worker = serde_json::from_value(old).unwrap();
        assert_eq!(restored.facing, 0.0);
        assert_eq!(restored.carrying_wool, Some(2));
        assert_eq!(restored.task, Task::DeliveringWool);
    }
}
