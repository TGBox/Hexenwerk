//! Deterministic procedural 16-bit PCM adaptive music loop synthesizer.

use std::f32::consts::{PI, TAU};

use crate::domain::audio_synth::{encode_wav_mono_i16, SAMPLE_RATE};

/// Exact loop length in seconds (`16` beats at `120 BPM`).
pub const MUSIC_LOOP_SECS: usize = 8;
/// Exact sample count per synthesized music loop (`176_400` samples at `22_050 Hz`).
pub const MUSIC_LOOP_SAMPLES: usize = (SAMPLE_RATE as usize) * MUSIC_LOOP_SECS;
/// Beats per minute shared by combat, boss, and overdrive loops.
pub const MUSIC_BPM: f32 = 120.0;
/// Crossfade wrap length in samples ensuring click-free seamless looping.
const LOOP_WRAP_SAMPLES: usize = 1024;
/// Maximum normalized peak amplitude leaving generous headroom under `0 dBFS`.
const MAX_PEAK_AMPLITUDE: f32 = 0.72;

/// Adaptive music stems blended dynamically by gameplay context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MusicTrackId {
    /// Quiet cathedral organ drone, subterranean wind, and sparse Phrygian bells.
    Sanctuary = 0,
    /// Driving 120 BPM D-Phrygian gothic ostinato and war drums for combat.
    Combat = 1,
    /// Intense double-time boss confrontation loop with dissonant brass/organ chords.
    Boss = 2,
    /// Shimmering high-energy harmonic layer synced to 120 BPM for Tome-of-Overdrive.
    Overdrive = 3,
}

impl MusicTrackId {
    /// Ordered list of all adaptive music stems.
    pub const ALL: [Self; 4] = [Self::Sanctuary, Self::Combat, Self::Boss, Self::Overdrive];

    /// Override file stem under `assets/overrides/music/<key>.{ogg,wav}`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Sanctuary => "sanctuary",
            Self::Combat => "combat",
            Self::Boss => "boss",
            Self::Overdrive => "overdrive",
        }
    }

    /// Zero-based mix slot index.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Conservative headroom mix gain so music sits cleanly under combat SFX.
    #[must_use]
    pub const fn base_gain(self) -> f32 {
        match self {
            Self::Sanctuary => 0.42,
            Self::Combat => 0.38,
            Self::Boss => 0.44,
            Self::Overdrive => 0.34,
        }
    }
}

fn seeded_noise(idx: usize, seed: u32) -> f32 {
    let mut x = (idx as u32)
        .wrapping_mul(747_796_405)
        .wrapping_add(seed.wrapping_mul(2_891_336_453));
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277_803_737);
    let u = (x ^ (x >> 22)) as f32 / (u32::MAX as f32);
    u * 2.0 - 1.0
}

fn midi_to_hz(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

/// Generates raw 8-second loop samples at `SAMPLE_RATE` with seamless wrap-around and headroom.
#[must_use]
pub fn synthesize_music_samples(id: MusicTrackId) -> Vec<f32> {
    let total = MUSIC_LOOP_SAMPLES + LOOP_WRAP_SAMPLES;
    let inv_sr = 1.0 / (SAMPLE_RATE as f32);

    let mut raw = match id {
        MusicTrackId::Sanctuary => synth_sanctuary(total, inv_sr),
        MusicTrackId::Combat => synth_combat(total, inv_sr),
        MusicTrackId::Boss => synth_boss(total, inv_sr),
        MusicTrackId::Overdrive => synth_overdrive(total, inv_sr),
    };

    // Fold tail extension back onto the start with crossfade so loop seam is click-free.
    let mut out = raw[..MUSIC_LOOP_SAMPLES].to_vec();
    for i in 0..LOOP_WRAP_SAMPLES {
        let fade_in = i as f32 / (LOOP_WRAP_SAMPLES as f32);
        let fade_out = 1.0 - fade_in;
        let head = raw[i];
        let tail = raw[MUSIC_LOOP_SAMPLES + i];
        out[i] = head * fade_in + tail * fade_out;
    }
    raw.clear();

    // Soft-clip and normalize to conservative headroom (<= MAX_PEAK_AMPLITUDE).
    for s in &mut out {
        *s = (*s).tanh();
    }
    let peak = out.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if peak > 1e-4 {
        let scale = (MAX_PEAK_AMPLITUDE / peak).min(1.0);
        for s in &mut out {
            *s = (*s * scale).clamp(-MAX_PEAK_AMPLITUDE, MAX_PEAK_AMPLITUDE);
        }
    }
    out
}

/// Encodes an adaptive music stem as a 16-bit mono RIFF/WAV buffer.
#[must_use]
pub fn synthesize_music_wav(id: MusicTrackId) -> Vec<u8> {
    let samples = synthesize_music_samples(id);
    encode_wav_mono_i16(SAMPLE_RATE, &samples)
}

fn organ_voice(t: f32, freq: f32) -> f32 {
    let p = t * freq * TAU;
    0.55 * p.sin() + 0.25 * (2.0 * p).sin() + 0.12 * (3.0 * p).sin() + 0.08 * (4.0 * p).sin()
}

fn synth_sanctuary(total: usize, inv_sr: f32) -> Vec<f32> {
    // D2 = 73.42 Hz, A2 = 110.0 Hz, F3 = 174.61 Hz
    const D2: f32 = 73.42;
    const A2: f32 = 110.0;
    const F3: f32 = 174.61;
    // Sparse D-Phrygian chimes: (trigger_sec, hz)
    let bells: [(f32, f32); 4] = [
        (0.50, 293.66), // D4
        (2.50, 311.13), // Eb4
        (4.50, 220.00), // A3
        (6.50, 349.23), // F4
    ];

    let mut wind_lp = 0.0_f32;
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 * inv_sr;
        let breath = 0.65 + 0.35 * (TAU * (t / 4.0)).sin();
        let drone = organ_voice(t, D2) * 0.42
            + organ_voice(t, A2) * 0.26
            + (TAU * F3 * t).sin() * 0.14 * (0.5 + 0.5 * (TAU * (t / 8.0)).sin());

        let n = seeded_noise(i, 19);
        wind_lp += (n - wind_lp) * 0.025;
        let wind = wind_lp * (0.14 + 0.06 * (TAU * (t / 2.0)).cos());

        let mut bell = 0.0_f32;
        for &(start, hz) in &bells {
            let dt = t - start;
            if (0.0..2.2).contains(&dt) {
                let env = (1.0 - (-dt * 45.0).exp()) * (-dt * 1.9).exp();
                let shimmer = (TAU * hz * dt).sin() + 0.35 * (TAU * hz * 2.756 * dt).sin();
                bell += shimmer * env * 0.22;
            }
        }

        out.push(drone * breath * 0.52 + wind + bell);
    }
    out
}

