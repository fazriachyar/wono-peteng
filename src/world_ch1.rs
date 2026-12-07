use crate::meshes::{
    build_detailed_genset_mesh, build_door_handle_mesh, build_grass_clump_mesh,
    build_organic_canopy_mesh, build_organic_rock_mesh, build_organic_tree_trunk_mesh,
    build_paneled_door_leaf_mesh, build_terrain_mesh, terrain_height_at,
};
use crate::textures::GameMaterials;
use bevy::prelude::*;
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::Path;

pub struct WorldCh1Plugin;

impl Plugin for WorldCh1Plugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_world_ch1)
            .add_systems(Update, animate_hinged_doors);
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
pub struct FlickeringLamp {
    pub base_intensity: f32,
    pub speed: f32,
    pub phase: f32,
}

fn spawn_world_ch1(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<GameMaterials>,
    asset_server: Res<AssetServer>,
) {
    // 0. AUDIO AMBIENT HUTAN MALAM (jika file audio tersedia di assets/audio/)
    if Path::new("assets/audio/forest_night.wav").exists() {
        commands.spawn((
            AudioPlayer::new(asset_server.load("audio/forest_night.wav")),
            PlaybackSettings::LOOP,
        ));
    }

    // 1. CAHAYA BULAN REMANG & MEDAN HUTAN BERBUKIT
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.45, 0.56, 0.76),
            illuminance: 55.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(18.0, 28.0, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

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
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-1.55, 0.0, 5.5), Vec3::new(1.70, 3.0, 0.24));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-4.65, 0.0, 5.5), Vec3::new(1.70, 3.0, 0.24));
    spawn_window_wall_segment(&mut commands, &mut meshes, &mats, Vec3::new(-3.10, 0.0, 5.5), 1.40, true);

    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(1.55, 0.0, 5.5), Vec3::new(1.70, 3.0, 0.24));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(4.65, 0.0, 5.5), Vec3::new(1.70, 3.0, 0.24));
    spawn_window_wall_segment(&mut commands, &mut meshes, &mats, Vec3::new(3.10, 0.0, 5.5), 1.40, true);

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
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-3.10, 0.0, -5.5), Vec3::new(4.80, 3.0, 0.24));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(3.10, 0.0, -5.5), Vec3::new(4.80, 3.0, 0.24));

    // Dinding Samping Kiri & Kanan
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-5.5, 0.0, 0.0), Vec3::new(0.24, 3.0, 11.24));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(5.5, 0.0, 1.65), Vec3::new(0.24, 3.0, 7.90));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(5.5, 0.0, -4.65), Vec3::new(0.24, 3.0, 1.90));
    spawn_window_wall_segment(&mut commands, &mut meshes, &mats, Vec3::new(5.5, 0.0, -3.0), 1.40, false);

    // Sekat Ruang Tamu dengan Lorong Belakang (z = 0.6)
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-3.20, 0.0, 0.6), Vec3::new(4.60, 3.0, 0.22));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(3.20, 0.0, 0.6), Vec3::new(4.60, 3.0, 0.22));

    // Sekat Gudang Kiri (x = -1.6)
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-1.6, 0.0, -0.15), Vec3::new(0.22, 3.0, 1.50));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(-1.6, 0.0, -3.85), Vec3::new(0.22, 3.0, 3.30));
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(-1.6, 2.66, -1.55),
        Vec3::new(0.24, 0.68, 1.34),
    );

    // Sekat Kamar Tidur Kanan (x = +1.6)
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(1.6, 0.0, -0.15), Vec3::new(0.22, 3.0, 1.50));
    spawn_detailed_wall(&mut commands, &mut meshes, &mats, Vec3::new(1.6, 0.0, -3.85), Vec3::new(0.22, 3.0, 3.30));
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

    if Path::new("assets/models/radio_ht.glb").exists() {
        commands.spawn((
            SceneRoot(asset_server.load("models/radio_ht.glb#Scene0")),
            Transform::from_xyz(-3.0, floor_y + 0.76, 2.7),
        ));
    } else {
        spawn_prop(
            &mut commands,
            &mut meshes,
            mats.dark_iron.clone(),
            Vec3::new(-3.0, floor_y + 0.84, 2.7),
            Vec3::new(0.11, 0.16, 0.06),
        );
        spawn_prop(
            &mut commands,
            &mut meshes,
            mats.dark_iron.clone(),
            Vec3::new(-3.03, floor_y + 0.98, 2.7),
            Vec3::new(0.012, 0.16, 0.012),
        );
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

    if Path::new("assets/models/genset.glb").exists() {
        genset_ent.with_children(|parent| {
            parent.spawn((
                SceneRoot(asset_server.load("models/genset.glb#Scene0")),
                Transform::IDENTITY,
            ));
        });
    } else {
        let genset_mesh = meshes.add(build_detailed_genset_mesh());
        genset_ent.insert((
            Mesh3d(genset_mesh),
            MeshMaterial3d(mats.genset_body.clone()),
        ));
    }

    genset_ent.with_children(|parent| {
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
    spawn_forest_foliage(&mut commands, &mut meshes, &mats, &asset_server);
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
    asset_server: &AssetServer,
) {
    let mut rng = StdRng::seed_from_u64(202607);
    let custom_tree_exists = Path::new("assets/models/pine_tree.glb").exists();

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

        if custom_tree_exists {
            commands.spawn((
                SceneRoot(asset_server.load("models/pine_tree.glb#Scene0")),
                tf,
                WallCollider {
                    half_extents: Vec3::new(0.32 * scale_xz, 2.5, 0.32 * scale_xz),
                },
            ));
        } else {
            commands
                .spawn((
                    Mesh3d(trunk_variants[v_idx].clone()),
                    MeshMaterial3d(mats.tree_bark.clone()),
                    tf,
                    WallCollider {
                        half_extents: Vec3::new(0.32 * scale_xz, 2.5, 0.32 * scale_xz),
                    },
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Mesh3d(canopy_variants[v_idx].clone()),
                        MeshMaterial3d(mats.pine_foliage.clone()),
                        Transform::from_xyz(0.0, 5.2, 0.0).with_scale(Vec3::splat(1.35)),
                    ));
                });
        }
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
