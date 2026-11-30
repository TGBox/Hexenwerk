//! Pure deterministic combat rules, classes, weapons, mana pools, and hit geometry.

/// Playable hero archetypes available in Hexenwerk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlayerClass {
    /// Heavy melee bruiser with fiery banishment magic.
    #[default]
    IronPriest,
    /// Agile spellcaster wielding frost shards and storm lightning.
    RuneWitch,
}

impl PlayerClass {
    /// Returns the localized German class name.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::IronPriest => "Eisenpriester",
            Self::RuneWitch => "Runenhexe",
        }
    }

    /// Returns a concise German tactical summary for class selection UI.
    #[must_use]
    pub const fn description_de(self) -> &'static str {
        match self {
            Self::IronPriest => "Wuchtiger Nahkampf & Bann-Magie",
            Self::RuneWitch => "Schnelle Kristall-Salven & Elementar-Zauber",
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
        }
    }

    /// Returns the class maximum health points.
    #[must_use]
    pub const fn max_health(self) -> i32 {
        match self {
            Self::IronPriest => 120,
            Self::RuneWitch => 95,
        }
    }

    /// Returns horizontal movement speed in meters per second.
    #[must_use]
    pub const fn move_speed(self) -> f32 {
        match self {
            Self::IronPriest => 7.2,
            Self::RuneWitch => 8.2,
        }
    }

    /// Switches to the opposing hero class.
    pub fn toggle(&mut self) {
        *self = match self {
            Self::IronPriest => Self::RuneWitch,
            Self::RuneWitch => Self::IronPriest,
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

/// Unique identifier for each of the 6 MVP weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeaponId {
    IronMace,
    SerpentStaff,
    BaneTorch,
    CrystalDagger,
    FrostShardStaff,
    StormGrimoire,
}

impl WeaponId {
    /// Returns all six weapon identifiers in canonical order.
    pub const ALL: [Self; 6] = [
        Self::IronMace,
        Self::SerpentStaff,
        Self::BaneTorch,
        Self::CrystalDagger,
        Self::FrostShardStaff,
        Self::StormGrimoire,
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
        }
    }

    /// Returns whether this weapon primarily swings as a close-quarters melee weapon.
    #[must_use]
    pub const fn is_melee(self) -> bool {
        matches!(self, Self::IronMace | Self::CrystalDagger)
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

/// Returns the authoritative static specification for `id`.
#[must_use]
pub const fn weapon_spec(id: WeaponId) -> WeaponSpec {
    match id {
        WeaponId::IronMace => WeaponSpec {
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
        WeaponId::SerpentStaff => WeaponSpec {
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
        WeaponId::BaneTorch => WeaponSpec {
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
        WeaponId::CrystalDagger => WeaponSpec {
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
        WeaponId::FrostShardStaff => WeaponSpec {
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
        WeaponId::StormGrimoire => WeaponSpec {
            id,
            name_de: "Blitz-Grimoire",
            slot: 3,
            mana_cost: Some((ManaPoolKind::Green, 7)),
            damage: 48,
            cooldown_secs: 0.48,
            recoil_trauma: 0.30,
            delivery: DeliveryKind::Hitscan { range: 38.0 },
        },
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

/// Player combat vitals, dual mana pools, and weapon state.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerCombatState {
    /// Currently selected hero class.
    pub class: PlayerClass,
    /// Current health points.
    pub health: i32,
    /// Maximum health points for the active class.
    pub max_health: i32,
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
            blue_mana: 80,
            max_blue_mana: 100,
            green_mana: 60,
            max_green_mana: 100,
            active_slot: 0,
            fire_cooldown: 0.0,
            attack_anim_timer: 0.0,
            attack_anim_duration: 0.25,
        }
    }

    /// Switches the active hero class and updates max health while preserving mana.
    pub fn switch_class(&mut self, class: PlayerClass) {
        if self.class == class {
            return;
        }
        self.class = class;
        self.max_health = class.max_health();
        self.health = self.max_health;
        self.active_slot = self.active_slot.min(2);
        self.fire_cooldown = 0.0;
        self.attack_anim_timer = 0.0;
    }

    /// Returns the currently equipped `WeaponId`.
    #[must_use]
    pub const fn active_weapon(&self) -> WeaponId {
        self.class.weapons()[self.active_slot]
    }

    /// Returns the `WeaponSpec` of the currently equipped weapon.
    #[must_use]
    pub const fn active_spec(&self) -> WeaponSpec {
        weapon_spec(self.active_weapon())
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

    /// Advances cooldown and attack animation timers by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        let step = dt.max(0.0);
        self.fire_cooldown = (self.fire_cooldown - step).max(0.0);
        self.attack_anim_timer = (self.attack_anim_timer - step).max(0.0);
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
        assert!(PlayerClass::IronPriest.max_health() > PlayerClass::RuneWitch.max_health());
        assert!(PlayerClass::RuneWitch.move_speed() > PlayerClass::IronPriest.move_speed());

        let mut class = PlayerClass::IronPriest;
        class.toggle();
        assert_eq!(class, PlayerClass::RuneWitch);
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
}
