use crate::assets::GameAssets;
use crate::audio::spawn_audio;
use crate::meshes::{
    build_bima_hand_mesh, build_bima_sleeve_mesh, build_flashlight_body_mesh, terrain_height_at,
};
use crate::phone_system::PhoneState;
use crate::textures::GameMaterials;
use crate::world_ch1::{
    GeneratorIndicatorLed, GeneratorInteractable, GeneratorWorkLight, HingedDoor,
    LogbookInteractable, SpatialAudioEmitter, WallCollider,
};
use crate::{GamePhase, MissionState};
use bevy::audio::{SpatialListener, Volume};
#[cfg(not(target_os = "android"))]
use bevy::input::mouse::MouseMotion;
#[cfg(target_os = "android")]
use bevy::input::touch::Touches;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
#[cfg(not(target_os = "android"))]
use bevy::window::CursorGrabMode;
use bevy::window::PrimaryWindow;
#[cfg(target_os = "android")]
use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerControls>()
            .init_resource::<StaminaState>()
            .configure_sets(Update, PlayerInputSet)
            .add_systems(Startup, spawn_bima_player)
            .add_systems(
                Update,
                (
                    player_look_and_move,
                    animate_bima_body_and_hands,
                    handle_world_interactions,
                )
                    .chain()
                    .after(PlayerInputSet),
            );

        #[cfg(not(target_os = "android"))]
        app.add_systems(
            Update,
            (manage_cursor_lock, collect_desktop_controls)
                .chain()
                .in_set(PlayerInputSet),
        );

        #[cfg(target_os = "android")]
        app.add_systems(Startup, setup_mobile_controls).add_systems(
            Update,
            (collect_mobile_controls, sync_mobile_controls)
                .chain()
                .in_set(PlayerInputSet),
        );
    }
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerInputSet;

#[derive(Resource, Default)]
pub struct PlayerControls {
    pub movement: Vec2,
    pub look_delta: Vec2,
    pub sprint_pressed: bool,
    pub interact_just_pressed: bool,
    pub flashlight_just_pressed: bool,
    pub phone_just_pressed: bool,
    pub camera_just_pressed: bool,
    pub submit_just_pressed: bool,
    pub advance_just_pressed: bool,
    pub mouse_left_just_pressed: bool,
}

#[derive(Resource)]
struct StaminaState {
    current: f32,
    recovery_delay: f32,
    exhausted: bool,
    breath_phase: f32,
}

impl Default for StaminaState {
    fn default() -> Self {
        Self {
            current: 1.0,
            recovery_delay: 0.0,
            exhausted: false,
            breath_phase: 0.0,
        }
    }
}

#[derive(Component)]
pub struct PlayerRoot {
    pub yaw: f32,
    pub pitch: f32,
    pub walk_bob_timer: f32,
    pub sway_offset: Vec2,
    pub movement_velocity: Vec2,
    pub camera_bob: Vec2,
    pub camera_roll: f32,
}

#[derive(Component)]
pub struct PlayerCamera {
    pub base_fov: f32,
}

#[derive(Component)]
pub struct RightFlashlightArm {
    pub is_on: bool,
}

#[derive(Component)]
struct FlashlightInertia {
    world_rotation: Quat,
}

#[derive(Component)]
pub struct FlashlightBeam;

#[derive(Component)]
pub struct FlashlightLensMesh;

#[derive(Component)]
pub struct LeftPhoneArm {
    pub raise_alpha: f32,
}

#[derive(Component)]
pub struct BimaLowerBody;

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileJoystickVisual;

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileJoystickKnob;

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileActionButton(MobileAction);

#[cfg(target_os = "android")]
#[derive(Clone, Copy)]
enum MobileAction {
    Sprint,
    Interact,
    Phone,
    Flashlight,
    Camera,
    Submit,
}

