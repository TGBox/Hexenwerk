//! Domain error definitions for Hexenwerk.

use std::path::PathBuf;

use thiserror::Error;

/// Errors raised when loading, validating, or simulating Hexenwerk domain data.
#[derive(Debug, Error)]
pub enum HexenwerkError {
    /// Filesystem read or write failure.
    #[error("failed to access file '{path}': {source}")]
    Io {
        /// Path that failed to load or save.
        path: PathBuf,
        /// Underlying OS I/O error.
        source: std::io::Error,
    },

    /// RON deserialization failure.
    #[error("failed to parse RON data in '{context}': {source}")]
    RonParse {
        /// File path or logical source name.
        context: String,
        /// Underlying RON parser error.
        source: Box<ron::error::SpannedError>,
    },

    /// RON serialization failure.
    #[error("failed to serialize RON data for '{context}': {source}")]
    RonSerialize {
        /// Logical target name or file path.
        context: String,
        /// Underlying RON serializer error.
        source: ron::Error,
    },

    /// Save file schema version is newer than this build supports.
    #[error(
        "unsupported save schema version {found} in '{path}' (max supported: {max_supported})"
    )]
    UnsupportedSaveVersion {
        /// Save file path.
        path: PathBuf,
        /// Schema version found in the file.
        found: u32,
        /// Highest supported schema version.
        max_supported: u32,
    },

    /// Solid block has inverted or zero-thickness bounds.
    #[error("invalid solid block bounds at index {index}: min {min:?} must be strictly less than max {max:?}")]
    InvalidSolidBounds {
        /// Index of the solid block in the room definition.
        index: usize,
        /// Minimum corner coordinates.
        min: [f32; 3],
        /// Maximum corner coordinates.
        max: [f32; 3],
    },

    /// Duplicate identifier detected within a room definition.
    #[error("duplicate {kind} identifier '{id}' in room '{room_id}'")]
    DuplicateId {
        /// Category of entity (`prop`, `portal`, or `connector`).
        kind: &'static str,
        /// Duplicated identifier string.
        id: String,
        /// Room identifier containing the collision.
        room_id: String,
    },

    /// Room connector has invalid dimensions or empty identifier.
    #[error("invalid connector '{id}' in room '{room_id}': width ({width}) and height ({height}) must be positive")]
    InvalidConnector {
        /// Connector identifier.
        id: String,
        /// Parent room identifier.
        room_id: String,
        /// Connector opening width in meters.
        width: f32,
        /// Connector opening height in meters.
        height: f32,
    },

    /// Portal definition has invalid extents or empty target.
    #[error("invalid portal '{id}' in room '{room_id}': extents must be positive and target_room must be non-empty")]
    InvalidPortal {
        /// Portal identifier.
        id: String,
        /// Parent room identifier.
        room_id: String,
    },

    /// Hazard definition has invalid radius, damage, or timing values.
    #[error("invalid hazard '{id}' in room '{room_id}': {reason}")]
    InvalidHazard {
        /// Hazard identifier.
        id: String,
        /// Parent room identifier.
        room_id: String,
        /// Validation failure explanation.
        reason: &'static str,
    },
}
