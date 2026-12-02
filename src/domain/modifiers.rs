//! Data-driven weapon and artifact modifier hooks prepared for Stage 2 alchemy and rune synergies.

use serde::{Deserialize, Serialize};

use crate::domain::combat::{DeliveryKind, WeaponSpec};

/// Atomic stat or behavior adjustment contributed by a Stage 2 relic, rune, or alchemy infusion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ModifierEffect {
    /// Multiplies outgoing weapon base damage.
    WeaponDamageMultiplier(f32),
    /// Multiplies attack cooldown duration (`< 1.0` fires faster).
    FireCooldownMultiplier(f32),
    /// Multiplies mana consumed per shot (`< 1.0` saves mana).
    ManaCostMultiplier(f32),
    /// Multiplies artifact healing, shield duration, and nova damage/radius.
    ArtifactPotencyMultiplier(f32),
    /// Multiplies Tome-of-Overdrive charge gained per combat hit.
    OverdriveChargeMultiplier(f32),
    /// Adds extra spread projectiles to projectile weapons.
    ExtraProjectiles(u8),
    /// Restores flat player health on each enemy kill.
    LifeStealOnKill(i32),
    /// Restores flat Blue and Green mana on each enemy kill.
    ManaOnKill(i32),
    /// Chills enemies hit by weapons for the given duration in seconds.
    FrostProcSecs(f32),
    /// Weapon hits arc lightning to the nearest secondary enemy for a damage fraction.
    ChainLightningPct(f32),
    /// Multiplies incoming player damage (`< 1.0` mitigates, `> 1.0` amplifies).
    IncomingDamageMultiplier(f32),
}

/// Serializable modifier definition attached to active player combat state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModifierDef {
    /// Stable snake_case identifier.
    pub id: String,
    /// Localized German display name for HUD and tooltip surfaces.
    pub label_de: String,
    /// Individual stat effects granted while active.
    pub effects: Vec<ModifierEffect>,
}

/// Active collection of stacked weapon and artifact modifiers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CombatModifiers {
    /// Ordered list of active modifier definitions.
    pub modifiers: Vec<ModifierDef>,
}

impl CombatModifiers {
    /// Appends `modifier` to the active stack.
    pub fn add(&mut self, modifier: ModifierDef) {
        self.modifiers.push(modifier);
    }

    /// Removes all active modifiers.
    pub fn clear(&mut self) {
        self.modifiers.clear();
    }

