//! Deterministic kinematic FPS collision solver and raycaster.

use crate::domain::level::{MaterialTag, RoomDefinition};

const EPSILON: f32 = 1e-4;
const GROUND_PROBE_DIST: f32 = 0.03;

/// Axis-aligned 3D bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb3 {
    /// Minimum corner `[x, y, z]`.
    pub min: [f32; 3],
    /// Maximum corner `[x, y, z]`.
    pub max: [f32; 3],
}

impl Aabb3 {
    /// Builds an axis-aligned bounding box enclosing an upright cylinder at `feet_pos`.
    #[must_use]
    pub fn from_cylinder(feet_pos: [f32; 3], radius: f32, height: f32) -> Self {
        Self {
            min: [feet_pos[0] - radius, feet_pos[1], feet_pos[2] - radius],
            max: [
                feet_pos[0] + radius,
                feet_pos[1] + height,
                feet_pos[2] + radius,
            ],
        }
    }

    /// Returns true if a sphere centered at `center` with `radius` overlaps this box.
    #[must_use]
    pub fn overlaps_sphere(&self, center: [f32; 3], radius: f32) -> bool {
        let cx = center[0].clamp(self.min[0], self.max[0]);
        let cy = center[1].clamp(self.min[1], self.max[1]);
        let cz = center[2].clamp(self.min[2], self.max[2]);
        let dx = center[0] - cx;
        let dy = center[1] - cy;
        let dz = center[2] - cz;
        (dx * dx + dy * dy + dz * dz) < (radius * radius)
    }

    /// Returns true if a vertical cylinder centered in XZ at `pos` with `radius`
    /// and spanning `[pos[1], pos[1] + height]` overlaps this box.
    #[must_use]
    pub fn overlaps_cylinder(&self, pos: [f32; 3], radius: f32, height: f32) -> bool {
        if pos[1] + height <= self.min[1] + EPSILON || pos[1] >= self.max[1] - EPSILON {
            return false;
        }
        self.overlaps_circle_xz(pos[0], pos[2], radius)
    }

    /// Returns true if a 2D circle `(cx, cz, radius)` overlaps the box's XZ footprint.
    #[must_use]
    pub fn overlaps_circle_xz(&self, cx: f32, cz: f32, radius: f32) -> bool {
        let closest_x = cx.clamp(self.min[0], self.max[0]);
        let closest_z = cz.clamp(self.min[2], self.max[2]);
        let dx = cx - closest_x;
        let dz = cz - closest_z;
        (dx * dx + dz * dz) < (radius * radius) - 1e-6
    }

    /// Pushes a circle `(cx, cz, radius)` out of this box's XZ footprint if overlapping.
    fn push_out_xz(&self, cx: f32, cz: f32, radius: f32) -> Option<[f32; 2]> {
        let closest_x = cx.clamp(self.min[0], self.max[0]);
        let closest_z = cz.clamp(self.min[2], self.max[2]);
        let dx = cx - closest_x;
        let dz = cz - closest_z;
        let dist_sq = dx * dx + dz * dz;

        if dist_sq >= radius * radius {
            return None;
        }

        if dist_sq > 1e-8 {
            let dist = dist_sq.sqrt();
            let push = radius - dist + EPSILON;
            return Some([cx + (dx / dist) * push, cz + (dz / dist) * push]);
        }

        // Circle center is inside the box XZ footprint; push out along shallowest axis.
        let left = (cx - self.min[0]).abs();
        let right = (self.max[0] - cx).abs();
        let back = (cz - self.min[2]).abs();
        let front = (self.max[2] - cz).abs();

        let min_pen = left.min(right).min(back).min(front);
        if (min_pen - left).abs() < 1e-6 {
            Some([self.min[0] - radius - EPSILON, cz])
        } else if (min_pen - right).abs() < 1e-6 {
            Some([self.max[0] + radius + EPSILON, cz])
        } else if (min_pen - back).abs() < 1e-6 {
            Some([cx, self.min[2] - radius - EPSILON])
        } else {
            Some([cx, self.max[2] + radius + EPSILON])
        }
    }

