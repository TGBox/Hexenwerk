//! Deterministic procedural 16-bit PCM SFX synthesizer with WAV encoding.

use std::f32::consts::{PI, TAU};

use crate::domain::enemy::EnemyKind;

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
    AcolyteAlert,
    AcolyteWindup,
    AcolyteLurk,
    AcolyteDeath,
    WispAlert,
    WispWindup,
    WispLurk,
    WispDeath,
    GolemAlert,
    GolemWindup,
    GolemLurk,
    GolemDeath,
    BossAlert,
    BossWindup,
    BossLurk,
    BossDeath,
    AlchemistAlert,
    AlchemistWindup,
    AlchemistLurk,
    AlchemistDeath,
    ArchAlchemistAlert,
    ArchAlchemistWindup,
    ArchAlchemistLurk,
    ArchAlchemistDeath,
    ShadowAssassinAlert,
    ShadowAssassinWindup,
    ShadowAssassinLurk,
    ShadowAssassinDeath,
    RuneSummonerAlert,
    RuneSummonerWindup,
    RuneSummonerLurk,
    RuneSummonerDeath,
    AstralArchonAlert,
    AstralArchonWindup,
    AstralArchonLurk,
    AstralArchonDeath,
    FootstepStone,
    FootstepWood,
    FootstepRune,
    TorchCrackle,
    PortalHum,
    ArchwayWhoosh,
    DashWhoosh,
    PropShatter,
    HazardTrigger,
    SwitchActivate,
    ArtifactChrono,
    ArtifactPhase,
}

/// Creature vocalization moments shared by every enemy archetype.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnemyCue {
    /// The enemy has just noticed the player.
    Alert,
    /// Audible telegraph while an attack is winding up.
    Windup,
    /// Quiet idle presence (whispers, breathing, creaking) heard only up close.
    Lurk,
    /// Death cry.
    Death,
}

impl SfxId {
    /// Complete ordered list of every synthesized gameplay and UI sound effect.
    pub const ALL: [Self; 66] = [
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
        Self::AcolyteAlert,
        Self::AcolyteWindup,
        Self::AcolyteLurk,
        Self::AcolyteDeath,
        Self::WispAlert,
        Self::WispWindup,
        Self::WispLurk,
        Self::WispDeath,
        Self::GolemAlert,
        Self::GolemWindup,
        Self::GolemLurk,
        Self::GolemDeath,
        Self::BossAlert,
        Self::BossWindup,
        Self::BossLurk,
        Self::BossDeath,
        Self::AlchemistAlert,
        Self::AlchemistWindup,
        Self::AlchemistLurk,
        Self::AlchemistDeath,
        Self::ArchAlchemistAlert,
        Self::ArchAlchemistWindup,
        Self::ArchAlchemistLurk,
        Self::ArchAlchemistDeath,
        Self::ShadowAssassinAlert,
        Self::ShadowAssassinWindup,
        Self::ShadowAssassinLurk,
        Self::ShadowAssassinDeath,
        Self::RuneSummonerAlert,
        Self::RuneSummonerWindup,
        Self::RuneSummonerLurk,
        Self::RuneSummonerDeath,
        Self::AstralArchonAlert,
        Self::AstralArchonWindup,
        Self::AstralArchonLurk,
        Self::AstralArchonDeath,
        Self::FootstepStone,
        Self::FootstepWood,
        Self::FootstepRune,
        Self::TorchCrackle,
        Self::PortalHum,
        Self::ArchwayWhoosh,
        Self::DashWhoosh,
        Self::PropShatter,
        Self::HazardTrigger,
        Self::SwitchActivate,
        Self::ArtifactChrono,
        Self::ArtifactPhase,
    ];

