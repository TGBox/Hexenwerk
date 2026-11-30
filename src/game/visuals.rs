//! Dual-visual asset registry (2.5D retro sprites <-> low-poly 3D meshes) and lighting FX.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;

use crate::domain::level::{MaterialTag, PropSpawnDef, PropVisualKind};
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

/// Central registry supplying materials, 2.5D sprite quads, and low-poly 3D prototypes.
#[derive(Resource)]
pub struct VisualRegistry {
    wall_materials: HashMap<MaterialTag, Handle<StandardMaterial>>,
    sprite_materials: HashMap<PropVisualKind, Handle<StandardMaterial>>,
    sprite_quad_mesh: Handle<Mesh>,
    weapon_hud_image: Handle<Image>,
    lowpoly_materials: LowPolyMaterials,
    lowpoly_meshes: LowPolyMeshes,
}

struct LowPolyMaterials {
    stone: Handle<StandardMaterial>,
    dark_bronze: Handle<StandardMaterial>,
    ember: Handle<StandardMaterial>,
    blue_crystal: Handle<StandardMaterial>,
    green_crystal: Handle<StandardMaterial>,
    rune_glow: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    dark_wood: Handle<StandardMaterial>,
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

    let weapon_hud_image = load_or_generate_texture(
        &asset_server,
        &mut images,
        "assets/overrides/sprites/mace_hud.png",
        generate_mace_hud_sprite,
        false,
    );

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
        rune_glow: materials.add(StandardMaterial {
            base_color: Color::srgba(0.55, 0.32, 0.95, 0.75),
            emissive: LinearRgba::rgb(0.75, 0.35, 1.8),
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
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
    };

    commands.insert_resource(VisualRegistry {
        wall_materials,
        sprite_materials,
        sprite_quad_mesh,
        weapon_hud_image,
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
    pub fn weapon_hud_image(&self) -> Handle<Image> {
        self.weapon_hud_image.clone()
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
        let sprite_vis = if mode == VisualMode::RetroSprites {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let mesh_vis = if mode == VisualMode::LowPoly3d {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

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

    /// Spawns the low-poly 3D first-person mace viewmodel attached to the camera.
    pub fn spawn_viewmodel_3d(&self, commands: &mut Commands, mode: VisualMode) -> Entity {
        let vis = if mode == VisualMode::LowPoly3d {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

        let shaft = commands
            .spawn((
                Mesh3d(self.lowpoly_meshes.mace_shaft.clone()),
                MeshMaterial3d(self.lowpoly_materials.dark_wood.clone()),
                Transform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();

        let collar = commands
            .spawn((
                Mesh3d(self.lowpoly_meshes.mace_spike.clone()),
                MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                Transform::from_xyz(0.0, 0.26, 0.0).with_scale(Vec3::new(1.3, 0.8, 1.3)),
            ))
            .id();

        let head = commands
            .spawn((
                Mesh3d(self.lowpoly_meshes.mace_head.clone()),
                MeshMaterial3d(self.lowpoly_materials.steel.clone()),
                Transform::from_xyz(0.0, 0.36, 0.0),
            ))
            .id();

        let top_spike = commands
            .spawn((
                Mesh3d(self.lowpoly_meshes.mace_spike.clone()),
                MeshMaterial3d(self.lowpoly_materials.dark_bronze.clone()),
                Transform::from_xyz(0.0, 0.48, 0.0),
            ))
            .id();

        commands
            .spawn((
                Viewmodel3d,
                Transform::from_xyz(0.32, -0.34, -0.55).with_rotation(Quat::from_euler(
                    EulerRot::XYZ,
                    -0.45,
                    -0.18,
                    0.16,
                )),
                vis,
            ))
            .add_children(&[shaft, collar, head, top_spike])
            .id()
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
        }

        root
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
        let (sprite_vis, mesh_vis) = match *visual_mode {
            VisualMode::RetroSprites => (Visibility::Inherited, Visibility::Hidden),
            VisualMode::LowPoly3d => (Visibility::Hidden, Visibility::Inherited),
        };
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
    mut billboards: Query<(&GlobalTransform, &mut Transform), With<Billboard>>,
) {
    let Ok(cam_gt) = camera_query.single() else {
        return;
    };
    let cam_pos = cam_gt.translation();

    for (bb_gt, mut bb_transform) in &mut billboards {
        let bb_pos = bb_gt.translation();
        let to_cam = Vec3::new(cam_pos.x - bb_pos.x, 0.0, cam_pos.z - bb_pos.z);
        if to_cam.length_squared() > 1e-4 {
            let yaw = to_cam.x.atan2(to_cam.z);
            bb_transform.rotation = Quat::from_rotation_y(yaw);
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

fn load_or_generate_texture(
    asset_server: &AssetServer,
    images: &mut Assets<Image>,
    override_path: &str,
    generator: impl FnOnce() -> Image,
    repeat: bool,
) -> Handle<Image> {
    if Path::new(override_path).exists() {
        let relative = override_path
            .strip_prefix("assets/")
            .unwrap_or(override_path);
        return asset_server.load(relative.to_string());
    }
    let mut img = generator();
    let address_mode = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        mipmap_filter: ImageFilterMode::Nearest,
        ..default()
    });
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
    }
}

fn prop_sprite_size(kind: PropVisualKind) -> Vec2 {
    match kind {
        PropVisualKind::Brazier => Vec2::new(1.15, 1.65),
        PropVisualKind::StoneRelic => Vec2::new(1.0, 1.3),
        PropVisualKind::AcolyteStatue => Vec2::new(1.3, 2.65),
        PropVisualKind::ManaCrystalBlue | PropVisualKind::ManaCrystalGreen => Vec2::new(0.85, 1.3),
        PropVisualKind::PortalFrame => Vec2::new(2.4, 3.1),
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
            // Stone pedestal
            fill_rect(&mut data, size, 11, 18, 20, 30, [92, 88, 98, 255]);
            fill_rect(&mut data, size, 13, 19, 18, 29, [118, 114, 126, 255]);
            // Bronze bowl
            fill_rect(&mut data, size, 7, 13, 24, 17, [132, 92, 42, 255]);
            fill_rect(&mut data, size, 9, 14, 22, 16, [168, 122, 58, 255]);
            // Pixel flames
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
            // Plinth + robed stone figure
            fill_rect(&mut data, size, 8, 25, 23, 30, [74, 74, 84, 255]);
            fill_rect(&mut data, size, 10, 11, 21, 24, [104, 104, 116, 255]);
            fill_rect(&mut data, size, 12, 12, 19, 23, [128, 128, 140, 255]);
            // Hood & glowing eyes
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
            // Stone archway + glowing violet energy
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
    }

    new_rgba_image(size, size, data)
}

fn generate_mace_hud_sprite() -> Image {
    let size = 64_u32;
    let mut data = vec![0_u8; (size * size * 4) as usize];

    // Wooden shaft angled slightly from bottom-right toward center
    for y in 26..=63 {
        let cx = 32 + ((y - 26) / 6);
        fill_rect(&mut data, size, cx - 3, y, cx + 3, y, [78, 46, 24, 255]);
        fill_rect(&mut data, size, cx - 1, y, cx + 1, y, [108, 68, 36, 255]);
    }
    // Bronze collar
    fill_rect(&mut data, size, 27, 23, 37, 28, [164, 120, 52, 255]);
    // Flanged steel mace head
    fill_rect(&mut data, size, 22, 8, 42, 23, [120, 128, 142, 255]);
    fill_rect(&mut data, size, 26, 6, 38, 24, [166, 174, 190, 255]);
    fill_rect(&mut data, size, 30, 2, 34, 6, [196, 152, 72, 255]);
    // Lateral spikes
    fill_rect(&mut data, size, 17, 13, 21, 17, [182, 188, 202, 255]);
    fill_rect(&mut data, size, 43, 13, 47, 17, [182, 188, 202, 255]);

    new_rgba_image(size, size, data)
}
