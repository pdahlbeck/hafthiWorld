//! A persistent flock, timed fleece regrowth and physical wool transport.
use crate::grazing::{Patch, Pose, sample};
use crate::simulation::{STOCKPILE, Settlement, Worker};
use bevy::prelude::*;

pub const SHEEP_COUNT: usize = 2;
pub const WOOL_PER_SHEEP: usize = 2;
pub const WOOL_UNITS: usize = SHEEP_COUNT * WOOL_PER_SHEEP;
pub const PASTURE_GATE: Vec2 = Vec2::new(6.5, -1.8);
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WoolLocation {
    Fleece,
    Ground,
    Carried,
    Stored,
    Trader,
    Aboard,
    Exported,
}
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Sheep {
    #[serde(with = "crate::session::vector")]
    pub position: Vec2,
    pub yaw: f32,
    pub ordered: bool,
    pub shorn: bool,
    grazing_seconds: f64,
}
#[derive(Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct Flock {
    pub sheep: [Sheep; SHEEP_COUNT],
    pub wool: [WoolLocation; WOOL_UNITS],
    #[serde(default)]
    pub regrowth_remaining: [f64; SHEEP_COUNT],
    #[serde(with = "crate::session::vectors")]
    pub ground: [Vec2; WOOL_UNITS],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    craft_wool: Option<CraftWool>,
}
/// A small, loose batch kept beside the clipping spot, not one of the
/// four full-size trade bundles. This first slice has room for only one.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct CraftWool {
    #[serde(with = "crate::session::vector")]
    position: Vec2,
    #[serde(default, skip_serializing_if = "CraftLocation::is_ground")]
    location: CraftLocation,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum CraftLocation {
    #[default]
    Ground,
    Reserved(u32),
    Carried(u32),
    Home(u32),
}
impl CraftLocation {
    fn is_ground(&self) -> bool {
        *self == Self::Ground
    }
}

const CRAFT_SHEEP: usize = 0;
const CRAFT_DROP: Vec2 = Vec2::new(0.0, 1.26);
const PATCHES: [[Patch; 4]; SHEEP_COUNT] = [
    [
        Patch::new(6.10, -3.70, 5.0),
        Patch::new(6.38, -2.72, 8.5),
        Patch::new(5.89, -2.94, 6.0),
        Patch::new(5.94, -4.13, 9.0),
    ],
    [
        Patch::new(7.50, -3.70, 7.5),
        Patch::new(7.85, -4.13, 5.5),
        Patch::new(7.90, -2.71, 8.0),
        Patch::new(7.29, -2.92, 6.8),
    ],
];
impl Sheep {
    fn grazing(&self, id: usize) -> Pose {
        sample(&PATCHES[id], 0.47, self.grazing_seconds)
    }

    fn held(&self) -> bool {
        self.ordered && !self.shorn
    }
}
impl Default for Flock {
    fn default() -> Self {
        Self {
            sheep: std::array::from_fn(|i| Sheep {
                position: PATCHES[i][0].at,
                yaw: sample(&PATCHES[i], 0.47, 0.0).yaw,
                ordered: false,
                shorn: false,
                grazing_seconds: 0.0,
            }),
            wool: [WoolLocation::Fleece; WOOL_UNITS],
            regrowth_remaining: [0.0; SHEEP_COUNT],
            ground: [Vec2::ZERO; WOOL_UNITS],
            craft_wool: None,
        }
    }
}
impl Flock {
    pub fn shearing_pending(&self) -> bool {
        self.sheep.iter().any(|s| s.ordered && !s.shorn)
            || self.wool.contains(&WoolLocation::Ground)
    }

