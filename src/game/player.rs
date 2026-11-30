//! First-person player controller, camera, cursor locking, and portal interaction.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::domain::collision::CylinderCollider;
use crate::game::state::{
    ActiveRoom, AppState, InteractionHint, PortalNotice, StartupPhase, VisualMode, WeaponBobState,
};
use crate::game::visuals::{Viewmodel3d, VisualRegistry};

const EYE_HEIGHT: f32 = 1.62;
const MOVE_SPEED: f32 = 7.4;
const JUMP_VELOCITY: f32 = 7.4;
const GRAVITY: f32 = 20.0;
const MOUSE_SENSITIVITY: f32 = 0.0022;
const MAX_PITCH: f32 = 1.48;

/// Plugin managing the FPS player entity, camera, input, and portal hints.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player.in_set(StartupPhase::Player))
            .add_systems(OnEnter(AppState::Playing), lock_cursor)
            .add_systems(OnEnter(AppState::MainMenu), unlock_cursor)
            .add_systems(OnEnter(AppState::Paused), unlock_cursor)
            .add_systems(
                Update,
                (
                    handle_pause_input,
                    player_look_and_move.run_if(in_state(AppState::Playing)),
                    check_portal_interaction.run_if(in_state(AppState::Playing)),
                    tick_portal_notice.run_if(in_state(AppState::Playing)),
                ),
            );
    }
}

/// Kinematic player state attached to the root player entity.
#[derive(Component, Debug)]
pub struct PlayerMotor {
    /// Current velocity `[vx, vy, vz]` in m/s.
    pub velocity: [f32; 3],
    /// Horizontal yaw in radians.
    pub yaw: f32,
    /// Vertical pitch in radians.
    pub pitch: f32,
    /// True while resting on solid ground.
    pub grounded: bool,
    /// Upright cylinder collision parameters.
    pub collider: CylinderCollider,
}

/// Marker for the player's first-person 3D camera entity.
#[derive(Component, Debug)]
pub struct PlayerCamera;

fn spawn_player(
    mut commands: Commands,
    active_room: Option<Res<ActiveRoom>>,
    registry: Res<VisualRegistry>,
    visual_mode: Res<VisualMode>,
) {
    let (spawn_pos, yaw_deg, fog_color, fog_density) = match active_room {
        Some(room) => (
            Vec3::from_array(room.definition.player_spawn),
            room.definition.player_yaw_deg,
            Color::srgb(
                room.definition.fog_color[0],
                room.definition.fog_color[1],
                room.definition.fog_color[2],
            ),
            room.definition.fog_density,
        ),
        None => (
            Vec3::new(0.0, 0.0, 8.0),
            0.0,
            Color::srgb(0.05, 0.04, 0.07),
            0.022,
        ),
    };

    let yaw = yaw_deg.to_radians();
    let vm3d = registry.spawn_viewmodel_3d(&mut commands, *visual_mode);

    let camera = commands
        .spawn((
            PlayerCamera,
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: 75.0_f32.to_radians(),
                near: 0.08,
                far: 160.0,
                ..default()
            }),
            DistanceFog {
                color: fog_color,
                falloff: FogFalloff::Exponential {
                    density: fog_density,
                },
                ..default()
            },
            Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
        ))
        .add_child(vm3d)
        .id();

    commands
        .spawn((
            PlayerMotor {
                velocity: [0.0, 0.0, 0.0],
                yaw,
                pitch: 0.0,
                grounded: true,
                collider: CylinderCollider::default(),
            },
            Transform::from_translation(spawn_pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::Visible,
        ))
        .add_child(camera);
}

fn lock_cursor(mut cursor_query: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_query.single_mut() {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
    }
}

