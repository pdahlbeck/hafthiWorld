//! One world and simulation, observed through two camera modes.
mod camera;
mod orders;
mod performance;
mod presentation;
mod simulation;
#[cfg(feature = "solari-benchmark")]
mod solari_benchmark;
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
    let renderer = options.renderer;
    let mut app = App::new();
    app.insert_resource(options.quality)
        .insert_resource(options)
        .insert_resource(rig)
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
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.64, 0.75, 0.76)))
        .add_plugins((
            world::WorldPlugin,
            simulation::SimulationPlugin,
            camera::CameraPlugin,
            orders::OrdersPlugin,
            presentation::PresentationPlugin,
            performance::PerformancePlugin,
        ));
    #[cfg(feature = "solari-benchmark")]
    solari_benchmark::configure(&mut app, renderer);
    #[cfg(not(feature = "solari-benchmark"))]
    let _ = renderer;
    app.run()
}