    pub fn request_shear(&mut self) -> bool {
        let mut accepted = false;
        for sheep in &mut self.sheep {
            if !sheep.ordered && !sheep.shorn {
                sheep.ordered = true;
                accepted = true;
            }
        }
        accepted
    }
    pub fn graze(&mut self, seconds: f64) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        for remaining in &mut self.regrowth_remaining {
            *remaining = (*remaining - seconds).max(0.0);
        }
        for (i, sheep) in self.sheep.iter_mut().enumerate() {
            // An ordered sheep holds still for the worker; after shearing it can
            // graze again. Ground wool keeps its own fixed drop position.
            if sheep.held() {
                continue;
            }
            sheep.grazing_seconds += seconds;
            let pose = sheep.grazing(i);
            sheep.position = pose.position;
            sheep.yaw = pose.yaw;
        }
    }
    pub fn clip(&mut self, i: usize) -> bool {
        self.clip_with_craft(i, true)
    }
    pub(crate) fn clip_local(&mut self, i: usize) -> bool {
        self.clip_with_craft(i, false)
    }
    fn clip_with_craft(&mut self, i: usize, craft: bool) -> bool {
        let Some(sheep) = self.sheep.get_mut(i) else {
            return false;
        };
        if !sheep.ordered || sheep.shorn {
            return false;
        }
        sheep.shorn = true;
        self.regrowth_remaining[i] = crate::calendar::YEAR_SECONDS;
        for offset in 0..WOOL_PER_SHEEP {
            let index = i * WOOL_PER_SHEEP + offset;
            self.wool[index] = WoolLocation::Ground;
            self.ground[index] = sheep.position + Vec2::new(offset as f32 * 0.4 - 0.2, 0.75);
        }
        let craft_drop = sheep.position + CRAFT_DROP;
        if craft && i == CRAFT_SHEEP && self.craft_wool.is_none() && craft_drop_is_valid(craft_drop)
        {
            self.craft_wool = Some(CraftWool {
                position: craft_drop,
                location: CraftLocation::Ground,
            });
        }
        true
    }

    pub(crate) fn craft_wool_at(&self) -> Option<Vec2> {
        self.craft_wool
            .filter(|w| {
                matches!(
                    w.location,
                    CraftLocation::Ground | CraftLocation::Reserved(_)
                )
            })
            .map(|w| w.position)
    }

    #[cfg(test)]
    pub(crate) fn craft_source_for_test(&self) -> Option<Vec2> {
        self.craft_wool.map(|w| w.position)
    }

    pub(crate) fn craft_location(&self) -> Option<CraftLocation> {
        self.craft_wool.map(|w| w.location)
    }

    pub(crate) fn reserve_craft(&mut self, home: u32) -> bool {
        let Some(w) = &mut self.craft_wool else {
            return false;
        };
        if w.location != CraftLocation::Ground {
            return false;
        }
        w.location = CraftLocation::Reserved(home);
        true
    }

    pub(crate) fn pickup_craft(&mut self, home: u32) -> bool {
        let Some(w) = &mut self.craft_wool else {
            return false;
        };
        if w.location != CraftLocation::Reserved(home) {
            return false;
        }
        w.location = CraftLocation::Carried(home);
        true
    }

    pub(crate) fn deliver_craft(&mut self, home: u32) {
        let w = self.craft_wool.as_mut().expect("existing craft wool");
        assert_eq!(w.location, CraftLocation::Carried(home));
        w.location = CraftLocation::Home(home);
    }

    pub(crate) fn valid_craft_wool(&self, retired_rounds: u64) -> bool {
        // After an annual trade reset either sheep can be unshorn again,
        // without destroying the separate locks still on the ground.
        self.craft_wool.is_none_or(|wool| {
            craft_drop_is_valid(wool.position)
                && (self.sheep[CRAFT_SHEEP].shorn || retired_rounds > 0)
        })
    }

    pub(crate) fn valid_local_state(&self) -> bool {
        self.regrowth_remaining
            .iter()
            .all(|v| v.is_finite() && (0.0..=crate::calendar::YEAR_SECONDS).contains(v))
            && self.ground.iter().all(|v| v.is_finite())
            && self.sheep.iter().enumerate().all(|(i, s)| {
                if !s.grazing_seconds.is_finite()
                    || s.grazing_seconds < 0.
                    || !s.position.is_finite()
                    || !s.yaw.is_finite()
                {
                    return false;
                }
                let expected = s.grazing(i);
                s.position.distance(expected.position) < 0.001
                    && (s.yaw - expected.yaw).abs() < 0.001
            })
    }
    pub fn count(&self, location: WoolLocation) -> usize {
        self.wool.iter().filter(|&&w| w == location).count()
    }
}
fn craft_drop_is_valid(at: Vec2) -> bool {
    let source = at - CRAFT_DROP;
    // Each grazing route stays inside its patch bounds.
    let (low, high) = PATCHES[CRAFT_SHEEP].iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(low, high), patch| (low.min(patch.at), high.max(patch.at)),
    );
    let margin = Vec2::splat(0.02);
    at.is_finite()
        && source.cmpge(low - margin).all()
        && source.cmple(high + margin).all()
        && crate::world::walkable(at)
}

