//! Schema-versioned local persistence for user settings and campaign progress.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::domain::combat::PlayerClass;
use crate::domain::error::HexenwerkError;
use crate::domain::progression::CampaignProgress;

/// Current schema version stamped into serialized settings and campaign saves.
pub const SAVE_SCHEMA_VERSION: u32 = 1;
/// Maximum number of recent Roguelite runs retained in `roguelite_stats.ron`.
pub const MAX_RUN_HISTORY: usize = 10;

const MIN_SENSITIVITY: f32 = 0.25;
const MAX_SENSITIVITY: f32 = 3.0;
const MIN_FOV_DEG: f32 = 60.0;
const MAX_FOV_DEG: f32 = 110.0;

const fn default_schema_version() -> u32 {
    SAVE_SCHEMA_VERSION
}

const fn default_mouse_sensitivity() -> f32 {
    1.0
}

const fn default_fov_deg() -> f32 {
    75.0
}

const fn default_master_volume() -> f32 {
    0.75
}

const fn default_sfx_volume() -> f32 {
    0.85
}

const fn default_music_volume() -> f32 {
    0.65
}

fn sanitize_range(value: f32, default: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

fn snap_step(value: f32, step: f32, min: f32, max: f32) -> f32 {
    let steps = (value / step).round();
    (steps * step).clamp(min, max)
}

/// Persisted presentation mode preference independent of Bevy resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VisualModePreference {
    /// 2.5D billboard sprites and pixel HUD weapon viewmodel.
    #[default]
    RetroSprites,
    /// Low-poly 3D dungeon props, enemies, and 3D weapon viewmodel.
    LowPoly3d,
}

/// Persistent user configuration covering controls, camera, audio, and display mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserSettings {
    /// Schema version checked before applying settings.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Mouse look multiplier (`0.25..=3.0`).
    #[serde(default = "default_mouse_sensitivity")]
    pub mouse_sensitivity: f32,
    /// Vertical camera field of view in degrees (`60.0..=110.0`).
    #[serde(default = "default_fov_deg")]
    pub fov_deg: f32,
    /// Master audio slider (`0.0..=1.0`).
    #[serde(default = "default_master_volume")]
    pub master_volume: f32,
    /// Sound-effects audio slider (`0.0..=1.0`).
    #[serde(default = "default_sfx_volume")]
    pub sfx_volume: f32,
    /// Adaptive music audio slider (`0.0..=1.0`).
    #[serde(default = "default_music_volume")]
    pub music_volume: f32,
    /// Active visual presentation mode.
    #[serde(default)]
    pub visual_mode: VisualModePreference,
    /// Whether borderless fullscreen mode is enabled.
    #[serde(default)]
    pub fullscreen: bool,
    /// Accessibility toggle reducing camera trauma shake, hit-stop intensity, and FOV kick.
    #[serde(default)]
    pub reduced_screen_shake: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
            mouse_sensitivity: default_mouse_sensitivity(),
            fov_deg: default_fov_deg(),
            master_volume: default_master_volume(),
            sfx_volume: default_sfx_volume(),
            music_volume: default_music_volume(),
            visual_mode: VisualModePreference::default(),
            fullscreen: false,
            reduced_screen_shake: false,
        }
    }
}

impl UserSettings {
    /// Clamps numeric fields, guards against non-finite floats, and normalizes the schema version.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.schema_version = SAVE_SCHEMA_VERSION;
        self.mouse_sensitivity = sanitize_range(
            self.mouse_sensitivity,
            default_mouse_sensitivity(),
            MIN_SENSITIVITY,
            MAX_SENSITIVITY,
        );
        self.fov_deg = sanitize_range(self.fov_deg, default_fov_deg(), MIN_FOV_DEG, MAX_FOV_DEG);
        self.master_volume = sanitize_range(self.master_volume, default_master_volume(), 0.0, 1.0);
        self.sfx_volume = sanitize_range(self.sfx_volume, default_sfx_volume(), 0.0, 1.0);
        self.music_volume = sanitize_range(self.music_volume, default_music_volume(), 0.0, 1.0);
        self
    }

    /// Returns combined perceptual linear gain for sound effects (`0.0..=1.0`).
    #[must_use]
    pub fn effective_sfx_gain(&self) -> f32 {
        slider_to_linear_gain(self.master_volume) * slider_to_linear_gain(self.sfx_volume)
    }

    /// Returns combined perceptual linear gain for adaptive music (`0.0..=1.0`).
    #[must_use]
    pub fn effective_music_gain(&self) -> f32 {
        slider_to_linear_gain(self.master_volume) * slider_to_linear_gain(self.music_volume)
    }

    /// Steps mouse sensitivity cleanly in `0.25` increments within `0.25..=3.0`.
    pub fn adjust_sensitivity(&mut self, delta: f32) {
        self.mouse_sensitivity = snap_step(
            self.mouse_sensitivity + delta,
            0.25,
            MIN_SENSITIVITY,
            MAX_SENSITIVITY,
        );
    }

    /// Steps camera FOV cleanly in `5.0` degree increments within `60.0..=110.0`.
    pub fn adjust_fov(&mut self, delta: f32) {
        self.fov_deg = snap_step(self.fov_deg + delta, 5.0, MIN_FOV_DEG, MAX_FOV_DEG);
    }

    /// Steps master volume cleanly in `0.10` increments within `0.0..=1.0`.
    pub fn adjust_master_volume(&mut self, delta: f32) {
        self.master_volume = snap_step(self.master_volume + delta, 0.10, 0.0, 1.0);
    }

    /// Steps SFX volume cleanly in `0.10` increments within `0.0..=1.0`.
    pub fn adjust_sfx_volume(&mut self, delta: f32) {
        self.sfx_volume = snap_step(self.sfx_volume + delta, 0.10, 0.0, 1.0);
    }

    /// Steps music volume cleanly in `0.10` increments within `0.0..=1.0`.
    pub fn adjust_music_volume(&mut self, delta: f32) {
        self.music_volume = snap_step(self.music_volume + delta, 0.10, 0.0, 1.0);
    }
}

