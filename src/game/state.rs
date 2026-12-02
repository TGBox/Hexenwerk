//! Core application states, shared resources, and entity markers.

use bevy::prelude::*;

use crate::domain::collision::CollisionWorld;
use crate::domain::combat::{PlayerClass, PlayerCombatState};
use crate::domain::level::{FloorSegmentInfo, RoomDefinition};
use crate::domain::persistence::{RogueliteStats, UserSettings, VisualModePreference};
use crate::domain::progression::CampaignProgress;
use crate::domain::roguelite::RunState;

/// Startup system ordering sets so persistence, registry, room loading, and player spawning run sequentially.
#[derive(SystemSet, Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum StartupPhase {
    /// Loads saved user settings and campaign progress before initializing assets or levels.
    Persistence,
    /// Initializes procedural/override textures, meshes, and materials.
    Registry,
    /// Loads the RON room definition and spawns world geometry/props.
    Level,
    /// Spawns the player, camera, and 3D weapon viewmodel at the room spawn.
    Player,
}

/// Top-level application state controlling menus, gameplay, and cursor locking.
#[derive(States, Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum AppState {
    #[default]
    MainMenu,
    Settings,
    Playing,
    Paused,
    RunReward,
    RunRoute,
    RunHistory,
    MetaAltar,
    Defeated,
    Victory,
}

/// Live-toggleable rendering presentation mode sharing one gameplay simulation.
#[derive(Resource, Debug, Clone, Copy, Eq, PartialEq, Default)]
pub enum VisualMode {
    #[default]
    RetroSprites,
    LowPoly3d,
}

impl VisualMode {
    /// Flips between 2.5D sprites and low-poly 3D meshes.
    pub fn toggle(&mut self) {
        *self = match self {
            Self::RetroSprites => Self::LowPoly3d,
            Self::LowPoly3d => Self::RetroSprites,
        };
    }

    /// Returns the localized German label for UI menus and HUD badges.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::RetroSprites => "2.5D-Sprites",
            Self::LowPoly3d => "Low-Poly-3D",
        }
    }
}

impl From<VisualModePreference> for VisualMode {
    fn from(value: VisualModePreference) -> Self {
        match value {
            VisualModePreference::RetroSprites => Self::RetroSprites,
            VisualModePreference::LowPoly3d => Self::LowPoly3d,
        }
    }
}

impl From<VisualMode> for VisualModePreference {
    fn from(value: VisualMode) -> Self {
        match value {
            VisualMode::RetroSprites => Self::RetroSprites,
            VisualMode::LowPoly3d => Self::LowPoly3d,
        }
    }
}

/// Loaded room definition, floor segment layout, and active collision geometry for the current space.
#[derive(Resource, Debug, Clone)]
pub struct ActiveRoom {
    /// Parsed and validated RON room data (single or stitched multi-hall floor).
    pub definition: RoomDefinition,
    /// Deterministic collision world constructed from blocking solids.
    pub collision: CollisionWorld,
    /// Ordered segment metadata for multi-hall stitched Roguelite floors.
    pub floor_segments: Vec<FloorSegmentInfo>,
}

/// Pending runtime room transition target identifier (e.g., `"wing_catacombs"`).
#[derive(Resource, Debug, Default, Clone)]
pub struct RoomTransitionRequest(pub Option<String>);

/// Localized German interaction prompt displayed at the bottom center of the HUD.
#[derive(Resource, Debug, Default, Clone)]
pub struct InteractionHint(pub Option<String>);

/// Transient feedback banner shown briefly after interacting with locked or stubbed portals.
#[derive(Resource, Debug, Default, Clone)]
pub struct PortalNotice {
    /// German notice text.
    pub text: Option<String>,
    /// Remaining display duration in seconds.
    pub remaining_secs: f32,
}

/// Shared weapon bob phase and amplitude used by both 2D and 3D viewmodels.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct WeaponBobState {
    /// Accumulated walk cycle phase in radians.
    pub phase: f32,
    /// Normalized movement speed intensity (`0.0..1.0`).
    pub intensity: f32,
}

/// Active player combat state wrapped as a Bevy resource.
#[derive(Resource, Debug, Clone)]
pub struct PlayerCombat(pub PlayerCombatState);

