//! Bevy 0.20 game plugins, presentation systems, and user interface.

pub mod combat;
pub mod enemy;
pub mod hud;
pub mod level_loader;
pub mod player;
pub mod state;
pub mod visuals;

use bevy::prelude::*;

use crate::game::combat::CombatPlugin;
use crate::game::enemy::EnemyPlugin;
use crate::game::hud::HudPlugin;
use crate::game::level_loader::LevelPlugin;
use crate::game::player::PlayerPlugin;
use crate::game::state::{
    AppState, BossHudState, CampaignProgressRes, CombatFeedbackState, InteractionHint,
    PlayerCombat, PortalNotice, RoomTransitionRequest, StartupPhase, VisualMode, WeaponBobState,
};
use crate::game::visuals::VisualsPlugin;

/// Root Bevy plugin registering all Hexenwerk systems and resources.
pub struct HexenwerkPlugin;

impl Plugin for HexenwerkPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Startup,
            (
                StartupPhase::Registry,
                StartupPhase::Level,
                StartupPhase::Player,
            )
                .chain(),
        )
        .init_state::<AppState>()
        .init_resource::<VisualMode>()
        .init_resource::<InteractionHint>()
        .init_resource::<PortalNotice>()
        .init_resource::<WeaponBobState>()
        .init_resource::<PlayerCombat>()
        .init_resource::<CombatFeedbackState>()
        .init_resource::<RoomTransitionRequest>()
        .init_resource::<CampaignProgressRes>()
        .init_resource::<BossHudState>()
        .add_plugins((
            VisualsPlugin,
            LevelPlugin,
            PlayerPlugin,
            CombatPlugin,
            EnemyPlugin,
            HudPlugin,
        ));
    }
}
