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

use hexenwerk::domain::combat::{PlayerClass, PlayerCombatState};
use hexenwerk::domain::persistence::{
    campaign_save_path, roguelite_stats_path, settings_file_path, try_load_roguelite_stats,
    MetaUpgradeId,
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

#[test]
fn endless_loop_and_shadow_hunter_run_smoothly_in_headless_ecs() {
    let temp_dir = unique_smoke_dir("endless_shadow");
    let mut app = build_headless_app(&temp_dir);
    app.update();

    let run = RunState::start_new_run_for_class(7777, PlayerClass::ShadowHunter);
    let first_room = run
        .current_spec()
        .expect("loop 1 should have an initial chamber")
        .room_id
        .clone();
    app.world_mut().resource_mut::<RunStateRes>().0 = run;
    app.world_mut().resource_mut::<PlayerCombat>().0 =
        PlayerCombatState::new(PlayerClass::ShadowHunter);
    app.world_mut().resource_mut::<RoomTransitionRequest>().0 = Some(first_room);
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    app.update();

    // Loop 1 Victory
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Victory);
    app.update();
    app.update();

    {
        let stats_res = &app.world().resource::<RogueliteStatsRes>().0;
        assert_eq!(stats_res.total_runs, 1);
        assert_eq!(stats_res.victories, 1);
        assert_eq!(stats_res.deepest_loop, 1);
    }

    // Descend into Loop 2
    let loop2_room = app
        .world_mut()
        .resource_mut::<RunStateRes>()
        .0
        .descend_to_next_loop()
        .expect("descend_to_next_loop should return Loop 2 starting room");
    assert_eq!(app.world().resource::<RunStateRes>().0.loop_depth, 2);

    app.world_mut().resource_mut::<RoomTransitionRequest>().0 = Some(loop2_room.clone());
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    app.update();

    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some(loop2_room.as_str())
    );

    // Loop 2 Victory updates deepest_loop without double-counting victories
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Victory);
    app.update();
    app.update();

    let stats_res = &app.world().resource::<RogueliteStatsRes>().0;
    assert_eq!(stats_res.total_runs, 1);
    assert_eq!(stats_res.victories, 1);
    assert_eq!(stats_res.deepest_loop, 2);

    let stats_path = roguelite_stats_path(&temp_dir);
    let persisted =
        try_load_roguelite_stats(&stats_path).expect("roguelite_stats.ron should persist on disk");
    assert_eq!(persisted.total_runs, 1);
    assert_eq!(persisted.victories, 1);
    assert_eq!(persisted.deepest_loop, 2);

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn meta_altar_upgrades_ascension_and_stitched_floor_work_in_headless_ecs() {
    let temp_dir = unique_smoke_dir("meta_stitched");
    let mut app = build_headless_app(&temp_dir);
    app.update();

    {
        let mut stats = app.world_mut().resource_mut::<RogueliteStatsRes>();
        stats.0.meta.essence = 100;
    }
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::MetaAltar);
    app.update();
    app.update();

    let purchase = app
        .world_mut()
        .resource_mut::<RogueliteStatsRes>()
        .0
        .meta
        .purchase(MetaUpgradeId::VitalitySeal);
    assert_eq!(purchase, Ok((1, 40)));
    app.update();

    let run = RunState::start_new_run_with_ascension(5150, PlayerClass::IronPriest, 0);
    let first_room = run
        .current_spec()
        .expect("run should have opening room")
        .room_id
        .clone();
    let meta_snapshot = app.world().resource::<RogueliteStatsRes>().0.meta.clone();
    let mut combat = PlayerCombatState::new(PlayerClass::IronPriest);
    combat.apply_meta_progression(&meta_snapshot);

    app.world_mut().resource_mut::<RunStateRes>().0 = run;
    app.world_mut().resource_mut::<PlayerCombat>().0 = combat;
    app.world_mut().resource_mut::<RoomTransitionRequest>().0 = Some(first_room);
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    app.update();

    assert_eq!(app.world().resource::<PlayerCombat>().0.max_health, 130);
    let seg_count = app
        .world()
        .get_resource::<ActiveRoom>()
        .map_or(0, |r| r.floor_segments.len());
    assert_eq!(
        seg_count, 2,
        "Stage 0 stitched Roguelite floor should expose 2 segments"
    );

    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Victory);
    app.update();
    app.update();

    let stats_res = &app.world().resource::<RogueliteStatsRes>().0;
    assert_eq!(stats_res.meta.max_unlocked_ascension, 1);
    assert!(stats_res.meta.essence > 60);

    let persisted = try_load_roguelite_stats(&roguelite_stats_path(&temp_dir))
        .expect("roguelite_stats.ron should persist meta progression");
    assert_eq!(persisted.meta.vitality_rank, 1);
    assert_eq!(persisted.meta.max_unlocked_ascension, 1);

    // Verify new Roster 3.0 arena loads cleanly via RoomTransitionRequest in headless ECS
    app.world_mut().resource_mut::<RoomTransitionRequest>().0 =
        Some("chamber_bone_ossuary".to_string());
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some("chamber_bone_ossuary")
    );

    // Verify R7 BloodAlchemist class, dash, new artifacts, and AutomapVisible in headless ECS
    {
        let mut pc = app.world_mut().resource_mut::<PlayerCombat>();
        pc.0 = PlayerCombatState::new(PlayerClass::BloodAlchemist);
        assert!(pc.0.try_dash());
        assert!(pc
            .0
            .use_artifact(hexenwerk::domain::combat::ArtifactKind::ChronoHourglass)
            .is_ok());
        assert!(pc
            .0
            .use_artifact(hexenwerk::domain::combat::ArtifactKind::PhaseRelic)
            .is_ok());
    }
    app.world_mut()
        .resource_mut::<hexenwerk::game::state::AutomapVisible>()
        .0 = false;
    app.update();

    let _ = fs::remove_dir_all(temp_dir);
}

#[test]
fn roguelite_stage_does_not_clear_before_room_transition_completes() {
    let temp_dir = unique_smoke_dir("roguelite_clear_guard");
    let mut app = build_headless_app(&temp_dir);
    app.update();

    let first_room = {
        let run = RunState::start_new_run_for_class(1337, PlayerClass::IronPriest);
        let room_id = run
            .current_spec()
            .expect("first roguelite stage spec")
            .room_id
            .clone();
        app.world_mut().resource_mut::<RunStateRes>().0 = run;
        room_id
    };

    // Entering Playing while sanctuary_hub is still loaded (either with or without a pending
    // RoomTransitionRequest) must not mark the new stage as cleared.
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some("sanctuary_hub")
    );
    assert!(!app.world().resource::<RunStateRes>().0.stage_cleared);

    // Once the transition loads the actual roguelite room with live enemies, it must stay active.
    app.world_mut().resource_mut::<RoomTransitionRequest>().0 = Some(first_room.clone());
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get_resource::<ActiveRoom>()
            .map(|r| r.definition.id.as_str()),
        Some(first_room.as_str())
    );
    assert!(!app.world().resource::<RunStateRes>().0.stage_cleared);

    let _ = fs::remove_dir_all(temp_dir);
}
