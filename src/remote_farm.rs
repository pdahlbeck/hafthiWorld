//! Independent inland site, separate from player farm slots and all save IDs.
//! Geography, with a separate independent population and food ledger.
pub(crate) mod aftermath;
pub mod family;
mod second;
use crate::{landscape, world::noise};
use bevy::prelude::*;

pub const ID: u32 = 1;
pub const NAME: &str = "Lind farm";
pub const CENTER: Vec2 = Vec2::new(11., -220.);
pub const YARD_HEIGHT: f32 = 3.;
pub const APPROACH: Vec2 = Vec2::new(11., -215.);
pub const VIEWPOINT: Vec2 = Vec2::new(11., -210.);
pub const SECOND_ID: u32 = 2;
pub const SECOND_NAME: &str = "Alva farm";
pub const SECOND_CENTER: Vec2 = Vec2::new(-35., -284.);
pub const SECOND_YARD_HEIGHT: f32 = 2.45;
pub const SECOND_APPROACH: Vec2 = Vec2::new(-35., -279.);
pub const SECOND_VIEWPOINT: Vec2 = Vec2::new(-35., -274.);
pub const SECOND_HALF: Vec2 = Vec2::new(2.1, 3.2);

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Site {
    #[default]
    Lind,
    Alva,
}
impl Site {
    pub const ALL: [Self; 2] = [Self::Lind, Self::Alva];
    pub fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|site| site.id() == id)
    }
    pub fn id(self) -> u32 {
        match self {
            Self::Lind => ID,
            Self::Alva => SECOND_ID,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Lind => NAME,
            Self::Alva => SECOND_NAME,
        }
    }
    pub fn center(self) -> Vec2 {
        match self {
            Self::Lind => CENTER,
            Self::Alva => SECOND_CENTER,
        }
    }
    pub fn offset(self) -> Vec2 {
        self.center() - CENTER
    }
    pub fn viewpoint(self) -> Vec2 {
        match self {
            Self::Lind => VIEWPOINT,
            Self::Alva => SECOND_VIEWPOINT,
        }
    }
    pub fn is_lind(&self) -> bool {
        *self == Self::Lind
    }
    pub fn members(self) -> [u32; 3] {
        match self {
            Self::Lind => family::MEMBERS,
            Self::Alva => family::SECOND_MEMBERS,
        }
    }
    pub fn inspect_center(self) -> Vec3 {
        match self {
            Self::Lind => inspect_center(),
            Self::Alva => Vec3::new(SECOND_CENTER.x, SECOND_YARD_HEIGHT + 1.45, SECOND_CENTER.y),
        }
    }
    pub fn inspect_half(self) -> Vec3 {
        match self {
            Self::Lind => inspect_half(),
            Self::Alva => Vec3::new(SECOND_HALF.x, 1.55, 2.6),
        }
    }
}
// The branch leaves the original track well before Lind's fence and winds
// through the western meadow. Its endpoints and shape match the ground shader.
pub const BRANCH_START: f32 = -175.;
pub fn branch_x(z: f32) -> f32 {
    let t = ((BRANCH_START - z) / (BRANCH_START - SECOND_APPROACH.y)).clamp(0., 1.);
    let start = trail_x(BRANCH_START);
    start
        + (SECOND_APPROACH.x - start) * t
        + 2.5 * (t * std::f32::consts::TAU).sin() * (t * std::f32::consts::PI).sin()
}
pub fn branch_near(p: Vec2, width: f32) -> bool {
    p.y <= BRANCH_START + 1. && p.y >= SECOND_APPROACH.y - 2. && (p.x - branch_x(p.y)).abs() < width
}
const FENCE: [(Vec2, Vec2, u32); 2] = [
    (Vec2::new(5., -226.), Vec2::new(5.3, -215.8), 13),
    (Vec2::new(5.3, -215.8), Vec2::new(8.3, -215.4), 4),
];
pub const HALF: Vec2 = Vec2::new(2.1, 3.2);
const GROVES: [Vec2; 13] = [
    Vec2::new(-34., -108.),
    Vec2::new(35., -113.),
    Vec2::new(-26., -155.),
    Vec2::new(42., -168.),
    Vec2::new(-40., -209.),
    Vec2::new(38., -241.),
    Vec2::new(-24., -278.),
    Vec2::new(19., -296.),
    Vec2::new(-8., -232.),
    Vec2::new(29., -210.),
    // A natural sheltering edge around the western farm, away from the spur.
    Vec2::new(-52., -301.),
    Vec2::new(-12., -307.),
    Vec2::new(-48., -259.),
];

// A winding clearing between the groves, rather than a straight forest row.
pub fn trail_x(z: f32) -> f32 {
    11. + 6. * ((z - APPROACH.y) * 0.038).sin() + 2. * ((z - APPROACH.y) * 0.083).sin()
}

