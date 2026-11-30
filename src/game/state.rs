//! Core application states, shared resources, and entity markers.

use bevy::prelude::*;

use crate::domain::collision::CollisionWorld;
use crate::domain::level::RoomDefinition;

/// Startup system ordering sets so registry, room loading, and player spawning run sequentially.
#[derive(SystemSet, Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum StartupPhase {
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
    Playing,
    Paused,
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

/// Loaded room definition and active collision geometry for the current space.
#[derive(Resource, Debug, Clone)]
pub struct ActiveRoom {
    /// Parsed and validated RON room data.
    pub definition: RoomDefinition,
    /// Deterministic collision world constructed from blocking solids.
    pub collision: CollisionWorld,
}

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

/// Marker for entities tied to the currently loaded room.
#[derive(Component, Debug)]
pub struct RoomScoped;