// The visible panels run on the centre lines of the existing blocking strips.
const FENCE_EDGES: [(Vec2, Vec2, u32); 3] = [
    (Vec2::new(5.2, -2.35), Vec2::new(5.2, -4.9), 5),
    (Vec2::new(5.2, -4.9), Vec2::new(8.4, -4.9), 6),
    (Vec2::new(8.4, -4.9), Vec2::new(8.4, -2.35), 5),
];
/// Three visible fence sides; the entire southern approach remains open.
pub fn fence_blocks(p: Vec2) -> bool {
    ((p.x - 5.2).abs() < 0.25 || (p.x - 8.4).abs() < 0.25) && (-5.1..=-2.2).contains(&p.y)
        || (p.y + 4.9).abs() < 0.25 && (4.95..=8.65).contains(&p.x)
}
pub struct LivestockPlugin;
impl Plugin for LivestockPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (sync, sync_textile_bench));
    }
}
#[derive(Component)]
enum LivestockVisual {
    Animal(usize),
    Coat(usize),
    Head(usize),
    Leg(usize, bool, bool),
    Wool(usize),
    CraftWool,
    Rack,
}
#[derive(Component)]
struct PastureSite(usize); // 0 founding, 1.. migrant slots
#[derive(Component)]
enum TextileTool {
    Bench,
    Spindle,
    Loom,
    Warp,
}
#[derive(Resource)]
struct CraftMeshes {
    raw: Handle<Mesh>,
    prepared: Handle<Mesh>,
    yarn: Handle<Mesh>,
    panel: Handle<Mesh>,
    cloth: Handle<Mesh>,
}
#[derive(Resource)]
struct CoatColors {
    fleece: Handle<StandardMaterial>,
    shorn: Handle<StandardMaterial>,
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(crate::art::wattle(&FENCE_EDGES))),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.96,
            ..default()
        })),
        Transform::default(),
        Name::new("Woven sheepfold with open yard side"),
    ));
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.09));
    let fleece = materials.add(Color::srgb(0.77, 0.75, 0.65));
    let shorn = materials.add(Color::srgb(0.49, 0.46, 0.39));
    let dark = materials.add(Color::srgb(0.15, 0.14, 0.12));
    let sphere = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("sheep mesh"));
    let bundle = meshes.add(crate::art::fleece_bundle());
    let plank = materials.add(Color::srgb(0.38, 0.27, 0.17));
    for site in 0..=crate::expansion::SITES.len() {
        if site > 0 {
            commands
                .spawn((
                    Transform::default(),
                    Visibility::Hidden,
                    PastureSite(site),
                    LivestockVisual::Rack,
                    Name::new("Household wool platform"),
                ))
                .with_children(|rack| {
                    for z in [-0.23, 0., 0.23] {
                        rack.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(plank.clone()),
                            Transform::from_xyz(0., 0.22, z).with_scale(Vec3::new(2., 0.09, 0.22)),
                        ));
                    }
                    for x in [-0.76, 0.76] {
                        rack.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(plank.clone()),
                            Transform::from_xyz(x, 0.11, 0.)
                                .with_scale(Vec3::new(0.14, 0.22, 0.77)),
                        ));
                    }
                });
        }
        for i in 0..SHEEP_COUNT {
            commands
                .spawn((
                    Transform::default(),
                    if site == 0 {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    },
                    LivestockVisual::Animal(i),
                    PastureSite(site),
                ))
                .with_children(|animal| {
                    animal.spawn((
                        Mesh3d(sphere.clone()),
                        MeshMaterial3d(fleece.clone()),
                        Transform::from_xyz(0.0, 0.62, 0.0).with_scale(Vec3::new(0.42, 0.38, 0.62)),
                        LivestockVisual::Coat(i),
                        PastureSite(site),
                    ));
                    for x in [-0.23, 0.23] {
                        for z in [-0.32, 0.32] {
                            animal.spawn((
                                Mesh3d(cube.clone()),
                                MeshMaterial3d(dark.clone()),
                                Transform::from_xyz(x, 0.27, z)
                                    .with_scale(Vec3::new(0.075, 0.50, 0.075)),
                                LivestockVisual::Leg(i, x > 0.0, z > 0.0),
                                PastureSite(site),
                            ));
                        }
                    }
                    animal
                        .spawn((
                            Transform::from_xyz(0.0, 0.65, 0.58),
                            Visibility::Inherited,
                            LivestockVisual::Head(i),
                            PastureSite(site),
                        ))
                        .with_children(|head| {
                            head.spawn((
                                Mesh3d(sphere.clone()),
                                MeshMaterial3d(dark.clone()),
                                Transform::default().with_scale(Vec3::new(0.19, 0.22, 0.27)),
                            ));
                            for x in [-0.22, 0.22] {
                                head.spawn((
                                    Mesh3d(sphere.clone()),
                                    MeshMaterial3d(dark.clone()),
                                    Transform::from_xyz(x, 0.12, -0.01)
                                        .with_scale(Vec3::new(0.15, 0.045, 0.06)),
                                ));
                            }
                        });
                });
        }
        for i in 0..WOOL_UNITS {
            commands.spawn((
                Mesh3d(bundle.clone()),
                MeshMaterial3d(fleece.clone()),
                Transform::default(),
                Visibility::Hidden,
                LivestockVisual::Wool(i),
                PastureSite(site),
                Name::new(if site == 0 {
                    format!("Wool {i}")
                } else {
                    format!("Farmstead {} fleece {i}", site + 2)
                }),
            ));
        }
    }
    let raw = meshes.add(crate::art::craft_wool_locks());
    let prepared = meshes.add(crate::art::prepared_wool());
    let yarn = meshes.add(crate::art::wool_yarn_skein());
    commands.insert_resource(CraftMeshes {
        raw: raw.clone(),
        prepared,
        yarn,
        panel: meshes.add(crate::art::loom_cloth()),
        cloth: meshes.add(crate::art::folded_wool_cloth()),
    });
    commands.spawn((
        PastureSite(0),
        Mesh3d(raw),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.83, 0.73, 0.59),
            perceptual_roughness: 0.98,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        LivestockVisual::CraftWool,
        Name::new("Loose craft wool at the sheepfold"),
    ));
    // A small wooden workbench with two trestles and a pair of abstract fibre combs.
    commands
        .spawn((
            TextileTool::Bench,
            Transform::default(),
            Visibility::Hidden,
            Name::new("Wool preparation bench"),
        ))
        .with_children(|table| {
            for z in [-0.15, 0.15] {
                table.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plank.clone()),
                    Transform::from_xyz(0., 0.65, z).with_scale(Vec3::new(0.87, 0.10, 0.30)),
                ));
            }
            for x in [-0.32, 0.32] {
                for z in [-0.19, 0.19] {
                    table.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(plank.clone()),
                        Transform::from_xyz(x, 0.32, z).with_scale(Vec3::new(0.10, 0.64, 0.10)),
                    ));
                }
            }
            for (x, z, angle) in [(0.29, -0.15, 0.3), (-0.29, -0.16, -0.32)] {
                table.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plank.clone()),
                    Transform::from_xyz(x, 0.735, z)
                        .with_rotation(Quat::from_rotation_y(angle))
                        .with_scale(Vec3::new(0.09, 0.045, 0.24)),
                ));
                for i in -2..=2 {
                    table.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(dark.clone()),
                        Transform::from_xyz(x + i as f32 * 0.015, 0.765, z + 0.07)
                            .with_scale(Vec3::new(0.009, 0.075, 0.018)),
                    ));
                }
            }
        });
    // A small clay/stone whorl on a tapered wooden shaft. Its spin and
    // hanging thread are driven by the actual saved work phase, not wall time.
    let shaft = meshes.add(Cylinder::new(0.012, 0.30));
    let whorl = meshes.add(Cylinder::new(0.055, 0.025));
    let thread = meshes.add(Cylinder::new(0.003, 0.14));
    let stone = materials.add(Color::srgb(0.49, 0.42, 0.32));
    let yarn_colour = materials.add(Color::srgb(0.85, 0.75, 0.56));
    commands
        .spawn((
            TextileTool::Spindle,
            Transform::default(),
            Visibility::Hidden,
            Name::new("Hand spindle and suspended thread"),
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(shaft),
                MeshMaterial3d(plank.clone()),
                Transform::from_xyz(0., 0., 0.),
            ));
            c.spawn((
                Mesh3d(whorl),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(0., -0.085, 0.),
            ));
            c.spawn((
                Mesh3d(thread),
                MeshMaterial3d(yarn_colour.clone()),
                Transform::from_xyz(0., 0.21, 0.),
            ));
        });
    // A small upright warp-weighted frame. Clay weights are tools; the warp
    // and growing textile show the same batch during the saved weaving phase.
    commands
        .spawn((
            TextileTool::Loom,
            Transform::default(),
            Visibility::Hidden,
            Name::new("Upright wool loom"),
        ))
        .with_children(|c| {
            for x in [-0.40, 0.40] {
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plank.clone()),
                    Transform::from_xyz(x, 0.72, 0.).with_scale(Vec3::new(0.09, 1.44, 0.10)),
                ));
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plank.clone()),
                    Transform::from_xyz(x, 0.08, 0.).with_scale(Vec3::new(0.14, 0.16, 0.48)),
                ));
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plank.clone()),
                    Transform::from_xyz(x, 0.26, 0.13)
                        .with_rotation(Quat::from_rotation_x(0.45))
                        .with_scale(Vec3::new(0.07, 0.42, 0.07)),
                ));
            }
            for (y, width, thick) in [
                (1.37, 0.96, 0.095),
                (0.36, 0.78, 0.055),
                (0.95, 0.83, 0.035),
            ] {
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(plank.clone()),
                    Transform::from_xyz(0., y, -0.045).with_scale(Vec3::new(width, thick, thick)),
                ));
            }
        });
    let warp_thread = meshes.add(Cylinder::new(0.0032, 0.94));
    let clay_weight = meshes.add(Sphere::new(1.));
    commands
        .spawn((
            TextileTool::Warp,
            Transform::default(),
            Visibility::Hidden,
            Name::new("Warp and clay weights of the active wool batch"),
        ))
        .with_children(|c| {
            for n in 0..28 {
                let x = (n as f32 - 13.5) * 0.020;
                c.spawn((
                    Mesh3d(warp_thread.clone()),
                    MeshMaterial3d(yarn_colour.clone()),
                    Transform::from_xyz(x, 0.81, 0.032),
                ));
            }
            for n in 0..7 {
                let x = (n as f32 - 3.) * 0.083;
                c.spawn((
                    Mesh3d(clay_weight.clone()),
                    MeshMaterial3d(stone.clone()),
                    Transform::from_xyz(x, 0.29 - (n % 2) as f32 * 0.027, 0.032)
                        .with_scale(Vec3::new(0.032, 0.065, 0.024)),
                ));
            }
        });
    commands.insert_resource(CoatColors { fleece, shorn });
}
type LivestockParts<'w, 's> = Query<
    'w,
    's,
    (
        &'static LivestockVisual,
        &'static PastureSite,
        &'static mut Transform,
        &'static mut Visibility,
        Option<&'static mut MeshMaterial3d<StandardMaterial>>,
        Option<&'static mut Mesh3d>,
    ),
