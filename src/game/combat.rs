//! Runtime combat simulation: weapons, Overdrive, artifacts, projectiles, targets, and pickups.

use std::f32::consts::TAU;

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;

use crate::domain::audio_synth::{EnemyCue, SfxId};
use crate::domain::combat::{
    ray_intersect_cylinder, segment_hits_cylinder, spread_directions, ArtifactKind,
    ArtifactRejectReason, ArtifactUseOutcome, DeliveryKind, FireRejectReason, HealthPool,
    ManaPoolKind, PlayerCombatState, TargetCylinder, WeaponId,
};
use crate::domain::enemy::{enemy_spec, EnemyKind};
use crate::domain::progression::{CampaignProgress, WingSealId};
use crate::game::audio::PlaySfx;
use crate::game::enemy::EnemyAgent;
use crate::game::enemy_fx::DyingEnemy;
use crate::game::player::{PlayerCamera, PlayerMotor};
use crate::game::state::{
    ActiveRoom, AppState, BossHudState, CampaignProgressRes, CombatFeedbackState, PlayerCombat,
    RunStateRes, UserSettingsRes, VisualMode,
};
use crate::game::visuals::{Viewmodel2d, Viewmodel3d, Viewmodel3dWeapon, VisualRegistry};

const TARGET_RESPAWN_SECS: f32 = 3.5;
const MANA_RESPAWN_SECS: f32 = 6.0;
const SANCTUARY_MANA_RESPAWN_SECS: f32 = 2.5;
const SANCTUARY_ROOM_ID: &str = "sanctuary_hub";
const MANA_PICKUP_RADIUS: f32 = 1.45;
const SEAL_PICKUP_RADIUS: f32 = 1.65;

/// Plugin driving player weapons, Overdrive, artifacts, targets, mana pickups, and transient VFX.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                tick_hit_stop,
                sync_weapon_viewmodels,
                weapon_switch_input.run_if(in_state(AppState::Playing)),
                overdrive_and_artifact_input.run_if(in_state(AppState::Playing)),
                weapon_fire_input.run_if(in_state(AppState::Playing)),
                step_projectiles.run_if(in_state(AppState::Playing)),
                update_combat_targets.run_if(in_state(AppState::Playing)),
                update_mana_pickups.run_if(in_state(AppState::Playing)),
                update_wing_seal_pickups.run_if(in_state(AppState::Playing)),
                update_roguelite_chamber_clear.run_if(in_state(AppState::Playing)),
                sync_overdrive_atmosphere.run_if(in_state(AppState::Playing)),
                update_transient_fx.run_if(in_state(AppState::Playing)),
            )
                .chain(),
        );
    }
}

/// Destructible combat entity (training dummy or enemy) with cylindrical hit bounds.
#[derive(Component, Debug, Clone)]
pub struct CombatTarget {
    /// Localized German display name used in combat notices.
    pub label_de: &'static str,
    /// Deterministic HP pool.
    pub health: HealthPool,
    /// Resting world feet position.
    pub base_position: Vec3,
    /// Uniform visual scale factor.
    pub base_scale: f32,
    /// Hit cylinder radius in meters.
    pub radius: f32,
    /// Hit cylinder height in meters.
    pub height: f32,
    /// Remaining hit squash/recoil flash timer in seconds.
    pub hit_flash_timer: f32,
    /// Remaining respawn countdown while defeated in seconds.
    pub respawn_timer: f32,
    /// Whether this target respawns automatically (`true` for training dummies, `false` for enemies).
    pub respawns: bool,
    /// True if defeating this target finishes the Boss Altar encounter.
    pub is_boss: bool,
}

impl CombatTarget {
    /// Creates a Sanctuary Hub rune training dummy target.
    #[must_use]
    pub fn new_training_dummy(base_position: Vec3, scale: f32) -> Self {
        Self {
            label_de: "Übungs-Akolyth",
            health: HealthPool::new(100),
            base_position,
            base_scale: scale,
            radius: 0.55 * scale,
            height: 2.2 * scale,
            hit_flash_timer: 0.0,
            respawn_timer: 0.0,
            respawns: true,
            is_boss: false,
        }
    }

    /// Creates a combat enemy target initialized from `enemy_spec(kind)`.
    #[must_use]
    pub fn new_enemy(kind: EnemyKind, base_position: Vec3) -> Self {
        let spec = enemy_spec(kind);
        Self {
            label_de: kind.display_name_de(),
            health: HealthPool::new(spec.max_health),
            base_position,
            base_scale: 1.0,
            radius: spec.radius,
            height: spec.height,
            hit_flash_timer: 0.0,
            respawn_timer: 0.0,
            respawns: false,
            is_boss: kind.is_boss(),
        }
    }

    /// Returns true while the target is alive and can be hit.
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.health.is_dead() && self.respawn_timer <= 0.0
    }

    /// Converts this target's bounds into a pure domain `TargetCylinder`.
    #[must_use]
    pub fn cylinder(&self) -> TargetCylinder {
        TargetCylinder {
            feet: self.base_position.to_array(),
            radius: self.radius,
            height: self.height,
        }
    }
}

/// Collectible dual-mana crystal that respawns after a short cooldown.
#[derive(Component, Debug, Clone)]
pub struct ManaPickup {
    /// Mana pool replenished on pickup.
    pub kind: ManaPoolKind,
    /// Amount of mana restored.
    pub amount: i32,
    /// Resting world position for gentle hover animation.
    pub base_position: Vec3,
    /// Remaining respawn timer while collected (`<= 0.0` means available).
    pub respawn_timer: f32,
}

impl ManaPickup {
    /// Creates a new mana pickup centered at `base_position`.
    #[must_use]
    pub fn new(kind: ManaPoolKind, amount: i32, base_position: Vec3) -> Self {
        Self {
            kind,
            amount,
            base_position,
            respawn_timer: 0.0,
        }
    }
}

