use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::meshes::{build_ch2_terrain_mesh, build_organic_boulder_mesh, build_organic_cave_tunnel_mesh, build_pitched_roof_mesh, build_world_uv_box_mesh, ch2_terrain_height_at, terrain_height_at};
use crate::player::{ContextualTarget, PlayerControls, PlayerRoot};
use crate::textures::GameMaterials;
use crate::world_ch1::{
    Day2DarmaArchiveInteractable, Day2SupplyPickup, ForbiddenGateInteractable, PropCullable,
    WallCollider,
};
use crate::{
    spawn_loading_screen_ui, ActiveWorld, Ch2MissionState, DayNightCycle, GamePhase,
    InvItemKind, InventoryState, MissionState, PendingGameStart, PendingStartTarget,
    WorldCh2Entity,
};

pub struct WorldCh2Plugin;

impl Plugin for WorldCh2Plugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldCh2MeshCache>().add_systems(
            Update,
            (
                despawn_world_ch2_on_switch,
                spawn_world_ch2.run_if(is_ch2_active),
                update_ch2_atmosphere.run_if(is_ch2_active),
                update_ch2_guardian.run_if(is_ch2_active),
                update_ch2_contextual_and_interactions
                    .after(crate::player::update_contextual_target),
            ),
        );
    }
}

fn is_ch2_active(world: Option<Res<ActiveWorld>>) -> bool {
    world.is_some_and(|w| *w == ActiveWorld::Chapter2)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ch2ClueKind {
    LoggerCamp,
    RangerBadge,
    LastLogBook,
}

#[derive(Component)]
pub struct Ch2ClueInteractable {
    pub kind: Ch2ClueKind,
    pub collected: bool,
}

#[derive(Component)]
pub struct Ch2ExitGateInteractable;

#[derive(Component)]
pub struct Ch2BlockedPathInteractable;

#[derive(Component)]
pub struct Ch2TrailMarkerInteractable {
    pub placed: bool,
}

#[derive(Component)]
pub struct Ch2RepeaterInteractable;

#[derive(Component)]
pub struct Ch2ToWorld3GateInteractable;

#[derive(Component)]
struct Ch2Guardian {
    base_pos: Vec3,
    phase: f32,
}

#[derive(Resource, Default)]
struct WorldCh2MeshCache {
    handles: Vec<Handle<Mesh>>,
}

struct Ch2Meshes<'a> {
    meshes: &'a mut Assets<Mesh>,
    cache: &'a mut WorldCh2MeshCache,
}

impl Ch2Meshes<'_> {
    #[inline]
    fn add(&mut self, mesh: impl Into<Mesh>) -> Handle<Mesh> {
        let handle = self.meshes.add(mesh);
        self.cache.handles.push(handle.clone());
        handle
    }
}

fn despawn_world_ch2_on_switch(
    mut commands: Commands,
    active_world: Option<Res<ActiveWorld>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut mesh_cache: ResMut<WorldCh2MeshCache>,
    ch2_q: Query<Entity, With<WorldCh2Entity>>,
) {
    if active_world
        .as_deref()
        .copied()
        .unwrap_or(ActiveWorld::Chapter1)
        == ActiveWorld::Chapter2
    {
        return;
    }
    for entity in &ch2_q {
        commands.entity(entity).despawn();
    }
    if let Some(ref mut mesh_assets) = meshes {
        for handle in mesh_cache.handles.drain(..) {
            mesh_assets.remove(&handle);
        }
    } else {
        mesh_cache.handles.clear();
    }
}

fn spawn_ch2_box(
    commands: &mut Commands,
    meshes: &mut Ch2Meshes<'_>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
    solid: bool,
    cull_dist: Option<f32>,
) {
    let mut ec = commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(size, 1.4))),
        MeshMaterial3d(mat),
        Transform::from_translation(pos),
        Visibility::Inherited,
        WorldCh2Entity,
    ));
    if let Some(dist) = cull_dist {
        ec.insert((NotShadowCaster, PropCullable::outdoor_detail(pos.x, pos.z, dist)));
    }
    if solid {
        ec.insert(WallCollider {
            half_extents: size * 0.5,
        });
    }
}

