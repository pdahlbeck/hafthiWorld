//! Household members are simulated alongside workers, without giving children adult logistics jobs.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const HOME_TWO_PARTNER: u32 = 6;
pub const HOME_TWO_BORN: u32 = 16;
pub const HOME_TWO_ELDER: u32 = 7;
pub const HOME_TWO_YOUNGER: u32 = 8;
pub const HOME_TWO_MEMBERS: [u32; 3] = [HOME_TWO_PARTNER, HOME_TWO_ELDER, HOME_TWO_YOUNGER];

const YARDS: [[Vec2; 3]; 3] = [
    [
        Vec2::new(-11.4, -1.55),
        Vec2::new(-12.4, -0.5),
        Vec2::new(-12.0, 0.55),
    ],
    [
        Vec2::new(-11.0, -0.8),
        Vec2::new(-10.0, 0.15),
        Vec2::new(-11.2, 1.2),
    ],
    [
        Vec2::new(-10.25, -1.55),
        Vec2::new(-9.45, -0.65),
        Vec2::new(-9.0, 0.35),
    ],
];
const TODDLER_YARD: [Vec2; 3] = [
    Vec2::new(-10.95, -1.20),
    Vec2::new(-10.35, -1.0),
    Vec2::new(-10.72, -0.55),
];
const CHILD_YARD: [Vec2; 3] = [
    Vec2::new(-11.65, -0.30),
    Vec2::new(-10.55, 0.60),
    Vec2::new(-11.70, 1.10),
];
const TIMES: [f64; 6] = [2.4, 4.1, 2.0, 2.8, 3.2, 4.3];
const PERIOD: f64 = 18.8;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FamilyYard {
    seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mother_seconds: Option<f64>,
}

pub struct Pose {
    pub position: Vec2,
    pub yaw: f32,
    pub scale: f32,
    pub stride: f32,
    pub activity: &'static str,
}

impl FamilyYard {
    pub fn advance(&mut self, dt: f64) {
        self.advance_with_mother(dt, false);
    }
    pub fn advance_with_mother(&mut self, dt: f64, away: bool) {
        if dt.is_finite() && dt > 0.0 {
            if away {
                self.freeze_mother();
            } else if let Some(t) = &mut self.mother_seconds {
                *t = (*t + dt) % PERIOD;
            }
            self.seconds = (self.seconds + dt) % PERIOD;
        }
    }
    pub fn freeze_mother(&mut self) {
        self.mother_seconds.get_or_insert(self.seconds);
    }
    pub fn mother_has_clock(&self) -> bool {
        self.mother_seconds.is_some()
    }
    pub fn valid(&self) -> bool {
        (0.0..PERIOD).contains(&self.seconds)
            && self
                .mother_seconds
                .is_none_or(|t| (0.0..PERIOD).contains(&t))
    }
    pub fn pose(&self, i: usize) -> Pose {
        let activities = if i == 0 {
            ["Taking a turn in the yard", "Walking across the farmyard"]
        } else {
            ["Resting between games", "Playing in the yard"]
        };
        self.sample(
            YARDS[i],
            if i == 0 {
                self.mother_seconds.unwrap_or(self.seconds)
            } else {
                self.seconds + [0.0, 4.0, 8.0][i]
            },
            [1.0, 0.72, 0.58][i],
            activities,
        )
    }

    fn growing_child(&self, age: u64) -> Option<Pose> {
        if age < 2 {
            return None;
        }
        let scale = 0.4 + age.saturating_sub(2).min(8) as f32 * 0.035;
        let (path, activities) = if age < 5 {
            (
                TODDLER_YARD,
                ["Resting near the house", "Taking short steps in the yard"],
            )
        } else {
            (CHILD_YARD, ["Resting between games", "Playing in the yard"])
        };
        // Same saved yard clock, but no dependency on the mother's pose.
        Some(self.sample(path, self.seconds + 11.0, scale, activities))
    }