    /// Returns true if no modifiers are currently equipped.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.modifiers.is_empty()
    }

    /// Returns the number of active modifiers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.modifiers.len()
    }

    fn aggregate_product<F>(&self, min: f32, max: f32, extract: F) -> f32
    where
        F: Fn(ModifierEffect) -> Option<f32>,
    {
        let mut factor = 1.0_f32;
        for modifier in &self.modifiers {
            for &effect in &modifier.effects {
                if let Some(v) = extract(effect) {
                    if v.is_finite() && v > 0.0 {
                        factor *= v;
                    }
                }
            }
        }
        factor.clamp(min, max)
    }

    /// Combined damage multiplier clamped to `0.25..=4.0`.
    #[must_use]
    pub fn damage_multiplier(&self) -> f32 {
        self.aggregate_product(0.25, 4.0, |e| match e {
            ModifierEffect::WeaponDamageMultiplier(v) => Some(v),
            _ => None,
        })
    }

    /// Combined cooldown multiplier clamped to `0.35..=2.5`.
    #[must_use]
    pub fn cooldown_multiplier(&self) -> f32 {
        self.aggregate_product(0.35, 2.5, |e| match e {
            ModifierEffect::FireCooldownMultiplier(v) => Some(v),
            _ => None,
        })
    }

    /// Combined mana-cost multiplier clamped to `0.25..=2.5`.
    #[must_use]
    pub fn mana_cost_multiplier(&self) -> f32 {
        self.aggregate_product(0.25, 2.5, |e| match e {
            ModifierEffect::ManaCostMultiplier(v) => Some(v),
            _ => None,
        })
    }

    /// Combined artifact potency multiplier clamped to `0.50..=3.0`.
    #[must_use]
    pub fn artifact_potency_multiplier(&self) -> f32 {
        self.aggregate_product(0.50, 3.0, |e| match e {
            ModifierEffect::ArtifactPotencyMultiplier(v) => Some(v),
            _ => None,
        })
    }

    /// Combined Tome-of-Overdrive charge multiplier clamped to `0.25..=3.0`.
    #[must_use]
    pub fn overdrive_charge_multiplier(&self) -> f32 {
        self.aggregate_product(0.25, 3.0, |e| match e {
            ModifierEffect::OverdriveChargeMultiplier(v) => Some(v),
            _ => None,
        })
    }

    fn aggregate_sum_f32<F>(&self, max: f32, extract: F) -> f32
    where
        F: Fn(ModifierEffect) -> Option<f32>,
    {
        let mut total = 0.0_f32;
        for modifier in &self.modifiers {
            for &effect in &modifier.effects {
                if let Some(v) = extract(effect) {
                    if v.is_finite() && v > 0.0 {
                        total += v;
                    }
                }
            }
        }
        total.clamp(0.0, max)
    }

    fn aggregate_sum_i32<F>(&self, max: i32, extract: F) -> i32
    where
        F: Fn(ModifierEffect) -> Option<i32>,
    {
        let mut total = 0_i32;
        for modifier in &self.modifiers {
            for &effect in &modifier.effects {
                if let Some(v) = extract(effect) {
                    if v > 0 {
                        total = total.saturating_add(v);
                    }
                }
            }
        }
        total.clamp(0, max)
    }

    /// Additional projectiles added to projectile weapons, clamped to `0..=6`.
    #[must_use]
    pub fn extra_projectiles(&self) -> u8 {
        let mut total = 0_u8;
        for modifier in &self.modifiers {
            for &effect in &modifier.effects {
                if let ModifierEffect::ExtraProjectiles(n) = effect {
                    total = total.saturating_add(n);
                }
            }
        }
        total.min(6)
    }

    /// Health restored per enemy kill, clamped to `0..=40`.
    #[must_use]
    pub fn lifesteal_on_kill(&self) -> i32 {
        self.aggregate_sum_i32(40, |e| match e {
            ModifierEffect::LifeStealOnKill(v) => Some(v),
            _ => None,
        })
    }

    /// Blue and Green mana restored per enemy kill, clamped to `0..=30`.
    #[must_use]
    pub fn mana_on_kill(&self) -> i32 {
        self.aggregate_sum_i32(30, |e| match e {
            ModifierEffect::ManaOnKill(v) => Some(v),
            _ => None,
        })
    }

    /// Chill duration applied to enemies on weapon hit in seconds, clamped to `0.0..=5.0`.
    #[must_use]
    pub fn frost_proc_secs(&self) -> f32 {
        self.aggregate_sum_f32(5.0, |e| match e {
            ModifierEffect::FrostProcSecs(v) => Some(v),
            _ => None,
        })
    }

    /// Fraction of weapon hit damage arced to a nearby secondary enemy, clamped to `0.0..=0.75`.
    #[must_use]
    pub fn chain_lightning_pct(&self) -> f32 {
        self.aggregate_sum_f32(0.75, |e| match e {
            ModifierEffect::ChainLightningPct(v) => Some(v),
            _ => None,
        })
    }

    /// Combined incoming damage multiplier clamped to `0.50..=2.0`.
    #[must_use]
    pub fn incoming_damage_multiplier(&self) -> f32 {
        self.aggregate_product(0.50, 2.0, |e| match e {
            ModifierEffect::IncomingDamageMultiplier(v) => Some(v),
            _ => None,
        })
    }

    /// Applies stacked modifiers onto `spec`, leaving base MVP stats untouched when empty.
    #[must_use]
    pub fn apply_to_weapon(&self, mut spec: WeaponSpec) -> WeaponSpec {
        if self.is_empty() {
            return spec;
        }

        spec.damage = ((spec.damage as f32) * self.damage_multiplier())
            .round()
            .max(1.0) as i32;
        spec.cooldown_secs = (spec.cooldown_secs * self.cooldown_multiplier()).max(0.08);

        if let Some((pool, cost)) = spec.mana_cost {
            let scaled = ((cost as f32) * self.mana_cost_multiplier())
                .round()
                .max(1.0) as i32;
            spec.mana_cost = Some((pool, scaled));
        }

        let extra = self.extra_projectiles();
        if extra > 0 {
            if let DeliveryKind::Projectile {
                ref mut count,
                ref mut spread_deg,
                ..
            } = spec.delivery
            {
                *count = count.saturating_add(extra).min(12);
                if *count > 1 && *spread_deg < 6.0 {
                    *spread_deg = 6.0;
                }
            }
        }

        spec
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::combat::{weapon_spec, WeaponId};

    #[test]
    fn empty_modifiers_leave_weapon_spec_unchanged() {
        let modifiers = CombatModifiers::default();
        assert!(modifiers.is_empty());
        assert_eq!(modifiers.len(), 0);
        assert_eq!(modifiers.damage_multiplier(), 1.0);
        assert_eq!(modifiers.artifact_potency_multiplier(), 1.0);

        for id in WeaponId::ALL {
            let base = weapon_spec(id);
            assert_eq!(modifiers.apply_to_weapon(base), base);
        }
    }

    #[test]
    fn modifiers_stack_clamp_and_serialize_via_ron() {
        let mut modifiers = CombatModifiers::default();
        modifiers.add(ModifierDef {
            id: "blood_ruby".to_string(),
            label_de: "Blutrubin-Fokus".to_string(),
            effects: vec![
                ModifierEffect::WeaponDamageMultiplier(1.5),
                ModifierEffect::ManaCostMultiplier(0.75),
                ModifierEffect::ExtraProjectiles(2),
            ],
        });
        modifiers.add(ModifierDef {
            id: "echo_sigil".to_string(),
            label_de: "Echo-Siegel".to_string(),
            effects: vec![
                ModifierEffect::FireCooldownMultiplier(0.8),
                ModifierEffect::ArtifactPotencyMultiplier(1.4),
                ModifierEffect::OverdriveChargeMultiplier(1.5),
                ModifierEffect::ExtraProjectiles(20),
            ],
        });

        assert_eq!(modifiers.len(), 2);
        assert_eq!(modifiers.extra_projectiles(), 6);

        let modified = modifiers.apply_to_weapon(weapon_spec(WeaponId::SerpentStaff));
        assert!(modified.damage > weapon_spec(WeaponId::SerpentStaff).damage);
        assert!(modified.cooldown_secs < weapon_spec(WeaponId::SerpentStaff).cooldown_secs);
        match modified.delivery {
            DeliveryKind::Projectile {
                count, spread_deg, ..
            } => {
                assert_eq!(count, 7);
                assert!(spread_deg >= 6.0);
            }
            other => panic!("expected projectile delivery, got {other:?}"),
        }

        let Ok(encoded) = ron::to_string(&modifiers) else {
            panic!("modifiers should serialize to RON");
        };
        let Ok(decoded) = ron::from_str::<CombatModifiers>(&encoded) else {
            panic!("modifiers should deserialize from RON");
        };
        assert_eq!(decoded, modifiers);
    }

    #[test]
    fn synergy_and_cursed_modifiers_clamp_and_roundtrip_via_ron() {
        let mut modifiers = CombatModifiers::default();
        assert_eq!(modifiers.lifesteal_on_kill(), 0);
        assert_eq!(modifiers.mana_on_kill(), 0);
        assert_eq!(modifiers.frost_proc_secs(), 0.0);
        assert_eq!(modifiers.chain_lightning_pct(), 0.0);
        assert_eq!(modifiers.incoming_damage_multiplier(), 1.0);

        modifiers.add(ModifierDef {
            id: "synergy_a".to_string(),
            label_de: "Synergie A".to_string(),
            effects: vec![
                ModifierEffect::LifeStealOnKill(25),
                ModifierEffect::ManaOnKill(20),
                ModifierEffect::FrostProcSecs(3.5),
                ModifierEffect::ChainLightningPct(0.50),
                ModifierEffect::IncomingDamageMultiplier(0.40),
            ],
        });
        modifiers.add(ModifierDef {
            id: "synergy_b".to_string(),
            label_de: "Synergie B".to_string(),
            effects: vec![
                ModifierEffect::LifeStealOnKill(30),
                ModifierEffect::ManaOnKill(25),
                ModifierEffect::FrostProcSecs(4.0),
                ModifierEffect::ChainLightningPct(0.60),
                ModifierEffect::IncomingDamageMultiplier(0.80),
            ],
        });

        assert_eq!(modifiers.lifesteal_on_kill(), 40);
        assert_eq!(modifiers.mana_on_kill(), 30);
        assert_eq!(modifiers.frost_proc_secs(), 5.0);
        assert_eq!(modifiers.chain_lightning_pct(), 0.75);
        assert_eq!(modifiers.incoming_damage_multiplier(), 0.50);

        let Ok(encoded) = ron::to_string(&modifiers) else {
            panic!("synergy modifiers should serialize to RON");
        };
        let Ok(decoded) = ron::from_str::<CombatModifiers>(&encoded) else {
            panic!("synergy modifiers should deserialize from RON");
        };
        assert_eq!(decoded, modifiers);
    }
}
