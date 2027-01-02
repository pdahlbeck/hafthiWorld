//! Original procedural sculpted meshes. These shapes do not define simulation or collision.
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

mod farmyard;
pub(crate) use farmyard::{farmstead_gables, farmyard};
mod booth_roof;
pub(crate) use booth_roof::booth_roof;
mod fishing_landing;
pub(crate) use fishing_landing::fishing_landing;
mod salting_bench;
pub(crate) use salting_bench::salting_bench;
mod small_thatch;
pub(crate) use small_thatch::small_thatch;
mod wattle;
pub(crate) use wattle::wattle;

fn mesh(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}
/// Rounded edges retain useful flat timber faces instead of inflating everything into spheres.
pub fn softened_box(size: Vec3, radius: f32) -> Mesh {
    let half = size * 0.5;
    let radius = radius.min(half.min_element() * 0.8).max(0.001);
    let inner = half - Vec3::splat(radius);
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut uv = Vec::new();
    for (normal, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (-Vec3::X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (-Vec3::Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (-Vec3::Z, Vec3::Y, Vec3::X),
    ] {
        let hu = half.dot(u);
        let hv = half.dot(v);
        let axis = |h: f32| {
            [
                -h,
                -h + radius * 0.3,
                -h + radius,
                h - radius,
                h - radius * 0.3,
                h,
            ]
        };
        let us = axis(hu);
        let vs = axis(hv);
        for i in 0..5 {
            for j in 0..5 {
                for (a, b) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                    let p = normal * half.dot(normal.abs()) + u * us[i + a] + v * vs[j + b];
                    let core = p.clamp(-inner, inner);
                    let n = (p - core).normalize();
                    points.push((core + n * radius).to_array());
                    normals.push(n.to_array());
                    colors.push([1.; 4]);
                    uv.push([(us[i + a] / hu + 1.) * 0.5, (vs[j + b] / hv + 1.) * 0.5]);
                }
            }
        }
    }
    mesh(points, normals, colors, uv)
}
fn surface(
    nu: usize,
    nv: usize,
    f: impl Fn(f32, f32) -> Vec3,
    color: impl Fn(f32, f32) -> [f32; 4],
    reverse: bool,
) -> Mesh {
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut uv = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            for (a, b) in if reverse {
                [(0., 0.), (1., 1.), (1., 0.), (0., 0.), (0., 1.), (1., 1.)]
            } else {
                [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)]
            } {
                let u = (i as f32 + a) / nu as f32;
                let v = (j as f32 + b) / nv as f32;
                let du = f((u + 0.001).min(1.), v) - f((u - 0.001).max(0.), v);
                let dv = f(u, (v + 0.001).min(1.)) - f(u, (v - 0.001).max(0.));
                let n = du.cross(dv).normalize_or_zero() * if reverse { -1. } else { 1. };
                points.push(f(u, v).to_array());
                normals.push(n.to_array());
                colors.push(color(u, v));
                uv.push([u, v]);
            }
        }
    }
    mesh(points, normals, colors, uv)
}
fn join_detail(result: &mut Option<Mesh>, detail: Mesh) {
    if let Some(mesh) = result {
        mesh.merge(&detail).expect("same procedural detail layout");
    } else {
        *result = Some(detail);
    }
}

