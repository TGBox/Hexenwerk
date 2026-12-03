//! Pure deterministic Stage 2 Roguelite run planner, seeded RNG, and relic reward tables.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::domain::combat::{ArtifactKind, ManaPoolKind, PlayerClass, PlayerCombatState};
use crate::domain::enemy::EnemyKind;
use crate::domain::level::RoomDefinition;
use crate::domain::modifiers::{ModifierDef, ModifierEffect};
use crate::domain::persistence::{ascension_spec, MAX_ASCENSION_LEVEL};

const DEFAULT_SEED_NONZERO: u64 = 0x9E37_79B9_7F4A_7C15;

/// Authoritative Stage 2 Roguelite combat chamber pool `(room_id, localized_name_de)`.
pub const ROGUELITE_CHAMBER_POOL: [(&str, &str); 7] = [
    ("wing_catacombs", "Katakomben"),
    ("wing_belfry", "Glockenturm"),
    ("chamber_alchemist_vault", "Alchemie-Gewölbe"),
    ("chamber_rune_library", "Runen-Bibliothek"),
    ("chamber_crypt_bridge", "Krypta-Brücke"),
    ("chamber_bone_ossuary", "Knochen-Ossuarium"),
    ("chamber_astral_observatory", "Astral-Observatorium"),
];

/// Environmental and combat mutator applied to a generated Roguelite chamber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ChamberMutator {
    /// Unmodified baseline combat chamber.
    #[default]
    Standard,
    /// Tougher enemies with guaranteed Rare+ relic roll and bonus artifact on clear.
    EliteGauntlet,
    /// Mana crystals yield double mana while enemies hit harder.
    ArcaneLeyline,
    /// Dense crimson fog, faster Overdrive charge, and deadlier enemy attacks.
    BloodEclipse,
}

impl ChamberMutator {
    /// Localized German title shown in chamber headers and notices.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::EliteGauntlet => "Elite-Prüfung",
            Self::ArcaneLeyline => "Arkane Leylinie",
            Self::BloodEclipse => "Blut-Finsternis",
        }
    }

    /// Concise German tactical description surfaced on chamber entry.
    #[must_use]
    pub const fn description_de(self) -> &'static str {
        match self {
            Self::Standard => "Reguläre Prüfungskammer",
            Self::EliteGauntlet => "+25 % Gegner-LP · Garantierte seltene Rune + Artefakt",
            Self::ArcaneLeyline => "Doppeltes Mana aus Kristallen · +15 % Gegnerschaden",
            Self::BloodEclipse => "+30 % Overdrive-Ladung · +20 % Gegnerschaden · Dichter Nebel",
        }
    }

    /// Enemy hit-point multiplier contributed by this mutator.
    #[must_use]
    pub const fn hp_multiplier(self) -> f32 {
        match self {
            Self::EliteGauntlet => 1.25,
            Self::Standard | Self::ArcaneLeyline | Self::BloodEclipse => 1.0,
        }
    }

    /// Enemy attack damage multiplier contributed by this mutator.
    #[must_use]
    pub const fn damage_multiplier(self) -> f32 {
        match self {
            Self::ArcaneLeyline => 1.15,
            Self::BloodEclipse => 1.20,
            Self::Standard | Self::EliteGauntlet => 1.0,
        }
    }

    /// External Overdrive charge multiplier granted inside this chamber.
    #[must_use]
    pub const fn overdrive_charge_scale(self) -> f32 {
        match self {
            Self::BloodEclipse => 1.30,
            Self::Standard | Self::EliteGauntlet | Self::ArcaneLeyline => 1.0,
        }
    }

    /// Multiplier applied to mana crystal pickups inside this chamber.
    #[must_use]
    pub const fn mana_pickup_multiplier(self) -> i32 {
        match self {
            Self::ArcaneLeyline => 2,
            Self::Standard | Self::EliteGauntlet | Self::BloodEclipse => 1,
        }
    }

    /// Whether clearing this chamber guarantees at least one Rare or Eldritch relic choice.
    #[must_use]
    pub const fn guarantees_rare_reward(self) -> bool {
        matches!(self, Self::EliteGauntlet)
    }

    /// Whether clearing this chamber awards a bonus portable artifact.
    #[must_use]
    pub const fn grants_bonus_artifact(self) -> bool {
        matches!(self, Self::EliteGauntlet)
    }
}

/// Deterministic SplitMix64 pseudorandom generator for reproducible Roguelite seeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Creates a deterministic RNG initialized from `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            DEFAULT_SEED_NONZERO
        } else {
            seed
        };
        Self { state }
    }

    /// Returns the next 64-bit pseudorandom value.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a uniformly distributed index in `0..upper_exclusive` (`0` if `upper_exclusive <= 1`).
    pub fn next_usize(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        (self.next_u64() % (upper_exclusive as u64)) as usize
    }

    /// Picks an index proportional to integer `weights`, returning `None` if empty or all zero.
    pub fn weighted_pick_index(&mut self, weights: &[u32]) -> Option<usize> {
        let total: u64 = weights.iter().map(|&w| u64::from(w)).sum();
        if total == 0 {
            return None;
        }
        let roll = self.next_u64() % total;
        let mut cumulative = 0_u64;
        for (idx, &w) in weights.iter().enumerate() {
            cumulative += u64::from(w);
            if roll < cumulative {
                return Some(idx);
            }
        }
        weights.len().checked_sub(1)
    }
}

/// Drop rarity tier governing weighted selection in post-chamber reward rolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RelicRarity {
    /// Reliable foundational stat boost.
    Common,
    /// Stronger dual-stat synergy or projectile modifier.
    Rare,
    /// High-impact arcane triad relic.
    Eldritch,
}

impl RelicRarity {
    /// Relative selection weight for weighted loot tables.
    #[must_use]
    pub const fn weight(self) -> u32 {
        match self {
            Self::Common => 65,
            Self::Rare => 27,
            Self::Eldritch => 8,
        }
    }

    /// Localized German rarity label.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::Common => "Gewöhnlich",
            Self::Rare => "Selten",
            Self::Eldritch => "Okkult",
        }
    }
}

/// Selectable Roguelite rune/alchemy reward granting a `ModifierDef`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelicEntry {
    /// Underlying combat modifier applied to `PlayerCombatState.modifiers`.
    pub modifier: ModifierDef,
    /// Drop rarity determining roll weight and HUD color.
    pub rarity: RelicRarity,
    /// Optional hero class restriction (`None` means available to all classes).
    pub class_filter: Option<PlayerClass>,
    /// Concise German tactical description shown on reward cards.
    pub description_de: &'static str,
}

