//! Two views of one running world. Camera transitions never touch simulation state.
use crate::{remote_farm::Site, world};
use bevy::{
    camera::{Exposure, Hdr},
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

pub struct CameraPlugin;
impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraRig>()
            .add_systems(Startup, setup)
            .add_systems(Update, controls.in_set(CameraInput));
    }
}
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraInput;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    Strategy,
    FirstPerson,
}
#[derive(Clone, Debug, PartialEq)]
struct StrategyView {
    yaw: f32,
    pitch: f32,
    distance: f32,
    focus: Vec3,
}
#[derive(Resource)]
pub struct CameraRig {
    pub mode: CameraMode,
    pub captured: bool,
    pub(crate) was_captured: bool,
    strategy: StrategyView,
    remote_return: Option<(StrategyView, Site)>,
    remote_walk_return: Option<((Vec2, f32, f32), Site)>,
    position: Vec2,
    yaw: f32,
    pitch: f32,
}
impl Default for CameraRig {
    fn default() -> Self {
        Self {
            mode: CameraMode::Strategy,
            captured: false,
            was_captured: false,
            strategy: StrategyView {
                yaw: -1.0,
                pitch: 0.50,
                distance: 32.0,
                focus: Vec3::new(0., 0., 1.5),
            },
            remote_return: None,
            remote_walk_return: None,
            position: Vec2::new(-2.5, 6.5),
            yaw: 0.0,
            pitch: -0.25,
        }
    }
}
impl CameraRig {
    pub fn toggle(&mut self) {
        self.mode = match self.mode {
            CameraMode::Strategy => CameraMode::FirstPerson,
            CameraMode::FirstPerson => CameraMode::Strategy,
        };
        self.captured = self.mode == CameraMode::FirstPerson;
    }
    /// Camera-only shortcut. Neither the walking position nor any resident moves.
    fn toggle_remote_view(&mut self, site: Site) {
        if let Some((previous, active)) = self.remote_return.take() {
            if active == site {
                self.strategy = previous;
                return;
            }
            self.remote_return = Some((previous, site));
        } else {
            self.remote_return = Some((self.strategy.clone(), site));
        }
        let p = site.center();
        self.strategy = StrategyView {
            yaw: 0.30,
            pitch: if site.is_lind() { 0.68 } else { 0.74 },
            distance: if site.is_lind() { 32. } else { 24. },
            focus: Vec3::new(p.x, crate::landscape::height(p), p.y),
        };
    }
    /// Optional observer viewpoint, not a journey by a simulated resident.
    fn toggle_remote_walk_view(&mut self, site: Site) {
        if let Some(((position, yaw, pitch), active)) = self.remote_walk_return.take() {
            if active == site {
                self.position = position;
                self.yaw = yaw;
                self.pitch = pitch;
                return;
            }
            self.remote_walk_return = Some(((position, yaw, pitch), site));
        } else {
            self.remote_walk_return = Some(((self.position, self.yaw, self.pitch), site));
        }
        self.position = site.viewpoint();
        self.yaw = 0.;
        self.pitch = 0.;
    }
    /// Ground-level acoustic observer. Orbiting/zooming never moves residents
    /// or sends the listener far offshore with the elevated strategy camera.
    pub(crate) fn sound_listener(&self) -> (Vec2, Quat, f32) {
        match self.mode {
            CameraMode::Strategy => {
                let s = &self.strategy;
                let gain = (1.03 - s.distance / 160.).clamp(0.48, 1.);
                (s.focus.xz(), Quat::from_rotation_y(s.yaw), gain)
            }
            CameraMode::FirstPerson => (self.position, Quat::from_rotation_y(self.yaw), 1.),
        }
    }
    fn transform(&self) -> Transform {
        match self.mode {
            CameraMode::Strategy => {
                let s = &self.strategy;
                let offset = Vec3::new(
                    s.pitch.cos() * s.yaw.sin(),
                    s.pitch.sin(),
                    s.pitch.cos() * s.yaw.cos(),
                ) * s.distance;
                Transform::from_translation(s.focus + offset).looking_at(s.focus, Vec3::Y)
            }
            CameraMode::FirstPerson => Transform::from_xyz(
                self.position.x,
                crate::landscape::height(self.position) + 1.65,
                self.position.y,
            )
            .with_rotation(Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)),
        }
    }
}
#[derive(Component)]
struct WorldCamera;
fn setup(
    mut commands: Commands,
    rig: Res<CameraRig>,
    quality: Option<Res<crate::performance::VisualQuality>>,
) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        rig.transform(),
        WorldCamera,
        DistanceFog {
            color: Color::srgb(0.64, 0.75, 0.76),
            falloff: FogFalloff::Linear {
                start: 38.0,
                end: 135.0,
            },
            ..default()
        },
    ));
    if quality.is_some_and(|q| *q == crate::performance::VisualQuality::High) {
        camera.remove::<DistanceFog>();
        camera.insert((
            Hdr,
            Exposure { ev100: 13.0 },
            bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
            bevy::pbr::AtmosphereSettings::default(),
            bevy::light::AtmosphereEnvironmentMapLight::default(),
            Msaa::Off,
            bevy::light::ShadowFilteringMethod::Temporal,
            bevy::pbr::ScreenSpaceAmbientOcclusion {
                radius: 0.6,
                constant_object_thickness: 0.10,
                quality_level: bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Medium,
            },
            bevy::anti_alias::taa::TemporalAntiAliasing::default(),
            bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening {
                sharpening_strength: 0.45,
                ..default()
            },
        ));
    }
}
fn axis(keys: &ButtonInput<KeyCode>, positive: KeyCode, negative: KeyCode) -> f32 {
    f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative))
}
/// Keep precise selection in the farmyard and automatically cover more
/// ground in the empty inland corridor. This is purely observer movement.
fn pan_speed(focus: Vec2, boosted: bool) -> f32 {
    // All ten coastal farmsteads fit inside this near-village strip.
    let away_from_village = crate::landscape::smooth(18., 58., -focus.y);
    // Slow down again on approach to the independent farmhouse so it
    // remains easy to inspect the people and objects instead of overshooting.
    let nearest = Site::ALL
        .into_iter()
        .map(|site| focus.distance(site.center()))
        .fold(f32::INFINITY, f32::min);
    let away_from_farms = crate::landscape::smooth(12., 36., nearest);
    let travel = away_from_village * away_from_farms;
    if boosted {
        25. + 55. * travel
    } else {
        5. + 35. * travel
    }
}
#[derive(bevy::ecs::system::SystemParam)]
struct CameraControls<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
    time: Res<'w, Time>,
}
fn controls(
    input: CameraControls,
    mut rig: ResMut<CameraRig>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut camera: Query<&mut Transform, With<WorldCamera>>,
    session: Option<Res<crate::session::Session>>,
    settlement: Option<Res<crate::simulation::Settlement>>,
    inspection: Option<Res<crate::inspection::Inspection>>,
    ui_buttons: Query<&bevy::picking::hover::Hovered, With<bevy::ui_widgets::Button>>,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else {
        return;
    };
    rig.was_captured = rig.captured;
    if !window.focused {
        rig.captured = false;
    }
    let modal = session.as_ref().is_some_and(|s| s.blocks_input());
    if modal {
        rig.captured = false;
    }
    if window.focused && !modal {
        if input.keys.just_pressed(KeyCode::Tab) {
            rig.toggle();
        }
        if input.keys.just_pressed(KeyCode::Escape) {
            if rig.captured {
                rig.captured = false;
            } else if rig.mode == CameraMode::FirstPerson {
                rig.toggle();
            }
        } else if rig.mode == CameraMode::FirstPerson
            && input.buttons.just_pressed(MouseButton::Left)
            && !ui_buttons.iter().any(|h| h.get())
            // The picking Hovered state can be a frame behind a fast move
            // and click. Don't grab the pointer away from a live menu.
            && !(!rig.captured
                && window.cursor_position().is_some_and(|p| {
                    inspection.as_ref().is_some_and(|state| state.over_panel(p, window))
                }))
        {
            rig.captured = true;
        }
        let remote_key = if input.keys.just_pressed(KeyCode::F10) {
            Some(Site::Lind)
        } else if input.keys.just_pressed(KeyCode::F11) {
            Some(Site::Alva)
        } else {
            None
        };
        if rig.mode == CameraMode::FirstPerson
            && let Some(site) = remote_key
        {
            rig.toggle_remote_walk_view(site);
        }
        let dt = input.time.delta_secs().min(0.1);
        match rig.mode {
            CameraMode::Strategy => {
                if let Some(site) = remote_key {
                    rig.toggle_remote_view(site);
                }
                let s = &mut rig.strategy;
                s.yaw += axis(&input.keys, KeyCode::KeyD, KeyCode::KeyA) * dt;
                s.pitch += axis(&input.keys, KeyCode::KeyW, KeyCode::KeyS) * dt * 0.7;
                if input.buttons.pressed(MouseButton::Right) {
                    s.yaw -= input.motion.delta.x * 0.003;
                    s.pitch += input.motion.delta.y * 0.003;
                }
                s.distance += axis(&input.keys, KeyCode::KeyE, KeyCode::KeyQ) * dt * 12.0
                    - input.scroll.delta.y * 2.0;
                let boosted = input.keys.pressed(KeyCode::ShiftLeft)
                    || input.keys.pressed(KeyCode::ShiftRight);
                let pan = pan_speed(s.focus.xz(), boosted);
                // Pan uses elapsed view time (up to 250ms), not fixed
                // simulation time or the more tightly capped orbit delta.
                let pan_dt = input.time.delta_secs().min(0.25);
                let delta = Vec2::new(
                    axis(&input.keys, KeyCode::ArrowRight, KeyCode::ArrowLeft),
                    -axis(&input.keys, KeyCode::ArrowUp, KeyCode::ArrowDown),
                )
                .normalize_or_zero()
                    * pan_dt
                    * pan;
                s.focus.x += delta.x;
                s.focus.z += delta.y;
                s.focus.x = s.focus.x.clamp(-45.0, 45.0);
                s.focus.z = s.focus.z.clamp(crate::landscape::INLAND_MIN + 15., 14.0);
                if delta != Vec2::ZERO {
                    let p = s.focus.xz();
                    s.focus.y =
                        crate::landscape::height(p) * crate::landscape::smooth(65., 80., -p.y);
                }
                s.pitch = s.pitch.clamp(0.15, 1.3);
                s.distance = s.distance.clamp(6.0, 90.0);
            }
            CameraMode::FirstPerson if rig.captured => {
                rig.yaw -= input.motion.delta.x * 0.003;
                rig.pitch = (rig.pitch - input.motion.delta.y * 0.003).clamp(-1.3, 1.3);
                let forward = Vec2::new(-rig.yaw.sin(), -rig.yaw.cos());
                let right = Vec2::new(rig.yaw.cos(), -rig.yaw.sin());
                let movement = (forward * axis(&input.keys, KeyCode::KeyW, KeyCode::KeyS)
                    + right * axis(&input.keys, KeyCode::KeyD, KeyCode::KeyA))
                .normalize_or_zero();
                let speed = if input.keys.pressed(KeyCode::ShiftLeft) {
                    5.0
                } else {
                    3.0
                };
                rig.position = world::slide_with(
                    rig.position,
                    movement * dt * speed,
                    settlement.as_deref().map(|s| &s.forestry.woodland),
                    settlement.as_deref().map(|s| &s.expansion),
                );
            }
            _ => {}
        }
    }
    cursor.visible = !rig.captured;
    cursor.grab_mode = if rig.captured {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    if let Ok(mut transform) = camera.single_mut() {
        *transform = rig.transform();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pan_accelerates_inland_but_slows_at_both_yards() {
        let home = Vec2::new(0., 1.5);
        let far = crate::remote_farm::CENTER;
        assert_eq!(pan_speed(home, false), 5.);
        assert_eq!(pan_speed(home, true), 25.);
        assert_eq!(pan_speed(Vec2::new(0., -100.), false), 40.);
        assert_eq!(pan_speed(Vec2::new(0., -100.), true), 80.);
        assert_eq!(pan_speed(far, false), 5.);
        assert_eq!(pan_speed(far, true), 25.);
        let mid = pan_speed(Vec2::new(0., -37.), false);
        assert!(mid > 5. && mid < 40.);
        assert!(
            pan_speed(far + Vec2::Y * 23., false) > 5.
                && pan_speed(far + Vec2::Y * 23., false) < 40.
        );
    }
    #[test]
    fn held_arrow_reaches_lind_much_faster_without_advancing_the_world() {
        use std::time::Duration;
        let mut app = App::new();
        app.init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .insert_resource(Time::<()>::default())
            .insert_resource(crate::simulation::Settlement::playable())
            .insert_resource(crate::simulation::SimulationClock(0.))
            .add_message::<AppExit>()
            .add_systems(Update, controls);
        app.world_mut().spawn((
            Window {
                focused: true,
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));
        let before =
            serde_json::to_value(app.world().resource::<crate::simulation::Settlement>()).unwrap();
        let walking = app.world().resource::<CameraRig>().position;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        let mut elapsed = 0.;
        let mut first_second = None;
        for i in 0..400 {
            app.world_mut()
                .resource_mut::<Time<()>>()
                .advance_by(Duration::from_millis(50));
            app.update();
            elapsed += 0.05;
            let position = app.world().resource::<CameraRig>().strategy.focus.z;
            if i == 19 {
                first_second = Some(position);
            }
            if position <= crate::remote_farm::APPROACH.y {
                break;
            }
        }
        assert!((first_second.unwrap() + 3.5).abs() < 0.01);
        // Old constant 5 m/s took 43.3s for the same camera distance.
        assert!(elapsed < 15., "actual arrow travel took {elapsed}s");
        let p = app.world().resource::<CameraRig>().strategy.focus;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ArrowUp);
        app.update();
        assert_eq!(app.world().resource::<CameraRig>().strategy.focus, p);
        assert_eq!(app.world().resource::<CameraRig>().position, walking);
        assert_eq!(
            serde_json::to_value(app.world().resource::<crate::simulation::Settlement>()).unwrap(),
            before
        );
        assert_eq!(
            app.world()
                .resource::<crate::simulation::SimulationClock>()
                .0,
            0.
        );
        println!("Held arrow reached Lind approach in {elapsed:.2}s (old 43.3s)");
    }
    #[test]
    fn distant_view_returns_exactly_and_keeps_walking_position() {
        let mut rig = CameraRig::default();
        let initial = rig.strategy.clone();
        let walking = rig.position;
        rig.toggle_remote_view(Site::Lind);
        assert_eq!(rig.strategy.focus.xz(), crate::remote_farm::CENTER);
        assert!(rig.strategy.distance < 38.);
        let remote = rig.transform();
        rig.toggle();
        assert_eq!(rig.position, walking);
        let previous = rig.transform();
        rig.toggle_remote_walk_view(Site::Lind);
        assert_eq!(rig.position, crate::remote_farm::VIEWPOINT);
        assert!(world::walkable(rig.position));
        rig.toggle_remote_walk_view(Site::Lind);
        assert_eq!(rig.transform(), previous);
        rig.toggle();
        assert_eq!(rig.transform(), remote);
        rig.toggle_remote_view(Site::Lind);
        assert_eq!(rig.strategy, initial);
        assert_eq!(rig.position, walking);
    }
    #[test]
    fn both_distant_shortcuts_return_exactly_and_pan_slows_near_alva() {
        let mut rig = CameraRig::default();
        let initial = rig.strategy.clone();
        let walking = rig.transform();
        rig.toggle_remote_view(Site::Lind);
        rig.toggle_remote_view(Site::Alva);
        assert_eq!(rig.strategy.focus.xz(), Site::Alva.center());
        assert_eq!(pan_speed(Site::Alva.center(), false), 5.);
        assert_eq!(pan_speed(Site::Alva.center(), true), 25.);
        rig.toggle_remote_view(Site::Alva);
        assert_eq!(rig.strategy, initial);
        assert_eq!(rig.transform(), walking);
        rig.toggle();
        let old = rig.transform();
        rig.toggle_remote_walk_view(Site::Alva);
        assert_eq!(rig.position, Site::Alva.viewpoint());
        assert!(world::walkable(rig.position));
        rig.toggle_remote_walk_view(Site::Lind);
        assert_eq!(rig.position, Site::Lind.viewpoint());
        rig.toggle_remote_walk_view(Site::Lind);
        assert_eq!(rig.transform(), old);
    }
    #[test]
    fn round_trip_preserves_strategy_and_ground_positions() {
        let mut rig = CameraRig::default();
        rig.strategy.focus = Vec3::new(-3.0, 0.0, 2.0);
        rig.strategy.yaw = 1.2;
        let strategy = rig.strategy.clone();
        let transform = rig.transform();
        assert!(world::walkable(rig.position));
        rig.toggle();
        assert!(rig.captured);
        rig.position = Vec2::new(-4.0, 2.0);
        rig.toggle();
        assert!(!rig.captured);
        assert_eq!(rig.strategy, strategy);
        assert_eq!(rig.transform(), transform);
        rig.toggle();
        assert_eq!(rig.position, Vec2::new(-4.0, 2.0));
    }
    #[test]
    fn focus_loss_releases_cursor_and_escape_does_not_quit_captured_view() {
        let mut app = App::new();
        app.init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .insert_resource(Time::<()>::default())
            .add_message::<AppExit>()
            .add_systems(Update, controls);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                CursorOptions::default(),
                PrimaryWindow,
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().get::<CursorOptions>(window).unwrap().grab_mode,
            CursorGrabMode::Locked
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        assert!(!app.world().resource::<CameraRig>().captured);
        assert!(app.world().get::<CursorOptions>(window).unwrap().visible);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert_eq!(
            app.world().resource::<CameraRig>().mode,
            CameraMode::FirstPerson
        );
        assert!(!app.world().resource::<CameraRig>().captured);
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
    }
}
