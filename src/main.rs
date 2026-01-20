// World Generator - Entry Point

mod types;
mod settings;
mod generation;
mod sampling;
mod rendering;
mod ui;
mod camera;
mod utils;


use bevy::prelude::*;
use bevy_egui::EguiPlugin;

use settings::PlanetSettings;
use rendering::{planet_regeneration_system, update_planet_overlays};
use ui::ui_system;
use camera::{setup, camera_controller_system, inspector_picking_system};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "World Generator".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin)
        .init_resource::<PlanetSettings>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                ui_system,
                planet_regeneration_system,
                update_planet_overlays,
                camera_controller_system,
                inspector_picking_system,
            ),
        )
        .run();
}
