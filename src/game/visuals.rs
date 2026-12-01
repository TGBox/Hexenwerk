//! Dual-visual asset registry (2.5D retro sprites <-> low-poly 3D meshes) and lighting FX.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;

use crate::domain::combat::WeaponId;
use crate::domain::enemy::EnemyKind;
use crate::domain::level::{EnemySpawnDef, MaterialTag, PropSpawnDef, PropVisualKind};
use crate::game::player::PlayerCamera;
use crate::game::state::{AppState, RoomScoped, StartupPhase, VisualMode};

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
                    flicker_torch_lights,
                ),
            );
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ProjectileVisualKind {
    SerpentBolt,
    BaneFireball,
    FrostShard,
    CultistBolt,
    WispEmber,
    BossOrb,
}

/// Central registry supplying materials, 2.5D sprite quads, and low-poly 3D prototypes.
#[derive(Resource)]
pub struct VisualRegistry {
    wall_materials: HashMap<MaterialTag, Handle<StandardMaterial>>,
    sprite_materials: HashMap<PropVisualKind, Handle<StandardMaterial>>,
    enemy_sprite_materials: HashMap<EnemyKind, Handle<StandardMaterial>>,
    projectile_sprite_materials: HashMap<ProjectileVisualKind, Handle<StandardMaterial>>,
    sprite_quad_mesh: Handle<Mesh>,
    weapon_hud_images: HashMap<WeaponId, Handle<Image>>,
    lowpoly_materials: LowPolyMaterials,
    lowpoly_meshes: LowPolyMeshes,
}

struct LowPolyMaterials {
    stone: Handle<StandardMaterial>,
    dark_bronze: Handle<StandardMaterial>,
    ember: Handle<StandardMaterial>,
    blue_crystal: Handle<StandardMaterial>,
    green_crystal: Handle<StandardMaterial>,
    frost_crystal: Handle<StandardMaterial>,
    lightning_glow: Handle<StandardMaterial>,
    spark_gold: Handle<StandardMaterial>,
    rune_glow: Handle<StandardMaterial>,
    enemy_violet: Handle<StandardMaterial>,
    frost_ring: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    dark_wood: Handle<StandardMaterial>,
    leather: Handle<StandardMaterial>,
    crimson: Handle<StandardMaterial>,
}