    /// Maps an enemy archetype and vocalization moment to its creature sound.
    #[must_use]
    pub const fn creature(kind: EnemyKind, cue: EnemyCue) -> Self {
        match (kind, cue) {
            (EnemyKind::Acolyte, EnemyCue::Alert) => Self::AcolyteAlert,
            (EnemyKind::Acolyte, EnemyCue::Windup) => Self::AcolyteWindup,
            (EnemyKind::Acolyte, EnemyCue::Lurk) => Self::AcolyteLurk,
            (EnemyKind::Acolyte, EnemyCue::Death) => Self::AcolyteDeath,
            (EnemyKind::GargoyleWisp, EnemyCue::Alert) => Self::WispAlert,
            (EnemyKind::GargoyleWisp, EnemyCue::Windup) => Self::WispWindup,
            (EnemyKind::GargoyleWisp, EnemyCue::Lurk) => Self::WispLurk,
            (EnemyKind::GargoyleWisp, EnemyCue::Death) => Self::WispDeath,
            (EnemyKind::IronGolem, EnemyCue::Alert) => Self::GolemAlert,
            (EnemyKind::IronGolem, EnemyCue::Windup) => Self::GolemWindup,
            (EnemyKind::IronGolem, EnemyCue::Lurk) => Self::GolemLurk,
            (EnemyKind::IronGolem, EnemyCue::Death) => Self::GolemDeath,
            (EnemyKind::PlagueAlchemist, EnemyCue::Alert) => Self::AlchemistAlert,
            (EnemyKind::PlagueAlchemist, EnemyCue::Windup) => Self::AlchemistWindup,
            (EnemyKind::PlagueAlchemist, EnemyCue::Lurk) => Self::AlchemistLurk,
            (EnemyKind::PlagueAlchemist, EnemyCue::Death) => Self::AlchemistDeath,
            (EnemyKind::ShadowAssassin, EnemyCue::Alert) => Self::ShadowAssassinAlert,
            (EnemyKind::ShadowAssassin, EnemyCue::Windup) => Self::ShadowAssassinWindup,
            (EnemyKind::ShadowAssassin, EnemyCue::Lurk) => Self::ShadowAssassinLurk,
            (EnemyKind::ShadowAssassin, EnemyCue::Death) => Self::ShadowAssassinDeath,
            (EnemyKind::RuneSummoner, EnemyCue::Alert) => Self::RuneSummonerAlert,
            (EnemyKind::RuneSummoner, EnemyCue::Windup) => Self::RuneSummonerWindup,
            (EnemyKind::RuneSummoner, EnemyCue::Lurk) => Self::RuneSummonerLurk,
            (EnemyKind::RuneSummoner, EnemyCue::Death) => Self::RuneSummonerDeath,
            (EnemyKind::SanctuaryBoss, EnemyCue::Alert) => Self::BossAlert,
            (EnemyKind::SanctuaryBoss, EnemyCue::Windup) => Self::BossWindup,
            (EnemyKind::SanctuaryBoss, EnemyCue::Lurk) => Self::BossLurk,
            (EnemyKind::SanctuaryBoss, EnemyCue::Death) => Self::BossDeath,
            (EnemyKind::ArchAlchemist, EnemyCue::Alert) => Self::ArchAlchemistAlert,
            (EnemyKind::ArchAlchemist, EnemyCue::Windup) => Self::ArchAlchemistWindup,
            (EnemyKind::ArchAlchemist, EnemyCue::Lurk) => Self::ArchAlchemistLurk,
            (EnemyKind::ArchAlchemist, EnemyCue::Death) => Self::ArchAlchemistDeath,
            (EnemyKind::AstralArchon, EnemyCue::Alert) => Self::AstralArchonAlert,
            (EnemyKind::AstralArchon, EnemyCue::Windup) => Self::AstralArchonWindup,
            (EnemyKind::AstralArchon, EnemyCue::Lurk) => Self::AstralArchonLurk,
            (EnemyKind::AstralArchon, EnemyCue::Death) => Self::AstralArchonDeath,
        }
    }

