//! Runtime persistence plugin loading and saving settings and campaign state automatically.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use crate::domain::combat::PlayerClass;
use crate::domain::persistence::{
    campaign_save_path, compute_run_essence, default_save_dir, roguelite_stats_path, save_campaign,
    save_roguelite_stats, save_settings, settings_file_path, try_load_campaign,
    try_load_roguelite_stats, try_load_settings, CampaignSave, RogueliteStats, RunHistoryEntry,
    UserSettings, VisualModePreference,
};
use crate::domain::progression::CampaignProgress;
use crate::game::state::{
    AppState, CampaignProgressRes, PlayerCombat, RogueliteStatsRes, RunStateRes, StartupPhase,
    UserSettingsRes, VisualMode,
};

/// Plugin managing startup restoration and change-driven persistence for settings and campaign progress.
pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SavePathsRes>()
            .init_resource::<PersistenceReady>()
            .add_systems(
                Startup,
                load_persisted_state.in_set(StartupPhase::Persistence),
            )
            .add_systems(OnEnter(AppState::Victory), record_roguelite_victory)
            .add_systems(OnEnter(AppState::Defeated), record_roguelite_defeat)
            .add_systems(
                Update,
                (
                    sync_runtime_modes_to_settings,
                    persist_settings_on_change,
                    persist_campaign_on_change,
                    persist_roguelite_stats_on_change,
                )
                    .chain(),
            );
    }
}

/// Platform save file paths resolved once at startup.
#[derive(Resource, Debug, Clone)]
pub struct SavePathsRes {
    /// Path to `settings.ron`.
    pub settings_path: PathBuf,
    /// Path to `campaign_save.ron`.
    pub campaign_path: PathBuf,
    /// Path to `roguelite_stats.ron`.
    pub roguelite_stats_path: PathBuf,
}

impl Default for SavePathsRes {
    fn default() -> Self {
        let dir = default_save_dir();
        Self {
            settings_path: settings_file_path(&dir),
            campaign_path: campaign_save_path(&dir),
            roguelite_stats_path: roguelite_stats_path(&dir),
        }
    }
}

#[derive(Resource, Default)]
struct PersistenceReady(bool);

#[allow(clippy::too_many_arguments)]
fn load_persisted_state(
    paths: Res<SavePathsRes>,
    mut settings_res: ResMut<UserSettingsRes>,
    mut visual_mode: ResMut<VisualMode>,
    mut progress: ResMut<CampaignProgressRes>,
    mut roguelite_stats: ResMut<RogueliteStatsRes>,
    mut player_combat: ResMut<PlayerCombat>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut ready: ResMut<PersistenceReady>,
) {
    let settings = try_load_settings(&paths.settings_path).unwrap_or_else(|err| {
        warn!("Failed to load user settings (using defaults): {err}");
        UserSettings::default()
    });
    let campaign = try_load_campaign(&paths.campaign_path).unwrap_or_else(|err| {
        warn!("Failed to load campaign save (using defaults): {err}");
        CampaignSave::default()
    });
    let stats = try_load_roguelite_stats(&paths.roguelite_stats_path).unwrap_or_else(|err| {
        warn!("Failed to load roguelite stats (using defaults): {err}");
        RogueliteStats::default()
    });

    *visual_mode = VisualMode::from(settings.visual_mode);
    if settings.fullscreen {
        if let Ok(mut window) = windows.single_mut() {
            window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        }
    }
    settings_res.0 = settings;
    roguelite_stats.0 = stats;

    progress.0 = campaign.progress;
    if player_combat.0.class != campaign.selected_class {
        player_combat.0.switch_class(campaign.selected_class);
    }
    ready.0 = true;
}

fn sync_runtime_modes_to_settings(
    ready: Res<PersistenceReady>,
    visual_mode: Res<VisualMode>,
    window_query: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut settings: ResMut<UserSettingsRes>,
) {
    if !ready.0 {
        return;
    }

    if visual_mode.is_changed() {
        let pref = VisualModePreference::from(*visual_mode);
        if settings.0.visual_mode != pref {
            settings.0.visual_mode = pref;
        }
    }

    if let Ok(window) = window_query.single() {
        let is_fullscreen = !matches!(window.mode, WindowMode::Windowed);
        if settings.0.fullscreen != is_fullscreen {
            settings.0.fullscreen = is_fullscreen;
        }
    }
}

fn persist_settings_on_change(
    ready: Res<PersistenceReady>,
    paths: Res<SavePathsRes>,
    settings: Res<UserSettingsRes>,
    mut last_saved: Local<Option<UserSettings>>,
) {
    if !ready.0 {
        return;
    }
    if last_saved.is_none() {
        *last_saved = Some(settings.0.clone());
        return;
    }
    if last_saved.as_ref() == Some(&settings.0) {
        return;
    }

    if let Err(err) = save_settings(&paths.settings_path, &settings.0) {
        warn!("Failed to persist settings: {err}");
    } else {
        *last_saved = Some(settings.0.clone());
    }
}

