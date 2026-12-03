//! Procedural retro SFX, adaptive music stems, sidechain ducking, and `.ogg`/`.wav` overrides.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackSettings, SpatialScale, Volume,
};
use bevy::prelude::*;

use crate::domain::audio_synth::{synthesize_sfx_wav, SfxId};
use crate::domain::music_synth::{synthesize_music_wav, MusicTrackId};
use crate::game::combat::CombatTarget;
use crate::game::player::PlayerMotor;
use crate::game::state::{
    ActiveRoom, AppState, BossHudState, PlayerCombat, StartupPhase, UserSettingsRes,
};

/// Plugin initializing synthesized/overridden audio assets, adaptive music layers, and `PlaySfx` cues.
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySfx>()
            .init_resource::<MusicMixState>()
            .add_systems(
                Startup,
                (init_sfx_registry, init_music_registry).in_set(StartupPhase::Registry),
            )
            .add_systems(
                Update,
                (
                    dispatch_sfx_messages,
                    update_adaptive_music,
                    update_world_ambience.run_if(in_state(AppState::Playing)),
                ),
            );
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

/// Registry mapping each `MusicTrackId` to its decoded looping `AudioSource` handle.
#[derive(Resource, Debug)]
pub struct MusicRegistry {
    pub handles: HashMap<MusicTrackId, Handle<AudioSource>>,
}

/// Marker tagging one of the four persistent looping adaptive music layer entities.
#[derive(Component, Debug, Clone, Copy)]
struct MusicLayer(MusicTrackId);

/// Live crossfade weights and sidechain ducking multiplier for adaptive music playback.
#[derive(Resource, Debug, Clone, Copy)]
pub struct MusicMixState {
    /// Current normalized blend weight (`0.0..=1.0`) per `MusicTrackId`.
    pub weights: [f32; 4],
    /// Sidechain ducking gain multiplier (`0.42..=1.0`) dipped on major SFX cues.
    pub duck_factor: f32,
}

impl Default for MusicMixState {
    fn default() -> Self {
        Self {
            weights: [1.0, 0.0, 0.0, 0.0],
            duck_factor: 1.0,
        }
    }
}

fn find_override_audio_bytes(subdir: &str, key: &str) -> Option<Vec<u8>> {
    for ext in ["ogg", "wav"] {
        let rel = PathBuf::from(format!("assets/overrides/{subdir}/{key}.{ext}"));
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
        let bytes =
            find_override_audio_bytes("sfx", id.key()).unwrap_or_else(|| synthesize_sfx_wav(id));
        let handle = audio_sources.add(AudioSource {
            bytes: bytes.into(),
        });
        handles.insert(id, handle);
    }
    commands.insert_resource(SfxRegistry { handles });
}