    /// Returns true for creature vocalizations (played positionally from the enemy).
    #[must_use]
    pub const fn is_creature(self) -> bool {
        matches!(
            self,
            Self::AcolyteAlert
                | Self::AcolyteWindup
                | Self::AcolyteLurk
                | Self::AcolyteDeath
                | Self::WispAlert
                | Self::WispWindup
                | Self::WispLurk
                | Self::WispDeath
                | Self::GolemAlert
                | Self::GolemWindup
                | Self::GolemLurk
                | Self::GolemDeath
                | Self::BossAlert
                | Self::BossWindup
                | Self::BossLurk
                | Self::BossDeath
                | Self::AlchemistAlert
                | Self::AlchemistWindup
                | Self::AlchemistLurk
                | Self::AlchemistDeath
                | Self::ArchAlchemistAlert
                | Self::ArchAlchemistWindup
                | Self::ArchAlchemistLurk
                | Self::ArchAlchemistDeath
                | Self::ShadowAssassinAlert
                | Self::ShadowAssassinWindup
                | Self::ShadowAssassinLurk
                | Self::ShadowAssassinDeath
                | Self::RuneSummonerAlert
                | Self::RuneSummonerWindup
                | Self::RuneSummonerLurk
                | Self::RuneSummonerDeath
                | Self::AstralArchonAlert
                | Self::AstralArchonWindup
                | Self::AstralArchonLurk
                | Self::AstralArchonDeath
        )
    }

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
            Self::AcolyteAlert => "acolyte_alert",
            Self::AcolyteWindup => "acolyte_windup",
            Self::AcolyteLurk => "acolyte_lurk",
            Self::AcolyteDeath => "acolyte_death",
            Self::WispAlert => "wisp_alert",
            Self::WispWindup => "wisp_windup",
            Self::WispLurk => "wisp_lurk",
            Self::WispDeath => "wisp_death",
            Self::GolemAlert => "golem_alert",
            Self::GolemWindup => "golem_windup",
            Self::GolemLurk => "golem_lurk",
            Self::GolemDeath => "golem_death",
            Self::BossAlert => "boss_alert",
            Self::BossWindup => "boss_windup",
            Self::BossLurk => "boss_lurk",
            Self::BossDeath => "boss_death",
            Self::AlchemistAlert => "alchemist_alert",
            Self::AlchemistWindup => "alchemist_windup",
            Self::AlchemistLurk => "alchemist_lurk",
            Self::AlchemistDeath => "alchemist_death",
            Self::ArchAlchemistAlert => "arch_alchemist_alert",
            Self::ArchAlchemistWindup => "arch_alchemist_windup",
            Self::ArchAlchemistLurk => "arch_alchemist_lurk",
            Self::ArchAlchemistDeath => "arch_alchemist_death",
            Self::ShadowAssassinAlert => "shadow_assassin_alert",
            Self::ShadowAssassinWindup => "shadow_assassin_windup",
            Self::ShadowAssassinLurk => "shadow_assassin_lurk",
            Self::ShadowAssassinDeath => "shadow_assassin_death",
            Self::RuneSummonerAlert => "rune_summoner_alert",
            Self::RuneSummonerWindup => "rune_summoner_windup",
            Self::RuneSummonerLurk => "rune_summoner_lurk",
            Self::RuneSummonerDeath => "rune_summoner_death",
            Self::AstralArchonAlert => "astral_archon_alert",
            Self::AstralArchonWindup => "astral_archon_windup",
            Self::AstralArchonLurk => "astral_archon_lurk",
            Self::AstralArchonDeath => "astral_archon_death",
            Self::FootstepStone => "footstep_stone",
            Self::FootstepWood => "footstep_wood",
            Self::FootstepRune => "footstep_rune",
            Self::TorchCrackle => "torch_crackle",
            Self::PortalHum => "portal_hum",
            Self::ArchwayWhoosh => "archway_whoosh",
            Self::DashWhoosh => "dash_whoosh",
            Self::PropShatter => "prop_shatter",
            Self::HazardTrigger => "hazard_trigger",
            Self::SwitchActivate => "switch_activate",
            Self::ArtifactChrono => "artifact_chrono",
            Self::ArtifactPhase => "artifact_phase",
        }
    }

    /// Relative mix gain balancing per-cue loudness before master/SFX sliders.
    #[must_use]
    pub const fn base_gain(self) -> f32 {
        match self {
            Self::TorchCrackle => 0.28,
            Self::PortalHum => 0.30,
            Self::FootstepStone | Self::FootstepWood | Self::FootstepRune => 0.34,
            Self::ArchwayWhoosh => 0.48,
            Self::UiClick => 0.42,
            Self::HitConfirm | Self::ManaPickup => 0.56,
            Self::MeleeSwing | Self::SpellCastBlue | Self::SpellCastGreen | Self::DashWhoosh => {
                0.62
            }
            Self::EnemyDefeated
            | Self::PlayerHurt
            | Self::BossVolley
            | Self::PropShatter
            | Self::HazardTrigger => 0.68,
            Self::ArtifactHeal
            | Self::ArtifactShield
            | Self::ArtifactFrostNova
            | Self::ArtifactChrono
            | Self::ArtifactPhase
            | Self::SwitchActivate => 0.72,
            Self::OverdriveActivate
            | Self::WingSealUnlock
            | Self::WingSealPickup
            | Self::PortalEnter
            | Self::BossPhaseTwo
            | Self::VictoryFanfare => 0.80,
            Self::AcolyteLurk
            | Self::WispLurk
            | Self::GolemLurk
            | Self::BossLurk
            | Self::AlchemistLurk
            | Self::ArchAlchemistLurk
            | Self::ShadowAssassinLurk
            | Self::RuneSummonerLurk
            | Self::AstralArchonLurk => 0.60,
            Self::AcolyteWindup
            | Self::WispWindup
            | Self::GolemWindup
            | Self::BossWindup
            | Self::AlchemistWindup
            | Self::ArchAlchemistWindup
            | Self::ShadowAssassinWindup
            | Self::RuneSummonerWindup
            | Self::AstralArchonWindup => 0.74,
            Self::AcolyteAlert
            | Self::WispAlert
            | Self::GolemAlert
            | Self::BossAlert
            | Self::AlchemistAlert
            | Self::ArchAlchemistAlert
            | Self::ShadowAssassinAlert
            | Self::RuneSummonerAlert
            | Self::AstralArchonAlert
            | Self::AcolyteDeath
            | Self::WispDeath
            | Self::GolemDeath
            | Self::BossDeath
            | Self::AlchemistDeath
            | Self::ArchAlchemistDeath
            | Self::ShadowAssassinDeath
            | Self::RuneSummonerDeath
            | Self::AstralArchonDeath => 0.88,
        }
    }

    /// Allowed pitch playback variation `(min, max)` to prevent repetition fatigue on combat SFX.
    #[must_use]
    pub const fn pitch_jitter_range(self) -> (f32, f32) {
        match self {
            Self::VictoryFanfare | Self::WingSealUnlock | Self::WingSealPickup | Self::UiClick => {
                (1.0, 1.0)
            }
            _ if self.is_creature() => (0.86, 1.10),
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

/// RBJ band-pass biquad (constant 0 dB peak gain) whose centre may move per sample.
#[derive(Debug, Clone, Copy, Default)]
struct BandPass {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BandPass {
    fn process(&mut self, x: f32, freq: f32, q: f32) -> f32 {
        let f = freq.clamp(20.0, SAMPLE_RATE as f32 * 0.45);
        let w0 = TAU * f / SAMPLE_RATE as f32;
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let b0 = alpha / a0;
        let b2 = -alpha / a0;
        let a1 = -2.0 * w0.cos() / a0;
        let a2 = (1.0 - alpha) / a0;
        let y = b0 * x + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn seeded_noise(i: usize, seed: u32) -> f32 {
    det_noise(i.wrapping_mul(3).wrapping_add(seed as usize * 7_919))
}

fn sample_count(duration_secs: f32) -> usize {
    (duration_secs * SAMPLE_RATE as f32).round() as usize
}

/// Fade-in/fade-out window keeping creature cues free of clicks.
fn edge_env(i: usize, count: usize, fade_in: f32, fade_out: f32) -> f32 {
    let t = i as f32 / SAMPLE_RATE as f32;
    let remaining = (count.saturating_sub(i)) as f32 / SAMPLE_RATE as f32;
    let a = (t / fade_in.max(1e-3)).min(1.0);
    let r = (remaining / fade_out.max(1e-3)).min(1.0);
    a * r
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Sums `b * gain_b` into `a`, extending `a` when `b` is longer.
fn mix_into(mut a: Vec<f32>, b: &[f32], gain_b: f32) -> Vec<f32> {
    if b.len() > a.len() {
        a.resize(b.len(), 0.0);
    }
    for (dst, &src) in a.iter_mut().zip(b) {
        *dst += src * gain_b;
    }
    a
}

/// Breathy whispered "syllables": noise shaped by drifting vocal formants.
fn synthesize_whisper(
    duration_secs: f32,
    syllable_hz: f32,
    formants: &[f32],
    seed: u32,
) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let mut f1 = BandPass::default();
    let mut f2 = BandPass::default();
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    let n_formants = formants.len().max(1);
    for i in 0..count {
        let t = i as f32 * inv_sr;
        let syl = t * syllable_hz;
        let idx = syl.floor() as usize;
        let frac = syl.fract();
        let from = formants.get(idx % n_formants).copied().unwrap_or(900.0);
        let to = formants
            .get((idx + 1) % n_formants)
            .copied()
            .unwrap_or(900.0);
        let freq = from + (to - from) * smoothstep(frac * 1.6);
        let noise = seeded_noise(i, seed);
        let voiced = f1.process(noise, freq, 5.0) + 0.55 * f2.process(noise, freq * 2.4, 7.0);
        let accent = 0.45 + 0.55 * (seeded_noise(idx, seed ^ 0x51).abs());
        let syllable_env = (frac * PI).sin().powf(1.4) * accent;
        out.push(voiced * syllable_env * edge_env(i, count, 0.04, 0.18));
    }
    out
}

/// Low, rough throat/engine growl with irregular pitch and vocal-fry amplitude.
fn synthesize_growl(
    duration_secs: f32,
    f_start: f32,
    f_end: f32,
    roughness: f32,
    metallic: bool,
    seed: u32,
) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut wobble = 0.0_f32;
    let mut breath = BandPass::default();
    for i in 0..count {
        let t = i as f32 * inv_sr;
        let p = i as f32 / count.max(1) as f32;
        wobble += (seeded_noise(i, seed) - wobble) * 0.0015;
        let freq =
            (f_start + (f_end - f_start) * p) * (1.0 + 0.05 * (t * 4.7 * TAU).sin() + 0.4 * wobble);
        phase = (phase + freq * inv_sr).fract();
        let saw = 2.0 * phase - 1.0;
        let fry_rate = 23.0 + 9.0 * (t * 1.3 * TAU).sin();
        let fry = 1.0 - roughness * 0.5 * (1.0 + (t * fry_rate * TAU).sin());
        let mut s = saw * fry;
        if metallic {
            let decay = (-t * 2.2).exp();
            s += 0.35
                * decay
                * ((t * freq * 2.76 * TAU).sin() + 0.7 * (t * freq * 5.41 * TAU).sin())
                + 0.22 * (t * freq * 8.93 * TAU).sin() * fry;
        }
        let cutoff = 0.05 + 0.06 * (1.0 - p);
        lp += (s - lp) * cutoff;
        let air = breath.process(seeded_noise(i, seed ^ 0x77), 420.0, 2.0) * 0.6;
        let env = edge_env(i, count, duration_secs * 0.12, duration_secs * 0.35);
        out.push((lp * 2.2 + air) * env);
    }
    out
}

/// Shrill multi-voice screech rising to `f_peak` then collapsing toward `f_end`.
fn synthesize_screech(
    duration_secs: f32,
    f_start: f32,
    f_peak: f32,
    f_end: f32,
    seed: u32,
) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    let mut phases = [0.0_f32; 3];
    let detune = [1.0, 1.017, 0.981];
    let mut throat = BandPass::default();
    for i in 0..count {
        let t = i as f32 * inv_sr;
        let p = i as f32 / count.max(1) as f32;
        let contour = if p < 0.2 {
            f_start + (f_peak - f_start) * smoothstep(p / 0.2)
        } else {
            f_peak + (f_end - f_peak) * smoothstep((p - 0.2) / 0.8)
        };
        let vibrato = 1.0 + 0.06 * (t * 11.0 * TAU).sin() + 0.03 * seeded_noise(i / 64, seed);
        let mut tone = 0.0;
        for (ph, d) in phases.iter_mut().zip(detune) {
            *ph = (*ph + contour * vibrato * d * inv_sr).fract();
            tone += 2.0 * *ph - 1.0;
        }
        tone /= 3.0;
        let rasp = throat.process(seeded_noise(i, seed), contour * 2.5, 3.0);
        let ring = 0.72 + 0.28 * (t * 71.0 * TAU).sin();
        let env = edge_env(i, count, 0.015, duration_secs * 0.45);
        out.push((tone * 0.7 + rasp * 0.9) * ring * env);
    }
    out
}

/// Sharp rising inhale ending in an abrupt catch ("hhhhk") used as an attack telegraph.
fn synthesize_inhale(duration_secs: f32, f_start: f32, f_end: f32, seed: u32) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let mut bp = BandPass::default();
    let mut bp2 = BandPass::default();
    for i in 0..count {
        let p = i as f32 / count.max(1) as f32;
        let freq = f_start + (f_end - f_start) * p * p;
        let n = seeded_noise(i, seed);
        let s = bp.process(n, freq, 3.5) + 0.4 * bp2.process(n, freq * 1.9, 6.0);
        let swell = p.powf(1.8);
        out.push(s * swell * edge_env(i, count, 0.02, 0.012));
    }
    out
}

/// Sparse fire/ember crackle over a fluttering hiss whose intensity follows `rise`.
fn synthesize_crackle(duration_secs: f32, rise: bool, seed: u32) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let mut hiss = BandPass::default();
    let mut pop = BandPass::default();
    let mut impulse = 0.0_f32;
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    for i in 0..count {
        let t = i as f32 * inv_sr;
        let p = i as f32 / count.max(1) as f32;
        let density = if rise { 0.985 - 0.03 * p } else { 0.992 };
        if seeded_noise(i, seed ^ 0xC3) > density {
            impulse = seeded_noise(i, seed ^ 0x19).signum();
        }
        impulse *= 0.94;
        let crack = pop.process(impulse, 2_400.0, 4.0) * 2.0;
        let flutter = 0.55 + 0.45 * (t * 17.0 * TAU).sin();
        let hiss_freq = if rise { 1_200.0 + 3_000.0 * p } else { 1_800.0 };
        let air = hiss.process(seeded_noise(i, seed), hiss_freq, 1.5)
            * flutter
            * if rise { 0.4 + p } else { 0.45 };
        out.push((crack + air) * edge_env(i, count, 0.03, 0.08));
    }
    out
}

/// Metallic collapse: struck inharmonic resonators over a sub-bass thud.
fn synthesize_metal_crash(duration_secs: f32, seed: u32) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let modes = [
        (318.0, 28.0),
        (873.0, 34.0),
        (1_447.0, 40.0),
        (2_911.0, 45.0),
    ];
    let mut res = [BandPass::default(); 4];
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    let mut thud_phase = 0.0_f32;
    for i in 0..count {
        let t = i as f32 * inv_sr;
        let excite = seeded_noise(i, seed) * (-t * 9.0).exp();
        let rattle = if (t * 13.0).fract() < 0.05 && t < duration_secs * 0.6 {
            seeded_noise(i, seed ^ 0x2D) * 0.5
        } else {
            0.0
        };
        let mut ring = 0.0;
        for (r, (f, q)) in res.iter_mut().zip(modes) {
            ring += r.process(excite + rattle, f, q);
        }
        let thud_freq = 70.0 * (-t * 3.0).exp() + 32.0;
        thud_phase = (thud_phase + thud_freq * inv_sr).fract();
        let thud = (thud_phase * TAU).sin() * (-t * 5.0).exp();
        out.push((ring * 3.0 + thud * 0.9) * edge_env(i, count, 0.003, duration_secs * 0.4));
    }
    out
}

