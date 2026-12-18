//! An original wooden shore workbench. Its surface holds the real ingredients;
//! the bench mesh never creates goods or changes navigation.
use super::{join_detail, softened_box};
use crate::fishing::TABLETOP;
use bevy::{mesh::VertexAttributeValues, prelude::*};

pub(crate) fn salting_bench() -> Mesh {
    let mut bench = None;
    let mut timber = |at: Vec3, size: Vec3, rotation: Quat, shade: [f32; 3]| {
        let mut piece = softened_box(size, 0.012);
        if let Some(VertexAttributeValues::Float32x4(colors)) =
            piece.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            for color in colors {
                *color = [shade[0], shade[1], shade[2], 1.];
            }
        }
        let piece = piece.transformed_by(Transform::from_translation(at).with_rotation(rotation));
        join_detail(&mut bench, piece);
    };

    let oak = [0.81, 0.68, 0.51];
    let wet = [0.64, 0.53, 0.39];
    let end = [0.97, 0.84, 0.64];
    // Mismatched boards with narrow seams, all flush at the fish work surface.
    for (length, width, offset, z, shade) in [
        (1.29, 0.166, -0.017, -0.274, oak),
        (1.34, 0.174, 0.003, -0.097, end),
        (1.31, 0.190, 0.009, 0.090, [0.86, 0.72, 0.55]),
        (1.32, 0.163, -0.008, 0.273, oak),
    ] {
        timber(
            Vec3::new(offset, TABLETOP - 0.045, z),
            Vec3::new(length, 0.09, width),
            Quat::IDENTITY,
            shade,
        );
    }

    // The shallow backstop retains things on the bench, while the near side
    // stays open for the worker. It's slightly set in from the board ends.
    timber(
        Vec3::new(-0.02, TABLETOP + 0.025, 0.34),
        Vec3::new(1.27, 0.064, 0.039),
        Quat::IDENTITY,
        wet,
    );

    for side in [-1., 1.] {
        let x = side * 0.51;
        timber(
            Vec3::new(x, 0.762, 0.),
            Vec3::new(0.12, 0.068, 0.64),
            Quat::IDENTITY,
            wet,
        );
        timber(
            Vec3::new(x, 0.39, 0.),
            Vec3::new(0.076, 0.083, 0.52),
            Quat::IDENTITY,
            wet,
        );
        for fore in [-1., 1.] {
            timber(
                Vec3::new(x, 0.492, 0.224 * fore),
                Vec3::new(0.091, 0.626, 0.096),
                Quat::from_rotation_x(-fore * 0.16) * Quat::from_rotation_z(side * 0.07),
                oak,
            );
            timber(
                Vec3::new(x + 0.061 * side, 0.39, 0.19 * fore),
                Vec3::new(0.035, 0.031, 0.034),
                Quat::from_rotation_x(0.24 * side),
                end,
            );
        }
    }
    for (z, shade) in [(-0.21, oak), (0.23, wet)] {
        timber(
            Vec3::new(0., 0.711, z),
            Vec3::new(1.20, 0.129, 0.061),
            Quat::IDENTITY,
            shade,
        );
    }
    timber(
        Vec3::new(0.003, 0.392, 0.036),
        Vec3::new(1.11, 0.075, 0.100),
        Quat::IDENTITY,
        oak,
    );
    bench.expect("wooden salting bench")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fishing::{FISH_UNITS, SALTING_TABLE, SALTING_WORK, TABLE_SALT, table_position};

    #[test]
    fn bench_fits_the_existing_approach_and_supports_every_ingredient_slot() {
        let mesh = salting_bench();
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing bench geometry");
        };
        // Same 1.35 × 0.75 horizontal envelope as the old table.
        assert!(
            vertices
                .iter()
                .all(|v| v[0].abs() <= 0.675 && v[2].abs() <= 0.375)
        );
        let board: Vec<_> = vertices
            .iter()
            .filter(|v| (v[1] - TABLETOP).abs() < 0.001)
            .collect();
        for p in (0..FISH_UNITS).map(table_position).chain([TABLE_SALT]) {
            let at = p - SALTING_TABLE;
            assert!(
                board
                    .iter()
                    .any(|v| v[0] < at.x && (v[2] - at.y).abs() < 0.11)
            );
            assert!(
                board
                    .iter()
                    .any(|v| v[0] > at.x && (v[2] - at.y).abs() < 0.11)
            );
            assert!(p.distance(SALTING_WORK) > 0.38);
        }
        assert!(
            vertices
                .iter()
                .any(|v| v[1] < crate::landscape::height(SALTING_TABLE))
        );
        assert!(crate::world::walkable(SALTING_WORK));
    }
}
