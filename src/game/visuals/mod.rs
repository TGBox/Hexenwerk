//! Dual-visual asset registry (2.5D retro sprites <-> low-poly 3D meshes) and lighting FX.

mod canvas;
mod meshes_3d;
mod spawners;
mod sprites_enemies;
mod textures;

use std::collections::HashMap;
use std::path::Path;

use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;

use crate::domain::combat::WeaponId;
use crate::domain::enemy::EnemyKind;
use crate::domain::level::{MaterialTag, PropVisualKind};
use crate::game::player::PlayerCamera;
use crate::game::state::{AppState, StartupPhase, VisualMode};

use meshes_3d::{
    bat_wing_mesh, curved_blade_mesh, diamond_blade_mesh, faceted_crystal_spire_mesh,
    flanged_mace_head_mesh, gothic_arch_mesh, layered_flame_mesh, tapered_prism_mesh,
};
use spawners::{lowpoly_crystal_mesh, LowPolyMaterials, LowPolyMeshes, ProjectileVisualKind};
use sprites_enemies::generate_enemy_sprite;
use textures::{
    generate_projectile_sprite, generate_prop_sprite, generate_wall_texture,
    generate_weapon_hud_sprite,
};

pub use spawners::{GroundZoneStyle, VisualRegistry};

/// Plugin managing procedural/override textures, dual-visual toggling, billboards, and torch flicker.
pub struct VisualsPlugin;

impl Plugin for VisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, init_visual_registry.in_set(StartupPhase::Registry))
            .add_systems(
                Update,
                (
                    toggle_visual_mode_input,
                    sync_visual_mode_visibility,
                    update_billboards.run_if(in_state(AppState::Playing)),
                    animate_spin_props.run_if(in_state(AppState::Playing)),
                    flicker_torch_lights,
                ),
            );
    }
}

/// Gently rotates floating 3D crystal clusters, seals, and relics around Y.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct SpinProp {
    pub(super) speed: f32,
}

/// Links a logical world entity to its 2.5D sprite child and low-poly 3D mesh child.
#[derive(Component, Debug, Clone, Copy)]
pub struct DualVisual {
    /// Child entity rendered when `VisualMode::RetroSprites` is active.
    pub sprite_entity: Entity,
    /// Child entity rendered when `VisualMode::LowPoly3d` is active.
    pub mesh_entity: Entity,
}

/// Marker for 2.5D sprite quads that rotate around Y to face the active camera.
#[derive(Component, Debug)]
pub struct Billboard;

/// Marker for the 3D low-poly first-person weapon viewmodel.
#[derive(Component, Debug)]
pub struct Viewmodel3d;

/// Tracks which `WeaponId` is currently represented by the 3D viewmodel children.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewmodel3dWeapon(pub WeaponId);

/// Marker for the 2D retro pixel-art HUD weapon viewmodel.
#[derive(Component, Debug)]
pub struct Viewmodel2d;

/// Component driving flickering torch point lights.
#[derive(Component, Debug, Clone, Copy)]
pub struct FlickerLight {
    /// Base luminous intensity.
    pub base_intensity: f32,
    /// Relative modulation amplitude (`0.0..1.0`).
    pub amplitude: f32,
    /// Unique phase offset in radians.
    pub phase: f32,
}