// One largely flat-bottomed sewn bag with cloth folds, a tied throat and seam.
pub(crate) fn grain_sack() -> Mesh {
    let mut result = None;
    let profile = [
        (-0.19, 0.008),
        (-0.185, 0.11),
        (-0.157, 0.15),
        (-0.07, 0.169),
        (0.03, 0.155),
        (0.10, 0.107),
        (0.14, 0.046),
        (0.16, 0.046),
        (0.19, 0.066),
        (0.198, 0.015),
    ];
    join_detail(
        &mut result,
        surface(
            profile.len() - 1,
            24,
            |u, v| {
                let at = (u * (profile.len() - 1) as f32).min((profile.len() - 1) as f32 - 0.00001);
                let i = at as usize;
                let (y0, r0) = profile[i];
                let (y1, r1) = profile[i + 1];
                let t = at.fract();
                let y = y0 + (y1 - y0) * t;
                let angle = v * std::f32::consts::TAU;
                let fold = 1. + 0.065 * (angle * 7. + u * 2.).cos() + 0.04 * (angle * 3.).sin();
                let r = (r0 + (r1 - r0) * t) * fold;
                Vec3::new(r * angle.cos(), y, 0.84 * r * angle.sin())
            },
            |u, v| {
                let s = 0.88 + 0.09 * (v * 148. + u * 8.).sin() * (u * 52.).cos();
                [s, s, s * 0.96, 1.]
            },
            false,
        ),
    );
    let seam: Vec<_> = (0..49)
        .map(|i| {
            let a = i as f32 / 48. * std::f32::consts::TAU;
            Vec3::new(
                a.cos() * 0.054,
                0.154 + (a * 2.).sin() * 0.004,
                a.sin() * 0.046,
            )
        })
        .collect();
    join_detail(
        &mut result,
        tinted_rod(&seam, 0.008, [0.41, 0.30, 0.19, 1.]),
    );
    join_detail(
        &mut result,
        tinted_rod(
            &[
                Vec3::new(0.038, 0.161, 0.034),
                Vec3::new(0.078, 0.15, 0.055),
                Vec3::new(0.10, 0.115, 0.073),
            ],
            0.006,
            [0.46, 0.34, 0.22, 1.],
        ),
    );
    result.expect("sack and tie")
}

fn tinted_rod(path: &[Vec3], radius: f32, color: [f32; 4]) -> Mesh {
    surface(
        path.len() - 1,
        5,
        |u, v| {
            let at = (u * (path.len() - 1) as f32).min((path.len() - 1) as f32 - 0.00001);
            let i = at as usize;
            let dir = (path[i + 1] - path[i]).normalize();
            let base = if dir.y.abs() > 0.86 { Vec3::X } else { Vec3::Y };
            let side = dir.cross(base).normalize();
            let up = dir.cross(side);
            let a = v * std::f32::consts::TAU;
            path[i].lerp(path[i + 1], at.fract()) + radius * (side * a.cos() + up * a.sin())
        },
        |_, _| color,
        true,
    )
}

// Uneven, loose locks spread much lower than a tied trade roll.
pub(crate) fn craft_wool_locks() -> Mesh {
    let mut result = None;
    for (dx, dz, span, twist) in [
        (-0.12, -0.07, 0.19, -0.34f32),
        (0.10, 0.05, 0.22, 0.33),
        (-0.04, 0.14, 0.17, 0.12),
        (0.09, -0.11, 0.15, -0.46),
    ] {
        join_detail(
            &mut result,
            surface(
                14,
                22,
                |u, v| {
                    let a = v * std::f32::consts::TAU;
                    let fade = (std::f32::consts::PI * u).sin().max(0.02).powf(0.65);
                    let wave = 1. + 0.16 * (u * 38. + a * 9.).sin();
                    let x = span * (2. * u - 1.);
                    Vec3::new(
                        dx + twist.cos() * x - twist.sin() * a.sin() * 0.092 * fade,
                        0.038 + a.cos() * 0.073 * fade * wave,
                        dz + twist.sin() * x + twist.cos() * a.sin() * 0.092 * fade * wave,
                    )
                },
                |u, v| {
                    let tint = 0.88 + 0.10 * (u * 37. + v * 117.).sin();
                    [tint, tint, tint * 0.94, 1.]
                },
                true,
            ),
        );
    }
    result.expect("four loose fleece locks")
}

// A single small spread of aligned, combed fibres, visibly different from loose locks.
pub(crate) fn prepared_wool() -> Mesh {
    let mut result = None;
    for n in 0..9 {
        let z = (n as f32 - 4.) * 0.031;
        join_detail(
            &mut result,
            surface(
                16,
                10,
                |u, v| {
                    let a = v * std::f32::consts::TAU;
                    let fade = (std::f32::consts::PI * u).sin().max(0.03);
                    Vec3::new(
                        (u - 0.5) * (0.43 + 0.025 * (n % 3) as f32),
                        0.035 + a.cos() * 0.023 * fade,
                        z + a.sin() * 0.025 * fade + (u * 10. + n as f32).sin() * 0.012,
                    )
                },
                |u, v| {
                    let tint = 0.90 + 0.08 * (u * 47. + v * 29. + n as f32).sin();
                    [tint, tint, tint * 0.94, 1.]
                },
                true,
            ),
        );
    }
    result.expect("aligned wool fibres")
}

