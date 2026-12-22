//! Drawn reedwork, not a reconstruction. All coordinates follow the shared
//! thatch envelope; only the silhouette and finish of the completed roof vary.
use super::{join_detail, roof_height, surface, tinted_rod};
use bevy::{mesh::VertexAttributeValues, prelude::*};

struct Profile {
    edge: f32,
    depth: f32,
    bow: f32,
    battens: &'static [f32],
    end_lift: f32,
}
const PROFILES: [Profile; 9] = [
    Profile {
        edge: 0.7,
        depth: 0.21,
        bow: 0.8,
        battens: &[-2.69, -1.90, -0.78, 0.57, 1.68, 2.71],
        end_lift: 0.20,
    },
    Profile {
        edge: 1.8,
        depth: 0.26,
        bow: 1.6,
        battens: &[-2.63, -1.28, 0.02, 1.32, 2.64],
        end_lift: 0.07,
    },
    Profile {
        edge: 3.1,
        depth: 0.17,
        bow: 2.2,
        battens: &[-2.69, -1.85, -0.98, 0.15, 1.03, 1.91, 2.69],
        end_lift: 0.30,
    },
    Profile {
        edge: 4.7,
        depth: 0.29,
        bow: 3.6,
        battens: &[-2.60, -1.48, -0.51, 0.80, 2.64],
        end_lift: 0.13,
    },
    Profile {
        edge: 5.3,
        depth: 0.24,
        bow: 4.1,
        battens: &[-2.65, -1.62, -0.34, 0.94, 1.90, 2.65],
        end_lift: 0.16,
    },
    Profile {
        edge: 6.1,
        depth: 0.27,
        bow: 5.1,
        battens: &[-2.68, -1.22, 0.22, 1.58, 2.68],
        end_lift: 0.11,
    },
    Profile {
        edge: 7.4,
        depth: 0.20,
        bow: 6.3,
        battens: &[-2.65, -1.82, -0.72, 0.50, 1.52, 2.65],
        end_lift: 0.22,
    },
    Profile {
        edge: 8.6,
        depth: 0.25,
        bow: 7.4,
        battens: &[-2.70, -1.40, -0.15, 1.19, 2.70],
        end_lift: 0.10,
    },
    Profile {
        edge: 9.7,
        depth: 0.23,
        bow: 8.8,
        battens: &[-2.68, -1.72, -0.82, 0.26, 1.38, 2.68],
        end_lift: 0.19,
    },
];

impl Profile {
    fn top(&self, x: f32, z: f32) -> Vec3 {
        let span = (x.abs() / 2.14).clamp(0., 1.);
        let ripple =
            (z * 16. + self.edge + x).sin() * 0.020 + (z * 4.5 + self.bow - x * 1.4).sin() * 0.045;
        Vec3::new(
            x + x.signum() * span.powi(7) * ripple,
            roof_height(x, z)
                + ripple * span.powi(4)
                + (z * 1.15 + self.bow).sin() * 0.030 * (1. - span)
                + (span * 22. + z * 0.8 + self.edge).sin().powi(6) * 0.021 * span,
            z,
        )
    }

    fn edge(&self, x: f32, z: f32, drop: f32) -> Vec3 {
        let mut p = self.top(x, z);
        let ragged =
            0.036 * (z * 50. + x * 19. + self.edge).sin() + 0.023 * (z * 13. + x * 39.).sin();
        let tuck = drop * 0.10 - (drop * 2. * std::f32::consts::PI).sin() * 0.034;
        p.y -= drop * (self.depth + ragged);
        p.x -= x.signum() * tuck * (x.abs() / 2.14).powi(3);
        p.z -= z.signum() * tuck * (z.abs() / 2.85).powi(8);
        p
    }
}

fn shade(value: f32) -> [f32; 4] {
    [value, value * 0.97, value * 0.92, 1.]
}

