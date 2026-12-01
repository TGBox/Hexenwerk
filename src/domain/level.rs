//! Data-driven RON room schema and validation logic.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::domain::enemy::EnemyKind;
use crate::domain::error::HexenwerkError;
use crate::domain::progression::WingSealId;

/// Surface material identifier mapped to procedural or override textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaterialTag {
    CathedralStone,
    CryptFloor,
    DarkWood,
    MossyBrick,
    BronzeTrim,
    RuneStone,
    Obsidian,
}

/// Cardinal orientation used by Stage 2 room connectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardinalDirection {
    North,
    South,
    East,
    West,
}

impl CardinalDirection {
    /// Returns the opposing cardinal direction required when stitching two doorways together.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::East => Self::West,
            Self::West => Self::East,
        }
    }

    /// Returns the outward unit horizontal normal `[x, y, z]` for this cardinal direction.
    #[must_use]
    pub const fn normal(self) -> [f32; 3] {
        match self {
            Self::North => [0.0, 0.0, -1.0],
            Self::South => [0.0, 0.0, 1.0],
            Self::East => [1.0, 0.0, 0.0],
            Self::West => [-1.0, 0.0, 0.0],
        }
    }
}

/// Axis-aligned architectural solid (floor slab, wall, column, stair step, ceiling).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolidBlock {
    /// Minimum corner `[x, y, z]` in world meters.
    pub min: [f32; 3],
    /// Maximum corner `[x, y, z]` in world meters.
    pub max: [f32; 3],
    /// Visual material tag for texture selection.
    pub material: MaterialTag,
    /// Whether this solid participates in movement collision.
    pub blocks_movement: bool,
}

/// Atmospheric torch or brazier point light definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TorchLightDef {
    /// Light world position `[x, y, z]`.
    pub position: [f32; 3],
    /// Linear RGB tint `[r, g, b]`.
    pub color: [f32; 3],
    /// Base Bevy point light intensity in lumens.
    pub intensity: f32,
    /// Attenuation range in meters.
    pub range: f32,
    /// Relative flicker amplitude (`0.0..1.0`).
    pub flicker_amplitude: f32,
}

/// Logical visual asset category supporting both 2.5D sprites and low-poly 3D meshes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropVisualKind {
    Brazier,
    StoneRelic,
    AcolyteStatue,
    ManaCrystalBlue,
    ManaCrystalGreen,
    PortalFrame,
    RuneTargetDummy,
    WingSeal,
}

/// Decorative or interactive prop placed inside a room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropSpawnDef {
    /// Unique identifier within the room.
    pub id: String,
    /// Visual archetype rendered in both 2.5D and 3D modes.
    pub kind: PropVisualKind,
    /// World base position `[x, y, z]`.
    pub position: [f32; 3],
    /// Uniform visual scale factor.
    pub scale: f32,
}

/// Enemy spawn placement inside an authored or generated room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemySpawnDef {
    /// Unique identifier within the room.
    pub id: String,
    /// Enemy archetype.
    pub kind: EnemyKind,
    /// Initial world feet position `[x, y, z]`.
    pub position: [f32; 3],
}

/// Wing seal reward spawned once all enemies in a wing room are defeated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SealRewardDef {
    /// Wing seal granted on pickup.
    pub seal: WingSealId,
    /// World feet position `[x, y, z]` where the seal materializes.
    pub position: [f32; 3],
}

/// Interactive portal connecting rooms in the Hub campaign structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortalDef {
    /// Unique identifier within the room.
    pub id: String,
    /// Localized German display label shown in the interaction HUD.
    pub label_de: String,
    /// Target room identifier (e.g., `"wing_catacombs"`).
    pub target_room: String,
    /// Center position of the portal trigger volume.
    pub position: [f32; 3],
    /// Half-extents `[hx, hy, hz]` of the interaction/trigger box.
    pub half_extents: [f32; 3],
    /// Number of collected wing seals required to unlock this portal.
    pub required_seals: u8,
}

/// Typed doorway socket prepared for Stage 2 procedural roguelite room stitching.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomConnector {
    /// Unique connector identifier within the room.
    pub id: String,
    /// Center-bottom position `[x, y, z]` of the doorway socket.
    pub position: [f32; 3],
    /// Outward facing cardinal direction.
    pub facing: CardinalDirection,
    /// Clear opening width in meters.
    pub width: f32,
    /// Clear opening height in meters.
    pub height: f32,
}

impl RoomConnector {
    /// Returns true if `self` and `other` face opposite directions with matching opening dimensions.
    #[must_use]
    pub fn is_compatible_with(&self, other: &Self, tolerance: f32) -> bool {
        let tol = tolerance.max(0.0);
        self.facing.opposite() == other.facing
            && (self.width - other.width).abs() <= tol
            && (self.height - other.height).abs() <= tol
    }

