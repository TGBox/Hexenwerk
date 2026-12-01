//! Deterministic procedural 16-bit PCM SFX synthesizer with WAV encoding.

use std::f32::consts::TAU;

/// Sample rate used for all procedurally generated retro sound effects.
pub const SAMPLE_RATE: u32 = 22_050;

/// Logical sound effect identifiers shared across combat, UI, progression, and `.ogg` overrides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SfxId {
    MeleeSwing,
    SpellCastBlue,
    SpellCastGreen,
    HitConfirm,
    EnemyDefeated,
    PlayerHurt,
    OverdriveActivate,
    ArtifactHeal,
    ArtifactShield,
    ArtifactFrostNova,
    ManaPickup,
    WingSealUnlock,
    WingSealPickup,
    PortalEnter,
    BossPhaseTwo,
    BossVolley,
    VictoryFanfare,
    UiClick,
}

impl SfxId {
    /// Complete ordered list of every synthesized gameplay and UI sound effect.
    pub const ALL: [Self; 18] = [
        Self::MeleeSwing,
        Self::SpellCastBlue,
        Self::SpellCastGreen,
        Self::HitConfirm,
        Self::EnemyDefeated,
        Self::PlayerHurt,
        Self::OverdriveActivate,
        Self::ArtifactHeal,
        Self::ArtifactShield,
        Self::ArtifactFrostNova,
        Self::ManaPickup,
        Self::WingSealUnlock,
        Self::WingSealPickup,
        Self::PortalEnter,
        Self::BossPhaseTwo,
        Self::BossVolley,
        Self::VictoryFanfare,
        Self::UiClick,
    ];

    /// Stable snake_case asset override stem checked under `assets/overrides/sfx/<key>.{ogg,wav}`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::MeleeSwing => "melee_swing",
            Self::SpellCastBlue => "spell_cast_blue",
            Self::SpellCastGreen => "spell_cast_green",
            Self::HitConfirm => "hit_confirm",
            Self::EnemyDefeated => "enemy_defeated",
            Self::PlayerHurt => "player_hurt",
            Self::OverdriveActivate => "overdrive_activate",
            Self::ArtifactHeal => "artifact_heal",
            Self::ArtifactShield => "artifact_shield",
            Self::ArtifactFrostNova => "artifact_frost_nova",
            Self::ManaPickup => "mana_pickup",
            Self::WingSealUnlock => "wing_seal_unlock",
            Self::WingSealPickup => "wing_seal_pickup",
            Self::PortalEnter => "portal_enter",
            Self::BossPhaseTwo => "boss_phase_two",
            Self::BossVolley => "boss_volley",
            Self::VictoryFanfare => "victory_fanfare",
            Self::UiClick => "ui_click",
        }
    }

    /// Relative mix gain balancing per-cue loudness before master/SFX sliders.
    #[must_use]
    pub const fn base_gain(self) -> f32 {
        match self {
            Self::UiClick => 0.42,
            Self::HitConfirm | Self::ManaPickup => 0.56,
            Self::MeleeSwing | Self::SpellCastBlue | Self::SpellCastGreen => 0.62,
            Self::EnemyDefeated | Self::PlayerHurt | Self::BossVolley => 0.68,
            Self::ArtifactHeal | Self::ArtifactShield | Self::ArtifactFrostNova => 0.72,
            Self::OverdriveActivate
            | Self::WingSealUnlock
            | Self::WingSealPickup
            | Self::PortalEnter
            | Self::BossPhaseTwo
            | Self::VictoryFanfare => 0.80,
        }
    }

    /// Allowed pitch playback variation `(min, max)` to prevent repetition fatigue on combat SFX.
    #[must_use]
    pub const fn pitch_jitter_range(self) -> (f32, f32) {
        match self {
            Self::VictoryFanfare | Self::WingSealUnlock | Self::WingSealPickup | Self::UiClick => {
                (1.0, 1.0)
            }
            _ => (0.94, 1.06),
        }
    }
}

fn det_noise(index: usize) -> f32 {
    let mut x = (index as u32).wrapping_mul(0x9E37_79B1) ^ 0xA5A5_5A5A;
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    let unit = (x & 0xFFFF) as f32 / 32_768.0 - 1.0;
    unit.clamp(-1.0, 1.0)
}

fn exp_decay(t: f32, attack: f32, decay: f32) -> f32 {
    let a = if attack > 1e-5 {
        (t / attack).clamp(0.0, 1.0)
    } else {
        1.0
    };
    a * (-t * decay).exp()
}

fn synthesize_sweep(
    duration_secs: f32,
    f_start: f32,
    f_end: f32,
    saw_mix: f32,
    noise_mix: f32,
) -> Vec<f32> {
    let count = (duration_secs * SAMPLE_RATE as f32).round() as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    for i in 0..count {
        let progress = i as f32 / count.max(1) as f32;
        let t = i as f32 * inv_sr;
        let freq = f_start + (f_end - f_start) * progress;
        phase = (phase + freq * inv_sr).fract();
        let sine = (phase * TAU).sin();
        let saw = 2.0 * phase - 1.0;
        let tone = sine * (1.0 - saw_mix) + saw * saw_mix;
        let sig = tone * (1.0 - noise_mix) + det_noise(i) * noise_mix;
        let env = exp_decay(t, 0.008, 6.5 / duration_secs.max(0.05));
        out.push(sig * env);
    }
    out
}

