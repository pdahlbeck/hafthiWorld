//! Versioned local snapshots. Scene entities and camera controls remain live on restore.
use crate::{
    camera::CameraInput,
    simulation::{Settlement, SimulationClock, Worker, WorkerRole},
    world::Daylight,
};
use bevy::{
    prelude::*,
    window::{PrimaryWindow, WindowCloseRequested},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const SAVE_FILE: &str = "hafthi-save.json";
const MAX_SAVE_BYTES: u64 = 1024 * 1024;
#[derive(Resource, Default)]
pub struct Session {
    pub paused: bool,
    pub fast: bool,
    message: String,
    menu: Option<PauseMenu>,
    // Suppress the closing click/key for the rest of the same frame.
    menu_guard: bool,
}
impl Session {
    pub fn blocks_input(&self) -> bool {
        self.menu.is_some() || self.menu_guard
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuPage {
    Paused,
    ConfirmQuit,
}
struct PauseMenu {
    page: MenuPage,
    was_paused: bool,
    feedback: String,
}
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PauseAction {
    Continue,
    Save,
    Quit,
    Back,
    SaveQuit,
    DiscardQuit,
}
impl PauseAction {
    fn page(self) -> MenuPage {
        match self {
            Self::Continue | Self::Save | Self::Quit => MenuPage::Paused,
            Self::Back | Self::SaveQuit | Self::DiscardQuit => MenuPage::ConfirmQuit,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Continue => "Continue",
            Self::Save => "Save game",
            Self::Quit => "Quit game...",
            Self::Back => "Back",
            Self::SaveQuit => "Save and quit",
            Self::DiscardQuit => "Quit without saving",
        }
    }
}
#[derive(Resource, Default)]
struct PendingPause {
    action: Option<PauseAction>,
    close: bool,
}
#[derive(Component)]
pub(crate) struct PauseOverlay;
#[derive(Component)]
enum PauseText {
    Title,
    Detail,
    Feedback,
}
pub fn running(session: Res<Session>) -> bool {
    !session.paused
}
pub struct SessionPlugin;
impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Session>()
            .init_resource::<PendingSpeed>()
            .init_resource::<PendingPause>()
            .add_message::<WindowCloseRequested>()
            .add_observer(queue_speed)
            .add_observer(queue_pause_action)
            .add_systems(Startup, (setup, setup_pause_menu))
            .add_systems(
                PreUpdate,
                (collect_close_requests, controls)
                    .chain()
                    .after(bevy::input::InputSystems),
            )
            .add_systems(Update, (status, pause_menu_status).after(CameraInput));
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    settlement: Settlement,
    workers: Vec<Worker>,
    seconds: f64,
    daylight: Daylight,
    #[serde(default)]
    resident_motion: crate::character_motion::MotionMemory,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveFile {
    version: u32,
    checksum: u64,
    // A checksum of the exact payload detects truncation and accidental edits.
    payload: String,
}
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, b| {
        (hash ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
impl Snapshot {
    fn capture(world: &mut World) -> Self {
        let mut workers: Vec<Worker> = world.query::<&Worker>().iter(world).cloned().collect();
        workers.sort_by_key(|w| w.id);
        Self {
            settlement: world.resource::<Settlement>().clone(),
            workers,
            seconds: world.resource::<SimulationClock>().0,
            daylight: world.resource::<Daylight>().clone(),
            resident_motion: world
                .get_resource::<crate::character_motion::MotionMemory>()
                .cloned()
                .unwrap_or_default(),
        }
    }
    fn validate(&self) -> Result<(), String> {
        let s = &self.settlement;
        if !self.resident_motion.valid(self.seconds)
            || !s.shore_cycles.valid(s.calendar.year)
            || s.flock
                .regrowth_remaining
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=crate::calendar::YEAR_SECONDS).contains(v))
            || !s.flock.valid_craft_wool(s.shore_cycles.retired_rounds)
            || !s.voyage.valid(&s.flock.wool)
            || !self.daylight.hour.is_finite()
            || !(0.0..24.0).contains(&self.daylight.hour)
            || !s.farm.growth.is_finite()
            || s.farm.growth < 0.0
            || !s.calendar.remaining().is_finite()
            || s.calendar.year == 0
            || !s.household.next_use().is_finite()
            || !s.household.hearth.next_use().is_finite()
            || s.flock
                .sheep
                .iter()
                .any(|sheep| !sheep.position.is_finite() || !sheep.yaw.is_finite())
            || s.flock.ground.iter().any(|v| !v.is_finite())
            || !self.seconds.is_finite()
            || self.seconds < 0.0
            || !s.forestry.valid(&s.logs, &s.trees)
            || !s.homestead_valid()
            || !s.expansion.valid(&s.logs, s.homestead.arrived)
            || !crate::expansion::valid_supplies(s)
            || !s.expansion.valid_salter(s)
            || !s.expansion.valid_textile(s)
            || !s.expansion.valid_workshops(s)
            || !s.expansion.valid_skiffs()
            || !s.expansion.valid_hunts()
            || !s.expansion.valid_foresters(s)
            || !s.expansion.valid_local_poultry(s)
            || !s.expansion.valid_pastures(s)
            || !s.expansion.valid_water(s)
            || s.remote_family.as_ref().is_some_and(|f| {
                f.site != crate::remote_farm::Site::Lind
                    || !f.valid(s.calendar.year, &s.expansion.tax_sources())
            })
            || (s.second_remote_family.is_some() && s.remote_family.is_none())
            || s.second_remote_family.as_ref().is_some_and(|f| {
                f.site != crate::remote_farm::Site::Alva
                    || !f.valid(
                        s.calendar.year,
                        &s.expansion.tax_sources_at(crate::remote_farm::Site::Alva),
                    )
            })
            || !s.expansion.valid_journey(s)
            || !s.expansion.valid_visit(s)
            || !s.expansion.valid_herds(s)
            || !s.expansion.valid_smithy(s)
            || !s.expansion.valid_founding_smithy(&self.workers)
            || !s.valid_booth_support(&self.workers)
            || s.barter.crew_pickup.is_some_and(|i| {
                !s.booth_supported() || !s.coastal_assigned || s.barter.paid_salt() != Some(i)
            })
            || (s.expansion.salter_has_batch()
                && self.workers.iter().any(|w| {
                    w.task == crate::simulation::Task::Coastal(crate::fishing::CoastalTask::Salting)
                }))
            || s.fishery
                .fresh
                .as_ref()
                .is_some_and(|f| !f.valid() || f.eaten > s.household.fish_used)
            || s.household.id != 1
            || s.household
                .fish_used
                .saturating_add(s.household.eggs_used)
                .saturating_add(s.household.milk_used)
                .saturating_add(s.household.game_used)
                > s.household.food_used
            || s.homestead.household.eggs_used != 0
            || s.homestead.household.milk_used != 0
            || s.homestead.household.game_used != 0
            || s.hunt.as_ref().map_or(s.household.game_used != 0, |h| {
                !h.valid(s.household.game_used)
                    || crate::expansion::blocks(h.position, &s.expansion)
            })
            || s.dairy.as_ref().map_or(s.household.milk_used != 0, |d| {
                !d.valid(s.household.milk_used)
            })
            || s.poultry.as_ref().map_or(s.household.eggs_used != 0, |p| {
                !p.valid(s.household.eggs_used)
            })
            || self.workers.len()
                != 1 + usize::from(s.coastal_assigned) + usize::from(s.homestead.arrived)
            || !self
                .workers
                .iter()
                .any(|w| w.id == 1 && w.role == WorkerRole::General)
            || (s.coastal_assigned
                && !self
                    .workers
                    .iter()
                    .any(|w| w.id == 2 && w.role == WorkerRole::Coastal))
            || (s.homestead.arrived
                && !self
                    .workers
                    .iter()
                    .any(|w| w.id == 3 && w.home_id == 2 && w.role == WorkerRole::General))
            || (!s.coastal_assigned && !s.helper_duty.is_coastal())
            || self.workers.iter().filter(|w| w.woodland_felling()).count()
                != usize::from(s.forestry.woodland.target.is_some())
            || self.workers.iter().filter(|w| w.id == 1).any(|founder| {
                founder.active_land_duty().is_some_and(|d| {
                    self.workers
                        .iter()
                        .any(|helper| helper.id == 2 && helper.active_land_duty() == Some(d))
                })
            })
            || s.coastal_owner
                .is_some_and(|id| !self.workers.iter().any(|w| w.id == id))
            || self.workers.iter().any(|w| {
                !w.valid_snapshot(s.logs.len())
                    || !w.valid_fishing_boat_snapshot(s)
                    || !w.valid_pickup(s)
                    || !w.valid_woodland_snapshot(s)
            })
        {
            return Err("The saved session has invalid residents or time.".into());
        }
        if !s.people.valid_for(
            s.calendar.year,
            self.workers
                .iter()
                .map(|w| w.id)
                .chain(s.additional_residents()),
        ) || !s.people.valid_history(s.calendar.date())
        {
            return Err("The saved session has inconsistent person records.".into());
        }
        // Every physical carried item must belong to exactly one resident.
        use crate::expansion::Cargo;
        let family_cargo: Vec<_> = crate::expansion::cargo(&s.expansion).collect();
        let cargo = [
            (
                s.logs
                    .iter()
                    .map(|l| *l == crate::simulation::LogLocation::Carried)
                    .collect::<Vec<_>>(),
                self.workers
                    .iter()
                    .map(|w| w.carrying)
                    .chain(family_cargo.iter().filter_map(|c| match *c {
                        Cargo::Wood(i) => Some(Some(i)),
                        _ => None,
                    }))
                    .collect::<Vec<_>>(),
            ),
            (
                s.farm
                    .grain
                    .iter()
                    .map(|l| *l == crate::farming::GrainLocation::Carried)
                    .collect(),
                self.workers
                    .iter()
                    .map(|w| w.carrying_grain)
                    .chain(family_cargo.iter().filter_map(|c| match *c {
                        Cargo::Grain(i) => Some(Some(i)),
                        _ => None,
                    }))
                    .collect(),
            ),
            (
                s.flock
                    .wool
                    .iter()
                    .map(|l| *l == crate::livestock::WoolLocation::Carried)
                    .collect(),
                self.workers.iter().map(|w| w.carrying_wool).collect(),
            ),
            (
                s.barter
                    .salt
                    .iter()
                    .map(|l| *l == crate::trade::SaltLocation::Carried)
                    .collect(),
                self.workers.iter().map(|w| w.carrying_salt).collect(),
            ),
            (
                s.fishery
                    .fish
                    .iter()
                    .chain(s.fishery.fresh.iter().map(|f| &f.location))
                    .map(|l| {
                        matches!(
                            l,
                            crate::fishing::FishLocation::CarriedRaw
                                | crate::fishing::FishLocation::CarriedPreserved
                        )
                    })
                    .collect(),
                self.workers
                    .iter()
                    .map(|w| w.carrying_fish)
                    .chain(family_cargo.iter().filter_map(|c| match *c {
                        Cargo::Fish(i) => Some(Some(i)),
                        _ => None,
                    }))
                    .collect(),
            ),
        ];
        for (slots, carriers) in cargo {
            if carriers.iter().flatten().any(|&i| i >= slots.len())
                || slots.iter().enumerate().any(|(i, &carried)| {
                    carriers.iter().filter(|&&slot| slot == Some(i)).count() != usize::from(carried)
                })
            {
                return Err("The saved session has inconsistent cargo.".into());
            }
        }
        Ok(())
    }
    fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let payload = serde_json::to_string(self).map_err(|e| e.to_string())?;
        serde_json::to_vec_pretty(&SaveFile {
            version: 1,
            checksum: checksum(payload.as_bytes()),
            payload,
        })
        .map_err(|e| e.to_string())
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let file: SaveFile = serde_json::from_slice(bytes)
            .map_err(|_| "The save file is incomplete or unreadable.".to_string())?;
        if file.version != 1 {
            return Err("This save version is not supported.".into());
        }
        if checksum(file.payload.as_bytes()) != file.checksum {
            return Err("The save file is damaged.".into());
        }
        let mut snapshot: Self = serde_json::from_str(&file.payload)
            .map_err(|_| "The saved session is unreadable.".to_string())?;
        if snapshot.settlement.people.is_empty() {
            for worker in &snapshot.workers {
                snapshot.settlement.people.register(worker.id);
            }
        }
        snapshot.validate()?;
        Ok(snapshot)
    }
    fn restore(self, world: &mut World) {
        let mut existing: Vec<_> = world
            .query::<(Entity, &Worker)>()
            .iter(world)
            .map(|(e, w)| (e, w.id))
            .collect();
        for worker in self.workers {
            if let Some(index) = existing.iter().position(|(_, id)| *id == worker.id) {
                let (entity, _) = existing.swap_remove(index);
                world.entity_mut(entity).insert(worker);
            } else {
                world.spawn(worker);
            }
        }
        for (entity, _) in existing {
            world.despawn(entity);
        }
        world.insert_resource(self.settlement);
        world.resource_mut::<SimulationClock>().0 = self.seconds;
        world.insert_resource(self.daylight);
        world.insert_resource(self.resident_motion);
        world.resource_mut::<Session>().paused = true;
    }
}
fn write_save(path: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let bytes = snapshot.encode()?;
    let temp = PathBuf::from(format!("{}.tmp", path.display()));
    // create_new avoids following or overwriting an existing temporary file.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| format!("Cannot create save: {e}"))?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| format!("Cannot finish save: {e}"))
}
fn read_save(path: &Path) -> Result<Snapshot, String> {
    let file = fs::File::open(path).map_err(|e| format!("Cannot open save: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_SAVE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        return Err("The save file is too large.".into());
    }
    Snapshot::decode(&bytes)
}
#[derive(Resource, Default)]
struct PendingSpeed(bool);
#[derive(Component)]
struct SpeedButton;
#[derive(Component)]
struct SpeedLabel;
fn queue_speed(
    event: On<bevy::ui_widgets::Activate>,
    buttons: Query<(), With<SpeedButton>>,
    mut pending: ResMut<PendingSpeed>,
) {
    if buttons.contains(event.entity) {
        pending.0 = true;
    }
}
fn queue_pause_action(
    event: On<bevy::ui_widgets::Activate>,
    buttons: Query<&PauseAction>,
    session: Res<Session>,
    mut pending: ResMut<PendingPause>,
) {
    if let (Ok(action), Some(menu)) = (buttons.get(event.entity), session.menu.as_ref()) {
        if action.page() == menu.page {
            pending.action = Some(*action);
        }
    }
}
fn collect_close_requests(
    mut requests: MessageReader<WindowCloseRequested>,
    windows: Query<(), With<PrimaryWindow>>,
    mut pending: ResMut<PendingPause>,
) {
    if requests
        .read()
        .any(|request| windows.contains(request.window))
    {
        pending.close = true;
    }
}
fn open_menu(world: &mut World, page: MenuPage) {
    let mut session = world.resource_mut::<Session>();
    if let Some(menu) = &mut session.menu {
        menu.page = page;
    } else {
        session.menu = Some(PauseMenu {
            page,
            was_paused: session.paused,
            feedback: String::new(),
        });
    }
    session.paused = true;
    session.menu_guard = true;
    if let Some(mut rig) = world.get_resource_mut::<crate::camera::CameraRig>() {
        rig.captured = false;
    }
}
fn close_menu(world: &mut World) {
    let mut session = world.resource_mut::<Session>();
    if let Some(menu) = session.menu.take() {
        session.paused = menu.was_paused;
        session.menu_guard = true;
    }
}
fn menu_action(world: &mut World, action: PauseAction, path: &Path) {
    if !world
        .resource::<Session>()
        .menu
        .as_ref()
        .is_some_and(|menu| menu.page == action.page())
    {
        return;
    }
    match action {
        PauseAction::Continue => close_menu(world),
        PauseAction::Quit => open_menu(world, MenuPage::ConfirmQuit),
        PauseAction::Back => open_menu(world, MenuPage::Paused),
        PauseAction::DiscardQuit => {
            world.write_message(AppExit::Success);
        }
        PauseAction::Save | PauseAction::SaveQuit => {
            let result = write_save(path, &Snapshot::capture(world));
            match result {
                Ok(()) if action == PauseAction::SaveQuit => {
                    world.write_message(AppExit::Success);
                }
                Ok(()) => {
                    let mut session = world.resource_mut::<Session>();
                    session.message = "Session saved".into();
                    session.menu.as_mut().unwrap().feedback = "Game saved.".into();
                }
                Err(error) => {
                    warn!("{error}");
                    world
                        .resource_mut::<Session>()
                        .menu
                        .as_mut()
                        .unwrap()
                        .feedback = format!("Save failed. Game is still open. {error}");
                }
            }
        }
    }
}
fn controls(world: &mut World) {
    controls_with_path(world, Path::new(SAVE_FILE));
}
fn controls_with_path(world: &mut World, path: &Path) {
    world.resource_mut::<Session>().menu_guard = false;
    let pending = world
        .get_resource_mut::<PendingPause>()
        .map(|mut p| std::mem::take(&mut *p))
        .unwrap_or_default();
    let button = world
        .get_resource_mut::<PendingSpeed>()
        .map(|mut p| std::mem::take(&mut p.0))
        .unwrap_or(false);
    // A native close request may arrive as the window loses focus.
    if pending.close {
        open_menu(world, MenuPage::ConfirmQuit);
        return;
    }
    if !world
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .iter(world)
        .any(|w| w.focused)
    {
        return;
    }
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let escape = keys.just_pressed(KeyCode::Escape);
    let menu_save = keys.just_pressed(KeyCode::F5);
    let page = world.resource::<Session>().menu.as_ref().map(|m| m.page);
    if escape {
        match page {
            None => open_menu(world, MenuPage::Paused),
            Some(MenuPage::ConfirmQuit) => open_menu(world, MenuPage::Paused),
            Some(MenuPage::Paused) => close_menu(world),
        }
        return;
    }
    if let Some(page) = page {
        if let Some(action) = pending.action {
            menu_action(world, action, path);
        } else if menu_save && page == MenuPage::Paused {
            menu_action(world, PauseAction::Save, path);
        }
        return;
    }
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let speed = keys.just_pressed(KeyCode::F7);
    let pause = keys.just_pressed(KeyCode::Space);
    let save = keys.just_pressed(KeyCode::F5);
    let load = keys.just_pressed(KeyCode::F9);
    let clickable = world
        .get_resource::<crate::camera::CameraRig>()
        .is_none_or(|r| r.mode == crate::camera::CameraMode::Strategy || !r.captured);
    if speed || (button && clickable) {
        let mut session = world.resource_mut::<Session>();
        session.fast = !session.fast;
    }
    if pause {
        let mut session = world.resource_mut::<Session>();
        session.paused = !session.paused;
    }
    // Loading takes priority if both keys arrive in the same frame.
    let result = if load {
        match read_save(path) {
            Ok(snapshot) => {
                snapshot.restore(world);
                Ok("Session loaded (paused)".to_string())
            }
            Err(error) => Err(error),
        }
    } else if save {
        write_save(path, &Snapshot::capture(world)).map(|_| "Session saved".to_string())
    } else {
        return;
    };
    world.resource_mut::<Session>().message = match result {
        Ok(message) => message,
        Err(error) => {
            warn!("{error}");
            error
        }
    };
}
#[derive(Component)]
struct SessionStatus;
fn setup(mut commands: Commands) {
    commands
        .spawn((
            SpeedButton,
            bevy::ui_widgets::Button,
            bevy::ui_widgets::ActivateOnPress,
            bevy::picking::hover::Hovered::default(),
            BackgroundColor(Color::srgb(0.24, 0.30, 0.23)),
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                bottom: px(185),
                padding: UiRect::axes(px(12), px(7)),
                ..default()
            },
        ))
        .with_children(|button| {
            button.spawn((
                SpeedLabel,
                Text::new("Test speed: 1x  [F7]"),
                TextFont {
                    font_size: px(16).into(),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
    commands.spawn((
        SessionStatus,
        Text::new(""),
        TextFont {
            font_size: px(16.0).into(),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.06, 0.10, 0.10, 0.9)),
        Node {
            position_type: PositionType::Absolute,
            right: px(12),
            bottom: px(125),
            padding: UiRect::all(px(8)),
            ..default()
        },
    ));
}
fn status(
    session: Res<Session>,
    mut text: Query<
        (&mut Text, &mut Node),
        (
            With<SessionStatus>,
            Without<SpeedLabel>,
            Without<SpeedButton>,
        ),
    >,
    mut labels: Query<&mut Text, (With<SpeedLabel>, Without<SessionStatus>)>,
    mut buttons: Query<(&mut BackgroundColor, &mut Node), With<SpeedButton>>,
    rig: Option<Res<crate::camera::CameraRig>>,
    inspection: Option<Res<crate::inspection::Inspection>>,
) {
    let multiplier = if session.fast { 4 } else { 1 };
    let resident_bar = inspection
        .as_ref()
        .is_some_and(|i| matches!(i.subject, Some(crate::inspection::Subject::Resident(_))));
    if let Ok((mut text, mut node)) = text.single_mut() {
        node.bottom = px(if resident_bar {
            crate::inspection::RESIDENT_PANEL_HEIGHT + 22.
        } else {
            125.
        });
        text.0 = format!(
            "{} | {}x | Space: pause | F5: save | F9: load\n{}",
            if session.paused { "PAUSED" } else { "RUNNING" },
            multiplier,
            session.message
        );
    }
    for mut label in &mut labels {
        label.0 = format!("Test speed: {multiplier}x  [F7]");
    }
    for (mut color, mut node) in &mut buttons {
        node.bottom = px(if resident_bar {
            crate::inspection::RESIDENT_PANEL_HEIGHT + 82.
        } else {
            185.
        });
        node.display = if rig
            .as_ref()
            .is_some_and(|r| r.mode == crate::camera::CameraMode::FirstPerson && r.captured)
        {
            Display::None
        } else {
            Display::Flex
        };
        color.0 = if session.fast {
            Color::srgb(0.50, 0.33, 0.10)
        } else {
            Color::srgb(0.24, 0.30, 0.23)
        };
    }
}

fn setup_pause_menu(mut commands: Commands) {
    commands
        .spawn((
            PauseOverlay,
            GlobalZIndex(1000),
            BackgroundColor(Color::srgba(0.025, 0.038, 0.036, 0.78)),
            bevy::picking::Pickable {
                should_block_lower: true,
                is_hoverable: false,
            },
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    BackgroundColor(Color::srgb(0.10, 0.15, 0.13)),
                    BorderColor::all(Color::srgb(0.53, 0.46, 0.31)),
                    Node {
                        width: px(420),
                        max_width: percent(90),
                        padding: UiRect::all(px(28)),
                        border: UiRect::all(px(1)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(12),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    panel.spawn((
                        PauseText::Title,
                        Text::new("PAUSED"),
                        TextFont {
                            font_size: px(28).into(),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.91, 0.78)),
                    ));
                    panel.spawn((
                        PauseText::Detail,
                        Text::new(""),
                        TextFont {
                            font_size: px(16).into(),
                            ..default()
                        },
                        TextColor(Color::srgb(0.88, 0.89, 0.84)),
                    ));
                    for action in [
                        PauseAction::Continue,
                        PauseAction::Save,
                        PauseAction::Quit,
                        PauseAction::Back,
                        PauseAction::SaveQuit,
                        PauseAction::DiscardQuit,
                    ] {
                        panel
                            .spawn((
                                action,
                                bevy::ui_widgets::Button,
                                bevy::ui_widgets::ActivateOnPress,
                                bevy::picking::hover::Hovered::default(),
                                BackgroundColor(Color::srgb(0.25, 0.30, 0.22)),
                                Node {
                                    width: percent(100),
                                    padding: UiRect::axes(px(12), px(11)),
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                            ))
                            .with_children(|button| {
                                button.spawn((
                                    Text::new(action.label()),
                                    TextFont {
                                        font_size: px(18).into(),
                                        ..default()
                                    },
                                    TextColor(Color::WHITE),
                                ));
                            });
                    }
                    panel.spawn((
                        PauseText::Feedback,
                        Text::new(""),
                        TextFont {
                            font_size: px(15).into(),
                            ..default()
                        },
                        TextColor(Color::srgb(0.97, 0.80, 0.52)),
                    ));
                });
        });
}

fn pause_menu_status(
    session: Res<Session>,
    mut overlay: Query<&mut Node, (With<PauseOverlay>, Without<PauseAction>)>,
    mut buttons: Query<
        (
            &PauseAction,
            &mut Node,
            &mut BackgroundColor,
            &bevy::picking::hover::Hovered,
        ),
        Without<PauseOverlay>,
    >,
    mut labels: Query<(&PauseText, &mut Text)>,
) {
    for mut node in &mut overlay {
        node.display = if session.menu.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    let Some(menu) = &session.menu else {
        return;
    };
    for (action, mut node, mut color, hovered) in &mut buttons {
        node.display = if action.page() == menu.page {
            Display::Flex
        } else {
            Display::None
        };
        color.0 = match (*action, hovered.get()) {
            (PauseAction::DiscardQuit, true) => Color::srgb(0.55, 0.29, 0.19),
            (PauseAction::DiscardQuit, false) => Color::srgb(0.35, 0.18, 0.14),
            (_, true) => Color::srgb(0.50, 0.41, 0.20),
            (_, false) => Color::srgb(0.25, 0.30, 0.22),
        };
    }
    for (label, mut text) in &mut labels {
        text.0 = match label {
            PauseText::Title => {
                if menu.page == MenuPage::Paused {
                    "GAME PAUSED".into()
                } else {
                    "QUIT GAME?".into()
                }
            }
            PauseText::Detail => {
                if menu.page == MenuPage::Paused {
                    "The village is paused. Esc returns to the game.".into()
                } else {
                    "Save before leaving, or lose progress since the last save.".into()
                }
            }
            PauseText::Feedback => menu.feedback.clone(),
        };
    }
}

// Keep serialization local to the simulation instead of enabling it across Bevy assets.
pub(crate) mod vector {
    use super::*;
    pub fn serialize<S: serde::Serializer>(v: &Vec2, serializer: S) -> Result<S::Ok, S::Error> {
        v.to_array().serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec2, D::Error> {
        <[f32; 2]>::deserialize(deserializer).map(Vec2::from_array)
    }
}
pub(crate) mod vectors {
    use super::*;
    pub fn serialize<S: serde::Serializer, const N: usize>(
        v: &[Vec2; N],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        v.iter()
            .map(|v| v.to_array())
            .collect::<Vec<_>>()
            .serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>, const N: usize>(
        deserializer: D,
    ) -> Result<[Vec2; N], D::Error> {
        Vec::<[f32; 2]>::deserialize(deserializer)?
            .into_iter()
            .map(Vec2::from_array)
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| serde::de::Error::custom("wrong vector count"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::CameraRig,
        simulation::{SimulationPlugin, Task},
    };
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .insert_resource(Time::<Fixed>::from_seconds(0.1))
            .init_resource::<Daylight>()
            .init_resource::<CameraRig>()
            .add_plugins(SimulationPlugin);
        app.update();
        app
    }
    fn bytes(app: &mut App) -> Vec<u8> {
        Snapshot::capture(app.world_mut()).encode().unwrap()
    }
    #[test]
    fn rowing_snapshot_preserves_position_and_real_catch_without_duplication() {
        use crate::fishing::{CoastalTask as C, FishLocation as F};
        let mut s = Settlement::default();
        let mut w = Worker::default();
        assert!(s.fishery.request_fishing());
        for _ in 0..600 {
            w.advance(0.125, &mut s);
            if w.task == Task::Coastal(C::RowBack)
                && w.position.y < crate::fishing_boat::GROUNDS.y - 0.3
            {
                break;
            }
        }
        let original = Snapshot {
            settlement: s,
            workers: vec![w],
            seconds: 60.,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let bytes = original.encode().unwrap();
        let mut loaded = Snapshot::decode(&bytes).unwrap();
        assert_eq!(loaded.workers[0].position, original.workers[0].position);
        assert_eq!(loaded.workers[0].carrying_fish, Some(0));
        assert_eq!(
            loaded.settlement.fishery.fish,
            [F::CarriedRaw, F::Uncaught, F::Uncaught, F::Uncaught]
        );
        loaded.workers[0].advance(25., &mut loaded.settlement);
        assert_eq!(loaded.settlement.fishery.fish[0], F::RawStored);
        let mut invalid = Snapshot::decode(&bytes).unwrap();
        invalid.workers[0].position = Vec2::new(0.0, 0.0);
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn helper_switches_from_fishing_to_woodland_to_shearing_and_fuel_without_losing_cargo() {
        use crate::fishing::{CoastalTask as C, FishLocation as F};
        use crate::livestock::WoolLocation as W;
        use crate::simulation::{HelperDuty as D, LogLocation as L, Task};
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            s.request_helper();
            s.fishery.request_fishing();
        }
        let mut old = None;
        for _ in 0..3000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            if snap
                .workers
                .iter()
                .any(|w| w.id == 2 && w.task == Task::Coastal(C::RowBack))
            {
                old = Some(snap.encode().unwrap());
                break;
            }
        }
        let old = old.expect("helper returning with first original catch");
        // Older saves omit the new default assignment.
        let legacy = Snapshot::decode(&old).unwrap();
        assert_eq!(legacy.settlement.helper_duty, D::Coastal);
        assert!(
            serde_json::to_value(&legacy.settlement)
                .unwrap()
                .get("helper_duty")
                .is_none()
        );
        legacy.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), old);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.assign_helper(D::Woodland);
            assert!(s.toggle_woodland());
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried_log = None;
        for _ in 0..4000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            let helper = snap.workers.iter().find(|w| w.id == 2).unwrap();
            assert!(
                snap.workers
                    .iter()
                    .find(|w| w.id == 1)
                    .unwrap()
                    .carrying
                    .is_none()
            );
            if helper.carrying.is_some() {
                assert_eq!(snap.settlement.fishery.fish[0], F::RawStored);
                carried_log = Some((helper.carrying.unwrap(), snap.encode().unwrap()));
                break;
            }
        }
        let (log, save) = carried_log.expect("Austain actually fells and carries timber");
        let restored = Snapshot::decode(&save).unwrap();
        assert_eq!(restored.settlement.logs[log], L::Carried);
        restored.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), save);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.assign_helper(D::Sheep);
            assert!(s.flock.request_shear());
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut saw_wool = false;
        for _ in 0..6000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            saw_wool |= snap
                .workers
                .iter()
                .any(|w| w.id == 2 && w.carrying_wool.is_some());
            assert!(
                snap.workers
                    .iter()
                    .find(|w| w.id == 1)
                    .unwrap()
                    .carrying_wool
                    .is_none()
            );
            if snap.settlement.flock.wool == [W::Stored; 4] {
                assert_eq!(snap.settlement.logs[log], L::Stored);
                break;
            }
        }
        assert!(saw_wool);
        assert_eq!(
            game.world().resource::<Settlement>().flock.wool,
            [W::Stored; 4]
        );
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.assign_helper(D::Fuel);
            assert!(s.household.hearth.request());
        }
        let mut delivered = false;
        for _ in 0..3000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            let helper = snap.workers.iter().find(|w| w.id == 2).unwrap();
            if helper.task == Task::ToFuelHome {
                assert!(helper.carrying.is_some());
                let saved = snap.encode().unwrap();
                assert_eq!(Snapshot::decode(&saved).unwrap().encode().unwrap(), saved);
            }
            if snap.settlement.count(L::Home(1)) > 0 {
                delivered = true;
                break;
            }
        }
        assert!(delivered, "helper delivered actual fuel to home");
        assert_eq!(
            game.world().resource::<Settlement>().fishery.fish[0],
            F::RawStored
        );
    }
    #[test]
    fn helper_can_sow_harvest_and_carry_food_with_routines_off() {
        use crate::farming::{CropPhase as C, GrainLocation as G};
        use crate::simulation::{HelperDuty as D, Task};
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            s.request_helper();
        }
        // Allow invitation to materialize before assigning.
        game.update();
        game.update();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.assign_helper(D::Field);
            assert!(s.farm.request_sow());
        }
        let mut sowing = false;
        for _ in 0..4000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            sowing |= snap
                .workers
                .iter()
                .any(|w| w.id == 2 && w.task == Task::Sowing);
            assert_ne!(
                snap.workers.iter().find(|w| w.id == 1).unwrap().task,
                Task::Sowing
            );
            if snap.settlement.farm.phase == C::Ripe {
                break;
            }
        }
        assert!(sowing);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert!(s.farm.request_reap());
        }
        let mut hauling = false;
        for _ in 0..4000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            hauling |= snap
                .workers
                .iter()
                .any(|w| w.id == 2 && w.carrying_grain.is_some());
            assert!(
                snap.workers
                    .iter()
                    .find(|w| w.id == 1)
                    .unwrap()
                    .carrying_grain
                    .is_none()
            );
            if snap.settlement.farm.grain == [G::Stored; 4] {
                break;
            }
        }
        assert!(hauling);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert_eq!(s.farm.grain, [G::Stored; 4]);
            s.assign_helper(D::Food);
            assert!(s.household.request_supply());
        }
        let mut carried = false;
        for _ in 0..1000 {
            game.update();
            let snap = Snapshot::capture(game.world_mut());
            let helper = snap.workers.iter().find(|w| w.id == 2).unwrap();
            if helper.task == Task::ToHome && helper.carrying_grain.is_some() {
                carried = true;
                let b = snap.encode().unwrap();
                assert_eq!(Snapshot::decode(&b).unwrap().encode().unwrap(), b);
            }
            if snap.settlement.farm.grain.contains(&G::Home(1)) {
                break;
            }
        }
        assert!(carried);
        assert!(
            game.world()
                .resource::<Settlement>()
                .farm
                .grain
                .contains(&G::Home(1))
        );
    }
    #[test]
    fn helper_repeats_outer_fishing_and_keeps_real_trade_fish_and_saved_cargo() {
        use crate::fishing::{CoastalTask as C, FRESH_SLOT, FishLocation as F};
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            s.request_helper();
            assert!(s.fishery.order_household_fishing());
        }
        let mut outer = false;
        let mut carried = None;
        for _ in 0..12000 {
            game.update();
            let world = game.world_mut();
            let w = world
                .query::<&Worker>()
                .iter(world)
                .find(|w| w.id == 2)
                .unwrap();
            outer |= w.task == Task::Coastal(C::FishingAfloat) && w.position.y > 21.;
            if w.task == Task::Coastal(C::RowBack) && w.carrying_fish == Some(FRESH_SLOT) {
                carried = Some(bytes(&mut game));
                break;
            }
        }
        assert!(outer);
        let saved = carried.expect("actual helper fresh catch");
        let loaded = Snapshot::decode(&saved).unwrap();
        assert_eq!(loaded.settlement.fishery.fish, [F::RawStored; 4]);
        let raw = loaded.settlement.fishery.fresh.as_ref().unwrap();
        assert_eq!((raw.caught, raw.eaten, raw.location), (1, 0, F::CarriedRaw));
        let mut invalid = Snapshot::decode(&saved).unwrap();
        invalid.workers.iter_mut().find(|w| w.id == 2).unwrap().task = Task::Idle;
        assert!(invalid.validate().is_err());
        loaded.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), saved);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert!(!s.fishery.order_household_fishing()); // current catch still comes home
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2000 {
            game.update();
        }
        {
            let s = game.world().resource::<Settlement>();
            let f = s.fishery.fresh.as_ref().unwrap();
            assert_eq!((f.caught, f.eaten, f.location), (1, 1, F::Uncaught));
            assert_eq!(s.fishery.fish, [F::RawStored; 4]);
            assert_eq!(s.household.fish_used, 1);
        }
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert!(s.fishery.order_household_fishing());
        }
        for _ in 0..12000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.fishery.fresh.as_ref().unwrap().eaten >= 5 {
                assert_eq!(s.fishery.fish, [F::RawStored; 4]);
                assert_eq!(s.fishery.batches, 0);
                assert_eq!(s.household.fish_used, 5);
                return;
            }
        }
        panic!("the helper did not continue bringing fresh meals");
    }

    #[test]
    fn a_legacy_shore_catch_resumes_and_new_trips_use_the_boat() {
        use crate::fishing::{CoastalTask as C, FishLocation as F};
        let mut s = Settlement::default();
        s.fishery.request_fishing();
        s.coastal_owner = Some(1);
        let mut worker = Worker::default();
        worker.position = crate::fishing::FISHING_SPOT;
        worker.task = Task::Coastal(C::Fishing);
        let legacy = Snapshot {
            settlement: s,
            workers: vec![worker],
            seconds: 12.,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let mut loaded = Snapshot::decode(&legacy.encode().unwrap()).unwrap();
        loaded.workers[0].advance(8.25, &mut loaded.settlement);
        assert_eq!(loaded.settlement.fishery.fish[0], F::FreshAtShore);
        let mut took_boat = false;
        for _ in 0..400 {
            let w = &mut loaded.workers[0];
            w.advance(0.125, &mut loaded.settlement);
            if w.task == Task::Coastal(C::RowOut) {
                took_boat = true;
                break;
            }
        }
        assert!(took_boat);
        assert_eq!(
            loaded.settlement.fishery.fish,
            [F::RawStored, F::Uncaught, F::Uncaught, F::Uncaught]
        );
    }

    #[test]
    fn four_times_speed_matches_four_normal_steps_and_leaves_camera_time_alone() {
        let mut normal = app();
        let mut fast = app();
        fast.world_mut().resource_mut::<Session>().fast = true;
        for game in [&mut normal, &mut fast] {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.request_helper();
            s.request_build();
            s.household.hearth.request();
            for i in 0..3 {
                s.request_harvest(i);
            }
        }
        let fast_wall_start = fast.world().resource::<Time<Virtual>>().elapsed_secs_f64();
        let fast_start = fast.world().resource::<SimulationClock>().0;
        for _ in 0..4 {
            for _ in 0..400 {
                normal.update();
            }
            for _ in 0..100 {
                fast.update();
            }
            assert_eq!(bytes(&mut normal), bytes(&mut fast));
            for game in [&mut normal, &mut fast] {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                for i in 0..3 {
                    s.request_planting(i);
                }
            }
        }
        let wall = fast.world().resource::<Time<Virtual>>().elapsed_secs_f64() - fast_wall_start;
        let sim = fast.world().resource::<SimulationClock>().0 - fast_start;
        assert!((sim - 4.0 * wall).abs() < 0.001);
        fast.world_mut().resource_mut::<Session>().paused = true;
        let before = bytes(&mut fast);
        for _ in 0..10 {
            fast.update();
        }
        assert_eq!(bytes(&mut fast), before);
        let mut loaded = app();
        Snapshot::decode(&before)
            .unwrap()
            .restore(loaded.world_mut());
        assert!(loaded.world().resource::<Session>().paused);
        assert!(!loaded.world().resource::<Session>().fast); // Test preference is not game progress.
    }
    fn pause_test_app() -> App {
        use bevy::ecs::system::RunSystemOnce;
        let mut game = smithy_app();
        game.init_resource::<PendingPause>()
            .init_resource::<PendingSpeed>()
            .add_message::<WindowCloseRequested>()
            .add_observer(queue_pause_action);
        game.world_mut().run_system_once(setup_pause_menu).unwrap();
        game
    }
    fn pause_key(game: &mut App, path: &Path, key: KeyCode) {
        let mut keys = game.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        drop(keys);
        controls_with_path(game.world_mut(), path);
        game.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }
    fn pause_click(game: &mut App, path: &Path, action: PauseAction) {
        use bevy::ui_widgets::Activate;
        let entity = game
            .world_mut()
            .query::<(Entity, &PauseAction)>()
            .iter(game.world())
            .find(|(_, a)| **a == action)
            .unwrap()
            .0;
        game.world_mut().trigger(Activate { entity });
        controls_with_path(game.world_mut(), path);
    }
    fn pause_page(game: &App) -> Option<MenuPage> {
        game.world()
            .resource::<Session>()
            .menu
            .as_ref()
            .map(|m| m.page)
    }

    #[test]
    fn escape_opens_modal_freezes_world_and_preserves_prior_pause_in_both_views() {
        use bevy::ecs::system::RunSystemOnce;
        let mut game = pause_test_app();
        let path = Path::new("unused-no-save.json");
        let before = bytes(&mut game);
        assert!(!game.world().resource::<Session>().paused);
        pause_key(&mut game, path, KeyCode::Escape);
        assert!(pause_page(&game) == Some(MenuPage::Paused));
        assert!(game.world().resource::<Session>().paused);
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
        game.world_mut().run_system_once(pause_menu_status).unwrap();
        assert_eq!(
            game.world_mut()
                .query_filtered::<&Node, With<PauseOverlay>>()
                .single(game.world())
                .unwrap()
                .display,
            Display::Flex
        );
        // Space and F9 cannot resume or overwrite the world behind the menu.
        pause_key(&mut game, path, KeyCode::Space);
        pause_key(&mut game, path, KeyCode::F9);
        pause_key(&mut game, path, KeyCode::F7);
        game.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyZ);
        for _ in 0..6 {
            game.update();
        }
        assert_eq!(bytes(&mut game), before);
        assert!(!game.world().resource::<Session>().fast);
        game.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        pause_click(&mut game, path, PauseAction::Quit);
        assert!(pause_page(&game) == Some(MenuPage::ConfirmQuit));
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
        pause_key(&mut game, path, KeyCode::Escape);
        assert!(pause_page(&game) == Some(MenuPage::Paused));
        pause_click(&mut game, path, PauseAction::Continue);
        assert!(pause_page(&game).is_none());
        assert!(!game.world().resource::<Session>().paused);
        assert!(game.world().resource::<Session>().blocks_input());
        assert_eq!(bytes(&mut game), before);
        // A world already paused must stay paused; first-person escape only
        // changes modal/cursor state, not the camera mode or simulation.
        game.world_mut().resource_mut::<Session>().paused = true;
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert!(game.world().resource::<CameraRig>().captured);
        pause_key(&mut game, path, KeyCode::Escape);
        assert!(!game.world().resource::<CameraRig>().captured);
        assert_eq!(
            game.world().resource::<CameraRig>().mode,
            crate::camera::CameraMode::FirstPerson
        );
        pause_key(&mut game, path, KeyCode::Escape);
        assert!(pause_page(&game).is_none());
        assert!(game.world().resource::<Session>().paused);
        assert_eq!(
            game.world().resource::<CameraRig>().mode,
            crate::camera::CameraMode::FirstPerson
        );
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
    }

    #[test]
    fn quit_confirmation_saves_exact_state_and_never_exits_if_save_fails() {
        let dir = std::env::temp_dir().join(format!("hafthi-menu-save-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("slot.json");
        let mut game = pause_test_app();
        pause_key(&mut game, &path, KeyCode::Escape);
        let original = bytes(&mut game);
        pause_click(&mut game, &path, PauseAction::Save);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(pause_page(&game) == Some(MenuPage::Paused));
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
        // A quit action from the hidden confirmation page is ignored.
        pause_click(&mut game, &path, PauseAction::DiscardQuit);
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
        pause_click(&mut game, &path, PauseAction::Quit);
        assert!(pause_page(&game) == Some(MenuPage::ConfirmQuit));
        fs::write(dir.join("slot.json.tmp"), b"occupied").unwrap();
        pause_click(&mut game, &path, PauseAction::SaveQuit);
        assert!(pause_page(&game) == Some(MenuPage::ConfirmQuit));
        assert!(
            game.world()
                .resource::<Session>()
                .menu
                .as_ref()
                .unwrap()
                .feedback
                .contains("Save failed")
        );
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_file(dir.join("slot.json.tmp")).unwrap();
        pause_click(&mut game, &path, PauseAction::SaveQuit);
        assert!(!game.world().resource::<Messages<AppExit>>().is_empty());
        assert_eq!(read_save(&path).unwrap().encode().unwrap(), original);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn native_close_request_confirms_even_when_focus_lost_and_discard_does_not_save() {
        use bevy::ecs::system::RunSystemOnce;
        let path =
            std::env::temp_dir().join(format!("hafthi-menu-discard-{}.json", std::process::id()));
        let mut game = pause_test_app();
        let original = bytes(&mut game);
        fs::write(&path, &original).unwrap();
        for _ in 0..6 {
            game.update();
        }
        assert_ne!(bytes(&mut game), original);
        let window = game
            .world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(game.world())
            .unwrap();
        game.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        game.world_mut()
            .write_message(WindowCloseRequested { window });
        game.world_mut()
            .run_system_once(collect_close_requests)
            .unwrap();
        controls_with_path(game.world_mut(), &path);
        assert!(pause_page(&game) == Some(MenuPage::ConfirmQuit));
        assert!(game.world().resource::<Session>().paused);
        assert!(game.world().resource::<Messages<AppExit>>().is_empty());
        game.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        pause_click(&mut game, &path, PauseAction::Back);
        pause_click(&mut game, &path, PauseAction::Quit);
        pause_click(&mut game, &path, PauseAction::DiscardQuit);
        assert!(!game.world().resource::<Messages<AppExit>>().is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn speed_button_and_f7_respect_focus_and_do_not_unpause() {
        use bevy::{ecs::system::RunSystemOnce, ui_widgets::Activate};
        let mut game = app();
        game.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<PendingSpeed>()
            .add_observer(queue_speed);
        let window = game
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        game.world_mut().run_system_once(setup).unwrap();
        let button = game
            .world_mut()
            .query_filtered::<Entity, With<SpeedButton>>()
            .single(game.world())
            .unwrap();
        game.world_mut().resource_mut::<Session>().paused = true;
        game.world_mut().trigger(Activate { entity: button });
        controls(game.world_mut());
        game.world_mut().run_system_once(status).unwrap();
        assert!(
            game.world_mut()
                .query_filtered::<&Text, With<SpeedLabel>>()
                .single(game.world())
                .unwrap()
                .0
                .contains("4x")
        );
        assert!(
            game.world().resource::<Session>().fast && game.world().resource::<Session>().paused
        );
        game.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        game.world_mut().trigger(Activate { entity: button });
        controls(game.world_mut());
        game.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        controls(game.world_mut());
        assert!(game.world().resource::<Session>().fast);
        game.world_mut().trigger(Activate { entity: button });
        controls(game.world_mut());
        assert!(!game.world().resource::<Session>().fast);
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::F7);
        controls(game.world_mut());
        assert!(
            game.world().resource::<Session>().fast && game.world().resource::<Session>().paused
        );
    }
    #[test]
    fn pre_history_save_does_not_invent_deeds_for_completed_work() {
        use crate::people::DeedKind;
        let mut game = app();
        let mut snap = Snapshot::capture(game.world_mut());
        snap.settlement.homestead.ordered = true;
        snap.settlement.homestead.complete = true;
        snap.settlement.logs[0] = crate::simulation::LogLocation::Homestead;
        snap.settlement.logs[1] = crate::simulation::LogLocation::Homestead;
        let old = snap.encode().unwrap(); // Empty histories are absent in the v1 JSON.
        let restored = Snapshot::decode(&old).unwrap();
        assert!(restored.settlement.homestead.complete);
        assert!(restored.settlement.people.get(1).unwrap().deeds.is_empty());
        snap.settlement.people.record(
            1,
            snap.settlement.calendar.date(),
            DeedKind::FinishedSecondFarmstead,
        );
        let data = snap.encode().unwrap();
        let mut restored = Snapshot::decode(&data).unwrap();
        assert_eq!(restored.encode().unwrap(), data);
        restored.settlement.people.record(
            1,
            crate::calendar::Date { year: 2, second: 0 },
            DeedKind::DeliveredSalt,
        );
        assert!(
            restored.encode().is_err(),
            "save must reject deeds from the future"
        );
    }

    #[test]
    fn dairy_snapshot_restores_the_same_bucket_and_cow() {
        use crate::dairy::{MILKER, Milk};
        let mut settlement = Settlement::playable();
        let mut worker = Worker::default();
        let mut seconds = 0.0;
        while seconds < 90.0 && settlement.dairy.as_ref().unwrap().produced == 0 {
            worker.advance(0.125, &mut settlement);
            seconds += 0.125;
        }
        let before = settlement.dairy.as_ref().unwrap();
        let slot = before.milker.slot.expect("actual dairy job");
        let cow = before.milker.cow.unwrap();
        assert_eq!(before.milk[slot], Milk::Carried(cow));
        let original = Snapshot {
            settlement,
            workers: vec![worker],
            seconds,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let encoded = original.encode().unwrap();
        let mut restored = Snapshot::decode(&encoded).unwrap();
        assert_eq!(restored.encode().unwrap(), encoded);
        assert_eq!(restored.workers.len(), 1);
        assert!(restored.settlement.people.get(MILKER).is_some());
        restored
            .settlement
            .dairy
            .as_mut()
            .unwrap()
            .advance(50., false);
        let d = restored.settlement.dairy.as_ref().unwrap();
        assert_eq!(d.milk[slot], Milk::Pantry(cow));
        assert_eq!(d.delivered, 1);
        assert!(restored.encode().is_ok());
        restored.settlement.dairy = None;
        assert!(restored.encode().is_err());
    }

    #[test]
    fn hunting_snapshot_restores_exact_catch_and_existing_household() {
        use crate::hunting::{Catch, HUNTER};
        let mut settlement = Settlement::playable();
        let mut worker = Worker::default();
        let mut seconds = 0.0;
        while seconds < 125.0 && settlement.hunt.as_ref().unwrap().catch != Catch::Carried(1) {
            worker.advance(0.125, &mut settlement);
            seconds += 0.125;
        }
        let hunt = settlement.hunt.as_ref().unwrap();
        assert_eq!(hunt.catch, Catch::Carried(1));
        assert_eq!(hunt.delivered, 0);
        let older_home = settlement.household.id;
        let original = Snapshot {
            settlement,
            workers: vec![worker],
            seconds,
            daylight: default(),
            resident_motion: default(),
        };
        let encoded = original.encode().unwrap();
        let mut game = app();
        Snapshot::decode(&encoded)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut()
            .resource_mut::<crate::camera::CameraRig>()
            .toggle();
        game.update();
        assert_eq!(bytes(&mut game), encoded);

        let mut loaded = Snapshot::decode(&encoded).unwrap();
        assert_eq!(loaded.settlement.household.id, older_home);
        assert!(loaded.settlement.people.get(HUNTER).is_some());
        loaded.settlement.household_routine = false;
        for _ in 0..1800 {
            loaded.workers[0].advance(0.125, &mut loaded.settlement);
            if loaded.settlement.household.game_used == 1 {
                break;
            }
        }
        let h = loaded.settlement.hunt.as_ref().unwrap();
        assert_eq!(
            (h.caught, h.delivered, loaded.settlement.household.game_used),
            (1, 1, 1)
        );
        assert_eq!(h.catch, Catch::None);
        assert!(loaded.encode().is_ok());
        loaded.settlement.hunt = None;
        assert!(loaded.encode().is_err());
    }

    #[test]
    fn poultry_snapshot_preserves_child_position_and_exact_carried_egg() {
        use crate::poultry::{CHILD, Egg};
        let mut settlement = Settlement::playable();
        let mut worker = Worker::default();
        let mut seconds = 0.0;
        while seconds < 80.0
            && !settlement
                .poultry
                .as_ref()
                .unwrap()
                .eggs
                .contains(&Egg::Carried)
        {
            worker.advance(0.125, &mut settlement);
            seconds += 0.125;
        }
        let p = settlement.poultry.as_ref().unwrap();
        let id = p.child.egg.expect("collecting a real egg");
        assert_eq!(p.eggs[id], Egg::Carried);
        let snapshot = Snapshot {
            settlement,
            workers: vec![worker],
            seconds,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let encoded = snapshot.encode().unwrap();
        let mut restored = Snapshot::decode(&encoded).unwrap();
        assert_eq!(restored.encode().unwrap(), encoded);
        assert_eq!(restored.workers.len(), 1);
        assert!(restored.settlement.people.get(CHILD).is_some());
        restored
            .settlement
            .poultry
            .as_mut()
            .unwrap()
            .advance(10., false);
        let p = restored.settlement.poultry.as_ref().unwrap();
        assert_eq!(p.eggs[id], Egg::Pantry);
        assert_eq!(p.delivered, 1);
        assert!(restored.encode().is_ok());
        restored.settlement.poultry = None;
        assert!(
            restored.encode().is_err(),
            "no phantom child without the corresponding chore state"
        );
    }

    #[test]
    fn woodland_snapshot_preserves_route_reserved_tree_and_carried_log() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        let make = |settlement: &Settlement, worker: &Worker| Snapshot {
            settlement: settlement.clone(),
            workers: vec![worker.clone()],
            seconds: 100.,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        s.toggle_woodland();
        w.advance(1., &mut s);
        assert!(s.forestry.woodland.target.is_some());
        let outbound = make(&s, &w).encode().unwrap();
        assert_eq!(
            Snapshot::decode(&outbound).unwrap().encode().unwrap(),
            outbound
        );
        let mut bad = Snapshot::decode(&outbound).unwrap();
        bad.settlement.forestry.woodland.target = None;
        assert!(bad.encode().is_err());
        for _ in 0..1000 {
            w.advance(0.25, &mut s);
            if w.carrying.is_some() {
                break;
            }
        }
        let log = w
            .carrying
            .expect("the worker is walking home with real timber");
        let inbound = make(&s, &w).encode().unwrap();
        let loaded = Snapshot::decode(&inbound).unwrap();
        assert_eq!(loaded.encode().unwrap(), inbound);
        let (mut resumed, mut worker) = (loaded.settlement, loaded.workers[0].clone());
        resumed.toggle_woodland();
        worker.advance(100., &mut resumed);
        assert_eq!(resumed.logs[log], crate::simulation::LogLocation::Stored);
        assert_eq!(resumed.logs.len(), crate::simulation::TOTAL_LOGS + 2);
        assert_eq!(resumed.stored(), 2);
    }

    #[test]
    fn forestry_snapshots_preserve_growth_new_log_ids_and_timber_priority() {
        let mut s = Settlement::default();
        let mut w = Worker::default();
        s.request_harvest(0);
        w.advance(100., &mut s);
        s.request_planting(0);
        w.advance(30., &mut s);
        let make = |s: Settlement, w: Worker| Snapshot {
            settlement: s,
            workers: vec![w],
            seconds: 2000.,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let growing = make(s.clone(), w.clone()).encode().unwrap();
        assert_eq!(
            Snapshot::decode(&growing).unwrap().encode().unwrap(),
            growing
        );
        w.advance(1000., &mut s);
        s.request_harvest(0);
        for _ in 0..1000 {
            w.advance(0.25, &mut s);
            if w.carrying.is_some_and(|i| i >= 6) {
                break;
            }
        }
        assert!(w.carrying.is_some_and(|i| i >= 6));
        s.forestry.priority = crate::forestry::TimberPriority::Winter;
        let encoded = make(s, w).encode().unwrap();
        let snapshot = Snapshot::decode(&encoded).unwrap();
        assert_eq!(snapshot.settlement.logs.len(), 8);
        assert_eq!(
            snapshot.settlement.forestry.priority,
            crate::forestry::TimberPriority::Winter
        );
        let mut game = app();
        snapshot.restore(game.world_mut());
        assert_eq!(bytes(&mut game), encoded);
        let mut bad = Snapshot::decode(&encoded).unwrap();
        bad.settlement.forestry.origins.pop();
        assert!(bad.encode().is_err());
    }
    #[test]
    fn second_household_restores_real_cargo_three_residents_and_animation_memory() {
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.order_homestead();
            s.request_helper();
            s.household.request_supply();
            s.farm.request_sow();

            for i in 0..3 {
                s.request_harvest(i);
            }
        }
        let mut captured = false;
        for _ in 0..8000 {
            game.update();
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.farm.request_reap();
                if s.homestead.complete && !s.homestead.invited {
                    s.order_homestead();
                }
            }
            let carries = game
                .world_mut()
                .query::<&Worker>()
                .iter(game.world())
                .any(|w| w.id == 3 && w.carrying_grain.is_some());
            if carries {
                let now = game.world().resource::<SimulationClock>().0;
                game.world_mut()
                    .init_resource::<crate::character_motion::MotionMemory>();
                game.world_mut()
                    .resource_mut::<crate::character_motion::MotionMemory>()
                    .update(3, crate::character_motion::Clip::Walk, 0., now);
                let encoded = bytes(&mut game);
                let mut restored = app();
                Snapshot::decode(&encoded)
                    .unwrap()
                    .restore(restored.world_mut());
                assert_eq!(bytes(&mut restored), encoded);
                assert_eq!(
                    restored
                        .world_mut()
                        .query::<&Worker>()
                        .iter(restored.world())
                        .count(),
                    3
                );
                // Version-one saves from before the person ledger also predate
                // household families and new arrivals. This run may already
                // include unaccepted visitors, who own no construction timber.
                let mut old_file: SaveFile = serde_json::from_slice(&encoded).unwrap();
                let mut old_payload: serde_json::Value =
                    serde_json::from_str(&old_file.payload).unwrap();
                old_payload["settlement"]
                    .as_object_mut()
                    .unwrap()
                    .remove("people");
                old_payload["settlement"]
                    .as_object_mut()
                    .unwrap()
                    .remove("expansion");
                let home = old_payload["settlement"]["homestead"]
                    .as_object_mut()
                    .unwrap();
                home.remove("family");
                home.remove("first_birth_year");
                old_file.payload = serde_json::to_string(&old_payload).unwrap();
                old_file.checksum = checksum(old_file.payload.as_bytes());
                let migrated = Snapshot::decode(&serde_json::to_vec(&old_file).unwrap()).unwrap();
                assert_eq!(migrated.settlement.people.get(3).unwrap().sibling, Some(1));
                // The old save carries the same workers and cargo, but cannot
                // recreate deeds that were never recorded.
                let migrated_payload = serde_json::to_value(&migrated).unwrap();
                let mut current_payload =
                    serde_json::to_value(Snapshot::decode(&encoded).unwrap()).unwrap();
                let home = current_payload["settlement"]["homestead"]
                    .as_object_mut()
                    .unwrap();
                home.remove("family");
                home.remove("first_birth_year");
                current_payload["settlement"]
                    .as_object_mut()
                    .unwrap()
                    .remove("expansion");
                let people = current_payload["settlement"]["people"]
                    .as_object_mut()
                    .unwrap();
                for id in crate::settlers::HOME_TWO_MEMBERS
                    .into_iter()
                    .chain(crate::expansion::IDS.into_iter().flatten())
                    .chain([crate::settlers::HOME_TWO_BORN])
                {
                    people.remove(&id.to_string());
                }
                for person in people.values_mut() {
                    let person = person.as_object_mut().unwrap();
                    person.remove("deeds");
                    person.remove("spouse");
                }
                // Compare like-for-like typed snapshots, including active cargo and person IDs.
                assert!(
                    migrated_payload == current_payload,
                    "legacy migration differs beyond new deeds"
                );
                // Paused version-one saves remain unchanged. After resuming an old
                // occupied house, only the previously missing members join, once.
                let mut legacy_game = app();
                migrated.restore(legacy_game.world_mut());
                assert!(
                    legacy_game
                        .world()
                        .resource::<Settlement>()
                        .homestead
                        .family
                        .is_none()
                );
                legacy_game.world_mut().resource_mut::<Session>().paused = false;
                for _ in 0..10 {
                    legacy_game.update();
                }
                let s = legacy_game.world().resource::<Settlement>();
                assert_eq!(
                    s.people.get(3).unwrap().spouse,
                    Some(crate::settlers::HOME_TWO_PARTNER)
                );
                assert_eq!(
                    s.additional_residents().collect::<Vec<_>>(),
                    crate::settlers::HOME_TWO_MEMBERS
                );
                let mut bad = Snapshot::decode(&encoded).unwrap();
                bad.settlement.homestead.complete = false;
                assert!(bad.encode().is_err());
                captured = true;
                break;
            }
        }
        assert!(captured, "settler never carried actual harvested grain");
    }
    #[test]
    fn migrant_builder_snapshot_keeps_exact_log_and_household_through_a_view_change() {
        use crate::{expansion::Phase, simulation::LogLocation};
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.order_homestead();
            for tree in 0..3 {
                s.request_harvest(tree);
            }
        }
        let mut carried = None;
        for _ in 0..4200 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.ready() == Some(0) && s.stored() >= 2 {
                s.order_homestead();
            }
            if let Some(member) = s.expansion.families.first() {
                if member.phase == Phase::CarryingWood {
                    carried = member.cargo;
                    break;
                }
            }
        }
        let log = carried.expect("a new family physically fetched its wood");
        let before = bytes(&mut game);
        let mut restored = app();
        Snapshot::decode(&before)
            .unwrap()
            .restore(restored.world_mut());
        restored.world_mut().resource_mut::<CameraRig>().toggle();
        for _ in 0..4 {
            restored.update();
        }
        assert_eq!(bytes(&mut restored), before);
        restored.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2500 {
            restored.update();
            if restored.world().resource::<Settlement>().expansion.families[0].phase
                == Phase::Settled
            {
                break;
            }
        }
        let s = restored.world().resource::<Settlement>();
        assert_eq!(s.expansion.families[0].phase, Phase::Settled);
        assert_eq!(
            s.count(LogLocation::ExpansionBuilt(3)),
            crate::homestead::TIMBER_COST
        );
        assert_eq!(s.logs[log], LogLocation::ExpansionBuilt(3));
        assert_eq!(s.count(LogLocation::ExpansionReserved(3)), 0);
        Snapshot::decode(&bytes(&mut restored)).unwrap();
    }
    #[test]
    fn one_calendar_birth_adds_a_real_child_not_a_worker_and_survives_view_and_save_changes() {
        use crate::{
            calendar::YEAR_SECONDS,
            settlers::{self, HOME_TWO_BORN},
            simulation::LogLocation,
        };
        let mut game = app();
        let mut original = Snapshot::capture(game.world_mut());
        let s = &mut original.settlement;
        s.homestead.ordered = true;
        s.homestead.complete = true;
        s.homestead.invited = true;
        s.homestead.arrived = true;
        s.homestead.family = Some(Default::default());
        s.logs[0] = LogLocation::Homestead;
        s.logs[1] = LogLocation::Homestead;
        s.people.register(3);
        s.people.register_home_two(s.calendar.year);
        s.calendar.advance(YEAR_SECONDS - 0.25);
        original.seconds = YEAR_SECONDS - 0.25;
        let mut resident = Worker::for_home(2);
        resident.id = 3;
        original.workers.push(resident);
        let old_encoded = original.encode().unwrap();
        let mut upcoming = Snapshot::decode(&old_encoded).unwrap();
        assert_eq!(upcoming.encode().unwrap(), old_encoded);
        assert!(upcoming.settlement.people.get(HOME_TWO_BORN).is_none());
        let step = |snap: &mut Snapshot, delta: f32| {
            snap.workers[0].advance(delta, &mut snap.settlement);
            snap.seconds += f64::from(delta);
        };
        step(&mut upcoming, 0.125);
        assert!(upcoming.settlement.people.get(HOME_TWO_BORN).is_none());
        let mut restored = Snapshot::decode(&upcoming.encode().unwrap()).unwrap();
        step(&mut restored, 0.125);
        let s = &restored.settlement;
        let child = s.people.get(HOME_TWO_BORN).unwrap();
        assert_eq!(child.birth_year, 2);
        assert_eq!(child.age(s.calendar.year), 0);
        assert_eq!(
            s.people
                .parents_of(HOME_TWO_BORN)
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            [3, 6]
        );
        assert_eq!(
            s.people
                .siblings_of(HOME_TWO_BORN)
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ["Orm", "Liv"]
        );
        assert!(settlers::carried_child(s).is_some());
        assert_eq!(restored.workers.len(), 2);

        let born = restored.encode().unwrap();
        restored.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), born);
        let mut after = Snapshot::decode(&born).unwrap();
        step(&mut after, (2. * YEAR_SECONDS) as f32);
        let s = &after.settlement;
        assert_eq!(s.people.get(HOME_TWO_BORN).unwrap().age(s.calendar.year), 2);
        assert!(settlers::carried_child(s).is_none());
        assert!(crate::world::walkable(
            settlers::pose(s, HOME_TWO_BORN).unwrap().position
        ));
        assert_eq!(
            s.additional_residents()
                .filter(|&id| id == HOME_TWO_BORN)
                .count(),
            1
        );
        assert_eq!(after.workers.len(), 2);
        let later = after.encode().unwrap();
        assert_eq!(Snapshot::decode(&later).unwrap().encode().unwrap(), later);
    }

    #[test]
    fn legacy_snapshot_without_second_household_still_loads() {
        let mut game = app();
        let mut value = serde_json::to_value(Snapshot::capture(game.world_mut())).unwrap();
        value["settlement"]
            .as_object_mut()
            .unwrap()
            .remove("homestead");
        let settlement = value["settlement"].as_object_mut().unwrap();
        settlement.remove("forestry");
        settlement.remove("people");
        let payload = serde_json::to_string(&value).unwrap();
        let file = SaveFile {
            version: 1,
            checksum: checksum(payload.as_bytes()),
            payload,
        };
        let old = Snapshot::decode(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert!(!old.settlement.homestead.ordered);
        assert_eq!(old.settlement.homestead.household.id, 2);
        assert_eq!(old.workers.len(), 1);
        assert!(old.settlement.people.valid_for(1, [1].into_iter()));
        assert!(old.settlement.people.get(2).is_none());
        assert!(old.settlement.people.get(3).is_none());
    }
    #[test]
    fn renewed_round_saves_real_cargo_and_regrowth_without_losing_history() {
        use crate::{
            fishing::FishLocation, livestock::WoolLocation, shipping::VoyagePhase,
            trade::SaltLocation,
        };
        let mut s = Settlement::default();
        s.calendar.advance(crate::calendar::YEAR_SECONDS);
        s.voyage.phase = VoyagePhase::Completed;
        s.flock.wool.fill(WoolLocation::Exported);
        s.barter.salt.fill(SaltLocation::Consumed);
        s.fishery.fish.fill(FishLocation::Eaten(1));
        assert_eq!(s.request_shipment(), Ok(true));
        let mut worker = Worker::default();
        for _ in 0..1000 {
            worker.advance(0.25, &mut s);
            if worker.carrying_wool.is_some() {
                break;
            }
        }
        assert!(worker.carrying_wool.is_some());
        let snapshot = Snapshot {
            settlement: s,
            workers: vec![worker],
            seconds: 300.0,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let encoded = snapshot.encode().unwrap();
        let restored = Snapshot::decode(&encoded).unwrap();
        assert_eq!(encoded, restored.encode().unwrap());
        assert_eq!(restored.settlement.shore_cycles.retired_rounds, 1);
        assert!(
            restored
                .settlement
                .flock
                .regrowth_remaining
                .iter()
                .any(|&v| v > 0.0)
        );
        let mut bad = Snapshot::decode(&encoded).unwrap();
        bad.settlement.flock.regrowth_remaining[0] = -1.0;
        assert!(bad.encode().is_err());
        bad.settlement.flock.regrowth_remaining[0] = 0.0;
        bad.settlement.shore_cycles.last_started_year = u64::MAX;
        assert!(bad.encode().is_err());
    }
    #[test]
    fn old_five_home_save_builds_named_workshops_and_preserves_cargo_across_views() {
        five_home_workshops_fixture();
    }
    fn five_home_workshops_fixture() -> Vec<u8> {
        use crate::{
            expansion::{Phase, Skill, workshops::Trade},
            simulation::LogLocation as L,
        };
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.expansion.set_new_game_skill_seed(362);
            s.order_homestead();
            for tree in 0..3 {
                s.request_harvest(tree);
            }
            s.toggle_woodland();
        }
        let mut ready = false;
        for _ in 0..22000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.ready().is_some() && s.stored() >= 2 {
                s.order_homestead();
            }
            if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
            if s.expansion.families.len() == 3
                && s.expansion.families[2].phase == Phase::Settled
                && s.stored() >= 4
            {
                s.stop_woodland();
                ready = true;
                break;
            }
        }
        assert!(
            ready,
            "all five actual households and spare workshop timber"
        );
        let before = bytes(&mut game);
        let old = Snapshot::decode(&before).unwrap();
        assert!(
            serde_json::to_value(&old.settlement.expansion)
                .unwrap()
                .get("workshops")
                .is_none()
        );
        assert_eq!(old.settlement.expansion.skill_of(9), Some(Skill::Brewing));
        assert_eq!(
            old.settlement.expansion.skill_of(17),
            Some(Skill::Boatbuilding)
        );
        if let Ok(path) = std::env::var("WORKSHOP_FIXTURE_DIR") {
            std::fs::write(std::path::Path::new(&path).join("older-five.json"), &before).unwrap();
        }
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), before);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert!(s.expansion.order_workshop(9, Trade::Brewery));
            assert!(s.expansion.order_workshop(17, Trade::Boat));
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        for _ in 0..10000 {
            game.update();
            let world = game.world();
            let s = world.resource::<Settlement>();
            if crate::expansion::carries_log(&s.expansion, 17) {
                carried = Some(bytes(&mut game));
                break;
            }
        }
        let carried = carried.expect("Botulf carries real workshop timber");
        let r = Snapshot::decode(&carried).unwrap();
        r.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), carried);
        if let Ok(path) = std::env::var("WORKSHOP_FIXTURE_DIR") {
            std::fs::write(std::path::Path::new(&path).join("carrying.json"), &carried).unwrap();
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.workshop_status(17) == Some("Boat complete on its trestles")
                && s.expansion.workshop_status(9)
                    == Some("Brew house ready; waiting for surplus home grain")
            {
                break;
            }
        }
        let result = Snapshot::decode(&bytes(&mut game)).unwrap();
        assert_eq!(result.settlement.count(L::WorkshopBuilt(17)), 2);
        assert_eq!(result.settlement.count(L::WorkshopBuilt(9)), 2);
        assert_eq!(
            result.settlement.expansion.workshop_status(17),
            Some("Boat complete on its trestles")
        );
        assert_eq!(
            result.settlement.expansion.workshop_status(9),
            Some("Brew house ready; waiting for surplus home grain")
        );
        if let Ok(path) = std::env::var("WORKSHOP_FIXTURE_DIR") {
            std::fs::write(
                std::path::Path::new(&path).join("completed.json"),
                result.encode().unwrap(),
            )
            .unwrap();
        }
        result.encode().unwrap()
    }

    fn first_ale_fixture() -> Vec<u8> {
        let data = five_home_workshops_fixture();
        let mut game = smithy_app();
        Snapshot::decode(&data).unwrap().restore(game.world_mut());
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..25000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.families[0]
                .field
                .as_ref()
                .is_some_and(|f| f.farm.phase == crate::farming::CropPhase::Ripe)
            {
                s.expansion.order_own_harvest(9);
            }
            if s.expansion.ale_stock(9) == Some((1, false)) && !s.expansion.specialist_active(9) {
                s.household_routine = false;
                drop(s);
                return bytes(&mut game);
            }
        }
        panic!("no actual first ale");
    }

    #[test]
    fn old_brewer_repeats_real_surplus_batches_and_preserves_old_keg() {
        full_ale_fixture();
    }
    fn full_ale_fixture() -> Vec<u8> {
        use crate::{
            expansion::workshops::ALE_CAPACITY,
            farming::{GrainLocation as G, SeedLocation},
            inspection::activate_resident_chore as click,
            people::DeedKind,
        };
        let old = std::env::var("REPEAT_BREW_OLD")
            .map_or_else(|_| first_ale_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        assert_eq!(before.expansion.ale_stock(9), Some((1, false)));
        let workshop = |s: &Settlement| {
            serde_json::to_value(&s.expansion).unwrap()["workshops"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["id"] == 9)
                .unwrap()
                .clone()
        };
        let first = workshop(&before)["grain"].clone();
        let boat = serde_json::to_value(&before.expansion).unwrap()["workshops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["id"] == 17)
            .unwrap()
            .clone();
        assert!(!click(&mut game, 11, "Brew repeat / pause"));
        assert!(!click(&mut game, 17, "Brew repeat / pause"));
        assert!(click(&mut game, 9, "Brew repeat / pause"));
        let queued = bytes(&mut game);
        assert_eq!(
            game.world().resource::<Settlement>().expansion.ale_stock(9),
            Some((1, true))
        );
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carrying = None;
        for _ in 0..20000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            let j = workshop(s);
            if j["leg"] == "CarryGrain" {
                assert_eq!(j["grain"], first);
                let source = &j["repeat_grain"];
                assert_ne!(*source, first);
                let f = &s.expansion.families[0].field.as_ref().unwrap().farm;
                assert_eq!(f.grain[source[0].as_u64().unwrap() as usize], G::Brewing(9));
                assert_eq!(f.seeds, SeedLocation::Stored);
                // At the instant of physical pickup real food remains.
                assert!(f.count(G::Home(3)) >= 1);
                carrying = Some(bytes(&mut game));
                break;
            }
        }
        let carrying = carrying.expect("second actual grain sack in transit");
        Snapshot::decode(&carrying)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), carrying);
        // Switching to another task pauses repeats, but cannot drop the sack.
        assert!(click(&mut game, 9, "Bring firewood"));
        let paused = bytes(&mut game);
        let s = game.world().resource::<Settlement>();
        assert_eq!(s.expansion.ale_stock(9), Some((1, false)));
        assert_eq!(
            workshop(s)["repeat_grain"],
            workshop(&Snapshot::decode(&carrying).unwrap().settlement)["repeat_grain"]
        );
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..3000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if s.expansion.ale_stock(9) == Some((2, false)) && !s.expansion.specialist_active(9) {
                break;
            }
        }
        let second = bytes(&mut game);
        let s = Snapshot::decode(&second).unwrap().settlement;
        assert_eq!(s.expansion.ale_stock(9), Some((2, false)));
        assert_eq!(workshop(&s)["grain"], first);
        let extra = workshop(&s)["extra_ale"][0].clone();
        assert_eq!(
            extra,
            workshop(&Snapshot::decode(&carrying).unwrap().settlement)["repeat_grain"]
        );
        // Let ordinary household work run without accidentally starting a third batch.
        for _ in 0..700 {
            game.update();
        }
        assert_eq!(
            game.world().resource::<Settlement>().expansion.ale_stock(9),
            Some((2, false))
        );
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(click(&mut game, 9, "Brew repeat / pause"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..25000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if s.expansion.ale_stock(9) == Some((ALE_CAPACITY, false))
                && !s.expansion.specialist_active(9)
            {
                break;
            }
        }
        let full = bytes(&mut game);
        let s = Snapshot::decode(&full).unwrap().settlement;
        assert_eq!(s.expansion.ale_stock(9), Some((ALE_CAPACITY, false)));
        let j = workshop(&s);
        assert_eq!(j["grain"], first);
        assert_eq!(j["extra_ale"][0], extra);
        assert_ne!(j["extra_ale"][1], extra);
        assert_ne!(j["extra_ale"][1], first);
        assert!(
            j["extra_ale"]
                .as_array()
                .unwrap()
                .iter()
                .any(|g| g[1].as_u64() > first[1].as_u64())
        );
        assert_eq!(
            s.people
                .get(9)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BrewedAle)
                .count(),
            ALE_CAPACITY
        );
        assert_eq!(
            serde_json::to_value(&s.expansion).unwrap()["workshops"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["id"] == 17)
                .unwrap(),
            &boat
        );
        for (i, l) in before.logs.iter().enumerate() {
            if matches!(l, crate::simulation::LogLocation::WorkshopBuilt(_)) {
                assert_eq!(s.logs[i], *l);
            }
        }
        for saved in [&queued, &carrying, &paused, &second, &full] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        assert!(!click(&mut game, 9, "Brew repeat / pause"));
        let mut bad = serde_json::to_value(&s).unwrap();
        let j = bad["expansion"]["workshops"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|j| j["id"] == 9)
            .unwrap();
        j["extra_ale"][1] = first;
        let invalid: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!invalid.expansion.valid_workshops(&invalid));
        if let Ok(folder) = std::env::var("REPEAT_BREW_FIXTURES") {
            for (file, payload) in [
                ("old", old),
                ("queued", queued),
                ("carrying", carrying),
                ("paused", paused),
                ("second", second),
                ("full", full.clone()),
            ] {
                std::fs::write(format!("{folder}/{file}.json"), payload).unwrap();
            }
        }
        full
    }

    #[test]
    fn old_active_brew_completes_before_new_ale_delivery() {
        use crate::inspection::activate_resident_chore as click;
        let mut game = smithy_app();
        if let Ok(path) = std::env::var("ALE_ACTIVE_OLD") {
            let old = std::fs::read(path).unwrap();
            Snapshot::decode(&old).unwrap().restore(game.world_mut());
            assert_eq!(bytes(&mut game), old);
        } else {
            Snapshot::decode(&first_ale_fixture())
                .unwrap()
                .restore(game.world_mut());
            assert!(click(&mut game, 9, "Brew repeat / pause"));
            game.world_mut()
                .resource_mut::<Settlement>()
                .household_routine = true;
            game.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..20000 {
                game.update();
                let s = game.world().resource::<Settlement>();
                if s.expansion.workshop_status(9) == Some("Carrying grain to the brew house") {
                    break;
                }
            }
            game.world_mut().resource_mut::<Session>().paused = true;
        }
        let old = bytes(&mut game);
        let source = |s: &Settlement| {
            serde_json::to_value(&s.expansion).unwrap()["workshops"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["id"] == 9)
                .unwrap()
                .clone()
        };
        let prior = source(&Snapshot::decode(&old).unwrap().settlement);
        assert_eq!(prior["leg"], "CarryGrain");
        assert!(click(&mut game, 9, "Deliver ale / pause"));
        let s = game.world().resource::<Settlement>();
        assert_eq!(source(s)["repeat_grain"], prior["repeat_grain"]);
        assert_eq!(s.expansion.household_ale(3), (0, 0));
        assert!(s.expansion.specialist_active(9));
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        for _ in 0..3000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if s.expansion.ale_carrying(9) {
                assert_eq!(source(s)["extra_ale"][0], prior["repeat_grain"]);
                assert_eq!(s.expansion.ale_stock(9).unwrap().0, 1);
                carried = Some(bytes(&mut game));
                break;
            }
        }
        let carried = carried.expect("same brewer finishes grain first then collects real keg");
        Snapshot::decode(&carried)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), carried);
    }

    #[test]
    fn old_full_ale_store_delivers_and_reuses_real_keg_after_household_occasion() {
        use crate::{
            expansion::workshops::ALE_CAPACITY, inspection::activate_resident_chore as click,
            people::DeedKind,
        };
        let old = std::env::var("ALE_USE_OLD")
            .map_or_else(|_| full_ale_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let original = Snapshot::decode(&old).unwrap().settlement;
        assert_eq!(original.expansion.ale_stock(9), Some((3, false)));
        let workshop = |s: &Settlement| {
            serde_json::to_value(&s.expansion).unwrap()["workshops"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["id"] == 9)
                .unwrap()
                .clone()
        };
        let initial = workshop(&original);
        assert_eq!(initial["extra_ale"].as_array().unwrap().len(), 2);
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(!click(&mut game, 11, "Deliver ale / pause"));
        assert!(!click(&mut game, 17, "Deliver ale / pause"));
        assert!(click(&mut game, 9, "Deliver ale / pause"));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        for _ in 0..3000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if s.expansion.ale_carrying(9) {
                assert_eq!(s.expansion.ale_stock(9).unwrap().0, 2);
                assert_eq!(s.expansion.household_ale(3), (0, 0));
                assert_eq!(workshop(s)["grain"], initial["grain"]);
                assert_eq!(workshop(s)["extra_ale"], initial["extra_ale"]);
                carried = Some(bytes(&mut game));
                break;
            }
        }
        let carried = carried.expect("actual existing keg carried from brew house");
        Snapshot::decode(&carried)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), carried);
        assert!(click(&mut game, 9, "Deliver ale / pause"));
        let paused = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut delivered = None;
        for _ in 0..2500 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if delivered.is_none() && s.expansion.household_ale(3) == (1, 0) {
                assert_eq!(s.expansion.ale_stock(9).unwrap().0, 2);
                assert_eq!(workshop(s)["ale_delivered"], 1);
                delivered = Some(bytes(&mut game));
            }
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .household_ale(3)
                == (0, 1)
            {
                break;
            }
        }
        let delivered = delivered.expect("physically delivered to pantry");
        let used = bytes(&mut game);
        let s = Snapshot::decode(&used).unwrap().settlement;
        assert_eq!(s.expansion.household_ale(3), (0, 1));
        assert_eq!(workshop(&s)["ale_used"], 1);
        assert_eq!(workshop(&s)["ale_delivered"], 1);
        assert_eq!(s.expansion.ale_stock(9), Some((2, false)));
        assert_eq!(
            s.people
                .get(9)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BroughtAleHome)
                .count(),
            1
        );
        assert_eq!(s.expansion.household_ale(4), (0, 0));
        for saved in [&queued, &carried, &paused, &delivered, &used] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        assert!(click(&mut game, 9, "Brew repeat / pause"));
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut refilling = None;
        for _ in 0..25000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if refilling.is_none() && workshop(s)["leg"] == "CarryGrain" {
                assert_eq!(s.expansion.ale_stock(9).unwrap().0, 2);
                refilling = Some(bytes(&mut game));
            }
            if game.world().resource::<Settlement>().expansion.ale_stock(9)
                == Some((ALE_CAPACITY, false))
                && !game
                    .world()
                    .resource::<Settlement>()
                    .expansion
                    .specialist_active(9)
            {
                break;
            }
        }
        let refilling = refilling.expect("a new real grain source for reused vessel");
        let refilled = bytes(&mut game);
        let s = Snapshot::decode(&refilled).unwrap().settlement;
        let j = workshop(&s);
        assert_eq!(s.expansion.ale_stock(9), Some((3, false)));
        assert_eq!(s.expansion.household_ale(3), (0, 1));
        assert_eq!(j["grain"], initial["grain"]);
        assert_eq!(
            &j["extra_ale"].as_array().unwrap()[..2],
            initial["extra_ale"].as_array().unwrap()
        );
        assert!(j["extra_ale"][2][1].as_u64() > initial["extra_ale"][1][1].as_u64());
        assert_eq!(
            s.people
                .get(9)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BrewedAle)
                .count(),
            4
        );
        for (i, l) in original.logs.iter().enumerate() {
            if matches!(l, crate::simulation::LogLocation::WorkshopBuilt(_)) {
                assert_eq!(s.logs[i], *l);
            }
        }
        for saved in [&refilling, &refilled] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        let mut bad = serde_json::to_value(&s).unwrap();
        let j = bad["expansion"]["workshops"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|j| j["id"] == 9)
            .unwrap();
        j["ale_used"] = serde_json::json!(2);
        let invalid: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!invalid.expansion.valid_workshops(&invalid));
        // Explicit renewal can be enabled even at capacity when delivery is on.
        assert!(click(&mut game, 9, "Deliver ale / pause"));
        assert!(click(&mut game, 9, "Brew repeat / pause"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..25000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_workshops(s));
            if s.expansion.household_ale(3).1 >= 2
                && workshop(s)["extra_ale"].as_array().unwrap().len() >= 4
            {
                break;
            }
        }
        let ongoing = bytes(&mut game);
        let s = Snapshot::decode(&ongoing).unwrap().settlement;
        assert!(s.expansion.household_ale(3).1 >= 2);
        assert!(workshop(&s)["extra_ale"].as_array().unwrap().len() >= 4);
        if let Ok(folder) = std::env::var("ALE_USE_FIXTURES") {
            for (file, payload) in [
                ("old", old),
                ("queued", queued),
                ("carried", carried),
                ("paused", paused),
                ("delivered", delivered),
                ("used", used),
                ("refilling", refilling),
                ("refilled", refilled),
                ("ongoing", ongoing),
            ] {
                std::fs::write(format!("{folder}/{file}.json"), payload).unwrap();
            }
        }
    }

    #[test]
    fn old_spent_salt_round_unlocks_one_shared_smithy_and_delivers_one_tool_batch() {
        smithy_round(
            9,
            10,
            "SMITHY_PREV_DIR",
            "SMITHY_FIXTURE_DIR",
            "building.json",
            "spent.json",
        );
    }

    #[test]
    fn original_founder_builds_and_helper_works_shared_smithy() {
        smithy_round(
            1,
            2,
            "FOUNDING_SMITHY_OLD",
            "FOUNDING_SMITHY_FIXTURES",
            "under.json",
            "old.json",
        );
    }

    #[test]
    fn second_householder_builds_and_founder_works_shared_smithy() {
        smithy_round(
            3,
            1,
            "FOUNDING_SMITHY_OLD",
            "SECOND_SMITHY_FIXTURES",
            "under.json",
            "old.json",
        );
    }

    fn smithy_round(
        builder: u32,
        smith: u32,
        input_env: &str,
        output_env: &str,
        under_file: &str,
        old_file: &str,
    ) -> (Vec<u8>, Vec<u8>) {
        use crate::{
            expansion::{Phase, Skill},
            inspection::activate_resident_chore,
            livestock::WoolLocation as W,
            people::DeedKind,
            simulation::LogLocation as L,
            trade::SaltLocation as S,
        };
        let mut game = smithy_app();
        let (building, original) = if let Ok(path) = std::env::var(input_env) {
            let folder = std::path::Path::new(&path);
            (
                std::fs::read(folder.join(under_file)).unwrap(),
                std::fs::read(folder.join(old_file)).unwrap(),
            )
        } else {
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.expansion.set_new_game_skill_seed(5);
                s.household_routine = false;
                s.order_homestead();
                s.request_helper();
                s.flock.request_shear();
                s.barter.request();
                s.fishery.request_fishing();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
                s.toggle_woodland();
            }
            let mut building = None;
            let mut ready = false;
            for _ in 0..30000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.expansion.ready() == Some(0) && s.stored() >= 2 {
                    s.order_homestead();
                }
                if s.stored() < 8 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                    s.toggle_woodland();
                }
                if building.is_none()
                    && s.expansion
                        .families
                        .first()
                        .is_some_and(|f| f.phase == Phase::Assembling)
                {
                    drop(s);
                    building = Some(bytes(&mut game));
                    s = game.world_mut().resource_mut::<Settlement>();
                }
                if s.expansion
                    .families
                    .first()
                    .is_some_and(|f| f.phase == Phase::Settled)
                    && s.flock.count(W::Trader) == 4
                    && s.barter.count(S::Stored) == 2
                    && s.stored() >= 7
                    && s.fishery.count(crate::fishing::FishLocation::RawStored) == 4
                {
                    s.stop_woodland();
                    ready = true;
                    break;
                }
            }
            assert!(ready);
            (building.unwrap(), bytes(&mut game))
        };
        let under = Snapshot::decode(&building).unwrap();
        assert_eq!(
            under.settlement.expansion.families[0].phase,
            Phase::Assembling
        );
        under.restore(game.world_mut());
        assert!(!activate_resident_chore(
            &mut game,
            builder,
            "Build shared smithy"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            smith,
            "Build shared smithy"
        ));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..1000 {
            game.update();
            if game.world().resource::<Settlement>().expansion.families[0].phase == Phase::Settled {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(
            &mut game,
            builder,
            "Build shared smithy"
        ));
        // Now restore the fully spent older market; no preexisting smith and
        // no hidden new salt offer or free metal stock.
        let old = Snapshot::decode(&original).unwrap();
        assert_eq!(old.settlement.flock.count(W::Trader), 4);
        assert_eq!(old.settlement.barter.count(S::Stored), 2);
        assert!(!old.settlement.barter.salt.contains(&S::Offered));
        let wool = old.settlement.flock.wool;
        let salt = old.settlement.barter.salt;
        let fish = old.settlement.fishery.fish;
        assert_ne!(
            old.settlement.expansion.skill_of(9),
            Some(Skill::Blacksmithing)
        );
        assert_ne!(
            old.settlement.expansion.skill_of(10),
            Some(Skill::Blacksmithing)
        );
        assert!(
            serde_json::to_value(&old.settlement.expansion)
                .unwrap()
                .get("smithy")
                .is_none()
        );
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), original);
        // Order the founder while an actual timber trip is already underway.
        // He must finish that same cargo before the forge can claim him.
        let prior_cargo = if builder == 1 {
            assert!(
                game.world_mut()
                    .resource_mut::<Settlement>()
                    .toggle_woodland()
            );
            game.world_mut().resource_mut::<Session>().paused = false;
            let mut cargo = None;
            for _ in 0..4000 {
                game.update();
                cargo = Snapshot::capture(game.world_mut())
                    .workers
                    .iter()
                    .find(|w| w.id == builder)
                    .and_then(|w| w.carrying);
                if cargo.is_some() {
                    break;
                }
            }
            assert!(cargo.is_some(), "expected an underway timber trip");
            game.world_mut()
                .resource_mut::<Settlement>()
                .stop_woodland();
            game.world_mut().resource_mut::<Session>().paused = true;
            cargo
        } else {
            None
        };
        assert!(!activate_resident_chore(
            &mut game,
            11,
            "Build shared smithy"
        ));
        assert!(activate_resident_chore(
            &mut game,
            builder,
            "Build shared smithy"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            smith,
            "Build shared smithy"
        ));
        let queued = bytes(&mut game);
        if builder <= 3 {
            let snap = Snapshot::decode(&queued).unwrap();
            assert!(snap.workers.iter().any(|w| w.id == builder));
            assert!(!snap.settlement.expansion.smithy_active(builder));
            if let Some(log) = prior_cargo {
                assert_eq!(
                    snap.workers
                        .iter()
                        .find(|w| w.id == builder)
                        .unwrap()
                        .carrying,
                    Some(log)
                );
                assert_eq!(snap.settlement.logs[log], L::Carried);
            }
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carrying = None;
        let mut done = false;
        for _ in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(
                s.expansion.valid_smithy(s),
                "{:?}",
                serde_json::to_value(&s.expansion).unwrap()["smithy"]
            );
            let j = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
            if carrying.is_none() && j["leg"] == "CarryTimber" {
                let log = j["timber_cargo"].as_u64().unwrap() as usize;
                assert_eq!(s.logs[log], L::Carried);
                let payload = bytes(&mut game);
                if builder <= 3 {
                    let snap = Snapshot::decode(&payload).unwrap();
                    let w = snap.workers.iter().find(|w| w.id == builder).unwrap();
                    assert!(w.smithy_available());
                    if let Some(previous) = prior_cargo {
                        // The previous log is no longer in the worker's old job;
                        // its real ID is still represented in the material ledger.
                        assert_ne!(snap.settlement.logs[previous], L::InTree);
                    }
                    assert_eq!(
                        w.position,
                        snap.settlement
                            .expansion
                            .smithy_pose(builder)
                            .unwrap()
                            .position
                    );
                    assert!(snap.settlement.expansion.smithy_carries_log(builder));
                    let mut corrupt = Snapshot::decode(&payload).unwrap();
                    corrupt
                        .workers
                        .iter_mut()
                        .find(|w| w.id == builder)
                        .unwrap()
                        .position
                        .x += 1.;
                    assert!(corrupt.validate().is_err());
                }
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                carrying = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            if j["leg"] == "Idle" {
                done = true;
                break;
            }
        }
        assert!(
            done && carrying.is_some(),
            "builder {builder}, last: {:?}",
            serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap()["smithy"]
        );
        let built = bytes(&mut game);
        let snap = Snapshot::decode(&built).unwrap();
        let s = &snap.settlement;
        assert_eq!(s.count(L::WorkshopBuilt(1 << 24)), 2);
        assert_eq!(s.count(L::MetalTrade), 0);
        assert_eq!(
            s.people
                .get(builder)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BuiltSmithy)
                .count(),
            1
        );
        assert_eq!(
            (s.flock.wool, s.barter.salt, s.fishery.fish),
            (wool, salt, fish)
        );
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(!activate_resident_chore(
            &mut game,
            11,
            "Work shared smithy"
        ));
        // A different adult, without Iron smithing, operates the same building.
        assert!(activate_resident_chore(
            &mut game,
            smith,
            "Work shared smithy"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            builder,
            "Work shared smithy"
        ));
        let ordered = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut metal = None;
        let mut tools = None;
        let mut payment = None;
        let mut completed = false;
        for _ in 0..20000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_smithy(s));
            assert_eq!(
                (s.flock.wool, s.barter.salt, s.fishery.fish),
                (wool, salt, fish)
            );
            let j = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
            if metal.is_none() && j["goods"] == "MetalCarried" {
                let log = j["payment"].as_u64().unwrap() as usize;
                assert_eq!(s.logs[log], L::MetalTrade);
                payment = Some(log);
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                metal = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            if tools.is_none() && j["goods"] == "ToolsCarried" {
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                tools = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            if j["leg"] == "Done" {
                completed = true;
                break;
            }
        }
        let final_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&final_bytes).unwrap();
        let s = &snap.settlement;
        assert!(
            completed && metal.is_some() && tools.is_some(),
            "smith {smith}, last: {:?}",
            serde_json::to_value(&snap.settlement.expansion).unwrap()["smithy"]
        );
        assert_eq!(s.logs[payment.unwrap()], L::MetalTrade);
        assert_eq!(s.count(L::MetalTrade), 1);
        assert_eq!(s.count(L::WorkshopBuilt(1 << 24)), 2);
        assert_eq!(
            s.people
                .get(smith)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredTools)
                .count(),
            1
        );
        assert_eq!(
            s.people
                .get(builder)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredTools)
                .count(),
            0
        );
        assert_eq!(
            (s.flock.wool, s.barter.salt, s.fishery.fish),
            (wool, salt, fish)
        );
        assert!(s.expansion.can_work_smithy(builder));
        let mut corrupt = serde_json::to_value(s).unwrap();
        corrupt["expansion"]["smithy"]["payment"] = serde_json::Value::Null;
        let invalid: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(!invalid.expansion.valid_smithy(&invalid));
        if let Ok(path) = std::env::var(output_env) {
            for (file, payload) in [
                ("under.json", building),
                ("old.json", original),
                ("queued.json", queued),
                ("carrying.json", carrying.unwrap()),
                ("built.json", built),
                ("ordered.json", ordered),
                ("metal.json", metal.unwrap()),
                ("tools.json", tools.clone().unwrap()),
                ("final.json", final_bytes.clone()),
            ] {
                std::fs::write(std::path::Path::new(&path).join(file), payload).unwrap();
            }
        }
        (final_bytes, tools.unwrap())
    }

    fn smithy_app() -> App {
        let mut game = App::new();
        game.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .insert_resource(Time::<Fixed>::from_seconds(0.1))
            .init_resource::<Daylight>()
            .init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((
                SimulationPlugin,
                crate::orders::OrdersPlugin,
                crate::inspection::InspectionPlugin,
            ));
        game.world_mut().spawn((Window::default(), PrimaryWindow));
        game.update();
        game
    }

    #[test]
    fn old_smithy_batch_is_retained_and_repeat_fills_the_real_tool_store() {
        repeat_smithy_full_fixture();
    }
    fn repeat_smithy_full_fixture() -> Vec<u8> {
        use crate::{
            inspection::activate_resident_chore, people::DeedKind, simulation::LogLocation as L,
        };
        let (old, mid) = if let Ok(path) = std::env::var("REPEAT_SMITHY_OLD") {
            let folder = std::path::Path::new(&path);
            (
                std::fs::read(folder.join("final.json")).unwrap(),
                std::fs::read(folder.join("tools.json")).unwrap(),
            )
        } else {
            smithy_round(
                1,
                2,
                "FOUNDING_SMITHY_OLD",
                "UNUSED_REPEAT_FIXTURES",
                "under.json",
                "old.json",
            )
        };
        let mut game = smithy_app();
        let snapshot = Snapshot::decode(&old).unwrap();
        let old_s = &snapshot.settlement;
        let old_wool = old_s.flock.wool;
        let old_salt = old_s.barter.salt;
        let old_fish = old_s.fishery.fish;
        let old_job = serde_json::to_value(&old_s.expansion).unwrap()["smithy"].clone();
        let first = old_job["payment"].as_u64().unwrap() as usize;
        assert_eq!(old_job["goods"], "ToolsStored");
        assert_eq!(old_s.logs[first], L::MetalTrade);
        assert!(old_job.get("stored_payments").is_none());

        // Restore a real pre-upgrade mid-transport save without duplicating
        // the first batch. No new fields are serialized until they're used.
        Snapshot::decode(&mid).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), mid);
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if serde_json::to_value(&s.expansion).unwrap()["smithy"]["leg"] == "Done" {
                break;
            }
        }
        let resumed = Snapshot::decode(&bytes(&mut game)).unwrap();
        assert_eq!(resumed.settlement.count(L::MetalTrade), 1);
        assert_eq!(
            serde_json::to_value(&resumed.settlement.expansion).unwrap()["smithy"]["goods"],
            "ToolsStored"
        );
        snapshot.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), old);

        // A queue can be paused before the next payment, leaving the old tray
        // visible. Then give another worker the standing order.
        assert!(!activate_resident_chore(
            &mut game,
            11,
            "Smithy repeat / pause"
        ));
        assert!(activate_resident_chore(
            &mut game,
            10,
            "Smithy repeat / pause"
        ));
        assert!(activate_resident_chore(
            &mut game,
            10,
            "Smithy repeat / pause"
        ));
        let cancelled = Snapshot::decode(&bytes(&mut game)).unwrap();
        assert_eq!(cancelled.settlement.count(L::MetalTrade), 1);
        let j = serde_json::to_value(&cancelled.settlement.expansion).unwrap()["smithy"].clone();
        assert_eq!(j["leg"], "Idle");
        assert_eq!(j["stored_payments"], serde_json::json!([first]));
        assert_eq!(j["payment"], serde_json::Value::Null);
        assert!(activate_resident_chore(
            &mut game,
            10,
            "Smithy repeat / pause"
        ));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2000 {
            game.update();
            if serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap()["smithy"]
                ["leg"]
                == "FetchPayment"
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert_eq!(
            serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap()["smithy"]
                ["leg"],
            "FetchPayment"
        );
        assert!(activate_resident_chore(
            &mut game,
            10,
            "Smithy repeat / pause"
        ));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2000 {
            game.update();
            if serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap()["smithy"]
                ["leg"]
                == "Idle"
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert_eq!(
            game.world().resource::<Settlement>().count(L::MetalTrade),
            1
        );
        assert!(activate_resident_chore(
            &mut game,
            3,
            "Smithy repeat / pause"
        ));
        assert!(!activate_resident_chore(&mut game, 9, "Work shared smithy"));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut second_carry = None;
        let mut second_payment = None;
        let mut full = false;
        for _ in 0..20000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_smithy(s));
            assert_eq!(s.logs[first], L::MetalTrade);
            assert_eq!(
                (s.flock.wool, s.barter.salt, s.fishery.fish),
                (old_wool, old_salt, old_fish)
            );
            let paid_count = s.count(L::MetalTrade);
            let j = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
            if second_carry.is_none() && j["goods"] == "ToolsCarried" {
                assert_eq!(s.count(L::MetalTrade), 2);
                let paid = j["payment"].as_u64().unwrap() as usize;
                assert_ne!(paid, first);
                assert_eq!(s.logs[paid], L::MetalTrade);
                second_payment = Some(paid);
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                second_carry = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            if j["leg"] == "Done" && paid_count == 3 {
                full = true;
                break;
            }
        }
        assert!(full && second_carry.is_some());
        let full_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&full_bytes).unwrap();
        let s = &snap.settlement;
        let j = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
        assert_eq!(
            j["stored_payments"],
            serde_json::json!([first, second_payment.unwrap()])
        );
        let third = j["payment"].as_u64().unwrap() as usize;
        assert_ne!(third, first);
        assert_ne!(third, second_payment.unwrap());
        assert_eq!(s.logs[third], L::MetalTrade);
        assert_eq!(s.count(L::WorkshopBuilt(1 << 24)), 2);
        assert_eq!(
            s.expansion.smithy_inventory(3).as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        assert_eq!(
            s.people
                .get(2)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredTools)
                .count(),
            1
        );
        assert_eq!(
            s.people
                .get(3)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredTools)
                .count(),
            2
        );
        assert!(!s.expansion.can_work_smithy(9));
        assert!(!s.expansion.can_repeat_smithy(3));
        let mut invalid = serde_json::to_value(s).unwrap();
        invalid["expansion"]["smithy"]["stored_payments"] = serde_json::json!([first, first]);
        let corrupt: Settlement = serde_json::from_value(invalid).unwrap();
        assert!(!corrupt.expansion.valid_smithy(&corrupt));
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(!activate_resident_chore(&mut game, 3, "Work shared smithy"));
        assert!(!activate_resident_chore(
            &mut game,
            3,
            "Smithy repeat / pause"
        ));

        // Rewind to that exact second cargo and switch the worker to a
        // different chore. Only the already paid second tray is delivered,
        // then a selected migrant can make the final tray on a one-off order.
        let carrying = second_carry.unwrap();
        Snapshot::decode(&carrying)
            .unwrap()
            .restore(game.world_mut());
        assert!(activate_resident_chore(&mut game, 3, "Bring firewood"));
        let stopped = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..4000 {
            game.update();
            if serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap()["smithy"]
                ["leg"]
                == "Done"
            {
                break;
            }
        }
        let paused = bytes(&mut game);
        let snap = Snapshot::decode(&paused).unwrap();
        assert_eq!(snap.settlement.count(L::MetalTrade), 2);
        assert_eq!(
            snap.settlement.expansion.smithy_inventory(3).as_deref(),
            Some("Tools: 2/3 trays stored")
        );
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(&mut game, 10, "Work shared smithy"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..4000 {
            game.update();
            if serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap()["smithy"]
                ["leg"]
                == "Done"
            {
                break;
            }
        }
        let final_bytes = bytes(&mut game);
        let final_s = Snapshot::decode(&final_bytes).unwrap();
        assert_eq!(final_s.settlement.count(L::MetalTrade), 3);
        assert_eq!(
            final_s.settlement.expansion.smithy_inventory(10).as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        assert_eq!(
            final_s
                .settlement
                .people
                .get(10)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredTools)
                .count(),
            1
        );
        if let Ok(path) = std::env::var("REPEAT_SMITHY_FIXTURES") {
            for (file, payload) in [
                ("old.json", old),
                ("mid.json", mid),
                ("queued.json", queued),
                ("carrying.json", carrying),
                ("full.json", full_bytes.clone()),
                ("stopped.json", stopped),
                ("paused.json", paused),
                ("final.json", final_bytes),
            ] {
                std::fs::write(std::path::Path::new(&path).join(file), payload).unwrap();
            }
        }
        full_bytes
    }

    // Generate a genuine prior-version seven-household village with a full
    // old tool store and one already issued kit. No fabricated inventory.
    fn seven_home_smithy_fixture() -> Vec<u8> {
        use crate::{
            expansion::Phase, inspection::activate_resident_chore, simulation::LogLocation as L,
        };
        let mut game = smithy_app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.expansion.set_new_game_skill_seed(362);
            s.household_routine = false;
            s.order_homestead();
            for tree in 0..3 {
                s.request_harvest(tree);
            }
            s.toggle_woodland();
        }
        let mut ready = false;
        for _ in 0..42000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.ready().is_some_and(|slot| slot < 5) && s.stored() >= 2 {
                s.order_homestead();
            }
            if s.stored() < 15 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
            if s.expansion
                .families
                .iter()
                .filter(|f| f.phase == Phase::Settled)
                .count()
                == 5
                && s.stored() >= 15
            {
                s.stop_woodland();
                ready = true;
                break;
            }
        }
        assert!(ready, "seven genuine completed houses and surplus");
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(&mut game, 9, "Build shared smithy"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..15000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.can_work_smithy(9) {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(
            &mut game,
            9,
            "Smithy repeat / pause"
        ));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..24000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.smithy_inventory(9).as_deref() == Some("Tools: 3/3 trays stored")
                && !s.expansion.smithy_active(9)
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(&mut game, 10, "Collect tools"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..10000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.has_toolkit(10) && !s.expansion.smithy_active(10) {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(&mut game, 9, "Work shared smithy"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..10000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.smithy_inventory(9).as_deref() == Some("Tools: 3/3 trays stored")
                && !s.expansion.smithy_active(9)
            {
                break;
            }
        }
        let s = game.world().resource::<Settlement>();
        assert_eq!(
            s.expansion
                .families
                .iter()
                .filter(|f| f.phase == Phase::Settled)
                .count(),
            5
        );
        assert!(s.expansion.has_toolkit(10));
        assert_eq!(s.count(L::MetalTrade), 4);
        assert_eq!(
            s.expansion.smithy_inventory(9).as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        bytes(&mut game)
    }

    #[test]
    fn actual_alva_gift_follows_branch_and_preserves_lind_history() {
        use crate::{
            farming::GrainLocation as G,
            inspection::{Inspection, Subject, activate_household_link, activate_resident_chore},
            people::DeedKind,
            remote_farm::Site,
        };
        let old = std::env::var("ALVA_GIFT_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        game.world_mut().resource_mut::<Session>().paused = false;
        game.update();
        game.world_mut().resource_mut::<Session>().paused = true;
        let before = Snapshot::decode(&bytes(&mut game)).unwrap();
        let prior = &before.settlement;
        let lind = prior.independent_family(Site::Lind).unwrap();
        let alva = prior.independent_family(Site::Alva).unwrap();
        assert!(alva.gifts.is_empty());
        assert!(prior.expansion.journey.is_none());
        let [grower, donor, child] = prior.expansion.member_ids(0);
        let export = |name: &str, data: &[u8]| {
            if let Ok(folder) = std::env::var("ALVA_GIFT_FIXTURES") {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        };
        export("old", &old);
        assert!(!activate_resident_chore(
            &mut game,
            child,
            "Donate food to Alva"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            crate::remote_farm::family::SECOND_GROWER,
            "Donate food to Alva"
        ));
        game.world_mut().resource_mut::<Inspection>().subject =
            Some(Subject::RemoteFarm(Site::Alva.id()));
        assert!(activate_household_link(
            &mut game,
            Subject::AlvaGiftDonors(0)
        ));
        assert!(activate_household_link(&mut game, Subject::Resident(donor)));
        assert!(activate_resident_chore(
            &mut game,
            donor,
            "Donate food to Alva"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            grower,
            "Donate food to Lind"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            grower,
            "Donate food to Alva"
        ));
        assert!(activate_resident_chore(
            &mut game,
            donor,
            "Cancel queued gift"
        ));
        assert!(activate_resident_chore(
            &mut game,
            donor,
            "Donate food to Alva"
        ));
        let queued = bytes(&mut game);
        export("queued", &queued);
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carrying = None;
        let mut branch = None;
        let mut delivered = None;
        let mut eaten = None;
        let mut finished = None;
        let mut source = None;
        for i in 0..22000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if i % 50 == 0 {
                assert!(s.expansion.valid_journey(s));
                assert!(s.expansion.valid_visit(s));
            }
            if let Some(j) = &s.expansion.journey {
                assert_eq!(j.destination, Site::Alva);
                if s.expansion.gift_active(donor) {
                    assert_eq!(
                        crate::settlers::pose(s, donor).unwrap().position,
                        j.position
                    );
                    assert!(crate::world::walkable(j.position));
                }
                if s.expansion.gift_carrying(donor) && carrying.is_none() {
                    let actual = j.source.unwrap();
                    assert_eq!(
                        s.expansion.families[0].field.as_ref().unwrap().farm.grain[actual.index],
                        G::GiftCarried(donor)
                    );
                    assert_eq!(
                        s.expansion.families[0]
                            .field
                            .as_ref()
                            .unwrap()
                            .farm
                            .count(G::Home(actual.home)),
                        1
                    );
                    source = Some(actual);
                    carrying = Some(bytes(&mut game));
                }
            }
            let s = game.world().resource::<Settlement>();
            if let Some(j) = &s.expansion.journey
                && j.position.y < -230.
                && s.expansion.gift_carrying(donor)
                && branch.is_none()
            {
                assert!((j.position.x - crate::remote_farm::branch_x(j.position.y)).abs() < 0.02);
                assert_eq!(j.source, source);
                assert!(s.independent_family(Site::Alva).unwrap().gifts.is_empty());
                branch = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let f = s.independent_family(Site::Alva).unwrap();
            if f.gift_stock() == 1 && delivered.is_none() {
                assert_eq!(f.gifts[0].source, source.unwrap());
                assert!(f.gifts[0].outbound_seconds > 235.);
                assert!(!s.expansion.gift_carrying(donor));
                assert!(s.expansion.gift_active(donor));
                assert_eq!(
                    s.expansion.families[0].field.as_ref().unwrap().farm.grain
                        [source.unwrap().index],
                    G::Gifted(3)
                );
                delivered = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.independent_family(Site::Alva).unwrap().gift_meals() == 1 && eaten.is_none() {
                eaten = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if delivered.is_some() && eaten.is_some() && s.expansion.journey.is_none() {
                finished = Some(bytes(&mut game));
                break;
            }
        }
        let carrying = carrying.expect("actual food pickup");
        let branch = branch.expect("actual route beyond Lind");
        let delivered = delivered.expect("Alva received real grain");
        let eaten = eaten.expect("Alva ate the real gift");
        let finished = finished.expect("donor returned home");
        for (name, data) in [
            ("queued", &queued),
            ("carrying", &carrying),
            ("branch", &branch),
            ("delivered", &delivered),
            ("eaten", &eaten),
            ("finished", &finished),
        ] {
            export(name, data);
            Snapshot::decode(data).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(&bytes(&mut game), data);
        }
        // The visible sack must exist at Alva, not at Lind's rack.
        // Exercise the actual Bevy presentation systems on real snapshots.
        let mut visual = App::new();
        visual
            .add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>();
        crate::remote_farm::family::install(&mut visual);
        for (data, present) in [(&branch, false), (&delivered, true), (&eaten, false)] {
            visual.insert_resource(Snapshot::decode(data).unwrap().settlement);
            visual.update();
            crate::remote_farm::family::check_gift_visuals(visual.world_mut(), Site::Alva, present);
        }
        let finish = Snapshot::decode(&finished).unwrap();
        let s = &finish.settlement;
        assert_eq!(
            serde_json::to_value(&s.expansion.visits).unwrap(),
            serde_json::to_value(&prior.expansion.visits).unwrap()
        );
        assert_eq!(s.expansion.tax_sources(), prior.expansion.tax_sources());
        let original_lind = s.independent_family(Site::Lind).unwrap();
        assert_eq!(original_lind.gifts.len(), lind.gifts.len());
        for (new, old) in original_lind.gifts.iter().zip(&lind.gifts) {
            assert_eq!(new.source, old.source);
            assert_eq!(new.date, old.date);
            assert!(!old.eaten || new.eaten);
        }
        if lind.aftermath.is_some() {
            assert_eq!(
                serde_json::to_value(&original_lind.farm).unwrap(),
                serde_json::to_value(&lind.farm).unwrap()
            );
            assert!(
                original_lind
                    .pose(crate::remote_farm::family::GROWER)
                    .is_none()
            );
        }
        let alva = s.independent_family(Site::Alva).unwrap();
        assert_eq!(alva.gifts.len(), 1);
        assert!(alva.gifts[0].eaten);
        assert_eq!(
            s.people
                .get(donor)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredAlvaFoodGift)
                .count(),
            1
        );
        assert!(finish.seconds - Snapshot::decode(&delivered).unwrap().seconds > 235.);
        if let Some(lind_gift) = original_lind.gifts.first() {
            let mut bad = serde_json::to_value(s).unwrap();
            bad["second_remote_family"]["gifts"][0]["source"] =
                serde_json::to_value(lind_gift.source).unwrap();
            let bad: Settlement = serde_json::from_value(bad).unwrap();
            assert!(!bad.expansion.valid_journey(&bad));
        }
        let mut bad = serde_json::to_value(&Snapshot::decode(&branch).unwrap().settlement).unwrap();
        bad["expansion"]["journey"]["destination"] = serde_json::json!("Lind");
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_journey(&bad));
        println!(
            "Alva food gift {:.1}s outward, {:.1}s after delivery until home; source {:?}",
            alva.gifts[0].outbound_seconds,
            finish.seconds - Snapshot::decode(&delivered).unwrap().seconds,
            source
        );
    }

    #[test]
    fn old_lind_gift_continues_on_original_trail() {
        use crate::remote_farm::Site;
        let Ok(path) = std::env::var("ALVA_GIFT_LIND_OLD") else {
            return;
        };
        let old = std::fs::read(path).unwrap();
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let snap = Snapshot::decode(&old).unwrap();
        let j = snap.settlement.expansion.journey.unwrap();
        assert_eq!(j.destination, Site::Lind);
        assert!(j.source.is_some());
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..10000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.journey.is_none() {
                break;
            }
        }
        let snap = Snapshot::decode(&bytes(&mut game)).unwrap();
        assert!(snap.settlement.expansion.journey.is_none());
        assert!(
            snap.settlement
                .independent_family(Site::Lind)
                .unwrap()
                .gifts
                .iter()
                .any(|g| Some(g.source) == j.source && g.eaten)
        );
        assert!(
            snap.settlement
                .independent_family(Site::Alva)
                .unwrap()
                .gifts
                .is_empty()
        );
    }

    #[test]
    fn actual_named_food_gift_walks_to_lind_and_returns_without_duplicating_food_or_actor() {
        use crate::{
            farming::{CropPhase, GrainLocation as G},
            inspection::activate_resident_chore,
            people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = std::env::var("JOURNEY_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let [grower, donor, child] = before.expansion.member_ids(0);
        let paid: Vec<_> = before
            .logs
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                matches!(
                    l,
                    L::CowTrade(_)
                        | L::PigTrade(_)
                        | L::SheepTrade(_)
                        | L::PoultryTrade(_)
                        | L::EquipmentTrade
                        | L::MetalTrade
                )
            })
            .map(|(i, l)| (i, *l))
            .collect();
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(!activate_resident_chore(
            &mut game,
            child,
            "Donate food to Lind"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            crate::remote_farm::family::GROWER,
            "Donate food to Lind"
        ));
        assert!(activate_resident_chore(
            &mut game,
            donor,
            "Donate food to Lind"
        ));
        assert!(!activate_resident_chore(
            &mut game,
            grower,
            "Donate food to Lind"
        ));
        assert!(activate_resident_chore(
            &mut game,
            donor,
            "Cancel queued gift"
        ));
        assert!(activate_resident_chore(
            &mut game,
            donor,
            "Donate food to Lind"
        ));
        let queued = bytes(&mut game);
        // F8 creates the field in spring on an authentic older save, then
        // manual orders complete the real harvest. No grain is fabricated.
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..8000 {
            game.update();
            if game.world().resource::<Settlement>().expansion.families[0]
                .field
                .as_ref()
                .is_some_and(|f| matches!(f.farm.phase, CropPhase::Growing | CropPhase::Ripe))
            {
                break;
            }
        }
        let s = game.world().resource::<Settlement>();
        assert!(
            s.expansion.families[0]
                .field
                .as_ref()
                .is_some_and(|f| matches!(f.farm.phase, CropPhase::Growing | CropPhase::Ripe))
        );
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(
            &mut game,
            grower,
            "Harvest own field"
        ));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut outbound = None;
        let mut middle = None;
        let mut delivered = None;
        let mut eaten = None;
        let mut returned = None;
        let mut yard = None;
        let mut start_time = 0.;
        let mut picked_source = None;
        for i in 0..14000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if i % 50 == 0 {
                assert!(s.expansion.valid_journey(s));
            }
            if let Some(j) = &s.expansion.journey {
                if s.expansion.gift_active(donor) {
                    let actual = crate::settlers::pose(s, donor).unwrap();
                    assert_eq!(actual.position, j.position);
                    assert!(crate::world::walkable(j.position));
                    let current = serde_json::to_value(&s.expansion.families[0].yard).unwrap();
                    if yard.is_none() {
                        yard = Some(current.clone());
                        start_time = j.elapsed;
                    } else {
                        assert_eq!(yard.as_ref(), Some(&current));
                    }
                }
                if s.expansion.gift_carrying(donor) && outbound.is_none() {
                    let source = j.source.unwrap();
                    assert_eq!(
                        s.expansion.families[0].field.as_ref().unwrap().farm.grain[source.index],
                        G::GiftCarried(donor)
                    );
                    assert_eq!(s.remote_family.as_ref().unwrap().gifts.len(), 0);
                    picked_source = Some(source);
                    outbound = Some(bytes(&mut game));
                }
                let s = game.world().resource::<Settlement>();
                let j = s.expansion.journey.as_ref().unwrap();
                if s.expansion.gift_carrying(donor) && j.position.y < -145. && middle.is_none() {
                    assert!(j.elapsed > 100.);
                    middle = Some(bytes(&mut game));
                }
                let s = game.world().resource::<Settlement>();
                if s.remote_family.as_ref().unwrap().gift_stock() == 1 && delivered.is_none() {
                    let r = s.remote_family.as_ref().unwrap();
                    assert_eq!(r.gifts.len(), 1);
                    assert_eq!(r.gifts[0].source, picked_source.unwrap());
                    assert!(r.gifts[0].outbound_seconds > 150.);
                    assert!(!s.expansion.gift_carrying(donor));
                    assert_eq!(
                        s.expansion.families[0].field.as_ref().unwrap().farm.grain
                            [r.gifts[0].source.index],
                        G::Gifted(3)
                    );
                    delivered = Some(bytes(&mut game));
                }
                let s = game.world().resource::<Settlement>();
                if s.remote_family.as_ref().unwrap().gift_meals() == 1 && eaten.is_none() {
                    eaten = Some(bytes(&mut game));
                }
            } else if delivered.is_some() {
                returned = Some(bytes(&mut game));
                break;
            }
        }
        let outbound = outbound.expect("actual gift collected");
        let middle = middle.expect("actual halfway trail");
        let delivered = delivered.expect("actual arrival and gift deposited");
        let eaten = eaten.expect("independent household ate the actual gift");
        let returned = returned.expect("same named resident walked home");
        let dep = Snapshot::decode(&outbound).unwrap();
        let arr = Snapshot::decode(&delivered).unwrap();
        let end = Snapshot::decode(&returned).unwrap();
        let g = end
            .settlement
            .remote_family
            .as_ref()
            .unwrap()
            .gifts
            .first()
            .unwrap();
        assert!(start_time < 1.);
        assert!(arr.seconds - dep.seconds > 145.);
        assert!(end.seconds - arr.seconds > 150.);
        assert!(g.eaten);
        assert!(end.settlement.expansion.valid_journey(&end.settlement));
        assert_eq!(
            end.settlement
                .people
                .get(donor)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::DeliveredFoodGift)
                .count(),
            1
        );
        assert!(
            paid.iter()
                .all(|(i, l)| end.settlement.logs.get(*i) == Some(l))
        );
        assert_eq!(end.settlement.flock.wool, before.flock.wool);
        assert_eq!(end.settlement.barter.salt, before.barter.salt);
        for b in [&outbound, &middle, &delivered, &eaten, &returned] {
            Snapshot::decode(b).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *b);
        }
        let mut bad = serde_json::to_value(&end.settlement).unwrap();
        let copy = bad["remote_family"]["gifts"][0].clone();
        bad["remote_family"]["gifts"]
            .as_array_mut()
            .unwrap()
            .push(copy);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_journey(&bad));
        let mut bad = serde_json::to_value(&Snapshot::decode(&middle).unwrap().settlement).unwrap();
        bad["expansion"]["journey"]["position"] = serde_json::json!([11., -215.]);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(
            !bad.expansion.valid_journey(&bad),
            "cannot skip the physical trail"
        );
        // A second gift uses a newly harvested sack. F8 must actually
        // gather surplus rather than waiting forever at the ordinary one-ration target.
        assert!(activate_resident_chore(
            &mut game,
            grower,
            "Donate food to Lind"
        ));
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..18000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.journey.is_none() && s.remote_family.as_ref().unwrap().gifts.len() == 2 {
                break;
            }
        }
        let repeated = bytes(&mut game);
        let rep = Snapshot::decode(&repeated).unwrap();
        let gifts = &rep.settlement.remote_family.as_ref().unwrap().gifts;
        assert_eq!(gifts.len(), 2);
        assert!(gifts[0].eaten && gifts[1].eaten);
        assert_eq!(gifts[1].donor, grower);
        assert!(gifts[1].source.harvest > gifts[0].source.harvest);
        assert!(rep.settlement.expansion.valid_journey(&rep.settlement));
        if let Ok(folder) = std::env::var("JOURNEY_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("queued", queued),
                ("outbound", outbound),
                ("middle", middle),
                ("delivered", delivered),
                ("eaten", eaten),
                ("returned", returned),
                ("repeated", repeated),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
        println!(
            "Actual gift travel: {:.1}s outbound, {:.1}s return",
            arr.seconds - dep.seconds,
            end.seconds - arr.seconds
        );
    }

    #[test]
    fn four_named_alva_visitors_follow_the_branch_and_preserve_lind_history() {
        use crate::{
            inspection::{Inspection, Subject, activate_household_link as click},
            people::DeedKind,
            remote_farm::Site,
        };
        let old = std::env::var("ALVA_VISIT_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let old_visits = serde_json::to_value(&before.expansion.visits).unwrap();
        let old_lind = before.independent_family(Site::Lind).unwrap();
        let old_alva = before.independent_family(Site::Alva).unwrap();
        let old_lind_gifts = serde_json::to_value(&old_lind.gifts).unwrap();
        let old_alva_gifts = serde_json::to_value(&old_alva.gifts).unwrap();
        let old_relation_lind = before.expansion.relationship(old_lind);
        let actors: Vec<_> = (0..4).map(|i| before.expansion.member_ids(i)[0]).collect();
        let child = before.expansion.member_ids(0)[2];
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        let farm = Subject::RemoteFarm(Site::Alva.id());
        let lind = Subject::RemoteFarm(Site::Lind.id());
        game.world_mut().resource_mut::<Inspection>().subject = Some(farm);
        assert!(click(&mut game, Subject::AlvaVisitMembers(0)));
        assert!(!click(&mut game, Subject::StartVisit));
        assert!(!click(&mut game, Subject::ToggleVisit(child, 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .visit
                .is_none()
        );
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[1], 0)));
        assert!(click(&mut game, Subject::AlvaVisitMembers(1)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[2], 1)));
        assert!(click(&mut game, Subject::AlvaVisitMembers(2)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[3], 2)));
        let draft = bytes(&mut game);
        assert!(click(&mut game, farm));
        game.world_mut().resource_mut::<Inspection>().subject = Some(lind);
        assert!(!click(&mut game, Subject::VisitMembers(0)));
        assert!(!click(&mut game, Subject::CancelVisit));
        game.world_mut().resource_mut::<Inspection>().subject = Some(farm);
        assert!(click(&mut game, Subject::CancelVisit));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .visit
                .is_none()
        );
        Snapshot::decode(&draft).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<Inspection>().subject = Some(Subject::AlvaVisitMembers(2));
        assert!(click(&mut game, Subject::StartVisit));
        let queued = bytes(&mut game);
        let initial = Snapshot::decode(&queued).unwrap().settlement;
        assert_eq!(initial.expansion.visit_destination(), Some(Site::Alva));
        assert!(actors.iter().all(|id| !initial.expansion.visit_active(*id)));
        assert!(
            !initial
                .expansion
                .can_order_gift_at(actors[0], &initial, Site::Alva)
        );
        assert!(!initial.expansion.can_order_gift(actors[0], &initial));
        assert!(!initial.expansion.can_request_tax(true));
        assert!(!initial.expansion.can_request_raid(true));
        game.world_mut().resource_mut::<Session>().paused = false;
        let (mut staged, mut middle, mut meeting, mut returning) = (None, None, None, None);
        for i in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if i % 30 == 0 {
                assert!(s.expansion.valid_visit(s), "invalid visit at {i}");
            }
            if s.expansion.visit.is_none() {
                break;
            }
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            let away = actors.iter().all(|&id| s.expansion.visit_active(id));
            if away {
                assert!(actors.iter().all(|&id| s.expansion.specialist_active(id)));
            }
            if staged.is_none()
                && away
                && poses
                    .iter()
                    .all(|p| p.position.y < -75. && p.position.y > -90.)
            {
                staged = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            if middle.is_none()
                && away
                && poses
                    .iter()
                    .all(|p| p.position.y < -230. && p.position.y > -245.)
            {
                for (j, p) in poses.iter().enumerate() {
                    assert!((p.position.x - crate::remote_farm::branch_x(p.position.y)).abs() < 1.);
                    assert!(
                        poses[..j]
                            .iter()
                            .all(|q| q.position.distance(p.position) > 0.55)
                    );
                }
                middle = Some(bytes(&mut game));
                game.world_mut()
                    .resource_mut::<Settlement>()
                    .household_routine = true;
            }
            let s = game.world().resource::<Settlement>();
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            if meeting.is_none() && poses.iter().all(|p| p.activity == "Visiting Alva farm") {
                assert!(
                    poses
                        .iter()
                        .all(|p| p.position.distance(crate::remote_farm::SECOND_APPROACH) < 2.5)
                );
                meeting = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            if returning.is_none()
                && poses.iter().all(|p| {
                    p.activity == "Walking home from Alva farm"
                        && p.position.y < -230.
                        && p.position.y > -245.
                })
            {
                returning = Some(bytes(&mut game));
            }
        }
        let staged = staged.expect("four walk to the meeting point");
        let middle = middle.expect("four real distinct travelers on western branch");
        let meeting = meeting.expect("all four physically reach Alva");
        let returning = returning.expect("same four physically return");
        let final_save = bytes(&mut game);
        let final_snapshot = Snapshot::decode(&final_save).unwrap();
        let s = &final_snapshot.settlement;
        assert!(s.expansion.visit.is_none());
        assert_eq!(s.expansion.visits.len(), before.expansion.visits.len() + 1);
        assert_eq!(
            serde_json::to_value(&s.expansion.visits[..before.expansion.visits.len()]).unwrap(),
            old_visits
        );
        let visit = s.expansion.visits.last().unwrap();
        assert_eq!(visit.destination, Site::Alva);
        assert_eq!(visit.members, actors);
        assert!(visit.tax.is_none() && visit.raid_date.is_none());
        assert!(visit.outbound_seconds > 235. && visit.roundtrip_seconds > 480.);
        assert!(actors.iter().all(|id| !s.expansion.visit_active(*id)));
        assert!(actors.iter().all(|id| {
            s.people
                .get(*id)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::VisitedAlva)
                .count()
                == 1
        }));
        let now_lind = s.independent_family(Site::Lind).unwrap();
        let now_alva = s.independent_family(Site::Alva).unwrap();
        assert_eq!(s.expansion.relationship(now_lind), old_relation_lind);
        assert_eq!(s.expansion.relationship(now_alva), "Friendly");
        assert_eq!(
            serde_json::to_value(&now_lind.gifts).unwrap(),
            old_lind_gifts
        );
        assert_eq!(
            serde_json::to_value(&now_alva.gifts).unwrap(),
            old_alva_gifts
        );
        assert_eq!(s.expansion.tax_sources(), before.expansion.tax_sources());
        if old_lind.aftermath.is_some() {
            assert_eq!(
                serde_json::to_value(&now_lind.farm).unwrap(),
                serde_json::to_value(&old_lind.farm).unwrap()
            );
            assert!(now_lind.pose(crate::remote_farm::family::GROWER).is_none());
        }
        for snapshot in [
            &draft,
            &queued,
            &staged,
            &middle,
            &meeting,
            &returning,
            &final_save,
        ] {
            Snapshot::decode(snapshot)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *snapshot);
        }
        let mut bad = serde_json::to_value(Snapshot::decode(&middle).unwrap().settlement).unwrap();
        bad["expansion"]["visit"]["destination"] = serde_json::json!("Lind");
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_visit(&bad));
        let mut bad = serde_json::to_value(s).unwrap();
        let records = bad["expansion"]["visits"].as_array_mut().unwrap();
        records.last_mut().unwrap()["destination"] = serde_json::json!("Lind");
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_visit(&bad));
        if let Ok(folder) = std::env::var("ALVA_VISIT_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("draft", draft),
                ("queued", queued),
                ("staged", staged),
                ("middle", middle),
                ("meeting", meeting),
                ("returning", returning),
                ("final", final_save),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
        println!(
            "Alva group visit {:.1}s outward, {:.1}s round trip",
            visit.outbound_seconds, visit.roundtrip_seconds
        );
    }

    #[test]
    fn prior_active_gift_or_lind_visit_continues_without_crossing_destinations() {
        use crate::remote_farm::Site;
        let Ok(path) = std::env::var("ALVA_VISIT_ACTIVE_OLD") else {
            return;
        };
        let old = std::fs::read(path).unwrap();
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let initial = Snapshot::decode(&old).unwrap().settlement;
        assert!(!initial.expansion.visit_editable_at(true, Site::Alva));
        assert!(
            initial.expansion.journey.is_some()
                || initial.expansion.visit_destination() == Some(Site::Lind)
        );
        game.world_mut().resource_mut::<Session>().paused = false;
        for i in 0..15000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if i % 50 == 0 {
                assert!(s.expansion.valid_visit(s) && s.expansion.valid_journey(s));
            }
            if s.expansion.visit.is_none() && s.expansion.journey.is_none() {
                break;
            }
        }
        let snap = Snapshot::decode(&bytes(&mut game)).unwrap();
        let s = &snap.settlement;
        assert!(s.expansion.visit.is_none() && s.expansion.journey.is_none());
        if initial.expansion.visit.is_some() {
            assert_eq!(s.expansion.visits.len(), initial.expansion.visits.len() + 1);
            assert_eq!(s.expansion.visits.last().unwrap().destination, Site::Lind);
        } else {
            assert_eq!(
                serde_json::to_value(&s.expansion.visits).unwrap(),
                serde_json::to_value(&initial.expansion.visits).unwrap()
            );
            let j = initial.expansion.journey.as_ref().unwrap();
            assert!(
                s.independent_family(j.destination)
                    .unwrap()
                    .gifts
                    .iter()
                    .any(|g| Some(g.source) == j.source && g.eaten)
            );
        }
    }

    #[test]
    fn four_named_adults_visit_lind_together_and_walk_home_from_old_save() {
        use crate::{
            inspection::{Inspection, Subject, activate_household_link as click},
            people::DeedKind,
        };
        let old = std::env::var("VISIT_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let actors: Vec<_> = (0..4).map(|i| before.expansion.member_ids(i)[0]).collect();
        let child = before.expansion.member_ids(0)[2];
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        game.world_mut().resource_mut::<Inspection>().subject =
            Some(Subject::RemoteFarm(crate::remote_farm::ID));
        assert!(click(&mut game, Subject::VisitMembers(0)));
        assert!(!click(&mut game, Subject::StartVisit));
        assert!(!click(&mut game, Subject::ToggleVisit(child, 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .visit_members()
                .is_empty()
        );
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[1], 0)));
        assert!(click(&mut game, Subject::VisitMembers(1)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[2], 1)));
        assert!(click(&mut game, Subject::VisitMembers(2)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[3], 2)));
        assert_eq!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .visit_members(),
            actors
        );
        let draft = bytes(&mut game);
        // Draft cancel never creates a traveler. Restore the selected roster and
        // start only through the actual button again.
        assert!(click(
            &mut game,
            Subject::RemoteFarm(crate::remote_farm::ID)
        ));
        assert!(click(&mut game, Subject::CancelVisit));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .visit
                .is_none()
        );
        Snapshot::decode(&draft).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<Inspection>().subject = Some(Subject::VisitMembers(2));

        assert!(click(&mut game, Subject::StartVisit));
        let queued = bytes(&mut game);
        let initial = Snapshot::decode(&queued).unwrap().settlement;
        assert!(initial.expansion.visits.is_empty());
        assert!(actors.iter().all(|id| !initial.expansion.visit_active(*id)));
        assert!(!initial.expansion.can_order_gift(actors[0], &initial));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut staged = None;
        let mut middle = None;
        let mut meeting = None;
        let mut returning = None;
        let mut all_away = false;
        for i in 0..10000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if i % 50 == 0 {
                assert!(s.expansion.valid_visit(s), "invalid visit at tick {i}");
            }
            if s.expansion.visit.is_none() {
                break;
            }
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            let away = actors.iter().all(|&id| s.expansion.visit_active(id));
            if away {
                all_away = true;
                assert!(actors.iter().all(|&id| s.expansion.specialist_active(id)));
            }
            if away
                && poses
                    .iter()
                    .all(|p| p.position.y < -75. && p.position.y > -90.)
                && staged.is_none()
            {
                staged = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            if away
                && poses
                    .iter()
                    .all(|p| p.position.y < -130. && p.position.y > -160.)
                && middle.is_none()
            {
                for (j, p) in poses.iter().enumerate() {
                    assert!(
                        poses[..j]
                            .iter()
                            .all(|q| q.position.distance(p.position) > 0.55)
                    );
                }
                middle = Some(bytes(&mut game));
                game.world_mut()
                    .resource_mut::<Settlement>()
                    .household_routine = true;
            }
            let s = game.world().resource::<Settlement>();
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            if poses.iter().all(|p| p.activity == "Visiting Lind farm") && meeting.is_none() {
                meeting = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let poses: Vec<_> = actors
                .iter()
                .map(|&id| crate::settlers::pose(s, id).unwrap())
                .collect();
            if poses.iter().all(|p| {
                p.activity == "Walking home from Lind farm"
                    && p.position.y < -130.
                    && p.position.y > -160.
            }) && returning.is_none()
            {
                returning = Some(bytes(&mut game));
            }
        }
        let staged = staged.expect("four walk to the meeting point");
        let middle = middle.expect("four real distinct travelers on the trail");
        let meeting = meeting.expect("all four physically reach Lind");
        let returning = returning.expect("same four physically return");
        assert!(all_away);
        let final_save = bytes(&mut game);
        let final_snapshot = Snapshot::decode(&final_save).unwrap();
        let s = &final_snapshot.settlement;
        assert!(s.expansion.visit.is_none());
        assert_eq!(s.expansion.visits.len(), 1);
        let visit = &s.expansion.visits[0];
        assert_eq!(visit.members, actors);
        assert!(visit.outbound_seconds > 170. && visit.roundtrip_seconds > 360.);
        assert!(actors.iter().all(|id| !s.expansion.visit_active(*id)));
        assert!(actors.iter().all(|id| {
            s.people
                .get(*id)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::VisitedLind)
                .count()
                == 1
        }));
        assert_eq!(
            s.remote_family.as_ref().unwrap().gifts.len(),
            before.remote_family.as_ref().unwrap().gifts.len()
        );
        assert_eq!(s.flock.wool, before.flock.wool);
        assert_eq!(s.barter.salt, before.barter.salt);
        // No new goods are granted by meeting; existing paid animal identities survive.
        for (i, l) in before.logs.iter().enumerate() {
            if matches!(
                l,
                crate::simulation::LogLocation::CowTrade(_)
                    | crate::simulation::LogLocation::PigTrade(_)
                    | crate::simulation::LogLocation::GoatTrade(_)
                    | crate::simulation::LogLocation::SheepTrade(_)
                    | crate::simulation::LogLocation::PoultryTrade(_)
            ) {
                assert_eq!(s.logs[i], *l);
            }
        }
        for snapshot in [
            &draft,
            &queued,
            &staged,
            &middle,
            &meeting,
            &returning,
            &final_save,
        ] {
            Snapshot::decode(snapshot)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *snapshot);
        }
        let snap = Snapshot::decode(&middle).unwrap();
        let mut bad = serde_json::to_value(snap.settlement).unwrap();
        bad["expansion"]["visit"]["members"][0]["position"] = serde_json::json!([11., -215.]);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_visit(&bad));
        if let Ok(folder) = std::env::var("VISIT_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("draft", draft),
                ("queued", queued),
                ("staged", staged),
                ("middle", middle),
                ("meeting", meeting),
                ("returning", returning),
                ("final", final_save),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
        println!(
            "Actual four-person visit: {:.1}s outbound, {:.1}s round trip",
            visit.outbound_seconds, visit.roundtrip_seconds
        );
    }

    #[test]
    fn actual_lind_tax_requests_can_refuse_or_return_one_real_grain_sack() {
        actual_tax_requests(crate::remote_farm::Site::Lind);
    }

    #[test]
    fn actual_alva_tax_requests_can_refuse_or_return_one_real_grain_sack() {
        actual_tax_requests(crate::remote_farm::Site::Alva);
    }

    fn actual_tax_requests(site: crate::remote_farm::Site) {
        use crate::remote_farm::Site;
        let deed = if site.is_lind() {
            crate::people::DeedKind::BroughtLindTax
        } else {
            crate::people::DeedKind::BroughtAlvaTax
        };
        let other = if site.is_lind() {
            Site::Alva
        } else {
            Site::Lind
        };
        use crate::{
            expansion::visit::TaxDecision,
            inspection::{Inspection, Subject, activate_household_link as click},
        };
        let old = std::env::var(if site.is_lind() {
            "TAX_OLD_SAVE"
        } else {
            "ALVA_TAX_OLD_SAVE"
        })
        .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let a = before.expansion.member_ids(0)[0];
        let b = before.expansion.member_ids(1)[0];
        let child = before.expansion.member_ids(0)[2];
        let select = |game: &mut App, tax: bool| {
            game.world_mut()
                .resource_mut::<Settlement>()
                .household_routine = false;
            game.world_mut().resource_mut::<Inspection>().subject =
                Some(Subject::RemoteFarm(site.id()));
            assert!(click(
                game,
                if tax {
                    Subject::RequestTax
                } else {
                    if site.is_lind() {
                        Subject::VisitMembers(0)
                    } else {
                        Subject::AlvaVisitMembers(0)
                    }
                }
            ));
            assert!(!click(game, Subject::StartVisit));
            assert!(!click(game, Subject::ToggleVisit(child, 0)));
            assert!(click(game, Subject::ToggleVisit(a, 0)));
            assert!(click(game, Subject::ToggleVisit(b, 0)));
            let draft = bytes(game);
            assert!(click(game, Subject::StartVisit));
            let queued = bytes(game);
            (draft, queued)
        };
        let finish = |game: &mut App| {
            game.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..10000 {
                game.update();
                if game
                    .world()
                    .resource::<Settlement>()
                    .expansion
                    .visit
                    .is_none()
                {
                    break;
                }
            }
            game.world_mut().resource_mut::<Session>().paused = true;
            assert!(
                game.world()
                    .resource::<Settlement>()
                    .expansion
                    .visit
                    .is_none()
            );
            bytes(game)
        };
        // In a fresh village with no established relations, a real request
        // is refused only at the meeting, then the named group walks home.
        let mut friendly_old = old.clone();
        let initial_friendly = before
            .independent_family(site)
            .is_some_and(|f| before.expansion.relationship(f) == "Friendly");
        if !initial_friendly {
            select(&mut game, true);
            let refused = finish(&mut game);
            let r = Snapshot::decode(&refused).unwrap().settlement;
            assert!(matches!(
                r.expansion.visits.last().unwrap().tax,
                Some(TaxDecision::RefusedRelations)
            ));
            assert!(r.expansion.tax_sources_at(site).is_empty());
            select(&mut game, false);
            friendly_old = finish(&mut game);
        }
        let friendly = Snapshot::decode(&friendly_old).unwrap().settlement;
        assert_eq!(
            friendly
                .expansion
                .relationship(friendly.independent_family(site).unwrap()),
            "Friendly"
        );
        let previous_count = friendly.expansion.visits.len();
        let mut refusal = None;
        let mut accepted = None;
        // Real arrival times, not fabricated pantry fixtures: try several
        // departure times in the independent crop/ration cycle.
        for delay in (0..=400).step_by(25) {
            Snapshot::decode(&friendly_old)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut()
                .resource_mut::<Settlement>()
                .household_routine = false;
            game.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..delay * 10 {
                game.update();
            }
            game.world_mut().resource_mut::<Session>().paused = true;
            let start = bytes(&mut game);
            let (draft, queued) = select(&mut game, true);
            assert_eq!(
                Snapshot::decode(&queued)
                    .unwrap()
                    .settlement
                    .expansion
                    .tax_sources_at(site)
                    .len(),
                friendly.expansion.tax_sources_at(site).len()
            );
            game.world_mut().resource_mut::<Session>().paused = false;
            let mut pickup = None;
            let mut middle = None;
            let mut last_pantry = 0;
            for tick in 0..10000 {
                game.update();
                let s = game.world().resource::<Settlement>();
                if s.expansion.visit.is_none() {
                    break;
                }
                assert!(s.expansion.tax_food(3) == 0);
                if tick % 20 == 0 {
                    assert!(s.expansion.valid_visit(s));
                    assert!(
                        s.independent_family(site)
                            .unwrap()
                            .valid(s.calendar.year, &s.expansion.tax_sources_at(site))
                    );
                }
                if s.expansion.tax_carrying(a) && pickup.is_none() {
                    let p = crate::settlers::pose(s, a).unwrap();
                    assert!(
                        p.position
                            .distance(crate::remote_farm::family::SHELF_ACCESS + site.offset())
                            < 0.02
                    );
                    assert!(s.independent_family(site).unwrap().pantry() >= 1);
                    assert!(last_pantry >= 2);
                    assert!(crate::expansion::is_carrying(&s.expansion, a));
                    pickup = Some(bytes(&mut game));
                }
                let s = game.world().resource::<Settlement>();
                if s.expansion.tax_carrying(a)
                    && middle.is_none()
                    && crate::settlers::pose(s, a).unwrap().position.y > -150.
                {
                    middle = Some(bytes(&mut game));
                }
                last_pantry = game
                    .world()
                    .resource::<Settlement>()
                    .independent_family(site)
                    .unwrap()
                    .pantry();
            }
            game.world_mut().resource_mut::<Session>().paused = true;
            let final_save = bytes(&mut game);
            let r = Snapshot::decode(&final_save).unwrap();
            assert!(r.settlement.expansion.visit.is_none());
            assert_eq!(r.settlement.expansion.visits.len(), previous_count + 1);
            let record = r.settlement.expansion.visits.last().unwrap();
            assert_eq!(record.members, vec![a, b]);
            assert_eq!(record.destination, site);
            assert_eq!(
                r.settlement.expansion.tax_sources_at(other),
                friendly.expansion.tax_sources_at(other)
            );
            assert_eq!(
                serde_json::to_value(&r.settlement.expansion.visits[..previous_count]).unwrap(),
                serde_json::to_value(&friendly.expansion.visits).unwrap()
            );
            if !site.is_lind() {
                assert!(record.outbound_seconds > 235. && record.roundtrip_seconds > 480.);
            }
            assert!(record.outbound_seconds > 150. && record.roundtrip_seconds > 330.);
            match &record.tax {
                Some(TaxDecision::Paid(g)) if accepted.is_none() => {
                    assert_eq!(g.carrier, a);
                    assert_eq!(g.home, 3);
                    assert!(!g.eaten);
                    assert_eq!(r.settlement.expansion.tax_food(3), 1);
                    for candidate in Site::ALL {
                        assert!(!r.settlement.expansion.can_request_tax_at(true, candidate));
                    }
                    assert_eq!(
                        r.settlement.expansion.tax_sources_at(site).len(),
                        friendly.expansion.tax_sources_at(site).len() + 1
                    );
                    assert_eq!(
                        r.settlement
                            .people
                            .get(a)
                            .unwrap()
                            .deeds
                            .iter()
                            .filter(|d| d.kind == deed)
                            .count(),
                        friendly
                            .people
                            .get(a)
                            .unwrap()
                            .deeds
                            .iter()
                            .filter(|d| d.kind == deed)
                            .count()
                            + 1
                    );
                    let pickup = pickup.expect("same physical grain picked up at rack");
                    let middle = middle.expect("carrier on return trail");
                    println!(
                        "Agreed departure delay {delay}s, delivery {} s, source {:?}",
                        r.seconds, g.source
                    );
                    accepted = Some((start, draft, queued, pickup, middle, final_save));
                }
                Some(TaxDecision::RefusedFood) if refusal.is_none() => {
                    assert!(pickup.is_none());
                    assert_eq!(
                        r.settlement.expansion.tax_sources_at(site),
                        friendly.expansion.tax_sources_at(site)
                    );
                    assert_eq!(r.settlement.expansion.tax_food(3), 0);
                    println!("Refused departure delay {delay}s, return {} s", r.seconds);
                    refusal = Some((start, final_save));
                }
                _ => {}
            }
            if refusal.is_some() && accepted.is_some() {
                break;
            }
        }
        let (start, draft, queued, pickup, middle, delivered) =
            accepted.expect("actual agreed tax when destination has surplus");
        let (refused_start, refused) = refusal.expect("actual refusal when no surplus");
        for saved in [&draft, &queued, &pickup, &middle, &delivered, &refused] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        let mut corrupt =
            serde_json::to_value(Snapshot::decode(&middle).unwrap().settlement).unwrap();
        let source = &mut corrupt["expansion"]["visit"]["tax"]["Paid"]["source"];
        source["harvest"] = serde_json::json!(999999);
        let bad: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(
            !bad.independent_family(site)
                .unwrap()
                .valid(bad.calendar.year, &bad.expansion.tax_sources_at(site))
        );
        // A paid source must remain attributed to the actual regional economy.
        let mut wrong_site =
            serde_json::to_value(Snapshot::decode(&middle).unwrap().settlement).unwrap();
        wrong_site["expansion"]["visit"]["destination"] = serde_json::to_value(other).unwrap();
        let bad: Settlement = serde_json::from_value(wrong_site).unwrap();
        assert!(
            !bad.independent_family(site)
                .unwrap()
                .valid(bad.calendar.year, &bad.expansion.tax_sources_at(site))
        );
        Snapshot::decode(&delivered)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2000 {
            game.update();
            if game.world().resource::<Settlement>().expansion.tax_food(3) == 0 {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let eaten = bytes(&mut game);
        let end = Snapshot::decode(&eaten).unwrap();
        assert!(
            matches!(end.settlement.expansion.visits.last().unwrap().tax, Some(TaxDecision::Paid(ref g)) if g.eaten)
        );
        assert_eq!(end.settlement.expansion.tax_food(3), 0);
        assert_eq!(
            crate::expansion::stores(&end.settlement.expansion, 3)
                .unwrap()
                .tax_used,
            crate::expansion::stores(&friendly.expansion, 3)
                .unwrap()
                .tax_used
                + 1
        );
        let mut bad = serde_json::to_value(&end.settlement).unwrap();
        let idx = bad["expansion"]["visits"].as_array().unwrap().len() - 1;
        bad["expansion"]["visits"][idx]["tax"]["Paid"]["eaten"] = serde_json::json!(false);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_visit(&bad));
        // A later actual harvest can retire the spent source slot while the
        // physical export history remains. No resurrection or double meals.
        let source = end
            .settlement
            .expansion
            .tax_sources_at(site)
            .last()
            .copied()
            .unwrap();
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..8000 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .independent_family(site)
                .unwrap()
                .farm
                .harvests
                > source.harvest
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let renewed = bytes(&mut game);
        let next = Snapshot::decode(&renewed).unwrap();
        assert!(
            next.settlement
                .independent_family(site)
                .unwrap()
                .farm
                .harvests
                > source.harvest
        );
        assert!(
            next.settlement
                .expansion
                .tax_sources_at(site)
                .contains(&source)
        );
        let paid_before = Snapshot::decode(&start).unwrap().settlement;
        for (i, l) in paid_before.logs.iter().enumerate() {
            if matches!(
                l,
                crate::simulation::LogLocation::CowTrade(_)
                    | crate::simulation::LogLocation::PigTrade(_)
                    | crate::simulation::LogLocation::GoatTrade(_)
                    | crate::simulation::LogLocation::GooseTrade(_)
                    | crate::simulation::LogLocation::SheepTrade(_)
                    | crate::simulation::LogLocation::PoultryTrade(_)
            ) {
                assert_eq!(end.settlement.logs[i], *l);
            }
        }
        if let Ok(path) = std::env::var(if site.is_lind() {
            "TAX_ACTIVE_OLD"
        } else {
            "ALVA_TAX_ACTIVE_OLD"
        }) {
            let original = std::fs::read(path).unwrap();
            Snapshot::decode(&original)
                .unwrap()
                .restore(game.world_mut());
            assert_eq!(bytes(&mut game), original);
            let restored = Snapshot::decode(&original).unwrap().settlement;
            assert!(restored.expansion.visit.is_some());
            assert!(!restored.expansion.tax_requested());
            let returned = finish(&mut game);
            let r = Snapshot::decode(&returned).unwrap().settlement;
            assert_eq!(
                r.expansion.visits.len(),
                restored.expansion.visits.len() + 1
            );
            assert!(r.expansion.visits.last().unwrap().tax.is_none());
            assert_eq!(
                r.expansion.tax_sources_at(site),
                restored.expansion.tax_sources_at(site)
            );
        }
        if let Ok(folder) = std::env::var(if site.is_lind() {
            "TAX_FIXTURES"
        } else {
            "ALVA_TAX_FIXTURES"
        }) {
            for (name, data) in [
                ("old", old),
                ("start", start),
                ("draft", draft),
                ("queued", queued),
                ("pickup", pickup),
                ("middle", middle),
                ("delivered", delivered),
                ("eaten", eaten),
                ("renewed", renewed),
                ("refused-start", refused_start),
                ("refused", refused),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_village_acquires_two_paid_goose_flocks_with_independent_motion() {
        use crate::{
            dairy::Milk, inspection::activate_resident_chore, people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = std::env::var("GOOSE_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        // The entire ten-home layout can reserve independent goose yards even
        // with earlier livestock and workshops already present.
        let mut planned = before.expansion.clone();
        for slot in 0..planned.families.len() {
            let id = planned.member_ids(slot)[0];
            if planned.can_order_geese(id) {
                assert!(
                    planned.order_geese(id),
                    "no goose yard at farm {}",
                    slot + 3
                );
            }
        }
        let a = before.expansion.member_ids(0);
        let b = before.expansion.member_ids(3);
        // Prefer the same lead adults, including an adult on an older
        // active group journey: their purchase waits until real return.
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(!activate_resident_chore(&mut game, a[2], "Acquire geese"));
        assert!(activate_resident_chore(&mut game, a[0], "Acquire geese"));
        assert!(activate_resident_chore(&mut game, b[0], "Acquire geese"));
        assert!(!activate_resident_chore(&mut game, a[1], "Acquire geese"));
        let queued = bytes(&mut game);
        let qs = Snapshot::decode(&queued).unwrap().settlement;
        for slot in [0, 3] {
            let h = qs.expansion.local_geese(slot).unwrap();
            assert!(h.goose(0).is_none() && h.goose(1).is_none());
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut leading = None;
        let mut settling = None;
        let mut prev = None;
        let mut moved = [false; 2];
        let mut pecked = [false; 2];
        for i in 0..14000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.stored() < 5 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            } else if s.stored() >= 8 {
                s.stop_woodland();
            }
            if i % 20 == 0 {
                assert!(s.expansion.valid_herds(&s), "herds invalid at {i}");
                assert!(s.expansion.valid_visit(&s), "visit invalid at {i}");
            }
            assert!(!(s.expansion.visit_active(a[0]) && s.expansion.herd_active(a[0])));
            let h = s.expansion.local_geese(0).unwrap();
            if h.goose(0).is_some() && !h.owned() && leading.is_none() {
                assert_eq!(s.count(L::GooseTrade(3)), 1);
                drop(s);
                leading = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion.goose_status(a[0]) == Some("Settling both geese in their own yard")
                && settling.is_none()
            {
                settling = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let h = s.expansion.local_geese(0).unwrap();
            if h.owned() {
                let p = [h.goose(0).unwrap(), h.goose(1).unwrap()];
                assert!(p[0].position.distance(p[1].position) >= 0.70);
                if let Some(last) = prev {
                    let last: [Vec2; 2] = last;
                    for k in 0..2 {
                        let delta = p[k].position.distance(last[k]);
                        assert!(delta < 0.09, "bird {k} jumped {delta}");
                        moved[k] |= delta > 0.01;
                        pecked[k] |= p[k].lower_head > 0.65 && p[k].step == 0.;
                    }
                }
                prev = Some([p[0].position, p[1].position]);
            }
            if [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_geese(slot).is_some_and(|h| h.owned()))
                && !s.expansion.herd_active(a[0])
                && !s.expansion.herd_active(b[0])
                && s.expansion.visit.is_none()
                && moved == [true; 2]
                && pecked == [true; 2]
            {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        let leading = leading.expect("real goose payment");
        let settling = settling.expect("actual pair settling");
        let ready = bytes(&mut game);
        let r = Snapshot::decode(&ready).unwrap();
        let s = &r.settlement;
        assert_eq!(moved, [true; 2]);
        assert_eq!(pecked, [true; 2]);
        assert!(!s.household_routine);
        for (slot, actor) in [(0, a[0]), (3, b[0])] {
            let h = s.expansion.local_geese(slot).unwrap();
            assert!(h.owned());
            assert_eq!(s.count(L::GooseTrade(crate::expansion::id_for(slot))), 1);
            assert_eq!(h.milk, [Milk::Empty; 2]);
            assert_eq!((h.produced, h.delivered, h.used), (0, 0, 0));
            assert_eq!(
                s.people
                    .get(actor)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::AcquiredGeese)
                    .count(),
                1
            );
        }
        assert!(s.expansion.visit.is_none());
        assert_eq!(
            s.expansion.visits.len(),
            before.expansion.visits.len() + usize::from(before.expansion.visit.is_some())
        );
        assert_eq!(
            s.remote_family.as_ref().map(|f| f.gifts.len()),
            before
                .remote_family
                .as_ref()
                .map(|f| f.gifts.len())
                .or(Some(0))
        );
        assert_eq!(s.flock.wool, before.flock.wool);
        assert_eq!(s.barter.salt, before.barter.salt);
        for (i, l) in before.logs.iter().enumerate() {
            if matches!(
                l,
                L::CowTrade(_)
                    | L::GoatTrade(_)
                    | L::PigTrade(_)
                    | L::SheepTrade(_)
                    | L::PoultryTrade(_)
                    | L::MetalTrade
                    | L::EquipmentTrade
            ) {
                assert_eq!(s.logs[i], *l, "old payment {i} changed");
            }
        }
        for snapshot in [&queued, &leading, &settling, &ready] {
            Snapshot::decode(snapshot)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *snapshot);
        }
        let mut bad = serde_json::to_value(s).unwrap();
        let idx = bad["expansion"]["herds"]
            .as_array()
            .unwrap()
            .iter()
            .position(|h| h["species"] == "Goose")
            .unwrap();
        bad["expansion"]["herds"][idx]["settling_goose"] = serde_json::json!([999., -999.]);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_herds(&bad));
        if let Ok(folder) = std::env::var("GOOSE_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("queued", queued),
                ("leading", leading),
                ("settling", settling),
                ("ready", ready),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_lind_village_acquires_goats_and_consumes_both_dairy_stocks() {
        use crate::{
            dairy::Milk, inspection::activate_resident_chore, people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = std::env::var("GOAT_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let a = before.expansion.member_ids(0);
        let b = before.expansion.member_ids(3);
        let mut planned = before.expansion.clone();
        for slot in 0..planned.families.len() {
            let id = planned.member_ids(slot)[0];
            if planned.can_order_goat(id) {
                assert!(planned.order_goat(id), "no goat yard for farm {}", slot + 3);
            }
        }
        let paid: Vec<_> = before
            .logs
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                matches!(
                    l,
                    L::CowTrade(_)
                        | L::PigTrade(_)
                        | L::SheepTrade(_)
                        | L::PoultryTrade(_)
                        | L::MetalTrade
                        | L::EquipmentTrade
                )
            })
            .map(|(i, l)| (i, *l))
            .collect();
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(!activate_resident_chore(&mut game, a[2], "Acquire goat"));
        assert!(activate_resident_chore(&mut game, a[0], "Acquire goat"));
        assert!(activate_resident_chore(&mut game, b[0], "Acquire goat"));
        assert!(!activate_resident_chore(&mut game, a[1], "Acquire goat"));
        assert!(!activate_resident_chore(&mut game, a[1], "Milk own goat"));
        if before.expansion.local_herd(0).is_none() {
            assert!(activate_resident_chore(&mut game, a[0], "Acquire cow"));
        }
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        if game.world().resource::<Settlement>().stored() < 8 {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
        }
        let mut leading = None;
        let mut settling = None;
        for i in 0..7000 {
            game.update();
            if game.world().resource::<Settlement>().stored() >= 8 {
                game.world_mut()
                    .resource_mut::<Settlement>()
                    .stop_woodland();
            }
            let s = game.world().resource::<Settlement>();
            if i % 20 == 0 {
                assert!(s.expansion.valid_herds(s));
            }
            let h = s.expansion.local_goat(0).unwrap();
            if h.goat().is_some() && !h.owned() && leading.is_none() {
                assert_eq!(s.count(L::GoatTrade(3)), 1);
                leading = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion.goat_status(a[0]) == Some("Settling the goat at its own browsing ground")
                && settling.is_none()
            {
                settling = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_goat(slot).is_some_and(|h| h.owned()))
                && s.expansion.local_herd(0).is_some_and(|h| h.owned())
                && !s.expansion.herd_active(a[0])
                && !s.expansion.herd_active(b[0])
            {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        let leading = leading.expect("real goat payment");
        let settling = settling.expect("physical goat settling");
        let ready = bytes(&mut game);
        let r = Snapshot::decode(&ready).unwrap();
        for (slot, actor) in [(0, a[0]), (3, b[0])] {
            let h = r.settlement.expansion.local_goat(slot).unwrap();
            assert!(h.owned());
            assert_eq!(
                r.settlement
                    .count(L::GoatTrade(crate::expansion::id_for(slot))),
                1
            );
            assert_eq!(h.milk, [Milk::Empty; 2]);
            assert_eq!(
                r.settlement
                    .people
                    .get(actor)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::AcquiredGoat)
                    .count(),
                1
            );
        }
        assert!(
            paid.iter()
                .all(|(i, l)| r.settlement.logs.get(*i) == Some(l))
        );
        assert_eq!(r.settlement.flock.wool, before.flock.wool);
        assert_eq!(r.settlement.barter.salt, before.barter.salt);
        for snapshot in [&leading, &settling, &ready] {
            Snapshot::decode(snapshot)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *snapshot);
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let start = r
            .settlement
            .expansion
            .local_goat(0)
            .unwrap()
            .goat()
            .unwrap()
            .position;
        let mut moved = false;
        let mut browsing = None;
        for _ in 0..900 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let h = s.expansion.local_goat(0).unwrap();
            moved |= h.goat().unwrap().position.distance(start) > 0.5;
            if h.goat_browsing_high() && browsing.is_none() {
                browsing = Some(bytes(&mut game));
            }
            if moved && browsing.is_some() {
                break;
            }
        }
        assert!(moved);
        let browsing = browsing.expect("goat browses at different heights");
        // Both actual dairy stocks feed one ration clock. Queue different people
        // for distinct animals in the same home, not two copies of a worker.
        game.world_mut().resource_mut::<Session>().paused = true;
        let old_cow_used = game
            .world()
            .resource::<Settlement>()
            .expansion
            .local_herd(0)
            .unwrap()
            .used;
        assert!(activate_resident_chore(&mut game, a[1], "Milk own goat"));
        assert!(activate_resident_chore(&mut game, a[0], "Milk own cow"));
        assert!(activate_resident_chore(&mut game, b[1], "Milk own goat"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut milk = None;
        let mut delivered = None;
        for _ in 0..3500 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let h = s.expansion.local_goat(0).unwrap();
            if h.milk.contains(&Milk::Carried(0)) && milk.is_none() {
                milk = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion.local_goat(0).unwrap().delivered > 0 && delivered.is_none() {
                delivered = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion.local_goat(0).unwrap().used > 0
                && s.expansion.local_goat(3).unwrap().used > 0
                && s.expansion.local_herd(0).unwrap().used > old_cow_used
                && !s.expansion.herd_active(a[0])
                && !s.expansion.herd_active(a[1])
                && !s.expansion.herd_active(b[1])
            {
                break;
            }
        }
        let milk = milk.expect("real carried goat milk");
        let delivered = delivered.expect("real delivered goat milk");
        let consumed = bytes(&mut game);
        let snap = Snapshot::decode(&consumed).unwrap();
        let s = &snap.settlement;
        assert!(s.expansion.local_goat(0).unwrap().used > 0);
        assert!(s.expansion.local_goat(3).unwrap().used > 0);
        assert!(s.expansion.local_herd(0).unwrap().used > old_cow_used);
        assert!(s.expansion.valid_herds(s));
        let h = s.expansion.local_goat(0).unwrap();
        let cow = s.expansion.local_herd(0).unwrap();
        assert_eq!(
            crate::expansion::stores(&s.expansion, 3).unwrap().milk_used,
            h.used + cow.used
        );
        assert!(h.shelf().distance(cow.shelf()) > 0.8);
        if let Some(pig) = s.expansion.local_pig(0) {
            assert_eq!(pig.used, 0);
        }
        for snapshot in [&milk, &delivered, &consumed] {
            Snapshot::decode(snapshot)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *snapshot);
        }
        let mut bad = serde_json::to_value(s).unwrap();
        let goat = bad["expansion"]["herds"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|h| h["species"] == "Goat")
            .unwrap();
        goat["used"] = serde_json::json!(123);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_herds(&bad));
        // Real recurring automatic milking in each household, not free output.
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        let old_produced = h.produced;
        for _ in 0..3500 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.local_goat(0).unwrap().produced > old_produced {
                break;
            }
        }
        let renewed = bytes(&mut game);
        let s = Snapshot::decode(&renewed).unwrap().settlement;
        assert!(s.expansion.local_goat(0).unwrap().produced > old_produced);
        if let Ok(folder) = std::env::var("GOAT_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("queued", queued),
                ("leading", leading),
                ("settling", settling),
                ("ready", ready),
                ("browsing", browsing),
                ("milk", milk),
                ("delivered", delivered),
                ("consumed", consumed),
                ("renewed", renewed),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_lind_and_dairy_village_acquires_paid_pigs_without_crossing_milk_ledgers() {
        use crate::{
            dairy::Milk, inspection::activate_resident_chore, people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = std::env::var("PIG_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |path| std::fs::read(path).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let a = before.expansion.member_ids(0);
        let b = before.expansion.member_ids(3);
        // All eligible farms can reserve distinct sites around existing animals.
        let mut planned = before.expansion.clone();
        for slot in 0..planned.families.len() {
            let id = planned.member_ids(slot)[0];
            if planned.can_order_pig(id) {
                assert!(planned.order_pig(id), "no pig yard for farm {}", slot + 3);
            }
        }
        let paid: Vec<_> = before
            .logs
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                matches!(
                    l,
                    L::CowTrade(_)
                        | L::SheepTrade(_)
                        | L::PoultryTrade(_)
                        | L::MetalTrade
                        | L::EquipmentTrade
                )
            })
            .map(|(i, l)| (i, *l))
            .collect();
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(!activate_resident_chore(&mut game, a[2], "Acquire pig"));
        assert!(activate_resident_chore(&mut game, a[0], "Acquire pig"));
        assert!(activate_resident_chore(&mut game, b[0], "Acquire pig"));
        assert!(!activate_resident_chore(&mut game, a[1], "Acquire pig"));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .local_pig(0)
                .unwrap()
                .pig()
                .is_none()
        );
        assert_eq!(
            game.world().resource::<Settlement>().count(L::PigTrade(3)),
            0
        );
        // Fallback new save also exercises the reverse order: a pig before a cow
        // in the same vector, with neither animal duplicating an adult.
        if before.expansion.local_herd(0).is_none() {
            assert!(activate_resident_chore(&mut game, a[0], "Acquire cow"));
        }
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        if game.world().resource::<Settlement>().stored() < 8 {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
        }
        let mut leading = None;
        let mut settling = None;
        for i in 0..6000 {
            game.update();
            if game.world().resource::<Settlement>().stored() >= 8 {
                game.world_mut()
                    .resource_mut::<Settlement>()
                    .stop_woodland();
            }
            let s = game.world().resource::<Settlement>();
            if i % 20 == 0 {
                assert!(s.expansion.valid_herds(s));
            }
            let h = s.expansion.local_pig(0).unwrap();
            let lead = h.pig().is_some() && !h.owned();
            let settle =
                s.expansion.pig_status(a[0]) == Some("Settling the pig at its own rooting ground");
            if lead && leading.is_none() {
                assert_eq!(s.count(L::PigTrade(3)), 1);
                leading = Some(bytes(&mut game));
            }
            if settle && settling.is_none() {
                settling = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_pig(slot).is_some_and(|h| h.owned()))
                && s.expansion.local_herd(0).is_some_and(|h| h.owned())
                && !s.expansion.herd_active(a[0])
                && !s.expansion.herd_active(b[0])
            {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        let leading = leading.expect("real paid pig led from the booth");
        let settling = settling.expect("pig walks into the yard rather than teleporting");
        let ready = bytes(&mut game);
        let r = Snapshot::decode(&ready).unwrap();
        let s = &r.settlement;
        for (slot, actor) in [(0, a[0]), (3, b[0])] {
            let h = s.expansion.local_pig(slot).unwrap();
            assert!(h.owned());
            assert_eq!(s.count(L::PigTrade(crate::expansion::id_for(slot))), 1);
            assert_eq!(h.milk, [Milk::Empty; 2]);
            assert_eq!(
                s.people
                    .get(actor)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::AcquiredPig)
                    .count(),
                1
            );
        }
        assert!(
            s.expansion
                .local_pig(0)
                .unwrap()
                .pig_yard()
                .distance(s.expansion.local_pig(3).unwrap().pig_yard())
                >= 4.2
        );
        assert!(paid.iter().all(|(i, l)| s.logs.get(*i) == Some(l)));
        assert_eq!(s.flock.wool, before.flock.wool);
        assert_eq!(s.barter.salt, before.barter.salt);
        if let Some(f) = &before.remote_family {
            let next = s.remote_family.as_ref().unwrap();
            assert_eq!(next.established_year, f.established_year);
            assert!(next.farm.harvests >= f.farm.harvests);
        }
        for snapshot in [&leading, &settling, &ready] {
            Snapshot::decode(snapshot)
                .unwrap()
                .restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *snapshot);
        }
        // Rooting, moving and resting all visible and occur without F8.
        game.world_mut().resource_mut::<Session>().paused = false;
        let begin = r
            .settlement
            .expansion
            .local_pig(0)
            .unwrap()
            .pig()
            .unwrap()
            .position;
        let mut rooted = None;
        let mut resting = None;
        let mut moved = false;
        for _ in 0..1300 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let h = s.expansion.local_pig(0).unwrap();
            let p = h.pig().unwrap();
            moved |= p.position.distance(begin) > 0.5;
            if p.lower_head > 0.45 && h.pig_rooted_ground(0).is_some() && rooted.is_none() {
                rooted = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion.local_pig(0).unwrap().pig_resting() && resting.is_none() {
                resting = Some(bytes(&mut game));
            }
            if moved && rooted.is_some() && resting.is_some() {
                break;
            }
        }
        assert!(moved);
        let rooted = rooted.expect("pig roots at a real patch");
        let resting = resting.expect("pig rests between foraging");
        // Now milk the cow (even if its row follows the pig in the vector).
        game.world_mut().resource_mut::<Session>().paused = true;
        let before_milk = game
            .world()
            .resource::<Settlement>()
            .expansion
            .local_herd(0)
            .unwrap()
            .produced;
        let used_before = game
            .world()
            .resource::<Settlement>()
            .expansion
            .local_herd(0)
            .unwrap()
            .used;
        assert!(activate_resident_chore(&mut game, a[1], "Milk own cow"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2500 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let h = s.expansion.local_herd(0).unwrap();
            if h.produced > before_milk && h.used > used_before && !s.expansion.herd_active(a[1]) {
                break;
            }
        }
        let final_save = bytes(&mut game);
        let result = Snapshot::decode(&final_save).unwrap();
        let s = &result.settlement;
        assert!(s.expansion.local_herd(0).unwrap().produced > before_milk);
        assert!(s.expansion.local_herd(0).unwrap().used > used_before);
        assert_eq!(s.expansion.local_pig(0).unwrap().used, 0);
        assert!(s.expansion.valid_herds(s));
        let mut bad = serde_json::to_value(s).unwrap();
        let herds = bad["expansion"]["herds"].as_array_mut().unwrap();
        let pig = herds.iter_mut().find(|h| h["species"] == "Pig").unwrap();
        pig["milk"][0] = serde_json::json!({"Pantry":0});
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_herds(&bad));
        if let Ok(folder) = std::env::var("PIG_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("queued", queued),
                ("leading", leading),
                ("settling", settling),
                ("ready", ready),
                ("rooting", rooted),
                ("resting", resting),
                ("final", final_save),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_water_and_animal_farms_buy_cows_and_feed_their_own_homes() {
        use crate::{
            dairy::Milk, expansion::herds::VESSELS, inspection::activate_resident_chore,
            people::DeedKind, simulation::LogLocation as L,
        };
        let old = if let Ok(path) = std::env::var("COW_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            ten_house_fixture()
        };
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let b = Snapshot::decode(&old).unwrap();
        let initial = b.settlement.clone();
        // Reservation-only check: multiple additional pastures may coexist
        // with the actual older hens/sheep and fixed well, without granting cows.
        let mut planned = initial.expansion.clone();
        for slot in 0..planned.families.len() {
            let id = planned.member_ids(slot)[0];
            if planned.can_order_cow(id) {
                assert!(
                    planned.order_cow(id),
                    "no independent cow site for farm {}",
                    slot + 3
                );
            }
        }
        let a = b.settlement.expansion.member_ids(0);
        let c = b.settlement.expansion.member_ids(3);
        assert!(b.settlement.expansion.local_herd(0).is_none());
        let old_paid: Vec<_> = b
            .settlement
            .logs
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                matches!(
                    l,
                    L::PoultryTrade(_) | L::SheepTrade(_) | L::MetalTrade | L::EquipmentTrade
                )
            })
            .map(|(i, l)| (i, *l))
            .collect();
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(!activate_resident_chore(&mut game, a[2], "Acquire cow"));
        assert!(activate_resident_chore(&mut game, a[0], "Acquire cow"));
        assert!(activate_resident_chore(&mut game, c[0], "Acquire cow"));
        assert!(!activate_resident_chore(&mut game, a[1], "Acquire cow"));
        let queued = bytes(&mut game);
        assert!(game.world().resource::<Settlement>().count(L::CowTrade(3)) == 0);
        // The real post-well winter save has only one stored log left.
        // Replenish actual surplus, never fabricate a payment or take a reserve.
        game.world_mut().resource_mut::<Session>().paused = false;
        if game.world().resource::<Settlement>().stored() < 8 {
            game.world_mut()
                .resource_mut::<Settlement>()
                .toggle_woodland();
        }
        let mut leading = None;
        let mut settling = None;
        for i in 0..4500 {
            game.update();
            if game.world().resource::<Settlement>().stored() >= 8 {
                game.world_mut()
                    .resource_mut::<Settlement>()
                    .stop_woodland();
            }
            let s = game.world().resource::<Settlement>();
            if i % 20 == 0 {
                assert!(s.expansion.valid_herds(s));
            }
            let h0 = s.expansion.local_herd(0).unwrap();
            let lead = h0.cow().is_some() && !h0.owned();
            let at_yard =
                s.expansion.herd_status(a[0]) == Some("Settling the cow at its new grazing patch");
            let ready = [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_herd(slot).is_some_and(|h| h.owned()))
                && !s.expansion.herd_active(a[0])
                && !s.expansion.herd_active(c[0]);
            if (at_yard && settling.is_none()) || (lead && leading.is_none()) {
                assert_eq!(s.count(L::CowTrade(3)), 1);
                let data = bytes(&mut game);
                if at_yard && settling.is_none() {
                    settling = Some(data.clone());
                }
                if lead && leading.is_none() {
                    leading = Some(data);
                }
            }
            if ready {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        let settling = settling.expect("paid cow actually walks into its first patch");
        let leading = leading.expect("real paid cow led by named adult");
        let s = game.world().resource::<Settlement>();
        assert!(s.expansion.valid_herds(s));
        for (slot, actor) in [(0, a[0]), (3, c[0])] {
            let h = s.expansion.local_herd(slot).unwrap();
            assert!(h.owned());
            assert_eq!(s.count(L::CowTrade(crate::expansion::id_for(slot))), 1);
            assert_eq!(
                s.people
                    .get(actor)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::AcquiredCow)
                    .count(),
                1
            );
        }
        assert!(old_paid.iter().all(|(i, l)| s.logs.get(*i) == Some(l)));
        let ready = bytes(&mut game);
        let mut restored = smithy_app();
        Snapshot::decode(&leading)
            .unwrap()
            .restore(restored.world_mut());
        restored.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut restored), leading);
        Snapshot::decode(&settling)
            .unwrap()
            .restore(restored.world_mut());
        restored.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut restored), settling);

        // A cow grazes with real stopped and moving phases, not an idle spin.
        let mut grazing = smithy_app();
        Snapshot::decode(&ready)
            .unwrap()
            .restore(grazing.world_mut());
        grazing.world_mut().resource_mut::<Session>().paused = false;
        let start = grazing
            .world()
            .resource::<Settlement>()
            .expansion
            .local_herd(0)
            .unwrap()
            .cow()
            .unwrap()
            .position;
        let mut moved = false;
        let mut grazed = false;
        for _ in 0..320 {
            grazing.update();
            let s = grazing.world().resource::<Settlement>();
            let cow = s.expansion.local_herd(0).unwrap().cow().unwrap();
            moved |= cow.position.distance(start) > 0.5;
            grazed |= cow.lower_head > 0.4 && cow.step == 0.;
        }
        assert!(moved && grazed);

        Snapshot::decode(&ready).unwrap().restore(game.world_mut());
        assert!(!activate_resident_chore(&mut game, a[2], "Milk own cow"));
        assert!(activate_resident_chore(&mut game, a[1], "Milk own cow"));
        assert!(activate_resident_chore(&mut game, c[1], "Milk own cow"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut mid = None;
        let mut held = None;
        for i in 0..1600 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if i % 20 == 0 {
                assert!(s.expansion.valid_herds(s));
            }
            let h = s.expansion.local_herd(0).unwrap();
            if crate::settlers::pose(s, a[1]).unwrap().activity == "Milking the household cow" {
                let p = h.cow().unwrap();
                assert_eq!(p.step, 0.);
                if let Some(q) = held {
                    assert_eq!(p.position, q);
                } else {
                    held = Some(p.position);
                }
            }
            let carried = h.milk.contains(&Milk::Carried(0)) && h.delivered == 0;
            let done = [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_herd(slot).unwrap().delivered == 1)
                && !s.expansion.herd_active(a[1])
                && !s.expansion.herd_active(c[1]);
            if carried && mid.is_none() {
                assert_eq!(h.pantry(), 0);
                assert!(h.vessel_pose(0).is_some_and(|(_, full)| full));
                mid = Some(bytes(&mut game));
            }
            if done {
                break;
            }
        }
        assert!(held.is_some());
        let mid = mid.expect("same full milk vessel is carried");
        let s = game.world().resource::<Settlement>();
        for (slot, actor) in [(0, a[1]), (3, c[1])] {
            let h = s.expansion.local_herd(slot).unwrap();
            assert_eq!(h.produced, 1);
            assert_eq!(h.delivered, 1);
            assert_eq!(h.used + h.pantry() as u64, 1);
            assert_eq!(
                s.people
                    .get(actor)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::BroughtOwnMilk)
                    .count(),
                1
            );
        }
        let delivered = bytes(&mut game);
        Snapshot::decode(&mid)
            .unwrap()
            .restore(restored.world_mut());
        restored.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut restored), mid);
        assert!(activate_resident_chore(&mut restored, a[1], "Fetch water"));
        assert!(
            restored
                .world()
                .resource::<Settlement>()
                .expansion
                .herd_active(a[1])
        );
        restored.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..1000 {
            restored.update();
            if restored
                .world()
                .resource::<Settlement>()
                .expansion
                .local_herd(0)
                .unwrap()
                .delivered
                == 1
            {
                break;
            }
        }
        assert_eq!(
            restored
                .world()
                .resource::<Settlement>()
                .expansion
                .local_herd(0)
                .unwrap()
                .delivered,
            1
        );

        // Own milk is consumed by the existing single household ration clock.
        for _ in 0..1800 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_herd(slot).unwrap().used == 1)
            {
                break;
            }
        }
        let s = game.world().resource::<Settlement>();
        for slot in [0, 3] {
            let h = s.expansion.local_herd(slot).unwrap();
            assert_eq!(h.used, 1);
            assert_eq!(h.pantry(), 0);
            assert_eq!(
                crate::expansion::stores(&s.expansion, crate::expansion::id_for(slot))
                    .unwrap()
                    .milk_used,
                1
            );
        }
        assert!(old_paid.iter().all(|(i, l)| s.logs.get(*i) == Some(l)));
        for slot in 0..initial.expansion.families.len() {
            if let Some(before) = initial.expansion.water_home(slot) {
                let after = s
                    .expansion
                    .water_home(slot)
                    .expect("old well ledger retained");
                assert!(after.delivered >= before.delivered && after.used >= before.used);
            }
        }
        let consumed = bytes(&mut game);
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        for _ in 0..2200 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if [0, 3]
                .into_iter()
                .all(|slot| s.expansion.local_herd(slot).unwrap().produced > 1)
            {
                break;
            }
        }
        let s = game.world().resource::<Settlement>();
        for slot in [0, 3] {
            let h = s.expansion.local_herd(slot).unwrap();
            assert!(h.produced > 1);
            assert!(h.pantry() <= VESSELS);
        }
        assert!(s.expansion.valid_herds(s) && s.expansion.valid_water(s));
        let renewed = bytes(&mut game);
        let snap = Snapshot::decode(&ready).unwrap();
        let mut bad = serde_json::to_value(&snap.settlement).unwrap();
        bad["expansion"]["herds"][0]["payment"] = bad["expansion"]["herds"][1]["payment"].clone();
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_herds(&bad));
        if let Ok(dir) = std::env::var("COW_FIXTURES") {
            for (file, payload) in [
                ("old.json", old),
                ("queued.json", queued),
                ("leading.json", leading),
                ("settling.json", settling),
                ("ready.json", ready),
                ("milk.json", mid),
                ("delivered.json", delivered),
                ("consumed.json", consumed),
                ("renewed.json", renewed),
            ] {
                std::fs::write(std::path::Path::new(&dir).join(file), payload).unwrap();
            }
        }
    }

    #[test]
    fn second_home_water_keeps_children_moving_and_carries_infant_through_birth() {
        use crate::{
            calendar::Season,
            expansion::water::{FIRST_HOME, SECOND_HOME},
            inspection::activate_resident_chore as click,
            people::DeedKind,
            settlers::{
                self, HOME_TWO_BORN as BABY, HOME_TWO_ELDER as CHILD, HOME_TWO_PARTNER as MOTHER,
            },
        };
        let mut game = smithy_app();
        if let Ok(path) = std::env::var("SECOND_WATER_OLD") {
            let old = std::fs::read(path).unwrap();
            Snapshot::decode(&old).unwrap().restore(game.world_mut());
            assert_eq!(bytes(&mut game), old);
        } else {
            *game.world_mut().resource_mut::<Settlement>() = Settlement::playable();
            assert!(!click(&mut game, MOTHER, "Fetch water"));
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.household_routine = false;
                s.order_homestead();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
            }
            game.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..8000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.homestead.complete && !s.homestead.invited {
                    s.order_homestead();
                }
                if s.homestead.arrived
                    && s.calendar.season() == Season::Winter
                    && s.calendar.remaining() < 7.
                {
                    break;
                }
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        let old = bytes(&mut game);
        let s = Snapshot::decode(&old).unwrap().settlement;
        assert!(s.homestead.arrived && s.people.get(BABY).is_none());
        assert!(s.homestead.family.is_some());
        assert!(s.expansion.water_home(SECOND_HOME).is_none());
        assert!(!click(&mut game, CHILD, "Fetch water"));
        assert!(!click(&mut game, BABY, "Fetch water"));
        assert!(click(&mut game, MOTHER, "Fetch water"));
        assert!(click(&mut game, crate::dairy::MILKER, "Fetch water"));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut initial = None;
        let mut child_start = None;
        let mut child_moved = false;
        let mut newborn = None;
        let mut full = None;
        let mut delivered = None;
        for _ in 0..2200 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            let yard = s.homestead.family.as_ref().unwrap();
            if s.expansion.water_active(MOTHER) {
                let rest = yard.pose(0).position;
                let origin = *initial.get_or_insert(rest);
                assert_eq!(rest, origin);
                let child = settlers::pose(s, CHILD).unwrap().position;
                child_moved |= child.distance(*child_start.get_or_insert(child)) > 0.4;
                let mother = settlers::pose(s, MOTHER).unwrap();
                assert_eq!(mother.scale, 1.);
                if s.people.get(BABY).is_some() {
                    let child = settlers::carried_child(s).unwrap();
                    assert!(settlers::pose(s, BABY).is_none());
                    let at = Vec2::new(child.translation.x, child.translation.z);
                    assert!(at.distance(mother.position) < 0.4);
                    if newborn.is_none() {
                        newborn = Some(bytes(&mut game));
                    }
                }
            }
            let s = game.world().resource::<Settlement>();
            if full.is_none()
                && s.expansion
                    .water_home(SECOND_HOME)
                    .is_some_and(|h| h.drawn == 1 && h.delivered == 0)
            {
                assert!(s.expansion.water_vessel(SECOND_HOME, 0).unwrap().1);
                assert_eq!(s.expansion.water_home(SECOND_HOME).unwrap().stored(), 0);
                full = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion
                .water_home(SECOND_HOME)
                .is_some_and(|h| h.delivered == 1)
                && !s.expansion.water_active(MOTHER)
                && !s.expansion.water_active(crate::dairy::MILKER)
            {
                assert!(s.expansion.water_home(FIRST_HOME).unwrap().delivered >= 1);
                assert_eq!(
                    settlers::pose(s, MOTHER).unwrap().position,
                    initial.unwrap()
                );
                delivered = Some(bytes(&mut game));
                break;
            }
        }
        assert!(child_moved);
        let newborn = newborn.expect("actual birth during active water trip");
        let full = full.expect("actual filled H2 vessel");
        let delivered = delivered.expect("both actual buckets delivered");
        for saved in [&queued, &newborn, &full, &delivered] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        let s = game.world().resource::<Settlement>();
        assert_eq!(
            s.people
                .get(MOTHER)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BroughtWaterHome)
                .count(),
            1
        );
        assert!(s.people.get(BABY).is_some());
        assert!(settlers::carried_child(s).is_some());
        let mut invalid =
            serde_json::to_value(Snapshot::decode(&full).unwrap().settlement).unwrap();
        let water = invalid["expansion"]["water"].as_array_mut().unwrap();
        let second = water.iter_mut().find(|h| h["slot"] == SECOND_HOME).unwrap();
        second["trip"]["actor"] = serde_json::json!(CHILD);
        let invalid: Settlement = serde_json::from_value(invalid).unwrap();
        assert!(!invalid.expansion.valid_water(&invalid));
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2500 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            if s.expansion
                .water_home(SECOND_HOME)
                .is_some_and(|h| h.delivered > 1 && h.used > 0)
            {
                break;
            }
        }
        let s = game.world().resource::<Settlement>();
        assert!(
            s.expansion
                .water_home(SECOND_HOME)
                .is_some_and(|h| h.delivered > 1 && h.used > 0)
        );
        let renewed = bytes(&mut game);
        if let Ok(folder) = std::env::var("SECOND_WATER_FIXTURES") {
            for (file, data) in [
                ("old", old),
                ("queued", queued),
                ("newborn", newborn),
                ("full", full),
                ("delivered", delivered),
                ("renewed", renewed),
            ] {
                std::fs::write(format!("{folder}/{file}.json"), data).unwrap();
            }
        }
    }

    #[test]
    fn second_home_water_restores_old_infant_and_existing_well_trips() {
        use crate::{
            expansion::water::SECOND_HOME,
            inspection::activate_resident_chore as click,
            settlers::{self, HOME_TWO_BORN as BABY, HOME_TWO_PARTNER as MOTHER},
        };
        let old = std::env::var("SECOND_WATER_COMBINED_OLD")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        let prior = Snapshot::decode(&bytes(&mut game)).unwrap().settlement;
        assert!(prior.homestead.arrived);
        assert!(prior.expansion.water_home(SECOND_HOME).is_none());
        let was_infant = settlers::carried_child(&prior).is_some();
        let prior_trips = prior.expansion.well_summary().1;
        if prior_trips == 0
            && let Some(slot) = prior
                .expansion
                .families
                .iter()
                .position(|f| f.phase == crate::expansion::Phase::Settled)
        {
            let partner = prior.expansion.member_ids(slot)[1];
            assert!(click(&mut game, partner, "Fetch water"));
        }
        assert!(click(&mut game, MOTHER, "Fetch water"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut joint = None;
        for _ in 0..3500 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            if s.expansion.water_active(MOTHER) && joint.is_none() {
                if was_infant {
                    assert!(settlers::pose(s, BABY).is_none());
                    let child = settlers::carried_child(s).unwrap();
                    let at = Vec2::new(child.translation.x, child.translation.z);
                    assert!(at.distance(settlers::pose(s, MOTHER).unwrap().position) < 0.4);
                }
                if prior_trips > 0 {
                    assert!(s.expansion.well_summary().1 > 1);
                }
                joint = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion
                .water_home(SECOND_HOME)
                .is_some_and(|h| h.delivered == 1)
                && s.expansion.well_summary().1 == 0
            {
                break;
            }
        }
        let joint = joint.expect("actual second-home trip");
        let s = game.world().resource::<Settlement>();
        assert_eq!(s.expansion.water_home(SECOND_HOME).unwrap().delivered, 1);
        assert_eq!(s.expansion.well_summary().1, 0);
        for slot in 0..SECOND_HOME {
            if let Some(old) = prior.expansion.water_home(slot) {
                let new = s.expansion.water_home(slot).unwrap();
                assert!(
                    new.delivered >= old.delivered
                        && new.drawn >= old.drawn
                        && new.used >= old.used
                );
            }
        }
        assert_eq!(
            serde_json::to_value(&s.expansion.visits).unwrap(),
            serde_json::to_value(&prior.expansion.visits).unwrap()
        );
        for (i, l) in prior.logs.iter().enumerate() {
            if matches!(
                l,
                crate::simulation::LogLocation::CowTrade(_)
                    | crate::simulation::LogLocation::PoultryTrade(_)
                    | crate::simulation::LogLocation::SheepTrade(_)
                    | crate::simulation::LogLocation::PigTrade(_)
                    | crate::simulation::LogLocation::GoatTrade(_)
                    | crate::simulation::LogLocation::GooseTrade(_)
            ) {
                assert_eq!(s.logs[i], *l);
            }
        }
        let delivered = bytes(&mut game);
        for saved in [&joint, &delivered] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        if let Ok(folder) = std::env::var("SECOND_WATER_COMBINED_FIXTURES") {
            for (file, data) in [("old", old), ("joint", joint), ("delivered", delivered)] {
                std::fs::write(format!("{folder}/{file}.json"), data).unwrap();
            }
        }
    }

    #[test]
    fn founding_milker_fetches_real_water_before_second_house_and_finishes_each_cargo() {
        use crate::{
            dairy::{Chore, MILKER},
            expansion::water::FIRST_HOME,
            inspection::activate_resident_chore as click,
            people::DeedKind,
        };
        let mut game = smithy_app();
        if let Ok(path) = std::env::var("FOUNDING_WATER_EARLY_OLD") {
            let old = std::fs::read(path).unwrap();
            Snapshot::decode(&old).unwrap().restore(game.world_mut());
            assert_eq!(bytes(&mut game), old);
        } else {
            *game.world_mut().resource_mut::<Settlement>() = Settlement::playable();
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        let old = bytes(&mut game);
        let before = Snapshot::decode(&old).unwrap();
        assert!(!before.settlement.homestead.arrived);
        assert!(before.settlement.expansion.water_home(FIRST_HOME).is_none());
        assert!(!click(&mut game, crate::poultry::CHILD, "Fetch water"));
        assert!(click(&mut game, MILKER, "Milk a cow"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..1200 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .dairy
                .as_ref()
                .unwrap()
                .milker
                .phase
                == Chore::Back
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert_eq!(
            game.world()
                .resource::<Settlement>()
                .dairy
                .as_ref()
                .unwrap()
                .milker
                .phase,
            Chore::Back
        );
        let first_milk = bytes(&mut game);
        assert!(click(&mut game, MILKER, "Fetch water"));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .water_queued(MILKER)
        );
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut filled = None;
        let mut exited = false;
        for _ in 0..1800 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            let d = s.dairy.as_ref().unwrap();
            if s.expansion.water_active(MILKER) {
                assert_eq!(d.milker.phase, Chore::Inside);
                assert!(d.delivered >= 1);
                exited |= s.expansion.water_pose(MILKER).unwrap().activity
                    == "Leaving the longhouse for the well";
            }
            if s.expansion
                .water_home(FIRST_HOME)
                .is_some_and(|h| h.drawn == 1 && h.delivered == 0)
            {
                assert!(
                    s.expansion
                        .water_vessel(FIRST_HOME, 0)
                        .is_some_and(|(_, full)| full)
                );
                assert_eq!(
                    crate::settlers::pose(s, MILKER).unwrap().activity,
                    "Carrying a full water bucket home"
                );
                filled = Some(bytes(&mut game));
                break;
            }
        }
        assert!(exited);
        let filled = filled.expect("real water bucket at the well after milking");
        Snapshot::decode(&filled).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), filled);
        let d = game
            .world()
            .resource::<Settlement>()
            .dairy
            .as_ref()
            .unwrap();
        let delivered_before = d.delivered;
        assert!(click(&mut game, MILKER, "Milk a cow"));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .water_active(MILKER)
        );
        assert!(
            game.world()
                .resource::<Settlement>()
                .dairy
                .as_ref()
                .unwrap()
                .trip_queued()
        );
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut water_home = None;
        for _ in 0..2000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            let d = s.dairy.as_ref().unwrap();
            if s.expansion.water_active(MILKER) {
                assert_eq!(d.milker.phase, Chore::Inside);
            }
            if water_home.is_none() && s.expansion.water_home(FIRST_HOME).unwrap().stored() == 1 {
                water_home = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if s.dairy.as_ref().unwrap().delivered > delivered_before
                && s.expansion.water_home(FIRST_HOME).unwrap().used >= 1
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let end = bytes(&mut game);
        let s = Snapshot::decode(&end).unwrap().settlement;
        assert!(!s.homestead.arrived);
        assert!(s.dairy.as_ref().unwrap().delivered > delivered_before);
        let h = s.expansion.water_home(FIRST_HOME).unwrap();
        assert_eq!(h.drawn, 1);
        assert_eq!(h.delivered, 1);
        assert_eq!(h.used, 1);
        assert!(
            s.people
                .get(MILKER)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BroughtWaterHome)
                .count()
                == 1
        );
        assert!(s.expansion.water_home(0).is_none());
        let water_home = water_home.expect("actual first-home pantry vessel");
        for saved in [&first_milk, &queued, &water_home, &end] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        let mut bad = serde_json::to_value(Snapshot::decode(&filled).unwrap().settlement).unwrap();
        bad["expansion"]["water"][0]["trip"]["actor"] = serde_json::json!(4);
        let invalid: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!invalid.expansion.valid_water(&invalid));
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2400 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .water_home(FIRST_HOME)
                .unwrap()
                .delivered
                > 1
            {
                break;
            }
        }
        let s = game.world().resource::<Settlement>();
        assert!(s.expansion.water_home(FIRST_HOME).unwrap().delivered > 1);
        assert!(s.expansion.valid_water(s));
        let renewed = bytes(&mut game);
        if let Ok(folder) = std::env::var("FOUNDING_WATER_FIXTURES") {
            for (file, data) in [
                ("old", old),
                ("milk", first_milk),
                ("filled", filled),
                ("queued", queued),
                ("delivered", water_home),
                ("consumed", end),
                ("renewed", renewed),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{file}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn founding_water_joins_existing_migrant_queue_without_replacing_old_records() {
        use crate::{
            dairy::{Chore, MILKER},
            expansion::water::FIRST_HOME,
            inspection::activate_resident_chore as click,
        };
        let old = std::env::var("FOUNDING_WATER_OLD")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        // Fallback fixture predates the original optional dairy. Authentic
        // migration fixtures use old-version playable settlements with dairy.
        if game.world().resource::<Settlement>().dairy.is_none() {
            game.world_mut()
                .resource_mut::<Settlement>()
                .establish_yard();
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        let baseline = bytes(&mut game);
        let prior = Snapshot::decode(&baseline).unwrap().settlement;
        let partner = prior.expansion.member_ids(0)[1];
        assert!(prior.expansion.water_home(FIRST_HOME).is_none());
        assert!(click(&mut game, MILKER, "Fetch water"));
        assert!(click(&mut game, partner, "Fetch water"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let (mut joint, mut filled) = (None, None);
        for _ in 0..2400 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            if s.expansion.water_active(MILKER) {
                assert_eq!(s.dairy.as_ref().unwrap().milker.phase, Chore::Inside);
            }
            if joint.is_none()
                && s.expansion.water_active(MILKER)
                && s.expansion.water_active(partner)
            {
                joint = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if filled.is_none()
                && s.expansion
                    .water_home(FIRST_HOME)
                    .is_some_and(|h| h.drawn > h.delivered)
            {
                filled = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if !s.expansion.water_active(MILKER)
                && !s.expansion.water_active(partner)
                && s.expansion
                    .water_home(FIRST_HOME)
                    .is_some_and(|h| h.delivered == 1)
                && s.expansion.water_home(0).is_some_and(|h| {
                    h.delivered > prior.expansion.water_home(0).map_or(0, |h| h.delivered)
                })
            {
                break;
            }
        }
        let joint = joint.expect("actual two named concurrent trips");
        let filled = filled.expect("founding bucket drawn");
        game.world_mut().resource_mut::<Session>().paused = true;
        let delivered = bytes(&mut game);
        let s = Snapshot::decode(&delivered).unwrap().settlement;
        assert_eq!(s.expansion.water_home(FIRST_HOME).unwrap().delivered, 1);
        assert!(
            s.expansion.water_home(0).unwrap().delivered
                > prior.expansion.water_home(0).map_or(0, |h| h.delivered)
        );
        assert_eq!(
            serde_json::to_value(&s.expansion.visits).unwrap(),
            serde_json::to_value(&prior.expansion.visits).unwrap()
        );
        for (i, l) in prior.logs.iter().enumerate() {
            if matches!(
                l,
                crate::simulation::LogLocation::CowTrade(_)
                    | crate::simulation::LogLocation::PoultryTrade(_)
                    | crate::simulation::LogLocation::SheepTrade(_)
                    | crate::simulation::LogLocation::PigTrade(_)
                    | crate::simulation::LogLocation::GoatTrade(_)
                    | crate::simulation::LogLocation::GooseTrade(_)
            ) {
                assert_eq!(s.logs[i], *l);
            }
        }
        for saved in [&joint, &filled, &delivered] {
            Snapshot::decode(saved).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *saved);
        }
        if let Ok(folder) = std::env::var("FOUNDING_WATER_COMBINED_FIXTURES") {
            for (file, data) in [
                ("old", old),
                ("joint", joint),
                ("filled", filled),
                ("delivered", delivered),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{file}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_farmsteads_fetch_real_water_automatically_and_manually_without_duplicate_actors() {
        use crate::{
            expansion::water::CAPACITY, inspection::activate_resident_chore, people::DeedKind,
        };
        let old = if let Ok(path) = std::env::var("WELL_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            seven_home_smithy_fixture()
        };
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let b = Snapshot::decode(&old).unwrap();
        let [_, inga, child] = b.settlement.expansion.member_ids(0);
        let [_, alva, _] = b.settlement.expansion.member_ids(1);
        assert!(b.settlement.expansion.water_home(0).is_none());
        assert!(!activate_resident_chore(&mut game, child, "Fetch water"));
        assert!(!activate_resident_chore(
            &mut game,
            b.settlement.expansion.member_ids(0)[0],
            "Fetch water"
        ));
        let mut manual = smithy_app();
        Snapshot::decode(&old).unwrap().restore(manual.world_mut());
        manual
            .world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        assert!(activate_resident_chore(&mut manual, inga, "Fetch water"));
        assert!(activate_resident_chore(&mut manual, alva, "Fetch water"));
        // Actual UI orders are queued while paused, never create water.
        assert_eq!(
            manual
                .world()
                .resource::<Settlement>()
                .expansion
                .well_summary(),
            (0, 0, 0)
        );
        manual.world_mut().resource_mut::<Session>().paused = false;
        let mut mid = None;
        for _ in 0..1800 {
            manual.update();
            let s = manual.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            let done = [0, 1].into_iter().all(|slot| {
                s.expansion
                    .water_home(slot)
                    .is_some_and(|h| h.delivered == 1)
            }) && !s.expansion.water_active(inga)
                && !s.expansion.water_active(alva);
            if mid.is_none()
                && s.expansion
                    .water_home(0)
                    .is_some_and(|h| h.drawn == 1 && h.delivered == 0)
            {
                let pose = crate::settlers::pose(s, inga).unwrap();
                assert_eq!(pose.activity, "Carrying a full water bucket home");
                assert!(s.expansion.water_vessel(0, 0).is_some_and(|(_, full)| full));
                assert_eq!(s.expansion.water_home(0).unwrap().stored(), 0);
                mid = Some(bytes(&mut manual));
            }
            if done {
                break;
            }
        }
        let mid = mid.expect("same filled bucket in transit");
        let s = manual.world().resource::<Settlement>();
        for slot in 0..2 {
            let h = s.expansion.water_home(slot).unwrap();
            assert_eq!(h.drawn, 1);
            assert_eq!(h.delivered, 1);
            assert_eq!(h.delivered, h.used + h.stored() as u64);
            let id = s.expansion.member_ids(slot)[1];
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::BroughtWaterHome)
                    .count(),
                1
            );
        }
        assert!(s.expansion.water_home(2).is_none());
        // Paid material identities remain where they were in the legacy
        // tools/equipment and animal-trade ledgers.
        for (i, location) in b.settlement.logs.iter().enumerate() {
            if matches!(
                location,
                crate::simulation::LogLocation::EquipmentTrade
                    | crate::simulation::LogLocation::MetalTrade
                    | crate::simulation::LogLocation::PoultryTrade(_)
                    | crate::simulation::LogLocation::SheepTrade(_)
            ) {
                assert_eq!(s.logs.get(i), Some(location));
            }
        }
        let manual_done = bytes(&mut manual);
        Snapshot::decode(&mid).unwrap().restore(manual.world_mut());
        manual.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut manual), mid);
        // A user job ordered during the filled return does not replace the
        // physical bucket or owner. Other work waits until the delivery ends.
        assert!(activate_resident_chore(&mut manual, inga, "Bring firewood"));
        let s = manual.world().resource::<Settlement>();
        assert!(s.expansion.water_active(inga));
        assert!(s.expansion.water_vessel(0, 0).is_some_and(|(_, full)| full));
        manual.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..1400 {
            manual.update();
            let s = manual.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            if s.expansion.water_home(0).unwrap().delivered == 1 && !s.expansion.water_active(inga)
            {
                break;
            }
        }
        assert_eq!(
            manual
                .world()
                .resource::<Settlement>()
                .expansion
                .water_home(0)
                .unwrap()
                .delivered,
            1
        );

        // Automatic trips for multiple actual partners, with no new entities or
        // adult chores for children. Shut off F8 while work is underway.
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut automatic = None;
        let mut saw_queue = false;
        for _ in 0..1000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            let (_, trips, waiting) = s.expansion.well_summary();
            saw_queue |= waiting > 0;
            if trips >= 2
                && saw_queue
                && s.expansion
                    .water_home(0)
                    .is_some_and(|h| h.drawn > h.delivered)
            {
                automatic = Some(bytes(&mut game));
                break;
            }
        }
        let automatic = automatic.expect("actual concurrent trips and queue with a filled vessel");
        let a = Snapshot::decode(&automatic).unwrap();
        assert!(a.settlement.expansion.well_summary().1 >= 2);
        let expected_people = a.settlement.people.get(inga).unwrap().name.clone();
        let mut restored = smithy_app();
        a.restore(restored.world_mut());
        restored.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut restored), automatic);
        restored
            .world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        restored.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..2400 {
            restored.update();
            let s = restored.world().resource::<Settlement>();
            assert!(s.expansion.valid_water(s));
            if s.expansion.well_summary().1 == 0 {
                break;
            }
        }
        let s = restored.world().resource::<Settlement>();
        assert_eq!(s.expansion.well_summary().1, 0);
        assert_eq!(s.people.get(inga).unwrap().name, expected_people);
        let draws = s.expansion.well_summary().0;
        assert!(draws >= 2);
        let finished = bytes(&mut restored);
        for _ in 0..500 {
            restored.update();
        }
        let s = restored.world().resource::<Settlement>();
        assert_eq!(s.expansion.well_summary().0, draws);
        assert!(s.expansion.water_home(0).unwrap().used >= 1);
        assert!(s.expansion.water_home(0).unwrap().stored() <= CAPACITY);
        assert_eq!(s.expansion.well_summary().1, 0);
        let consumed = bytes(&mut restored);
        restored
            .world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        for _ in 0..1000 {
            restored.update();
            if restored
                .world()
                .resource::<Settlement>()
                .expansion
                .well_summary()
                .0
                > draws
            {
                break;
            }
        }
        assert!(
            restored
                .world()
                .resource::<Settlement>()
                .expansion
                .well_summary()
                .0
                > draws
        );
        let bad = Snapshot::decode(&automatic).unwrap();
        let mut json = serde_json::to_value(&bad.settlement).unwrap();
        let bucket = &mut json["expansion"]["water"][0]["drawn"];
        *bucket = serde_json::json!(bucket.as_u64().unwrap() + 1);
        let invalid: Settlement = serde_json::from_value(json).unwrap();
        assert!(!invalid.expansion.valid_water(&invalid));

        if let Ok(dir) = std::env::var("WELL_FIXTURES") {
            for (file, payload) in [
                ("old.json", old),
                ("manual-mid.json", mid),
                ("manual-done.json", manual_done),
                ("auto-mid.json", automatic),
                ("finished.json", finished),
                ("consumed.json", consumed),
            ] {
                std::fs::write(std::path::Path::new(&dir).join(file), payload).unwrap();
            }
        }
    }

    #[test]
    fn independent_lind_family_works_with_player_routines_off_and_survives_reload() {
        use crate::{
            farming::GrainLocation,
            inspection::{Inspection, Subject},
            remote_farm::family::{GROWER, MEMBERS},
        };
        let old = if let Ok(path) = std::env::var("LIND_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            ten_house_fixture()
        };
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        // The fallback is a newly generated save on this version, the real previous
        // main fixture has no independent state at all until simulation resumes.
        let prior_harvests = before.remote_family.as_ref().map_or(0, |f| f.farm.harvests);
        let identities = before.additional_residents().collect::<Vec<_>>();
        let export = |name: &str, data: &[u8]| {
            if let Ok(folder) = std::env::var("LIND_FIXTURES") {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        };
        export("old", &old);
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        let mut delivered = None;
        for _ in 0..11000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let f = s.remote_family.as_ref().unwrap();
            assert!(
                f.valid(s.calendar.year, &s.expansion.tax_sources()),
                "{f:?}"
            );
            assert!(MEMBERS.iter().all(
                |id| s.people.get(*id).is_none() && !s.additional_residents().any(|p| p == *id)
            ));
            if f.farm.harvests > prior_harvests
                && f.carrying(GROWER)
                && f.farm.count(GrainLocation::Carried) == 1
                && carried.is_none()
            {
                carried = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let f = s.remote_family.as_ref().unwrap();
            if f.farm.harvests > prior_harvests && f.pantry() >= 2 && carried.is_some() {
                delivered = Some(bytes(&mut game));
                break;
            }
        }
        let carried = carried.expect("real grain transport");
        let delivered = delivered.expect("real pantry delivery");
        export("carried", &carried);
        export("delivered", &delivered);
        Snapshot::decode(&carried)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.world_mut().resource_mut::<Inspection>().subject =
            Some(Subject::RemoteResident(GROWER));
        game.update();
        assert_eq!(bytes(&mut game), carried);
        assert!(!crate::inspection::activate_resident_chore(
            &mut game,
            GROWER,
            "Cut timber / pause"
        ));
        Snapshot::decode(&delivered)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), delivered);
        let after = Snapshot::decode(&delivered).unwrap().settlement;
        assert!(identities.iter().all(|id| after.people.get(*id).is_some()));
        assert_eq!(after.flock.wool, before.flock.wool);
        assert_eq!(after.barter.salt, before.barter.salt);
        assert!(after.remote_family.as_ref().unwrap().pantry() >= 2);
    }
    #[test]
    fn older_world_gains_alva_without_changing_lind_history_or_player_ownership() {
        use crate::{
            farming::GrainLocation as G,
            inspection::{Inspection, Subject},
            remote_farm::{
                Site,
                family::{SECOND_GROWER, SECOND_MEMBERS},
            },
        };
        let old = std::env::var("ALVA_OLD_SAVE")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let lind = before.remote_family.as_ref().unwrap();
        let old_visit = serde_json::to_value(&before.expansion.visits).unwrap();
        let old_gifts = serde_json::to_value(&lind.gifts).unwrap();
        let old_tax = before.expansion.tax_sources();
        let old_harvests = before
            .second_remote_family
            .as_ref()
            .map_or(0, |f| f.farm.harvests);
        let old_meals = before.second_remote_family.as_ref().map_or(0, |f| f.meals);
        let original_people = before.additional_residents().collect::<Vec<_>>();
        let export = |name: &str, data: &[u8]| {
            if let Ok(folder) = std::env::var("ALVA_FIXTURES") {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        };
        export("old", &old);
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carrying = None;
        let mut delivered = None;
        let mut consumed = None;
        for _ in 0..12000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let f = s.independent_family(Site::Alva).unwrap();
            assert!(f.valid(s.calendar.year, &[]));
            assert!(SECOND_MEMBERS.iter().all(
                |id| s.people.get(*id).is_none() && !s.additional_residents().any(|p| p == *id)
            ));
            if f.farm.harvests > old_harvests
                && f.carrying(SECOND_GROWER)
                && f.farm.count(G::Carried) == 1
                && carrying.is_none()
            {
                carrying = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let f = s.independent_family(Site::Alva).unwrap();
            if f.farm.harvests > old_harvests
                && f.pantry() >= 2
                && carrying.is_some()
                && delivered.is_none()
            {
                delivered = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            if delivered.is_some() && s.independent_family(Site::Alva).unwrap().meals > old_meals {
                consumed = Some(bytes(&mut game));
                break;
            }
        }
        let carried = carrying.expect("Alva carries actual harvested grain");
        let done = delivered.expect("Alva delivers actual grain");
        let consumed = consumed.expect("Alva consumes actual grain");
        for (name, data) in [
            ("carrying", &carried),
            ("delivered", &done),
            ("consumed", &consumed),
        ] {
            export(name, data);
            Snapshot::decode(data).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.world_mut().resource_mut::<Inspection>().subject =
                Some(Subject::RemoteFarm(Site::Alva.id()));
            game.update();
            assert_eq!(&bytes(&mut game), data);
        }
        let after = Snapshot::decode(&consumed).unwrap().settlement;
        let now = after.remote_family.as_ref().unwrap();
        assert_eq!(
            serde_json::to_value(&after.expansion.visits).unwrap(),
            old_visit
        );
        assert_eq!(serde_json::to_value(&now.gifts).unwrap(), old_gifts);
        assert_eq!(after.expansion.tax_sources(), old_tax);
        assert!(
            original_people
                .iter()
                .all(|id| after.people.get(*id).is_some())
        );
        if lind.aftermath.is_some() {
            assert_eq!(
                serde_json::to_value(&now.farm).unwrap(),
                serde_json::to_value(&lind.farm).unwrap()
            );
            assert!(now.pose(crate::remote_farm::family::GROWER).is_none());
            assert_eq!(now.pantry(), 0);
        }
        let f = after.second_remote_family.as_ref().unwrap();
        assert!(f.meals > old_meals && f.farm.harvests > old_harvests && f.gifts.is_empty());
        assert!(!crate::inspection::activate_resident_chore(
            &mut game,
            SECOND_GROWER,
            "Cut timber / pause"
        ));
        let mut forged = Snapshot::decode(&consumed).unwrap();
        forged
            .settlement
            .second_remote_family
            .as_mut()
            .unwrap()
            .site = Site::Lind;
        assert!(forged.validate().is_err());
        let mut forged = Snapshot::decode(&consumed).unwrap();
        forged
            .settlement
            .second_remote_family
            .as_mut()
            .unwrap()
            .farm
            .grain[1] = G::Home(crate::remote_farm::family::GROWER);
        assert!(forged.validate().is_err());
    }
    #[test]
    fn expanded_landscape_does_not_change_old_simulation_snapshots() {
        let old = if let Ok(path) = std::env::var("INLAND_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            seven_home_smithy_fixture()
        };
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        game.world_mut()
            .resource_mut::<crate::inspection::Inspection>()
            .subject = Some(crate::inspection::Subject::RemoteFarm(
            crate::remote_farm::ID,
        ));
        game.update();
        assert_eq!(bytes(&mut game), old);
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), old);
    }
    #[test]
    fn eight_occupied_homes_unlock_distinct_game_equipment_without_consuming_tools() {
        full_equipment_fixture();
    }

    fn full_equipment_fixture() -> Vec<u8> {
        use crate::{
            expansion::Phase, inspection::activate_resident_chore, people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = if let Ok(path) = std::env::var("EQUIPMENT_OLD_SEVEN") {
            std::fs::read(path).unwrap()
        } else {
            seven_home_smithy_fixture()
        };
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), old);
        let b = Snapshot::decode(&old).unwrap().settlement;
        assert_eq!(b.expansion.completed_homes(), 7);
        let tool_ids: Vec<_> = b
            .logs
            .iter()
            .enumerate()
            .filter_map(|(i, l)| (*l == L::MetalTrade).then_some(i))
            .collect();
        assert_eq!(tool_ids.len(), 4);
        let original_equipped =
            serde_json::to_value(&b.expansion).unwrap()["smithy"]["equipped"].clone();
        let original_trade = (b.flock.wool, b.barter.salt, b.fishery.fish);
        assert!(b.expansion.has_toolkit(10));
        assert_eq!(
            b.expansion.equipment_inventory(9).as_deref(),
            Some("Weapons locked: 7/8 completed homes")
        );
        assert!(!activate_resident_chore(&mut game, 9, "Forge weapons"));
        assert!(!activate_resident_chore(&mut game, 3, "Forge weapons"));
        assert!(b.expansion.can_collect_tools(9));
        assert_eq!(
            b.expansion.smithy_inventory(9).as_deref(),
            Some("Tools: 3/3 trays stored")
        );

        // The eighth family actually enters, hauls its reserved timber, and
        // builds on the same saved world. Starting the build isn't enough.
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut in_build = false;
        for _ in 0..18000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.ready() == Some(5) && s.stored() >= 2 {
                s.order_homestead();
            }
            if s.expansion
                .families
                .get(5)
                .is_some_and(|f| f.phase == Phase::Assembling)
            {
                in_build = true;
                break;
            }
        }
        assert!(in_build);
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(!activate_resident_chore(&mut game, 9, "Forge weapons"));
        assert!(!activate_resident_chore(&mut game, 1, "Forge weapons"));
        let under = bytes(&mut game);
        let n = Snapshot::decode(&under).unwrap();
        assert_eq!(n.settlement.expansion.completed_homes(), 7);
        n.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), under);
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..12000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.completed_homes() == 8 {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let gate = bytes(&mut game);
        let s = Snapshot::decode(&gate).unwrap().settlement;
        assert_eq!(s.expansion.completed_homes(), 8);
        assert_eq!(s.count(L::ExpansionBuilt(8)), 2);
        assert_eq!(
            s.expansion.equipment_inventory(9).as_deref(),
            Some("Weapon equipment: 0/4 stored")
        );
        assert_eq!(
            s.expansion.smithy_inventory(9).as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        assert!(!activate_resident_chore(&mut game, 11, "Forge weapons"));
        assert!(!activate_resident_chore(&mut game, 9, "Work shared smithy"));
        assert!(!activate_resident_chore(
            &mut game,
            9,
            "Smithy repeat / pause"
        ));

        // Unpaid queued order can be cancelled; full existing store stays
        // exactly accounted for even after archiving its last tool tray.
        let mut cloned = s.expansion.clone();
        assert!(cloned.order_equipment(9));
        cloned.cancel_queued_equipment(9);
        assert_eq!(
            cloned.smithy_inventory(9).as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        assert!(cloned.can_order_equipment(9));
        assert_eq!(
            cloned.equipment_inventory(9).as_deref(),
            Some("Weapon equipment: 0/4 stored")
        );
        // Gather real stock if the eighth building used most of the surplus.
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.stored() < 13 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..16000 {
            game.update();
            if game.world().resource::<Settlement>().stored() >= 13 {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        game.world_mut().resource_mut::<Session>().paused = true;
        let stocked = bytes(&mut game);

        let mut mid = None;
        let mut delivered = None;
        let mut seen = Vec::new();
        for (number, actor) in [9, 3, 10, 9].into_iter().enumerate() {
            assert!(
                activate_resident_chore(&mut game, actor, "Forge weapons"),
                "order {number}"
            );
            assert!(!activate_resident_chore(&mut game, 29, "Forge weapons"));
            assert!(!activate_resident_chore(
                &mut game,
                actor,
                "Smithy repeat / pause"
            ));
            game.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..16000 {
                game.update();
                let s = game.world().resource::<Settlement>();
                assert!(s.expansion.valid_smithy(s));
                let job = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
                if mid.is_none() && job["goods"] == "EquipmentCarried" {
                    assert_eq!(s.count(L::EquipmentTrade), 1);
                    assert_eq!(
                        s.expansion.smithy_cargo_label(actor).as_deref(),
                        Some("weapon equipment crate")
                    );
                    assert_eq!(
                        s.expansion.equipment_inventory(actor).as_deref(),
                        Some("Weapon equipment: 0/4 stored")
                    );
                    let data = bytes(&mut game);
                    Snapshot::decode(&data).unwrap().restore(game.world_mut());
                    game.world_mut().resource_mut::<CameraRig>().toggle();
                    assert_eq!(bytes(&mut game), data);
                    mid = Some(data);
                    game.world_mut().resource_mut::<Session>().paused = false;
                }
                let s = game.world().resource::<Settlement>();
                let job = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
                if job["equipment_payments"]
                    .as_array()
                    .is_some_and(|p| p.len() == number + 1)
                    && !s.expansion.smithy_active(actor)
                {
                    break;
                }
            }
            game.world_mut().resource_mut::<Session>().paused = true;
            let data = bytes(&mut game);
            let s = Snapshot::decode(&data).unwrap().settlement;
            let job = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
            let ids: Vec<_> = job["equipment_payments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_u64().unwrap() as usize)
                .collect();
            assert_eq!(ids.len(), number + 1);
            let log = ids[number];
            assert_eq!(s.logs[log], L::EquipmentTrade);
            assert!(!seen.contains(&log));
            seen.push(log);
            assert_eq!(s.count(L::EquipmentTrade), number + 1);
            assert_eq!(s.count(L::MetalTrade), 4);
            assert!(tool_ids.iter().all(|&id| s.logs[id] == L::MetalTrade));
            assert_eq!(job["equipped"], original_equipped);
            assert_eq!(
                s.expansion.smithy_inventory(9).as_deref(),
                Some("Tools: 3/3 trays stored")
            );
            assert_eq!(
                (s.flock.wool, s.barter.salt, s.fishery.fish),
                original_trade
            );
            assert_eq!(
                s.people
                    .get(actor)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::StoredWeaponEquipment)
                    .count(),
                if actor == 9 && number == 3 { 2 } else { 1 }
            );
            if number == 0 {
                delivered = Some(data);
            }
        }
        assert!(mid.is_some());
        assert!(!activate_resident_chore(&mut game, 9, "Forge weapons"));
        let final_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&final_bytes).unwrap();
        assert!(snap.settlement.expansion.can_collect_tools(3));
        assert_eq!(
            snap.settlement.expansion.equipment_inventory(9).as_deref(),
            Some("Weapon equipment: 4/4 stored")
        );
        let mut bad = serde_json::to_value(&snap.settlement).unwrap();
        bad["expansion"]["smithy"]["equipment_payments"][0] =
            bad["expansion"]["smithy"]["equipment_payments"][1].clone();
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_smithy(&bad));
        let mut bad = serde_json::to_value(&snap.settlement).unwrap();
        bad["expansion"]["smithy"]["equipment_payments"][0] = serde_json::json!(tool_ids[0]);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_smithy(&bad));
        snap.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), final_bytes);
        if let Ok(dir) = std::env::var("EQUIPMENT_FIXTURES") {
            for (file, payload) in [
                ("seven.json", old),
                ("under.json", under),
                ("eight.json", gate),
                ("stocked.json", stocked),
                ("carried.json", mid.unwrap()),
                ("delivered.json", delivered.unwrap()),
                ("full.json", final_bytes.clone()),
            ] {
                std::fs::write(std::path::Path::new(&dir).join(file), payload).unwrap();
            }
        }
        final_bytes
    }

    #[test]
    fn paid_equipment_is_collected_once_by_named_adults_without_losing_tools() {
        use crate::{
            inspection::activate_resident_chore as chore, people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = std::env::var("ISSUE_OLD_SAVE")
            .map_or_else(|_| full_equipment_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let before = Snapshot::decode(&old).unwrap().settlement;
        let old_job = serde_json::to_value(&before.expansion).unwrap()["smithy"].clone();
        let paid: Vec<usize> = old_job["equipment_payments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        assert_eq!(paid.len(), 4);
        let actor = 10;
        assert!(before.expansion.has_toolkit(actor));
        assert!(!before.expansion.has_equipment(actor));
        assert!(!chore(&mut game, 11, "Collect equipment"));
        assert!(!chore(
            &mut game,
            crate::remote_farm::family::GROWER,
            "Collect equipment"
        ));
        assert!(chore(&mut game, actor, "Collect equipment"));
        assert!(!chore(&mut game, 9, "Collect equipment"));
        let queued = bytes(&mut game);
        assert!(chore(&mut game, actor, "Bring firewood"));
        let s = game.world().resource::<Settlement>();
        assert!(s.expansion.can_collect_equipment(actor));
        assert_eq!(s.count(L::EquipmentTrade), 4);
        assert_eq!(
            s.expansion.equipment_inventory(actor).as_deref(),
            Some("Weapon equipment: 4/4 stored")
        );
        Snapshot::decode(&queued).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carrying = None;
        for _ in 0..8000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_smithy(s));
            if s.expansion.smithy_cargo_label(actor).as_deref() == Some("personal equipment crate")
            {
                assert!(!s.expansion.has_equipment(actor));
                assert!(s.expansion.equipment_carrying(actor));
                assert_eq!(s.count(L::EquipmentTrade), 4);
                assert_eq!(
                    s.expansion.equipment_inventory(actor).as_deref(),
                    Some("Weapon equipment: 3/4 stored")
                );
                let at = crate::settlers::pose(s, actor).unwrap().position;
                assert!(at.distance(Vec2::new(-3.35, 3.65)) < 0.015, "pickup {at:?}");
                carrying = Some(bytes(&mut game));
                break;
            }
        }
        let carrying = carrying.expect("physical crate pickup");
        let loaded = Snapshot::decode(&carrying).unwrap();
        let mut bad = serde_json::to_value(&loaded.settlement).unwrap();
        assert_eq!(bad["expansion"]["smithy"]["issued_cargo"], paid[0]);
        bad["expansion"]["smithy"]["issued_cargo"] = serde_json::json!(paid[1]);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_smithy(&bad));
        loaded.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), carrying);
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..8000 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .has_equipment(actor)
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let delivered = bytes(&mut game);
        let d = Snapshot::decode(&delivered).unwrap();
        let s = &d.settlement;
        assert!(s.expansion.has_equipment(actor));
        assert!(s.expansion.has_toolkit(actor));
        assert_eq!(
            s.people
                .get(actor)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::CollectedEquipment)
                .count(),
            1
        );
        assert!(!chore(&mut game, actor, "Collect equipment"));
        // Founding worker uses the same dispatcher and existing entity.
        assert!(chore(&mut game, 1, "Collect equipment"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut founder_carry = None;
        for _ in 0..8000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if founder_carry.is_none()
                && s.expansion.smithy_cargo_label(1).as_deref() == Some("personal equipment crate")
            {
                founder_carry = Some(bytes(&mut game));
            }
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .has_equipment(1)
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let founder = bytes(&mut game);
        let f = Snapshot::decode(&founder).unwrap();
        assert!(f.settlement.expansion.has_equipment(1));
        assert!(f.settlement.expansion.has_equipment(actor));
        assert_eq!(
            serde_json::to_value(&f.settlement.expansion).unwrap()["smithy"]["issued_equipment"],
            serde_json::json!([[actor, paid[0]], [1, paid[1]]])
        );
        assert_eq!(
            f.settlement.expansion.equipment_inventory(actor).as_deref(),
            Some("Weapon equipment: 2/4 stored")
        );
        // Refill one real slot; four previous paid IDs cannot be reused.
        assert!(chore(&mut game, 3, "Forge weapons"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..14000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.stored() < 5 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
            if s.stored() >= 8 {
                s.stop_woodland();
            }
            if s.expansion.equipment_inventory(3).as_deref() == Some("Weapon equipment: 3/4 stored")
                && !s.expansion.smithy_active(3)
            {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        game.world_mut().resource_mut::<Session>().paused = true;
        let refilled = bytes(&mut game);
        let r = Snapshot::decode(&refilled).unwrap();
        let s = &r.settlement;
        assert_eq!(s.count(L::EquipmentTrade), 5);
        let current = serde_json::to_value(&s.expansion).unwrap()["smithy"].clone();
        assert_eq!(current["equipped"], old_job["equipped"]);
        assert_eq!(
            s.expansion.smithy_inventory(9),
            before.expansion.smithy_inventory(9)
        );
        assert_eq!(s.flock.wool, before.flock.wool);
        assert_eq!(s.barter.salt, before.barter.salt);
        assert!(paid.iter().all(|&i| s.logs[i] == L::EquipmentTrade));
        let next = current["equipment_payments"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_u64()
            .unwrap() as usize;
        assert!(!paid.contains(&next));
        let mut bad = serde_json::to_value(s).unwrap();
        bad["expansion"]["smithy"]["issued_equipment"][1][0] = serde_json::json!(actor);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_smithy(&bad));
        // A selected person who is away on an actual physical group visit
        // can queue collection, but cannot leave the trail or duplicate cargo.
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            assert!(s.expansion.toggle_visit_member(9, true));
            assert!(s.expansion.toggle_visit_member(12, true));
            assert!(s.expansion.start_visit(true));
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..5000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.visit_active(9)
                && crate::settlers::pose(s, 9).unwrap().position.y < -100.
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .visit_active(9)
        );
        assert!(chore(&mut game, 9, "Collect equipment"));
        let away_queue = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..12000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(!(s.expansion.visit_active(9) && s.expansion.smithy_active(9)));
            if s.expansion.has_equipment(9) {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let after_visit = bytes(&mut game);
        let after = Snapshot::decode(&after_visit).unwrap();
        assert!(after.settlement.expansion.has_equipment(9));
        assert!(after.settlement.expansion.visit.is_none());
        assert_eq!(
            after.settlement.expansion.visits.len(),
            before.expansion.visits.len() + 1
        );
        assert_eq!(after.settlement.count(L::EquipmentTrade), 5);
        for data in [
            &queued,
            &carrying,
            &delivered,
            &founder,
            &refilled,
            &away_queue,
            &after_visit,
        ] {
            Snapshot::decode(data).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *data);
        }
        if let Ok(folder) = std::env::var("ISSUE_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("queued", queued),
                ("carrying", carrying),
                ("delivered", delivered),
                ("founder-carry", founder_carry.expect("founder cargo")),
                ("founder", founder),
                ("refilled", refilled),
                ("away-queue", away_queue),
                ("after-visit", after_visit),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_tax_travel_and_paid_livestock_survive_equipment_collection() {
        use crate::{inspection::activate_resident_chore as chore, simulation::LogLocation as L};
        let Ok(path) = std::env::var("ISSUE_TAX_OLD") else {
            return;
        };
        let old = std::fs::read(path).unwrap();
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let initial = Snapshot::decode(&old).unwrap().settlement;
        let source = initial.expansion.tax_sources();
        assert_eq!(source.len(), 1);
        assert!(initial.expansion.visit_active(9));
        // Build and pay using another real adult while the group walks home.
        assert!(chore(&mut game, 10, "Build shared smithy"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..18000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.stored() < 7 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
            if s.stored() >= 10 {
                s.stop_woodland();
            }
            if s.expansion.can_order_equipment(10) {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(chore(&mut game, 10, "Forge weapons"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.can_collect_equipment(9) {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(chore(&mut game, 9, "Collect equipment"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..12000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(!(s.expansion.visit_active(9) && s.expansion.smithy_active(9)));
            if s.expansion.has_equipment(9) {
                break;
            }
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        game.world_mut().resource_mut::<Session>().paused = true;
        let actual = bytes(&mut game);
        let snap = Snapshot::decode(&actual).unwrap();
        let s = &snap.settlement;
        assert!(s.expansion.has_equipment(9));
        assert_eq!(s.expansion.tax_sources(), source);
        assert_eq!(s.expansion.visits.len(), initial.expansion.visits.len() + 1);
        assert_eq!(
            s.remote_family.as_ref().unwrap().gifts.len(),
            initial.remote_family.as_ref().unwrap().gifts.len()
        );
        assert_eq!(s.count(L::EquipmentTrade), 1);
        for (i, l) in initial.logs.iter().enumerate() {
            if matches!(
                l,
                L::CowTrade(_)
                    | L::GoatTrade(_)
                    | L::PigTrade(_)
                    | L::GooseTrade(_)
                    | L::SheepTrade(_)
                    | L::PoultryTrade(_)
            ) {
                assert_eq!(s.logs[i], *l);
            }
        }
        snap.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), actual);
        if let Ok(folder) = std::env::var("ISSUE_TAX_FIXTURES") {
            std::fs::write(std::path::Path::new(&folder).join("final.json"), actual).unwrap();
        }
    }

    #[test]
    fn deliberate_lind_raid_has_one_persistent_non_graphic_aftermath() {
        use crate::{
            inspection::{
                Inspection, Subject, activate_household_link as click,
                activate_resident_chore as chore,
            },
            people::DeedKind,
            remote_farm::family::{AFTERMATH_SECONDS, CHILD, GROWER, PARTNER},
            simulation::LogLocation as L,
        };
        let old = std::env::var("RAID_OLD_SAVE")
            .map_or_else(|_| full_equipment_fixture(), |p| std::fs::read(p).unwrap());
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        assert_eq!(bytes(&mut game), old);
        let actors: Vec<u32> = if std::env::var("RAID_PAIR").is_ok() {
            vec![9, 10]
        } else {
            vec![9, 10, 12, 17]
        };
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = false;
        // Real goods and actual orders; the older file is not edited to
        // fabricate equipment or force a fictional outcome.
        for &id in &actors {
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .has_equipment(id)
            {
                continue;
            }
            if !game
                .world()
                .resource::<Settlement>()
                .expansion
                .can_collect_equipment(id)
            {
                game.world_mut().resource_mut::<Session>().paused = false;
                for _ in 0..18000 {
                    game.update();
                    let mut s = game.world_mut().resource_mut::<Settlement>();
                    if s.stored() < 7 && s.forestry.woodland.order != crate::woodland::Order::Gather
                    {
                        s.toggle_woodland();
                    }
                    if s.stored() >= 10 {
                        s.stop_woodland();
                    }
                    if s.expansion.can_order_equipment(id) {
                        break;
                    }
                }
                game.world_mut().resource_mut::<Session>().paused = true;
                assert!(chore(&mut game, id, "Forge weapons"));
                game.world_mut().resource_mut::<Session>().paused = false;
                for _ in 0..16000 {
                    game.update();
                    if game
                        .world()
                        .resource::<Settlement>()
                        .expansion
                        .can_collect_equipment(id)
                    {
                        break;
                    }
                }
                game.world_mut().resource_mut::<Session>().paused = true;
            }
            assert!(chore(&mut game, id, "Collect equipment"));
            game.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..12000 {
                game.update();
                if game
                    .world()
                    .resource::<Settlement>()
                    .expansion
                    .has_equipment(id)
                {
                    break;
                }
            }
            game.world_mut().resource_mut::<Session>().paused = true;
            assert!(
                game.world()
                    .resource::<Settlement>()
                    .expansion
                    .has_equipment(id)
            );
        }
        game.world_mut()
            .resource_mut::<Settlement>()
            .stop_woodland();
        let equipped = bytes(&mut game);
        let previous = Snapshot::decode(&equipped).unwrap().settlement;
        // Actual buttons: no generic Start visit, only a deliberate confirmation.
        game.world_mut().resource_mut::<Inspection>().subject =
            Some(Subject::RemoteFarm(crate::remote_farm::ID));
        assert!(click(&mut game, Subject::RequestRaid));
        assert!(!click(&mut game, Subject::ConfirmRaid));
        assert!(!click(&mut game, Subject::StartVisit));
        assert!(!click(&mut game, Subject::ToggleVisit(11, 0)));
        assert!(!click(&mut game, Subject::ToggleVisit(13, 0)));
        assert!(click(&mut game, Subject::ToggleVisit(actors[0], 0)));
        assert!(!click(&mut game, Subject::ConfirmRaid));
        assert!(click(
            &mut game,
            Subject::RemoteFarm(crate::remote_farm::ID)
        ));
        assert!(click(&mut game, Subject::CancelVisit));
        assert_eq!(bytes(&mut game), equipped);
        assert!(click(&mut game, Subject::RequestRaid));
        let eligible: Vec<_> = previous
            .expansion
            .residents()
            .filter(|&id| {
                previous.expansion.resident_adult_slot(id).is_some()
                    && previous.expansion.has_equipment(id)
            })
            .collect();
        let mut page = 0;
        for &id in &actors {
            let target = eligible.iter().position(|&x| x == id).unwrap() / 3;
            while page != target {
                page = (page + 1) % eligible.len().div_ceil(3);
                assert!(click(&mut game, Subject::VisitMembers(page)));
            }
            assert!(click(&mut game, Subject::ToggleVisit(id, page)));
        }
        let draft = bytes(&mut game);
        assert!(!click(&mut game, Subject::StartVisit));
        assert!(click(&mut game, Subject::ConfirmRaid));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut outbound = None;
        let mut arrival = None;
        let mut smoking = None;
        let mut ruin = None;
        for tick in 0..13000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let f = s.remote_family.as_ref().unwrap();
            if tick % 40 == 0 {
                assert!(s.expansion.valid_visit(s), "invalid raid journey at {tick}");
            }
            if f.aftermath.is_none() {
                assert!(crate::settlers::pose(s, GROWER).is_some());
                if outbound.is_none()
                    && actors.iter().all(|&id| {
                        s.expansion.visit_active(id)
                            && crate::settlers::pose(s, id).unwrap().position.y < -130.
                    })
                {
                    outbound = Some(bytes(&mut game));
                }
                let s = game.world().resource::<Settlement>();
                if arrival.is_none()
                    && actors
                        .iter()
                        .all(|&id| crate::settlers::pose(s, id).unwrap().position.y < -212.)
                {
                    arrival = Some(bytes(&mut game));
                }
            } else {
                assert!(
                    arrival.is_some(),
                    "consequence cannot happen before actual arrival"
                );
                assert!(crate::settlers::pose(s, GROWER).is_none());
                assert_eq!(f.pantry(), 0);
                assert_eq!(f.gift_stock(), 0);
                assert!(
                    crate::settlers::pose(s, PARTNER)
                        .unwrap()
                        .activity
                        .contains("Mourning")
                );
                assert!(
                    crate::settlers::pose(s, CHILD)
                        .unwrap()
                        .activity
                        .contains("Displaced")
                );
                if smoking.is_none() {
                    assert!(actors.iter().all(|&id| s.expansion.visit_active(id)));
                    smoking = Some(bytes(&mut game));
                }
                let s = game.world().resource::<Settlement>();
                if ruin.is_none()
                    && s.remote_family
                        .as_ref()
                        .unwrap()
                        .aftermath
                        .as_ref()
                        .unwrap()
                        .elapsed
                        == AFTERMATH_SECONDS
                {
                    ruin = Some(bytes(&mut game));
                }
                if game
                    .world()
                    .resource::<Settlement>()
                    .expansion
                    .visit
                    .is_none()
                {
                    break;
                }
            }
        }
        let outbound = outbound.expect("actual outward travel");
        let arrival = arrival.expect("actual arrival before consequence");
        let smoking = smoking.expect("saved initial visible consequence");
        let ruin = ruin.expect("saved enduring ruin");
        game.world_mut().resource_mut::<Session>().paused = true;
        let finished = bytes(&mut game);
        let end = Snapshot::decode(&finished).unwrap();
        let s = &end.settlement;
        let f = s.remote_family.as_ref().unwrap();
        let first = Snapshot::decode(&smoking).unwrap();
        let at_loss = first.settlement.remote_family.as_ref().unwrap();
        assert_eq!(
            serde_json::to_value(&f.farm).unwrap(),
            serde_json::to_value(&at_loss.farm).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&f.gifts).unwrap(),
            serde_json::to_value(&at_loss.gifts).unwrap()
        );
        assert_eq!((f.meals, f.missed), (at_loss.meals, at_loss.missed));
        assert_eq!(f.aftermath.as_ref().unwrap().elapsed, AFTERMATH_SECONDS);
        assert!(s.expansion.visit.is_none());
        assert_eq!(
            s.expansion.visits.len(),
            previous.expansion.visits.len() + 1
        );
        let record = s.expansion.visits.last().unwrap();
        assert_eq!(record.members, actors);
        assert_eq!(record.raid_date, f.aftermath.as_ref().map(|a| a.date));
        assert!(record.tax.is_none());
        assert!(record.outbound_seconds > 170. && record.roundtrip_seconds > 360.);
        assert_eq!(s.expansion.tax_sources(), previous.expansion.tax_sources());
        assert_eq!(s.expansion.relationship(f), "Broken: home destroyed");
        assert_eq!(s.flock.wool, previous.flock.wool);
        assert_eq!(s.barter.salt, previous.barter.salt);
        for (i, l) in previous.logs.iter().enumerate() {
            if matches!(
                l,
                L::EquipmentTrade
                    | L::MetalTrade
                    | L::CowTrade(_)
                    | L::PigTrade(_)
                    | L::GoatTrade(_)
                    | L::GooseTrade(_)
                    | L::SheepTrade(_)
                    | L::PoultryTrade(_)
            ) {
                assert_eq!(s.logs[i], *l);
            }
        }
        for &id in &actors {
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::ReturnedFromLindRaid)
                    .count(),
                1
            );
            assert!(s.expansion.has_equipment(id));
            assert!(!s.expansion.can_order_gift(id, s));
        }
        game.world_mut().resource_mut::<Inspection>().subject =
            Some(Subject::RemoteFarm(crate::remote_farm::ID));
        assert!(!click(&mut game, Subject::RequestRaid));
        assert!(!click(&mut game, Subject::RequestTax));
        assert!(!click(&mut game, Subject::VisitMembers(0)));
        assert!(!click(&mut game, Subject::GiftDonors(0)));
        assert!(click(&mut game, Subject::RemoteResident(GROWER)));
        let mut corrupt = serde_json::to_value(s).unwrap();
        corrupt["remote_family"]["aftermath"]["unavailable_grain"] = serde_json::json!(99);
        let bad: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(
            !bad.remote_family
                .as_ref()
                .unwrap()
                .valid(bad.calendar.year, &bad.expansion.tax_sources())
        );
        let mut corrupt = serde_json::to_value(s).unwrap();
        corrupt["remote_family"]["aftermath"]["elapsed"] = serde_json::json!(0.0);
        let bad: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(!bad.expansion.valid_visit(&bad));
        let mut corrupt = serde_json::to_value(s).unwrap();
        corrupt["remote_family"]["aftermath"] = serde_json::Value::Null;
        let bad: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(!bad.expansion.valid_visit(&bad));
        for data in [
            &old, &equipped, &draft, &queued, &outbound, &arrival, &smoking, &ruin, &finished,
        ] {
            Snapshot::decode(data).unwrap().restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), *data);
        }
        println!(
            "Actual journey: {:.1}s outward, {:.1}s round trip; inaccessible grain {}, gifts {}",
            record.outbound_seconds,
            record.roundtrip_seconds,
            f.aftermath.as_ref().unwrap().unavailable_grain,
            f.aftermath.as_ref().unwrap().unavailable_gifts
        );
        if let Ok(folder) = std::env::var("RAID_FIXTURES") {
            for (name, data) in [
                ("old", old),
                ("equipped", equipped),
                ("draft", draft),
                ("queued", queued),
                ("outbound", outbound),
                ("arrival", arrival),
                ("smoking", smoking),
                ("ruin", ruin),
                ("finished", finished),
            ] {
                std::fs::write(
                    std::path::Path::new(&folder).join(format!("{name}.json")),
                    data,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn old_full_tool_store_issues_real_kits_and_refills_with_new_payment() {
        use crate::{
            inspection::activate_resident_chore, people::DeedKind, simulation::LogLocation as L,
        };
        let old = if let Ok(path) = std::env::var("TOOLKIT_OLD_FULL") {
            std::fs::read(path).unwrap()
        } else {
            repeat_smithy_full_fixture()
        };
        let snapshot = Snapshot::decode(&old).unwrap();
        let initial = &snapshot.settlement;
        let old_goods = (
            initial.flock.wool,
            initial.barter.salt,
            initial.fishery.fish,
        );
        let old_j = serde_json::to_value(&initial.expansion).unwrap()["smithy"].clone();
        let oldest = old_j["stored_payments"][0].as_u64().unwrap() as usize;
        assert_eq!(initial.count(L::MetalTrade), 3);
        assert!(!initial.expansion.has_toolkit(10));

        // Measure the actual unassisted felling phase on the same adult,
        // starting from the genuine previous-version full inventory.
        fn timed_felling(game: &mut App, actor: u32) -> (usize, Vec<usize>) {
            assert!(activate_resident_chore(game, actor, "Cut timber / pause"));
            game.world_mut().resource_mut::<Session>().paused = false;
            let mut ticks = 0;
            let mut started = false;
            for _ in 0..20000 {
                game.update();
                let s = game.world().resource::<Settlement>();
                if s.expansion.forestry_felling(actor) {
                    started = true;
                    ticks += 1;
                } else if started {
                    let logs: Vec<_> = s
                        .logs
                        .iter()
                        .enumerate()
                        .filter_map(|(i, l)| matches!(l, L::Carried | L::Ground).then_some(i))
                        .collect();
                    return (ticks, logs);
                }
            }
            panic!("named felling did not complete");
        }
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        let (slow, slow_logs) = timed_felling(&mut game, 10);
        assert!(slow >= 19);
        snapshot.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), old);

        assert!(!activate_resident_chore(&mut game, 11, "Collect tools"));
        assert!(activate_resident_chore(&mut game, 10, "Collect tools"));
        assert!(!activate_resident_chore(&mut game, 9, "Collect tools"));
        assert!(!activate_resident_chore(&mut game, 3, "Work shared smithy"));
        assert_eq!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .smithy_inventory(10)
                .as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        let queued = bytes(&mut game);
        // Cancelling before pickup doesn't change inventory.
        assert!(activate_resident_chore(&mut game, 10, "Bring firewood"));
        let s = game.world().resource::<Settlement>();
        assert!(s.expansion.can_collect_tools(10));
        assert_eq!(s.count(L::MetalTrade), 3);
        Snapshot::decode(&queued).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        for _ in 0..4000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_smithy(s));
            assert_eq!(s.count(L::MetalTrade), 3);
            assert_eq!((s.flock.wool, s.barter.salt, s.fishery.fish), old_goods);
            if s.expansion.smithy_cargo_label(10).as_deref() == Some("personal toolkit") {
                assert!(!s.expansion.has_toolkit(10));
                assert_eq!(
                    s.expansion.smithy_inventory(10).as_deref(),
                    Some("Tools: 2/3 trays stored")
                );
                carried = Some(bytes(&mut game));
                break;
            }
        }
        let carried = carried.expect("a physically collected tray");
        // Direct settlement validation catches duplicate accounting even when
        // a real payment is substituted for another valid payment.
        let carry_snap = Snapshot::decode(&carried).unwrap();
        let mut bad_s = serde_json::to_value(&carry_snap.settlement).unwrap();
        assert_eq!(bad_s["expansion"]["smithy"]["kit_cargo"], oldest);
        bad_s["expansion"]["smithy"]["kit_cargo"] =
            bad_s["expansion"]["smithy"]["stored_payments"][0].clone();
        let bad_s: Settlement = serde_json::from_value(bad_s).unwrap();
        assert!(!bad_s.expansion.valid_smithy(&bad_s));
        // Keep the worker, route and same tray through a save and camera switch.
        carry_snap.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), carried);
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..4000 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .has_toolkit(10)
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let delivered = bytes(&mut game);
        let d = Snapshot::decode(&delivered).unwrap();
        let s = &d.settlement;
        assert!(s.expansion.has_toolkit(10) && !s.expansion.has_toolkit(9));
        assert_eq!(s.count(L::MetalTrade), 3);
        assert_eq!(
            serde_json::to_value(&s.expansion).unwrap()["smithy"]["equipped"],
            serde_json::json!([[10, oldest]])
        );
        assert_eq!(
            s.people
                .get(10)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::CollectedTools)
                .count(),
            1
        );
        assert!(!activate_resident_chore(&mut game, 10, "Collect tools"));
        let (fast, fast_logs) = timed_felling(&mut game, 10);
        assert!(fast < slow, "equipped phase {fast} vs plain {slow}");
        assert_eq!(fast_logs, slow_logs, "same two actual wood IDs");
        let felling = bytes(&mut game);

        // Rewind delivery (before the new chopping), then refill the exact
        // slot. The issued payment remains accounted for, not reused.
        Snapshot::decode(&delivered)
            .unwrap()
            .restore(game.world_mut());
        assert!(activate_resident_chore(&mut game, 3, "Work shared smithy"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..8000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if s.expansion.smithy_inventory(3).as_deref() == Some("Tools: 3/3 trays stored")
                && !s.expansion.smithy_active(3)
            {
                break;
            }
        }
        game.world_mut().resource_mut::<Session>().paused = true;
        let refilled = bytes(&mut game);
        let final_s = Snapshot::decode(&refilled).unwrap();
        let s = &final_s.settlement;
        assert_eq!(s.count(L::MetalTrade), 4);
        assert_eq!(
            s.expansion.smithy_inventory(3).as_deref(),
            Some("Tools: 3/3 trays stored")
        );
        assert!(s.expansion.has_toolkit(10));
        assert_eq!(s.logs[oldest], L::MetalTrade);
        assert_eq!((s.flock.wool, s.barter.salt, s.fishery.fish), old_goods);
        assert!(!s.expansion.can_work_smithy(3));
        // The same old ECS actor can collect a separate existing tray.
        assert!(activate_resident_chore(&mut game, 1, "Collect tools"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..4000 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .expansion
                .has_toolkit(1)
            {
                break;
            }
        }
        let founder = bytes(&mut game);
        let f = Snapshot::decode(&founder).unwrap();
        assert!(f.settlement.expansion.has_toolkit(1));
        assert!(f.settlement.expansion.has_toolkit(10));
        assert_eq!(f.settlement.count(L::MetalTrade), 4);
        assert_eq!(
            f.settlement.expansion.smithy_inventory(1).as_deref(),
            Some("Tools: 2/3 trays stored")
        );
        if let Ok(dir) = std::env::var("TOOLKIT_FIXTURES") {
            for (file, data) in [
                ("old.json", old),
                ("queued.json", queued),
                ("carrying.json", carried),
                ("delivered.json", delivered),
                ("felling.json", felling),
                ("refilled.json", refilled),
                ("founder.json", founder),
            ] {
                std::fs::write(std::path::Path::new(&dir).join(file), data).unwrap();
            }
        }
    }

    #[test]
    fn old_village_names_woodcutter_and_finishes_cut_timber_before_switch() {
        use crate::{
            expansion::Phase, inspection::activate_resident_chore, people::DeedKind,
            simulation::LogLocation as L,
        };
        let mut game = App::new();
        game.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .insert_resource(Time::<Fixed>::from_seconds(0.1))
            .init_resource::<Daylight>()
            .init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((
                SimulationPlugin,
                crate::orders::OrdersPlugin,
                crate::inspection::InspectionPlugin,
            ));
        game.world_mut().spawn((Window::default(), PrimaryWindow));
        game.update();
        let original = if let Ok(path) = std::env::var("NAMED_FORESTRY_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.expansion.set_new_game_skill_seed(5);
                s.order_homestead();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
                s.toggle_woodland();
            }
            let mut ready = false;
            for _ in 0..22000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.expansion.ready().is_some_and(|slot| slot < 3) && s.stored() >= 2 {
                    s.order_homestead();
                }
                if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                    s.toggle_woodland();
                }
                if s.expansion.families.len() == 3
                    && s.expansion.families[2].phase == Phase::Settled
                    && s.stored() >= 4
                {
                    s.stop_woodland();
                    s.household_routine = false;
                    ready = true;
                    break;
                }
            }
            assert!(ready);
            bytes(&mut game)
        };
        let old = Snapshot::decode(&original).unwrap();
        assert!(!old.settlement.household_routine);
        assert!(
            serde_json::to_value(&old.settlement.expansion)
                .unwrap()
                .get("foresters")
                .is_none()
        );
        let before = old.settlement.logs.len();
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), original);
        assert!(!activate_resident_chore(
            &mut game,
            11,
            "Cut timber / pause"
        ));
        assert!(activate_resident_chore(&mut game, 10, "Cut timber / pause"));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut tree = None;
        let mut first = None;
        let mut carrying = None;
        let mut felling = None;
        for _ in 0..30000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(
                s.expansion.valid_foresters(s),
                "{:?}",
                serde_json::to_value(&s.expansion).unwrap()["foresters"]
            );
            assert!(s.stored() <= crate::woodland::TIMBER_CAPACITY);
            if let Some(target) = s.forestry.woodland.named_target {
                tree = Some(target);
                assert_ne!(s.forestry.woodland.target, Some(target));
            }
            if felling.is_none() && s.expansion.forestry_felling(10) {
                felling = Some(bytes(&mut game));
            }
            let s = game.world().resource::<Settlement>();
            let j = serde_json::to_value(&s.expansion).unwrap()["foresters"][0].clone();
            if carrying.is_none() && j["trip"]["leg"] == "First" {
                let log = j["trip"]["first"].as_u64().unwrap() as usize;
                assert!(log >= before);
                assert_eq!(s.forestry.origins[log], tree.unwrap());
                assert_eq!(s.logs[log], L::Carried);
                assert_eq!(s.logs[log + 1], L::Ground);
                assert!(s.expansion.forester_claims(log + 1));
                first = Some(log);
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                carrying = Some(payload);
                assert!(activate_resident_chore(&mut game, 10, "Bring firewood"));
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            let s = game.world().resource::<Settlement>();
            if carrying.is_some() && !s.expansion.forestry_active(10) {
                break;
            }
        }
        let final_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&final_bytes).unwrap();
        let s = &snap.settlement;
        let first = first.expect("named resident cut real timber");
        assert!(felling.is_some() && carrying.is_some());
        assert_eq!(&s.logs[first..first + 2], &[L::Stored, L::Stored]);
        assert_eq!(&s.forestry.origins[first..first + 2], &[tree.unwrap(); 2]);
        assert_eq!(
            s.people
                .get(10)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::GatheredTimber)
                .count(),
            1
        );
        assert!(!s.expansion.forestry_active(10));
        assert!(s.forestry.woodland.named_target.is_none());
        // Now a different adult repeats the work without a new order every tree.
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(&mut game, 12, "Cut timber / pause"));
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..40000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(s.expansion.valid_foresters(s));
            assert!(s.stored() <= crate::woodland::TIMBER_CAPACITY);
            if s.expansion
                .forestry_status(12)
                .is_some_and(|t| t.contains("no space"))
                && !s.expansion.forestry_active(12)
            {
                break;
            }
        }
        let repeated = bytes(&mut game);
        let snap = Snapshot::decode(&repeated).unwrap();
        let s = &snap.settlement;
        assert!(
            s.people
                .get(12)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::GatheredTimber)
                .count()
                >= 2
        );
        assert!(!s.expansion.forestry_active(12));
        assert!(
            s.expansion
                .forestry_status(12)
                .unwrap()
                .contains("no space")
        );
        assert!(s.timber_space() < crate::simulation::LOGS_PER_TREE || !s.harvest_room());
        if let Ok(path) = std::env::var("NAMED_FORESTRY_FIXTURE_DIR") {
            for (file, payload) in [
                ("old.json", original),
                ("queued.json", queued),
                ("felling.json", felling.unwrap()),
                ("carrying.json", carrying.unwrap()),
                ("final.json", final_bytes),
                ("repeated.json", repeated),
            ] {
                std::fs::write(std::path::Path::new(&path).join(file), payload).unwrap();
            }
        }
    }

    #[test]
    fn old_village_orders_two_named_hunters_and_keeps_real_catches_across_views() {
        use crate::{
            expansion::{Phase, Skill},
            inspection::activate_resident_chore,
            people::DeedKind,
        };
        let mut game = App::new();
        game.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .insert_resource(Time::<Fixed>::from_seconds(0.1))
            .init_resource::<Daylight>()
            .init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((
                SimulationPlugin,
                crate::orders::OrdersPlugin,
                crate::inspection::InspectionPlugin,
            ));
        game.world_mut().spawn((Window::default(), PrimaryWindow));
        game.update();
        let original = if let Ok(path) = std::env::var("NAMED_HUNT_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.expansion.set_new_game_skill_seed(5);
                s.order_homestead();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
                s.toggle_woodland();
            }
            let mut ready = false;
            for _ in 0..22000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.expansion.ready().is_some_and(|slot| slot < 3) && s.stored() >= 2 {
                    s.order_homestead();
                }
                if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                    s.toggle_woodland();
                }
                if s.expansion.families.len() == 3
                    && s.expansion.families[2].phase == Phase::Settled
                    && s.stored() >= 4
                {
                    s.stop_woodland();
                    s.household_routine = false;
                    ready = true;
                    break;
                }
            }
            assert!(ready);
            bytes(&mut game)
        };
        let old = Snapshot::decode(&original).unwrap();
        assert_eq!(old.settlement.expansion.skill_of(9), Some(Skill::Brewing));
        assert_eq!(old.settlement.expansion.skill_of(12), Some(Skill::Hunting));
        assert!(!old.settlement.household_routine);
        assert!(
            serde_json::to_value(&old.settlement.expansion)
                .unwrap()
                .get("hunters")
                .is_none()
        );
        let food_before = old.settlement.fishery.fish;
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), original);
        assert!(!activate_resident_chore(
            &mut game,
            11,
            "Go hunting / pause"
        ));
        assert!(activate_resident_chore(&mut game, 9, "Go hunting / pause"));
        assert!(activate_resident_chore(&mut game, 12, "Go hunting / pause"));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carrying = None;
        let mut both_out = None;
        let mut delivered = [false; 2];
        let mut switched = false;
        let mut paused = false;
        for _ in 0..26000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            assert!(
                s.expansion.valid_hunts(),
                "{:?}",
                serde_json::to_value(&s.expansion).unwrap()["hunters"]
            );
            let j = serde_json::to_value(&s.expansion).unwrap()["hunters"].clone();
            let a = &j[0]["hunt"];
            let b = &j[1]["hunt"];
            assert_eq!(j[0]["id"], 9);
            assert_eq!(j[1]["id"], 12);
            if both_out.is_none() && s.expansion.hunt_active(9) && s.expansion.hunt_active(12) {
                assert_ne!(j[0]["site"], j[1]["site"]);
                both_out = Some(bytes(&mut game));
            }
            if carrying.is_none()
                && a["catch"].get("Carried").is_some()
                && b["catch"].get("Carried").is_some()
            {
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                carrying = Some(payload);
                // A new job stops future hunting, but precisely the current
                // physical parcel must finish going home first.
                assert!(activate_resident_chore(&mut game, 9, "Bring firewood"));
                assert!(activate_resident_chore(&mut game, 12, "Go hunting / pause"));
                let after = serde_json::to_value(&game.world().resource::<Settlement>().expansion)
                    .unwrap()["hunters"]
                    .clone();
                assert_eq!(after[0]["hunt"]["catch"], a["catch"]);
                assert_eq!(after[1]["hunt"]["catch"], b["catch"]);
                assert_eq!(after[0]["ordered"], false);
                assert_eq!(after[1]["ordered"], false);
                switched = true;
                paused = true;
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            delivered[0] |= a["catch"].get("Pantry").is_some();
            delivered[1] |= b["catch"].get("Pantry").is_some();
            let s = game.world().resource::<Settlement>();
            if switched
                && paused
                && !s.expansion.hunt_active(9)
                && !s.expansion.hunt_active(12)
                && [3, 4].into_iter().all(|home| {
                    crate::expansion::stores(&s.expansion, home).is_some_and(|h| h.game_used == 1)
                })
            {
                break;
            }
        }
        assert!(
            both_out.is_some()
                && carrying.is_some()
                && delivered == [true, true]
                && switched
                && paused,
            "two distinct deliveries"
        );
        let final_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&final_bytes).unwrap();
        let s = &snap.settlement;
        for (i, id) in [9, 12].into_iter().enumerate() {
            let home = i as u32 + 3;
            assert_eq!(
                crate::expansion::stores(&s.expansion, home)
                    .unwrap()
                    .game_used,
                1
            );
            assert_eq!(s.expansion.hunt_food(home), 0);
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::BroughtGameHome)
                    .count(),
                1
            );
        }
        let j = serde_json::to_value(&s.expansion).unwrap()["hunters"].clone();
        assert!(
            j.as_array()
                .unwrap()
                .iter()
                .all(|h| h["hunt"]["attempts"] == 1
                    && h["hunt"]["delivered"] == 1
                    && h["hunt"]["phase"] == "AtHome"
                    && h["ordered"] == false)
        );
        // Named game is not fish, even if the old original fishery is working.
        assert_eq!(s.fishery.fish, food_before);
        assert_eq!(s.expansion.skill_of(9), Some(Skill::Brewing));
        assert_eq!(s.expansion.skill_of(12), Some(Skill::Hunting));
        let mut bad = serde_json::to_value(s).unwrap();
        bad["expansion"]["hunters"][1]["id"] = serde_json::json!(9);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_hunts());
        // A standing order resumes on its own after rest and a meal. The
        // next fictional attempt fails and must create no new parcel/deed;
        // the next success is delivered once, without an extra order.
        game.world_mut().resource_mut::<Session>().paused = true;
        assert!(activate_resident_chore(&mut game, 12, "Go hunting / pause"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut saw_empty_return = false;
        let mut stopped_second = false;
        for _ in 0..26000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let j = serde_json::to_value(&s.expansion).unwrap()["hunters"][1].clone();
            let h = &j["hunt"];
            assert!(s.expansion.valid_hunts());
            if h["attempts"] == 2 && h["phase"] == "Returning" {
                assert_eq!(h["catch"], "None");
                assert_eq!(h["delivered"], 1);
                saw_empty_return = true;
            }
            if !stopped_second && h["attempts"] == 3 && h["catch"].get("Carried").is_some() {
                game.world_mut().resource_mut::<Session>().paused = true;
                assert!(activate_resident_chore(&mut game, 12, "Go hunting / pause"));
                game.world_mut().resource_mut::<Session>().paused = false;
                stopped_second = true;
            }
            let s = game.world().resource::<Settlement>();
            if stopped_second
                && !s.expansion.hunt_active(12)
                && crate::expansion::stores(&s.expansion, 4).unwrap().game_used == 2
            {
                break;
            }
        }
        let repeated = bytes(&mut game);
        let snap = Snapshot::decode(&repeated).unwrap();
        let h =
            serde_json::to_value(&snap.settlement.expansion).unwrap()["hunters"][1]["hunt"].clone();
        assert!(saw_empty_return && stopped_second);
        assert_eq!(h["attempts"], 3);
        assert_eq!(h["delivered"], 2);
        assert_eq!(
            snap.settlement
                .people
                .get(12)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BroughtGameHome)
                .count(),
            2
        );
        assert_eq!(
            crate::expansion::stores(&snap.settlement.expansion, 4)
                .unwrap()
                .game_used,
            2
        );
        if let Ok(path) = std::env::var("NAMED_HUNT_FIXTURE_DIR") {
            let folder = std::path::Path::new(&path);
            for (file, payload) in [
                ("old.json", original),
                ("queued.json", queued),
                ("both-out.json", both_out.unwrap()),
                ("carrying.json", carrying.unwrap()),
                ("final.json", final_bytes),
                ("repeated.json", repeated),
            ] {
                std::fs::write(folder.join(file), payload).unwrap();
            }
        }
    }

    #[test]
    fn old_no_boatbuilder_village_builds_and_fishes_with_a_basic_hull() {
        use crate::{
            expansion::{Phase, Skill, workshops::Trade},
            fishing::FishLocation as F,
            inspection::activate_resident_chore,
            people::DeedKind,
            simulation::LogLocation as L,
        };
        let mut game = App::new();
        game.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .insert_resource(Time::<Fixed>::from_seconds(0.1))
            .init_resource::<Daylight>()
            .init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((
                SimulationPlugin,
                crate::orders::OrdersPlugin,
                crate::inspection::InspectionPlugin,
            ));
        game.world_mut().spawn((Window::default(), PrimaryWindow));
        game.update();
        let original = if let Ok(path) = std::env::var("NO_BUILDER_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.expansion.set_new_game_skill_seed(5);
                s.order_homestead();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
                s.toggle_woodland();
            }
            let mut ready = false;
            for _ in 0..22000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.expansion.ready().is_some_and(|slot| slot < 3) && s.stored() >= 2 {
                    s.order_homestead();
                }
                if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                    s.toggle_woodland();
                }
                if s.expansion.families.len() == 3
                    && s.expansion.families[2].phase == Phase::Settled
                    && s.stored() >= 4
                {
                    s.stop_woodland();
                    ready = true;
                    break;
                }
            }
            assert!(ready);
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                assert!(s.expansion.order_workshop(9, Trade::Brewery));
                s.household_routine = false;
            }
            bytes(&mut game)
        };
        let old = Snapshot::decode(&original).unwrap();
        assert_eq!(old.settlement.expansion.skill_of(9), Some(Skill::Brewing));
        assert!(
            old.settlement
                .expansion
                .residents()
                .all(|id| old.settlement.expansion.skill_of(id) != Some(Skill::Boatbuilding))
        );
        let old_work =
            serde_json::to_value(&old.settlement.expansion).unwrap()["workshops"].clone();
        assert_eq!(old_work.as_array().unwrap().len(), 1);
        assert_eq!(old_work[0]["id"], 9);
        let before_skills: Vec<_> = old
            .settlement
            .expansion
            .residents()
            .map(|id| (id, old.settlement.expansion.skill_of(id)))
            .collect();
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), original);
        assert!(!activate_resident_chore(&mut game, 11, "Build boat"));
        assert!(activate_resident_chore(&mut game, 9, "Build boat"));
        assert!(!activate_resident_chore(&mut game, 9, "Build boat"));
        let projects = serde_json::to_value(&game.world().resource::<Settlement>().expansion)
            .unwrap()["workshops"]
            .clone();
        assert_eq!(projects.as_array().unwrap().len(), 2);
        assert_eq!(projects[0], old_work[0]);
        let key = projects[1]["id"].as_u64().unwrap() as u32;
        assert_ne!(key, 9);
        assert_eq!(projects[1]["kind"], "Boat");
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert!(s.request_helper());
            s.fishery.order_household_fishing();
        }
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        let mut complete = false;
        for _ in 0..20000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let j = serde_json::to_value(&s.expansion).unwrap();
            let projects = j["workshops"].as_array().unwrap();
            assert!(s.expansion.valid_workshops(s), "{projects:?}");
            if carried.is_none() && !projects[1]["timber_cargo"].is_null() {
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                game.world_mut().resource_mut::<Session>().paused = false;
                carried = Some(payload);
            }
            let s = game.world().resource::<Settlement>();
            if s.expansion.can_order_skiff(10) && s.fishery.fish == [F::RawStored; 4] {
                complete = true;
                break;
            }
        }
        assert!(complete && carried.is_some());
        game.world_mut().resource_mut::<Session>().paused = true;
        let built = bytes(&mut game);
        {
            let s = game.world().resource::<Settlement>();
            assert_eq!(s.count(L::WorkshopBuilt(9)), 2);
            assert_eq!(s.count(L::WorkshopBuilt(key)), 2);
            assert_eq!(
                s.people
                    .get(9)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::BuiltBoat)
                    .count(),
                1
            );
            assert_eq!(
                s.people
                    .get(9)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::BuiltBrewHouse)
                    .count(),
                1
            );
            assert!(
                before_skills
                    .iter()
                    .all(|&(id, skill)| s.expansion.skill_of(id) == skill)
            );
        }
        assert!(activate_resident_chore(
            &mut game,
            10,
            "Fish with built boat / pause"
        ));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut afloat = None;
        let mut delivered = None;
        for _ in 0..20000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let b = serde_json::to_value(&s.expansion).unwrap()["skiffs"][0].clone();
            assert_eq!(b["builder"], key);
            assert_eq!(b["operator"], 10);
            assert!(s.expansion.valid_skiffs());
            if afloat.is_none() && b["catch"] == "Aboard" {
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                game.world_mut().resource_mut::<Session>().paused = false;
                afloat = Some(payload);
            }
            if delivered.is_none() && b["catch"] == serde_json::json!({"Home":3}) {
                delivered = Some(bytes(&mut game));
                game.world_mut().resource_mut::<Session>().paused = true;
                assert!(activate_resident_chore(
                    &mut game,
                    10,
                    "Fish with built boat / pause"
                ));
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            if b["eaten"] == 1 && b["leg"] == "Idle" {
                break;
            }
        }
        assert!(afloat.is_some() && delivered.is_some());
        let final_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&final_bytes).unwrap();
        let j = serde_json::to_value(&snap.settlement.expansion).unwrap();
        assert_eq!(j["skiffs"][0]["caught"], 1);
        assert_eq!(j["skiffs"][0]["eaten"], 1);
        assert_eq!(j["skiffs"][0]["leg"], "Idle");
        assert_eq!(snap.settlement.fishery.fish, [F::RawStored; 4]);
        assert_eq!(snap.settlement.count(L::WorkshopBuilt(9)), 2);
        assert_eq!(snap.settlement.count(L::WorkshopBuilt(key)), 2);
        assert_eq!(snap.settlement.expansion.skiff_food(3), 0);
        assert!(
            crate::expansion::stores(&snap.settlement.expansion, 3)
                .unwrap()
                .fish_used
                >= 1
        );
        // Reject a duplicated material key even if all other state is valid.
        let mut bad = serde_json::to_value(&snap.settlement).unwrap();
        bad["expansion"]["workshops"][1]["id"] = serde_json::json!(9);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_workshops(&bad));
        if let Ok(path) = std::env::var("BASIC_BOAT_FIXTURE_DIR") {
            let dir = std::path::Path::new(&path);
            for (file, data) in [
                ("old.json", original),
                ("queued.json", queued),
                ("carried.json", carried.unwrap()),
                ("built.json", built),
                ("afloat.json", afloat.unwrap()),
                ("delivered.json", delivered.unwrap()),
                ("final.json", final_bytes),
            ] {
                std::fs::write(dir.join(file), data).unwrap();
            }
        }
    }

    #[test]
    fn built_boat_launches_for_a_different_adult_and_feeds_their_home() {
        use crate::{
            expansion::{Phase, workshops::Trade},
            fishing::{CoastalTask as C, FishLocation as F},
            simulation::Task,
        };
        let mut game = app();
        let original = if let Ok(path) = std::env::var("SKIFF_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.expansion.set_new_game_skill_seed(362);
                s.order_homestead();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
                s.toggle_woodland();
            }
            for _ in 0..22000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.expansion.ready().is_some_and(|slot| slot < 3) && s.stored() >= 2 {
                    s.order_homestead();
                }
                if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                    s.toggle_woodland();
                }
                if s.expansion.families.len() == 3
                    && s.expansion.families[2].phase == Phase::Settled
                    && s.stored() >= 4
                {
                    s.stop_woodland();
                    break;
                }
            }
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                assert!(s.expansion.order_workshop(17, Trade::Boat));
            }
            for _ in 0..17000 {
                game.update();
                if game
                    .world()
                    .resource::<Settlement>()
                    .expansion
                    .workshop_status(17)
                    == Some("Boat complete on its trestles")
                {
                    break;
                }
            }
            bytes(&mut game)
        };
        let old = Snapshot::decode(&original).unwrap();
        assert_eq!(
            old.settlement.expansion.workshop_status(17),
            Some("Boat complete on its trestles")
        );
        assert!(
            serde_json::to_value(&old.settlement.expansion)
                .unwrap()
                .get("skiffs")
                .is_none()
        );
        let installed = old
            .settlement
            .count(crate::simulation::LogLocation::WorkshopBuilt(17));
        let old_settlement = serde_json::to_value(&old.settlement).unwrap();
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(
            serde_json::to_value(game.world().resource::<Settlement>()).unwrap(),
            old_settlement
        );
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            assert!(s.request_helper());
            s.fishery.order_household_fishing();
            assert!(!s.expansion.can_order_skiff(11));
            // Inga, not the boatbuilder, uses the actual built hull.
            assert!(s.expansion.order_skiff(10).contains("launch"));
            assert!(s.expansion.order_skiff(9).contains("No free boat"));
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut simultaneous = None;
        let mut aboard = None;
        let mut caught_twice = false;
        let mut delivered = None;
        for _ in 0..26000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let j = serde_json::to_value(&s.expansion).unwrap();
            let b = &j["skiffs"][0];
            assert_eq!(b["builder"], 17);
            assert_eq!(b["operator"], 10);
            assert!(s.expansion.valid_skiffs(), "{b:?}");
            let boat = s.expansion.skiff_afloat(10);
            let mut workers = game.world_mut().query::<&Worker>();
            if simultaneous.is_none()
                && boat
                && b["boat"][1].as_f64().unwrap() > 12.0
                && workers.iter(game.world()).any(|w| {
                    w.id == 2
                        && w.position.y > 11.0
                        && matches!(
                            w.task,
                            Task::Coastal(C::RowOut | C::FishingAfloat | C::RowBack)
                        )
                })
            {
                let payload = bytes(&mut game);
                let snap = Snapshot::decode(&payload).unwrap();
                snap.restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                game.world_mut().resource_mut::<Session>().paused = false;
                simultaneous = Some(payload);
            }
            if aboard.is_none() && b["catch"] == "Aboard" {
                let payload = bytes(&mut game);
                let snap = Snapshot::decode(&payload).unwrap();
                snap.restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                game.world_mut().resource_mut::<Session>().paused = false;
                aboard = Some(payload);
            }
            if delivered.is_none() && b["catch"] == serde_json::json!({"Home":3}) {
                assert_eq!(
                    game.world()
                        .resource::<Settlement>()
                        .expansion
                        .skiff_food(3),
                    1
                );
                delivered = Some(bytes(&mut game));
            }
            if b["caught"].as_u64().unwrap() >= 2 {
                caught_twice = true;
                let mut s = game.world_mut().resource_mut::<Settlement>();
                assert!(s.expansion.order_skiff(10).contains("paused"));
                break;
            }
        }
        assert!(
            simultaneous.is_some() && caught_twice && aboard.is_some() && delivered.is_some(),
            "two independent boats, repeated real meals"
        );
        // Pause must not strand the second fish. No third trip starts.
        for _ in 0..10000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if !s.expansion.skiff_active(10) && s.expansion.skiff_food(3) == 0 {
                break;
            }
        }
        let final_bytes = bytes(&mut game);
        let snap = Snapshot::decode(&final_bytes).unwrap();
        let j = serde_json::to_value(&snap.settlement.expansion).unwrap();
        let b = &j["skiffs"][0];
        assert_eq!(b["caught"], 2);
        assert_eq!(b["eaten"], 2);
        assert_eq!(b["leg"], "Idle");
        assert_eq!(snap.settlement.fishery.fish, [F::RawStored; 4]);
        assert_eq!(snap.settlement.fishery.fresh_pantry(), 1);
        assert_eq!(
            snap.settlement
                .count(crate::simulation::LogLocation::WorkshopBuilt(17)),
            installed
        );
        assert!(
            crate::expansion::stores(&snap.settlement.expansion, 3)
                .unwrap()
                .fish_used
                >= 2
        );
        assert!(
            snap.settlement
                .fishery
                .fish
                .iter()
                .all(|f| !matches!(f, F::Home(3) | F::Eaten(3)))
        );
        // The original hull's lifetime catch cannot be duplicated by assigning
        // a new adult after its named skipper has paused.
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            assert!(s.expansion.order_skiff(9).contains("available boat"));
        }
        let j = serde_json::to_value(&game.world().resource::<Settlement>().expansion).unwrap();
        assert_eq!(j["skiffs"].as_array().unwrap().len(), 1);
        assert_eq!(j["skiffs"][0]["builder"], 17);
        assert_eq!(j["skiffs"][0]["operator"], 9);
        let mut bad: serde_json::Value = serde_json::to_value(&snap.settlement).unwrap();
        let boat = bad["expansion"]["skiffs"][0].clone();
        bad["expansion"]["skiffs"]
            .as_array_mut()
            .unwrap()
            .push(boat);
        let bad: Settlement = serde_json::from_value(bad).unwrap();
        assert!(!bad.expansion.valid_skiffs());
        if let Ok(path) = std::env::var("SKIFF_FIXTURE_DIR") {
            let folder = std::path::Path::new(&path);
            std::fs::write(folder.join("old.json"), original).unwrap();
            std::fs::write(folder.join("aboard.json"), aboard.unwrap()).unwrap();
            std::fs::write(folder.join("two-afloat.json"), simultaneous.unwrap()).unwrap();
            std::fs::write(folder.join("delivered.json"), delivered.unwrap()).unwrap();
            std::fs::write(folder.join("final.json"), final_bytes).unwrap();
        }
    }

    #[test]
    fn five_house_save_grows_to_ten_with_real_families_and_roundtrips() {
        ten_house_fixture();
    }
    fn ten_house_fixture() -> Vec<u8> {
        use crate::{
            expansion::{Phase, SITES, id_for},
            simulation::LogLocation as L,
        };
        let mut game = app();
        let old_bytes = if let Ok(path) = std::env::var("TEN_HOME_OLD_SAVE") {
            std::fs::read(path).unwrap()
        } else {
            {
                let mut s = game.world_mut().resource_mut::<Settlement>();
                s.expansion.set_new_game_skill_seed(362);
                s.order_homestead();
                for tree in 0..3 {
                    s.request_harvest(tree);
                }
                s.toggle_woodland();
            }
            for _ in 0..22000 {
                game.update();
                let mut s = game.world_mut().resource_mut::<Settlement>();
                if s.expansion.ready().is_some_and(|slot| slot < 3) && s.stored() >= 2 {
                    s.order_homestead();
                }
                if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                    s.toggle_woodland();
                }
                if s.expansion.families.len() == 3
                    && s.expansion.families[2].phase == Phase::Settled
                {
                    s.stop_woodland();
                    break;
                }
            }
            bytes(&mut game)
        };
        let old = Snapshot::decode(&old_bytes).unwrap();
        assert_eq!(old.settlement.expansion.families.len(), 3);
        let original_residents: Vec<_> = old
            .settlement
            .expansion
            .residents()
            .map(|id| {
                (
                    id,
                    old.settlement.people.get(id).unwrap().clone(),
                    old.settlement.expansion.skill_of(id),
                )
            })
            .collect();
        let original_workshops =
            serde_json::to_value(&old.settlement.expansion).unwrap()["workshops"].clone();
        let original_settlement = serde_json::to_value(&old.settlement).unwrap();
        old.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        let restored = Snapshot::decode(&bytes(&mut game)).unwrap();
        assert_eq!(
            serde_json::to_value(&restored.settlement).unwrap(),
            original_settlement
        );
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried_tenth = false;
        for _ in 0..42000 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.ready().is_some() && s.stored() >= 2 {
                s.order_homestead();
            }
            if s.stored() < 6 && s.forestry.woodland.order != crate::woodland::Order::Gather {
                s.toggle_woodland();
            }
            if !carried_tenth && s.count(L::ExpansionCargo(10)) > 0 {
                carried_tenth = true;
                drop(s);
                let payload = bytes(&mut game);
                let saved = Snapshot::decode(&payload).unwrap();
                saved.restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                game.world_mut().resource_mut::<Session>().paused = false;
                continue;
            }
            if s.expansion.families.len() == SITES.len()
                && s.expansion.families.last().unwrap().phase == Phase::Settled
            {
                s.stop_woodland();
                break;
            }
        }
        let completed = bytes(&mut game);
        let result = Snapshot::decode(&completed).unwrap();
        assert!(carried_tenth);
        assert_eq!(result.settlement.expansion.families.len(), SITES.len());
        for slot in 0..SITES.len() {
            assert_eq!(
                result.settlement.expansion.families[slot].phase,
                Phase::Settled
            );
            assert_eq!(result.settlement.count(L::ExpansionBuilt(id_for(slot))), 2);
            let ids = result.settlement.expansion.member_ids(slot);
            assert!(result.settlement.expansion.can_order_supplies(ids[0]));
            assert!(result.settlement.expansion.can_order_supplies(ids[1]));
            assert!(!result.settlement.expansion.can_order_supplies(ids[2]));
        }
        for (id, person, skill) in original_residents {
            let actual = result.settlement.people.get(id).unwrap();
            assert_eq!(actual.name, person.name);
            assert_eq!(actual.birth_year, person.birth_year);
            assert_eq!(actual.spouse, person.spouse);
            assert_eq!(actual.parent, person.parent);
            assert_eq!(result.settlement.expansion.skill_of(id), skill);
        }
        assert_eq!(
            serde_json::to_value(&result.settlement.expansion).unwrap()["workshops"],
            original_workshops
        );
        result.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), completed);
        if let Ok(path) = std::env::var("TEN_HOME_FIXTURE") {
            std::fs::write(path, &completed).unwrap();
        }
        completed
    }

    #[test]
    fn old_ten_house_save_acquires_independent_hens_and_feeds_two_homes() {
        use crate::{
            inspection::activate_resident_chore,
            people::DeedKind,
            poultry::{Chore, Egg},
            simulation::LogLocation as L,
        };
        let old = if let Ok(path) = std::env::var("LOCAL_HENS_OLD") {
            std::fs::read(path).unwrap()
        } else {
            ten_house_fixture()
        };
        let snap = Snapshot::decode(&old).unwrap();
        let mut game = smithy_app();
        snap.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), old);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            s.stop_woodland();
        }
        let baseline = bytes(&mut game);
        let b = Snapshot::decode(&baseline).unwrap();
        let trade = (
            b.settlement.flock.wool,
            b.settlement.barter.salt,
            b.settlement.fishery.fish,
        );
        let mut e = b.settlement.expansion.clone();
        for slot in 0..crate::expansion::SITES.len() {
            let id = e.member_ids(slot)[0];
            assert!(
                e.order_hens(id),
                "no safe future yard for household {}",
                3 + slot
            );
        }
        assert!(!activate_resident_chore(&mut game, 11, "Acquire hens"));
        assert!(!activate_resident_chore(&mut game, 11, "Collect egg"));
        assert!(activate_resident_chore(&mut game, 9, "Acquire hens"));
        assert!(activate_resident_chore(&mut game, 29, "Acquire hens"));
        assert!(!activate_resident_chore(&mut game, 10, "Acquire hens"));
        let queued = bytes(&mut game);
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut transport = None;
        let mut ready = false;
        for _ in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if transport.is_none()
                && s.expansion
                    .local_hens(0)
                    .is_some_and(|p| p.crate_pose().is_some())
            {
                assert_eq!(s.count(L::PoultryTrade(3)), 1);
                assert!(s.expansion.local_hens(0).unwrap().flock.is_none());
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                transport = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            let s = game.world().resource::<Settlement>();
            if [0, 3].iter().all(|&slot| {
                s.expansion
                    .local_hens(slot)
                    .is_some_and(|p| p.flock.is_some())
            }) && !s.expansion.poultry_active(9)
                && !s.expansion.poultry_active(29)
            {
                ready = true;
                break;
            }
        }
        assert!(ready, "both households received hens");
        assert!(transport.is_some());
        game.world_mut().resource_mut::<Session>().paused = true;
        let arrived = bytes(&mut game);
        let s = &Snapshot::decode(&arrived).unwrap().settlement;
        assert_eq!(s.count(L::PoultryTrade(3)), 1);
        assert_eq!(s.count(L::PoultryTrade(6)), 1);
        assert_eq!((s.flock.wool, s.barter.salt, s.fishery.fish), trade);
        for id in [9, 29] {
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::AcquiredHens)
                    .count(),
                1
            );
        }
        let p = s.expansion.local_hens(0).unwrap();
        let hen_at = p.map(p.flock.as_ref().unwrap().hen_pose(0).position);
        assert!(crate::world::walkable(hen_at));
        assert!(activate_resident_chore(&mut game, 11, "Collect egg"));
        assert!(activate_resident_chore(&mut game, 31, "Collect egg"));
        assert!(activate_resident_chore(&mut game, 11, "Feed hens"));
        assert!(!activate_resident_chore(&mut game, 11, "Build boat"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut egg_trip = None;
        let mut fed = false;
        let mut peck = false;
        let mut moved = false;
        for _ in 0..4000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let p = s.expansion.local_hens(0).unwrap();
            let flock = p.flock.as_ref().unwrap();
            fed |= flock.feed_at_spot || flock.child.phase == Chore::ScatterFeed;
            peck |= flock.hen_pose(0).peck > 0.6;
            moved |= p.map(flock.hen_pose(0).position).distance(hen_at) > 0.3;
            if egg_trip.is_none() && flock.eggs.contains(&Egg::Carried) {
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                egg_trip = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            let s = game.world().resource::<Settlement>();
            if crate::expansion::stores(&s.expansion, 3).unwrap().eggs_used == 1
                && crate::expansion::stores(&s.expansion, 6).unwrap().eggs_used == 1
            {
                break;
            }
        }
        let final_bytes = bytes(&mut game);
        let final_s = Snapshot::decode(&final_bytes).unwrap();
        assert!(fed && peck && moved && egg_trip.is_some());
        for (slot, home) in [(0, 3), (3, 6)] {
            let s = &final_s.settlement;
            let f = s
                .expansion
                .local_hens(slot)
                .unwrap()
                .flock
                .as_ref()
                .unwrap();
            assert_eq!(f.delivered, 1);
            assert_eq!(
                crate::expansion::stores(&s.expansion, home)
                    .unwrap()
                    .eggs_used,
                1
            );
            assert!(f.valid(1));
        }
        let s = &final_s.settlement;
        assert_eq!((s.flock.wool, s.barter.salt, s.fishery.fish), trade);
        let mut corrupt = serde_json::to_value(s).unwrap();
        corrupt["expansion"]["local_poultry"][0]["payment"] =
            corrupt["expansion"]["local_poultry"][1]["payment"].clone();
        let corrupt: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(!corrupt.expansion.valid_local_poultry(&corrupt));
        // A live routine starts both children's own egg trips without clicking
        // either child's menu. No second acquisition or payment may occur.
        Snapshot::decode(&arrived)
            .unwrap()
            .restore(game.world_mut());
        game.world_mut()
            .resource_mut::<Settlement>()
            .household_routine = true;
        game.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..4000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if [0, 3].iter().all(|&slot| {
                s.expansion
                    .local_hens(slot)
                    .unwrap()
                    .flock
                    .as_ref()
                    .unwrap()
                    .delivered
                    > 0
            }) {
                break;
            }
        }
        let auto = bytes(&mut game);
        let s = &Snapshot::decode(&auto).unwrap().settlement;
        assert!([0, 3].iter().all(|&slot| {
            s.expansion
                .local_hens(slot)
                .unwrap()
                .flock
                .as_ref()
                .unwrap()
                .delivered
                > 0
        }));
        assert_eq!(s.count(L::PoultryTrade(3)), 1);
        assert_eq!(s.count(L::PoultryTrade(6)), 1);
        if let Ok(dir) = std::env::var("LOCAL_HENS_FIXTURES") {
            for (file, payload) in [
                ("old.json", old),
                ("baseline.json", baseline),
                ("queued.json", queued),
                ("bringing.json", transport.unwrap()),
                ("arrived.json", arrived),
                ("egg.json", egg_trip.unwrap()),
                ("final.json", final_bytes),
            ] {
                std::fs::write(std::path::Path::new(&dir).join(file), payload).unwrap();
            }
        }
    }

    #[test]
    fn personal_farmyards_follow_actual_completed_houses_and_leave_saves_exact() {
        let mut game = App::new();
        game.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .insert_resource(Time::<Fixed>::from_seconds(0.1))
            .init_resource::<Daylight>()
            .init_resource::<CameraRig>()
            .add_plugins(SimulationPlugin)
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_plugins(crate::homestead::HomesteadPlugin);
        game.update();
        let visible_yards = |world: &mut World| {
            let mut query = world.query::<(&Name, &Visibility)>();
            let parts: Vec<_> = query
                .iter(world)
                .filter(|(name, _)| name.as_str().ends_with("personal wall and yard belongings"))
                .map(|(_, visibility)| *visibility)
                .collect();
            assert_eq!(parts.len(), 9);
            parts
                .into_iter()
                .filter(|v| *v != Visibility::Hidden)
                .count()
        };
        assert_eq!(visible_yards(game.world_mut()), 0);
        let full = std::env::var("DECOR_OLD_FULL")
            .map_or_else(|_| ten_house_fixture(), |p| std::fs::read(p).unwrap());
        for (old, expected) in [
            (Some(full), 9),
            (
                std::env::var("DECOR_OLD_PARTIAL")
                    .ok()
                    .map(|p| std::fs::read(p).unwrap()),
                7,
            ),
            (
                std::env::var("DECOR_OLD_RUIN")
                    .ok()
                    .map(|p| std::fs::read(p).unwrap()),
                9,
            ),
        ] {
            let Some(old) = old else {
                continue;
            };
            let snapshot = Snapshot::decode(&old).unwrap();
            let settlement = serde_json::to_value(&snapshot.settlement).unwrap();
            let workers = serde_json::to_value(&snapshot.workers).unwrap();
            let seconds = snapshot.seconds;
            snapshot.restore(game.world_mut());
            game.update();
            assert_eq!(visible_yards(game.world_mut()), expected);
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            let restored = Snapshot::decode(&bytes(&mut game)).unwrap();
            assert_eq!(
                serde_json::to_value(&restored.settlement).unwrap(),
                settlement
            );
            assert_eq!(serde_json::to_value(&restored.workers).unwrap(), workers);
            assert_eq!(restored.seconds, seconds);
            assert_eq!(visible_yards(game.world_mut()), expected);
        }
    }

    #[test]
    fn old_hen_farms_buy_and_shear_independent_pastures() {
        use crate::{
            inspection::activate_resident_chore,
            livestock::{WOOL_UNITS, WoolLocation as W},
            people::DeedKind,
            simulation::LogLocation as L,
        };
        let old = if let Ok(path) = std::env::var("LOCAL_SHEEP_OLD") {
            std::fs::read(path).unwrap()
        } else {
            // A real simulation builds the ten farms and supplies two existing hen yards.
            let mut app = smithy_app();
            Snapshot::decode(&ten_house_fixture())
                .unwrap()
                .restore(app.world_mut());
            {
                let mut s = app.world_mut().resource_mut::<Settlement>();
                s.household_routine = false;
                s.stop_woodland();
            }
            assert!(activate_resident_chore(&mut app, 9, "Acquire hens"));
            assert!(activate_resident_chore(&mut app, 29, "Acquire hens"));
            app.world_mut().resource_mut::<Session>().paused = false;
            for _ in 0..16000 {
                app.update();
                let s = app.world().resource::<Settlement>();
                if [0, 3].iter().all(|&slot| {
                    s.expansion
                        .local_hens(slot)
                        .is_some_and(|p| p.flock.is_some())
                }) && !s.expansion.poultry_active(9)
                    && !s.expansion.poultry_active(29)
                {
                    break;
                }
            }
            bytes(&mut app)
        };
        let mut game = smithy_app();
        Snapshot::decode(&old).unwrap().restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        assert_eq!(bytes(&mut game), old);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.household_routine = false;
            s.stop_woodland();
        }
        let baseline = bytes(&mut game);
        let b = Snapshot::decode(&baseline).unwrap().settlement;
        let trade = (b.flock.wool, b.barter.salt, b.fishery.fish);
        assert!(b.expansion.local_hens(0).unwrap().flock.is_some());
        assert!(b.expansion.local_hens(3).unwrap().flock.is_some());
        assert!(!activate_resident_chore(&mut game, 11, "Acquire sheep"));
        assert!(!activate_resident_chore(&mut game, 11, "Shear own sheep"));
        assert!(!activate_resident_chore(&mut game, 9, "Shear own sheep"));
        assert!(activate_resident_chore(&mut game, 9, "Acquire sheep"));
        assert!(activate_resident_chore(&mut game, 29, "Acquire sheep"));
        assert!(!activate_resident_chore(&mut game, 10, "Acquire sheep"));
        let queued = bytes(&mut game);
        let mut clone = Snapshot::decode(&queued).unwrap().settlement.expansion;
        for slot in [1, 2, 4, 5, 6, 7] {
            let who = clone.member_ids(slot)[0];
            assert!(
                clone.order_sheep(who),
                "no pasture for household {}",
                slot + 3
            );
        }
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut leading = None;
        let mut arrived = false;
        for _ in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            if leading.is_none()
                && s.expansion
                    .local_pasture(0)
                    .is_some_and(|p| p.leading().is_some())
            {
                assert_eq!(s.count(L::SheepTrade(3)), 1);
                assert!(s.expansion.local_pasture(0).unwrap().flock.is_none());
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                leading = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            let s = game.world().resource::<Settlement>();
            if [0, 3].iter().all(|&slot| {
                s.expansion
                    .local_pasture(slot)
                    .is_some_and(|p| p.flock.is_some())
            }) && !s.expansion.pasture_active(9)
                && !s.expansion.pasture_active(29)
            {
                arrived = true;
                break;
            }
        }
        assert!(arrived && leading.is_some());
        game.world_mut().resource_mut::<Session>().paused = true;
        let ready = bytes(&mut game);
        let s = Snapshot::decode(&ready).unwrap().settlement;
        assert_eq!((s.flock.wool, s.barter.salt, s.fishery.fish), trade);
        for (slot, home, id) in [(0, 3, 9), (3, 6, 29)] {
            assert_eq!(s.count(L::SheepTrade(home)), 1);
            let f = s
                .expansion
                .local_pasture(slot)
                .unwrap()
                .flock
                .as_ref()
                .unwrap();
            assert_eq!(f.count(W::Fleece), WOOL_UNITS);
            assert!(s.expansion.local_hens(slot).unwrap().flock.is_some());
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::AcquiredSheep)
                    .count(),
                1
            );
        }
        // Two independent flocks actually visit several grazing points.
        game.world_mut().resource_mut::<Session>().paused = false;
        let start = s
            .expansion
            .local_pasture(0)
            .unwrap()
            .flock
            .as_ref()
            .unwrap()
            .sheep[0]
            .position;
        let mut moved = false;
        for _ in 0..400 {
            game.update();
            let f = game
                .world()
                .resource::<Settlement>()
                .expansion
                .local_pasture(0)
                .unwrap()
                .flock
                .as_ref()
                .unwrap();
            moved |= f.sheep[0].position.distance(start) > 0.5;
        }
        assert!(moved);
        game.world_mut().resource_mut::<Session>().paused = true;
        // A different adult at the same home can shear; a child cannot.
        assert!(activate_resident_chore(&mut game, 10, "Shear own sheep"));
        assert!(activate_resident_chore(&mut game, 29, "Shear own sheep"));
        assert!(!activate_resident_chore(&mut game, 9, "Shear own sheep"));
        game.world_mut().resource_mut::<Session>().paused = false;
        let mut carried = None;
        let mut ground = false;
        let mut finished = false;
        for _ in 0..16000 {
            game.update();
            let s = game.world().resource::<Settlement>();
            let f = s
                .expansion
                .local_pasture(0)
                .unwrap()
                .flock
                .as_ref()
                .unwrap();
            ground |= f.count(W::Ground) > 0;
            if carried.is_none() && f.count(W::Carried) == 1 {
                let payload = bytes(&mut game);
                Snapshot::decode(&payload)
                    .unwrap()
                    .restore(game.world_mut());
                game.world_mut().resource_mut::<CameraRig>().toggle();
                assert_eq!(bytes(&mut game), payload);
                carried = Some(payload);
                game.world_mut().resource_mut::<Session>().paused = false;
            }
            let s = game.world().resource::<Settlement>();
            if [0, 3].iter().all(|&slot| {
                s.expansion
                    .local_pasture(slot)
                    .unwrap()
                    .flock
                    .as_ref()
                    .unwrap()
                    .count(W::Stored)
                    == WOOL_UNITS
            }) && !s.expansion.pasture_active(10)
                && !s.expansion.pasture_active(29)
            {
                finished = true;
                break;
            }
        }
        assert!(ground && carried.is_some() && finished);
        game.world_mut().resource_mut::<Session>().paused = true;
        let final_bytes = bytes(&mut game);
        let s = Snapshot::decode(&final_bytes).unwrap().settlement;
        assert_eq!((s.flock.wool, s.barter.salt, s.fishery.fish), trade);
        for (slot, home, id) in [(0, 3, 10), (3, 6, 29)] {
            let f = s
                .expansion
                .local_pasture(slot)
                .unwrap()
                .flock
                .as_ref()
                .unwrap();
            assert_eq!(f.count(W::Stored), WOOL_UNITS);
            assert!(f.craft_location().is_none());
            assert_eq!(s.count(L::SheepTrade(home)), 1);
            assert_eq!(s.count(L::PoultryTrade(home)), 1);
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::StoredOwnWool)
                    .count(),
                1
            );
            assert!(!activate_resident_chore(&mut game, id, "Shear own sheep"));
        }
        let mut corrupt = serde_json::to_value(&s).unwrap();
        corrupt["expansion"]["pastures"][0]["payment"] =
            corrupt["expansion"]["pastures"][1]["payment"].clone();
        let corrupt: Settlement = serde_json::from_value(corrupt).unwrap();
        assert!(!corrupt.expansion.valid_pastures(&corrupt));
        if let Ok(dir) = std::env::var("LOCAL_SHEEP_FIXTURES") {
            for (file, payload) in [
                ("old.json", old),
                ("queued.json", queued),
                ("leading.json", leading.unwrap()),
                ("ready.json", ready),
                ("carried.json", carried.unwrap()),
                ("final.json", final_bytes),
            ] {
                std::fs::write(std::path::Path::new(&dir).join(file), payload).unwrap();
            }
        }
    }

    #[test]
    fn named_weaver_snapshot_keeps_the_same_reserved_and_carried_wool() {
        raw_wool_fixture();
    }

    fn raw_wool_fixture() -> Vec<u8> {
        use crate::{
            expansion::{Phase, Skill, SupplyOrder},
            livestock::CraftLocation,
        };
        let mut game = app();
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.expansion.set_new_game_skill_seed(31);
            s.order_homestead();
            for tree in 0..3 {
                s.request_harvest(tree);
            }
        }
        let mut id = None;
        for _ in 0..7500 {
            game.update();
            let mut s = game.world_mut().resource_mut::<Settlement>();
            if s.expansion.ready() == Some(0) && s.stored() >= 2 {
                s.order_homestead();
            }
            if s.expansion
                .families
                .first()
                .is_some_and(|family| family.phase == Phase::Settled)
            {
                s.household_routine = false;
                let [_, partner, _] = s.expansion.member_ids(0);
                assert_eq!(s.expansion.skill_of(partner), Some(Skill::Weaving));
                assert!(s.expansion.order_supplies(partner, SupplyOrder::CraftWool));
                s.flock.request_shear();
                id = Some(partner);
                break;
            }
        }
        let id = id.unwrap();
        for phase in [
            CraftLocation::Reserved(3),
            CraftLocation::Carried(3),
            CraftLocation::Home(3),
        ] {
            for _ in 0..2500 {
                game.update();
                if game.world().resource::<Settlement>().flock.craft_location() == Some(phase) {
                    break;
                }
            }
            let snap = bytes(&mut game);
            let restored = Snapshot::decode(&snap).unwrap();
            assert_eq!(restored.settlement.flock.craft_location(), Some(phase));
            if phase == CraftLocation::Carried(3) {
                assert!(crate::expansion::is_carrying(
                    &restored.settlement.expansion,
                    id
                ));
                let mut invalid: SaveFile = serde_json::from_slice(&snap).unwrap();
                let mut payload: serde_json::Value =
                    serde_json::from_str(&invalid.payload).unwrap();
                payload["settlement"]["flock"]["craft_wool"]["location"] =
                    serde_json::json!({"Carried":4});
                invalid.payload = serde_json::to_string(&payload).unwrap();
                invalid.checksum = checksum(invalid.payload.as_bytes());
                assert!(Snapshot::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
            }
            restored.restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), snap);
            game.world_mut().resource_mut::<Session>().paused = false;
        }
        bytes(&mut game)
    }

    #[test]
    fn named_weaver_prepares_the_same_owned_batch_across_views() {
        prepared_wool_fixture();
    }

    fn prepared_wool_fixture() -> Vec<u8> {
        use crate::{
            inspection::activate_resident_chore,
            livestock::{CraftLocation, WoolLocation},
            people::DeedKind,
        };
        let old = std::env::var("WEAVER_OLD_SAVE")
            .ok()
            .map(|p| std::fs::read(p).unwrap())
            .unwrap_or_else(raw_wool_fixture);
        let mut game = smithy_app();
        let initial = Snapshot::decode(&old).unwrap();
        let source = initial.settlement.flock.craft_source_for_test();
        let trade = initial.settlement.flock.wool;
        let id = 10;
        assert_eq!(
            initial.settlement.flock.craft_location(),
            Some(CraftLocation::Home(3))
        );
        assert!(!initial.settlement.expansion.wool_prepared());
        initial.restore(game.world_mut());
        game.update();
        assert_eq!(bytes(&mut game), old);
        assert!(!activate_resident_chore(&mut game, 9, "Prepare wool"));
        assert!(!activate_resident_chore(&mut game, 11, "Prepare wool"));
        assert!(activate_resident_chore(&mut game, id, "Prepare wool"));
        // Pending work can be replaced; an active physical batch cannot be dropped.
        assert!(activate_resident_chore(&mut game, id, "Bring firewood"));
        assert!(activate_resident_chore(&mut game, id, "Prepare wool"));
        let mut exports = vec![("old.json", old), ("queued.json", bytes(&mut game))];
        game.world_mut().resource_mut::<Session>().paused = false;
        for (name, target) in [
            ("carrying.json", "Carrying raw wool to the workbench"),
            ("working.json", "Separating and preparing wool fibres"),
            (
                "prepared.json",
                "Prepared wool: one batch ready for spinning",
            ),
        ] {
            for _ in 0..1800 {
                game.update();
                let s = game.world().resource::<Settlement>();
                assert!(s.expansion.valid_textile(s));
                if s.expansion.textile_status(id) == Some(target) {
                    break;
                }
            }
            let snap = bytes(&mut game);
            let restored = Snapshot::decode(&snap).unwrap();
            let s = &restored.settlement;
            assert_eq!(s.expansion.textile_status(id), Some(target));
            assert_eq!(s.flock.craft_location(), Some(CraftLocation::Home(3)));
            assert_eq!(s.flock.craft_source_for_test(), source);
            // The other sheep may still be shorn by the original crew as time
            // passes. No prepared fibres consume or reset the separate rolls.
            for (i, roll) in trade.iter().enumerate() {
                if *roll == WoolLocation::Stored {
                    assert_eq!(s.flock.wool[i], *roll);
                }
            }
            assert_eq!(s.expansion.wool_prepared(), name == "prepared.json");
            if name == "carrying.json" {
                assert!(s.expansion.textile_carrying(id));
                assert!(s.expansion.textile_wool_position().is_some());
            }
            if name == "working.json" {
                assert!(s.expansion.textile_elapsed(id).is_some());
                let mut invalid: SaveFile = serde_json::from_slice(&snap).unwrap();
                let mut payload: serde_json::Value =
                    serde_json::from_str(&invalid.payload).unwrap();
                payload["settlement"]["expansion"]["preparation"]["actor"] = serde_json::json!(11);
                invalid.payload = serde_json::to_string(&payload).unwrap();
                invalid.checksum = checksum(invalid.payload.as_bytes());
                assert!(Snapshot::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
            }
            restored.restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), snap);
            exports.push((name, snap));
            if name == "carrying.json" {
                assert!(activate_resident_chore(&mut game, id, "Bring firewood"));
            }
            game.world_mut().resource_mut::<Session>().paused = false;
        }
        let s = game.world().resource::<Settlement>();
        assert_eq!(
            s.people
                .get(id)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::PreparedWool)
                .count(),
            1
        );
        assert!(!activate_resident_chore(&mut game, id, "Prepare wool"));
        let final_save = bytes(&mut game);
        if let Ok(dir) = std::env::var("WEAVER_FIXTURES") {
            for (name, snap) in exports {
                std::fs::write(std::path::Path::new(&dir).join(name), snap).unwrap();
            }
        }
        final_save
    }

    #[test]
    fn named_spinner_uses_the_same_prepared_fibres_and_delivers_one_skein() {
        spun_wool_fixture();
    }

    fn spun_wool_fixture() -> Vec<u8> {
        use crate::{
            inspection::activate_resident_chore,
            livestock::{CraftLocation, WoolLocation},
            people::DeedKind,
        };
        // Optional authentic snapshots produced by the previous game binary.
        if let Ok(dir) = std::env::var("SPIN_PRIOR_DIR") {
            for name in ["old.json", "queued.json", "carrying.json", "working.json"] {
                let snap = std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
                let mut legacy = smithy_app();
                Snapshot::decode(&snap).unwrap().restore(legacy.world_mut());
                legacy.update();
                assert_eq!(bytes(&mut legacy), snap);
                assert!(!activate_resident_chore(&mut legacy, 10, "Spin wool"));
                legacy.world_mut().resource_mut::<CameraRig>().toggle();
                legacy.update();
                assert_eq!(bytes(&mut legacy), snap);
            }
        }
        let old = std::env::var("SPIN_OLD_SAVE")
            .ok()
            .map(|p| std::fs::read(p).unwrap())
            .unwrap_or_else(prepared_wool_fixture);
        let mut game = smithy_app();
        let initial = Snapshot::decode(&old).unwrap();
        let source = initial.settlement.flock.craft_source_for_test();
        let trade = initial.settlement.flock.wool;
        let id = 10;
        assert!(initial.settlement.expansion.wool_prepared());
        assert!(!initial.settlement.expansion.wool_spun());
        assert_eq!(
            initial.settlement.flock.craft_location(),
            Some(CraftLocation::Home(3))
        );
        initial.restore(game.world_mut());
        game.update();
        assert_eq!(bytes(&mut game), old);
        assert!(!activate_resident_chore(&mut game, 9, "Spin wool"));
        assert!(!activate_resident_chore(&mut game, 11, "Spin wool"));
        assert!(activate_resident_chore(&mut game, id, "Spin wool"));
        // Cancel only a queued spin, leaving the prepared material available.
        assert!(activate_resident_chore(&mut game, id, "Bring firewood"));
        assert!(
            game.world()
                .resource::<Settlement>()
                .expansion
                .wool_prepared()
        );
        assert!(activate_resident_chore(&mut game, id, "Spin wool"));
        let mut exports = vec![("old.json", old), ("queued.json", bytes(&mut game))];
        game.world_mut().resource_mut::<Session>().paused = false;
        for (name, target, yarn) in [
            (
                "carrying-fibres.json",
                "Carrying prepared wool to the spinning spot",
                false,
            ),
            ("spinning.json", "Spinning wool with a hand spindle", false),
            (
                "carrying-yarn.json",
                "Carrying spun yarn back to the bench",
                true,
            ),
            ("stored.json", "Returning from spinning", true),
            (
                "finished.json",
                "Spun yarn: one skein ready at the bench",
                true,
            ),
        ] {
            for _ in 0..1800 {
                game.update();
                let s = game.world().resource::<Settlement>();
                assert!(s.expansion.valid_textile(s));
                if s.expansion.textile_status(id) == Some(target) {
                    break;
                }
            }
            // Save at a genuinely animated intermediate moment rather than only the start.
            if name == "spinning.json" {
                for _ in 0..20 {
                    game.update();
                }
            }
            let snap = bytes(&mut game);
            let restored = Snapshot::decode(&snap).unwrap();
            let s = &restored.settlement;
            assert_eq!(s.expansion.textile_status(id), Some(target));
            assert_eq!(s.flock.craft_location(), Some(CraftLocation::Home(3)));
            assert_eq!(s.flock.craft_source_for_test(), source);
            for (i, roll) in trade.iter().enumerate() {
                if *roll == WoolLocation::Stored {
                    assert_eq!(s.flock.wool[i], *roll);
                }
            }
            assert_eq!(s.expansion.wool_spun(), yarn);
            assert_eq!(s.expansion.wool_prepared(), !yarn);
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::PreparedWool)
                    .count(),
                1
            );
            assert_eq!(
                s.people
                    .get(id)
                    .unwrap()
                    .deeds
                    .iter()
                    .filter(|d| d.kind == DeedKind::SpunWool)
                    .count(),
                usize::from(yarn)
            );
            if name.starts_with("carrying") {
                assert!(s.expansion.textile_carrying(id));
            }
            assert_eq!(
                s.expansion.spindle_transform().is_some(),
                name == "spinning.json"
            );
            if name == "spinning.json" {
                assert!(s.expansion.spinning_elapsed(id).unwrap() > 0.);
                // A saved yarn phase cannot be obtained before the deed and actual work.
                let mut invalid: SaveFile = serde_json::from_slice(&snap).unwrap();
                let mut payload: serde_json::Value =
                    serde_json::from_str(&invalid.payload).unwrap();
                payload["settlement"]["expansion"]["preparation"]["leg"] =
                    serde_json::json!("Spun");
                invalid.payload = serde_json::to_string(&payload).unwrap();
                invalid.checksum = checksum(invalid.payload.as_bytes());
                assert!(Snapshot::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
            }
            restored.restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), snap);
            exports.push((name, snap));
            if name == "carrying-fibres.json" {
                assert!(activate_resident_chore(&mut game, id, "Bring firewood"));
            }
            game.world_mut().resource_mut::<Session>().paused = false;
        }
        assert!(!activate_resident_chore(&mut game, id, "Spin wool"));
        assert!(!activate_resident_chore(&mut game, id, "Prepare wool"));
        let finished = bytes(&mut game);
        if let Ok(dir) = std::env::var("SPIN_FIXTURES") {
            for (name, snap) in exports {
                std::fs::write(std::path::Path::new(&dir).join(name), snap).unwrap();
            }
        }
        finished
    }

    #[test]
    fn named_weaver_turns_the_same_skein_into_one_small_cloth() {
        use crate::{
            inspection::activate_resident_chore,
            livestock::{CraftLocation, WoolLocation},
            people::DeedKind,
        };
        let id = 10;
        if let Ok(dir) = std::env::var("WEAVE_PRIOR_DIR") {
            for name in [
                "old.json",
                "queued.json",
                "carrying-fibres.json",
                "spinning.json",
                "carrying-yarn.json",
                "stored.json",
            ] {
                let snap = std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
                let mut legacy = smithy_app();
                Snapshot::decode(&snap).unwrap().restore(legacy.world_mut());
                legacy.update();
                assert_eq!(bytes(&mut legacy), snap);
                assert!(!activate_resident_chore(&mut legacy, id, "Weave cloth"));
                legacy.world_mut().resource_mut::<CameraRig>().toggle();
                legacy.update();
                assert_eq!(bytes(&mut legacy), snap);
            }
        }
        let old = std::env::var("WEAVE_OLD_SAVE")
            .ok()
            .map(|p| std::fs::read(p).unwrap())
            .unwrap_or_else(spun_wool_fixture);
        let mut game = smithy_app();
        let initial = Snapshot::decode(&old).unwrap();
        let source = initial.settlement.flock.craft_source_for_test();
        let trade = initial.settlement.flock.wool;
        assert!(initial.settlement.expansion.wool_spun());
        assert!(!initial.settlement.expansion.wool_woven());
        assert_eq!(
            initial.settlement.flock.craft_location(),
            Some(CraftLocation::Home(3))
        );
        initial.restore(game.world_mut());
        game.update();
        assert_eq!(bytes(&mut game), old);
        assert!(!activate_resident_chore(&mut game, 9, "Weave cloth"));
        assert!(!activate_resident_chore(&mut game, 11, "Weave cloth"));
        assert!(activate_resident_chore(&mut game, id, "Weave cloth"));
        assert!(activate_resident_chore(&mut game, id, "Bring firewood"));
        assert!(game.world().resource::<Settlement>().expansion.wool_spun());
        assert!(activate_resident_chore(&mut game, id, "Weave cloth"));
        let mut exports = vec![("old.json", old), ("queued.json", bytes(&mut game))];
        game.world_mut().resource_mut::<Session>().paused = false;
        for (name, target, woven) in [
            ("carrying-yarn.json", "Carrying yarn to the loom", false),
            ("weaving.json", "Weaving a small wool cloth", false),
            (
                "carrying-cloth.json",
                "Carrying woven cloth back to the bench",
                true,
            ),
            ("stored.json", "Returning from the loom", true),
            (
                "finished.json",
                "Woven cloth: one small piece ready at the bench",
                true,
            ),
        ] {
            for _ in 0..1800 {
                game.update();
                let s = game.world().resource::<Settlement>();
                assert!(s.expansion.valid_textile(s));
                if s.expansion.textile_status(id) == Some(target) {
                    break;
                }
            }
            if name == "weaving.json" {
                for _ in 0..55 {
                    game.update();
                }
            }
            let snap = bytes(&mut game);
            let restored = Snapshot::decode(&snap).unwrap();
            let s = &restored.settlement;
            assert_eq!(s.expansion.textile_status(id), Some(target));
            assert_eq!(s.flock.craft_location(), Some(CraftLocation::Home(3)));
            assert_eq!(s.flock.craft_source_for_test(), source);
            for (i, roll) in trade.iter().enumerate() {
                if *roll == WoolLocation::Stored {
                    assert_eq!(s.flock.wool[i], *roll);
                }
            }
            assert_eq!(s.expansion.wool_woven(), woven);
            assert_eq!(s.expansion.wool_spun(), !woven);
            assert!(!s.expansion.wool_prepared());
            for (kind, expected) in [
                (DeedKind::PreparedWool, 1),
                (DeedKind::SpunWool, 1),
                (DeedKind::WoveCloth, usize::from(woven)),
            ] {
                assert_eq!(
                    s.people
                        .get(id)
                        .unwrap()
                        .deeds
                        .iter()
                        .filter(|d| d.kind == kind)
                        .count(),
                    expected
                );
            }
            assert!(s.expansion.textile_loom().is_some());
            assert!(s.expansion.textile_wool_position().is_some());
            assert_eq!(
                s.expansion.textile_carrying(id),
                name.starts_with("carrying")
            );
            assert_eq!(
                s.expansion.weaving_progress().is_some(),
                name == "weaving.json"
            );
            if name == "weaving.json" {
                assert!(s.expansion.weaving_progress().unwrap() > 0.1);
                assert!(s.expansion.weaving_progress().unwrap() < 0.9);
                let mut invalid: SaveFile = serde_json::from_slice(&snap).unwrap();
                let mut payload: serde_json::Value =
                    serde_json::from_str(&invalid.payload).unwrap();
                payload["settlement"]["expansion"]["preparation"]["leg"] =
                    serde_json::json!("Woven");
                invalid.payload = serde_json::to_string(&payload).unwrap();
                invalid.checksum = checksum(invalid.payload.as_bytes());
                assert!(Snapshot::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
            }
            restored.restore(game.world_mut());
            game.world_mut().resource_mut::<CameraRig>().toggle();
            game.update();
            assert_eq!(bytes(&mut game), snap);
            exports.push((name, snap));
            if name == "carrying-yarn.json" {
                assert!(activate_resident_chore(&mut game, id, "Bring firewood"));
            }
            game.world_mut().resource_mut::<Session>().paused = false;
        }
        assert!(!activate_resident_chore(&mut game, id, "Weave cloth"));
        assert!(!activate_resident_chore(&mut game, id, "Spin wool"));
        assert!(!activate_resident_chore(&mut game, id, "Prepare wool"));
        if let Ok(dir) = std::env::var("WEAVE_FIXTURES") {
            for (name, snap) in exports {
                std::fs::write(std::path::Path::new(&dir).join(name), snap).unwrap();
            }
        }
    }

    #[test]
    fn clipped_craft_wool_roundtrips_and_invalid_drop_is_rejected() {
        let mut game = app();
        let original = bytes(&mut game);
        let before = Snapshot::decode(&original).unwrap();
        assert!(before.settlement.flock.craft_wool_at().is_none());
        assert_eq!(before.encode().unwrap(), original);
        game.world_mut()
            .resource_mut::<Settlement>()
            .flock
            .request_shear();
        for _ in 0..1600 {
            game.update();
            if game
                .world()
                .resource::<Settlement>()
                .flock
                .craft_wool_at()
                .is_some()
            {
                break;
            }
        }
        let clipped = bytes(&mut game);
        let loaded = Snapshot::decode(&clipped).unwrap();
        assert!(loaded.settlement.flock.craft_wool_at().is_some());
        loaded.restore(game.world_mut());
        game.world_mut().resource_mut::<CameraRig>().toggle();
        game.update();
        assert_eq!(bytes(&mut game), clipped);

        let mut envelope: SaveFile = serde_json::from_slice(&clipped).unwrap();
        let mut payload: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        payload["settlement"]["flock"]["craft_wool"]["position"] = serde_json::json!([0.0, 0.0]);
        envelope.payload = serde_json::to_string(&payload).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        assert!(Snapshot::decode(&serde_json::to_vec(&envelope).unwrap()).is_err());
    }

    #[test]
    fn old_wool_in_transit_credits_only_actual_loader_and_survives_reload() {
        use crate::{
            fishing::CoastalTask,
            livestock::WoolLocation::{Aboard, Carried, Exported, Trader},
            people::DeedKind::LoadedWoolBundle,
            shipping::VoyagePhase,
            simulation::Task,
            trade::SaltLocation,
        };
        let mut s = Settlement::default();
        s.calendar.advance(125.);
        s.coastal_assigned = true;
        s.coastal_owner = Some(2);
        s.people.register(2);
        s.voyage.phase = VoyagePhase::Loading;
        // An older loading save already had one bundle aboard but no wool deed.
        s.flock.wool = [Aboard, Trader, Trader, Trader];
        s.barter.salt.fill(SaltLocation::Stored);
        let founder = Worker::default();
        let mut loader = Worker::for_home(1);
        loader.id = 2;
        loader.role = WorkerRole::Coastal;
        loader.position = crate::trade::TRADE_WORK;
        for _ in 0..250 {
            loader.advance(0.0625, &mut s);
            if loader.task == Task::Coastal(CoastalTask::UnloadingExportWool) {
                break;
            }
        }
        assert_eq!(loader.task, Task::Coastal(CoastalTask::UnloadingExportWool));
        assert_eq!(loader.carrying_wool, Some(1));
        let before = Snapshot {
            settlement: s,
            workers: vec![founder, loader],
            seconds: 125.,
            daylight: Daylight::default(),
            resident_motion: default(),
        };
        let mut loaded = Snapshot::decode(&before.encode().unwrap()).unwrap();
        let deeds = |snap: &Snapshot| snap.settlement.people.get(2).unwrap().deeds.clone();
        assert!(deeds(&loaded).is_empty());
        loaded.workers[1].advance(0.25, &mut loaded.settlement);
        assert!(deeds(&loaded).is_empty());
        assert_eq!(loaded.settlement.flock.wool[1], Carried);
        loaded = Snapshot::decode(&loaded.encode().unwrap()).unwrap();
        for _ in 0..64 {
            loaded.workers[1].advance(1.0 / 64.0, &mut loaded.settlement);
            if loaded.settlement.flock.wool[1] == Aboard {
                break;
            }
        }
        assert_eq!(loaded.settlement.flock.wool[1], Aboard);
        assert_eq!(deeds(&loaded).len(), 1);
        assert_eq!(deeds(&loaded)[0].kind, LoadedWoolBundle);
        assert_eq!(deeds(&loaded)[0].date, loaded.settlement.calendar.date());

        let paused = loaded.encode().unwrap();
        loaded = Snapshot::decode(&paused).unwrap();
        assert_eq!(paused, loaded.encode().unwrap());
        for _ in 0..800 {
            loaded.workers[1].advance(0.25, &mut loaded.settlement);
            if loaded.settlement.voyage.phase == VoyagePhase::Completed {
                break;
            }
        }
        assert_eq!(loaded.settlement.flock.wool, [Exported; 4]);
        assert!(loaded.settlement.people.get(1).unwrap().deeds.is_empty());
        assert_eq!(deeds(&loaded).len(), 3); // Never backfill the first bundle.
        assert!(deeds(&loaded).iter().all(|d| d.kind == LoadedWoolBundle));
        assert_eq!(
            deeds(&Snapshot::decode(&loaded.encode().unwrap()).unwrap()),
            deeds(&loaded)
        );
    }

    #[test]
    fn snapshot_restores_mid_blend_and_accepts_legacy_payload_without_motion() {
        use crate::character_motion::{Clip, MotionMemory};
        let mut game = app();
        game.world_mut().resource_mut::<SimulationClock>().0 = 12.14;
        let mut memory = MotionMemory::default();
        memory.update(1, Clip::Idle, 3.10, 12.);
        memory.update(1, Clip::Walk, -3.10, 12.);
        let expected = memory.update(1, Clip::Walk, -3.10, 12.14);
        game.world_mut().insert_resource(memory);
        let encoded = bytes(&mut game);
        game.world_mut()
            .resource_mut::<MotionMemory>()
            .update(1, Clip::Work, 0., 18.);
        Snapshot::decode(&encoded)
            .unwrap()
            .restore(game.world_mut());
        assert_eq!(
            game.world_mut()
                .resource_mut::<MotionMemory>()
                .update(1, Clip::Walk, -3.10, 12.14),
            expected
        );
        assert_eq!(encoded, bytes(&mut game));

        // Older version-one payloads predate the optional presentation state.
        let mut envelope: SaveFile = serde_json::from_slice(&encoded).unwrap();
        let mut payload: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
        payload.as_object_mut().unwrap().remove("resident_motion");
        envelope.payload = serde_json::to_string(&payload).unwrap();
        envelope.checksum = checksum(envelope.payload.as_bytes());
        let legacy = serde_json::to_vec(&envelope).unwrap();
        let old = Snapshot::decode(&legacy).unwrap();
        assert!(old.resident_motion.valid(old.seconds));
        old.restore(game.world_mut());
        assert!(game.world().resource::<Session>().paused);
        assert!(
            game.world_mut()
                .resource_mut::<MotionMemory>()
                .update(1, Clip::Idle, 0., 12.14)
                .weights[0]
                > 0.99
        );
    }

    #[test]
    fn roundtrip_busy_two_resident_chain_resumes_identically() {
        let mut original = app();
        {
            let mut s = original.world_mut().resource_mut::<Settlement>();
            s.request_helper();
            s.fishery.request_fishing();
            s.fishery.request_salting();
            s.flock.request_shear();
            s.barter.request();
            s.voyage.request();
            s.household.request_supply();
            s.request_harvest(0);
            s.request_harvest(1);
            s.request_harvest(2);
            s.request_build();
            s.farm.request_sow();
            s.farm.request_reserve();
            s.household.hearth.request();
        }
        let mut seen_cargo = false;
        let mut seen_salting = false;
        let mut resumed = app();
        for tick in 0..7500 {
            original
                .world_mut()
                .resource_mut::<Settlement>()
                .farm
                .request_reap();
            original.update();
            let snap = Snapshot::capture(original.world_mut());
            seen_cargo |= snap.workers.iter().any(|w| {
                w.carrying.is_some()
                    || w.carrying_fish.is_some()
                    || w.carrying_wool.is_some()
                    || w.carrying_salt.is_some()
            });
            seen_salting |= snap
                .workers
                .iter()
                .any(|w| w.task == Task::Coastal(crate::fishing::CoastalTask::Salting));
            if tick % 37 == 0 {
                let encoded = snap.encode().unwrap();
                Snapshot::decode(&encoded)
                    .unwrap()
                    .restore(resumed.world_mut());
                assert!(resumed.world().resource::<Session>().paused);
                assert_eq!(encoded, bytes(&mut resumed));
                // Advance both from the exact same saved job, timer and cargo state.
                resumed.world_mut().resource_mut::<Session>().paused = false;
                resumed.update();
                original.update();
                assert_eq!(bytes(&mut original), bytes(&mut resumed));
            }
        }
        assert!(seen_cargo && seen_salting);
        assert_eq!(
            original.world().resource::<Settlement>().voyage.phase,
            crate::shipping::VoyagePhase::Completed
        );
        assert_eq!(
            original
                .world()
                .resource::<Settlement>()
                .household
                .fish_used,
            4
        );
    }
    #[test]
    fn pause_holds_work_and_environment_without_blocking_camera_changes() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<Settlement>()
            .request_helper();
        app.world_mut().resource_mut::<Session>().paused = true;
        let before = bytes(&mut app);
        for _ in 0..50 {
            app.world_mut().resource_mut::<CameraRig>().toggle();
            app.update();
        }
        assert_eq!(before, bytes(&mut app));
        app.world_mut().resource_mut::<Session>().paused = false;
        app.update();
        assert_eq!(
            app.world_mut().query::<&Worker>().iter(app.world()).count(),
            2
        );
        assert_ne!(before, bytes(&mut app));
    }
    #[test]
    fn restoring_roster_both_directions_reuses_primary_and_never_duplicates() {
        let mut app = app();
        let solo = bytes(&mut app);
        let primary = app
            .world_mut()
            .query::<(Entity, &Worker)>()
            .iter(app.world())
            .next()
            .unwrap()
            .0;
        app.world_mut()
            .resource_mut::<Settlement>()
            .request_helper();
        app.update();
        let crew = bytes(&mut app);
        for _ in 0..3 {
            Snapshot::decode(&solo).unwrap().restore(app.world_mut());
            assert_eq!(
                app.world_mut().query::<&Worker>().iter(app.world()).count(),
                1
            );
            assert_eq!(app.world().get::<Worker>(primary).unwrap().id, 1);
            Snapshot::decode(&crew).unwrap().restore(app.world_mut());
            assert_eq!(
                app.world_mut().query::<&Worker>().iter(app.world()).count(),
                2
            );
        }
    }
    #[test]
    fn session_keys_require_focus_and_work_with_released_first_person_mouse() {
        let mut app = app();
        app.init_resource::<ButtonInput<KeyCode>>();
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: false,
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        controls(app.world_mut());
        assert!(!app.world().resource::<Session>().paused);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut().resource_mut::<CameraRig>().toggle();
        app.world_mut().resource_mut::<CameraRig>().captured = false;
        controls(app.world_mut());
        assert!(app.world().resource::<Session>().paused);
    }
    #[test]
    fn restored_roster_removes_helper_body_and_children_then_recreates_once() {
        let mut app = app();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<crate::orders::OrderState>()
            .add_plugins(crate::presentation::PresentationPlugin);
        app.update();
        let solo = bytes(&mut app);
        app.world_mut()
            .resource_mut::<Settlement>()
            .request_helper();
        app.update();
        app.update();
        let crew = bytes(&mut app);
        let helper = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == "Resident 2 coastal worker")
            .unwrap()
            .0;
        let children = app
            .world()
            .get::<Children>(helper)
            .unwrap()
            .iter()
            .collect::<Vec<_>>();
        Snapshot::decode(&solo).unwrap().restore(app.world_mut());
        app.update();
        assert!(app.world().get_entity(helper).is_err());
        for child in children {
            assert!(app.world().get_entity(child).is_err());
        }
        for _ in 0..3 {
            Snapshot::decode(&crew).unwrap().restore(app.world_mut());
            app.update();
            app.update();
            assert_eq!(
                app.world_mut()
                    .query::<&Name>()
                    .iter(app.world())
                    .filter(|n| n.as_str() == "Resident 2 coastal worker")
                    .count(),
                1
            );
        }
    }
    #[test]
    fn atomic_files_preserve_previous_save_on_failure_and_reject_damage() {
        let mut app = app();
        let directory = std::env::temp_dir().join(format!("hafthi-session-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("save.json");
        let snapshot = Snapshot::capture(app.world_mut());
        write_save(&path, &snapshot).unwrap();
        let original = fs::read(&path).unwrap();
        // Saves written before shipping retain the same version and load a default voyage.
        let mut legacy: SaveFile = serde_json::from_slice(&original).unwrap();
        let mut payload: serde_json::Value = serde_json::from_str(&legacy.payload).unwrap();
        payload["settlement"]
            .as_object_mut()
            .unwrap()
            .remove("voyage");
        legacy.payload = serde_json::to_string(&payload).unwrap();
        legacy.checksum = checksum(legacy.payload.as_bytes());
        assert_eq!(
            Snapshot::decode(&serde_json::to_vec(&legacy).unwrap())
                .unwrap()
                .encode()
                .unwrap(),
            original
        );

        fs::write(directory.join("save.json.tmp"), b"occupied").unwrap();
        assert!(write_save(&path, &snapshot).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_file(directory.join("save.json.tmp")).unwrap();
        write_save(&path, &snapshot).unwrap();
        assert_eq!(read_save(&path).unwrap().encode().unwrap(), original);
        let before = bytes(&mut app);
        for broken in [b"{".as_slice(), &original[..original.len() / 2]] {
            assert!(Snapshot::decode(broken).is_err());
        }
        let mut file: SaveFile = serde_json::from_slice(&original).unwrap();
        file.payload.push(' ');
        assert!(Snapshot::decode(&serde_json::to_vec(&file).unwrap()).is_err());
        file.version = 99;
        assert!(Snapshot::decode(&serde_json::to_vec(&file).unwrap()).is_err());
        assert_eq!(before, bytes(&mut app));
        fs::remove_dir_all(directory).unwrap();
    }
}