fn init_visual_registry(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut wall_materials = HashMap::new();
    for tag in [
        MaterialTag::CathedralStone,
        MaterialTag::CryptFloor,
        MaterialTag::DarkWood,
        MaterialTag::MossyBrick,
        MaterialTag::BronzeTrim,
        MaterialTag::RuneStone,
        MaterialTag::Obsidian,
    ] {
        let key = material_key(tag);
        let albedo_override = format!("assets/overrides/textures/{key}.png");
        let emissive_override = format!("assets/overrides/textures/{key}_emissive.png");
        let has_albedo_override = override_exists(&albedo_override);
        let (generated, generated_mask) = generate_wall_texture(tag);
        let tex = load_or_generate_texture(
            &asset_server,
            &mut images,
            &albedo_override,
            || generated,
            true,
        );
        let roughness = match tag {
            MaterialTag::BronzeTrim => 0.35,
            MaterialTag::Obsidian | MaterialTag::RuneStone => 0.5,
            _ => 0.88,
        };
        let metallic = if tag == MaterialTag::BronzeTrim {
            0.65
        } else {
            0.05
        };
        let (emissive, emissive_texture) = if let Some(mask_handle) =
            load_override_texture(&asset_server, &emissive_override, true)
        {
            (LinearRgba::rgb(2.2, 2.2, 2.2), Some(mask_handle))
        } else if has_albedo_override {
            let tint = if tag == MaterialTag::RuneStone {
                LinearRgba::rgb(0.05, 0.14, 0.22)
            } else {
                LinearRgba::BLACK
            };
            (tint, None)
        } else if let Some(mut mask) = generated_mask {
            mask.sampler = pixel_sampler(true);
            (LinearRgba::rgb(0.85, 0.85, 0.85), Some(images.add(mask)))
        } else {
            (LinearRgba::BLACK, None)
        };
        wall_materials.insert(
            tag,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                perceptual_roughness: roughness,
                metallic,
                emissive,
                emissive_texture,
                ..default()
            }),
        );
    }

    let mut sprite_materials = HashMap::new();
    for kind in PropVisualKind::ALL {
        let key = prop_key(kind);
        let albedo_override = format!("assets/overrides/sprites/{key}.png");
        let emissive_override = format!("assets/overrides/sprites/{key}_emissive.png");
        let has_albedo_override = override_exists(&albedo_override);
        let (generated, glow_mask) = generate_prop_sprite(kind);
        let tex = load_or_generate_texture(
            &asset_server,
            &mut images,
            &albedo_override,
            || generated,
            false,
        );
        let (emissive, emissive_texture) = if let Some(mask_handle) =
            load_override_texture(&asset_server, &emissive_override, false)
        {
            (LinearRgba::rgb(2.6, 2.6, 2.6), Some(mask_handle))
        } else if has_albedo_override {
            let fallback_tint = match kind {
                PropVisualKind::Brazier => LinearRgba::rgb(0.45, 0.18, 0.04),
                PropVisualKind::ManaCrystalBlue => LinearRgba::rgb(0.10, 0.35, 0.75),
                PropVisualKind::ManaCrystalGreen => LinearRgba::rgb(0.10, 0.65, 0.22),
                PropVisualKind::PortalFrame => LinearRgba::rgb(0.18, 0.10, 0.42),
                PropVisualKind::RuneTargetDummy => LinearRgba::rgb(0.35, 0.08, 0.06),
                PropVisualKind::WingSeal => LinearRgba::rgb(1.4, 1.05, 0.22),
                PropVisualKind::DestructibleUrn => LinearRgba::rgb(0.35, 0.18, 0.08),
                PropVisualKind::RuneCrystal => LinearRgba::rgb(0.15, 0.55, 0.95),
                PropVisualKind::AlchemicalBarrel => LinearRgba::rgb(0.18, 0.75, 0.28),
                PropVisualKind::RuneSwitch => LinearRgba::rgb(0.95, 0.65, 0.18),
                _ => LinearRgba::BLACK,
            };
            (fallback_tint, None)
        } else {
            let mut mask = glow_mask;
            mask.sampler = pixel_sampler(false);
            (LinearRgba::rgb(2.6, 2.6, 2.6), Some(images.add(mask)))
        };
        sprite_materials.insert(
            kind,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                alpha_mode: AlphaMode::Mask(0.5),
                cull_mode: None,
                unlit: false,
                emissive,
                emissive_texture,
                perceptual_roughness: 0.9,
                ..default()
            }),
        );
    }

    let mut enemy_sprite_materials = HashMap::new();
    for kind in EnemyKind::ALL {
        let key = kind.key();
        let override_path = format!("assets/overrides/sprites/enemy_{key}.png");
        let emissive_override = format!("assets/overrides/sprites/enemy_{key}_emissive.png");
        let (generated, glow_mask) = generate_enemy_sprite(kind);
        let has_override = override_exists(&override_path);
        let tex = load_or_generate_texture(
            &asset_server,
            &mut images,
            &override_path,
            || generated,
            false,
        );
        // Procedural sprites glow only where their mask says (eyes, maws, cores) so bodies
        // stay dark silhouettes; custom override sprites support optional `*_emissive.png`
        // masks or fall back to a faint uniform glow.
        let (emissive, emissive_texture) = if has_override {
            if let Some(mask_handle) =
                load_override_texture(&asset_server, &emissive_override, false)
            {
                (LinearRgba::rgb(3.0, 3.0, 3.0), Some(mask_handle))
            } else {
                (LinearRgba::rgb(0.10, 0.06, 0.10), None)
            }
        } else {
            let mut mask = glow_mask;
            mask.sampler = pixel_sampler(false);
            (LinearRgba::rgb(3.0, 3.0, 3.0), Some(images.add(mask)))
        };
        enemy_sprite_materials.insert(
            kind,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                alpha_mode: AlphaMode::Mask(0.5),
                cull_mode: None,
                unlit: false,
                emissive,
                emissive_texture,
                perceptual_roughness: 0.92,
                ..default()
            }),
        );
    }

    let mut projectile_sprite_materials = HashMap::new();
    for kind in [
        ProjectileVisualKind::SerpentBolt,
        ProjectileVisualKind::BaneFireball,
        ProjectileVisualKind::FrostShard,
        ProjectileVisualKind::CultistBolt,
        ProjectileVisualKind::WispEmber,
        ProjectileVisualKind::BossOrb,
        ProjectileVisualKind::AcidFlask,
        ProjectileVisualKind::ShadowBolt,
        ProjectileVisualKind::HexSpore,
        ProjectileVisualKind::AstralOrb,
        ProjectileVisualKind::PlagueFlaskOrb,
    ] {
        let tex = images.add(generate_projectile_sprite(kind));
        let emissive = match kind {
            ProjectileVisualKind::SerpentBolt => LinearRgba::rgb(0.25, 0.95, 1.8),
            ProjectileVisualKind::BaneFireball => LinearRgba::rgb(2.1, 0.75, 0.18),
            ProjectileVisualKind::FrostShard => LinearRgba::rgb(0.45, 1.35, 2.2),
            ProjectileVisualKind::CultistBolt => LinearRgba::rgb(1.4, 0.35, 2.2),
            ProjectileVisualKind::WispEmber => LinearRgba::rgb(2.2, 0.65, 0.20),
            ProjectileVisualKind::BossOrb => LinearRgba::rgb(2.4, 0.45, 0.35),
            ProjectileVisualKind::AcidFlask => LinearRgba::rgb(0.45, 2.2, 0.55),
            ProjectileVisualKind::ShadowBolt => LinearRgba::rgb(1.7, 0.35, 2.3),
            ProjectileVisualKind::HexSpore => LinearRgba::rgb(0.85, 2.1, 0.65),
            ProjectileVisualKind::AstralOrb => LinearRgba::rgb(1.2, 1.85, 2.6),
            ProjectileVisualKind::PlagueFlaskOrb => LinearRgba::rgb(0.40, 2.2, 0.65),
        };
        projectile_sprite_materials.insert(
            kind,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                alpha_mode: AlphaMode::Mask(0.4),
                cull_mode: None,
                unlit: true,
                emissive,
                ..default()
            }),
        );
    }

    let mut weapon_hud_images = HashMap::new();
    for weapon in WeaponId::ALL {
        let key = weapon.key();
        let img = load_or_generate_texture(
            &asset_server,
            &mut images,
            &format!("assets/overrides/sprites/{key}_hud.png"),
            || generate_weapon_hud_sprite(weapon),
            false,
        );
        weapon_hud_images.insert(weapon, img);
    }

    let sprite_quad_mesh = meshes.add(Rectangle::new(1.0, 1.0));

    let lowpoly_materials = LowPolyMaterials {
        stone: materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.35, 0.39),
            perceptual_roughness: 0.88,
            ..default()
        }),
        dark_bronze: materials.add(StandardMaterial {
            base_color: Color::srgb(0.48, 0.34, 0.18),
            metallic: 0.72,
            perceptual_roughness: 0.38,
            ..default()
        }),
        ember: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.55, 0.12),
            emissive: LinearRgba::rgb(2.6, 0.95, 0.15),
            perceptual_roughness: 0.3,
            ..default()
        }),
        blue_crystal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.68, 1.0),
            emissive: LinearRgba::rgb(0.2, 0.9, 2.2),
            perceptual_roughness: 0.2,
            ..default()
        }),
        green_crystal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.95, 0.42),
            emissive: LinearRgba::rgb(0.2, 1.9, 0.45),
            perceptual_roughness: 0.2,
            ..default()
        }),
        frost_crystal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.65, 0.92, 1.0),
            emissive: LinearRgba::rgb(0.45, 1.4, 2.3),
            perceptual_roughness: 0.15,
            ..default()
        }),
        lightning_glow: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 1.0, 0.68),
            emissive: LinearRgba::rgb(0.6, 2.8, 1.1),
            unlit: true,
            ..default()
        }),
        spark_gold: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.86, 0.42),
            emissive: LinearRgba::rgb(2.2, 1.4, 0.35),
            unlit: true,
            ..default()
        }),
        rune_glow: materials.add(StandardMaterial {
            base_color: Color::srgba(0.55, 0.32, 0.95, 0.75),
            emissive: LinearRgba::rgb(0.75, 0.35, 1.8),
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        }),
        enemy_violet: materials.add(StandardMaterial {
            base_color: Color::srgb(0.58, 0.24, 0.88),
            emissive: LinearRgba::rgb(1.1, 0.25, 2.0),
            perceptual_roughness: 0.35,
            ..default()
        }),
        frost_ring: materials.add(StandardMaterial {
            base_color: Color::srgba(0.55, 0.88, 1.0, 0.55),
            emissive: LinearRgba::rgb(0.45, 1.2, 2.0),
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            unlit: true,
            ..default()
        }),
        steel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.56, 0.59, 0.64),
            metallic: 0.82,
            perceptual_roughness: 0.28,
            ..default()
        }),
        dark_wood: materials.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.16, 0.10),
            perceptual_roughness: 0.85,
            ..default()
        }),
        leather: materials.add(StandardMaterial {
            base_color: Color::srgb(0.22, 0.12, 0.16),
            perceptual_roughness: 0.78,
            ..default()
        }),
        crimson: materials.add(StandardMaterial {
            base_color: Color::srgb(0.76, 0.18, 0.18),
            emissive: LinearRgba::rgb(0.95, 0.16, 0.12),
            perceptual_roughness: 0.45,
            ..default()
        }),
        shadow_cloth: materials.add(StandardMaterial {
            base_color: Color::srgb(0.075, 0.05, 0.085),
            perceptual_roughness: 0.97,
            ..default()
        }),
        void_black: materials.add(StandardMaterial {
            base_color: Color::srgb(0.008, 0.004, 0.01),
            perceptual_roughness: 1.0,
            ..default()
        }),
        pale_skin: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.43, 0.36),
            perceptual_roughness: 0.75,
            ..default()
        }),
        bone: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.58, 0.49),
            perceptual_roughness: 0.82,
            ..default()
        }),
        stone_dark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.17, 0.16, 0.19),
            perceptual_roughness: 0.92,
            ..default()
        }),
        membrane: materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.065, 0.08),
            perceptual_roughness: 0.9,
            cull_mode: None,
            ..default()
        }),
        rust_iron: materials.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.17, 0.13),
            metallic: 0.55,
            perceptual_roughness: 0.72,
            ..default()
        }),
        eye_violet: materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.9, 1.0),
            emissive: LinearRgba::rgb(4.0, 3.2, 6.0),
            unlit: true,
            ..default()
        }),
        eye_ember: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.75, 0.35),
            emissive: LinearRgba::rgb(5.0, 1.8, 0.35),
            unlit: true,
            ..default()
        }),
        eye_red: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.3, 0.25),
            emissive: LinearRgba::rgb(5.0, 0.6, 0.4),
            unlit: true,
            ..default()
        }),
        eye_emerald: materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 1.0, 0.55),
            emissive: LinearRgba::rgb(1.4, 7.2, 2.0),
            unlit: true,
            ..default()
        }),
    };

    let lowpoly_meshes = LowPolyMeshes {
        hood_cone: meshes.add(Cone::new(0.34, 0.75)),
        orb: meshes.add(
            Sphere::new(0.26)
                .mesh()
                .ico(1)
                .unwrap_or_else(|_| Sphere::new(0.26).mesh().uv(8, 6)),
        ),
        crystal_shard: meshes.add(lowpoly_crystal_mesh(0.38)),
        portal_arch_bar: meshes.add(Cuboid::new(2.2, 0.42, 0.52)),
        portal_field: meshes.add(Cuboid::new(1.5, 2.55, 0.08)),
        mace_shaft: meshes.add(Cylinder::new(0.032, 0.62)),
        mace_spike: meshes.add(Cone::new(0.035, 0.11)),
        tome_cover: meshes.add(Cuboid::new(0.20, 0.28, 0.025)),
        tome_page: meshes.add(Cuboid::new(0.17, 0.24, 0.015)),
        projectile_orb: meshes.add(lowpoly_crystal_mesh(0.16)),
        beam_unit: meshes.add(Cuboid::new(0.055, 0.055, 1.0)),
        spark_cube: meshes.add(Cuboid::from_length(0.09)),
        frost_ring: meshes.add(Cylinder::new(1.0, 0.08)),
        eye: meshes.add(Sphere::new(0.032).mesh().uv(6, 4)),
        oct_pedestal: meshes.add(tapered_prism_mesh(8, 0.52, 0.36, 0.72)),
        flared_bowl: meshes.add(tapered_prism_mesh(8, 0.24, 0.56, 0.32)),
        crystal_spire: meshes.add(faceted_crystal_spire_mesh(0.24, 1.08)),
        flame_tongue: meshes.add(layered_flame_mesh(0.24, 0.70)),
        flanged_mace_head: meshes.add(flanged_mace_head_mesh(0.14, 0.22, 6)),
        diamond_blade: meshes.add(diamond_blade_mesh(0.075, 0.42, 0.028)),
        curved_sickle: meshes.add(curved_blade_mesh(0.24, 2.25, 0.075, 0.026, 8)),
        gothic_arch: meshes.add(gothic_arch_mesh(1.56, 1.15, 0.48, 0.36)),
        bat_wing: meshes.add(bat_wing_mesh()),
        armor_torso: meshes.add(tapered_prism_mesh(6, 0.28, 0.44, 0.85)),
        fluted_column: meshes.add(tapered_prism_mesh(8, 0.28, 0.24, 1.80)),
    };

    commands.insert_resource(VisualRegistry {
        wall_materials,
        sprite_materials,
        enemy_sprite_materials,
        projectile_sprite_materials,
        sprite_quad_mesh,
        weapon_hud_images,
        lowpoly_materials,
        lowpoly_meshes,
    });
}

