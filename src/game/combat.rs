//! Runtime combat simulation: weapon switching, firing, projectiles, targets, and mana pickups.

use std::f32::consts::TAU;

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;

use crate::domain::combat::{
    ray_intersect_cylinder, segment_hits_cylinder, spread_directions, DeliveryKind,
    FireRejectReason, HealthPool, ManaPoolKind, TargetCylinder, WeaponId,
};
use crate::game::player::{PlayerCamera, PlayerMotor};
use crate::game::state::{ActiveRoom, AppState, CombatFeedbackState, PlayerCombat, VisualMode};
use crate::game::visuals::{Viewmodel2d, Viewmodel3d, Viewmodel3dWeapon, VisualRegistry};

const TARGET_RESPAWN_SECS: f32 = 3.5;
const MANA_RESPAWN_SECS: f32 = 6.0;
const MANA_PICKUP_RADIUS: f32 = 1.45;

/// Plugin driving player weapons, projectiles, target dummies, mana pickups, and transient VFX.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                sync_weapon_viewmodels,
                weapon_switch_input.run_if(in_state(AppState::Playing)),
                weapon_fire_input.run_if(in_state(AppState::Playing)),
                step_projectiles.run_if(in_state(AppState::Playing)),
                update_combat_targets.run_if(in_state(AppState::Playing)),
                update_mana_pickups.run_if(in_state(AppState::Playing)),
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
fn weapon_fire_input(
    mut commands: Commands,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    active_room: Option<Res<ActiveRoom>>,
    visual_mode: Res<VisualMode>,
    registry: Res<VisualRegistry>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    mut targets: Query<(Entity, &mut CombatTarget)>,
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

    feedback.add_trauma(spec.recoil_trauma);
    feedback.muzzle_flash_timer = 0.09;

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
            for (entity, target) in &targets {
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
                if let Ok((_, mut target)) = targets.get_mut(hit_entity) {
                    apply_hit_to_target(
                        &mut target,
                        spec.damage,
                        &mut feedback,
                        &mut commands,
                        &registry,
                        impact,
                        spec.id,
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
            for (entity, target) in &targets {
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
                if let Ok((_, mut target)) = targets.get_mut(hit_entity) {
                    apply_hit_to_target(
                        &mut target,
                        spec.damage,
                        &mut feedback,
                        &mut commands,
                        &registry,
                        beam_end,
                        spec.id,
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
            for (_, target) in &targets {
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
    mut feedback: ResMut<CombatFeedbackState>,
    mut projectiles: Query<(Entity, &mut Transform, &mut Projectile)>,
    mut targets: Query<(Entity, &mut CombatTarget), Without<Projectile>>,
) {
    let Some(room) = active_room else {
        return;
    };
    let dt = time.delta_secs().min(0.05);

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
        for (target_entity, target) in &targets {
            if !target.is_active() {
                continue;
            }
            if let Some(hit_t) = segment_hits_cylinder(
                start.to_array(),
                end.to_array(),
                proj.radius,
                target.cylinder(),
            ) {
                if hit_t <= max_t + proj.radius && target_hit.is_none_or(|(_, best)| hit_t < best) {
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

                for (entity, mut target) in &mut targets {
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
                        if outcome.killed {
                            any_killed = true;
                            target.respawn_timer = TARGET_RESPAWN_SECS;
                            feedback.set_notice(format!("{} bezwungen!", target.label_de), 1.8);
                        }
                    }
                }
                if total_dealt > 0 {
                    feedback.register_hit(total_dealt, any_killed);
                    feedback.add_trauma(0.18);
                }
                spawn_impact_sparks(&mut commands, &registry, impact_pos, proj.weapon, 12);
            } else if let Some((hit_entity, _)) = target_hit {
                if let Ok((_, mut target)) = targets.get_mut(hit_entity) {
                    apply_hit_to_target(
                        &mut target,
                        proj.damage,
                        &mut feedback,
                        &mut commands,
                        &registry,
                        impact_pos,
                        proj.weapon,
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

fn apply_hit_to_target(
    target: &mut CombatTarget,
    damage: i32,
    feedback: &mut CombatFeedbackState,
    commands: &mut Commands,
    registry: &VisualRegistry,
    impact_pos: Vec3,
    weapon: WeaponId,
) {
    let outcome = target.health.apply_damage(damage);
    target.hit_flash_timer = 0.20;
    feedback.register_hit(outcome.dealt, outcome.killed);
    spawn_impact_sparks(commands, registry, impact_pos, weapon, 8);

    if outcome.killed {
        target.respawn_timer = TARGET_RESPAWN_SECS;
        feedback.set_notice(format!("{} bezwungen!", target.label_de), 1.8);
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

fn update_combat_targets(
    time: Res<Time>,
    mut targets: Query<(&mut CombatTarget, &mut Transform, &mut Visibility), Without<ManaPickup>>,
) {
    let dt = time.delta_secs();
    for (mut target, mut tf, mut vis) in &mut targets {
        if target.health.is_dead() {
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
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<ManaPickup>)>,
    mut pickups: Query<(&mut ManaPickup, &mut Transform, &mut Visibility), Without<CombatTarget>>,
) {
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();
    let player_pos = player_query.single().ok().map(|tf| tf.translation);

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
                let gained = player_combat.0.add_mana(pickup.kind, pickup.amount);
                if gained > 0 {
                    pickup.respawn_timer = MANA_RESPAWN_SECS;
                    *vis = Visibility::Hidden;
                    feedback.set_notice(
                        format!("+{} {}", gained, pickup.kind.display_name_de()),
                        1.5,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_transient_fx(
    mut commands: Commands,
    time: Res<Time>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut beams: Query<(Entity, &mut TransientBeam, &mut Transform), Without<SparkParticle>>,
    mut sparks: Query<(Entity, &mut SparkParticle, &mut Transform), Without<TransientBeam>>,
    mut muzzle_lights: Query<&mut PointLight, With<MuzzleFlashLight>>,
) {
    let dt = time.delta_secs();
    player_combat.0.tick(dt);

    feedback.camera_trauma = (feedback.camera_trauma - dt * 1.45).max(0.0);
    if feedback.camera_trauma > 0.0 {
        feedback.shake_time += dt * 34.0;
    }
    feedback.hitmarker_timer = (feedback.hitmarker_timer - dt).max(0.0);
    feedback.muzzle_flash_timer = (feedback.muzzle_flash_timer - dt).max(0.0);

    if feedback.combat_notice_timer > 0.0 {
        feedback.combat_notice_timer = (feedback.combat_notice_timer - dt).max(0.0);
        if feedback.combat_notice_timer == 0.0 {
            feedback.combat_notice = None;
        }
    }

    let flash_ratio = (feedback.muzzle_flash_timer / 0.09).clamp(0.0, 1.0);
    for mut light in &mut muzzle_lights {
        light.intensity = 90_000.0 * flash_ratio;
    }

    for (entity, mut beam, mut tf) in &mut beams {
        beam.remaining_secs -= dt;
        if beam.remaining_secs <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let ratio = (beam.remaining_secs / beam.total_secs).clamp(0.0, 1.0);
        tf.scale.x = ratio;
        tf.scale.y = ratio;
    }

    for (entity, mut spark, mut tf) in &mut sparks {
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
