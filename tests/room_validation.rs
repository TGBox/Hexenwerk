//! Integration tests validating authored RON room files against the collision solver.

use std::path::Path;

use hexenwerk::domain::collision::{CollisionWorld, CylinderCollider};
use hexenwerk::domain::combat::{ray_intersect_cylinder, TargetCylinder};
use hexenwerk::domain::enemy::{enemy_spec, EnemyKind};
use hexenwerk::domain::level::{PropVisualKind, RoomDefinition};
use hexenwerk::domain::progression::WingSealId;

#[test]
fn sanctuary_hub_loads_validates_and_supports_spawn() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/sanctuary_hub.ron");
    let room = RoomDefinition::load_from_file(&path).expect("sanctuary_hub.ron should be valid");

    assert_eq!(room.id, "sanctuary_hub");
    assert!(!room.props.is_empty());
    assert_eq!(room.portals.len(), 3);
    assert_eq!(room.connectors.len(), 3);

    let dummy_count = room
        .props
        .iter()
        .filter(|p| p.kind == PropVisualKind::RuneTargetDummy)
        .count();
    assert_eq!(dummy_count, 3);
    assert!(room
        .props
        .iter()
        .any(|p| p.kind == PropVisualKind::ManaCrystalBlue));
    assert!(room
        .props
        .iter()
        .any(|p| p.kind == PropVisualKind::ManaCrystalGreen));

    let world = CollisionWorld::from_room(&room);
    let result = world.move_and_slide(
        room.player_spawn,
        [0.0, -5.0, 0.0],
        CylinderCollider::default(),
        1.0 / 60.0,
    );
    assert!(result.grounded, "player spawn must rest cleanly on a floor");
}

#[test]
fn sanctuary_hub_staircase_can_be_climbed_to_dais() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/sanctuary_hub.ron");
    let room = RoomDefinition::load_from_file(&path).expect("sanctuary_hub.ron should be valid");
    let world = CollisionWorld::from_room(&room);
    let collider = CylinderCollider::default();

    // Start in front of the central staircase at z = -0.3 and walk north (-Z) up onto the dais.
    let mut pos = [0.0, 0.0, -0.3];
    for _ in 0..120 {
        let step = world.move_and_slide(pos, [0.0, -2.0, -5.0], collider, 1.0 / 60.0);
        pos = step.position;
    }

    assert!(
        pos[2] < -5.2,
        "expected player to reach dais, got z={}",
        pos[2]
    );
    assert!(
        (pos[1] - 1.40).abs() < 0.05,
        "expected player on 1.40 m dais, got y={}",
        pos[1]
    );
}

#[test]
fn sanctuary_hub_training_dummy_has_clear_line_of_sight_from_spawn() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/sanctuary_hub.ron");
    let room = RoomDefinition::load_from_file(&path).expect("sanctuary_hub.ron should be valid");
    let world = CollisionWorld::from_room(&room);

    let dummy = room
        .props
        .iter()
        .find(|p| p.id == "training_dummy_left")
        .expect("training_dummy_left must exist");

    let eye = [
        room.player_spawn[0],
        room.player_spawn[1] + 1.62,
        room.player_spawn[2],
    ];
    let target_center = [
        dummy.position[0],
        dummy.position[1] + 1.1 * dummy.scale,
        dummy.position[2],
    ];
    let dir = [
        target_center[0] - eye[0],
        target_center[1] - eye[1],
        target_center[2] - eye[2],
    ];
    let dist_to_dummy = ray_intersect_cylinder(
        eye,
        dir,
        30.0,
        TargetCylinder {
            feet: dummy.position,
            radius: 0.55 * dummy.scale,
            height: 2.2 * dummy.scale,
        },
    )
    .expect("ray from spawn should hit training_dummy_left");

    if let Some(wall_dist) = world.raycast(eye, dir, 30.0) {
        assert!(
            dist_to_dummy < wall_dist,
            "training dummy should not be occluded by walls"
        );
    }
}

#[test]
fn wing_catacombs_loads_validates_and_contains_all_enemy_archetypes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/wing_catacombs.ron");
    let room = RoomDefinition::load_from_file(&path).expect("wing_catacombs.ron should be valid");

    assert_eq!(room.id, "wing_catacombs");
    assert_eq!(room.enemies.len(), 5);
    for kind in EnemyKind::STANDARD {
        assert!(
            room.enemies.iter().any(|e| e.kind == kind),
            "wing_catacombs must spawn enemy archetype {kind:?}"
        );
    }
    assert_eq!(
        room.seal_reward.as_ref().map(|r| r.seal),
        Some(WingSealId::Catacombs)
    );
    assert!(room
        .portals
        .iter()
        .any(|p| p.target_room == "sanctuary_hub" && p.required_seals == 0));

    let world = CollisionWorld::from_room(&room);
    let result = world.move_and_slide(
        room.player_spawn,
        [0.0, -5.0, 0.0],
        CylinderCollider::default(),
        1.0 / 60.0,
    );
    assert!(result.grounded, "catacombs spawn must rest on floor");
}

