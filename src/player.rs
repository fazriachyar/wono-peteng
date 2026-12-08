use crate::meshes::{
    build_bima_hand_mesh, build_bima_sleeve_mesh, build_flashlight_body_mesh, terrain_height_at,
};
use crate::phone_system::PhoneState;
use crate::textures::GameMaterials;
use crate::world_ch1::{
    GeneratorIndicatorLed, GeneratorInteractable, GeneratorWorkLight, HingedDoor,
    LogbookInteractable, WallCollider,
};
use crate::{GamePhase, MissionState};
use bevy::input::mouse::MouseMotion;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};
use std::f32::consts::FRAC_PI_2;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_bima_player).add_systems(
            Update,
            (
                manage_cursor_lock,
                player_look_and_move,
                animate_bima_body_and_hands,
                handle_world_interactions,
            ),
        );
    }
}

#[derive(Component)]
pub struct PlayerRoot {
    pub yaw: f32,
    pub pitch: f32,
    pub walk_bob_timer: f32,
    pub sway_offset: Vec2,
}

#[derive(Component)]
pub struct PlayerCamera;

#[derive(Component)]
pub struct RightFlashlightArm {
    pub is_on: bool,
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
                        Transform::from_xyz(0.0, 0.04, 0.02)
                            .with_scale(Vec3::new(1.15, 1.0, 0.78)),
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
                    Transform::from_xyz(0.0, 1.66, 0.0),
                    DistanceFog {
                        color: Color::srgb(0.018, 0.024, 0.034),
                        falloff: FogFalloff::Exponential { density: 0.040 },
                        ..default()
                    },
                    PlayerCamera,
                ))
                .with_children(|cam| {
                    // --- TANGAN KANAN BIMA MEMEGANG SENTER 3D ---
                    cam.spawn((
                        Transform::from_xyz(0.24, -0.22, -0.34),
                        Visibility::default(),
                        RightFlashlightArm { is_on: true },
                    ))
                    .with_children(|arm| {
                        arm.spawn((
                            Mesh3d(sleeve_mesh.clone()),
                            MeshMaterial3d(mats.bima_uniform.clone()),
                            Transform::from_xyz(0.02, -0.02, 0.04)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, -0.18, 0.14, 0.0)),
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
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse_ev: EventReader<MouseMotion>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut player_q: Query<(&mut PlayerRoot, &mut Transform)>,
    mut cam_q: Query<&mut Transform, (With<PlayerCamera>, Without<PlayerRoot>)>,
    colliders: Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
    doors: Query<&HingedDoor>,
) {
    let dt = time.delta_secs();
    let Ok((mut player, mut p_tf)) = player_q.get_single_mut() else {
        return;
    };
    let Ok(mut cam_tf) = cam_q.get_single_mut() else {
        return;
    };

    let cursor_locked = windows
        .get_single()
        .map(|w| w.cursor_options.grab_mode == CursorGrabMode::Locked)
        .unwrap_or(false);

    let mut mouse_delta = Vec2::ZERO;
    for ev in mouse_ev.read() {
        mouse_delta += ev.delta;
    }

    if *phase == GamePhase::Playing && cursor_locked {
        player.yaw -= mouse_delta.x * 0.0022;
        player.pitch = (player.pitch - mouse_delta.y * 0.0020).clamp(-1.32, 1.32);
        player.sway_offset = player.sway_offset.lerp(
            Vec2::new(-mouse_delta.x * 0.0008, mouse_delta.y * 0.0008),
            (dt * 12.0).min(1.0),
        );
    } else {
        player.sway_offset = player.sway_offset.lerp(Vec2::ZERO, (dt * 8.0).min(1.0));
    }

    p_tf.rotation = Quat::from_rotation_y(player.yaw);

    let mut move_input = Vec2::ZERO;
    if *phase == GamePhase::Playing && !phone.is_open {
        if keys.pressed(KeyCode::KeyW) {
            move_input.y -= 1.0;
        }
        if keys.pressed(KeyCode::KeyS) {
            move_input.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyA) {
            move_input.x -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) {
            move_input.x += 1.0;
        }
    }

    let is_moving = move_input.length_squared() > 0.01;
    if is_moving {
        let dir_local = Vec3::new(move_input.x, 0.0, move_input.y).normalize();
        let world_dir = p_tf.rotation * dir_local;
        let speed = if keys.pressed(KeyCode::ShiftLeft) {
            3.8
        } else {
            2.45
        };
        let step = world_dir * speed * dt;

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

        player.walk_bob_timer += dt * (speed * 3.8);
    } else {
        player.walk_bob_timer += dt * 1.2;
    }

    let ground_y = compute_walkable_height(p_tf.translation.x, p_tf.translation.z);
    p_tf.translation.y += (ground_y - p_tf.translation.y) * (dt * 16.0).min(1.0);

    let bob_y = if is_moving {
        (player.walk_bob_timer * 2.0).sin().abs() * 0.026
    } else {
        (player.walk_bob_timer).sin() * 0.004
    };
    cam_tf.translation = Vec3::new(0.0, 1.66 + bob_y, 0.0);
    cam_tf.rotation = Quat::from_rotation_x(player.pitch);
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
    mut right_arm_q: Query<(&RightFlashlightArm, &mut Transform), Without<LeftPhoneArm>>,
    mut left_arm_q: Query<(&mut LeftPhoneArm, &mut Transform), Without<RightFlashlightArm>>,
) {
    let dt = time.delta_secs();
    let Ok(player) = player_q.get_single() else {
        return;
    };

    let bob_x = (player.walk_bob_timer).cos() * 0.012;
    let bob_y = (player.walk_bob_timer * 2.0).sin() * 0.010;

    if let Ok((_arm, mut r_tf)) = right_arm_q.get_single_mut() {
        let target_pos = Vec3::new(
            0.23 + bob_x + player.sway_offset.x,
            -0.21 + bob_y + player.sway_offset.y,
            -0.33,
        );
        r_tf.translation = r_tf.translation.lerp(target_pos, (dt * 14.0).min(1.0));
        r_tf.rotation = Quat::from_euler(
            EulerRot::YXZ,
            player.sway_offset.x * 1.8,
            player.sway_offset.y * 1.8,
            -0.08 + bob_x * 2.5,
        );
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

fn play_sfx(commands: &mut Commands, asset_server: &AssetServer, rel_path: &'static str) {
    commands.spawn((
        AudioPlayer::new(asset_server.load(rel_path)),
        PlaybackSettings::DESPAWN,
    ));
}

fn play_loop(
    commands: &mut Commands,
    asset_server: &AssetServer,
    rel_path: &'static str,
) {
    commands.spawn((
        AudioPlayer::new(asset_server.load(rel_path)),
        PlaybackSettings::LOOP,
    ));
}

fn handle_world_interactions(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    keys: Res<ButtonInput<KeyCode>>,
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

    if keys.just_pressed(KeyCode::KeyF) {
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

    if phone.is_open || !keys.just_pressed(KeyCode::KeyE) {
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
            play_sfx(&mut commands, &asset_server, "audio/door_creak.wav");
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
                play_loop(&mut commands, &asset_server, "audio/generator_loop.wav");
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
