//! Procedural retro SFX playback with optional `.ogg`/`.wav` file overrides.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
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

/// One-shot sound effect event queued by combat, progression, portal, and UI systems.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlaySfx {
    /// Logical SFX identifier to play.
    pub id: SfxId,
    /// Per-trigger gain multiplier (`1.0` nominal).
    pub gain: f32,
}

impl PlaySfx {
    /// Creates a `PlaySfx` message at nominal gain (`1.0`).
    #[must_use]
    pub const fn new(id: SfxId) -> Self {
        Self { id, gain: 1.0 }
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

        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(volume))
                .with_speed(pitch),
        ));
    }
}
