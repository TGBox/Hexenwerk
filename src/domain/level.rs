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
    DestructibleUrn,
    RuneCrystal,
    AlchemicalBarrel,
    RuneSwitch,
}

impl PropVisualKind {
    /// Complete ordered list of all prop visual archetypes.
    pub const ALL: [Self; 12] = [
        Self::Brazier,
        Self::StoneRelic,
        Self::AcolyteStatue,
        Self::ManaCrystalBlue,
        Self::ManaCrystalGreen,
        Self::PortalFrame,
        Self::RuneTargetDummy,
        Self::WingSeal,
        Self::DestructibleUrn,
        Self::RuneCrystal,
        Self::AlchemicalBarrel,
        Self::RuneSwitch,
    ];
}

/// Interactive or periodic environmental hazard archetype inside a dungeon chamber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HazardKind {
    /// Timed floor rune plate erupting periodically with arcane spikes.
    RuneSpikePlate,
    /// Persistent corrosive alchemical acid zone dealing periodic damage.
    AcidPool,
    /// Periodic brazier jet erupting with scorching flames.
    FlameJet,
}

/// Authored hazard zone placement inside a `RoomDefinition`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HazardDef {
    /// Unique identifier within the room.
    pub id: String,
    /// Hazard behavior and visual archetype.
    pub kind: HazardKind,
    /// World floor center `[x, y, z]` in meters.
    pub position: [f32; 3],
    /// Horizontal trigger radius in meters.
    pub radius: f32,
    /// Damage applied per active tick.
    pub damage: i32,
    /// Full cycle length in seconds (for `AcidPool`, matches continuous cycle).
    pub cycle_secs: f32,
    /// Active eruption duration inside each `cycle_secs` window.
    pub active_secs: f32,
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

/// Default centerline wall gap placed between back-to-back perimeter walls when stitching rooms.
pub const STITCH_WALL_GAP: f32 = 1.0;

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
        self.stitch_offset_with_wall_gap(target, 0.0)
    }

    /// Computes the world translation `[dx, dy, dz]` placing `target` against `self` with an outward `wall_gap`.
    #[must_use]
    pub fn stitch_offset_with_wall_gap(&self, target: &Self, wall_gap: f32) -> [f32; 3] {
        let normal = self.facing.normal();
        let gap = wall_gap.max(0.0);
        [
            self.position[0] - target.position[0] + normal[0] * gap,
            self.position[1] - target.position[1] + normal[1] * gap,
            self.position[2] - target.position[2] + normal[2] * gap,
        ]
    }
}

/// Spatial bounds and metadata for one segment inside a multi-room stitched floor.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorSegmentInfo {
    /// Zero-based segment index along the floor chain (`0` is spawn room).
    pub index: usize,
    /// Source room identifier (`wing_catacombs`, `chamber_alchemist_vault`, etc.).
    pub room_id: String,
    /// Localized German title of this room segment.
    pub title_de: String,
    /// Horizontal minimum `[x, z]` bounds covering this segment's geometry.
    pub min_xz: [f32; 2],
    /// Horizontal maximum `[x, z]` bounds covering this segment's geometry.
    pub max_xz: [f32; 2],
    /// World `[x, z]` center of the doorway leading onward to segment `index + 1`, if any.
    pub door_north_xz: Option<[f32; 2]>,
}

impl FloorSegmentInfo {
    /// Returns true if horizontal point `(x, z)` lies within this segment's bounds.
    #[must_use]
    pub fn contains_xz(&self, x: f32, z: f32) -> bool {
        x >= self.min_xz[0] && x <= self.max_xz[0] && z >= self.min_xz[1] && z <= self.max_xz[1]
    }
}

