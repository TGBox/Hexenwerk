//! Enemy presence: creature vocalizations, glowing eye lights, attack telegraphs,
//! procedural body animation (sway, twitches, hit jerks), and death collapse.
//!
//! Everything here is cosmetic: AI, collision, and damage stay in `enemy.rs` / `combat.rs`.
//! The systems only animate the visual children of an enemy (sprite quad and low-poly
//! subtree), never the root transform the AI owns, except while a corpse is collapsing.

use bevy::prelude::*;

use crate::domain::audio_synth::{EnemyCue, SfxId};
use crate::domain::enemy::{enemy_spec, EnemyAiState, EnemyKind};
use crate::game::audio::PlaySfx;
use crate::game::combat::CombatTarget;
use crate::game::enemy::EnemyAgent;
use crate::game::player::PlayerMotor;
use crate::game::state::AppState;
use crate::game::visuals::{enemy_sprite_size, update_billboards, DualVisual};

/// Seconds a corpse spends collapsing before it is removed.
pub const DEATH_COLLAPSE_SECS: f32 = 0.95;
/// Lurk sounds are only emitted when the player is within this horizontal distance.
const LURK_RADIUS: f32 = 15.0;
/// Minimum seconds between two alert cries from the same enemy.
const ALERT_REPEAT_SECS: f32 = 6.0;

/// Plugin adding creature audio, eye lights, telegraphs, and body animation to enemies.
pub struct EnemyFxPlugin;

impl Plugin for EnemyFxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                attach_enemy_presence,
                enemy_vocalizations,
                animate_enemy_bodies.after(update_billboards),
                animate_dying_enemies.after(update_billboards),
            )
                .chain()
                .run_if(in_state(AppState::Playing)),
        );
    }
}

/// Coarse AI phase used to detect transitions between frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AiPhase {
    Idle,
    Chase,
    Windup,
    Recover,
}

impl AiPhase {
    const fn of(state: EnemyAiState) -> Self {
        match state {
            EnemyAiState::Idle => Self::Idle,
            EnemyAiState::Chase => Self::Chase,
            EnemyAiState::Windup { .. } => Self::Windup,
            EnemyAiState::Recover { .. } => Self::Recover,
        }
    }
}

/// Per-enemy cosmetic state driving sounds and procedural animation.
#[derive(Component, Debug, Clone)]
pub struct EnemyPresence {
    kind: EnemyKind,
    rng: u32,
    phase: AiPhase,
    time: f32,
    lurk_timer: f32,
    alert_cooldown: f32,
    twitch: f32,
    twitch_vel: f32,
    twitch_timer: f32,
    last_hit_flash: f32,
    last_pos: Vec3,
    speed: f32,
    stride: f32,
    windup_progress: f32,
    eye_light: Entity,
    sprite_base_y: f32,
    sprite_base_scale: Vec2,
}

impl EnemyPresence {
    fn next_unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1_u32 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_unit()
    }
}

/// Small glowing light parented to an enemy's eyes.
#[derive(Component, Debug, Clone, Copy)]
pub struct EnemyEyeLight {
    base_intensity: f32,
}

/// A defeated enemy collapsing before it is despawned.
#[derive(Component, Debug, Clone)]
pub struct DyingEnemy {
    kind: EnemyKind,
    remaining: f32,
    fall_sign: f32,
    start_y: f32,
}

impl DyingEnemy {
    /// Starts a collapse for `kind`; `fall_sign` chooses the side it topples to.
    #[must_use]
    pub fn new(kind: EnemyKind, fall_sign: f32, start_y: f32) -> Self {
        Self {
            kind,
            remaining: DEATH_COLLAPSE_SECS,
            fall_sign: if fall_sign < 0.0 { -1.0 } else { 1.0 },
            start_y,
        }
    }
}