/// Breaking, gurgling death wail sliding from `f_start` to `f_end`.
fn synthesize_wail(duration_secs: f32, f_start: f32, f_end: f32, seed: u32) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let mut out = Vec::with_capacity(count);
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    let mut phase = 0.0_f32;
    let mut formant = BandPass::default();
    let mut formant2 = BandPass::default();
    for i in 0..count {
        let t = i as f32 * inv_sr;
        let p = i as f32 / count.max(1) as f32;
        let freq = (f_start + (f_end - f_start) * smoothstep(p))
            * (1.0 + 0.08 * (t * 5.5 * TAU).sin() * (1.0 - p));
        phase = (phase + freq * inv_sr).fract();
        let voice = (2.0 * phase - 1.0) * 0.6 + (phase * TAU).sin() * 0.4;
        let breaking = 1.0 - 0.7 * p * (0.5 + 0.5 * (t * 19.0 * TAU).sin());
        let gurgle = seeded_noise(i, seed) * 0.35 * p;
        let src = voice * breaking + gurgle;
        let vowel = formant.process(src, 780.0 - 300.0 * p, 4.0)
            + 0.6 * formant2.process(src, 1_150.0, 5.0);
        out.push(vowel * edge_env(i, count, 0.02, duration_secs * 0.5));
    }
    out
}