/// Result of stitching one or more `RoomDefinition` templates into one playable dungeon floor.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchedFloor {
    /// Combined and validated room definition ready for collision and world spawning.
    pub definition: RoomDefinition,
    /// Ordered segment metadata for HUD minimap and guidance.
    pub segments: Vec<FloorSegmentInfo>,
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
    /// Optional interactive floor hazards active inside combat rooms.
    #[serde(default)]
    pub hazards: Vec<HazardDef>,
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
        Self::ensure_unique_ids(
            "hazard",
            &self.id,
            self.hazards.iter().map(|h| h.id.as_str()),
        )?;

        for hazard in &self.hazards {
            if hazard.id.trim().is_empty() {
                return Err(HexenwerkError::InvalidHazard {
                    id: hazard.id.clone(),
                    room_id: self.id.clone(),
                    reason: "id must not be empty",
                });
            }
            if !hazard.radius.is_finite() || hazard.radius <= 0.0 {
                return Err(HexenwerkError::InvalidHazard {
                    id: hazard.id.clone(),
                    room_id: self.id.clone(),
                    reason: "radius must be positive",
                });
            }
            if hazard.damage <= 0 {
                return Err(HexenwerkError::InvalidHazard {
                    id: hazard.id.clone(),
                    room_id: self.id.clone(),
                    reason: "damage must be positive",
                });
            }
            if !hazard.cycle_secs.is_finite()
                || hazard.cycle_secs <= 0.0
                || !hazard.active_secs.is_finite()
                || hazard.active_secs <= 0.0
                || hazard.active_secs > hazard.cycle_secs
            {
                return Err(HexenwerkError::InvalidHazard {
                    id: hazard.id.clone(),
                    room_id: self.id.clone(),
                    reason: "active_secs must be in (0, cycle_secs]",
                });
            }
        }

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

    /// Stitches one or more rooms sequentially via compatible `RoomConnector` sockets into a single floor.
    pub fn stitch_chain(rooms: &[&Self], tolerance: f32) -> Result<StitchedFloor, HexenwerkError> {
        let Some(&first) = rooms.first() else {
            return Err(HexenwerkError::InvalidConnector {
                id: "empty_chain".to_string(),
                room_id: "stitched".to_string(),
                width: 0.0,
                height: 0.0,
            });
        };
        if rooms.len() == 1 {
            let (min_xz, max_xz) = compute_solids_xz_bounds(&first.solids);
            let segment = FloorSegmentInfo {
                index: 0,
                room_id: first.id.clone(),
                title_de: first.title_de.clone(),
                min_xz,
                max_xz,
                door_north_xz: None,
            };
            return Ok(StitchedFloor {
                definition: first.clone(),
                segments: vec![segment],
            });
        }

        let mut merged = Self {
            id: first.id.clone(),
            title_de: first.title_de.clone(),
            ambient_color: first.ambient_color,
            ambient_brightness: first.ambient_brightness,
            fog_color: first.fog_color,
            fog_density: first.fog_density,
            player_spawn: first.player_spawn,
            player_yaw_deg: first.player_yaw_deg,
            solids: first.solids.clone(),
            lights: first.lights.clone(),
            props: prefix_props(&first.props, 0, [0.0, 0.0, 0.0]),
            enemies: prefix_enemies(&first.enemies, 0, [0.0, 0.0, 0.0]),
            seal_reward: None,
            portals: first.portals.clone(),
            connectors: prefix_connectors(&first.connectors, 0, [0.0, 0.0, 0.0]),
            hazards: prefix_hazards(&first.hazards, 0, [0.0, 0.0, 0.0]),
        };

        let (first_min_xz, first_max_xz) = compute_solids_xz_bounds(&first.solids);
        let mut segments = Vec::with_capacity(rooms.len());
        segments.push(FloorSegmentInfo {
            index: 0,
            room_id: first.id.clone(),
            title_de: first.title_de.clone(),
            min_xz: first_min_xz,
            max_xz: first_max_xz,
            door_north_xz: None,
        });

        let mut prev_offset = [0.0_f32; 3];
        for (seg_idx, &next_room) in rooms.iter().enumerate().skip(1) {
            let prev_room = rooms[seg_idx - 1];
            let (prev_conn, next_conn) = select_stitch_pair(prev_room, next_room, tolerance)?;
            let prev_world_pos = add_vec3(prev_conn.position, prev_offset);
            let prev_world_conn = RoomConnector {
                id: prev_conn.id.clone(),
                position: prev_world_pos,
                facing: prev_conn.facing,
                width: prev_conn.width,
                height: prev_conn.height,
            };

            let next_offset =
                prev_world_conn.stitch_offset_with_wall_gap(next_conn, STITCH_WALL_GAP);
            let door_w = prev_conn.width.min(next_conn.width);
            let door_h = prev_conn.height.min(next_conn.height);
            let doorway = compute_doorway_volumes(
                prev_world_pos,
                prev_conn.facing,
                door_w,
                door_h,
                STITCH_WALL_GAP,
            );

            merged.solids = carve_solids(&merged.solids, doorway.open_min, doorway.open_max);
            merged.solids = carve_solids(&merged.solids, doorway.gap_min, doorway.gap_max);

            let mut next_solids: Vec<SolidBlock> = next_room
                .solids
                .iter()
                .map(|s| translate_solid(s, next_offset))
                .collect();
            let (seg_min_xz, seg_max_xz) = compute_solids_xz_bounds(&next_solids);
            next_solids = carve_solids(&next_solids, doorway.open_min, doorway.open_max);
            next_solids = carve_solids(&next_solids, doorway.gap_min, doorway.gap_max);

            merged.solids.extend(next_solids);
            merged.solids.push(doorway.threshold_slab);
            merged.solids.push(doorway.lintel_slab);

            for light in &next_room.lights {
                let mut shifted = light.clone();
                shifted.position = add_vec3(shifted.position, next_offset);
                merged.lights.push(shifted);
            }
            merged.lights.push(doorway.arch_light);

            let entry_world_pos = add_vec3(next_conn.position, next_offset);
            let filtered_props: Vec<PropSpawnDef> = next_room
                .props
                .iter()
                .filter(|p| {
                    if p.kind != PropVisualKind::PortalFrame {
                        return true;
                    }
                    let wp = add_vec3(p.position, next_offset);
                    let dx = wp[0] - entry_world_pos[0];
                    let dz = wp[2] - entry_world_pos[2];
                    (dx * dx + dz * dz).sqrt() > 2.5
                })
                .cloned()
                .collect();
            merged
                .props
                .extend(prefix_props(&filtered_props, seg_idx, next_offset));
            merged
                .enemies
                .extend(prefix_enemies(&next_room.enemies, seg_idx, next_offset));
            merged.connectors.extend(prefix_connectors(
                &next_room.connectors,
                seg_idx,
                next_offset,
            ));
            merged
                .hazards
                .extend(prefix_hazards(&next_room.hazards, seg_idx, next_offset));

            if let Some(prev_seg) = segments.get_mut(seg_idx - 1) {
                prev_seg.door_north_xz = Some([doorway.center_xz[0], doorway.center_xz[1]]);
            }
            segments.push(FloorSegmentInfo {
                index: seg_idx,
                room_id: next_room.id.clone(),
                title_de: next_room.title_de.clone(),
                min_xz: seg_min_xz,
                max_xz: seg_max_xz,
                door_north_xz: None,
            });
            prev_offset = next_offset;
        }

        merged.validate()?;
        Ok(StitchedFloor {
            definition: merged,
            segments,
        })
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

struct DoorwayVolumes {
    open_min: [f32; 3],
    open_max: [f32; 3],
    gap_min: [f32; 3],
    gap_max: [f32; 3],
    threshold_slab: SolidBlock,
    lintel_slab: SolidBlock,
    arch_light: TorchLightDef,
    center_xz: [f32; 2],
}

fn add_vec3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn translate_solid(solid: &SolidBlock, offset: [f32; 3]) -> SolidBlock {
    SolidBlock {
        min: add_vec3(solid.min, offset),
        max: add_vec3(solid.max, offset),
        material: solid.material,
        blocks_movement: solid.blocks_movement,
    }
}

fn compute_solids_xz_bounds(solids: &[SolidBlock]) -> ([f32; 2], [f32; 2]) {
    let mut min_xz = [f32::INFINITY, f32::INFINITY];
    let mut max_xz = [f32::NEG_INFINITY, f32::NEG_INFINITY];
    for solid in solids {
        min_xz[0] = min_xz[0].min(solid.min[0]);
        min_xz[1] = min_xz[1].min(solid.min[2]);
        max_xz[0] = max_xz[0].max(solid.max[0]);
        max_xz[1] = max_xz[1].max(solid.max[2]);
    }
    if !min_xz[0].is_finite() {
        return ([0.0, 0.0], [0.0, 0.0]);
    }
    (min_xz, max_xz)
}

fn select_stitch_pair<'a>(
    prev: &'a RoomDefinition,
    next: &'a RoomDefinition,
    tolerance: f32,
) -> Result<(&'a RoomConnector, &'a RoomConnector), HexenwerkError> {
    let matches = prev.find_compatible_connectors(next, tolerance);
    if let Some(&(a, b)) = matches
        .iter()
        .find(|&&(a, b)| {
            a.facing == CardinalDirection::North && b.facing == CardinalDirection::South
        })
        .or_else(|| matches.first())
    {
        Ok((a, b))
    } else {
        Err(HexenwerkError::InvalidConnector {
            id: format!("{}->{}", prev.id, next.id),
            room_id: prev.id.clone(),
            width: 0.0,
            height: 0.0,
        })
    }
}