    /// Computes the world translation `[dx, dy, dz]` placing `target` flush against `self`.
    #[must_use]
    pub fn stitch_offset_to(&self, target: &Self) -> [f32; 3] {
        [
            self.position[0] - target.position[0],
            self.position[1] - target.position[1],
            self.position[2] - target.position[2],
        ]
    }
}

/// Complete serializable room definition loaded from a `.ron` file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomDefinition {
    /// Stable room identifier.
    pub id: String,
    /// Localized German room title displayed in the HUD.
    pub title_de: String,
    /// Ambient light RGB color `[r, g, b]`.
    pub ambient_color: [f32; 3],
    /// Ambient light brightness.
    pub ambient_brightness: f32,
    /// Exponential distance fog RGB color `[r, g, b]`.
    pub fog_color: [f32; 3],
    /// Exponential distance fog density.
    pub fog_density: f32,
    /// Player spawn feet position `[x, y, z]`.
    pub player_spawn: [f32; 3],
    /// Initial horizontal look angle in degrees (`0.0` looks along `-Z`).
    pub player_yaw_deg: f32,
    /// Architectural solids forming floors, walls, columns, stairs, and ceilings.
    pub solids: Vec<SolidBlock>,
    /// Flickering torch light definitions.
    pub lights: Vec<TorchLightDef>,
    /// Props rendered via the dual-visual system.
    pub props: Vec<PropSpawnDef>,
    /// Optional enemy spawns active in combat rooms.
    #[serde(default)]
    pub enemies: Vec<EnemySpawnDef>,
    /// Optional wing seal unlocked upon clearing all enemies in this room.
    #[serde(default)]
    pub seal_reward: Option<SealRewardDef>,
    /// Interactive portals to other wings or the boss altar.
    pub portals: Vec<PortalDef>,
    /// Doorway sockets for Stage 2 procedural dungeon generation.
    pub connectors: Vec<RoomConnector>,
}

impl RoomDefinition {
    /// Parses a `RoomDefinition` from a RON string and validates its invariants.
    pub fn from_ron_str(source: &str, context: &str) -> Result<Self, HexenwerkError> {
        let room: Self = ron::from_str(source).map_err(|err| HexenwerkError::RonParse {
            context: context.to_string(),
            source: Box::new(err),
        })?;
        room.validate()?;
        Ok(room)
    }

    /// Loads and validates a `RoomDefinition` from a RON file on disk.
    pub fn load_from_file(path: &Path) -> Result<Self, HexenwerkError> {
        let contents = fs::read_to_string(path).map_err(|source| HexenwerkError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_ron_str(&contents, &path.display().to_string())
    }

    /// Validates geometry bounds, unique identifiers, portals, and connectors.
    pub fn validate(&self) -> Result<(), HexenwerkError> {
        for (index, solid) in self.solids.iter().enumerate() {
            if solid.min[0] >= solid.max[0]
                || solid.min[1] >= solid.max[1]
                || solid.min[2] >= solid.max[2]
            {
                return Err(HexenwerkError::InvalidSolidBounds {
                    index,
                    min: solid.min,
                    max: solid.max,
                });
            }
        }

        Self::ensure_unique_ids("prop", &self.id, self.props.iter().map(|p| p.id.as_str()))?;
        Self::ensure_unique_ids(
            "enemy",
            &self.id,
            self.enemies.iter().map(|e| e.id.as_str()),
        )?;
        Self::ensure_unique_ids(
            "portal",
            &self.id,
            self.portals.iter().map(|p| p.id.as_str()),
        )?;
        Self::ensure_unique_ids(
            "connector",
            &self.id,
            self.connectors.iter().map(|c| c.id.as_str()),
        )?;

        for portal in &self.portals {
            if portal.id.trim().is_empty()
                || portal.target_room.trim().is_empty()
                || portal.half_extents.iter().any(|&v| v <= 0.0)
            {
                return Err(HexenwerkError::InvalidPortal {
                    id: portal.id.clone(),
                    room_id: self.id.clone(),
                });
            }
        }

        for connector in &self.connectors {
            if connector.id.trim().is_empty() || connector.width <= 0.0 || connector.height <= 0.0 {
                return Err(HexenwerkError::InvalidConnector {
                    id: connector.id.clone(),
                    room_id: self.id.clone(),
                    width: connector.width,
                    height: connector.height,
                });
            }
        }

        Ok(())
    }

    /// Returns all pairs of `(self_connector, other_connector)` that can stitch `self` to `other`.
    #[must_use]
    pub fn find_compatible_connectors<'a>(
        &'a self,
        other: &'a Self,
        tolerance: f32,
    ) -> Vec<(&'a RoomConnector, &'a RoomConnector)> {
        let mut matches = Vec::new();
        for a in &self.connectors {
            for b in &other.connectors {
                if a.is_compatible_with(b, tolerance) {
                    matches.push((a, b));
                }
            }
        }
        matches
    }