#[cfg(not(target_os = "android"))]
fn collect_desktop_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut controls: ResMut<PlayerControls>,
) {
    controls.movement = Vec2::new(
        keys.pressed(KeyCode::KeyD) as i32 as f32 - keys.pressed(KeyCode::KeyA) as i32 as f32,
        keys.pressed(KeyCode::KeyS) as i32 as f32 - keys.pressed(KeyCode::KeyW) as i32 as f32,
    )
    .clamp_length_max(1.0);
    controls.sprint_pressed = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    controls.look_delta = Vec2::ZERO;

    let cursor_locked = windows
        .get_single()
        .is_ok_and(|window| window.cursor_options.grab_mode == CursorGrabMode::Locked);
    for event in mouse_motion.read() {
        if cursor_locked {
            controls.look_delta += event.delta;
        }
    }

    controls.interact_just_pressed = keys.just_pressed(KeyCode::KeyE);
    controls.flashlight_just_pressed = keys.just_pressed(KeyCode::KeyF);
    controls.phone_just_pressed =
        keys.just_pressed(KeyCode::KeyH) || keys.just_pressed(KeyCode::Tab);
    controls.camera_just_pressed = keys.just_pressed(KeyCode::KeyC);
    controls.submit_just_pressed = keys.just_pressed(KeyCode::Enter);
    controls.advance_just_pressed = keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::Enter)
        || mouse.just_pressed(MouseButton::Left);
    controls.mouse_left_just_pressed = mouse.just_pressed(MouseButton::Left);
}

#[cfg(target_os = "android")]
fn setup_mobile_controls(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                bottom: Val::Px(24.0),
                width: Val::Px(144.0),
                height: Val::Px(144.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.13, 0.16, 0.40)),
            BorderColor(Color::srgba(0.75, 0.82, 0.88, 0.48)),
            BorderRadius::all(Val::Px(72.0)),
            MobileJoystickVisual,
        ))
        .with_children(|joystick| {
            joystick.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(45.0),
                    bottom: Val::Px(45.0),
                    width: Val::Px(54.0),
                    height: Val::Px(54.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.75, 0.82, 0.88, 0.48)),
                BorderRadius::all(Val::Px(27.0)),
                MobileJoystickVisual,
                MobileJoystickKnob,
            ));
        });

    spawn_mobile_action_button(&mut commands, "LARI", MobileAction::Sprint, 176.0, 24.0);
    spawn_mobile_action_button(&mut commands, "PAKAI", MobileAction::Interact, 100.0, 24.0);
    spawn_mobile_action_button(&mut commands, "HP", MobileAction::Phone, 24.0, 24.0);
    spawn_mobile_action_button(
        &mut commands,
        "SENTER",
        MobileAction::Flashlight,
        176.0,
        100.0,
    );
    spawn_mobile_action_button(&mut commands, "KAMERA", MobileAction::Camera, 100.0, 100.0);
    spawn_mobile_action_button(&mut commands, "KIRIM", MobileAction::Submit, 24.0, 100.0);
}

#[cfg(target_os = "android")]
fn spawn_mobile_action_button(
    commands: &mut Commands,
    label: &'static str,
    action: MobileAction,
    right: f32,
    bottom: f32,
) {
    let (top, bottom) = if matches!(action, MobileAction::Phone) {
        (Val::Px(24.0), Val::Auto)
    } else {
        (Val::Auto, Val::Px(bottom))
    };
    commands
        .spawn((
            Button,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(right),
                top,
                bottom,
                width: Val::Px(68.0),
                height: Val::Px(68.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.09, 0.10, 0.78)),
            BorderColor(Color::srgba(0.70, 0.80, 0.76, 0.70)),
            BorderRadius::all(Val::Px(12.0)),
            MobileActionButton(action),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.96, 0.93)),
            ));
        });
}