/// Wing seal reward pedestal unlocked once every enemy in the current wing has fallen.
#[derive(Component, Debug, Clone)]
pub struct WingSealPickup {
    /// Which campaign wing seal this pickup grants.
    pub seal: WingSealId,
    /// Resting world position for hover animation.
    pub base_position: Vec3,
    /// True once all enemies in the wing have been cleared and the seal materialized.
    pub unlocked: bool,
}

/// Active flying projectile simulated with swept segment collision.
#[derive(Component, Debug, Clone)]
pub struct Projectile {
    /// Source weapon determining visuals and spark tint.
    pub weapon: WeaponId,
    /// Velocity vector in m/s.
    pub velocity: Vec3,
    /// Collision radius in meters.
    pub radius: f32,
    /// Direct hit damage.
    pub damage: i32,
    /// Area blast radius on impact (`0.0` for direct hits only).
    pub splash_radius: f32,
    /// Remaining lifetime before despawn in seconds.
    pub remaining_secs: f32,
}

/// Short-lived hitscan lightning beam visual.
#[derive(Component, Debug, Clone, Copy)]
pub struct TransientBeam {
    /// Remaining visibility time in seconds.
    pub remaining_secs: f32,
    /// Initial total duration in seconds.
    pub total_secs: f32,
}

/// Short-lived glowing impact spark particle.
#[derive(Component, Debug, Clone, Copy)]
pub struct SparkParticle {
    /// Particle velocity in m/s.
    pub velocity: Vec3,
    /// Remaining lifetime in seconds.
    pub remaining_secs: f32,
    /// Initial total duration in seconds.
    pub total_secs: f32,
}

/// Expanding frosty ring spawned by *Frost-Urne*.
#[derive(Component, Debug, Clone, Copy)]
pub struct FrostNovaEffect {
    /// Remaining expansion lifetime in seconds.
    pub remaining_secs: f32,
    /// Total expansion duration in seconds.
    pub total_secs: f32,
    /// Target horizontal radius in meters.
    pub max_radius: f32,
}

/// Marker for the camera-attached transient muzzle/cast flash light.
#[derive(Component, Debug)]
pub struct MuzzleFlashLight;

fn weapon_switch_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    mut player_combat: ResMut<PlayerCombat>,
) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        player_combat.0.select_slot(0);
    } else if keyboard.just_pressed(KeyCode::Digit2) {
        player_combat.0.select_slot(1);
    } else if keyboard.just_pressed(KeyCode::Digit3) {
        player_combat.0.select_slot(2);
    } else if keyboard.just_pressed(KeyCode::KeyQ) {
        player_combat.0.cycle_weapon(1);
    } else if scroll.delta.y.abs() > 0.1 {
        let dir = if scroll.delta.y > 0.0 { -1 } else { 1 };
        player_combat.0.cycle_weapon(dir);
    }
}

#[allow(clippy::too_many_arguments)]
fn overdrive_and_artifact_input(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    registry: Res<VisualRegistry>,
    run_state: Res<RunStateRes>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    player_query: Query<&Transform, With<PlayerMotor>>,
    mut targets: Query<(&mut CombatTarget, Option<&mut EnemyAgent>)>,
) {
    if keyboard.just_pressed(KeyCode::KeyR) {
        if player_combat.0.try_activate_overdrive() {
            feedback.add_trauma(0.22);
            feedback.trigger_hit_stop(0.055, 0.12);
            feedback.muzzle_flash_timer = 0.14;
            feedback.set_notice("FOLIANT DER ÜBERLADUNG AKTIVIERT!", 2.2);
            sfx.write(PlaySfx::new(SfxId::OverdriveActivate));
        } else if !player_combat.0.overdrive.is_active() {
            feedback.set_notice("Overdrive noch nicht voll!", 1.3);
        }
    }

    if keyboard.just_pressed(KeyCode::KeyF) {
        match player_combat.0.use_artifact(ArtifactKind::QuartzFlask) {
            Ok(ArtifactUseOutcome::Healed(gained)) => {
                feedback.set_notice(format!("Quarz-Phiole: +{gained} LP"), 1.6);
                sfx.write(PlaySfx::new(SfxId::ArtifactHeal));
            }
            Err(ArtifactRejectReason::HealthFull) => {
                feedback.set_notice("Lebenspunkte bereits voll!", 1.3);
            }
            Err(ArtifactRejectReason::Empty) => {
                feedback.set_notice("Keine Quarz-Phiole mehr!", 1.3);
            }
            Ok(_) => {}
        }
    }

    if keyboard.just_pressed(KeyCode::KeyG) {
        match player_combat.0.use_artifact(ArtifactKind::AegisSeal) {
            Ok(ArtifactUseOutcome::ShieldGranted(shield)) => {
                feedback.set_notice(format!("Aegis-Siegel aktiv (+{shield} Schild)"), 1.8);
                sfx.write(PlaySfx::new(SfxId::ArtifactShield));
            }
            Err(ArtifactRejectReason::Empty) => {
                feedback.set_notice("Kein Aegis-Siegel mehr!", 1.3);
            }
            _ => {}
        }
    }

    if keyboard.just_pressed(KeyCode::KeyC) {
        match player_combat.0.use_artifact(ArtifactKind::FrostUrn) {
            Ok(ArtifactUseOutcome::FrostNova {
                radius,
                damage,
                chill_secs,
            }) => {
                let Ok(player_tf) = player_query.single() else {
                    return;
                };
                let origin = player_tf.translation;
                let ring = registry.spawn_frost_nova_ring(&mut commands, origin);
                commands.entity(ring).insert(FrostNovaEffect {
                    remaining_secs: 0.45,
                    total_secs: 0.45,
                    max_radius: radius,
                });

                let overdrive_scale = if run_state.0.active {
                    run_state.0.current_mutator().overdrive_charge_scale()
                } else {
                    1.0
                };
                let mut total_dealt = 0;
                let mut any_killed = false;
                for (mut target, maybe_enemy) in &mut targets {
                    if !target.is_active() {
                        continue;
                    }
                    let center = target.base_position + Vec3::Y * (target.height * 0.5);
                    if center.distance(origin + Vec3::Y * 0.9) <= radius {
                        let outcome = target.health.apply_damage(damage);
                        target.hit_flash_timer = 0.24;
                        total_dealt += outcome.dealt;
                        player_combat
                            .0
                            .register_combat_hit_with_scale(outcome.killed, overdrive_scale);
                        if outcome.killed {
                            any_killed = true;
                            if target.respawns {
                                target.respawn_timer = TARGET_RESPAWN_SECS;
                            }
                            spawn_impact_sparks(
                                &mut commands,
                                &registry,
                                center,
                                WeaponId::FrostShardStaff,
                                10,
                            );
                        } else if let Some(mut enemy) = maybe_enemy {
                            enemy.brain.apply_chill(chill_secs);
                        }
                    }
                }
                if total_dealt > 0 {
                    feedback.register_hit(total_dealt, any_killed);
                    sfx.write(PlaySfx::new(if any_killed {
                        SfxId::EnemyDefeated
                    } else {
                        SfxId::HitConfirm
                    }));
                }
                feedback.add_trauma(0.22);
                feedback.set_notice("Frost-Urne gezündet!", 1.6);
                sfx.write(PlaySfx::new(SfxId::ArtifactFrostNova));
            }
            Err(ArtifactRejectReason::Empty) => {
                feedback.set_notice("Keine Frost-Urne mehr!", 1.3);
            }
            _ => {}
        }
    }
}

type CombatTargetQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut CombatTarget,
        Option<&'static mut EnemyAgent>,
    ),
    Without<Projectile>,
>;

#[allow(clippy::too_many_arguments)]
fn weapon_fire_input(
    mut commands: Commands,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    registry: Res<VisualRegistry>,
    run_state: Res<RunStateRes>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    mut targets: CombatTargetQuery<'_, '_>,
) {
    if !mouse_buttons.pressed(MouseButton::Left) {
        return;
    }
    let Some(room) = active_room else {
        return;
    };
    let Ok(cam_gt) = camera_query.single() else {
        return;
    };

    let spec = match player_combat.0.try_fire() {
        Ok(spec) => spec,
        Err(FireRejectReason::Cooldown) => return,
        Err(FireRejectReason::InsufficientMana(pool)) => {
            if mouse_buttons.just_pressed(MouseButton::Left) {
                feedback.set_notice(format!("Nicht genug {}!", pool.display_name_de()), 1.4);
            }
            return;
        }
    };

    let overdriven = player_combat.0.overdrive.is_active();
    let overdrive_scale = if run_state.0.active {
        run_state.0.current_mutator().overdrive_charge_scale()
    } else {
        1.0
    };
    let chain_mod_pct = player_combat.0.modifiers.chain_lightning_pct();
    feedback.add_trauma(spec.recoil_trauma);
    feedback.muzzle_flash_timer = if overdriven { 0.13 } else { 0.09 };
    let fire_sfx = match spec.mana_cost {
        None => SfxId::MeleeSwing,
        Some((ManaPoolKind::Blue, _)) => SfxId::SpellCastBlue,
        Some((ManaPoolKind::Green, _)) => SfxId::SpellCastGreen,
    };
    sfx.write(PlaySfx::new(fire_sfx));

    let origin = cam_gt.translation();
    let forward = cam_gt.forward().as_vec3().normalize_or_zero();
    let right = cam_gt.right().as_vec3().normalize_or_zero();

    match spec.delivery {
        DeliveryKind::Melee { range, hit_radius } => {
            let wall_dist = room
                .collision
                .raycast(origin.to_array(), forward.to_array(), range);
            let max_reach = wall_dist.unwrap_or(range);

            let mut closest: Option<(Entity, f32)> = None;
            for (entity, target, _) in &targets {
                if !target.is_active() {
                    continue;
                }
                let mut cyl = target.cylinder();
                cyl.radius += hit_radius;
                if let Some(dist) =
                    ray_intersect_cylinder(origin.to_array(), forward.to_array(), max_reach, cyl)
                {
                    if closest.is_none_or(|(_, best)| dist < best) {
                        closest = Some((entity, dist));
                    }
                }
            }

            if let Some((hit_entity, dist)) = closest {
                let impact = origin + forward * dist;
                let mut hit_landed = false;
                if let Ok((_, mut target, maybe_enemy)) = targets.get_mut(hit_entity) {
                    apply_hit_to_target(
                        &mut target,
                        maybe_enemy,
                        spec.damage,
                        overdrive_scale,
                        &mut player_combat.0,
                        &mut feedback,
                        &mut sfx,
                        &mut commands,
                        &registry,
                        impact,
                        spec.id,
                    );
                    hit_landed = true;
                }
                if hit_landed && chain_mod_pct > 0.0 {
                    trigger_chain_lightning(
                        hit_entity,
                        impact,
                        spec.damage,
                        chain_mod_pct,
                        overdrive_scale,
                        spec.id,
                        &mut player_combat.0,
                        &mut feedback,
                        &mut sfx,
                        &mut commands,
                        &registry,
                        &mut targets,
                    );
                }
            } else if let Some(w_dist) = wall_dist {
                spawn_impact_sparks(
                    &mut commands,
                    &registry,
                    origin + forward * w_dist,
                    spec.id,
                    4,
                );
            }
        }
        DeliveryKind::Hitscan { range } => {
            let wall_dist = room
                .collision
                .raycast(origin.to_array(), forward.to_array(), range);
            let max_reach = wall_dist.unwrap_or(range);

            let mut closest: Option<(Entity, f32)> = None;
            for (entity, target, _) in &targets {
                if !target.is_active() {
                    continue;
                }
                if let Some(dist) = ray_intersect_cylinder(
                    origin.to_array(),
                    forward.to_array(),
                    max_reach,
                    target.cylinder(),
                ) {
                    if closest.is_none_or(|(_, best)| dist < best) {
                        closest = Some((entity, dist));
                    }
                }
            }

            let beam_start = origin + right * 0.22 + Vec3::new(0.0, -0.18, 0.0) + forward * 0.45;
            let beam_end = if let Some((_, dist)) = closest {
                origin + forward * dist
            } else {
                origin + forward * max_reach
            };

            let beam = registry.spawn_lightning_beam(&mut commands, beam_start, beam_end);
            commands.entity(beam).insert(TransientBeam {
                remaining_secs: 0.14,
                total_secs: 0.14,
            });

            if let Some((hit_entity, _)) = closest {
                let mut hit_landed = false;
                if let Ok((_, mut target, maybe_enemy)) = targets.get_mut(hit_entity) {
                    apply_hit_to_target(
                        &mut target,
                        maybe_enemy,
                        spec.damage,
                        overdrive_scale,
                        &mut player_combat.0,
                        &mut feedback,
                        &mut sfx,
                        &mut commands,
                        &registry,
                        beam_end,
                        spec.id,
                    );
                    hit_landed = true;
                }

                // Overdriven Storm Grimoire or Storm Conduit relic chains lightning to the nearest secondary target.
                let effective_chain_pct = if overdriven {
                    chain_mod_pct.max(0.60)
                } else {
                    chain_mod_pct
                };
                if hit_landed && effective_chain_pct > 0.0 {
                    trigger_chain_lightning(
                        hit_entity,
                        beam_end,
                        spec.damage,
                        effective_chain_pct,
                        overdrive_scale,
                        spec.id,
                        &mut player_combat.0,
                        &mut feedback,
                        &mut sfx,
                        &mut commands,
                        &registry,
                        &mut targets,
                    );
                }
            } else if wall_dist.is_some() {
                spawn_impact_sparks(&mut commands, &registry, beam_end, spec.id, 6);
            }
        }
        DeliveryKind::Projectile {
            speed,
            radius,
            count,
            spread_deg,
            splash_radius,
            max_lifetime,
        } => {
            let wall_aim = room
                .collision
                .raycast(origin.to_array(), forward.to_array(), 60.0)
                .unwrap_or(45.0);
            let mut aim_dist = wall_aim;
            for (_, target, _) in &targets {
                if !target.is_active() {
                    continue;
                }
                if let Some(dist) = ray_intersect_cylinder(
                    origin.to_array(),
                    forward.to_array(),
                    aim_dist,
                    target.cylinder(),
                ) {
                    aim_dist = aim_dist.min(dist);
                }
            }

            let muzzle_clearance = room
                .collision
                .raycast(origin.to_array(), forward.to_array(), 0.7)
                .map_or(0.55, |d| (d * 0.5).max(0.12));
            let muzzle =
                origin + right * 0.18 + Vec3::new(0.0, -0.15, 0.0) + forward * muzzle_clearance;
            let aim_point = origin + forward * aim_dist.max(2.0);
            let aim_dir = (aim_point - muzzle).normalize_or_zero();
            let dirs = spread_directions(aim_dir.to_array(), right.to_array(), count, spread_deg);

            for dir in dirs {
                let entity =
                    registry.spawn_projectile_visual(&mut commands, spec.id, muzzle, *visual_mode);
                commands.entity(entity).insert(Projectile {
                    weapon: spec.id,
                    velocity: Vec3::from_array(dir) * speed,
                    radius,
                    damage: spec.damage,
                    splash_radius,
                    remaining_secs: max_lifetime,
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    active_room: Option<Res<ActiveRoom>>,
    registry: Res<VisualRegistry>,
    run_state: Res<RunStateRes>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    mut projectiles: Query<(Entity, &mut Transform, &mut Projectile)>,
    mut targets: CombatTargetQuery<'_, '_>,
) {
    let Some(room) = active_room else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let overdrive_scale = if run_state.0.active {
        run_state.0.current_mutator().overdrive_charge_scale()
    } else {
        1.0
    };
    let frost_proc_secs = player_combat.0.modifiers.frost_proc_secs();
    let chain_mod_pct = player_combat.0.modifiers.chain_lightning_pct();

    for (proj_entity, mut tf, mut proj) in &mut projectiles {
        proj.remaining_secs -= dt;
        if proj.remaining_secs <= 0.0 {
            commands.entity(proj_entity).despawn();
            continue;
        }

        let start = tf.translation;
        let end = start + proj.velocity * dt;
        let delta = end - start;
        let step_len = delta.length();
        let dir = if step_len > 1e-6 {
            delta / step_len
        } else {
            proj.velocity.normalize_or_zero()
        };

        let wall_hit =
            room.collision
                .raycast(start.to_array(), delta.to_array(), step_len + proj.radius);
        let max_t = wall_hit.unwrap_or(step_len);

        let mut target_hit: Option<(Entity, f32)> = None;
        for (target_entity, target, _) in &targets {
            if !target.is_active() {
                continue;
            }
            if let Some(hit_t) = segment_hits_cylinder(
                start.to_array(),
                end.to_array(),
                proj.radius,
                target.cylinder(),
            ) {
                if hit_t <= max_t && target_hit.is_none_or(|(_, best)| hit_t < best) {
                    target_hit = Some((target_entity, hit_t));
                }
            }
        }

        if target_hit.is_some() || wall_hit.is_some() {
            let impact_t = match (target_hit, wall_hit) {
                (Some((_, t)), _) => t,
                (None, Some(w)) => w.min(step_len),
                (None, None) => step_len,
            };
            let impact_pos = start + dir * impact_t;

            if proj.splash_radius > 0.0 {
                let mut total_dealt = 0;
                let mut any_killed = false;
                let direct_entity = target_hit.map(|(e, _)| e);

                for (entity, mut target, maybe_enemy) in &mut targets {
                    if !target.is_active() {
                        continue;
                    }
                    let center = target.base_position + Vec3::Y * (target.height * 0.5);
                    let dist = center.distance(impact_pos);
                    if Some(entity) == direct_entity || dist <= proj.splash_radius {
                        let ratio = if Some(entity) == direct_entity {
                            1.0
                        } else {
                            (1.0 - (dist / proj.splash_radius)).clamp(0.45, 1.0)
                        };
                        let dmg = ((proj.damage as f32) * ratio).round() as i32;
                        let outcome = target.health.apply_damage(dmg);
                        target.hit_flash_timer = 0.24;
                        total_dealt += outcome.dealt;
                        player_combat
                            .0
                            .register_combat_hit_with_scale(outcome.killed, overdrive_scale);
                        if outcome.killed {
                            any_killed = true;
                            if target.respawns {
                                target.respawn_timer = TARGET_RESPAWN_SECS;
                            }
                            feedback.set_notice(format!("{} bezwungen!", target.label_de), 1.8);
                            spawn_impact_sparks(&mut commands, &registry, center, proj.weapon, 10);
                        } else if frost_proc_secs > 0.0 {
                            if let Some(mut enemy) = maybe_enemy {
                                enemy.brain.apply_chill(frost_proc_secs);
                            }
                        }
                    }
                }
                if total_dealt > 0 {
                    feedback.register_hit(total_dealt, any_killed);
                    feedback.add_trauma(0.18);
                    sfx.write(PlaySfx::new(if any_killed {
                        SfxId::EnemyDefeated
                    } else {
                        SfxId::HitConfirm
                    }));
                }
                spawn_impact_sparks(&mut commands, &registry, impact_pos, proj.weapon, 12);
            } else if let Some((hit_entity, _)) = target_hit {
                let mut hit_landed = false;
                if let Ok((_, mut target, maybe_enemy)) = targets.get_mut(hit_entity) {
                    apply_hit_to_target(
                        &mut target,
                        maybe_enemy,
                        proj.damage,
                        overdrive_scale,
                        &mut player_combat.0,
                        &mut feedback,
                        &mut sfx,
                        &mut commands,
                        &registry,
                        impact_pos,
                        proj.weapon,
                    );
                    hit_landed = true;
                }
                if hit_landed && chain_mod_pct > 0.0 {
                    trigger_chain_lightning(
                        hit_entity,
                        impact_pos,
                        proj.damage,
                        chain_mod_pct,
                        overdrive_scale,
                        proj.weapon,
                        &mut player_combat.0,
                        &mut feedback,
                        &mut sfx,
                        &mut commands,
                        &registry,
                        &mut targets,
                    );
                }
            } else {
                spawn_impact_sparks(&mut commands, &registry, impact_pos, proj.weapon, 6);
            }

            commands.entity(proj_entity).despawn();
        } else {
            tf.translation = end;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_hit_to_target(
    target: &mut CombatTarget,
    maybe_enemy: Option<Mut<EnemyAgent>>,
    damage: i32,
    overdrive_scale: f32,
    player_combat: &mut PlayerCombatState,
    feedback: &mut CombatFeedbackState,
    sfx: &mut MessageWriter<PlaySfx>,
    commands: &mut Commands,
    registry: &VisualRegistry,
    impact_pos: Vec3,
    weapon: WeaponId,
) {
    let outcome = target.health.apply_damage(damage);
    target.hit_flash_timer = 0.20;
    player_combat.register_combat_hit_with_scale(outcome.killed, overdrive_scale);
    if !outcome.killed {
        let frost_secs = player_combat.modifiers.frost_proc_secs();
        if frost_secs > 0.0 {
            if let Some(mut enemy) = maybe_enemy {
                enemy.brain.apply_chill(frost_secs);
            }
        }
    }
    feedback.register_hit(outcome.dealt, outcome.killed);
    spawn_impact_sparks(
        commands,
        registry,
        impact_pos,
        weapon,
        if outcome.killed { 14 } else { 8 },
    );

    if outcome.killed {
        if target.respawns {
            target.respawn_timer = TARGET_RESPAWN_SECS;
        } else if weapon.is_melee() {
            feedback.trigger_hit_stop(0.042, 0.08);
            feedback.add_trauma(0.14);
        }
        feedback.set_notice(format!("{} bezwungen!", target.label_de), 1.8);
        sfx.write(PlaySfx::new(SfxId::EnemyDefeated));
    } else if outcome.dealt > 0 {
        sfx.write(PlaySfx::new(SfxId::HitConfirm));
    }
}

#[allow(clippy::too_many_arguments)]
fn trigger_chain_lightning(
    origin_entity: Entity,
    origin_pos: Vec3,
    base_damage: i32,
    chain_pct: f32,
    overdrive_scale: f32,
    weapon: WeaponId,
    player_combat: &mut PlayerCombatState,
    feedback: &mut CombatFeedbackState,
    sfx: &mut MessageWriter<PlaySfx>,
    commands: &mut Commands,
    registry: &VisualRegistry,
    targets: &mut CombatTargetQuery<'_, '_>,
) {
    let mut chain_candidate: Option<(Entity, f32, Vec3)> = None;
    for (other_entity, other, _) in targets.iter() {
        if other_entity == origin_entity || !other.is_active() {
            continue;
        }
        let chest = other.base_position + Vec3::Y * (other.height * 0.55);
        let dist = chest.distance(origin_pos);
        if dist <= 5.5 && chain_candidate.is_none_or(|(_, best, _)| dist < best) {
            chain_candidate = Some((other_entity, dist, chest));
        }
    }

    if let Some((chain_entity, _, chain_pos)) = chain_candidate {
        let arc = registry.spawn_lightning_beam(commands, origin_pos, chain_pos);
        commands.entity(arc).insert(TransientBeam {
            remaining_secs: 0.16,
            total_secs: 0.16,
        });
        if let Ok((_, mut chain_target, maybe_enemy)) = targets.get_mut(chain_entity) {
            let chain_dmg = ((base_damage as f32) * chain_pct).round().max(1.0) as i32;
            apply_hit_to_target(
                &mut chain_target,
                maybe_enemy,
                chain_dmg,
                overdrive_scale,
                player_combat,
                feedback,
                sfx,
                commands,
                registry,
                chain_pos,
                weapon,
            );
        }
    }
}

fn spawn_impact_sparks(
    commands: &mut Commands,
    registry: &VisualRegistry,
    position: Vec3,
    weapon: WeaponId,
    count: usize,
) {
    for i in 0..count {
        let angle = (i as f32 / count.max(1) as f32) * TAU;
        let lift = 1.8 + ((i % 3) as f32) * 1.1;
        let radial = 2.6 + ((i % 2) as f32) * 1.4;
        let velocity = Vec3::new(angle.cos() * radial, lift, angle.sin() * radial);
        let spark = registry.spawn_spark_cube(commands, position, weapon);
        commands.entity(spark).insert(SparkParticle {
            velocity,
            remaining_secs: 0.30,
            total_secs: 0.30,
        });
    }
}

/// Query item for `update_combat_targets` (enemies carry an `EnemyAgent`).
type TargetLifecycleItem = (
    Entity,
    &'static mut CombatTarget,
    &'static mut Transform,
    &'static mut Visibility,
    Option<&'static EnemyAgent>,
);

#[allow(clippy::too_many_arguments)]
fn update_combat_targets(
    mut commands: Commands,
    time: Res<Time>,
    mut progress: ResMut<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    mut boss_hud: ResMut<BossHudState>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut next_state: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<PlaySfx>,
    mut targets: Query<TargetLifecycleItem, Without<ManaPickup>>,
) {
    let dt = time.delta_secs();
    for (entity, mut target, mut tf, mut vis, enemy) in &mut targets {
        if target.health.is_dead() {
            if !target.respawns {
                if target.is_boss {
                    if !run_state.0.active {
                        progress.0.mark_boss_defeated();
                    }
                    boss_hud.active = false;
                    feedback.trigger_hit_stop(0.075, 0.06);
                    feedback.add_trauma(0.35);
                    sfx.write(PlaySfx::new(SfxId::VictoryFanfare));
                    next_state.set(AppState::Victory);
                }
                if let Some(enemy) = enemy {
                    // Enemies collapse visibly (see `enemy_fx`) instead of vanishing.
                    let kind = enemy.brain.kind;
                    sfx.write(PlaySfx::at(
                        SfxId::creature(kind, EnemyCue::Death),
                        tf.translation + Vec3::Y * 1.2,
                    ));
                    tf.scale = Vec3::splat(target.base_scale);
                    let fall_sign = if entity.to_bits() % 2 == 0 { 1.0 } else { -1.0 };
                    commands
                        .entity(entity)
                        .remove::<(CombatTarget, EnemyAgent)>()
                        .insert(DyingEnemy::new(kind, fall_sign, tf.translation.y));
                } else {
                    commands.entity(entity).despawn();
                }
                continue;
            }
            *vis = Visibility::Hidden;
            target.respawn_timer = (target.respawn_timer - dt).max(0.0);
            if target.respawn_timer == 0.0 {
                target.health.reset();
                target.hit_flash_timer = 0.0;
                tf.translation = target.base_position;
                tf.scale = Vec3::splat(target.base_scale);
                *vis = Visibility::Visible;
            }
            continue;
        }

        *vis = Visibility::Visible;
        if target.hit_flash_timer > 0.0 {
            target.hit_flash_timer = (target.hit_flash_timer - dt).max(0.0);
            let t = (target.hit_flash_timer / 0.20).clamp(0.0, 1.0);
            let squash = 1.0 - 0.16 * t;
            let stretch = 1.0 + 0.14 * t;
            tf.scale = Vec3::new(
                target.base_scale * stretch,
                target.base_scale * squash,
                target.base_scale * stretch,
            );
        } else {
            tf.scale = Vec3::splat(target.base_scale);
        }
    }
}

fn update_mana_pickups(
    time: Res<Time>,
    (run_state, active_room): (Res<RunStateRes>, Option<Res<ActiveRoom>>),
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<ManaPickup>)>,
    mut pickups: Query<(&mut ManaPickup, &mut Transform, &mut Visibility), Without<CombatTarget>>,
) {
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();
    let player_pos = player_query.single().ok().map(|tf| tf.translation);
    let in_sanctuary = active_room
        .as_deref()
        .is_some_and(|room| room.definition.id == SANCTUARY_ROOM_ID);
    let mana_mult = if run_state.0.active {
        run_state.0.current_mutator().mana_pickup_multiplier()
    } else {
        1
    };

    for (mut pickup, mut tf, mut vis) in &mut pickups {
        if pickup.respawn_timer > 0.0 {
            pickup.respawn_timer = (pickup.respawn_timer - dt).max(0.0);
            *vis = Visibility::Hidden;
            continue;
        }

        *vis = Visibility::Visible;
        let hover = (elapsed * 2.6 + pickup.base_position.x).sin() * 0.10;
        tf.translation = pickup.base_position + Vec3::new(0.0, hover.max(0.0), 0.0);

        if let Some(p_pos) = player_pos {
            let horiz_dist = Vec2::new(
                p_pos.x - pickup.base_position.x,
                p_pos.z - pickup.base_position.z,
            )
            .length();
            let vert_dist = (p_pos.y - pickup.base_position.y).abs();
            if horiz_dist <= MANA_PICKUP_RADIUS && vert_dist <= 2.0 {
                let gained = if in_sanctuary {
                    player_combat.0.refill_mana(pickup.kind)
                } else {
                    player_combat
                        .0
                        .add_mana(pickup.kind, pickup.amount * mana_mult)
                };
                if gained > 0 {
                    pickup.respawn_timer = if in_sanctuary {
                        SANCTUARY_MANA_RESPAWN_SECS
                    } else {
                        MANA_RESPAWN_SECS
                    };
                    *vis = Visibility::Hidden;
                    let notice = if in_sanctuary {
                        format!(
                            "{} vollständig aufgefüllt (+{})",
                            pickup.kind.display_name_de(),
                            gained
                        )
                    } else {
                        format!("+{} {}", gained, pickup.kind.display_name_de())
                    };
                    feedback.set_notice(notice, 1.5);
                    sfx.write(PlaySfx::new(SfxId::ManaPickup));
                }
            }
        }
    }
}

type AliveEnemyQuery<'w, 's> = Query<
    'w,
    's,
    &'static CombatTarget,
    (
        With<EnemyAgent>,
        Without<WingSealPickup>,
        Without<PlayerMotor>,
    ),
>;

#[allow(clippy::too_many_arguments)]
fn update_wing_seal_pickups(
    mut commands: Commands,
    time: Res<Time>,
    mut player_combat: ResMut<PlayerCombat>,
    mut progress: ResMut<CampaignProgressRes>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<WingSealPickup>)>,
    enemies_query: AliveEnemyQuery<'_, '_>,
    mut seals: Query<(
        Entity,
        &mut WingSealPickup,
        &mut Transform,
        &mut Visibility,
        &mut PointLight,
    )>,
) {
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();
    let player_pos = player_query.single().ok().map(|tf| tf.translation);
    let alive_enemies = enemies_query.iter().filter(|t| t.is_active()).count();

    for (entity, mut seal, mut tf, mut vis, mut light) in &mut seals {
        if !seal.unlocked {
            if alive_enemies == 0 {
                seal.unlocked = true;
                *vis = Visibility::Visible;
                light.intensity = 120_000.0;
                feedback.set_notice(
                    format!("{} ist erschienen!", seal.seal.display_name_de()),
                    3.2,
                );
                sfx.write(PlaySfx::new(SfxId::WingSealUnlock));
            } else {
                *vis = Visibility::Hidden;
                light.intensity = 0.0;
                continue;
            }
        }

        let hover = (elapsed * 2.4).sin() * 0.14 + 0.14;
        tf.translation = seal.base_position + Vec3::new(0.0, hover, 0.0);
        tf.rotate_y(dt * 1.4);
        light.intensity = 115_000.0 + (elapsed * 3.6).sin() * 25_000.0;

        if let Some(p_pos) = player_pos {
            let horiz_dist = Vec2::new(
                p_pos.x - seal.base_position.x,
                p_pos.z - seal.base_position.z,
            )
            .length();
            let vert_dist = (p_pos.y - seal.base_position.y).abs();
            if horiz_dist <= SEAL_PICKUP_RADIUS && vert_dist <= 2.2 {
                progress.0.collect_seal(seal.seal);
                player_combat.0.heal(30);
                player_combat.0.add_mana(ManaPoolKind::Blue, 30);
                player_combat.0.add_mana(ManaPoolKind::Green, 30);
                feedback.set_notice(
                    format!(
                        "{} geborgen! ({}/{} Siegel)",
                        seal.seal.display_name_de(),
                        progress.0.seal_count(),
                        CampaignProgress::TOTAL_SEALS
                    ),
                    3.6,
                );
                sfx.write(PlaySfx::new(SfxId::WingSealPickup));
                commands.entity(entity).despawn();
            }
        }
    }
}

fn update_roguelite_chamber_clear(
    time: Res<Time>,
    mut run_state: ResMut<RunStateRes>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut next_state: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<PlaySfx>,
    enemies_query: AliveEnemyQuery<'_, '_>,
) {
    if !run_state.0.active {
        return;
    }
    run_state.0.elapsed_secs += time.delta_secs();
    if run_state.0.is_final_stage() {
        return;
    }

    if !run_state.0.stage_cleared {
        let alive_enemies = enemies_query.iter().filter(|t| t.is_active()).count();
        if alive_enemies == 0 {
            run_state.0.stage_cleared = true;
            run_state.0.awaiting_reward_delay = 1.1;
            feedback.set_notice("Kammer geräumt! Runen-Auswahl öffnet sich...", 2.4);
            sfx.write(PlaySfx::new(SfxId::WingSealUnlock));
        }
    } else {
        run_state.0.awaiting_reward_delay =
            (run_state.0.awaiting_reward_delay - time.delta_secs()).max(0.0);
        if run_state.0.awaiting_reward_delay == 0.0 {
            run_state.0.roll_reward_choices();
            next_state.set(AppState::RunReward);
        }
    }
}

fn sync_overdrive_atmosphere(
    active_room: Option<Res<ActiveRoom>>,
    player_combat: Res<PlayerCombat>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    let Some(room) = active_room else {
        return;
    };
    let base = &room.definition;
    let (target_color, target_brightness) = if player_combat.0.overdrive.is_active() {
        (
            Color::srgb(0.55, 0.28, 0.62),
            (base.ambient_brightness * 1.45).max(200.0),
        )
    } else {
        (
            Color::srgb(
                base.ambient_color[0],
                base.ambient_color[1],
                base.ambient_color[2],
            ),
            base.ambient_brightness,
        )
    };

    if ambient.color != target_color || (ambient.brightness - target_brightness).abs() > 0.1 {
        ambient.color = target_color;
        ambient.brightness = target_brightness;
    }
}

type TransientTransformSet<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, (Entity, &'static mut TransientBeam, &'static mut Transform)>,
        Query<'static, 'static, (Entity, &'static mut SparkParticle, &'static mut Transform)>,
        Query<'static, 'static, (Entity, &'static mut FrostNovaEffect, &'static mut Transform)>,
    ),
>;

fn tick_hit_stop(
    real_time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    settings: Res<UserSettingsRes>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut feedback: ResMut<CombatFeedbackState>,
) {
    if *state.get() != AppState::Playing || feedback.hit_stop_remaining <= 0.0 {
        feedback.hit_stop_remaining = 0.0;
        if (virtual_time.relative_speed() - 1.0).abs() > 1e-4 {
            virtual_time.set_relative_speed(1.0);
        }
        return;
    }

    feedback.hit_stop_remaining = (feedback.hit_stop_remaining - real_time.delta_secs()).max(0.0);
    if feedback.hit_stop_remaining <= 0.0 {
        virtual_time.set_relative_speed(1.0);
    } else {
        let target_scale = if settings.0.reduced_screen_shake {
            0.45
        } else {
            feedback.hit_stop_scale
        };
        virtual_time.set_relative_speed(target_scale);
    }
}

fn update_transient_fx(
    mut commands: Commands,
    time: Res<Time>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut fx_transforms: TransientTransformSet<'_, '_>,
    mut muzzle_lights: Query<&mut PointLight, With<MuzzleFlashLight>>,
) {
    let dt = time.delta_secs();
    if player_combat.0.has_active_timers() {
        player_combat.0.tick(dt);
    }

    feedback.camera_trauma = (feedback.camera_trauma - dt * 1.45).max(0.0);
    if feedback.camera_trauma > 0.0 {
        feedback.shake_time += dt * 34.0;
    }
    feedback.hitmarker_timer = (feedback.hitmarker_timer - dt).max(0.0);
    feedback.muzzle_flash_timer = (feedback.muzzle_flash_timer - dt).max(0.0);
    feedback.damage_flash_timer = (feedback.damage_flash_timer - dt).max(0.0);
    for timer in &mut feedback.damage_dir_timers {
        *timer = (*timer - dt).max(0.0);
    }

    if feedback.combat_notice_timer > 0.0 {
        feedback.combat_notice_timer = (feedback.combat_notice_timer - dt).max(0.0);
        if feedback.combat_notice_timer == 0.0 {
            feedback.combat_notice = None;
        }
    }

    let flash_ratio = (feedback.muzzle_flash_timer / 0.09).clamp(0.0, 1.0);
    let flash_color = if player_combat.0.overdrive.is_active() {
        Color::srgb(1.0, 0.45, 0.95)
    } else {
        Color::srgb(0.95, 0.80, 0.45)
    };
    for mut light in &mut muzzle_lights {
        light.color = flash_color;
        light.intensity = 90_000.0 * flash_ratio;
    }

    for (entity, mut beam, mut tf) in &mut fx_transforms.p0() {
        beam.remaining_secs -= dt;
        if beam.remaining_secs <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let ratio = (beam.remaining_secs / beam.total_secs).clamp(0.0, 1.0);
        tf.scale.x = ratio;
        tf.scale.y = ratio;
    }

    for (entity, mut spark, mut tf) in &mut fx_transforms.p1() {
        spark.remaining_secs -= dt;
        if spark.remaining_secs <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        spark.velocity.y -= 9.8 * dt;
        tf.translation += spark.velocity * dt;
        let ratio = (spark.remaining_secs / spark.total_secs).clamp(0.0, 1.0);
        tf.scale = Vec3::splat(ratio);
    }

    for (entity, mut ring, mut tf) in &mut fx_transforms.p2() {
        ring.remaining_secs -= dt;
        if ring.remaining_secs <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let progress = (1.0 - (ring.remaining_secs / ring.total_secs)).clamp(0.0, 1.0);
        let radius = 0.5 + (ring.max_radius - 0.5) * progress;
        tf.scale = Vec3::new(radius, 1.0 - 0.6 * progress, radius);
    }
}

fn sync_weapon_viewmodels(
    mut commands: Commands,
    player_combat: Res<PlayerCombat>,
    registry: Res<VisualRegistry>,
    mut vm3d_query: Query<(Entity, &mut Viewmodel3dWeapon, Option<&Children>), With<Viewmodel3d>>,
    mut vm2d_query: Query<&mut ImageNode, With<Viewmodel2d>>,
) {
    let active_weapon = player_combat.0.active_weapon();

    for (vm_entity, mut current, children) in &mut vm3d_query {
        if current.0 != active_weapon {
            if let Some(children) = children {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
            }
            current.0 = active_weapon;
            registry.populate_viewmodel_3d_children(&mut commands, vm_entity, active_weapon);
        }
    }

    if player_combat.is_changed() {
        let hud_img = registry.weapon_hud_image(active_weapon);
        for mut image_node in &mut vm2d_query {
            if image_node.image != hud_img {
                image_node.image = hud_img.clone();
            }
        }
    }
}