/// Eye glow colour, resting intensity, and height factor per archetype.
fn eye_light_profile(kind: EnemyKind) -> (Color, f32, f32) {
    match kind {
        EnemyKind::Acolyte => (Color::srgb(0.78, 0.55, 1.0), 4_500.0, 0.88),
        EnemyKind::GargoyleWisp => (Color::srgb(1.0, 0.45, 0.12), 9_000.0, 0.65),
        EnemyKind::IronGolem => (Color::srgb(1.0, 0.16, 0.08), 6_000.0, 0.80),
        EnemyKind::PlagueAlchemist => (Color::srgb(0.26, 0.96, 0.42), 5_500.0, 0.84),
        EnemyKind::ShadowAssassin => (Color::srgb(0.76, 0.32, 1.0), 6_200.0, 0.88),
        EnemyKind::RuneSummoner => (Color::srgb(0.32, 0.78, 1.0), 7_200.0, 0.88),
        EnemyKind::SanctuaryBoss => (Color::srgb(1.0, 0.22, 0.30), 14_000.0, 0.95),
        EnemyKind::ArchAlchemist => (Color::srgb(0.24, 1.0, 0.50), 14_000.0, 0.93),
        EnemyKind::AstralArchon => (Color::srgb(0.45, 0.86, 1.0), 15_000.0, 0.94),
    }
}

/// Windup flare colour (brighter, hotter than the resting eye colour).
fn eye_flare_color(kind: EnemyKind) -> Color {
    match kind {
        EnemyKind::Acolyte => Color::srgb(0.95, 0.75, 1.0),
        EnemyKind::GargoyleWisp => Color::srgb(1.0, 0.82, 0.45),
        EnemyKind::IronGolem => Color::srgb(1.0, 0.40, 0.18),
        EnemyKind::PlagueAlchemist => Color::srgb(0.58, 1.0, 0.70),
        EnemyKind::ShadowAssassin => Color::srgb(0.95, 0.55, 1.0),
        EnemyKind::RuneSummoner => Color::srgb(0.65, 0.94, 1.0),
        EnemyKind::SanctuaryBoss => Color::srgb(1.0, 0.55, 0.62),
        EnemyKind::ArchAlchemist => Color::srgb(0.65, 1.0, 0.78),
        EnemyKind::AstralArchon => Color::srgb(0.78, 0.98, 1.0),
    }
}

fn attach_enemy_presence(
    mut commands: Commands,
    new_enemies: Query<(Entity, &EnemyAgent, &Transform), Added<EnemyAgent>>,
) {
    for (entity, agent, tf) in &new_enemies {
        let kind = agent.brain.kind;
        let spec = enemy_spec(kind);
        let (color, intensity, height_factor) = eye_light_profile(kind);
        let eye_light = commands
            .spawn((
                EnemyEyeLight {
                    base_intensity: intensity,
                },
                PointLight {
                    color,
                    intensity,
                    range: 3.2,
                    radius: 0.05,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, spec.height * height_factor, 0.35),
            ))
            .id();
        commands.entity(entity).add_child(eye_light);

        let sprite_size = enemy_sprite_size(kind);
        let seed = (entity.to_bits() as u32).wrapping_mul(2_654_435_761) | 1;
        let mut presence = EnemyPresence {
            kind,
            rng: seed,
            phase: AiPhase::Idle,
            time: 0.0,
            lurk_timer: 0.0,
            alert_cooldown: 0.0,
            twitch: 0.0,
            twitch_vel: 0.0,
            twitch_timer: 0.0,
            last_hit_flash: 0.0,
            last_pos: tf.translation,
            speed: 0.0,
            stride: 0.0,
            windup_progress: 0.0,
            eye_light,
            sprite_base_y: sprite_size.y * 0.5,
            sprite_base_scale: sprite_size,
        };
        presence.time = presence.range(0.0, 20.0);
        presence.lurk_timer = presence.range(1.5, 6.0);
        presence.twitch_timer = presence.range(1.0, 4.0);
        commands.entity(entity).insert(presence);
    }
}

