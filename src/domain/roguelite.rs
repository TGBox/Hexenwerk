//! Pure deterministic Stage 2 Roguelite run planner, seeded RNG, and relic reward tables.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::domain::combat::ArtifactKind;
use crate::domain::level::RoomDefinition;
use crate::domain::modifiers::{ModifierDef, ModifierEffect};

const DEFAULT_SEED_NONZERO: u64 = 0x9E37_79B9_7F4A_7C15;

/// Authoritative Stage 2 Roguelite combat chamber pool `(room_id, localized_name_de)`.
pub const ROGUELITE_CHAMBER_POOL: [(&str, &str); 5] = [
    ("wing_catacombs", "Katakomben"),
    ("wing_belfry", "Glockenturm"),
    ("chamber_alchemist_vault", "Alchemie-Gewölbe"),
    ("chamber_rune_library", "Runen-Bibliothek"),
    ("chamber_crypt_bridge", "Krypta-Brücke"),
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
            description_de: "+22 % Waffenschaden",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "quicksilver_rune".to_string(),
                label_de: "Quecksilber-Rune".to_string(),
                effects: vec![ModifierEffect::FireCooldownMultiplier(0.82)],
            },
            rarity: RelicRarity::Common,
            description_de: "-18 % Abklingzeit (schnelleres Feuern)",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "aether_spring".to_string(),
                label_de: "Äther-Quelle".to_string(),
                effects: vec![ModifierEffect::ManaCostMultiplier(0.78)],
            },
            rarity: RelicRarity::Common,
            description_de: "-22 % Manakosten für Zauber",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "alchemist_alembic".to_string(),
                label_de: "Alchemisten-Alembik".to_string(),
                effects: vec![ModifierEffect::ArtifactPotencyMultiplier(1.30)],
            },
            rarity: RelicRarity::Common,
            description_de: "+30 % Stärke für alle Artefakte",
        },
        RelicEntry {
            modifier: ModifierDef {
                id: "wrath_catalyst".to_string(),
                label_de: "Zorn-Katalysator".to_string(),
                effects: vec![ModifierEffect::OverdriveChargeMultiplier(1.35)],
            },
            rarity: RelicRarity::Common,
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
            description_de: "FLUCH: +55 % Schaden & +10 LP/Kill, aber +25 % erlittener Schaden",
        },
    ]
}

/// Single chamber entry within a generated Roguelite run.
#[derive(Debug, Clone, PartialEq)]
pub struct RunStageSpec {
    /// Zero-based chamber index inside the run.
    pub stage_index: usize,
    /// Authored room template identifier loaded from `assets/rooms/<room_id>.ron`.
    pub room_id: String,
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
}

/// Deterministic sequence of combat chambers and final boss arena built from a seed.
#[derive(Debug, Clone, PartialEq)]
pub struct RunBlueprint {
    /// Run seed driving chamber sequence and reward rolls.
    pub seed: u64,
    /// Ordered chambers culminating in the final boss stage.
    pub stages: Vec<RunStageSpec>,
}

fn shuffle_pool<'a>(pool: &mut [(&'a str, &'a str)], rng: &mut SeededRng) {
    for i in (1..pool.len()).rev() {
        let j = rng.next_usize(i + 1);
        pool.swap(i, j);
    }
}

impl RunBlueprint {
    /// Generates a deterministic Roguelite blueprint with `combat_chambers` wing encounters plus the Boss Altar.
    #[must_use]
    pub fn generate(seed: u64, combat_chambers: usize) -> Self {
        let mut rng = SeededRng::new(seed);
        let chamber_count = combat_chambers.max(1);
        let mut pool = ROGUELITE_CHAMBER_POOL;
        shuffle_pool(&mut pool, &mut rng);

        let mut stages = Vec::with_capacity(chamber_count + 1);
        let mut pool_cursor = 0_usize;
        let mut last_room_id: Option<&str> = None;
        let mut prev_non_standard_mutator: Option<ChamberMutator> = None;

        let mutator_options = [
            ChamberMutator::Standard,
            ChamberMutator::EliteGauntlet,
            ChamberMutator::ArcaneLeyline,
            ChamberMutator::BloodEclipse,
        ];
        let mutator_weights = [25_u32, 30, 25, 20];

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

            let mutator = if idx == 0 {
                ChamberMutator::Standard
            } else {
                let mut picked =
                    mutator_options[rng.weighted_pick_index(&mutator_weights).unwrap_or(0)];
                if picked != ChamberMutator::Standard && Some(picked) == prev_non_standard_mutator {
                    picked =
                        mutator_options[rng.weighted_pick_index(&mutator_weights).unwrap_or(0)];
                }
                if picked != ChamberMutator::Standard {
                    prev_non_standard_mutator = Some(picked);
                }
                picked
            };

            let title_de = if mutator == ChamberMutator::Standard {
                format!("Kammer {}: {room_name}", idx + 1)
            } else {
                format!(
                    "Kammer {}: {room_name} [{}]",
                    idx + 1,
                    mutator.display_name_de()
                )
            };

            stages.push(RunStageSpec {
                stage_index: idx,
                room_id: room_id.to_string(),
                title_de,
                mutator,
                enemy_hp_scale: (1.0 + 0.15 * (idx as f32)) * mutator.hp_multiplier(),
                enemy_damage_scale: mutator.damage_multiplier(),
                is_boss_stage: false,
            });
        }

