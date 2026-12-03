//! Pure deterministic combat rules, classes, weapons, mana pools, and hit geometry.

use serde::{Deserialize, Serialize};

use crate::domain::modifiers::CombatModifiers;
use crate::domain::persistence::{MetaProgression, MetaUpgradeId};

/// Playable hero archetypes available in Hexenwerk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PlayerClass {
    /// Heavy melee bruiser with fiery banishment magic.
    #[default]
    IronPriest,
    /// Agile spellcaster wielding frost shards and storm lightning.
    RuneWitch,
    /// Swift precision hunter wielding shadow bolts, sickle cleaves, and hex spores.
    ShadowHunter,
    /// Blood-alchemy ritualist wielding a soul-cleaving scythe, lingering plague flasks, and blood lances.
    BloodAlchemist,
}

impl PlayerClass {
    /// Canonical list of all playable hero classes.
    pub const ALL: [Self; 4] = [
        Self::IronPriest,
        Self::RuneWitch,
        Self::ShadowHunter,
        Self::BloodAlchemist,
    ];

    /// Returns the localized German class name.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::IronPriest => "Eisenpriester",
            Self::RuneWitch => "Runenhexe",
            Self::ShadowHunter => "Schattenjäger",
            Self::BloodAlchemist => "Blut-Alchemist",
        }
    }

    /// Returns a concise German tactical summary for class selection UI.
    #[must_use]
    pub const fn description_de(self) -> &'static str {
        match self {
            Self::IronPriest => "Wuchtiger Nahkampf & Bann-Magie",
            Self::RuneWitch => "Schnelle Kristall-Salven & Elementar-Zauber",
            Self::ShadowHunter => "Präzise Schattenbolzen, Sichel-Hiebe & Fluch-Salven",
            Self::BloodAlchemist => "Seelen-Sense, Seuchen-Flakons & Blut-Alchemie",
        }
    }

    /// Returns the ordered 3-weapon loadout for this class.
    #[must_use]
    pub const fn weapons(self) -> [WeaponId; 3] {
        match self {
            Self::IronPriest => [
                WeaponId::IronMace,
                WeaponId::SerpentStaff,
                WeaponId::BaneTorch,
            ],
            Self::RuneWitch => [
                WeaponId::CrystalDagger,
                WeaponId::FrostShardStaff,
                WeaponId::StormGrimoire,
            ],
            Self::ShadowHunter => [
                WeaponId::NightSickle,
                WeaponId::DuskCrossbow,
                WeaponId::HexCenser,
            ],
            Self::BloodAlchemist => [
                WeaponId::SoulScythe,
                WeaponId::PlagueFlask,
                WeaponId::BloodLance,
            ],
        }
    }

    /// Returns the class maximum health points.
    #[must_use]
    pub const fn max_health(self) -> i32 {
        match self {
            Self::IronPriest => 120,
            Self::RuneWitch => 95,
            Self::ShadowHunter => 105,
            Self::BloodAlchemist => 110,
        }
    }

    /// Returns horizontal movement speed in meters per second.
    #[must_use]
    pub const fn move_speed(self) -> f32 {
        match self {
            Self::IronPriest => 7.2,
            Self::RuneWitch => 8.2,
            Self::ShadowHunter => 8.6,
            Self::BloodAlchemist => 7.9,
        }
    }

    /// Cycles to the next hero class.
    pub fn toggle(&mut self) {
        *self = match self {
            Self::IronPriest => Self::RuneWitch,
            Self::RuneWitch => Self::ShadowHunter,
            Self::ShadowHunter => Self::BloodAlchemist,
            Self::BloodAlchemist => Self::IronPriest,
        };
    }
}

/// Dual-mana resource pools shared across all weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ManaPoolKind {
    /// Blue arcane mana.
    Blue,
    /// Green eldritch mana.
    Green,
}

impl ManaPoolKind {
    /// Returns the localized German name of this mana pool.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::Blue => "Blaues Mana",
            Self::Green => "Grünes Mana",
        }
    }
}

/// Unique identifier for each of the 12 class weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeaponId {
    IronMace,
    SerpentStaff,
    BaneTorch,
    CrystalDagger,
    FrostShardStaff,
    StormGrimoire,
    NightSickle,
    DuskCrossbow,
    HexCenser,
    SoulScythe,
    PlagueFlask,
    BloodLance,
}

impl WeaponId {
    /// Returns all twelve weapon identifiers in canonical order.
    pub const ALL: [Self; 12] = [
        Self::IronMace,
        Self::SerpentStaff,
        Self::BaneTorch,
        Self::CrystalDagger,
        Self::FrostShardStaff,
        Self::StormGrimoire,
        Self::NightSickle,
        Self::DuskCrossbow,
        Self::HexCenser,
        Self::SoulScythe,
        Self::PlagueFlask,
        Self::BloodLance,
    ];

    /// Stable snake_case asset key used for texture override paths.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::IronMace => "iron_mace",
            Self::SerpentStaff => "serpent_staff",
            Self::BaneTorch => "bane_torch",
            Self::CrystalDagger => "crystal_dagger",
            Self::FrostShardStaff => "frost_shard_staff",
            Self::StormGrimoire => "storm_grimoire",
            Self::NightSickle => "night_sickle",
            Self::DuskCrossbow => "dusk_crossbow",
            Self::HexCenser => "hex_censer",
            Self::SoulScythe => "soul_scythe",
            Self::PlagueFlask => "plague_flask",
            Self::BloodLance => "blood_lance",
        }
    }

    /// Returns whether this weapon primarily swings as a close-quarters melee weapon.
    #[must_use]
    pub const fn is_melee(self) -> bool {
        matches!(
            self,
            Self::IronMace | Self::CrystalDagger | Self::NightSickle | Self::SoulScythe
        )
    }
}

/// Attack resolution model for a weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeliveryKind {
    /// Short-range melee cleave along the aim ray.
    Melee {
        /// Maximum strike reach in meters.
        range: f32,
        /// Forgiving cylinder padding around targets in meters.
        hit_radius: f32,
    },
    /// One or more physical projectiles travelling through the world.
    Projectile {
        /// Travel speed in meters per second.
        speed: f32,
        /// Projectile collision radius in meters.
        radius: f32,
        /// Number of projectiles fired per cast.
        count: u8,
        /// Horizontal angular spacing between adjacent projectiles in degrees.
        spread_deg: f32,
        /// Radial area-of-effect blast radius on impact (`0.0` for single-target).
        splash_radius: f32,
        /// Maximum lifetime before despawn in seconds.
        max_lifetime: f32,
    },
    /// Instantaneous arcane hitscan beam.
    Hitscan {
        /// Maximum beam range in meters.
        range: f32,
    },
}

/// Static data specification for a weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponSpec {
    /// Weapon identifier.
    pub id: WeaponId,
    /// Localized German display name.
    pub name_de: &'static str,
    /// One-based HUD slot index (`1..=3`).
    pub slot: u8,
    /// Optional mana cost `(pool, amount)` per shot.
    pub mana_cost: Option<(ManaPoolKind, i32)>,
    /// Base damage per hit or projectile.
    pub damage: i32,
    /// Minimum delay between consecutive attacks in seconds.
    pub cooldown_secs: f32,
    /// Camera shake trauma added when firing (`0.0..1.0`).
    pub recoil_trauma: f32,
    /// Attack delivery behavior.
    pub delivery: DeliveryKind,
}

/// Returns the authoritative static specification for `id` in normal mode.
#[must_use]
pub const fn weapon_spec(id: WeaponId) -> WeaponSpec {
    weapon_spec_for_mode(id, false)
}

