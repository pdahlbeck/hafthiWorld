//! Render-only wear at existing village approaches. No terrain or walking changes.
use crate::{expansion, farming::FIELD_CENTER, homestead, simulation::STOCKPILE, trade};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const MIN: Vec2 = Vec2::new(-29., -12.);
const MAX: Vec2 = Vec2::new(45., 8.);
const WIDTH: u32 = 1024;
const HEIGHT: u32 = 280;
const PIER: Vec2 = Vec2::new(-7., 6.6);
const BOOTH_TURN: Vec2 = Vec2::new(-4.95, 4.12);
const YARD: Vec2 = Vec2::new(2., 3.15);

struct Trail<const N: usize> {
    nodes: [Vec2; N],
    spread: f32,
}
impl<const N: usize> Trail<N> {
    fn wear(&self, p: Vec2) -> f32 {
        trail_wear(&self.nodes, self.spread, p)
    }
}
fn trail_wear(nodes: &[Vec2], spread: f32, p: Vec2) -> f32 {
    let d = nodes
        .windows(2)
        .map(|pair| crate::landscape::distance_to_segment(p, pair[0], pair[1]))
        .fold(f32::INFINITY, f32::min);
    // Uneven, contiguous worn centres, with low-frequency broken grassy edges.
    let width =
        spread + 0.075 * (p.x * 2.2 + p.y * 1.37).sin() + 0.040 * (p.x * 7.3 - p.y * 5.2).sin();
    1. - crate::landscape::smooth(width * 0.32, width, d)
}
const PIER_WALK: Trail<6> = Trail {
    nodes: [
        PIER,
        Vec2::new(-6.12, 6.46),
        Vec2::new(-5.18, 6.17),
        Vec2::new(-5.23, 4.92),
        trade::TRADE_WORK,
        BOOTH_TURN,
    ],
    spread: 0.71,
};
const YARD_WALK: Trail<5> = Trail {
    nodes: [
        BOOTH_TURN,
        Vec2::new(-3.9, 3.63),
        STOCKPILE,
        Vec2::new(-0.2, 3.18),
        YARD,
    ],
    spread: 0.82,
};
const WEST_WALK: Trail<6> = Trail {
    nodes: [
        BOOTH_TURN,
        Vec2::new(-5.05, 3.5),
        Vec2::new(-6.35, 2.97),
        Vec2::new(-7.59, 2.68),
        Vec2::new(-8.98, 3.01),
        homestead::GATE,
    ],
    spread: 0.78,
};
const FIELD_WALK: Trail<4> = Trail {
    nodes: [
        YARD,
        Vec2::new(3.43, 3.18),
        Vec2::new(4.4, 3.45),
        Vec2::new(FIELD_CENTER.x - 1.42, FIELD_CENTER.y - 0.89),
    ],
    spread: 0.63,
};
const WOODLAND_WALK: Trail<4> = Trail {
    nodes: [
        STOCKPILE,
        Vec2::new(-2.87, 1.2),
        Vec2::new(-3.54, -0.75),
        Vec2::new(-4.5, -3.),
    ],
    spread: 0.49,
};

pub(super) fn public_wear(p: Vec2) -> f32 {
    PIER_WALK
        .wear(p)
        .max(YARD_WALK.wear(p))
        .max(WEST_WALK.wear(p))
        .max(FIELD_WALK.wear(p))
        .max(WOODLAND_WALK.wear(p))
}

fn approaches() -> [Trail<5>; 4] {
    [
        Trail {
            nodes: [
                homestead::GATE,
                Vec2::new(-10.14, 2.08),
                Vec2::new(-10.3, 0.92),
                Vec2::new(-10.76, -0.02),
                homestead::DOOR,
            ],
            spread: 0.68,
        },
        Trail {
            nodes: [
                homestead::GATE,
                Vec2::new(-11.49, 3.12),
                Vec2::new(-13.55, 2.67),
                Vec2::new(-15.13, 2.49),
                expansion::door(0),
            ],
            spread: 0.74,
        },
        Trail {
            nodes: [
                expansion::door(0),
                Vec2::new(-18.24, 2.05),
                Vec2::new(-18.99, 0.53),
                Vec2::new(-19.89, -1.02),
                expansion::door(1),
            ],
            spread: 0.73,
        },
        Trail {
            nodes: [
                expansion::door(1),
                Vec2::new(-22.8, -1.58),
                Vec2::new(-24.08, -2.74),
                Vec2::new(-25.05, -4.43),
                expansion::door(2),
            ],
            spread: 0.72,
        },
    ]
}

pub(crate) fn enabled(settlement: &crate::simulation::Settlement) -> Vec4 {
    let second = settlement.homestead.complete;
    let active = |i: usize| {
        settlement
            .expansion
            .families
            .get(i)
            .is_some_and(|f| f.phase == expansion::Phase::Settled)
    };
    Vec4::new(
        u8::from(second) as f32,
        u8::from(second && active(0)) as f32,
        u8::from(second && active(0) && active(1)) as f32,
        u8::from(second && active(0) && active(1) && active(2)) as f32,
    )
}