#[cfg(target_os = "android")]
fn collect_mobile_controls(
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Query<(Entity, Ref<Interaction>, &MobileActionButton)>,
    mut knob_q: Query<&mut Node, With<MobileJoystickKnob>>,
    mut controls: ResMut<PlayerControls>,
    mut pressed_buttons: Local<HashSet<Entity>>,
) {
    controls.movement = Vec2::ZERO;
    controls.look_delta = Vec2::ZERO;
    controls.sprint_pressed = false;
    controls.interact_just_pressed = false;
    controls.flashlight_just_pressed = false;
    controls.phone_just_pressed = false;
    controls.camera_just_pressed = false;
    controls.submit_just_pressed = false;
    controls.advance_just_pressed = touches.any_just_pressed();
    controls.mouse_left_just_pressed = false;

    if let Ok(window) = windows.get_single() {
        let height = window.height();
        let width = window.width();
        let joystick_center = Vec2::new(96.0, height - 96.0);

        for touch in touches.iter() {
            let start = touch.start_position();
            if start.x < width * 0.45 && (start - joystick_center).length() < 112.0 {
                let offset = touch.position() - joystick_center;
                controls.movement = Vec2::new(offset.x, -offset.y).clamp_length_max(56.0) / 56.0;
            } else if start.x > width * 0.40 && start.y < height - 185.0 {
                controls.look_delta += touch.delta() * 1.15;
            }
        }

        if let Ok(mut knob) = knob_q.get_single_mut() {
            knob.left = Val::Px(45.0 + controls.movement.x * 32.0);
            knob.bottom = Val::Px(45.0 + controls.movement.y * 32.0);
        }
    }

    for (entity, interaction, button) in &buttons {
        let pressed = *interaction == Interaction::Pressed;
        let just_pressed = pressed && pressed_buttons.insert(entity);
        if !pressed {
            pressed_buttons.remove(&entity);
        }

        match button.0 {
            MobileAction::Sprint => controls.sprint_pressed = pressed,
            MobileAction::Interact => controls.interact_just_pressed |= just_pressed,
            MobileAction::Phone => controls.phone_just_pressed |= just_pressed,
            MobileAction::Flashlight => controls.flashlight_just_pressed |= just_pressed,
            MobileAction::Camera => controls.camera_just_pressed |= just_pressed,
            MobileAction::Submit => controls.submit_just_pressed |= just_pressed,
        }
    }
}