/// Returns the weapon specification for `id` in normal (`false`) or Tome-of-Overdrive (`true`) mode.
#[must_use]
pub const fn weapon_spec_for_mode(id: WeaponId, overdrive: bool) -> WeaponSpec {
    match (id, overdrive) {
        (WeaponId::IronMace, false) => WeaponSpec {
            id,
            name_de: "Streitkolben",
            slot: 1,
            mana_cost: None,
            damage: 34,
            cooldown_secs: 0.52,
            recoil_trauma: 0.24,
            delivery: DeliveryKind::Melee {
                range: 2.75,
                hit_radius: 0.45,
            },
        },
        (WeaponId::IronMace, true) => WeaponSpec {
            id,
            name_de: "Streitkolben",
            slot: 1,
            mana_cost: None,
            damage: 54,
            cooldown_secs: 0.36,
            recoil_trauma: 0.34,
            delivery: DeliveryKind::Melee {
                range: 3.60,
                hit_radius: 0.75,
            },
        },
        (WeaponId::SerpentStaff, false) => WeaponSpec {
            id,
            name_de: "Schlangenstab",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Blue, 4)),
            damage: 28,
            cooldown_secs: 0.34,
            recoil_trauma: 0.16,
            delivery: DeliveryKind::Projectile {
                speed: 26.0,
                radius: 0.20,
                count: 1,
                spread_deg: 0.0,
                splash_radius: 0.0,
                max_lifetime: 2.2,
            },
        },
        (WeaponId::SerpentStaff, true) => WeaponSpec {
            id,
            name_de: "Schlangenstab",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Blue, 4)),
            damage: 26,
            cooldown_secs: 0.28,
            recoil_trauma: 0.24,
            delivery: DeliveryKind::Projectile {
                speed: 30.0,
                radius: 0.22,
                count: 3,
                spread_deg: 6.0,
                splash_radius: 0.0,
                max_lifetime: 2.4,
            },
        },
        (WeaponId::BaneTorch, false) => WeaponSpec {
            id,
            name_de: "Bann-Fackel",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 8)),
            damage: 58,
            cooldown_secs: 0.68,
            recoil_trauma: 0.36,
            delivery: DeliveryKind::Projectile {
                speed: 19.0,
                radius: 0.28,
                count: 1,
                spread_deg: 0.0,
                splash_radius: 2.8,
                max_lifetime: 2.8,
            },
        },
        (WeaponId::BaneTorch, true) => WeaponSpec {
            id,
            name_de: "Bann-Fackel",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 8)),
            damage: 88,
            cooldown_secs: 0.50,
            recoil_trauma: 0.45,
            delivery: DeliveryKind::Projectile {
                speed: 23.0,
                radius: 0.34,
                count: 1,
                spread_deg: 0.0,
                splash_radius: 4.4,
                max_lifetime: 3.0,
            },
        },
        (WeaponId::CrystalDagger, false) => WeaponSpec {
            id,
            name_de: "Kristalldolch",
            slot: 1,
            mana_cost: None,
            damage: 20,
            cooldown_secs: 0.28,
            recoil_trauma: 0.14,
            delivery: DeliveryKind::Melee {
                range: 2.45,
                hit_radius: 0.38,
            },
        },
        (WeaponId::CrystalDagger, true) => WeaponSpec {
            id,
            name_de: "Kristalldolch",
            slot: 1,
            mana_cost: None,
            damage: 28,
            cooldown_secs: 0.22,
            recoil_trauma: 0.18,
            delivery: DeliveryKind::Projectile {
                speed: 34.0,
                radius: 0.18,
                count: 2,
                spread_deg: 4.0,
                splash_radius: 0.0,
                max_lifetime: 1.4,
            },
        },
        (WeaponId::FrostShardStaff, false) => WeaponSpec {
            id,
            name_de: "Eissplitter-Stab",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Blue, 3)),
            damage: 13,
            cooldown_secs: 0.38,
            recoil_trauma: 0.18,
            delivery: DeliveryKind::Projectile {
                speed: 31.0,
                radius: 0.16,
                count: 3,
                spread_deg: 5.5,
                splash_radius: 0.0,
                max_lifetime: 1.8,
            },
        },
        (WeaponId::FrostShardStaff, true) => WeaponSpec {
            id,
            name_de: "Eissplitter-Stab",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Blue, 3)),
            damage: 16,
            cooldown_secs: 0.30,
            recoil_trauma: 0.24,
            delivery: DeliveryKind::Projectile {
                speed: 35.0,
                radius: 0.18,
                count: 5,
                spread_deg: 5.0,
                splash_radius: 0.0,
                max_lifetime: 2.0,
            },
        },
        (WeaponId::StormGrimoire, false) => WeaponSpec {
            id,
            name_de: "Blitz-Grimoire",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 7)),
            damage: 48,
            cooldown_secs: 0.48,
            recoil_trauma: 0.30,
            delivery: DeliveryKind::Hitscan { range: 38.0 },
        },
        (WeaponId::StormGrimoire, true) => WeaponSpec {
            id,
            name_de: "Blitz-Grimoire",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 7)),
            damage: 78,
            cooldown_secs: 0.34,
            recoil_trauma: 0.38,
            delivery: DeliveryKind::Hitscan { range: 44.0 },
        },
        (WeaponId::NightSickle, false) => WeaponSpec {
            id,
            name_de: "Nachtsichel",
            slot: 1,
            mana_cost: None,
            damage: 26,
            cooldown_secs: 0.34,
            recoil_trauma: 0.14,
            delivery: DeliveryKind::Melee {
                range: 2.9,
                hit_radius: 0.42,
            },
        },
        (WeaponId::NightSickle, true) => WeaponSpec {
            id,
            name_de: "Nachtsichel (Überladen)",
            slot: 1,
            mana_cost: None,
            damage: 22,
            cooldown_secs: 0.24,
            recoil_trauma: 0.16,
            delivery: DeliveryKind::Projectile {
                speed: 29.0,
                radius: 0.14,
                count: 3,
                spread_deg: 9.0,
                splash_radius: 0.0,
                max_lifetime: 1.5,
            },
        },
        (WeaponId::DuskCrossbow, false) => WeaponSpec {
            id,
            name_de: "Dämmer-Armbrust",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Blue, 7)),
            damage: 42,
            cooldown_secs: 0.56,
            recoil_trauma: 0.16,
            delivery: DeliveryKind::Projectile {
                speed: 44.0,
                radius: 0.12,
                count: 1,
                spread_deg: 0.0,
                splash_radius: 0.0,
                max_lifetime: 2.2,
            },
        },
        (WeaponId::DuskCrossbow, true) => WeaponSpec {
            id,
            name_de: "Dämmer-Armbrust (Überladen)",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Blue, 5)),
            damage: 38,
            cooldown_secs: 0.34,
            recoil_trauma: 0.18,
            delivery: DeliveryKind::Projectile {
                speed: 52.0,
                radius: 0.13,
                count: 2,
                spread_deg: 3.5,
                splash_radius: 0.0,
                max_lifetime: 2.4,
            },
        },
        (WeaponId::HexCenser, false) => WeaponSpec {
            id,
            name_de: "Fluch-Weihrauchfass",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 11)),
            damage: 19,
            cooldown_secs: 0.72,
            recoil_trauma: 0.24,
            delivery: DeliveryKind::Projectile {
                speed: 25.0,
                radius: 0.18,
                count: 4,
                spread_deg: 11.0,
                splash_radius: 1.4,
                max_lifetime: 1.6,
            },
        },
        (WeaponId::HexCenser, true) => WeaponSpec {
            id,
            name_de: "Fluch-Weihrauchfass (Überladen)",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 8)),
            damage: 22,
            cooldown_secs: 0.48,
            recoil_trauma: 0.26,
            delivery: DeliveryKind::Projectile {
                speed: 28.0,
                radius: 0.20,
                count: 6,
                spread_deg: 13.0,
                splash_radius: 1.8,
                max_lifetime: 1.8,
            },
        },
        (WeaponId::SoulScythe, false) => WeaponSpec {
            id,
            name_de: "Seelen-Sense",
            slot: 1,
            mana_cost: None,
            damage: 28,
            cooldown_secs: 0.48,
            recoil_trauma: 0.22,
            delivery: DeliveryKind::Melee {
                range: 3.10,
                hit_radius: 0.72,
            },
        },
        (WeaponId::SoulScythe, true) => WeaponSpec {
            id,
            name_de: "Seelen-Sense (Überladen)",
            slot: 1,
            mana_cost: None,
            damage: 44,
            cooldown_secs: 0.34,
            recoil_trauma: 0.30,
            delivery: DeliveryKind::Melee {
                range: 4.00,
                hit_radius: 1.05,
            },
        },
        (WeaponId::PlagueFlask, false) => WeaponSpec {
            id,
            name_de: "Seuchen-Flakon",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Green, 5)),
            damage: 24,
            cooldown_secs: 0.46,
            recoil_trauma: 0.20,
            delivery: DeliveryKind::Projectile {
                speed: 20.0,
                radius: 0.24,
                count: 1,
                spread_deg: 0.0,
                splash_radius: 2.4,
                max_lifetime: 2.2,
            },
        },
        (WeaponId::PlagueFlask, true) => WeaponSpec {
            id,
            name_de: "Seuchen-Flakon (Überladen)",
            slot: 2,
            mana_cost: Some((ManaPoolKind::Green, 5)),
            damage: 28,
            cooldown_secs: 0.36,
            recoil_trauma: 0.28,
            delivery: DeliveryKind::Projectile {
                speed: 23.0,
                radius: 0.26,
                count: 3,
                spread_deg: 10.0,
                splash_radius: 3.4,
                max_lifetime: 2.4,
            },
        },
        (WeaponId::BloodLance, false) => WeaponSpec {
            id,
            name_de: "Blut-Lanze",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Blue, 6)),
            damage: 48,
            cooldown_secs: 0.44,
            recoil_trauma: 0.24,
            delivery: DeliveryKind::Hitscan { range: 34.0 },
        },
        (WeaponId::BloodLance, true) => WeaponSpec {
            id,
            name_de: "Blut-Lanze (Überladen)",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Blue, 6)),
            damage: 74,
            cooldown_secs: 0.30,
            recoil_trauma: 0.32,
            delivery: DeliveryKind::Hitscan { range: 42.0 },
        },
    }
}