/// Converts a normalized `0.0..=1.0` volume slider to perceptual linear gain (`-40 dB..=0 dB`).
#[must_use]
pub fn slider_to_linear_gain(slider: f32) -> f32 {
    let s = if slider.is_finite() {
        slider.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if s <= 0.001 {
        0.0
    } else {
        10.0_f32.powf((s - 1.0) * 2.0)
    }
}

/// Persistent hub campaign save capturing hero class selection and unlocked wing seals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignSave {
    /// Schema version checked when loading from disk.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Last active hero class.
    #[serde(default)]
    pub selected_class: PlayerClass,
    /// Collected wing seals and Sanctuary Boss victory state.
    #[serde(default)]
    pub progress: CampaignProgress,
}

impl Default for CampaignSave {
    fn default() -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
            selected_class: PlayerClass::default(),
            progress: CampaignProgress::default(),
        }
    }
}

impl CampaignSave {
    /// Normalizes schema metadata on loaded campaign state.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.schema_version = SAVE_SCHEMA_VERSION;
        self
    }
}

const fn default_entry_loop_depth() -> u8 {
    1
}

/// Maximum selectable Ascension curse level (`Fluchstufe 0..=5`).
pub const MAX_ASCENSION_LEVEL: u8 = 5;

/// Maximum rank per permanent Meta-Progression upgrade at the Altar of Eternity.
pub const MAX_META_UPGRADE_RANK: u8 = 3;

/// Permanent upgrade purchasable with Soul Essence at the Altar of Eternity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MetaUpgradeId {
    /// `+10` maximum and starting health per rank.
    VitalitySeal,
    /// `+15` maximum and starting Blue & Green mana per rank.
    ArcaneReservoir,
    /// Grants extra starting artifacts (Rank 1: Quartz Flask, Rank 2: Aegis Seal, Rank 3: Frost Urn).
    AlchemistSatchel,
    /// `+12%` Tome-of-Overdrive charge gain per rank.
    OverdriveCatalyst,
    /// `+8%` outgoing weapon damage per rank.
    RuneAttunement,
}

impl MetaUpgradeId {
    /// Ordered list of all permanent upgrades rendered at the Altar of Eternity.
    pub const ALL: [Self; 5] = [
        Self::VitalitySeal,
        Self::ArcaneReservoir,
        Self::AlchemistSatchel,
        Self::OverdriveCatalyst,
        Self::RuneAttunement,
    ];

    /// Localized German display name.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::VitalitySeal => "Siegel der Lebenskraft",
            Self::ArcaneReservoir => "Arkanes Reservoir",
            Self::AlchemistSatchel => "Alchemisten-Beutel",
            Self::OverdriveCatalyst => "Overdrive-Katalysator",
            Self::RuneAttunement => "Runen-Einstimmung",
        }
    }

    /// Localized German effect description.
    #[must_use]
    pub const fn description_de(self) -> &'static str {
        match self {
            Self::VitalitySeal => "+10 Max-LP & Start-LP pro Stufe",
            Self::ArcaneReservoir => "+15 Max- & Start-Mana (Blau/Grün) pro Stufe",
            Self::AlchemistSatchel => "Start-Artefakte (St.1 Phiole, St.2 Siegel, St.3 Urne)",
            Self::OverdriveCatalyst => "+12 % Overdrive-Ladung pro Stufe",
            Self::RuneAttunement => "+8 % Waffenschaden pro Stufe",
        }
    }

    /// Soul Essence cost to unlock the next rank, or `None` once maxed.
    #[must_use]
    pub const fn cost_for_next_rank(self, current_rank: u8) -> Option<u32> {
        let costs = match self {
            Self::VitalitySeal => [40_u32, 85, 150],
            Self::ArcaneReservoir => [40, 85, 150],
            Self::AlchemistSatchel => [50, 100, 175],
            Self::OverdriveCatalyst => [45, 95, 165],
            Self::RuneAttunement => [60, 120, 200],
        };
        if (current_rank as usize) < costs.len() {
            Some(costs[current_rank as usize])
        } else {
            None
        }
    }
}

