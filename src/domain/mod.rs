//! Pure Rust game domain models and deterministic simulation logic.
//!
//! This module intentionally avoids any dependency on Bevy so all rules,
//! level validation, and collision math can be unit-tested quickly.

pub mod audio_synth;
pub mod collision;
pub mod combat;
pub mod enemy;
pub mod error;
pub mod level;
pub mod modifiers;
pub mod music_synth;
pub mod persistence;
pub mod progression;
pub mod roguelite;