fn synth_combat(total: usize, inv_sr: f32) -> Vec<f32> {
    // 120 BPM => 0.5 s per beat, 0.25 s per 8th note, 32 eighth-note steps across 8 seconds.
    let step_dur = 60.0 / (MUSIC_BPM * 2.0); // 0.25 s
                                             // D-Phrygian bass pattern (MIDI notes): D2(38), D2, Eb2(39), D2, C2(36), D2, A1(33), C2
    let bass_midi = [38.0_f32, 38.0, 39.0, 38.0, 36.0, 38.0, 33.0, 36.0];
    // Plucked dark harpsichord/clavinet arpeggio (MIDI): D4(62), F4(65), A4(69), Eb4(63), D4(62), Bb3(58), A3(57), C4(60)
    let arp_midi = [62.0_f32, 65.0, 69.0, 63.0, 62.0, 58.0, 57.0, 60.0];

    let mut hat_lp = 0.0_f32;
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 * inv_sr;
        let beat_t = t % 0.5;
        let step_idx = ((t / step_dur).floor() as usize) % 32;
        let step_t = t - (t / step_dur).floor() * step_dur;

        // War-drum kick on every beat
        let kick_freq = 48.0 + 78.0 * (-beat_t * 28.0).exp();
        let kick = (TAU * kick_freq * beat_t).sin() * (-beat_t * 10.5).exp() * 0.48;

        // Subtle off-beat metallic percussion
        let n = seeded_noise(i, 71);
        hat_lp += (n - hat_lp) * 0.35;
        let hat = if step_idx % 2 == 1 {
            (n - hat_lp) * (-step_t * 26.0).exp() * 0.14
        } else {
            0.0
        };

        // Bass ostinato
        let b_hz = midi_to_hz(bass_midi[(step_idx / 2) % bass_midi.len()]);
        let b_env = (-step_t * 5.2).exp() * (1.0 - (-step_t * 90.0).exp());
        let bass = ((TAU * b_hz * t).sin() + 0.45 * (TAU * b_hz * 2.0 * t).sin()) * b_env * 0.42;

        // Plucked minor harpsichord arp
        let a_hz = midi_to_hz(arp_midi[step_idx % arp_midi.len()]);
        let a_env = (-step_t * 9.0).exp() * (1.0 - (-step_t * 140.0).exp());
        let arp = ((TAU * a_hz * t).sin()
            + 0.5 * (TAU * a_hz * 2.0 * t).sin()
            + 0.25 * (TAU * a_hz * 3.0 * t).sin())
            * a_env
            * 0.24;

        // Subtle dark pad fifth
        let pad = (organ_voice(t, 73.42) + 0.6 * organ_voice(t, 110.0)) * 0.14;

        out.push(kick + hat + bass + arp + pad);
    }
    out
}

