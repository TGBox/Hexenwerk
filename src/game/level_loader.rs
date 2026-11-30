//! RON room loading, 3D architectural geometry generation, and prop spawning.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::domain::collision::CollisionWorld;
use crate::domain::combat::ManaPoolKind;
use crate::domain::level::{PropVisualKind, RoomDefinition};
use crate::game::combat::{CombatTarget, ManaPickup};
use crate::game::state::{ActiveRoom, RoomScoped, StartupPhase, VisualMode};
use crate::game::visuals::{create_tiled_cuboid_mesh, FlickerLight, VisualRegistry};

/// Plugin responsible for loading the Sanctuary Hub room on startup.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_sanctuary_hub.in_set(StartupPhase::Level));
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

fn load_sanctuary_hub(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    registry: Res<VisualRegistry>,
    visual_mode: Res<VisualMode>,
    existing_room_entities: Query<Entity, With<RoomScoped>>,
) {
    for entity in &existing_room_entities {
        commands.entity(entity).despawn();
    }

    let path = resolve_room_path("sanctuary_hub");
    let definition = match RoomDefinition::load_from_file(&path) {
        Ok(room) => room,
        Err(err) => {
            error!(
                "Failed to load Sanctuary Hub room '{}': {err}",
                path.display()
            );
            return;
        }
    };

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
        let entity = registry.spawn_dual_prop(&mut commands, prop, *visual_mode);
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

    let collision = CollisionWorld::from_room(&definition);
    commands.insert_resource(ActiveRoom {
        definition,
        collision,
    });
}