    /// Slab intersection test returning distance `t >= 0.0` along `dir`.
    #[must_use]
    pub fn ray_intersect(&self, origin: [f32; 3], dir: [f32; 3], max_distance: f32) -> Option<f32> {
        let mut t_min = 0.0_f32;
        let mut t_max = max_distance;

        for axis in 0..3 {
            if dir[axis].abs() < 1e-8 {
                if origin[axis] < self.min[axis] || origin[axis] > self.max[axis] {
                    return None;
                }
            } else {
                let inv_d = 1.0 / dir[axis];
                let mut t1 = (self.min[axis] - origin[axis]) * inv_d;
                let mut t2 = (self.max[axis] - origin[axis]) * inv_d;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                t_min = t_min.max(t1);
                t_max = t_max.min(t2);
                if t_min > t_max {
                    return None;
                }
            }
        }

        if t_min >= 0.0 && t_min <= max_distance {
            Some(t_min)
        } else {
            None
        }
    }
}

/// Kinematic upright cylinder collider representing players or grounded enemies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CylinderCollider {
    /// Horizontal radius in meters.
    pub radius: f32,
    /// Total height from feet to head in meters.
    pub height: f32,
    /// Maximum vertical step height the collider can climb automatically.
    pub step_height: f32,
}

impl Default for CylinderCollider {
    fn default() -> Self {
        Self {
            radius: 0.4,
            height: 1.8,
            step_height: 0.55,
        }
    }
}

/// Output state after stepping a kinematic collider through the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveResult {
    /// Resolved feet position `[x, y, z]`.
    pub position: [f32; 3],
    /// Resolved velocity `[vx, vy, vz]` after collisions.
    pub velocity: [f32; 3],
    /// True if resting on a supporting floor surface.
    pub grounded: bool,
}

/// Static + door collision geometry extracted from a `RoomDefinition`.
#[derive(Debug, Clone, Default)]
pub struct CollisionWorld {
    solids: Vec<Aabb3>,
    solid_materials: Vec<MaterialTag>,
}

impl CollisionWorld {
    /// Builds a `CollisionWorld` from all movement-blocking solids in a room.
    #[must_use]
    pub fn from_room(room: &RoomDefinition) -> Self {
        let mut solids = Vec::new();
        let mut solid_materials = Vec::new();
        for solid in room.solids.iter().filter(|s| s.blocks_movement) {
            solids.push(Aabb3 {
                min: solid.min,
                max: solid.max,
            });
            solid_materials.push(solid.material);
        }
        Self {
            solids,
            solid_materials,
        }
    }

    /// Creates a `CollisionWorld` directly from a slice of AABBs (useful in tests).
    #[must_use]
    pub fn from_aabbs(solids: Vec<Aabb3>) -> Self {
        let solid_materials = vec![MaterialTag::CryptFloor; solids.len()];
        Self {
            solids,
            solid_materials,
        }
    }

    /// Returns all active blocking AABBs.
    #[must_use]
    pub fn solids(&self) -> &[Aabb3] {
        &self.solids
    }

    /// Returns the architectural material directly beneath `feet_pos`, falling back to `CryptFloor`.
    #[must_use]
    pub fn ground_material_at(&self, feet_pos: [f32; 3], radius: f32) -> MaterialTag {
        let mut best: Option<(f32, MaterialTag)> = None;
        for (idx, aabb) in self.solids.iter().enumerate() {
            if !aabb.overlaps_circle_xz(feet_pos[0], feet_pos[2], radius) {
                continue;
            }
            if aabb.max[1] >= feet_pos[1] - 0.15 && aabb.max[1] <= feet_pos[1] + 0.08 {
                let mat = self
                    .solid_materials
                    .get(idx)
                    .copied()
                    .unwrap_or(MaterialTag::CryptFloor);
                if best.is_none_or(|(best_y, _)| aabb.max[1] > best_y) {
                    best = Some((aabb.max[1], mat));
                }
            }
        }
        best.map_or(MaterialTag::CryptFloor, |(_, mat)| mat)
    }

