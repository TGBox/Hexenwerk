//! Runtime enemy AI stepping, grounded/flying movement, boss phases, and hostile projectiles.

use bevy::prelude::*;

use crate::domain::audio_synth::SfxId;
use crate::domain::collision::CylinderCollider;
use crate::domain::combat::{segment_hits_cylinder, spread_directions, TargetCylinder, WeaponId};
use crate::domain::enemy::{
    boss_phase_for_hp, enemy_spec, BossPhase, EnemyAttackKind, EnemyBrain, EnemyKind,
    EnemyStepInput,
};
use crate::domain::level::EnemySpawnDef;
use crate::game::audio::PlaySfx;
use crate::game::combat::{BossTelegraphRing, CombatTarget, SparkParticle};
use crate::game::player::PlayerMotor;
use crate::game::state::{
    ActiveRoom, AppState, BossHudState, CampaignProgressRes, CombatFeedbackState, PlayerCombat,
    RunStateRes, VisualMode,
};
use crate::game::visuals::VisualRegistry;

const ENEMY_GRAVITY: f32 = 20.0;

/// Plugin advancing enemy AI, movement, melee strikes, boss phases, and hostile projectiles.
pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (step_enemies, step_enemy_projectiles)
                .chain()
                .run_if(in_state(AppState::Playing)),
        );
    }
}

/// Active enemy AI controller and kinematic body state.
#[derive(Component, Debug, Clone)]
pub struct EnemyAgent {
    /// Deterministic finite-state-machine brain.
    pub brain: EnemyBrain,
    /// Current velocity `[vx, vy, vz]` in m/s.
    pub velocity: [f32; 3],
    /// Kinematic collision cylinder matching the archetype spec.
    pub collider: CylinderCollider,
}

impl EnemyAgent {
    /// Creates an `EnemyAgent` initialized from `enemy_spec(kind)`.
    #[must_use]
    pub fn new(kind: EnemyKind, strafe_sign: f32) -> Self {
        let spec = enemy_spec(kind);
        Self {
            brain: EnemyBrain::new(kind, strafe_sign),
            velocity: [0.0, 0.0, 0.0],
            collider: CylinderCollider {
                radius: spec.radius,
                height: spec.height,
                step_height: 0.55,
            },
        }
    }
}

/// Hostile projectile fired by ranged enemy archetypes.
#[derive(Component, Debug, Clone)]
pub struct EnemyProjectile {
    /// Velocity vector in m/s.
    pub velocity: Vec3,
    /// Collision radius in meters.
    pub radius: f32,
    /// Damage applied to the player on impact.
    pub damage: i32,
    /// Area splash radius on impact (`0.0` for direct hits only).
    pub splash_radius: f32,
    /// Remaining lifetime in seconds.
    pub remaining_secs: f32,
}

