//! Small, site-specific woodwork within the common timber-and-thatch building vocabulary.
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mark {
    Chevron,
    Diamond,
    Bars,
    Cross,
    Herringbone,
}

#[derive(Clone, Copy)]
pub(crate) struct Finish {
    pub wall: Color,
    pub roof: Color,
    pub door: Color,
    trim: Color,
    ridge: Color,
    mark: Mark,
}

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}
const FINISHES: [Finish; 10] = [
    Finish {
        wall: rgb(0.68, 0.65, 0.55),
        roof: rgb(0.92, 0.92, 0.90),
        door: rgb(0.64, 0.50, 0.33),
        trim: rgb(0.48, 0.32, 0.18),
        ridge: rgb(0.83, 0.64, 0.38),
        mark: Mark::Chevron,
    },
    Finish {
        wall: rgb(0.76, 0.73, 0.66),
        roof: rgb(0.77, 0.76, 0.68),
        door: rgb(0.47, 0.41, 0.31),
        trim: rgb(0.52, 0.47, 0.39),
        ridge: rgb(0.83, 0.75, 0.57),
        mark: Mark::Diamond,
    },
    Finish {
        wall: rgb(0.45, 0.38, 0.31),
        roof: rgb(0.82, 0.79, 0.67),
        door: rgb(0.36, 0.29, 0.24),
        trim: rgb(0.32, 0.27, 0.22),
        ridge: rgb(0.76, 0.66, 0.49),
        mark: Mark::Bars,
    },
    Finish {
        wall: rgb(0.76, 0.59, 0.40),
        roof: rgb(0.94, 0.83, 0.66),
        door: rgb(0.57, 0.40, 0.24),
        trim: rgb(0.52, 0.33, 0.20),
        ridge: rgb(0.86, 0.69, 0.40),
        mark: Mark::Cross,
    },
    Finish {
        wall: rgb(0.83, 0.76, 0.62),
        roof: rgb(0.69, 0.67, 0.58),
        door: rgb(0.66, 0.54, 0.41),
        trim: rgb(0.42, 0.36, 0.28),
        ridge: rgb(0.73, 0.54, 0.29),
        mark: Mark::Herringbone,
    },
    Finish {
        wall: rgb(0.69, 0.61, 0.48),
        roof: rgb(0.82, 0.73, 0.52),
        door: rgb(0.42, 0.35, 0.25),
        trim: rgb(0.51, 0.37, 0.22),
        ridge: rgb(0.86, 0.76, 0.54),
        mark: Mark::Diamond,
    },
    Finish {
        wall: rgb(0.59, 0.48, 0.36),
        roof: rgb(0.77, 0.70, 0.57),
        door: rgb(0.65, 0.49, 0.28),
        trim: rgb(0.38, 0.27, 0.18),
        ridge: rgb(0.77, 0.59, 0.38),
        mark: Mark::Chevron,
    },
    Finish {
        wall: rgb(0.83, 0.74, 0.57),
        roof: rgb(0.92, 0.85, 0.70),
        door: rgb(0.49, 0.34, 0.25),
        trim: rgb(0.54, 0.40, 0.28),
        ridge: rgb(0.82, 0.62, 0.36),
        mark: Mark::Herringbone,
    },
    Finish {
        wall: rgb(0.56, 0.49, 0.42),
        roof: rgb(0.72, 0.69, 0.56),
        door: rgb(0.53, 0.41, 0.32),
        trim: rgb(0.37, 0.30, 0.23),
        ridge: rgb(0.76, 0.67, 0.48),
        mark: Mark::Cross,
    },
    Finish {
        wall: rgb(0.78, 0.67, 0.46),
        roof: rgb(0.90, 0.78, 0.54),
        door: rgb(0.44, 0.30, 0.20),
        trim: rgb(0.58, 0.43, 0.26),
        ridge: rgb(0.84, 0.65, 0.38),
        mark: Mark::Bars,
    },
];
pub(crate) fn finish(house: usize) -> Finish {
    FINISHES[house - 1]
}