fn grove_tree(grove: usize, i: usize) -> Option<(usize, Vec2, f32)> {
    let n = grove * 14 + i;
    let seed = 77000 + n as u32 * 5;
    let angle = noise(seed) * std::f32::consts::TAU;
    let r = noise(seed + 1).sqrt() * 15.;
    let p = GROVES[grove] + Vec2::new(angle.cos(), angle.sin()) * r;
    (p.x.abs() < 56.
        && p.y > landscape::INLAND_MIN + 4.
        && p.distance(CENTER) > 13.
        && p.distance(SECOND_CENTER) > 13.
        && !branch_near(p, 3.5)
        && (p.x - trail_x(p.y)).abs() > 5.)
        .then_some((n, p, 3.8 + noise(seed + 2) * 4.))
}
pub fn trees() -> impl Iterator<Item = (usize, Vec2, f32)> {
    (0..GROVES.len()).flat_map(|g| (0..14).filter_map(move |i| grove_tree(g, i)))
}
pub fn blocks(p: Vec2) -> bool {
    if p.y >= landscape::MIN.y {
        return false;
    }
    if second::blocks(p) {
        return true;
    }
    let d = (p - CENTER).abs();
    if d.x < HALF.x && d.y < HALF.y {
        return true;
    }
    if FENCE
        .iter()
        .any(|(a, b, _)| landscape::distance_to_segment(p, *a, *b) < 0.20)
    {
        return true;
    }
    GROVES.iter().enumerate().any(|(g, q)| {
        p.distance_squared(*q) < 16.0_f32.powi(2)
            && (0..14)
                .filter_map(|i| grove_tree(g, i))
                .any(|(_, q, h)| p.distance_squared(q) < (h * 0.0195 + 0.12).powi(2))
    })
}
pub fn inspect_center() -> Vec3 {
    Vec3::new(CENTER.x, YARD_HEIGHT + 1.85, CENTER.y)
}
pub fn inspect_half() -> Vec3 {
    Vec3::new(HALF.x, 1.85, HALF.y)
}

