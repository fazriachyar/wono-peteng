use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::meshes::{
    build_custom_terrain_mesh, build_organic_boulder_mesh, build_organic_cave_tunnel_mesh,
    build_world_uv_box_mesh,
};
use crate::textures::GameMaterials;
use crate::world_extended::{
    spawn_ext_box, ExtendedInteractable, ExtendedInteractableKind, WorldExtendedMeshCache,
};
use crate::WorldExtendedEntity;

/// Ketinggian dasar gua kapur & tepian sungai bawah tanah World 5.
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let bank = ((x.abs() - 3.2).max(0.0) / 2.2).clamp(0.0, 1.0);
    let base = -0.32 + bank * 0.62;
    base + (z * 0.06).sin() * 0.10
}

/// Ketinggian pijakan di World 5 (air dangkal sungai tetap bisa dilalui setinggi mata kaki).
pub fn walkable_height(x: f32, z: f32) -> f32 {
    terrain_height(x, z).max(-0.22)
}

/// Membangun seluruh lingkungan & objek interaktif World 5: Petilasan Batu & Sungai Bawah Tanah.
pub fn spawn_world_ch5(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut WorldExtendedMeshCache,
    mats: &GameMaterials,
) {
    // 1. Dasar gua batu kapur berlumut sesuai heightmap
    let floor_mesh = mesh_cache.add(
        meshes,
        build_custom_terrain_mesh(52.0, 14.0, 64, terrain_height),
    );
    commands.spawn((
        Mesh3d(floor_mesh),
        MeshMaterial3d(mats.cave_limestone.clone()),
        NotShadowCaster,
        Transform::IDENTITY,
        WorldExtendedEntity,
    ));

    // 2. Sungai Bawah Tanah bertekstur air realistis (Nano Banana river_water.png, UV repeat halus)
    let river_mesh = mesh_cache.add(meshes, build_world_uv_box_mesh(Vec3::new(7.4, 0.08, 98.0), 3.2));
    commands.spawn((
        Mesh3d(river_mesh),
        MeshMaterial3d(mats.river_water.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, -0.14, 12.0),
        WorldExtendedEntity,
    ));

    // 3. Lorong Gua Kapur Melengkung Organik (kubah batu alami + stalaktit, BUKAN kotak!)
    let cave_tunnel = mesh_cache.add(
        meshes,
        build_organic_cave_tunnel_mesh(96.0, 8.6, 7.6, -36.0, 5055, 30, 18, false),
    );
    commands.spawn((
        Mesh3d(cave_tunnel),
        MeshMaterial3d(mats.cave_limestone.clone()),
        Transform::from_xyz(0.0, -0.45, 0.0),
        WorldExtendedEntity,
    ));
    // Collider tak terlihat sepanjang dinding gua agar pemain tidak tembus keluar terowongan
    for side in [-1.0_f32, 1.0_f32] {
        commands.spawn((
            Transform::from_xyz(side * 8.6, 3.6, 12.0),
            crate::world_ch1::WallCollider {
                half_extents: Vec3::new(1.3, 4.5, 50.0),
            },
            WorldExtendedEntity,
        ));
    }

    // 4. Batu stalagmit & batu karang tepi sungai organik (shared 3 variasi = super ringan)
    let boulder_a = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(1.3, 1.6, 1.2), 511, 7, 10),
    );
    let boulder_b = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(0.95, 2.1, 0.90), 523, 7, 10),
    );
    for (idx, (bx, bz)) in [
        (-5.8_f32, -20.0_f32),
        (6.0, -10.0),
        (-6.2, 2.0),
        (5.6, 14.0),
        (-5.5, 28.0),
        (6.1, 38.0),
        (-5.2, 46.0),
        (5.4, 48.0),
    ]
    .into_iter()
    .enumerate()
    {
        let by = terrain_height(bx, bz);
        let mesh_h = if idx % 2 == 0 {
            boulder_a.clone()
        } else {
            boulder_b.clone()
        };
        commands.spawn((
            Mesh3d(mesh_h),
            MeshMaterial3d(mats.cave_limestone.clone()),
            Transform::from_xyz(bx, by + 0.55, bz)
                .with_rotation(Quat::from_rotation_y(idx as f32 * 0.85)),
            crate::world_ch1::WallCollider {
                half_extents: Vec3::new(0.85, 1.2, 0.85),
            },
            WorldExtendedEntity,
        ));
    }

    // Akar pohon raksasa menggantung menembus atap gua
    for (rx, rz) in [(-4.8_f32, -12.0_f32), (5.0, 4.0), (-4.5, 20.0), (4.6, 36.0)] {
        spawn_ext_box(
            commands,
            meshes,
            mesh_cache,
            mats.tree_bark.clone(),
            Vec3::new(rx, 5.2, rz),
            Vec3::new(0.42, 4.8, 0.42),
            false,
        );
    }

    // 5. 3 Lampu Kerja Bertenaga Baterai di sepanjang sungai gua
    for (idx, (lx, lz)) in [(-4.6_f32, -16.0_f32), (4.6, 4.0), (-4.6, 26.0)]
        .into_iter()
        .enumerate()
    {
        let ly = walkable_height(lx, lz);
        let lamp_mesh = mesh_cache.add(meshes, Cylinder::new(0.24, 0.62));
        commands.spawn((
            Mesh3d(lamp_mesh),
            MeshMaterial3d(mats.porch_lamp_bulb.clone()),
            Transform::from_xyz(lx, ly + 0.45, lz),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W5CaveLamp(idx as u8),
                done: false,
            },
            WorldExtendedEntity,
        ));
        commands.spawn((
            PointLight {
                color: Color::srgb(0.42, 0.78, 0.86),
                intensity: 1_800.0,
                range: 13.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(lx, ly + 1.4, lz),
            WorldExtendedEntity,
        ));
    }

    // 6. 3 Fragmen Batu Patok Induk tersembunyi di ceruk tepi sungai
    for (idx, (fx, fz)) in [(5.2_f32, -8.0_f32), (-5.2, 14.0), (5.0, 32.0)]
        .into_iter()
        .enumerate()
    {
        let fy = walkable_height(fx, fz);
        let frag_mesh = mesh_cache.add(
            meshes,
            build_organic_boulder_mesh(Vec3::new(0.30, 0.34, 0.28), 600 + idx as u32, 6, 8),
        );
        commands.spawn((
            Mesh3d(frag_mesh),
            MeshMaterial3d(mats.ch2_clue_glow.clone()),
            Transform::from_xyz(fx, fy + 0.36, fz),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W5PatokFragment(idx as u8),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // 7. Altar Batu Patok Induk Kuno di (0.0, 48.0) — bentuk pilar batu ukir organik
    let patok_y = walkable_height(0.0, 48.0);
    let patok_mesh = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(0.95, 1.85, 0.90), 655, 8, 12),
    );
    commands.spawn((
        Mesh3d(patok_mesh),
        MeshMaterial3d(mats.cave_limestone.clone()),
        Transform::from_xyz(0.0, patok_y + 1.45, 48.0),
        crate::world_ch1::WallCollider {
            half_extents: Vec3::new(0.85, 1.5, 0.85),
        },
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W5PatokInduk,
            done: false,
        },
        WorldExtendedEntity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.45, 0.88, 0.72),
            intensity: 2_800.0,
            range: 14.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, patok_y + 3.2, 47.0),
        WorldExtendedEntity,
    ));

    // 8. Jalan Batu Menanjak menuju World 6 (Puncak Wono Peteng) di (0.0, 56.0)
    let w6_y = walkable_height(0.0, 56.0);
    let w6_sign = mesh_cache.add(meshes, Cuboid::new(1.7, 0.55, 0.22));
    commands.spawn((
        Mesh3d(w6_sign),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, w6_y + 1.4, 56.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W5AscentToWorld6,
            done: false,
        },
        WorldExtendedEntity,
    ));
}