/// Gameplay and reward multipliers associated with an Ascension curse tier (`0..=5`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AscensionSpec {
    /// Ascension tier (`0` = uncursed baseline, `5` = maximum curse).
    pub level: u8,
    /// Localized German title shown in the Altar & HUD.
    pub title_de: &'static str,
    /// Concise German tactical summary of curse modifiers and essence bonus.
    pub description_de: &'static str,
    /// Enemy hit-point multiplier.
    pub enemy_hp_mult: f32,
    /// Enemy damage multiplier.
    pub enemy_damage_mult: f32,
    /// Post-chamber heal reduction in hit points.
    pub stage_heal_penalty: i32,
    /// True if Stage 1 must spawn with a non-Standard mutator.
    pub force_stage1_mutator: bool,
    /// True if every combat chamber must spawn with a non-Standard mutator.
    pub force_all_mutators: bool,
    /// Multiplier applied to earned Soul Essence.
    pub essence_mult: f32,
}

/// Returns the deterministic specification for Ascension `level` (clamped to `0..=5`).
#[must_use]
pub const fn ascension_spec(level: u8) -> AscensionSpec {
    match level {
        0 => AscensionSpec {
            level: 0,
            title_de: "Unverflucht",
            description_de: "Reguläre Prüfungen · +0 % Seelen-Essenz",
            enemy_hp_mult: 1.0,
            enemy_damage_mult: 1.0,
            stage_heal_penalty: 0,
            force_stage1_mutator: false,
            force_all_mutators: false,
            essence_mult: 1.0,
        },
        1 => AscensionSpec {
            level: 1,
            title_de: "Fluch I – Zähe Horden",
            description_de: "+15 % Gegner-LP · +25 % Essenz",
            enemy_hp_mult: 1.15,
            enemy_damage_mult: 1.0,
            stage_heal_penalty: 0,
            force_stage1_mutator: false,
            force_all_mutators: false,
            essence_mult: 1.25,
        },
        2 => AscensionSpec {
            level: 2,
            title_de: "Fluch II – Scharfe Klingen",
            description_de: "+15 % Gegner-LP · +15 % Gegnerschaden · +50 % Essenz",
            enemy_hp_mult: 1.15,
            enemy_damage_mult: 1.15,
            stage_heal_penalty: 0,
            force_stage1_mutator: false,
            force_all_mutators: false,
            essence_mult: 1.50,
        },
        3 => AscensionSpec {
            level: 3,
            title_de: "Fluch III – Blutmond",
            description_de: "+25 % Gegner-LP · +20 % Schaden · Mutator ab K.1 · +75 % Essenz",
            enemy_hp_mult: 1.25,
            enemy_damage_mult: 1.20,
            stage_heal_penalty: 0,
            force_stage1_mutator: true,
            force_all_mutators: false,
            essence_mult: 1.75,
        },
        4 => AscensionSpec {
            level: 4,
            title_de: "Fluch IV – Karger Kelch",
            description_de: "+35 % LP · +25 % Schaden · -10 Zwischen-Heilung · +100 % Essenz",
            enemy_hp_mult: 1.35,
            enemy_damage_mult: 1.25,
            stage_heal_penalty: 10,
            force_stage1_mutator: true,
            force_all_mutators: false,
            essence_mult: 2.00,
        },
        _ => AscensionSpec {
            level: 5,
            title_de: "Fluch V – Hexenmeister-Prüfung",
            description_de: "+45 % LP · +35 % Schaden · Jede Kammer verflucht · +125 % Essenz",
            enemy_hp_mult: 1.45,
            enemy_damage_mult: 1.35,
            stage_heal_penalty: 10,
            force_stage1_mutator: true,
            force_all_mutators: true,
            essence_mult: 2.25,
        },
    }
}

/// Persistent Meta-Progression upgrades and Ascension curse state stored across runs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MetaProgression {
    /// Spendable Soul Essence earned from Roguelite runs.
    #[serde(default)]
    pub essence: u32,
    /// Lifetime cumulative Soul Essence earned.
    #[serde(default)]
    pub total_essence_earned: u32,
    /// Rank (`0..=3`) of `VitalitySeal`.
    #[serde(default)]
    pub vitality_rank: u8,
    /// Rank (`0..=3`) of `ArcaneReservoir`.
    #[serde(default)]
    pub arcane_rank: u8,
    /// Rank (`0..=3`) of `AlchemistSatchel`.
    #[serde(default)]
    pub satchel_rank: u8,
    /// Rank (`0..=3`) of `OverdriveCatalyst`.
    #[serde(default)]
    pub overdrive_rank: u8,
    /// Rank (`0..=3`) of `RuneAttunement`.
    #[serde(default)]
    pub attunement_rank: u8,
    /// Highest Ascension tier unlocked for selection (`0..=5`).
    #[serde(default)]
    pub max_unlocked_ascension: u8,
    /// Currently selected Ascension tier for the next Roguelite run (`0..=max_unlocked_ascension`).
    #[serde(default)]
    pub selected_ascension: u8,
    /// Highest Ascension tier conquered in battle (`0..=5`).
    #[serde(default)]
    pub highest_ascension_cleared: u8,
}

