//! RON room loading, runtime room transitions, geometry generation, and enemy/prop spawning.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::domain::collision::CollisionWorld;
use crate::domain::combat::ManaPoolKind;
use crate::domain::level::{PropVisualKind, RoomDefinition};
use crate::game::combat::{CombatTarget, ManaPickup};
use crate::game::enemy::EnemyAgent;
use crate::game::player::{PlayerCamera, PlayerMotor};
use crate::game::state::{
    ActiveRoom, CombatFeedbackState, InteractionHint, PortalNotice, RoomScoped,
    RoomTransitionRequest, StartupPhase, VisualMode,
};
use crate::game::visuals::{create_tiled_cuboid_mesh, FlickerLight, VisualRegistry};

/// Plugin responsible for loading the initial Sanctuary Hub and handling portal transitions.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_sanctuary_hub.in_set(StartupPhase::Level))
            .add_systems(Update, process_room_transition);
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

fn load_sanctuary_hub(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    registry: Res<VisualRegistry>,
    visual_mode: Res<VisualMode>,
    existing_room_entities: Query<Entity, With<RoomScoped>>,
) {
    let _ = spawn_room_contents(
        "sanctuary_hub",
        &mut commands,
        &mut meshes,
        &mut ambient,
        &registry,
        *visual_mode,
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

    let Some(definition) = spawn_room_contents(
        &target_room,
        &mut commands,
        &mut meshes,
        &mut ambient,
        &registry,
        *visual_mode,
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
        fog.color = Color::srgb(
            definition.fog_color[0],
            definition.fog_color[1],
            definition.fog_color[2],
        );
        fog.falloff = FogFalloff::Exponential {
            density: definition.fog_density,
        };
    }

    hint.0 = None;
    notice.text = None;
    notice.remaining_secs = 0.0;
    feedback.combat_notice = None;
    feedback.combat_notice_timer = 0.0;
}

fn spawn_room_contents(
    room_id: &str,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ambient: &mut GlobalAmbientLight,
    registry: &VisualRegistry,
    visual_mode: VisualMode,
    existing_room_entities: &Query<Entity, With<RoomScoped>>,
) -> Option<RoomDefinition> {
    let path = resolve_room_path(room_id);
    let definition = match RoomDefinition::load_from_file(&path) {
        Ok(room) => room,
        Err(err) => {
            error!("Failed to load room '{}': {err}", path.display());
            return None;
        }
    };

    for entity in existing_room_entities {
        commands.entity(entity).despawn();
    }

    ambient.color = Color::srgb(
        definition.ambient_color[0],
        definition.ambient_color[1],
        definition.ambient_color[2],
    );
    ambient.brightness = definition.ambient_brightness;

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
            _ => {}
        }
    }

    for (idx, enemy_def) in definition.enemies.iter().enumerate() {
        let entity = registry.spawn_dual_enemy(commands, enemy_def, visual_mode);
        let pos = Vec3::from_array(enemy_def.position);
        let strafe_sign = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
        commands.entity(entity).insert((
            CombatTarget::new_enemy(enemy_def.kind, pos),
            EnemyAgent::new(enemy_def.kind, strafe_sign),
        ));
    }

    let collision = CollisionWorld::from_room(&definition);
    commands.insert_resource(ActiveRoom {
        definition: definition.clone(),
        collision,
    });
    Some(definition)
}
