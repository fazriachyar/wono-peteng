use crate::assets::GameAssets;
use crate::audio::{resolve_failed_audio_players, spawn_audio};
use crate::meshes::{
    build_detailed_genset_mesh, build_door_handle_mesh, build_grass_clump_mesh,
    build_organic_canopy_mesh, build_organic_rock_mesh, build_organic_tree_trunk_mesh,
    build_paneled_door_leaf_mesh, build_terrain_mesh, terrain_height_at,
};
use crate::phone_system::{PhoneState, PhoneTab};
use crate::player::{FlashlightBeam, PlayerCamera, PlayerRoot};
use crate::textures::GameMaterials;
use crate::{GamePhase, MissionState};
use bevy::asset::LoadState;
use bevy::audio::{AudioSinkPlayback, SpatialAudioSink, Volume};
use bevy::prelude::*;
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct WorldCh1Plugin;

impl Plugin for WorldCh1Plugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldAnomalyState>()
            .init_resource::<ForestAudioState>()
            .init_resource::<GameAssets>()
            .add_systems(Startup, spawn_world_ch1)
            .add_systems(
                Update,
                (
                    animate_hinged_doors,
                    animate_night_particles,
                    sync_optional_model_visibility,
                    update_spatial_audio_volumes,
                    play_forest_calls,
                    update_world_anomaly,
                    resolve_failed_audio_players,
                ),
            );
    }
}

#[derive(Component)]
pub struct WallCollider {
    pub half_extents: Vec3,
}

#[derive(Component)]
pub struct HingedDoor {
    pub label: &'static str,
    pub closed_yaw: f32,
    pub open_yaw: f32,
    pub current_yaw: f32,
    pub is_open: bool,
}

#[derive(Component)]
pub struct DoorHandlePivot {
    pub press_angle: f32,
}

#[derive(Component)]
pub struct GeneratorInteractable;

#[derive(Component)]
pub struct LogbookInteractable;

#[derive(Component)]
pub struct GeneratorIndicatorLed;

#[derive(Component)]
pub struct GeneratorWorkLight;

#[derive(Component)]
pub struct SpatialAudioEmitter {
    pub base_volume: f32,
    pub reference_distance: f32,
}

#[derive(Component, Clone, Copy)]
enum OptionalModelKind {
    Radio,
    Generator,
    PineTree,
}

#[derive(Component)]
struct ProceduralModelVisual(OptionalModelKind);

#[derive(Component)]
struct ExternalModelVisual(OptionalModelKind);

#[derive(Component)]
struct AnomalySilhouette;

#[derive(Resource, Default)]
struct WorldAnomalyState {
    left_generator_area: bool,
    triggered: bool,
    elapsed: f32,
    flashlight_hold: f32,
    phone_focus_time: f32,
    knock_played: bool,
}

#[derive(Resource)]
struct ForestAudioState {
    next_call_in: f32,
    rng: StdRng,
}

impl Default for ForestAudioState {
    fn default() -> Self {
        Self {
            next_call_in: 14.0,
            rng: StdRng::seed_from_u64(20261208),
        }
    }
}

#[derive(Component)]
pub struct FlickeringLamp {
    pub base_intensity: f32,
    pub speed: f32,
    pub phase: f32,
    pub variation: f32,
}

#[derive(Component)]
struct NightParticle {
    origin: Vec3,
    phase: f32,
    speed: f32,
    radius: Vec2,
}