#[cfg(target_os = "android")]
fn sync_mobile_controls(
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    mut action_q: Query<(&MobileActionButton, &mut Visibility), Without<MobileJoystickVisual>>,
    mut joystick_q: Query<
        &mut Visibility,
        (With<MobileJoystickVisual>, Without<MobileActionButton>),
    >,
) {
    let active = *phase == GamePhase::Playing && !phone.is_open;
    for (button, mut visibility) in &mut action_q {
        *visibility = if matches!(button.0, MobileAction::Phone) {
            if *phase == GamePhase::Playing {
                Visibility::Visible
            } else {
                Visibility::Hidden
            }
        } else if active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    for mut visibility in &mut joystick_q {
        *visibility = if active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn spawn_bima_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<GameMaterials>,
) {
    let start_x = 0.0;
    let start_z = 11.4;
    let start_y = terrain_height_at(start_x, start_z);

    let hand_right_mesh = meshes.add(build_bima_hand_mesh(false));
    let hand_left_mesh = meshes.add(build_bima_hand_mesh(true));
    let sleeve_mesh = meshes.add(build_bima_sleeve_mesh());
    let flashlight_mesh = meshes.add(build_flashlight_body_mesh());

    commands
        .spawn((
            Transform::from_xyz(start_x, start_y, start_z),
            Visibility::default(),
            PlayerRoot {
                yaw: 0.0,
                pitch: -0.04,
                walk_bob_timer: 0.0,
                sway_offset: Vec2::ZERO,
                movement_velocity: Vec2::ZERO,
                camera_bob: Vec2::ZERO,
                camera_roll: 0.0,
            },
        ))
        .with_children(|player| {
            // 1. FISIK TUBUH BAWAH BIMA (Terlihat saat menunduk ke bawah)
            player
                .spawn((
                    Transform::from_xyz(0.0, 0.88, 0.04),
                    Visibility::default(),
                    BimaLowerBody,
                ))
                .with_children(|body| {
                    body.spawn((
                        Mesh3d(meshes.add(Capsule3d::new(0.15, 0.28))),
                        MeshMaterial3d(mats.bima_uniform.clone()),
                        Transform::from_xyz(0.0, 0.04, 0.02).with_scale(Vec3::new(1.15, 1.0, 0.78)),
                    ));
                    for side in [-0.105f32, 0.105f32] {
                        body.spawn((
                            Mesh3d(meshes.add(Capsule3d::new(0.068, 0.62))),
                            MeshMaterial3d(mats.bima_trousers.clone()),
                            Transform::from_xyz(side, -0.44, 0.0),
                        ));
                        body.spawn((
                            Mesh3d(meshes.add(Cuboid::new(0.10, 0.09, 0.24))),
                            MeshMaterial3d(mats.dark_iron.clone()),
                            Transform::from_xyz(side, -0.82, -0.04),
                        ));
                    }
                });

            // 2. KAMERA MATA BIMA + LENGAN KANAN (SENTER) & LENGAN KIRI (HP)
            player
                .spawn((
                    Camera3d::default(),
                    Msaa::Off,
                    SpatialListener::new(0.18),
                    Transform::from_xyz(0.0, 1.66, 0.0),
                    DistanceFog {
                        color: Color::srgb(0.03, 0.045, 0.065),
                        falloff: FogFalloff::Exponential { density: 0.032 },
                        ..default()
                    },
                    PlayerCamera {
                        base_fov: FRAC_PI_4,
                    },
                ))
                .with_children(|cam| {
                    // --- TANGAN KANAN BIMA MEMEGANG SENTER 3D ---
                    cam.spawn((
                        Transform::from_xyz(0.24, -0.22, -0.34),
                        Visibility::default(),
                        RightFlashlightArm { is_on: true },
                        FlashlightInertia {
                            world_rotation: Quat::from_rotation_x(-0.04),
                        },
                    ))
                    .with_children(|arm| {
                        arm.spawn((
                            Mesh3d(sleeve_mesh.clone()),
                            MeshMaterial3d(mats.bima_uniform.clone()),
                            Transform::from_xyz(0.02, -0.02, 0.04).with_rotation(Quat::from_euler(
                                EulerRot::YXZ,
                                -0.18,
                                0.14,
                                0.0,
                            )),
                        ));
                        arm.spawn((
                            Mesh3d(hand_right_mesh),
                            MeshMaterial3d(mats.bima_skin.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.02),
                        ));
                        arm.spawn((
                            Mesh3d(flashlight_mesh),
                            MeshMaterial3d(mats.flashlight_body.clone()),
                            Transform::from_xyz(0.0, 0.0, -0.02),
                        ))
                        .with_children(|fl| {
                            fl.spawn((
                                Mesh3d(meshes.add(Cylinder::new(0.024, 0.004))),
                                MeshMaterial3d(mats.flashlight_lens_on.clone()),
                                Transform::from_xyz(0.0, 0.0, -0.146)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                                FlashlightLensMesh,
                            ));
                            fl.spawn((
                                SpotLight {
                                    color: Color::srgb(1.0, 0.94, 0.80),
                                    intensity: 4800.0,
                                    range: 34.0,
                                    inner_angle: 0.24,
                                    outer_angle: 0.56,
                                    shadows_enabled: true,
                                    ..default()
                                },
                                Transform::from_xyz(0.0, 0.0, -0.16),
                                FlashlightBeam,
                            ));
                        });
                    });

                    // --- TANGAN KIRI BIMA MEMEGANG SMARTPHONE 3D ---
                    cam.spawn((
                        Transform::from_xyz(-0.26, -0.44, -0.26),
                        Visibility::default(),
                        LeftPhoneArm { raise_alpha: 1.0 },
                    ))
                    .with_children(|arm| {
                        arm.spawn((
                            Mesh3d(sleeve_mesh),
                            MeshMaterial3d(mats.bima_uniform.clone()),
                            Transform::from_xyz(-0.02, -0.02, 0.04)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.22, 0.16, 0.0)),
                        ));
                        arm.spawn((
                            Mesh3d(meshes.add(Cylinder::new(0.036, 0.018))),
                            MeshMaterial3d(mats.dark_iron.clone()),
                            Transform::from_xyz(0.0, 0.004, 0.072)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        ));
                        arm.spawn((
                            Mesh3d(hand_left_mesh),
                            MeshMaterial3d(mats.bima_skin.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.02),
                        ));
                        arm.spawn((
                            Mesh3d(meshes.add(Cuboid::new(0.084, 0.010, 0.156))),
                            MeshMaterial3d(mats.phone_chassis.clone()),
                            Transform::from_xyz(0.0, 0.014, -0.068),
                        ))
                        .with_children(|phone| {
                            phone.spawn((
                                Mesh3d(meshes.add(Plane3d::default().mesh().size(0.076, 0.144))),
                                MeshMaterial3d(mats.phone_screen_mat.clone()),
                                Transform::from_xyz(0.0, 0.0056, 0.0),
                            ));
                            phone.spawn((
                                PointLight {
                                    color: Color::srgb(0.65, 0.88, 0.72),
                                    intensity: 18.0,
                                    range: 1.1,
                                    shadows_enabled: false,
                                    ..default()
                                },
                                Transform::from_xyz(0.0, 0.08, 0.0),
                            ));
                        });
                    });
                });
        });
}