    fn sample(
        &self,
        path: [Vec2; 3],
        elapsed: f64,
        scale: f32,
        activities: [&'static str; 2],
    ) -> Pose {
        let mut t = elapsed % PERIOD;
        for (leg, d) in TIMES.into_iter().enumerate() {
            if t < d || leg == 5 {
                let from = path[leg / 2];
                let to = path[(leg / 2 + 1) % path.len()];
                let direction = to - from;
                let u = (t / d).clamp(0.0, 1.0) as f32;
                let moving = leg % 2 == 0;
                let stride = if moving {
                    (t as f32 * 8.0).sin() * 0.35 * (std::f32::consts::PI * u).sin()
                } else {
                    0.0
                };
                return Pose {
                    position: if moving { from.lerp(to, u) } else { to },
                    yaw: direction.x.atan2(direction.y),
                    scale,
                    stride,
                    activity: activities[usize::from(moving)],
                };
            }
            t -= d;
        }
        unreachable!()
    }
}
pub fn carried_child(s: &crate::simulation::Settlement) -> Option<Transform> {
    let child = s.people.get(HOME_TWO_BORN)?;
    if child.age(s.calendar.year) >= 2 {
        return None;
    }
    let mother = pose(s, HOME_TWO_PARTNER)?;
    let at = mother.position;
    let facing = Quat::from_rotation_y(mother.yaw);
    let origin = Vec3::new(at.x, crate::landscape::height(at), at.y);
    Some(
        Transform::from_translation(
            origin
                + facing
                    * if s.expansion.water_active(HOME_TWO_PARTNER) {
                        Vec3::new(-0.15, 1.15, 0.255)
                    } else {
                        Vec3::new(0.06, 1.15, 0.255)
                    },
        )
        .with_rotation(facing * Quat::from_rotation_z(-0.49)),
    )
}

pub fn pose(s: &crate::simulation::Settlement, id: u32) -> Option<Pose> {
    if id == crate::dairy::MILKER {
        if let Some(pose) = s.expansion.water_pose(id) {
            return Some(pose);
        }
        let m = &s.dairy.as_ref()?.milker;
        return Some(Pose {
            position: m.position,
            yaw: m.facing,
            activity: m.phase.label(),
            scale: 1.,
            stride: if m.phase.walking() {
                (m.position.x * 7. + m.position.y * 5.).sin() * 0.35
            } else {
                0.
            },
        });
    }
    if crate::remote_farm::family::site_for(id).is_some() {
        return s.independent_resident(id)?.pose(id);
    }
    if id == HOME_TWO_BORN {
        let age = s.people.get(id)?.age(s.calendar.year);
        return s.homestead.family.as_ref()?.growing_child(age);
    }
    if id == crate::hunting::HUNTER {
        return Some(s.hunt.as_ref()?.pose());
    }
    if let Some(i) = HOME_TWO_MEMBERS.iter().position(|&member| member == id) {
        s.expansion
            .water_pose(id)
            .or_else(|| Some(s.homestead.family.as_ref()?.pose(i)))
    } else {
        crate::expansion::pose(s, id)
    }
}

pub struct SettlerPlugin;
impl Plugin for SettlerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
        crate::expansion::workshops::install(app);
        crate::expansion::install_smithy(app);
        crate::remote_farm::family::install(app);
        app.add_systems(Update, crate::remote_farm::aftermath::sync);
    }
}
#[derive(Component)]
pub(crate) struct WoodlandTool(pub u32);