fn spawn_world_ch1(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mats: Res<GameMaterials>,
    game_assets: Res<GameAssets>,
) {
    spawn_spatial_loop(
        &mut commands,
        &game_assets,
        "rain_ambience",
        Vec3::new(0.0, terrain_height_at(0.0, -26.0) + 1.0, -26.0),
        0.10,
        15.0,
    );
    spawn_spatial_loop(
        &mut commands,
        &game_assets,
        "night_crickets",
        Vec3::new(-18.0, terrain_height_at(-18.0, 20.0) + 1.0, 20.0),
        0.15,
        16.0,
    );
    spawn_spatial_loop(
        &mut commands,
        &game_assets,
        "night_crickets",
        Vec3::new(20.0, terrain_height_at(20.0, -18.0) + 1.0, -18.0),
        0.13,
        16.0,
    );
    spawn_spatial_loop(
        &mut commands,
        &game_assets,
        "leaves_wind",
        Vec3::new(-24.0, terrain_height_at(-24.0, -10.0) + 2.0, -10.0),
        0.19,
        17.0,
    );
    spawn_spatial_loop(
        &mut commands,
        &game_assets,
        "leaves_wind",
        Vec3::new(22.0, terrain_height_at(22.0, 17.0) + 2.0, 17.0),
        0.16,
        17.0,
    );

    // 1. CAHAYA BULAN & LAMPU TERAS
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.48, 0.59, 0.82),
            illuminance: 70.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(18.0, 8.0, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let porch_lamp_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.72, 0.40),
        emissive: LinearRgba::rgb(2.2, 1.2, 0.45),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(0.075))),
        MeshMaterial3d(porch_lamp_material),
        Transform::from_xyz(0.0, 2.72, 6.85),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.69, 0.38),
            intensity: 520.0,
            range: 8.5,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 2.55, 6.85),
        FlickeringLamp {
            base_intensity: 520.0,
            speed: 0.62,
            phase: 0.83,
            variation: 0.10,
        },
    ));

    let firefly_mesh = meshes.add(Sphere::new(0.022));
    let firefly_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.72, 0.28),
        emissive: LinearRgba::rgb(0.55, 0.78, 0.20),
        unlit: true,
        ..default()
    });
    let mut particle_rng = StdRng::seed_from_u64(202608);
    for _ in 0..18 {
        let origin = Vec3::new(
            particle_rng.gen_range(-2.2..2.2),
            particle_rng.gen_range(1.25..2.35),
            particle_rng.gen_range(6.0..8.7),
        );
        commands.spawn((
            Mesh3d(firefly_mesh.clone()),
            MeshMaterial3d(firefly_material.clone()),
            Transform::from_translation(origin),
            NightParticle {
                origin,
                phase: particle_rng.gen_range(0.0..TAU),
                speed: particle_rng.gen_range(0.25..0.65),
                radius: Vec2::new(
                    particle_rng.gen_range(0.12..0.42),
                    particle_rng.gen_range(0.08..0.24),
                ),
            },
        ));
    }

    let silhouette_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.012, 0.016, 0.022, 0.92),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let silhouette_body = meshes.add(Cuboid::new(0.42, 1.15, 0.24));
    let silhouette_head = meshes.add(Sphere::new(0.18));
    let silhouette_arm = meshes.add(Cuboid::new(0.13, 0.88, 0.15));
    commands
        .spawn((
            Transform::from_xyz(3.1, terrain_height_at(3.1, 7.4), 7.4)
                .with_rotation(Quat::from_rotation_y(FRAC_PI_2)),
            Visibility::Hidden,
            AnomalySilhouette,
        ))
        .with_children(|shadow| {
            shadow.spawn((
                Mesh3d(silhouette_body.clone()),
                MeshMaterial3d(silhouette_material.clone()),
                Transform::from_xyz(0.0, 0.98, 0.0),
            ));
            shadow.spawn((
                Mesh3d(silhouette_head.clone()),
                MeshMaterial3d(silhouette_material.clone()),
                Transform::from_xyz(0.0, 1.68, 0.0),
            ));
            for side in [-0.28, 0.28] {
                shadow.spawn((
                    Mesh3d(silhouette_arm.clone()),
                    MeshMaterial3d(silhouette_material.clone()),
                    Transform::from_xyz(side, 1.03, 0.0)
                        .with_rotation(Quat::from_rotation_z(side.signum() * -0.10)),
                ));
            }
        });

    let terrain_mesh = meshes.add(build_terrain_mesh(85.0, 128));
    commands.spawn((
        Mesh3d(terrain_mesh),
        MeshMaterial3d(mats.forest_soil.clone()),
        Transform::IDENTITY,
    ));

    // 2. PONDASI, TERAS, & LANTAI KERAMIK RUMAH DINAS (y lantai dalam = 0.14)
    let floor_y = 0.14;
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.porch_stone.clone(),
        Vec3::new(0.0, 0.06, 6.45),
        Vec3::new(5.6, 0.12, 2.1),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.porch_stone.clone(),
        Vec3::new(0.0, 0.03, 7.75),
        Vec3::new(2.2, 0.06, 0.65),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.porch_stone.clone(),
        Vec3::new(0.0, 0.06, -6.35),
        Vec3::new(4.2, 0.12, 1.8),
    );

    let tile_mesh = meshes.add(Cuboid::new(11.0, 0.14, 11.0));
    commands.spawn((
        Mesh3d(tile_mesh),
        MeshMaterial3d(mats.ceramic_floor.clone()),
        Transform::from_xyz(0.0, 0.07, 0.0),
    ));

    // 3. DINDING PLESTER TUA + LIS BAWAH (WAINSCOT)
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-1.55, 0.0, 5.5),
        Vec3::new(1.70, 3.0, 0.24),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-4.65, 0.0, 5.5),
        Vec3::new(1.70, 3.0, 0.24),
    );
    spawn_window_wall_segment(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.10, 0.0, 5.5),
        1.40,
        true,
    );

    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(1.55, 0.0, 5.5),
        Vec3::new(1.70, 3.0, 0.24),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(4.65, 0.0, 5.5),
        Vec3::new(1.70, 3.0, 0.24),
    );
    spawn_window_wall_segment(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.10, 0.0, 5.5),
        1.40,
        true,
    );

    // Ambang atas Pintu Utama & Pintu Belakang (tanpa collider lantai)
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 2.66, 5.5),
        Vec3::new(1.48, 0.68, 0.26),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 2.66, -5.5),
        Vec3::new(1.48, 0.68, 0.26),
    );

    // Dinding Belakang (z = -5.5)
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.10, 0.0, -5.5),
        Vec3::new(4.80, 3.0, 0.24),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.10, 0.0, -5.5),
        Vec3::new(4.80, 3.0, 0.24),
    );

    // Dinding Samping Kiri & Kanan
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-5.5, 0.0, 0.0),
        Vec3::new(0.24, 3.0, 11.24),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(5.5, 0.0, 1.65),
        Vec3::new(0.24, 3.0, 7.90),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(5.5, 0.0, -4.65),
        Vec3::new(0.24, 3.0, 1.90),
    );
    spawn_window_wall_segment(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(5.5, 0.0, -3.0),
        1.40,
        false,
    );

    // Sekat Ruang Tamu dengan Lorong Belakang (z = 0.6)
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.20, 0.0, 0.6),
        Vec3::new(4.60, 3.0, 0.22),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.20, 0.0, 0.6),
        Vec3::new(4.60, 3.0, 0.22),
    );

    // Sekat Gudang Kiri (x = -1.6)
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-1.6, 0.0, -0.15),
        Vec3::new(0.22, 3.0, 1.50),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-1.6, 0.0, -3.85),
        Vec3::new(0.22, 3.0, 3.30),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(-1.6, 2.66, -1.55),
        Vec3::new(0.24, 0.68, 1.34),
    );

    // Sekat Kamar Tidur Kanan (x = +1.6)
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(1.6, 0.0, -0.15),
        Vec3::new(0.22, 3.0, 1.50),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(1.6, 0.0, -3.85),
        Vec3::new(0.22, 3.0, 3.30),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(1.6, 2.66, -1.55),
        Vec3::new(0.24, 0.68, 1.34),
    );

    // Plafon Kayu & Atap Limasan
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 3.06, 0.0),
        Vec3::new(11.6, 0.16, 13.6),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 3.48, 0.0),
        Vec3::new(8.4, 0.68, 10.6),
    );

    // 4. PINTU BERPANEL + GAGANG KUNINGAN REALISTIS
    let main_door_mesh = meshes.add(build_paneled_door_leaf_mesh(1.32, 2.18, 0.055));
    let side_door_mesh = meshes.add(build_paneled_door_leaf_mesh(1.22, 2.18, 0.052));
    let handle_mesh = meshes.add(build_door_handle_mesh(0.055));

    spawn_hinged_door(
        &mut commands,
        &mats,
        main_door_mesh.clone(),
        handle_mesh.clone(),
        "Pintu Utama",
        Vec3::new(-0.66, floor_y, 5.5),
        0.0,
        -FRAC_PI_2 * 0.92,
        1.32,
    );
    spawn_hinged_door(
        &mut commands,
        &mats,
        main_door_mesh,
        handle_mesh.clone(),
        "Pintu Belakang",
        Vec3::new(-0.66, floor_y, -5.5),
        0.0,
        FRAC_PI_2 * 0.92,
        1.32,
    );
    spawn_hinged_door(
        &mut commands,
        &mats,
        side_door_mesh.clone(),
        handle_mesh.clone(),
        "Pintu Gudang",
        Vec3::new(-1.6, floor_y, -0.94),
        -FRAC_PI_2,
        -FRAC_PI_2 - FRAC_PI_2 * 0.88,
        1.22,
    );
    spawn_hinged_door(
        &mut commands,
        &mats,
        side_door_mesh,
        handle_mesh,
        "Pintu Kamar Tidur",
        Vec3::new(1.6, floor_y, -0.94),
        -FRAC_PI_2,
        -FRAC_PI_2 + FRAC_PI_2 * 0.88,
        1.22,
    );

    // 5. INTERIOR & PERABOTAN RUMAH DINAS
    spawn_table_with_legs(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.2, floor_y, 2.8),
        Vec3::new(1.5, 0.76, 0.85),
    );

    let radio_position = Vec3::new(-3.0, floor_y + 0.76, 2.7);
    commands
        .spawn((
            Transform::from_translation(radio_position),
            Visibility::Visible,
            ProceduralModelVisual(OptionalModelKind::Radio),
        ))
        .with_children(|fallback| {
            fallback.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.11, 0.16, 0.06))),
                MeshMaterial3d(mats.dark_iron.clone()),
                Transform::from_xyz(0.0, 0.08, 0.0),
            ));
            fallback.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.012, 0.16, 0.012))),
                MeshMaterial3d(mats.dark_iron.clone()),
                Transform::from_xyz(-0.03, 0.22, 0.0),
            ));
        });
    if let Some(scene) = game_assets.radio_scene.clone() {
        commands.spawn((
            SceneRoot(scene),
            Transform::from_translation(radio_position),
            Visibility::Hidden,
            ExternalModelVisual(OptionalModelKind::Radio),
        ));
    }

    spawn_table_with_legs(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.4, floor_y, 3.1),
        Vec3::new(1.6, 0.78, 0.80),
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.32, 0.025, 0.24))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        Transform::from_xyz(3.25, floor_y + 0.795, 3.05).with_rotation(Quat::from_rotation_y(0.24)),
        LogbookInteractable,
    ));

    spawn_solid_prop(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(-4.3, floor_y + 0.9, -3.2),
        Vec3::new(0.65, 1.8, 2.4),
    );
    spawn_solid_prop(
        &mut commands,
        &mut meshes,
        mats.genset_body.clone(),
        Vec3::new(-3.2, floor_y + 0.22, -4.2),
        Vec3::new(0.36, 0.44, 0.24),
    );

    spawn_solid_prop(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(3.9, floor_y + 0.24, -3.4),
        Vec3::new(1.35, 0.48, 2.05),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.fabric_bed.clone(),
        Vec3::new(3.9, floor_y + 0.54, -3.4),
        Vec3::new(1.26, 0.16, 1.96),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.fabric_bed.clone(),
        Vec3::new(3.9, floor_y + 0.66, -4.15),
        Vec3::new(0.65, 0.10, 0.34),
    );

    // 6. LAMPU INTERIOR REMANG & BERKEDIP
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(0.0, 2.86, 6.35),
        Color::srgb(1.0, 0.78, 0.48),
        160.0,
        5.5,
        0.0,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(0.0, 2.86, 3.0),
        Color::srgb(1.0, 0.82, 0.55),
        210.0,
        3.2,
        1.7,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(0.0, 2.86, -2.5),
        Color::srgb(0.95, 0.75, 0.46),
        130.0,
        7.8,
        3.9,
    );

    // 7. GENSET HALAMAN BELAKANG (z = -8.4)
    let genset_pos = Vec3::new(0.0, terrain_height_at(0.0, -8.4), -8.4);
    let mut genset_ent = commands.spawn((
        Transform::from_translation(genset_pos),
        Visibility::default(),
        WallCollider {
            half_extents: Vec3::new(0.45, 0.45, 0.34),
        },
        GeneratorInteractable,
    ));

    let genset_mesh = meshes.add(build_detailed_genset_mesh());
    genset_ent.with_children(|parent| {
        parent.spawn((
            Mesh3d(genset_mesh),
            MeshMaterial3d(mats.genset_body.clone()),
            Transform::IDENTITY,
            Visibility::Visible,
            ProceduralModelVisual(OptionalModelKind::Generator),
        ));
        if let Some(scene) = game_assets.generator_scene.clone() {
            parent.spawn((
                SceneRoot(scene),
                Transform::IDENTITY,
                Visibility::Hidden,
                ExternalModelVisual(OptionalModelKind::Generator),
            ));
        }
        parent.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.24, 0.22, 0.04))),
            MeshMaterial3d(mats.dark_iron.clone()),
            Transform::from_xyz(0.0, 0.42, 0.23),
        ));
        parent.spawn((
            Mesh3d(meshes.add(Sphere::new(0.024))),
            MeshMaterial3d(mats.indicator_off.clone()),
            Transform::from_xyz(0.06, 0.46, 0.255),
            GeneratorIndicatorLed,
        ));
        parent.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.86, 0.62),
                intensity: 0.0,
                range: 14.0,
                shadows_enabled: true,
                ..default()
            },
            Transform::from_xyz(0.0, 1.85, 0.4),
            GeneratorWorkLight,
        ));
    });

    // 8. HUTAN ORGANIK
    spawn_forest_foliage(&mut commands, &mut meshes, &mats, &game_assets);
}

