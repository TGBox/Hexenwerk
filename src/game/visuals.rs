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
    AcidFlask,
    ShadowBolt,
    HexSpore,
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
    shadow_cloth: Handle<StandardMaterial>,
    void_black: Handle<StandardMaterial>,
    pale_skin: Handle<StandardMaterial>,
    bone: Handle<StandardMaterial>,
    stone_dark: Handle<StandardMaterial>,
    membrane: Handle<StandardMaterial>,
    rust_iron: Handle<StandardMaterial>,
    eye_violet: Handle<StandardMaterial>,
    eye_ember: Handle<StandardMaterial>,
    eye_red: Handle<StandardMaterial>,
    eye_emerald: Handle<StandardMaterial>,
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
    eye: Handle<Mesh>,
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
        let override_path = format!("assets/overrides/sprites/enemy_{key}.png");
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
        // stay dark silhouettes; custom override sprites keep a faint uniform glow instead.
        let (emissive, emissive_texture) = if has_override {
            (LinearRgba::rgb(0.10, 0.06, 0.10), None)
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
        eye: meshes.add(Sphere::new(0.032).mesh().uv(6, 4)),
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
            WeaponId::NightSickle => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_wood.clone()),
                            Transform::from_xyz(0.0, 0.08, 0.0),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.blade_prism.clone()),
                            MeshMaterial3d(self.lowpoly_materials.steel.clone()),
                            Transform::from_xyz(-0.07, 0.38, -0.04)
                                .with_rotation(Quat::from_rotation_z(0.68))
                                .with_scale(Vec3::new(0.85, 0.95, 0.8)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                            MeshMaterial3d(self.lowpoly_materials.enemy_violet.clone()),
                            Transform::from_xyz(-0.16, 0.46, -0.06)
                                .with_rotation(Quat::from_rotation_z(1.05))
                                .with_scale(Vec3::new(0.18, 0.48, 0.18)),
                        ))
                        .id(),
                );
            }
            WeaponId::DuskCrossbow => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_wood.clone()),
                            Transform::from_xyz(0.0, 0.14, -0.05)
                                .with_rotation(Quat::from_rotation_x(1.35))
                                .with_scale(Vec3::new(1.15, 0.88, 1.15)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.blade_prism.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.22, -0.24)
                                .with_rotation(Quat::from_rotation_z(1.57))
                                .with_scale(Vec3::new(0.7, 1.35, 0.65)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                            MeshMaterial3d(self.lowpoly_materials.enemy_violet.clone()),
                            Transform::from_xyz(0.0, 0.24, -0.28)
                                .with_rotation(Quat::from_rotation_x(-1.35))
                                .with_scale(Vec3::new(0.14, 0.36, 0.14)),
                        ))
                        .id(),
                );
            }
            WeaponId::HexCenser => {
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.08, 0.0)
                                .with_scale(Vec3::new(0.85, 0.85, 0.85)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.bowl.clone()),
                            MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                            Transform::from_xyz(0.0, 0.30, -0.10)
                                .with_scale(Vec3::new(0.22, 0.38, 0.22)),
                        ))
                        .id(),
                );
                children.push(
                    commands
                        .spawn((
                            Mesh3d(self.lowpoly_meshes.crystal_shard.clone()),
                            MeshMaterial3d(self.lowpoly_materials.green_crystal.clone()),
                            Transform::from_xyz(0.0, 0.37, -0.10)
                                .with_scale(Vec3::new(0.20, 0.34, 0.20)),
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
            WeaponId::NightSickle | WeaponId::DuskCrossbow => (
                ProjectileVisualKind::ShadowBolt,
                self.lowpoly_materials.enemy_violet.clone(),
                Color::srgb(0.75, 0.30, 1.0),
                0.36,
            ),
            WeaponId::HexCenser => (
                ProjectileVisualKind::HexSpore,
                self.lowpoly_materials.green_crystal.clone(),
                Color::srgb(0.45, 0.96, 0.42),
                0.42,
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
            WeaponId::NightSickle | WeaponId::DuskCrossbow => {
                self.lowpoly_materials.enemy_violet.clone()
            }
            WeaponId::HexCenser => self.lowpoly_materials.green_crystal.clone(),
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
            EnemyKind::PlagueAlchemist => (
                ProjectileVisualKind::AcidFlask,
                self.lowpoly_materials.green_crystal.clone(),
                Color::srgb(0.28, 0.96, 0.44),
                0.44,
            ),
            EnemyKind::ArchAlchemist => (
                ProjectileVisualKind::AcidFlask,
                self.lowpoly_materials.green_crystal.clone(),
                Color::srgb(0.32, 1.0, 0.54),
                0.54,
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

    fn creature_part(
        &self,
        commands: &mut Commands,
        mesh: &Handle<Mesh>,
        material: &Handle<StandardMaterial>,
        transform: Transform,
    ) -> Entity {
        commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                transform,
            ))
            .id()
    }

    /// Thin limb/bone/antler segment between two local points.
    fn creature_limb(
        &self,
        commands: &mut Commands,
        material: &Handle<StandardMaterial>,
        from: Vec3,
        to: Vec3,
        thickness: f32,
    ) -> Entity {
        let dir = to - from;
        let up = if dir.normalize_or_zero().y.abs() > 0.9 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let side = thickness / 0.055;
        let transform = Transform::from_translation((from + to) * 0.5)
            .looking_at(to, up)
            .with_scale(Vec3::new(side, side, dir.length().max(0.01)));
        let mesh = self.lowpoly_meshes.beam_unit.clone();
        self.creature_part(commands, &mesh, material, transform)
    }

    fn spawn_lowpoly_enemy_subtree(
        &self,
        commands: &mut Commands,
        kind: EnemyKind,
        visibility: Visibility,
    ) -> Entity {
        let root = commands.spawn((Transform::default(), visibility)).id();
        let m = &self.lowpoly_meshes;
        let mat = &self.lowpoly_materials;
        let mut parts = Vec::new();

        match kind {
            EnemyKind::Acolyte => {
                // Too-tall robed figure, faceless hood, arms hanging past the knees.
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 0.92, 0.0).with_scale(Vec3::new(1.55, 2.45, 1.3)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.pillar_tall,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.38, -0.02).with_scale(Vec3::new(0.62, 0.42, 0.5)),
                ));
                parts.push(
                    self.creature_part(
                        commands,
                        &m.hood_cone,
                        &mat.shadow_cloth,
                        Transform::from_xyz(0.0, 1.92, 0.05)
                            .with_rotation(Quat::from_rotation_x(0.38))
                            .with_scale(Vec3::new(0.82, 0.95, 0.82)),
                    ),
                );
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 1.8, 0.16).with_scale(Vec3::new(0.55, 0.72, 0.35)),
                ));
                for (x, y, s) in [(-0.075, 1.84, 1.0), (0.08, 1.81, 0.75)] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_violet,
                        Transform::from_xyz(x, y, 0.235).with_scale(Vec3::splat(s)),
                    ));
                }
                for side in [-1.0_f32, 1.0] {
                    let shoulder = Vec3::new(side * 0.3, 1.58, 0.02);
                    let elbow = Vec3::new(side * 0.4, 1.05, 0.12);
                    let wrist = Vec3::new(side * 0.38, 0.5, 0.2);
                    parts.push(self.creature_limb(
                        commands,
                        &mat.shadow_cloth,
                        shoulder,
                        elbow,
                        0.13,
                    ));
                    parts.push(self.creature_limb(commands, &mat.pale_skin, elbow, wrist, 0.06));
                    for f in 0..3 {
                        let spread = (f as f32 - 1.0) * 0.045;
                        let tip = wrist
                            + Vec3::new(side * 0.02 + spread, -0.24 + (f % 2) as f32 * 0.04, 0.03);
                        parts.push(self.creature_limb(commands, &mat.pale_skin, wrist, tip, 0.018));
                    }
                }
            }
            EnemyKind::GargoyleWisp => {
                // Burning stone skull with torn bat wings and a dripping flame tail.
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.stone,
                    Transform::from_xyz(0.0, 0.82, 0.0).with_scale(Vec3::new(1.45, 1.55, 1.45)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 0.58, 0.14).with_scale(Vec3::new(1.05, 0.62, 1.0)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.eye_ember,
                    Transform::from_xyz(0.0, 0.58, 0.3).with_scale(Vec3::new(0.45, 0.28, 0.3)),
                ));
                for side in [-1.0_f32, 1.0] {
                    parts.push(self.creature_part(
                        commands,
                        &m.orb,
                        &mat.void_black,
                        Transform::from_xyz(side * 0.13, 0.86, 0.29).with_scale(Vec3::splat(0.32)),
                    ));
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_ember,
                        Transform::from_xyz(side * 0.13, 0.85, 0.335).with_scale(Vec3::splat(1.2)),
                    ));
                    parts.push(self.creature_limb(
                        commands,
                        &mat.stone_dark,
                        Vec3::new(side * 0.2, 1.08, 0.0),
                        Vec3::new(side * 0.36, 1.55, -0.12),
                        0.07,
                    ));
                    // Wing: three bones with dark membrane plates between them.
                    let shoulder = Vec3::new(side * 0.3, 0.9, -0.1);
                    let tips = [
                        Vec3::new(side * 1.05, 1.42, -0.3),
                        Vec3::new(side * 1.15, 0.95, -0.32),
                        Vec3::new(side * 0.92, 0.5, -0.25),
                    ];
                    for pair in tips.windows(2) {
                        let mid = (shoulder + pair[0] + pair[1]) / 3.0;
                        let span = (pair[0] - pair[1]).length();
                        let reach = (mid - shoulder).length() * 2.0;
                        parts.push(
                            self.creature_part(
                                commands,
                                &m.portal_field,
                                &mat.membrane,
                                Transform::from_translation(mid)
                                    .with_rotation(Quat::from_rotation_y(side * 0.35))
                                    .with_scale(Vec3::new(reach / 1.5, span / 2.55, 0.5)),
                            ),
                        );
                    }
                    for tip in tips {
                        parts.push(self.creature_limb(
                            commands,
                            &mat.stone_dark,
                            shoulder,
                            tip,
                            0.045,
                        ));
                    }
                }
                parts.push(self.creature_part(
                    commands,
                    &m.flame_crystal,
                    &mat.ember,
                    Transform::from_xyz(0.0, 0.25, 0.0).with_scale(Vec3::new(0.55, 1.5, 0.55)),
                ));
            }
            EnemyKind::IronGolem => {
                // Hunched rusted hulk: head sunk between the shoulders, single glowing slit.
                for side in [-1.0_f32, 1.0] {
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.cylinder_pedestal,
                            &mat.rust_iron,
                            Transform::from_xyz(side * 0.28, 0.4, 0.0)
                                .with_scale(Vec3::new(0.62, 1.05, 0.62)),
                        ),
                    );
                    parts.push(self.creature_part(
                        commands,
                        &m.orb,
                        &mat.rust_iron,
                        Transform::from_xyz(side * 0.66, 1.92, 0.08).with_scale(Vec3::splat(2.0)),
                    ));
                    parts.push(self.creature_limb(
                        commands,
                        &mat.steel,
                        Vec3::new(side * 0.78, 1.8, 0.12),
                        Vec3::new(side * 0.9, 0.55, 0.32),
                        0.3,
                    ));
                    parts.push(self.creature_part(
                        commands,
                        &m.orb,
                        &mat.rust_iron,
                        Transform::from_xyz(side * 0.9, 0.38, 0.36).with_scale(Vec3::splat(1.45)),
                    ));
                }
                parts.push(
                    self.creature_part(
                        commands,
                        &m.pillar_tall,
                        &mat.steel,
                        Transform::from_xyz(0.0, 1.45, 0.05)
                            .with_rotation(Quat::from_rotation_x(0.28))
                            .with_scale(Vec3::new(2.0, 0.78, 1.35)),
                    ),
                );
                parts.push(self.creature_part(
                    commands,
                    &m.spark_cube,
                    &mat.rust_iron,
                    Transform::from_xyz(0.0, 1.98, 0.3).with_scale(Vec3::new(4.0, 4.4, 4.0)),
                ));
                parts.push(self.creature_limb(
                    commands,
                    &mat.eye_red,
                    Vec3::new(0.0, 1.86, 0.49),
                    Vec3::new(0.0, 2.1, 0.49),
                    0.035,
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.eye_red,
                    Transform::from_xyz(0.0, 1.45, 0.42).with_scale(Vec3::splat(0.55)),
                ));
                for x in [-0.12_f32, 0.0, 0.12] {
                    parts.push(self.creature_limb(
                        commands,
                        &mat.rust_iron,
                        Vec3::new(x, 1.22, 0.52),
                        Vec3::new(x, 1.68, 0.5),
                        0.04,
                    ));
                }
            }
            EnemyKind::SanctuaryBoss => {
                // Antlered warden: bone mask with five eyes, open ribcage, clawed arms.
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.25, 0.0).with_scale(Vec3::new(2.7, 3.3, 2.3)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.pillar_tall,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 2.05, 0.0).with_scale(Vec3::new(1.5, 0.55, 1.1)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 2.0, 0.28).with_scale(Vec3::new(1.2, 1.3, 0.6)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.crimson,
                    Transform::from_xyz(0.0, 2.0, 0.33).with_scale(Vec3::splat(0.5)),
                ));
                for k in 0..4 {
                    let y = 1.72 + k as f32 * 0.14;
                    parts.push(self.creature_limb(
                        commands,
                        &mat.bone,
                        Vec3::new(-0.28, y, 0.38),
                        Vec3::new(0.28, y + 0.03, 0.38),
                        0.035,
                    ));
                }
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.bone,
                    Transform::from_xyz(0.0, 2.75, 0.12).with_scale(Vec3::new(1.15, 1.6, 0.95)),
                ));
                for (x, y) in [
                    (-0.09, 2.85),
                    (0.09, 2.85),
                    (0.0, 2.97),
                    (-0.12, 2.7),
                    (0.12, 2.66),
                ] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_red,
                        Transform::from_xyz(x, y, 0.36),
                    ));
                }
                for side in [-1.0_f32, 1.0] {
                    let base = Vec3::new(side * 0.12, 3.05, 0.05);
                    let mid = Vec3::new(side * 0.55, 3.45, -0.05);
                    parts.push(self.creature_limb(commands, &mat.bone, base, mid, 0.07));
                    parts.push(self.creature_limb(
                        commands,
                        &mat.bone,
                        mid,
                        Vec3::new(side * 0.95, 3.75, -0.1),
                        0.045,
                    ));
                    parts.push(self.creature_limb(
                        commands,
                        &mat.bone,
                        mid,
                        Vec3::new(side * 0.6, 3.85, 0.0),
                        0.04,
                    ));
                    let shoulder = Vec3::new(side * 0.55, 2.25, 0.0);
                    let elbow = Vec3::new(side * 0.9, 1.45, 0.2);
                    let hand = Vec3::new(side * 0.95, 0.75, 0.35);
                    parts.push(self.creature_limb(
                        commands,
                        &mat.shadow_cloth,
                        shoulder,
                        elbow,
                        0.18,
                    ));
                    parts.push(self.creature_limb(commands, &mat.pale_skin, elbow, hand, 0.09));
                    for f in 0..4 {
                        let spread = (f as f32 - 1.5) * 0.06;
                        parts.push(self.creature_limb(
                            commands,
                            &mat.bone,
                            hand,
                            hand + Vec3::new(spread, -0.32, 0.06),
                            0.025,
                        ));
                    }
                }
            }
            EnemyKind::PlagueAlchemist => {
                // Beaked plague coat with bronze back crucible and emerald goggles.
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 0.92, 0.0).with_scale(Vec3::new(1.55, 2.45, 1.35)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.cylinder_pedestal,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 1.25, -0.26).with_scale(Vec3::new(0.45, 0.85, 0.45)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.crystal_shard,
                    &mat.green_crystal,
                    Transform::from_xyz(0.0, 1.65, -0.26).with_scale(Vec3::splat(0.55)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.bone,
                    Transform::from_xyz(0.0, 1.76, 0.08).with_scale(Vec3::new(0.75, 0.9, 0.85)),
                ));
                parts.push(self.creature_limb(
                    commands,
                    &mat.pale_skin,
                    Vec3::new(0.0, 1.75, 0.22),
                    Vec3::new(0.0, 1.64, 0.44),
                    0.07,
                ));
                for side in [-1.0_f32, 1.0] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_emerald,
                        Transform::from_xyz(side * 0.08, 1.80, 0.24),
                    ));
                    parts.push(self.creature_limb(
                        commands,
                        &mat.shadow_cloth,
                        Vec3::new(side * 0.28, 1.45, 0.04),
                        Vec3::new(side * 0.42, 0.95, 0.22),
                        0.09,
                    ));
                    parts.push(self.creature_part(
                        commands,
                        &m.orb,
                        &mat.green_crystal,
                        Transform::from_xyz(side * 0.42, 0.88, 0.26).with_scale(Vec3::splat(0.38)),
                    ));
                }
            }
            EnemyKind::ArchAlchemist => {
                // Towering alchemist sovereign with twin back pylons and 3 emerald eyes.
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.25, 0.0).with_scale(Vec3::new(2.5, 3.2, 2.1)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 1.92, 0.26).with_scale(Vec3::new(1.15, 1.2, 0.55)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.crystal_shard,
                    &mat.green_crystal,
                    Transform::from_xyz(0.0, 1.92, 0.34).with_scale(Vec3::splat(0.7)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.bone,
                    Transform::from_xyz(0.0, 2.65, 0.10).with_scale(Vec3::new(1.05, 1.45, 0.95)),
                ));
                parts.push(self.creature_limb(
                    commands,
                    &mat.bone,
                    Vec3::new(0.0, 2.60, 0.28),
                    Vec3::new(0.0, 2.42, 0.62),
                    0.10,
                ));
                for (x, y) in [(-0.11, 2.74), (0.11, 2.74), (0.0, 2.88)] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_emerald,
                        Transform::from_xyz(x, y, 0.34),
                    ));
                }
                for side in [-1.0_f32, 1.0] {
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.cylinder_pedestal,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.46, 2.15, -0.25)
                                .with_scale(Vec3::new(0.45, 1.35, 0.45)),
                        ),
                    );
                    parts.push(self.creature_part(
                        commands,
                        &m.crystal_shard,
                        &mat.green_crystal,
                        Transform::from_xyz(side * 0.46, 2.82, -0.25).with_scale(Vec3::splat(0.75)),
                    ));
                    let shoulder = Vec3::new(side * 0.55, 2.15, 0.0);
                    let hand = Vec3::new(side * 0.88, 0.95, 0.32);
                    parts.push(self.creature_limb(
                        commands,
                        &mat.shadow_cloth,
                        shoulder,
                        hand,
                        0.15,
                    ));
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.orb,
                            &mat.green_crystal,
                            Transform::from_xyz(hand.x, hand.y - 0.06, hand.z)
                                .with_scale(Vec3::splat(0.48)),
                        ),
                    );
                }
            }
        }

        commands.entity(root).add_children(&parts);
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

