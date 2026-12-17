use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::meshes::{
    build_custom_terrain_mesh, build_organic_boulder_mesh, build_world_uv_box_mesh,
};
use crate::textures::GameMaterials;
use crate::world_extended::{
    grounded_tree_y, spawn_ext_box, spawn_grounded_tree_variant, ExtendedInteractable,
    ExtendedInteractableKind, SharedTreeMeshes, TreeVariant, WorldExtendedMeshCache,
};
use crate::WorldExtendedEntity;

/// Ketinggian permukaan tanah alami World 4 (termasuk ngarai sungai di bawah jembatan gantung).
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let slope = ((z + 32.0) * 0.032).clamp(0.0, 2.2);
    let ridge = (x * 0.07).sin() * 0.35;
    // Ngarai sungai melintang di z = -7.5..=9.5
    let gorge_t = (1.0 - ((z - 1.0).abs() / 9.0).clamp(0.0, 1.0)).powi(2);
    slope + ridge - gorge_t * 3.8
}

/// Ketinggian permukaan yang dapat dipijak di World 4 (termasuk Jembatan Gantung & Menara 3 Tingkat).
pub fn walkable_height(x: f32, z: f32) -> f32 {
    // Jembatan gantung kayu di z = -8.5..=10.5, x = -1.75..=1.75
    if x.abs() <= 1.75 && (-8.5..=10.5).contains(&z) {
        let arch = (((z + 8.5) / 19.0) * std::f32::consts::PI).sin() * 0.35;
        return 1.25 + arch;
    }
    // Menara Pantau Api 3 tingkat di sekitar (0.0, 32.0)
    if x.abs() <= 4.2 && (24.0..=38.0).contains(&z) {
        if x >= 1.8 && (24.0..=32.0).contains(&z) {
            let t = ((z - 24.0) / 8.0).clamp(0.0, 1.0);
            return 1.8 + t * 3.0;
        }
        if x <= -1.8 && (26.0..=34.0).contains(&z) {
            let t = ((34.0 - z) / 8.0).clamp(0.0, 1.0);
            return 4.8 + t * 3.4;
        }
        if x.abs() <= 3.2 && (30.5..=35.5).contains(&z) {
            return 8.2;
        }
        if x.abs() <= 3.2 && (26.0..=30.5).contains(&z) {
            return 4.8;
        }
    }
    terrain_height(x, z).max(0.0)
}