struct LowPolyMeshes {
    cylinder_pedestal: Handle<Mesh>,
    bowl: Handle<Mesh>,
    flame_crystal: Handle<Mesh>,
    pillar_tall: Handle<Mesh>,
    hood_cone: Handle<Mesh>,
    orb: Handle<Mesh>,
    crystal_shard: Handle<Mesh>,
    portal_arch_bar: Handle<Mesh>,
    portal_field: Handle<Mesh>,
    mace_shaft: Handle<Mesh>,
    mace_head: Handle<Mesh>,
    mace_spike: Handle<Mesh>,
    blade_prism: Handle<Mesh>,
    tome_cover: Handle<Mesh>,
    tome_page: Handle<Mesh>,
    projectile_orb: Handle<Mesh>,
    beam_unit: Handle<Mesh>,
    spark_cube: Handle<Mesh>,
    frost_ring: Handle<Mesh>,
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
        let tex = load_or_generate_texture(
            &asset_server,
            &mut images,
            &format!("assets/overrides/textures/{key}.png"),
            || generate_wall_texture(tag),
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
        let emissive = if tag == MaterialTag::RuneStone {
            LinearRgba::rgb(0.05, 0.14, 0.22)
        } else {
            LinearRgba::BLACK
        };
        wall_materials.insert(
            tag,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                perceptual_roughness: roughness,
                metallic,
                emissive,
                ..default()
            }),
        );
    }

    let mut sprite_materials = HashMap::new();
    for kind in [
        PropVisualKind::Brazier,
        PropVisualKind::StoneRelic,
        PropVisualKind::AcolyteStatue,
        PropVisualKind::ManaCrystalBlue,
        PropVisualKind::ManaCrystalGreen,
        PropVisualKind::PortalFrame,
        PropVisualKind::RuneTargetDummy,
        PropVisualKind::WingSeal,
    ] {
        let key = prop_key(kind);
        let tex = load_or_generate_texture(
            &asset_server,
            &mut images,
            &format!("assets/overrides/sprites/{key}.png"),
            || generate_prop_sprite(kind),
            false,
        );
        let emissive = match kind {
            PropVisualKind::Brazier => LinearRgba::rgb(0.45, 0.18, 0.04),
            PropVisualKind::ManaCrystalBlue => LinearRgba::rgb(0.10, 0.35, 0.75),
            PropVisualKind::ManaCrystalGreen => LinearRgba::rgb(0.10, 0.65, 0.22),
            PropVisualKind::PortalFrame => LinearRgba::rgb(0.18, 0.10, 0.42),
            PropVisualKind::RuneTargetDummy => LinearRgba::rgb(0.35, 0.08, 0.06),
            PropVisualKind::WingSeal => LinearRgba::rgb(1.4, 1.05, 0.22),
            _ => LinearRgba::BLACK,
        };
        sprite_materials.insert(
            kind,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                alpha_mode: AlphaMode::Mask(0.5),
                cull_mode: None,
                unlit: false,
                emissive,
                perceptual_roughness: 0.9,
                ..default()
            }),
        );
    }

    let mut enemy_sprite_materials = HashMap::new();
    for kind in EnemyKind::ALL {
        let key = kind.key();
        let tex = load_or_generate_texture(
            &asset_server,
            &mut images,
            &format!("assets/overrides/sprites/enemy_{key}.png"),
            || generate_enemy_sprite(kind),
            false,
        );
        let emissive = match kind {
            EnemyKind::Acolyte => LinearRgba::rgb(0.28, 0.10, 0.42),
            EnemyKind::GargoyleWisp => LinearRgba::rgb(0.65, 0.22, 0.06),
            EnemyKind::IronGolem => LinearRgba::rgb(0.22, 0.08, 0.06),
            EnemyKind::SanctuaryBoss => LinearRgba::rgb(0.75, 0.16, 0.38),
        };
        enemy_sprite_materials.insert(
            kind,
            materials.add(StandardMaterial {
                base_color_texture: Some(tex),
                alpha_mode: AlphaMode::Mask(0.5),
                cull_mode: None,
                unlit: false,
                emissive,
                perceptual_roughness: 0.85,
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
    ] {
        let tex = images.add(generate_projectile_sprite(kind));
        let emissive = match kind {
            ProjectileVisualKind::SerpentBolt => LinearRgba::rgb(0.25, 0.95, 1.8),
            ProjectileVisualKind::BaneFireball => LinearRgba::rgb(2.1, 0.75, 0.18),
            ProjectileVisualKind::FrostShard => LinearRgba::rgb(0.45, 1.35, 2.2),
            ProjectileVisualKind::CultistBolt => LinearRgba::rgb(1.4, 0.35, 2.2),
            ProjectileVisualKind::WispEmber => LinearRgba::rgb(2.2, 0.65, 0.20),
            ProjectileVisualKind::BossOrb => LinearRgba::rgb(2.4, 0.45, 0.35),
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
    };

    let lowpoly_meshes = LowPolyMeshes {
        cylinder_pedestal: meshes.add(Cylinder::new(0.42, 0.75)),
        bowl: meshes.add(Cylinder::new(0.52, 0.28)),
        flame_crystal: meshes.add(lowpoly_crystal_mesh(0.32)),
        pillar_tall: meshes.add(Cuboid::new(0.55, 1.65, 0.55)),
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
        mace_head: meshes.add(lowpoly_crystal_mesh(0.11)),
        mace_spike: meshes.add(Cone::new(0.035, 0.11)),
        blade_prism: meshes.add(Cuboid::new(0.045, 0.38, 0.09)),
        tome_cover: meshes.add(Cuboid::new(0.20, 0.28, 0.025)),
        tome_page: meshes.add(Cuboid::new(0.17, 0.24, 0.015)),
        projectile_orb: meshes.add(lowpoly_crystal_mesh(0.16)),
        beam_unit: meshes.add(Cuboid::new(0.055, 0.055, 1.0)),
        spark_cube: meshes.add(Cuboid::from_length(0.09)),
        frost_ring: meshes.add(Cylinder::new(1.0, 0.08)),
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

impl VisualRegistry {
    /// Returns the material handle for an architectural `MaterialTag`.
    #[must_use]
    pub fn wall_material(&self, tag: MaterialTag) -> Option<Handle<StandardMaterial>> {
        self.wall_materials.get(&tag).cloned()
    }

    /// Returns the 2D HUD weapon sprite handle for `RetroSprites` mode.
    #[must_use]
    pub fn weapon_hud_image(&self, weapon: WeaponId) -> Handle<Image> {
        self.weapon_hud_images
            .get(&weapon)
            .cloned()
            .unwrap_or_default()
    }

    /// Spawns a prop entity containing both a 2.5D billboard sprite child and a low-poly 3D mesh child.
    pub fn spawn_dual_prop(
        &self,
        commands: &mut Commands,
        def: &PropSpawnDef,
        mode: VisualMode,
    ) -> Entity {
        let base_pos = Vec3::from_array(def.position);
        let sprite_size = prop_sprite_size(def.kind);
        let (sprite_vis, mesh_vis) = mode_visibilities(mode);

        let sprite_material = self
            .sprite_materials
            .get(&def.kind)
            .cloned()
            .unwrap_or_default();

        let sprite_entity = commands
            .spawn((
                Billboard,
                Mesh3d(self.sprite_quad_mesh.clone()),
                MeshMaterial3d(sprite_material),
                Transform::from_xyz(0.0, sprite_size.y * 0.5, 0.0).with_scale(Vec3::new(
                    sprite_size.x,
                    sprite_size.y,
                    1.0,
                )),
                sprite_vis,
            ))
            .id();

        let mesh_entity = self.spawn_lowpoly_prop_subtree(commands, def.kind, mesh_vis);

        commands
            .spawn((
                RoomScoped,
                DualVisual {
                    sprite_entity,
                    mesh_entity,
                },
                Transform::from_translation(base_pos).with_scale(Vec3::splat(def.scale)),
                Visibility::Visible,
            ))
            .add_children(&[sprite_entity, mesh_entity])
            .id()
    }

    /// Spawns the low-poly 3D first-person weapon viewmodel attached to the camera.
    pub fn spawn_viewmodel_3d(
        &self,
        commands: &mut Commands,
        weapon: WeaponId,
        mode: VisualMode,
    ) -> Entity {
        let vis = if mode == VisualMode::LowPoly3d {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

        let root = commands
            .spawn((
                Viewmodel3d,
                Viewmodel3dWeapon(weapon),
                Transform::from_xyz(0.32, -0.34, -0.55).with_rotation(Quat::from_euler(
                    EulerRot::XYZ,
                    -0.45,
                    -0.18,
                    0.16,
                )),
                vis,
            ))
            .id();

        self.populate_viewmodel_3d_children(commands, root, weapon);
        root
    }

    /// Populates child meshes under an existing `Viewmodel3d` root for `weapon`.
    pub fn populate_viewmodel_3d_children(
        &self,
        commands: &mut Commands,
        parent: Entity,
        weapon: WeaponId,
    ) {
        let mut children = Vec::new();
        match weapon {
            WeaponId::IronMace => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_wood.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.0),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_spike.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.26, 0.0)
                                .with_scale(Vec3::new(1.3, 0.8, 1.3)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_head.clone()),
                            MeshMaterial3d(self.lowpoly_materials.steel.clone()),
                            Transform::from_xyz(0.0, 0.36, 0.0),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_spike.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.48, 0.0),
                        ))
                        .id(),
                );
            }
            WeaponId::SerpentStaff => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.02, 0.0)
                                .with_scale(Vec3::new(0.85, 1.25, 0.85)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.hood_cone.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.34, -0.04)
                                .with_rotation(Quat::from_rotation_x(-0.55))
                                .with_scale(Vec3::new(0.24, 0.24, 0.24)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.orb.clone()),
                            MeshMaterial3d(self.lowpoly_materials.blue_crystal.clone()),
                            Transform::from_xyz(0.0, 0.44, -0.06).with_scale(Vec3::splat(0.32)),
                        ))
                        .id(),
                );
            }
            WeaponId::BaneTorch => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_wood.clone()),
                            Transform::from_xyz(0.0, -0.02, 0.0)
                                .with_scale(Vec3::new(1.05, 0.95, 1.05)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.bowl.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.28, 0.0)
                                .with_scale(Vec3::new(0.24, 0.45, 0.24)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.flame_crystal.clone()),
                            MeshMaterial3d(self.lowpoly_materials.ember.clone()),
                            Transform::from_xyz(0.0, 0.42, 0.0)
                                .with_scale(Vec3::new(0.34, 0.52, 0.34)),
                        ))
                        .id(),
                );
            }
            WeaponId::CrystalDagger => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.leather.clone()),
                            Transform::from_xyz(0.0, -0.06, 0.0)
                                .with_scale(Vec3::new(0.85, 0.35, 0.85)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.portal_arch_bar.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.08, 0.0)
                                .with_scale(Vec3::new(0.09, 0.08, 0.12)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.blade_prism.clone()),
                            MeshMaterial3d(self.lowpoly_materials.frost_crystal.clone()),
                            Transform::from_xyz(0.0, 0.29, 0.0),
                        ))
                        .id(),
                );
            }
            WeaponId::FrostShardStaff => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.steel.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.0)
                                .with_scale(Vec3::new(0.8, 1.25, 0.8)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                            MeshMaterial3d(self.lowpoly_materials.frost_crystal.clone()),
                            Transform::from_xyz(-0.06, 0.40, 0.0)
                                .with_rotation(Quat::from_rotation_z(0.28))
                                .with_scale(Vec3::new(0.18, 0.42, 0.18)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                            MeshMaterial3d(self.lowpoly_materials.blue_crystal.clone()),
                            Transform::from_xyz(0.06, 0.42, 0.0)
                                .with_rotation(Quat::from_rotation_z(-0.28))
                                .with_scale(Vec3::new(0.18, 0.44, 0.18)),
                        ))
                        .id(),
                );
            }
            WeaponId::StormGrimoire => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.tome_cover.clone()),
                            MeshMaterial3d(self.lowpoly_materials.leather.clone()),
                            Transform::from_xyz(-0.07, 0.16, 0.0)
                                .with_rotation(Quat::from_rotation_y(0.42)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.tome_cover.clone()),
                            MeshMaterial3d(self.lowpoly_materials.leather.clone()),
                            Transform::from_xyz(0.07, 0.16, 0.0)
                                .with_rotation(Quat::from_rotation_y(-0.42)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.tome_page.clone()),
                            MeshMaterial3d(self.lowpoly_materials.green_crystal.clone()),
                            Transform::from_xyz(0.0, 0.17, 0.03),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                            MeshMaterial3d(self.lowpoly_materials.lightning_glow.clone()),
                            Transform::from_xyz(0.0, 0.34, -0.02)
                                .with_scale(Vec3::new(0.18, 0.32, 0.18)),
                        ))
                        .id(),
                );
            }
        }

        commands.entity(parent).add_children(&children);
    }

    /// Spawns a dual-visual projectile entity (2.5D sprite + low-poly 3D mesh + glow light).
    pub fn spawn_projectile_visual(
        &self,
        commands: &mut Commands,
        weapon: WeaponId,
        position: Vec3,
        mode: VisualMode,
    ) -> Entity {
        let (sprite_vis, mesh_vis) = mode_visibilities(mode);
        let (proj_kind, mesh_mat, light_color, scale) = match weapon {
            WeaponId::BaneTorch => (
                ProjectileVisualKind::BaneFireball,
                self.lowpoly_materials.ember.clone(),
                Color::srgb(1.0, 0.55, 0.16),
                0.56,
            ),
            WeaponId::FrostShardStaff => (
                ProjectileVisualKind::FrostShard,
                self.lowpoly_materials.frost_crystal.clone(),
                Color::srgb(0.45, 0.85, 1.0),
                0.34,
            ),
            _ => (
                ProjectileVisualKind::SerpentBolt,
                self.lowpoly_materials.blue_crystal.clone(),
                Color::srgb(0.25, 0.78, 1.0),
                0.40,
            ),
        };

        let sprite_material = self
            .projectile_sprite_materials
            .get(&proj_kind)
            .cloned()
            .unwrap_or_default();

        let sprite_entity = commands
            .spawn((
                Billboard,
                Mesh3d(self.sprite_quad_mesh.clone()),
                MeshMaterial3d(sprite_material),
                Transform::from_scale(Vec3::splat(scale)),
                sprite_vis,
            ))
            .id();

        let mesh_entity = commands
            .spawn((
                Mesh3d(self.lowpoly_meshes.projectile_orb.clone()),
                MeshMaterial3d(mesh_mat),
                Transform::from_scale(Vec3::splat(scale * 2.1)),
                mesh_vis,
            ))
            .id();

        commands
            .spawn((
                RoomScoped,
                DualVisual {
                    sprite_entity,
                    mesh_entity,
                },
                PointLight {
                    color: light_color,
                    intensity: 45_000.0,
                    range: 6.5,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(position),
                Visibility::Visible,
            ))
            .add_children(&[sprite_entity, mesh_entity])
            .id()
    }

    /// Spawns a glowing transient lightning beam connecting `start` and `end`.
    pub fn spawn_lightning_beam(&self, commands: &mut Commands, start: Vec3, end: Vec3) -> Entity {
        let delta = end - start;
        let dist = delta.length().max(0.05);
        let mid = (start + end) * 0.5;
        let up = if delta.normalize_or_zero().y.abs() > 0.95 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let transform = Transform::from_translation(mid)
            .looking_at(end, up)
            .with_scale(Vec3::new(1.0, 1.0, dist));

        commands
            .spawn((
                RoomScoped,
                Mesh3d(self.lowpoly_meshes.beam_unit.clone()),
                MeshMaterial3d(self.lowpoly_materials.lightning_glow.clone()),
                transform,
            ))
            .id()
    }

    /// Spawns a single glowing impact spark cube at `position`.
    pub fn spawn_spark_cube(
        &self,
        commands: &mut Commands,
        position: Vec3,
        weapon: WeaponId,
    ) -> Entity {
        let material = match weapon {
            WeaponId::BaneTorch => self.lowpoly_materials.ember.clone(),
            WeaponId::FrostShardStaff => self.lowpoly_materials.frost_crystal.clone(),
            WeaponId::SerpentStaff => self.lowpoly_materials.blue_crystal.clone(),
            WeaponId::StormGrimoire => self.lowpoly_materials.lightning_glow.clone(),
            WeaponId::CrystalDagger => self.lowpoly_materials.rune_glow.clone(),
            WeaponId::IronMace => self.lowpoly_materials.spark_gold.clone(),
        };

        commands
            .spawn((
                RoomScoped,
                Mesh3d(self.lowpoly_meshes.spark_cube.clone()),
                MeshMaterial3d(material),
                Transform::from_translation(position),
            ))
            .id()
    }

    /// Spawns a dual-visual enemy entity (2.5D billboard sprite + low-poly 3D mesh).
    pub fn spawn_dual_enemy(
        &self,
        commands: &mut Commands,
        def: &EnemySpawnDef,
        mode: VisualMode,
    ) -> Entity {
        let base_pos = Vec3::from_array(def.position);
        let sprite_size = enemy_sprite_size(def.kind);
        let (sprite_vis, mesh_vis) = mode_visibilities(mode);

        let sprite_material = self
            .enemy_sprite_materials
            .get(&def.kind)
            .cloned()
            .unwrap_or_default();

        let sprite_entity = commands
            .spawn((
                Billboard,
                Mesh3d(self.sprite_quad_mesh.clone()),
                MeshMaterial3d(sprite_material),
                Transform::from_xyz(0.0, sprite_size.y * 0.5, 0.0).with_scale(Vec3::new(
                    sprite_size.x,
                    sprite_size.y,
                    1.0,
                )),
                sprite_vis,
            ))
            .id();

        let mesh_entity = self.spawn_lowpoly_enemy_subtree(commands, def.kind, mesh_vis);

        commands
            .spawn((
                RoomScoped,
                DualVisual {
                    sprite_entity,
                    mesh_entity,
                },
                Transform::from_translation(base_pos),
                Visibility::Visible,
            ))
            .add_children(&[sprite_entity, mesh_entity])
            .id()
    }

    /// Spawns a dual-visual hostile projectile entity for ranged enemy attacks.
    pub fn spawn_enemy_projectile_visual(
        &self,
        commands: &mut Commands,
        kind: EnemyKind,
        position: Vec3,
        mode: VisualMode,
    ) -> Entity {
        let (sprite_vis, mesh_vis) = mode_visibilities(mode);
        let (proj_kind, mesh_mat, light_color, scale) = match kind {
            EnemyKind::GargoyleWisp => (
                ProjectileVisualKind::WispEmber,
                self.lowpoly_materials.ember.clone(),
                Color::srgb(1.0, 0.45, 0.14),
                0.38,
            ),
            EnemyKind::SanctuaryBoss => (
                ProjectileVisualKind::BossOrb,
                self.lowpoly_materials.crimson.clone(),
                Color::srgb(1.0, 0.28, 0.24),
                0.52,
            ),
            _ => (
                ProjectileVisualKind::CultistBolt,
                self.lowpoly_materials.enemy_violet.clone(),
                Color::srgb(0.68, 0.28, 1.0),
                0.42,
            ),
        };

        let sprite_material = self
            .projectile_sprite_materials
            .get(&proj_kind)
            .cloned()
            .unwrap_or_default();

        let sprite_entity = commands
            .spawn((
                Billboard,
                Mesh3d(self.sprite_quad_mesh.clone()),
                MeshMaterial3d(sprite_material),
                Transform::from_scale(Vec3::splat(scale)),
                sprite_vis,
            ))
            .id();

        let mesh_entity = commands
            .spawn((
                Mesh3d(self.lowpoly_meshes.projectile_orb.clone()),
                MeshMaterial3d(mesh_mat),
                Transform::from_scale(Vec3::splat(scale * 2.1)),
                mesh_vis,
            ))
            .id();

        commands
            .spawn((
                RoomScoped,
                DualVisual {
                    sprite_entity,
                    mesh_entity,
                },
                PointLight {
                    color: light_color,
                    intensity: 38_000.0,
                    range: 6.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(position),
                Visibility::Visible,
            ))
            .add_children(&[sprite_entity, mesh_entity])
            .id()
    }

    /// Spawns an expanding icy disc mesh for the *Frost-Urne* blast effect.
    pub fn spawn_frost_nova_ring(&self, commands: &mut Commands, position: Vec3) -> Entity {
        commands
            .spawn((
                RoomScoped,
                Mesh3d(self.lowpoly_meshes.frost_ring.clone()),
                MeshMaterial3d(self.lowpoly_materials.frost_ring.clone()),
                Transform::from_translation(position + Vec3::new(0.0, 0.08, 0.0))
                    .with_scale(Vec3::new(0.5, 1.0, 0.5)),
            ))
            .id()
    }

    fn spawn_lowpoly_enemy_subtree(
        &self,
        commands: &mut Commands,
        kind: EnemyKind,
        visibility: Visibility,
    ) -> Entity {
        let root = commands.spawn((Transform::default(), visibility)).id();

        match kind {
            EnemyKind::Acolyte => {
                let robe = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.leather.clone()),
                        Transform::from_xyz(0.0, 0.78, 0.0).with_scale(Vec3::new(0.95, 0.85, 0.75)),
                    ))
                    .id();
                let sigil = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.orb.clone()),
                        MeshMaterial3d(self.lowpoly_materials.enemy_violet.clone()),
                        Transform::from_xyz(0.0, 1.15, 0.0).with_scale(Vec3::splat(0.75)),
                    ))
                    .id();
                let hood = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.hood_cone.clone()),
                        MeshMaterial3d(self.lowpoly_materials.enemy_violet.clone()),
                        Transform::from_xyz(0.0, 1.66, 0.0).with_scale(Vec3::splat(0.88)),
                    ))
                    .id();
                commands.entity(root).add_children(&[robe, sigil, hood]);
            }
            EnemyKind::GargoyleWisp => {
                let core = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.flame_crystal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.ember.clone()),
                        Transform::from_xyz(0.0, 0.70, 0.0).with_scale(Vec3::new(1.0, 1.35, 1.0)),
                    ))
                    .id();
                let left_wing = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.blade_prism.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(-0.34, 0.76, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.65))
                            .with_scale(Vec3::new(2.2, 1.3, 1.4)),
                    ))
                    .id();
                let right_wing = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.blade_prism.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(0.34, 0.76, 0.0)
                            .with_rotation(Quat::from_rotation_z(-0.65))
                            .with_scale(Vec3::new(2.2, 1.3, 1.4)),
                    ))
                    .id();
                commands
                    .entity(root)
                    .add_children(&[core, left_wing, right_wing]);
            }
            EnemyKind::IronGolem => {
                let legs = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.cylinder_pedestal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.steel.clone()),
                        Transform::from_xyz(0.0, 0.50, 0.0).with_scale(Vec3::new(1.25, 1.3, 1.15)),
                    ))
                    .id();
                let torso = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.steel.clone()),
                        Transform::from_xyz(0.0, 1.42, 0.0).with_scale(Vec3::new(1.8, 0.72, 1.3)),
                    ))
                    .id();
                let core = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.orb.clone()),
                        MeshMaterial3d(self.lowpoly_materials.crimson.clone()),
                        Transform::from_xyz(0.0, 1.48, 0.0).with_scale(Vec3::splat(1.25)),
                    ))
                    .id();
                let helm = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.portal_arch_bar.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 2.20, 0.0).with_scale(Vec3::new(0.28, 0.85, 0.85)),
                    ))
                    .id();
                commands
                    .entity(root)
                    .add_children(&[legs, torso, core, helm]);
            }
            EnemyKind::SanctuaryBoss => {
                let plinth = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.cylinder_pedestal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 0.52, 0.0).with_scale(Vec3::new(1.5, 1.4, 1.35)),
                    ))
                    .id();
                let torso = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.leather.clone()),
                        Transform::from_xyz(0.0, 1.62, 0.0).with_scale(Vec3::new(2.2, 0.92, 1.5)),
                    ))
                    .id();
                let core = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.orb.clone()),
                        MeshMaterial3d(self.lowpoly_materials.crimson.clone()),
                        Transform::from_xyz(0.0, 1.68, 0.0).with_scale(Vec3::splat(1.55)),
                    ))
                    .id();
                let left_pauldron = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.hood_cone.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(-0.78, 2.28, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.45))
                            .with_scale(Vec3::splat(0.75)),
                    ))
                    .id();
                let right_pauldron = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.hood_cone.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.78, 2.28, 0.0)
                            .with_rotation(Quat::from_rotation_z(-0.45))
                            .with_scale(Vec3::splat(0.75)),
                    ))
                    .id();
                let crown = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.flame_crystal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.enemy_violet.clone()),
                        Transform::from_xyz(0.0, 2.66, 0.0).with_scale(Vec3::new(1.2, 1.45, 1.2)),
                    ))
                    .id();
                commands.entity(root).add_children(&[
                    plinth,
                    torso,
                    core,
                    left_pauldron,
                    right_pauldron,
                    crown,
                ]);
            }
        }

        root
    }

    fn spawn_lowpoly_prop_subtree(
        &self,
        commands: &mut Commands,
        kind: PropVisualKind,
        visibility: Visibility,
    ) -> Entity {
        let root = commands.spawn((Transform::default(), visibility)).id();

        match kind {
            PropVisualKind::Brazier => {
                let ped = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.cylinder_pedestal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(0.0, 0.375, 0.0),
                    ))
                    .id();
                let bowl = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.bowl.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 0.86, 0.0),
                    ))
                    .id();
                let flame = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.flame_crystal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.ember.clone()),
                        Transform::from_xyz(0.0, 1.24, 0.0).with_scale(Vec3::new(0.85, 1.45, 0.85)),
                    ))
                    .id();
                commands.entity(root).add_children(&[ped, bowl, flame]);
            }
            PropVisualKind::StoneRelic => {
                let ped = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.cylinder_pedestal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 0.25, 0.0).with_scale(Vec3::new(0.85, 0.65, 0.85)),
                    ))
                    .id();
                let orb = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.orb.clone()),
                        MeshMaterial3d(self.lowpoly_materials.ember.clone()),
                        Transform::from_xyz(0.0, 0.92, 0.0),
                    ))
                    .id();
                commands.entity(root).add_children(&[ped, orb]);
            }
            PropVisualKind::AcolyteStatue => {
                let base = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.cylinder_pedestal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(0.0, 0.375, 0.0),
                    ))
                    .id();
                let body = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(0.0, 1.45, 0.0).with_scale(Vec3::new(0.9, 0.8, 0.8)),
                    ))
                    .id();
                let hood = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.hood_cone.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 2.38, 0.0),
                    ))
                    .id();
                commands.entity(root).add_children(&[base, body, hood]);
            }
            PropVisualKind::ManaCrystalBlue => {
                let shard = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                        MeshMaterial3d(self.lowpoly_materials.blue_crystal.clone()),
                        Transform::from_xyz(0.0, 0.72, 0.0).with_scale(Vec3::new(0.7, 1.65, 0.7)),
                    ))
                    .id();
                commands.entity(root).add_child(shard);
            }
            PropVisualKind::ManaCrystalGreen => {
                let shard = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                        MeshMaterial3d(self.lowpoly_materials.green_crystal.clone()),
                        Transform::from_xyz(0.0, 0.72, 0.0).with_scale(Vec3::new(0.7, 1.65, 0.7)),
                    ))
                    .id();
                commands.entity(root).add_child(shard);
            }
            PropVisualKind::PortalFrame => {
                let left = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(-0.92, 1.35, 0.0)
                            .with_scale(Vec3::new(0.8, 1.65, 0.85)),
                    ))
                    .id();
                let right = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(0.92, 1.35, 0.0).with_scale(Vec3::new(0.8, 1.65, 0.85)),
                    ))
                    .id();
                let lintel = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.portal_arch_bar.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 2.8, 0.0),
                    ))
                    .id();
                let field = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.portal_field.clone()),
                        MeshMaterial3d(self.lowpoly_materials.rune_glow.clone()),
                        Transform::from_xyz(0.0, 1.32, 0.0),
                    ))
                    .id();
                commands
                    .entity(root)
                    .add_children(&[left, right, lintel, field]);
            }
            PropVisualKind::RuneTargetDummy => {
                let base = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.cylinder_pedestal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.stone.clone()),
                        Transform::from_xyz(0.0, 0.25, 0.0).with_scale(Vec3::new(0.9, 0.65, 0.9)),
                    ))
                    .id();
                let post = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.pillar_tall.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 1.15, 0.0).with_scale(Vec3::new(0.85, 0.72, 0.65)),
                    ))
                    .id();
                let core = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.orb.clone()),
                        MeshMaterial3d(self.lowpoly_materials.crimson.clone()),
                        Transform::from_xyz(0.0, 1.26, 0.0).with_scale(Vec3::new(1.0, 1.0, 0.95)),
                    ))
                    .id();
                let hood = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.hood_cone.clone()),
                        MeshMaterial3d(self.lowpoly_materials.leather.clone()),
                        Transform::from_xyz(0.0, 1.98, 0.0).with_scale(Vec3::splat(0.95)),
                    ))
                    .id();
                commands
                    .entity(root)
                    .add_children(&[base, post, core, hood]);
            }
            PropVisualKind::WingSeal => {
                let pedestal = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.bowl.clone()),
                        MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                        Transform::from_xyz(0.0, 0.42, 0.0).with_scale(Vec3::new(0.85, 0.7, 0.85)),
                    ))
                    .id();
                let core = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.flame_crystal.clone()),
                        MeshMaterial3d(self.lowpoly_materials.spark_gold.clone()),
                        Transform::from_xyz(0.0, 0.96, 0.0).with_scale(Vec3::new(1.15, 1.65, 1.15)),
                    ))
                    .id();
                let halo = commands
                    .spawn((
                        Mesh3d(self.lowpoly_meshes.orb.clone()),
                        MeshMaterial3d(self.lowpoly_materials.rune_glow.clone()),
                        Transform::from_xyz(0.0, 0.96, 0.0).with_scale(Vec3::splat(1.35)),
                    ))
                    .id();
                commands.entity(root).add_children(&[pedestal, core, halo]);
            }
        }

        root
    }
}