pub(crate) fn small_thatch(site: usize) -> [Mesh; 3] {
    let p = &PROFILES[site];
    let mut reeds = Some(surface(
        64,
        112,
        |u, v| p.top((u - 0.5) * 4.28, (v - 0.5) * 5.7),
        |u, v| {
            let streak = (v * 34. + p.edge).sin() * (v * 11. - u * 2.).cos();
            let course = ((u - 0.5).abs() * 54. + v * 0.8 + p.edge).sin();
            shade(0.93 + 0.075 * streak - 0.075 * course.max(0.).powi(6))
        },
        true,
    ));
    for side in [-1., 1.] {
        // Four shared edge rows cup inward at the underside. The shade breaks
        // suggest overlapping courses, rather than a square extruded slab.
        let grain = |drop: f32, v: f32| {
            shade(
                0.84 + 0.12 * (v * 167. + p.edge).sin() * (v * 61.).cos()
                    - 0.30 * (drop - 0.30).abs()
                    - 0.13 * (drop * 4.).sin().max(0.),
            )
        };
        join_detail(
            &mut reeds,
            surface(
                8,
                112,
                |u, v| p.edge(side * 2.14, (v - 0.5) * 5.7, u),
                grain,
                side > 0.,
            ),
        );
        join_detail(
            &mut reeds,
            surface(
                4,
                112,
                |u, v| {
                    let z = (v - 0.5) * 5.7;
                    p.edge(side * 2.14, z, 1.)
                        .lerp(p.top(side * 1.54, z) - Vec3::Y * (p.depth * 0.65), u)
                },
                |u, v| shade(0.56 + u * 0.16 + 0.06 * (v * 84.).sin()),
                side > 0.,
            ),
        );
        join_detail(
            &mut reeds,
            surface(
                8,
                64,
                |u, v| p.edge((v - 0.5) * 4.28, side * 2.85, u),
                grain,
                side < 0.,
            ),
        );
    }
    let mut reeds = reeds.unwrap();
    // Material grain follows local fibre direction on the slopes and runs down
    // both cut faces. Regenerate tangents after merging the border surfaces.
    if let Some(VertexAttributeValues::Float32x2(uv)) = reeds.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for (index, point) in uv.iter_mut().enumerate() {
            let fibre_length = if index < 64 * 112 * 6 { 3.57 } else { 0.34 };
            *point = [point[1] * 4.75, point[0] * fibre_length];
        }
    }
    reeds.generate_tangents().expect("thatch fibre UVs");

    let ridge: Vec<_> = (0..35)
        .map(|i| p.top(0., -2.85 + 5.7 * i as f32 / 34.) + Vec3::Y * 0.055)
        .collect();
    let mut spars = Some(tinted_rod(&ridge, 0.061, shade(0.75)));
    let mut ties = None;
    for (i, &z) in p.battens.iter().enumerate() {
        let outer = i == 0 || i + 1 == p.battens.len();
        let reach = if outer {
            2.07
        } else {
            1.64 + 0.22 * (i as f32 * 2.1 + p.bow).sin()
        };
        for side in [-1., 1.] {
            let z_at = |x: f32| z + side * x * 0.034 * (p.edge + i as f32).sin();
            let tip = if outer { p.end_lift } else { 0.012 };
            let mut arm: Vec<_> = (0..13)
                .map(|j| {
                    let x = reach * j as f32 / 12.;
                    p.top(side * x, z_at(x)) + Vec3::Y * (0.080 + (1. - x / reach) * 0.018)
                })
                .collect();
            // The opposed tips meet above the ridge, then project just beyond
            // it. Twine winds around the joint and seats on the ridge pole.
            let knot_z = z + side * 0.029;
            arm[0].z = knot_z;
            arm.insert(0, p.top(-side * 0.24, knot_z) + Vec3::Y * (0.12 + tip));
            join_detail(&mut spars, tinted_rod(&arm, 0.037, shade(0.91)));
        }
        let knot = p.top(0., z) + Vec3::Y * 0.075;
        let loops: Vec<_> = (0..35)
            .map(|j| {
                let t = j as f32 / 34.;
                let a = t * std::f32::consts::TAU * 2.3;
                knot + Vec3::new(0.13 * a.cos(), 0.090 * a.sin(), (t - 0.5) * 0.15)
            })
            .collect();
        join_detail(&mut ties, tinted_rod(&loops, 0.012, [0.46, 0.32, 0.16, 1.]));
    }
    let mut spars = spars.unwrap();
    // The existing timber material uses a normal map.
    spars.generate_tangents().expect("spar UVs");
    [reeds, spars, ties.unwrap()]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nine_distinct_roof_finishes_fit_above_the_existing_walls() {
        let mut shapes = Vec::new();
        for site in 0..PROFILES.len() {
            let [reeds, spars, ties] = small_thatch(site);
            for mesh in [&reeds, &spars, &ties] {
                let Some(VertexAttributeValues::Float32x3(vertices)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing vertices")
                };
                assert!(vertices.iter().all(|&[x, y, z]| x.abs() < 2.25
                    && z.abs() < 2.92
                    && (1.80..3.96).contains(&y)));
            }
            shapes.push(reeds);
        }
        for i in 0..shapes.len() {
            for j in i + 1..shapes.len() {
                assert_ne!(
                    shapes[i].attribute(Mesh::ATTRIBUTE_POSITION),
                    shapes[j].attribute(Mesh::ATTRIBUTE_POSITION)
                );
            }
        }
    }
}
