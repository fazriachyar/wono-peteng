use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::meshes::{
    build_custom_terrain_mesh, build_organic_boulder_mesh, build_pitched_roof_mesh,
    build_world_uv_box_mesh,
};
use crate::textures::GameMaterials;
use crate::world_extended::{
    grounded_tree_y, spawn_ext_box, spawn_grounded_tree_variant, ExtendedInteractable,
    ExtendedInteractableKind, SharedTreeMeshes, TreeVariant, VillageDoor, WorldExtendedMeshCache,
};
use crate::WorldExtendedEntity;

/// Ketinggian permukaan tanah alami World 3 (Desa Kosong Dukuh Sela).
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let blend = ((x.abs() - 4.2).max(0.0) / 14.0).clamp(0.0, 1.0);
    ((x * 0.045).sin() * 0.65 + (z * 0.035).cos() * 0.55) * blend
}

/// Ketinggian permukaan yang dapat dipijak pemain di World 3 (termasuk lantai Balai Desa & teras rumah).
pub fn walkable_height(x: f32, z: f32) -> f32 {
    if x.abs() < 4.6 && (z - 22.0).abs() < 4.2 {
        return 0.45;
    }
    terrain_height(x, z)
}

/// Membangun seluruh lingkungan & objek interaktif World 3: Desa Kosong "Dukuh Sela".
pub fn spawn_world_ch3(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut WorldExtendedMeshCache,
    mats: &GameMaterials,
) {
    // 1. Heightmap terrain 124x124m sesuai fungsi terrain_height
    let ground_mesh = mesh_cache.add(
        meshes,
        build_custom_terrain_mesh(62.0, 6.0, 72, terrain_height),
    );
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(mats.forest_soil.clone()),
        NotShadowCaster,
        Transform::IDENTITY,
        WorldExtendedEntity,
    ));

    // 2. Jalan setapak tanah menuju Balai Desa (mengikuti heightmap)
    for step in 0..15 {
        let pz = -31.0 + step as f32 * 4.0;
        let py = terrain_height(0.0, pz);
        let tile = mesh_cache.add(
            meshes,
            build_world_uv_box_mesh(Vec3::new(3.8, 0.08, 4.15), 2.2),
        );
        commands.spawn((
            Mesh3d(tile),
            MeshMaterial3d(mats.dirt_trail.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, py + 0.02, pz),
            WorldExtendedEntity,
        ));
    }

    // Shared meshes untuk rumah desa agar hemat memori & draw call
    let house_roof_mesh = mesh_cache.add(meshes, build_pitched_roof_mesh(6.4, 1.75, 5.4));
    let plinth_mesh = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(0.36, 0.34, 0.36), 303, 6, 8),
    );
    let door_mesh = mesh_cache.add(meshes, Cuboid::new(1.08, 2.02, 0.09));

    // 3. Empat Rumah Panggung Kayu Jawa Detail + Pintu Buka-Tutup Interaktif
    let house_specs: [(f32, f32, f32, u8); 4] = [
        (-10.5, -18.0, 1.0, 0), // kiri -> pintu menghadap +X (ke jalan setapak)
        (10.5, -12.0, -1.0, 1), // kanan -> pintu menghadap -X
        (-11.0, 2.0, 1.0, 2),
        (11.0, 8.0, -1.0, 3),
    ];

    for (hx, hz, face_dir, idx) in house_specs {
        // Ambil elevasi dasar rumah pada pijakan terendah di tapak rumah agar tiang tidak melayang
        let base_y = terrain_height(hx, hz)
            .min(terrain_height(hx - 2.6, hz - 2.1))
            .min(terrain_height(hx + 2.6, hz + 2.1));
        let floor_y = base_y + 0.58;

        // 4 tiang umpak batu + kayu panggung menancap kuat -0.9m ke tanah
        for ox in [-2.35_f32, 2.35_f32] {
            for oz in [-1.85_f32, 1.85_f32] {
                let py = terrain_height(hx + ox, hz + oz);
                commands.spawn((
                    Mesh3d(plinth_mesh.clone()),
                    MeshMaterial3d(mats.cave_limestone.clone()),
                    Transform::from_xyz(hx + ox, py + 0.08, hz + oz),
                    WorldExtendedEntity,
                ));
                let post_h = (floor_y - (py - 0.85)).max(1.2);
                spawn_ext_box(
                    commands,
                    meshes,
                    mesh_cache,
                    mats.dark_timber.clone(),
                    Vec3::new(hx + ox, py - 0.85 + post_h * 0.5, hz + oz),
                    Vec3::new(0.24, post_h, 0.24),
                    false,
                );
            }
        }

        // Lantai panggung papan kayu + teras depan di sisi pintu
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.village_wood_aged.clone(),
            Vec3::new(hx + face_dir * 0.35, floor_y, hz),
            Vec3::new(5.9, 0.16, 4.6),
            false,
        );
        // Anak tangga kayu menuju teras
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.dark_timber.clone(),
            Vec3::new(hx + face_dir * 3.45, floor_y - 0.26, hz),
            Vec3::new(0.45, 0.14, 1.5),
            false,
        );

        // Dinding belakang (berlawanan dengan sisi pintu)
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.village_house_wall.clone(),
            Vec3::new(hx - face_dir * 2.55, floor_y + 1.38, hz),
            Vec3::new(0.22, 2.65, 4.4),
            true,
        );
        // Dinding samping utara & selatan (bertekstur papan kayu jati Nano Banana)
        for sz in [-2.12_f32, 2.12_f32] {
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.village_house_wall.clone(),
                Vec3::new(hx, floor_y + 1.38, hz + sz),
                Vec3::new(5.1, 2.65, 0.22),
                true,
            );
            // Jendela kayu & kaca gelap di dinding samping
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.dark_timber.clone(),
                Vec3::new(hx, floor_y + 1.52, hz + sz + sz.signum() * 0.12),
                Vec3::new(1.15, 0.92, 0.08),
                false,
            );
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.glass_window.clone(),
                Vec3::new(hx, floor_y + 1.52, hz + sz + sz.signum() * 0.14),
                Vec3::new(0.95, 0.72, 0.05),
                false,
            );
        }

        // Dinding depan terbelah 2 + lintel atas sehingga ada BUKAAN PINTU ASLI selebar 1.12m!
        let front_x = hx + face_dir * 2.55;
        for sz in [-1.42_f32, 1.42_f32] {
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.village_house_wall.clone(),
                Vec3::new(front_x, floor_y + 1.38, hz + sz),
                Vec3::new(0.22, 2.65, 1.62),
                true,
            );
        }
        // Lintel kusen atas pintu
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.village_house_wall.clone(),
            Vec3::new(front_x, floor_y + 2.40, hz),
            Vec3::new(0.24, 0.62, 1.24),
            false,
        );
        // Kusen kiri-kanan pintu berwarna kayu tua gelap
        for sz in [-0.58_f32, 0.58_f32] {
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.dark_timber.clone(),
                Vec3::new(front_x + face_dir * 0.04, floor_y + 1.08, hz + sz),
                Vec3::new(0.16, 2.12, 0.10),
                false,
            );
        }

        // PINTU KAYU JATI BUKA-TUTUP INTERAKTIF (berengsel + suara decit kayu!)
        // Pintu sejajar sumbu Z (base_yaw = FRAC_PI_2 agar lebar lokal X sejajar sumbu Z)
        let door_width = 1.08_f32;
        let base_yaw = std::f32::consts::FRAC_PI_2;
        let hinge_pos = Vec3::new(front_x + face_dir * 0.04, floor_y + 1.09, hz + door_width * 0.5);
        let closed_rot = Quat::from_rotation_y(base_yaw);
        let init_pos = hinge_pos + closed_rot * Vec3::new(door_width * 0.5, 0.0, 0.0);
        // Buka ke arah dalam rumah agar tidak menghalangi teras
        let open_sign = if face_dir > 0.0 { 1.0 } else { -1.0 };
        let closed_half = Vec3::new(0.14, 1.02, door_width * 0.52);

        commands.spawn((
            Mesh3d(door_mesh.clone()),
            MeshMaterial3d(mats.village_door_wood.clone()),
            Transform::from_translation(init_pos).with_rotation(closed_rot),
            crate::world_ch1::WallCollider {
                half_extents: closed_half,
            },
            VillageDoor {
                is_open: false,
                current_angle: 0.0,
                base_yaw,
                open_sign,
                hinge_pos,
                door_width,
                closed_half_extents: closed_half,
            },
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W3HouseDoor(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));

        // Atap pelana genteng miring realistis (BUKAN kotak datar!)
        commands.spawn((
            Mesh3d(house_roof_mesh.clone()),
            MeshMaterial3d(mats.roof_tiles.clone()),
            Transform::from_xyz(hx, floor_y + 2.68, hz),
            WorldExtendedEntity,
        ));

        // Meja kayu kecil & Catatan Sesepuh di teras/ambang pintu rumah
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.dark_timber.clone(),
            Vec3::new(hx + face_dir * 3.05, floor_y + 0.42, hz - 1.15),
            Vec3::new(0.62, 0.72, 0.82),
            false,
        );
        let note_mesh = mesh_cache.add(meshes, Cuboid::new(0.42, 0.06, 0.30));
        commands.spawn((
            Mesh3d(note_mesh),
            MeshMaterial3d(mats.paper_logbook.clone()),
            Transform::from_xyz(hx + face_dir * 3.05, floor_y + 0.82, hz - 1.15),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W3HouseNote(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));
        commands.spawn((
            PointLight {
                color: Color::srgb(0.96, 0.74, 0.42),
                intensity: 1_100.0,
                range: 7.5,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(hx + face_dir * 3.1, floor_y + 1.75, hz - 0.6),
            WorldExtendedEntity,
        ));
    }

    // 4. Sumur Batu Tua di halaman tengah desa (5.5, -2.0) — bentuk silinder & batu organik
    let well_y = terrain_height(5.5, -2.0);
    let well_mesh = mesh_cache.add(meshes, Cylinder::new(1.05, 1.35));
    commands.spawn((
        Mesh3d(well_mesh),
        MeshMaterial3d(mats.cave_limestone.clone()),
        Transform::from_xyz(5.5, well_y + 0.42, -2.0),
        crate::world_ch1::WallCollider {
            half_extents: Vec3::new(1.05, 0.68, 1.05),
        },
        WorldExtendedEntity,
    ));
    let well_water_mesh = mesh_cache.add(meshes, Cylinder::new(0.86, 0.08));
    commands.spawn((
        Mesh3d(well_water_mesh),
        MeshMaterial3d(mats.river_water.clone()),
        Transform::from_xyz(5.5, well_y + 0.32, -2.0),
        WorldExtendedEntity,
    ));
    let well_roof_mesh = mesh_cache.add(meshes, build_pitched_roof_mesh(2.6, 0.85, 2.4));
    commands.spawn((
        Mesh3d(well_roof_mesh),
        MeshMaterial3d(mats.roof_tiles.clone()),
        Transform::from_xyz(5.5, well_y + 2.35, -2.0),
        WorldExtendedEntity,
    ));
    for ox in [-0.95_f32, 0.95_f32] {
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.dark_timber.clone(),
            Vec3::new(5.5 + ox, well_y + 1.35, -2.0),
            Vec3::new(0.16, 2.2, 0.16),
            false,
        );
    }

    // 5. Balai Desa Dukuh Sela di (0.0, 22.0) — lantai panggung, 4 soko guru, atap pelana miring
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_wood_aged.clone(),
        Vec3::new(0.0, 0.22, 22.0),
        Vec3::new(9.2, 0.46, 8.4),
        false,
    );
    for ox in [-4.0_f32, 4.0_f32] {
        for oz in [18.4_f32, 25.6_f32] {
            spawn_ext_box(
                commands,
                meshes,
                mesh_cache,
                mats.dark_timber.clone(),
                Vec3::new(ox, 2.05, oz),
                Vec3::new(0.32, 3.3, 0.32),
                true,
            );
        }
    }
    let balai_roof = mesh_cache.add(meshes, build_pitched_roof_mesh(10.6, 2.4, 9.6));
    commands.spawn((
        Mesh3d(balai_roof),
        MeshMaterial3d(mats.roof_tiles.clone()),
        Transform::from_xyz(0.0, 3.65, 22.0),
        WorldExtendedEntity,
    ));

    // Lentera Darurat Balai Desa
    let lantern_mesh = mesh_cache.add(meshes, Cylinder::new(0.18, 0.42));
    commands.spawn((
        Mesh3d(lantern_mesh),
        MeshMaterial3d(mats.porch_lamp_bulb.clone()),
        Transform::from_xyz(-2.0, 1.35, 22.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W3HallLantern,
            done: false,
        },
        WorldExtendedEntity,
    ));
    // Meja & Radio AM Tabung
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_house_wall.clone(),
        Vec3::new(1.8, 0.92, 22.4),
        Vec3::new(1.6, 0.85, 0.95),
        true,
    );
    let radio_mesh = mesh_cache.add(meshes, Cuboid::new(0.62, 0.38, 0.34));
    commands.spawn((
        Mesh3d(radio_mesh),
        MeshMaterial3d(mats.dark_iron.clone()),
        Transform::from_xyz(1.8, 1.54, 22.4),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W3AmRadio,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // 6. Gerbang Tebing Utara menuju World 4 (Menara Pantau Api)
    let gate_y = terrain_height(0.0, 38.0);
    for side in [-2.2_f32, 2.2_f32] {
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.dark_timber.clone(),
            Vec3::new(side, gate_y + 1.5, 38.0),
            Vec3::new(0.32, 3.2, 0.32),
            true,
        );
    }
    let gate_sign = mesh_cache.add(meshes, Cuboid::new(1.5, 0.46, 0.16));
    commands.spawn((
        Mesh3d(gate_sign),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, gate_y + 1.55, 38.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W3CliffGateToWorld4,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // 7. Hutan sekeliling desa dengan 4 VARIASI POHON grounded (shared mesh palette = performa super lancar)
    let tree_palette = SharedTreeMeshes::new(meshes, mesh_cache);
    let variants = [
        TreeVariant::BeringinTua,
        TreeVariant::JatiRimba,
        TreeVariant::PinusGunung,
        TreeVariant::JatiRimba,
        TreeVariant::PohonMati,
    ];
    let mut t_idx = 0usize;
    for side in [-1.0_f32, 1.0_f32] {
        for i in 0..14 {
            let tz = -34.0 + i as f32 * 5.6;
            let tx = side * (17.5 + ((i * 5) % 4) as f32 * 2.1);
            let ty = grounded_tree_y(tx, tz, terrain_height);
            let h = 5.4 + ((i * 3) % 4) as f32 * 0.9;
            let variant = variants[t_idx % variants.len()];
            let yaw = (t_idx as f32) * 1.17;
            spawn_grounded_tree_variant(commands, &tree_palette, mats, variant, tx, ty, tz, h, yaw);
            t_idx += 1;
        }
    }
}