fn mode_visibilities(mode: VisualMode) -> (Visibility, Visibility) {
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

fn update_billboards(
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

fn load_or_generate_texture(
    asset_server: &AssetServer,
    images: &mut Assets<Image>,
    override_path: &str,
    generator: impl FnOnce() -> Image,
    repeat: bool,
) -> Handle<Image> {
    let manifest_override = Path::new(env!("CARGO_MANIFEST_DIR")).join(override_path);
    if Path::new(override_path).exists() || manifest_override.exists() {
        let relative = override_path
            .strip_prefix("assets/")
            .unwrap_or(override_path);
        return asset_server
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.sampler = pixel_sampler(repeat);
            })
            .load(relative.to_string());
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
    }
}

fn prop_sprite_size(kind: PropVisualKind) -> Vec2 {
    match kind {
        PropVisualKind::Brazier => Vec2::new(1.15, 1.65),
        PropVisualKind::StoneRelic => Vec2::new(1.0, 1.3),
        PropVisualKind::AcolyteStatue => Vec2::new(1.3, 2.65),
        PropVisualKind::ManaCrystalBlue | PropVisualKind::ManaCrystalGreen => Vec2::new(0.85, 1.3),
        PropVisualKind::PortalFrame => Vec2::new(2.4, 3.1),
        PropVisualKind::RuneTargetDummy => Vec2::new(1.25, 2.2),
        PropVisualKind::WingSeal => Vec2::new(1.05, 1.35),
    }
}