fn compute_doorway_volumes(
    prev_pos: [f32; 3],
    facing: CardinalDirection,
    width: f32,
    height: f32,
    wall_gap: f32,
) -> DoorwayVolumes {
    let hw = width * 0.5;
    let door_y = prev_pos[1];
    let normal = facing.normal();
    let end_x = prev_pos[0] + normal[0] * wall_gap;
    let end_z = prev_pos[2] + normal[2] * wall_gap;

    let (span_min_x, span_max_x, span_min_z, span_max_z) = match facing {
        CardinalDirection::North | CardinalDirection::South => (
            prev_pos[0] - hw,
            prev_pos[0] + hw,
            prev_pos[2].min(end_z),
            prev_pos[2].max(end_z),
        ),
        CardinalDirection::East | CardinalDirection::West => (
            prev_pos[0].min(end_x),
            prev_pos[0].max(end_x),
            prev_pos[2] - hw,
            prev_pos[2] + hw,
        ),
    };

    let (margin_x, margin_z) = match facing {
        CardinalDirection::North | CardinalDirection::South => (0.0, 0.15),
        CardinalDirection::East | CardinalDirection::West => (0.15, 0.0),
    };
    let (gap_eps_x, gap_eps_z) = match facing {
        CardinalDirection::North | CardinalDirection::South => (0.0, 1e-3),
        CardinalDirection::East | CardinalDirection::West => (1e-3, 0.0),
    };

    let lintel_top = door_y + height + 0.35;
    let center_x = (span_min_x + span_max_x) * 0.5;
    let center_z = (span_min_z + span_max_z) * 0.5;

    DoorwayVolumes {
        open_min: [span_min_x - margin_x, door_y, span_min_z - margin_z],
        open_max: [
            span_max_x + margin_x,
            door_y + height,
            span_max_z + margin_z,
        ],
        gap_min: [span_min_x + gap_eps_x, door_y - 0.5, span_min_z + gap_eps_z],
        gap_max: [span_max_x - gap_eps_x, lintel_top, span_max_z - gap_eps_z],
        threshold_slab: SolidBlock {
            min: [span_min_x, door_y - 0.5, span_min_z],
            max: [span_max_x, door_y, span_max_z],
            material: MaterialTag::RuneStone,
            blocks_movement: true,
        },
        lintel_slab: SolidBlock {
            min: [span_min_x, door_y + height, span_min_z],
            max: [span_max_x, lintel_top, span_max_z],
            material: MaterialTag::BronzeTrim,
            blocks_movement: true,
        },
        arch_light: TorchLightDef {
            position: [center_x, door_y + height - 0.5, center_z],
            color: [1.0, 0.72, 0.36],
            intensity: 240_000.0,
            range: 14.0,
            flicker_amplitude: 0.10,
        },
        center_xz: [center_x, center_z],
    }
}