/// Portable inventory artifacts shared across all classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArtifactKind {
    /// Instant health restoration phial.
    QuartzFlask,
    /// Temporary arcane barrier shield.
    AegisSeal,
    /// Area-of-effect frost blast that chills nearby enemies.
    FrostUrn,
    /// Temporal stasis field that slows nearby enemies and projectiles.
    ChronoHourglass,
    /// Short-range forward blink with landing shockwave and brief i-frames.
    PhaseRelic,
}

impl ArtifactKind {
    /// Canonical ordered list of all portable artifacts.
    pub const ALL: [Self; 5] = [
        Self::QuartzFlask,
        Self::AegisSeal,
        Self::FrostUrn,
        Self::ChronoHourglass,
        Self::PhaseRelic,
    ];

    /// Returns the localized German display name for this artifact.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::QuartzFlask => "Quarz-Phiole",
            Self::AegisSeal => "Aegis-Siegel",
            Self::FrostUrn => "Frost-Urne",
            Self::ChronoHourglass => "Zeit-Sanduhr",
            Self::PhaseRelic => "Phasen-Relikt",
        }
    }
}

/// Carried charges for the five portable inventory artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtifactInventory {
    /// Charges of *Quarz-Phiole* (`0..=5`).
    pub quartz_flasks: u8,
    /// Charges of *Aegis-Siegel* (`0..=5`).
    pub aegis_seals: u8,
    /// Charges of *Frost-Urne* (`0..=5`).
    pub frost_urns: u8,
    /// Charges of *Zeit-Sanduhr* (`0..=5`).
    pub chrono_hourglasses: u8,
    /// Charges of *Phasen-Relikt* (`0..=5`).
    pub phase_relics: u8,
}

impl Default for ArtifactInventory {
    fn default() -> Self {
        Self {
            quartz_flasks: 2,
            aegis_seals: 2,
            frost_urns: 2,
            chrono_hourglasses: 1,
            phase_relics: 1,
        }
    }
}

impl ArtifactInventory {
    const MAX_STACK: u8 = 5;

    /// Returns the current charge count for `kind`.
    #[must_use]
    pub const fn count(self, kind: ArtifactKind) -> u8 {
        match kind {
            ArtifactKind::QuartzFlask => self.quartz_flasks,
            ArtifactKind::AegisSeal => self.aegis_seals,
            ArtifactKind::FrostUrn => self.frost_urns,
            ArtifactKind::ChronoHourglass => self.chrono_hourglasses,
            ArtifactKind::PhaseRelic => self.phase_relics,
        }
    }

    /// Adds up to `amount` charges clamped to `MAX_STACK`, returning the actual gain.
    pub fn add(&mut self, kind: ArtifactKind, amount: u8) -> u8 {
        let slot = match kind {
            ArtifactKind::QuartzFlask => &mut self.quartz_flasks,
            ArtifactKind::AegisSeal => &mut self.aegis_seals,
            ArtifactKind::FrostUrn => &mut self.frost_urns,
            ArtifactKind::ChronoHourglass => &mut self.chrono_hourglasses,
            ArtifactKind::PhaseRelic => &mut self.phase_relics,
        };
        let before = *slot;
        *slot = slot.saturating_add(amount).min(Self::MAX_STACK);
        *slot - before
    }

    /// Consumes one charge of `kind`, returning false when empty.
    pub fn consume(&mut self, kind: ArtifactKind) -> bool {
        let slot = match kind {
            ArtifactKind::QuartzFlask => &mut self.quartz_flasks,
            ArtifactKind::AegisSeal => &mut self.aegis_seals,
            ArtifactKind::FrostUrn => &mut self.frost_urns,
            ArtifactKind::ChronoHourglass => &mut self.chrono_hourglasses,
            ArtifactKind::PhaseRelic => &mut self.phase_relics,
        };
        if *slot == 0 {
            return false;
        }
        *slot -= 1;
        true
    }
}

/// Effect produced after successfully activating an artifact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArtifactUseOutcome {
    /// Restored `i32` health points.
    Healed(i32),
    /// Granted `i32` temporary shield capacity.
    ShieldGranted(i32),
    /// Triggered an area-of-effect frost blast.
    FrostNova {
        /// Blast radius in meters.
        radius: f32,
        /// Damage dealt to enemies inside `radius`.
        damage: i32,
        /// Slow duration in seconds.
        chill_secs: f32,
    },
    /// Deployed a temporal stasis zone that slows enemies and hostile projectiles.
    ChronoField {
        /// Zone radius in meters.
        radius: f32,
        /// Active duration in seconds.
        duration_secs: f32,
    },
    /// Teleported forward with brief invulnerability and landing shockwave damage.
    PhaseBlink {
        /// Nominal forward blink distance in meters.
        distance: f32,
        /// Arrival shockwave radius in meters.
        shockwave_radius: f32,
        /// Damage dealt to enemies caught inside `shockwave_radius`.
        damage: i32,
    },
}

/// Reason activating an artifact failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactRejectReason {
    /// No charges left in inventory.
    Empty,
    /// Healing artifact was used while already at full health.
    HealthFull,
}

/// Result of incoming damage applied to the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerDamageOutcome {
    /// Damage absorbed by the active Aegis shield.
    pub absorbed_by_shield: i32,
    /// Damage subtracted from player health.
    pub health_lost: i32,
    /// True if player health reached zero.
    pub dead: bool,
}

/// Tome-of-Overdrive meter charged by landing combat hits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverdriveMeter {
    /// Accumulated charge in `0.0..=100.0`.
    pub charge: f32,
    /// Remaining active duration in seconds (`> 0.0` while active).
    pub active_secs: f32,
    /// Full duration when triggered in seconds.
    pub max_duration_secs: f32,
}

impl Default for OverdriveMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl OverdriveMeter {
    /// Creates an empty Tome-of-Overdrive meter with a 10-second active window.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            charge: 0.0,
            active_secs: 0.0,
            max_duration_secs: 10.0,
        }
    }

    /// Returns true once charged to 100% and not currently active.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        !self.is_active() && self.charge >= 100.0 - 1e-4
    }

    /// Returns true while the Tome-of-Overdrive is empowering weapons.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active_secs > 0.0
    }

    /// Adds charge from combat hits (ignored while Overdrive is active).
    pub fn add_charge(&mut self, amount: f32) {
        if self.is_active() || amount <= 0.0 {
            return;
        }
        self.charge = (self.charge + amount).clamp(0.0, 100.0);
    }

    /// Activates Overdrive if full, consuming charge and starting the countdown.
    pub fn try_activate(&mut self) -> bool {
        if !self.is_ready() {
            return false;
        }
        self.charge = 0.0;
        self.active_secs = self.max_duration_secs;
        true
    }

    /// Advances active Overdrive duration by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        if self.active_secs > 0.0 {
            self.active_secs = (self.active_secs - dt.max(0.0)).max(0.0);
        }
    }

    /// Returns normalized fill ratio (`0.0..=1.0`) for HUD bar rendering.
    #[must_use]
    pub fn fill_ratio(&self) -> f32 {
        if self.is_active() {
            (self.active_secs / self.max_duration_secs.max(1e-4)).clamp(0.0, 1.0)
        } else {
            (self.charge / 100.0).clamp(0.0, 1.0)
        }
    }
}

