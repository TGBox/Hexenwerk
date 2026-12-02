//! Procedural retro SFX playback with optional `.ogg`/`.wav` file overrides.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, SpatialScale, Volume};
use bevy::prelude::*;

use crate::domain::audio_synth::{synthesize_sfx_wav, SfxId};
use crate::game::state::{StartupPhase, UserSettingsRes};

/// Plugin initializing synthesized/overridden sound assets and dispatching one-shot `PlaySfx` cues.
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySfx>()
            .add_systems(Startup, init_sfx_registry.in_set(StartupPhase::Registry))
            .add_systems(Update, dispatch_sfx_messages);
    }
}

/// Scales world meters before rodio's inverse-square falloff: full volume within ~4.5 m,
/// a quarter at ~9 m, barely audible beyond ~20 m.
const CREATURE_SPATIAL_SCALE: f32 = 0.22;

/// Where a sound is emitted from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SfxSource {
    /// Plain non-positional playback (UI, weapons, player).
    Global,
    /// Positional playback from a fixed world point.
    At(Vec3),
    /// Positional playback that follows a living entity while it plays.
    Attached(Entity),
}

/// One-shot sound effect event queued by combat, progression, portal, and UI systems.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlaySfx {
    /// Logical SFX identifier to play.
    pub id: SfxId,
    /// Per-trigger gain multiplier (`1.0` nominal).
    pub gain: f32,
    /// Emitter of the sound.
    pub source: SfxSource,
}

impl PlaySfx {
    /// Creates a `PlaySfx` message at nominal gain (`1.0`).
    #[must_use]
    pub const fn new(id: SfxId) -> Self {
        Self {
            id,
            gain: 1.0,
            source: SfxSource::Global,
        }
    }

    /// Creates a positional `PlaySfx` emitted from a fixed world point.
    #[must_use]
    pub const fn at(id: SfxId, position: Vec3) -> Self {
        Self {
            id,
            gain: 1.0,
            source: SfxSource::At(position),
        }
    }

    /// Creates a positional `PlaySfx` that follows `entity` while it plays.
    #[must_use]
    pub const fn attached(id: SfxId, entity: Entity) -> Self {
        Self {
            id,
            gain: 1.0,
            source: SfxSource::Attached(entity),
        }
    }

    /// Returns a copy with `gain` applied.
    #[must_use]
    pub const fn with_gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
}

/// Registry mapping each `SfxId` to a decoded Bevy `AudioSource` handle.
#[derive(Resource, Debug)]
pub struct SfxRegistry {
    handles: HashMap<SfxId, Handle<AudioSource>>,
}

fn find_override_sfx_bytes(key: &str) -> Option<Vec<u8>> {
    for ext in ["ogg", "wav"] {
        let rel = PathBuf::from(format!("assets/overrides/sfx/{key}.{ext}"));
        let abs = Path::new(env!("CARGO_MANIFEST_DIR")).join(&rel);
        for candidate in [rel, abs] {
            if candidate.exists() {
                if let Ok(bytes) = fs::read(&candidate) {
                    if !bytes.is_empty() {
                        return Some(bytes);
                    }
                }
            }
        }
    }
    None
}

fn init_sfx_registry(mut commands: Commands, mut audio_sources: ResMut<Assets<AudioSource>>) {
    let mut handles = HashMap::with_capacity(SfxId::ALL.len());
    for id in SfxId::ALL {
        let bytes = find_override_sfx_bytes(id.key()).unwrap_or_else(|| synthesize_sfx_wav(id));
        let handle = audio_sources.add(AudioSource {
            bytes: bytes.into(),
        });
        handles.insert(id, handle);
    }
    commands.insert_resource(SfxRegistry { handles });
}

fn next_unit_f32(state: &mut u64) -> f32 {
    if *state == 0 {
        *state = 0x5EED_CAFE_1234_5678;
    }
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let top = (*state >> 40) as u32;
    (top as f32) / ((1_u32 << 24) as f32)
}

fn dispatch_sfx_messages(
    mut commands: Commands,
    mut reader: MessageReader<PlaySfx>,
    registry: Option<Res<SfxRegistry>>,
    settings: Res<UserSettingsRes>,
    mut rng_state: Local<u64>,
) {
    let Some(registry) = registry else {
        reader.clear();
        return;
    };

    let master_sfx_gain = settings.0.effective_sfx_gain();
    for msg in reader.read() {
        let Some(handle) = registry.handles.get(&msg.id) else {
            continue;
        };
        let volume = (master_sfx_gain * msg.id.base_gain() * msg.gain).clamp(0.0, 1.0);
        if volume <= 0.0005 {
            continue;
        }

        let (min_pitch, max_pitch) = msg.id.pitch_jitter_range();
        let pitch = if (max_pitch - min_pitch).abs() > 1e-4 {
            min_pitch + next_unit_f32(&mut rng_state) * (max_pitch - min_pitch)
        } else {
            min_pitch
        };

        let settings = PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(volume))
            .with_speed(pitch);
        let spatial = settings
            .with_spatial(true)
            .with_spatial_scale(SpatialScale::new(CREATURE_SPATIAL_SCALE));
        match msg.source {
            SfxSource::Global => {
                commands.spawn((AudioPlayer::new(handle.clone()), settings));
            }
            SfxSource::At(position) => {
                commands.spawn((
                    AudioPlayer::new(handle.clone()),
                    spatial,
                    Transform::from_translation(position),
                ));
            }
            SfxSource::Attached(entity) => {
                let Ok(mut parent) = commands.get_entity(entity) else {
                    continue;
                };
                parent.with_child((
                    AudioPlayer::new(handle.clone()),
                    spatial,
                    Transform::from_xyz(0.0, 1.4, 0.0),
                ));
            }
        }
    }
}