pub(super) fn mode_visibilities(mode: VisualMode) -> (Visibility, Visibility) {
    match mode {
        VisualMode::RetroSprites => (Visibility::Inherited, Visibility::Hidden),
        VisualMode::LowPoly3d => (Visibility::Hidden, Visibility::Inherited),
    }
}

/// Builds a cuboid mesh with world-proportional UVs so tiled pixel textures stay sharp.
pub fn create_tiled_cuboid_mesh(size: Vec3, tile_meters: f32) -> Mesh {
    let mut mesh = Cuboid::new(size.x, size.y, size.z).mesh().build();

    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(VertexAttributeValues::as_float3)
        .map(|slice| slice.to_vec());
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(VertexAttributeValues::as_float3)
        .map(|slice| slice.to_vec());

    if let (Some(positions), Some(normals)) = (positions, normals) {
        let scale = 1.0 / tile_meters.max(0.25);
        let uvs: Vec<[f32; 2]> = positions
            .iter()
            .zip(normals.iter())
            .map(|(p, n)| {
                if n[1].abs() > 0.5 {
                    [p[0] * scale, p[2] * scale]
                } else if n[0].abs() > 0.5 {
                    [p[2] * scale, p[1] * scale]
                } else {
                    [p[0] * scale, p[1] * scale]
                }
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    } else if mesh.indices().is_none() {
        mesh.insert_indices(Indices::U32(Vec::new()));
    }

    mesh
}

fn toggle_visual_mode_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut visual_mode: ResMut<VisualMode>,
) {
    if keyboard.just_pressed(KeyCode::F2) {
        visual_mode.toggle();
    }
}

fn sync_visual_mode_visibility(
    visual_mode: Res<VisualMode>,
    dual_query: Query<&DualVisual>,
    added_dual: Query<&DualVisual, Added<DualVisual>>,
    mut vis_query: Query<&mut Visibility>,
    mut vm3d_query: Query<Entity, With<Viewmodel3d>>,
    mut vm2d_query: Query<Entity, (With<Viewmodel2d>, Without<Viewmodel3d>)>,
) {
    let mode_changed = visual_mode.is_changed();

    let duals: Vec<&DualVisual> = if mode_changed {
        dual_query.iter().collect()
    } else {
        added_dual.iter().collect()
    };

    for dual in duals {
        let (sprite_vis, mesh_vis) = mode_visibilities(*visual_mode);
        if let Ok(mut vis) = vis_query.get_mut(dual.sprite_entity) {
            *vis = sprite_vis;
        }
        if let Ok(mut vis) = vis_query.get_mut(dual.mesh_entity) {
            *vis = mesh_vis;
        }
    }

    if mode_changed || !added_dual.is_empty() {
        for entity in &mut vm3d_query {
            if let Ok(mut vis) = vis_query.get_mut(entity) {
                *vis = if *visual_mode == VisualMode::LowPoly3d {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
        for entity in &mut vm2d_query {
            if let Ok(mut vis) = vis_query.get_mut(entity) {
                *vis = if *visual_mode == VisualMode::RetroSprites {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

pub(crate) fn update_billboards(
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    parent_query: Query<&GlobalTransform, (Without<Billboard>, Without<PlayerCamera>)>,
    mut billboards: Query<(&GlobalTransform, &mut Transform, Option<&ChildOf>), With<Billboard>>,
) {
    let Ok(cam_gt) = camera_query.single() else {
        return;
    };
    let cam_pos = cam_gt.translation();

    for (bb_gt, mut bb_transform, child_of) in &mut billboards {
        let bb_pos = bb_gt.translation();
        let to_cam = Vec3::new(cam_pos.x - bb_pos.x, 0.0, cam_pos.z - bb_pos.z);
        if to_cam.length_squared() > 1e-4 {
            let world_yaw = Quat::from_rotation_y(to_cam.x.atan2(to_cam.z));
            let parent_rot = child_of
                .and_then(|c| parent_query.get(c.parent()).ok())
                .map_or(Quat::IDENTITY, |gt| gt.rotation());
            bb_transform.rotation = parent_rot.inverse() * world_yaw;
        }
    }
}

fn animate_spin_props(time: Res<Time>, mut query: Query<(&SpinProp, &mut Transform)>) {
    let dt = time.delta_secs();
    for (spin, mut tf) in &mut query {
        tf.rotate_y(spin.speed * dt);
    }
}

fn flicker_torch_lights(time: Res<Time>, mut lights: Query<(&FlickerLight, &mut PointLight)>) {
    let t = time.elapsed_secs();
    for (flicker, mut light) in &mut lights {
        let wave =
            (t * 7.3 + flicker.phase).sin() * 0.6 + (t * 13.7 + flicker.phase * 1.7).cos() * 0.4;
        light.intensity = flicker.base_intensity * (1.0 + wave * flicker.amplitude);
    }
}

fn pixel_sampler(repeat: bool) -> ImageSampler {
    let address_mode = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        mipmap_filter: ImageFilterMode::Nearest,
        ..default()
    })
}

fn override_exists(override_path: &str) -> bool {
    Path::new(override_path).exists()
        || Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(override_path)
            .exists()
}

fn load_override_texture(
    asset_server: &AssetServer,
    override_path: &str,
    repeat: bool,
) -> Option<Handle<Image>> {
    if !override_exists(override_path) {
        return None;
    }
    let relative = override_path
        .strip_prefix("assets/")
        .unwrap_or(override_path);
    Some(
        asset_server
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.sampler = pixel_sampler(repeat);
            })
            .load(relative.to_string()),
    )
}

fn load_or_generate_texture(
    asset_server: &AssetServer,
    images: &mut Assets<Image>,
    override_path: &str,
    generator: impl FnOnce() -> Image,
    repeat: bool,
) -> Handle<Image> {
    if let Some(handle) = load_override_texture(asset_server, override_path, repeat) {
        return handle;
    }
    let mut img = generator();
    img.sampler = pixel_sampler(repeat);
    images.add(img)
}

fn material_key(tag: MaterialTag) -> &'static str {
    match tag {
        MaterialTag::CathedralStone => "cathedral_stone",
        MaterialTag::CryptFloor => "crypt_floor",
        MaterialTag::DarkWood => "dark_wood",
        MaterialTag::MossyBrick => "mossy_brick",
        MaterialTag::BronzeTrim => "bronze_trim",
        MaterialTag::RuneStone => "rune_stone",
        MaterialTag::Obsidian => "obsidian",
    }
}

fn prop_key(kind: PropVisualKind) -> &'static str {
    match kind {
        PropVisualKind::Brazier => "brazier",
        PropVisualKind::StoneRelic => "stone_relic",
        PropVisualKind::AcolyteStatue => "acolyte_statue",
        PropVisualKind::ManaCrystalBlue => "mana_crystal_blue",
        PropVisualKind::ManaCrystalGreen => "mana_crystal_green",
        PropVisualKind::PortalFrame => "portal_frame",
        PropVisualKind::RuneTargetDummy => "rune_target_dummy",
        PropVisualKind::WingSeal => "wing_seal",
        PropVisualKind::DestructibleUrn => "destructible_urn",
        PropVisualKind::RuneCrystal => "rune_crystal",
        PropVisualKind::AlchemicalBarrel => "alchemical_barrel",
        PropVisualKind::RuneSwitch => "rune_switch",
    }
}

pub(super) fn prop_sprite_size(kind: PropVisualKind) -> Vec2 {
    match kind {
        PropVisualKind::Brazier => Vec2::new(1.15, 1.65),
        PropVisualKind::StoneRelic => Vec2::new(1.0, 1.3),
        PropVisualKind::AcolyteStatue => Vec2::new(1.3, 2.65),
        PropVisualKind::ManaCrystalBlue | PropVisualKind::ManaCrystalGreen => Vec2::new(0.85, 1.3),
        PropVisualKind::PortalFrame => Vec2::new(2.4, 3.1),
        PropVisualKind::RuneTargetDummy => Vec2::new(1.25, 2.2),
        PropVisualKind::WingSeal => Vec2::new(1.05, 1.35),
        PropVisualKind::DestructibleUrn => Vec2::new(0.85, 1.05),
        PropVisualKind::RuneCrystal => Vec2::new(0.95, 1.35),
        PropVisualKind::AlchemicalBarrel => Vec2::new(0.95, 1.15),
        PropVisualKind::RuneSwitch => Vec2::new(0.90, 1.30),
    }
}

pub(crate) fn enemy_sprite_size(kind: EnemyKind) -> Vec2 {
    match kind {
        // Taller than the player: the cultists loom over you.
        EnemyKind::Acolyte => Vec2::new(1.1, 2.2),
        EnemyKind::GargoyleWisp => Vec2::new(1.5, 1.5),
        EnemyKind::IronGolem => Vec2::new(1.8, 2.7),
        EnemyKind::PlagueAlchemist => Vec2::new(1.25, 2.2),
        EnemyKind::ShadowAssassin => Vec2::new(1.1, 2.05),
        EnemyKind::RuneSummoner => Vec2::new(1.25, 2.3),
        EnemyKind::SanctuaryBoss => Vec2::new(2.45, 3.5),
        EnemyKind::ArchAlchemist => Vec2::new(2.4, 3.4),
        EnemyKind::AstralArchon => Vec2::new(2.45, 3.5),
    }
}
