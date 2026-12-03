//! Procedural flat-faceted low-poly 3D mesh builders for props, weapons, and creatures.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Duplicates shared vertices per triangle and computes crisp flat face normals.
fn faceted_mesh(positions: &[[f32; 3]], indices: &[u32]) -> Mesh {
    let mut flat_pos = Vec::with_capacity(indices.len());
    let mut flat_norm = Vec::with_capacity(indices.len());
    let mut flat_uv = Vec::with_capacity(indices.len());
    let mut flat_idx = Vec::with_capacity(indices.len());

    for tri in indices.as_chunks::<3>().0 {
        let a = Vec3::from_array(positions[tri[0] as usize]);
        let b = Vec3::from_array(positions[tri[1] as usize]);
        let c = Vec3::from_array(positions[tri[2] as usize]);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let n = if normal.length_squared() > 1e-6 {
            normal.to_array()
        } else {
            [0.0, 1.0, 0.0]
        };

        let base = flat_pos.len() as u32;
        flat_pos.push(a.to_array());
        flat_pos.push(b.to_array());
        flat_pos.push(c.to_array());
        flat_norm.extend_from_slice(&[n, n, n]);
        flat_uv.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
        flat_idx.extend_from_slice(&[base, base + 1, base + 2]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, flat_pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, flat_norm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, flat_uv);
    mesh.insert_indices(Indices::U32(flat_idx));
    mesh
}

fn push_quad(indices: &mut Vec<u32>, a: u32, b: u32, c: u32, d: u32) {
    indices.extend_from_slice(&[a, b, c, a, c, d]);
}

/// Builds a vertical tapered n-gon prism centered at Y=0 (`-height/2..=+height/2`).
pub(super) fn tapered_prism_mesh(sides: usize, bottom_r: f32, top_r: f32, height: f32) -> Mesh {
    let sides = sides.max(3);
    let hy = height * 0.5;
    let mut pos = Vec::with_capacity(sides * 2 + 2);
    let mut idx = Vec::new();

    for i in 0..sides {
        let ang = (i as f32 / sides as f32) * TAU;
        let (s, c) = ang.sin_cos();
        pos.push([c * bottom_r, -hy, s * bottom_r]);
        pos.push([c * top_r, hy, s * top_r]);
    }
    let bot_center = pos.len() as u32;
    pos.push([0.0, -hy, 0.0]);
    let top_center = pos.len() as u32;
    pos.push([0.0, hy, 0.0]);

    for i in 0..sides {
        let next = (i + 1) % sides;
        let b0 = (i * 2) as u32;
        let t0 = b0 + 1;
        let b1 = (next * 2) as u32;
        let t1 = b1 + 1;

        push_quad(&mut idx, b0, t0, t1, b1);
        idx.extend_from_slice(&[bot_center, b0, b1]);
        idx.extend_from_slice(&[top_center, t1, t0]);
    }

    faceted_mesh(&pos, &idx)
}

/// Builds a double-terminated hexagonal crystal obelisk centered vertically at Y=0.
pub(super) fn faceted_crystal_spire_mesh(radius: f32, height: f32) -> Mesh {
    let sides = 6_usize;
    let body_h = height * 0.28;
    let tip_h = height * 0.5;
    let mut pos = Vec::with_capacity(sides * 2 + 2);
    let mut idx = Vec::new();

    for i in 0..sides {
        let ang = (i as f32 / sides as f32) * TAU;
        let (s, c) = ang.sin_cos();
        pos.push([c * radius * 0.85, -body_h, s * radius * 0.85]);
        pos.push([c * radius, body_h * 0.6, s * radius]);
    }
    let bot_tip = pos.len() as u32;
    pos.push([0.0, -tip_h, 0.0]);
    let top_tip = pos.len() as u32;
    pos.push([0.0, tip_h, 0.0]);

    for i in 0..sides {
        let next = (i + 1) % sides;
        let b0 = (i * 2) as u32;
        let t0 = b0 + 1;
        let b1 = (next * 2) as u32;
        let t1 = b1 + 1;
        push_quad(&mut idx, b0, t0, t1, b1);
        idx.extend_from_slice(&[bot_tip, b0, b1]);
        idx.extend_from_slice(&[top_tip, t1, t0]);
    }

    faceted_mesh(&pos, &idx)
}

/// Builds a central octagonal mace core surrounded by sharp cathedral flanges.
pub(super) fn flanged_mace_head_mesh(radius: f32, height: f32, flanges: usize) -> Mesh {
    let flanges = flanges.max(4);
    let hy = height * 0.5;
    let core_r = radius * 0.55;
    let mut pos = Vec::new();
    let mut idx = Vec::new();

    // Central core prism
    for i in 0..flanges {
        let ang = (i as f32 / flanges as f32) * TAU;
        let (s, c) = ang.sin_cos();
        pos.push([c * core_r, -hy, s * core_r]);
        pos.push([c * core_r, hy, s * core_r]);
    }
    let bot_c = pos.len() as u32;
    pos.push([0.0, -hy * 1.15, 0.0]);
    let top_c = pos.len() as u32;
    pos.push([0.0, hy * 1.25, 0.0]);

    for i in 0..flanges {
        let next = (i + 1) % flanges;
        let b0 = (i * 2) as u32;
        let t0 = b0 + 1;
        let b1 = (next * 2) as u32;
        let t1 = b1 + 1;
        push_quad(&mut idx, b0, t0, t1, b1);
        idx.extend_from_slice(&[bot_c, b0, b1]);
        idx.extend_from_slice(&[top_c, t1, t0]);

        // Add radiating sharp triangular fin per flange angle
        let ang = (i as f32 / flanges as f32) * TAU;
        let (s, c) = ang.sin_cos();
        let (ts, tc) = (-c, s); // tangent perpendicular
        let fin_w = radius * 0.14;
        let base_idx = pos.len() as u32;
        pos.push([
            c * core_r * 0.9 - tc * fin_w,
            -hy * 0.85,
            s * core_r * 0.9 - ts * fin_w,
        ]);
        pos.push([
            c * core_r * 0.9 + tc * fin_w,
            -hy * 0.85,
            s * core_r * 0.9 + ts * fin_w,
        ]);
        pos.push([
            c * core_r * 0.9 - tc * fin_w,
            hy * 0.85,
            s * core_r * 0.9 - ts * fin_w,
        ]);
        pos.push([
            c * core_r * 0.9 + tc * fin_w,
            hy * 0.85,
            s * core_r * 0.9 + ts * fin_w,
        ]);
        pos.push([c * radius * 1.25, 0.0, s * radius * 1.25]);
        pos.push([c * radius, hy * 0.55, s * radius]);

        // Fin side faces and sharp leading edges
        idx.extend_from_slice(&[base_idx, base_idx + 4, base_idx + 2]);
        idx.extend_from_slice(&[base_idx + 2, base_idx + 4, base_idx + 5]);
        idx.extend_from_slice(&[base_idx + 1, base_idx + 3, base_idx + 4]);
        idx.extend_from_slice(&[base_idx + 3, base_idx + 5, base_idx + 4]);
        idx.extend_from_slice(&[base_idx, base_idx + 1, base_idx + 4]);
        idx.extend_from_slice(&[base_idx + 2, base_idx + 5, base_idx + 3]);
    }

    faceted_mesh(&pos, &idx)
}

/// Builds a 4-faceted diamond-section dagger/sword blade extending along `+Y` (`0..length`).
pub(super) fn diamond_blade_mesh(width: f32, length: f32, thickness: f32) -> Mesh {
    let hw = width * 0.5;
    let ht = thickness * 0.5;
    let mid_y = length * 0.35;
    let pos = [
        [0.0, 0.0, ht],           // 0: base front ridge
        [hw, 0.0, 0.0],           // 1: base right edge
        [0.0, 0.0, -ht],          // 2: base back ridge
        [-hw, 0.0, 0.0],          // 3: base left edge
        [0.0, mid_y, ht * 0.85],  // 4: mid front
        [hw * 0.82, mid_y, 0.0],  // 5: mid right
        [0.0, mid_y, -ht * 0.85], // 6: mid back
        [-hw * 0.82, mid_y, 0.0], // 7: mid left
        [0.0, length, 0.0],       // 8: razor tip
    ];
    let mut idx = Vec::new();
    // Base cap
    idx.extend_from_slice(&[0, 3, 2, 0, 2, 1]);
    // Lower bevels
    for s in 0..4_u32 {
        let next = (s + 1) % 4;
        push_quad(&mut idx, s, next, next + 4, s + 4);
        idx.extend_from_slice(&[s + 4, next + 4, 8]);
    }
    faceted_mesh(&pos, &idx)
}

/// Builds a curved crescent sickle/scythe blade in the XY plane.
pub(super) fn curved_blade_mesh(
    radius: f32,
    arc_rad: f32,
    width: f32,
    thickness: f32,
    segments: usize,
) -> Mesh {
    let segs = segments.max(4);
    let ht = thickness * 0.5;
    let mut pos = Vec::new();
    let mut idx = Vec::new();

    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let ang = t * arc_rad;
        let (s, c) = ang.sin_cos();
        let taper = 1.0 - t * 0.82;
        let r_out = radius + width * 0.5 * taper;
        let r_in = radius - width * 0.5 * taper;
        // 3 cross-section points: outer spine front/back, inner sharp cutting edge
        pos.push([c * r_out, s * r_out, ht * taper]);
        pos.push([c * r_out, s * r_out, -ht * taper]);
        pos.push([c * r_in, s * r_in, 0.0]);
    }

    for i in 0..segs {
        let a = (i * 3) as u32;
        let b = ((i + 1) * 3) as u32;
        // Front bevel, back bevel, outer spine
        push_quad(&mut idx, a, b, b + 2, a + 2);
        push_quad(&mut idx, a + 2, b + 2, b + 1, a + 1);
        push_quad(&mut idx, a + 1, b + 1, b, a);
    }
    // Base cap & tip cap
    idx.extend_from_slice(&[0, 2, 1]);
    let last = (segs * 3) as u32;
    idx.extend_from_slice(&[last, last + 1, last + 2]);

    faceted_mesh(&pos, &idx)
}