// A modest piece of naturally coloured fabric. The subtle crosswise yarn
// texture comes from the same procedural mesh in both the panel and folded form.
fn wool_cloth_colour(u: f32, v: f32) -> [f32; 4] {
    let edge = (u < 0.06 || u > 0.94) as u8 as f32;
    let weave = (u * 138.).sin() * (v * 202.).sin();
    let value = 0.91 + 0.065 * weave - 0.10 * edge;
    [value, value * 0.96, value * 0.90, 1.]
}
pub(crate) fn loom_cloth() -> Mesh {
    let shape = |u: f32, v: f32| {
        Vec3::new(
            (u - 0.5) * 0.57,
            -v * 0.53,
            (u * 25. + v * 8.).sin() * 0.005,
        )
    };
    let mut m = surface(52, 48, shape, wool_cloth_colour, false);
    m.merge(&surface(52, 48, shape, wool_cloth_colour, true))
        .unwrap();
    m
}
pub(crate) fn folded_wool_cloth() -> Mesh {
    // One continuous strip with three alternating folds, not three cloth items.
    let shape = |u: f32, v: f32| {
        let fold = v * std::f32::consts::PI * 3.;
        Vec3::new(
            (u - 0.5) * 0.32 + (v * 11.).sin() * 0.009,
            0.018 + v * 0.078 + (u * 28.).sin() * 0.003,
            -0.123 * fold.cos(),
        )
    };
    let mut m = surface(36, 72, shape, wool_cloth_colour, false);
    m.merge(&surface(36, 72, shape, wool_cloth_colour, true))
        .unwrap();
    m
}

// A loose oval skein, made of individually wound strands and a cross-tie.
// The central opening distinguishes yarn from the earlier flat combed fibres.
pub(crate) fn wool_yarn_skein() -> Mesh {
    let mut result = None;
    for n in 0..12 {
        let row = (n % 4) as f32;
        let layer = (n / 4) as f32;
        join_detail(
            &mut result,
            surface(
                56,
                8,
                |u, v| {
                    let a = u * std::f32::consts::TAU;
                    let b = v * std::f32::consts::TAU;
                    let rx = 0.185 + row * 0.012 + layer * 0.004;
                    let rz = 0.078 + row * 0.012;
                    let thick = 0.008;
                    Vec3::new(
                        (rx + thick * b.cos()) * a.cos(),
                        0.018 + layer * 0.014 + thick * b.sin() + (a * 3. + n as f32).sin() * 0.003,
                        (rz + thick * b.cos()) * a.sin(),
                    )
                },
                |u, v| {
                    let tint = 0.91 + 0.07 * (u * 79. + v * 19. + n as f32).sin();
                    [tint, tint, tint * 0.93, 1.]
                },
                true,
            ),
        );
    }
    join_detail(
        &mut result,
        surface(
            20,
            8,
            |u, v| {
                let a = u * std::f32::consts::TAU;
                let b = v * std::f32::consts::TAU;
                Vec3::new(
                    0.195 + (0.031 + 0.007 * b.cos()) * a.cos(),
                    0.032 + (0.033 + 0.007 * b.cos()) * a.sin(),
                    0.007 * b.sin(),
                )
            },
            |_, _| [0.76, 0.70, 0.58, 1.],
            true,
        ),
    );
    result.expect("one continuous-looking wound skein")
}

