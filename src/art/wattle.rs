use super::{join_detail, surface, tinted_rod};
use crate::{landscape::height, world::noise};
use bevy::prelude::*;

pub(crate) fn wattle(edges: &[(Vec2, Vec2, u32)]) -> Mesh {
    let mut mesh = None;
    for (panel, &(start, end, gaps)) in edges.iter().enumerate() {
        let seed = 43_800 + panel as u32 * 127;
        let dir = (end - start).normalize();
        let outward = Vec2::new(-dir.y, dir.x);
        let posts: Vec<f32> = (0..=gaps)
            .map(|i| {
                let t = i as f32 / gaps as f32;
                if i == 0 || i == gaps {
                    t
                } else {
                    t + (noise(seed + i) - 0.5) * 0.048
                }
            })
            .collect();
        for (i, &t) in posts.iter().enumerate() {
            if panel != 0 && i == 0 {
                continue; // Neighbouring runs use one shared corner stake.
            }
            let p = start.lerp(end, t);
            join_detail(&mut mesh, stake(p, seed + 3 * i as u32 + 13));
        }
        for row in 0..9 {
            let key = seed + row * 7 + 41;
            let row_y = 0.13 + row as f32 * 0.066;
            let mut rod = Vec::new();
            let point = |t: f32, wrap: f32| {
                let sway = 0.063 * wrap;
                let p = start.lerp(end, t) + outward * sway;
                Vec3::new(
                    p.x,
                    height(p)
                        + row_y
                        + 0.013 * (t * 13. + noise(key) * 5.).sin()
                        + 0.008 * (t * 27. + row as f32).cos(),
                    p.y,
                )
            };
            let sign = if (row + panel as u32) % 2 == 0 {
                1.
            } else {
                -1.
            };
            let tail = 0.046 / start.distance(end);
            rod.push(point(-tail, sign));
            for (i, pair) in posts.windows(2).enumerate() {
                let side = if i % 2 == 0 { sign } else { -sign };
                for step in 0..8 {
                    let u = step as f32 / 8.;
                    rod.push(point(
                        pair[0] + (pair[1] - pair[0]) * u,
                        side * (u * std::f32::consts::PI).cos(),
                    ));
                }
            }
            let last = if gaps % 2 == 0 { sign } else { -sign };
            rod.push(point(1., last));
            rod.push(point(1. + tail, last));
            let tone = 0.78 + noise(key + 2) * 0.37;
            join_detail(
                &mut mesh,
                tinted_rod(
                    &rod,
                    0.019 + noise(key + 4) * 0.008,
                    [0.285 * tone, 0.195 * tone, 0.108 * tone, 1.],
                ),
            );
        }
    }
    mesh.expect("three woven panels")
}

fn stake(p: Vec2, seed: u32) -> Mesh {
    let bark = 0.76 + noise(seed) * 0.39;
    let base = height(p) - 0.035;
    let top = base + 0.88 + noise(seed + 1) * 0.14;
    let lean = Vec2::new(noise(seed + 2) - 0.5, noise(seed + 3) - 0.5) * 0.045;
    // Last two rings close the end grain; bark has an uneven outline and a slight taper.
    let rings = [
        (0., 0.064),
        (0.19, 0.059),
        (0.66, 0.056),
        (0.96, 0.052),
        (1., 0.044),
        (1., 0.001),
    ];
    surface(
        rings.len() - 1,
        9,
        |u, v| {
            let i = (u * (rings.len() - 1) as f32).min(rings.len() as f32 - 1.00001);
            let (y0, r0) = rings[i as usize];
            let (y1, r1) = rings[i as usize + 1];
            let along = y0 + (y1 - y0) * i.fract();
            let a = v * std::f32::consts::TAU;
            let radius = (r0 + (r1 - r0) * i.fract())
                * (1. + 0.10 * (a * 3. + seed as f32).sin() + 0.06 * (a * 5.).cos());
            Vec3::new(
                p.x + lean.x * along + a.cos() * radius,
                base + along * (top - base) + along * a.sin() * radius * 0.3,
                p.y + lean.y * along + a.sin() * radius,
            )
        },
        |u, v| {
            let grain = bark * (0.88 + 0.11 * (v * 34. + seed as f32).sin());
            if u > 0.85 {
                [0.32 * grain, 0.225 * grain, 0.13 * grain, 1.]
            } else {
                [0.185 * grain, 0.124 * grain, 0.073 * grain, 1.]
            }
        },
        false,
    )
}
