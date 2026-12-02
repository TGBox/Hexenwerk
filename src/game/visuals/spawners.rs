//! Dual-visual entity spawners for props, enemies, projectiles, FX, and 3D viewmodels.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::domain::combat::WeaponId;
use crate::domain::enemy::EnemyKind;
use crate::domain::level::{EnemySpawnDef, MaterialTag, PropSpawnDef, PropVisualKind};
use crate::game::state::{RoomScoped, VisualMode};

use super::{
    enemy_sprite_size, mode_visibilities, prop_sprite_size, Billboard, DualVisual, Viewmodel3d,
    Viewmodel3dWeapon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ProjectileVisualKind {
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
    pub(super) wall_materials: HashMap<MaterialTag, Handle<StandardMaterial>>,
    pub(super) sprite_materials: HashMap<PropVisualKind, Handle<StandardMaterial>>,
    pub(super) enemy_sprite_materials: HashMap<EnemyKind, Handle<StandardMaterial>>,
    pub(super) projectile_sprite_materials: HashMap<ProjectileVisualKind, Handle<StandardMaterial>>,
    pub(super) sprite_quad_mesh: Handle<Mesh>,
    pub(super) weapon_hud_images: HashMap<WeaponId, Handle<Image>>,
    pub(super) lowpoly_materials: LowPolyMaterials,
    pub(super) lowpoly_meshes: LowPolyMeshes,
}

pub(super) struct LowPolyMaterials {
    pub(super) stone: Handle<StandardMaterial>,
    pub(super) dark_bronze: Handle<StandardMaterial>,
    pub(super) ember: Handle<StandardMaterial>,
    pub(super) blue_crystal: Handle<StandardMaterial>,
    pub(super) green_crystal: Handle<StandardMaterial>,
    pub(super) frost_crystal: Handle<StandardMaterial>,
    pub(super) lightning_glow: Handle<StandardMaterial>,
    pub(super) spark_gold: Handle<StandardMaterial>,
    pub(super) rune_glow: Handle<StandardMaterial>,
    pub(super) enemy_violet: Handle<StandardMaterial>,
    pub(super) frost_ring: Handle<StandardMaterial>,
    pub(super) steel: Handle<StandardMaterial>,
    pub(super) dark_wood: Handle<StandardMaterial>,
    pub(super) leather: Handle<StandardMaterial>,
    pub(super) crimson: Handle<StandardMaterial>,
    pub(super) shadow_cloth: Handle<StandardMaterial>,
    pub(super) void_black: Handle<StandardMaterial>,
    pub(super) pale_skin: Handle<StandardMaterial>,
    pub(super) bone: Handle<StandardMaterial>,
    pub(super) stone_dark: Handle<StandardMaterial>,
    pub(super) membrane: Handle<StandardMaterial>,
    pub(super) rust_iron: Handle<StandardMaterial>,
    pub(super) eye_violet: Handle<StandardMaterial>,
    pub(super) eye_ember: Handle<StandardMaterial>,
    pub(super) eye_red: Handle<StandardMaterial>,
    pub(super) eye_emerald: Handle<StandardMaterial>,
}

pub(super) struct LowPolyMeshes {
    pub(super) cylinder_pedestal: Handle<Mesh>,
    pub(super) bowl: Handle<Mesh>,
    pub(super) flame_crystal: Handle<Mesh>,
    pub(super) pillar_tall: Handle<Mesh>,
    pub(super) hood_cone: Handle<Mesh>,
    pub(super) orb: Handle<Mesh>,
    pub(super) crystal_shard: Handle<Mesh>,
    pub(super) portal_arch_bar: Handle<Mesh>,
    pub(super) portal_field: Handle<Mesh>,
    pub(super) mace_shaft: Handle<Mesh>,
    pub(super) mace_head: Handle<Mesh>,
    pub(super) mace_spike: Handle<Mesh>,
    pub(super) blade_prism: Handle<Mesh>,
    pub(super) tome_cover: Handle<Mesh>,
    pub(super) tome_page: Handle<Mesh>,
    pub(super) projectile_orb: Handle<Mesh>,
    pub(super) beam_unit: Handle<Mesh>,
    pub(super) spark_cube: Handle<Mesh>,
    pub(super) frost_ring: Handle<Mesh>,
    pub(super) eye: Handle<Mesh>,
}

pub(super) fn lowpoly_crystal_mesh(radius: f32) -> Mesh {
    Sphere::new(radius)
        .mesh()
        .ico(0)
        .unwrap_or_else(|_| Cuboid::from_length(radius * 1.4).mesh().build())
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