fn carve_solids(solids: &[SolidBlock], cut_min: [f32; 3], cut_max: [f32; 3]) -> Vec<SolidBlock> {
    let mut result = Vec::with_capacity(solids.len());
    for solid in solids {
        result.extend(subtract_doorway_from_solid(solid, cut_min, cut_max));
    }
    result
}

/// Splits `solid` around `[cut_min, cut_max]` into up to 6 non-overlapping axis-aligned sub-blocks.
fn subtract_doorway_from_solid(
    solid: &SolidBlock,
    cut_min: [f32; 3],
    cut_max: [f32; 3],
) -> Vec<SolidBlock> {
    const EPS: f32 = 1e-4;
    if solid.max[0] <= cut_min[0] + EPS
        || solid.min[0] >= cut_max[0] - EPS
        || solid.max[1] <= cut_min[1] + EPS
        || solid.min[1] >= cut_max[1] - EPS
        || solid.max[2] <= cut_min[2] + EPS
        || solid.min[2] >= cut_max[2] - EPS
    {
        return vec![solid.clone()];
    }

    let mut out = Vec::with_capacity(6);
    let push_if_valid = |blocks: &mut Vec<SolidBlock>, min: [f32; 3], max: [f32; 3]| {
        if max[0] - min[0] > EPS && max[1] - min[1] > EPS && max[2] - min[2] > EPS {
            blocks.push(SolidBlock {
                min,
                max,
                material: solid.material,
                blocks_movement: solid.blocks_movement,
            });
        }
    };

    // Split along X outside cut
    if solid.min[0] < cut_min[0] - EPS {
        push_if_valid(
            &mut out,
            solid.min,
            [cut_min[0], solid.max[1], solid.max[2]],
        );
    }
    if solid.max[0] > cut_max[0] + EPS {
        push_if_valid(
            &mut out,
            [cut_max[0], solid.min[1], solid.min[2]],
            solid.max,
        );
    }

    let ix_min = solid.min[0].max(cut_min[0]);
    let ix_max = solid.max[0].min(cut_max[0]);

    // Split along Z outside cut within X overlap
    if solid.min[2] < cut_min[2] - EPS {
        push_if_valid(
            &mut out,
            [ix_min, solid.min[1], solid.min[2]],
            [ix_max, solid.max[1], cut_min[2]],
        );
    }
    if solid.max[2] > cut_max[2] + EPS {
        push_if_valid(
            &mut out,
            [ix_min, solid.min[1], cut_max[2]],
            [ix_max, solid.max[1], solid.max[2]],
        );
    }

    let iz_min = solid.min[2].max(cut_min[2]);
    let iz_max = solid.max[2].min(cut_max[2]);

    // Split along Y (sill below and header above) within X-Z overlap
    if solid.min[1] < cut_min[1] - EPS {
        push_if_valid(
            &mut out,
            [ix_min, solid.min[1], iz_min],
            [ix_max, cut_min[1], iz_max],
        );
    }
    if solid.max[1] > cut_max[1] + EPS {
        push_if_valid(
            &mut out,
            [ix_min, cut_max[1], iz_min],
            [ix_max, solid.max[1], iz_max],
        );
    }

    out
}