fn spawn_spatial_loop(
    commands: &mut Commands,
    assets: &GameAssets,
    cue: &'static str,
    position: Vec3,
    volume: f32,
    reference_distance: f32,
) {
    if let Some(entity) = spawn_audio(
        commands,
        assets,
        cue,
        PlaybackSettings::LOOP
            .with_spatial(true)
            .with_volume(Volume::new(volume)),
        Some(Transform::from_translation(position)),
    ) {
        commands.entity(entity).insert(SpatialAudioEmitter {
            base_volume: volume,
            reference_distance,
        });
    }
}

fn spawn_spatial_one_shot(
    commands: &mut Commands,
    assets: &GameAssets,
    cue: &'static str,
    position: Vec3,
    volume: f32,
    reference_distance: f32,
) {
    if let Some(entity) = spawn_audio(
        commands,
        assets,
        cue,
        PlaybackSettings::DESPAWN
            .with_spatial(true)
            .with_volume(Volume::new(volume)),
        Some(Transform::from_translation(position)),
    ) {
        commands.entity(entity).insert(SpatialAudioEmitter {
            base_volume: volume,
            reference_distance,
        });
    }
}

fn update_spatial_audio_volumes(
    player_q: Query<&GlobalTransform, With<PlayerCamera>>,
    emitters: Query<(&SpatialAudioSink, &GlobalTransform, &SpatialAudioEmitter)>,
) {
    let Ok(listener) = player_q.get_single() else {
        return;
    };

    for (sink, source, emitter) in &emitters {
        let distance = listener.translation().distance(source.translation());
        sink.set_volume(
            emitter.base_volume * spatial_attenuation(distance, emitter.reference_distance),
        );
    }
}