fn persist_campaign_on_change(
    ready: Res<PersistenceReady>,
    paths: Res<SavePathsRes>,
    progress: Res<CampaignProgressRes>,
    player_combat: Res<PlayerCombat>,
    mut last_saved: Local<Option<(CampaignProgress, PlayerClass)>>,
) {
    if !ready.0 {
        return;
    }
    let snapshot = (progress.0.clone(), player_combat.0.class);
    if last_saved.is_none() {
        *last_saved = Some(snapshot);
        return;
    }
    if last_saved.as_ref() == Some(&snapshot) {
        return;
    }

    let save = CampaignSave {
        selected_class: snapshot.1,
        progress: snapshot.0.clone(),
        ..CampaignSave::default()
    };
    if let Err(err) = save_campaign(&paths.campaign_path, &save) {
        warn!("Failed to persist campaign progress: {err}");
    } else {
        *last_saved = Some(snapshot);
    }
}

fn persist_roguelite_stats_on_change(
    ready: Res<PersistenceReady>,
    paths: Res<SavePathsRes>,
    roguelite_stats: Res<RogueliteStatsRes>,
    mut last_saved: Local<Option<RogueliteStats>>,
) {
    if !ready.0 {
        return;
    }
    if last_saved.is_none() {
        *last_saved = Some(roguelite_stats.0.clone());
        return;
    }
    if last_saved.as_ref() == Some(&roguelite_stats.0) {
        return;
    }

    if let Err(err) = save_roguelite_stats(&paths.roguelite_stats_path, &roguelite_stats.0) {
        warn!("Failed to persist roguelite stats: {err}");
    } else {
        *last_saved = Some(roguelite_stats.0.clone());
    }
}

fn record_roguelite_outcome(
    victory: bool,
    run_state: &mut RunStateRes,
    player_combat: &PlayerCombat,
    roguelite_stats: &mut RogueliteStatsRes,
) {
    if !run_state.0.active {
        return;
    }
    let loop_depth = run_state.0.loop_depth.max(1);
    let chambers_cleared = run_state
        .0
        .total_chambers_cleared(victory)
        .min(u8::MAX as usize) as u8;
    let total_chambers = run_state
        .0
        .total_chambers_across_loops()
        .min(u8::MAX as usize) as u8;
    let duration_secs = run_state.0.elapsed_secs.round().max(1.0) as u32;
    let relic_count = player_combat.0.modifiers.len().min(u8::MAX as usize) as u8;
    let total_essence = compute_run_essence(
        chambers_cleared,
        victory,
        loop_depth,
        run_state.0.ascension_level,
    );
    let delta_essence = total_essence.saturating_sub(run_state.0.awarded_essence);
    if delta_essence > 0 {
        roguelite_stats.0.meta.essence =
            roguelite_stats.0.meta.essence.saturating_add(delta_essence);
        roguelite_stats.0.meta.total_essence_earned = roguelite_stats
            .0
            .meta
            .total_essence_earned
            .saturating_add(delta_essence);
        run_state.0.awarded_essence = total_essence;
    }
    if victory {
        if let Some(new_tier) = roguelite_stats
            .0
            .meta
            .record_ascension_victory(run_state.0.ascension_level)
        {
            run_state.0.unlocked_ascension = Some(new_tier);
        }
    }
    if !run_state.0.outcome_recorded {
        run_state.0.outcome_recorded = true;
        let entry = RunHistoryEntry {
            seed: run_state.0.seed().unwrap_or(0),
            class: player_combat.0.class,
            victory,
            chambers_cleared,
            total_chambers,
            duration_secs,
            relic_count,
            loop_depth: loop_depth.min(u32::from(u8::MAX)) as u8,
            ascension_level: run_state.0.ascension_level,
        };
        roguelite_stats.0.record_run(entry);
    } else {
        roguelite_stats.0.update_endless_progress(
            loop_depth,
            chambers_cleared,
            total_chambers,
            duration_secs,
            relic_count,
            victory,
        );
    }
}

fn record_roguelite_victory(
    mut run_state: ResMut<RunStateRes>,
    player_combat: Res<PlayerCombat>,
    mut roguelite_stats: ResMut<RogueliteStatsRes>,
) {
    record_roguelite_outcome(true, &mut run_state, &player_combat, &mut roguelite_stats);
}

fn record_roguelite_defeat(
    mut run_state: ResMut<RunStateRes>,
    player_combat: Res<PlayerCombat>,
    mut roguelite_stats: ResMut<RogueliteStatsRes>,
) {
    record_roguelite_outcome(false, &mut run_state, &player_combat, &mut roguelite_stats);
}
