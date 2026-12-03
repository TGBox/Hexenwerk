//! Bevy 0.20 game plugins, presentation systems, and user interface.

pub mod audio;
pub mod combat;
pub mod enemy;
pub mod enemy_fx;
pub mod hud;
pub mod level_loader;
pub mod persistence;
pub mod player;
pub mod state;
pub mod visuals;

use bevy::prelude::*;

use crate::game::audio::AudioPlugin;
use crate::game::combat::CombatPlugin;
use crate::game::enemy::EnemyPlugin;
use crate::game::enemy_fx::EnemyFxPlugin;
use crate::game::hud::HudPlugin;
use crate::game::level_loader::LevelPlugin;
use crate::game::persistence::PersistencePlugin;
use crate::game::player::PlayerPlugin;
use crate::game::state::{
    AppState, AutomapVisible, BossHudState, CampaignProgressRes, CombatFeedbackState,
    InteractionHint, PlayerCombat, PortalNotice, RogueliteStatsRes, RoomTransitionRequest,
    RunStateRes, SelectedRunSeed, SettingsReturnTarget, StartupPhase, UserSettingsRes, VisualMode,
    WeaponBobState,
};
use crate::game::visuals::VisualsPlugin;

/// Root Bevy plugin registering all Hexenwerk systems and resources.
pub struct HexenwerkPlugin;

impl Plugin for HexenwerkPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Startup,
            (
                StartupPhase::Persistence,
                StartupPhase::Registry,
                StartupPhase::Level,
                StartupPhase::Player,
            )
                .chain(),
        )
        .init_state::<AppState>()
        .init_resource::<VisualMode>()
        .init_resource::<UserSettingsRes>()
        .init_resource::<SettingsReturnTarget>()
        .init_resource::<InteractionHint>()
        .init_resource::<PortalNotice>()
        .init_resource::<WeaponBobState>()
        .init_resource::<PlayerCombat>()
        .init_resource::<CombatFeedbackState>()
        .init_resource::<RoomTransitionRequest>()
        .init_resource::<CampaignProgressRes>()
        .init_resource::<BossHudState>()
        .init_resource::<AutomapVisible>()
        .init_resource::<RunStateRes>()
        .init_resource::<RogueliteStatsRes>()
        .init_resource::<SelectedRunSeed>()
        .add_plugins((
            PersistencePlugin,
            AudioPlugin,
            VisualsPlugin,
            LevelPlugin,
            PlayerPlugin,
            CombatPlugin,
            EnemyPlugin,
            EnemyFxPlugin,
            HudPlugin,
        ));
    }
}