impl MetaProgression {
    /// Returns the clamped rank (`0..=3`) for `upgrade`.
    #[must_use]
    pub fn rank(&self, upgrade: MetaUpgradeId) -> u8 {
        match upgrade {
            MetaUpgradeId::VitalitySeal => self.vitality_rank,
            MetaUpgradeId::ArcaneReservoir => self.arcane_rank,
            MetaUpgradeId::AlchemistSatchel => self.satchel_rank,
            MetaUpgradeId::OverdriveCatalyst => self.overdrive_rank,
            MetaUpgradeId::RuneAttunement => self.attunement_rank,
        }
        .min(MAX_META_UPGRADE_RANK)
    }

    /// Returns true if `upgrade` can be upgraded right now with available Soul Essence.
    #[must_use]
    pub fn can_afford(&self, upgrade: MetaUpgradeId) -> bool {
        upgrade
            .cost_for_next_rank(self.rank(upgrade))
            .is_some_and(|cost| self.essence >= cost)
    }

    /// Purchases the next rank of `upgrade`, deducting Soul Essence and returning `(new_rank, cost)`.
    pub fn purchase(&mut self, upgrade: MetaUpgradeId) -> Result<(u8, u32), &'static str> {
        let current = self.rank(upgrade);
        let Some(cost) = upgrade.cost_for_next_rank(current) else {
            return Err("Dieses Upgrade ist bereits auf Maximalstufe.");
        };
        if self.essence < cost {
            return Err("Nicht genug Seelen-Essenz.");
        }
        self.essence -= cost;
        let next = current + 1;
        match upgrade {
            MetaUpgradeId::VitalitySeal => self.vitality_rank = next,
            MetaUpgradeId::ArcaneReservoir => self.arcane_rank = next,
            MetaUpgradeId::AlchemistSatchel => self.satchel_rank = next,
            MetaUpgradeId::OverdriveCatalyst => self.overdrive_rank = next,
            MetaUpgradeId::RuneAttunement => self.attunement_rank = next,
        }
        Ok((next, cost))
    }

    /// Adjusts `selected_ascension` cyclically within `0..=max_unlocked_ascension`.
    pub fn adjust_ascension(&mut self, delta: i8) {
        let max_tier = self.max_unlocked_ascension.min(MAX_ASCENSION_LEVEL);
        if max_tier == 0 || delta == 0 {
            self.selected_ascension = 0;
            return;
        }
        let span = i32::from(max_tier) + 1;
        let next = (i32::from(self.selected_ascension) + i32::from(delta)).rem_euclid(span);
        self.selected_ascension = next as u8;
    }

    /// Records a victorious Ascension run, unlocking `ascension_level + 1` if applicable.
    /// Returns `Some(new_max_unlocked)` when a new Ascension tier was just unlocked.
    pub fn record_ascension_victory(&mut self, ascension_level: u8) -> Option<u8> {
        let cleared = ascension_level.min(MAX_ASCENSION_LEVEL);
        self.highest_ascension_cleared = self.highest_ascension_cleared.max(cleared);
        let prev_unlocked = self.max_unlocked_ascension.min(MAX_ASCENSION_LEVEL);
        let candidate_unlock = cleared.saturating_add(1).min(MAX_ASCENSION_LEVEL);
        if cleared >= prev_unlocked && candidate_unlock > prev_unlocked {
            self.max_unlocked_ascension = candidate_unlock;
            Some(candidate_unlock)
        } else {
            None
        }
    }

    /// Clamps ranks and ascension bounds into valid ranges.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.vitality_rank = self.vitality_rank.min(MAX_META_UPGRADE_RANK);
        self.arcane_rank = self.arcane_rank.min(MAX_META_UPGRADE_RANK);
        self.satchel_rank = self.satchel_rank.min(MAX_META_UPGRADE_RANK);
        self.overdrive_rank = self.overdrive_rank.min(MAX_META_UPGRADE_RANK);
        self.attunement_rank = self.attunement_rank.min(MAX_META_UPGRADE_RANK);
        self.highest_ascension_cleared = self.highest_ascension_cleared.min(MAX_ASCENSION_LEVEL);
        self.max_unlocked_ascension = self
            .max_unlocked_ascension
            .min(MAX_ASCENSION_LEVEL)
            .max(self.highest_ascension_cleared);
        self.selected_ascension = self.selected_ascension.min(self.max_unlocked_ascension);
        self
    }
}

/// Computes total Soul Essence awarded for a Roguelite run given progress, depth, and Ascension tier.
#[must_use]
pub fn compute_run_essence(
    chambers_cleared: u8,
    victory: bool,
    loop_depth: u32,
    ascension_level: u8,
) -> u32 {
    let base = u32::from(chambers_cleared) * 15
        + if victory {
            60 + 50 * loop_depth.saturating_sub(1)
        } else {
            0
        };
    let mult = ascension_spec(ascension_level.min(MAX_ASCENSION_LEVEL)).essence_mult;
    (((base as f32) * mult).round() as u32).max(10)
}