pub(crate) fn enemy_sprite_size(kind: EnemyKind) -> Vec2 {
    match kind {
        // Taller than the player: the cultists loom over you.
        EnemyKind::Acolyte => Vec2::new(1.1, 2.2),
        EnemyKind::GargoyleWisp => Vec2::new(1.5, 1.5),
        EnemyKind::IronGolem => Vec2::new(1.8, 2.7),
        EnemyKind::PlagueAlchemist => Vec2::new(1.25, 2.2),
        EnemyKind::SanctuaryBoss => Vec2::new(2.45, 3.5),
        EnemyKind::ArchAlchemist => Vec2::new(2.4, 3.4),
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

/// Small RGBA pixel canvas with a parallel emissive mask, used for creature sprites.
struct Canvas {
    w: i32,
    h: i32,
    px: Vec<[u8; 4]>,
    glow: Vec<[u8; 4]>,
}

impl Canvas {
    fn new(w: u32, h: u32) -> Self {
        let n = (w * h) as usize;
        Self {
            w: w as i32,
            h: h as i32,
            px: vec![[0, 0, 0, 0]; n],
            glow: vec![[0, 0, 0, 255]; n],
        }
    }

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = [c[0], c[1], c[2], 255];
            self.glow[i] = [0, 0, 0, 255];
        }
    }

    /// Paints a self-illuminated pixel (visible in the dark).
    fn glow(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = [c[0], c[1], c[2], 255];
            self.glow[i] = [c[0], c[1], c[2], 255];
        }
    }

    fn clear(&mut self, x: i32, y: i32) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = [0, 0, 0, 0];
            self.glow[i] = [0, 0, 0, 255];
        }
    }

    fn opaque(&self, x: i32, y: i32) -> bool {
        self.idx(x, y).is_some_and(|i| self.px[i][3] > 0)
    }

    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [u8; 3]) {
        self.ellipse_with(cx, cy, rx, ry, |cv, x, y| cv.set(x, y, c));
    }

    fn glow_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [u8; 3]) {
        self.ellipse_with(cx, cy, rx, ry, |cv, x, y| cv.glow(x, y, c));
    }

    fn clear_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) {
        self.ellipse_with(cx, cy, rx, ry, |cv, x, y| cv.clear(x, y));
    }

    fn ellipse_with(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        mut f: impl FnMut(&mut Self, i32, i32),
    ) {
        let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) / rx.max(0.1);
                let dy = (y as f32 + 0.5 - cy) / ry.max(0.1);
                if dx * dx + dy * dy <= 1.0 {
                    f(self, x, y);
                }
            }
        }
    }

    /// Even-odd scanline fill of a closed polygon.
    fn poly(&mut self, pts: &[(f32, f32)], c: [u8; 3]) {
        if pts.len() < 3 {
            return;
        }
        let y_min = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
        let y_max = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        for y in y_min..=y_max {
            let sy = y as f32 + 0.5;
            let mut xs = Vec::new();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= sy && b.1 > sy) || (b.1 <= sy && a.1 > sy) {
                    xs.push(a.0 + (sy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(f32::total_cmp);
            for pair in xs.chunks(2) {
                if let [l, r] = pair {
                    for x in (l - 0.5).round() as i32..(r - 0.5).round() as i32 + 1 {
                        if (x as f32 + 0.5) >= *l && (x as f32 + 0.5) <= *r {
                            self.set(x, y, c);
                        }
                    }
                }
            }
        }
    }

    /// Thick line from `a` to `b`, tapering from `w0` to `w1` pixels.
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w0: f32, w1: f32, c: [u8; 3]) {
        self.line_with(a, b, w0, w1, |cv, x, y| cv.set(x, y, c));
    }

    fn glow_line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: [u8; 3]) {
        self.line_with(a, b, w, w, |cv, x, y| cv.glow(x, y, c));
    }

    fn line_with(
        &mut self,
        a: (f32, f32),
        b: (f32, f32),
        w0: f32,
        w1: f32,
        mut f: impl FnMut(&mut Self, i32, i32),
    ) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (len * 3.0).ceil().max(1.0) as i32;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let r = (w0 + (w1 - w0) * t) * 0.5;
            if r <= 0.5 {
                f(self, x.floor() as i32, y.floor() as i32);
            } else {
                for py in (y - r).floor() as i32..=(y + r).floor() as i32 {
                    for px in (x - r).floor() as i32..=(x + r).floor() as i32 {
                        let dx = px as f32 + 0.5 - x;
                        let dy = py as f32 + 0.5 - y;
                        if dx * dx + dy * dy <= r * r {
                            f(self, px, py);
                        }
                    }
                }
            }
        }
    }

    /// Darkens/lightens non-glowing pixels by hashed grime and a vertical light gradient.
    fn weather(&mut self, seed: u32, grime: f32, top_dark: f32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                if self.px[i][3] == 0
                    || self.glow[i][0] > 0
                    || self.glow[i][1] > 0
                    || self.glow[i][2] > 0
                {
                    continue;
                }
                let n = (hash_px(x as u32, y as u32, seed) % 1000) as f32 / 1000.0;
                let grad = 1.0 - top_dark * (1.0 - y as f32 / self.h as f32);
                let k = grad * (1.0 - grime * 0.5 + grime * n);
                for ch in self.px[i].iter_mut().take(3) {
                    *ch = (*ch as f32 * k).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    /// Adds a near-black 1 px outline around the silhouette for a crisp, menacing read.
    fn outline(&mut self, c: [u8; 3]) {
        let mut edge = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                if !self.opaque(x, y)
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|(dx, dy)| self.opaque(x + dx, y + dy))
                {
                    edge.push((x, y));
                }
            }
        }
        for (x, y) in edge {
            self.set(x, y, c);
        }
    }

    fn into_images(self) -> (Image, Image) {
        let (w, h) = (self.w as u32, self.h as u32);
        let px = self.px.into_iter().flatten().collect();
        let glow = self.glow.into_iter().flatten().collect();
        (new_rgba_image(w, h, px), new_rgba_image(w, h, glow))
    }
}

