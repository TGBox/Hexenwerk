//! Runtime persistence plugin loading and saving settings and campaign state automatically.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use crate::domain::combat::PlayerClass;
use crate::domain::persistence::{
    campaign_save_path, default_save_dir, save_campaign, save_settings, settings_file_path,
    try_load_campaign, try_load_settings, CampaignSave, UserSettings, VisualModePreference,
};
use crate::domain::progression::CampaignProgress;
use crate::game::state::{
    CampaignProgressRes, PlayerCombat, StartupPhase, UserSettingsRes, VisualMode,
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
            .add_systems(
                Update,
                (
                    sync_runtime_modes_to_settings,
                    persist_settings_on_change,
                    persist_campaign_on_change,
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
}

impl Default for SavePathsRes {
    fn default() -> Self {
        let dir = default_save_dir();
        Self {
            settings_path: settings_file_path(&dir),
            campaign_path: campaign_save_path(&dir),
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

    *visual_mode = VisualMode::from(settings.visual_mode);
    if settings.fullscreen {
        if let Ok(mut window) = windows.single_mut() {
            window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        }
    }
    settings_res.0 = settings;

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