fn sync_optional_model_visibility(
    asset_server: Res<AssetServer>,
    assets: Res<GameAssets>,
    mut fallbacks: Query<(&ProceduralModelVisual, &mut Visibility), Without<ExternalModelVisual>>,
    mut external_models: Query<
        (&ExternalModelVisual, &mut Visibility),
        Without<ProceduralModelVisual>,
    >,
) {
    for (model, mut visibility) in &mut fallbacks {
        let loaded = model_scene_loaded(&asset_server, &assets, model.0);
        *visibility = if loaded {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    for (model, mut visibility) in &mut external_models {
        let loaded = model_scene_loaded(&asset_server, &assets, model.0);
        *visibility = if loaded {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn model_scene_loaded(
    asset_server: &AssetServer,
    assets: &GameAssets,
    kind: OptionalModelKind,
) -> bool {
    let scene = match kind {
        OptionalModelKind::Radio => assets.radio_scene.as_ref(),
        OptionalModelKind::Generator => assets.generator_scene.as_ref(),
        OptionalModelKind::PineTree => assets.pine_tree_scene.as_ref(),
    };
    scene.is_some_and(|handle| {
        matches!(
            asset_server.get_load_state(handle.id()),
            Some(LoadState::Loaded)
        )
    })
}

fn play_forest_calls(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    phase: Res<GamePhase>,
    player_q: Query<&GlobalTransform, With<PlayerCamera>>,
    mut audio_state: ResMut<ForestAudioState>,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    audio_state.next_call_in -= time.delta_secs();
    if audio_state.next_call_in > 0.0 {
        return;
    }

    audio_state.next_call_in = audio_state.rng.gen_range(17.0..29.0);
    let Ok(listener) = player_q.get_single() else {
        return;
    };
    let angle = audio_state.rng.gen_range(0.0..TAU);
    let distance = audio_state.rng.gen_range(14.0..25.0);
    let x = listener.translation().x + angle.cos() * distance;
    let z = listener.translation().z + angle.sin() * distance;
    let position = Vec3::new(x, terrain_height_at(x, z) + 0.6, z);
    let (path, volume) = if audio_state.rng.gen_bool(0.58) {
        ("distant_night_bird", 0.12)
    } else {
        ("branch_snap", 0.16)
    };
    spawn_spatial_one_shot(&mut commands, &assets, path, position, volume, 13.0);
}

fn update_world_anomaly(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    phase: Res<GamePhase>,
    mission: Res<MissionState>,
    phone: Res<PhoneState>,
    mut anomaly: ResMut<WorldAnomalyState>,
    player_q: Query<&GlobalTransform, With<PlayerRoot>>,
    generator_q: Query<&GlobalTransform, With<GeneratorInteractable>>,
    mut silhouette_q: Query<(&mut Visibility, &GlobalTransform), With<AnomalySilhouette>>,
    beam_q: Query<(&SpotLight, &GlobalTransform), With<FlashlightBeam>>,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    let (Ok(player), Ok(generator), Ok((mut visibility, silhouette))) = (
        player_q.get_single(),
        generator_q.get_single(),
        silhouette_q.get_single_mut(),
    ) else {
        return;
    };
    let player_position = player.translation();
    let dt = time.delta_secs();

    if mission.generator_running && player_position.distance(generator.translation()) > 4.0 {
        anomaly.left_generator_area = true;
    }

    if !anomaly.triggered
        && should_trigger_anomaly(&mission, anomaly.left_generator_area, player_position)
    {
        anomaly.triggered = true;
        anomaly.elapsed = 0.0;
        anomaly.flashlight_hold = 0.0;
        *visibility = Visibility::Visible;
    }

    if anomaly.triggered && *visibility == Visibility::Visible {
        anomaly.elapsed += dt;
        let target = silhouette.translation() + Vec3::Y * 1.1;
        let illuminated = beam_q.iter().any(|(spot, beam_transform)| {
            spot.intensity > 0.0
                && beam_covers_target(
                    beam_transform.translation(),
                    beam_transform.forward().as_vec3(),
                    spot.range,
                    spot.outer_angle,
                    target,
                )
        });
        if illuminated {
            anomaly.flashlight_hold += dt;
        } else {
            anomaly.flashlight_hold = 0.0;
        }

        if should_hide_anomaly(anomaly.flashlight_hold, anomaly.elapsed) {
            *visibility = Visibility::Hidden;
        }
    }

    if anomaly.triggered
        && mission.generator_running
        && !anomaly.knock_played
        && phone.is_open
        && phone.active_tab != PhoneTab::Camera
        && is_inside_post(player_position)
    {
        anomaly.phone_focus_time += dt;
        if anomaly.phone_focus_time >= 2.4 {
            anomaly.knock_played = true;
            spawn_spatial_one_shot(
                &mut commands,
                &assets,
                "wall_knock",
                Vec3::new(5.7, 1.45, 1.2),
                0.20,
                5.0,
            );
        }
    } else if !anomaly.knock_played {
        anomaly.phone_focus_time = 0.0;
    }
}

fn is_inside_post(position: Vec3) -> bool {
    position.x.abs() < 4.8 && position.z > -5.0 && position.z < 5.0
}

fn should_trigger_anomaly(mission: &MissionState, left_generator_area: bool, pos: Vec3) -> bool {
    mission.generator_running
        && mission.reached_backyard
        && left_generator_area
        && is_inside_post(pos)
}

fn should_hide_anomaly(flashlight_hold: f32, elapsed: f32) -> bool {
    flashlight_hold >= 1.5 || elapsed >= 7.0
}

fn beam_covers_target(
    origin: Vec3,
    forward: Vec3,
    range: f32,
    outer_angle: f32,
    target: Vec3,
) -> bool {
    let to_target = target - origin;
    let distance = to_target.length();
    distance > 0.1
        && distance < range
        && to_target.normalize().dot(forward.normalize()) > outer_angle.cos()
}

fn spatial_attenuation(distance: f32, reference_distance: f32) -> f32 {
    let scale = reference_distance.max(0.1);
    1.0 / (1.0 + (distance / scale).powi(2))
}

fn spawn_detailed_wall(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
    base_pos: Vec3,
    size: Vec3,
) {
    let wainscot_h = 0.95;
    let upper_h = size.y - wainscot_h;

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, wainscot_h, size.z))),
        MeshMaterial3d(mats.wall_wainscot.clone()),
        Transform::from_xyz(base_pos.x, base_pos.y + wainscot_h * 0.5, base_pos.z),
        WallCollider {
            half_extents: size * 0.5,
        },
    ));

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x + 0.025, 0.06, size.z + 0.025))),
        MeshMaterial3d(mats.dark_timber.clone()),
        Transform::from_xyz(base_pos.x, base_pos.y + wainscot_h, base_pos.z),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, upper_h, size.z))),
        MeshMaterial3d(mats.wall_plaster.clone()),
        Transform::from_xyz(
            base_pos.x,
            base_pos.y + wainscot_h + upper_h * 0.5,
            base_pos.z,
        ),
    ));
}

