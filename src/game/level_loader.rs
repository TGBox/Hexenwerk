//! RON room loading, runtime room transitions, geometry generation, and enemy/prop spawning.

use std::path::{Path, PathBuf};

use bevy::picking::PickingSystems;
use bevy::prelude::*;

use crate::domain::collision::CollisionWorld;
use crate::domain::combat::{HealthPool, ManaPoolKind};
use crate::domain::enemy::EnemyKind;
use crate::domain::level::{
    EnemySpawnDef, FloorSegmentInfo, HazardKind, PropSpawnDef, PropVisualKind, RoomDefinition,
};
use crate::domain::progression::CampaignProgress;
use crate::domain::roguelite::{ChamberMutator, RunState};
use crate::game::combat::{
    CombatTarget, DestructibleProp, ManaPickup, RoomHazard, RuneSwitchProp, WingSealPickup,
};
use crate::game::enemy::EnemyAgent;
use crate::game::player::{PlayerCamera, PlayerMotor};
use crate::game::state::{
    ActiveRoom, BossHudState, CampaignProgressRes, CombatFeedbackState, InteractionHint,
    PortalNotice, RoomScoped, RoomTransitionRequest, RunStateRes, StartupPhase, VisualMode,
};
use crate::game::visuals::{
    create_tiled_cuboid_mesh, FlickerLight, GroundZoneStyle, VisualRegistry,
};

/// Plugin responsible for loading the initial Sanctuary Hub and handling portal transitions.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_sanctuary_hub.in_set(StartupPhase::Level))
            .add_systems(
                PreUpdate,
                process_room_transition.after(PickingSystems::Last),
            );
    }
}

