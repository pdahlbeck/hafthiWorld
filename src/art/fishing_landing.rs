//! Low exposed timberwork for the working skiff, not a reconstruction.
//! Local geometry follows the original ten descending plank elevations.
use super::{join_detail, softened_box};
use bevy::{mesh::VertexAttributeValues, prelude::*};

const STEP: f32 = 0.23;
fn deck(z: f32) -> f32 {
    0.16 - z * (0.031 / STEP)
}

pub(crate) fn fishing_landing(start: Vec2) -> Mesh {
    let mut landing = None;
    let mut timber = |at: Vec3, size: Vec3, rotation: Quat, radius, tint: [f32; 3]| {
        let mut piece = softened_box(size, radius);
        if let Some(VertexAttributeValues::Float32x4(colors)) =
            piece.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            for color in colors {
                *color = [tint[0], tint[1], tint[2], 1.];
            }
        }
        let piece = piece.transformed_by(Transform::from_translation(at).with_rotation(rotation));
        join_detail(&mut landing, piece);
    };

    let worn = [
        [0.95, 0.92, 0.87],
        [0.77, 0.73, 0.67],
        [0.87, 0.80, 0.70],
        [0.91, 0.87, 0.79],
        [0.82, 0.77, 0.70],
    ];
    for i in 0..10 {
        let z = i as f32 * STEP;
        let width = [0.696, 0.663, 0.688, 0.672, 0.699][i % 5];
        let offset = [0., 0.011, -0.005, -0.012, 0.][i % 5];
        timber(
            Vec3::new(offset, deck(z) - 0.04, z),
            Vec3::new(width, 0.08, [0.225, 0.218, 0.226][i % 3]),
            Quat::IDENTITY,
            [0.011, 0.018, 0.014][i % 3],
            worn[(i * 3) % worn.len()],
        );
    }

    // The lengthwise bearers meet the underside, not the walking surface.
    let low = [0.66, 0.57, 0.47];
    let span = 1.98;
    for x in [-0.222, 0.228] {
        let z = span / 2.;
        timber(
            Vec3::new(x, deck(z) - 0.113, z),
            Vec3::new(
                0.096,
                0.085,
                span * (1. + (0.031_f32 / STEP).powi(2)).sqrt(),
            ),
            Quat::from_rotation_x((0.031 / STEP).atan()),
            0.015,
            low,
        );
    }
    for (row, z) in [0.49, 1.14, 1.59].into_iter().enumerate() {
        let cap = deck(z) - 0.139;
        timber(
            Vec3::new(0., cap, z),
            Vec3::new(0.63, 0.088, 0.089),
            Quat::IDENTITY,
            0.012,
            low,
        );
        for side in [-1., 1.] {
            let at = Vec2::new(side * 0.253, z + side * 0.017);
            let bed = crate::landscape::height(start + at) - 0.09;
            let top = cap + 0.041;
            timber(
                Vec3::new(at.x, (bed + top) * 0.5, at.y),
                Vec3::new(0.104 + row as f32 * 0.004, (top - bed).max(0.04), 0.094),
                Quat::from_rotation_y(side * (0.08 + row as f32 * 0.062)),
                0.017,
                worn[(row + if side > 0. { 1 } else { 3 }) % worn.len()],
            );
        }
    }

    let mut mesh = landing.expect("timber fishing landing");
    mesh.generate_tangents().expect("landing wood UVs");
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fishing_boat::{BERTH, PIER_START};

    #[test]
    fn keeps_original_step_elevations_and_ends_before_the_berth() {
        let mesh = fishing_landing(PIER_START);
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing landing geometry");
        };
        assert!(vertices.iter().all(|v| v[0].abs() <= 0.35
            && v[2] >= -0.115
            && v[2] <= 9. * STEP + 0.115
            && PIER_START.y + v[2] < BERTH.y - 0.50));
        for i in 0..10 {
            let z = i as f32 * STEP;
            let top = vertices
                .iter()
                .filter(|v| v[0].abs() < 0.3 && (v[2] - z).abs() < 0.115)
                .map(|v| v[1])
                .max_by(f32::total_cmp)
                .expect("step surface");
            assert!((top - (0.16 - i as f32 * 0.031)).abs() < 0.001);
        }
        assert!(vertices.iter().any(|&v| {
            (1.05..1.24).contains(&v[2])
                && v[0].abs() > 0.20
                && v[1] < crate::landscape::height(PIER_START + Vec2::new(v[0], v[2]))
        }));
    }
}