#[cfg(not(target_os = "android"))]
fn manage_cursor_lock(
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    mouse_btn: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = windows.get_single_mut() else {
        return;
    };

    let should_unlock = *phase != GamePhase::Playing || phone.is_open;
    if should_unlock {
        window.cursor_options.grab_mode = CursorGrabMode::None;
        window.cursor_options.visible = true;
    } else if mouse_btn.just_pressed(MouseButton::Left) {
        window.cursor_options.grab_mode = CursorGrabMode::Locked;
        window.cursor_options.visible = false;
    } else if keys.just_pressed(KeyCode::Escape) {
        window.cursor_options.grab_mode = CursorGrabMode::None;
        window.cursor_options.visible = true;
    }
}

fn player_look_and_move(
    time: Res<Time>,
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    controls: Res<PlayerControls>,
    mut stamina: ResMut<StaminaState>,
    mut player_q: Query<(&mut PlayerRoot, &mut Transform)>,
    mut cam_q: Query<(&mut Transform, &mut Projection, &PlayerCamera), (Without<PlayerRoot>,)>,
    colliders: Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
    doors: Query<&HingedDoor>,
) {
    let dt = time.delta_secs();
    let Ok((mut player, mut p_tf)) = player_q.get_single_mut() else {
        return;
    };
    let Ok((mut cam_tf, mut projection, camera)) = cam_q.get_single_mut() else {
        return;
    };

    let can_control = *phase == GamePhase::Playing && !phone.is_open;
    if can_control {
        player.yaw -= controls.look_delta.x * 0.0022;
        player.pitch = (player.pitch - controls.look_delta.y * 0.0020).clamp(-1.32, 1.32);
        player.sway_offset = player.sway_offset.lerp(
            Vec2::new(
                -controls.look_delta.x * 0.0008,
                controls.look_delta.y * 0.0008,
            ),
            (dt * 12.0).min(1.0),
        );
    } else {
        player.sway_offset = player.sway_offset.lerp(Vec2::ZERO, (dt * 8.0).min(1.0));
    }

    p_tf.rotation = Quat::from_rotation_y(player.yaw);

    let move_input = if can_control {
        controls.movement.clamp_length_max(1.0)
    } else {
        Vec2::ZERO
    };
    let sprint_requested = controls.sprint_pressed && move_input.length_squared() > 0.01;
    let sprinting = advance_stamina(&mut stamina, sprint_requested, dt);

    let speed = if sprinting {
        2.45 + (3.8 - 2.45) * stamina.current
    } else {
        2.45
    };
    let target_velocity = move_input * speed;
    let acceleration = if move_input.length_squared() > 0.01 {
        8.0
    } else {
        6.0
    };
    let velocity_blend = (1.0 - (-acceleration * dt).exp()).clamp(0.0, 1.0);
    player.movement_velocity = player
        .movement_velocity
        .lerp(target_velocity, velocity_blend);

    if can_control && player.movement_velocity.length_squared() > 0.0025 {
        let local_velocity = Vec3::new(player.movement_velocity.x, 0.0, player.movement_velocity.y);
        let step = p_tf.rotation * local_velocity * dt;
        let radius = 0.34;
        let next_x = Vec3::new(
            p_tf.translation.x + step.x,
            p_tf.translation.y,
            p_tf.translation.z,
        );
        if !collides_at(next_x, radius, &colliders, &doors) {
            p_tf.translation.x = next_x.x;
        }
        let next_z = Vec3::new(
            p_tf.translation.x,
            p_tf.translation.y,
            p_tf.translation.z + step.z,
        );
        if !collides_at(next_z, radius, &colliders, &doors) {
            p_tf.translation.z = next_z.z;
        }
    }

    let ground_y = compute_walkable_height(p_tf.translation.x, p_tf.translation.z);
    p_tf.translation.y += (ground_y - p_tf.translation.y) * (dt * 16.0).min(1.0);

    let velocity_ratio = (player.movement_velocity.length() / 3.8).clamp(0.0, 1.0);
    let is_moving = velocity_ratio > 0.02;
    if is_moving {
        player.walk_bob_timer += dt * if sprinting { 14.0 } else { 9.0 };
    }

    let bob_amplitude = if sprinting { 0.034 } else { 0.021 } * velocity_ratio;
    let target_bob = if is_moving {
        Vec2::new(
            player.walk_bob_timer.sin() * bob_amplitude * 0.32,
            player.walk_bob_timer.mul_add(2.0, 0.0).sin().abs() * bob_amplitude,
        )
    } else {
        Vec2::ZERO
    };
    let camera_blend = (1.0 - (-12.0 * dt).exp()).clamp(0.0, 1.0);
    player.camera_bob = player.camera_bob.lerp(target_bob, camera_blend);

    let target_roll = (-player.movement_velocity.x / 3.8 * 0.035).clamp(-0.035, 0.035);
    player.camera_roll += (target_roll - player.camera_roll) * camera_blend;
    cam_tf.translation = Vec3::new(player.camera_bob.x, 1.66 + player.camera_bob.y, 0.0);
    cam_tf.rotation =
        Quat::from_rotation_x(player.pitch) * Quat::from_rotation_z(player.camera_roll);

    stamina.breath_phase = (stamina.breath_phase
        + dt * if stamina.exhausted {
            3.5
        } else if sprinting {
            2.8
        } else {
            1.35
        })
    .rem_euclid(TAU);
    let fatigue = 1.0 - stamina.current;
    let breath_pulse = stamina.breath_phase.sin() * (0.0015 + fatigue * 0.0045);
    if let Projection::Perspective(perspective) = &mut *projection {
        perspective.fov = (camera.base_fov - fatigue * 0.035 + breath_pulse)
            .clamp(camera.base_fov - 0.05, camera.base_fov + 0.005);
    }
}