/// Summary record of a completed or fallen Stage 2 Roguelite run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunHistoryEntry {
    /// Seed used to generate the run.
    pub seed: u64,
    /// Hero class played during the run.
    pub class: PlayerClass,
    /// True if the Boss Altar was conquered.
    pub victory: bool,
    /// Number of chambers cleared before victory or defeat.
    pub chambers_cleared: u8,
    /// Total chambers in the run blueprint.
    pub total_chambers: u8,
    /// Active run duration in whole seconds.
    pub duration_secs: u32,
    /// Number of rune/alchemy relics collected during the run.
    pub relic_count: u8,
    /// Deepest Endless loop reached during this run (`1` for initial run).
    #[serde(default = "default_entry_loop_depth")]
    pub loop_depth: u8,
    /// Ascension curse tier active during this run (`0..=5`).
    #[serde(default)]
    pub ascension_level: u8,
}

/// Persistent aggregate Roguelite statistics and bounded run history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RogueliteStats {
    /// Schema version checked when loading from disk.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Total finished Roguelite runs (victories + defeats).
    #[serde(default)]
    pub total_runs: u32,
    /// Total Roguelite runs won.
    #[serde(default)]
    pub victories: u32,
    /// Active consecutive victory streak.
    #[serde(default)]
    pub current_streak: u32,
    /// Best recorded consecutive victory streak.
    #[serde(default)]
    pub best_streak: u32,
    /// Shortest victorious run duration in seconds, if any victory exists.
    #[serde(default)]
    pub fastest_victory_secs: Option<u32>,
    /// Deepest Endless loop conquered (`0` if no victory yet).
    #[serde(default)]
    pub deepest_loop: u32,
    /// Most recent runs ordered newest-first (capped to `MAX_RUN_HISTORY`).
    #[serde(default)]
    pub recent_runs: Vec<RunHistoryEntry>,
    /// Permanent Soul Essence upgrades and Ascension unlocks.
    #[serde(default)]
    pub meta: MetaProgression,
}

impl Default for RogueliteStats {
    fn default() -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
            total_runs: 0,
            victories: 0,
            current_streak: 0,
            best_streak: 0,
            fastest_victory_secs: None,
            deepest_loop: 0,
            recent_runs: Vec::new(),
            meta: MetaProgression::default(),
        }
    }
}

impl RogueliteStats {
    /// Normalizes schema metadata, streak invariants, meta progression, and history length.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.schema_version = SAVE_SCHEMA_VERSION;
        self.best_streak = self.best_streak.max(self.current_streak);
        if self.victories > 0 {
            self.deepest_loop = self.deepest_loop.max(1);
        }
        self.recent_runs.truncate(MAX_RUN_HISTORY);
        self.meta = self.meta.sanitized();
        self
    }

    /// Records a finished Roguelite run, updating totals, streaks, fastest time, and history.
    pub fn record_run(&mut self, entry: RunHistoryEntry) {
        self.total_runs = self.total_runs.saturating_add(1);
        if entry.victory {
            self.victories = self.victories.saturating_add(1);
            self.current_streak = self.current_streak.saturating_add(1);
            self.best_streak = self.best_streak.max(self.current_streak);
            self.deepest_loop = self.deepest_loop.max(u32::from(entry.loop_depth.max(1)));
            self.fastest_victory_secs = Some(
                self.fastest_victory_secs
                    .map_or(entry.duration_secs, |best| best.min(entry.duration_secs)),
            );
        } else {
            self.current_streak = 0;
        }
        self.recent_runs.insert(0, entry);
        self.recent_runs.truncate(MAX_RUN_HISTORY);
    }

    /// Updates the most recent victorious run entry after descending into Endless Loop 2+.
    pub fn update_endless_progress(
        &mut self,
        loop_depth: u32,
        chambers_cleared: u8,
        total_chambers: u8,
        duration_secs: u32,
        relic_count: u8,
        won_loop: bool,
    ) {
        if won_loop {
            self.deepest_loop = self.deepest_loop.max(loop_depth.max(1));
        }
        if let Some(latest) = self.recent_runs.first_mut() {
            latest.loop_depth = latest
                .loop_depth
                .max(loop_depth.min(u32::from(u8::MAX)) as u8);
            latest.chambers_cleared = chambers_cleared;
            latest.total_chambers = total_chambers;
            latest.duration_secs = duration_secs;
            latest.relic_count = relic_count;
        }
    }
}

/// Returns the platform-appropriate local data directory for Hexenwerk saves and settings.
#[must_use]
pub fn default_save_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("Hexenwerk");
    }

    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Hexenwerk");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("hexenwerk");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("hexenwerk");
        }
    }

    PathBuf::from("saves")
}

/// Returns the settings file path inside `dir`.
#[must_use]
pub fn settings_file_path(dir: &Path) -> PathBuf {
    dir.join("settings.ron")
}

