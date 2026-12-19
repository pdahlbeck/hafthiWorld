//! An original split-board roof for the open shore booth, not a reconstruction.
use super::{join_detail, softened_box};
use bevy::{mesh::VertexAttributeValues, prelude::*};

const PITCH: f32 = 0.268;
const COURSES: [f32; 5] = [-1.104, -0.721, -0.304, 0.062, 0.535];
const COUNTS: [usize; 5] = [10, 12, 9, 11, 12];

fn grade(x: f32, back_x: f32) -> f32 {
    1.75 + (x - back_x) * PITCH.tan()
}

pub(crate) fn booth_roof(back_x: f32) -> Mesh {
    let mut mesh = None;
    let mut plank = |at: Vec3, size: Vec3, r, warm: f32, tone: f32| {
        let mut shape = softened_box(size, r);
        if let Some(VertexAttributeValues::Float32x4(colors)) =
            shape.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            for color in colors {
                *color = [tone, tone * (0.95 - warm), tone * (0.86 - warm), 1.];
            }
        }
        let transform = Transform::from_translation(at).with_rotation(Quat::from_rotation_z(PITCH));
        join_detail(&mut mesh, shape.transformed_by(transform));
    };
    // Dark backing visible in the small joints, and two exposed edge cleats.
    let x = -0.12;
    plank(
        Vec3::new(x, grade(x, back_x) - 0.039, 0.),
        Vec3::new(2.49, 0.036, 2.56),
        0.008,
        0.025,
        0.48,
    );
    for x in [-1.29, 1.065] {
        plank(
            Vec3::new(x, grade(x, back_x) - 0.048, 0.),
            Vec3::new(0.10, 0.061, 2.63),
            0.011,
            0.015,
            0.57,
        );
    }

    for (row, (&start, count)) in COURSES.iter().zip(COUNTS).enumerate() {
        let near = -1.355 + (row % 3) as f32 * 0.012;
        let far = 1.346 - ((row + 1) % 3) as f32 * 0.013;
        let weights: Vec<_> = (0..count)
            .map(|index| 0.66 + 0.73 * crate::world::noise((row * 71 + index * 3 + 6) as u32))
            .collect();
        let total: f32 = weights.iter().sum();
        let mut z = near;
        for (index, weight) in weights.into_iter().enumerate() {
            let hash = |i| crate::world::noise((490 + row * 53 + index * 7) as u32 + i);
            let strip = (far - near) * weight / total;
            let x = start + (hash(0) - 0.5) * 0.059;
            // Each lap remains engaged even across the largest spacing. The
            // high edge projects past the face beam but not beyond the old roof.
            let length = 0.58 + 0.079 * hash(1) + if row == 4 { 0.41 } else { 0. };
            let thick = 0.044 + 0.018 * hash(2);
            let tone = 0.65 + 0.21 * hash(3) + if row % 2 == 0 { 0.025 } else { 0. };
            plank(
                Vec3::new(
                    x,
                    grade(x, back_x) + 0.011 + row as f32 * 0.012,
                    z + strip * 0.5,
                ),
                Vec3::new(length, thick, strip - 0.008),
                0.008 + 0.004 * hash(4),
                hash(5) * 0.045,
                tone,
            );
            z += strip;
        }
    }
    mesh.expect("timber booth roof")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raised_awning_has_covered_overlaps_without_expanding_the_shore_footprint() {
        let mesh = booth_roof(-1.08);
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing roof geometry");
        };
        assert!(vertices.iter().all(|&[x, y, z]| (-1.47..1.16).contains(&x)
            && z.abs() < 1.38
            && y >= grade(x, -1.08) - 0.10));
        assert!(vertices.iter().any(|v| v[0] > 1.01 && v[1] > 2.28));
        assert!(vertices.iter().any(|v| v[0] < -1.33 && v[1] < 1.75));
        assert_eq!(
            mesh.count_vertices(),
            (COUNTS.into_iter().sum::<usize>() + 3) * 900
        );
    }
}