fn synthesize_drone(duration_secs: f32, freq: f32, seed: u32) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    (0..count)
        .map(|i| {
            let t = i as f32 * inv_sr;
            let beat = (t * freq * TAU).sin()
                + 0.8 * (t * freq * 1.006 * TAU).sin()
                + 0.3 * (t * freq * 0.5 * TAU).sin();
            let tremolo = 0.7 + 0.3 * (t * 3.1 * TAU + seed as f32).sin();
            beat * tremolo * edge_env(i, count, duration_secs * 0.3, duration_secs * 0.35)
        })
        .collect()
}

fn synthesize_creature(id: SfxId) -> Vec<f32> {
    match id {
        SfxId::AcolyteAlert => mix_into(
            synthesize_whisper(
                1.15,
                7.5,
                &[720.0, 1_250.0, 380.0, 2_300.0, 900.0, 520.0],
                11,
            ),
            &synthesize_drone(1.15, 73.0, 3),
            0.18,
        ),
        SfxId::AcolyteWindup => synthesize_inhale(0.42, 450.0, 2_600.0, 13),
        SfxId::AcolyteLurk => synthesize_whisper(0.95, 9.5, &[1_900.0, 650.0, 1_400.0, 420.0], 17),
        SfxId::AcolyteDeath => mix_into(
            synthesize_wail(0.95, 430.0, 120.0, 19),
            &synthesize_whisper(0.95, 14.0, &[600.0, 1_800.0], 23),
            0.35,
        ),
        SfxId::WispAlert => synthesize_screech(0.72, 820.0, 1_550.0, 560.0, 29),
        SfxId::WispWindup => synthesize_crackle(0.32, true, 31),
        SfxId::WispLurk => synthesize_crackle(0.85, false, 37),
        SfxId::WispDeath => mix_into(
            synthesize_screech(0.85, 1_300.0, 1_450.0, 180.0, 41),
            &synthesize_crackle(0.85, false, 43),
            0.6,
        ),
        SfxId::GolemAlert => synthesize_growl(1.35, 52.0, 38.0, 0.65, true, 47),
        SfxId::GolemWindup => synthesize_growl(0.55, 38.0, 74.0, 0.85, true, 53),
        SfxId::GolemLurk => synthesize_growl(0.9, 34.0, 30.0, 0.95, true, 59),
        SfxId::GolemDeath => mix_into(
            synthesize_metal_crash(1.45, 61),
            &synthesize_growl(1.45, 48.0, 22.0, 0.8, true, 67),
            0.55,
        ),
        SfxId::BossAlert => mix_into(
            mix_into(
                synthesize_growl(1.9, 55.0, 46.0, 0.55, false, 71),
                &synthesize_whisper(1.9, 6.0, &[650.0, 1_100.0, 420.0, 2_100.0], 73),
                0.75,
            ),
            &synthesize_drone(1.9, 41.0, 5),
            0.3,
        ),
        SfxId::BossWindup => mix_into(
            synthesize_growl(0.5, 50.0, 115.0, 0.4, false, 79),
            &synthesize_inhale(0.5, 300.0, 1_900.0, 83),
            0.8,
        ),
        SfxId::BossLurk => mix_into(
            synthesize_drone(1.5, 46.0, 7),
            &synthesize_whisper(1.5, 5.0, &[500.0, 1_600.0, 900.0], 89),
            0.55,
        ),
        SfxId::BossDeath => mix_into(
            synthesize_wail(2.3, 310.0, 55.0, 97),
            &synthesize_metal_crash(2.3, 101),
            0.5,
        ),
        SfxId::AlchemistAlert => mix_into(
            synthesize_whisper(0.95, 10.5, &[610.0, 1_120.0, 1_780.0, 480.0], 103),
            &synthesize_crackle(0.95, false, 107),
            0.45,
        ),
        SfxId::AlchemistWindup => mix_into(
            synthesize_inhale(0.42, 540.0, 2_250.0, 109),
            &synthesize_crackle(0.42, true, 113),
            0.4,
        ),
        SfxId::AlchemistLurk => mix_into(
            synthesize_crackle(0.85, false, 127),
            &synthesize_whisper(0.85, 8.0, &[880.0, 1_450.0], 131),
            0.55,
        ),
        SfxId::AlchemistDeath => mix_into(
            synthesize_wail(1.15, 510.0, 145.0, 137),
            &synthesize_crackle(1.15, true, 139),
            0.55,
        ),
        SfxId::ArchAlchemistAlert => mix_into(
            synthesize_growl(1.65, 68.0, 52.0, 0.50, false, 149),
            &synthesize_drone(1.65, 58.0, 151),
            0.55,
        ),
        SfxId::ArchAlchemistWindup => mix_into(
            synthesize_growl(0.48, 62.0, 130.0, 0.45, false, 157),
            &synthesize_crackle(0.48, true, 163),
            0.65,
        ),
        SfxId::ArchAlchemistLurk => mix_into(
            synthesize_drone(1.35, 54.0, 167),
            &synthesize_crackle(1.35, false, 173),
            0.45,
        ),
        SfxId::ArchAlchemistDeath => mix_into(
            synthesize_wail(2.05, 360.0, 72.0, 179),
            &synthesize_metal_crash(2.05, 181),
            0.6,
        ),
        SfxId::ShadowAssassinAlert => mix_into(
            synthesize_whisper(0.65, 16.0, &[1_200.0, 2_100.0], 191),
            &synthesize_sweep(0.45, 920.0, 310.0, 0.35, 0.25),
            0.55,
        ),
        SfxId::ShadowAssassinWindup => mix_into(
            synthesize_sweep(0.32, 420.0, 1_150.0, 0.45, 0.30),
            &synthesize_crackle(0.32, true, 193),
            0.35,
        ),
        SfxId::ShadowAssassinLurk => synthesize_whisper(0.80, 10.0, &[1_050.0, 1_800.0], 197),
        SfxId::ShadowAssassinDeath => mix_into(
            synthesize_wail(0.85, 680.0, 180.0, 199),
            &synthesize_whisper(0.85, 14.0, &[740.0, 1_400.0], 211),
            0.45,
        ),
        SfxId::RuneSummonerAlert => mix_into(
            synthesize_drone(1.10, 118.0, 223),
            &synthesize_arpeggio(&[293.66, 369.99, 440.0], 0.14, 0.15),
            0.55,
        ),
        SfxId::RuneSummonerWindup => mix_into(
            synthesize_sweep(0.44, 240.0, 680.0, 0.30, 0.15),
            &synthesize_drone(0.44, 150.0, 227),
            0.50,
        ),
        SfxId::RuneSummonerLurk => mix_into(
            synthesize_drone(1.15, 102.0, 229),
            &synthesize_whisper(1.15, 6.0, &[660.0, 1_120.0], 233),
            0.45,
        ),
        SfxId::RuneSummonerDeath => mix_into(
            synthesize_wail(1.25, 480.0, 110.0, 239),
            &synthesize_crackle(1.25, false, 241),
            0.45,
        ),
        SfxId::AstralArchonAlert => mix_into(
            synthesize_drone(1.75, 74.0, 251),
            &synthesize_arpeggio(&[220.0, 329.63, 493.88, 659.25], 0.18, 0.20),
            0.60,
        ),
        SfxId::AstralArchonWindup => mix_into(
            synthesize_sweep(0.48, 280.0, 960.0, 0.40, 0.20),
            &synthesize_crackle(0.48, true, 257),
            0.45,
        ),
        SfxId::AstralArchonLurk => mix_into(
            synthesize_drone(1.40, 82.0, 263),
            &synthesize_whisper(1.40, 5.0, &[540.0, 980.0], 269),
            0.50,
        ),
        SfxId::AstralArchonDeath => mix_into(
            synthesize_wail(2.10, 520.0, 64.0, 271),
            &synthesize_metal_crash(2.10, 277),
            0.55,
        ),
        _ => Vec::new(),
    }
}