/// Pixel dimensions of each procedural creature sprite (aspect matches `enemy_sprite_size`).
const fn enemy_sprite_pixels(kind: EnemyKind) -> (u32, u32) {
    match kind {
        EnemyKind::Acolyte => (26, 52),
        EnemyKind::GargoyleWisp => (44, 44),
        EnemyKind::IronGolem => (36, 54),
        EnemyKind::PlagueAlchemist => (30, 52),
        EnemyKind::SanctuaryBoss => (42, 60),
        EnemyKind::ArchAlchemist => (42, 60),
    }
}

/// Generates the albedo sprite and its emissive mask (only eyes, maws and cores glow).
fn generate_enemy_sprite(kind: EnemyKind) -> (Image, Image) {
    let (w, h) = enemy_sprite_pixels(kind);
    let mut c = Canvas::new(w, h);
    match kind {
        EnemyKind::Acolyte => draw_acolyte(&mut c),
        EnemyKind::GargoyleWisp => draw_gargoyle_wisp(&mut c),
        EnemyKind::IronGolem => draw_iron_golem(&mut c),
        EnemyKind::PlagueAlchemist => draw_plague_alchemist(&mut c),
        EnemyKind::SanctuaryBoss => draw_sanctuary_boss(&mut c),
        EnemyKind::ArchAlchemist => draw_arch_alchemist(&mut c),
    }
    c.into_images()
}