fn enemy_sprite_size(kind: EnemyKind) -> Vec2 {
    match kind {
        EnemyKind::Acolyte => Vec2::new(1.15, 1.95),
        EnemyKind::GargoyleWisp => Vec2::new(1.15, 1.35),
        EnemyKind::IronGolem => Vec2::new(1.65, 2.45),
        EnemyKind::SanctuaryBoss => Vec2::new(2.2, 3.0),
    }
}

fn new_rgba_image(width: u32, height: u32, data: Vec<u8>) -> Image {
    Image::new(
        bevy::render::render_resource::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

fn lowpoly_crystal_mesh(radius: f32) -> Mesh {
    Sphere::new(radius)
        .mesh()
        .ico(0)
        .unwrap_or_else(|_| Cuboid::from_length(radius * 1.4).mesh().build())
}

fn hash_px(x: u32, y: u32, seed: u32) -> u32 {
    let mut v = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    v ^ (v >> 16)
}

fn generate_wall_texture(tag: MaterialTag) -> Image {
    let size = 32_u32;
    let mut data = vec![0_u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let noise = (hash_px(x, y, tag as u32 + 7) % 21) as i16 - 10;
            let mut rgb: [i16; 3] = match tag {
                MaterialTag::CathedralStone => {
                    let row = y / 8;
                    let offset = if row % 2 == 0 { 0 } else { 8 };
                    let mortar = y % 8 == 0 || (x + offset) % 16 == 0;
                    if mortar {
                        [34, 33, 38]
                    } else {
                        [78, 76, 86]
                    }
                }
                MaterialTag::CryptFloor => {
                    let mortar = x % 8 == 0 || y % 8 == 0;
                    let checker = ((x / 8) + (y / 8)) % 2 == 0;
                    if mortar {
                        [24, 22, 28]
                    } else if checker {
                        [56, 52, 60]
                    } else {
                        [46, 44, 52]
                    }
                }
                MaterialTag::DarkWood => {
                    let plank = x % 8 == 0;
                    let grain = (hash_px(x, y / 4, 99) % 12) as i16 - 6;
                    if plank {
                        [28, 18, 12]
                    } else {
                        [62 + grain, 40 + grain / 2, 24]
                    }
                }
                MaterialTag::MossyBrick => {
                    let row = y / 8;
                    let offset = if row % 2 == 0 { 0 } else { 8 };
                    let mortar = y % 8 == 0 || (x + offset) % 16 == 0;
                    let moss = hash_px(x / 2, y / 2, 42).is_multiple_of(7);
                    if mortar {
                        [24, 28, 24]
                    } else if moss {
                        [46, 82, 44]
                    } else {
                        [68, 72, 66]
                    }
                }
                MaterialTag::BronzeTrim => {
                    let rivet = (x == 4 || x == 27) && (y == 4 || y == 27);
                    let border = !(2..=29).contains(&x) || !(2..=29).contains(&y);
                    if rivet {
                        [180, 140, 74]
                    } else if border {
                        [92, 64, 30]
                    } else {
                        [134, 96, 46]
                    }
                }
                MaterialTag::RuneStone => {
                    let rune = ((x == 15 || x == 16) && (6..26).contains(&y))
                        || ((y == 11 || y == 12) && (9..23).contains(&x))
                        || ((y == 20 || y == 21) && (11..21).contains(&x));
                    if rune {
                        [72, 165, 225]
                    } else {
                        [44, 46, 58]
                    }
                }
                MaterialTag::Obsidian => {
                    let sheen = (x + y) % 11 == 0;
                    if sheen {
                        [46, 38, 60]
                    } else {
                        [26, 22, 34]
                    }
                }
            };

            for c in &mut rgb {
                *c = (*c + noise).clamp(0, 255);
            }

            let idx = ((y * size + x) * 4) as usize;
            data[idx] = rgb[0] as u8;
            data[idx + 1] = rgb[1] as u8;
            data[idx + 2] = rgb[2] as u8;
            data[idx + 3] = 255;
        }
    }

    new_rgba_image(size, size, data)
}

fn put_px(data: &mut [u8], size: u32, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
        return;
    }
    let idx = ((y as u32 * size + x as u32) * 4) as usize;
    data[idx..idx + 4].copy_from_slice(&rgba);
}