#[derive(Component)]
enum MemberVisual {
    Body(u32),
    Limb { id: u32, side: f32, arm: bool },
    Forearm(u32),
    WoodlandTool(u32),
    CatchBundle,
    NamedCatch(usize, usize),
    GameShelf,
    SwaddledChild,
}
// This licensed face is male and adult. Keep it off women and children.
fn textured_yard_actor(id: u32) -> bool {
    matches!(
        id,
        crate::remote_farm::family::GROWER | crate::remote_farm::family::SECOND_GROWER
    ) || id == crate::hunting::HUNTER
        || crate::expansion::member(id).is_some_and(|(_, role)| role == 0)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FamilyFace {
    Woman,
    Girl,
    Boy,
}
impl FamilyFace {
    fn for_member(id: u32) -> Option<Self> {
        if matches!(
            id,
            crate::remote_farm::family::PARTNER | crate::remote_farm::family::SECOND_PARTNER
        ) || id == HOME_TWO_PARTNER
            || crate::expansion::member(id).is_some_and(|(_, role)| role == 1)
        {
            Some(Self::Woman)
        } else if matches!(
            id,
            crate::remote_farm::family::CHILD
                | crate::remote_farm::family::SECOND_CHILD
                | HOME_TWO_YOUNGER
                | 11
                | 25
                | 31
                | 37
                | 43
                | 46
                | 52
                | 58
        ) {
            // Authored daughters on the original and expanded rosters.
            Some(Self::Girl)
        } else if matches!(id, HOME_TWO_ELDER | HOME_TWO_BORN)
            || crate::expansion::member(id).is_some_and(|(_, role)| role == 2)
        {
            Some(Self::Boy)
        } else {
            None
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Woman => "embedded://hafthi_world/models/family-woman.glb",
            Self::Girl => "embedded://hafthi_world/models/family-girl.glb",
            Self::Boy => "embedded://hafthi_world/models/family-boy.glb",
        }
    }
}

#[derive(Component)]
struct FallbackFace(Entity);

fn reveal_face(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    mut commands: Commands,
    roots: Query<&FallbackFace>,
) {
    if let Ok(fallback) = roots.get(ready.entity) {
        commands.entity(fallback.0).despawn();
        commands
            .entity(ready.entity)
            .remove::<FallbackFace>()
            .insert(Visibility::Inherited);
    }
}

fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.105));
    let ball = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("resident head"));
    let skin = materials.add(Color::srgb(0.73, 0.48, 0.33));
    let hair = materials.add(Color::srgb(0.23, 0.15, 0.085));
    let dark = materials.add(Color::srgb(0.17, 0.135, 0.105));
    let eyes = materials.add(Color::srgb(0.11, 0.067, 0.048));
    let linen = materials.add(Color::srgb(0.64, 0.58, 0.45));
    let tool_wood = materials.add(Color::srgb(0.39, 0.24, 0.12));
    let tool_iron = materials.add(Color::srgb(0.32, 0.32, 0.31));
    let tunic = meshes.add(crate::art::tunic());
    let weave = server.load("embedded://hafthi_world/materials/wool-color.png");
    let cloth = [
        Color::srgb(0.48, 0.42, 0.51),
        Color::srgb(0.57, 0.43, 0.32),
        Color::srgb(0.39, 0.49, 0.39),
    ]
    .map(|base_color| {
        materials.add(StandardMaterial {
            base_color,
            base_color_texture: Some(weave.clone()),
            perceptual_roughness: 0.91,
            ..default()
        })
    });

    for (i, id) in HOME_TWO_MEMBERS
        .into_iter()
        .chain(crate::expansion::IDS.into_iter().flatten())
        .chain([crate::hunting::HUNTER, HOME_TWO_BORN])
        .chain(crate::expansion::alternate_resident_ids())
        .chain(crate::remote_farm::family::MEMBERS)
        .chain(crate::remote_farm::family::SECOND_MEMBERS)
        .enumerate()
    {
        let wool = cloth[i % cloth.len()].clone();
        let adult = matches!(
            id,
            crate::remote_farm::family::PARTNER | crate::remote_farm::family::SECOND_PARTNER
        ) || id == HOME_TWO_PARTNER
            || textured_yard_actor(id)
            || crate::expansion::member(id).is_some_and(|(_, role)| role == 1);
        let mut body = commands.spawn((
            MemberVisual::Body(id),
            Name::new(format!("Farmstead resident #{id}")),
            Transform::default(),
            Visibility::Hidden,
        ));
        if textured_yard_actor(id) {
            body.insert(crate::resident::YardHuman(id));
        }
        body.with_children(|c| {
            let shirt_scale = Vec3::new(0.84, if adult { 1.15 } else { 1. }, 0.89);
            c.spawn((
                Mesh3d(tunic.clone()),
                MeshMaterial3d(wool.clone()),
                Transform::from_xyz(0., 0.85, 0.).with_scale(shirt_scale),
            ));
            // Fitted collar and belt mark the silhouette without block-shaped limbs.
            for (mat, at, size) in [
                (
                    &linen,
                    Vec3::new(0., 1.28, 0.006),
                    Vec3::new(0.105, 0.04, 0.091),
                ),
                (
                    &dark,
                    Vec3::new(0., 0.823, 0.),
                    Vec3::new(0.184, 0.038, 0.14),
                ),
            ] {
                c.spawn((
                    Mesh3d(ball.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(at).with_scale(size),
                ));
            }

            let fallback = c
                .spawn((Transform::default(), Visibility::Inherited))
                .with_children(|c| {
                    for (mat, at, size) in [
                        (
                            &skin,
                            Vec3::new(0., 1.35, 0.018),
                            Vec3::new(0.066, 0.11, 0.07),
                        ),
                        (
                            &skin,
                            Vec3::new(0., 1.463, 0.024),
                            Vec3::new(0.117, 0.151, 0.112),
                        ),
                        (
                            &hair,
                            Vec3::new(0., 1.542, -0.024),
                            Vec3::new(0.122, 0.103, 0.103),
                        ),
                        (
                            &skin,
                            Vec3::new(0., 1.456, 0.132),
                            Vec3::new(0.025, 0.036, 0.028),
                        ),
                    ] {
                        c.spawn((
                            Mesh3d(ball.clone()),
                            MeshMaterial3d(mat.clone()),
                            Transform::from_translation(at).with_scale(size),
                        ));
                    }
                    if adult && !textured_yard_actor(id) {
                        c.spawn((
                            Mesh3d(ball.clone()),
                            MeshMaterial3d(hair.clone()),
                            Transform::from_xyz(0., 1.45, -0.107).with_scale(Vec3::splat(0.061)),
                        ));
                    }
                    for side in [-1., 1.] {
                        c.spawn((
                            Mesh3d(ball.clone()),
                            MeshMaterial3d(eyes.clone()),
                            Transform::from_xyz(side * 0.043, 1.491, 0.123)
                                .with_scale(Vec3::new(0.016, 0.008, 0.010)),
                        ));
                    }
                })
                .id();
            if let Some(face) = FamilyFace::for_member(id) {
                c.spawn((
                    WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(face.path()))),
                    Transform::default(),
                    Visibility::Hidden,
                    FallbackFace(fallback),
                ))
                .observe(reveal_face);
            }
            for side in [-1.0_f32, 1.0] {
                for (y, x, length, material, direction) in [
                    (0.67, 0.115, 0.62, dark.clone(), side),
                    (1.2, 0.254, 0.47, wool.clone(), -side),
                ] {
                    c.spawn((
                        MemberVisual::Limb {
                            id,
                            side: direction,
                            arm: y > 1.0,
                        },
                        Transform::from_xyz(x * side, y, 0.),
                        Visibility::Inherited,
                    ))
                    .with_children(|limb| {
                        if y > 1.0 && side > 0. {
                            limb.spawn((
                                Mesh3d(ball.clone()),
                                MeshMaterial3d(material.clone()),
                                Transform::from_xyz(0., -0.12, 0.)
                                    .with_scale(Vec3::new(0.062, 0.162, 0.066)),
                            ));
                            limb.spawn((
                                MemberVisual::Forearm(id),
                                Transform::from_xyz(0., -0.24, 0.),
                                Visibility::Inherited,
                            ))
                            .with_children(|c| {
                                c.spawn((
                                    Mesh3d(ball.clone()),
                                    MeshMaterial3d(material),
                                    Transform::from_xyz(0., -0.10, 0.)
                                        .with_scale(Vec3::new(0.053, 0.142, 0.058)),
                                ));
                                c.spawn((
                                    Mesh3d(ball.clone()),
                                    MeshMaterial3d(skin.clone()),
                                    Transform::from_xyz(0., -0.23, 0.)
                                        .with_scale(Vec3::new(0.041, 0.065, 0.040)),
                                ));
                                if crate::expansion::member(id).is_some_and(|(_, role)| role < 2) {
                                    c.spawn((
                                        WoodlandTool(id),
                                        MemberVisual::WoodlandTool(id),
                                        Transform::from_xyz(0., -0.23, 0.03),
                                        Visibility::Hidden,
                                    ))
                                    .with_children(|tool| {
                                        tool.spawn((
                                            Mesh3d(cube.clone()),
                                            MeshMaterial3d(tool_wood.clone()),
                                            Transform::from_scale(Vec3::new(0.035, 0.45, 0.035)),
                                        ));
                                        tool.spawn((
                                            Mesh3d(cube.clone()),
                                            MeshMaterial3d(tool_iron.clone()),
                                            Transform::from_xyz(0.07, 0.20, 0.)
                                                .with_scale(Vec3::new(0.19, 0.12, 0.06)),
                                        ));
                                    });
                                }
                            });
                        } else {
                            limb.spawn((
                                Mesh3d(ball.clone()),
                                MeshMaterial3d(material),
                                Transform::from_xyz(0., -length / 2., 0.).with_scale(Vec3::new(
                                    0.059,
                                    length * 0.57,
                                    0.06,
                                )),
                            ));
                            let arm = y > 1.;
                            limb.spawn((
                                Mesh3d(ball.clone()),
                                MeshMaterial3d(if arm { skin.clone() } else { dark.clone() }),
                                Transform::from_xyz(
                                    0.,
                                    -length + 0.026,
                                    if arm { 0. } else { 0.042 },
                                )
                                .with_scale(if arm {
                                    Vec3::new(0.042, 0.065, 0.041)
                                } else {
                                    Vec3::new(0.071, 0.047, 0.121)
                                }),
                            ));
                        }
                    });
                }
            }
        });
    }
    let wrap = materials.add(Color::srgb(0.66, 0.51, 0.29));
    commands
        .spawn((
            MemberVisual::SwaddledChild,
            Name::new("Swaddled child #16"),
            Transform::default(),
            Visibility::Hidden,
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(wrap),
                Transform::from_scale(Vec3::new(0.17, 0.33, 0.16)),
            ));
            c.spawn((
                Mesh3d(ball.clone()),
                MeshMaterial3d(skin.clone()),
                Transform::from_xyz(0., 0.17, 0.02).with_scale(Vec3::splat(0.081)),
            ));
        });
    let shelf = crate::hunting::SHELF;
    let pine = materials.add(Color::srgb(0.39, 0.28, 0.17));
    commands
        .spawn((
            MemberVisual::GameShelf,
            Transform::from_xyz(shelf.x, crate::landscape::height(shelf), shelf.y),
            Visibility::Hidden,
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(pine.clone()),
                Transform::from_xyz(0.0, 0.22, 0.0).with_scale(Vec3::new(0.56, 0.065, 0.4)),
            ));
            for side in [-1.0, 1.0] {
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(pine.clone()),
                    Transform::from_xyz(side * 0.21, 0.12, 0.0)
                        .with_scale(Vec3::new(0.10, 0.24, 0.30)),
                ));
            }
        });
    let linen = materials.add(Color::srgb(0.64, 0.53, 0.35));
    let strap = materials.add(Color::srgb(0.41, 0.26, 0.17));
    for visual in std::iter::once(MemberVisual::CatchBundle).chain(
        (0..crate::expansion::SITES.len())
            .flat_map(|slot| (0..2).map(move |offset| MemberVisual::NamedCatch(slot, offset))),
    ) {
        commands
            .spawn((
                visual,
                Name::new("One physical game bundle"),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|c| {
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(linen.clone()),
                    Transform::from_scale(Vec3::new(0.33, 0.22, 0.23)),
                ));
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(strap.clone()),
                    Transform::from_scale(Vec3::new(0.042, 0.228, 0.239)),
                ));
            });
    }
}
fn timber_arm() -> (Quat, Quat) {
    crate::motion::bent_log_arm(Vec3::new(0.254, 1.20, 0.), 0.24, 0.23)
}

