//! Headless Bevy ECS schedule smoke tests catching query conflicts and startup/state bugs.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::app::AppExit;
use bevy::asset::AssetPlugin;
use bevy::audio::AudioSource;
use bevy::input::InputPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use hexenwerk::domain::combat::PlayerClass;
use hexenwerk::domain::persistence::{
    campaign_save_path, roguelite_stats_path, settings_file_path, try_load_roguelite_stats,
};
use hexenwerk::domain::roguelite::{ClaimedReward, RunState};
use hexenwerk::game::persistence::SavePathsRes;
use hexenwerk::game::state::{
    ActiveRoom, AppState, PlayerCombat, RogueliteStatsRes, RoomTransitionRequest, RunStateRes,
};
use hexenwerk::game::HexenwerkPlugin;

fn build_headless_app(save_dir: &Path) -> App {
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

    app.insert_resource(SavePathsRes {
        settings_path: settings_file_path(save_dir),
        campaign_path: campaign_save_path(save_dir),
        roguelite_stats_path: roguelite_stats_path(save_dir),
    });

    app
}

fn unique_smoke_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("hexenwerk_ecs_smoke_{tag}_{nanos}"))
}

#[test]
fn headless_app_steps_through_all_states_and_transitions_without_ecs_conflicts() {
    let temp_dir = unique_smoke_dir("states");
    let mut app = build_headless_app(&temp_dir);

    app.update();
    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some("sanctuary_hub")
    );

    for target_state in [
        AppState::Settings,
        AppState::RunHistory,
        AppState::Playing,
        AppState::Paused,
        AppState::RunReward,
        AppState::RunRoute,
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

#[test]
fn roguelite_run_starts_transitions_and_applies_reward_modifier() {
    let temp_dir = unique_smoke_dir("roguelite");
    let mut app = build_headless_app(&temp_dir);
    app.update();

    let mut run = RunState::start_new_run_for_class(4242, PlayerClass::RuneWitch);
    run.roll_reward_choices();
    let Some(ClaimedReward {
        relic,
        next_room: None,
        ..
    }) = run.claim_reward(0)
    else {
        panic!("roguelite reward claim should produce a relic and pending branch choices");
    };
    let Some(next_room) = run.select_next_route(0) else {
        panic!("selecting branch 0 should yield the next room id");
    };

    app.world_mut().resource_mut::<RunStateRes>().0 = run;
    app.world_mut()
        .resource_mut::<PlayerCombat>()
        .0
        .modifiers
        .add(relic.modifier);
    app.world_mut().resource_mut::<RoomTransitionRequest>().0 = Some(next_room.clone());
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);

    app.update();
    app.update();

    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some(next_room.as_str())
    );
    assert_eq!(app.world().resource::<PlayerCombat>().0.modifiers.len(), 1);

    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Victory);
    app.update();
    app.update();

    let stats_res = &app.world().resource::<RogueliteStatsRes>().0;
    assert_eq!(stats_res.total_runs, 1);
    assert_eq!(stats_res.victories, 1);
    let stats_path = roguelite_stats_path(&temp_dir);
    let persisted =
        try_load_roguelite_stats(&stats_path).expect("roguelite_stats.ron should persist on disk");
    assert_eq!(persisted.victories, 1);

    let _ = fs::remove_dir_all(temp_dir);
}