fn fill_rect(data: &mut [u8], size: u32, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            put_px(data, size, x, y, rgba);
        }
    }
}

fn generate_prop_sprite(kind: PropVisualKind) -> Image {
    let size = 32_u32;
    let mut data = vec![0_u8; (size * size * 4) as usize];

    match kind {
        PropVisualKind::Brazier => {
            fill_rect(&mut data, size, 11, 18, 20, 30, [92, 88, 98, 255]);
            fill_rect(&mut data, size, 13, 19, 18, 29, [118, 114, 126, 255]);
            fill_rect(&mut data, size, 7, 13, 24, 17, [132, 92, 42, 255]);
            fill_rect(&mut data, size, 9, 14, 22, 16, [168, 122, 58, 255]);
            fill_rect(&mut data, size, 10, 6, 21, 12, [235, 92, 20, 255]);
            fill_rect(&mut data, size, 12, 3, 19, 11, [255, 168, 36, 255]);
            fill_rect(&mut data, size, 14, 5, 17, 11, [255, 238, 140, 255]);
        }
        PropVisualKind::StoneRelic => {
            fill_rect(&mut data, size, 11, 20, 20, 30, [112, 82, 42, 255]);
            fill_rect(&mut data, size, 9, 18, 22, 20, [156, 116, 56, 255]);
            fill_rect(&mut data, size, 11, 7, 20, 15, [215, 105, 30, 255]);
            fill_rect(&mut data, size, 13, 9, 18, 13, [255, 210, 110, 255]);
        }
        PropVisualKind::AcolyteStatue => {
            fill_rect(&mut data, size, 8, 25, 23, 30, [74, 74, 84, 255]);
            fill_rect(&mut data, size, 10, 11, 21, 24, [104, 104, 116, 255]);
            fill_rect(&mut data, size, 12, 12, 19, 23, [128, 128, 140, 255]);
            fill_rect(&mut data, size, 11, 4, 20, 11, [92, 74, 54, 255]);
            fill_rect(&mut data, size, 13, 6, 18, 10, [30, 26, 36, 255]);
            put_px(&mut data, size, 14, 8, [235, 165, 60, 255]);
            put_px(&mut data, size, 17, 8, [235, 165, 60, 255]);
        }
        PropVisualKind::ManaCrystalBlue | PropVisualKind::ManaCrystalGreen => {
            let (outer, inner, core) = if kind == PropVisualKind::ManaCrystalBlue {
                (
                    [32, 110, 215, 255],
                    [82, 185, 255, 255],
                    [205, 242, 255, 255],
                )
            } else {
                (
                    [28, 155, 65, 255],
                    [78, 235, 115, 255],
                    [210, 255, 220, 255],
                )
            };
            for y in 4..=27 {
                let half_w = if y < 14 {
                    ((y - 3) / 2).min(5)
                } else {
                    ((28 - y) / 2).min(5)
                };
                fill_rect(&mut data, size, 16 - half_w, y, 15 + half_w, y, outer);
                if half_w >= 2 {
                    fill_rect(&mut data, size, 17 - half_w, y, 14 + half_w, y, inner);
                }
                if half_w >= 3 && (10..=20).contains(&y) {
                    fill_rect(&mut data, size, 15, y, 16, y, core);
                }
            }
        }
        PropVisualKind::PortalFrame => {
            fill_rect(&mut data, size, 4, 4, 9, 30, [92, 92, 106, 255]);
            fill_rect(&mut data, size, 22, 4, 27, 30, [92, 92, 106, 255]);
            fill_rect(&mut data, size, 3, 2, 28, 6, [145, 105, 52, 255]);
            for y in 7..=30_i32 {
                for x in 10..=21_i32 {
                    let ripple = ((x + y) % 4 == 0) || ((x - 15).abs() <= 2);
                    let col = if ripple {
                        [165, 105, 255, 235]
                    } else {
                        [95, 48, 195, 210]
                    };
                    put_px(&mut data, size, x, y, col);
                }
            }
        }
        PropVisualKind::RuneTargetDummy => {
            // Stone base & iron armor torso
            fill_rect(&mut data, size, 9, 25, 22, 30, [70, 68, 78, 255]);
            fill_rect(&mut data, size, 13, 20, 18, 25, [96, 68, 36, 255]);
            fill_rect(&mut data, size, 9, 11, 22, 20, [118, 86, 46, 255]);
            fill_rect(&mut data, size, 6, 12, 25, 15, [86, 86, 98, 255]);
            // Glowing crimson/gold rune target bullseye on chest
            fill_rect(&mut data, size, 12, 13, 19, 18, [185, 36, 36, 255]);
            fill_rect(&mut data, size, 14, 14, 17, 17, [255, 196, 72, 255]);
            // Hooded helm + red eyes
            fill_rect(&mut data, size, 11, 4, 20, 11, [68, 42, 48, 255]);
            fill_rect(&mut data, size, 13, 6, 18, 10, [24, 18, 28, 255]);
            put_px(&mut data, size, 14, 8, [255, 80, 60, 255]);
            put_px(&mut data, size, 17, 8, [255, 80, 60, 255]);
        }
        PropVisualKind::WingSeal => {
            // Radiant gold/violet runic medallion
            fill_rect(&mut data, size, 8, 8, 23, 23, [158, 112, 36, 255]);
            fill_rect(&mut data, size, 10, 6, 21, 25, [225, 176, 58, 255]);
            fill_rect(&mut data, size, 6, 10, 25, 21, [225, 176, 58, 255]);
            fill_rect(&mut data, size, 11, 11, 20, 20, [138, 68, 215, 255]);
            fill_rect(&mut data, size, 14, 10, 17, 21, [255, 240, 145, 255]);
            fill_rect(&mut data, size, 11, 14, 20, 17, [255, 240, 145, 255]);
        }
    }

    new_rgba_image(size, size, data)
}

