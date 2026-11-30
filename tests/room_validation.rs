//! Integration tests validating authored RON room files against the collision solver.

use std::path::Path;

use hexenwerk::domain::collision::{CollisionWorld, CylinderCollider};
use hexenwerk::domain::level::RoomDefinition;

#[test]
fn sanctuary_hub_loads_validates_and_supports_spawn() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rooms/sanctuary_hub.ron");
    let room = RoomDefinition::load_from_file(&path).expect("sanctuary_hub.ron should be valid");

    assert_eq!(room.id, "sanctuary_hub");
    assert!(!room.props.is_empty());
    assert_eq!(room.portals.len(), 3);
    assert_eq!(room.connectors.len(), 3);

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
