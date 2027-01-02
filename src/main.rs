//! One world and simulation, observed through two camera modes.
mod art;
mod art_assets;
mod calendar;
mod camera;
mod character_motion;
mod cinematic;
mod coast;
mod dairy;
mod dairy_visual;
mod expansion;
mod farming;
mod farmstead_detail;
mod fishing;
mod fishing_boat;
mod footpaths;
mod forestry;
mod goat_visual;
mod goose_visual;
mod grazing;
mod hearth;
mod homestead;
mod household;
mod hunting;
mod inspection;
mod landscape;
mod livestock;
mod motion;
mod orders;
mod people;
mod performance;
mod pig_visual;
mod poultry;
mod poultry_visual;
mod presentation;
mod remote_farm;
mod rendering;
mod resident;
mod session;
mod settlers;
mod shipping;
mod shore_cycles;
mod simulation;
mod soundscape;
mod surfaces;
mod terrain_material;
mod trade;
mod water;
mod well_visual;
mod woodland;
mod world;
use bevy::prelude::*;

fn main() -> AppExit {
    let options = match performance::RunOptions::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let benchmark = options.benchmark.is_some();
    let mut rig = camera::CameraRig::default();
    if options
        .benchmark
        .as_ref()
        .is_some_and(|b| b.camera == camera::CameraMode::FirstPerson)
    {
        rig.toggle();
    }
    App::new()
        .insert_resource(options.quality)
        .insert_resource(options)
        .insert_resource(rig)
        .insert_resource(if benchmark {
            simulation::Settlement::default()
        } else {
            use std::hash::{BuildHasher, RandomState};
            let mut s = simulation::Settlement::playable();
            s.expansion
                .set_new_game_skill_seed(RandomState::new().hash_one("migrant specialties"));
            s
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "hafthiWorld — Gotland, c. 900".into(),
                resolution: (1280, 800).into(),
                present_mode: if benchmark {
                    bevy::window::PresentMode::AutoNoVsync
                } else {
                    bevy::window::PresentMode::AutoVsync
                },
                ..default()
            }),
            close_when_requested: false,
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.64, 0.75, 0.76)))
        .add_plugins((
            world::WorldPlugin,
            simulation::SimulationPlugin,
            camera::CameraPlugin,
            orders::OrdersPlugin,
            presentation::PresentationPlugin,
            farming::FarmingPlugin,
            fishing::FishingPlugin,
            livestock::LivestockPlugin,
            household::HouseholdPlugin,
            hearth::HearthPlugin,
            trade::TradePlugin,
            performance::PerformancePlugin,
            session::SessionPlugin,
            shipping::ShippingPlugin,
            inspection::InspectionPlugin,
        ))
        .add_plugins((
            poultry_visual::PoultryVisualPlugin,
            settlers::SettlerPlugin,
            well_visual::WellVisualPlugin,
            dairy_visual::DairyVisualPlugin,
            pig_visual::PigVisualPlugin,
            goat_visual::GoatVisualPlugin,
            goose_visual::GooseVisualPlugin,
            homestead::HomesteadPlugin,
            resident::ResidentPlugin,
            rendering::CoastalRendererPlugin,
            water::WaterPlugin,
            cinematic::CinematicPlugin,
            surfaces::SurfacePlugin,
            soundscape::SoundscapePlugin,
            terrain_material::GroundPlugin,
        ))
        .run()
}