/// Builds a pointed Gothic archway lintel spanning `inner_width` around X=0, Y=0..height.
pub(super) fn gothic_arch_mesh(inner_width: f32, height: f32, depth: f32, thickness: f32) -> Mesh {
    let hw = inner_width * 0.5;
    let ow = hw + thickness;
    let hd = depth * 0.5;
    let apex_inner = height;
    let apex_outer = height + thickness * 1.15;
    let spring_y = height * 0.35;

    // 2D profile rings (front +Z and back -Z)
    let pts = [
        (-ow, 0.0),
        (-hw, 0.0),
        (-hw * 0.92, spring_y),
        (-ow * 0.96, spring_y * 1.08),
        (0.0, apex_inner),
        (0.0, apex_outer),
        (hw * 0.92, spring_y),
        (ow * 0.96, spring_y * 1.08),
        (hw, 0.0),
        (ow, 0.0),
    ];
    let mut pos = Vec::with_capacity(pts.len() * 2);
    for &(x, y) in &pts {
        pos.push([x, y, hd]);
    }
    for &(x, y) in &pts {
        pos.push([x, y, -hd]);
    }
    let b = pts.len() as u32;
    let mut idx = Vec::new();
    // Left pier-to-apex segment: (0,1,2,3) -> (3,2,4,5)
    let segments = [(0, 1, 2, 3), (3, 2, 4, 5), (5, 4, 6, 7), (7, 6, 8, 9)];
    for &(i0, i1, i2, i3) in &segments {
        // Front & back faces
        push_quad(&mut idx, i0, i1, i2, i3);
        push_quad(&mut idx, b + i3, b + i2, b + i1, b + i0);
        // Inner & outer soffits
        push_quad(&mut idx, i1, b + i1, b + i2, i2);
        push_quad(&mut idx, b + i0, i0, i3, b + i3);
    }
    // End caps
    push_quad(&mut idx, 0, b, b + 1, 1);
    push_quad(&mut idx, 8, b + 8, b + 9, 9);

    faceted_mesh(&pos, &idx)
}

