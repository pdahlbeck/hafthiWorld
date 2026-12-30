//! Household-scale vernacular detail. Pure scenery, confined to the already
//! reserved building envelope: nothing here is a harvestable item or stockpile.
use super::{join_detail, softened_box, surface, tinted_rod};
use bevy::{mesh::VertexAttributeValues, prelude::*};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hanging {
    Cloth,
    WovenTray,
    Rope,
    Pegboard,
    Paddle,
}

#[derive(Clone, Copy)]
struct Yard {
    posts: &'static [f32],
    brace: i8,
    hanging: Hanging,
    front_side: f32,
    seat_side: f32,
    timber: [f32; 3],
    dye: [f32; 3],
}

// Site-specific rather than RNG/state driven. New occupants and older saves
// get the same house character; an empty plot never gets an occupied yard.
const YARDS: [Yard; 10] = [
    Yard {
        posts: &[-0.82, 0.83],
        brace: 1,
        hanging: Hanging::Rope,
        front_side: -1.,
        seat_side: 1.,
        timber: [0.35, 0.22, 0.12],
        dye: [0.46, 0.27, 0.12],
    },
    Yard {
        posts: &[-0.57, 0.59],
        brace: -1,
        hanging: Hanging::WovenTray,
        front_side: 1.,
        seat_side: -1.,
        timber: [0.29, 0.23, 0.16],
        dye: [0.48, 0.37, 0.20],
    },
    Yard {
        posts: &[-0.92, -0.10, 0.83],
        brace: 0,
        hanging: Hanging::Cloth,
        front_side: -1.,
        seat_side: 1.,
        timber: [0.23, 0.15, 0.09],
        dye: [0.31, 0.17, 0.12],
    },
    Yard {
        posts: &[-0.72, 0.48],
        brace: 1,
        hanging: Hanging::Pegboard,
        front_side: 1.,
        seat_side: -1.,
        timber: [0.35, 0.21, 0.12],
        dye: [0.29, 0.26, 0.17],
    },
    Yard {
        posts: &[-1.02, 0.12, 0.97],
        brace: -1,
        hanging: Hanging::Paddle,
        front_side: -1.,
        seat_side: 1.,
        timber: [0.30, 0.21, 0.13],
        dye: [0.35, 0.28, 0.16],
    },
    Yard {
        posts: &[-0.68, 0.71],
        brace: 0,
        hanging: Hanging::Cloth,
        front_side: 1.,
        seat_side: 1.,
        timber: [0.32, 0.20, 0.11],
        dye: [0.16, 0.27, 0.23],
    },
    Yard {
        posts: &[-0.96, -0.24, 0.64],
        brace: 1,
        hanging: Hanging::WovenTray,
        front_side: -1.,
        seat_side: -1.,
        timber: [0.25, 0.17, 0.11],
        dye: [0.52, 0.37, 0.18],
    },
    Yard {
        posts: &[-0.46, 0.66],
        brace: -1,
        hanging: Hanging::Rope,
        front_side: 1.,
        seat_side: 1.,
        timber: [0.38, 0.25, 0.13],
        dye: [0.42, 0.32, 0.15],
    },
    Yard {
        posts: &[-0.86, 0.03, 0.95],
        brace: 0,
        hanging: Hanging::Pegboard,
        front_side: -1.,
        seat_side: -1.,
        timber: [0.26, 0.19, 0.13],
        dye: [0.40, 0.28, 0.15],
    },
    Yard {
        posts: &[-0.52, 0.87],
        brace: 1,
        hanging: Hanging::Cloth,
        front_side: 1.,
        seat_side: -1.,
        timber: [0.37, 0.22, 0.11],
        dye: [0.39, 0.31, 0.13],
    },
];

fn rgba(color: [f32; 3], shade: f32) -> [f32; 4] {
    [color[0] * shade, color[1] * shade, color[2] * shade, 1.]
}