>;
fn sync(
    settlement: Res<Settlement>,
    workers: Query<&Worker>,
    colors: Res<CoatColors>,
    craft_meshes: Res<CraftMeshes>,
    mut parts: LivestockParts,
) {
    for (part, site, mut transform, mut visible, material, mesh) in &mut parts {
        let local = site
            .0
            .checked_sub(1)
            .and_then(|slot| settlement.expansion.local_pasture(slot));
        let leading = local.and_then(|p| p.leading());
        let Some(flock) = (if site.0 == 0 {
            Some(&settlement.flock)
        } else {
            local.and_then(|p| p.flock.as_ref())
        }) else {
            // Paid sheep follow the named purchaser until the actual pasture arrival.
            if let Some((at, yaw)) = leading {
                match *part {
                    LivestockVisual::Animal(i) => {
                        let forward = Vec2::new(yaw.sin(), yaw.cos());
                        let right = Vec2::new(yaw.cos(), -yaw.sin());
                        let pos =
                            at - forward * (1.0 + i as f32 * 0.7) + right * (i as f32 - 0.5) * 0.65;
                        *visible = Visibility::Inherited;
                        transform.translation =
                            Vec3::new(pos.x, crate::landscape::height(pos), pos.y);
                        transform.rotation = Quat::from_rotation_y(yaw);
                    }
                    LivestockVisual::Coat(_) => {
                        transform.scale = Vec3::new(0.42, 0.38, 0.62);
                        if let Some(mut material) = material {
                            material.0 = colors.fleece.clone();
                        }
                    }
                    LivestockVisual::Head(_) => {
                        transform.rotation = Quat::IDENTITY;
                    }
                    LivestockVisual::Leg(i, right, front) => {
                        let step = (at.x * 7. + at.y * 5. + i as f32).sin() * 0.32;
                        let swing = if right == front { step } else { -step };
                        transform.rotation = Quat::from_rotation_x(swing);
                        transform.translation.z =
                            if front { 0.32 } else { -0.32 } - swing.sin() * 0.18;
                    }
                    LivestockVisual::Wool(_) | LivestockVisual::Rack => {
                        *visible = Visibility::Hidden
                    }
                    LivestockVisual::CraftWool => {}
                }
            } else if matches!(
                part,
                LivestockVisual::Animal(_) | LivestockVisual::Wool(_) | LivestockVisual::Rack
            ) {
                *visible = Visibility::Hidden;
            }
            continue;
        };
        match *part {
            LivestockVisual::Animal(i) => {
                let sheep = &flock.sheep[i];
                let (pos, yaw, height) = local.map_or((sheep.position, sheep.yaw, 0.2), |p| {
                    let pos = p.map(sheep.position);
                    (pos, sheep.yaw + p.angle(), crate::landscape::height(pos))
                });
                *visible = Visibility::Inherited;
                transform.translation = Vec3::new(pos.x, height, pos.y);
                transform.rotation = Quat::from_rotation_y(yaw);
            }
            LivestockVisual::Coat(i) => {
                let shorn = flock.sheep[i].shorn;
                let grown = if shorn {
                    (1.0 - flock.regrowth_remaining[i] / crate::calendar::YEAR_SECONDS) as f32
                } else {
                    1.0
                };
                transform.scale =
                    Vec3::new(0.34, 0.28, 0.52).lerp(Vec3::new(0.42, 0.38, 0.62), grown);

                let color = if grown < 0.5 {
                    &colors.shorn
                } else {
                    &colors.fleece
                };
                if let Some(mut material) = material
                    && material.0 != *color
                {
                    material.0 = color.clone();
                }
            }
            LivestockVisual::Head(i) => {
                let sheep = &flock.sheep[i];
                let lower = if sheep.held() {
                    0.0
                } else {
                    sheep.grazing(i).head_down
                };
                transform.rotation = Quat::from_rotation_x(0.68 * lower);
            }
            LivestockVisual::Leg(i, right, front) => {
                let sheep = &flock.sheep[i];
                let swing = if sheep.held() {
                    0.0
                } else {
                    sheep.grazing(i).step
                };
                let swing = if right == front { swing } else { -swing };
                transform.rotation = Quat::from_rotation_x(swing);
                transform.translation.z = if front { 0.32 } else { -0.32 } - swing.sin() * 0.18;
            }
            LivestockVisual::Rack => {
                let Some(local) = local else {
                    continue;
                };
                let p = local.rack_position();
                *visible = Visibility::Inherited;
                transform.translation = Vec3::new(p.x, crate::landscape::height(p), p.y);
                transform.rotation = Quat::from_rotation_y(local.angle());
            }
            LivestockVisual::CraftWool => {
                if let Some(mut mesh) = mesh {
                    let wanted = if settlement.expansion.weaving_progress().is_some() {
                        &craft_meshes.panel
                    } else if settlement.expansion.wool_woven() {
                        &craft_meshes.cloth
                    } else if settlement.expansion.wool_spun() {
                        &craft_meshes.yarn
                    } else if settlement.expansion.wool_prepared() {
                        &craft_meshes.prepared
                    } else {
                        &craft_meshes.raw
                    };
                    if mesh.0 != *wanted {
                        mesh.0 = wanted.clone();
                    }
                }
                let position = settlement
                    .expansion
                    .textile_wool_position()
                    .or_else(|| match flock.craft_location() {
                        Some(CraftLocation::Carried(home)) => {
                            crate::expansion::craft_carrier(&settlement.expansion, home)
                        }
                        Some(CraftLocation::Home(home)) => {
                            crate::expansion::craft_home_position(home)
                                .map(|p| Vec3::new(p.x, crate::landscape::height(p) + 0.05, p.y))
                        }
                        _ => flock
                            .craft_wool_at()
                            .map(|p| Vec3::new(p.x, crate::landscape::height(p) + 0.05, p.y)),
                    });
                if let Some(position) = position {
                    transform.translation = position;
                    transform.rotation = settlement.expansion.textile_wool_rotation();
                    transform.scale = settlement
                        .expansion
                        .weaving_progress()
                        .map_or(Vec3::ONE, |progress| {
                            Vec3::new(1., (progress * 0.96 + 0.04).clamp(0.04, 1.), 1.)
                        });
                    *visible = Visibility::Visible;
                } else {
                    *visible = Visibility::Hidden;
                }
            }
            LivestockVisual::Wool(i) => {
                if let Some(local) = local {
                    if let Some((p, offset)) = local.bundle_pose(i) {
                        *visible = Visibility::Visible;
                        transform.translation =
                            Vec3::new(p.x, crate::landscape::height(p) + 0.13 + offset, p.y);
                        transform.scale = Vec3::splat(0.76);
                        transform.rotation =
                            Quat::from_rotation_y(local.angle() + std::f32::consts::FRAC_PI_2);
                    } else {
                        *visible = Visibility::Hidden;
                    }
                    continue;
                }
                let (p, y) = match flock.wool[i] {
                    WoolLocation::Fleece | WoolLocation::Exported => {
                        *visible = Visibility::Hidden;
                        continue;
                    }
                    WoolLocation::Ground => (flock.ground[i], 0.4),
                    WoolLocation::Carried => {
                        let Some(worker) = workers.iter().find(|w| w.carrying_wool == Some(i))
                        else {
                            *visible = Visibility::Hidden;
                            continue;
                        };
                        (worker.position + Vec2::new(0.3, 0.0), 1.0)
                    }
                    WoolLocation::Aboard => {
                        let p = crate::shipping::cargo_position(&settlement.voyage, i);
                        (Vec2::new(p.x, p.z), p.y)
                    }
                    WoolLocation::Trader => (crate::trade::wool_position(i), 0.4),
                    WoolLocation::Stored => {
                        (STOCKPILE + Vec2::new(0.6 + i as f32 * 0.28, -0.6), 0.4)
                    }
                };
                *visible = Visibility::Visible;
                transform.translation = Vec3::new(p.x, y, p.y);
                transform.scale = Vec3::splat(0.88);
                transform.rotation = Quat::from_rotation_y(
                    std::f32::consts::FRAC_PI_2 + (i % 3) as f32 * 0.12 - 0.12,
                );
            }
        }
    }
}