fn advance_stamina(stamina: &mut StaminaState, sprint_requested: bool, dt: f32) -> bool {
    let sprinting = sprint_requested && !stamina.exhausted && stamina.current > 0.0;
    if sprinting {
        stamina.current = (stamina.current - dt * 0.24).max(0.0);
        stamina.recovery_delay = 1.2;
        if stamina.current <= f32::EPSILON {
            stamina.exhausted = true;
        }
    } else if !sprint_requested {
        if stamina.recovery_delay > 0.0 {
            stamina.recovery_delay = (stamina.recovery_delay - dt).max(0.0);
        } else {
            stamina.current = (stamina.current + dt * 0.20).min(1.0);
            if stamina.exhausted && stamina.current >= 0.25 {
                stamina.exhausted = false;
            }
        }
    }

    sprinting
}

fn compute_walkable_height(x: f32, z: f32) -> f32 {
    if x.abs() < 5.38 && z.abs() < 5.38 {
        return 0.14;
    }
    if (x.abs() < 2.8 && z >= 5.38 && z <= 7.5) || (x.abs() < 2.1 && z <= -5.38 && z >= -7.25) {
        return 0.12;
    }
    terrain_height_at(x, z)
}

fn collides_at(
    pos: Vec3,
    radius: f32,
    colliders: &Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
    doors: &Query<&HingedDoor>,
) -> bool {
    for door in doors {
        if door.is_open {
            continue;
        }
        match door.label {
            "Pintu Utama" => {
                if pos.x.abs() < 0.72 && (pos.z - 5.5).abs() < (0.18 + radius) {
                    return true;
                }
            }
            "Pintu Belakang" => {
                if pos.x.abs() < 0.72 && (pos.z + 5.5).abs() < (0.18 + radius) {
                    return true;
                }
            }
            "Pintu Gudang" => {
                if (pos.x + 1.6).abs() < (0.18 + radius) && pos.z > -2.22 && pos.z < -0.92 {
                    return true;
                }
            }
            "Pintu Kamar Tidur" => {
                if (pos.x - 1.6).abs() < (0.18 + radius) && pos.z > -2.22 && pos.z < -0.92 {
                    return true;
                }
            }
            _ => {}
        }
    }

    for (tf, col) in colliders {
        let dx = (pos.x - tf.translation.x).abs();
        let dz = (pos.z - tf.translation.z).abs();
        if dx < (col.half_extents.x + radius) && dz < (col.half_extents.z + radius) {
            return true;
        }
    }
    false
}