struct Detail(Option<Mesh>);
impl Detail {
    fn add(&mut self, mesh: Mesh) {
        join_detail(&mut self.0, mesh);
    }
    fn block(&mut self, at: Vec3, size: Vec3, rotation: Quat, color: [f32; 4]) {
        let mut mesh = softened_box(size, 0.012);
        if let Some(VertexAttributeValues::Float32x4(colors)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            colors.fill(color);
        }
        self.add(mesh.transformed_by(Transform::from_translation(at).with_rotation(rotation)));
    }
    fn board(&mut self, a: Vec3, b: Vec3, width: f32, depth: f32, color: [f32; 4]) {
        let axis = b - a;
        self.block(
            a.midpoint(b),
            Vec3::new(width, axis.length(), depth),
            Quat::from_rotation_arc(Vec3::Y, axis.normalize()),
            color,
        );
    }
    fn rod(&mut self, path: &[Vec3], radius: f32, color: [f32; 4]) {
        self.add(tinted_rod(path, radius, color));
    }
}

// One merged mesh per house. All proportions are within +/-1.59 x,
// +/-2.09 z (in local coordinates) and no item occupies the door opening.
pub(crate) fn farmyard(house: usize) -> Mesh {
    let yard = YARDS[house - 1];
    let mut d = Detail(None);
    let wood = rgba(yard.timber, 1.);
    let pale = rgba(yard.timber, 1.65);
    let dark = rgba(yard.timber, 0.76);
    // Hand-finished raised sidewall frames, not more copies of the doorway.
    // The beams change rhythm and direction; exposed pale pegs catch light.
    for side in [-1., 1.] {
        let x = side * 1.34;
        let mut posts = vec![-1.52];
        posts.extend_from_slice(yard.posts);
        posts.push(1.52);
        for &z in &posts {
            d.block(
                Vec3::new(x, 1.05, z),
                Vec3::new(0.10, 1.48, 0.105),
                Quat::IDENTITY,
                wood,
            );
            for y in [0.43, 1.65] {
                d.block(
                    Vec3::new(side * 1.407, y, z),
                    Vec3::new(0.036, 0.034, 0.037),
                    Quat::IDENTITY,
                    pale,
                );
            }
        }
        for y in [0.46, 1.65] {
            d.block(
                Vec3::new(x, y, 0.),
                Vec3::new(0.10, 0.10, 3.2),
                Quat::IDENTITY,
                wood,
            );
        }
        // Diagonal bracing on selected bays; half-timber profiles differ.
        if yard.brace != 0 {
            for (bay, pair) in posts.windows(2).enumerate() {
                if (bay + house) % 2 != 0 {
                    continue;
                }
                let reverse = (yard.brace > 0) == (side > 0.);
                let (a, b) = if reverse {
                    (pair[0], pair[1])
                } else {
                    (pair[1], pair[0])
                };
                d.board(
                    Vec3::new(x, 0.52, a),
                    Vec3::new(x, 1.59, b),
                    0.085,
                    0.075,
                    wood,
                );
            }
        } else {
            d.block(
                Vec3::new(x, 1.07, 0.),
                Vec3::new(0.085, 0.095, 3.05),
                Quat::IDENTITY,
                wood,
            );
        }
        // Small irregular shell stones reinforce the visible base.
        for i in 0..10 {
            let seed = (house * 29 + i * 7) as f32 + side * 12.;
            let z = -1.48 + i as f32 * 0.32 + seed.sin() * 0.027;
            let h = 0.12 + seed.cos().abs() * 0.11;
            let shade = 0.64 + 0.12 * (seed * 1.7).sin();
            d.block(
                Vec3::new(side * 1.425, 0.29, z),
                Vec3::new(0.20, h, 0.24 + 0.07 * seed.sin().abs()),
                Quat::from_rotation_y(seed.sin() * 0.20),
                [shade, shade * 0.94, shade * 0.78, 1.],
            );
        }
    }

    // A slim resting ledge under the side eaves: not a work/storage rack.
    // It is tucked inside the existing collision margin.
    let x = yard.seat_side * 1.43;
    let z = if house % 2 == 0 { -0.60 } else { 0.65 };
    let length = if house % 3 == 0 { 1.15 } else { 0.79 };
    d.block(
        Vec3::new(x, 0.60, z),
        Vec3::new(0.28, 0.09, length),
        Quat::IDENTITY,
        pale,
    );
    for end in [-1., 1.] {
        d.board(
            Vec3::new(yard.seat_side * 1.30, 0.35, z + end * length * 0.31),
            Vec3::new(x, 0.55, z + end * length * 0.31),
            0.075,
            0.10,
            dark,
        );
    }

    // Personal belongings hang on a single jamb-side wall panel, well above
    // the real pantry and firewood goods outside. They are never inventory.
    let front_x = yard.front_side * 0.92;
    let c = Vec3::new(front_x, 1.26, 1.86);
    match yard.hanging {
        Hanging::Cloth => {
            d.block(
                c + Vec3::new(0., 0.36, -0.01),
                Vec3::new(0.56, 0.045, 0.07),
                Quat::IDENTITY,
                pale,
            );
            d.add(surface(
                18,
                30,
                |u, v| {
                    let x = (u - 0.5) * 0.46;
                    let y = 0.34 - v * 0.63 + 0.017 * (u * 15.).sin() * v;
                    c + Vec3::new(x, y, 0.04 + 0.025 * (u * 25. + v).sin())
                },
                |u, v| {
                    let edge = u < 0.09 || u > 0.91 || v > 0.80;
                    if edge {
                        rgba(yard.dye, 1.70)
                    } else if (v * 12.).fract() < 0.12 {
                        rgba(yard.dye, 0.64)
                    } else {
                        rgba(yard.dye, 1. + 0.10 * (u * 92.).sin())
                    }
                },
                true,
            ));
            for i in 0..15 {
                let x = (i as f32 / 14. - 0.5) * 0.45;
                let end = c + Vec3::new(x, -0.34 - 0.02 * (i as f32).sin(), 0.05);
                d.rod(&[end + Vec3::Y * 0.065, end], 0.007, rgba(yard.dye, 1.4));
            }
        }
        Hanging::WovenTray => {
            // Flat hanging winnowing basket with real woven ribs and coiled rim.
            // No closed sphere, fake food, or pretend stock.
            let tray = c + Vec3::new(0., 0.01, 0.035);
            let shape = |r: f32, a: f32| {
                tray + Vec3::new(
                    0.26 * r * a.cos(),
                    0.31 * r * a.sin(),
                    0.018 + 0.052 * r * r,
                )
            };
            for ring in 1..=12 {
                let r = ring as f32 / 12.;
                let path: Vec<_> = (0..=48).map(|i| shape(r, i as f32 / 48. * TAU)).collect();
                d.rod(
                    &path,
                    if ring == 12 { 0.018 } else { 0.009 },
                    rgba(yard.dye, 0.88 + 0.21 * (ring as f32).sin()),
                );
            }
            for i in 0..18 {
                let a = i as f32 / 18. * TAU;
                let path: Vec<_> = (0..=12)
                    .map(|j| {
                        shape(j as f32 / 12., a)
                            + Vec3::Z * 0.006 * (j as f32 * std::f32::consts::PI).cos()
                    })
                    .collect();
                d.rod(&path, 0.008, rgba(yard.dye, 1.12));
            }
            d.rod(
                &[
                    c + Vec3::new(-0.09, 0.30, 0.05),
                    c + Vec3::new(0., 0.40, 0.02),
                    c + Vec3::new(0.09, 0.30, 0.05),
                ],
                0.014,
                dark,
            );
        }
        Hanging::Rope => {
            // Individually drooping loops, joined by a visible wrapping.
            for i in 0..5 {
                let r = 0.17 + i as f32 * 0.009;
                let path: Vec<_> = (0..=40)
                    .map(|j| {
                        let a = j as f32 / 40. * TAU;
                        c + Vec3::new(
                            r * a.sin() + i as f32 * 0.007,
                            (0.25 + i as f32 * 0.007) * a.cos() - 0.035,
                            0.043 + i as f32 * 0.016,
                        )
                    })
                    .collect();
                d.rod(&path, 0.015, rgba(yard.dye, 0.92 + 0.06 * i as f32));
            }
            d.block(
                c + Vec3::new(0.02, 0.27, 0.04),
                Vec3::new(0.10, 0.06, 0.15),
                Quat::IDENTITY,
                wood,
            );
        }
        Hanging::Pegboard => {
            d.block(
                c + Vec3::new(0., 0.25, 0.012),
                Vec3::new(0.53, 0.11, 0.055),
                Quat::IDENTITY,
                pale,
            );
            for (i, x) in [-0.17, 0., 0.17].into_iter().enumerate() {
                let top = c + Vec3::new(x, 0.24, 0.085);
                d.block(top, Vec3::new(0.052, 0.052, 0.12), Quat::IDENTITY, dark);
                let end = top + Vec3::new(0.04 * (i as f32 - 1.), -0.39 - i as f32 * 0.067, 0.);
                d.rod(&[top, end], 0.022, wood);
                // Wooden utensils: a narrow scraper, broad spoon and flat paddle.
                d.block(
                    end,
                    Vec3::new(0.07 + i as f32 * 0.018, 0.13, 0.035),
                    Quat::from_rotation_z(0.1 * (i as f32 - 1.)),
                    pale,
                );
            }
        }
        Hanging::Paddle => {
            // A small wooden paddle hanging diagonally (not an actual boat or cargo).
            let top = c + Vec3::new(-0.15, 0.37, 0.055);
            let neck = c + Vec3::new(0.07, -0.14, 0.08);
            d.rod(&[top, neck], 0.023, pale);
            d.board(neck, c + Vec3::new(0.19, -0.40, 0.08), 0.14, 0.045, pale);
        }
    }
    d.0.expect("farmyard decoration")
}