        stages.push(RunStageSpec {
            stage_index: chamber_count,
            room_id: "boss_altar".to_string(),
            title_de: "Endkammer: Boss-Altar".to_string(),
            mutator: ChamberMutator::Standard,
            enemy_hp_scale: 1.15,
            enemy_damage_scale: 1.0,
            is_boss_stage: true,
        });

        Self { seed, stages }
    }

    /// Returns true if every stage references a loaded room defining Stage 2 doorway connectors.
    #[must_use]
    pub fn validate_rooms(&self, rooms: &HashMap<String, RoomDefinition>) -> bool {
        !self.stages.is_empty()
            && self.stages.iter().all(|stage| {
                rooms
                    .get(&stage.room_id)
                    .is_some_and(|r| !r.connectors.is_empty())
            })
    }
}

/// Outcome returned when claiming a post-chamber Roguelite reward.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedReward {
    /// Selected rune/alchemy relic applied to `PlayerCombatState.modifiers`.
    pub relic: RelicEntry,
    /// Next chamber room identifier, if any remains in the run.
    pub next_room: Option<String>,
    /// Bonus portable artifact granted by an `EliteGauntlet` chamber clear.
    pub bonus_artifact: Option<ArtifactKind>,
}

/// Active runtime state of a Roguelite run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunState {
    /// Whether a Roguelite run is currently in progress.
    pub active: bool,
    /// Generated chamber sequence for the current run.
    pub blueprint: Option<RunBlueprint>,
    /// Zero-based index into `blueprint.stages`.
    pub current_stage: usize,
    /// Up to 3 relic choices rolled after clearing the current combat chamber.
    pub pending_rewards: Vec<RelicEntry>,
    /// Relic IDs already claimed in this run to prioritize fresh synergies.
    pub picked_relic_ids: Vec<String>,
    /// True once all enemies in the current chamber fell and countdown before reward screen started.
    pub stage_cleared: bool,
    /// Countdown timer in seconds before opening the post-chamber reward screen.
    pub awaiting_reward_delay: f32,
    /// Total active combat time accumulated across the run in seconds.
    pub elapsed_secs: f32,
    /// Guard ensuring victory/defeat is recorded into `RogueliteStats` at most once per run.
    pub outcome_recorded: bool,
}

impl RunState {
    /// Initializes an active 4-chamber (3 wing chambers + Boss Altar) Roguelite run from `seed`.
    #[must_use]
    pub fn start_new_run(seed: u64) -> Self {
        Self {
            active: true,
            blueprint: Some(RunBlueprint::generate(seed, 3)),
            current_stage: 0,
            pending_rewards: Vec::new(),
            picked_relic_ids: Vec::new(),
            stage_cleared: false,
            awaiting_reward_delay: 0.0,
            elapsed_secs: 0.0,
            outcome_recorded: false,
        }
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
        let mix = (self.current_stage as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rng = SeededRng::new(base_seed ^ mix);

        let catalog = relic_catalog();
        let mut pool: Vec<RelicEntry> = catalog
            .iter()
            .filter(|entry| !self.picked_relic_ids.contains(&entry.modifier.id))
            .cloned()
            .collect();
        if pool.len() < 3 {
            pool = catalog;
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

    /// Claims reward `index`, advances to the next stage, and returns a `ClaimedReward`.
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
            ];
            Some(candidates[cleared_stage_idx % candidates.len()])
        } else {
            None
        };

        self.picked_relic_ids.push(relic.modifier.id.clone());
        self.pending_rewards.clear();
        self.stage_cleared = false;
        self.awaiting_reward_delay = 0.0;
        self.current_stage = self.current_stage.saturating_add(1);

        let next_room = self.current_spec().map(|s| s.room_id.clone());
        Some(ClaimedReward {
            relic,
            next_room,
            bonus_artifact,
        })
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
        assert!(bp_a.stages[0..3].iter().all(|s| !s.is_boss_stage));
        assert_eq!(bp_a.stages[0].mutator, ChamberMutator::Standard);

        let combat_rooms: std::collections::HashSet<&str> = bp_a.stages[0..3]
            .iter()
            .map(|s| s.room_id.as_str())
            .collect();
        assert_eq!(
            combat_rooms.len(),
            3,
            "3-chamber run must pick 3 distinct arenas from the 5-room pool"
        );

        let bp_five = RunBlueprint::generate(7777, 5);
        let five_rooms: std::collections::HashSet<&str> = bp_five.stages[0..5]
            .iter()
            .map(|s| s.room_id.as_str())
            .collect();
        assert_eq!(
            five_rooms.len(),
            5,
            "5-chamber run must cover all 5 authored arenas without repeats"
        );

        let Some(last) = bp_a.stages.last() else {
            panic!("blueprint must contain boss stage");
        };
        assert_eq!(last.room_id, "boss_altar");
        assert!(last.is_boss_stage);
        assert!(bp_a.stages[2].enemy_hp_scale > bp_a.stages[0].enemy_hp_scale);
    }

    #[test]
    fn reward_roll_returns_three_distinct_relics_and_advances_stage() {
        let mut state = RunState::start_new_run(999);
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
        assert!(claimed.next_room.is_some());
        assert_eq!(claimed.bonus_artifact, None);
        assert_eq!(state.current_stage, 1);
        assert!(state.pending_rewards.is_empty());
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
    fn relic_catalog_has_fifteen_unique_entries() {
        let catalog = relic_catalog();
        assert_eq!(catalog.len(), 15);
        let ids: std::collections::HashSet<&str> =
            catalog.iter().map(|r| r.modifier.id.as_str()).collect();
        assert_eq!(ids.len(), 15);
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
}