fn spawn_window_wall_segment(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
    base_pos: Vec3,
    span: f32,
    along_x: bool,
) {
    let lower_size = if along_x {
        Vec3::new(span, 1.0, 0.24)
    } else {
        Vec3::new(0.24, 1.0, span)
    };
    let upper_size = if along_x {
        Vec3::new(span, 0.8, 0.24)
    } else {
        Vec3::new(0.24, 0.8, span)
    };
    let glass_size = if along_x {
        Vec3::new(span - 0.08, 1.16, 0.04)
    } else {
        Vec3::new(0.04, 1.16, span - 0.08)
    };

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(lower_size))),
        MeshMaterial3d(mats.wall_wainscot.clone()),
        Transform::from_xyz(base_pos.x, 0.5, base_pos.z),
        WallCollider {
            half_extents: lower_size * 0.5,
        },
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(upper_size))),
        MeshMaterial3d(mats.wall_plaster.clone()),
        Transform::from_xyz(base_pos.x, 2.6, base_pos.z),
    ));
    let sill_size = if along_x {
        Vec3::new(span + 0.04, 0.06, 0.28)
    } else {
        Vec3::new(0.28, 0.06, span + 0.04)
    };
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(sill_size))),
        MeshMaterial3d(mats.dark_timber.clone()),
        Transform::from_xyz(base_pos.x, 1.02, base_pos.z),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(glass_size))),
        MeshMaterial3d(mats.glass_window.clone()),
        Transform::from_xyz(base_pos.x, 1.6, base_pos.z),
    ));
}