fn sync_textile_bench(
    settlement: Res<Settlement>,
    mut tools: Query<(&TextileTool, &mut Transform, &mut Visibility)>,
) {
    let expansion = &settlement.expansion;
    let at = |p: Vec2| Transform::from_xyz(p.x, crate::landscape::height(p), p.y);
    for (tool, mut transform, mut visible) in &mut tools {
        let pose = match tool {
            TextileTool::Bench => expansion.textile_bench().map(at),
            TextileTool::Spindle => expansion.spindle_transform(),
            TextileTool::Loom => expansion.textile_loom().map(at),
            TextileTool::Warp => expansion
                .weaving_progress()
                .and_then(|_| expansion.textile_loom())
                .map(at),
        };
        if let Some(t) = pose {
            *transform = t;
            *visible = Visibility::Inherited;
        } else {
            *visible = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::CameraRig,
        farming::{CropPhase, GRAIN_UNITS, GrainLocation},
        simulation::{BUILD_COST, LogLocation, SimulationPlugin, TOTAL_LOGS, Task},
    };
    fn balance(s: &Settlement, w: &Worker) {
        let flock = &s.flock;
        assert_eq!(
            flock.count(WoolLocation::Carried),
            usize::from(w.carrying_wool.is_some())
        );
        assert!(
            usize::from(w.carrying.is_some())
                + usize::from(w.carrying_grain.is_some())
                + usize::from(w.carrying_wool.is_some())
                <= 1
        );
        assert_eq!(
            [
                WoolLocation::Fleece,
                WoolLocation::Ground,
                WoolLocation::Carried,
                WoolLocation::Stored
            ]
            .iter()
            .map(|&v| flock.count(v))
            .sum::<usize>(),
            WOOL_UNITS
        );
        for (i, sheep) in flock.sheep.iter().enumerate() {
            assert!(crate::world::walkable(sheep.position));
            assert_eq!(
                flock.wool[i * WOOL_PER_SHEEP..(i + 1) * WOOL_PER_SHEEP]
                    .iter()
                    .filter(|&&v| v == WoolLocation::Fleece)
                    .count(),
                if sheep.shorn { 0 } else { WOOL_PER_SHEEP }
            );
        }
        assert!(
            crate::world::walkable(w.position),
            "blocked route {:?} {:?}",
            w.task,
            w.position
        );
    }
    #[test]
    fn grazing_is_deterministic_and_ordered_sheep_hold_still_without_moving_dropped_wool() {
        let mut a = Flock::default();
        let mut b = Flock::default();
        a.graze(10.0);
        for _ in 0..100 {
            b.graze(0.1);
        }
        for i in 0..SHEEP_COUNT {
            assert!(a.sheep[i].position.distance(b.sheep[i].position) < 0.0001);
        }
        assert!(!a.clip(0));
        assert!(!a.clip(99));
        let held = a.sheep[0].position;
        assert!(a.request_shear());
        a.graze(10.0);
        assert_eq!(a.sheep[0].position, held);
        assert!(a.clip(0));
        assert!(!a.clip(0));
        let ground = a.ground;
        a.graze(10.0);
        assert_eq!(a.ground, ground);
        assert_ne!(a.sheep[0].position, held);
        let before = a.sheep[0].position;
        for bad in [f64::NAN, f64::INFINITY, -1.0] {
            a.graze(bad);
        }
        assert_eq!(a.sheep[0].position, before);
    }
    #[test]
    fn sheep_travel_between_patches_and_stand_still_while_grazing() {
        let mut flock = Flock::default();
        let start = flock.sheep.map(|s| s.position);
        let mut farthest = [0.0_f32; SHEEP_COUNT];
        let mut grazed_still = [0; SHEEP_COUNT];
        for _ in 0..1200 {
            let old = flock.sheep;
            flock.graze(0.05);
            for (i, sheep) in flock.sheep.iter().enumerate() {
                let pose = sheep.grazing(i);
                assert!(crate::world::walkable(sheep.position));
                assert!(sheep.position.distance(old[i].position) <= 0.024);
                farthest[i] = farthest[i].max(sheep.position.distance(start[i]));
                if pose.head_down > 0.6 {
                    assert_eq!(pose.step, 0.0);
                    if old[i].grazing(i).head_down > 0.6 {
                        assert_eq!(old[i].position, sheep.position);
                        assert_eq!(old[i].yaw, sheep.yaw);
                        grazed_still[i] += 1;
                    }
                }
            }
        }
        assert!(farthest.iter().all(|&d| d > 0.90));
        assert!(grazed_still.iter().all(|&frames| frames > 300));
    }

    #[test]
    fn shearing_requires_orders_and_transports_exactly_four_finite_bundles() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        w.advance(100.0, &mut s);
        assert_eq!(s.flock.count(WoolLocation::Fleece), WOOL_UNITS);
        assert!(s.flock.request_shear());
        assert!(!s.flock.request_shear());
        let mut saw_shear = false;
        let mut saw_carry = false;
        let mut saw_ground = false;
        for _ in 0..4000 {
            w.advance(0.1, &mut s);
            balance(&s, &w);
            saw_shear |= w.task == Task::Shearing;
            saw_carry |= w.carrying_wool.is_some();
            saw_ground |= s.flock.count(WoolLocation::Ground) > 0;
        }
        assert!(saw_shear && saw_carry && saw_ground);
        assert!(s.flock.sheep.iter().all(|s| s.shorn));
        assert_eq!(s.flock.count(WoolLocation::Stored), WOOL_UNITS);
        assert_eq!(w.task, Task::Idle);
        for _ in 0..10 {
            assert!(!s.flock.request_shear());
            w.advance(100.0, &mut s);
        }
        assert_eq!(s.flock.count(WoolLocation::Stored), WOOL_UNITS);
        assert_eq!(s.count(LogLocation::InTree), TOTAL_LOGS);
        assert_eq!(s.farm.count(GrainLocation::Stored), 0);
    }
    #[test]
    fn queued_farm_and_timber_jobs_finish_before_shearing_and_all_routes_stay_clear() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.farm.request_sow();
        s.flock.request_shear();
        s.request_build();
        for i in 0..3 {
            s.request_harvest(i);
        }
        for _ in 0..7000 {
            if s.farm.phase == CropPhase::Ripe {
                s.farm.request_reap();
            }
            w.advance(0.1, &mut s);
            balance(&s, &w);
        }
        assert!(s.construction.complete);
        assert_eq!(s.stored(), TOTAL_LOGS - BUILD_COST);
        assert_eq!(s.farm.count(GrainLocation::Stored), GRAIN_UNITS);
        assert_eq!(s.flock.count(WoolLocation::Stored), WOOL_UNITS);
    }
    #[test]
    fn loose_locks_follow_actually_clipped_fleece_without_using_trade_slots() {
        for phase in 0..400 {
            let mut s = Settlement::default();
            s.flock.graze(f64::from(phase) / 8.);
            assert!(s.flock.craft_wool_at().is_none());
            assert!(!s.flock.clip(CRAFT_SHEEP));
            assert!(s.flock.request_shear());
            let expected = s.flock.sheep[CRAFT_SHEEP].position + CRAFT_DROP;
            // Do not fill the loose batch when the other sheep is shorn.
            assert!(s.flock.clip(1 - CRAFT_SHEEP));
            assert!(s.flock.craft_wool_at().is_none());
            assert!(s.flock.clip(CRAFT_SHEEP));
            assert_eq!(s.flock.craft_wool_at(), Some(expected));
            assert!(s.flock.valid_craft_wool(0));
            assert!(!s.flock.clip(CRAFT_SHEEP));
            assert_eq!(s.flock.count(WoolLocation::Ground), WOOL_UNITS);
        }
    }

    #[test]
    fn fence_has_three_blocking_sides_and_a_walkable_southern_approach() {
        for p in [
            Vec2::new(5.2, -3.6),
            Vec2::new(8.4, -3.6),
            Vec2::new(6.8, -4.9),
        ] {
            assert!(fence_blocks(p));
            assert!(!crate::world::walkable(p));
        }
        for p in [
            PASTURE_GATE,
            Vec2::new(6.5, -2.4),
            PATCHES[0][0].at,
            PATCHES[1][0].at,
        ] {
            assert!(crate::world::walkable(p));
        }
        assert!(crate::world::slide(Vec2::new(6.8, -4.0), Vec2::new(0.0, -3.0)).y > -4.9);
    }
    #[test]
    fn woven_panels_stay_inside_old_fence_strips_and_clear_the_shearing_approach() {
        use bevy::mesh::VertexAttributeValues::Float32x3;
        let mesh = crate::art::wattle(&FENCE_EDGES);
        let Some(Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("woven panels need positions");
        };
        assert!(!points.is_empty());
        for &[x, y, z] in points {
            assert!(
                y.is_finite() && fence_blocks(Vec2::new(x, z)),
                "weave overhang {x}, {z}"
            );
        }
        let to_sheep = Vec2::new(6.5, -3.4);
        for i in 0..=24 {
            assert!(crate::world::walkable(
                PASTURE_GATE.lerp(to_sheep, i as f32 / 24.)
            ));
        }
        let end = crate::world::slide(PASTURE_GATE, to_sheep - PASTURE_GATE);
        assert!(end.distance(to_sheep) < 0.01);
    }
    #[test]
    fn the_same_animals_and_wool_entities_survive_camera_switches_and_deliveries() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<CameraRig>()
            .add_plugins((SimulationPlugin, LivestockPlugin));
        app.update();
        let ids: Vec<_> = app
            .world_mut()
            .query_filtered::<(Entity, &PastureSite), With<LivestockVisual>>()
            .iter(app.world())
            .filter_map(|(id, site)| if site.0 == 0 { Some(id) } else { None })
            .collect();
        assert_eq!(ids.len(), SHEEP_COUNT * 7 + WOOL_UNITS + 1);
        let craft = *ids
            .iter()
            .find(|&&id| {
                matches!(
                    app.world().get::<LivestockVisual>(id),
                    Some(LivestockVisual::CraftWool)
                )
            })
            .expect("one physical craft wool mesh");
        assert_eq!(
            app.world().get::<Visibility>(craft),
            Some(&Visibility::Hidden)
        );
        let worker = app
            .world_mut()
            .query_filtered::<Entity, With<Worker>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .resource_mut::<Settlement>()
            .flock
            .request_shear();
        for frame in 0..3000 {
            if frame % 7 == 0 {
                app.world_mut().resource_mut::<CameraRig>().toggle();
            }
            app.update();
        }
        assert!(app.world().get::<Worker>(worker).is_some());
        assert!(
            ids.iter()
                .all(|&e| app.world().get::<LivestockVisual>(e).is_some())
        );
        assert_eq!(
            app.world()
                .resource::<Settlement>()
                .flock
                .count(WoolLocation::Stored),
            WOOL_UNITS
        );
        let at = app
            .world()
            .resource::<Settlement>()
            .flock
            .craft_wool_at()
            .unwrap();
        assert_eq!(
            app.world().get::<Visibility>(craft),
            Some(&Visibility::Visible)
        );
        let rendered = app.world().get::<Transform>(craft).unwrap().translation;
        assert_eq!(Vec2::new(rendered.x, rendered.z), at);
        for id in ids {
            if matches!(
                app.world().get::<LivestockVisual>(id).unwrap(),
                LivestockVisual::Wool(_)
            ) {
                assert_eq!(
                    *app.world().get::<Visibility>(id).unwrap(),
                    Visibility::Visible
                );
            }
        }
    }
}
