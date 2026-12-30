//! A fixed second farmstead: material-backed construction and owned household demand.
use crate::{
    farming::GrainLocation,
    fishing::FishLocation,
    household::Household,
    simulation::{LogLocation, Settlement, Worker},
};
use bevy::prelude::*;
pub const CENTER: Vec2 = Vec2::new(-11.0, -4.0);
pub const DOOR: Vec2 = Vec2::new(-11.0, -1.3);
pub const GATE: Vec2 = Vec2::new(-10.0, 3.5);
pub const TIMBER_COST: usize = 2;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Homestead {
    pub ordered: bool,
    pub complete: bool,
    pub invited: bool,
    pub arrived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<crate::settlers::FamilyYard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_birth_year: Option<u64>,
    pub household: Household,
}
impl Default for Homestead {
    fn default() -> Self {
        let mut household = Household::default();
        household.id = 2;
        Self {
            ordered: false,
            complete: false,
            invited: false,
            arrived: false,
            family: None,
            first_birth_year: None,
            household,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Job {
    Build,
    Grain,
    Fish,
    Fuel,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    FetchGate,
    ToStore,
    Load,
    ToGate,
    ToDoor,
    Unload,
    ReturnGate,
    ReturnStore,
    Assemble,
}
impl Phase {
    pub fn walking(self) -> bool {
        matches!(
            self,
            Self::FetchGate
                | Self::ToStore
                | Self::ToGate
                | Self::ToDoor
                | Self::ReturnGate
                | Self::ReturnStore
        )
    }
}
pub fn blocks(p: Vec2) -> bool {
    (p.x - CENTER.x).abs() < 1.6 && (p.y - CENTER.y).abs() < 2.1
}
pub fn pantry(slot: usize) -> Vec2 {
    DOOR + Vec2::new((slot % 4) as f32 * 0.25 - 0.4, -0.25)
}
pub fn fuel(slot: usize) -> Vec3 {
    let p = DOOR
        + Vec2::new(
            0.65 + (slot % 3) as f32 * 0.25,
            -0.45 + (slot / 3) as f32 * 0.4,
        );
    Vec3::new(p.x, 0.43, p.y)
}
pub fn delivered_food(s: &Settlement, id: u32) -> usize {
    s.farm.count(GrainLocation::Home(id))
        + s.fishery.count(FishLocation::Home(id))
        + s.expansion.tax_food(id)
}
pub fn food(s: &Settlement, id: u32) -> usize {
    delivered_food(s, id)
        + if id == crate::household::HOME_ID {
            s.fishery.fresh_pantry()
                + s.poultry.as_ref().map_or(0, |p| p.pantry())
                + s.dairy.as_ref().map_or(0, |p| p.pantry())
                + s.hunt.as_ref().map_or(0, |h| h.pantry())
        } else {
            s.expansion.skiff_food(id)
                + s.expansion.hunt_food(id)
                + s.expansion.egg_food(id)
                + s.expansion.milk_food(id)
        }
}
impl Settlement {
    pub fn homestead_timbers(&self) -> usize {
        self.count(LogLocation::Homestead)
    }
    pub fn first_home_food_room(&self) -> bool {
        !self.homestead.arrived || delivered_food(self, 1) == 0
    }
    pub fn first_home_fuel_limit(&self) -> usize {
        if self.homestead.arrived && self.count(LogLocation::Home(2)) == 0 {
            1
        } else {
            crate::hearth::FUEL_TARGET
        }
    }
    pub fn order_homestead(&mut self) -> &'static str {
        if !self.homestead.ordered {
            self.homestead.ordered = true;
            return "Second farmstead ordered: needs two stored timber units and real building work. G opens its inspector.";
        }
        if !self.homestead.complete {
            return "The second farmstead still needs delivered timber and assembly. Harvest trees and leave timber in shared storage.";
        }
        if !self.homestead.invited {
            self.homestead.invited = true;
            return "A family is invited to household 2. Food and firewood must be carried from actual shared storage.";
        }
        if self.homestead.arrived {
            return crate::expansion::receive_request(self);
        }
        "The second farmstead is ready. The family is on its way."
    }
    pub fn home_two_family_ids(&self) -> impl Iterator<Item = u32> {
        self.homestead
            .family
            .iter()
            .flat_map(|_| crate::settlers::HOME_TWO_MEMBERS)
            .chain(
                self.people
                    .get(crate::settlers::HOME_TWO_BORN)
                    .map(|_| crate::settlers::HOME_TWO_BORN),
            )
    }

    pub(crate) fn advance_first_birth(&mut self, previous_year: u64) {
        use crate::settlers::{HOME_TWO_BORN, HOME_TWO_PARTNER};
        if !self.homestead.arrived
            || self.homestead.family.is_none()
            || self.people.get(3).is_none()
            || self.people.get(HOME_TWO_PARTNER).is_none()
            || self.people.get(HOME_TWO_BORN).is_some()
        {
            return;
        }
        let Some(next_year) = previous_year
            .checked_add(1)
            .filter(|year| i64::try_from(*year).is_ok())
        else {
            return;
        };
        let birth_year = *self.homestead.first_birth_year.get_or_insert(next_year);
        if self.calendar.year >= birth_year {
            self.people.register_home_two_birth(birth_year);
        }
    }

    fn home_two_birth_valid(&self) -> bool {
        let home = &self.homestead;
        let child = self.people.get(crate::settlers::HOME_TWO_BORN);
        match home.first_birth_year {
            None => child.is_none(),
            Some(year) => {
                let current = self.calendar.year;
                home.family.is_some()
                    && year >= 2
                    && year <= current.saturating_add(1)
                    && i64::try_from(year).is_ok()
                    && if year <= current {
                        child.is_some_and(|p| p.birth_year == year as i64)
                    } else {
                        child.is_none()
                    }
            }
        }
    }

    pub fn homestead_valid(&self) -> bool {
        let h = &self.homestead;
        self.home_two_birth_valid()
            && h.household.id == 2
            && self.homestead_timbers() <= TIMBER_COST
            && (!h.complete || (h.ordered && self.homestead_timbers() == TIMBER_COST))
            && (!h.invited || h.complete)
            && (!h.arrived || h.invited)
            && h.family.as_ref().is_none_or(|f| h.arrived && f.valid())
            && h.household.fish_used <= h.household.food_used
            && h.household.next_use().is_finite()
            && h.household.hearth.next_use().is_finite()
    }
}
pub struct HomesteadPlugin;
impl Plugin for HomesteadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, sync);
    }
}
#[derive(Component)]
struct Part {
    site: usize,
    stage: usize,
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    for (site, center) in [CENTER]
        .into_iter()
        .chain(crate::expansion::SITES)
        .enumerate()
    {
        setup_site(
            &mut commands,
            &mut meshes,
            &mut materials,
            &server,
            site,
            center,
        );
    }
}
fn setup_site(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
    site: usize,
    center: Vec2,
) {
    let (floor, ground_base) = if site >= 4 {
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for x in -3..=3 {
            for z in -4..=4 {
                let h =
                    crate::landscape::height(center + Vec2::new(0.5 * x as f32, 0.5 * z as f32));
                low = low.min(h);
                high = high.max(h);
            }
        }
        (high - 0.18, Some(low - 0.03))
    } else if site == 0 {
        (0.0, None)
    } else {
        (crate::landscape::height(center) - 0.18, None)
    };
    let cube = meshes.add(crate::art::softened_box(Vec3::ONE, 0.035));
    let stone = materials.add(crate::coast::material(&server, "limestone"));
    let house = site + 2;
    let finish = crate::farmstead_detail::finish(house);
    let wood = materials.add(StandardMaterial {
        base_color: finish.wall,
        ..crate::coast::material(server, "wood")
    });
    let roof_material = materials.add(StandardMaterial {
        base_color: finish.roof,
        base_color_texture: Some(crate::coast::texture(&server, "thatch-color", true)),
        normal_map_texture: Some(crate::coast::texture(&server, "thatch-normal", false)),
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 1.,
        ..default()
    });
    if site > 0 {
        // Two low outdoor racks flank the approach. Visible contents are the
        // existing grain/fish/log meshes, not decorative duplicate goods.
        let id = crate::expansion::id_for(site - 1);
        let pantry = crate::expansion::pantry_position(id, 1) + Vec2::new(0., 0.14);
        let fuel = crate::expansion::fuel_position(id, 0).xz();
        for (p, width) in [(pantry, 0.86), (fuel + Vec2::new(0.20, 0.), 0.72)] {
            let at = Vec3::new(p.x, crate::landscape::height(p), p.y);
            for (offset, size) in [
                (Vec3::new(0., 0.14, 0.), Vec3::new(width, 0.09, 0.60)),
                (
                    Vec3::new(-width * 0.38, 0.06, 0.),
                    Vec3::new(0.10, 0.12, 0.56),
                ),
                (
                    Vec3::new(width * 0.38, 0.06, 0.),
                    Vec3::new(0.10, 0.12, 0.56),
                ),
            ] {
                commands.spawn((
                    Part { site, stage: 4 },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_translation(at + offset).with_scale(size),
                    Visibility::Hidden,
                ));
            }
        }
    }
    // The later hillside sites sit on a supporting stone plinth rather than
    // a floating floor or walls buried on the uphill side.
    let (foundation_y, foundation_depth) = ground_base.map_or((0.24, 0.10), |base| {
        let top = floor + 0.29;
        ((top + base) * 0.5 - floor, top - base)
    });
    // Shared authored roof/materials, scaled for a modest outlying timber house.
    for (stage, offset, size, mat) in [
        (
            0,
            Vec3::new(0., foundation_y, 0.),
            Vec3::new(2.8, foundation_depth, 3.8),
            stone,
        ),
        (
            1,
            Vec3::new(-1.25, 1.05, 0.),
            Vec3::new(0.15, 1.55, 3.5),
            wood.clone(),
        ),
        (
            2,
            Vec3::new(1.25, 1.05, 0.),
            Vec3::new(0.15, 1.55, 3.5),
            wood.clone(),
        ),
        (
            3,
            Vec3::new(0., 1.05, -1.7),
            Vec3::new(2.6, 1.55, 0.15),
            wood.clone(),
        ),
        (
            3,
            Vec3::new(-0.88, 1.05, 1.7),
            Vec3::new(0.8, 1.55, 0.15),
            wood.clone(),
        ),
        (
            3,
            Vec3::new(0.88, 1.05, 1.7),
            Vec3::new(0.8, 1.55, 0.15),
            wood.clone(),
        ),
        (
            3,
            Vec3::new(0., 1.65, 1.7),
            Vec3::new(0.95, 0.35, 0.15),
            wood.clone(),
        ),
    ] {
        commands.spawn((
            Part { site, stage },
            Name::new("Timber farmstead construction"),
            Mesh3d(cube.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(center.x + offset.x, offset.y + floor, center.y + offset.z)
                .with_scale(size),
            Visibility::Hidden,
        ));
    }
    let [reeds, spars, ties] = crate::art::small_thatch(site);
    let bindings = materials.add(StandardMaterial {
        perceptual_roughness: 1.,
        ..default()
    });
    let roof = commands
        .spawn((
            Part { site, stage: 3 },
            Name::new("Timber farmstead thatch"),
            Transform::from_xyz(center.x, floor, center.y).with_scale(Vec3::new(0.78, 0.79, 0.72)),
            Visibility::Hidden,
        ))
        .id();
    commands.entity(roof).with_children(|roof| {
        for (name, mesh, material) in [
            ("Layered eaves and thatch", reeds, roof_material),
            ("Ridge spars", spars, wood.clone()),
            ("Ridge ties", ties, bindings),
        ] {
            roof.spawn((
                Name::new(name),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
            ));
        }
    });
    commands.spawn((
        Part { site, stage: 3 },
        Name::new("Timber farmstead fitted plank gables"),
        Mesh3d(meshes.add(crate::art::farmstead_gables(house))),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.98,
            ..default()
        })),
        Transform::from_xyz(center.x, floor, center.y),
        Visibility::Hidden,
    ));
    for x in [-1.26, 1.26] {
        for z in [-1.72, 1.72] {
            commands.spawn((
                Part { site, stage: 1 },
                Name::new("Timber farmstead timber post"),
                Mesh3d(cube.clone()),
                MeshMaterial3d(wood.clone()),
                Transform::from_xyz(center.x + x, 1.06 + floor, center.y + z)
                    .with_scale(Vec3::new(0.16, 1.58, 0.16)),
                Visibility::Hidden,
            ));
        }
    }
    let door = materials.add(StandardMaterial {
        base_color: finish.door,
        perceptual_roughness: 0.96,
        ..crate::coast::material(&server, "wood")
    });
    commands.spawn((
        Part { site, stage: 3 },
        Name::new("Timber farmstead closed plank door"),
        Mesh3d(cube.clone()),
        MeshMaterial3d(door),
        Transform::from_xyz(center.x, 0.85 + floor, center.y + 1.79)
            .with_scale(Vec3::new(0.88, 1.2, 0.07)),
        Visibility::Hidden,
    ));
    let doorway = commands
        .spawn((
            Part { site, stage: 3 },
            Name::new(format!("Farmstead {house}: individual doorway")),
            Transform::from_xyz(center.x, floor + 0.85, center.y + 1.79),
            Visibility::Hidden,
        ))
        .id();
    crate::farmstead_detail::decorate(commands, materials, server, doorway, &cube, house);
    // Pure scenery; stage 4 has the same occupied-house visibility rule as
    // the existing outdoor racks. No path, stock or save data is added.
    commands.spawn((
        Part { site, stage: 4 },
        Name::new(format!(
            "Farmstead {house}: personal wall and yard belongings"
        )),
        Mesh3d(meshes.add(crate::art::farmyard(house))),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.97,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::from_xyz(center.x, floor, center.y),
        Visibility::Hidden,
    ));

    let doorstep = center + (DOOR - CENTER);
    let shelf = doorstep + Vec2::new(-0.025, -0.25);
    commands.spawn((
        Part { site, stage: 3 },
        Name::new("Household 2 pantry shelf"),
        Mesh3d(cube.clone()),
        MeshMaterial3d(wood.clone()),
        Transform::from_xyz(shelf.x, 0.26 + floor, shelf.y).with_scale(Vec3::new(1.35, 0.06, 0.7)),
        Visibility::Hidden,
    ));
    let cradle = doorstep + Vec2::new(0.9, -0.25);
    commands.spawn((
        Part { site, stage: 3 },
        Name::new("Household 2 firewood cradle"),
        Mesh3d(cube.clone()),
        MeshMaterial3d(wood.clone()),
        Transform::from_xyz(cradle.x, 0.29 + floor, cradle.y)
            .with_scale(Vec3::new(0.95, 0.18, 1.1)),
        Visibility::Hidden,
    ));
    // The reserved plot is visible before work; its fixed collision keeps a player
    // from standing inside future walls when construction completes.
    if site != 0 {
        return;
    }
    for x in [-1.5, 1.5] {
        for z in [-2., 2.] {
            commands.spawn((
                Name::new("Reserved farmstead plot peg"),
                Mesh3d(cube.clone()),
                MeshMaterial3d(wood.clone()),
                Transform::from_xyz(center.x + x, 0.35, center.y + z)
                    .with_scale(Vec3::new(0.06, 0.3, 0.06)),
            ));
        }
    }
}
fn sync(s: Res<Settlement>, mut parts: Query<(&Part, &mut Visibility)>) {
    for (part, mut visible) in &mut parts {
        let visible_now = if part.site == 0 {
            match part.stage {
                0 => s.homestead.ordered,
                1 => s.homestead_timbers() >= 1,
                2 => s.homestead_timbers() >= TIMBER_COST,
                _ => s.homestead.complete,
            }
        } else {
            use crate::expansion::{Phase, id_for};
            let slot = part.site - 1;
            s.expansion.families.get(slot).is_some_and(|family| {
                let timber = s.count(LogLocation::ExpansionBuilt(id_for(slot)));
                match part.stage {
                    0 => !family.phase.visiting(),
                    1 => timber >= 1,
                    2 => timber >= TIMBER_COST,
                    _ => family.phase == Phase::Settled,
                }
            })
        };
        *visible = if visible_now {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
pub(crate) fn spawn_resident(mut commands: Commands, mut s: ResMut<Settlement>) {
    // A completed home has room for the family; no repeated order is needed.
    if s.homestead.complete && !s.homestead.arrived {
        s.homestead.invited = true;
        let mut w = Worker::for_home(2);
        w.id = 3;
        w.position = DOOR;
        s.people.register(w.id);
        commands.spawn(w);
        s.homestead.arrived = true;
        s.homestead.household.supply_ordered = true;
        s.homestead.household.hearth.ordered = true;
    }
    if s.homestead.arrived && s.homestead.family.is_none() {
        s.homestead.family = Some(Default::default());
        let year = s.calendar.year;
        s.people.register_home_two(year);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::{SimulationPlugin, Task, Worker};
    use bevy::time::TimeUpdateStrategy;
    fn built() -> (Settlement, Worker) {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.order_homestead();
        w.advance(20., &mut s);
        assert!(!s.homestead.complete && s.homestead_timbers() == 0);
        assert!(!s.homestead.invited);
        assert_eq!(s.count(LogLocation::InTree), crate::simulation::TOTAL_LOGS);
        for i in 0..3 {
            s.request_harvest(i);
        }
        for _ in 0..1200 {
            w.advance(0.25, &mut s);
            assert!(
                crate::world::walkable(w.position),
                "{:?} {:?}",
                w.task,
                w.position
            );
        }
        assert!(s.homestead.complete);
        assert!(s.homestead_valid());
        assert_eq!(s.homestead_timbers(), TIMBER_COST);
        assert_eq!(s.stored(), crate::simulation::TOTAL_LOGS - TIMBER_COST);
        assert_eq!(w.task, Task::Idle);
        (s, w)
    }
    #[test]
    fn roof_assembly_is_inherited_only_after_real_construction_finishes() {
        use crate::expansion::{self, Phase};
        use bevy::camera::visibility::VisibilityPlugin;

        let (mut settlement, _) = built();
        settlement.homestead.arrived = true;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), VisibilityPlugin))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
            .init_asset::<StandardMaterial>()
            .insert_resource(settlement)
            .add_plugins(HomesteadPlugin);
        crate::art_assets::register(&mut app);
        app.update();
        let world = app.world_mut();
        let (root, children) = world
            .query::<(Entity, &Name, &Part, &Children)>()
            .iter(world)
            .find_map(|(id, name, part, children)| {
                (part.site == 1 && name.as_str() == "Timber farmstead thatch")
                    .then(|| (id, children.to_vec()))
            })
            .expect("farmstead 3 roof root");
        assert_eq!(children.len(), 3);
        let details: Vec<_> = world
            .query::<(Entity, &Name, &Part)>()
            .iter(world)
            .filter(|(_, name, part)| {
                part.site == 1
                    && (name.as_str() == "Timber farmstead fitted plank gables"
                        || name.as_str().ends_with("personal wall and yard belongings"))
            })
            .map(|(id, _, _)| id)
            .collect();
        assert_eq!(details.len(), 2);

        for (target, visible) in [
            (Phase::Asking, false),
            (Phase::Assembling, false),
            (Phase::Settled, true),
        ] {
            {
                let mut s = app.world_mut().resource_mut::<Settlement>();
                for _ in 0..4000 {
                    expansion::advance(&mut s, 0.25);
                    if s.expansion
                        .families
                        .first()
                        .is_some_and(|f| f.phase == target)
                    {
                        break;
                    }
                }
                assert_eq!(s.expansion.families[0].phase, target);
                if target == Phase::Asking {
                    assert!(expansion::receive_request(&mut s).contains("welcomed"));
                } else {
                    assert_eq!(s.count(LogLocation::ExpansionBuilt(3)), TIMBER_COST);
                }
            }
            app.update();
            assert_eq!(
                app.world().get::<InheritedVisibility>(root).unwrap().get(),
                visible
            );
            for &child in children.iter().chain(&details) {
                assert!(app.world().get::<Mesh3d>(child).is_some());
                assert_eq!(
                    app.world().get::<InheritedVisibility>(child).unwrap().get(),
                    visible
                );
            }
        }
    }

    #[test]
    fn real_construction_preserves_timber_and_clear_approaches() {
        let (mut s, mut w) = built();
        let before = s.logs.clone();
        s.order_homestead();
        assert!(s.homestead.invited);
        for _ in 0..10 {
            s.order_homestead();
            w.advance(1., &mut s);
        }
        assert_eq!(s.logs, before);
        assert!(!crate::world::walkable(CENTER));
        assert!(crate::world::walkable(DOOR));
        for (a, b) in [(crate::simulation::STOCKPILE, GATE), (GATE, DOOR)] {
            for i in 0..100 {
                assert!(crate::world::walkable(a.lerp(b, i as f32 / 99.)));
            }
        }
    }
    #[test]
    fn three_persistent_workers_supply_two_owned_households_without_duplicating_goods() {
        let (mut s, w) = built();
        s.order_homestead();
        s.request_helper();
        s.household.supply_ordered = true;
        s.household.hearth.ordered = true;
        s.farm.grain.fill(GrainLocation::Stored);
        s.fishery.fish.fill(FishLocation::PreservedStored);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(250),
            ))
            .insert_resource(Time::<Fixed>::from_seconds(0.25))
            .insert_resource(s)
            .init_resource::<crate::camera::CameraRig>()
            .add_plugins(SimulationPlugin);
        app.update();
        let founder = app
            .world_mut()
            .query_filtered::<Entity, With<Worker>>()
            .iter(app.world())
            .find(|&id| app.world().get::<Worker>(id).unwrap().id == 1)
            .unwrap();
        app.world_mut().entity_mut(founder).insert(w);
        app.update();
        let ids: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<Worker>>()
            .iter(app.world())
            .collect();
        assert_eq!(ids.len(), 3);
        let mut saw_cargo = false;
        for frame in 0..1600 {
            if frame % 31 == 0 {
                app.world_mut()
                    .resource_mut::<crate::camera::CameraRig>()
                    .toggle();
            }
            app.update();
            let s = app.world().resource::<Settlement>();
            let workers: Vec<&Worker> = ids
                .iter()
                .map(|&id| app.world().get::<Worker>(id).unwrap())
                .collect();
            for worker in &workers {
                assert!(
                    crate::world::walkable(worker.position),
                    "{:?} {:?}",
                    worker.task,
                    worker.position
                );
            }
            let settler = workers.iter().find(|w| w.id == 3).unwrap();
            saw_cargo |= settler.carrying_grain.is_some() || settler.carrying_fish.is_some();
            assert_eq!(
                s.farm.count(GrainLocation::Carried),
                workers
                    .iter()
                    .filter(|w| w.carrying_grain.is_some())
                    .count()
            );
            assert_eq!(
                s.count(LogLocation::Carried),
                workers.iter().filter(|w| w.carrying.is_some()).count()
            );
            assert_eq!(
                s.fishery.count(FishLocation::CarriedPreserved),
                workers.iter().filter(|w| w.carrying_fish.is_some()).count()
            );
            assert!(s.household.food_used + s.homestead.household.food_used <= 8);
        }
        let s = app.world().resource::<Settlement>();
        assert!(saw_cargo);
        assert!(s.household.food_used > 0 && s.homestead.household.food_used > 0);
        assert_eq!(s.household.food_used + s.homestead.household.food_used, 8);
        assert!(s.count(LogLocation::Burned(1)) > 0 && s.count(LogLocation::Burned(2)) > 0);
        assert_eq!(
            s.homestead_timbers()
                + s.count(LogLocation::Burned(1))
                + s.count(LogLocation::Burned(2))
                + s.stored()
                + s.count(LogLocation::Home(1))
                + s.count(LogLocation::Home(2)),
            crate::simulation::TOTAL_LOGS
        );
    }
}