#[allow(clippy::type_complexity)]
fn enemy_vocalizations(
    time: Res<Time>,
    mut sfx: MessageWriter<PlaySfx>,
    player_query: Query<&Transform, (With<PlayerMotor>, Without<EnemyPresence>)>,
    mut enemies: Query<(Entity, &EnemyAgent, &Transform, &mut EnemyPresence)>,
) {
    let dt = time.delta_secs().min(0.05);
    let player_pos = player_query.single().ok().map(|tf| tf.translation);

    for (entity, agent, tf, mut presence) in &mut enemies {
        let kind = presence.kind;
        let phase = AiPhase::of(agent.brain.state);
        presence.alert_cooldown = (presence.alert_cooldown - dt).max(0.0);

        if phase != presence.phase {
            match (presence.phase, phase) {
                (AiPhase::Idle, AiPhase::Chase | AiPhase::Windup)
                    if presence.alert_cooldown <= 0.0 =>
                {
                    sfx.write(PlaySfx::attached(
                        SfxId::creature(kind, EnemyCue::Alert),
                        entity,
                    ));
                    presence.alert_cooldown = ALERT_REPEAT_SECS;
                    // Head snaps toward the player when it notices them.
                    presence.twitch_vel += 9.0
                        * if presence.next_unit() < 0.5 {
                            -1.0
                        } else {
                            1.0
                        };
                    presence.lurk_timer = presence.range(4.0, 8.0);
                }
                (_, AiPhase::Windup) => {
                    sfx.write(PlaySfx::attached(
                        SfxId::creature(kind, EnemyCue::Windup),
                        entity,
                    ));
                }
                _ => {}
            }
            presence.phase = phase;
        }

        presence.lurk_timer -= dt;
        if presence.lurk_timer <= 0.0 {
            presence.lurk_timer = match phase {
                AiPhase::Idle => presence.range(3.0, 7.5),
                _ => presence.range(4.5, 9.0),
            };
            let near = player_pos.is_some_and(|p| {
                Vec2::new(p.x - tf.translation.x, p.z - tf.translation.z).length() <= LURK_RADIUS
            });
            if near && phase != AiPhase::Windup {
                sfx.write(PlaySfx::attached(
                    SfxId::creature(kind, EnemyCue::Lurk),
                    entity,
                ));
            }
        }
    }
}

/// Body motion parameters per archetype.
struct MotionStyle {
    /// Vertical bob amplitude while moving (meters).
    bob: f32,
    /// Side-to-side roll amplitude while moving (radians).
    sway: f32,
    /// Stride frequency per meter travelled.
    stride_per_meter: f32,
    /// Hover bob amplitude for flying enemies.
    hover: f32,
    /// Average seconds between idle twitches (0 disables).
    twitch_every: f32,
    /// Twitch impulse strength.
    twitch_kick: f32,
    /// Breathing scale amplitude.
    breathe: f32,
    /// Extra size while fully wound up.
    windup_swell: f32,
}

const fn motion_style(kind: EnemyKind) -> MotionStyle {
    match kind {
        EnemyKind::Acolyte => MotionStyle {
            bob: 0.035,
            sway: 0.09,
            stride_per_meter: 1.1,
            hover: 0.0,
            twitch_every: 2.6,
            twitch_kick: 7.5,
            breathe: 0.018,
            windup_swell: 0.10,
        },
        EnemyKind::GargoyleWisp => MotionStyle {
            bob: 0.02,
            sway: 0.16,
            stride_per_meter: 0.6,
            hover: 0.13,
            twitch_every: 1.6,
            twitch_kick: 6.0,
            breathe: 0.035,
            windup_swell: 0.16,
        },
        EnemyKind::IronGolem => MotionStyle {
            bob: 0.07,
            sway: 0.05,
            stride_per_meter: 0.75,
            hover: 0.0,
            twitch_every: 5.0,
            twitch_kick: 3.5,
            breathe: 0.012,
            windup_swell: 0.08,
        },
        EnemyKind::PlagueAlchemist => MotionStyle {
            bob: 0.04,
            sway: 0.10,
            stride_per_meter: 1.0,
            hover: 0.0,
            twitch_every: 2.2,
            twitch_kick: 6.5,
            breathe: 0.022,
            windup_swell: 0.12,
        },
        EnemyKind::ShadowAssassin => MotionStyle {
            bob: 0.04,
            sway: 0.13,
            stride_per_meter: 1.4,
            hover: 0.0,
            twitch_every: 1.5,
            twitch_kick: 9.0,
            breathe: 0.02,
            windup_swell: 0.14,
        },
        EnemyKind::RuneSummoner => MotionStyle {
            bob: 0.03,
            sway: 0.08,
            stride_per_meter: 0.9,
            hover: 0.0,
            twitch_every: 2.8,
            twitch_kick: 5.5,
            breathe: 0.024,
            windup_swell: 0.14,
        },
        EnemyKind::SanctuaryBoss | EnemyKind::ArchAlchemist => MotionStyle {
            bob: 0.05,
            sway: 0.05,
            stride_per_meter: 0.55,
            hover: 0.0,
            twitch_every: 3.5,
            twitch_kick: 4.0,
            breathe: 0.025,
            windup_swell: 0.09,
        },
        EnemyKind::AstralArchon => MotionStyle {
            bob: 0.02,
            sway: 0.08,
            stride_per_meter: 0.5,
            hover: 0.16,
            twitch_every: 3.0,
            twitch_kick: 5.0,
            breathe: 0.03,
            windup_swell: 0.12,
        },
    }
}

