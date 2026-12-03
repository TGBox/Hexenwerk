//! Dual-visual entity spawners for props, enemies, projectiles, FX, and 3D viewmodels.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::domain::combat::WeaponId;
use crate::domain::enemy::EnemyKind;
use crate::domain::level::{EnemySpawnDef, MaterialTag, PropSpawnDef, PropVisualKind};
use crate::game::state::{RoomScoped, VisualMode};

use super::{
    enemy_sprite_size, mode_visibilities, prop_sprite_size, Billboard, DualVisual, SpinProp,
    Viewmodel3d, Viewmodel3dWeapon,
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
    AstralOrb,
    PlagueFlaskOrb,
}

/// Visual material preset for ground hazard and AoE telegraph discs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundZoneStyle {
    CrimsonTelegraph,
    PhaseTelegraph,
    SpikePlate,
    AcidPool,
    FlameJet,
    ChronoField,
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
    pub(super) hood_cone: Handle<Mesh>,
    pub(super) orb: Handle<Mesh>,
    pub(super) crystal_shard: Handle<Mesh>,
    pub(super) portal_arch_bar: Handle<Mesh>,
    pub(super) portal_field: Handle<Mesh>,
    pub(super) mace_shaft: Handle<Mesh>,
    pub(super) mace_spike: Handle<Mesh>,
    pub(super) tome_cover: Handle<Mesh>,
    pub(super) tome_page: Handle<Mesh>,
    pub(super) projectile_orb: Handle<Mesh>,
    pub(super) beam_unit: Handle<Mesh>,
    pub(super) spark_cube: Handle<Mesh>,
    pub(super) frost_ring: Handle<Mesh>,
    pub(super) eye: Handle<Mesh>,
    pub(super) oct_pedestal: Handle<Mesh>,
    pub(super) flared_bowl: Handle<Mesh>,
    pub(super) crystal_spire: Handle<Mesh>,
    pub(super) flame_tongue: Handle<Mesh>,
    pub(super) flanged_mace_head: Handle<Mesh>,
    pub(super) diamond_blade: Handle<Mesh>,
    pub(super) curved_sickle: Handle<Mesh>,
    pub(super) gothic_arch: Handle<Mesh>,
    pub(super) bat_wing: Handle<Mesh>,
    pub(super) armor_torso: Handle<Mesh>,
    pub(super) fluted_column: Handle<Mesh>,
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
        let spawn_part = |commands: &mut Commands,
                          mesh: &Handle<Mesh>,
                          mat: &Handle<StandardMaterial>,
                          tf: Transform| {
            commands
                .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), tf))
                .id()
        };

        match weapon {
            WeaponId::IronMace => {
                // Leather grip, bronze pommel, iron shaft, collar, and 6-flanged mace head
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.leather,
                    Transform::from_xyz(0.0, -0.10, 0.0).with_scale(Vec3::new(1.1, 0.45, 1.1)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, -0.22, 0.0).with_scale(Vec3::new(0.11, 0.08, 0.11)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.0, 0.10, 0.0).with_scale(Vec3::new(0.88, 0.90, 0.88)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.25, 0.0).with_scale(Vec3::new(0.14, 0.09, 0.14)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flanged_mace_head,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.0, 0.37, 0.0),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_spike,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.50, 0.0).with_scale(Vec3::new(0.95, 1.15, 0.95)),
                ));
            }
            WeaponId::SerpentStaff => {
                // Carved bronze stave with collar, twin curved horns, and glowing mana orb
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.fluted_column,
                    &self.lowpoly_materials.dark_wood,
                    Transform::from_xyz(0.0, -0.02, 0.0).with_scale(Vec3::new(0.14, 0.34, 0.14)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.28, -0.01).with_scale(Vec3::new(0.15, 0.10, 0.15)),
                ));
                for side in [-1.0_f32, 1.0_f32] {
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.curved_sickle,
                        &self.lowpoly_materials.dark_bronze,
                        Transform::from_xyz(side * 0.04, 0.37, -0.02)
                            .with_rotation(Quat::from_euler(
                                EulerRot::YXZ,
                                if side < 0.0 {
                                    0.0
                                } else {
                                    std::f32::consts::PI
                                },
                                0.18,
                                side * -0.22,
                            ))
                            .with_scale(Vec3::new(0.55, 0.55, 0.55)),
                    ));
                }
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.orb,
                    &self.lowpoly_materials.blue_crystal,
                    Transform::from_xyz(0.0, 0.44, -0.04).with_scale(Vec3::splat(0.30)),
                ));
            }
            WeaponId::BaneTorch => {
                // Timber handle, iron cup, 4-prong brazier cage, and dual-layer sculpted flame
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_wood,
                    Transform::from_xyz(0.0, -0.04, 0.0).with_scale(Vec3::new(1.05, 0.92, 1.05)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flared_bowl,
                    &self.lowpoly_materials.rust_iron,
                    Transform::from_xyz(0.0, 0.24, 0.0).with_scale(Vec3::new(0.24, 0.42, 0.24)),
                ));
                for i in 0..4 {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_2;
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.crystal_shard,
                        &self.lowpoly_materials.dark_bronze,
                        Transform::from_xyz(angle.cos() * 0.065, 0.34, angle.sin() * 0.065)
                            .with_rotation(Quat::from_euler(EulerRot::YXZ, -angle, 0.0, -0.24))
                            .with_scale(Vec3::new(0.05, 0.24, 0.05)),
                    ));
                }
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flame_tongue,
                    &self.lowpoly_materials.ember,
                    Transform::from_xyz(0.0, 0.31, 0.0).with_scale(Vec3::new(0.36, 0.38, 0.36)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flame_tongue,
                    &self.lowpoly_materials.spark_gold,
                    Transform::from_xyz(0.0, 0.33, 0.0).with_scale(Vec3::new(0.20, 0.26, 0.20)),
                ));
            }
            WeaponId::CrystalDagger => {
                // Wrapped hilt, pommel gem, swept bronze crossguard, and beveled diamond blade
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.leather,
                    Transform::from_xyz(0.0, -0.07, 0.0).with_scale(Vec3::new(0.85, 0.36, 0.85)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.frost_crystal,
                    Transform::from_xyz(0.0, -0.17, 0.0)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                        .with_scale(Vec3::new(0.14, 0.07, 0.14)),
                ));
                for side in [-1.0_f32, 1.0_f32] {
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.diamond_blade,
                        &self.lowpoly_materials.dark_bronze,
                        Transform::from_xyz(side * 0.045, 0.08, 0.0)
                            .with_rotation(Quat::from_rotation_z(-side * 1.28))
                            .with_scale(Vec3::new(0.55, 0.24, 0.85)),
                    ));
                }
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.diamond_blade,
                    &self.lowpoly_materials.frost_crystal,
                    Transform::from_xyz(0.0, 0.10, 0.0),
                ));
            }
            WeaponId::FrostShardStaff => {
                // Silver-steel fluted shaft, cradle collar, and 3-shard crystalline crown
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.fluted_column,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.0, -0.03, 0.0).with_scale(Vec3::new(0.12, 0.35, 0.12)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flared_bowl,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.28, 0.0).with_scale(Vec3::new(0.18, 0.26, 0.18)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.frost_crystal,
                    Transform::from_xyz(0.0, 0.34, 0.0).with_scale(Vec3::new(0.24, 0.22, 0.24)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.blue_crystal,
                    Transform::from_xyz(-0.045, 0.32, 0.01)
                        .with_rotation(Quat::from_rotation_z(0.34))
                        .with_scale(Vec3::new(0.16, 0.16, 0.16)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.frost_crystal,
                    Transform::from_xyz(0.045, 0.32, -0.01)
                        .with_rotation(Quat::from_rotation_z(-0.34))
                        .with_scale(Vec3::new(0.16, 0.16, 0.16)),
                ));
            }
            WeaponId::StormGrimoire => {
                // Open leather covers, bronze spine & corner clasps, emerald pages, hovering storm crystal
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.14, 0.05)
                        .with_rotation(Quat::from_rotation_x(0.28))
                        .with_scale(Vec3::new(1.1, 0.44, 0.9)),
                ));
                for side in [-1.0_f32, 1.0_f32] {
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.tome_cover,
                        &self.lowpoly_materials.leather,
                        Transform::from_xyz(side * 0.075, 0.16, 0.0)
                            .with_rotation(Quat::from_rotation_y(-side * 0.42)),
                    ));
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.spark_cube,
                        &self.lowpoly_materials.dark_bronze,
                        Transform::from_xyz(side * 0.125, 0.24, -0.02)
                            .with_scale(Vec3::new(0.35, 0.55, 0.35)),
                    ));
                }
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.tome_page,
                    &self.lowpoly_materials.green_crystal,
                    Transform::from_xyz(0.0, 0.17, 0.03),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.lightning_glow,
                    Transform::from_xyz(0.0, 0.26, -0.02).with_scale(Vec3::new(0.20, 0.15, 0.20)),
                ));
                for side in [-1.0_f32, 1.0_f32] {
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.diamond_blade,
                        &self.lowpoly_materials.spark_gold,
                        Transform::from_xyz(side * 0.055, 0.29, -0.02)
                            .with_rotation(Quat::from_rotation_z(side * 0.48))
                            .with_scale(Vec3::new(0.24, 0.20, 0.24)),
                    ));
                }
            }
            WeaponId::NightSickle => {
                // Dark wood shaft, bronze bolster, curved steel crescent blade, violet runic edge
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_wood,
                    Transform::from_xyz(0.0, 0.06, 0.0),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.28, 0.0).with_scale(Vec3::new(0.12, 0.10, 0.12)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.curved_sickle,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.01, 0.30, -0.01).with_rotation(Quat::from_euler(
                        EulerRot::YXZ,
                        0.18,
                        0.0,
                        0.12,
                    )),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.curved_sickle,
                    &self.lowpoly_materials.enemy_violet,
                    Transform::from_xyz(-0.005, 0.305, -0.015)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.18, 0.0, 0.14))
                        .with_scale(Vec3::new(1.03, 1.03, 0.60)),
                ));
            }
            WeaponId::DuskCrossbow => {
                // Sculpted stock, rail, twin swept bronze limbs, taut string, and glowing quarrel
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_wood,
                    Transform::from_xyz(0.0, 0.14, -0.05)
                        .with_rotation(Quat::from_rotation_x(1.38))
                        .with_scale(Vec3::new(1.25, 0.90, 1.25)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.portal_arch_bar,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.0, 0.20, -0.14).with_scale(Vec3::new(0.05, 0.03, 0.36)),
                ));
                for side in [-1.0_f32, 1.0_f32] {
                    children.push(spawn_part(
                        commands,
                        &self.lowpoly_meshes.curved_sickle,
                        &self.lowpoly_materials.dark_bronze,
                        Transform::from_xyz(side * 0.03, 0.20, -0.25)
                            .with_rotation(Quat::from_euler(
                                EulerRot::YXZ,
                                if side < 0.0 { 1.35 } else { -1.35 },
                                1.57,
                                0.0,
                            ))
                            .with_scale(Vec3::new(0.68, 0.68, 0.68)),
                    ));
                }
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.diamond_blade,
                    &self.lowpoly_materials.enemy_violet,
                    Transform::from_xyz(0.0, 0.22, -0.18)
                        .with_rotation(Quat::from_rotation_x(-1.38))
                        .with_scale(Vec3::new(0.75, 0.70, 0.75)),
                ));
            }
            WeaponId::HexCenser => {
                // Bronze grip, curved crane arm, chain links, and faceted octagonal thurible
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::new(0.90, 0.80, 0.90)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.curved_sickle,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.24, 0.01)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, -1.57, 0.0, -0.25))
                        .with_scale(Vec3::new(0.55, 0.55, 0.55)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.0, 0.33, -0.11).with_scale(Vec3::new(0.28, 0.30, 0.28)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flared_bowl,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.22, -0.11).with_scale(Vec3::new(0.20, 0.32, 0.20)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.28, -0.11)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                        .with_scale(Vec3::new(0.18, 0.12, 0.18)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.green_crystal,
                    Transform::from_xyz(0.0, 0.23, -0.11).with_scale(Vec3::new(0.22, 0.16, 0.22)),
                ));
            }
            WeaponId::SoulScythe => {
                // Dark bronze haft with sweeping crescent steel blade and crimson focus orb
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::new(1.0, 1.35, 1.0)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.curved_sickle,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(-0.08, 0.42, -0.10)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.25, -1.25, 0.4))
                        .with_scale(Vec3::new(1.25, 1.25, 1.25)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.orb,
                    &self.lowpoly_materials.crimson,
                    Transform::from_xyz(0.0, 0.40, -0.02).with_scale(Vec3::splat(0.24)),
                ));
            }
            WeaponId::PlagueFlask => {
                // Faceted green alchemical flask with bronze stopper neck
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, -0.02, -0.04).with_scale(Vec3::new(0.28, 0.26, 0.28)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.orb,
                    &self.lowpoly_materials.green_crystal,
                    Transform::from_xyz(0.0, 0.12, -0.04).with_scale(Vec3::splat(0.55)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.flared_bowl,
                    &self.lowpoly_materials.steel,
                    Transform::from_xyz(0.0, 0.24, -0.04).with_scale(Vec3::new(0.22, 0.28, 0.22)),
                ));
            }
            WeaponId::BloodLance => {
                // Crimson rune crystal lance with bronze crossguard
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.mace_shaft,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(0.95, 1.1, 0.95)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.oct_pedestal,
                    &self.lowpoly_materials.dark_bronze,
                    Transform::from_xyz(0.0, 0.24, -0.02).with_scale(Vec3::new(0.32, 0.10, 0.16)),
                ));
                children.push(spawn_part(
                    commands,
                    &self.lowpoly_meshes.crystal_spire,
                    &self.lowpoly_materials.crimson,
                    Transform::from_xyz(0.0, 0.44, -0.08)
                        .with_rotation(Quat::from_rotation_x(-0.22))
                        .with_scale(Vec3::new(0.45, 0.72, 0.45)),
                ));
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
            WeaponId::PlagueFlask => (
                ProjectileVisualKind::PlagueFlaskOrb,
                self.lowpoly_materials.green_crystal.clone(),
                Color::srgb(0.32, 0.96, 0.48),
                0.46,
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
            WeaponId::HexCenser | WeaponId::PlagueFlask => {
                self.lowpoly_materials.green_crystal.clone()
            }
            WeaponId::SoulScythe | WeaponId::BloodLance => self.lowpoly_materials.crimson.clone(),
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
            EnemyKind::AstralArchon => (
                ProjectileVisualKind::AstralOrb,
                self.lowpoly_materials.frost_crystal.clone(),
                Color::srgb(0.45, 0.85, 1.0),
                0.55,
            ),
            EnemyKind::RuneSummoner => (
                ProjectileVisualKind::SerpentBolt,
                self.lowpoly_materials.blue_crystal.clone(),
                Color::srgb(0.36, 0.78, 1.0),
                0.42,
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

    /// Spawns an expanding warning disc marking an incoming boss AoE strike.
    pub fn spawn_telegraph_ring(
        &self,
        commands: &mut Commands,
        position: Vec3,
        initial_radius: f32,
        is_phase_two: bool,
    ) -> Entity {
        let material = if is_phase_two {
            self.lowpoly_materials.eye_violet.clone()
        } else {
            self.lowpoly_materials.crimson.clone()
        };
        let r = initial_radius.max(0.4);
        commands
            .spawn((
                RoomScoped,
                Mesh3d(self.lowpoly_meshes.frost_ring.clone()),
                MeshMaterial3d(material),
                Transform::from_translation(position + Vec3::new(0.0, 0.06, 0.0))
                    .with_scale(Vec3::new(r, 0.45, r)),
            ))
            .id()
    }

    /// Spawns a persistent ground hazard or lingering effect disc.
    pub fn spawn_ground_zone(
        &self,
        commands: &mut Commands,
        position: Vec3,
        radius: f32,
        style: GroundZoneStyle,
    ) -> Entity {
        let material = match style {
            GroundZoneStyle::CrimsonTelegraph | GroundZoneStyle::SpikePlate => {
                self.lowpoly_materials.crimson.clone()
            }
            GroundZoneStyle::PhaseTelegraph => self.lowpoly_materials.eye_violet.clone(),
            GroundZoneStyle::AcidPool => self.lowpoly_materials.green_crystal.clone(),
            GroundZoneStyle::FlameJet => self.lowpoly_materials.ember.clone(),
            GroundZoneStyle::ChronoField => self.lowpoly_materials.frost_ring.clone(),
        };
        let r = radius.max(0.4);
        commands
            .spawn((
                RoomScoped,
                Mesh3d(self.lowpoly_meshes.frost_ring.clone()),
                MeshMaterial3d(material),
                Transform::from_translation(position + Vec3::new(0.0, 0.04, 0.0))
                    .with_scale(Vec3::new(r, 0.5, r)),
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
                    Transform::from_xyz(0.0, 0.72, 0.0).with_scale(Vec3::new(1.55, 1.95, 1.32)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.36, 0.0).with_scale(Vec3::new(0.88, 0.78, 0.72)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 1.62, 0.0).with_scale(Vec3::new(0.56, 0.22, 0.46)),
                ));
                parts.push(
                    self.creature_part(
                        commands,
                        &m.hood_cone,
                        &mat.shadow_cloth,
                        Transform::from_xyz(0.0, 1.92, 0.05)
                            .with_rotation(Quat::from_rotation_x(0.38))
                            .with_scale(Vec3::new(0.84, 0.96, 0.84)),
                    ),
                );
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 1.80, 0.16).with_scale(Vec3::new(0.55, 0.72, 0.35)),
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
                    let shoulder = Vec3::new(side * 0.32, 1.58, 0.02);
                    let elbow = Vec3::new(side * 0.42, 1.05, 0.12);
                    let wrist = Vec3::new(side * 0.38, 0.50, 0.20);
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
                // Chiseled gargoyle cranium, glowing maw, swept horns, jagged bat wings, flame tail
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.stone,
                    Transform::from_xyz(0.0, 0.84, 0.0).with_scale(Vec3::new(0.75, 0.58, 0.78)),
                ));
                parts.push(
                    self.creature_part(
                        commands,
                        &m.oct_pedestal,
                        &mat.stone_dark,
                        Transform::from_xyz(0.0, 0.96, 0.12)
                            .with_rotation(Quat::from_rotation_x(0.24))
                            .with_scale(Vec3::new(0.42, 0.26, 0.46)),
                    ),
                );
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 0.58, 0.14).with_scale(Vec3::new(1.0, 0.55, 0.95)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.eye_ember,
                    Transform::from_xyz(0.0, 0.58, 0.30).with_scale(Vec3::new(0.45, 0.28, 0.30)),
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
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.curved_sickle,
                            &mat.stone_dark,
                            Transform::from_xyz(side * 0.18, 1.06, -0.02)
                                .with_rotation(Quat::from_euler(
                                    EulerRot::YXZ,
                                    if side > 0.0 {
                                        0.4
                                    } else {
                                        std::f32::consts::PI - 0.4
                                    },
                                    0.0,
                                    -side * 0.25,
                                ))
                                .with_scale(Vec3::new(0.95, 0.95, 1.2)),
                        ),
                    );
                    // Sculpted jagged wing membrane + leading bone spar
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.bat_wing,
                            &mat.membrane,
                            Transform::from_xyz(side * 0.24, 0.92, -0.10)
                                .with_rotation(Quat::from_rotation_y(if side > 0.0 {
                                    0.32
                                } else {
                                    std::f32::consts::PI - 0.32
                                }))
                                .with_scale(Vec3::new(1.15, 1.15, 1.0)),
                        ),
                    );
                    parts.push(self.creature_limb(
                        commands,
                        &mat.stone_dark,
                        Vec3::new(side * 0.24, 0.92, -0.10),
                        Vec3::new(side * 1.05, 1.38, -0.34),
                        0.05,
                    ));
                }
                parts.push(
                    self.creature_part(
                        commands,
                        &m.flame_tongue,
                        &mat.ember,
                        Transform::from_xyz(0.0, 0.56, 0.0)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                            .with_scale(Vec3::new(0.75, 0.85, 0.75)),
                    ),
                );
            }
            EnemyKind::IronGolem => {
                // Octagonal greaves, beveled torso, sloped pauldrons, spiked flanged crusher fists
                for side in [-1.0_f32, 1.0] {
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.oct_pedestal,
                            &mat.rust_iron,
                            Transform::from_xyz(side * 0.28, 0.42, 0.0)
                                .with_scale(Vec3::new(0.50, 1.15, 0.50)),
                        ),
                    );
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.oct_pedestal,
                            &mat.rust_iron,
                            Transform::from_xyz(side * 0.66, 1.88, 0.06)
                                .with_rotation(Quat::from_rotation_z(-side * 0.32))
                                .with_scale(Vec3::new(0.62, 0.55, 0.62)),
                        ),
                    );
                    parts.push(self.creature_limb(
                        commands,
                        &mat.steel,
                        Vec3::new(side * 0.78, 1.80, 0.12),
                        Vec3::new(side * 0.90, 0.58, 0.32),
                        0.28,
                    ));
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.flanged_mace_head,
                            &mat.rust_iron,
                            Transform::from_xyz(side * 0.90, 0.40, 0.36)
                                .with_scale(Vec3::new(1.85, 1.45, 1.85)),
                        ),
                    );
                }
                parts.push(
                    self.creature_part(
                        commands,
                        &m.armor_torso,
                        &mat.steel,
                        Transform::from_xyz(0.0, 1.40, 0.04)
                            .with_rotation(Quat::from_rotation_x(0.18))
                            .with_scale(Vec3::new(1.38, 1.05, 1.02)),
                    ),
                );
                parts.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.rust_iron,
                    Transform::from_xyz(0.0, 1.98, 0.24).with_scale(Vec3::new(0.54, 0.56, 0.54)),
                ));
                parts.push(self.creature_limb(
                    commands,
                    &mat.eye_red,
                    Vec3::new(0.0, 1.86, 0.49),
                    Vec3::new(0.0, 2.10, 0.49),
                    0.035,
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.flame_tongue,
                    &mat.eye_red,
                    Transform::from_xyz(0.0, 1.28, 0.36).with_scale(Vec3::new(0.45, 0.48, 0.45)),
                ));
                for x in [-0.12_f32, 0.0, 0.12] {
                    parts.push(self.creature_limb(
                        commands,
                        &mat.rust_iron,
                        Vec3::new(x, 1.22, 0.52),
                        Vec3::new(x, 1.68, 0.50),
                        0.04,
                    ));
                }
            }
            EnemyKind::SanctuaryBoss => {
                // Layered sovereign robe, sculpted chest mantle, ribcage, burning heart, antlered skull
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.10, 0.0).with_scale(Vec3::new(2.7, 2.85, 2.3)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 2.02, 0.0).with_scale(Vec3::new(1.45, 0.95, 1.05)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 2.36, 0.0).with_scale(Vec3::new(1.08, 0.28, 0.82)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 2.0, 0.28).with_scale(Vec3::new(1.2, 1.3, 0.6)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.flame_tongue,
                    &mat.crimson,
                    Transform::from_xyz(0.0, 1.84, 0.33).with_scale(Vec3::new(0.55, 0.60, 0.55)),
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
                parts.push(
                    self.creature_part(
                        commands,
                        &m.armor_torso,
                        &mat.bone,
                        Transform::from_xyz(0.0, 2.75, 0.12)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                            .with_scale(Vec3::new(0.65, 0.55, 0.60)),
                    ),
                );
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
                // Tailored coat, leather belt, brass crucible tank, beaked skull mask, glowing vials
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 0.72, 0.0).with_scale(Vec3::new(1.55, 1.95, 1.35)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.34, 0.0).with_scale(Vec3::new(0.86, 0.76, 0.74)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.leather,
                    Transform::from_xyz(0.0, 1.05, 0.0).with_scale(Vec3::new(0.60, 0.18, 0.50)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.fluted_column,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 1.26, -0.28).with_scale(Vec3::new(0.65, 0.48, 0.65)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.green_crystal,
                    Transform::from_xyz(0.0, 1.78, -0.28).with_scale(Vec3::splat(0.58)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.bone,
                    Transform::from_xyz(0.0, 1.78, 0.08).with_scale(Vec3::new(0.38, 0.36, 0.42)),
                ));
                parts.push(
                    self.creature_part(
                        commands,
                        &m.diamond_blade,
                        &mat.pale_skin,
                        Transform::from_xyz(0.0, 1.74, 0.18)
                            .with_rotation(Quat::from_rotation_x(1.75))
                            .with_scale(Vec3::new(1.25, 0.82, 1.35)),
                    ),
                );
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
                        &m.crystal_spire,
                        &mat.green_crystal,
                        Transform::from_xyz(side * 0.42, 0.88, 0.26).with_scale(Vec3::splat(0.38)),
                    ));
                }
            }
            EnemyKind::ArchAlchemist => {
                // Sovereign armored mantle, glowing alchemy core, beaked crest, twin bronze pylons
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.10, 0.0).with_scale(Vec3::new(2.5, 2.75, 2.1)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.92, 0.0).with_scale(Vec3::new(1.38, 0.92, 1.02)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 1.92, 0.26).with_scale(Vec3::new(1.15, 1.2, 0.55)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.green_crystal,
                    Transform::from_xyz(0.0, 1.92, 0.34).with_scale(Vec3::splat(0.52)),
                ));
                parts.push(
                    self.creature_part(
                        commands,
                        &m.armor_torso,
                        &mat.bone,
                        Transform::from_xyz(0.0, 2.66, 0.10)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                            .with_scale(Vec3::new(0.62, 0.52, 0.62)),
                    ),
                );
                parts.push(
                    self.creature_part(
                        commands,
                        &m.diamond_blade,
                        &mat.bone,
                        Transform::from_xyz(0.0, 2.62, 0.24)
                            .with_rotation(Quat::from_rotation_x(1.85))
                            .with_scale(Vec3::new(1.5, 1.05, 1.6)),
                    ),
                );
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
                            &m.fluted_column,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.46, 2.15, -0.25)
                                .with_scale(Vec3::new(0.55, 0.72, 0.55)),
                        ),
                    );
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.flared_bowl,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.46, 2.72, -0.25)
                                .with_scale(Vec3::new(0.45, 0.48, 0.45)),
                        ),
                    );
                    parts.push(self.creature_part(
                        commands,
                        &m.crystal_spire,
                        &mat.green_crystal,
                        Transform::from_xyz(side * 0.46, 2.98, -0.25).with_scale(Vec3::splat(0.58)),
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
                            &m.crystal_spire,
                            &mat.green_crystal,
                            Transform::from_xyz(hand.x, hand.y - 0.06, hand.z)
                                .with_scale(Vec3::splat(0.42)),
                        ),
                    );
                }
            }
            EnemyKind::ShadowAssassin => {
                // Sleek obsidian cloak, crimson scarf, violet eyes, and twin crescent daggers
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 0.78, 0.0).with_scale(Vec3::new(1.5, 2.0, 1.3)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.32, 0.0).with_scale(Vec3::new(0.74, 0.68, 0.58)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.crimson,
                    Transform::from_xyz(0.0, 1.54, 0.0).with_scale(Vec3::new(0.48, 0.16, 0.44)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 1.66, 0.06).with_scale(Vec3::splat(0.62)),
                ));
                for side in [-1.0_f32, 1.0] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_violet,
                        Transform::from_xyz(side * 0.07, 1.68, 0.22),
                    ));
                    parts.push(self.creature_limb(
                        commands,
                        &mat.shadow_cloth,
                        Vec3::new(side * 0.24, 1.38, 0.02),
                        Vec3::new(side * 0.36, 0.92, 0.24),
                        0.08,
                    ));
                    parts.push(self.creature_part(
                        commands,
                        &m.curved_sickle,
                        &mat.steel,
                        Transform::from_xyz(side * 0.38, 0.80, 0.34).with_scale(Vec3::splat(0.65)),
                    ));
                }
            }
            EnemyKind::RuneSummoner => {
                // Indigo hooded mage with horned bronze crest and levitating rune spire
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 0.92, 0.0).with_scale(Vec3::new(1.75, 2.35, 1.45)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 1.58, 0.0).with_scale(Vec3::new(0.92, 0.28, 0.72)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.blue_crystal,
                    Transform::from_xyz(0.0, 1.42, 0.28).with_scale(Vec3::splat(0.42)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 1.90, 0.05).with_scale(Vec3::splat(0.68)),
                ));
                for side in [-1.0_f32, 1.0] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.frost_crystal,
                        Transform::from_xyz(side * 0.08, 1.92, 0.24),
                    ));
                    parts.push(
                        self.creature_part(
                            commands,
                            &m.crystal_shard,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.18, 2.18, 0.0)
                                .with_rotation(Quat::from_rotation_z(-side * 0.32))
                                .with_scale(Vec3::new(0.16, 0.55, 0.16)),
                        ),
                    );
                }
            }
            EnemyKind::AstralArchon => {
                // Levitating astral sovereign with swept bronze wing blades and radiant frost-blue core
                parts.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.shadow_cloth,
                    Transform::from_xyz(0.0, 1.28, 0.0).with_scale(Vec3::new(2.2, 2.6, 1.8)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.steel,
                    Transform::from_xyz(0.0, 2.02, 0.0).with_scale(Vec3::new(1.32, 0.92, 0.95)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.frost_crystal,
                    Transform::from_xyz(0.0, 2.02, 0.34).with_scale(Vec3::splat(0.62)),
                ));
                parts.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 2.74, 0.06).with_scale(Vec3::splat(0.88)),
                ));
                for (x, y) in [(-0.11, 2.76), (0.11, 2.76), (0.0, 2.90)] {
                    parts.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.frost_crystal,
                        Transform::from_xyz(x, y, 0.34),
                    ));
                }
                for side in [-1.0_f32, 1.0] {
                    parts.push(self.creature_part(
                        commands,
                        &m.bat_wing,
                        &mat.dark_bronze,
                        Transform::from_xyz(side * 0.72, 2.15, -0.18).with_scale(Vec3::new(
                            side * 1.45,
                            1.55,
                            1.3,
                        )),
                    ));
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
        let m = &self.lowpoly_meshes;
        let mat = &self.lowpoly_materials;
        let mut children = Vec::new();

        match kind {
            PropVisualKind::Brazier => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone_dark,
                    Transform::from_xyz(0.0, 0.10, 0.0).with_scale(Vec3::new(1.18, 0.28, 1.18)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone,
                    Transform::from_xyz(0.0, 0.44, 0.0).with_scale(Vec3::new(0.88, 0.78, 0.88)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.flared_bowl,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 0.84, 0.0).with_scale(Vec3::new(0.95, 1.0, 0.95)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.flame_tongue,
                    &mat.ember,
                    Transform::from_xyz(0.0, 0.90, 0.0).with_scale(Vec3::new(1.05, 1.35, 1.05)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.flame_tongue,
                    &mat.spark_gold,
                    Transform::from_xyz(0.0, 0.94, 0.0).with_scale(Vec3::new(0.62, 0.95, 0.62)),
                ));
            }
            PropVisualKind::StoneRelic => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone,
                    Transform::from_xyz(0.0, 0.24, 0.0).with_scale(Vec3::new(0.95, 0.66, 0.95)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.flared_bowl,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 0.56, 0.0).with_scale(Vec3::new(0.62, 0.65, 0.62)),
                ));
                let spinner = commands
                    .spawn((Transform::from_xyz(0.0, 0.96, 0.0), SpinProp { speed: 1.2 }))
                    .id();
                let core = self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.ember,
                    Transform::from_scale(Vec3::new(0.82, 0.68, 0.82)),
                );
                let mut spin_parts = vec![core];
                for i in 0..3 {
                    let angle = i as f32 * (std::f32::consts::TAU / 3.0);
                    spin_parts.push(
                        self.creature_part(
                            commands,
                            &m.diamond_blade,
                            &mat.spark_gold,
                            Transform::from_xyz(angle.cos() * 0.28, -0.05, angle.sin() * 0.28)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, -angle, 0.0, -0.25))
                                .with_scale(Vec3::splat(0.75)),
                        ),
                    );
                }
                commands.entity(spinner).add_children(&spin_parts);
                children.push(spinner);
            }
            PropVisualKind::AcolyteStatue => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone_dark,
                    Transform::from_xyz(0.0, 0.34, 0.0).with_scale(Vec3::new(1.12, 0.95, 1.12)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.hood_cone,
                    &mat.stone,
                    Transform::from_xyz(0.0, 1.06, 0.0).with_scale(Vec3::new(1.38, 1.55, 1.15)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.stone,
                    Transform::from_xyz(0.0, 1.68, 0.0).with_scale(Vec3::new(0.95, 0.85, 0.80)),
                ));
                for side in [-1.0_f32, 1.0] {
                    children.push(
                        self.creature_part(
                            commands,
                            &m.oct_pedestal,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.42, 1.94, 0.0)
                                .with_rotation(Quat::from_rotation_z(-side * 0.3))
                                .with_scale(Vec3::new(0.38, 0.26, 0.38)),
                        ),
                    );
                    children.push(self.creature_part(
                        commands,
                        &m.eye,
                        &mat.eye_ember,
                        Transform::from_xyz(side * 0.075, 2.22, 0.20),
                    ));
                }
                children.push(
                    self.creature_part(
                        commands,
                        &m.hood_cone,
                        &mat.dark_bronze,
                        Transform::from_xyz(0.0, 2.34, 0.03)
                            .with_rotation(Quat::from_rotation_x(0.32))
                            .with_scale(Vec3::new(0.88, 1.0, 0.88)),
                    ),
                );
                children.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.void_black,
                    Transform::from_xyz(0.0, 2.20, 0.14).with_scale(Vec3::new(0.55, 0.68, 0.36)),
                ));
            }
            PropVisualKind::ManaCrystalBlue | PropVisualKind::ManaCrystalGreen => {
                let crystal_mat = if matches!(kind, PropVisualKind::ManaCrystalBlue) {
                    &mat.blue_crystal
                } else {
                    &mat.green_crystal
                };
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone_dark,
                    Transform::from_xyz(0.0, 0.14, 0.0).with_scale(Vec3::new(0.82, 0.38, 0.82)),
                ));
                let cluster = commands
                    .spawn((Transform::default(), SpinProp { speed: 1.1 }))
                    .id();
                let mut shards = vec![self.creature_part(
                    commands,
                    &m.crystal_spire,
                    crystal_mat,
                    Transform::from_xyz(0.0, 0.78, 0.0).with_scale(Vec3::new(0.95, 1.18, 0.95)),
                )];
                for i in 0..3 {
                    let angle = i as f32 * (std::f32::consts::TAU / 3.0) + 0.4;
                    shards.push(
                        self.creature_part(
                            commands,
                            &m.crystal_spire,
                            crystal_mat,
                            Transform::from_xyz(angle.cos() * 0.18, 0.52, angle.sin() * 0.18)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, -angle, 0.0, -0.34))
                                .with_scale(Vec3::new(0.58, 0.68, 0.58)),
                        ),
                    );
                }
                commands.entity(cluster).add_children(&shards);
                children.push(cluster);
            }
            PropVisualKind::PortalFrame => {
                for side in [-1.0_f32, 1.0] {
                    children.push(
                        self.creature_part(
                            commands,
                            &m.oct_pedestal,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.92, 0.18, 0.0)
                                .with_scale(Vec3::new(0.88, 0.50, 0.88)),
                        ),
                    );
                    children.push(
                        self.creature_part(
                            commands,
                            &m.fluted_column,
                            &mat.stone,
                            Transform::from_xyz(side * 0.92, 1.15, 0.0)
                                .with_scale(Vec3::new(1.02, 1.05, 1.02)),
                        ),
                    );
                    children.push(
                        self.creature_part(
                            commands,
                            &m.oct_pedestal,
                            &mat.dark_bronze,
                            Transform::from_xyz(side * 0.92, 2.04, 0.0)
                                .with_scale(Vec3::new(0.76, 0.36, 0.76)),
                        ),
                    );
                    children.push(
                        self.creature_part(
                            commands,
                            &m.crystal_spire,
                            &mat.rune_glow,
                            Transform::from_xyz(side * 0.92, 2.28, 0.22)
                                .with_scale(Vec3::new(0.40, 0.42, 0.40)),
                        ),
                    );
                }
                children.push(self.creature_part(
                    commands,
                    &m.gothic_arch,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 2.02, 0.0),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.portal_field,
                    &mat.rune_glow,
                    Transform::from_xyz(0.0, 1.38, 0.0).with_scale(Vec3::new(0.95, 1.08, 1.0)),
                ));
            }
            PropVisualKind::RuneTargetDummy => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone,
                    Transform::from_xyz(0.0, 0.22, 0.0).with_scale(Vec3::new(0.92, 0.62, 0.92)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.fluted_column,
                    &mat.dark_wood,
                    Transform::from_xyz(0.0, 0.68, 0.0).with_scale(Vec3::new(0.55, 0.45, 0.55)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.armor_torso,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 1.24, 0.0).with_scale(Vec3::new(1.12, 0.98, 0.88)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.crimson,
                    Transform::from_xyz(0.0, 1.26, 0.24).with_scale(Vec3::new(0.62, 0.48, 0.52)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.leather,
                    Transform::from_xyz(0.0, 1.88, 0.0).with_scale(Vec3::new(0.46, 0.52, 0.46)),
                ));
                for side in [-1.0_f32, 1.0] {
                    children.push(
                        self.creature_part(
                            commands,
                            &m.oct_pedestal,
                            &mat.rust_iron,
                            Transform::from_xyz(side * 0.46, 1.54, 0.0)
                                .with_rotation(Quat::from_rotation_z(-side * 0.35))
                                .with_scale(Vec3::new(0.42, 0.26, 0.42)),
                        ),
                    );
                    children.push(
                        self.creature_part(
                            commands,
                            &m.curved_sickle,
                            &mat.bone,
                            Transform::from_xyz(side * 0.14, 1.98, 0.0)
                                .with_rotation(Quat::from_euler(
                                    EulerRot::YXZ,
                                    if side > 0.0 {
                                        0.0
                                    } else {
                                        std::f32::consts::PI
                                    },
                                    0.0,
                                    -side * 0.25,
                                ))
                                .with_scale(Vec3::splat(0.75)),
                        ),
                    );
                }
            }
            PropVisualKind::WingSeal => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 0.24, 0.0).with_scale(Vec3::new(0.92, 0.65, 0.92)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.flared_bowl,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 0.56, 0.0).with_scale(Vec3::new(0.72, 0.65, 0.72)),
                ));
                let seal_rotor = commands
                    .spawn((Transform::from_xyz(0.0, 1.12, 0.0), SpinProp { speed: 1.6 }))
                    .id();
                let mut seal_parts = vec![
                    self.creature_part(
                        commands,
                        &m.crystal_spire,
                        &mat.spark_gold,
                        Transform::from_scale(Vec3::new(1.02, 1.08, 1.02)),
                    ),
                    self.creature_part(
                        commands,
                        &m.orb,
                        &mat.rune_glow,
                        Transform::from_scale(Vec3::splat(1.25)),
                    ),
                ];
                for i in 0..4 {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_2;
                    seal_parts.push(
                        self.creature_part(
                            commands,
                            &m.diamond_blade,
                            &mat.spark_gold,
                            Transform::from_xyz(angle.cos() * 0.28, -0.08, angle.sin() * 0.28)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, -angle, 0.0, -0.58))
                                .with_scale(Vec3::new(1.2, 0.95, 1.1)),
                        ),
                    );
                }
                commands.entity(seal_rotor).add_children(&seal_parts);
                children.push(seal_rotor);
            }
            PropVisualKind::DestructibleUrn => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.rust_iron,
                    Transform::from_xyz(0.0, 0.34, 0.0).with_scale(Vec3::new(0.82, 0.92, 0.82)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.flared_bowl,
                    &mat.dark_bronze,
                    Transform::from_xyz(0.0, 0.72, 0.0).with_scale(Vec3::new(0.52, 0.45, 0.52)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.spark_gold,
                    Transform::from_xyz(0.0, 0.48, 0.0).with_scale(Vec3::new(0.32, 0.32, 0.78)),
                ));
            }
            PropVisualKind::RuneCrystal => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone_dark,
                    Transform::from_xyz(0.0, 0.16, 0.0).with_scale(Vec3::new(0.82, 0.45, 0.82)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.crystal_spire,
                    &mat.blue_crystal,
                    Transform::from_xyz(0.0, 0.68, 0.0).with_scale(Vec3::new(0.75, 0.82, 0.75)),
                ));
            }
            PropVisualKind::AlchemicalBarrel => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.dark_wood,
                    Transform::from_xyz(0.0, 0.44, 0.0).with_scale(Vec3::new(0.90, 1.22, 0.90)),
                ));
                children.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.green_crystal,
                    Transform::from_xyz(0.0, 0.92, 0.0).with_scale(Vec3::splat(0.45)),
                ));
            }
            PropVisualKind::RuneSwitch => {
                children.push(self.creature_part(
                    commands,
                    &m.oct_pedestal,
                    &mat.stone,
                    Transform::from_xyz(0.0, 0.35, 0.0).with_scale(Vec3::new(0.72, 0.95, 0.72)),
                ));
                children.push(
                    self.creature_part(
                        commands,
                        &m.mace_shaft,
                        &mat.dark_bronze,
                        Transform::from_xyz(0.10, 0.82, 0.0)
                            .with_rotation(Quat::from_rotation_z(-0.35))
                            .with_scale(Vec3::new(0.95, 0.65, 0.95)),
                    ),
                );
                children.push(self.creature_part(
                    commands,
                    &m.orb,
                    &mat.spark_gold,
                    Transform::from_xyz(0.20, 1.02, 0.0).with_scale(Vec3::splat(0.42)),
                ));
            }
        }

        commands.entity(root).add_children(&children);
        root
    }
}
