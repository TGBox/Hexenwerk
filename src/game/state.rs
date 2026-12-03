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

/// Live boss encounter HUD state synced while fighting a Sanctuary or Roguelite Boss.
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
    /// Remaining display duration in seconds for the Phase-2 HUD banner.
    pub boss_phase_banner_timer: f32,
}

/// Toggleable visibility for the in-game top-right 2D spatial automap (`[M]`).
#[derive(Resource, Debug, Clone, Copy)]
pub struct AutomapVisible(pub bool);

impl Default for AutomapVisible {
    fn default() -> Self {
        Self(true)
    }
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

/// Transient camera shake, hit-stop, hitmarker, muzzle/damage flash, and combat notice state.
#[derive(Resource, Debug, Clone)]
pub struct CombatFeedbackState {
    /// Decaying camera trauma in `0.0..=1.0`.
    pub camera_trauma: f32,
    /// Accumulated oscillation phase for smooth camera shake.
    pub shake_time: f32,
    /// Remaining real-time hit-stop duration in seconds.
    pub hit_stop_remaining: f32,
    /// Virtual time scale applied during active hit-stop (`0.04..=0.5`).
    pub hit_stop_scale: f32,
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
    /// Remaining edge-indicator fade timers `[Front, Right, Back, Left]` in seconds.
    pub damage_dir_timers: [f32; 4],
    /// Transient localized German combat notice (e.g. insufficient mana or target felled).
    pub combat_notice: Option<String>,
    /// Remaining display duration for `combat_notice` in seconds.
    pub combat_notice_timer: f32,
}

impl Default for CombatFeedbackState {
    fn default() -> Self {
        Self {
            camera_trauma: 0.0,
            shake_time: 0.0,
            hit_stop_remaining: 0.0,
            hit_stop_scale: 0.07,
            hitmarker_timer: 0.0,
            hitmarker_kill: false,
            last_hit_damage: None,
            muzzle_flash_timer: 0.0,
            damage_flash_timer: 0.0,
            damage_dir_timers: [0.0; 4],
            combat_notice: None,
            combat_notice_timer: 0.0,
        }
    }
}

impl CombatFeedbackState {
    /// Adds decaying trauma clamped to `0.0..=1.0`.
    pub fn add_trauma(&mut self, amount: f32) {
        self.camera_trauma = (self.camera_trauma + amount.max(0.0)).clamp(0.0, 1.0);
    }

    /// Triggers a brief real-time hit-stop slow-down, preserving any longer active hit-stop.
    pub fn trigger_hit_stop(&mut self, duration_secs: f32, time_scale: f32) {
        let clamped_dur = duration_secs.clamp(0.0, 0.10);
        let clamped_scale = time_scale.clamp(0.04, 0.5);
        if clamped_dur > self.hit_stop_remaining {
            self.hit_stop_remaining = clamped_dur;
            self.hit_stop_scale = clamped_scale;
        }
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

    /// Triggers screen trauma, flash, and directional edge indicator `[Front, Right, Back, Left]`.
    pub fn register_directional_damage(
        &mut self,
        trauma: f32,
        source_pos: Vec3,
        player_pos: Vec3,
        player_yaw: f32,
    ) {
        self.register_player_damage(trauma);
        let dx = source_pos.x - player_pos.x;
        let dz = source_pos.z - player_pos.z;
        if dx * dx + dz * dz < 1e-6 {
            return;
        }
        let fwd_dot = dx * (-player_yaw.sin()) + dz * (-player_yaw.cos());
        let right_dot = dx * player_yaw.cos() + dz * (-player_yaw.sin());
        let quadrant = if fwd_dot.abs() >= right_dot.abs() {
            if fwd_dot >= 0.0 {
                0
            } else {
                2
            }
        } else if right_dot >= 0.0 {
            1
        } else {
            3
        };
        self.damage_dir_timers[quadrant] = 0.42;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn directional_damage_maps_all_four_quadrants_at_zero_and_rotated_yaw() {
        let player = Vec3::ZERO;

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(0.0, 0.0, -5.0), player, 0.0);
        assert!(fb.damage_dir_timers[0] > 0.0);
        assert_eq!(fb.damage_dir_timers[1..], [0.0, 0.0, 0.0]);

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(5.0, 0.0, 0.0), player, 0.0);
        assert!(fb.damage_dir_timers[1] > 0.0);
        assert_eq!(fb.damage_dir_timers[0], 0.0);

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(0.0, 0.0, 5.0), player, 0.0);
        assert!(fb.damage_dir_timers[2] > 0.0);

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(-5.0, 0.0, 0.0), player, 0.0);
        assert!(fb.damage_dir_timers[3] > 0.0);

        // Player rotated 90 degrees CCW (facing -X): front is -X, right is -Z, back is +X, left is +Z
        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(-5.0, 0.0, 0.0), player, FRAC_PI_2);
        assert!(fb.damage_dir_timers[0] > 0.0);

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(0.0, 0.0, -5.0), player, FRAC_PI_2);
        assert!(fb.damage_dir_timers[1] > 0.0);

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(5.0, 0.0, 0.0), player, FRAC_PI_2);
        assert!(fb.damage_dir_timers[2] > 0.0);

        let mut fb = CombatFeedbackState::default();
        fb.register_directional_damage(0.2, Vec3::new(0.0, 0.0, 5.0), player, FRAC_PI_2);
        assert!(fb.damage_dir_timers[3] > 0.0);
    }

    #[test]
    fn trigger_hit_stop_preserves_longer_active_freeze_and_clamps() {
        let mut fb = CombatFeedbackState::default();
        fb.trigger_hit_stop(0.075, 0.06);
        assert!((fb.hit_stop_remaining - 0.075).abs() < 1e-5);
        fb.trigger_hit_stop(0.03, 0.2);
        assert!((fb.hit_stop_remaining - 0.075).abs() < 1e-5);
        fb.trigger_hit_stop(0.5, 0.01);
        assert!((fb.hit_stop_remaining - 0.10).abs() < 1e-5);
        assert!((fb.hit_stop_scale - 0.04).abs() < 1e-5);
    }
}