#[allow(clippy::type_complexity)]
fn animate_enemy_bodies(
    time: Res<Time>,
    mut enemies: Query<(
        &EnemyAgent,
        &CombatTarget,
        &Transform,
        &DualVisual,
        &mut EnemyPresence,
    )>,
    mut parts: Query<&mut Transform, Without<EnemyPresence>>,
    mut lights: Query<(&EnemyEyeLight, &mut PointLight)>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }

    for (agent, target, root_tf, dual, mut presence) in &mut enemies {
        let kind = presence.kind;
        let style = motion_style(kind);
        let spec = enemy_spec(kind);
        presence.time += dt;
        let t = presence.time;

        // Movement speed from root displacement (the AI owns the root transform).
        let delta = root_tf.translation - presence.last_pos;
        presence.last_pos = root_tf.translation;
        let horiz = Vec2::new(delta.x, delta.z).length();
        let inst_speed = (horiz / dt).min(12.0);
        presence.speed += (inst_speed - presence.speed) * (dt * 8.0).min(1.0);
        presence.stride += horiz * style.stride_per_meter * std::f32::consts::TAU;
        let moving = (presence.speed / spec.move_speed.max(0.1)).clamp(0.0, 1.0);

        // Telegraph progress (0 -> 1 across the windup, eased back down afterwards).
        let target_windup = match agent.brain.state {
            EnemyAiState::Windup { remaining_secs } => {
                1.0 - (remaining_secs / spec.windup_secs.max(0.01)).clamp(0.0, 1.0)
            }
            _ => 0.0,
        };
        let ease = if target_windup > presence.windup_progress {
            30.0
        } else {
            6.0
        };
        presence.windup_progress +=
            (target_windup - presence.windup_progress) * (dt * ease).min(1.0);
        let windup = presence.windup_progress;

        // Twitches: random idle head-snaps and violent jerks when hit.
        if target.hit_flash_timer > presence.last_hit_flash + 0.05 {
            let dir = if presence.next_unit() < 0.5 {
                -1.0
            } else {
                1.0
            };
            presence.twitch_vel += dir * 14.0;
        }
        presence.last_hit_flash = target.hit_flash_timer;
        if style.twitch_every > 0.0 {
            presence.twitch_timer -= dt;
            if presence.twitch_timer <= 0.0 {
                let alerted = presence.phase != AiPhase::Idle;
                let every = if alerted {
                    style.twitch_every * 0.6
                } else {
                    style.twitch_every
                };
                presence.twitch_timer = presence.range(every * 0.4, every * 1.6);
                let dir = if presence.next_unit() < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                presence.twitch_vel += dir * style.twitch_kick * presence.range(0.6, 1.2);
            }
        }
        // Stiff, under-damped spring: snaps over and jitters back.
        let accel = -presence.twitch * 260.0 - presence.twitch_vel * 11.0;
        presence.twitch_vel += accel * dt;
        presence.twitch += presence.twitch_vel * dt;
        presence.twitch = presence.twitch.clamp(-0.6, 0.6);
        let twitch = presence.twitch;

        // Compose pose.
        let stride = presence.stride;
        let step_bob = if kind == EnemyKind::IronGolem {
            // Heavy stomp: sharp dip on each footfall.
            -(1.0 - stride.sin().abs()).powi(3) * style.bob * 1.6
        } else {
            stride.sin().abs() * style.bob
        };
        let hover = (t * 2.7).sin() * style.hover + (t * 6.3).sin() * style.hover * 0.25;
        let bob = step_bob * moving + hover;
        let sway = (stride * 0.5).sin() * style.sway * moving
            + (t * 0.9).sin() * style.sway * 0.25 * (1.0 - moving);
        let shake = if windup > 0.01 {
            ((t * 61.0).sin() * 0.5 + (t * 97.0).cos() * 0.5) * 0.045 * windup
        } else {
            0.0
        };
        let breathe = 1.0 + (t * 1.7).sin() * style.breathe;
        let swell = 1.0 + style.windup_swell * windup * windup;
        let roll = sway + twitch + shake;
        // Leans back while winding up, lunges forward as it releases.
        let pitch = -0.22 * windup
            + if presence.phase == AiPhase::Recover {
                0.12
            } else {
                0.0
            };

        if let Ok(mut sprite_tf) = parts.get_mut(dual.sprite_entity) {
            let base = presence.sprite_base_scale;
            sprite_tf.translation.y = presence.sprite_base_y * breathe + bob;
            sprite_tf.translation.x = shake * 0.6;
            sprite_tf.scale = Vec3::new(base.x * swell, base.y * breathe * swell, 1.0);
            // `update_billboards` already wrote the camera-facing yaw this frame.
            sprite_tf.rotation *= Quat::from_rotation_z(roll);
        }
        if let Ok(mut mesh_tf) = parts.get_mut(dual.mesh_entity) {
            mesh_tf.translation = Vec3::new(shake * 0.6, bob, 0.0);
            mesh_tf.rotation = Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch);
            mesh_tf.scale = Vec3::new(swell, breathe * swell, swell);
        }

        if let Ok((eye, mut light)) = lights.get_mut(presence.eye_light) {
            let flicker = 1.0 + (t * 23.0).sin() * 0.08 + (t * 7.1).cos() * 0.06;
            let hit = (target.hit_flash_timer / 0.2).clamp(0.0, 1.0);
            light.intensity =
                eye.base_intensity * flicker * (1.0 + 22.0 * windup * windup + 3.0 * hit);
            let (rest_color, _, _) = eye_light_profile(kind);
            light.color = rest_color.mix(&eye_flare_color(kind), windup);
            light.range = 3.2 + 4.5 * windup;
        }
    }
}