/// Gaunt, too-tall hooded cultist: faceless hood, mismatched pinprick eyes, arms past the knees.
fn draw_acolyte(c: &mut Canvas) {
    let robe = [30, 20, 36];
    let robe_hi = [48, 34, 58];
    let skin = [128, 132, 112];
    let void = [4, 2, 6];

    // Robe body, slightly hunched forward.
    c.poly(
        &[(8.0, 14.0), (18.0, 14.0), (22.0, 46.0), (4.0, 46.0)],
        robe,
    );
    c.poly(
        &[(11.0, 16.0), (15.0, 16.0), (16.0, 44.0), (10.0, 44.0)],
        robe_hi,
    );
    // Long sleeved arms hang in front of the robe, almost to the hem.
    let sleeve = [40, 27, 48];
    c.line((7.5, 16.0), (3.0, 39.0), 3.5, 2.5, sleeve);
    c.line((18.5, 16.0), (23.0, 39.0), 3.5, 2.5, sleeve);
    // Tattered hem.
    for x in 4..23 {
        let len = 1 + (hash_px(x as u32, 7, 31) % 6) as i32;
        let taper = if x % 3 == 0 { 0 } else { 1 };
        c.line(
            (x as f32 + 0.5, 46.0),
            (x as f32 + 0.5 - 0.6, (46 + len - taper) as f32),
            1.0,
            1.0,
            robe,
        );
    }
    // Hood with pointed tip.
    c.ellipse(13.0, 10.0, 6.5, 7.5, robe);
    c.poly(&[(9.0, 6.0), (17.0, 6.0), (15.5, 0.0)], robe);
    c.ellipse(13.4, 12.0, 4.0, 5.0, void);
    // Mismatched pinprick eyes: one slightly lower and smaller.
    c.glow(11, 11, [236, 226, 255]);
    c.glow(12, 11, [150, 120, 190]);
    c.glow(15, 12, [236, 226, 255]);
    // Elongated fingers.
    for (hx, dir) in [(3.5_f32, -1.0_f32), (22.5, 1.0)] {
        for f in 0..3 {
            let off = f as f32 - 1.0;
            c.line(
                (hx + off * 0.8, 39.0),
                (hx + off * 1.4 + dir * 0.6, 45.5 + (f % 2) as f32),
                1.0,
                1.0,
                skin,
            );
        }
    }
    // Faint branded rune on the chest.
    c.glow_line((11.0, 23.0), (13.0, 27.0), 1.0, [110, 36, 150]);
    c.glow_line((15.0, 23.0), (13.0, 27.0), 1.0, [110, 36, 150]);
    c.weather(11, 0.35, 0.45);
    c.outline([8, 4, 10]);
}