/// Reason a weapon fire attempt was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireRejectReason {
    /// Weapon cooldown has not elapsed yet.
    Cooldown,
    /// Required mana pool does not hold enough mana.
    InsufficientMana(ManaPoolKind),
}

/// Evade dash duration in seconds.
pub const DASH_DURATION_SECS: f32 = 0.18;
/// Evade dash recharge cooldown in seconds.
pub const DASH_COOLDOWN_SECS: f32 = 1.65;
/// Evade dash invulnerability window in seconds.
pub const DASH_INVULN_SECS: f32 = 0.24;
/// Horizontal speed multiplier applied during an evade dash.
pub const DASH_SPEED_MULT: f32 = 2.65;

/// Player combat vitals, dual mana pools, overdrive, artifacts, and weapon state.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerCombatState {
    /// Currently selected hero class.
    pub class: PlayerClass,
    /// Current health points.
    pub health: i32,
    /// Maximum health points for the active class.
    pub max_health: i32,
    /// Temporary Aegis shield points absorbing incoming damage before health.
    pub shield: i32,
    /// Maximum Aegis shield capacity.
    pub max_shield: i32,
    /// Remaining active Aegis shield duration in seconds.
    pub shield_timer: f32,
    /// Current blue mana points.
    pub blue_mana: i32,
    /// Maximum blue mana capacity.
    pub max_blue_mana: i32,
    /// Current green mana points.
    pub green_mana: i32,
    /// Maximum green mana capacity.
    pub max_green_mana: i32,
    /// Zero-based active weapon slot (`0..=2`).
    pub active_slot: usize,
    /// Remaining fire cooldown in seconds.
    pub fire_cooldown: f32,
    /// Remaining attack viewmodel animation time in seconds.
    pub attack_anim_timer: f32,
    /// Total duration of the current attack animation in seconds.
    pub attack_anim_duration: f32,
    /// Remaining evade dash cooldown in seconds (`0.0` means ready).
    pub dash_cooldown: f32,
    /// Remaining active dash burst duration in seconds.
    pub dash_active_secs: f32,
    /// Remaining dash/blink invulnerability window in seconds.
    pub dash_invuln_secs: f32,
    /// Tome-of-Overdrive meter charged by landing hits.
    pub overdrive: OverdriveMeter,
    /// Carried artifact charges.
    pub artifacts: ArtifactInventory,
    /// Active Stage 2 weapon and artifact modifiers (empty in Stage 1 MVP).
    pub modifiers: CombatModifiers,
    /// Permanent Soul Essence damage multiplier (`1.0` baseline).
    pub meta_damage_mult: f32,
    /// Permanent Soul Essence Tome-of-Overdrive charge multiplier (`1.0` baseline).
    pub meta_overdrive_mult: f32,
}

impl Default for PlayerCombatState {
    fn default() -> Self {
        Self::new(PlayerClass::default())
    }
}

impl PlayerCombatState {
    /// Creates a fresh combat state for `class` with full health and starting mana.
    #[must_use]
    pub fn new(class: PlayerClass) -> Self {
        let max_health = class.max_health();
        Self {
            class,
            health: max_health,
            max_health,
            shield: 0,
            max_shield: 60,
            shield_timer: 0.0,
            blue_mana: 80,
            max_blue_mana: 100,
            green_mana: 60,
            max_green_mana: 100,
            active_slot: 0,
            fire_cooldown: 0.0,
            attack_anim_timer: 0.0,
            attack_anim_duration: 0.25,
            dash_cooldown: 0.0,
            dash_active_secs: 0.0,
            dash_invuln_secs: 0.0,
            overdrive: OverdriveMeter::new(),
            artifacts: ArtifactInventory::default(),
            modifiers: CombatModifiers::default(),
            meta_damage_mult: 1.0,
            meta_overdrive_mult: 1.0,
        }
    }

    /// Applies permanent Altar of Eternity upgrades onto a fresh Roguelite combat state.
    pub fn apply_meta_progression(&mut self, meta: &MetaProgression) {
        let vit_rank = i32::from(meta.rank(MetaUpgradeId::VitalitySeal));
        if vit_rank > 0 {
            let bonus_hp = vit_rank * 10;
            self.max_health += bonus_hp;
            self.health = (self.health + bonus_hp).min(self.max_health);
        }

        let arc_rank = i32::from(meta.rank(MetaUpgradeId::ArcaneReservoir));
        if arc_rank > 0 {
            let bonus_mana = arc_rank * 15;
            self.max_blue_mana += bonus_mana;
            self.blue_mana = (self.blue_mana + bonus_mana).min(self.max_blue_mana);
            self.max_green_mana += bonus_mana;
            self.green_mana = (self.green_mana + bonus_mana).min(self.max_green_mana);
        }

        let satchel_rank = meta.rank(MetaUpgradeId::AlchemistSatchel);
        if satchel_rank >= 1 {
            self.artifacts.add(ArtifactKind::QuartzFlask, 1);
        }
        if satchel_rank >= 2 {
            self.artifacts.add(ArtifactKind::AegisSeal, 1);
        }
        if satchel_rank >= 3 {
            self.artifacts.add(ArtifactKind::FrostUrn, 1);
            self.artifacts.add(ArtifactKind::ChronoHourglass, 1);
        }

        self.meta_overdrive_mult =
            1.0 + 0.12 * f32::from(meta.rank(MetaUpgradeId::OverdriveCatalyst));
        self.meta_damage_mult = 1.0 + 0.08 * f32::from(meta.rank(MetaUpgradeId::RuneAttunement));
    }

    /// Switches the active hero class and scales health proportionally while clearing temporary shield.
    pub fn switch_class(&mut self, class: PlayerClass) {
        if self.class == class {
            return;
        }
        let old_max = self.max_health.max(1);
        let new_max = class.max_health();
        self.class = class;
        self.max_health = new_max;
        self.health = if self.health <= 0 {
            new_max
        } else {
            ((self.health * new_max + old_max / 2) / old_max).clamp(1, new_max)
        };
        self.shield = 0;
        self.shield_timer = 0.0;
        self.active_slot = self.active_slot.min(2);
        self.fire_cooldown = 0.0;
        self.attack_anim_timer = 0.0;
    }

    /// Returns the currently equipped `WeaponId`.
    #[must_use]
    pub const fn active_weapon(&self) -> WeaponId {
        self.class.weapons()[self.active_slot]
    }

    /// Returns the modified `WeaponSpec` for zero-based `slot_index` (`0..=2`), if valid.
    #[must_use]
    pub fn spec_for_slot(&self, slot_index: usize) -> Option<WeaponSpec> {
        let weapon_id = *self.class.weapons().get(slot_index)?;
        let base = weapon_spec_for_mode(weapon_id, self.overdrive.is_active());
        let mut spec = self.modifiers.apply_to_weapon(base);
        if (self.meta_damage_mult - 1.0).abs() > 1e-4 {
            spec.damage = ((spec.damage as f32) * self.meta_damage_mult)
                .round()
                .max(1.0) as i32;
        }
        Some(spec)
    }

    /// Returns the `WeaponSpec` of the currently equipped weapon (including Overdrive mode and modifiers).
    #[must_use]
    pub fn active_spec(&self) -> WeaponSpec {
        let base = weapon_spec_for_mode(self.active_weapon(), self.overdrive.is_active());
        let mut spec = self.modifiers.apply_to_weapon(base);
        if (self.meta_damage_mult - 1.0).abs() > 1e-4 {
            spec.damage = ((spec.damage as f32) * self.meta_damage_mult)
                .round()
                .max(1.0) as i32;
        }
        spec
    }

    /// Returns true if any combat cooldown, animation, shield, dash, or overdrive timer requires ticking.
    #[must_use]
    pub fn has_active_timers(&self) -> bool {
        self.fire_cooldown > 0.0
            || self.attack_anim_timer > 0.0
            || self.shield_timer > 0.0
            || self.dash_cooldown > 0.0
            || self.dash_active_secs > 0.0
            || self.dash_invuln_secs > 0.0
            || self.overdrive.active_secs > 0.0
    }

    /// Attempts to trigger an evade dash, starting burst movement, i-frames, and cooldown.
    pub fn try_dash(&mut self) -> bool {
        if self.dash_cooldown > 0.0 || self.dash_active_secs > 0.0 {
            return false;
        }
        self.dash_active_secs = DASH_DURATION_SECS;
        self.dash_invuln_secs = self.dash_invuln_secs.max(DASH_INVULN_SECS);
        self.dash_cooldown = DASH_COOLDOWN_SECS;
        true
    }