fn spawn_world_ch2(
    mut commands: Commands,
    mut raw_meshes: ResMut<Assets<Mesh>>,
    mut mesh_cache: ResMut<WorldCh2MeshCache>,
    mats: Res<GameMaterials>,
    phase: Res<GamePhase>,
    mut ch2_mission: ResMut<Ch2MissionState>,
    existing_ch2: Query<(), With<WorldCh2Entity>>,
) {
    if *phase != GamePhase::Playing || !existing_ch2.is_empty() {
        return;
    }
    let mut meshes = Ch2Meshes {
        meshes: &mut raw_meshes,
        cache: &mut mesh_cache,
    };

    if !ch2_mission.entered {
        ch2_mission.entered = true;
        ch2_mission.status_hint =
            "Hutan Larangan: Susuri jalur tebing menuju kamp pembalak liar.".to_string();
    }

    // 1. Cahaya kanopi Hutan Larangan dengan cascade shadow mobile-friendly
    #[cfg(target_os = "android")]
    let num_cascades = 2;
    #[cfg(not(target_os = "android"))]
    let num_cascades = 3;
    let cascade_shadow_config: CascadeShadowConfig = CascadeShadowConfigBuilder {
        num_cascades,
        minimum_distance: 0.1,
        first_cascade_far_bound: 10.0,
        maximum_distance: 75.0,
        overlap_proportion: 0.25,
    }
    .into();
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.86),
            illuminance: 18_000.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.03,
            shadow_normal_bias: 1.4,
            ..default()
        },
        cascade_shadow_config,
        Transform::from_xyz(-18.0, 32.0, -14.0).looking_at(Vec3::ZERO, Vec3::Y),
        WorldCh2Entity,
    ));

    let h_mesh = meshes.add(Rectangle::new(136.0, 34.0));
    for (pos, rot) in [
        (Vec3::new(0.0, 15.0, -66.0), Quat::IDENTITY),
        (Vec3::new(0.0, 15.0, 66.0), Quat::from_rotation_y(std::f32::consts::PI)),
        (Vec3::new(-66.0, 15.0, 0.0), Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        (Vec3::new(66.0, 15.0, 0.0), Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
    ] {
        commands.spawn((
            Mesh3d(h_mesh.clone()),
            MeshMaterial3d(mats.horizon_ch2.clone()),
            NotShadowCaster,
            Transform::from_translation(pos).with_rotation(rot),
            WorldCh2Entity,
        ));
    }

    // 2. Terrain lembah bertebing & mulut gua
    let terrain_mesh = meshes.add(build_ch2_terrain_mesh(95.0, 140));
    commands.spawn((
        Mesh3d(terrain_mesh),
        MeshMaterial3d(mats.forest_soil.clone()),
        Transform::IDENTITY,
        WorldCh2Entity,
    ));

    let rock_mat = mats.ch2_rock.clone();
    let camp_tarp_mat = mats.ch2_camp_tarp.clone();
    let clue_glow_mat = mats.ch2_clue_glow.clone();

    // 3. Tebing batu organik pembatas lembah kiri & kanan (4 variasi mesh boulder di-share agar hemat performa)
    let cliff_variants = [
        meshes.add(build_organic_boulder_mesh(Vec3::new(3.2, 5.2, 3.8), 211, 8, 12)),
        meshes.add(build_organic_boulder_mesh(Vec3::new(3.6, 6.0, 4.1), 317, 8, 12)),
        meshes.add(build_organic_boulder_mesh(Vec3::new(2.9, 4.8, 3.5), 423, 8, 12)),
        meshes.add(build_organic_boulder_mesh(Vec3::new(3.5, 5.6, 4.4), 529, 8, 12)),
    ];
    let mut rng = StdRng::seed_from_u64(2026_02_02);
    for side in [-1.0_f32, 1.0_f32] {
        for step in 0..15 {
            let z = -38.0 + step as f32 * 5.6;
            let x = side * rng.gen_range(20.5..23.5);
            let sx = rng.gen_range(0.95..1.35);
            let sy = rng.gen_range(0.95..1.45);
            let sz = rng.gen_range(0.95..1.25);
            let y = ch2_terrain_height_at(x, z) + 2.2 * sy - 1.1;
            let yaw = rng.gen_range(0.0..std::f32::consts::TAU);
            let mesh_h = cliff_variants[(step as usize + if side > 0.0 { 2 } else { 0 }) % cliff_variants.len()].clone();
            commands.spawn((
                Mesh3d(mesh_h),
                MeshMaterial3d(rock_mat.clone()),
                Transform::from_xyz(x, y, z)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(sx, sy, sz)),
                WallCollider {
                    half_extents: Vec3::new(2.6 * sx, 4.5 * sy, 3.2 * sz),
                },
                WorldCh2Entity,
            ));
        }
    }

    // 4. Gerbang Keluar kembali ke Pos Sektor IV (z = -40.0)
    let exit_z = -40.0_f32;
    let exit_y = ch2_terrain_height_at(0.0, exit_z);
    for side in [-1.85_f32, 1.85_f32] {
        spawn_ch2_box(
            &mut commands,
            &mut meshes,
            mats.dark_timber.clone(),
            Vec3::new(side, ch2_terrain_height_at(side, exit_z) + 1.25, exit_z),
            Vec3::new(0.28, 2.5, 0.28),
            true,
            Some(54.0),
        );
    }
    spawn_ch2_box(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(0.0, exit_y + 2.15, exit_z),
        Vec3::new(4.1, 0.32, 0.16),
        false,
        Some(54.0),
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.3, 0.42, 0.12))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, exit_y + 1.55, exit_z + 0.12),
        Ch2ExitGateInteractable,
        WorldCh2Entity,
    ));
    // Penutup batas belakang gerbang keluar berupa deretan bukit batu organik (bukan tembok kotak!)
    let back_cliff_mesh = meshes.add(build_organic_boulder_mesh(Vec3::new(4.2, 4.4, 2.6), 277, 8, 12));
    for i in -3_i32..=3 {
        let bx = i as f32 * 6.5;
        let bz = exit_z - 3.8 - (i.abs() as f32 * 0.35);
        let by = ch2_terrain_height_at(bx, bz);
        commands.spawn((
            Mesh3d(back_cliff_mesh.clone()),
            MeshMaterial3d(rock_mat.clone()),
            Transform::from_xyz(bx, by + 1.8, bz)
                .with_rotation(Quat::from_rotation_y(i as f32 * 0.55)),
            WallCollider {
                half_extents: Vec3::new(3.6, 4.0, 2.2),
            },
            WorldCh2Entity,
        ));
    }

    // 5. Kamp Pembalak Terbengkalai (x = -7.5, z = -4.0) -> Opsi A
    let camp_x = -7.5_f32;
    let camp_z = -4.0_f32;
    let camp_y = ch2_terrain_height_at(camp_x, camp_z);
    // Tenda terpal pembalak berbentuk atap miring + 4 tiang kayu (bukan kubus biru kotak!)
    let tent_cx = camp_x - 1.4;
    let tent_cz = camp_z - 0.8;
    let tent_roof = meshes.add(build_pitched_roof_mesh(3.1, 1.35, 2.7));
    commands.spawn((
        Mesh3d(tent_roof),
        MeshMaterial3d(camp_tarp_mat),
        Transform::from_xyz(tent_cx, camp_y + 0.72, tent_cz),
        WallCollider {
            half_extents: Vec3::new(1.4, 0.9, 1.2),
        },
        WorldCh2Entity,
    ));
    for ox in [-1.35_f32, 1.35_f32] {
        for oz in [-1.15_f32, 1.15_f32] {
            spawn_ch2_box(
                &mut commands,
                &mut meshes,
                mats.dark_timber.clone(),
                Vec3::new(tent_cx + ox, camp_y + 0.42, tent_cz + oz),
                Vec3::new(0.10, 1.25, 0.10),
                false,
                Some(48.0),
            );
        }
    }
    spawn_ch2_box(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(camp_x + 1.8, camp_y + 0.35, camp_z + 0.6),
        Vec3::new(1.6, 0.65, 2.2),
        true,
        Some(48.0),
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.45, 0.12, 0.35))),
        MeshMaterial3d(clue_glow_mat.clone()),
        NotShadowCaster,
        Transform::from_xyz(camp_x, camp_y + 0.55, camp_z + 0.4),
        Ch2ClueInteractable {
            kind: Ch2ClueKind::LoggerCamp,
            collected: ch2_mission.camp_clue_found,
        },
        WorldCh2Entity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.95, 0.55, 0.24),
            intensity: 2_600.0,
            range: 10.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(camp_x, camp_y + 1.6, camp_z),
        WorldCh2Entity,
    ));

    // 6. Petunjuk Lencana & Senter Rusak Petugas Hilang di jalur tebing (x = 5.5, z = 20.0) -> Opsi C
    let badge_x = 5.5_f32;
    let badge_z = 20.0_f32;
    let badge_y = ch2_terrain_height_at(badge_x, badge_z);
    let badge_rock_mesh = meshes.add(build_organic_boulder_mesh(Vec3::new(0.75, 0.55, 0.70), 701, 7, 10));
    commands.spawn((
        Mesh3d(badge_rock_mesh),
        MeshMaterial3d(rock_mat.clone()),
        Transform::from_xyz(badge_x, badge_y + 0.25, badge_z),
        WallCollider {
            half_extents: Vec3::new(0.60, 0.45, 0.55),
        },
        WorldCh2Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.28, 0.10, 0.28))),
        MeshMaterial3d(clue_glow_mat.clone()),
        NotShadowCaster,
        Transform::from_xyz(badge_x, badge_y + 0.76, badge_z),
        Ch2ClueInteractable {
            kind: Ch2ClueKind::RangerBadge,
            collected: ch2_mission.badge_clue_found,
        },
        WorldCh2Entity,
    ));

    // 7. Gua Hutan Larangan Organik (kubah batu kapur alami + stalaktit, BUKAN kotak!)
    let cave_base_y = ch2_terrain_height_at(0.0, 44.0);
    let cave_tunnel_mesh = meshes.add(build_organic_cave_tunnel_mesh(
        34.5,
        5.5,
        5.2,
        41.0,
        2026,
        24,
        16,
        true,
    ));
    commands.spawn((
        Mesh3d(cave_tunnel_mesh),
        MeshMaterial3d(mats.cave_limestone.clone()),
        Transform::from_xyz(0.0, cave_base_y - 0.55, 0.0),
        WorldCh2Entity,
    ));
    // Collider tak terlihat sepanjang dinding & ujung lorong gua agar pemain tidak tembus batu
    for side in [-1.0_f32, 1.0_f32] {
        commands.spawn((
            Transform::from_xyz(side * 5.9, cave_base_y + 2.5, 58.0),
            WallCollider {
                half_extents: Vec3::new(1.4, 3.8, 17.5),
            },
            WorldCh2Entity,
        ));
    }
    commands.spawn((
        Transform::from_xyz(0.0, cave_base_y + 2.5, 75.0),
        WallCollider {
            half_extents: Vec3::new(7.5, 3.8, 1.2),
        },
        WorldCh2Entity,
    ));
    // Gugusan bukit batu organik membingkai mulut gua kiri, kanan, dan atas (menutup jalur samping)
    let mouth_rock_specs: [(f32, f32, f32, Vec3, u32); 8] = [
        (-8.6, 2.2, 41.2, Vec3::new(4.6, 5.4, 3.8), 801),
        (8.6, 2.2, 41.2, Vec3::new(4.6, 5.4, 3.8), 802),
        (-14.5, 3.2, 42.5, Vec3::new(6.2, 7.2, 4.6), 803),
        (14.5, 3.2, 42.5, Vec3::new(6.2, 7.2, 4.6), 804),
        (-4.8, 5.6, 41.5, Vec3::new(3.8, 2.8, 3.4), 805),
        (4.8, 5.6, 41.5, Vec3::new(3.8, 2.8, 3.4), 806),
        (0.0, 6.4, 42.2, Vec3::new(5.4, 2.5, 3.6), 807),
        (0.0, 5.2, 49.0, Vec3::new(6.8, 3.0, 5.5), 808),
    ];
    for (mx, my_off, mz, rad, seed) in mouth_rock_specs {
        let bmesh = meshes.add(build_organic_boulder_mesh(rad, seed, 8, 12));
        let ground_y = ch2_terrain_height_at(mx, mz);
        let mut ec = commands.spawn((
            Mesh3d(bmesh),
            MeshMaterial3d(mats.cave_limestone.clone()),
            Transform::from_xyz(mx, ground_y + my_off, mz),
            WorldCh2Entity,
        ));
        if my_off < 4.0 {
            ec.insert(WallCollider {
                half_extents: Vec3::new(rad.x * 0.82, rad.y * 0.85, rad.z * 0.78),
            });
        }
    }

    // Buku Log Terakhir Petugas Hilang di atas batu altar alami di ujung gua (0.0, 69.0)
    let log_y = ch2_terrain_height_at(0.0, 69.0);
    let altar_rock_mesh = meshes.add(build_organic_boulder_mesh(Vec3::new(0.85, 0.58, 0.72), 909, 7, 10));
    commands.spawn((
        Mesh3d(altar_rock_mesh),
        MeshMaterial3d(rock_mat),
        Transform::from_xyz(0.0, log_y + 0.30, 69.0),
        WallCollider {
            half_extents: Vec3::new(0.65, 0.45, 0.55),
        },
        WorldCh2Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.36, 0.08, 0.26))),
        MeshMaterial3d(clue_glow_mat),
        NotShadowCaster,
        Transform::from_xyz(0.0, log_y + 0.90, 69.0),
        Ch2ClueInteractable {
            kind: Ch2ClueKind::LastLogBook,
            collected: ch2_mission.log_book_found,
        },
        WorldCh2Entity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.45, 0.72, 0.58),
            intensity: 1_100.0,
            range: 8.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, log_y + 1.9, 68.5),
        WorldCh2Entity,
    ));

    // 8. Penjaga Hutan Larangan (sosok bayangan di mulut/dalam gua)
    let g_pos = Vec3::new(2.2, ch2_terrain_height_at(2.2, 54.0) + 1.15, 54.0);
    commands.spawn((
        Mesh3d(meshes.add(Capsule3d::new(0.28, 1.55))),
        MeshMaterial3d(mats.ch2_guardian.clone()),
        NotShadowCaster,
        Transform::from_translation(g_pos),
        Ch2Guardian {
            base_pos: g_pos,
            phase: 0.0,
        },
        WorldCh2Entity,
    ));

    // 9. Rintangan pohon tumbang / ranting (butuh Parang dari Supply Jalan Aspal, 3 tebasan)
    let blk_y = ch2_terrain_height_at(0.0, 12.0);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(4.2, 1.35, 1.15))),
        MeshMaterial3d(mats.tree_bark.clone()),
        Transform::from_xyz(0.0, blk_y + 0.68, 12.0),
        Visibility::Visible,
        Ch2BlockedPathInteractable,
        WorldCh2Entity,
    ));

    // 10. 3 Titik Pemasangan Pita Reflektor Penanda Jalur
    for (mx, mz) in [(-6.5_f32, -10.0_f32), (5.5, 18.0), (-4.0, 44.0)] {
        let my = ch2_terrain_height_at(mx, mz);
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.24, 1.55, 0.24))),
            MeshMaterial3d(mats.boundary_red.clone()),
            Transform::from_xyz(mx, my + 0.78, mz),
            Ch2TrailMarkerInteractable { placed: false },
            WorldCh2Entity,
        ));
    }

    // 11. Kotak Repeater HT Darurat di Mulut Gua (butuh Baterai Repeater dari Base)
    let rep_y = ch2_terrain_height_at(4.2, 54.0);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.65, 0.95, 0.45))),
        MeshMaterial3d(mats.genset_body.clone()),
        Transform::from_xyz(4.2, rep_y + 0.48, 54.0),
        Ch2RepeaterInteractable,
        WorldCh2Entity,
    ));

    // 12. Lorong Gua Menuju World 3: Desa Kosong Dukuh Sela
    let w3_y = ch2_terrain_height_at(0.0, 74.5);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.5, 2.1, 0.4))),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, w3_y + 1.05, 74.5),
        Ch2ToWorld3GateInteractable,
        WorldCh2Entity,
    ));
}