/// Membangun seluruh lingkungan & objek interaktif World 4: Menara Pantau Api & Lembah Kabut.
pub fn spawn_world_ch4(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut WorldExtendedMeshCache,
    mats: &GameMaterials,
) {
    // 1. Heightmap pegunungan + ngarai sungai
    let ground_mesh = mesh_cache.add(
        meshes,
        build_custom_terrain_mesh(64.0, 8.0, 76, terrain_height),
    );
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(mats.forest_soil.clone()),
        NotShadowCaster,
        Transform::IDENTITY,
        WorldExtendedEntity,
    ));

    // 2. Sungai pegunungan di dasar ngarai bawah jembatan (tekstur air Nano Banana!)
    let gorge_river = mesh_cache.add(
        meshes,
        build_world_uv_box_mesh(Vec3::new(112.0, 0.12, 11.5), 3.6),
    );
    commands.spawn((
        Mesh3d(gorge_river),
        MeshMaterial3d(mats.river_water.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, -1.75, 1.0),
        WorldExtendedEntity,
    ));

    // Batu karang organik di tepi sungai ngarai agar tampak alami
    let river_rock_a = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(1.6, 1.1, 1.4), 401, 7, 10),
    );
    let river_rock_b = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(2.2, 1.4, 1.7), 409, 7, 10),
    );
    for (idx, (rx, rz)) in [
        (-9.5_f32, -4.2_f32),
        (-5.5, 5.2),
        (6.0, -3.8),
        (11.0, 4.8),
        (-15.0, 3.6),
        (16.5, -4.5),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = terrain_height(rx, rz);
        let mesh_h = if idx % 2 == 0 {
            river_rock_a.clone()
        } else {
            river_rock_b.clone()
        };
        commands.spawn((
            Mesh3d(mesh_h),
            MeshMaterial3d(mats.cave_limestone.clone()),
            Transform::from_xyz(rx, ry + 0.35, rz)
                .with_rotation(Quat::from_rotation_y(idx as f32 * 0.9)),
            WorldExtendedEntity,
        ));
    }

    // 3. Jembatan Gantung Kayu di z = -8.5..=10.5 dengan tekstur papan kayu lapuk
    for step in 0..16 {
        let z = -8.2 + step as f32 * 1.22;
        let y = walkable_height(0.0, z);
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.village_wood_aged.clone(),
            Vec3::new(0.0, y - 0.08, z),
            Vec3::new(3.2, 0.16, 1.05),
            false,
        );
    }
    // Tiang & tali pengaman jembatan menancap kuat ke tebing
    for pz in [-8.5_f32, 10.5_f32] {
        for px in [-1.65_f32, 1.65_f32] {
            let py = terrain_height(px, pz);
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.dark_timber.clone(),
                Vec3::new(px, py + 1.4, pz),
                Vec3::new(0.28, 4.2, 0.28),
                true,
            );
        }
    }
    // 3 Papan jembatan rusak yang harus ditambal
    for (idx, z) in [-4.5_f32, 1.0_f32, 6.2_f32].into_iter().enumerate() {
        let y = walkable_height(0.0, z) + 0.12;
        let plank = mesh_cache.add(meshes, Cuboid::new(2.2, 0.14, 0.65));
        commands.spawn((
            Mesh3d(plank),
            MeshMaterial3d(mats.boundary_red.clone()),
            Transform::from_xyz(0.0, y, z),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W4BridgePlank(idx as u8),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // 4. Menara Pantau Api 3 Tingkat di sekitar (0.0, 32.0)
    let tower_base_y = terrain_height(0.0, 31.0);
    for px in [-3.4_f32, 3.4_f32] {
        for pz in [26.0_f32, 36.0_f32] {
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.dark_iron.clone(),
                Vec3::new(px, tower_base_y + 4.4, pz),
                Vec3::new(0.36, 9.6, 0.36),
                true,
            );
        }
    }
    // Dek tingkat 1 (y = 4.8) & dek puncak kabin pemancar (y = 8.2)
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_wood_aged.clone(),
        Vec3::new(0.0, 4.72, 28.5),
        Vec3::new(7.4, 0.22, 5.2),
        false,
    );
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_wood_aged.clone(),
        Vec3::new(0.0, 8.12, 33.0),
        Vec3::new(7.4, 0.22, 5.4),
        false,
    );
    // Ramp naik ke dek 1 (kanan) dan dek 2 (kiri)
    for step in 0..8 {
        let z1 = 24.5 + step as f32 * 0.95;
        let y1 = walkable_height(2.6, z1);
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.dark_timber.clone(),
            Vec3::new(2.6, y1 - 0.08, z1),
            Vec3::new(1.5, 0.16, 1.05),
            false,
        );
        let z2 = 33.5 - step as f32 * 0.95;
        let y2 = walkable_height(-2.6, z2);
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.dark_timber.clone(),
            Vec3::new(-2.6, y2 - 0.08, z2),
            Vec3::new(1.5, 0.16, 1.05),
            false,
        );
    }

    // 3 Kotak Sambungan Kabel Menara
    for (idx, pos) in [
        Vec3::new(2.8, 2.8, 26.0),
        Vec3::new(2.5, 5.5, 29.0),
        Vec3::new(-2.5, 6.4, 30.0),
    ]
    .into_iter()
    .enumerate()
    {
        let cbox = mesh_cache.add(meshes, Cuboid::new(0.45, 0.45, 0.35));
        commands.spawn((
            Mesh3d(cbox),
            MeshMaterial3d(mats.genset_body.clone()),
            Transform::from_translation(pos),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W4TowerCable(idx as u8),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // Piringan Antena Relay di dek puncak
    let dish_mesh = mesh_cache.add(meshes, Cylinder::new(0.85, 0.18));
    commands.spawn((
        Mesh3d(dish_mesh),
        MeshMaterial3d(mats.brass_metal.clone()),
        Transform::from_xyz(0.0, 9.25, 34.4).with_rotation(Quat::from_rotation_x(0.65)),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4AntennaDish,
            done: false,
        },
        WorldExtendedEntity,
    ));
    // Kaset Pita Darma #2 di meja kabin atas
    let tape_mesh = mesh_cache.add(meshes, Cuboid::new(0.38, 0.10, 0.24));
    commands.spawn((
        Mesh3d(tape_mesh),
        MeshMaterial3d(mats.ch2_clue_glow.clone()),
        Transform::from_xyz(1.8, 8.65, 33.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4DarmaTape2,
            done: false,
        },
        WorldExtendedEntity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.95, 0.35, 0.22),
            intensity: 3_600.0,
            range: 18.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 10.6, 33.5),
        WorldExtendedEntity,
    ));

    // 5. Jalur Menurun menuju World 5 (Petilasan Gua) di utara (0.0, 44.0)
    let w5_y = walkable_height(0.0, 44.0);
    let w5_sign = mesh_cache.add(meshes, Cuboid::new(1.6, 0.55, 0.20));
    commands.spawn((
        Mesh3d(w5_sign),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, w5_y + 1.4, 44.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4TrailToWorld5,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // 6. Pohon pegunungan 4 variasi (dominan Pinus Gunung & Pohon Mati) tertanam 0.85m (anti melayang!)
    let tree_palette = SharedTreeMeshes::new(meshes, mesh_cache);
    let variants = [
        TreeVariant::PinusGunung,
        TreeVariant::PinusGunung,
        TreeVariant::JatiRimba,
        TreeVariant::PohonMati,
        TreeVariant::BeringinTua,
    ];
    let mut t_idx = 0usize;
    for side in [-1.0_f32, 1.0_f32] {
        for i in 0..13 {
            let tz = -30.0 + i as f32 * 6.0;
            // Hindari badan sungai ngarai langsung
            if (-5.0..=7.0).contains(&tz) {
                continue;
            }
            let tx = side * (12.5 + ((i * 7) % 4) as f32 * 2.6);
            let ty = grounded_tree_y(tx, tz, terrain_height);
            let h = 5.6 + ((i * 5) % 4) as f32 * 0.9;
            let variant = variants[t_idx % variants.len()];
            spawn_grounded_tree_variant(
                commands,
                &tree_palette,
                mats,
                variant,
                tx,
                ty,
                tz,
                h,
                t_idx as f32 * 0.95,
            );
            t_idx += 1;
        }
    }
}
