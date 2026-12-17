use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::meshes::{build_custom_terrain_mesh, build_organic_boulder_mesh};
use crate::textures::GameMaterials;
use crate::world_extended::{
    grounded_tree_y, spawn_grounded_tree_variant, ExtendedInteractable, ExtendedInteractableKind,
    SharedTreeMeshes, TreeVariant, WorldExtendedMeshCache,
};
use crate::WorldExtendedEntity;

/// Ketinggian bukit punden puncak Wono Peteng (World 6).
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let d = Vec2::new(x, z - 22.0).length();
    let mound = (1.0 - (d / 32.0).clamp(0.0, 1.0)) * 2.4;
    mound + (x * 0.05).cos() * 0.18
}

/// Ketinggian permukaan yang dapat dipijak di World 6.
pub fn walkable_height(x: f32, z: f32) -> f32 {
    terrain_height(x, z)
}

/// Membangun seluruh lingkungan & objek interaktif World 6: Puncak Wono Peteng (Malam Purnama Sura).
pub fn spawn_world_ch6(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut WorldExtendedMeshCache,
    mats: &GameMaterials,
) {
    // 1. Heightmap bukit punden berlumut
    let ground_mesh = mesh_cache.add(
        meshes,
        build_custom_terrain_mesh(62.0, 10.0, 72, terrain_height),
    );
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(mats.rock_moss.clone()),
        NotShadowCaster,
        Transform::IDENTITY,
        WorldExtendedEntity,
    ));

    // 2. Pelataran Punden Batu Melingkar dari 10 Menhir Batu Organik (BUKAN kotak!)
    let center_y = terrain_height(0.0, 22.0);
    let menhir_a = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(0.85, 1.95, 0.72), 611, 7, 10),
    );
    let menhir_b = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(0.95, 2.25, 0.78), 619, 7, 10),
    );
    for i in 0..10 {
        let ang = (i as f32 / 10.0) * std::f32::consts::TAU;
        let sx = ang.cos() * 11.5;
        let sz = 22.0 + ang.sin() * 11.5;
        let sy = terrain_height(sx, sz);
        let mesh_h = if i % 2 == 0 {
            menhir_a.clone()
        } else {
            menhir_b.clone()
        };
        commands.spawn((
            Mesh3d(mesh_h),
            MeshMaterial3d(mats.cave_limestone.clone()),
            Transform::from_xyz(sx, sy + 1.05, sz).with_rotation(Quat::from_rotation_y(-ang)),
            crate::world_ch1::WallCollider {
                half_extents: Vec3::new(0.75, 1.6, 0.75),
            },
            WorldExtendedEntity,
        ));
    }

    // 3. 3 Lentera Batas mengelilingi punden
    for (idx, ang_deg) in [210.0_f32, 330.0_f32, 90.0_f32].into_iter().enumerate() {
        let ang = ang_deg.to_radians();
        let lx = ang.cos() * 7.5;
        let lz = 22.0 + ang.sin() * 7.5;
        let ly = terrain_height(lx, lz);
        let lantern_mesh = mesh_cache.add(meshes, Cylinder::new(0.28, 0.72));
        commands.spawn((
            Mesh3d(lantern_mesh),
            MeshMaterial3d(mats.porch_lamp_bulb.clone()),
            Transform::from_xyz(lx, ly + 0.55, lz),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W6BoundaryLantern(idx as u8),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // 4. Pak Darma duduk bersandar di batu punden tengah (0.0, 22.0)
    let altar_stone = mesh_cache.add(
        meshes,
        build_organic_boulder_mesh(Vec3::new(1.35, 0.75, 1.15), 677, 7, 10),
    );
    commands.spawn((
        Mesh3d(altar_stone),
        MeshMaterial3d(mats.cave_limestone.clone()),
        Transform::from_xyz(0.0, center_y + 0.25, 22.8),
        WorldExtendedEntity,
    ));
    let darma_mesh = mesh_cache.add(meshes, Capsule3d::new(0.32, 0.95));
    commands.spawn((
        Mesh3d(darma_mesh),
        MeshMaterial3d(mats.bima_uniform.clone()),
        Transform::from_xyz(0.0, center_y + 0.72, 22.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W6PakDarmaPunden,
            done: false,
        },
        WorldExtendedEntity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.86, 0.90, 1.0),
            intensity: 4_200.0,
            range: 24.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, center_y + 6.5, 22.0),
        WorldExtendedEntity,
    ));

    // 5. Gerbang Fajar Penutup Ending di utara punden (0.0, 36.0)
    let end_y = terrain_height(0.0, 36.0);
    let end_mesh = mesh_cache.add(meshes, Cuboid::new(2.2, 0.72, 0.24));
    commands.spawn((
        Mesh3d(end_mesh),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, end_y + 1.5, 36.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W6FinalizeEnding,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // 6. Pohon puncak gunung 4 variasi tertanam kuat 0.85m mengelilingi pelataran punden
    let tree_palette = SharedTreeMeshes::new(meshes, mesh_cache);
    let variants = [
        TreeVariant::PinusGunung,
        TreeVariant::BeringinTua,
        TreeVariant::PohonMati,
        TreeVariant::PinusGunung,
        TreeVariant::JatiRimba,
    ];
    for i in 0..18 {
        let ang = (i as f32 / 18.0) * std::f32::consts::TAU;
        let r = 21.0 + (i % 3) as f32 * 3.2;
        let tx = ang.cos() * r;
        let tz = 22.0 + ang.sin() * r;
        if tz < -28.0 && tx.abs() < 6.0 {
            continue;
        }
        let ty = grounded_tree_y(tx, tz, terrain_height);
        let h = 5.4 + ((i * 5) % 4) as f32 * 0.9;
        let variant = variants[i % variants.len()];
        spawn_grounded_tree_variant(
            commands,
            &tree_palette,
            mats,
            variant,
            tx,
            ty,
            tz,
            h,
            i as f32 * 0.72,
        );
    }
}