/// Close the gable ends with narrow, individually shaded upright planks fitted
/// to the actual roof profile. There is no single black UV-degenerate triangle.
/// The planks terminate below the thatch and do not alter the house footprint.
pub(crate) fn farmstead_gables(house: usize) -> Mesh {
    let yard = YARDS[house - 1];
    let (half, base, end, sx, sy, sz) = if house == 1 {
        (1.73, 2.28, 2.53, 1., 1., 1.)
    } else {
        (1.27, 1.80, 1.762, 0.78, 0.79, 0.72)
    };
    let mut d = Detail(None);
    let count = if house == 1 { 17 } else { 12 + house % 3 };
    let width = half * 2. / count as f32;
    for side in [-1., 1.] {
        for i in 0..count {
            let x = -half + (i as f32 + 0.5) * width;
            let peak = sy * super::roof_height((x.abs() + width * 0.5) / sx, end / sz) - 0.036;
            let seed = (house * 17 + i * 3) as f32 + side * 0.4;
            let tint = rgba(yard.timber, 0.83 + 0.24 * seed.sin().abs());
            d.block(
                Vec3::new(x, (base + peak) * 0.5, side * end),
                Vec3::new(width - 0.012, peak - base, 0.075),
                Quat::IDENTITY,
                tint,
            );
        }
        // A narrow horizontal tying beam, darker than the individual boards.
        d.block(
            Vec3::new(0., base + 0.035, side * (end + 0.035)),
            Vec3::new(half * 2., 0.085, 0.09),
            Quat::IDENTITY,
            rgba(yard.timber, 0.72),
        );
    }
    d.0.expect("closed timber gables")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fitted_gables_stay_below_the_roof_and_inside_the_original_house() {
        for house in 1..=10 {
            let mesh = farmstead_gables(house);
            let Some(VertexAttributeValues::Float32x3(vertices)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing gable vertices")
            };
            let (x, z, sx, sy, sz) = if house == 1 {
                (1.75, 2.65, 1., 1., 1.)
            } else {
                (1.30, 1.9, 0.78, 0.79, 0.72)
            };
            assert!(vertices.iter().all(|p| p.iter().all(|v| v.is_finite())
                && p[0].abs() <= x
                && p[2].abs() <= z
                && p[1] < sy * super::super::roof_height(p[0] / sx, p[2] / sz)));
        }
    }
    #[test]
    fn ten_distinct_farmyards_fit_the_existing_footprints() {
        let mut signatures = Vec::new();
        for house in 1..=10 {
            let mesh = farmyard(house);
            let Some(VertexAttributeValues::Float32x3(vertices)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing vertices")
            };
            assert!(
                vertices.iter().all(|p| p.iter().all(|x| x.is_finite())
                    && p[0].abs() < 1.6
                    && p[2].abs() < 2.1
                    && !(p[0].abs() < 0.60 && p[2] > 1.75)),
                "house {house}"
            );
            // Founding house uses the exact same normalized dimensions, scaled
            // inside its original 4.2 x 5.7 metre navigation boundary.
            if house == 1 {
                assert!(
                    vertices
                        .iter()
                        .all(|p| !crate::world::walkable(Vec2::new(2. + p[0] * 1.30, p[2] * 1.35)))
                );
            }
            assert!(!signatures.iter().any(|old| old == vertices));
            signatures.push(vertices.clone());
        }
    }
}