/// Cracked stone gargoyle skull with gaping burning maw and torn bat wings.
fn draw_gargoyle_wisp(c: &mut Canvas) {
    let stone = [86, 80, 88];
    let stone_dark = [52, 48, 56];
    let membrane = [40, 30, 36];
    let ember = [255, 120, 30];
    let ember_hot = [255, 214, 120];

    // Wings: bones fanning out from the shoulders with ragged membranes between.
    for side in [-1.0_f32, 1.0] {
        let sx = 22.0 + side * 6.0;
        let tips = [
            (22.0 + side * 21.0, 4.0),
            (22.0 + side * 21.5, 15.0),
            (22.0 + side * 18.0, 25.0),
        ];
        let mut prev = (sx, 17.0);
        for (i, tip) in tips.iter().enumerate() {
            c.poly(&[(sx, 17.0), prev, *tip], membrane);
            if i == 0 {
                c.poly(&[(sx, 14.0), (sx, 20.0), *tip], membrane);
            }
            prev = *tip;
        }
        c.poly(&[(sx, 17.0), tips[2], (22.0 + side * 9.0, 26.0)], membrane);
        // Scalloped, torn trailing edge.
        for k in 0..4 {
            let fx = 22.0 + side * (9.0 + k as f32 * 3.4);
            c.clear_ellipse(fx, 27.5 - k as f32 * 2.2, 2.0, 2.6);
        }
        for k in 0..6 {
            let hx = (22.0 + side * (11.0 + (hash_px(k, side as u32, 5) % 9) as f32)) as i32;
            let hy = 9 + (hash_px(k, 3, 9) % 13) as i32;
            c.clear(hx, hy);
        }
        for tip in tips {
            c.line((sx, 16.0), tip, 1.6, 0.8, stone_dark);
        }
        // Horns.
        c.line(
            (22.0 + side * 6.0, 13.0),
            (22.0 + side * 9.0, 1.0),
            2.5,
            0.8,
            stone_dark,
        );
    }
    // Skull.
    c.ellipse(22.0, 19.0, 8.5, 9.0, stone);
    c.ellipse(22.0, 26.5, 6.5, 4.5, stone);
    // Hollow eye sockets with fire deep inside.
    for ex in [18.0, 26.0] {
        c.ellipse(ex, 17.5, 2.6, 2.4, [6, 3, 3]);
        c.glow_ellipse(ex, 18.0, 1.1, 1.0, ember_hot);
    }
    // Gaping maw with burning throat and fangs.
    c.ellipse(22.0, 26.5, 5.0, 4.0, [10, 3, 2]);
    c.glow_ellipse(22.0, 27.5, 3.2, 2.4, ember);
    c.glow_ellipse(22.0, 27.8, 1.6, 1.2, ember_hot);
    for fx in [18, 20, 24, 26] {
        c.set(fx, 23, [214, 204, 180]);
        c.set(fx, 24, [190, 180, 160]);
    }
    for fx in [19, 22, 25] {
        c.set(fx, 30, [214, 204, 180]);
        c.set(fx, 29, [190, 180, 160]);
    }
    // Glowing cracks across the skull.
    c.glow_line((15.0, 13.0), (18.0, 15.0), 1.0, [200, 70, 20]);
    c.glow_line((27.0, 11.0), (25.0, 14.0), 1.0, [200, 70, 20]);
    // Dripping flame tail.
    for (i, x) in [20.0_f32, 22.0, 24.0].iter().enumerate() {
        let len = 7.0 + i as f32 * 2.0 - (i as f32 - 1.0).abs() * 3.0;
        c.glow_line(
            (*x, 31.0),
            (*x + (i as f32 - 1.0) * 1.5, 31.0 + len),
            1.0,
            ember,
        );
    }
    c.weather(23, 0.45, 0.25);
    c.outline([10, 6, 8]);
}