#[derive(Component)]
pub struct IndependentFarm;

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
    images: &mut Assets<Image>,
) {
    let root = commands
        .spawn((
            Name::new(NAME),
            IndependentFarm,
            Transform::from_xyz(CENTER.x, YARD_HEIGHT, CENTER.y),
            Visibility::default(),
        ))
        .id();
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.035));
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.64, 0.52, 0.36),
        ..crate::coast::material(server, "wood")
    });
    let clay = materials.add(StandardMaterial {
        base_color: Color::srgb(0.83, 0.69, 0.46),
        ..crate::coast::material(server, "limestone")
    });
    let stone = materials.add(crate::coast::material(server, "limestone"));
    let roof = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.71, 0.49),
        base_color_texture: Some(crate::coast::texture(server, "thatch-color", true)),
        normal_map_texture: Some(crate::coast::texture(server, "thatch-normal", false)),
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    });
    let door = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.27, 0.18),
        ..crate::coast::material(server, "wood")
    });
    let dim = materials.add(Color::srgb(0.14, 0.095, 0.055));
    let mut part = |p: Vec3, size: Vec3, material: Handle<StandardMaterial>| {
        let mut entity = commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(p).with_scale(size),
            ChildOf(root),
        ));
        if p.y > 0.2 {
            entity.insert(aftermath::Intact::Wall);
        }
    };
    part(Vec3::new(0., 0.12, 0.), Vec3::new(3.8, 0.35, 6.1), stone);
    for x in [-1.77, 1.77] {
        part(
            Vec3::new(x, 1.25, 0.),
            Vec3::new(0.16, 2.1, 6.),
            clay.clone(),
        );
        for z in [-2.95, -1.45, 0.05, 1.55, 2.95] {
            part(
                Vec3::new(x, 1.27, z),
                Vec3::new(0.16, 2.2, 0.15),
                wood.clone(),
            );
        }
        part(
            Vec3::new(x, 2.21, 0.),
            Vec3::new(0.2, 0.18, 6.15),
            wood.clone(),
        );
    }
    part(
        Vec3::new(0., 1.25, -2.95),
        Vec3::new(3.6, 2.15, 0.15),
        wood.clone(),
    );
    for x in [-1.17, 1.17] {
        part(
            Vec3::new(x, 1.25, 2.95),
            Vec3::new(1.22, 2.15, 0.15),
            clay.clone(),
        );
    }
    // Distinct weathered boards, with a narrow seam and a wooden latch.
    for i in 0..5 {
        let x = -0.42 + i as f32 * 0.21;
        part(
            Vec3::new(x, 1.14, 2.95),
            Vec3::new(0.204, 1.96, 0.12),
            door.clone(),
        );
    }
    part(
        Vec3::new(0.27, 1.05, 3.04),
        Vec3::new(0.32, 0.09, 0.08),
        dim,
    );
    for x in [-0.58, 0.58] {
        part(
            Vec3::new(x, 1.21, 3.04),
            Vec3::new(0.16, 2.05, 0.18),
            wood.clone(),
        );
    }
    part(
        Vec3::new(0., 2.05, 3.04),
        Vec3::new(1.34, 0.18, 0.22),
        wood.clone(),
    );
    // Stacked tapering boards close both gables under the bowed roof.
    // Close the gable with slightly inset overlapping boards.
    for z in [-2.96, 2.96] {
        for i in 0..8 {
            let y = 2.27 + i as f32 * 0.145;
            let w = (3.25 * (3.46 - y) / 1.25).max(0.18);
            part(Vec3::new(0., y, z), Vec3::new(w, 0.16, 0.13), wood.clone());
        }
    }
    for mesh in [crate::art::thatch_roof(), crate::art::thatch_ends()] {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(roof.clone()),
            Transform::from_scale(Vec3::new(1., 1., 1.15)),
            ChildOf(root),
            aftermath::Intact::Roof,
        ));
    }
    aftermath::spawn(commands, meshes, materials, images, root, &cube);
    let fence = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.,
        ..default()
    });
    commands.spawn((
        Name::new("Inland woven yard edge"),
        Mesh3d(meshes.add(crate::art::wattle(&FENCE))),
        MeshMaterial3d(fence),
        Transform::default(),
    ));
    second::spawn(commands, meshes, materials, server);
    let grass = meshes.add(crate::world::grass_mesh());
    let meadow = materials.add(StandardMaterial {
        base_color: Color::srgb(0.65, 0.72, 0.53),
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    });
    for i in 0..55 {
        let seed = 81200 + i * 4;
        let angle = noise(seed) * std::f32::consts::TAU;
        let p = CENTER + Vec2::new(angle.cos(), angle.sin()) * (5.0 + noise(seed + 1) * 9.);
        if (p.x - trail_x(p.y)).abs() < 1.0 && p.y > CENTER.y
            || blocks(p)
            || (p.x > 12.8 && p.x < 17.4 && p.y > -217.5 && p.y < -214.9)
        {
            continue;
        }
        let scale = 0.6 + noise(seed + 2) * 0.45;
        commands.spawn((
            Mesh3d(grass.clone()),
            MeshMaterial3d(meadow.clone()),
            Transform::from_xyz(p.x, landscape::height(p), p.y)
                .with_rotation(Quat::from_rotation_y(
                    noise(seed + 3) * std::f32::consts::TAU,
                ))
                .with_scale(Vec3::splat(scale)),
            crate::world::SeasonalSurface::Grass,
            bevy::light::NotShadowCaster,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn western_inland_branch_reaches_alva_without_crossing_lind_or_fences() {
        assert!(SECOND_CENTER.distance(CENTER) > 70.);
        assert!(SECOND_CENTER.distance(Vec2::new(2., 0.)) > 280.);
        let mut p = Vec2::new(trail_x(BRANCH_START), BRANCH_START);
        assert!(crate::world::walkable(p));
        for i in 1..=208 {
            let z = BRANCH_START - i as f32 * 0.5;
            let next = Vec2::new(branch_x(z), z);
            assert!(crate::world::walkable(next), "{next:?}");
            p = crate::world::slide(p, next - p);
            assert!(p.distance(next) < 0.002, "{p:?} vs {next:?}");
        }
        assert!(p.distance(SECOND_APPROACH) < 0.002);
        assert!(crate::world::walkable(SECOND_VIEWPOINT));
        assert!(!crate::world::walkable(SECOND_CENTER));
        let stopped = crate::world::slide(p, SECOND_CENTER - p);
        assert!(stopped.distance(SECOND_CENTER) >= SECOND_HALF.y);
    }
    #[test]
    fn real_inland_footpath_is_walkable_and_house_has_collision() {
        assert!(CENTER.distance(Vec2::new(2., 0.)) > 200.);
        let trees: Vec<_> = trees().collect();
        assert!(trees.len() >= 80);
        for (_, p, _) in trees {
            assert!(landscape::dry(p));
            assert!(!crate::world::walkable(p));
        }
        let mut p = Vec2::new(trail_x(-80.), -80.);
        assert!(crate::world::walkable(p));
        // Plan through the original forest only, then follow the separate
        // new track; no whole-world grid search is needed for future travel.
        let mut start = Vec2::new(-2.5, 6.5);
        let mut route = crate::woodland::Route::plan(start, p).expect("old coast to new trail");
        assert!(route.valid());
        while let Some(next) = route.next() {
            start = crate::world::slide(start, next - start);
            assert!(start.distance(next) < 0.002);
            route.arrive();
        }
        assert!(start.distance(p) < 0.002);
        for i in 1..=270 {
            let z = -80. - i as f32 * 0.5;
            let next = Vec2::new(trail_x(z), z);
            assert!(crate::world::walkable(next));
            p = crate::world::slide(p, next - p);
            assert!(p.distance(next) < 0.001);
        }
        assert!(p.distance(APPROACH) < 0.001);
        let stopped = crate::world::slide(p, CENTER - p);
        assert!(stopped.distance(CENTER) >= HALF.y);
        assert!(stopped.distance(p) > 1.);
        assert!(!crate::world::walkable(CENTER));
        assert!(crate::world::walkable(APPROACH));
        assert!(crate::world::walkable(VIEWPOINT));
        for (a, b, _) in FENCE {
            assert!(!crate::world::walkable((a + b) * 0.5));
        }
    }
}