fn synthesize_arpeggio(notes_hz: &[f32], note_secs: f32, wave_square: f32) -> Vec<f32> {
    let note_samples = (note_secs * SAMPLE_RATE as f32).round() as usize;
    let total = notes_hz.len() * note_samples;
    let mut out = Vec::with_capacity(total);
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    for (note_idx, &freq) in notes_hz.iter().enumerate() {
        let mut phase = 0.0_f32;
        let tail_boost = if note_idx + 1 == notes_hz.len() {
            0.45
        } else {
            1.0
        };
        for i in 0..note_samples {
            let t = i as f32 * inv_sr;
            phase = (phase + freq * inv_sr).fract();
            let sine = (phase * TAU).sin();
            let sq = if phase < 0.5 { 1.0 } else { -1.0 };
            let tone = sine * (1.0 - wave_square) + sq * wave_square;
            let env = exp_decay(t, 0.006, (4.2 * tail_boost) / note_secs.max(0.04));
            out.push(tone * env);
        }
    }
    out
}

/// Synthesizes normalized mono floating-point samples in `-0.88..=0.88` for `id`.
#[must_use]
pub fn synthesize_sfx_samples(id: SfxId) -> Vec<f32> {
    let mut samples = match id {
        SfxId::MeleeSwing => synthesize_sweep(0.16, 360.0, 95.0, 0.25, 0.45),
        SfxId::SpellCastBlue => synthesize_sweep(0.22, 880.0, 320.0, 0.35, 0.12),
        SfxId::SpellCastGreen => synthesize_sweep(0.26, 290.0, 620.0, 0.55, 0.20),
        SfxId::HitConfirm => synthesize_sweep(0.10, 520.0, 170.0, 0.40, 0.30),
        SfxId::EnemyDefeated => synthesize_arpeggio(&[330.0, 220.0, 130.0], 0.09, 0.45),
        SfxId::PlayerHurt => synthesize_sweep(0.24, 190.0, 68.0, 0.50, 0.35),
        SfxId::OverdriveActivate => {
            synthesize_arpeggio(&[220.0, 330.0, 440.0, 660.0, 880.0], 0.08, 0.40)
        }
        SfxId::ArtifactHeal => synthesize_arpeggio(&[392.0, 493.88, 587.33, 783.99], 0.085, 0.12),
        SfxId::ArtifactShield => synthesize_arpeggio(&[261.63, 392.0, 523.25], 0.10, 0.30),
        SfxId::ArtifactFrostNova => synthesize_sweep(0.36, 1240.0, 180.0, 0.15, 0.52),
        SfxId::ManaPickup => synthesize_arpeggio(&[659.25, 987.77], 0.07, 0.15),
        SfxId::WingSealUnlock => synthesize_arpeggio(&[293.66, 440.0, 587.33, 880.0], 0.11, 0.22),
        SfxId::WingSealPickup => {
            synthesize_arpeggio(&[440.0, 554.37, 659.25, 880.0, 1108.73], 0.09, 0.18)
        }
        SfxId::PortalEnter => synthesize_sweep(0.38, 160.0, 740.0, 0.35, 0.18),
        SfxId::BossPhaseTwo => synthesize_arpeggio(&[146.83, 138.59, 110.0, 220.0], 0.12, 0.60),
        SfxId::BossVolley => synthesize_sweep(0.28, 420.0, 130.0, 0.60, 0.25),
        SfxId::VictoryFanfare => {
            synthesize_arpeggio(&[261.63, 329.63, 392.0, 523.25, 659.25, 783.99], 0.12, 0.25)
        }
        SfxId::UiClick => synthesize_sweep(0.055, 760.0, 520.0, 0.15, 0.05),
    };

    let peak = samples.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if peak > 1e-4 {
        let scale = 0.85 / peak;
        for s in &mut samples {
            *s = (*s * scale).clamp(-0.88, 0.88);
        }
    }
    samples
}

/// Encodes mono floating-point samples in `-1.0..=1.0` as a standard 44-byte RIFF/PCM16 WAV buffer.
#[must_use]
pub fn encode_wav_mono_i16(sample_rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 2;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);

    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&riff_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());

    for &sample in samples {
        let quantized = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        bytes.extend_from_slice(&quantized.to_le_bytes());
    }

    bytes
}

/// Convenience helper returning ready-to-decode RIFF/WAV bytes for `id`.
#[must_use]
pub fn synthesize_sfx_wav(id: SfxId) -> Vec<u8> {
    let samples = synthesize_sfx_samples(id);
    encode_wav_mono_i16(SAMPLE_RATE, &samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_sfx_keys_are_unique_and_synthesize_valid_wav_headers() {
        let mut keys = HashSet::new();
        for id in SfxId::ALL {
            assert!(keys.insert(id.key()), "duplicate SFX key {}", id.key());
            let samples = synthesize_sfx_samples(id);
            assert!(!samples.is_empty());
            assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 0.90));

            let wav = synthesize_sfx_wav(id);
            assert_eq!(wav.len(), 44 + samples.len() * 2);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(&wav[12..16], b"fmt ");
            assert_eq!(&wav[36..40], b"data");
        }
    }
}