/// Hunched rusted iron hulk with a sunken head, a single glowing slit and a caged heart.
fn draw_iron_golem(c: &mut Canvas) {
    let iron = [64, 62, 70];
    let iron_hi = [96, 94, 104];
    let rust = [98, 52, 30];
    let dark = [20, 18, 22];

    // Stumpy legs.
    c.poly(
        &[(11.0, 40.0), (16.0, 40.0), (16.5, 53.0), (10.0, 53.0)],
        iron,
    );
    c.poly(
        &[(20.0, 40.0), (25.0, 40.0), (26.0, 53.0), (19.5, 53.0)],
        iron,
    );
    // Massive arms reaching the floor.
    c.line((6.0, 20.0), (3.5, 44.0), 7.0, 5.5, iron);
    c.line((30.0, 20.0), (32.5, 44.0), 7.0, 5.5, iron);
    c.ellipse(4.0, 47.5, 4.5, 4.0, iron_hi);
    c.ellipse(32.0, 47.5, 4.5, 4.0, iron_hi);
    // Torso and hulking shoulders.
    c.poly(
        &[(7.0, 15.0), (29.0, 15.0), (25.0, 41.0), (11.0, 41.0)],
        iron,
    );
    c.ellipse(8.0, 18.0, 7.5, 6.5, iron_hi);
    c.ellipse(28.0, 18.0, 7.5, 6.5, iron_hi);
    // Head sunk between the shoulders.
    c.poly(
        &[(14.0, 9.0), (22.0, 9.0), (23.0, 20.0), (13.0, 20.0)],
        iron,
    );
    c.line((18.0, 11.0), (18.0, 18.5), 1.0, 1.0, [40, 6, 4]);
    c.glow_line((18.0, 11.5), (18.0, 17.5), 1.0, [255, 52, 24]);
    // Caged heart.
    c.ellipse(18.0, 29.0, 5.0, 5.0, dark);
    c.glow_ellipse(18.0, 29.5, 2.6, 2.6, [150, 22, 14]);
    c.glow(18, 29, [255, 96, 60]);
    for bx in [15, 18, 21] {
        c.line(
            (bx as f32 + 0.5, 23.5),
            (bx as f32 + 0.5, 34.5),
            1.0,
            1.0,
            iron_hi,
        );
    }
    // Rivets and rust streaks.
    for (rx, ry) in [(6, 16), (10, 15), (26, 15), (30, 16), (12, 37), (24, 37)] {
        c.set(rx, ry, [140, 136, 146]);
    }
    for k in 0..9 {
        let x = 9 + (hash_px(k, 1, 77) % 18) as i32;
        let y0 = 18 + (hash_px(k, 2, 77) % 16) as i32;
        let len = 2 + (hash_px(k, 3, 77) % 6) as i32;
        c.line(
            (x as f32 + 0.5, y0 as f32),
            (x as f32 + 0.5, (y0 + len) as f32),
            1.0,
            1.0,
            rust,
        );
    }
    c.weather(37, 0.4, 0.35);
    c.outline([8, 6, 8]);
}