    /// Returns true while the evade dash burst is actively propelling the player.
    #[must_use]
    pub const fn is_dashing(&self) -> bool {
        self.dash_active_secs > 0.0
    }

    /// Returns true while dash or phase-blink invulnerability frames are active.
    #[must_use]
    pub const fn is_dash_invulnerable(&self) -> bool {
        self.dash_invuln_secs > 0.0
    }

    /// Grants at least `secs` of dash/blink invulnerability frames.
    pub fn grant_invuln(&mut self, secs: f32) {
        if secs.is_finite() && secs > 0.0 {
            self.dash_invuln_secs = self.dash_invuln_secs.max(secs);
        }
    }

    /// Returns normalized dash readiness (`0.0` just dashed .. `1.0` ready).
    #[must_use]
    pub fn dash_ready_ratio(&self) -> f32 {
        (1.0 - (self.dash_cooldown / DASH_COOLDOWN_SECS)).clamp(0.0, 1.0)
    }

    /// Selects a zero-based weapon slot (`0..=2`), returning true if it changed.
    pub fn select_slot(&mut self, slot_index: usize) -> bool {
        if slot_index >= 3 || self.active_slot == slot_index {
            return false;
        }
        self.active_slot = slot_index;
        self.attack_anim_timer = 0.0;
        true
    }

    /// Cycles through the 3 weapon slots wrapping around by `delta`.
    pub fn cycle_weapon(&mut self, delta: i32) -> bool {
        if delta == 0 {
            return false;
        }
        let next = (self.active_slot as i32 + delta).rem_euclid(3) as usize;
        self.select_slot(next)
    }

    /// Advances cooldown, attack animation, shield duration, dash, and Overdrive timers by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        let step = dt.max(0.0);
        self.fire_cooldown = (self.fire_cooldown - step).max(0.0);
        self.attack_anim_timer = (self.attack_anim_timer - step).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - step).max(0.0);
        self.dash_active_secs = (self.dash_active_secs - step).max(0.0);
        self.dash_invuln_secs = (self.dash_invuln_secs - step).max(0.0);
        self.overdrive.tick(step);
        if self.shield_timer > 0.0 {
            self.shield_timer = (self.shield_timer - step).max(0.0);
            if self.shield_timer == 0.0 {
                self.shield = 0;
            }
        }
    }

    /// Returns true if the player has enough mana to fire `spec`.
    #[must_use]
    pub const fn has_mana_for(&self, spec: &WeaponSpec) -> bool {
        match spec.mana_cost {
            None => true,
            Some((ManaPoolKind::Blue, cost)) => self.blue_mana >= cost,
            Some((ManaPoolKind::Green, cost)) => self.green_mana >= cost,
        }
    }

    /// Attempts to fire the currently equipped weapon, deducting mana and starting cooldown.
    pub fn try_fire(&mut self) -> Result<WeaponSpec, FireRejectReason> {
        if self.fire_cooldown > 0.0 {
            return Err(FireRejectReason::Cooldown);
        }
        let spec = self.active_spec();
        if let Some((pool, cost)) = spec.mana_cost {
            let current = match pool {
                ManaPoolKind::Blue => self.blue_mana,
                ManaPoolKind::Green => self.green_mana,
            };
            if current < cost {
                return Err(FireRejectReason::InsufficientMana(pool));
            }
            match pool {
                ManaPoolKind::Blue => self.blue_mana -= cost,
                ManaPoolKind::Green => self.green_mana -= cost,
            }
        }
        self.fire_cooldown = spec.cooldown_secs;
        self.attack_anim_duration = spec.cooldown_secs.clamp(0.18, 0.40);
        self.attack_anim_timer = self.attack_anim_duration;
        Ok(spec)
    }

    /// Adds mana to `kind` clamped to its maximum capacity, returning the actual gain.
    pub fn add_mana(&mut self, kind: ManaPoolKind, amount: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        match kind {
            ManaPoolKind::Blue => {
                let before = self.blue_mana;
                self.blue_mana = (self.blue_mana + amount).min(self.max_blue_mana);
                self.blue_mana - before
            }
            ManaPoolKind::Green => {
                let before = self.green_mana;
                self.green_mana = (self.green_mana + amount).min(self.max_green_mana);
                self.green_mana - before
            }
        }
    }

    /// Refills `kind` completely to its maximum capacity, returning the actual gain.
    pub fn refill_mana(&mut self, kind: ManaPoolKind) -> i32 {
        match kind {
            ManaPoolKind::Blue => {
                let delta = (self.max_blue_mana - self.blue_mana).max(0);
                self.blue_mana = self.max_blue_mana;
                delta
            }
            ManaPoolKind::Green => {
                let delta = (self.max_green_mana - self.green_mana).max(0);
                self.green_mana = self.max_green_mana;
                delta
            }
        }
    }

    /// Restores up to `amount` health clamped to `max_health`, returning the actual gain.
    pub fn heal(&mut self, amount: i32) -> i32 {
        if amount <= 0 || self.health <= 0 {
            return 0;
        }
        let before = self.health;
        self.health = (self.health + amount).min(self.max_health);
        self.health - before
    }

    /// Applies incoming damage (scaled by active modifiers) to shield first, then health.
    pub fn take_damage(&mut self, amount: i32) -> PlayerDamageOutcome {
        if amount <= 0 || self.health <= 0 || self.is_dash_invulnerable() {
            return PlayerDamageOutcome {
                absorbed_by_shield: 0,
                health_lost: 0,
                dead: self.health <= 0,
            };
        }

        let effective_amount = if self.modifiers.is_empty() {
            amount
        } else {
            ((amount as f32) * self.modifiers.incoming_damage_multiplier())
                .round()
                .max(1.0) as i32
        };

        let absorbed = self.shield.min(effective_amount);
        self.shield -= absorbed;
        if self.shield == 0 {
            self.shield_timer = 0.0;
        }

        let remaining_dmg = effective_amount - absorbed;
        let prev_hp = self.health;
        self.health = (self.health - remaining_dmg).max(0);

        PlayerDamageOutcome {
            absorbed_by_shield: absorbed,
            health_lost: prev_hp - self.health,
            dead: self.health == 0,
        }
    }

    /// Consumes and triggers `kind` if available and applicable.
    pub fn use_artifact(
        &mut self,
        kind: ArtifactKind,
    ) -> Result<ArtifactUseOutcome, ArtifactRejectReason> {
        if self.artifacts.count(kind) == 0 {
            return Err(ArtifactRejectReason::Empty);
        }
        let potency = self.modifiers.artifact_potency_multiplier();
        match kind {
            ArtifactKind::QuartzFlask => {
                if self.health >= self.max_health {
                    return Err(ArtifactRejectReason::HealthFull);
                }
                self.artifacts.consume(kind);
                let heal_amount = (45.0 * potency).round().max(1.0) as i32;
                let gained = self.heal(heal_amount);
                Ok(ArtifactUseOutcome::Healed(gained))
            }
            ArtifactKind::AegisSeal => {
                self.artifacts.consume(kind);
                self.shield = self.max_shield;
                self.shield_timer = 10.0 * potency;
                Ok(ArtifactUseOutcome::ShieldGranted(self.shield))
            }
            ArtifactKind::FrostUrn => {
                self.artifacts.consume(kind);
                Ok(ArtifactUseOutcome::FrostNova {
                    radius: 6.5 * potency.sqrt(),
                    damage: (32.0 * potency).round().max(1.0) as i32,
                    chill_secs: 5.0 * potency,
                })
            }
            ArtifactKind::ChronoHourglass => {
                self.artifacts.consume(kind);
                Ok(ArtifactUseOutcome::ChronoField {
                    radius: 7.5 * potency.sqrt(),
                    duration_secs: 6.0 * potency,
                })
            }
            ArtifactKind::PhaseRelic => {
                self.artifacts.consume(kind);
                Ok(ArtifactUseOutcome::PhaseBlink {
                    distance: 7.5 * potency.sqrt(),
                    shockwave_radius: 4.2 * potency.sqrt(),
                    damage: (38.0 * potency).round().max(1.0) as i32,
                })
            }
        }
    }

    /// Adds Tome-of-Overdrive charge when landing a hit (`+14%` hit, `+22%` bonus on kill)
    /// and triggers on-kill lifesteal/mana-siphon modifiers.
    pub fn register_combat_hit(&mut self, killed: bool) {
        self.register_combat_hit_with_scale(killed, 1.0);
    }

    /// Variant of `register_combat_hit` applying an external chamber Overdrive charge scale.
    pub fn register_combat_hit_with_scale(&mut self, killed: bool, external_overdrive_scale: f32) {
        let bonus = if killed { 22.0 } else { 0.0 };
        let scale = if external_overdrive_scale.is_finite() {
            external_overdrive_scale.max(0.0)
        } else {
            1.0
        };
        self.overdrive.add_charge(
            (14.0 + bonus)
                * self.modifiers.overdrive_charge_multiplier()
                * self.meta_overdrive_mult.max(1.0)
                * scale,
        );

        if killed {
            let heal_on_kill = self.modifiers.lifesteal_on_kill();
            if heal_on_kill > 0 {
                self.heal(heal_on_kill);
            }
            let mana_on_kill = self.modifiers.mana_on_kill();
            if mana_on_kill > 0 {
                self.add_mana(ManaPoolKind::Blue, mana_on_kill);
                self.add_mana(ManaPoolKind::Green, mana_on_kill);
            }
        }
    }

    /// Activates Tome-of-Overdrive if fully charged.
    pub fn try_activate_overdrive(&mut self) -> bool {
        self.overdrive.try_activate()
    }

    /// Restores vitals and baseline supplies after defeat when retrying or returning to hub.
    pub fn reset_for_respawn(&mut self) {
        self.health = self.max_health;
        self.shield = 0;
        self.shield_timer = 0.0;
        self.fire_cooldown = 0.0;
        self.attack_anim_timer = 0.0;
        self.dash_cooldown = 0.0;
        self.dash_active_secs = 0.0;
        self.dash_invuln_secs = 0.0;
        self.overdrive.active_secs = 0.0;
        self.blue_mana = self.blue_mana.max(60);
        self.green_mana = self.green_mana.max(40);
        if self.artifacts.quartz_flasks == 0 {
            self.artifacts.quartz_flasks = 1;
        }
        if self.artifacts.aegis_seals == 0 {
            self.artifacts.aegis_seals = 1;
        }
        if self.artifacts.frost_urns == 0 {
            self.artifacts.frost_urns = 1;
        }
        if self.artifacts.chrono_hourglasses == 0 {
            self.artifacts.chrono_hourglasses = 1;
        }
        if self.artifacts.phase_relics == 0 {
            self.artifacts.phase_relics = 1;
        }
    }

    /// Returns normalized attack animation progress in `0.0..=1.0`, or `0.0` when idle.
    #[must_use]
    pub fn attack_progress(&self) -> f32 {
        if self.attack_anim_timer <= 0.0 || self.attack_anim_duration <= 1e-5 {
            return 0.0;
        }
        (1.0 - (self.attack_anim_timer / self.attack_anim_duration)).clamp(0.0, 1.0)
    }
}