// Plan visible approaches to the new east-meadow doors, avoiding both
// present and future footprints and crops. These wear masks are visual only.
fn extra_approaches() -> [Vec<Vec2>; 5] {
    std::array::from_fn(|i| {
        let dest = expansion::door(i + 3);
        let blocked = |p: Vec2| {
            expansion::SITES.iter().any(|q| {
                let d = (p - *q).abs();
                d.x < 1.8 && d.y < 2.3
            }) || expansion::fields::CENTERS
                .iter()
                .chain([&FIELD_CENTER])
                .any(|q| {
                    let d = (p - *q).abs();
                    d.x < 1.45 && d.y < 0.88
                })
        };
        let mut route = crate::woodland::Route::plan_avoiding(YARD, dest, blocked)
            .expect("reachable east-meadow door");
        let mut nodes = vec![YARD];
        while let Some(p) = route.next() {
            if nodes.last() != Some(&p) {
                if nodes.len() >= 2 {
                    let a = nodes[nodes.len() - 2];
                    let b = nodes[nodes.len() - 1];
                    if (b - a).normalize_or_zero().dot((p - b).normalize_or_zero()) > 0.99999 {
                        nodes.pop();
                    }
                }
                nodes.push(p);
            }
            route.arrive();
        }
        nodes
    })
}
pub(crate) fn enabled_extra(s: &crate::simulation::Settlement) -> (Vec4, f32) {
    let active = |i| {
        s.expansion
            .families
            .get(i)
            .is_some_and(|f: &expansion::Family| f.phase == expansion::Phase::Settled) as u8
            as f32
    };
    (
        Vec4::new(active(3), active(4), active(5), active(6)),
        active(7),
    )
}
pub(super) fn texture() -> Image {
    let approaches = approaches();
    let extra = extra_approaches();
    let mut bytes = vec![0; (WIDTH * HEIGHT * 4 * 3) as usize];
    let layer_size = (WIDTH * HEIGHT * 4) as usize;
    for z in 1..HEIGHT - 1 {
        for x in 1..WIDTH - 1 {
            let uv = (Vec2::new(x as f32, z as f32) + 0.5) / Vec2::new(WIDTH as f32, HEIGHT as f32);
            let p = MIN + uv * (MAX - MIN);
            let index = ((z * WIDTH + x) * 4) as usize;
            let encode = |wear: f32| (wear * 255.).round() as u8;
            bytes[index] = encode(public_wear(p));
            for (i, trail) in approaches.iter().enumerate() {
                bytes[index + if i == 3 { layer_size } else { i + 1 }] = encode(trail.wear(p));
            }
            for (i, nodes) in extra.iter().enumerate() {
                let offset = if i < 3 {
                    layer_size + i + 1
                } else {
                    2 * layer_size + i - 3
                };
                bytes[index + offset] = encode(trail_wear(nodes, 0.66 + 0.025 * i as f32, p));
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 3,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

/// World origin and reciprocal extent for the fragment shader.
pub(super) fn bounds() -> Vec4 {
    let inv = (MAX - MIN).recip();
    Vec4::new(MIN.x, MIN.y, inv.x, inv.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_landing_and_each_door_stay_connected_over_dry_passable_ground() {
        let lanes = approaches();
        for nodes in [
            &PIER_WALK.nodes[..],
            &YARD_WALK.nodes,
            &WEST_WALK.nodes,
            &FIELD_WALK.nodes,
            &WOODLAND_WALK.nodes,
            &lanes[0].nodes,
            &lanes[1].nodes,
            &lanes[2].nodes,
            &lanes[3].nodes,
        ] {
            for pair in nodes.windows(2) {
                for step in 0..=80 {
                    let p = pair[0].lerp(pair[1], step as f32 / 80.);
                    assert!(crate::world::walkable(p), "trail through obstacle at {p:?}");
                    for centre in expansion::SITES {
                        let d = (p - centre).abs();
                        assert!(d.x >= 1.6 || d.y >= 2.1, "trail through home at {p:?}");
                    }
                }
            }
        }
        for (i, nodes) in extra_approaches().iter().enumerate() {
            assert_eq!(nodes.last().copied(), Some(expansion::door(i + 3)));
            for pair in nodes.windows(2) {
                for step in 0..=80 {
                    let p = pair[0].lerp(pair[1], step as f32 / 80.);
                    assert!(crate::world::walkable(p));
                    assert!(expansion::SITES.iter().all(|q| {
                        let d = (p - q).abs();
                        d.x >= 1.6 || d.y >= 2.1
                    }));
                }
            }
        }
        assert_eq!(WEST_WALK.nodes[5], lanes[0].nodes[0]);
        assert_eq!(WEST_WALK.nodes[5], lanes[1].nodes[0]);
        assert_eq!(lanes[1].nodes[4], lanes[2].nodes[0]);
        assert_eq!(lanes[2].nodes[4], lanes[3].nodes[0]);
    }

    #[test]
    fn mask_does_not_bleed_into_sea_or_closed_farm_branches() {
        let bytes = texture().data.unwrap();
        let stride = (WIDTH * 4) as usize;
        assert!(bytes[..stride].iter().all(|v| *v == 0));
        assert!(bytes[bytes.len() - stride..].iter().all(|v| *v == 0));
        assert_eq!(public_wear(Vec2::new(-7., 7.75)), 0.);
        let mut settlement = crate::simulation::Settlement::default();
        assert_eq!(enabled(&settlement), Vec4::ZERO);
        settlement.homestead.complete = true;
        assert_eq!(enabled(&settlement), Vec4::X);
        let mut old: crate::simulation::Settlement =
            serde_json::from_value(serde_json::to_value(&settlement).unwrap()).unwrap();
        old.homestead.complete = false;
        assert_eq!(enabled(&old), Vec4::ZERO);
    }
}