// Folded, uneven fleece with short locks and two cords cutting into its shape.
pub(crate) fn fleece_bundle() -> Mesh {
    let mut result = None;
    join_detail(
        &mut result,
        surface(
            22,
            32,
            |u, v| {
                let x = 0.235 * (2. * u - 1.);
                let a = v * std::f32::consts::TAU;
                let fade = (std::f32::consts::PI * u).sin().max(0.02).powf(0.43);
                let locks =
                    1. + 0.10 * (a * 11. + u * 31.).sin() + 0.064 * (a * 18. - u * 42.).cos();
                let cord = 1.
                    - 0.11 * (-((u - 0.31) / 0.07).powi(2)).exp()
                    - 0.11 * (-((u - 0.69) / 0.07).powi(2)).exp();
                Vec3::new(
                    x,
                    0.135 * a.cos() * fade * locks * cord - 0.042,
                    0.16 * a.sin() * fade * locks * cord,
                )
            },
            |u, v| {
                let s = 0.88 + 0.10 * (u * 53. + v * 80.).sin() * (v * 53. - u * 54.).cos();
                [s, s, s * 0.94, 1.]
            },
            true,
        ),
    );
    for x in [-0.092, 0.092] {
        let line: Vec<_> = (0..35)
            .map(|i| {
                let a = i as f32 / 34. * std::f32::consts::TAU;
                Vec3::new(
                    x + 0.006 * a.sin(),
                    0.124 * a.cos() - 0.042,
                    0.149 * a.sin(),
                )
            })
            .collect();
        join_detail(
            &mut result,
            tinted_rod(&line, 0.010, [0.44, 0.31, 0.19, 1.]),
        );
    }
    result.expect("fleece and ties")
}

// Distinct stems, pointed leaves, paired kernels and awns. One mesh for a
// whole plot rather than separate ECS objects for each stalk.
pub(crate) fn cereal_plot(rows: usize, columns: usize, dx: f32, dz: f32) -> Mesh {
    let mut result = None;
    for row in 0..rows {
        for col in 0..columns {
            for stem in 0..2 {
                let key = (row * columns * 3 + col * 3 + stem) as u32;
                let noise = |i| crate::world::noise(key * 17 + i);
                let x = (col as f32 - (columns - 1) as f32 * 0.5) * dx + (noise(1) - 0.5) * 0.20;
                let z = (row as f32 - (rows - 1) as f32 * 0.5) * dz + (noise(2) - 0.5) * 0.16;
                let ground = Vec3::new(x, 0., z);
                let h = 0.44 + noise(3) * 0.25;
                let lean = Vec3::new((noise(4) - 0.5) * 0.12, 0., (noise(5) - 0.5) * 0.15);
                let tip = ground + Vec3::Y * h + lean;
                join_detail(
                    &mut result,
                    tinted_rod(
                        &[ground, ground + Vec3::Y * h * 0.6 + lean * 0.45, tip],
                        0.006,
                        [0.74, 0.79, 0.48, 1.],
                    ),
                );
                let angle = noise(6) * std::f32::consts::TAU;
                let direction = Vec3::new(angle.cos(), 0., angle.sin());
                for side in [-1., 1.] {
                    let at = ground + Vec3::Y * h * (0.39 + 0.15 * side) + lean * 0.28;
                    join_detail(
                        &mut result,
                        surface(
                            2,
                            2,
                            |u, v| {
                                at + direction * side * u * 0.14
                                    + Vec3::Y * (0.15 * u - 0.085 * u * u)
                                    + direction.cross(Vec3::Y)
                                        * (v - 0.5)
                                        * 0.038
                                        * (std::f32::consts::PI * u).sin()
                            },
                            |_, _| [0.68, 0.78, 0.47, 1.],
                            false,
                        ),
                    );
                }
                for grain in 0..3 {
                    let y = (grain as f32 - 2.) * 0.026;
                    for side in [-1., 1.] {
                        let at =
                            tip + Vec3::Y * y + direction * side * (0.017 - grain as f32 * 0.002);
                        let q = at + Vec3::Y * 0.082 + direction * side * 0.037;
                        join_detail(
                            &mut result,
                            surface(
                                3,
                                5,
                                |u, v| {
                                    let a = v * std::f32::consts::TAU;
                                    let r = (std::f32::consts::PI * u).sin().max(0.01) * 0.012;
                                    at + Vec3::Y * ((u - 0.35) * 0.042)
                                        + (direction * a.cos() + direction.cross(Vec3::Y) * a.sin())
                                            * r
                                        + direction * side * u * 0.011
                                },
                                |_, _| [1., 0.9, 0.63, 1.],
                                false,
                            ),
                        );
                        join_detail(
                            &mut result,
                            tinted_rod(&[at + Vec3::Y * 0.018, q], 0.0023, [0.95, 0.87, 0.71, 1.]),
                        );
                    }
                }
            }
        }
    }
    result.expect("populated cereal plot")
}