/// Towering antlered warden: bone mask with five eyes, open ribcage around a burning core.
fn draw_sanctuary_boss(c: &mut Canvas) {
    let robe = [28, 16, 34];
    let robe_hi = [46, 28, 52];
    let bone = [188, 178, 154];
    let bone_dark = [120, 110, 92];
    let trim = [112, 82, 36];

    // Antlers.
    for side in [-1.0_f32, 1.0] {
        let base = (21.0 + side * 4.0, 9.0);
        let tip = (21.0 + side * 16.0, 0.5);
        c.line(base, tip, 2.2, 0.8, bone_dark);
        c.line(
            (21.0 + side * 9.0, 5.5),
            (21.0 + side * 10.0, 0.0),
            1.5,
            0.6,
            bone_dark,
        );
        c.line(
            (21.0 + side * 13.0, 3.0),
            (21.0 + side * 18.5, 4.5),
            1.2,
            0.6,
            bone_dark,
        );
    }
    // Long clawed arms.
    for side in [-1.0_f32, 1.0] {
        let hand = (21.0 + side * 19.0, 49.0);
        c.line((21.0 + side * 10.0, 23.0), hand, 4.0, 2.5, robe);
        for f in 0..4 {
            let spread = (f as f32 - 1.5) * 1.2;
            c.line(
                hand,
                (hand.0 + spread + side * 0.8, hand.1 + 5.5 - (f % 2) as f32),
                1.0,
                1.0,
                bone,
            );
        }
    }
    // Robe with tattered hem and dull gold trim.
    c.poly(
        &[(11.0, 21.0), (31.0, 21.0), (39.0, 56.0), (3.0, 56.0)],
        robe,
    );
    c.poly(
        &[(17.0, 24.0), (25.0, 24.0), (27.0, 54.0), (15.0, 54.0)],
        robe_hi,
    );
    c.line((11.0, 21.5), (3.5, 55.5), 1.0, 1.0, trim);
    c.line((31.0, 21.5), (38.5, 55.5), 1.0, 1.0, trim);
    for x in 3..40 {
        let len = 1 + (hash_px(x as u32, 9, 53) % 5) as i32;
        c.line(
            (x as f32 + 0.5, 56.0),
            (x as f32 + 0.5, (56 + len) as f32),
            1.0,
            1.0,
            robe,
        );
    }
    // Open ribcage around a burning core.
    c.ellipse(21.0, 31.5, 7.0, 6.5, [8, 3, 6]);
    c.glow_ellipse(21.0, 31.5, 3.2, 3.2, [190, 20, 40]);
    c.glow_ellipse(21.0, 31.5, 1.5, 1.5, [255, 150, 120]);
    for k in 0..4 {
        let y = 26.5 + k as f32 * 3.0;
        c.line((15.0, y), (19.0, y + 1.2), 1.0, 1.0, bone);
        c.line((27.0, y), (23.0, y + 1.2), 1.0, 1.0, bone);
    }
    c.line((21.0, 25.0), (21.0, 38.0), 1.0, 1.0, bone_dark);
    // Bone mask with five uneven eyes and a black slit mouth.
    c.ellipse(21.0, 13.0, 7.0, 9.0, bone);
    c.ellipse(21.0, 16.0, 5.0, 5.0, [168, 158, 136]);
    for (ex, ey) in [(18, 10), (24, 10), (21, 7), (17, 14), (25, 15)] {
        c.set(ex - 1, ey, [30, 8, 10]);
        c.set(ex + 1, ey, [30, 8, 10]);
        c.glow(ex, ey, [255, 64, 84]);
    }
    c.line((21.0, 17.5), (21.0, 21.5), 1.0, 1.0, [6, 2, 4]);
    c.weather(53, 0.3, 0.4);
    c.outline([6, 3, 8]);
}

/// Beaked plague alchemist in heavy oiled coat with emerald goggles and belt vials.
fn draw_plague_alchemist(c: &mut Canvas) {
    let coat = [26, 34, 28];
    let coat_hi = [44, 58, 46];
    let leather = [68, 50, 36];
    let mask = [152, 146, 128];

    c.poly(
        &[(8.0, 14.0), (22.0, 14.0), (26.0, 47.0), (4.0, 47.0)],
        coat,
    );
    c.poly(
        &[(12.0, 16.0), (18.0, 16.0), (19.0, 45.0), (11.0, 45.0)],
        coat_hi,
    );
    c.line((8.0, 17.0), (4.0, 38.0), 3.0, 2.4, coat);
    c.line((22.0, 17.0), (26.0, 38.0), 3.0, 2.4, coat);
    c.line((7.0, 29.0), (23.0, 29.0), 2.0, 2.0, leather);
    c.ellipse(15.0, 10.0, 6.5, 6.5, coat);
    c.ellipse(15.0, 11.5, 4.5, 4.5, mask);
    c.poly(&[(13.0, 12.0), (17.0, 12.0), (15.0, 17.5)], mask);
    c.glow(12, 10, [110, 255, 130]);
    c.glow(13, 10, [180, 255, 195]);
    c.glow(17, 10, [180, 255, 195]);
    c.glow(18, 10, [110, 255, 130]);
    c.glow(15, 29, [95, 240, 120]);
    c.glow(15, 30, [95, 240, 120]);
    c.weather(71, 0.32, 0.42);
    c.outline([5, 8, 6]);
}