/// Builds a sculpted jagged 3D bat wing membrane extending along `+X` from origin.
pub(super) fn bat_wing_mesh() -> Mesh {
    let t = 0.025_f32;
    let pos = [
        [0.0, 0.0, t],      // 0: shoulder front
        [0.0, 0.0, -t],     // 1: shoulder back
        [0.45, 0.36, 0.0],  // 2: upper knuckle
        [0.88, 0.44, 0.0],  // 3: top wing tip
        [0.72, 0.14, 0.0],  // 4: upper scallop notch
        [0.92, -0.02, 0.0], // 5: mid wing tip
        [0.64, -0.20, 0.0], // 6: lower scallop notch
        [0.74, -0.40, 0.0], // 7: lower wing tip
        [0.32, -0.34, 0.0], // 8: trailing root
    ];
    let mut idx = Vec::new();
    let fan = [(2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8)];
    for &(a, b) in &fan {
        idx.extend_from_slice(&[0, b, a]);
        idx.extend_from_slice(&[1, a, b]);
    }
    faceted_mesh(&pos, &idx)
}

/// Builds a twisted tapered 3D flame tongue rising along `+Y` (`0..height`).
pub(super) fn layered_flame_mesh(radius: f32, height: f32) -> Mesh {
    let sides = 5_usize;
    let rings = 4_usize;
    let mut pos = Vec::new();
    let mut idx = Vec::new();

    for r_idx in 0..rings {
        let t = r_idx as f32 / (rings as f32);
        let y = t * height * 0.78;
        let rad = radius * (1.0 - t * 0.55) * (1.0 + 0.18 * (t * std::f32::consts::PI).sin());
        let twist = t * 0.85;
        let sway_x = (t * 3.1).sin() * radius * 0.14;
        for s in 0..sides {
            let ang = (s as f32 / sides as f32) * TAU + twist;
            let (sn, cs) = ang.sin_cos();
            pos.push([sway_x + cs * rad, y, sn * rad]);
        }
    }
    let bot_c = pos.len() as u32;
    pos.push([0.0, 0.0, 0.0]);
    let tip = pos.len() as u32;
    pos.push([radius * 0.1, height, 0.0]);

    for r_idx in 0..(rings - 1) {
        let row0 = (r_idx * sides) as u32;
        let row1 = ((r_idx + 1) * sides) as u32;
        for s in 0..sides {
            let s0 = s as u32;
            let s1 = ((s + 1) % sides) as u32;
            push_quad(&mut idx, row0 + s0, row1 + s0, row1 + s1, row0 + s1);
        }
    }
    let top_row = ((rings - 1) * sides) as u32;
    for s in 0..sides {
        let s0 = s as u32;
        let s1 = ((s + 1) % sides) as u32;
        idx.extend_from_slice(&[bot_c, s0, s1]);
        idx.extend_from_slice(&[tip, top_row + s1, top_row + s0]);
    }

    faceted_mesh(&pos, &idx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn assert_valid_faceted_mesh(mesh: &Mesh, name: &str) {
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(VertexAttributeValues::as_float3)
            .unwrap_or_else(|| panic!("{name} missing float3 positions"));
        let normals = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .and_then(VertexAttributeValues::as_float3)
            .unwrap_or_else(|| panic!("{name} missing float3 normals"));
        assert!(!positions.is_empty(), "{name} has no vertices");
        assert_eq!(
            positions.len(),
            normals.len(),
            "{name} normal count mismatch"
        );

        for n in normals {
            let len = Vec3::from_array(*n).length();
            assert!(
                (len - 1.0).abs() < 1e-3,
                "{name} normal not unit length: {len}"
            );
        }

        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("{name} missing U32 indices");
        };
        assert!(!idx.is_empty() && idx.len().is_multiple_of(3));
        assert!(idx.iter().all(|&i| (i as usize) < positions.len()));
    }

    fn assert_closed_mesh_outward_winding(mesh: &Mesh, name: &str) {
        assert_valid_faceted_mesh(mesh, name);
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(VertexAttributeValues::as_float3)
            .expect("positions");
        let normals = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .and_then(VertexAttributeValues::as_float3)
            .expect("normals");
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("{name} missing indices");
        };

        let mut signed_volume_x6 = 0.0_f32;
        for tri in idx.as_chunks::<3>().0 {
            let a = Vec3::from_array(positions[tri[0] as usize]);
            let b = Vec3::from_array(positions[tri[1] as usize]);
            let c = Vec3::from_array(positions[tri[2] as usize]);
            let geom_normal = (b - a).cross(c - a).normalize_or_zero();
            let stored_normal = Vec3::from_array(normals[tri[0] as usize]);
            assert!(
                geom_normal.dot(stored_normal) > 0.99,
                "{name} triangle normal mismatch: geom={geom_normal:?}, stored={stored_normal:?}"
            );
            signed_volume_x6 += a.dot(b.cross(c));
        }
        assert!(
            signed_volume_x6 > 0.0,
            "{name} has inside-out (CW) winding; signed_volume_x6={signed_volume_x6}"
        );
    }

    #[test]
    fn all_sculpted_lowpoly_meshes_produce_valid_faceted_geometry() {
        assert_closed_mesh_outward_winding(&tapered_prism_mesh(8, 0.5, 0.35, 0.8), "tapered_prism");
        assert_closed_mesh_outward_winding(&faceted_crystal_spire_mesh(0.25, 1.1), "crystal_spire");
        assert_closed_mesh_outward_winding(&flanged_mace_head_mesh(0.14, 0.22, 6), "flanged_mace");
        assert_closed_mesh_outward_winding(&diamond_blade_mesh(0.08, 0.42, 0.03), "diamond_blade");
        assert_closed_mesh_outward_winding(
            &curved_blade_mesh(0.24, 2.2, 0.08, 0.03, 8),
            "curved_blade",
        );
        assert_closed_mesh_outward_winding(&gothic_arch_mesh(1.6, 1.2, 0.45, 0.35), "gothic_arch");
        assert_closed_mesh_outward_winding(&layered_flame_mesh(0.24, 0.68), "layered_flame");

        let wing = bat_wing_mesh();
        assert_valid_faceted_mesh(&wing, "bat_wing");
        let wing_pos = wing
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(VertexAttributeValues::as_float3)
            .expect("wing positions");
        let wing_norm = wing
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .and_then(VertexAttributeValues::as_float3)
            .expect("wing normals");
        let Some(Indices::U32(wing_idx)) = wing.indices() else {
            panic!("bat_wing missing indices");
        };
        for tri in wing_idx.as_chunks::<3>().0 {
            let root_z = wing_pos[tri[0] as usize][2];
            let norm_z = wing_norm[tri[0] as usize][2];
            if root_z > 0.0 {
                assert!(norm_z > 0.0, "bat_wing front face normal must point +Z");
            } else if root_z < 0.0 {
                assert!(norm_z < 0.0, "bat_wing back face normal must point -Z");
            }
        }
    }
}