// A small shore catch: tapered body, forked tail, fins, gill marks and eyes.
// Units are normalized to the existing fish presentation transform.
pub(crate) fn shore_fish() -> Mesh {
    let mut result = None;
    join_detail(
        &mut result,
        surface(
            22,
            16,
            |u, v| {
                let z = -0.78 + 1.68 * u;
                let a = v * std::f32::consts::TAU;
                let mid = (std::f32::consts::PI * u).sin().max(0.01).powf(0.75);
                let shape = mid * (0.50 + 0.44 * u) + (0.22 * (1. - u) * (-u * 11.).exp());
                Vec3::new(shape * a.sin(), shape * a.cos(), z)
            },
            |u, v| {
                let a = v * std::f32::consts::TAU;
                let shade =
                    0.75 + 0.22 * (0.5 - 0.5 * a.cos()) + 0.035 * (u * 115. + v * 71.).sin();
                [shade * 0.91, shade * 0.99, shade, 1.]
            },
            false,
        ),
    );
    let mut fin = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize();
        join_detail(
            &mut result,
            mesh(
                vec![a, b, c, a, c, b]
                    .into_iter()
                    .map(|p| p.to_array())
                    .collect(),
                vec![n, n, n, -n, -n, -n]
                    .into_iter()
                    .map(|p| p.to_array())
                    .collect(),
                vec![[0.66, 0.72, 0.69, 1.]; 6],
                vec![[0., 0.], [1., 0.], [1., 1.], [0., 0.], [1., 1.], [1., 0.]],
            ),
        );
    };
    for side in [-1., 1.] {
        fin(
            Vec3::new(0., 0.13 * side, -0.72),
            Vec3::new(0., 0.81 * side, -1.23),
            Vec3::new(0., 0., -1.04),
        );
        fin(
            Vec3::new(0.32 * side, -0.20, 0.27),
            Vec3::new(0.77 * side, -0.22, -0.12),
            Vec3::new(0.31 * side, -0.21, -0.25),
        );
    }
    fin(
        Vec3::new(0., 0.43, 0.36),
        Vec3::new(0., 0.93, 0.10),
        Vec3::new(0., 0.43, -0.36),
    );
    for side in [-1., 1.] {
        join_detail(
            &mut result,
            tinted_rod(
                &[
                    Vec3::new(side * 0.42, 0.37, 0.44),
                    Vec3::new(side * 0.57, 0.05, 0.40),
                    Vec3::new(side * 0.45, -0.23, 0.38),
                ],
                0.024,
                [0.42, 0.47, 0.44, 1.],
            ),
        );
        join_detail(
            &mut result,
            surface(
                5,
                8,
                |u, v| {
                    let r = 0.104 * (std::f32::consts::PI * u).sin().max(0.01);
                    let a = v * std::f32::consts::TAU;
                    Vec3::new(
                        side * (0.43 + (u - 0.5) * 0.075),
                        0.17 + r * a.cos(),
                        0.62 + r * a.sin() * 0.57,
                    )
                },
                |_, _| [0.055, 0.069, 0.060, 1.],
                side > 0.,
            ),
        );
    }
    result.expect("fish body and details")
}