/// Returns the authoritative Stage 2 rune and alchemy catalog.
#[must_use]
pub fn relic_catalog() -> Vec<RelicEntry> {
    vec![
        RelicEntry {
            modifier: ModifierDef {
                id: "blood_ruby".to_string(),
                label_de: "Blutrubin-Fokus".to_string(),
                effects: vec![ModifierEffect::WeaponDamageMultiplier(1.22)],
            },
            rarity: RelicRarity::Common,
            class_filter: None,
            description_de: "+22 % Waffenschaden",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "quicksilver_rune".to_string(),
                label_de: "Quecksilber-Rune".to_string(),
                effects: vec![ModifierEffect::FireCooldownMultiplier(0.82)],
            },
            rarity: RelicRarity::Common,
            class_filter: None,
            description_de: "-18 % Abklingzeit (schnelleres Feuern)",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "aether_spring".to_string(),
                label_de: "Äther-Quelle".to_string(),
                effects: vec![ModifierEffect::ManaCostMultiplier(0.78)],
            },
            rarity: RelicRarity::Common,
            class_filter: None,
            description_de: "-22 % Manakosten für Zauber",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "alchemist_alembic".to_string(),
                label_de: "Alchemisten-Alembik".to_string(),
                effects: vec![ModifierEffect::ArtifactPotencyMultiplier(1.30)],
            },
            rarity: RelicRarity::Common,
            class_filter: None,
            description_de: "+30 % Stärke für alle Artefakte",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "wrath_catalyst".to_string(),
                label_de: "Zorn-Katalysator".to_string(),
                effects: vec![ModifierEffect::OverdriveChargeMultiplier(1.35)],
            },
            rarity: RelicRarity::Common,
            class_filter: None,
            description_de: "+35 % schnellere Overdrive-Ladung",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "prism_shard".to_string(),
                label_de: "Splitter-Prisma".to_string(),
                effects: vec![
                    ModifierEffect::ExtraProjectiles(1),
                    ModifierEffect::WeaponDamageMultiplier(0.90),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "+1 Extra-Projektil, -10 % Einzelschaden",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "belltower_resonance".to_string(),
                label_de: "Glockenturm-Resonanz".to_string(),
                effects: vec![
                    ModifierEffect::WeaponDamageMultiplier(1.18),
                    ModifierEffect::FireCooldownMultiplier(0.88),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "+18 % Waffenschaden, -12 % Abklingzeit",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "frost_crucible".to_string(),
                label_de: "Frost-Tiegel".to_string(),
                effects: vec![
                    ModifierEffect::ArtifactPotencyMultiplier(1.40),
                    ModifierEffect::OverdriveChargeMultiplier(1.25),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "+40 % Artefakt-Stärke, +25 % Overdrive-Ladung",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "eldritch_overcharge".to_string(),
                label_de: "Okkulte Überladung".to_string(),
                effects: vec![
                    ModifierEffect::WeaponDamageMultiplier(1.35),
                    ModifierEffect::ExtraProjectiles(1),
                    ModifierEffect::ManaCostMultiplier(0.85),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: None,
            description_de: "+35 % Schaden, +1 Projektil, -15 % Manakosten",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "vampiric_sigil".to_string(),
                label_de: "Blutsauger-Siegel".to_string(),
                effects: vec![
                    ModifierEffect::LifeStealOnKill(8),
                    ModifierEffect::WeaponDamageMultiplier(1.10),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "+8 LP pro Kill, +10 % Waffenschaden",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "soul_siphon".to_string(),
                label_de: "Seelensog-Kelch".to_string(),
                effects: vec![
                    ModifierEffect::ManaOnKill(12),
                    ModifierEffect::ManaCostMultiplier(0.88),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "+12 Blau-/Grün-Mana pro Kill, -12 % Manakosten",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "rime_brand".to_string(),
                label_de: "Raureif-Brandmal".to_string(),
                effects: vec![
                    ModifierEffect::FrostProcSecs(2.2),
                    ModifierEffect::ArtifactPotencyMultiplier(1.20),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "Waffentreffer verlangsamen Gegner (2,2 s), +20 % Artefakte",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "iron_bastion_rune".to_string(),
                label_de: "Runen-Bollwerk".to_string(),
                effects: vec![
                    ModifierEffect::IncomingDamageMultiplier(0.82),
                    ModifierEffect::ArtifactPotencyMultiplier(1.25),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "-18 % erlittener Schaden, +25 % Artefakt-Stärke",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "storm_conduit".to_string(),
                label_de: "Sturmleiter-Rune".to_string(),
                effects: vec![
                    ModifierEffect::ChainLightningPct(0.45),
                    ModifierEffect::OverdriveChargeMultiplier(1.25),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: None,
            description_de: "Treffer springen als Kettenblitz (45 %) über, +25 % Overdrive",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "hex_blood_pact".to_string(),
                label_de: "Blutpakt des Hexers".to_string(),
                effects: vec![
                    ModifierEffect::WeaponDamageMultiplier(1.55),
                    ModifierEffect::LifeStealOnKill(10),
                    ModifierEffect::IncomingDamageMultiplier(1.25),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: None,
            description_de: "FLUCH: +55 % Schaden & +10 LP/Kill, aber +25 % erlittener Schaden",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "sanctified_maul".to_string(),
                label_de: "Geweihter Eisenschlägel".to_string(),
                effects: vec![
                    ModifierEffect::WeaponDamageMultiplier(1.30),
                    ModifierEffect::IncomingDamageMultiplier(0.88),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: Some(PlayerClass::IronPriest),
            description_de: "+30 % Waffenschaden, -12 % erlittener Schaden",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "martyr_aegis".to_string(),
                label_de: "Märtyrer-Aegis".to_string(),
                effects: vec![
                    ModifierEffect::ArtifactPotencyMultiplier(1.45),
                    ModifierEffect::LifeStealOnKill(12),
                    ModifierEffect::OverdriveChargeMultiplier(1.20),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: Some(PlayerClass::IronPriest),
            description_de: "+45 % Artefakte, +12 LP/Kill, +20 % Overdrive-Ladung",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "astral_conduit".to_string(),
                label_de: "Astral-Leiter".to_string(),
                effects: vec![
                    ModifierEffect::ManaOnKill(16),
                    ModifierEffect::FireCooldownMultiplier(0.85),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: Some(PlayerClass::RuneWitch),
            description_de: "+16 Blau-/Grün-Mana pro Kill, -15 % Abklingzeit",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "tempest_codex".to_string(),
                label_de: "Sturm-Kodex".to_string(),
                effects: vec![
                    ModifierEffect::ChainLightningPct(0.50),
                    ModifierEffect::ExtraProjectiles(1),
                    ModifierEffect::ManaCostMultiplier(0.82),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: Some(PlayerClass::RuneWitch),
            description_de: "50 % Kettenblitz, +1 Projektil, -18 % Manakosten",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "umbral_quiver".to_string(),
                label_de: "Schatten-Köcher".to_string(),
                effects: vec![
                    ModifierEffect::ExtraProjectiles(1),
                    ModifierEffect::FireCooldownMultiplier(0.86),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: Some(PlayerClass::ShadowHunter),
            description_de: "+1 Projektil, -14 % Abklingzeit",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "reaper_oath".to_string(),
                label_de: "Schnitter-Eid".to_string(),
                effects: vec![
                    ModifierEffect::WeaponDamageMultiplier(1.38),
                    ModifierEffect::LifeStealOnKill(10),
                    ModifierEffect::FrostProcSecs(2.0),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: Some(PlayerClass::ShadowHunter),
            description_de: "+38 % Schaden, +10 LP/Kill, Waffentreffer verlangsamen (2,0 s)",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "chrono_pendulum".to_string(),
                label_de: "Chrono-Pendel".to_string(),
                effects: vec![
                    ModifierEffect::FireCooldownMultiplier(0.84),
                    ModifierEffect::ArtifactPotencyMultiplier(1.25),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: None,
            description_de: "-16 % Abklingzeit, +25 % Artefakt-Kraft",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "sanguine_vial".to_string(),
                label_de: "Blut-Phiole".to_string(),
                effects: vec![
                    ModifierEffect::LifeStealOnKill(12),
                    ModifierEffect::ArtifactPotencyMultiplier(1.30),
                ],
            },
            rarity: RelicRarity::Rare,
            class_filter: Some(PlayerClass::BloodAlchemist),
            description_de: "+12 LP/Kill, +30 % Artefakt-Kraft",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "plague_alembic".to_string(),
                label_de: "Seuchen-Alembik".to_string(),
                effects: vec![
                    ModifierEffect::WeaponDamageMultiplier(1.32),
                    ModifierEffect::FrostProcSecs(2.0),
                    ModifierEffect::OverdriveChargeMultiplier(1.30),
                ],
            },
            rarity: RelicRarity::Eldritch,
            class_filter: Some(PlayerClass::BloodAlchemist),
            description_de: "+32 % Schaden, Frost-Effekt (2,0 s), +30 % Overdrive-Ladung",
        },
    ]
}

/// Single chamber entry within a generated Roguelite run.
#[derive(Debug, Clone, PartialEq)]
pub struct RunStageSpec {
    /// Zero-based chamber index inside the run.
    pub stage_index: usize,
    /// Primary authored room template identifier (`stitched_room_ids[0]`).
    pub room_id: String,
    /// Sequence of 1–3 compatible room templates stitched together for this floor.
    pub stitched_room_ids: Vec<String>,
    /// Localized German HUD title for this chamber.
    pub title_de: String,
    /// Active chamber mutator governing risk/reward modifiers.
    pub mutator: ChamberMutator,
    /// Enemy hit-point multiplier applied at spawn time (`1.0` nominal).
    pub enemy_hp_scale: f32,
    /// Enemy attack damage multiplier applied at runtime (`1.0` nominal).
    pub enemy_damage_scale: f32,
    /// Whether clearing this chamber completes the Roguelite run (`boss_altar`).
    pub is_boss_stage: bool,
    /// Optional boss archetype override applied when loading the final Boss Altar.
    pub boss_override: Option<EnemyKind>,
}

/// Deterministic sequence of combat chambers (with branching route options) and final boss arena.
#[derive(Debug, Clone, PartialEq)]
pub struct RunBlueprint {
    /// Run seed driving chamber sequence, boss selection, and reward rolls.
    pub seed: u64,
    /// One-based Endless descent loop depth (`1` for initial run).
    pub loop_depth: u32,
    /// Ascension curse tier active for this run (`0..=5`).
    pub ascension_level: u8,
    /// Active chosen chamber sequence culminating in the final boss stage.
    pub stages: Vec<RunStageSpec>,
    /// Selectable candidate chamber specs per stage (`>= 2` triggers `AppState::RunRoute`).
    pub branch_options: Vec<Vec<RunStageSpec>>,
}

fn shuffle_pool<'a>(pool: &mut [(&'a str, &'a str)], rng: &mut SeededRng) {
    for i in (1..pool.len()).rev() {
        let j = rng.next_usize(i + 1);
        pool.swap(i, j);
    }
}

fn build_stitched_chain(pool: &[(&str, &str)], primary_idx: usize, count: usize) -> Vec<String> {
    let target_len = count.clamp(1, pool.len().max(1));
    let mut ids = Vec::with_capacity(target_len);
    ids.push(pool[primary_idx % pool.len()].0.to_string());
    let mut step = 1_usize;
    while ids.len() < target_len && step < pool.len() {
        let candidate = pool[(primary_idx + step) % pool.len()].0;
        if !ids.iter().any(|existing| existing == candidate) {
            ids.push(candidate.to_string());
        }
        step += 1;
    }
    ids
}

fn build_combat_stage_spec(
    stage_index: usize,
    stitched_room_ids: Vec<String>,
    room_name: &str,
    mutator: ChamberMutator,
    loop_depth: u32,
    ascension_level: u8,
) -> RunStageSpec {
    let depth = loop_depth.max(1);
    let asc = ascension_spec(ascension_level);
    let loop_hp = 1.0 + 0.35 * ((depth - 1) as f32);
    let loop_dmg = 1.0 + 0.18 * ((depth - 1) as f32);
    let room_id = stitched_room_ids
        .first()
        .cloned()
        .unwrap_or_else(|| "wing_catacombs".to_string());
    let chain_suffix = if stitched_room_ids.len() > 1 {
        format!(" ({} Hallen)", stitched_room_ids.len())
    } else {
        String::new()
    };
    let loop_prefix = if depth > 1 {
        format!("Schleife {depth} · ")
    } else {
        String::new()
    };
    let title_de = if mutator == ChamberMutator::Standard {
        format!(
            "{loop_prefix}Kammer {}: {room_name}{chain_suffix}",
            stage_index + 1
        )
    } else {
        format!(
            "{loop_prefix}Kammer {}: {room_name}{chain_suffix} [{}]",
            stage_index + 1,
            mutator.display_name_de()
        )
    };
    RunStageSpec {
        stage_index,
        room_id,
        stitched_room_ids,
        title_de,
        mutator,
        enemy_hp_scale: (1.0 + 0.15 * (stage_index as f32))
            * mutator.hp_multiplier()
            * loop_hp
            * asc.enemy_hp_mult,
        enemy_damage_scale: mutator.damage_multiplier() * loop_dmg * asc.enemy_damage_mult,
        is_boss_stage: false,
        boss_override: None,
    }
}

impl RunBlueprint {
    /// Generates a Loop 1 Roguelite blueprint with `combat_chambers` wing encounters plus Boss Altar.
    #[must_use]
    pub fn generate(seed: u64, combat_chambers: usize) -> Self {
        Self::generate_with_ascension(seed, combat_chambers, 1, 0)
    }

    /// Generates a deterministic Roguelite blueprint scaled for Endless `loop_depth` (`1` = Loop 1).
    #[must_use]
    pub fn generate_for_loop(seed: u64, combat_chambers: usize, loop_depth: u32) -> Self {
        Self::generate_with_ascension(seed, combat_chambers, loop_depth, 0)
    }

    /// Generates a deterministic Roguelite blueprint scaled for Endless `loop_depth` and `ascension_level`.
    #[must_use]
    pub fn generate_with_ascension(
        seed: u64,
        combat_chambers: usize,
        loop_depth: u32,
        ascension_level: u8,
    ) -> Self {
        let depth = loop_depth.max(1);
        let asc_level = ascension_level.min(MAX_ASCENSION_LEVEL);
        let asc = ascension_spec(asc_level);
        let rng_seed = if depth > 1 {
            seed ^ u64::from(depth).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        } else {
            seed
        };
        let mut rng = SeededRng::new(rng_seed);
        let chamber_count = combat_chambers.max(1);
        let mut pool = ROGUELITE_CHAMBER_POOL;
        shuffle_pool(&mut pool, &mut rng);

        let mut stages = Vec::with_capacity(chamber_count + 1);
        let mut branch_options = Vec::with_capacity(chamber_count + 1);

        let deeper_mutators = [
            ChamberMutator::ArcaneLeyline,
            ChamberMutator::EliteGauntlet,
            ChamberMutator::BloodEclipse,
        ];

        if chamber_count <= 3 {
            let (_room0, name0) = pool[0];
            let s0_mutator = if depth > 1 || asc.force_stage1_mutator || asc.force_all_mutators {
                deeper_mutators[rng.next_usize(deeper_mutators.len())]
            } else {
                ChamberMutator::Standard
            };
            let s0_chain = build_stitched_chain(&pool, 0, 2);
            let s0 = build_combat_stage_spec(0, s0_chain, name0, s0_mutator, depth, asc_level);
            stages.push(s0.clone());
            branch_options.push(vec![s0]);

            let mut pool_idx = 1_usize;
            for idx in 1..chamber_count {
                let (_r_a, n_a) = pool[pool_idx];
                let (_r_b, n_b) = pool[pool_idx + 1];
                let chain_len = if idx >= 2 { 3 } else { 2 };
                let chain_a = build_stitched_chain(&pool, pool_idx, chain_len);
                let chain_b = build_stitched_chain(&pool, pool_idx + 1, chain_len);
                pool_idx += 2;

                let (mut_a, mut_b) = if idx == 1 {
                    let a = if rng.next_usize(2) == 0 && !asc.force_all_mutators {
                        ChamberMutator::Standard
                    } else {
                        ChamberMutator::ArcaneLeyline
                    };
                    let b = if rng.next_usize(2) == 0 {
                        ChamberMutator::EliteGauntlet
                    } else {
                        ChamberMutator::BloodEclipse
                    };
                    (a, b)
                } else {
                    let a = if rng.next_usize(2) == 0 || asc.force_all_mutators {
                        ChamberMutator::ArcaneLeyline
                    } else {
                        ChamberMutator::Standard
                    };
                    let b = if rng.next_usize(2) == 0 {
                        ChamberMutator::BloodEclipse
                    } else {
                        ChamberMutator::EliteGauntlet
                    };
                    (a, b)
                };

                let opt_a = build_combat_stage_spec(idx, chain_a, n_a, mut_a, depth, asc_level);
                let opt_b = build_combat_stage_spec(idx, chain_b, n_b, mut_b, depth, asc_level);
                stages.push(opt_a.clone());
                branch_options.push(vec![opt_a, opt_b]);
            }
        } else {
            let mut pool_cursor = 0_usize;
            let mut last_room_id: Option<&str> = None;
            let mut prev_non_standard_mutator: Option<ChamberMutator> = None;
            let mutator_options = [
                ChamberMutator::Standard,
                ChamberMutator::EliteGauntlet,
                ChamberMutator::ArcaneLeyline,
                ChamberMutator::BloodEclipse,
            ];
            let mutator_weights = if asc.force_all_mutators {
                [0_u32, 35, 35, 30]
            } else {
                [25_u32, 30, 25, 20]
            };

            for idx in 0..chamber_count {
                if pool_cursor >= pool.len() {
                    shuffle_pool(&mut pool, &mut rng);
                    if Some(pool[0].0) == last_room_id && pool.len() > 1 {
                        pool.swap(0, 1);
                    }
                    pool_cursor = 0;
                }
                let (room_id, room_name) = pool[pool_cursor];
                pool_cursor += 1;
                last_room_id = Some(room_id);

                let mutator = if idx == 0
                    && depth == 1
                    && !asc.force_stage1_mutator
                    && !asc.force_all_mutators
                {
                    ChamberMutator::Standard
                } else {
                    let mut picked =
                        mutator_options[rng.weighted_pick_index(&mutator_weights).unwrap_or(1)];
                    if picked != ChamberMutator::Standard
                        && Some(picked) == prev_non_standard_mutator
                    {
                        picked =
                            mutator_options[rng.weighted_pick_index(&mutator_weights).unwrap_or(1)];
                    }
                    if picked != ChamberMutator::Standard {
                        prev_non_standard_mutator = Some(picked);
                    }
                    picked
                };

                let spec = build_combat_stage_spec(
                    idx,
                    vec![room_id.to_string()],
                    room_name,
                    mutator,
                    depth,
                    asc_level,
                );
                stages.push(spec.clone());
                branch_options.push(vec![spec]);
            }
        }

        let boss_kind = EnemyKind::BOSSES[rng.next_usize(EnemyKind::BOSSES.len())];
        let loop_hp = 1.0 + 0.35 * ((depth - 1) as f32);
        let loop_dmg = 1.0 + 0.18 * ((depth - 1) as f32);
        let boss_title = if depth > 1 {
            format!(
                "Schleife {depth} · Endkammer: {}",
                boss_kind.display_name_de()
            )
        } else {
            format!("Endkammer: {}", boss_kind.display_name_de())
        };
        let boss_stage = RunStageSpec {
            stage_index: chamber_count,
            room_id: "boss_altar".to_string(),
            stitched_room_ids: vec!["boss_altar".to_string()],
            title_de: boss_title,
            mutator: ChamberMutator::Standard,
            enemy_hp_scale: 1.15 * loop_hp * asc.enemy_hp_mult,
            enemy_damage_scale: loop_dmg * asc.enemy_damage_mult,
            is_boss_stage: true,
            boss_override: Some(boss_kind),
        };
        stages.push(boss_stage.clone());
        branch_options.push(vec![boss_stage]);

        Self {
            seed,
            loop_depth: depth,
            ascension_level: asc_level,
            stages,
            branch_options,
        }
    }

    /// Returns true if every stage and branch option references loaded rooms with compatible Stage 2 connectors.
    #[must_use]
    pub fn validate_rooms(&self, rooms: &HashMap<String, RoomDefinition>) -> bool {
        let stage_chain_ok = |stage: &RunStageSpec| -> bool {
            if stage.stitched_room_ids.is_empty() {
                return false;
            }
            let all_loaded = stage
                .stitched_room_ids
                .iter()
                .all(|id| rooms.get(id).is_some_and(|r| !r.connectors.is_empty()));
            let pairs_ok = stage.stitched_room_ids.windows(2).all(|pair| {
                rooms
                    .get(&pair[0])
                    .zip(rooms.get(&pair[1]))
                    .is_some_and(|(a, b)| !a.find_compatible_connectors(b, 0.5).is_empty())
            });
            all_loaded && pairs_ok
        };
        !self.stages.is_empty()
            && self.stages.iter().all(stage_chain_ok)
            && self.branch_options.iter().flatten().all(stage_chain_ok)
    }
}

/// Computes a deterministic daily Roguelite seed in `100_000..1_000_000` for `days_since_epoch`.
#[must_use]
pub fn daily_seed_for_day(days_since_epoch: u64) -> u64 {
    let mut rng = SeededRng::new(days_since_epoch ^ 0x4845_5845);
    100_000 + (rng.next_u64() % 900_000)
}

/// Returns today's deterministic daily Roguelite seed based on UTC epoch days.
#[must_use]
pub fn current_daily_seed() -> u64 {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400);
    daily_seed_for_day(days)
}

/// Bargain offered at the post-chamber Alchemy Shrine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShrineOffer {
    /// Sacrifice 20 HP for +1 bonus artifact and +35 Blue/Green mana.
    BloodOffering,
    /// Spend 30 Blue and 30 Green mana to reroll the current 3 relic choices.
    RuneReroll,
}

/// Result produced when activating an Alchemy Shrine offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShrineOutcome {
    /// Health sacrificed for an artifact charge and mana infusion.
    SuppliesGranted {
        hp_cost: i32,
        artifact: ArtifactKind,
        mana_gain: i32,
    },
    /// Mana spent to roll 3 fresh relic options.
    RewardsRerolled { mana_cost: i32 },
}

/// Outcome returned when claiming a post-chamber Roguelite reward.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedReward {
    /// Selected rune/alchemy relic applied to `PlayerCombatState.modifiers`.
    pub relic: RelicEntry,
    /// Next chamber room identifier when no branch selection is pending.
    pub next_room: Option<String>,
    /// Bonus portable artifact granted by an `EliteGauntlet` chamber clear.
    pub bonus_artifact: Option<ArtifactKind>,
}

/// Active runtime state of a Roguelite run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunState {
    /// Whether a Roguelite run is currently in progress.
    pub active: bool,
    /// Active hero class governing class-exclusive relic filtering.
    pub class: PlayerClass,
    /// One-based Endless descent loop depth (`1` for initial run).
    pub loop_depth: u32,
    /// Active Ascension curse tier (`0..=5`) for this run.
    pub ascension_level: u8,
    /// Generated chamber sequence for the current run.
    pub blueprint: Option<RunBlueprint>,
    /// Zero-based index into `blueprint.stages`.
    pub current_stage: usize,
    /// Up to 3 relic choices rolled after clearing the current combat chamber.
    pub pending_rewards: Vec<RelicEntry>,
    /// Two route options presented between combat chambers before entering the next room.
    pub pending_route_choices: Vec<RunStageSpec>,
    /// Relic IDs already claimed in this run to prioritize fresh synergies.
    pub picked_relic_ids: Vec<String>,
    /// True once all enemies in the current chamber fell and countdown before reward screen started.
    pub stage_cleared: bool,
    /// Countdown timer in seconds before opening the post-chamber reward screen.
    pub awaiting_reward_delay: f32,
    /// Whether the Alchemy Shrine has already been used on the current reward screen.
    pub shrine_used_this_stage: bool,
    /// Number of shrine rerolls performed in this run (salts reward RNG).
    pub reroll_count: u32,
    /// Total active combat time accumulated across the run in seconds.
    pub elapsed_secs: f32,
    /// Guard ensuring victory/defeat is recorded into `RogueliteStats` at most once per run.
    pub outcome_recorded: bool,
    /// Total Soul Essence already credited to `RogueliteStats.meta` for this run.
    pub awarded_essence: u32,
    /// Newly unlocked Ascension tier during the latest victory in this run, if any.
    pub unlocked_ascension: Option<u8>,
}

impl RunState {
    /// Initializes an active 4-chamber Roguelite run from `seed` for `IronPriest`.
    #[must_use]
    pub fn start_new_run(seed: u64) -> Self {
        Self::start_new_run_with_ascension(seed, PlayerClass::IronPriest, 0)
    }

    /// Initializes an active 4-chamber (3 wing chambers + Boss Altar) Roguelite run for `class`.
    #[must_use]
    pub fn start_new_run_for_class(seed: u64, class: PlayerClass) -> Self {
        Self::start_new_run_with_ascension(seed, class, 0)
    }

    /// Initializes a 4-chamber Roguelite run for `class` and `ascension_level` (`0..=5`).
    #[must_use]
    pub fn start_new_run_with_ascension(
        seed: u64,
        class: PlayerClass,
        ascension_level: u8,
    ) -> Self {
        let asc = ascension_level.min(MAX_ASCENSION_LEVEL);
        Self {
            active: true,
            class,
            loop_depth: 1,
            ascension_level: asc,
            blueprint: Some(RunBlueprint::generate_with_ascension(seed, 3, 1, asc)),
            current_stage: 0,
            pending_rewards: Vec::new(),
            pending_route_choices: Vec::new(),
            picked_relic_ids: Vec::new(),
            stage_cleared: false,
            awaiting_reward_delay: 0.0,
            shrine_used_this_stage: false,
            reroll_count: 0,
            elapsed_secs: 0.0,
            outcome_recorded: false,
            awarded_essence: 0,
            unlocked_ascension: None,
        }
    }

    /// Health restored between cleared chambers after Ascension penalties.
    #[must_use]
    pub fn post_chamber_heal_amount(&self) -> i32 {
        (25 - ascension_spec(self.ascension_level).stage_heal_penalty).max(5)
    }

    /// Returns the active run's seed, if any.
    #[must_use]
    pub fn seed(&self) -> Option<u64> {
        self.blueprint.as_ref().map(|b| b.seed)
    }

    /// Returns the specification of the currently active chamber.
    #[must_use]
    pub fn current_spec(&self) -> Option<&RunStageSpec> {
        self.blueprint
            .as_ref()
            .and_then(|bp| bp.stages.get(self.current_stage))
    }

    /// Returns the mutator active in the current chamber (`Standard` when inactive).
    #[must_use]
    pub fn current_mutator(&self) -> ChamberMutator {
        self.current_spec()
            .map_or(ChamberMutator::Standard, |spec| spec.mutator)
    }

    /// Returns the final boss archetype scheduled for this run (`SanctuaryBoss` fallback).
    #[must_use]
    pub fn boss_kind(&self) -> EnemyKind {
        self.blueprint
            .as_ref()
            .and_then(|bp| bp.stages.last())
            .and_then(|s| s.boss_override)
            .unwrap_or(EnemyKind::SanctuaryBoss)
    }

    /// Total number of chambers in the active run (`0` when inactive).
    #[must_use]
    pub fn total_stages(&self) -> usize {
        self.blueprint.as_ref().map_or(0, |bp| bp.stages.len())
    }

    /// Returns true when the current chamber is the final Boss Altar stage.
    #[must_use]
    pub fn is_final_stage(&self) -> bool {
        self.current_spec().is_some_and(|s| s.is_boss_stage)
    }

    /// Deterministically rolls up to 3 distinct rune/alchemy choices for the cleared chamber.
    pub fn roll_reward_choices(&mut self) {
        let base_seed = self.seed().unwrap_or(1337);
        let stage_mix = (self.current_stage as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let reroll_mix = u64::from(self.reroll_count).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let loop_mix = u64::from(self.loop_depth.max(1)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let mut rng = SeededRng::new(base_seed ^ stage_mix ^ reroll_mix ^ loop_mix);

        let class_catalog: Vec<RelicEntry> = relic_catalog()
            .into_iter()
            .filter(|entry| entry.class_filter.is_none() || entry.class_filter == Some(self.class))
            .collect();
        let mut pool: Vec<RelicEntry> = class_catalog
            .iter()
            .filter(|entry| !self.picked_relic_ids.contains(&entry.modifier.id))
            .cloned()
            .collect();
        if pool.len() < 3 {
            pool = class_catalog;
        }

        let mut chosen = Vec::with_capacity(3);
        if self.current_mutator().guarantees_rare_reward() {
            let rare_indices: Vec<usize> = pool
                .iter()
                .enumerate()
                .filter_map(|(i, entry)| (entry.rarity != RelicRarity::Common).then_some(i))
                .collect();
            if !rare_indices.is_empty() {
                let rare_weights: Vec<u32> = rare_indices
                    .iter()
                    .map(|&i| pool[i].rarity.weight())
                    .collect();
                let picked_rare = rng.weighted_pick_index(&rare_weights).unwrap_or(0);
                let pool_idx = rare_indices[picked_rare];
                chosen.push(pool.swap_remove(pool_idx));
            }
        }

        while chosen.len() < 3 && !pool.is_empty() {
            let weights: Vec<u32> = pool.iter().map(|entry| entry.rarity.weight()).collect();
            let pick_idx = rng.weighted_pick_index(&weights).unwrap_or(0);
            chosen.push(pool.swap_remove(pick_idx));
        }
        self.pending_rewards = chosen;
    }

    /// Executes an Alchemy Shrine bargain once per cleared chamber.
    pub fn use_shrine(
        &mut self,
        offer: ShrineOffer,
        combat: &mut PlayerCombatState,
    ) -> Result<ShrineOutcome, &'static str> {
        if self.shrine_used_this_stage {
            return Err("Schrein in dieser Kammer bereits genutzt.");
        }
        match offer {
            ShrineOffer::BloodOffering => {
                const HP_COST: i32 = 20;
                const MANA_GAIN: i32 = 35;
                if combat.health <= HP_COST + 5 {
                    return Err("Zu wenig Lebenspunkte für das Blutopfer.");
                }
                combat.health -= HP_COST;
                let candidates = [
                    ArtifactKind::QuartzFlask,
                    ArtifactKind::AegisSeal,
                    ArtifactKind::FrostUrn,
                    ArtifactKind::ChronoHourglass,
                    ArtifactKind::PhaseRelic,
                ];
                let idx =
                    (self.current_stage + (self.seed().unwrap_or(0) as usize)) % candidates.len();
                let artifact = candidates[idx];
                combat.artifacts.add(artifact, 1);
                combat.add_mana(ManaPoolKind::Blue, MANA_GAIN);
                combat.add_mana(ManaPoolKind::Green, MANA_GAIN);
                self.shrine_used_this_stage = true;
                Ok(ShrineOutcome::SuppliesGranted {
                    hp_cost: HP_COST,
                    artifact,
                    mana_gain: MANA_GAIN,
                })
            }
            ShrineOffer::RuneReroll => {
                const MANA_COST: i32 = 30;
                if combat.blue_mana < MANA_COST || combat.green_mana < MANA_COST {
                    return Err("Nicht genug Blau- und Grün-Mana (je 30 benötigt).");
                }
                combat.blue_mana -= MANA_COST;
                combat.green_mana -= MANA_COST;
                self.reroll_count = self.reroll_count.saturating_add(1);
                self.roll_reward_choices();
                self.shrine_used_this_stage = true;
                Ok(ShrineOutcome::RewardsRerolled {
                    mana_cost: MANA_COST,
                })
            }
        }
    }

    /// Claims reward `index`, advances to the next stage, and returns a `ClaimedReward`.
    /// When the next stage offers 2+ route branches, `pending_route_choices` is populated and
    /// `next_room` is `None` until `select_next_route` is called.
    pub fn claim_reward(&mut self, index: usize) -> Option<ClaimedReward> {
        if index >= self.pending_rewards.len() {
            return None;
        }
        let relic = self.pending_rewards[index].clone();
        let cleared_mutator = self.current_mutator();
        let cleared_stage_idx = self.current_stage;
        let bonus_artifact = if cleared_mutator.grants_bonus_artifact() {
            let candidates = [
                ArtifactKind::QuartzFlask,
                ArtifactKind::AegisSeal,
                ArtifactKind::FrostUrn,
                ArtifactKind::ChronoHourglass,
                ArtifactKind::PhaseRelic,
            ];
            Some(candidates[cleared_stage_idx % candidates.len()])
        } else {
            None
        };

        self.picked_relic_ids.push(relic.modifier.id.clone());
        self.pending_rewards.clear();
        self.stage_cleared = false;
        self.awaiting_reward_delay = 0.0;
        self.shrine_used_this_stage = false;
        self.current_stage = self.current_stage.saturating_add(1);

        let options = self
            .blueprint
            .as_ref()
            .and_then(|bp| bp.branch_options.get(self.current_stage))
            .cloned()
            .unwrap_or_default();

        let next_room = if options.len() >= 2 {
            self.pending_route_choices = options;
            None
        } else {
            self.pending_route_choices.clear();
            self.current_spec().map(|s| s.room_id.clone())
        };

        Some(ClaimedReward {
            relic,
            next_room,
            bonus_artifact,
        })
    }

    /// Locks in branch `choice_index` for `current_stage` and returns the selected `room_id`.
    pub fn select_next_route(&mut self, choice_index: usize) -> Option<String> {
        if choice_index >= self.pending_route_choices.len() {
            return None;
        }
        let chosen = self.pending_route_choices[choice_index].clone();
        let bp = self.blueprint.as_mut()?;
        let slot = bp.stages.get_mut(self.current_stage)?;
        *slot = chosen.clone();
        self.pending_route_choices.clear();
        Some(chosen.room_id)
    }

    /// Total chambers cleared across completed Endless loops plus the current loop.
    #[must_use]
    pub fn total_chambers_cleared(&self, won_current_boss: bool) -> usize {
        let stages_per_loop = self.total_stages();
        let prior = (self.loop_depth.max(1).saturating_sub(1) as usize) * stages_per_loop;
        prior
            + if won_current_boss {
                stages_per_loop
            } else {
                self.current_stage
            }
    }

    /// Total scheduled chambers across all loops entered so far.
    #[must_use]
    pub fn total_chambers_across_loops(&self) -> usize {
        (self.loop_depth.max(1) as usize) * self.total_stages()
    }

    /// Advances an active victorious Roguelite run into the next Endless loop, returning its opening room.
    pub fn descend_to_next_loop(&mut self) -> Option<String> {
        if !self.active {
            return None;
        }
        let seed = self.seed()?;
        self.loop_depth = self.loop_depth.max(1).saturating_add(1);
        self.blueprint = Some(RunBlueprint::generate_with_ascension(
            seed,
            3,
            self.loop_depth,
            self.ascension_level,
        ));
        self.current_stage = 0;
        self.pending_rewards.clear();
        self.pending_route_choices.clear();
        self.stage_cleared = false;
        self.awaiting_reward_delay = 0.0;
        self.shrine_used_this_stage = false;
        self.unlocked_ascension = None;
        self.current_spec().map(|s| s.room_id.clone())
    }

    /// Resets Roguelite state back to inactive Hub Campaign mode.
    pub fn abort(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_blueprint_is_deterministic_non_repeating_and_ends_with_boss() {
        let bp_a = RunBlueprint::generate(4242, 3);
        let bp_b = RunBlueprint::generate(4242, 3);
        assert_eq!(bp_a, bp_b);
        assert_eq!(bp_a.stages.len(), 4);
        assert_eq!(bp_a.branch_options.len(), 4);
        assert_eq!(bp_a.branch_options[0].len(), 1);
        assert_eq!(bp_a.branch_options[1].len(), 2);
        assert_eq!(bp_a.branch_options[2].len(), 2);
        assert_eq!(bp_a.branch_options[3].len(), 1);
        assert!(bp_a.stages[0..3].iter().all(|s| !s.is_boss_stage));
        assert_eq!(bp_a.stages[0].mutator, ChamberMutator::Standard);

        let all_branch_rooms: std::collections::HashSet<&str> = bp_a.branch_options[0..3]
            .iter()
            .flatten()
            .map(|s| s.room_id.as_str())
            .collect();
        assert_eq!(
            all_branch_rooms.len(),
            5,
            "3-chamber branching run must use all 5 distinct arenas across paths"
        );

        let bp_seven = RunBlueprint::generate(7777, 7);
        let seven_rooms: std::collections::HashSet<&str> = bp_seven.stages[0..7]
            .iter()
            .map(|s| s.room_id.as_str())
            .collect();
        assert_eq!(
            seven_rooms.len(),
            7,
            "7-chamber run must cover all 7 authored arenas without repeats"
        );

        let Some(last) = bp_a.stages.last() else {
            panic!("blueprint must contain boss stage");
        };
        assert_eq!(last.room_id, "boss_altar");
        assert!(last.is_boss_stage);
        assert!(last.boss_override.is_some());
        assert!(bp_a.stages[2].enemy_hp_scale > bp_a.stages[0].enemy_hp_scale);

        let bosses: std::collections::HashSet<EnemyKind> = (1..60_u64)
            .filter_map(|seed| RunBlueprint::generate(seed, 3).stages.last()?.boss_override)
            .collect();
        assert!(bosses.contains(&EnemyKind::SanctuaryBoss));
        assert!(bosses.contains(&EnemyKind::ArchAlchemist));
        assert!(bosses.contains(&EnemyKind::AstralArchon));
    }

    #[test]
    fn reward_roll_advances_into_branch_selection_and_applies_route() {
        let mut state = RunState::start_new_run_for_class(999, PlayerClass::RuneWitch);
        assert_eq!(state.total_stages(), 4);
        assert!(!state.is_final_stage());

        state.roll_reward_choices();
        assert_eq!(state.pending_rewards.len(), 3);
        let ids: std::collections::HashSet<&str> = state
            .pending_rewards
            .iter()
            .map(|r| r.modifier.id.as_str())
            .collect();
        assert_eq!(ids.len(), 3);

        let Some(claimed) = state.claim_reward(1) else {
            panic!("claiming reward index 1 should succeed");
        };
        assert_eq!(claimed.next_room, None);
        assert_eq!(state.pending_route_choices.len(), 2);
        assert_eq!(state.current_stage, 1);

        let chosen_id = state.pending_route_choices[1].room_id.clone();
        let Some(routed_room) = state.select_next_route(1) else {
            panic!("selecting branch 1 should return next room");
        };
        assert_eq!(routed_room, chosen_id);
        assert!(state.pending_route_choices.is_empty());
        assert_eq!(
            state.current_spec().map(|s| s.room_id.as_str()),
            Some(chosen_id.as_str())
        );
        assert_eq!(state.picked_relic_ids, vec![claimed.relic.modifier.id]);
    }

    #[test]
    fn elite_gauntlet_guarantees_rare_plus_relic_and_bonus_artifact() {
        let mut state = RunState::start_new_run(1337);
        if let Some(bp) = state.blueprint.as_mut() {
            bp.stages[0].mutator = ChamberMutator::EliteGauntlet;
        }
        state.roll_reward_choices();
        assert_eq!(state.pending_rewards.len(), 3);
        assert!(
            state
                .pending_rewards
                .iter()
                .any(|r| r.rarity != RelicRarity::Common),
            "EliteGauntlet must guarantee at least one Rare or Eldritch relic"
        );

        let Some(claimed) = state.claim_reward(0) else {
            panic!("claiming reward from EliteGauntlet should succeed");
        };
        assert!(claimed.bonus_artifact.is_some());
    }

    #[test]
    fn relic_catalog_has_twenty_four_unique_entries_and_filters_by_class() {
        let catalog = relic_catalog();
        assert_eq!(catalog.len(), 24);
        let ids: std::collections::HashSet<&str> =
            catalog.iter().map(|r| r.modifier.id.as_str()).collect();
        assert_eq!(ids.len(), 24);

        let mut witch_state = RunState::start_new_run_for_class(555, PlayerClass::RuneWitch);
        for stage in 0..3 {
            witch_state.current_stage = stage;
            witch_state.roll_reward_choices();
            assert!(witch_state.pending_rewards.iter().all(|r| {
                r.class_filter != Some(PlayerClass::IronPriest)
                    && r.class_filter != Some(PlayerClass::ShadowHunter)
                    && r.class_filter != Some(PlayerClass::BloodAlchemist)
            }));
        }

        let mut hunter_state = RunState::start_new_run_for_class(777, PlayerClass::ShadowHunter);
        for stage in 0..3 {
            hunter_state.current_stage = stage;
            hunter_state.roll_reward_choices();
            assert!(hunter_state.pending_rewards.iter().all(|r| {
                r.class_filter != Some(PlayerClass::IronPriest)
                    && r.class_filter != Some(PlayerClass::RuneWitch)
                    && r.class_filter != Some(PlayerClass::BloodAlchemist)
            }));
        }

        let mut alchemist_state =
            RunState::start_new_run_for_class(888, PlayerClass::BloodAlchemist);
        for stage in 0..3 {
            alchemist_state.current_stage = stage;
            alchemist_state.roll_reward_choices();
            assert!(alchemist_state.pending_rewards.iter().all(|r| {
                r.class_filter != Some(PlayerClass::IronPriest)
                    && r.class_filter != Some(PlayerClass::RuneWitch)
                    && r.class_filter != Some(PlayerClass::ShadowHunter)
            }));
        }
    }

    #[test]
    fn endless_loop_descent_scales_chambers_and_preserves_relics() {
        let mut state = RunState::start_new_run_for_class(4242, PlayerClass::ShadowHunter);
        state.picked_relic_ids.push("umbral_quiver".to_string());
        state.outcome_recorded = true;
        assert_eq!(state.loop_depth, 1);
        assert_eq!(state.total_chambers_cleared(true), 4);

        let loop1_hp = state
            .blueprint
            .as_ref()
            .map_or(0.0, |b| b.stages[0].enemy_hp_scale);
        let Some(next_room) = state.descend_to_next_loop() else {
            panic!("descend_to_next_loop should succeed for active run");
        };
        assert!(!next_room.is_empty());
        assert_eq!(state.loop_depth, 2);
        assert_eq!(state.current_stage, 0);
        assert!(state.outcome_recorded);
        assert_eq!(state.picked_relic_ids, vec!["umbral_quiver".to_string()]);
        assert_eq!(state.total_chambers_across_loops(), 8);
        assert_eq!(state.total_chambers_cleared(false), 4);
        assert_eq!(state.total_chambers_cleared(true), 8);

        let loop2_hp = state
            .blueprint
            .as_ref()
            .map_or(0.0, |b| b.stages[0].enemy_hp_scale);
        let loop2_dmg = state
            .blueprint
            .as_ref()
            .map_or(0.0, |b| b.stages[0].enemy_damage_scale);
        assert!(loop2_hp > loop1_hp);
        assert!(loop2_dmg > 1.0);
    }

    #[test]
    fn alchemy_shrine_enforces_costs_rerolls_and_single_use_per_stage() {
        let mut state = RunState::start_new_run_for_class(888, PlayerClass::IronPriest);
        state.roll_reward_choices();
        let initial_ids: Vec<String> = state
            .pending_rewards
            .iter()
            .map(|r| r.modifier.id.clone())
            .collect();

        let mut combat = PlayerCombatState::new(PlayerClass::IronPriest);
        let Ok(reroll) = state.use_shrine(ShrineOffer::RuneReroll, &mut combat) else {
            panic!("rune reroll should succeed with starting mana");
        };
        assert_eq!(reroll, ShrineOutcome::RewardsRerolled { mana_cost: 30 });
        assert_eq!(combat.blue_mana, 50);
        assert_eq!(combat.green_mana, 30);
        let rerolled_ids: Vec<String> = state
            .pending_rewards
            .iter()
            .map(|r| r.modifier.id.clone())
            .collect();
        assert_ne!(initial_ids, rerolled_ids);

        assert!(state
            .use_shrine(ShrineOffer::BloodOffering, &mut combat)
            .is_err());

        assert!(state.claim_reward(0).is_some());
        assert!(!state.shrine_used_this_stage);
        assert!(state
            .use_shrine(ShrineOffer::BloodOffering, &mut combat)
            .is_ok());
        assert_eq!(combat.health, 100);
    }

    #[test]
    fn daily_seed_is_deterministic_per_day_and_in_range() {
        let a = daily_seed_for_day(20_790);
        let b = daily_seed_for_day(20_790);
        let c = daily_seed_for_day(20_791);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!((100_000..1_000_000).contains(&a));
    }

    #[test]
    fn weighted_pick_favors_higher_weight_entries() {
        let mut rng = SeededRng::new(2026);
        let mut counts = [0_usize; 3];
        for _ in 0..400 {
            if let Some(idx) = rng.weighted_pick_index(&[70, 25, 5]) {
                counts[idx] += 1;
            }
        }
        assert!(counts[0] > counts[1]);
        assert!(counts[1] > counts[2]);
    }

    #[test]
    fn stitched_blueprint_builds_multi_room_chains_and_applies_ascension() {
        let bp_a0 = RunBlueprint::generate_with_ascension(1337, 3, 1, 0);
        let bp_a5 = RunBlueprint::generate_with_ascension(1337, 3, 1, 5);
        assert_eq!(bp_a0.stages[0].stitched_room_ids.len(), 2);
        assert_eq!(bp_a0.branch_options[1][0].stitched_room_ids.len(), 2);
        assert_eq!(bp_a0.branch_options[2][0].stitched_room_ids.len(), 3);
        assert_eq!(
            bp_a0.stages[3].stitched_room_ids,
            vec!["boss_altar".to_string()]
        );
        assert_ne!(bp_a5.stages[0].mutator, ChamberMutator::Standard);
        assert!(bp_a5.stages[0].enemy_hp_scale > bp_a0.stages[0].enemy_hp_scale);
        assert!(bp_a5.stages[0].enemy_damage_scale > bp_a0.stages[0].enemy_damage_scale);

        let run_a5 = RunState::start_new_run_with_ascension(1337, PlayerClass::IronPriest, 5);
        assert_eq!(run_a5.post_chamber_heal_amount(), 15);
    }
}