fn update_ch2_atmosphere(
    phase: Res<GamePhase>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut fog_q: Query<&mut DistanceFog>,
    mut prev_in_cave: Local<Option<bool>>,
) {
    if *phase != GamePhase::Playing {
        *prev_in_cave = None;
        return;
    }
    let in_cave = player_q
        .single()
        .is_ok_and(|tf| tf.translation.z >= 41.0);
    if *prev_in_cave == Some(in_cave) {
        return;
    }
    *prev_in_cave = Some(in_cave);
    for mut fog in &mut fog_q {
        if in_cave {
            fog.color = Color::srgb(0.015, 0.018, 0.022);
            fog.falloff = FogFalloff::ExponentialSquared { density: 0.055 };
        } else {
            fog.color = Color::srgb(0.08, 0.11, 0.13);
            fog.falloff = FogFalloff::ExponentialSquared { density: 0.022 };
        }
    }
}

fn update_ch2_guardian(
    time: Res<Time>,
    phase: Res<GamePhase>,
    ch2_mission: Res<Ch2MissionState>,
    mut mission: ResMut<MissionState>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut guardian_q: Query<(&mut Transform, &mut Ch2Guardian), Without<PlayerRoot>>,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let Ok(p_tf) = player_q.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (mut g_tf, mut guardian) in &mut guardian_q {
        guardian.phase += dt * 1.4;
        if ch2_mission.log_book_found {
            // Mengejar pelan ke arah pemain setelah buku log diambil
            let to_player = p_tf.translation - g_tf.translation;
            let flat = Vec3::new(to_player.x, 0.0, to_player.z);
            let dist = flat.length();
            if dist > 2.0 && dist < 38.0 {
                let step = flat.normalize_or_zero() * 2.15 * dt;
                g_tf.translation.x += step.x;
                g_tf.translation.z += step.z;
                g_tf.translation.y =
                    ch2_terrain_height_at(g_tf.translation.x, g_tf.translation.z) + 1.15;
            }
            if dist < 2.2 {
                mission.health = (mission.health - 9.0 * dt).max(0.0);
                const GUARDIAN_WARN: &str =
                    "Penjaga Hutan Larangan mendekat! Lari keluar menuju Gerbang!";
                if mission.status_hint != GUARDIAN_WARN {
                    mission.status_hint.clear();
                    mission.status_hint.push_str(GUARDIAN_WARN);
                }
            }
        } else {
            g_tf.translation = guardian.base_pos
                + Vec3::new(guardian.phase.sin() * 1.1, 0.0, guardian.phase.cos() * 0.8);
            g_tf.translation.y =
                ch2_terrain_height_at(g_tf.translation.x, g_tf.translation.z) + 1.15;
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Ch2InteractionQueries<'w, 's> {
    player_q: Query<'w, 's, (&'static mut Transform, &'static PlayerRoot)>,
    gate_q: Query<'w, 's, &'static Transform, (With<ForbiddenGateInteractable>, Without<PlayerRoot>)>,
    supply_q: Query<
        'w,
        's,
        (&'static Transform, &'static mut Visibility),
        (With<Day2SupplyPickup>, Without<PlayerRoot>),
    >,
    darma_q: Query<
        'w,
        's,
        &'static Transform,
        (With<Day2DarmaArchiveInteractable>, Without<PlayerRoot>),
    >,
    clue_q: Query<
        'w,
        's,
        (&'static Transform, &'static mut Ch2ClueInteractable),
        Without<PlayerRoot>,
    >,
    exit_q: Query<'w, 's, &'static Transform, (With<Ch2ExitGateInteractable>, Without<PlayerRoot>)>,
    blocked_q: Query<
        'w,
        's,
        (&'static Transform, &'static mut Visibility),
        (
            With<Ch2BlockedPathInteractable>,
            Without<PlayerRoot>,
            Without<Day2SupplyPickup>,
        ),
    >,
    marker_q: Query<
        'w,
        's,
        (&'static Transform, &'static mut Ch2TrailMarkerInteractable),
        Without<PlayerRoot>,
    >,
    repeater_q: Query<
        'w,
        's,
        &'static Transform,
        (With<Ch2RepeaterInteractable>, Without<PlayerRoot>),
    >,
    w3_gate_q: Query<
        'w,
        's,
        &'static Transform,
        (With<Ch2ToWorld3GateInteractable>, Without<PlayerRoot>),
    >,
}

fn update_ch2_contextual_and_interactions(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut active_world: ResMut<ActiveWorld>,
    mut pending_start: ResMut<PendingGameStart>,
    controls: Res<PlayerControls>,
    cycle: Option<Res<DayNightCycle>>,
    mut inv: ResMut<InventoryState>,
    mut mission: ResMut<MissionState>,
    mut ch2_mission: ResMut<Ch2MissionState>,
    mut contextual: ResMut<ContextualTarget>,
    mut doc_overlay: ResMut<crate::DocumentOverlayState>,
    mut ext: ResMut<crate::ExtendedStoryState>,
    mut q: Ch2InteractionQueries,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    let Ok((mut p_tf, player)) = q.player_q.single_mut() else {
        return;
    };
    let forward = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0) * -Vec3::Z;
    let eye = p_tf.translation + Vec3::Y * 1.48;

    if *active_world == ActiveWorld::Chapter1 {
        let cur_day = cycle.as_ref().map_or(1, |c| c.day_number);

        // Day 2 Opsi 1: Kotak Logistik Pos
        if cur_day >= 2 && !mission.day2_supply_collected {
            if let Ok((sup_tf, mut vis)) = q.supply_q.single_mut() {
                let to_sup = sup_tf.translation - eye;
                if to_sup.length() <= 2.8 && to_sup.normalize_or_zero().dot(forward) >= 0.82 {
                    contextual.label = Some("Ambil Logistik Pos");
                    if controls.interact_just_pressed {
                        mission.day2_supply_collected = true;
                        inv.add_item(InvItemKind::Ration, 2);
                        inv.add_item(InvItemKind::Medkit, 1);
                        *vis = Visibility::Hidden;
                        mission.status_hint =
                            "Logistik Pos diambil (+2 Ransum, +1 P3K masuk ke tas)."
                                .to_string();
                        return;
                    }
                }
            }
        }

        // Day 2 Opsi 1: Catatan Arsip Pak Darma
        if cur_day >= 2 && !mission.day2_darma_note_read {
            if let Ok(d_tf) = q.darma_q.single() {
                let to_d = d_tf.translation - eye;
                if to_d.length() <= 2.6 && to_d.normalize_or_zero().dot(forward) >= 0.82 {
                    contextual.label = Some("Baca Arsip Pak Darma");
                    if controls.interact_just_pressed {
                        mission.day2_darma_note_read = true;
                        mission.status_hint =
                            "Catatan Arsip: Pengurus pos sebelumnya, Pak Darma, menghilang di sekitar Hutan Larangan."
                                .to_string();
                        return;
                    }
                }
            }
        }

        // Gerbang Batas Hutan Larangan — terkunci ketat sampai Hari ke-3 & misi Hari ke-3 selesai
        if let Ok(gate_tf) = q.gate_q.single() {
            let to_gate = gate_tf.translation - eye;
            let dist = to_gate.length();
            if dist <= 3.4 && to_gate.normalize_or_zero().dot(forward) >= 0.82 {
                contextual.label = Some("Masuk Hutan Larangan");
                if controls.interact_just_pressed {
                    if cur_day < 3 {
                        mission.status_hint =
                            "Gerbang Hutan Larangan terkunci. Selesaikan tugas hingga Hari ke-3 terlebih dahulu."
                                .to_string();
                    } else if !mission.day3_quests_complete() {
                        mission.status_hint =
                            "Selesaikan dulu misi Hari ke-3 (Isi Solar Genset & Perbaiki 2 Jalur Listrik) sebelum masuk ke Hutan Larangan."
                                .to_string();
                    } else {
                        mission.day3_sos_received = true;
                        *active_world = ActiveWorld::Chapter2;
                        p_tf.translation = Vec3::new(
                            0.0,
                            ch2_terrain_height_at(0.0, -36.0) + 0.06,
                            -36.0,
                        );
                        pending_start.target = Some(PendingStartTarget::Chapter2Transition);
                        pending_start.elapsed = 0.0;
                        *phase = GamePhase::Loading;
                        spawn_loading_screen_ui(&mut commands);
                    }
                }
            }
        }
        return;
    }

    if *active_world != ActiveWorld::Chapter2 {
        return;
    }

    // ActiveWorld::Chapter2
    if ch2_mission.camp_clue_found && !ch2_mission.log_book_found {
        let log_pos = Vec2::new(0.0, 69.0);
        let p_xz = Vec2::new(p_tf.translation.x, p_tf.translation.z);
        ch2_mission.signal_distance_m = p_xz.distance(log_pos);
    }

    // Check clue interactions
    for (c_tf, mut clue) in &mut q.clue_q {
        if clue.collected {
            continue;
        }
        let to_c = c_tf.translation - eye;
        let dist = to_c.length();
        if dist <= 2.9 && to_c.normalize_or_zero().dot(forward) >= 0.82 {
            contextual.label = Some(match clue.kind {
                Ch2ClueKind::LoggerCamp => "Periksa Kamp Pembalak",
                Ch2ClueKind::RangerBadge => "Ambil Lencana & Senter",
                Ch2ClueKind::LastLogBook => "Ambil Buku Log Terakhir",
            });
            if controls.interact_just_pressed {
                clue.collected = true;
                match clue.kind {
                    Ch2ClueKind::LoggerCamp => {
                        ch2_mission.camp_clue_found = true;
                        ch2_mission.status_hint = "Catatan pembalak: mereka kabur melihat petugas pos masuk ke arah gua! HP menangkap sinyal SOS lemah.".to_string();
                        doc_overlay.open_document(
                            "CATATAN PEMBALAK LIAR",
                            "Kamp Liar • Hutan Larangan",
                            "\"Kami tinggalkan gergaji dan kayu di Patok 3. Malam tadi petugas pos tua itu jalan lurus masuk ke arah gua sambil membawa senter yang berkedip. Tidak ada suara langkahnya. Jangan ada yang kembali ke sektor ini!\"",
                            false,
                        );
                    }
                    Ch2ClueKind::RangerBadge => {
                        ch2_mission.badge_clue_found = true;
                        ch2_mission.status_hint = "Lencana Pak Darma (petugas lama) ditemukan! Sinyal terkuat berasal dari dalam Gua Hutan Larangan.".to_string();
                        doc_overlay.open_document(
                            "LENCANA & SENTER PAK DARMA",
                            "Jalur Tebing • Sinyal SOS Menguat",
                            "Lencana dinas Polisi Hutan bernomor register DARMA-04 tergeletak di samping senter yang kacanya retak.

Di balik lencana tergores pesan singkat: \"GUA = BATAS. JANGAN MENYAHUT.\"",
                            false,
                        );
                    }
                    Ch2ClueKind::LastLogBook => {
                        ch2_mission.log_book_found = true;
                        ch2_mission.status_hint = "Buku Log Terakhir ditemukan! Cepat keluar dari Gua menuju Gerbang Pos!".to_string();
                        doc_overlay.open_document(
                            "BUKU LOG TERAKHIR PAK DARMA",
                            "Ujung Gua Hutan Larangan",
                            "\"Hari ke-14. Patok 3 yang ditebang para pembalak bukan sekadar batas administratif—itu penanda batas lama Wono Peteng.

Jika ada petugas baru yang menemukan buku ini: bawa kembali ke Pos Sektor IV, jangan lihat ke belakang di lorong gua, dan bersiaplah menuju Menara Pemancar. Kabut batas mulai melebar...\"",
                            false,
                        );
                    }
                }
            }
            return;
        }
    }

    // 1. Bersihkan Pohon Tumbang (butuh Parang dari Supply Jalan Aspal, 3 tebasan)
    if let Ok((b_tf, mut b_vis)) = q.blocked_q.single_mut() {
        if ext.ch2_path_clears >= 3 {
            *b_vis = Visibility::Hidden;
        } else {
            let to_b = b_tf.translation - eye;
            if to_b.length() <= 3.3 && to_b.normalize_or_zero().dot(forward) >= 0.78 {
                contextual.label = Some("Babat Pohon Tumbang dengan Parang");
                if controls.interact_just_pressed {
                    if !ext.has_machete {
                        ch2_mission.status_hint =
                            "Jalur tertutup pohon tumbang! Pulang ke Pos Sektor IV & ambil Peti Supply di Jalan Aspal untuk Parang."
                                .to_string();
                    } else {
                        ext.ch2_path_clears = (ext.ch2_path_clears + 1).min(3);
                        ch2_mission.status_hint = if ext.ch2_path_clears < 3 {
                            format!("Membabat ranting & pohon tumbang ({}/3)...", ext.ch2_path_clears)
                        } else {
                            *b_vis = Visibility::Hidden;
                            "Jalur menuju mulut gua berhasil dibuka!".to_string()
                        };
                    }
                    return;
                }
            }
        }
    }

    // 2. Pasang 3 Pita Reflektor Penanda Jalur di persimpangan hutan
    for (m_tf, mut marker) in &mut q.marker_q {
        if marker.placed {
            continue;
        }
        let to_m = m_tf.translation - eye;
        if to_m.length() <= 3.0 && to_m.normalize_or_zero().dot(forward) >= 0.78 {
            contextual.label = Some("Pasang Pita Reflektor Penanda Jalur");
            if controls.interact_just_pressed {
                marker.placed = true;
                ext.ch2_trail_markers_placed = (ext.ch2_trail_markers_placed + 1).min(3);
                ch2_mission.status_hint = format!(
                    "Pita reflektor terpasang ({}/3) agar tidak tersesat saat kabut tebal.",
                    ext.ch2_trail_markers_placed
                );
                return;
            }
        }
    }

    // 3. Nyalakan Repeater HT Darurat di mulut gua (butuh Baterai Repeater dari Base)
    if !ext.ch2_repeater_powered {
        if let Ok(r_tf) = q.repeater_q.single() {
            let to_r = r_tf.translation - eye;
            if to_r.length() <= 3.1 && to_r.normalize_or_zero().dot(forward) >= 0.78 {
                contextual.label = Some("Pasang Baterai Repeater HT Mulut Gua");
                if controls.interact_just_pressed {
                    if !ext.has_repeater_battery {
                        ch2_mission.status_hint =
                            "Repeater HT mati! Pulang ke Pos Sektor IV & bongkar Supply Jalan Aspal untuk Baterai Repeater."
                                .to_string();
                    } else {
                        ext.ch2_repeater_powered = true;
                        ch2_mission.status_hint =
                            "Repeater HT menyala! Sinyal Pak Darma mengarah menembus gua ke Desa Kosong Dukuh Sela (World 3)."
                                .to_string();
                    }
                    return;
                }
            }
        }
    }

    // 4. Lorong Gua Menuju World 3: Desa Kosong Dukuh Sela
    if let Ok(w3_tf) = q.w3_gate_q.single() {
        let to_w3 = w3_tf.translation - eye;
        if to_w3.length() <= 3.4 && to_w3.normalize_or_zero().dot(forward) >= 0.78 {
            contextual.label = Some("Masuk Lorong Gua -> World 3 (Dukuh Sela)");
            if controls.interact_just_pressed {
                if !ext.ch2_repeater_powered || !ch2_mission.log_book_found {
                    ch2_mission.status_hint =
                        "Nyalakan Repeater HT Mulut Gua dan ambil Buku Log Terakhir dulu sebelum menembus ke World 3."
                            .to_string();
                } else {
                    *active_world = ActiveWorld::World3DukuhSela;
                    let y = crate::world_extended::extended_world_walkable_height(
                        0.0,
                        -30.0,
                        ActiveWorld::World3DukuhSela,
                    ) + 0.08;
                    p_tf.translation = Vec3::new(0.0, y, -30.0);
                    pending_start.target = Some(PendingStartTarget::World3Transition);
                    pending_start.elapsed = 0.0;
                    *phase = GamePhase::Loading;
                    spawn_loading_screen_ui(&mut commands);
                }
                return;
            }
        }
    }

    // Check exit gate back to Chapter 1
    if let Ok(exit_tf) = q.exit_q.single() {
        let to_e = exit_tf.translation - eye;
        let dist = to_e.length();
        if dist <= 3.4 && to_e.normalize_or_zero().dot(forward) >= 0.82 {
            contextual.label = Some("Kembali ke Pos Sektor IV");
            if controls.interact_just_pressed {
                if ch2_mission.log_book_found {
                    ch2_mission.escaped_forest = true;
                    mission.status_hint =
                        "Berhasil keluar dari Hutan Larangan membawa Buku Log Pak Darma!"
                            .to_string();
                } else {
                    mission.status_hint =
                        "Kembali ke Pos Sektor IV. Anda dapat masuk ke Hutan Larangan lagi kapan saja."
                            .to_string();
                }
                ext.road_supply_available = true;
                *active_world = ActiveWorld::Chapter1;
                p_tf.translation = Vec3::new(0.0, terrain_height_at(0.0, -74.0) + 0.06, -74.0);
                pending_start.target = Some(PendingStartTarget::Chapter1Return);
                pending_start.elapsed = 0.0;
                *phase = GamePhase::Loading;
                spawn_loading_screen_ui(&mut commands);
            }
        }
    }
}