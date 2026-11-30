//! Pure deterministic enemy definitions and finite-state-machine AI logic.

use serde::{Deserialize, Serialize};

/// Standard enemy archetypes implemented in Milestone M3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnemyKind {
    /// Ranged cultist firing arcane bolts.
    Acolyte,
    /// Agile airborne creature that strafes and fires embers.
    GargoyleWisp,
    /// Heavily armored melee construct.
    IronGolem,
}

impl EnemyKind {
    /// Canonical list of all standard enemy archetypes.
    pub const ALL: [Self; 3] = [Self::Acolyte, Self::GargoyleWisp, Self::IronGolem];

    /// Stable snake_case asset key for sprite override lookup.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Acolyte => "acolyte",
            Self::GargoyleWisp => "gargoyle_wisp",
            Self::IronGolem => "iron_golem",
        }
    }

    /// Localized German display name.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::Acolyte => "Akolyth",
            Self::GargoyleWisp => "Gargoyle-Irrlicht",
            Self::IronGolem => "Eisengolem",
        }
    }
}

/// Attack behavior executed at the end of an enemy's windup phase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnemyAttackKind {
    /// Direct close-range strike.
    Melee {
        /// Maximum strike reach in meters.
        range: f32,
    },
    /// Aimed projectile launched toward the player.
    Projectile {
        /// Travel speed in m/s.
        speed: f32,
        /// Collision radius in meters.
        radius: f32,
    },
}

/// Authoritative combat and movement tuning for an enemy archetype.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemySpec {
    /// Enemy archetype.
    pub kind: EnemyKind,
    /// Maximum hit points.
    pub max_health: i32,
    /// Cylindrical collision radius in meters.
    pub radius: f32,
    /// Cylindrical height in meters.
    pub height: f32,
    /// Base horizontal movement speed in m/s.
    pub move_speed: f32,
    /// Whether this enemy hovers/flies instead of walking on floors.
    pub is_flying: bool,
    /// Maximum detection sight distance in meters.
    pub sight_range: f32,
    /// Maximum distance at which an attack windup may begin.
    pub attack_range: f32,
    /// Preferred spacing distance where forward approach stops.
    pub stop_dist: f32,
    /// Damage dealt per attack.
    pub damage: i32,
    /// Cooldown between attacks in seconds.
    pub cooldown_secs: f32,
    /// Telegraph duration before attack release in seconds.
    pub windup_secs: f32,
    /// Brief post-attack pause before chasing again in seconds.
    pub recover_secs: f32,
    /// Attack execution mode.
    pub attack: EnemyAttackKind,
}

/// Returns the static specification for `kind`.
#[must_use]
pub const fn enemy_spec(kind: EnemyKind) -> EnemySpec {
    match kind {
        EnemyKind::Acolyte => EnemySpec {
            kind,
            max_health: 75,
            radius: 0.45,
            height: 1.95,
            move_speed: 3.4,
            is_flying: false,
            sight_range: 18.0,
            attack_range: 11.5,
            stop_dist: 6.2,
            damage: 12,
            cooldown_secs: 1.75,
            windup_secs: 0.35,
            recover_secs: 0.45,
            attack: EnemyAttackKind::Projectile {
                speed: 14.5,
                radius: 0.18,
            },
        },
        EnemyKind::GargoyleWisp => EnemySpec {
            kind,
            max_health: 55,
            radius: 0.42,
            height: 1.35,
            move_speed: 4.8,
            is_flying: true,
            sight_range: 20.0,
            attack_range: 9.5,
            stop_dist: 4.5,
            damage: 9,
            cooldown_secs: 1.35,
            windup_secs: 0.25,
            recover_secs: 0.35,
            attack: EnemyAttackKind::Projectile {
                speed: 18.0,
                radius: 0.15,
            },
        },
        EnemyKind::IronGolem => EnemySpec {
            kind,
            max_health: 165,
            radius: 0.68,
            height: 2.45,
            move_speed: 2.6,
            is_flying: false,
            sight_range: 16.0,
            attack_range: 2.4,
            stop_dist: 1.85,
            damage: 22,
            cooldown_secs: 1.55,
            windup_secs: 0.45,
            recover_secs: 0.55,
            attack: EnemyAttackKind::Melee { range: 2.55 },
        },
    }
}

/// Finite-state-machine states for enemy AI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnemyAiState {
    /// Waiting until player enters sight range or enemy takes damage.
    Idle,
    /// Pursuing player into preferred attack range.
    Chase,
    /// Telegraphing an imminent attack.
    Windup {
        /// Seconds remaining until the attack triggers.
        remaining_secs: f32,
    },
    /// Post-attack recovery window.
    Recover {
        /// Seconds remaining until returning to `Chase`.
        remaining_secs: f32,
    },
}