fn generate_enemy_sprite(kind: EnemyKind) -> Image {
    let size = 32_u32;
    let mut data = vec![0_u8; (size * size * 4) as usize];

    match kind {
        EnemyKind::Acolyte => {
            // Hooded dark violet cultist with glowing eyes and arcane chest rune
            fill_rect(&mut data, size, 9, 13, 22, 30, [56, 30, 74, 255]);
            fill_rect(&mut data, size, 11, 14, 20, 29, [78, 42, 102, 255]);
            fill_rect(&mut data, size, 13, 16, 18, 21, [195, 95, 255, 255]);
            fill_rect(&mut data, size, 11, 4, 20, 13, [46, 24, 62, 255]);
            fill_rect(&mut data, size, 13, 7, 18, 11, [22, 12, 28, 255]);
            put_px(&mut data, size, 14, 9, [235, 120, 255, 255]);
            put_px(&mut data, size, 17, 9, [235, 120, 255, 255]);
        }
        EnemyKind::GargoyleWisp => {
            // Winged flaming gargoyle-wisp silhouette
            fill_rect(&mut data, size, 3, 8, 10, 17, [82, 78, 92, 255]);
            fill_rect(&mut data, size, 21, 8, 28, 17, [82, 78, 92, 255]);
            fill_rect(&mut data, size, 11, 9, 20, 22, [225, 76, 22, 255]);
            fill_rect(&mut data, size, 13, 7, 18, 19, [255, 165, 42, 255]);
            fill_rect(&mut data, size, 14, 11, 17, 15, [255, 240, 155, 255]);
            put_px(&mut data, size, 13, 9, [255, 255, 220, 255]);
            put_px(&mut data, size, 18, 9, [255, 255, 220, 255]);
        }
        EnemyKind::IronGolem => {
            // Hulking iron/bronze construct with glowing crimson core
            fill_rect(&mut data, size, 7, 22, 13, 30, [92, 98, 110, 255]);
            fill_rect(&mut data, size, 18, 22, 24, 30, [92, 98, 110, 255]);
            fill_rect(&mut data, size, 5, 9, 26, 22, [118, 124, 138, 255]);
            fill_rect(&mut data, size, 8, 10, 23, 20, [146, 152, 166, 255]);
            fill_rect(&mut data, size, 12, 12, 19, 18, [220, 48, 42, 255]);
            fill_rect(&mut data, size, 14, 14, 17, 16, [255, 195, 90, 255]);
            fill_rect(&mut data, size, 11, 3, 20, 9, [145, 104, 48, 255]);
            put_px(&mut data, size, 13, 6, [255, 75, 60, 255]);
            put_px(&mut data, size, 18, 6, [255, 75, 60, 255]);
        }
        EnemyKind::SanctuaryBoss => {
            // Towering horned obsidian-gold arch-warlock with glowing crown & crimson-violet core
            fill_rect(&mut data, size, 6, 10, 25, 30, [36, 24, 48, 255]);
            fill_rect(&mut data, size, 9, 11, 22, 29, [62, 34, 78, 255]);
            fill_rect(&mut data, size, 3, 9, 8, 16, [156, 112, 46, 255]);
            fill_rect(&mut data, size, 23, 9, 28, 16, [156, 112, 46, 255]);
            fill_rect(&mut data, size, 12, 13, 19, 20, [215, 42, 58, 255]);
            fill_rect(&mut data, size, 14, 15, 17, 18, [255, 205, 95, 255]);
            // Horned crown
            fill_rect(&mut data, size, 9, 1, 11, 6, [215, 165, 58, 255]);
            fill_rect(&mut data, size, 20, 1, 22, 6, [215, 165, 58, 255]);
            fill_rect(&mut data, size, 11, 3, 20, 10, [48, 28, 62, 255]);
            put_px(&mut data, size, 13, 7, [255, 90, 80, 255]);
            put_px(&mut data, size, 18, 7, [255, 90, 80, 255]);
        }
    }

    new_rgba_image(size, size, data)
}