/// Dull, wet body-fall thud replacing the old cheerful defeat arpeggio.
fn synthesize_body_fall(duration_secs: f32, seed: u32) -> Vec<f32> {
    let count = sample_count(duration_secs);
    let inv_sr = 1.0 / SAMPLE_RATE as f32;
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    (0..count)
        .map(|i| {
            let t = i as f32 * inv_sr;
            let freq = 110.0 * (-t * 7.0).exp() + 38.0;
            phase = (phase + freq * inv_sr).fract();
            lp += (seeded_noise(i, seed) - lp) * 0.08;
            let body = (phase * TAU).sin() * (-t * 9.0).exp();
            (body + lp * 1.4 * (-t * 14.0).exp()) * edge_env(i, count, 0.002, 0.05)
        })
        .collect()
}

/// Synthesizes normalized mono floating-point samples in `-0.88..=0.88` for `id`.
#[must_use]
pub fn synthesize_sfx_samples(id: SfxId) -> Vec<f32> {
    let mut samples = match id {
        SfxId::MeleeSwing => synthesize_sweep(0.16, 360.0, 95.0, 0.25, 0.45),
        SfxId::SpellCastBlue => synthesize_sweep(0.22, 880.0, 320.0, 0.35, 0.12),
        SfxId::SpellCastGreen => synthesize_sweep(0.26, 290.0, 620.0, 0.55, 0.20),
        SfxId::HitConfirm => synthesize_sweep(0.10, 520.0, 170.0, 0.40, 0.30),
        SfxId::EnemyDefeated => synthesize_body_fall(0.38, 5),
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
        SfxId::FootstepStone => synthesize_sweep(0.11, 145.0, 62.0, 0.22, 0.55),
        SfxId::FootstepWood => synthesize_sweep(0.12, 210.0, 88.0, 0.15, 0.35),
        SfxId::FootstepRune => mix_into(
            synthesize_sweep(0.14, 175.0, 72.0, 0.18, 0.40),
            &synthesize_arpeggio(&[523.25, 659.25], 0.045, 0.08),
            0.25,
        ),
        SfxId::TorchCrackle => synthesize_crackle(0.18, false, 307),
        SfxId::PortalHum => synthesize_drone(0.44, 112.0, 311),
        SfxId::ArchwayWhoosh => synthesize_whisper(0.36, 9.0, &[340.0, 720.0], 313),
        SfxId::DashWhoosh => synthesize_whisper(0.20, 14.0, &[420.0, 980.0], 317),
        SfxId::PropShatter => mix_into(
            synthesize_sweep(0.18, 480.0, 110.0, 0.35, 0.65),
            &synthesize_crackle(0.22, true, 331),
            0.55,
        ),
        SfxId::HazardTrigger => synthesize_sweep(0.26, 260.0, 620.0, 0.55, 0.35),
        SfxId::SwitchActivate => synthesize_arpeggio(&[329.63, 493.88, 659.25], 0.08, 0.16),
        SfxId::ArtifactChrono => synthesize_arpeggio(&[783.99, 587.33, 440.0, 329.63], 0.09, 0.22),
        SfxId::ArtifactPhase => mix_into(
            synthesize_sweep(0.22, 240.0, 1180.0, 0.42, 0.30),
            &synthesize_arpeggio(&[587.33, 880.0], 0.06, 0.18),
            0.40,
        ),
        creature => synthesize_creature(creature),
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

    #[test]
    fn every_enemy_has_four_distinct_creature_cues() {
        let cues = [
            EnemyCue::Alert,
            EnemyCue::Windup,
            EnemyCue::Lurk,
            EnemyCue::Death,
        ];
        let mut seen = HashSet::new();
        for kind in EnemyKind::ALL {
            for cue in cues {
                let id = SfxId::creature(kind, cue);
                assert!(id.is_creature());
                assert!(seen.insert(id), "{kind:?}/{cue:?} reuses {id:?}");
                let samples = synthesize_sfx_samples(id);
                assert!(samples.len() > SAMPLE_RATE as usize / 5, "{id:?} too short");
                let peak = samples.iter().fold(0.0_f32, |a, &s| a.max(s.abs()));
                assert!(peak > 0.5, "{id:?} is silent");
            }
        }
        assert!(!SfxId::HitConfirm.is_creature());
    }

    #[test]
    fn windup_cues_fit_inside_short_telegraphs() {
        for kind in EnemyKind::ALL {
            let len = synthesize_sfx_samples(SfxId::creature(kind, EnemyCue::Windup)).len();
            assert!(
                len <= (SAMPLE_RATE as f32 * 0.6) as usize,
                "{kind:?} windup too long"
            );
        }
    }
}