/// Returns the campaign save file path inside `dir`.
#[must_use]
pub fn campaign_save_path(dir: &Path) -> PathBuf {
    dir.join("campaign_save.ron")
}

/// Returns the Roguelite statistics file path inside `dir`.
#[must_use]
pub fn roguelite_stats_path(dir: &Path) -> PathBuf {
    dir.join("roguelite_stats.ron")
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn backup_path(path: &Path) -> PathBuf {
    append_suffix(path, ".bak")
}

fn temp_path(path: &Path) -> PathBuf {
    append_suffix(path, ".tmp")
}

fn write_ron_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), HexenwerkError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| HexenwerkError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }

    let serialized =
        ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default()).map_err(|source| {
            HexenwerkError::RonSerialize {
                context: path.display().to_string(),
                source,
            }
        })?;

    let tmp = temp_path(path);
    {
        let mut file = File::create(&tmp).map_err(|source| HexenwerkError::Io {
            path: tmp.clone(),
            source,
        })?;
        file.write_all(serialized.as_bytes())
            .map_err(|source| HexenwerkError::Io {
                path: tmp.clone(),
                source,
            })?;
        file.sync_all().map_err(|source| HexenwerkError::Io {
            path: tmp.clone(),
            source,
        })?;
    }

    if path.exists() {
        let bak = backup_path(path);
        fs::copy(path, &bak).map_err(|source| HexenwerkError::Io { path: bak, source })?;
    }

    if let Err(err) = fs::rename(&tmp, path) {
        if path.exists() {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path).map_err(|source| HexenwerkError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        } else {
            return Err(HexenwerkError::Io {
                path: path.to_path_buf(),
                source: err,
            });
        }
    }

    Ok(())
}