fn animate_bima_body_and_hands(
    time: Res<Time>,
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    player_q: Query<&PlayerRoot>,
    mut right_arm_q: Query<
        (&RightFlashlightArm, &mut Transform, &mut FlashlightInertia),
        Without<LeftPhoneArm>,
    >,
    mut left_arm_q: Query<(&mut LeftPhoneArm, &mut Transform), Without<RightFlashlightArm>>,
) {
    let dt = time.delta_secs();
    let Ok(player) = player_q.get_single() else {
        return;
    };

    let bob_x = (player.walk_bob_timer).cos() * 0.012;
    let bob_y = (player.walk_bob_timer * 2.0).sin() * 0.010;

    if let Ok((_arm, mut r_tf, mut inertia)) = right_arm_q.get_single_mut() {
        let target_pos = Vec3::new(
            0.23 + bob_x + player.sway_offset.x,
            -0.21 + bob_y + player.sway_offset.y,
            -0.33,
        );
        r_tf.translation = r_tf.translation.lerp(target_pos, (dt * 14.0).min(1.0));
        let camera_world_rotation = Quat::from_rotation_y(player.yaw)
            * Quat::from_rotation_x(player.pitch)
            * Quat::from_rotation_z(player.camera_roll);
        let hand_sway = Quat::from_euler(
            EulerRot::YXZ,
            player.sway_offset.x * 1.8,
            player.sway_offset.y * 1.8,
            -0.08 + bob_x * 2.5,
        );
        let target_world_rotation = camera_world_rotation * hand_sway;
        let inertia_blend = (1.0 - (-8.0 * dt).exp()).clamp(0.0, 1.0);
        inertia.world_rotation = inertia
            .world_rotation
            .slerp(target_world_rotation, inertia_blend);
        r_tf.rotation = camera_world_rotation.inverse() * inertia.world_rotation;
    }

    if let Ok((mut l_arm, mut l_tf)) = left_arm_q.get_single_mut() {
        let want_raised = *phase == GamePhase::IntroSmsCutscene || phone.is_open;
        let target_alpha = if want_raised { 1.0 } else { 0.0 };
        l_arm.raise_alpha += (target_alpha - l_arm.raise_alpha) * (dt * 8.5).min(1.0);

        let lowered_pos = Vec3::new(-0.28 + bob_x, -0.46 + bob_y, -0.22);
        let lowered_rot = Quat::from_euler(EulerRot::YXZ, 0.25, -0.45, 0.15);

        let raised_pos = Vec3::new(
            -0.11 + bob_x * 0.4 + player.sway_offset.x * 0.6,
            -0.085 + bob_y * 0.4 + player.sway_offset.y * 0.6,
            -0.265,
        );
        let raised_rot = Quat::from_euler(EulerRot::YXZ, -0.14, 1.24, 0.06);

        l_tf.translation = lowered_pos.lerp(raised_pos, l_arm.raise_alpha);
        l_tf.rotation = lowered_rot.slerp(raised_rot, l_arm.raise_alpha);
    }
}

fn play_sfx(commands: &mut Commands, assets: &GameAssets, cue: &'static str) {
    spawn_audio(commands, assets, cue, PlaybackSettings::DESPAWN, None);
}

fn play_loop(commands: &mut Commands, assets: &GameAssets, cue: &'static str, position: Vec3) {
    if let Some(entity) = spawn_audio(
        commands,
        assets,
        cue,
        PlaybackSettings::LOOP
            .with_spatial(true)
            .with_volume(Volume::new(0.76)),
        Some(Transform::from_translation(position)),
    ) {
        commands.entity(entity).insert(SpatialAudioEmitter {
            base_volume: 0.76,
            reference_distance: 5.0,
        });
    }
}