    fn ensure_unique_ids<'a>(
        kind: &'static str,
        room_id: &str,
        ids: impl Iterator<Item = &'a str>,
    ) -> Result<(), HexenwerkError> {
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(id) {
                return Err(HexenwerkError::DuplicateId {
                    kind,
                    id: id.to_string(),
                    room_id: room_id.to_string(),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_room() -> RoomDefinition {
        RoomDefinition {
            id: "test_room".to_string(),
            title_de: "Testkammer".to_string(),
            ambient_color: [0.1, 0.1, 0.15],
            ambient_brightness: 80.0,
            fog_color: [0.05, 0.04, 0.07],
            fog_density: 0.03,
            player_spawn: [0.0, 0.0, 0.0],
            player_yaw_deg: 0.0,
            solids: vec![SolidBlock {
                min: [-5.0, -0.5, -5.0],
                max: [5.0, 0.0, 5.0],
                material: MaterialTag::CryptFloor,
                blocks_movement: true,
            }],
            lights: vec![],
            props: vec![PropSpawnDef {
                id: "brazier_1".to_string(),
                kind: PropVisualKind::Brazier,
                position: [0.0, 0.0, -2.0],
                scale: 1.0,
            }],
            enemies: vec![EnemySpawnDef {
                id: "acolyte_1".to_string(),
                kind: EnemyKind::Acolyte,
                position: [0.0, 0.0, -4.0],
            }],
            seal_reward: None,
            portals: vec![PortalDef {
                id: "portal_1".to_string(),
                label_de: "Katakomben".to_string(),
                target_room: "wing_catacombs".to_string(),
                position: [0.0, 1.0, -4.0],
                half_extents: [1.0, 1.5, 1.0],
                required_seals: 0,
            }],
            connectors: vec![RoomConnector {
                id: "north_gate".to_string(),
                position: [0.0, 0.0, -5.0],
                facing: CardinalDirection::North,
                width: 3.0,
                height: 3.5,
            }],
        }
    }

    #[test]
    fn valid_room_serializes_and_validates() {
        let room = sample_room();
        let ron_text = ron::to_string(&room).expect("room should serialize");
        let parsed = RoomDefinition::from_ron_str(&ron_text, "inline_test")
            .expect("serialized room should parse and validate");
        assert_eq!(parsed, room);
    }

    #[test]
    fn invalid_solid_bounds_are_rejected() {
        let mut room = sample_room();
        room.solids[0].min[1] = 0.0;
        room.solids[0].max[1] = 0.0;
        let err = room.validate().expect_err("zero-height solid must fail");
        assert!(matches!(err, HexenwerkError::InvalidSolidBounds { .. }));
    }

    #[test]
    fn duplicate_prop_ids_are_rejected() {
        let mut room = sample_room();
        let duplicate = room.props[0].clone();
        room.props.push(duplicate);
        let err = room.validate().expect_err("duplicate prop id must fail");
        assert!(matches!(
            err,
            HexenwerkError::DuplicateId { kind: "prop", .. }
        ));
    }

    #[test]
    fn duplicate_enemy_ids_are_rejected() {
        let mut room = sample_room();
        let duplicate = room.enemies[0].clone();
        room.enemies.push(duplicate);
        let err = room.validate().expect_err("duplicate enemy id must fail");
        assert!(matches!(
            err,
            HexenwerkError::DuplicateId { kind: "enemy", .. }
        ));
    }

    #[test]
    fn invalid_connector_dimensions_are_rejected() {
        let mut room = sample_room();
        room.connectors[0].width = 0.0;
        let err = room.validate().expect_err("zero-width connector must fail");
        assert!(matches!(err, HexenwerkError::InvalidConnector { .. }));
    }

    #[test]
    fn connectors_match_opposing_directions_and_compute_stitch_offset() {
        let exit = RoomConnector {
            id: "north_exit".to_string(),
            position: [0.0, 1.4, -14.0],
            facing: CardinalDirection::North,
            width: 3.6,
            height: 4.0,
        };
        let entry = RoomConnector {
            id: "south_entry".to_string(),
            position: [0.0, 0.0, 14.0],
            facing: CardinalDirection::South,
            width: 3.6,
            height: 4.0,
        };
        assert_eq!(CardinalDirection::East.normal(), [1.0, 0.0, 0.0]);
        assert!(exit.is_compatible_with(&entry, 0.05));
        assert!(!exit.is_compatible_with(&exit, 0.05));
        assert_eq!(exit.stitch_offset_to(&entry), [0.0, 1.4, -28.0]);
    }
}