#[test]
fn wing_belfry_loads_validates_and_stairs_reach_upper_dais() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/wing_belfry.ron");
    let room = RoomDefinition::load_from_file(&path).expect("wing_belfry.ron should be valid");

    assert_eq!(room.id, "wing_belfry");
    assert_eq!(room.enemies.len(), 6);
    for kind in EnemyKind::STANDARD {
        assert!(
            room.enemies.iter().any(|e| e.kind == kind),
            "wing_belfry must spawn enemy archetype {kind:?}"
        );
    }
    assert_eq!(
        room.seal_reward.as_ref().map(|r| r.seal),
        Some(WingSealId::Belfry)
    );
    assert!(room
        .portals
        .iter()
        .any(|p| p.target_room == "sanctuary_hub" && p.required_seals == 0));

    let world = CollisionWorld::from_room(&room);
    let collider = CylinderCollider::default();
    let spawn_res = world.move_and_slide(room.player_spawn, [0.0, -5.0, 0.0], collider, 1.0 / 60.0);
    assert!(spawn_res.grounded, "belfry spawn must rest on floor");

    let mut pos = [0.0, 0.0, -1.0];
    for _ in 0..160 {
        let step = world.move_and_slide(pos, [0.0, -2.0, -5.0], collider, 1.0 / 60.0);
        pos = step.position;
    }
    assert!(
        (pos[1] - 2.10).abs() < 0.05,
        "expected player on 2.10 m belfry dais, got y={}",
        pos[1]
    );
}

#[test]
fn boss_altar_loads_validates_and_boss_has_sightline_from_spawn() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/boss_altar.ron");
    let room = RoomDefinition::load_from_file(&path).expect("boss_altar.ron should be valid");

    assert_eq!(room.id, "boss_altar");
    assert_eq!(room.enemies.len(), 1);
    let boss = &room.enemies[0];
    assert_eq!(boss.kind, EnemyKind::SanctuaryBoss);
    assert!(room
        .portals
        .iter()
        .any(|p| p.target_room == "sanctuary_hub" && p.required_seals == 0));

    let world = CollisionWorld::from_room(&room);
    let spawn_res = world.move_and_slide(
        room.player_spawn,
        [0.0, -5.0, 0.0],
        CylinderCollider::default(),
        1.0 / 60.0,
    );
    assert!(spawn_res.grounded, "boss altar spawn must rest on floor");

    let spec = enemy_spec(EnemyKind::SanctuaryBoss);
    let eye = [
        room.player_spawn[0],
        room.player_spawn[1] + 1.62,
        room.player_spawn[2],
    ];
    let boss_chest = [
        boss.position[0],
        boss.position[1] + spec.height * 0.6,
        boss.position[2],
    ];
    let dir = [
        boss_chest[0] - eye[0],
        boss_chest[1] - eye[1],
        boss_chest[2] - eye[2],
    ];
    let dist_to_boss = ray_intersect_cylinder(
        eye,
        dir,
        35.0,
        TargetCylinder {
            feet: boss.position,
            radius: spec.radius,
            height: spec.height,
        },
    )
    .expect("ray from spawn should hit SanctuaryBoss");

    if let Some(wall_dist) = world.raycast(eye, dir, 35.0) {
        assert!(
            dist_to_boss < wall_dist,
            "SanctuaryBoss should have clear line of sight from spawn"
        );
    }
}

#[test]
fn all_authored_rooms_have_compatible_stage2_connectors() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms");
    let hub = RoomDefinition::load_from_file(&base.join("sanctuary_hub.ron"))
        .expect("sanctuary_hub.ron should be valid");
    let catacombs = RoomDefinition::load_from_file(&base.join("wing_catacombs.ron"))
        .expect("wing_catacombs.ron should be valid");
    let belfry = RoomDefinition::load_from_file(&base.join("wing_belfry.ron"))
        .expect("wing_belfry.ron should be valid");
    let boss = RoomDefinition::load_from_file(&base.join("boss_altar.ron"))
        .expect("boss_altar.ron should be valid");

    for room in [&hub, &catacombs, &belfry, &boss] {
        assert!(
            !room.connectors.is_empty(),
            "room '{}' must define Stage 2 doorway connectors",
            room.id
        );
    }

    let hub_to_boss = hub.find_compatible_connectors(&boss, 0.05);
    assert!(
        hub_to_boss
            .iter()
            .any(|(a, b)| a.id == "north_boss_gate" && b.id == "south_sanctum_gate"),
        "expected north_boss_gate -> south_sanctum_gate match"
    );
    if let Some((north, south)) = hub_to_boss
        .iter()
        .find(|(a, b)| a.id == "north_boss_gate" && b.id == "south_sanctum_gate")
    {
        let offset = north.stitch_offset_to(south);
        assert!((offset[0] - 0.0).abs() < 1e-4);
        assert!((offset[1] - 1.40).abs() < 1e-4);
        assert!((offset[2] + 28.0).abs() < 1e-4);
    }

    assert!(
        !catacombs.find_compatible_connectors(&boss, 0.05).is_empty(),
        "catacombs north_crypt_gate should match boss south_sanctum_gate"
    );
    assert!(
        !belfry
            .find_compatible_connectors(&catacombs, 0.05)
            .is_empty(),
        "belfry north_bell_gate should match catacombs south_return_gate"
    );
}