fn spawn_hinged_door(
    commands: &mut Commands,
    mats: &GameMaterials,
    leaf_mesh: Handle<Mesh>,
    handle_mesh: Handle<Mesh>,
    label: &'static str,
    hinge_pos: Vec3,
    closed_yaw: f32,
    open_yaw: f32,
    width: f32,
) {
    commands
        .spawn((
            Mesh3d(leaf_mesh),
            MeshMaterial3d(mats.aged_wood.clone()),
            Transform::from_translation(hinge_pos).with_rotation(Quat::from_rotation_y(closed_yaw)),
            HingedDoor {
                label,
                closed_yaw,
                open_yaw,
                current_yaw: closed_yaw,
                is_open: false,
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(handle_mesh),
                MeshMaterial3d(mats.brass_metal.clone()),
                Transform::from_xyz(width - 0.11, 1.02, 0.0),
                DoorHandlePivot { press_angle: 0.0 },
            ));
        });
}

fn spawn_table_with_legs(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
    floor_center: Vec3,
    size: Vec3,
) {
    let top_thick = 0.06;
    spawn_solid_prop(
        commands,
        meshes,
        mats.aged_wood.clone(),
        Vec3::new(
            floor_center.x,
            floor_center.y + size.y - top_thick * 0.5,
            floor_center.z,
        ),
        Vec3::new(size.x, top_thick, size.z),
    );
    let leg_h = size.y - top_thick;
    let ox = size.x * 0.44;
    let oz = size.z * 0.42;
    for (sx, sz) in [(-ox, -oz), (ox, -oz), (ox, oz), (-ox, oz)] {
        spawn_prop(
            commands,
            meshes,
            mats.dark_timber.clone(),
            Vec3::new(
                floor_center.x + sx,
                floor_center.y + leg_h * 0.5,
                floor_center.z + sz,
            ),
            Vec3::new(0.065, leg_h, 0.065),
        );
    }
}

fn spawn_ceiling_bulb(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
    pos: Vec3,
    color: Color,
    intensity: f32,
    speed: f32,
    phase: f32,
) {
    spawn_prop(
        commands,
        meshes,
        mats.dark_iron.clone(),
        Vec3::new(pos.x, pos.y + 0.08, pos.z),
        Vec3::new(0.02, 0.16, 0.02),
    );
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(0.045))),
        MeshMaterial3d(mats.flashlight_lens_on.clone()),
        Transform::from_translation(pos),
    ));
    commands.spawn((
        PointLight {
            color,
            intensity,
            range: 9.5,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_translation(pos - Vec3::Y * 0.06),
        FlickeringLamp {
            base_intensity: intensity,
            speed,
            phase,
            variation: 0.045,
        },
    ));
}

