//! First-person player controller, camera, cursor locking, fullscreen toggle, and portal interaction.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowMode};

use crate::domain::audio_synth::SfxId;
use crate::domain::collision::CylinderCollider;
use crate::domain::combat::{ArtifactKind, ManaPoolKind, DASH_SPEED_MULT};
use crate::domain::level::MaterialTag;
use crate::game::audio::PlaySfx;
use crate::game::combat::{CombatTarget, MuzzleFlashLight, RuneSwitchProp};
use crate::game::level_loader::room_exists;
use crate::game::state::{
    ActiveRoom, AppState, AutomapVisible, CampaignProgressRes, CombatFeedbackState,
    InteractionHint, PlayerCombat, PortalNotice, RoomTransitionRequest, RunStateRes,
    SettingsReturnTarget, StartupPhase, UserSettingsRes, VisualMode, WeaponBobState,
};
use crate::game::visuals::{Viewmodel3d, VisualRegistry};

/// Stereo ear spacing used for positional creature sounds.
const EAR_GAP_METERS: f32 = 0.6;
const EYE_HEIGHT: f32 = 1.62;
const JUMP_VELOCITY: f32 = 7.4;
const GRAVITY: f32 = 20.0;
const MOUSE_SENSITIVITY: f32 = 0.0022;
const MAX_PITCH: f32 = 1.48;

/// Plugin managing the FPS player entity, camera, input, fullscreen mode, and portal hints.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player.in_set(StartupPhase::Player))
            .add_systems(OnEnter(AppState::Playing), lock_cursor)
            .add_systems(OnEnter(AppState::MainMenu), unlock_cursor)
            .add_systems(OnEnter(AppState::Settings), unlock_cursor)
            .add_systems(OnEnter(AppState::Paused), unlock_cursor)
            .add_systems(OnEnter(AppState::RunReward), unlock_cursor)
            .add_systems(OnEnter(AppState::RunRoute), unlock_cursor)
            .add_systems(OnEnter(AppState::RunHistory), unlock_cursor)
            .add_systems(OnEnter(AppState::MetaAltar), unlock_cursor)
            .add_systems(OnEnter(AppState::Defeated), unlock_cursor)
            .add_systems(OnEnter(AppState::Victory), unlock_cursor)
            .add_systems(
                Update,
                (
                    handle_pause_input,
                    toggle_fullscreen_input,
                    toggle_automap_input.run_if(in_state(AppState::Playing)),
                    sync_camera_fov_from_settings,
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
    /// Transient camera dip in meters triggered upon landing from a fall or jump.
    pub landing_dip: f32,
    /// Accumulated grounded horizontal travel distance for procedural footstep SFX.
    pub step_distance: f32,
    /// Locked horizontal direction of the active evade dash.
    pub dash_dir: Vec3,
    /// Upright cylinder collision parameters.
    pub collider: CylinderCollider,
}

/// Marker for the player's first-person 3D camera entity.
#[derive(Component, Debug)]
pub struct PlayerCamera;

/// Toggles the window between windowed mode and borderless fullscreen.
pub fn toggle_window_mode(window: &mut Window) {
    window.mode = match window.mode {
        WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        _ => WindowMode::Windowed,
    };
}

/// Returns a concise German label for the active display mode.
#[must_use]
pub const fn window_mode_label_de(mode: WindowMode) -> &'static str {
    match mode {
        WindowMode::Windowed => "Fenster",
        _ => "Vollbild",
    }
}