fn read_ron_checked<T, V>(path: &Path, schema_version: V) -> Result<T, HexenwerkError>
where
    T: DeserializeOwned,
    V: FnOnce(&T) -> u32,
{
    let raw = fs::read_to_string(path).map_err(|source| HexenwerkError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let parsed: T = ron::from_str(&raw).map_err(|source| HexenwerkError::RonParse {
        context: path.display().to_string(),
        source: Box::new(source),
    })?;
    let found = schema_version(&parsed);
    if found > SAVE_SCHEMA_VERSION {
        return Err(HexenwerkError::UnsupportedSaveVersion {
            path: path.to_path_buf(),
            found,
            max_supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(parsed)
}

fn load_ron_with_backup<T, V, S>(
    path: &Path,
    schema_version: V,
    sanitize: S,
) -> Result<T, HexenwerkError>
where
    T: Default + DeserializeOwned,
    V: Fn(&T) -> u32,
    S: FnOnce(T) -> T,
{
    let primary_res = if path.exists() {
        Some(read_ron_checked(path, &schema_version))
    } else {
        None
    };

    match primary_res {
        Some(Ok(value)) => return Ok(sanitize(value)),
        Some(Err(err @ HexenwerkError::UnsupportedSaveVersion { .. })) => return Err(err),
        Some(Err(_)) | None => {}
    }

    let bak = backup_path(path);
    if bak.exists() {
        if let Ok(value) = read_ron_checked(&bak, &schema_version) {
            return Ok(sanitize(value));
        }
    }

    match primary_res {
        Some(Err(err)) => Err(err),
        None => Ok(T::default()),
        Some(Ok(value)) => Ok(sanitize(value)),
    }
}

/// Atomically writes sanitized `UserSettings` to `path`, maintaining a `.bak` backup.
pub fn save_settings(path: &Path, settings: &UserSettings) -> Result<(), HexenwerkError> {
    let clean = settings.clone().sanitized();
    write_ron_atomic(path, &clean)
}

/// Loads `UserSettings` from `path` (or `.bak` backup on corruption), returning defaults if absent.
pub fn try_load_settings(path: &Path) -> Result<UserSettings, HexenwerkError> {
    load_ron_with_backup(path, |s| s.schema_version, UserSettings::sanitized)
}

/// Loads `UserSettings` defensively, falling back to `UserSettings::default()` on error.
#[must_use]
pub fn load_settings_or_default(path: &Path) -> UserSettings {
    try_load_settings(path).unwrap_or_default()
}

/// Atomically writes `CampaignSave` to `path`, maintaining a `.bak` backup.
pub fn save_campaign(path: &Path, save: &CampaignSave) -> Result<(), HexenwerkError> {
    let clean = save.clone().sanitized();
    write_ron_atomic(path, &clean)
}

/// Loads `CampaignSave` from `path` (or `.bak` backup on corruption), returning defaults if absent.
pub fn try_load_campaign(path: &Path) -> Result<CampaignSave, HexenwerkError> {
    load_ron_with_backup(path, |c| c.schema_version, CampaignSave::sanitized)
}

/// Loads `CampaignSave` defensively, falling back to `CampaignSave::default()` on error.
#[must_use]
pub fn load_campaign_or_default(path: &Path) -> CampaignSave {
    try_load_campaign(path).unwrap_or_default()
}

/// Atomically writes `RogueliteStats` to `path`, maintaining a `.bak` backup.
pub fn save_roguelite_stats(path: &Path, stats: &RogueliteStats) -> Result<(), HexenwerkError> {
    let clean = stats.clone().sanitized();
    write_ron_atomic(path, &clean)
}

/// Loads `RogueliteStats` from `path` (or `.bak` backup on corruption), returning defaults if absent.
pub fn try_load_roguelite_stats(path: &Path) -> Result<RogueliteStats, HexenwerkError> {
    load_ron_with_backup(path, |s| s.schema_version, RogueliteStats::sanitized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::progression::WingSealId;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        std::env::temp_dir().join(format!("hexenwerk_test_{tag}_{nanos}"))
    }

    #[test]
    fn settings_roundtrip_and_sanitization() {
        let dir = unique_test_dir("settings_rt");
        let path = settings_file_path(&dir);

        let dirty = UserSettings {
            schema_version: 1,
            mouse_sensitivity: f32::NAN,
            fov_deg: 240.0,
            master_volume: 1.5,
            sfx_volume: -0.2,
            music_volume: 2.0,
            visual_mode: VisualModePreference::LowPoly3d,
            fullscreen: true,
            reduced_screen_shake: true,
        };
        assert!(save_settings(&path, &dirty).is_ok());

        let Ok(loaded) = try_load_settings(&path) else {
            panic!("settings should load cleanly");
        };
        assert_eq!(loaded.mouse_sensitivity, 1.0);
        assert_eq!(loaded.fov_deg, 110.0);
        assert_eq!(loaded.master_volume, 1.0);
        assert_eq!(loaded.sfx_volume, 0.0);
        assert_eq!(loaded.music_volume, 1.0);
        assert_eq!(loaded.visual_mode, VisualModePreference::LowPoly3d);
        assert!(loaded.fullscreen);
        assert!(loaded.reduced_screen_shake);

        // Backward compatibility: pre-v0.10 settings without music_volume or reduced_screen_shake
        let legacy_ron = "(schema_version: 1, mouse_sensitivity: 1.25, fov_deg: 85.0, master_volume: 0.8, sfx_volume: 0.7, visual_mode: RetroSprites, fullscreen: false)";
        assert!(fs::write(&path, legacy_ron).is_ok());
        let Ok(legacy) = try_load_settings(&path) else {
            panic!("legacy settings should deserialize cleanly");
        };
        assert!((legacy.music_volume - 0.65).abs() < 1e-5);
        assert!(!legacy.reduced_screen_shake);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn music_volume_adjustment_and_effective_gain_work() {
        let mut s = UserSettings {
            music_volume: 0.6,
            ..UserSettings::default()
        };
        s.adjust_music_volume(0.10);
        assert!((s.music_volume - 0.7).abs() < 1e-4);
        s.adjust_music_volume(-2.0);
        assert_eq!(s.music_volume, 0.0);
        assert_eq!(s.effective_music_gain(), 0.0);

        s.master_volume = 1.0;
        s.music_volume = 1.0;
        assert!((s.effective_music_gain() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn campaign_save_roundtrip_and_backup_recovery() {
        let dir = unique_test_dir("campaign_bak");
        let path = campaign_save_path(&dir);

        let mut first = CampaignSave {
            selected_class: PlayerClass::RuneWitch,
            ..CampaignSave::default()
        };
        first.progress.collect_seal(WingSealId::Catacombs);
        assert!(save_campaign(&path, &first).is_ok());

        let mut second = first.clone();
        second.progress.collect_seal(WingSealId::Belfry);
        assert!(save_campaign(&path, &second).is_ok());

        // Corrupt primary save and verify fallback recovers `.bak` (`first` save).
        assert!(fs::write(&path, "{{{corrupted").is_ok());
        let Ok(recovered) = try_load_campaign(&path) else {
            panic!("backup recovery should succeed");
        };
        assert_eq!(recovered.selected_class, PlayerClass::RuneWitch);
        assert!(recovered.progress.has_seal(WingSealId::Catacombs));
        assert!(!recovered.progress.has_seal(WingSealId::Belfry));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn future_schema_version_is_rejected() {
        let dir = unique_test_dir("future_ver");
        let path = settings_file_path(&dir);
        assert!(save_settings(&path, &UserSettings::default()).is_ok());
        assert!(fs::copy(&path, backup_path(&path)).is_ok());
        assert!(fs::write(&path, "(schema_version: 99, fov_deg: 80.0)").is_ok());

        let err = try_load_settings(&path);
        assert!(matches!(
            err,
            Err(HexenwerkError::UnsupportedSaveVersion { found: 99, .. })
        ));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn slider_gain_is_monotonic_and_bounded() {
        assert_eq!(slider_to_linear_gain(0.0), 0.0);
        assert_eq!(slider_to_linear_gain(f32::NAN), 0.0);
        let low = slider_to_linear_gain(0.3);
        let mid = slider_to_linear_gain(0.6);
        let full = slider_to_linear_gain(1.0);
        assert!(low > 0.0 && low < mid && mid < full);
        assert!((full - 1.0).abs() < 1e-5);
    }

    #[test]
    fn roguelite_stats_tracks_streaks_fastest_time_cap_and_backup() {
        let dir = unique_test_dir("roguelite_stats");
        let path = roguelite_stats_path(&dir);

        let mut stats = RogueliteStats::default();
        stats.record_run(RunHistoryEntry {
            seed: 100,
            class: PlayerClass::IronPriest,
            victory: true,
            chambers_cleared: 4,
            total_chambers: 4,
            duration_secs: 240,
            relic_count: 3,
            loop_depth: 1,
            ascension_level: 0,
        });
        stats.record_run(RunHistoryEntry {
            seed: 101,
            class: PlayerClass::RuneWitch,
            victory: true,
            chambers_cleared: 4,
            total_chambers: 4,
            duration_secs: 185,
            relic_count: 3,
            loop_depth: 1,
            ascension_level: 0,
        });
        assert_eq!(stats.total_runs, 2);
        assert_eq!(stats.victories, 2);
        assert_eq!(stats.current_streak, 2);
        assert_eq!(stats.best_streak, 2);
        assert_eq!(stats.deepest_loop, 1);
        assert_eq!(stats.fastest_victory_secs, Some(185));

        stats.update_endless_progress(2, 8, 8, 310, 6, true);
        assert_eq!(stats.deepest_loop, 2);
        assert_eq!(stats.total_runs, 2);
        assert_eq!(stats.recent_runs[0].loop_depth, 2);
        assert_eq!(stats.recent_runs[0].chambers_cleared, 8);
        assert!(save_roguelite_stats(&path, &stats).is_ok());

        // Recording a defeat resets current_streak while preserving best_streak, then cap history.
        for idx in 0..12_u64 {
            stats.record_run(RunHistoryEntry {
                seed: 200 + idx,
                class: PlayerClass::ShadowHunter,
                victory: false,
                chambers_cleared: 1,
                total_chambers: 4,
                duration_secs: 60,
                relic_count: 1,
                loop_depth: 1,
                ascension_level: 0,
            });
        }
        assert_eq!(stats.total_runs, 14);
        assert_eq!(stats.victories, 2);
        assert_eq!(stats.current_streak, 0);
        assert_eq!(stats.best_streak, 2);
        assert_eq!(stats.deepest_loop, 2);
        assert_eq!(stats.recent_runs.len(), MAX_RUN_HISTORY);
        assert_eq!(stats.recent_runs[0].seed, 211);
        assert!(save_roguelite_stats(&path, &stats).is_ok());

        // Corrupt primary and ensure `.bak` (2 victories, deepest_loop 2) recovers cleanly.
        assert!(fs::write(&path, "not_valid_ron(((").is_ok());
        let Ok(recovered) = try_load_roguelite_stats(&path) else {
            panic!("roguelite stats backup recovery should succeed");
        };
        assert_eq!(recovered.victories, 2);
        assert_eq!(recovered.deepest_loop, 2);
        assert_eq!(recovered.fastest_victory_secs, Some(185));

        // Legacy pre-R4 stats without `deepest_loop` or `loop_depth` must deserialize cleanly.
        let legacy_ron = "(schema_version: 1, total_runs: 1, victories: 1, current_streak: 1, best_streak: 1, fastest_victory_secs: Some(210), recent_runs: [(seed: 7, class: IronPriest, victory: true, chambers_cleared: 4, total_chambers: 4, duration_secs: 210, relic_count: 3)])";
        assert!(fs::write(&path, legacy_ron).is_ok());
        let Ok(legacy) = try_load_roguelite_stats(&path) else {
            panic!("legacy roguelite stats should deserialize cleanly");
        };
        assert_eq!(legacy.deepest_loop, 1);
        assert_eq!(legacy.recent_runs[0].loop_depth, 1);
        assert_eq!(legacy.meta.essence, 0);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn meta_progression_purchases_ascension_unlocks_and_essence_scale() {
        assert_eq!(compute_run_essence(0, false, 1, 0), 10);
        let l1_v = compute_run_essence(4, true, 1, 0);
        let l2_v = compute_run_essence(8, true, 2, 2);
        assert_eq!(l1_v, 120);
        assert!(l2_v > l1_v);

        let mut meta = MetaProgression {
            essence: 200,
            total_essence_earned: 200,
            ..MetaProgression::default()
        };
        let (rank1, cost1) = meta
            .purchase(MetaUpgradeId::VitalitySeal)
            .expect("rank 1 purchase should succeed");
        assert_eq!(rank1, 1);
        assert_eq!(cost1, 40);
        assert_eq!(meta.essence, 160);

        assert_eq!(meta.record_ascension_victory(0), Some(1));
        assert_eq!(meta.max_unlocked_ascension, 1);
        meta.adjust_ascension(1);
        assert_eq!(meta.selected_ascension, 1);
        assert_eq!(meta.record_ascension_victory(1), Some(2));
        meta.adjust_ascension(1);
        assert_eq!(meta.selected_ascension, 2);
        meta.adjust_ascension(1);
        assert_eq!(meta.selected_ascension, 0);
    }
}