fn spawn_prop(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(size))),
        MeshMaterial3d(mat),
        Transform::from_translation(pos),
    ));
}

fn spawn_solid_prop(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(size))),
        MeshMaterial3d(mat),
        Transform::from_translation(pos),
        WallCollider {
            half_extents: size * 0.5,
        },
    ));
}

fn spawn_forest_foliage(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
    game_assets: &GameAssets,
) {
    let mut rng = StdRng::seed_from_u64(202607);

    let trunk_variants = [
        meshes.add(build_organic_tree_trunk_mesh(11.5, 0.34, 0.25)),
        meshes.add(build_organic_tree_trunk_mesh(14.0, 0.42, -0.35)),
        meshes.add(build_organic_tree_trunk_mesh(9.5, 0.26, 0.18)),
    ];
    let canopy_variants = [
        meshes.add(build_organic_canopy_mesh(11)),
        meshes.add(build_organic_canopy_mesh(29)),
        meshes.add(build_organic_canopy_mesh(47)),
    ];
    let rock_mesh = meshes.add(build_organic_rock_mesh(1.7));
    let grass_mesh = meshes.add(build_grass_clump_mesh());

    let mut placed_trees: Vec<Vec2> = Vec::new();
    for _ in 0..220 {
        let x: f32 = rng.gen_range(-62.0..62.0);
        let z: f32 = rng.gen_range(-62.0..62.0);

        if x.abs() < 8.2 && z > -11.5 && z < 10.5 {
            continue;
        }
        if x.abs() < 2.3 && z > -13.0 && z < 15.0 {
            continue;
        }
        let p2 = Vec2::new(x, z);
        if placed_trees.iter().any(|other| other.distance(p2) < 3.4) {
            continue;
        }
        placed_trees.push(p2);

        let y = terrain_height_at(x, z) - 0.12;
        let v_idx = rng.gen_range(0..trunk_variants.len());
        let yaw = rng.gen_range(0.0..TAU);
        let tilt_x = rng.gen_range(-0.05..0.05);
        let tilt_z = rng.gen_range(-0.05..0.05);
        let scale_xz = rng.gen_range(0.82..1.35);
        let scale_y = rng.gen_range(0.85..1.30);

        let tf = Transform::from_xyz(x, y, z)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, tilt_x, tilt_z))
            .with_scale(Vec3::new(scale_xz, scale_y, scale_xz));

        commands
            .spawn((
                tf,
                WallCollider {
                    half_extents: Vec3::new(0.32 * scale_xz, 2.5, 0.32 * scale_xz),
                },
            ))
            .with_children(|parent| {
                parent
                    .spawn((
                        Transform::IDENTITY,
                        Visibility::Visible,
                        ProceduralModelVisual(OptionalModelKind::PineTree),
                    ))
                    .with_children(|fallback| {
                        fallback.spawn((
                            Mesh3d(trunk_variants[v_idx].clone()),
                            MeshMaterial3d(mats.tree_bark.clone()),
                        ));
                        fallback.spawn((
                            Mesh3d(canopy_variants[v_idx].clone()),
                            MeshMaterial3d(mats.pine_foliage.clone()),
                            Transform::from_xyz(0.0, 5.2, 0.0).with_scale(Vec3::splat(1.35)),
                        ));
                    });
                if let Some(scene) = game_assets.pine_tree_scene.clone() {
                    parent.spawn((
                        SceneRoot(scene),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        ExternalModelVisual(OptionalModelKind::PineTree),
                    ));
                }
            });
    }

    for _ in 0..55 {
        let x: f32 = rng.gen_range(-44.0..44.0);
        let z: f32 = rng.gen_range(-44.0..44.0);
        if x.abs() < 7.5 && z.abs() < 9.5 {
            continue;
        }
        if x.abs() < 2.1 {
            continue;
        }
        let y = terrain_height_at(x, z) + 0.12;
        let sx = rng.gen_range(0.45..1.35);
        let sy = rng.gen_range(0.32..0.85);
        let sz = rng.gen_range(0.45..1.25);
        commands.spawn((
            Mesh3d(rock_mesh.clone()),
            MeshMaterial3d(mats.rock_moss.clone()),
            Transform::from_xyz(x, y, z)
                .with_rotation(Quat::from_rotation_y(rng.gen_range(0.0..TAU)))
                .with_scale(Vec3::new(sx, sy, sz)),
        ));
    }

    for _ in 0..900 {
        let x: f32 = rng.gen_range(-38.0..38.0);
        let z: f32 = rng.gen_range(-38.0..38.0);
        if x.abs() < 6.4 && z > -7.2 && z < 7.6 {
            continue;
        }
        if x.abs() < 1.35 && z > -10.0 && z < 14.0 {
            continue;
        }
        let y = terrain_height_at(x, z) - 0.03;
        let s = rng.gen_range(0.75..1.75);
        commands.spawn((
            Mesh3d(grass_mesh.clone()),
            MeshMaterial3d(mats.grass_foliage.clone()),
            Transform::from_xyz(x, y, z)
                .with_rotation(Quat::from_rotation_y(rng.gen_range(0.0..TAU)))
                .with_scale(Vec3::new(s, s * rng.gen_range(0.8..1.35), s)),
        ));
    }
}