/// Resolves the path to a room file from cwd or crate manifest directory.
fn resolve_room_path(room_id: &str) -> PathBuf {
    let relative = PathBuf::from(format!("assets/rooms/{room_id}.ron"));
    if relative.exists() {
        return relative;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Returns true if an authored `.ron` room file exists for `room_id`.
#[must_use]
pub fn room_exists(room_id: &str) -> bool {
    resolve_room_path(room_id).exists()
}

#[allow(clippy::too_many_arguments)]
fn load_sanctuary_hub(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    registry: Res<VisualRegistry>,
    visual_mode: Res<VisualMode>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    mut boss_hud: ResMut<BossHudState>,
    existing_room_entities: Query<Entity, With<RoomScoped>>,
) {
    let _ = spawn_room_contents(
        "sanctuary_hub",
        &mut commands,
        &mut meshes,
        &mut ambient,
        &registry,
        *visual_mode,
        &progress.0,
        &run_state.0,
        &mut boss_hud,
        &existing_room_entities,
    );
}

#[allow(clippy::too_many_arguments)]
fn process_room_transition(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    registry: Res<VisualRegistry>,
    visual_mode: Res<VisualMode>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    mut boss_hud: ResMut<BossHudState>,
    mut transition: ResMut<RoomTransitionRequest>,
    mut hint: ResMut<InteractionHint>,
    mut notice: ResMut<PortalNotice>,
    mut feedback: ResMut<CombatFeedbackState>,
    existing_room_entities: Query<Entity, With<RoomScoped>>,
    mut player_query: Query<(&mut PlayerMotor, &mut Transform), Without<PlayerCamera>>,
    mut camera_query: Query<&mut DistanceFog, With<PlayerCamera>>,
) {
    let Some(target_room) = transition.0.take() else {
        return;
    };

    let Some((definition, segment_count)) = spawn_room_contents(
        &target_room,
        &mut commands,
        &mut meshes,
        &mut ambient,
        &registry,
        *visual_mode,
        &progress.0,
        &run_state.0,
        &mut boss_hud,
        &existing_room_entities,
    ) else {
        return;
    };

    let yaw = definition.player_yaw_deg.to_radians();
    if let Ok((mut motor, mut tf)) = player_query.single_mut() {
        tf.translation = Vec3::from_array(definition.player_spawn);
        tf.rotation = Quat::from_rotation_y(yaw);
        motor.yaw = yaw;
        motor.pitch = 0.0;
        motor.velocity = [0.0, 0.0, 0.0];
        motor.grounded = true;
    }

    if let Ok(mut fog) = camera_query.single_mut() {
        let mut fog_r = definition.fog_color[0];
        let mut fog_g = definition.fog_color[1];
        let mut fog_b = definition.fog_color[2];
        let mut fog_density = definition.fog_density;
        if run_state.0.active && run_state.0.current_mutator() == ChamberMutator::BloodEclipse {
            fog_r = (fog_r + 0.07).min(1.0);
            fog_g *= 0.65;
            fog_b *= 0.65;
            fog_density *= 1.35;
        }
        if run_state.0.active && run_state.0.is_final_stage() {
            match run_state.0.boss_kind() {
                EnemyKind::ArchAlchemist => {
                    fog_r *= 0.72;
                    fog_g = (fog_g + 0.06).min(1.0);
                    fog_b *= 0.78;
                }
                EnemyKind::AstralArchon => {
                    fog_r *= 0.65;
                    fog_g = (fog_g + 0.04).min(1.0);
                    fog_b = (fog_b + 0.10).min(1.0);
                }
                _ => {}
            }
        }
        fog.color = Color::srgb(fog_r, fog_g, fog_b);
        fog.falloff = FogFalloff::Exponential {
            density: fog_density,
        };
    }

    hint.0 = None;
    notice.text = None;
    notice.remaining_secs = 0.0;
    feedback.camera_trauma = 0.0;
    feedback.damage_flash_timer = 0.0;
    feedback.muzzle_flash_timer = 0.0;
    feedback.hitmarker_timer = 0.0;
    feedback.combat_notice = None;
    feedback.combat_notice_timer = 0.0;

    if run_state.0.active {
        let mutator = run_state.0.current_mutator();
        let chain_note = if segment_count > 1 {
            Some(format!("Verbundene Etage: {segment_count} Hallen"))
        } else {
            None
        };
        let mutator_note = if mutator != ChamberMutator::Standard {
            Some(format!(
                "{}: {}",
                mutator.display_name_de(),
                mutator.description_de()
            ))
        } else {
            None
        };
        let combined = match (chain_note, mutator_note) {
            (Some(c), Some(m)) => Some(format!("{c} · {m}")),
            (Some(c), None) => Some(c),
            (None, Some(m)) => Some(m),
            (None, None) => None,
        };
        if let Some(msg) = combined {
            feedback.set_notice(msg, 4.0);
        }
    }
}

fn load_room_or_stitched(
    room_id: &str,
    run_state: &RunState,
) -> Option<(RoomDefinition, Vec<FloorSegmentInfo>)> {
    if run_state.active {
        if let Some(spec) = run_state.current_spec() {
            if spec.room_id == room_id && spec.stitched_room_ids.len() > 1 {
                let mut loaded = Vec::with_capacity(spec.stitched_room_ids.len());
                let mut all_ok = true;
                for seg_id in &spec.stitched_room_ids {
                    let seg_path = resolve_room_path(seg_id);
                    match RoomDefinition::load_from_file(&seg_path) {
                        Ok(room) => loaded.push(room),
                        Err(err) => {
                            warn!(
                                "Failed to load stitched segment '{}' ({}): {err}",
                                seg_id,
                                seg_path.display()
                            );
                            all_ok = false;
                            break;
                        }
                    }
                }
                if all_ok {
                    let refs: Vec<&RoomDefinition> = loaded.iter().collect();
                    match RoomDefinition::stitch_chain(&refs, 0.5) {
                        Ok(stitched) => return Some((stitched.definition, stitched.segments)),
                        Err(err) => {
                            warn!("Connector stitching failed for '{}': {err}", room_id);
                        }
                    }
                }
            }
        }
    }

    let path = resolve_room_path(room_id);
    let definition = match RoomDefinition::load_from_file(&path) {
        Ok(room) => room,
        Err(err) => {
            error!("Failed to load room '{}': {err}", path.display());
            return None;
        }
    };
    let single = RoomDefinition::stitch_chain(&[&definition], 0.5)
        .ok()
        .map_or_else(Vec::new, |s| s.segments);
    Some((definition, single))
}

#[allow(clippy::too_many_arguments)]
fn spawn_room_contents(
    room_id: &str,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ambient: &mut GlobalAmbientLight,
    registry: &VisualRegistry,
    visual_mode: VisualMode,
    progress: &CampaignProgress,
    run_state: &RunState,
    boss_hud: &mut BossHudState,
    existing_room_entities: &Query<Entity, With<RoomScoped>>,
) -> Option<(RoomDefinition, usize)> {
    let (definition, floor_segments) = load_room_or_stitched(room_id, run_state)?;
    let segment_count = floor_segments.len();

    for entity in existing_room_entities {
        commands.entity(entity).despawn();
    }
    *boss_hud = BossHudState::default();

    ambient.color = if run_state.active && run_state.is_final_stage() {
        match run_state.boss_kind() {
            EnemyKind::ArchAlchemist => Color::srgb(
                definition.ambient_color[0] * 0.75,
                (definition.ambient_color[1] + 0.10).min(1.0),
                definition.ambient_color[2] * 0.85,
            ),
            EnemyKind::AstralArchon => Color::srgb(
                definition.ambient_color[0] * 0.72,
                (definition.ambient_color[1] + 0.05).min(1.0),
                (definition.ambient_color[2] + 0.14).min(1.0),
            ),
            _ => Color::srgb(
                definition.ambient_color[0],
                definition.ambient_color[1],
                definition.ambient_color[2],
            ),
        }
    } else {
        Color::srgb(
            definition.ambient_color[0],
            definition.ambient_color[1],
            definition.ambient_color[2],
        )
    };
    ambient.brightness = definition.ambient_brightness;

    // Gentle cool directional key light so faceted 3D geometry displays crisp light/shadow planes.
    commands.spawn((
        RoomScoped,
        DirectionalLight {
            color: Color::srgb(0.75, 0.78, 0.95),
            illuminance: 1_800.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(6.0, 14.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    for solid in &definition.solids {
        let min = Vec3::from_array(solid.min);
        let max = Vec3::from_array(solid.max);
        let size = max - min;
        let center = (min + max) * 0.5;
        let mesh_handle = meshes.add(create_tiled_cuboid_mesh(size, 2.0));
        let material_handle = registry.wall_material(solid.material).unwrap_or_default();

        commands.spawn((
            RoomScoped,
            Mesh3d(mesh_handle),
            MeshMaterial3d(material_handle),
            Transform::from_translation(center),
        ));
    }

    for (idx, light) in definition.lights.iter().enumerate() {
        commands.spawn((
            RoomScoped,
            PointLight {
                color: Color::srgb(light.color[0], light.color[1], light.color[2]),
                intensity: light.intensity,
                range: light.range,
                shadow_maps_enabled: idx < 4,
                ..default()
            },
            FlickerLight {
                base_intensity: light.intensity,
                amplitude: light.flicker_amplitude,
                phase: idx as f32 * 1.37,
            },
            Transform::from_translation(Vec3::from_array(light.position)),
        ));
    }

    for prop in &definition.props {
        let entity = registry.spawn_dual_prop(commands, prop, visual_mode);
        let pos = Vec3::from_array(prop.position);
        match prop.kind {
            PropVisualKind::RuneTargetDummy => {
                commands
                    .entity(entity)
                    .insert(CombatTarget::new_training_dummy(pos, prop.scale));
            }
            PropVisualKind::ManaCrystalBlue => {
                commands
                    .entity(entity)
                    .insert(ManaPickup::new(ManaPoolKind::Blue, 25, pos));
            }
            PropVisualKind::ManaCrystalGreen => {
                commands
                    .entity(entity)
                    .insert(ManaPickup::new(ManaPoolKind::Green, 25, pos));
            }
            PropVisualKind::DestructibleUrn => {
                commands.entity(entity).insert((
                    CombatTarget::new_destructible("Alte Urne", 15, pos, 0.45, 1.1),
                    DestructibleProp {
                        kind: prop.kind,
                        shattered: false,
                    },
                ));
            }
            PropVisualKind::RuneCrystal => {
                commands.entity(entity).insert((
                    CombatTarget::new_destructible("Runenkristall", 20, pos, 0.48, 1.35),
                    DestructibleProp {
                        kind: prop.kind,
                        shattered: false,
                    },
                ));
            }
            PropVisualKind::AlchemicalBarrel => {
                commands.entity(entity).insert((
                    CombatTarget::new_destructible("Alchemie-Fass", 25, pos, 0.52, 1.2),
                    DestructibleProp {
                        kind: prop.kind,
                        shattered: false,
                    },
                ));
            }
            PropVisualKind::RuneSwitch => {
                commands.entity(entity).insert((
                    CombatTarget::new_destructible("Runen-Schalter", 1, pos, 0.55, 1.35),
                    RuneSwitchProp {
                        activated: false,
                        position: pos,
                    },
                ));
            }
            _ => {}
        }
    }

    for (idx, hazard) in definition.hazards.iter().enumerate() {
        let style = match hazard.kind {
            HazardKind::RuneSpikePlate => GroundZoneStyle::SpikePlate,
            HazardKind::AcidPool => GroundZoneStyle::AcidPool,
            HazardKind::FlameJet => GroundZoneStyle::FlameJet,
        };
        let pos = Vec3::from_array(hazard.position);
        let zone_ent = registry.spawn_ground_zone(commands, pos, hazard.radius, style);
        commands.entity(zone_ent).insert(RoomHazard {
            def: hazard.clone(),
            cycle_timer: (idx as f32 * 0.75) % hazard.cycle_secs.max(0.1),
            damage_tick_timer: 0.0,
            was_active: false,
        });
    }

    let hp_scale = if run_state.active {
        run_state
            .current_spec()
            .map_or(1.0, |stage| stage.enemy_hp_scale)
    } else {
        1.0
    };
    let boss_override = if run_state.active {
        run_state.current_spec().and_then(|s| s.boss_override)
    } else {
        None
    };

    for (idx, enemy_def) in definition.enemies.iter().enumerate() {
        let effective_kind = if enemy_def.kind.is_boss() {
            boss_override.unwrap_or(enemy_def.kind)
        } else {
            enemy_def.kind
        };
        let effective_def = EnemySpawnDef {
            id: enemy_def.id.clone(),
            kind: effective_kind,
            position: enemy_def.position,
        };
        let entity = registry.spawn_dual_enemy(commands, &effective_def, visual_mode);
        let pos = Vec3::from_array(effective_def.position);
        let strafe_sign = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
        let mut target = CombatTarget::new_enemy(effective_kind, pos);
        if (hp_scale - 1.0).abs() > 1e-3 {
            let scaled_hp = ((target.health.max as f32) * hp_scale).round().max(1.0) as i32;
            target.health = HealthPool::new(scaled_hp);
        }
        let max_hp = target.health.max;
        commands
            .entity(entity)
            .insert((target, EnemyAgent::new(effective_kind, strafe_sign)));
        if effective_kind.is_boss() {
            *boss_hud = BossHudState {
                active: true,
                name_de: effective_kind.display_name_de(),
                current_hp: max_hp,
                max_hp,
                phase_two: false,
                boss_phase_banner_timer: 0.0,
            };
        }
    }

    if !run_state.active {
        if let Some(reward) = &definition.seal_reward {
            if !progress.has_seal(reward.seal) {
                let seal_prop = PropSpawnDef {
                    id: format!("wing_seal_{}", reward.seal.room_id()),
                    kind: PropVisualKind::WingSeal,
                    position: reward.position,
                    scale: 1.0,
                };
                let seal_entity = registry.spawn_dual_prop(commands, &seal_prop, visual_mode);
                commands.entity(seal_entity).insert((
                    WingSealPickup {
                        seal: reward.seal,
                        base_position: Vec3::from_array(reward.position),
                        unlocked: false,
                    },
                    PointLight {
                        color: Color::srgb(1.0, 0.85, 0.32),
                        intensity: 0.0,
                        range: 9.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Visibility::Hidden,
                ));
            }
        }
    }

    let collision = CollisionWorld::from_room(&definition);
    commands.insert_resource(ActiveRoom {
        definition: definition.clone(),
        collision,
        floor_segments,
    });
    Some((definition, segment_count))
}