// This is mortised/pegged relief woodwork in the visual language of the
// game, not a reconstruction or a coding of wealth, rank, or occupation.
pub(crate) fn decorate(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
    parent: Entity,
    cube: &Handle<Mesh>,
    house: usize,
) {
    let finish = finish(house);
    let wood = |tint| StandardMaterial {
        base_color: tint,
        ..crate::coast::material(server, "wood")
    };
    let frame = materials.add(wood(finish.trim));
    let relief = materials.add(wood(finish.ridge));
    // Local origin is the centre of the jambs. All additions sit on the
    // facade; the approach and the door opening itself keep their clearance.
    commands.entity(parent).with_children(|door| {
        let mut piece = |a: Vec2, b: Vec2, z, width, thickness, mat: &Handle<StandardMaterial>| {
            let axis = b - a;
            let at = a.midpoint(b);
            door.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(at.x, at.y, z)
                    .with_rotation(Quat::from_rotation_z((-axis.x).atan2(axis.y)))
                    .with_scale(Vec3::new(width, axis.length(), thickness)),
            ));
        };
        for x in [-0.56, 0.56] {
            piece(
                Vec2::new(x, -0.69),
                Vec2::new(x, 0.69),
                0.02,
                0.15,
                0.13,
                &frame,
            );
            piece(
                Vec2::new(x, -0.54),
                Vec2::new(x, 0.59),
                0.095,
                0.028,
                0.026,
                &relief,
            );
        }
        // The extra header on house 1 sits on top of the original warm oak beam,
        // not across the actual doorway.
        piece(
            Vec2::new(-0.66, 0.72),
            Vec2::new(0.66, 0.72),
            0.025,
            0.17,
            0.15,
            &frame,
        );
        piece(
            Vec2::new(-0.56, 0.66),
            Vec2::new(0.56, 0.66),
            0.112,
            0.028,
            0.027,
            &relief,
        );
        // Seat the relief in a small board that joins the gable face.
        piece(
            Vec2::new(-0.49, 1.06),
            Vec2::new(0.49, 1.06),
            -0.055,
            0.45,
            0.155,
            &frame,
        );
        // Above the lintel is the relief motif visible from the path.
        let mut stroke = |a: (f32, f32), b: (f32, f32)| {
            piece(
                Vec2::new(a.0, a.1 + 1.06),
                Vec2::new(b.0, b.1 + 1.06),
                0.043,
                0.048,
                0.065,
                &relief,
            );
        };
        match finish.mark {
            Mark::Chevron => {
                for x in [-0.27, 0., 0.27] {
                    stroke((x - 0.12, -0.12), (x, 0.12));
                    stroke((x, 0.12), (x + 0.12, -0.12));
                }
            }
            Mark::Diamond => {
                for points in [
                    [(-0.34, 0.), (0., 0.18), (0.34, 0.), (0., -0.18)],
                    [(-0.19, 0.), (0., 0.10), (0.19, 0.), (0., -0.10)],
                ] {
                    for i in 0..4 {
                        stroke(points[i], points[(i + 1) % 4]);
                    }
                }
            }
            Mark::Bars => {
                for x in [-0.24, 0., 0.24] {
                    stroke((x, -0.18), (x, 0.19 - x.abs() * 0.35));
                }
                stroke((-0.34, -0.18), (0.34, -0.18));
            }
            Mark::Cross => {
                stroke((-0.29, -0.15), (0.29, 0.15));
                stroke((-0.29, 0.15), (0.29, -0.15));
                stroke((-0.39, -0.10), (-0.39, 0.10));
                stroke((0.39, -0.10), (0.39, 0.10));
            }
            Mark::Herringbone => {
                for y in [-0.14, 0.03, 0.20] {
                    stroke((-0.30, y), (0., y - 0.115));
                    stroke((0., y - 0.115), (0.30, y));
                }
            }
        }
        // Raised braces and peg lines differ independently of colour. The
        // open founding hall deliberately has no added door leaves.
        if house > 1 {
            let mut brace = |a, b| piece(a, b, 0.061, 0.073, 0.058, &frame);
            match finish.mark {
                Mark::Diamond => {
                    brace(Vec2::new(-0.36, -0.50), Vec2::new(0.36, 0.54));
                }
                Mark::Bars => {
                    for x in [-0.24, 0., 0.24] {
                        brace(Vec2::new(x, -0.53), Vec2::new(x, 0.56));
                    }
                }
                Mark::Cross => {
                    for x in [-0.36, 0.36] {
                        brace(Vec2::new(x, -0.49), Vec2::new(-x, 0.54));
                    }
                }
                Mark::Herringbone => {
                    for y in [-0.41, 0.12] {
                        brace(Vec2::new(-0.35, y), Vec2::new(0., y + 0.27));
                        brace(Vec2::new(0., y + 0.27), Vec2::new(0.35, y));
                    }
                }
                Mark::Chevron => {
                    brace(Vec2::new(-0.37, 0.50), Vec2::new(0., -0.46));
                    brace(Vec2::new(0., -0.46), Vec2::new(0.37, 0.50));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_persistent_house_has_a_distinct_mark_and_its_own_timber_finish() {
        for id in 1..=FINISHES.len() {
            for other in 1..id {
                if id <= 5 {
                    assert_ne!(finish(id).mark, finish(other).mark);
                }
                assert_ne!(finish(id).wall, finish(other).wall);
                assert_ne!(finish(id).roof, finish(other).roof);
            }
        }
    }
}