#[allow(clippy::too_many_arguments)]
fn step_enemies(
    mut commands: Commands,
    time: Res<Time>,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    registry: Res<VisualRegistry>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut boss_hud: ResMut<BossHudState>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    mut next_state: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<PlaySfx>,
    player_query: Query<(&Transform, &PlayerMotor), Without<EnemyAgent>>,
    mut enemy_query: Query<
        (Entity, &mut EnemyAgent, &mut CombatTarget, &mut Transform),
        Without<PlayerMotor>,
    >,
) {
    let Some(room) = active_room else {
        return;
    };
    let Ok((player_tf, player_motor)) = player_query.single() else {
        return;
    };

    let dt = time.delta_secs().min(0.05);
    let enemy_dmg_scale = if run_state.0.active {
        run_state
            .0
            .current_spec()
            .map_or(1.0, |s| s.enemy_damage_scale)
    } else {
        1.0
    };
    let player_pos = player_tf.translation;
    let player_eye = player_pos + Vec3::new(0.0, 1.45, 0.0);
    let mut pending_ally_heals: Vec<(Entity, Vec3, i32)> = Vec::new();
    let mut hit_player = false;

    for (enemy_entity, mut agent, mut target, mut tf) in &mut enemy_query {
        if !target.is_active() {
            continue;
        }
        if target.hit_flash_timer > 0.0 {
            agent.brain.alert();
        }

        let spec = enemy_spec(agent.brain.kind);
        if spec.kind.is_boss() {
            let phase = boss_phase_for_hp(target.health.current, target.health.max);
            if agent.brain.set_boss_phase(phase) && phase == BossPhase::Phase2 {
                boss_hud.boss_phase_banner_timer = 3.2;
                feedback.add_trauma(0.45);
                let ring = registry.spawn_telegraph_ring(&mut commands, tf.translation, 0.8, true);
                commands.entity(ring).insert(BossTelegraphRing {
                    remaining_secs: 0.65,
                    total_secs: 0.65,
                    max_radius: 5.5,
                });
                let phase_notice = match spec.kind {
                    EnemyKind::ArchAlchemist => {
                        "PHASE II: Erz-Alchemist Vaelor bricht die Großen Phiolen!"
                    }
                    EnemyKind::AstralArchon => {
                        "PHASE II: Der Astral-Archon zerreißt den Schleier der Sterne!"
                    }
                    _ => "PHASE II: Der Sanktuarium-Wächter entfesselt seinen Zorn!",
                };
                feedback.set_notice(phase_notice, 3.2);
                sfx.write(PlaySfx::new(SfxId::BossPhaseTwo));
                spawn_enemy_impact_sparks(&mut commands, &registry, tf.translation + Vec3::Y * 1.5);

                let (minion_kind, minion_offsets) = match spec.kind {
                    EnemyKind::ArchAlchemist => (
                        EnemyKind::PlagueAlchemist,
                        [
                            tf.translation + Vec3::new(3.0, 0.0, 1.4),
                            tf.translation + Vec3::new(-3.0, 0.0, 1.4),
                            tf.translation + Vec3::new(0.0, 0.0, 2.2),
                        ],
                    ),
                    EnemyKind::AstralArchon => (
                        EnemyKind::ShadowAssassin,
                        [
                            tf.translation + Vec3::new(3.2, 0.0, 1.4),
                            tf.translation + Vec3::new(-3.2, 0.0, 1.4),
                            tf.translation + Vec3::new(0.0, 0.0, 2.4),
                        ],
                    ),
                    _ => (
                        EnemyKind::GargoyleWisp,
                        [
                            tf.translation + Vec3::new(3.2, 1.4, 1.5),
                            tf.translation + Vec3::new(-3.2, 1.4, 1.5),
                            tf.translation + Vec3::new(0.0, 1.6, 2.2),
                        ],
                    ),
                };
                let minion_spec = enemy_spec(minion_kind);
                let summon_pos = minion_offsets
                    .into_iter()
                    .find(|p| {
                        !room.collision.sphere_overlaps_solid(
                            [p.x, p.y + minion_spec.height * 0.5, p.z],
                            minion_spec.radius,
                        )
                    })
                    .unwrap_or(tf.translation + Vec3::new(0.0, 0.2, 1.2));

                let minion_def = EnemySpawnDef {
                    id: "boss_phase2_minion".to_string(),
                    kind: minion_kind,
                    position: summon_pos.to_array(),
                };
                let minion = registry.spawn_dual_enemy(&mut commands, &minion_def, *visual_mode);
                let mut minion_agent = EnemyAgent::new(minion_kind, 1.0);
                minion_agent.brain.alert();
                commands.entity(minion).insert((
                    CombatTarget::new_enemy(minion_kind, summon_pos),
                    minion_agent,
                ));
            }

            boss_hud.active = true;
            boss_hud.name_de = spec.kind.display_name_de();
            boss_hud.current_hp = target.health.current;
            boss_hud.max_hp = target.health.max;
            boss_hud.phase_two = phase == BossPhase::Phase2;
        }

        let enemy_eye = tf.translation + Vec3::new(0.0, spec.height * 0.72, 0.0);
        let to_player = player_eye - enemy_eye;
        let dist_eyes = to_player.length();
        let has_los = if dist_eyes < 1e-4 {
            true
        } else {
            room.collision
                .raycast(enemy_eye.to_array(), to_player.to_array(), dist_eyes)
                .is_none()
        };

        let out = agent.brain.step(EnemyStepInput {
            self_pos: tf.translation.to_array(),
            player_pos: player_pos.to_array(),
            has_line_of_sight: has_los,
            dt,
        });

        if spec.is_flying {
            let delta = Vec3::from_array(out.desired_velocity) * dt;
            let mut next = tf.translation + delta;
            let center_y = spec.height * 0.5;
            if room
                .collision
                .sphere_overlaps_solid([next.x, next.y + center_y, next.z], spec.radius * 0.85)
            {
                let try_x = Vec3::new(next.x, tf.translation.y, tf.translation.z);
                let try_z = Vec3::new(tf.translation.x, tf.translation.y, next.z);
                if !room.collision.sphere_overlaps_solid(
                    [try_x.x, try_x.y + center_y, try_x.z],
                    spec.radius * 0.85,
                ) {
                    next = try_x;
                } else if !room.collision.sphere_overlaps_solid(
                    [try_z.x, try_z.y + center_y, try_z.z],
                    spec.radius * 0.85,
                ) {
                    next = try_z;
                } else {
                    next = tf.translation;
                }
            }
            tf.translation = next;
        } else {
            agent.velocity[0] = out.desired_velocity[0];
            agent.velocity[2] = out.desired_velocity[2];
            agent.velocity[1] -= ENEMY_GRAVITY * dt;
            let res = room.collision.move_and_slide(
                tf.translation.to_array(),
                agent.velocity,
                agent.collider,
                dt,
            );
            tf.translation = Vec3::from_array(res.position);
            agent.velocity = res.velocity;
        }

        target.base_position = tf.translation;

        let look_flat = Vec3::new(
            player_pos.x - tf.translation.x,
            0.0,
            player_pos.z - tf.translation.z,
        );
        if look_flat.length_squared() > 1e-4 {
            tf.rotation = Quat::from_rotation_y(look_flat.x.atan2(look_flat.z));
        }

        if out.perform_attack {
            let scaled_damage = ((spec.damage as f32) * enemy_dmg_scale).round().max(1.0) as i32;
            match spec.attack {
                EnemyAttackKind::Melee { range } => {
                    if tf.translation.distance(player_pos) <= range + 0.4 && has_los {
                        let outcome = player_combat.0.take_damage(scaled_damage);
                        if outcome.health_lost > 0 || outcome.absorbed_by_shield > 0 {
                            feedback.register_directional_damage(
                                0.36,
                                tf.translation,
                                player_pos,
                                player_motor.yaw,
                            );
                            sfx.write(PlaySfx::new(SfxId::PlayerHurt));
                        } else if player_combat.0.is_dash_invulnerable() {
                            feedback.set_notice("Ausgewichen!", 0.9);
                        }
                        if outcome.dead {
                            hit_player = true;
                        }
                    }
                }
                EnemyAttackKind::ShadowDash { range, dash_speed } => {
                    let flat = Vec3::new(
                        player_pos.x - tf.translation.x,
                        0.0,
                        player_pos.z - tf.translation.z,
                    );
                    let dir = flat.normalize_or_zero();
                    let dash_vel = [dir.x * dash_speed, 0.0, dir.z * dash_speed];
                    let res = room.collision.move_and_slide(
                        tf.translation.to_array(),
                        dash_vel,
                        agent.collider,
                        0.22,
                    );
                    tf.translation = Vec3::from_array(res.position);
                    target.base_position = tf.translation;
                    spawn_enemy_impact_sparks(
                        &mut commands,
                        &registry,
                        tf.translation + Vec3::Y * 1.1,
                    );
                    if tf.translation.distance(player_pos) <= range + 0.5 && has_los {
                        let outcome = player_combat.0.take_damage(scaled_damage);
                        if outcome.health_lost > 0 || outcome.absorbed_by_shield > 0 {
                            feedback.register_directional_damage(
                                0.38,
                                tf.translation,
                                player_pos,
                                player_motor.yaw,
                            );
                            sfx.write(PlaySfx::new(SfxId::PlayerHurt));
                        } else if player_combat.0.is_dash_invulnerable() {
                            feedback.set_notice("Ausgewichen!", 0.9);
                        }
                        if outcome.dead {
                            hit_player = true;
                        }
                    }
                }
                EnemyAttackKind::WardVolley {
                    speed,
                    radius,
                    count,
                    spread_deg,
                    heal_ally_amount,
                } => {
                    let dir = to_player.normalize_or_zero();
                    let spawn_offset = (spec.radius + 0.25).min((dist_eyes - 0.15).max(0.0));
                    let spawn_pos = enemy_eye + dir * spawn_offset;
                    let right = dir.cross(Vec3::Y).normalize_or_zero();
                    let dirs =
                        spread_directions(dir.to_array(), right.to_array(), count, spread_deg);
                    for d in dirs {
                        let proj = registry.spawn_enemy_projectile_visual(
                            &mut commands,
                            spec.kind,
                            spawn_pos,
                            *visual_mode,
                        );
                        commands.entity(proj).insert(EnemyProjectile {
                            velocity: Vec3::from_array(d) * speed,
                            radius,
                            damage: scaled_damage,
                            splash_radius: 0.0,
                            remaining_secs: 4.0,
                        });
                    }
                    if heal_ally_amount > 0 {
                        pending_ally_heals.push((enemy_entity, tf.translation, heal_ally_amount));
                    }
                }
                EnemyAttackKind::Projectile { speed, radius } => {
                    let dir = to_player.normalize_or_zero();
                    let spawn_offset = (spec.radius + 0.25).min((dist_eyes - 0.15).max(0.0));
                    let spawn_pos = enemy_eye + dir * spawn_offset;
                    let proj = registry.spawn_enemy_projectile_visual(
                        &mut commands,
                        spec.kind,
                        spawn_pos,
                        *visual_mode,
                    );
                    commands.entity(proj).insert(EnemyProjectile {
                        velocity: dir * speed,
                        radius,
                        damage: scaled_damage,
                        splash_radius: 0.0,
                        remaining_secs: 4.0,
                    });
                }
                EnemyAttackKind::SplashProjectile {
                    speed,
                    radius,
                    splash_radius,
                } => {
                    let dir = to_player.normalize_or_zero();
                    let spawn_offset = (spec.radius + 0.25).min((dist_eyes - 0.15).max(0.0));
                    let spawn_pos = enemy_eye + dir * spawn_offset;
                    let proj = registry.spawn_enemy_projectile_visual(
                        &mut commands,
                        spec.kind,
                        spawn_pos,
                        *visual_mode,
                    );
                    commands.entity(proj).insert(EnemyProjectile {
                        velocity: dir * speed,
                        radius,
                        damage: scaled_damage,
                        splash_radius,
                        remaining_secs: 4.0,
                    });
                }
                EnemyAttackKind::BossVolley {
                    speed,
                    radius,
                    count_phase1,
                    count_phase2,
                    spread_deg,
                    splash_radius,
                } => {
                    let phase_two = agent.brain.boss_phase == BossPhase::Phase2;
                    let count = if phase_two {
                        count_phase2
                    } else {
                        count_phase1
                    };
                    let ring_radius = if splash_radius > 0.0 {
                        splash_radius.max(3.2)
                    } else if phase_two {
                        4.0
                    } else {
                        2.8
                    };
                    let ring =
                        registry.spawn_telegraph_ring(&mut commands, player_pos, 0.5, phase_two);
                    commands.entity(ring).insert(BossTelegraphRing {
                        remaining_secs: 0.72,
                        total_secs: 0.72,
                        max_radius: ring_radius,
                    });
                    let ring_radius = if splash_radius > 0.0 {
                        splash_radius.max(3.2)
                    } else if phase_two {
                        4.0
                    } else {
                        2.8
                    };
                    let ring =
                        registry.spawn_telegraph_ring(&mut commands, player_pos, 0.5, phase_two);
                    commands.entity(ring).insert(BossTelegraphRing {
                        remaining_secs: 0.72,
                        total_secs: 0.72,
                        max_radius: ring_radius,
                    });
                    let dir = to_player.normalize_or_zero();
                    let spawn_offset = (spec.radius + 0.30).min((dist_eyes - 0.15).max(0.0));
                    let spawn_pos = enemy_eye + dir * spawn_offset;
                    let right = dir.cross(Vec3::Y).normalize_or_zero();
                    let dirs =
                        spread_directions(dir.to_array(), right.to_array(), count, spread_deg);
                    sfx.write(PlaySfx::new(SfxId::BossVolley));
                    for d in dirs {
                        let proj = registry.spawn_enemy_projectile_visual(
                            &mut commands,
                            spec.kind,
                            spawn_pos,
                            *visual_mode,
                        );
                        commands.entity(proj).insert(EnemyProjectile {
                            velocity: Vec3::from_array(d) * speed,
                            radius,
                            damage: scaled_damage,
                            splash_radius,
                            remaining_secs: 4.5,
                        });
                    }
                }
            }
        }
    }

    for (caster_ent, caster_pos, heal_amt) in pending_ally_heals {
        let mut best: Option<(Entity, Vec3, f32)> = None;
        for (other_ent, _, target, tf) in &enemy_query {
            if other_ent == caster_ent || !target.is_active() {
                continue;
            }
            if target.health.current >= target.health.max {
                continue;
            }
            if tf.translation.distance(caster_pos) <= 12.0 {
                let ratio = target.health.current as f32 / target.health.max.max(1) as f32;
                if best.is_none_or(|(_, _, best_ratio)| ratio < best_ratio) {
                    best = Some((other_ent, tf.translation, ratio));
                }
            }
        }
        if let Some((ally_ent, ally_pos, _)) = best {
            if let Ok((_, _, mut ally_target, _)) = enemy_query.get_mut(ally_ent) {
                ally_target.health.current =
                    (ally_target.health.current + heal_amt).min(ally_target.health.max);
                spawn_enemy_impact_sparks(&mut commands, &registry, ally_pos + Vec3::Y * 1.3);
            }
        }
    }

    if hit_player {
        let boss_already_cleared = room.definition.id == "boss_altar"
            && (if run_state.0.active {
                !boss_hud.active
            } else {
                progress.0.boss_defeated
            });
        if !boss_already_cleared {
            next_state.set(AppState::Defeated);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_enemy_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    active_room: Option<Res<ActiveRoom>>,
    registry: Res<VisualRegistry>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    boss_hud: Res<BossHudState>,
    mut next_state: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<PlaySfx>,
    player_query: Query<(&Transform, &PlayerMotor), Without<EnemyProjectile>>,
    mut projectiles: Query<(Entity, &mut Transform, &mut EnemyProjectile), Without<PlayerMotor>>,
) {
    let Some(room) = active_room else {
        return;
    };
    let Ok((player_tf, player_motor)) = player_query.single() else {
        return;
    };

    let dt = time.delta_secs().min(0.05);
    let player_cyl = TargetCylinder {
        feet: player_tf.translation.to_array(),
        radius: 0.42,
        height: 1.8,
    };

    for (entity, mut tf, mut proj) in &mut projectiles {
        proj.remaining_secs -= dt;
        if proj.remaining_secs <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }

        let start = tf.translation;
        let end = start + proj.velocity * dt;
        let delta = end - start;
        let step_len = delta.length();
        let wall_hit =
            room.collision
                .raycast(start.to_array(), delta.to_array(), step_len + proj.radius);
        let max_t = wall_hit.unwrap_or(step_len);

        let player_hit =
            segment_hits_cylinder(start.to_array(), end.to_array(), proj.radius, player_cyl)
                .filter(|&t| t <= max_t);

        if player_hit.is_some() || wall_hit.is_some() {
            let impact_t = match (player_hit, wall_hit) {
                (Some(t), _) => t,
                (None, Some(w)) => w.min(step_len),
                (None, None) => step_len,
            };
            let impact = start + delta.normalize_or_zero() * impact_t;
            let applied_dmg = if player_hit.is_some() {
                Some(proj.damage)
            } else if proj.splash_radius > 0.0 {
                let player_center = player_tf.translation + Vec3::Y * 0.9;
                let dist = player_center.distance(impact);
                let reach = proj.splash_radius + player_cyl.radius;
                if dist <= reach {
                    let scale = (1.0 - dist / reach.max(0.1)).clamp(0.55, 1.0);
                    Some(((proj.damage as f32) * scale).round().max(1.0) as i32)
                } else {
                    None
                }
            } else {
                None
            };

            if proj.splash_radius > 0.0 {
                spawn_acid_impact_sparks(&mut commands, &registry, impact);
            } else {
                spawn_enemy_impact_sparks(&mut commands, &registry, impact);
            }
            commands.entity(entity).despawn();

            if let Some(dmg) = applied_dmg {
                let outcome = player_combat.0.take_damage(dmg);
                if outcome.health_lost > 0 || outcome.absorbed_by_shield > 0 {
                    let source_pos = impact - proj.velocity.normalize_or_zero();
                    feedback.register_directional_damage(
                        0.28,
                        source_pos,
                        player_tf.translation,
                        player_motor.yaw,
                    );
                    sfx.write(PlaySfx::new(SfxId::PlayerHurt));
                } else if player_combat.0.is_dash_invulnerable() {
                    feedback.set_notice("Ausgewichen!", 0.9);
                }
                let boss_already_cleared = room.definition.id == "boss_altar"
                    && (if run_state.0.active {
                        !boss_hud.active
                    } else {
                        progress.0.boss_defeated
                    });
                if outcome.dead && !boss_already_cleared {
                    next_state.set(AppState::Defeated);
                    return;
                }
            }
        } else {
            tf.translation = end;
        }
    }
}

fn spawn_enemy_impact_sparks(commands: &mut Commands, registry: &VisualRegistry, position: Vec3) {
    for i in 0..5 {
        let angle = (i as f32 / 5.0) * std::f32::consts::TAU;
        let spark = registry.spawn_spark_cube(commands, position, WeaponId::BaneTorch);
        commands.entity(spark).insert(SparkParticle {
            velocity: Vec3::new(angle.cos() * 2.5, 2.0, angle.sin() * 2.5),
            remaining_secs: 0.25,
            total_secs: 0.25,
        });
    }
}

fn spawn_acid_impact_sparks(commands: &mut Commands, registry: &VisualRegistry, position: Vec3) {
    for i in 0..8 {
        let angle = (i as f32 / 8.0) * std::f32::consts::TAU;
        let spark = registry.spawn_spark_cube(commands, position, WeaponId::SerpentStaff);
        commands.entity(spark).insert(SparkParticle {
            velocity: Vec3::new(angle.cos() * 3.1, 2.2, angle.sin() * 3.1),
            remaining_secs: 0.30,
            total_secs: 0.30,
        });
    }
}