    /// Advances a cylinder collider with wall sliding, automatic stair step-up, and vertical collision.
    #[must_use]
    pub fn move_and_slide(
        &self,
        position: [f32; 3],
        velocity: [f32; 3],
        collider: CylinderCollider,
        dt: f32,
    ) -> MoveResult {
        let mut pos = position;
        let mut vel = velocity;

        // 1. Horizontal movement with wall sliding and stair step-up.
        let target_x = pos[0] + vel[0] * dt;
        let target_z = pos[2] + vel[2] * dt;

        let flat_pos = self.resolve_horizontal([target_x, pos[1], target_z], collider);
        let flat_dist_sq = (flat_pos[0] - pos[0]).powi(2) + (flat_pos[2] - pos[2]).powi(2);

        // Try stepping up if horizontal progress was hindered while grounded or near ground.
        let mut chose_step = false;
        if let Some(stepped) = self.try_step_up(pos, [target_x, pos[1], target_z], collider) {
            let step_dist_sq = (stepped[0] - pos[0]).powi(2) + (stepped[2] - pos[2]).powi(2);
            if step_dist_sq > flat_dist_sq + 1e-6 {
                pos = stepped;
                chose_step = true;
            }
        }
        if !chose_step {
            pos = flat_pos;
        }

        // Zero horizontal velocity components that were blocked by a wall.
        if dt > 1e-6 {
            let expected_dx = vel[0] * dt;
            let actual_dx = pos[0] - position[0];
            if expected_dx.abs() > 1e-5 && actual_dx.abs() < expected_dx.abs() * 0.1 {
                vel[0] = 0.0;
            }
            let expected_dz = vel[2] * dt;
            let actual_dz = pos[2] - position[2];
            if expected_dz.abs() > 1e-5 && actual_dz.abs() < expected_dz.abs() * 0.1 {
                vel[2] = 0.0;
            }
        }

        // 2. Vertical movement (floor and ceiling resolution).
        let mut grounded = false;
        let target_y = pos[1] + vel[1] * dt;

        if vel[1] <= 0.0 {
            let mut highest_floor: Option<f32> = None;
            for box_aabb in &self.solids {
                if !box_aabb.overlaps_circle_xz(pos[0], pos[2], collider.radius) {
                    continue;
                }
                // Floor top must be below previous feet (plus small tolerance) and above new feet.
                if box_aabb.max[1] <= pos[1] + EPSILON * 4.0
                    && box_aabb.max[1] >= target_y - GROUND_PROBE_DIST
                {
                    highest_floor =
                        Some(highest_floor.map_or(box_aabb.max[1], |h| h.max(box_aabb.max[1])));
                }
            }

            if let Some(floor_y) = highest_floor {
                if target_y <= floor_y + EPSILON {
                    pos[1] = floor_y;
                    vel[1] = 0.0;
                    grounded = true;
                } else {
                    pos[1] = target_y;
                }
            } else {
                pos[1] = target_y;
            }
        } else {
            // Moving upward: check ceiling hit.
            let mut lowest_ceiling: Option<f32> = None;
            for box_aabb in &self.solids {
                if !box_aabb.overlaps_circle_xz(pos[0], pos[2], collider.radius) {
                    continue;
                }
                if box_aabb.min[1] >= pos[1] + collider.height - EPSILON * 4.0
                    && box_aabb.min[1] <= target_y + collider.height
                {
                    lowest_ceiling =
                        Some(lowest_ceiling.map_or(box_aabb.min[1], |c| c.min(box_aabb.min[1])));
                }
            }

            if let Some(ceil_y) = lowest_ceiling {
                pos[1] = (ceil_y - collider.height - EPSILON).max(pos[1]);
                vel[1] = 0.0;
            } else {
                pos[1] = target_y;
            }
        }

        // Probe slightly below feet when stationary to maintain stable grounded state.
        if !grounded && vel[1] <= 0.0 {
            grounded = self.is_grounded_at(pos, collider.radius);
        }

        MoveResult {
            position: pos,
            velocity: vel,
            grounded,
        }
    }

    /// Casts a ray against all blocking solids and returns the closest hit distance.
    #[must_use]
    pub fn raycast(&self, origin: [f32; 3], direction: [f32; 3], max_distance: f32) -> Option<f32> {
        let len_sq =
            direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2];
        if len_sq < 1e-8 || max_distance <= 0.0 {
            return None;
        }
        let inv_len = 1.0 / len_sq.sqrt();
        let dir = [
            direction[0] * inv_len,
            direction[1] * inv_len,
            direction[2] * inv_len,
        ];

