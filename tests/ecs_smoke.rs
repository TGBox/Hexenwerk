//! Headless Bevy ECS schedule smoke test catching query conflicts and startup/state bugs.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::app::AppExit;
use bevy::asset::AssetPlugin;
use bevy::audio::AudioSource;
use bevy::input::InputPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use hexenwerk::domain::persistence::{campaign_save_path, settings_file_path};
use hexenwerk::game::persistence::SavePathsRes;
use hexenwerk::game::state::{ActiveRoom, AppState, RoomTransitionRequest};
use hexenwerk::game::HexenwerkPlugin;

#[test]
fn headless_app_steps_through_all_states_and_transitions_without_ecs_conflicts() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp_dir = std::env::temp_dir().join(format!("hexenwerk_ecs_smoke_{nanos}"));

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        AssetPlugin::default(),
        InputPlugin,
    ))
    .add_message::<AppExit>()
    .init_asset::<Image>()
    .init_asset::<Mesh>()
    .init_asset::<StandardMaterial>()
    .init_asset::<AudioSource>()
    .init_resource::<GlobalAmbientLight>()
    .add_plugins(HexenwerkPlugin);

    // Redirect persistence away from the user's profile before Startup systems run.
    app.insert_resource(SavePathsRes {
        settings_path: settings_file_path(&temp_dir),
        campaign_path: campaign_save_path(&temp_dir),
    });

    app.update();
    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some("sanctuary_hub")
    );

    for target_state in [
        AppState::Settings,
        AppState::Playing,
        AppState::Paused,
        AppState::Playing,
        AppState::Defeated,
        AppState::Victory,
        AppState::MainMenu,
    ] {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(target_state);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            target_state
        );
    }

    // Verify PreUpdate room transition updates ActiveRoom cleanly in Playing mode.
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    app.world_mut().resource_mut::<RoomTransitionRequest>().0 = Some("wing_catacombs".to_string());
    app.update();

    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some("wing_catacombs")
    );

    let _ = fs::remove_dir_all(temp_dir);
}