/// Per-frame perception inputs supplied to `EnemyBrain::step`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyStepInput {
    /// Enemy feet world position `[x, y, z]`.
    pub self_pos: [f32; 3],
    /// Player feet world position `[x, y, z]`.
    pub player_pos: [f32; 3],
    /// Whether an unobstructed ray exists between enemy and player eyes.
    pub has_line_of_sight: bool,
    /// Frame step delta in seconds.
    pub dt: f32,
}

/// Per-frame steering and attack intent emitted by `EnemyBrain::step`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyStepOutput {
    /// Desired movement velocity `[vx, vy, vz]` in m/s.
    pub desired_velocity: [f32; 3],
    /// True on the exact tick when windup completes and an attack should fire.
    pub perform_attack: bool,
    /// True while slowed by a frost chill effect.
    pub chilled: bool,
}

/// Deterministic FSM controller for an individual enemy instance.
#[derive(Debug, Clone, PartialEq)]
pub struct EnemyBrain {
    /// Enemy archetype.
    pub kind: EnemyKind,
    /// Current AI state.
    pub state: EnemyAiState,
    /// Remaining attack cooldown in seconds.
    pub attack_cooldown: f32,
    /// Remaining frost slow duration in seconds.
    pub chill_timer: f32,
    /// Seconds elapsed since last line of sight while chasing.
    pub lost_sight_timer: f32,
    /// Horizontal strafe direction (`-1.0` or `1.0`) for flying wisps.
    pub strafe_sign: f32,
}

impl EnemyBrain {
    /// Creates an idle `EnemyBrain` for `kind`.
    #[must_use]
    pub const fn new(kind: EnemyKind, strafe_sign: f32) -> Self {
        Self {
            kind,
            state: EnemyAiState::Idle,
            attack_cooldown: 0.0,
            chill_timer: 0.0,
            lost_sight_timer: 0.0,
            strafe_sign: if strafe_sign < 0.0 { -1.0 } else { 1.0 },
        }
    }

    /// Alerts an idle enemy immediately (for instance, when hit from afar).
    pub fn alert(&mut self) {
        if matches!(self.state, EnemyAiState::Idle) {
            self.state = EnemyAiState::Chase;
            self.lost_sight_timer = 0.0;
        }
    }

    /// Applies or refreshes a frost chill slow for `duration_secs`.
    pub fn apply_chill(&mut self, duration_secs: f32) {
        self.chill_timer = self.chill_timer.max(duration_secs.max(0.0));
        self.alert();
    }

    /// Returns true while chilled by a *Frost-Urne*.
    #[must_use]
    pub fn is_chilled(&self) -> bool {
        self.chill_timer > 0.0
    }

    /// Advances the enemy FSM by `input.dt` and outputs desired steering and attack intent.
    pub fn step(&mut self, input: EnemyStepInput) -> EnemyStepOutput {
        let dt = input.dt.max(0.0);
        let spec = enemy_spec(self.kind);

        self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        self.chill_timer = (self.chill_timer - dt).max(0.0);

        let chilled = self.is_chilled();
        let speed_scale = if chilled { 0.45 } else { 1.0 };

        let dx = input.player_pos[0] - input.self_pos[0];
        let dz = input.player_pos[2] - input.self_pos[2];
        let horiz_dist = (dx * dx + dz * dz).sqrt();

        let hover_vy = if spec.is_flying {
            let desired_y = input.player_pos[1] + 1.35;
            ((desired_y - input.self_pos[1]) * 2.5).clamp(-3.2, 3.2) * speed_scale
        } else {
            0.0
        };

        let mut desired_velocity = [0.0, 0.0, 0.0];
        let mut perform_attack = false;

        match self.state {
            EnemyAiState::Idle => {
                if input.has_line_of_sight && horiz_dist <= spec.sight_range {
                    self.state = EnemyAiState::Chase;
                    self.lost_sight_timer = 0.0;
                }
            }
            EnemyAiState::Chase => {
                if input.has_line_of_sight {
                    self.lost_sight_timer = 0.0;
                } else {
                    self.lost_sight_timer += dt;
                    if self.lost_sight_timer > 6.0 {
                        self.state = EnemyAiState::Idle;
                        return EnemyStepOutput {
                            desired_velocity,
                            perform_attack,
                            chilled,
                        };
                    }
                }

                if input.has_line_of_sight
                    && horiz_dist <= spec.attack_range
                    && self.attack_cooldown <= 0.0
                {
                    self.state = EnemyAiState::Windup {
                        remaining_secs: spec.windup_secs,
                    };
                    desired_velocity = [0.0, hover_vy * 0.3, 0.0];
                } else if horiz_dist > 1e-4 {
                    let inv = 1.0 / horiz_dist;
                    let nx = dx * inv;
                    let nz = dz * inv;

                    let forward_factor = if horiz_dist > spec.stop_dist {
                        1.0
                    } else {
                        0.0
                    };
                    let strafe_factor = if spec.is_flying && horiz_dist <= spec.attack_range {
                        0.65 * self.strafe_sign
                    } else {
                        0.0
                    };

                    let mut vx = nx * forward_factor - nz * strafe_factor;
                    let mut vz = nz * forward_factor + nx * strafe_factor;
                    let v_len = (vx * vx + vz * vz).sqrt();
                    if v_len > 1.0 {
                        vx /= v_len;
                        vz /= v_len;
                    }
                    let speed = spec.move_speed * speed_scale;
                    desired_velocity = [vx * speed, hover_vy, vz * speed];
                } else {
                    desired_velocity = [0.0, hover_vy, 0.0];
                }
            }
            EnemyAiState::Windup { remaining_secs } => {
                let next = remaining_secs - dt;
                if next <= 0.0 {
                    perform_attack = true;
                    self.attack_cooldown = spec.cooldown_secs;
                    self.state = EnemyAiState::Recover {
                        remaining_secs: spec.recover_secs,
                    };
                } else {
                    self.state = EnemyAiState::Windup {
                        remaining_secs: next,
                    };
                }
                desired_velocity = [0.0, hover_vy * 0.25, 0.0];
            }
            EnemyAiState::Recover { remaining_secs } => {
                let next = remaining_secs - dt;
                if next <= 0.0 {
                    self.state = EnemyAiState::Chase;
                } else {
                    self.state = EnemyAiState::Recover {
                        remaining_secs: next,
                    };
                }
                desired_velocity = [0.0, hover_vy * 0.4, 0.0];
            }
        }

        EnemyStepOutput {
            desired_velocity,
            perform_attack,
            chilled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_fsm_transitions_from_idle_to_attack_and_recover() {
        let mut brain = EnemyBrain::new(EnemyKind::IronGolem, 1.0);
        assert_eq!(brain.state, EnemyAiState::Idle);

        // Player spotted at 8 m: Idle -> Chase.
        let out = brain.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -8.0],
            has_line_of_sight: true,
            dt: 0.016,
        });
        assert_eq!(brain.state, EnemyAiState::Chase);
        assert!(!out.perform_attack);