fn unlock_cursor(mut cursor_query: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_query.single_mut() {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
}

fn handle_pause_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if !keyboard.just_pressed(KeyCode::Escape) {
        return;
    }
    match state.get() {
        AppState::Playing => next_state.set(AppState::Paused),
        AppState::Paused => next_state.set(AppState::Playing),
        AppState::MainMenu => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn player_look_and_move(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    active_room: Option<Res<ActiveRoom>>,
    mut bob_state: ResMut<WeaponBobState>,
    mut player_query: Query<(&mut PlayerMotor, &mut Transform), Without<PlayerCamera>>,
    mut camera_query: Query<&mut Transform, (With<PlayerCamera>, Without<Viewmodel3d>)>,
    mut vm3d_query: Query<&mut Transform, (With<Viewmodel3d>, Without<PlayerCamera>)>,
) {
    let Some(room) = active_room else {
        return;
    };
    let Ok((mut motor, mut player_tf)) = player_query.single_mut() else {
        return;
    };
    let Ok(mut cam_tf) = camera_query.single_mut() else {
        return;
    };

    let delta = mouse_motion.delta;
    motor.yaw -= delta.x * MOUSE_SENSITIVITY;
    motor.pitch = (motor.pitch - delta.y * MOUSE_SENSITIVITY).clamp(-MAX_PITCH, MAX_PITCH);

    player_tf.rotation = Quat::from_rotation_y(motor.yaw);
    cam_tf.rotation = Quat::from_rotation_x(motor.pitch);

    let forward = Vec3::new(-motor.yaw.sin(), 0.0, -motor.yaw.cos());
    let right = Vec3::new(motor.yaw.cos(), 0.0, -motor.yaw.sin());

    let mut wish = Vec3::ZERO;
    if keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp) {
        wish += forward;
    }
    if keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown) {
        wish -= forward;
    }
    if keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight) {
        wish += right;
    }
    if keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft) {
        wish -= right;
    }

    let horiz_dir = wish.normalize_or_zero();
    motor.velocity[0] = horiz_dir.x * MOVE_SPEED;
    motor.velocity[2] = horiz_dir.z * MOVE_SPEED;

    if motor.grounded && keyboard.just_pressed(KeyCode::Space) {
        motor.velocity[1] = JUMP_VELOCITY;
        motor.grounded = false;
    }

    let dt = time.delta_secs().min(0.05);
    motor.velocity[1] -= GRAVITY * dt;

    let pos = [
        player_tf.translation.x,
        player_tf.translation.y,
        player_tf.translation.z,
    ];
    let step = room
        .collision
        .move_and_slide(pos, motor.velocity, motor.collider, dt);

    player_tf.translation = Vec3::from_array(step.position);
    motor.velocity = step.velocity;
    motor.grounded = step.grounded;

    // Update shared viewmodel bobbing for both 2D and 3D presentation modes.
    let speed_ratio = if motor.grounded {
        (Vec2::new(motor.velocity[0], motor.velocity[2]).length() / MOVE_SPEED).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if speed_ratio > 0.05 {
        bob_state.phase += dt * 10.5 * speed_ratio;
    }
    bob_state.intensity = bob_state.intensity.lerp(speed_ratio, (dt * 10.0).min(1.0));

    if let Ok(mut vm_tf) = vm3d_query.single_mut() {
        let bob_x = (bob_state.phase * 0.5).cos() * 0.018 * bob_state.intensity;
        let bob_y = bob_state.phase.sin().abs() * 0.022 * bob_state.intensity;
        vm_tf.translation = Vec3::new(0.32 + bob_x, -0.34 - bob_y, -0.55);
    }
}

fn check_portal_interaction(
    keyboard: Res<ButtonInput<KeyCode>>,
    active_room: Option<Res<ActiveRoom>>,
    player_query: Query<&Transform, With<PlayerMotor>>,
    mut hint: ResMut<InteractionHint>,
    mut notice: ResMut<PortalNotice>,
) {
    let Some(room) = active_room else {
        hint.0 = None;
        return;
    };
    let Ok(player_tf) = player_query.single() else {
        hint.0 = None;
        return;
    };

    if notice.remaining_secs > 0.0 {
        hint.0 = notice.text.clone();
        return;
    }

    let p = player_tf.translation;
    let mut nearest_prompt: Option<(f32, &crate::domain::level::PortalDef)> = None;

    for portal in &room.definition.portals {
        let center = Vec3::from_array(portal.position);
        let reach = Vec3::from_array(portal.half_extents) + Vec3::splat(1.35);
        let diff = (p + Vec3::new(0.0, 1.0, 0.0) - center).abs();
        if diff.x <= reach.x && diff.y <= reach.y && diff.z <= reach.z {
            let dist_sq = p.distance_squared(center);
            if nearest_prompt.is_none_or(|(best, _)| dist_sq < best) {
                nearest_prompt = Some((dist_sq, portal));
            }
        }
    }

    if let Some((_, portal)) = nearest_prompt {
        if portal.required_seals > 0 {
            hint.0 = Some(format!(
                "{} – Versiegelt (0/{} Siegel benötigt)",
                portal.label_de, portal.required_seals
            ));
            if keyboard.just_pressed(KeyCode::KeyE) {
                notice.text = Some(format!(
                    "{} bleibt bis zum Sammeln aller {} Flügel-Siegel verschlossen.",
                    portal.label_de, portal.required_seals
                ));
                notice.remaining_secs = 2.6;
            }
        } else {
            hint.0 = Some(format!("[E] Portal: {} betreten", portal.label_de));
            if keyboard.just_pressed(KeyCode::KeyE) {
                notice.text = Some(format!(
                    "{} wird in Meilenstein M4 freigeschaltet.",
                    portal.label_de
                ));
                notice.remaining_secs = 2.4;
            }
        }
    } else {
        hint.0 = None;
    }
}

fn tick_portal_notice(time: Res<Time>, mut notice: ResMut<PortalNotice>) {
    if notice.remaining_secs > 0.0 {
        notice.remaining_secs = (notice.remaining_secs - time.delta_secs()).max(0.0);
        if notice.remaining_secs == 0.0 {
            notice.text = None;
        }
    }
}