fn sync(
    s: Res<crate::simulation::Settlement>,
    clock: Res<crate::simulation::SimulationClock>,
    mut parts: Query<(&MemberVisual, &mut Transform, &mut Visibility)>,
) {
    for (part, mut tr, mut visible) in &mut parts {
        match *part {
            MemberVisual::Body(id) => {
                let Some(pose) = pose(&s, id) else {
                    *visible = Visibility::Hidden;
                    continue;
                };
                *visible = Visibility::Inherited;
                let p = pose.position;
                *tr = Transform::from_xyz(
                    p.x,
                    s.expansion
                        .skiff_floor(id, clock.0)
                        .unwrap_or_else(|| crate::landscape::height(p)),
                    p.y,
                )
                .with_rotation(Quat::from_rotation_y(pose.yaw))
                .with_scale(Vec3::splat(pose.scale));
            }
            MemberVisual::SwaddledChild => {
                if let Some(at) = carried_child(&s) {
                    *tr = at;
                    *visible = Visibility::Inherited;
                } else {
                    *visible = Visibility::Hidden;
                }
            }
            MemberVisual::GameShelf => {
                *visible = if s.hunt.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            MemberVisual::NamedCatch(slot, offset) => {
                let id = s.expansion.member_ids(slot)[offset];
                if let Some(t) = s.expansion.game_bundle(id) {
                    *tr = t;
                    *visible = Visibility::Inherited;
                } else {
                    *visible = Visibility::Hidden;
                }
            }
            MemberVisual::CatchBundle => {
                let Some(hunt) = &s.hunt else {
                    *visible = Visibility::Hidden;
                    continue;
                };
                match hunt.catch {
                    crate::hunting::Catch::None => *visible = Visibility::Hidden,
                    crate::hunting::Catch::Carried(_) => {
                        let p = hunt.position;
                        let rotation = Quat::from_rotation_y(hunt.facing);
                        let origin = Vec3::new(p.x, crate::landscape::height(p), p.y);
                        *tr = Transform::from_translation(
                            origin + rotation * Vec3::new(0.27, 0.93, 0.28),
                        )
                        .with_rotation(rotation);
                        *visible = Visibility::Inherited;
                    }
                    crate::hunting::Catch::Pantry(_) => {
                        let p = crate::hunting::SHELF;
                        *tr = Transform::from_xyz(p.x, crate::landscape::height(p) + 0.33, p.y);
                        *visible = Visibility::Inherited;
                    }
                }
            }
            MemberVisual::WoodlandTool(id) => {
                *visible = if s.expansion.forestry_felling(id) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            MemberVisual::Forearm(id) => {
                tr.rotation = if crate::expansion::carries_log(&s.expansion, id) {
                    timber_arm().1
                } else {
                    Quat::IDENTITY
                };
            }
            MemberVisual::Limb { id, side, arm } => {
                if let Some(pose) = pose(&s, id) {
                    let timber = crate::expansion::carries_log(&s.expansion, id);
                    if timber && arm && side < 0. {
                        tr.rotation = timber_arm().0;
                        continue;
                    }
                    let hauling = arm
                        && !timber
                        && (side < 0.
                            || s.expansion.equipment_carrying(id)
                            || s.expansion.ale_carrying(id)
                            || s.expansion.textile_carrying(id))
                        && ((id == crate::hunting::HUNTER
                            && s.hunt.as_ref().is_some_and(|h| {
                                matches!(h.catch, crate::hunting::Catch::Carried(_))
                            }))
                            || crate::expansion::is_carrying(&s.expansion, id));
                    let cradling = id == HOME_TWO_PARTNER
                        && arm
                        && carried_child(&s).is_some()
                        && (!s.expansion.water_active(id) || side > 0.);
                    let pitch = if s.expansion.skiff_afloat(id) {
                        if arm {
                            if s.expansion.skiff_rowing(id) {
                                -1.05 + (clock.0 as f32 * 5.2).sin() * 0.32
                            } else {
                                -0.88
                            }
                        } else {
                            -1.25
                        }
                    } else if arm && s.expansion.forestry_felling(id) {
                        -1.1 + (clock.0 as f32 * 5.5).sin() * 0.8
                    } else if cradling {
                        -0.95
                    } else if hauling {
                        -0.75
                    } else if arm
                        && let Some(t) = s
                            .expansion
                            .salting_motion(id)
                            .or_else(|| s.expansion.workshop_elapsed(id))
                            .or_else(|| s.expansion.pasture_motion(id))
                            .or_else(|| s.expansion.water_motion(id))
                            .or_else(|| s.expansion.herd_motion(id))
                    {
                        -0.85 + (t * 6. + side).sin() * 0.21
                    } else {
                        side * pose.stride
                    };
                    tr.rotation = Quat::from_rotation_x(pitch);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_use_age_appropriate_heads_without_replacing_the_worker_rig() {
        for id in [6, 10, 13, 18, 21, 24, 27] {
            assert_eq!(FamilyFace::for_member(id), Some(FamilyFace::Woman));
        }
        for id in [8, 11, 25] {
            assert_eq!(FamilyFace::for_member(id), Some(FamilyFace::Girl));
        }
        for id in [7, 14, 16, 19, 22, 28] {
            assert_eq!(FamilyFace::for_member(id), Some(FamilyFace::Boy));
        }
        for id in [1, 3, 9, 12, 15, 17, 20, 23, 26] {
            assert_eq!(FamilyFace::for_member(id), None);
        }
    }

    #[test]
    fn yard_paths_are_clear_and_members_pause_as_well_as_walk() {
        let mut family = FamilyYard::default();
        for _ in 0..400 {
            for i in 0..3 {
                let pose = family.pose(i);
                assert!(
                    crate::world::walkable(pose.position),
                    "{i}: {}",
                    pose.position
                );
            }
            family.advance(0.1);
        }
        let mut family = FamilyYard::default();
        let initial = family.pose(0).position;
        family.advance(1.0);
        assert!(family.pose(0).position.distance(initial) > 0.3);
        family.advance(2.0);
        let stopped = family.pose(0).position;
        family.advance(1.0);
        assert_eq!(family.pose(0).position, stopped);
        let mut restored: FamilyYard =
            serde_json::from_slice(&serde_json::to_vec(&family).unwrap()).unwrap();
        family.advance(3.0);
        restored.advance(3.0);
        assert_eq!(family.pose(0).position, restored.pose(0).position);
    }

    #[test]
    fn child_walks_and_rests_on_two_distinct_walkable_routes() {
        let mut yard = FamilyYard::default();
        assert!(yard.growing_child(1).is_none());
        let mut toddler_moves = false;
        let mut toddler_rests = false;
        let mut child_plays = false;
        for _ in 0..188 {
            let toddler = yard.growing_child(2).unwrap();
            let child = yard.growing_child(5).unwrap();
            assert!(crate::world::walkable(toddler.position));
            assert!(crate::world::walkable(child.position));
            assert!(child.scale > toddler.scale);
            assert!(child.position.distance(toddler.position) > 0.2);
            toddler_moves |= toddler.activity == "Taking short steps in the yard";
            toddler_rests |= toddler.activity == "Resting near the house";
            child_plays |= child.activity == "Playing in the yard";
            yard.advance(0.1);
        }
        assert!(toddler_moves && toddler_rests && child_plays);
    }
}
