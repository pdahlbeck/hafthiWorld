//! Shared, deterministic stop-and-go pasture motion, sampled in simulation time.
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const TURN_SECONDS: f64 = 2.0;

pub struct Patch {
    pub at: Vec2,
    pub eat_for: f64,
}

impl Patch {
    pub const fn new(x: f32, z: f32, eat_for: f64) -> Self {
        Self {
            at: Vec2::new(x, z),
            eat_for,
        }
    }
}

pub struct Pose {
    pub position: Vec2,
    pub yaw: f32,
    pub step: f32,
    pub head_down: f32,
}

fn heading(delta: Vec2) -> f32 {
    delta.x.atan2(delta.y)
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn duration(patches: &[Patch], i: usize, speed: f32) -> f64 {
    f64::from(patches[i].at.distance(patches[(i + 1) % patches.len()].at) / speed)
}

pub fn sample(patches: &[Patch], speed: f32, seconds: f64) -> Pose {
    let cycle: f64 = patches
        .iter()
        .enumerate()
        .map(|(i, p)| p.eat_for + TURN_SECONDS + duration(patches, i, speed))
        .sum();
    let mut time = seconds.rem_euclid(cycle);
    for (i, p) in patches.iter().enumerate() {
        let next = patches[(i + 1) % patches.len()].at;
        let last = patches[(i + patches.len() - 1) % patches.len()].at;
        let arriving = heading(p.at - last);
        let departing = heading(next - p.at);
        if time < p.eat_for {
            let neck = ease(time as f32 * 1.3) * ease((p.eat_for - time) as f32 * 1.3);
            return Pose {
                position: p.at,
                yaw: arriving,
                step: 0.0,
                head_down: neck * (0.87 + 0.10 * (time as f32 * 2.0).sin()),
            };
        }
        time -= p.eat_for;
        if time < TURN_SECONDS {
            let shortest = (departing - arriving + PI).rem_euclid(TAU) - PI;
            return Pose {
                position: p.at,
                yaw: arriving + shortest * ease((time / TURN_SECONDS) as f32),
                step: (time as f32 * TAU).sin() * 0.09,
                head_down: 0.0,
            };
        }
        time -= TURN_SECONDS;
        let walk = duration(patches, i, speed);
        if time < walk || i + 1 == patches.len() {
            let progress = (time / walk).clamp(0.0, 1.0) as f32;
            return Pose {
                position: p.at.lerp(next, progress),
                yaw: departing,
                step: (time as f32 * 7.0).sin()
                    * 0.36
                    * ease(progress * 6.0)
                    * ease((1.0 - progress) * 6.0),
                head_down: 0.0,
            };
        }
        time -= walk;
    }
    unreachable!("nonempty grazing route");
}