fn handle_world_interactions(
    mut commands: Commands,
    game_assets: Res<GameAssets>,
    controls: Res<PlayerControls>,
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    mats: Res<GameMaterials>,
    mut mission: ResMut<MissionState>,
    player_q: Query<(&Transform, &PlayerRoot)>,
    mut door_q: Query<(&mut HingedDoor, &Transform)>,
    logbook_q: Query<&Transform, With<LogbookInteractable>>,
    genset_q: Query<&Transform, With<GeneratorInteractable>>,
    mut led_q: Query<&mut MeshMaterial3d<StandardMaterial>, With<GeneratorIndicatorLed>>,
    mut work_light_q: Query<&mut PointLight, With<GeneratorWorkLight>>,
    mut right_arm_q: Query<&mut RightFlashlightArm>,
    mut beam_q: Query<&mut SpotLight, With<FlashlightBeam>>,
    mut lens_q: Query<
        &mut MeshMaterial3d<StandardMaterial>,
        (With<FlashlightLensMesh>, Without<GeneratorIndicatorLed>),
    >,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    if controls.flashlight_just_pressed {
        if let Ok(mut arm) = right_arm_q.get_single_mut() {
            arm.is_on = !arm.is_on;
            if let Ok(mut beam) = beam_q.get_single_mut() {
                beam.intensity = if arm.is_on { 4800.0 } else { 0.0 };
            }
            if let Ok(mut lens) = lens_q.get_single_mut() {
                lens.0 = if arm.is_on {
                    mats.flashlight_lens_on.clone()
                } else {
                    mats.flashlight_lens_off.clone()
                };
            }
        }
    }

    if phone.is_open || !controls.interact_just_pressed {
        return;
    }

    let Ok((p_tf, player)) = player_q.get_single() else {
        return;
    };
    let forward = Quat::from_rotation_y(player.yaw) * -Vec3::Z;
    let eye = p_tf.translation + Vec3::Y * 1.4;

    let mut best_door: Option<(usize, f32)> = None;
    for (i, (_door, d_tf)) in door_q.iter().enumerate() {
        let door_center = d_tf.translation + Vec3::Y * 1.1 + (d_tf.rotation * Vec3::X) * 0.6;
        let to_door = door_center - eye;
        let dist = to_door.length();
        if dist < 2.6 && to_door.normalize().dot(forward) > 0.35 {
            if best_door.map_or(true, |(_, d)| dist < d) {
                best_door = Some((i, dist));
            }
        }
    }

    if let Some((idx, _)) = best_door {
        if let Some((mut door, _)) = door_q.iter_mut().nth(idx) {
            door.is_open = !door.is_open;
            play_sfx(&mut commands, &game_assets, "door_creak");
            mission.status_hint = if door.is_open {
                format!("{} dibuka.", door.label)
            } else {
                format!("{} ditutup.", door.label)
            };
            return;
        }
    }

    if let Ok(lb_tf) = logbook_q.get_single() {
        let to_lb = lb_tf.translation - eye;
        if to_lb.length() < 2.2 && to_lb.normalize().dot(forward) > 0.45 {
            mission.inspected_logbook = true;
            mission.horror_tension = (mission.horror_tension + 0.14).min(0.95);
            mission.status_hint =
                "Log Patroli (01:15 WIB): 'Jangan percaya suara panggilan dari balik kabut belakang pos. Nyalakan genset & foto bukti saja.'"
                    .to_string();
            return;
        }
    }

    if let Ok(g_tf) = genset_q.get_single() {
        let to_g = (g_tf.translation + Vec3::Y * 0.5) - eye;
        if to_g.length() < 2.8 && to_g.normalize().dot(forward) > 0.35 {
            if !mission.generator_running {
                mission.generator_running = true;
                mission.horror_tension = 0.85;
                play_loop(
                    &mut commands,
                    &game_assets,
                    "generator_loop",
                    g_tf.translation,
                );
                mission.status_hint =
                    "Genset menyala! Tekan [C] untuk membuka kamera HP & memotret bukti."
                        .to_string();
                if let Ok(mut led) = led_q.get_single_mut() {
                    led.0 = mats.indicator_on.clone();
                }
                if let Ok(mut light) = work_light_q.get_single_mut() {
                    light.intensity = 420.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamina_requires_a_break_after_exhaustion() {
        let mut stamina = StaminaState::default();

        assert!(advance_stamina(&mut stamina, true, 1.0));
        assert!((stamina.current - 0.76).abs() < 0.001);
        assert!(advance_stamina(&mut stamina, true, 4.0));
        assert_eq!(stamina.current, 0.0);
        assert!(stamina.exhausted);
        assert!(!advance_stamina(&mut stamina, true, 1.0));
        assert_eq!(stamina.current, 0.0);

        advance_stamina(&mut stamina, false, 1.3);
        assert_eq!(stamina.current, 0.0);
        advance_stamina(&mut stamina, false, 1.0);
        assert!(stamina.current > 0.0);
        assert!(stamina.exhausted);
        advance_stamina(&mut stamina, false, 0.3);
        assert!(!stamina.exhausted);
    }
}