/// Query item for collapsing corpses.
type DyingItem = (
    Entity,
    &'static mut DyingEnemy,
    &'static mut Transform,
    Option<&'static DualVisual>,
    Option<&'static EnemyPresence>,
);

fn animate_dying_enemies(
    mut commands: Commands,
    time: Res<Time>,
    mut dying: Query<DyingItem>,
    mut parts: Query<&mut Transform, Without<DyingEnemy>>,
    mut lights: Query<(&EnemyEyeLight, &mut PointLight)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (entity, mut corpse, mut root_tf, dual, presence) in &mut dying {
        corpse.remaining -= dt;
        if corpse.remaining <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let p = 1.0 - corpse.remaining / DEATH_COLLAPSE_SECS;
        // Brief death spasm, then a heavy fall.
        let spasm = if p < 0.25 {
            ((p * 90.0).sin()) * 0.18 * (1.0 - p / 0.25)
        } else {
            0.0
        };
        let fall = ((p - 0.15) / 0.85).clamp(0.0, 1.0);
        let fall = fall * fall;
        let drop = match corpse.kind {
            // Wisps drop out of the air.
            EnemyKind::GargoyleWisp => 1.3 * fall,
            _ => 0.35 * fall,
        };
        root_tf.translation.y = corpse.start_y - drop;
        let topple = corpse.fall_sign * 1.35 * fall + spasm;
        let crumple = 1.0 - 0.55 * fall;

        if let (Some(dual), Some(presence)) = (dual, presence) {
            if let Ok(mut sprite_tf) = parts.get_mut(dual.sprite_entity) {
                let base = presence.sprite_base_scale;
                sprite_tf.rotation *= Quat::from_rotation_z(topple);
                sprite_tf.translation.y = presence.sprite_base_y * crumple;
                sprite_tf.scale = Vec3::new(base.x, base.y * crumple, 1.0);
            }
            if let Ok(mut mesh_tf) = parts.get_mut(dual.mesh_entity) {
                mesh_tf.rotation =
                    Quat::from_rotation_z(topple * 0.4) * Quat::from_rotation_x(-topple.abs());
                mesh_tf.scale = Vec3::new(1.0, crumple, 1.0);
            }
        }
        if let Some(presence) = presence {
            if let Ok((eye, mut light)) = lights.get_mut(presence.eye_light) {
                light.intensity = eye.base_intensity * 6.0 * (1.0 - p).powi(3);
            }
        }
    }
}