fn generate_projectile_sprite(kind: ProjectileVisualKind) -> Image {
    let size = 16_u32;
    let mut data = vec![0_u8; (size * size * 4) as usize];
    let (outer, inner, core) = match kind {
        ProjectileVisualKind::SerpentBolt => (
            [24, 145, 225, 230],
            [95, 225, 255, 255],
            [225, 255, 255, 255],
        ),
        ProjectileVisualKind::BaneFireball => (
            [215, 65, 15, 235],
            [255, 165, 38, 255],
            [255, 245, 175, 255],
        ),
        ProjectileVisualKind::FrostShard => (
            [60, 175, 245, 235],
            [155, 235, 255, 255],
            [240, 255, 255, 255],
        ),
        ProjectileVisualKind::CultistBolt => (
            [115, 36, 185, 235],
            [195, 90, 255, 255],
            [248, 215, 255, 255],
        ),
        ProjectileVisualKind::WispEmber => (
            [205, 58, 18, 235],
            [255, 145, 42, 255],
            [255, 236, 155, 255],
        ),
        ProjectileVisualKind::BossOrb => (
            [195, 28, 46, 245],
            [255, 135, 42, 255],
            [255, 242, 165, 255],
        ),
    };

    for y in 2..=13_i32 {
        for x in 2..=13_i32 {
            let dx = x - 7;
            let dy = y - 7;
            let d2 = dx * dx + dy * dy;
            if d2 <= 25 {
                let col = if d2 <= 4 {
                    core
                } else if d2 <= 12 {
                    inner
                } else {
                    outer
                };
                put_px(&mut data, size, x, y, col);
            }
        }
    }

    new_rgba_image(size, size, data)
}