        let mut closest: Option<f32> = None;
        for solid in &self.solids {
            if let Some(dist) = solid.ray_intersect(origin, dir, max_distance) {
                closest = Some(closest.map_or(dist, |c| c.min(dist)));
            }
        }
        closest
    }

    /// Returns true if a sphere at `center` with `radius` overlaps any blocking solid.
    #[must_use]
    pub fn sphere_overlaps_solid(&self, center: [f32; 3], radius: f32) -> bool {
        self.solids
            .iter()
            .any(|solid| solid.overlaps_sphere(center, radius))
    }

    fn is_grounded_at(&self, pos: [f32; 3], radius: f32) -> bool {
        self.solids.iter().any(|b| {
            b.overlaps_circle_xz(pos[0], pos[2], radius)
                && (pos[1] - b.max[1]).abs() <= GROUND_PROBE_DIST
        })
    }

    fn resolve_horizontal(&self, mut pos: [f32; 3], collider: CylinderCollider) -> [f32; 3] {
        // Iterate a few passes so corner intersections settle cleanly.
        for _ in 0..4 {
            let mut moved = false;
            for solid in &self.solids {
                if !solid.overlaps_cylinder(pos, collider.radius, collider.height) {
                    continue;
                }
                if let Some([new_x, new_z]) = solid.push_out_xz(pos[0], pos[2], collider.radius) {
                    pos[0] = new_x;
                    pos[2] = new_z;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        pos
    }

    fn try_step_up(
        &self,
        start_pos: [f32; 3],
        target_pos: [f32; 3],
        collider: CylinderCollider,
    ) -> Option<[f32; 3]> {
        let mut best_step_y: Option<f32> = None;

        for solid in &self.solids {
            if !solid.overlaps_circle_xz(target_pos[0], target_pos[2], collider.radius) {
                continue;
            }
            let rise = solid.max[1] - start_pos[1];
            if rise > EPSILON && rise <= collider.step_height + EPSILON {
                best_step_y = Some(best_step_y.map_or(solid.max[1], |y| y.max(solid.max[1])));
            }
        }

        let step_y = best_step_y?;

        // Check ceiling clearance before ascending.
        let elevated_start = [start_pos[0], step_y, start_pos[2]];
        if self.has_any_overlap(elevated_start, collider) {
            return None;
        }

        let resolved = self.resolve_horizontal([target_pos[0], step_y, target_pos[2]], collider);
        if self.has_any_overlap(resolved, collider) {
            return None;
        }
        Some(resolved)
    }

    fn has_any_overlap(&self, pos: [f32; 3], collider: CylinderCollider) -> bool {
        self.solids
            .iter()
            .any(|s| s.overlaps_cylinder(pos, collider.radius, collider.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basic_world() -> CollisionWorld {
        CollisionWorld::from_aabbs(vec![
            // Floor slab: y in [-0.5, 0.0]
            Aabb3 {
                min: [-10.0, -0.5, -10.0],
                max: [10.0, 0.0, 10.0],
            },
            // Wall at z = -3.0 (blocking)
            Aabb3 {
                min: [-5.0, 0.0, -3.5],
                max: [5.0, 3.0, -3.0],
            },
            // Stair step at x in [2.0, 4.0], height 0.35 m
            Aabb3 {
                min: [2.0, 0.0, -2.0],
                max: [4.0, 0.35, 2.0],
            },
            // Ceiling at y in [4.0, 4.5]
            Aabb3 {
                min: [-10.0, 4.0, -10.0],
                max: [10.0, 4.5, 10.0],
            },
        ])
    }

    #[test]
    fn rests_on_floor_when_grounded() {
        let world = basic_world();
        let collider = CylinderCollider::default();
        let res = world.move_and_slide([0.0, 0.0, 0.0], [0.0, -5.0, 0.0], collider, 1.0 / 60.0);
        assert!(res.grounded);
        assert!((res.position[1] - 0.0).abs() < 1e-3);
        assert_eq!(res.velocity[1], 0.0);
    }

    #[test]
    fn slides_along_wall_diagonally() {
        let world = basic_world();
        let collider = CylinderCollider::default();
        // Start just in front of the wall at z = -2.55, moving diagonally into -Z and +X.
        let res = world.move_and_slide([0.0, 0.0, -2.55], [4.0, 0.0, -4.0], collider, 1.0 / 60.0);
        // Should keep moving in +X while stopping outside z = -3.0 + radius.
        assert!(res.position[0] > 0.05);
        assert!(res.position[2] >= -3.0 + collider.radius - 1e-3);
    }

    #[test]
    fn climbs_low_stair_step_automatically() {
        let world = basic_world();
        let collider = CylinderCollider::default();
        // Approach the 0.35 m step at x = 2.0 from x = 1.55.
        let mut pos = [1.55, 0.0, 0.0];
        for _ in 0..20 {
            let res = world.move_and_slide(pos, [4.0, 0.0, 0.0], collider, 1.0 / 60.0);
            pos = res.position;
        }
        assert!(
            pos[0] > 2.0,
            "player should climb onto step, got x={}",
            pos[0]
        );
        assert!(
            (pos[1] - 0.35).abs() < 1e-3,
            "expected y=0.35, got {}",
            pos[1]
        );
    }

    #[test]
    fn blocks_high_wall_above_step_height() {
        let world = basic_world();
        let collider = CylinderCollider::default();
        let mut pos = [0.0, 0.0, -2.5];
        for _ in 0..30 {
            let res = world.move_and_slide(pos, [0.0, 0.0, -5.0], collider, 1.0 / 60.0);
            pos = res.position;
        }
        assert!(pos[2] >= -3.0 + collider.radius - 1e-3);
        assert!((pos[1] - 0.0).abs() < 1e-3);
    }

    #[test]
    fn stops_at_ceiling_when_jumping_high() {
        let world = basic_world();
        let collider = CylinderCollider::default();
        let res = world.move_and_slide([0.0, 2.0, 0.0], [0.0, 120.0, 0.0], collider, 1.0 / 60.0);
        assert!(res.position[1] + collider.height <= 4.0 + 1e-3);
        assert_eq!(res.velocity[1], 0.0);
    }

    #[test]
    fn raycast_hits_wall_and_misses_open_sky() {
        let world = basic_world();
        let hit = world.raycast([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 20.0);
        assert!(hit.is_some());
        assert!((hit.unwrap_or_default() - 3.0).abs() < 1e-3);

        let miss = world.raycast([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 5.0);
        assert!(miss.is_none());
    }

    #[test]
    fn cylinder_aabb_and_sphere_overlap_work_as_expected() {
        let box_aabb = Aabb3::from_cylinder([1.0, 0.0, -2.0], 0.5, 2.0);
        assert_eq!(box_aabb.min, [0.5, 0.0, -2.5]);
        assert_eq!(box_aabb.max, [1.5, 2.0, -1.5]);

        assert!(box_aabb.overlaps_sphere([1.0, 1.0, -1.3], 0.25));
        assert!(!box_aabb.overlaps_sphere([1.0, 1.0, -1.0], 0.25));

        let world = basic_world();
        assert!(world.sphere_overlaps_solid([0.0, 1.0, -2.9], 0.25));
        assert!(!world.sphere_overlaps_solid([0.0, 1.5, 0.0], 0.25));
    }

    #[test]
    fn ground_material_at_distinguishes_surface_tags() {
        use crate::domain::level::SolidBlock;
        let room = RoomDefinition {
            id: "mat_test".to_string(),
            title_de: "Mat".to_string(),
            ambient_color: [0.2, 0.2, 0.2],
            ambient_brightness: 100.0,
            fog_color: [0.05, 0.05, 0.05],
            fog_density: 0.02,
            player_spawn: [0.0, 0.0, 0.0],
            player_yaw_deg: 0.0,
            solids: vec![
                SolidBlock {
                    min: [-10.0, -0.5, -10.0],
                    max: [10.0, 0.0, 10.0],
                    material: MaterialTag::CryptFloor,
                    blocks_movement: true,
                },
                SolidBlock {
                    min: [2.0, 0.0, -2.0],
                    max: [5.0, 0.3, 2.0],
                    material: MaterialTag::DarkWood,
                    blocks_movement: true,
                },
                SolidBlock {
                    min: [-5.0, 0.0, -2.0],
                    max: [-2.0, 0.3, 2.0],
                    material: MaterialTag::RuneStone,
                    blocks_movement: true,
                },
            ],
            lights: vec![],
            props: vec![],
            enemies: vec![],
            seal_reward: None,
            portals: vec![],
            connectors: vec![],
            hazards: vec![],
        };
        let world = CollisionWorld::from_room(&room);
        assert_eq!(
            world.ground_material_at([0.0, 0.0, 0.0], 0.4),
            MaterialTag::CryptFloor
        );
        assert_eq!(
            world.ground_material_at([3.5, 0.3, 0.0], 0.4),
            MaterialTag::DarkWood
        );
        assert_eq!(
            world.ground_material_at([-3.5, 0.3, 0.0], 0.4),
            MaterialTag::RuneStone
        );
    }
}