/// Result of applying damage to a `HealthPool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageOutcome {
    /// Actual damage subtracted from current HP.
    pub dealt: i32,
    /// Remaining HP after damage.
    pub remaining: i32,
    /// True if this hit reduced HP from positive to zero.
    pub killed: bool,
}

/// Deterministic hit-point pool shared by enemies and destructible targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthPool {
    /// Current hit points.
    pub current: i32,
    /// Maximum hit points.
    pub max: i32,
}

impl HealthPool {
    /// Creates a full health pool clamped to at least `1`.
    #[must_use]
    pub fn new(max: i32) -> Self {
        let clamped_max = max.max(1);
        Self {
            current: clamped_max,
            max: clamped_max,
        }
    }

    /// Applies `amount` damage and returns the resulting outcome.
    pub fn apply_damage(&mut self, amount: i32) -> DamageOutcome {
        if amount <= 0 || self.current <= 0 {
            return DamageOutcome {
                dealt: 0,
                remaining: self.current,
                killed: false,
            };
        }
        let prev = self.current;
        self.current = (self.current - amount).max(0);
        DamageOutcome {
            dealt: prev - self.current,
            remaining: self.current,
            killed: prev > 0 && self.current == 0,
        }
    }

    /// Restores hit points back to maximum.
    pub fn reset(&mut self) {
        self.current = self.max;
    }

    /// Returns true once hit points have reached zero.
    #[must_use]
    pub const fn is_dead(&self) -> bool {
        self.current <= 0
    }
}

/// Upright cylindrical hit volume for targets and enemies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetCylinder {
    /// World base center `[x, y, z]` at the feet.
    pub feet: [f32; 3],
    /// Horizontal radius in meters.
    pub radius: f32,
    /// Total height in meters.
    pub height: f32,
}

/// Intersects a ray `(origin, dir)` up to `max_dist` against `target`, returning entry distance.
#[must_use]
pub fn ray_intersect_cylinder(
    origin: [f32; 3],
    dir: [f32; 3],
    max_dist: f32,
    target: TargetCylinder,
) -> Option<f32> {
    let len_sq = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    if len_sq < 1e-8 || max_dist < 0.0 || target.radius <= 0.0 || target.height <= 0.0 {
        return None;
    }
    let inv_len = 1.0 / len_sq.sqrt();
    let dx = dir[0] * inv_len;
    let dy = dir[1] * inv_len;
    let dz = dir[2] * inv_len;

    let rx = origin[0] - target.feet[0];
    let rz = origin[2] - target.feet[2];
    let y_min = target.feet[1];
    let y_max = target.feet[1] + target.height;

    let (t_xz_min, t_xz_max) = {
        let a = dx * dx + dz * dz;
        let c = rx * rx + rz * rz - target.radius * target.radius;
        if a < 1e-8 {
            if c > 0.0 {
                return None;
            }
            (f32::NEG_INFINITY, f32::INFINITY)
        } else {
            let b = 2.0 * (rx * dx + rz * dz);
            let disc = b * b - 4.0 * a * c;
            if disc < 0.0 {
                return None;
            }
            let sqrt_disc = disc.sqrt();
            let inv_2a = 0.5 / a;
            ((-b - sqrt_disc) * inv_2a, (-b + sqrt_disc) * inv_2a)
        }
    };

    let (t_y_min, t_y_max) = if dy.abs() < 1e-8 {
        if origin[1] < y_min || origin[1] > y_max {
            return None;
        }
        (f32::NEG_INFINITY, f32::INFINITY)
    } else {
        let t1 = (y_min - origin[1]) / dy;
        let t2 = (y_max - origin[1]) / dy;
        (t1.min(t2), t1.max(t2))
    };

    let t_enter = t_xz_min.max(t_y_min).max(0.0);
    let t_exit = t_xz_max.min(t_y_max).min(max_dist);
    if t_enter <= t_exit {
        Some(t_enter)
    } else {
        None
    }
}

/// Swept-segment test for moving projectiles against `target` with `proj_radius` padding.
#[must_use]
pub fn segment_hits_cylinder(
    start: [f32; 3],
    end: [f32; 3],
    proj_radius: f32,
    target: TargetCylinder,
) -> Option<f32> {
    let pad = proj_radius.max(0.0);
    let expanded = TargetCylinder {
        feet: [target.feet[0], target.feet[1] - pad, target.feet[2]],
        radius: target.radius + pad,
        height: target.height + 2.0 * pad,
    };

    let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let dist_sq = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
    if dist_sq < 1e-8 {
        let rx = start[0] - expanded.feet[0];
        let rz = start[2] - expanded.feet[2];
        if rx * rx + rz * rz <= expanded.radius * expanded.radius
            && start[1] >= expanded.feet[1]
            && start[1] <= expanded.feet[1] + expanded.height
        {
            return Some(0.0);
        }
        return None;
    }

    ray_intersect_cylinder(start, delta, dist_sq.sqrt(), expanded)
}

/// Computes a symmetric horizontal fan of unit direction vectors around `forward`.
#[must_use]
pub fn spread_directions(
    forward: [f32; 3],
    right: [f32; 3],
    count: u8,
    spread_deg: f32,
) -> Vec<[f32; 3]> {
    let fwd = normalize_or_default(forward, [0.0, 0.0, -1.0]);
    if count <= 1 || spread_deg.abs() < 1e-4 {
        return vec![fwd];
    }

    let rgt = normalize_or_default(right, [1.0, 0.0, 0.0]);
    let center = 0.5 * f32::from(count - 1);
    let step_rad = spread_deg.to_radians();

    (0..count)
        .map(|i| {
            let angle = (f32::from(i) - center) * step_rad;
            let (sin_a, cos_a) = angle.sin_cos();
            normalize_or_default(
                [
                    fwd[0] * cos_a + rgt[0] * sin_a,
                    fwd[1] * cos_a + rgt[1] * sin_a,
                    fwd[2] * cos_a + rgt[2] * sin_a,
                ],
                fwd,
            )
        })
        .collect()
}