        // Chases toward player while outside stop_dist.
        let chase = brain.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -8.0],
            has_line_of_sight: true,
            dt: 0.016,
        });
        assert!(chase.desired_velocity[2] < -1.0);

        // Within melee range: Chase -> Windup -> Attack -> Recover.
        let _ = brain.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -2.0],
            has_line_of_sight: true,
            dt: 0.016,
        });
        assert!(matches!(brain.state, EnemyAiState::Windup { .. }));

        let spec = enemy_spec(EnemyKind::IronGolem);
        let attack = brain.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -2.0],
            has_line_of_sight: true,
            dt: spec.windup_secs + 0.01,
        });
        assert!(attack.perform_attack);
        assert!(matches!(brain.state, EnemyAiState::Recover { .. }));
        assert!(brain.attack_cooldown > 0.0);

        let _ = brain.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -2.0],
            has_line_of_sight: true,
            dt: spec.recover_secs + 0.01,
        });
        assert_eq!(brain.state, EnemyAiState::Chase);
    }

    #[test]
    fn chill_slows_movement_and_alerts_idle_enemy() {
        let mut normal = EnemyBrain::new(EnemyKind::Acolyte, 1.0);
        normal.alert();
        let normal_step = normal.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -15.0],
            has_line_of_sight: true,
            dt: 0.1,
        });

        let mut chilled = EnemyBrain::new(EnemyKind::Acolyte, 1.0);
        chilled.apply_chill(4.0);
        assert_eq!(chilled.state, EnemyAiState::Chase);
        let chilled_step = chilled.step(EnemyStepInput {
            self_pos: [0.0, 0.0, 0.0],
            player_pos: [0.0, 0.0, -15.0],
            has_line_of_sight: true,
            dt: 0.1,
        });

        assert!(chilled_step.chilled);
        assert!(chilled_step.desired_velocity[2].abs() < normal_step.desired_velocity[2].abs());
    }

    #[test]
    fn flying_wisp_adjusts_vertical_velocity_and_loses_sight_timeout() {
        let mut wisp = EnemyBrain::new(EnemyKind::GargoyleWisp, -1.0);
        wisp.alert();
        let step = wisp.step(EnemyStepInput {
            self_pos: [0.0, 0.2, 0.0],
            player_pos: [0.0, 0.0, -6.0],
            has_line_of_sight: false,
            dt: 0.1,
        });
        assert!(step.desired_velocity[1] > 0.1);

        let _ = wisp.step(EnemyStepInput {
            self_pos: [0.0, 1.35, 0.0],
            player_pos: [0.0, 0.0, -6.0],
            has_line_of_sight: false,
            dt: 6.1,
        });
        assert_eq!(wisp.state, EnemyAiState::Idle);
    }
}