fn init_music_registry(mut commands: Commands, mut audio_sources: ResMut<Assets<AudioSource>>) {
    let mut handles = HashMap::with_capacity(MusicTrackId::ALL.len());
    for id in MusicTrackId::ALL {
        let bytes = find_override_audio_bytes("music", id.key())
            .unwrap_or_else(|| synthesize_music_wav(id));
        let handle = audio_sources.add(AudioSource {
            bytes: bytes.into(),
        });
        handles.insert(id, handle.clone());
        commands.spawn((
            MusicLayer(id),
            AudioPlayer::new(handle),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
        ));
    }
    commands.insert_resource(MusicRegistry { handles });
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

fn is_ducking_cue(id: SfxId) -> bool {
    matches!(
        id,
        SfxId::OverdriveActivate
            | SfxId::BossPhaseTwo
            | SfxId::VictoryFanfare
            | SfxId::WingSealUnlock
    )
}

fn dispatch_sfx_messages(
    mut commands: Commands,
    mut reader: MessageReader<PlaySfx>,
    registry: Option<Res<SfxRegistry>>,
    settings: Res<UserSettingsRes>,
    mut music_mix: ResMut<MusicMixState>,
    mut rng_state: Local<u64>,
) {
    let Some(registry) = registry else {
        reader.clear();
        return;
    };

    let master_sfx_gain = settings.0.effective_sfx_gain();
    for msg in reader.read() {
        if is_ducking_cue(msg.id) {
            music_mix.duck_factor = music_mix.duck_factor.min(0.42);
        }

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

#[allow(clippy::too_many_arguments)]
fn update_adaptive_music(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    active_room: Option<Res<ActiveRoom>>,
    boss_hud: Res<BossHudState>,
    player_combat: Res<PlayerCombat>,
    settings: Res<UserSettingsRes>,
    targets: Query<&CombatTarget>,
    mut mix: ResMut<MusicMixState>,
    mut sinks: Query<(&MusicLayer, &mut AudioSink)>,
) {
    let dt = time.delta_secs().min(0.1);
    let target_weights: [f32; 4] = match *state.get() {
        AppState::MainMenu | AppState::Settings | AppState::RunHistory | AppState::MetaAltar => {
            [0.72, 0.0, 0.0, 0.0]
        }
        AppState::Paused => [0.45, 0.0, 0.0, 0.0],
        AppState::RunReward | AppState::RunRoute | AppState::Victory | AppState::Defeated => {
            [0.55, 0.0, 0.0, 0.0]
        }
        AppState::Playing => {
            let has_active_enemy = targets.iter().any(|t| !t.respawns && t.is_active());
            let in_hub = active_room
                .as_ref()
                .is_some_and(|r| r.definition.id == "sanctuary_hub");
            let overdrive_weight = if player_combat.0.overdrive.is_active() {
                0.65
            } else {
                0.0
            };

            if boss_hud.active {
                [0.0, 0.0, 1.0, overdrive_weight]
            } else if has_active_enemy || !in_hub {
                [0.0, 1.0, 0.0, overdrive_weight]
            } else {
                [1.0, 0.0, 0.0, overdrive_weight]
            }
        }
    };

    let blend = (dt * 1.4).clamp(0.0, 1.0);
    for (w, target) in mix.weights.iter_mut().zip(target_weights) {
        *w += (target - *w) * blend;
    }
    mix.duck_factor = (mix.duck_factor + dt * 1.35).min(1.0);

    let music_gain = settings.0.effective_music_gain();
    for (layer, mut sink) in &mut sinks {
        let id = layer.0;
        let vol = (music_gain * id.base_gain() * mix.weights[id.index()] * mix.duck_factor)
            .clamp(0.0, 1.0);
        sink.set_volume(Volume::Linear(vol));
    }
}

#[derive(Default)]
struct AmbienceState {
    torch_timer: f32,
    portal_timer: f32,
    last_room_id: String,
    last_segment: Option<usize>,
}

fn update_world_ambience(
    time: Res<Time>,
    active_room: Option<Res<ActiveRoom>>,
    player_query: Query<&Transform, With<PlayerMotor>>,
    mut state: Local<AmbienceState>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let Some(room) = active_room else {
        return;
    };
    let Ok(player_tf) = player_query.single() else {
        return;
    };
    let p_pos = player_tf.translation;
    let dt = time.delta_secs().min(0.05);

    if state.last_room_id != room.definition.id {
        state.last_room_id = room.definition.id.clone();
        state.last_segment = None;
    }

    if room.floor_segments.len() > 1 {
        if let Some(seg) = room
            .floor_segments
            .iter()
            .find(|s| s.contains_xz(p_pos.x, p_pos.z))
        {
            if let Some(prev_seg) = state.last_segment {
                if prev_seg != seg.index {
                    sfx.write(PlaySfx::new(SfxId::ArchwayWhoosh));
                }
            }
            state.last_segment = Some(seg.index);
        }
    }

    state.torch_timer -= dt;
    if state.torch_timer <= 0.0 {
        state.torch_timer = 1.9;
        let nearest_torch = room
            .definition
            .lights
            .iter()
            .map(|l| Vec3::from_array(l.position))
            .filter(|pos| pos.distance(p_pos) <= 11.0)
            .min_by(|a, b| {
                a.distance_squared(p_pos)
                    .total_cmp(&b.distance_squared(p_pos))
            });
        if let Some(torch_pos) = nearest_torch {
            sfx.write(PlaySfx::at(SfxId::TorchCrackle, torch_pos));
        }
    }

    state.portal_timer -= dt;
    if state.portal_timer <= 0.0 {
        state.portal_timer = 3.1;
        let nearest_portal = room
            .definition
            .portals
            .iter()
            .map(|p| Vec3::from_array(p.position))
            .filter(|pos| pos.distance(p_pos) <= 10.0)
            .min_by(|a, b| {
                a.distance_squared(p_pos)
                    .total_cmp(&b.distance_squared(p_pos))
            });
        if let Some(portal_pos) = nearest_portal {
            sfx.write(PlaySfx::at(SfxId::PortalHum, portal_pos));
        }
    }
}