fn animate_night_particles(
    time: Res<Time>,
    mut particles: Query<(&mut Transform, &NightParticle)>,
) {
    let t = time.elapsed_secs();
    for (mut transform, particle) in &mut particles {
        let x_phase = t * particle.speed + particle.phase;
        transform.translation = particle.origin
            + Vec3::new(
                x_phase.sin() * particle.radius.x,
                (t * particle.speed * 1.7 + particle.phase).sin() * 0.14,
                (t * particle.speed * 0.72 + particle.phase * 1.3).cos() * particle.radius.y,
            );
    }
}

fn animate_hinged_doors(
    time: Res<Time>,
    mut door_q: Query<(&mut HingedDoor, &mut Transform, &Children)>,
    mut handle_q: Query<(&mut DoorHandlePivot, &mut Transform), Without<HingedDoor>>,
) {
    let dt = time.delta_secs();
    for (mut door, mut tf, children) in &mut door_q {
        let target = if door.is_open {
            door.open_yaw
        } else {
            door.closed_yaw
        };
        let diff = target - door.current_yaw;
        door.current_yaw += diff * (dt * 7.5).min(1.0);
        tf.rotation = Quat::from_rotation_y(door.current_yaw);

        let handle_target = if diff.abs() > 0.08 { -0.42 } else { 0.0 };
        for &child in children.iter() {
            if let Ok((mut hp, mut h_tf)) = handle_q.get_mut(child) {
                hp.press_angle += (handle_target - hp.press_angle) * (dt * 14.0).min(1.0);
                h_tf.rotation = Quat::from_rotation_z(hp.press_angle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MissionState;
    use bevy::asset::AssetPlugin;
    use std::time::Duration;

    #[test]
    fn optional_model_visibility_uses_fallback_until_scene_loads() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .insert_resource(GameAssets::empty())
            .add_systems(Update, sync_optional_model_visibility);

        let fallback = app
            .world_mut()
            .spawn((
                ProceduralModelVisual(OptionalModelKind::Radio),
                Visibility::Hidden,
            ))
            .id();
        let external = app
            .world_mut()
            .spawn((
                ExternalModelVisual(OptionalModelKind::Radio),
                Visibility::Visible,
            ))
            .id();

        app.update();

        assert_eq!(
            app.world().get::<Visibility>(fallback),
            Some(&Visibility::Visible)
        );
        assert_eq!(
            app.world().get::<Visibility>(external),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn generator_audio_attenuates_with_distance() {
        let close = spatial_attenuation(2.0, 5.0);
        let inside_post = spatial_attenuation(10.0, 5.0);
        assert!(close > inside_post);
        assert!((0.0..1.0).contains(&inside_post));
    }

    #[test]
    fn anomaly_waits_for_generator_check_and_return_to_post() {
        let mut mission = MissionState::default();
        let inside = Vec3::new(0.0, 0.0, 1.0);
        mission.generator_running = true;
        assert!(!should_trigger_anomaly(&mission, true, inside));

        mission.reached_backyard = true;
        assert!(!should_trigger_anomaly(&mission, false, inside));
        assert!(should_trigger_anomaly(&mission, true, inside));
        assert!(!should_trigger_anomaly(
            &mission,
            true,
            Vec3::new(0.0, 0.0, 8.0)
        ));
    }

    #[test]
    fn flashlight_must_be_pointed_at_anomaly_to_reveal_it() {
        assert!(beam_covers_target(
            Vec3::ZERO,
            -Vec3::Z,
            34.0,
            0.56,
            Vec3::new(0.0, 0.0, -8.0)
        ));
        assert!(!beam_covers_target(
            Vec3::ZERO,
            -Vec3::Z,
            34.0,
            0.56,
            Vec3::new(6.0, 0.0, -8.0)
        ));
        assert!(should_hide_anomaly(1.5, 2.0));
        assert!(!should_hide_anomaly(1.49, 2.0));
    }

    #[test]
    fn night_particles_drift_inside_their_local_radius() {
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs(1));

        let mut app = App::new();
        app.insert_resource(time)
            .add_systems(Update, animate_night_particles);

        let origin = Vec3::new(1.0, 2.0, 7.0);
        let particle = app
            .world_mut()
            .spawn((
                Transform::from_translation(origin),
                NightParticle {
                    origin,
                    phase: 0.4,
                    speed: 0.5,
                    radius: Vec2::new(0.3, 0.2),
                },
            ))
            .id();

        app.update();

        let offset = app.world().get::<Transform>(particle).unwrap().translation - origin;
        assert!(offset.x.abs() <= 0.3);
        assert!(offset.y.abs() <= 0.14);
        assert!(offset.z.abs() <= 0.2);
        assert!(offset.length_squared() > 0.0);
    }
}