/// Active hub campaign progress tracking wing seals and boss completion.
#[derive(Resource, Debug, Default, Clone)]
pub struct CampaignProgressRes(pub CampaignProgress);

/// Live boss encounter HUD state synced while fighting the Sanctuary Boss.
#[derive(Resource, Debug, Default, Clone)]
pub struct BossHudState {
    /// Whether an active boss encounter is in progress.
    pub active: bool,
    /// Localized German boss name.
    pub name_de: &'static str,
    /// Current boss hit points.
    pub current_hp: i32,
    /// Maximum boss hit points.
    pub max_hp: i32,
    /// True once the boss has transitioned into Phase 2.
    pub phase_two: bool,
}

/// Persistent user configuration resource shared across input, camera, audio, and settings UI.
#[derive(Resource, Debug, Default, Clone)]
pub struct UserSettingsRes(pub UserSettings);

/// State to return to when closing the settings menu (`MainMenu` or `Paused`).
#[derive(Resource, Debug, Default, Clone, Copy, Eq, PartialEq)]
pub struct SettingsReturnTarget(pub AppState);

impl Default for PlayerCombat {
    fn default() -> Self {
        Self(PlayerCombatState::new(PlayerClass::IronPriest))
    }
}

/// Transient camera shake, hitmarker, muzzle flash, damage flash, and combat notice state.
#[derive(Resource, Debug, Default, Clone)]
pub struct CombatFeedbackState {
    /// Decaying camera trauma in `0.0..=1.0`.
    pub camera_trauma: f32,
    /// Accumulated oscillation phase for smooth camera shake.
    pub shake_time: f32,
    /// Remaining hitmarker highlight duration in seconds.
    pub hitmarker_timer: f32,
    /// Whether the most recent hit eliminated a target.
    pub hitmarker_kill: bool,
    /// Damage value of the most recent hit.
    pub last_hit_damage: Option<i32>,
    /// Remaining muzzle/cast light flash duration in seconds.
    pub muzzle_flash_timer: f32,
    /// Remaining crimson screen flash duration when player takes damage.
    pub damage_flash_timer: f32,
    /// Transient localized German combat notice (e.g. insufficient mana or target felled).
    pub combat_notice: Option<String>,
    /// Remaining display duration for `combat_notice` in seconds.
    pub combat_notice_timer: f32,
}

impl CombatFeedbackState {
    /// Adds decaying trauma clamped to `0.0..=1.0`.
    pub fn add_trauma(&mut self, amount: f32) {
        self.camera_trauma = (self.camera_trauma + amount.max(0.0)).clamp(0.0, 1.0);
    }

    /// Records a hit confirmation for crosshair hitmarker and damage readout.
    pub fn register_hit(&mut self, damage: i32, killed: bool) {
        self.hitmarker_timer = if killed { 0.34 } else { 0.22 };
        self.hitmarker_kill = killed;
        self.last_hit_damage = Some(damage);
    }

    /// Triggers screen trauma and crimson damage flash when the player is hit.
    pub fn register_player_damage(&mut self, trauma: f32) {
        self.add_trauma(trauma);
        self.damage_flash_timer = 0.28;
    }

    /// Displays a transient localized German combat notice.
    pub fn set_notice(&mut self, text: impl Into<String>, secs: f32) {
        self.combat_notice = Some(text.into());
        self.combat_notice_timer = secs.max(0.1);
    }
}

/// Marker for entities tied to the currently loaded room.
#[derive(Component, Debug)]
pub struct RoomScoped;

/// Active Stage 2 Roguelite run state controlling procedural chamber flow and rewards.
#[derive(Resource, Debug, Default, Clone)]
pub struct RunStateRes(pub RunState);

/// Persistent Stage 2 Roguelite aggregate statistics and run history.
#[derive(Resource, Debug, Default, Clone)]
pub struct RogueliteStatsRes(pub RogueliteStats);

/// Seed configured in the Main Menu when launching a new Roguelite run.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SelectedRunSeed(pub u64);

impl Default for SelectedRunSeed {
    fn default() -> Self {
        Self(1337)
    }
}
