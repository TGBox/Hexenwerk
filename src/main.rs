//! Application entry point for Hexenwerk.

use anyhow::Result;
use bevy::prelude::*;
use bevy::window::WindowResolution;

use hexenwerk::game::HexenwerkPlugin;

fn main() -> Result<()> {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Hexenwerk".to_string(),
            resolution: WindowResolution::new(1280, 720),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(HexenwerkPlugin)
    .run();

    Ok(())
}