fn spawn_player(
    mut commands: Commands,
    active_room: Option<Res<ActiveRoom>>,
    registry: Res<VisualRegistry>,
    visual_mode: Res<VisualMode>,
    player_combat: Res<PlayerCombat>,
    settings: Res<UserSettingsRes>,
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
    let vm3d =
        registry.spawn_viewmodel_3d(&mut commands, player_combat.0.active_weapon(), *visual_mode);
    let muzzle_light = commands
        .spawn((
            MuzzleFlashLight,
            PointLight {
                color: Color::srgb(0.95, 0.80, 0.45),
                intensity: 0.0,
                range: 7.5,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.18, -0.14, -0.5),
        ))
        .id();

    let camera = commands
        .spawn((
            PlayerCamera,
            Camera3d::default(),
            SpatialListener::new(EAR_GAP_METERS),
            Projection::Perspective(PerspectiveProjection {
                fov: settings.0.fov_deg.to_radians(),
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
        .add_children(&[vm3d, muzzle_light])
        .id();

    commands
        .spawn((
            PlayerMotor {
                velocity: [0.0, 0.0, 0.0],
                yaw,
                pitch: 0.0,
                grounded: true,
                landing_dip: 0.0,
                step_distance: 0.0,
                dash_dir: Vec3::NEG_Z,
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
    settings_return: Res<SettingsReturnTarget>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if !keyboard.just_pressed(KeyCode::Escape) {
        return;
    }
    match state.get() {
        AppState::Playing => next_state.set(AppState::Paused),
        AppState::Paused => next_state.set(AppState::Playing),
        AppState::Settings => next_state.set(settings_return.0),
        AppState::RunHistory | AppState::MetaAltar => next_state.set(AppState::MainMenu),
        AppState::MainMenu
        | AppState::Defeated
        | AppState::Victory
        | AppState::RunReward
        | AppState::RunRoute => {}
    }
}

fn sync_camera_fov_from_settings(
    time: Res<Time<Real>>,
    settings: Res<UserSettingsRes>,
    player_combat: Res<PlayerCombat>,
    mut cameras: Query<&mut Projection, With<PlayerCamera>>,
) {
    let overdrive_bonus = if player_combat.0.overdrive.is_active() {
        if settings.0.reduced_screen_shake {
            1.5
        } else {
            5.0
        }
    } else {
        0.0
    };
    let dash_bonus = if player_combat.0.is_dashing() {
        if settings.0.reduced_screen_shake {
            1.0
        } else {
            4.0
        }
    } else {
        0.0
    };
    let target_rad = (settings.0.fov_deg + overdrive_bonus + dash_bonus).to_radians();
    let blend = (time.delta_secs() * 8.0).clamp(0.0, 1.0);
    for mut projection in &mut cameras {
        if let Projection::Perspective(ref mut persp) = *projection {
            if (persp.fov - target_rad).abs() > 1e-4 {
                persp.fov += (target_rad - persp.fov) * blend;
            }
        }
    }
}

fn toggle_fullscreen_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut window_query: Query<&mut Window, With<PrimaryWindow>>,
) {
    if keyboard.just_pressed(KeyCode::F11) {
        if let Ok(mut window) = window_query.single_mut() {
            toggle_window_mode(&mut window);
        }
    }
}

fn toggle_automap_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut automap_visible: ResMut<AutomapVisible>,
) {
    if keyboard.just_pressed(KeyCode::KeyM) {
        automap_visible.0 = !automap_visible.0;
    }
}

type PlayerTransformQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut PlayerMotor, &'static mut Transform),
    (Without<PlayerCamera>, Without<Viewmodel3d>),
>;

type CameraTransformQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Transform,
    (
        With<PlayerCamera>,
        Without<PlayerMotor>,
        Without<Viewmodel3d>,
    ),
>;

type ViewmodelTransformQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Transform,
    (
        With<Viewmodel3d>,
        Without<PlayerCamera>,
        Without<PlayerMotor>,
    ),
>;

#[allow(clippy::too_many_arguments)]
fn player_look_and_move(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    active_room: Option<Res<ActiveRoom>>,
    mut player_combat: ResMut<PlayerCombat>,
    mut feedback: ResMut<CombatFeedbackState>,
    settings: Res<UserSettingsRes>,
    mut bob_state: ResMut<WeaponBobState>,
    mut sfx: MessageWriter<PlaySfx>,
    mut player_query: PlayerTransformQuery<'_, '_>,
    mut camera_query: CameraTransformQuery<'_, '_>,
    mut vm3d_query: ViewmodelTransformQuery<'_, '_>,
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
    let sens = MOUSE_SENSITIVITY * settings.0.mouse_sensitivity;
    motor.yaw -= delta.x * sens;
    motor.pitch = (motor.pitch - delta.y * sens).clamp(-MAX_PITCH, MAX_PITCH);

    let shake_scale = if settings.0.reduced_screen_shake {
        0.25
    } else {
        1.0
    };
    // Apply decaying quadratic trauma shake only to the camera offset, never to the player collider.
    let shake = feedback.camera_trauma * feedback.camera_trauma;
    let shake_t = feedback.shake_time;
    let shake_x = 0.045 * shake * shake_scale * (shake_t * 1.7).sin();
    let shake_y = 0.045 * shake * shake_scale * (shake_t * 2.3).cos();
    let shake_roll = 0.032 * shake * shake_scale * (shake_t * 1.1).sin();
    let shake_pitch = 0.025 * shake * shake_scale;

    player_tf.rotation = Quat::from_rotation_y(motor.yaw);
    cam_tf.translation = Vec3::new(
        shake_x,
        EYE_HEIGHT - motor.landing_dip * shake_scale + shake_y,
        0.0,
    );
    cam_tf.rotation =
        Quat::from_rotation_x(motor.pitch + shake_pitch) * Quat::from_rotation_z(shake_roll);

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

    let move_speed = player_combat.0.class.move_speed();
    let horiz_dir = wish.normalize_or_zero();
    if keyboard.just_pressed(KeyCode::ShiftLeft) || keyboard.just_pressed(KeyCode::ShiftRight) {
        let dir = if horiz_dir.length_squared() > 1e-4 {
            horiz_dir
        } else {
            forward
        };
        if player_combat.0.try_dash() {
            motor.dash_dir = dir;
            feedback.add_trauma(0.05 * shake_scale);
            sfx.write(PlaySfx::new(SfxId::DashWhoosh));
        }
    }

    if player_combat.0.is_dashing() {
        motor.velocity[0] = motor.dash_dir.x * move_speed * DASH_SPEED_MULT;
        motor.velocity[2] = motor.dash_dir.z * move_speed * DASH_SPEED_MULT;
    } else {
        motor.velocity[0] = horiz_dir.x * move_speed;
        motor.velocity[2] = horiz_dir.z * move_speed;
    }

    if motor.grounded && keyboard.just_pressed(KeyCode::Space) {
        motor.velocity[1] = JUMP_VELOCITY;
        motor.grounded = false;
    }

    let dt = time.delta_secs().min(0.05);
    let was_grounded = motor.grounded;
    let impact_vy = motor.velocity[1];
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

    if !was_grounded && step.grounded && impact_vy < -3.0 {
        motor.landing_dip = (impact_vy.abs() * 0.016).min(0.16);
        feedback.add_trauma(0.06 * shake_scale);
        let land_sfx = footstep_sfx_for_material(
            room.collision
                .ground_material_at(step.position, motor.collider.radius),
        );
        sfx.write(PlaySfx::new(land_sfx).with_gain(0.85));
        motor.step_distance = 0.0;
    }
    motor.landing_dip *= (1.0 - dt * 14.0).clamp(0.0, 1.0);

    if step.grounded {
        let step_dx = step.position[0] - pos[0];
        let step_dz = step.position[2] - pos[2];
        let moved = (step_dx * step_dx + step_dz * step_dz).sqrt();
        motor.step_distance += moved;
        if motor.step_distance >= 2.35 {
            motor.step_distance -= 2.35;
            let foot_sfx = footstep_sfx_for_material(
                room.collision
                    .ground_material_at(step.position, motor.collider.radius),
            );
            sfx.write(PlaySfx::new(foot_sfx));
        }
    } else {
        motor.step_distance = 0.0;
    }

    // Update shared viewmodel bobbing and weapon attack animation for both 2D and 3D modes.
    let speed_ratio = if motor.grounded {
        (Vec2::new(motor.velocity[0], motor.velocity[2]).length() / move_speed).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if speed_ratio > 0.05 {
        bob_state.phase += dt * 10.5 * speed_ratio;
    }
    bob_state.intensity = bob_state.intensity.lerp(speed_ratio, (dt * 10.0).min(1.0));

    let anim_p = player_combat.0.attack_progress();
    let swing = if anim_p > 0.0 {
        (anim_p * std::f32::consts::PI).sin()
    } else {
        0.0
    };

    if let Ok(mut vm_tf) = vm3d_query.single_mut() {
        let bob_x = (bob_state.phase * 0.5).cos() * 0.018 * bob_state.intensity;
        let bob_y = bob_state.phase.sin().abs() * 0.022 * bob_state.intensity;
        if player_combat.0.active_weapon().is_melee() {
            vm_tf.translation = Vec3::new(
                0.32 + bob_x - 0.16 * swing,
                -0.34 - bob_y - 0.08 * swing,
                -0.55 - 0.14 * swing,
            );
            vm_tf.rotation = Quat::from_euler(
                EulerRot::XYZ,
                -0.45 - 0.85 * swing,
                -0.18 + 0.45 * swing,
                0.16 + 0.35 * swing,
            );
        } else {
            vm_tf.translation = Vec3::new(
                0.32 + bob_x,
                -0.34 - bob_y + 0.04 * swing,
                -0.55 + 0.11 * swing,
            );
            vm_tf.rotation = Quat::from_euler(EulerRot::XYZ, -0.45 + 0.24 * swing, -0.18, 0.16);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn check_portal_interaction(
    keyboard: Res<ButtonInput<KeyCode>>,
    active_room: Option<Res<ActiveRoom>>,
    progress: Res<CampaignProgressRes>,
    run_state: Res<RunStateRes>,
    mut player_combat: ResMut<PlayerCombat>,
    player_query: Query<&Transform, With<PlayerMotor>>,
    mut switch_query: Query<
        (&mut RuneSwitchProp, &mut CombatTarget, &mut Visibility),
        Without<PlayerMotor>,
    >,
    mut hint: ResMut<InteractionHint>,
    mut notice: ResMut<PortalNotice>,
    mut transition: ResMut<RoomTransitionRequest>,
    mut feedback: ResMut<CombatFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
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
        if run_state.0.active {
            hint.0 =
                Some("Roguelite-Kammer: Räume alle Gegner für den nächsten Abschnitt".to_string());
        } else if !progress.0.is_portal_unlocked(portal.required_seals) {
            let owned = progress.0.seal_count();
            hint.0 = Some(format!(
                "{} – Versiegelt ({}/{} Siegel benötigt)",
                portal.label_de, owned, portal.required_seals
            ));
            if keyboard.just_pressed(KeyCode::KeyE) {
                notice.text = Some(format!(
                    "{} benötigt {} Flügel-Siegel (aktuell {}/{}).",
                    portal.label_de, portal.required_seals, owned, portal.required_seals
                ));
                notice.remaining_secs = 2.6;
            }
        } else {
            hint.0 = Some(format!("[E] Portal: {} betreten", portal.label_de));
            if keyboard.just_pressed(KeyCode::KeyE) {
                if room_exists(&portal.target_room) {
                    sfx.write(PlaySfx::new(SfxId::PortalEnter));
                    transition.0 = Some(portal.target_room.clone());
                } else {
                    notice.text = Some(format!(
                        "Raum '{}' ist noch nicht verfügbar.",
                        portal.target_room
                    ));
                    notice.remaining_secs = 2.4;
                }
            }
        }
    } else {
        let mut nearby_switch = false;
        for (mut sw, mut target, mut vis) in &mut switch_query {
            if sw.activated || sw.position.distance(p) > 2.4 {
                continue;
            }
            nearby_switch = true;
            hint.0 = Some("[E] Geheimer Runen-Schalter aktivieren".to_string());
            if keyboard.just_pressed(KeyCode::KeyE) {
                sw.activated = true;
                target.health.current = 0;
                *vis = Visibility::Hidden;
                player_combat.0.artifacts.add(ArtifactKind::PhaseRelic, 1);
                player_combat.0.add_mana(ManaPoolKind::Blue, 20);
                player_combat.0.add_mana(ManaPoolKind::Green, 20);
                feedback.set_notice(
                    "Geheimer Runen-Schalter aktiviert: +1 Phasen-Relikt & +20 Mana!",
                    2.6,
                );
                sfx.write(PlaySfx::new(SfxId::SwitchActivate));
            }
            break;
        }
        if !nearby_switch {
            hint.0 = None;
        }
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

const fn footstep_sfx_for_material(material: MaterialTag) -> SfxId {
    match material {
        MaterialTag::DarkWood => SfxId::FootstepWood,
        MaterialTag::RuneStone => SfxId::FootstepRune,
        MaterialTag::CathedralStone
        | MaterialTag::CryptFloor
        | MaterialTag::MossyBrick
        | MaterialTag::BronzeTrim
        | MaterialTag::Obsidian => SfxId::FootstepStone,
    }
}