fn generate_weapon_hud_sprite(weapon: WeaponId) -> Image {
    let size = 64_u32;
    let mut data = vec![0_u8; (size * size * 4) as usize];

    match weapon {
        WeaponId::IronMace => {
            for y in 26..=63 {
                let cx = 32 + ((y - 26) / 6);
                fill_rect(&mut data, size, cx - 3, y, cx + 3, y, [78, 46, 24, 255]);
                fill_rect(&mut data, size, cx - 1, y, cx + 1, y, [108, 68, 36, 255]);
            }
            fill_rect(&mut data, size, 27, 23, 37, 28, [164, 120, 52, 255]);
            fill_rect(&mut data, size, 22, 8, 42, 23, [120, 128, 142, 255]);
            fill_rect(&mut data, size, 26, 6, 38, 24, [166, 174, 190, 255]);
            fill_rect(&mut data, size, 30, 2, 34, 6, [196, 152, 72, 255]);
            fill_rect(&mut data, size, 17, 13, 21, 17, [182, 188, 202, 255]);
            fill_rect(&mut data, size, 43, 13, 47, 17, [182, 188, 202, 255]);
        }
        WeaponId::SerpentStaff => {
            for y in 20..=63 {
                let cx = 32 + ((y - 20) / 7);
                fill_rect(&mut data, size, cx - 2, y, cx + 2, y, [118, 86, 40, 255]);
                fill_rect(&mut data, size, cx - 1, y, cx + 1, y, [166, 124, 58, 255]);
            }
            // Twin serpent horns framing an arcane blue orb
            fill_rect(&mut data, size, 22, 8, 26, 22, [142, 102, 46, 255]);
            fill_rect(&mut data, size, 38, 8, 42, 22, [142, 102, 46, 255]);
            fill_rect(&mut data, size, 26, 9, 38, 19, [36, 145, 235, 255]);
            fill_rect(&mut data, size, 29, 11, 35, 17, [130, 235, 255, 255]);
        }
        WeaponId::BaneTorch => {
            for y in 24..=63 {
                let cx = 32 + ((y - 24) / 7);
                fill_rect(&mut data, size, cx - 3, y, cx + 3, y, [72, 42, 22, 255]);
            }
            fill_rect(&mut data, size, 23, 18, 41, 25, [128, 92, 42, 255]);
            fill_rect(&mut data, size, 25, 19, 39, 23, [172, 126, 56, 255]);
            fill_rect(&mut data, size, 24, 6, 40, 18, [230, 72, 20, 255]);
            fill_rect(&mut data, size, 27, 3, 37, 16, [255, 168, 36, 255]);
            fill_rect(&mut data, size, 30, 7, 34, 15, [255, 244, 160, 255]);
        }
        WeaponId::CrystalDagger => {
            for y in 34..=63 {
                let cx = 32 + ((y - 34) / 6);
                fill_rect(&mut data, size, cx - 2, y, cx + 2, y, [62, 34, 48, 255]);
            }
            fill_rect(&mut data, size, 22, 31, 42, 35, [168, 124, 54, 255]);
            for y in 7..=31 {
                let half_w = ((y - 5) / 4).clamp(1, 6);
                fill_rect(
                    &mut data,
                    size,
                    32 - half_w,
                    y,
                    32 + half_w,
                    y,
                    [72, 180, 245, 255],
                );
                fill_rect(&mut data, size, 31, y, 33, y, [210, 250, 255, 255]);
            }
        }
        WeaponId::FrostShardStaff => {
            for y in 22..=63 {
                let cx = 32 + ((y - 22) / 7);
                fill_rect(&mut data, size, cx - 2, y, cx + 2, y, [110, 120, 138, 255]);
                fill_rect(&mut data, size, cx, y, cx + 1, y, [162, 174, 196, 255]);
            }
            fill_rect(&mut data, size, 21, 9, 26, 23, [95, 205, 255, 255]);
            fill_rect(&mut data, size, 38, 9, 43, 23, [95, 205, 255, 255]);
            fill_rect(&mut data, size, 29, 4, 35, 21, [195, 245, 255, 255]);
        }
        WeaponId::StormGrimoire => {
            // Open tome held in lower foreground with glowing emerald lightning runes
            fill_rect(&mut data, size, 12, 28, 52, 58, [58, 30, 44, 255]);
            fill_rect(&mut data, size, 15, 31, 31, 55, [215, 204, 176, 255]);
            fill_rect(&mut data, size, 33, 31, 49, 55, [202, 190, 162, 255]);
            fill_rect(&mut data, size, 31, 29, 33, 57, [142, 102, 42, 255]);
            // Glowing green rune glyph hovering above pages
            fill_rect(&mut data, size, 25, 13, 39, 25, [35, 185, 92, 255]);
            fill_rect(&mut data, size, 29, 8, 35, 29, [130, 255, 170, 255]);
            fill_rect(&mut data, size, 18, 36, 28, 39, [48, 195, 102, 255]);
            fill_rect(&mut data, size, 36, 42, 46, 45, [48, 195, 102, 255]);
        }
    }

    new_rgba_image(size, size, data)
}