fn synth_boss(total: usize, inv_sr: f32) -> Vec<f32> {
    // 120 BPM, 16th-note pulse (0.125 s steps)
    let step16_dur = 60.0 / (MUSIC_BPM * 4.0);
    let arp_midi = [
        50.0_f32, 57.0, 58.0, 62.0, 63.0, 62.0, 58.0, 57.0, 50.0, 56.0, 62.0, 65.0, 63.0, 62.0,
        56.0, 55.0,
    ];

    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 * inv_sr;
        let beat_t = t % 0.5;
        let half_beat_t = t % 0.25;
        let bar_idx = ((t / 2.0).floor() as usize) % 4;
        let step_idx = ((t / step16_dur).floor() as usize) % 64;
        let step_t = t - (t / step16_dur).floor() * step16_dur;

        // Double-time heavy war drums
        let kick_freq = 44.0 + 95.0 * (-half_beat_t * 32.0).exp();
        let kick = (TAU * kick_freq * half_beat_t).sin() * (-half_beat_t * 12.0).exp() * 0.44;

        // Anvil clang on beats 2 & 4
        let is_backbeat = ((t / 0.5).floor() as usize) % 2 == 1;
        let anvil = if is_backbeat && beat_t < 0.25 {
            let ring = (TAU * 520.0 * beat_t).sin()
                + 0.6 * (TAU * 812.0 * beat_t).sin()
                + 0.4 * (TAU * 1190.0 * beat_t).sin();
            ring * (-beat_t * 18.0).exp() * 0.16
        } else {
            0.0
        };

        // Deep dissonant brass/organ chords changing per 2-second bar (D5 -> Eb5 -> G#dim -> A5)
        let (root_hz, fifth_hz) = match bar_idx {
            0 => (73.42, 110.0),  // D2 + A2
            1 => (77.78, 116.54), // Eb2 + Bb2
            2 => (69.30, 103.83), // C#2 + G#2
            _ => (65.41, 98.00),  // C2 + G2
        };
        let brass = (organ_voice(t, root_hz) * 0.55 + organ_voice(t, fifth_hz) * 0.45) * 0.34;

        // Driving 16th-note dark arpeggio
        let a_hz = midi_to_hz(arp_midi[step_idx % arp_midi.len()]);
        let a_env = (-step_t * 14.0).exp() * (1.0 - (-step_t * 180.0).exp());
        let arp = ((TAU * a_hz * t).sin() + 0.45 * (TAU * a_hz * 2.0 * t).sin()) * a_env * 0.22;

        out.push(kick + anvil + brass + arp);
    }
    out
}

fn synth_overdrive(total: usize, inv_sr: f32) -> Vec<f32> {
    // 120 BPM harmonic overdrive stem designed to layer cleanly over Combat/Boss
    let step8_dur = 60.0 / (MUSIC_BPM * 2.0);
    // D4(62), A4(69), D5(74), F5(77), E5(76), D5(74), A4(69), C5(72)
    let pulse_midi = [62.0_f32, 69.0, 74.0, 77.0, 76.0, 74.0, 69.0, 72.0];

    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 * inv_sr;
        let step_idx = ((t / step8_dur).floor() as usize) % 32;
        let step_t = t - (t / step8_dur).floor() * step8_dur;

        // Shimmering octave synth/choir swell
        let swell = 0.7 + 0.3 * (PI * t).sin().abs();
        let choir = ((TAU * 293.66 * t).sin() * 0.45
            + (TAU * 440.0 * t).sin() * 0.35
            + (TAU * 587.33 * t).sin() * 0.28)
            * swell
            * 0.30;

        // Crisp rhythmic 8th-note lead
        let p_hz = midi_to_hz(pulse_midi[step_idx % pulse_midi.len()]);
        let p_env = (-step_t * 10.0).exp() * (1.0 - (-step_t * 160.0).exp());
        let pulse = ((TAU * p_hz * t).sin() + 0.35 * (TAU * p_hz * 1.5 * t).sin()) * p_env * 0.36;

        out.push(choir + pulse);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_music_tracks_synthesize_valid_8s_seamless_wavs() {
        let mut keys = HashSet::new();
        for id in MusicTrackId::ALL {
            assert!(keys.insert(id.key()), "duplicate music key {}", id.key());

            let samples = synthesize_music_samples(id);
            assert_eq!(samples.len(), MUSIC_LOOP_SAMPLES);
            assert!(samples.iter().all(|s| s.is_finite()));

            let peak = samples.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
            assert!(peak > 0.15, "{id:?} track is unexpectedly quiet ({peak})");
            assert!(
                peak <= 0.75,
                "{id:?} peak {peak} exceeds headroom budget (<= 0.75)"
            );

            // Check loop wrap boundary continuity between last and first sample.
            let seam_jump = (samples[0] - samples[samples.len() - 1]).abs();
            assert!(
                seam_jump < 0.20,
                "{id:?} loop seam jump too large: {seam_jump}"
            );

            let wav = synthesize_music_wav(id);
            assert_eq!(wav.len(), 44 + MUSIC_LOOP_SAMPLES * 2);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(&wav[12..16], b"fmt ");
            assert_eq!(&wav[36..40], b"data");
        }
    }
}