fn prefix_props(props: &[PropSpawnDef], seg_idx: usize, offset: [f32; 3]) -> Vec<PropSpawnDef> {
    props
        .iter()
        .map(|p| PropSpawnDef {
            id: format!("seg{seg_idx}_{}", p.id),
            kind: p.kind,
            position: add_vec3(p.position, offset),
            scale: p.scale,
        })
        .collect()
}

fn prefix_enemies(
    enemies: &[EnemySpawnDef],
    seg_idx: usize,
    offset: [f32; 3],
) -> Vec<EnemySpawnDef> {
    enemies
        .iter()
        .map(|e| EnemySpawnDef {
            id: format!("seg{seg_idx}_{}", e.id),
            kind: e.kind,
            position: add_vec3(e.position, offset),
        })
        .collect()
}

fn prefix_connectors(
    connectors: &[RoomConnector],
    seg_idx: usize,
    offset: [f32; 3],
) -> Vec<RoomConnector> {
    connectors
        .iter()
        .map(|c| RoomConnector {
            id: format!("seg{seg_idx}_{}", c.id),
            position: add_vec3(c.position, offset),
            facing: c.facing,
            width: c.width,
            height: c.height,
        })
        .collect()
}

fn prefix_hazards(hazards: &[HazardDef], seg_idx: usize, offset: [f32; 3]) -> Vec<HazardDef> {
    hazards
        .iter()
        .map(|h| HazardDef {
            id: format!("seg{seg_idx}_{}", h.id),
            kind: h.kind,
            position: add_vec3(h.position, offset),
            radius: h.radius,
            damage: h.damage,
            cycle_secs: h.cycle_secs,
            active_secs: h.active_secs,
        })
        .collect()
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
            hazards: vec![],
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

    #[test]
    fn stitch_chain_carves_doorways_and_produces_valid_room() {
        let mut first = sample_room();
        first.id = "hall_a".to_string();
        first.solids.push(SolidBlock {
            min: [-5.5, 0.0, -5.5],
            max: [5.5, 5.0, -5.0],
            material: MaterialTag::CathedralStone,
            blocks_movement: true,
        });

        let mut second = sample_room();
        second.id = "hall_b".to_string();
        second.solids.push(SolidBlock {
            min: [-5.5, 0.0, 5.0],
            max: [5.5, 5.0, 5.5],
            material: MaterialTag::MossyBrick,
            blocks_movement: true,
        });
        second.connectors = vec![RoomConnector {
            id: "south_gate".to_string(),
            position: [0.0, 0.0, 5.0],
            facing: CardinalDirection::South,
            width: 3.0,
            height: 3.5,
        }];

        let stitched = RoomDefinition::stitch_chain(&[&first, &second], 0.5)
            .expect("stitched two-hall chain should validate cleanly");
        assert_eq!(stitched.definition.id, "hall_a");
        assert_eq!(stitched.segments.len(), 2);
        assert!(stitched.segments[0].door_north_xz.is_some());
        assert_eq!(stitched.definition.enemies.len(), 2);
        assert!(stitched
            .definition
            .solids
            .iter()
            .any(|s| s.material == MaterialTag::RuneStone));
    }

    #[test]
    fn room_hazards_and_destructible_props_validate_and_stitch() {
        let mut first = sample_room();
        first.id = "hall_hazard_a".to_string();
        first.props.push(PropSpawnDef {
            id: "urn_1".to_string(),
            kind: PropVisualKind::DestructibleUrn,
            position: [-3.0, 0.0, -1.0],
            scale: 1.0,
        });
        first.props.push(PropSpawnDef {
            id: "switch_1".to_string(),
            kind: PropVisualKind::RuneSwitch,
            position: [3.2, 0.0, -2.0],
            scale: 1.0,
        });
        first.hazards.push(HazardDef {
            id: "plate_1".to_string(),
            kind: HazardKind::RuneSpikePlate,
            position: [-2.0, 0.0, -2.5],
            radius: 1.4,
            damage: 12,
            cycle_secs: 3.0,
            active_secs: 1.1,
        });

        let mut second = sample_room();
        second.id = "hall_hazard_b".to_string();
        second.connectors = vec![RoomConnector {
            id: "south_gate".to_string(),
            position: [0.0, 0.0, 5.0],
            facing: CardinalDirection::South,
            width: 3.0,
            height: 3.5,
        }];
        second.hazards.push(HazardDef {
            id: "acid_1".to_string(),
            kind: HazardKind::AcidPool,
            position: [2.0, 0.0, 0.0],
            radius: 1.6,
            damage: 8,
            cycle_secs: 2.0,
            active_secs: 2.0,
        });

        let stitched = RoomDefinition::stitch_chain(&[&first, &second], 0.5)
            .expect("rooms with hazards and destructibles should stitch");
        assert_eq!(stitched.definition.hazards.len(), 2);
        assert_eq!(stitched.definition.hazards[0].id, "seg0_plate_1");
        assert_eq!(stitched.definition.hazards[1].id, "seg1_acid_1");
        assert!(stitched.definition.hazards[1].position[2] < -5.0);

        let mut invalid = first;
        invalid.hazards[0].active_secs = 5.0;
        let err = invalid
            .validate()
            .expect_err("hazard with active_secs > cycle_secs must fail");
        assert!(matches!(err, HexenwerkError::InvalidHazard { .. }));
    }
}