/// Arch-Alchemist Vaelor: towering sovereign mantle, crucible pylons, and 3 toxic eyes.
fn draw_arch_alchemist(c: &mut Canvas) {
    let coat = [20, 28, 22];
    let coat_hi = [38, 54, 42];
    let bronze = [108, 86, 48];
    let bone = [184, 178, 152];

    c.poly(
        &[(9.0, 20.0), (33.0, 20.0), (40.0, 57.0), (2.0, 57.0)],
        coat,
    );
    c.poly(
        &[(16.0, 23.0), (26.0, 23.0), (28.0, 54.0), (14.0, 54.0)],
        coat_hi,
    );
    c.line((10.0, 22.0), (4.0, 54.0), 2.0, 1.5, bronze);
    c.line((32.0, 22.0), (38.0, 54.0), 2.0, 1.5, bronze);
    // Twin shoulder crucible pylons
    c.poly(
        &[(6.0, 13.0), (11.0, 13.0), (12.0, 23.0), (6.0, 23.0)],
        bronze,
    );
    c.poly(
        &[(31.0, 13.0), (36.0, 13.0), (36.0, 23.0), (30.0, 23.0)],
        bronze,
    );
    // Chest core
    c.ellipse(21.0, 31.5, 6.0, 5.5, [6, 10, 8]);
    c.glow_ellipse(21.0, 31.5, 2.4, 2.4, [65, 235, 115]);
    // Crowned plague skull
    c.ellipse(21.0, 12.5, 6.8, 8.0, bone);
    c.poly(&[(18.0, 15.0), (24.0, 15.0), (21.0, 22.0)], bone);
    for (ex, ey) in [(18, 11), (24, 11), (21, 8)] {
        c.glow(ex, ey, [120, 255, 145]);
    }
    c.weather(89, 0.30, 0.38);
    c.outline([4, 8, 5]);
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
        ProjectileVisualKind::AcidFlask => (
            [24, 145, 58, 240],
            [85, 235, 115, 255],
            [215, 255, 220, 255],
        ),
        ProjectileVisualKind::ShadowBolt => (
            [115, 24, 165, 235],
            [188, 72, 245, 255],
            [245, 195, 255, 255],
        ),
        ProjectileVisualKind::HexSpore => (
            [64, 152, 42, 235],
            [135, 235, 88, 255],
            [225, 255, 185, 255],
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
        WeaponId::NightSickle => {
            // Dark handle with curved steel-violet crescent sickle blade
            fill_rect(&mut data, size, 30, 32, 34, 63, [86, 56, 34, 255]);
            fill_rect(&mut data, size, 28, 28, 36, 33, [152, 132, 82, 255]);
            for y in 10..=28 {
                let x_off = ((y - 19) * (y - 19)) / 10;
                let left = (18 + x_off).min(30);
                fill_rect(
                    &mut data,
                    size,
                    left,
                    y,
                    left + 5,
                    y + 1,
                    [160, 168, 188, 255],
                );
                fill_rect(
                    &mut data,
                    size,
                    left,
                    y,
                    left + 2,
                    y + 1,
                    [195, 110, 248, 255],
                );
            }
        }
        WeaponId::DuskCrossbow => {
            // Gothic crossbow stock, bronze bow arms, and glowing violet quarrel
            fill_rect(&mut data, size, 29, 26, 35, 63, [76, 48, 30, 255]);
            fill_rect(&mut data, size, 11, 24, 53, 29, [142, 112, 58, 255]);
            fill_rect(&mut data, size, 11, 27, 16, 34, [168, 134, 72, 255]);
            fill_rect(&mut data, size, 48, 27, 53, 34, [168, 134, 72, 255]);
            fill_rect(&mut data, size, 31, 13, 33, 38, [168, 84, 235, 255]);
            fill_rect(&mut data, size, 29, 9, 35, 16, [235, 185, 255, 255]);
        }
        WeaponId::HexCenser => {
            // Swinging bronze censer emitting toxic emerald & violet wisps
            fill_rect(&mut data, size, 30, 44, 34, 63, [118, 90, 44, 255]);
            fill_rect(&mut data, size, 23, 25, 41, 43, [148, 112, 54, 255]);
            fill_rect(&mut data, size, 26, 29, 38, 39, [88, 225, 108, 255]);
            fill_rect(&mut data, size, 29, 13, 35, 24, [145, 255, 165, 255]);
            fill_rect(&mut data, size, 21, 16, 26, 22, [175, 90, 230, 255]);
            fill_rect(&mut data, size, 38, 15, 43, 21, [175, 90, 230, 255]);
        }
    }

    new_rgba_image(size, size, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creature_sprites_are_dark_silhouettes_with_glowing_eyes_only() {
        for kind in EnemyKind::ALL {
            let (albedo, mask) = generate_enemy_sprite(kind);
            let (w, h) = enemy_sprite_pixels(kind);
            let size = enemy_sprite_size(kind);
            assert!(
                ((w as f32 / h as f32) - size.x / size.y).abs() < 0.05,
                "{kind:?} sprite pixels distorted"
            );
            let albedo = albedo.data.unwrap_or_default();
            let mask = mask.data.unwrap_or_default();
            assert_eq!(albedo.len(), (w * h * 4) as usize);
            assert_eq!(mask.len(), albedo.len());

            let mut opaque = 0;
            let mut glowing = 0;
            for (px, gl) in albedo
                .as_chunks::<4>()
                .0
                .iter()
                .zip(mask.as_chunks::<4>().0.iter())
            {
                let lit = gl[0] > 0 || gl[1] > 0 || gl[2] > 0;
                if px[3] > 0 {
                    opaque += 1;
                }
                if lit {
                    glowing += 1;
                    assert!(px[3] > 0, "{kind:?} glows outside its silhouette");
                }
            }
            assert!(
                opaque > (w * h) as usize / 5,
                "{kind:?} silhouette too thin"
            );
            assert!(glowing > 0, "{kind:?} has no glowing eyes");
            assert!(
                glowing * 8 < opaque,
                "{kind:?} glows too much ({glowing}/{opaque})"
            );
        }
    }

    #[test]
    #[ignore = "writes preview images for manual inspection"]
    fn dump_creature_sprites() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sprite_preview");
        std::fs::create_dir_all(&dir).ok();
        for kind in EnemyKind::ALL {
            let (albedo, mask) = generate_enemy_sprite(kind);
            let (w, h) = enemy_sprite_pixels(kind);
            for (name, img) in [("albedo", albedo), ("glow", mask)] {
                let mut bytes = format!("{w} {h}\n").into_bytes();
                bytes.extend(img.data.unwrap_or_default());
                std::fs::write(dir.join(format!("{}_{name}.raw", kind.key())), bytes).ok();
            }
        }
    }
}