fn normalize_or_default(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len_sq < 1e-8 {
        return fallback;
    }
    let inv = 1.0 / len_sq.sqrt();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_have_distinct_loadouts_and_stats() {
        assert_ne!(
            PlayerClass::IronPriest.weapons(),
            PlayerClass::RuneWitch.weapons()
        );
        assert_ne!(
            PlayerClass::RuneWitch.weapons(),
            PlayerClass::ShadowHunter.weapons()
        );
        assert_ne!(
            PlayerClass::IronPriest.weapons(),
            PlayerClass::ShadowHunter.weapons()
        );
        assert_ne!(
            PlayerClass::BloodAlchemist.weapons(),
            PlayerClass::ShadowHunter.weapons()
        );
        assert_ne!(
            PlayerClass::BloodAlchemist.weapons(),
            PlayerClass::IronPriest.weapons()
        );
        assert!(PlayerClass::IronPriest.max_health() > PlayerClass::BloodAlchemist.max_health());
        assert!(PlayerClass::BloodAlchemist.max_health() > PlayerClass::ShadowHunter.max_health());
        assert!(PlayerClass::ShadowHunter.max_health() > PlayerClass::RuneWitch.max_health());
        assert!(PlayerClass::ShadowHunter.move_speed() > PlayerClass::RuneWitch.move_speed());
        assert!(PlayerClass::BloodAlchemist.move_speed() > PlayerClass::IronPriest.move_speed());

        let mut class = PlayerClass::IronPriest;
        class.toggle();
        assert_eq!(class, PlayerClass::RuneWitch);
        class.toggle();
        assert_eq!(class, PlayerClass::ShadowHunter);
        class.toggle();
        assert_eq!(class, PlayerClass::BloodAlchemist);
        class.toggle();
        assert_eq!(class, PlayerClass::IronPriest);
    }

    #[test]
    fn weapon_firing_deducts_mana_and_enforces_cooldown() {
        let mut combat = PlayerCombatState::new(PlayerClass::IronPriest);
        assert!(combat.select_slot(1)); // SerpentStaff (4 blue mana)
        assert_eq!(combat.active_weapon(), WeaponId::SerpentStaff);

        let fired = combat.try_fire().expect("first shot should succeed");
        assert_eq!(fired.id, WeaponId::SerpentStaff);
        assert_eq!(combat.blue_mana, 76);

        let rejected = combat.try_fire().expect_err("cooldown should block");
        assert_eq!(rejected, FireRejectReason::Cooldown);

        combat.tick(fired.cooldown_secs + 0.01);
        assert!(combat.try_fire().is_ok());
        assert_eq!(combat.blue_mana, 72);
    }

    #[test]
    fn insufficient_mana_rejects_fire_without_triggering_cooldown() {
        let mut combat = PlayerCombatState::new(PlayerClass::RuneWitch);
        combat.green_mana = 3;
        assert!(combat.select_slot(2)); // StormGrimoire (7 green mana)

        let err = combat.try_fire().expect_err("insufficient green mana");
        assert_eq!(err, FireRejectReason::InsufficientMana(ManaPoolKind::Green));
        assert_eq!(combat.fire_cooldown, 0.0);
        assert_eq!(combat.green_mana, 3);

        // Starter melee weapon remains usable with zero mana.
        assert!(combat.select_slot(0));
        assert!(combat.try_fire().is_ok());
    }

    #[test]
    fn mana_pickup_clamps_to_capacity_and_cycling_wraps() {
        let mut combat = PlayerCombatState::new(PlayerClass::IronPriest);
        combat.blue_mana = 90;
        let gained = combat.add_mana(ManaPoolKind::Blue, 25);
        assert_eq!(gained, 10);
        assert_eq!(combat.blue_mana, 100);

        assert!(combat.cycle_weapon(-1));
        assert_eq!(combat.active_slot, 2);
        assert!(combat.cycle_weapon(1));
        assert_eq!(combat.active_slot, 0);
    }

    #[test]
    fn health_pool_tracks_damage_kill_and_reset() {
        let mut hp = HealthPool::new(50);
        let first = hp.apply_damage(30);
        assert_eq!(first.dealt, 30);
        assert_eq!(first.remaining, 20);
        assert!(!first.killed);
        assert!(!hp.is_dead());

        let lethal = hp.apply_damage(45);
        assert_eq!(lethal.dealt, 20);
        assert_eq!(lethal.remaining, 0);
        assert!(lethal.killed);
        assert!(hp.is_dead());

        hp.reset();
        assert_eq!(hp.current, 50);
        assert!(!hp.is_dead());
    }

    #[test]
    fn ray_and_segment_hit_target_cylinder_without_tunneling() {
        let target = TargetCylinder {
            feet: [0.0, 0.0, -5.0],
            radius: 0.5,
            height: 2.0,
        };

        let hit = ray_intersect_cylinder([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 10.0, target);
        assert!(hit.is_some());
        assert!((hit.unwrap_or_default() - 4.5).abs() < 1e-3);

        let miss_high = ray_intersect_cylinder([0.0, 2.5, 0.0], [0.0, 0.0, -1.0], 10.0, target);
        assert!(miss_high.is_none());

        // Fast projectile segment jumping past the cylinder in one frame still registers a hit.
        let swept = segment_hits_cylinder([0.0, 1.0, -3.0], [0.0, 1.0, -7.0], 0.2, target);
        assert!(swept.is_some());
    }

    #[test]
    fn spread_directions_produce_symmetric_unit_fan() {
        let dirs = spread_directions([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 3, 5.5);
        assert_eq!(dirs.len(), 3);
        assert!((dirs[1][0]).abs() < 1e-5);
        assert!((dirs[1][2] + 1.0).abs() < 1e-5);
        assert!((dirs[0][0] + dirs[2][0]).abs() < 1e-5);
        for d in dirs {
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn overdrive_charges_activates_and_empowers_all_weapons() {
        let mut combat = PlayerCombatState::new(PlayerClass::RuneWitch);
        assert!(!combat.overdrive.is_ready());
        assert!(!combat.try_activate_overdrive());

        // 3 kills with hits exceed 100% charge cleanly.
        for _ in 0..3 {
            combat.register_combat_hit(true);
        }
        assert!(combat.overdrive.is_ready());
        assert!(combat.try_activate_overdrive());
        assert!(combat.overdrive.is_active());
        assert_eq!(combat.overdrive.charge, 0.0);

        // Overdriven CrystalDagger fires twin projectiles instead of melee.
        assert!(matches!(
            combat.active_spec().delivery,
            DeliveryKind::Projectile { count: 2, .. }
        ));

        for weapon in WeaponId::ALL {
            let base = weapon_spec_for_mode(weapon, false);
            let over = weapon_spec_for_mode(weapon, true);
            assert_ne!(base, over);
            assert!(over.cooldown_secs < base.cooldown_secs);
        }

        // Hits do not recharge while Overdrive is active; timer expires cleanly.
        combat.register_combat_hit(true);
        assert_eq!(combat.overdrive.charge, 0.0);
        combat.tick(10.5);
        assert!(!combat.overdrive.is_active());
    }

    #[test]
    fn shield_absorbs_damage_before_health_and_artifacts_work() {
        let mut combat = PlayerCombatState::new(PlayerClass::IronPriest);

        // Full health rejects QuartzFlask without consuming a charge.
        assert_eq!(
            combat.use_artifact(ArtifactKind::QuartzFlask),
            Err(ArtifactRejectReason::HealthFull)
        );
        assert_eq!(combat.artifacts.count(ArtifactKind::QuartzFlask), 2);

        // Activate AegisSeal (60 shield) and take 85 damage -> 60 absorbed, 25 HP lost.
        assert_eq!(
            combat.use_artifact(ArtifactKind::AegisSeal),
            Ok(ArtifactUseOutcome::ShieldGranted(60))
        );
        let hit = combat.take_damage(85);
        assert_eq!(hit.absorbed_by_shield, 60);
        assert_eq!(hit.health_lost, 25);
        assert!(!hit.dead);
        assert_eq!(combat.health, 95);
        assert_eq!(combat.shield, 0);

        // QuartzFlask heals up to max_health.
        assert_eq!(
            combat.use_artifact(ArtifactKind::QuartzFlask),
            Ok(ArtifactUseOutcome::Healed(25))
        );
        assert_eq!(combat.health, 120);

        // FrostUrn triggers FrostNova and decrements charges until Empty.
        assert!(matches!(
            combat.use_artifact(ArtifactKind::FrostUrn),
            Ok(ArtifactUseOutcome::FrostNova { .. })
        ));
        assert!(combat.use_artifact(ArtifactKind::FrostUrn).is_ok());
        assert_eq!(
            combat.use_artifact(ArtifactKind::FrostUrn),
            Err(ArtifactRejectReason::Empty)
        );
        combat.artifacts.add(ArtifactKind::FrostUrn, 1);
        assert_eq!(combat.artifacts.count(ArtifactKind::FrostUrn), 1);

        // Switching class while injured scales HP proportionally rather than healing to 100%.
        let mut mid_combat = PlayerCombatState::new(PlayerClass::IronPriest);
        mid_combat.health = 60; // 50% of 120
        mid_combat.switch_class(PlayerClass::RuneWitch);
        assert_eq!(mid_combat.max_health, 95);
        assert!(
            mid_combat.health < mid_combat.max_health && mid_combat.health >= 47,
            "injured health must stay proportional (~50%), got {}",
            mid_combat.health
        );
    }

    #[test]
    fn active_combat_modifiers_scale_fire_and_artifacts() {
        use crate::domain::modifiers::{ModifierDef, ModifierEffect};

        let mut combat = PlayerCombatState::new(PlayerClass::RuneWitch);
        combat.modifiers.add(ModifierDef {
            id: "arcane_catalyst".to_string(),
            label_de: "Arkaner Katalysator".to_string(),
            effects: vec![
                ModifierEffect::WeaponDamageMultiplier(1.5),
                ModifierEffect::ArtifactPotencyMultiplier(1.5),
                ModifierEffect::OverdriveChargeMultiplier(2.0),
            ],
        });

        assert!(combat.select_slot(1));
        let Ok(spec) = combat.try_fire() else {
            panic!("should fire frost shard staff with starting mana");
        };
        assert!(spec.damage > weapon_spec(WeaponId::FrostShardStaff).damage);

        combat.register_combat_hit(false);
        assert_eq!(combat.overdrive.charge, 28.0);

        match combat.use_artifact(ArtifactKind::FrostUrn) {
            Ok(ArtifactUseOutcome::FrostNova {
                radius,
                damage,
                chill_secs,
            }) => {
                assert!(radius > 6.5);
                assert_eq!(damage, 48);
                assert_eq!(chill_secs, 7.5);
            }
            other => panic!("expected scaled FrostNova, got {other:?}"),
        }
    }

    #[test]
    fn on_kill_siphon_and_incoming_damage_modifiers_apply() {
        use crate::domain::modifiers::{ModifierDef, ModifierEffect};

        let mut combat = PlayerCombatState::new(PlayerClass::IronPriest);
        combat.health = 50;
        combat.blue_mana = 10;
        combat.green_mana = 10;
        combat.modifiers.add(ModifierDef {
            id: "blood_pact".to_string(),
            label_de: "Blutpakt".to_string(),
            effects: vec![
                ModifierEffect::LifeStealOnKill(12),
                ModifierEffect::ManaOnKill(15),
                ModifierEffect::IncomingDamageMultiplier(1.25),
            ],
        });

        // Non-kill hit does not heal or restore mana.
        combat.register_combat_hit_with_scale(false, 1.3);
        assert_eq!(combat.health, 50);
        assert_eq!(combat.blue_mana, 10);
        assert!((combat.overdrive.charge - 18.2).abs() < 1e-4);

        // Kill hit restores HP and both mana pools.
        combat.register_combat_hit_with_scale(true, 1.0);
        assert_eq!(combat.health, 62);
        assert_eq!(combat.blue_mana, 25);
        assert_eq!(combat.green_mana, 25);

        // Incoming damage 20 * 1.25 = 25.
        let cursed_hit = combat.take_damage(20);
        assert_eq!(cursed_hit.health_lost, 25);
        assert_eq!(combat.health, 37);

        // Defensive modifier stacks multiplicatively: 1.25 * 0.64 = 0.80 -> 20 * 0.8 = 16.
        combat.modifiers.add(ModifierDef {
            id: "ward".to_string(),
            label_de: "Schutzrune".to_string(),
            effects: vec![ModifierEffect::IncomingDamageMultiplier(0.64)],
        });
        let mitigated_hit = combat.take_damage(20);
        assert_eq!(mitigated_hit.health_lost, 16);
    }

    #[test]
    fn apply_meta_progression_boosts_vitals_mana_artifacts_and_multipliers() {
        let mut combat = PlayerCombatState::new(PlayerClass::ShadowHunter);
        let base_damage = combat.active_spec().damage;
        let meta = MetaProgression {
            essence: 0,
            total_essence_earned: 500,
            vitality_rank: 2,
            arcane_rank: 2,
            satchel_rank: 3,
            overdrive_rank: 2,
            attunement_rank: 3,
            ..MetaProgression::default()
        };
        combat.apply_meta_progression(&meta);

        assert_eq!(combat.max_health, 125);
        assert_eq!(combat.health, 125);
        assert_eq!(combat.max_blue_mana, 130);
        assert_eq!(combat.blue_mana, 110);
        assert_eq!(combat.max_green_mana, 130);
        assert_eq!(combat.green_mana, 90);
        assert_eq!(combat.artifacts.count(ArtifactKind::QuartzFlask), 3);
        assert_eq!(combat.artifacts.count(ArtifactKind::AegisSeal), 3);
        assert_eq!(combat.artifacts.count(ArtifactKind::FrostUrn), 3);
        assert!((combat.meta_overdrive_mult - 1.24).abs() < 1e-4);
        assert!(combat.active_spec().damage > base_damage);
    }

    #[test]
    fn refill_mana_fills_to_capacity_and_returns_zero_when_full() {
        let mut combat = PlayerCombatState::new(PlayerClass::RuneWitch);
        combat.blue_mana = 12;
        combat.green_mana = combat.max_green_mana;

        let blue_gained = combat.refill_mana(ManaPoolKind::Blue);
        assert_eq!(blue_gained, combat.max_blue_mana - 12);
        assert_eq!(combat.blue_mana, combat.max_blue_mana);
        assert_eq!(combat.refill_mana(ManaPoolKind::Blue), 0);

        assert_eq!(combat.refill_mana(ManaPoolKind::Green), 0);
        combat.green_mana = 0;
        assert_eq!(
            combat.refill_mana(ManaPoolKind::Green),
            combat.max_green_mana
        );
        assert_eq!(combat.green_mana, combat.max_green_mana);
    }

    #[test]
    fn dash_cooldown_invulnerability_and_new_artifacts_work() {
        let mut combat = PlayerCombatState::new(PlayerClass::BloodAlchemist);
        assert_eq!(combat.dash_ready_ratio(), 1.0);
        assert!(combat.try_dash());
        assert!(
            !combat.try_dash(),
            "dash cooldown should block rapid re-dash"
        );
        assert!(combat.is_dashing());
        assert!(combat.is_dash_invulnerable());

        // Damage during i-frames is completely evaded.
        let evaded = combat.take_damage(45);
        assert_eq!(evaded.health_lost, 0);
        assert_eq!(combat.health, combat.max_health);

        combat.tick(DASH_COOLDOWN_SECS + 0.05);
        assert!(!combat.is_dashing());
        assert!(!combat.is_dash_invulnerable());
        assert_eq!(combat.dash_ready_ratio(), 1.0);

        assert!(matches!(
            combat.use_artifact(ArtifactKind::ChronoHourglass),
            Ok(ArtifactUseOutcome::ChronoField {
                radius,
                duration_secs
            }) if radius >= 7.0 && duration_secs >= 6.0
        ));
        assert!(matches!(
            combat.use_artifact(ArtifactKind::PhaseRelic),
            Ok(ArtifactUseOutcome::PhaseBlink {
                distance,
                shockwave_radius,
                damage
            }) if distance >= 7.0 && shockwave_radius >= 4.0 && damage >= 38
        ));
    }
}