pub fn tunic() -> Mesh {
    let rings = [
        (-0.30, 0.27, 0.18),
        (-0.22, 0.29, 0.19),
        (-0.02, 0.21, 0.15),
        (0.14, 0.23, 0.16),
        (0.32, 0.27, 0.17),
        (0.41, 0.20, 0.14),
        (0.46, 0.10, 0.10),
    ];
    surface(
        24,
        rings.len() - 1,
        |u, v| {
            let ring = (v * (rings.len() - 1) as f32).min((rings.len() - 1) as f32 - 0.00001);
            let i = ring.floor() as usize;
            let t = ring - i as f32;
            let (y, x, z) = rings[i];
            let (ny, nx, nz) = rings[i + 1];
            let a = u * std::f32::consts::TAU;
            let fold = 1. + 0.025 * (a * 6.).cos();
            Vec3::new(
                (x + (nx - x) * t) * a.cos() * fold,
                y + (ny - y) * t,
                (z + (nz - z) * t) * a.sin() * fold,
            )
        },
        |u, v| {
            let shade = 0.86 + 0.10 * (u * std::f32::consts::TAU * 6.).cos() + v * 0.04;
            [shade, shade, shade, 1.]
        },
        true,
    )
}
pub fn roof_height(x: f32, z: f32) -> f32 {
    let bundle = (z * 73.0 + (z * 11.0).sin() * 0.8).sin() * 0.009;
    3.51 - 1.19 * (x.abs() / 2.14).powf(1.08) - 0.07 * (z / 2.85).powi(2) + bundle
}
pub fn thatch_roof() -> Mesh {
    let mut roof = surface(
        64,
        112,
        |u, v| {
            let x = (u - 0.5) * 4.28;
            let z = (v - 0.5) * 5.7;
            Vec3::new(x, roof_height(x, z), z)
        },
        |u, v| {
            let weather = 0.9 + 0.08 * (u * 19.0 + v * 8.0).sin();
            [weather, weather, weather, 1.0]
        },
        true,
    );
    // Vertical texture fibers run ridge-to-eave, with a 1.2 m material tile.
    if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) =
        roof.attribute_mut(Mesh::ATTRIBUTE_UV_0)
    {
        for p in uv {
            *p = [p[1] * 4.75, p[0] * 3.57];
        }
    }
    roof.generate_tangents().expect("roof UVs");
    roof
}
/// Irregular overlapping cut reed ends at the eaves, merged into one draw.
pub fn thatch_ends() -> Mesh {
    let mut result: Option<Mesh> = None;
    for side in [-1.0, 1.0] {
        for i in 0..230 {
            let z = -2.84 + i as f32 * 5.68 / 229.0;
            let seed = i + if side > 0.0 { 500 } else { 900 };
            let length = 0.13 + crate::world::noise(seed) * 0.13;
            let x = side * (2.12 + crate::world::noise(seed + 1) * 0.035);
            let y = roof_height(x, z);
            let reed = tube(
                &[
                    Vec3::new(x - side * 0.12, y + 0.06, z),
                    Vec3::new(x, y - length, z + 0.009),
                ],
                0.005,
            );
            match &mut result {
                Some(mesh) => mesh.merge(&reed).expect("reed layout"),
                None => result = Some(reed),
            }
        }
    }
    result.expect("reed ends")
}
pub fn boat_hull(inner: bool) -> Mesh {
    surface(
        56,
        24,
        |u, v| {
            let z = (u - 0.5) * 4.;
            let a = (v - 0.5) * std::f32::consts::PI;
            let taper = (1. - (z / 2.04).powi(2)).max(0.025).powf(0.65);
            let beam = 0.75 * taper;
            if inner {
                Vec3::new(
                    beam * a.sin() * 0.90,
                    -0.17 + (0.63 + 0.25 * (z / 2.).powi(4)) * (1. - a.cos()) + 0.05,
                    z,
                )
            } else {
                Vec3::new(
                    beam * a.sin(),
                    -0.20 + (0.63 + 0.25 * (z / 2.).powi(4)) * (1. - a.cos()),
                    z,
                )
            }
        },
        |u, v| {
            let plank = (v * 12.).floor() as u32;
            let shade = 0.82 + (plank % 3) as f32 * 0.065 + 0.025 * (u * 180. + v * 23.).sin();
            [shade, shade * 0.91, shade * 0.78, 1.]
        },
        !inner,
    )
}
pub fn boat_deck() -> Mesh {
    surface(
        48,
        8,
        |u, v| {
            let z = (u - 0.5) * 3.7;
            let width = 0.56 * (1. - (z / 2.05).powi(2)).max(0.02).sqrt();
            Vec3::new((v - 0.5) * 2. * width, 0.21, z)
        },
        |u, v| {
            let grain = 0.88 + 0.06 * (v * 8.).floor().sin() + 0.025 * (u * 170.).sin();
            [grain, grain * 0.9, grain * 0.72, 1.]
        },
        false,
    )
}
/// Continuous rounded timber rails/ridge, with a small polygon count and shared material.
pub fn tube(path: &[Vec3], radius: f32) -> Mesh {
    surface(
        path.len() - 1,
        10,
        |u, v| {
            let segment = (u * (path.len() - 1) as f32).min((path.len() - 1) as f32 - 0.00001);
            let i = segment.floor() as usize;
            let tangent = (path[i + 1] - path[i]).normalize();
            let side = tangent.cross(Vec3::Y).normalize_or_zero();
            let up = side.cross(tangent);
            let a = v * std::f32::consts::TAU;
            path[i].lerp(path[i + 1], segment - i as f32) + radius * (side * a.cos() + up * a.sin())
        },
        |_, _| [1.; 4],
        false,
    )
}
pub fn foliage() -> Mesh {
    // Three curved alpha-cut branch ribbons. The bough image contains real gaps;
    // crossed planes retain volume from overhead and walkable camera angles.
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut uv = Vec::new();
    let mut colors = Vec::new();
    for sheet in 0..3 {
        let angle = (sheet as f32 - 1.0) * 0.70;
        let side = Vec3::new(0.0, angle.sin(), angle.cos());
        let up = Vec3::X;
        let normal = up.cross(side).normalize();
        for row in 0..4 {
            for (v, sign) in [
                (0.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (0.0, -1.0),
                (1.0, 1.0),
                (0.0, 1.0),
            ] {
                let t = (row as f32 + v) / 4.0;
                let p = side * sign * 0.65
                    + up * t * 1.18
                    + normal * ((t * std::f32::consts::PI).sin() * 0.12);
                points.push(p.to_array());
                normals.push(normal.to_array());
                uv.push([sign * 0.5 + 0.5, 1.0 - t]);
                colors.push([1.0, 1.0, 1.0, 1.0]);
            }
        }
    }
    mesh(points, normals, colors, uv)
}
#[derive(Component, Clone, Copy)]
pub struct Limb {
    pub side: f32,
    pub arm: bool,
}
pub fn human_parts(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    skin: Handle<StandardMaterial>,
) -> Entity {
    let leather = materials.add(StandardMaterial {
        base_color: Color::srgb(0.19, 0.12, 0.075),
        perceptual_roughness: 0.95,
        ..default()
    });
    let hair = materials.add(StandardMaterial {
        base_color: Color::srgb(0.20, 0.13, 0.075),
        perceptual_roughness: 0.95,
        ..default()
    });
    let eyes = materials.add(StandardMaterial {
        base_color: Color::srgb(0.055, 0.045, 0.035),
        perceptual_roughness: 0.95,
        ..default()
    });
    let sphere = meshes.add(Sphere::new(1.).mesh().uv(16, 12));
    let limb = meshes.add(
        Capsule3d::new(0.075, 0.30)
            .mesh()
            .longitudes(12)
            .latitudes(8),
    );
    parent.spawn((
        Mesh3d(sphere.clone()),
        MeshMaterial3d(skin.clone()),
        Transform::from_xyz(0., 0.69, 0.).with_scale(Vec3::new(0.17, 0.205, 0.16)),
    ));
    parent.spawn((
        Mesh3d(sphere.clone()),
        MeshMaterial3d(hair),
        Transform::from_xyz(0., 0.79, -0.018).with_scale(Vec3::new(0.172, 0.12, 0.16)),
    ));
    parent.spawn((
        Mesh3d(sphere.clone()),
        MeshMaterial3d(skin.clone()),
        Transform::from_xyz(0., 0.68, 0.16).with_scale(Vec3::new(0.035, 0.045, 0.045)),
    ));
    for x in [-0.065, 0.065] {
        parent.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(eyes.clone()),
            Transform::from_xyz(x, 0.73, 0.149).with_scale(Vec3::splat(0.016)),
        ));
    }
    let belt: Vec<_> = (0..49)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 48.;
            Vec3::new(a.cos() * 0.22, -0.01, a.sin() * 0.16)
        })
        .collect();
    parent.spawn((
        Mesh3d(meshes.add(tube(&belt, 0.024))),
        MeshMaterial3d(leather.clone()),
        Transform::default(),
    ));
    parent.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.075, 0.15))),
        MeshMaterial3d(skin.clone()),
        Transform::from_xyz(0., 0.48, 0.),
    ));
    let shoe = meshes.add(softened_box(Vec3::new(0.15, 0.12, 0.27), 0.045));
    let mut right_arm = None;
    for sign in [-1., 1.] {
        let arm = parent
            .spawn((
                Limb {
                    side: sign,
                    arm: true,
                },
                Transform::from_xyz(sign * 0.285, 0.34, 0.02)
                    .with_rotation(Quat::from_rotation_z(sign * 0.13)),
                Visibility::Inherited,
            ))
            .with_children(|arm| {
                arm.spawn((
                    Mesh3d(limb.clone()),
                    MeshMaterial3d(cloth.clone()),
                    Transform::from_xyz(0., -0.18, 0.),
                ));
                arm.spawn((
                    Mesh3d(sphere.clone()),
                    MeshMaterial3d(skin.clone()),
                    Transform::from_xyz(0., -0.41, 0.01).with_scale(Vec3::new(0.060, 0.080, 0.065)),
                ));
            })
            .id();
        if sign > 0. {
            right_arm = Some(arm);
        }
        parent
            .spawn((
                Limb {
                    side: sign,
                    arm: false,
                },
                Transform::from_xyz(sign * 0.12, -0.23, 0.),
                Visibility::Inherited,
            ))
            .with_children(|leg| {
                leg.spawn((
                    Mesh3d(limb.clone()),
                    MeshMaterial3d(leather.clone()),
                    Transform::from_xyz(0., -0.20, 0.),
                ));
                leg.spawn((
                    Mesh3d(shoe.clone()),
                    MeshMaterial3d(leather.clone()),
                    Transform::from_xyz(0., -0.41, 0.055),
                ));
            });
    }
    right_arm.expect("both arms are authored")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    #[test]
    fn sculpted_surfaces_have_finite_unit_normals_and_outward_winding() {
        let shapes = [
            softened_box(Vec3::ONE, 0.1),
            tunic(),
            thatch_roof(),
            boat_hull(false),
            boat_hull(true),
            boat_deck(),
            tube(&[Vec3::ZERO, Vec3::Z], 0.1),
            foliage(),
            thatch_ends(),
        ];
        for (shape, mesh) in shapes.iter().enumerate() {
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions")
            };
            let Some(VertexAttributeValues::Float32x3(normals)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("normals")
            };
            assert_eq!(points.len(), normals.len());
            for (point, normal) in points.iter().zip(normals) {
                assert!(Vec3::from_array(*point).is_finite());
                assert!(
                    (Vec3::from_array(*normal).length() - 1.).abs() < 0.01,
                    "shape {shape} has bad normal {normal:?}"
                );
            }
            for (triangle, normals) in points
                .as_chunks::<3>()
                .0
                .iter()
                .zip(normals.as_chunks::<3>().0.iter())
            {
                let a = Vec3::from_array(triangle[0]);
                let b = Vec3::from_array(triangle[1]);
                let c = Vec3::from_array(triangle[2]);
                let normal = Vec3::from_array(normals[0])
                    + Vec3::from_array(normals[1])
                    + Vec3::from_array(normals[2]);
                assert!(
                    (b - a).cross(c - a).dot(normal) > -0.0001,
                    "inverted triangle in shape {shape}"
                );
            }
            if shape == 2 || shape == 5 {
                assert!(
                    normals.iter().all(|n| n[1] > 0.),
                    "roof/deck must face upward"
                );
            }
        }
    }
}
