use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use crate::assets::GameAssets;
use crate::audio::spawn_audio;
use crate::meshes::{build_world_uv_box_mesh, ch2_terrain_height_at, terrain_height_at};
use crate::player::{ContextualTarget, PlayerControls, PlayerRoot};
use crate::textures::GameMaterials;
use crate::world_ch1::{
    BaseExpeditionBoardInteractable, BaseSupplyDropoffInteractable, RoadSupplyCrateInteractable,
    WallCollider,
};
use crate::{
    spawn_loading_screen_ui, ActiveWorld, Ch2MissionState, DayNightCycle, DocumentOverlayState,
    ExtendedStoryState, GamePhase, InvItemKind, InventoryState, MissionState, PendingGameStart,
    PendingStartTarget, WorldExtendedEntity,
};

pub struct WorldExtendedPlugin;

impl Plugin for WorldExtendedPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                despawn_world_extended_on_switch,
                spawn_world_extended.run_if(is_extended_world_active),
                update_base_hub_supply_and_expedition.run_if(is_ch1_base_active),
                update_extended_world_interactions.run_if(is_extended_world_active),
                update_extended_atmosphere.run_if(is_extended_world_active),
            )
                .run_if(crate::game_has_started),
        );
    }
}

fn is_ch1_base_active(world: Option<Res<ActiveWorld>>) -> bool {
    world.is_none_or(|w| *w == ActiveWorld::Chapter1)
}

fn is_extended_world_active(world: Option<Res<ActiveWorld>>) -> bool {
    world.is_some_and(|w| {
        matches!(
            *w,
            ActiveWorld::World3DukuhSela
                | ActiveWorld::World4MenaraApi
                | ActiveWorld::World5PetilasanGua
                | ActiveWorld::World6PuncakSura
        )
    })
}

/// Ketinggian permukaan jalan/jembatan/dek menara untuk World 3, 4, 5, dan 6.
pub fn extended_world_walkable_height(x: f32, z: f32, world: ActiveWorld) -> f32 {
    match world {
        ActiveWorld::World3DukuhSela => {
            // Lembah desa landai dengan jalan setapak datar di tengah
            let valley = ((x * 0.045).sin() * 0.65 + (z * 0.035).cos() * 0.55)
                * ((x.abs() - 4.0).max(0.0) / 14.0).clamp(0.0, 1.0);
            // Teras balai desa sedikit lebih tinggi
            if x.abs() < 4.6 && (z - 22.0).abs() < 4.2 {
                return 0.45;
            }
            valley
        }
        ActiveWorld::World4MenaraApi => {
            // Jembatan gantung kayu di z = -8.0..=10.0, x = -1.6..=1.6
            if x.abs() <= 1.75 && (-8.5..=10.5).contains(&z) {
                let arch = (((z + 8.5) / 19.0) * std::f32::consts::PI).sin() * 0.35;
                return 1.25 + arch;
            }
            // Menara Pantau Api 3 tingkat di sekitar (0.0, 32.0)
            // Ramp naik bertahap sepanjang sisi menara agar pemain bisa memanjat tanpa tangga khusus
            if x.abs() <= 4.2 && (24.0..=38.0).contains(&z) {
                if x >= 1.8 && (24.0..=32.0).contains(&z) {
                    // Ramp lantai 1 -> dek 1 (y: 1.8 -> 4.8)
                    let t = ((z - 24.0) / 8.0).clamp(0.0, 1.0);
                    return 1.8 + t * 3.0;
                }
                if x <= -1.8 && (26.0..=34.0).contains(&z) {
                    // Ramp dek 1 -> dek 2 (y: 4.8 -> 8.2)
                    let t = ((34.0 - z) / 8.0).clamp(0.0, 1.0);
                    return 4.8 + t * 3.4;
                }
                if x.abs() <= 3.2 && (30.5..=35.5).contains(&z) {
                    // Dek puncak kabin pemancar
                    return 8.2;
                }
                if x.abs() <= 3.2 && (26.0..=30.5).contains(&z) {
                    return 4.8;
                }
            }
            // Lereng bukit menanjak lembut dari selatan ke utara
            let slope = ((z + 32.0) * 0.032).clamp(0.0, 2.2);
            let ridge = (x * 0.07).sin() * 0.35;
            slope + ridge
        }
        ActiveWorld::World5PetilasanGua => {
            // Gua kapur dengan aliran sungai dangkal di tengah koridor
            let river_bed = if x.abs() < 3.6 { -0.18 } else { 0.22 };
            let undulation = (z * 0.06).sin() * 0.12;
            river_bed + undulation
        }
        ActiveWorld::World6PuncakSura => {
            // Bukit punden batu melingkar naik lembut ke pusat punden (0, 22)
            let d = Vec2::new(x, z - 22.0).length();
            let mound = (1.0 - (d / 32.0).clamp(0.0, 1.0)) * 2.4;
            mound + (x * 0.05).cos() * 0.18
        }
        ActiveWorld::Chapter2 => ch2_terrain_height_at(x, z),
        ActiveWorld::Chapter1 => terrain_height_at(x, z),
    }
}

#[derive(Component)]
struct ExtendedSpawnedWorld(ActiveWorld);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ExtendedInteractableKind {
    // World 3 — Desa Kosong Dukuh Sela
    W3HouseNote(u8),
    W3HallLantern,
    W3AmRadio,
    W3CliffGateToWorld4,
    // World 4 — Menara Pantau Api & Lembah Kabut
    W4BridgePlank(u8),
    W4TowerCable(u8),
    W4AntennaDish,
    W4DarmaTape2,
    W4TrailToWorld5,
    // World 5 — Petilasan Batu & Sungai Bawah Tanah
    W5CaveLamp(u8),
    W5PatokFragment(u8),
    W5PatokInduk,
    W5AscentToWorld6,
    // World 6 — Puncak Wono Peteng: Malam Purnama Sura
    W6BoundaryLantern(u8),
    W6PakDarmaPunden,
    W6FinalizeEnding,
    // Universal Return-to-Base portal di setiap World
    ReturnToBasePosko,
}

#[derive(Component)]
struct ExtendedInteractable {
    kind: ExtendedInteractableKind,
    done: bool,
}

fn despawn_world_extended_on_switch(
    mut commands: Commands,
    active_world: Option<Res<ActiveWorld>>,
    phase: Res<GamePhase>,
    ext_q: Query<Entity, With<WorldExtendedEntity>>,
    tag_q: Query<&ExtendedSpawnedWorld>,
) {
    if ext_q.is_empty() {
        return;
    }
    let cur = active_world.as_deref().copied().unwrap_or(ActiveWorld::Chapter1);
    let spawned_world = tag_q.iter().next().map(|t| t.0);
    let mismatch = spawned_world.is_some_and(|w| w != cur);
    let in_ext = matches!(
        cur,
        ActiveWorld::World3DukuhSela
            | ActiveWorld::World4MenaraApi
            | ActiveWorld::World5PetilasanGua
            | ActiveWorld::World6PuncakSura
    );
    if !in_ext || mismatch || phase.is_pregame() {
        for entity in &ext_q {
            commands.entity(entity).despawn();
        }
    }
}

fn spawn_ext_box(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
    collider: bool,
) -> Entity {
    let mut ec = commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(mat),
        Transform::from_translation(pos),
        WorldExtendedEntity,
    ));
    if collider {
        ec.insert(WallCollider {
            half_extents: size * 0.5,
        });
    }
    ec.id()
}

fn spawn_return_gate(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
    pos: Vec3,
) {
    spawn_ext_box(
        commands,
        meshes,
        mats.aged_wood.clone(),
        pos + Vec3::new(-1.5, 1.3, 0.0),
        Vec3::new(0.24, 2.6, 0.24),
        true,
    );
    spawn_ext_box(
        commands,
        meshes,
        mats.aged_wood.clone(),
        pos + Vec3::new(1.5, 1.3, 0.0),
        Vec3::new(0.24, 2.6, 0.24),
        true,
    );
    spawn_ext_box(
        commands,
        meshes,
        mats.aged_wood.clone(),
        pos + Vec3::new(0.0, 2.55, 0.0),
        Vec3::new(3.4, 0.28, 0.22),
        false,
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.3, 0.44, 0.14))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        Transform::from_translation(pos + Vec3::new(0.0, 1.5, 0.15)),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::ReturnToBasePosko,
            done: false,
        },
        WorldExtendedEntity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.42, 0.88, 0.58),
            intensity: 2_600.0,
            range: 10.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(pos + Vec3::new(0.0, 2.4, 0.3)),
        WorldExtendedEntity,
    ));
}

fn spawn_world_extended(
    mut commands: Commands,
    active_world: Res<ActiveWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<GameMaterials>,
    existing: Query<(), With<WorldExtendedEntity>>,
) {
    if !existing.is_empty() {
        return;
    }

    let world = *active_world;
    commands.spawn((ExtendedSpawnedWorld(world), WorldExtendedEntity));

    // Lantai dasar dunia 120x120m (ringan untuk Android)
    let ground_mat = match world {
        ActiveWorld::World5PetilasanGua => mats.ch2_rock.clone(),
        ActiveWorld::World6PuncakSura => mats.rock_moss.clone(),
        _ => mats.forest_soil.clone(),
    };
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(Vec3::new(120.0, 0.2, 120.0), 4.0))),
        MeshMaterial3d(ground_mat),
        NotShadowCaster,
        Transform::from_xyz(0.0, -0.15, 16.0),
        WorldExtendedEntity,
    ));

    // Cahaya bulan/lingkungan khas masing-masing World
    let (sun_color, sun_lux) = match world {
        ActiveWorld::World3DukuhSela => (Color::srgb(0.56, 0.64, 0.72), 950.0),
        ActiveWorld::World4MenaraApi => (Color::srgb(0.68, 0.72, 0.82), 1_250.0),
        ActiveWorld::World5PetilasanGua => (Color::srgb(0.28, 0.42, 0.52), 340.0),
        ActiveWorld::World6PuncakSura => (Color::srgb(0.74, 0.82, 0.98), 1_650.0),
        _ => (Color::srgb(0.6, 0.65, 0.7), 900.0),
    };
    commands.spawn((
        DirectionalLight {
            color: sun_color,
            illuminance: sun_lux,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-18.0, 32.0, -14.0).looking_at(Vec3::ZERO, Vec3::Y),
        WorldExtendedEntity,
    ));

    // Gerbang kembali ke Base (Pos Sektor IV) di selatan setiap World
    let return_pos = Vec3::new(0.0, extended_world_walkable_height(0.0, -34.0, world), -34.0);
    spawn_return_gate(&mut commands, &mut meshes, &mats, return_pos);

    match world {
        ActiveWorld::World3DukuhSela => spawn_world3_dukuh_sela(&mut commands, &mut meshes, &mats),
        ActiveWorld::World4MenaraApi => spawn_world4_menara_api(&mut commands, &mut meshes, &mats),
        ActiveWorld::World5PetilasanGua => {
            spawn_world5_petilasan_gua(&mut commands, &mut meshes, &mats);
        }
        ActiveWorld::World6PuncakSura => spawn_world6_puncak_sura(&mut commands, &mut meshes, &mats),
        _ => {}
    }
}

fn spawn_world3_dukuh_sela(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
) {
    // Jalan setapak desa
    spawn_ext_box(
        commands,
        meshes,
        mats.dirt_trail.clone(),
        Vec3::new(0.0, 0.02, 4.0),
        Vec3::new(4.2, 0.08, 76.0),
        false,
    );

    // 4 Rumah Panggung Kayu Jati Tua (masing-masing menyimpan catatan sesepuh/peta desa)
    let houses = [
        (0u8, Vec3::new(-11.5, 0.0, -14.0)),
        (1u8, Vec3::new(11.5, 0.0, -6.0)),
        (2u8, Vec3::new(-12.0, 0.0, 6.0)),
        (3u8, Vec3::new(11.5, 0.0, 14.0)),
    ];
    for (idx, base) in houses {
        let y = extended_world_walkable_height(base.x, base.z, ActiveWorld::World3DukuhSela);
        // Tiang panggung & badan rumah kayu
        spawn_ext_box(
            commands,
            meshes,
            mats.dark_timber.clone(),
            Vec3::new(base.x, y + 0.45, base.z),
            Vec3::new(5.6, 0.9, 4.8),
            true,
        );
        spawn_ext_box(
            commands,
            meshes,
            mats.aged_wood.clone(),
            Vec3::new(base.x, y + 2.25, base.z),
            Vec3::new(5.2, 2.7, 4.4),
            true,
        );
        spawn_ext_box(
            commands,
            meshes,
            mats.roof_tiles.clone(),
            Vec3::new(base.x, y + 4.05, base.z),
            Vec3::new(6.2, 0.9, 5.4),
            false,
        );
        // Titik catatan di teras depan rumah (menghadap jalan tengah)
        let porch_x = if base.x < 0.0 { base.x + 3.2 } else { base.x - 3.2 };
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.55, 0.14, 0.42))),
            MeshMaterial3d(mats.ch2_clue_glow.clone()),
            Transform::from_xyz(porch_x, y + 1.05, base.z),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W3HouseNote(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // Sumur Tua bertutup papan di tengah desa
    spawn_ext_box(
        commands,
        meshes,
        mats.porch_stone.clone(),
        Vec3::new(-4.8, 0.55, -2.0),
        Vec3::new(1.8, 1.1, 1.8),
        true,
    );
    spawn_ext_box(
        commands,
        meshes,
        mats.aged_wood.clone(),
        Vec3::new(-4.8, 1.15, -2.0),
        Vec3::new(2.0, 0.12, 1.9),
        false,
    );

    // Balai Desa Dukuh Sela di utara (z = 22.0) + Lentera Darurat + Radio AM Tabung
    spawn_ext_box(
        commands,
        meshes,
        mats.porch_stone.clone(),
        Vec3::new(0.0, 0.22, 22.0),
        Vec3::new(9.2, 0.45, 8.2),
        false,
    );
    for (px, pz) in [(-4.2, 18.2), (4.2, 18.2), (-4.2, 25.8), (4.2, 25.8)] {
        spawn_ext_box(
            commands,
            meshes,
            mats.dark_timber.clone(),
            Vec3::new(px, 2.2, pz),
            Vec3::new(0.35, 3.8, 0.35),
            true,
        );
    }
    spawn_ext_box(
        commands,
        meshes,
        mats.roof_tiles.clone(),
        Vec3::new(0.0, 4.35, 22.0),
        Vec3::new(10.6, 0.85, 9.4),
        false,
    );
    // Lentera / Genset kecil Balai Desa
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.65, 0.72, 0.55))),
        MeshMaterial3d(mats.genset_body.clone()),
        Transform::from_xyz(-2.6, 0.82, 21.5),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W3HallLantern,
            done: false,
        },
        WorldExtendedEntity,
    ));
    // Meja & Radio AM Tabung Tua
    spawn_ext_box(
        commands,
        meshes,
        mats.aged_wood.clone(),
        Vec3::new(1.8, 0.85, 22.4),
        Vec3::new(1.6, 0.8, 0.9),
        true,
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.62, 0.42, 0.36))),
        MeshMaterial3d(mats.brass_metal.clone()),
        Transform::from_xyz(1.8, 1.46, 22.4),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W3AmRadio,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // Gerbang Tebing Menuju World 4 (Menara Pantau Api)
    spawn_ext_box(
        commands,
        meshes,
        mats.dark_iron.clone(),
        Vec3::new(0.0, 1.4, 38.0),
        Vec3::new(3.8, 2.8, 0.26),
        false,
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.1, 0.45, 0.25))),
        MeshMaterial3d(mats.boundary_red.clone()),
        Transform::from_xyz(0.0, 1.45, 37.6),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W3CliffGateToWorld4,
            done: false,
        },
        WorldExtendedEntity,
    ));
}

fn spawn_world4_menara_api(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
) {
    // Jembatan Gantung Kayu di atas Lembah Kabut (z = -8..10)
    spawn_ext_box(
        commands,
        meshes,
        mats.aged_wood.clone(),
        Vec3::new(0.0, 1.15, 1.0),
        Vec3::new(3.1, 0.16, 18.8),
        false,
    );
    for (idx, pz) in [(0u8, -4.0_f32), (1u8, 1.0_f32), (2u8, 6.0_f32)] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(2.6, 0.18, 0.9))),
            MeshMaterial3d(mats.boundary_red.clone()),
            Transform::from_xyz(0.0, 1.35, pz),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W4BridgePlank(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // Menara Pantau Api 3 Tingkat di z = 32.0
    for (px, pz) in [(-3.2, 28.8), (3.2, 28.8), (-3.2, 35.2), (3.2, 35.2)] {
        spawn_ext_box(
            commands,
            meshes,
            mats.dark_iron.clone(),
            Vec3::new(px, 5.2, pz),
            Vec3::new(0.32, 10.4, 0.32),
            true,
        );
    }
    // Dek 1 (y = 4.8) & Dek Puncak (y = 8.2) + Ramp naik
    spawn_ext_box(
        commands,
        meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 4.7, 29.0),
        Vec3::new(6.8, 0.22, 6.4),
        false,
    );
    spawn_ext_box(
        commands,
        meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 8.1, 33.0),
        Vec3::new(6.6, 0.24, 5.4),
        false,
    );
    // Kabin kaca puncak menara
    spawn_ext_box(
        commands,
        meshes,
        mats.roof_tiles.clone(),
        Vec3::new(0.0, 10.8, 33.0),
        Vec3::new(7.4, 0.4, 6.2),
        false,
    );

    // 2 Kotak Kabel Antena (Dek 1 & Dek Puncak)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.55, 0.65, 0.35))),
        MeshMaterial3d(mats.genset_body.clone()),
        Transform::from_xyz(-2.2, 5.4, 28.2),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4TowerCable(0),
            done: false,
        },
        WorldExtendedEntity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.55, 0.65, 0.35))),
        MeshMaterial3d(mats.genset_body.clone()),
        Transform::from_xyz(2.2, 8.8, 31.6),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4TowerCable(1),
            done: false,
        },
        WorldExtendedEntity,
    ));

    // Pemancar / Piringan Antena SOS di kabin puncak
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.95, 0.85, 0.72))),
        MeshMaterial3d(mats.brass_metal.clone()),
        Transform::from_xyz(0.0, 8.9, 34.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4AntennaDish,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // Kaset Rekaman Ke-2 Pak Darma di kabin puncak
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.42, 0.14, 0.28))),
        MeshMaterial3d(mats.ch2_clue_glow.clone()),
        Transform::from_xyz(-1.6, 8.75, 34.2),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4DarmaTape2,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // Jalur Turun Lembah Menuju World 5 (Petilasan Batu & Sungai Bawah Tanah)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.2, 0.48, 0.22))),
        MeshMaterial3d(mats.ch2_clue_glow.clone()),
        Transform::from_xyz(0.0, 3.2, 46.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W4TrailToWorld5,
            done: false,
        },
        WorldExtendedEntity,
    ));
}

fn spawn_world5_petilasan_gua(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
) {
    // Dinding & Atap Gua Kapur (menciptakan lorong bawah tanah panjang)
    for sx in [-12.0_f32, 12.0_f32] {
        spawn_ext_box(
            commands,
            meshes,
            mats.ch2_rock.clone(),
            Vec3::new(sx, 4.5, 16.0),
            Vec3::new(4.0, 9.5, 108.0),
            true,
        );
    }
    spawn_ext_box(
        commands,
        meshes,
        mats.ch2_rock.clone(),
        Vec3::new(0.0, 9.2, 16.0),
        Vec3::new(26.0, 1.2, 108.0),
        false,
    );

    // Sungai Dangkal Bawah Tanah (jalur reflektif di tengah)
    spawn_ext_box(
        commands,
        meshes,
        mats.glass_window.clone(),
        Vec3::new(0.0, -0.14, 14.0),
        Vec3::new(6.8, 0.06, 94.0),
        false,
    );

    // 3 Titik Lampu Kerja Portabel di percabangan gua
    for (idx, pos) in [
        (0u8, Vec3::new(-4.8, 0.6, -16.0)),
        (1u8, Vec3::new(5.2, 0.6, 6.0)),
        (2u8, Vec3::new(-4.8, 0.6, 28.0)),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.5, 0.8, 0.5))),
            MeshMaterial3d(mats.hut_lamp_bulb.clone()),
            Transform::from_translation(pos),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W5CaveLamp(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // 3 Fragmen Batu Patok di area penampungan kayu pembalak
    for (idx, pos) in [
        (0u8, Vec3::new(6.8, 0.45, -8.0)),
        (1u8, Vec3::new(-6.8, 0.45, 14.0)),
        (2u8, Vec3::new(6.5, 0.45, 34.0)),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.65, 0.55, 0.65))),
            MeshMaterial3d(mats.ch2_clue_glow.clone()),
            Transform::from_translation(pos),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W5PatokFragment(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // Patok Induk Kuno (Tugu Batu Terbelah) di utara gua (z = 48.0)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.4, 2.9, 1.4))),
        MeshMaterial3d(mats.porch_stone.clone()),
        Transform::from_xyz(0.0, 1.35, 48.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W5PatokInduk,
            done: false,
        },
        WorldExtendedEntity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.42, 0.72, 0.96),
            intensity: 3_600.0,
            range: 14.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 3.2, 48.0),
        WorldExtendedEntity,
    ));

    // Tangga Batu Menuju World 6 (Puncak Wono Peteng)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.5, 0.6, 0.3))),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, 1.6, 56.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W5AscentToWorld6,
            done: false,
        },
        WorldExtendedEntity,
    ));
}

fn spawn_world6_puncak_sura(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &GameMaterials,
) {
    // Punden Batu Melingkar di Puncak Bukit (0, 22)
    for i in 0..8 {
        let angle = (i as f32 / 8.0) * std::f32::consts::TAU;
        let px = angle.cos() * 9.5;
        let pz = 22.0 + angle.sin() * 9.5;
        let py = extended_world_walkable_height(px, pz, ActiveWorld::World6PuncakSura);
        spawn_ext_box(
            commands,
            meshes,
            mats.porch_stone.clone(),
            Vec3::new(px, py + 1.3, pz),
            Vec3::new(1.3, 2.6, 0.9),
            true,
        );
    }

    // 3 Tiang Lentera Batas Purnama
    for (idx, (lx, lz)) in [(0u8, (-6.2, 16.0)), (1u8, (6.2, 16.0)), (2u8, (0.0, 29.0))] {
        let ly = extended_world_walkable_height(lx, lz, ActiveWorld::World6PuncakSura);
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.55, 1.6, 0.55))),
            MeshMaterial3d(mats.hut_lamp_bulb.clone()),
            Transform::from_xyz(lx, ly + 0.8, lz),
            ExtendedInteractable {
                kind: ExtendedInteractableKind::W6BoundaryLantern(idx),
                done: false,
            },
            WorldExtendedEntity,
        ));
    }

    // Sosok Pak Darma di Pusat Punden (0, 22)
    let center_y = extended_world_walkable_height(0.0, 22.0, ActiveWorld::World6PuncakSura);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.75, 1.75, 0.48))),
        MeshMaterial3d(mats.bima_uniform.clone()),
        Transform::from_xyz(0.0, center_y + 0.9, 22.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W6PakDarmaPunden,
            done: false,
        },
        WorldExtendedEntity,
    ));

    // Altar Kentongan / Gerbang Fajar Penentuan Ending (0, 35)
    let end_y = extended_world_walkable_height(0.0, 35.0, ActiveWorld::World6PuncakSura);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.4, 2.2, 0.5))),
        MeshMaterial3d(mats.firefly_glow.clone()),
        Transform::from_xyz(0.0, end_y + 1.1, 35.0),
        ExtendedInteractable {
            kind: ExtendedInteractableKind::W6FinalizeEnding,
            done: false,
        },
        WorldExtendedEntity,
    ));
}

fn update_extended_atmosphere(
    active_world: Res<ActiveWorld>,
    mut clear_color: ResMut<ClearColor>,
    mut fog_q: Query<&mut DistanceFog>,
) {
    let (bg, fog_col, start, end) = match *active_world {
        ActiveWorld::World3DukuhSela => (
            Color::srgb(0.04, 0.055, 0.065),
            Color::srgba(0.05, 0.065, 0.075, 1.0),
            6.0,
            42.0,
        ),
        ActiveWorld::World4MenaraApi => (
            Color::srgb(0.06, 0.075, 0.095),
            Color::srgba(0.08, 0.10, 0.125, 1.0),
            8.0,
            52.0,
        ),
        ActiveWorld::World5PetilasanGua => (
            Color::srgb(0.015, 0.025, 0.035),
            Color::srgba(0.02, 0.032, 0.042, 1.0),
            4.5,
            30.0,
        ),
        ActiveWorld::World6PuncakSura => (
            Color::srgb(0.045, 0.065, 0.11),
            Color::srgba(0.06, 0.085, 0.14, 1.0),
            10.0,
            58.0,
        ),
        _ => return,
    };
    clear_color.0 = bg;
    for mut fog in &mut fog_q {
        fog.color = fog_col;
        fog.falloff = FogFalloff::Linear { start, end };
    }
}

#[derive(SystemParam)]
struct BaseHubQueries<'w, 's> {
    player_q: Query<'w, 's, (&'static mut Transform, &'static PlayerRoot)>,
    road_crate_q: Query<
        'w,
        's,
        (&'static Transform, &'static mut Visibility),
        (With<RoadSupplyCrateInteractable>, Without<PlayerRoot>),
    >,
    dropoff_q: Query<
        'w,
        's,
        &'static Transform,
        (
            With<BaseSupplyDropoffInteractable>,
            Without<PlayerRoot>,
            Without<RoadSupplyCrateInteractable>,
        ),
    >,
    board_q: Query<
        'w,
        's,
        &'static Transform,
        (
            With<BaseExpeditionBoardInteractable>,
            Without<PlayerRoot>,
            Without<RoadSupplyCrateInteractable>,
            Without<BaseSupplyDropoffInteractable>,
        ),
    >,
}

/// Menangani fitur Supply di Pinggir Jalan Aspal, angkut pulang ke Base, dan Papan Ekspedisi Multi-World di Pos Sektor IV.
#[allow(clippy::too_many_arguments)]
fn update_base_hub_supply_and_expedition(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut active_world: ResMut<ActiveWorld>,
    mut pending_start: ResMut<PendingGameStart>,
    controls: Res<PlayerControls>,
    cycle: Option<Res<DayNightCycle>>,
    mut inv: ResMut<InventoryState>,
    mut mission: ResMut<MissionState>,
    ch2_mission: Res<Ch2MissionState>,
    mut ext: ResMut<ExtendedStoryState>,
    mut contextual: ResMut<ContextualTarget>,
    mut doc_overlay: ResMut<DocumentOverlayState>,
    mut q: BaseHubQueries,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    // Aktifkan drop supply baru di pinggir jalan aspal tiap pergantian hari atau kebutuhan alat world baru
    let cur_day = cycle.as_ref().map_or(1, |c| c.day_number);
    if cur_day > ext.last_supply_drop_day && !ext.carrying_supply_crate {
        ext.last_supply_drop_day = cur_day;
        ext.road_supply_available = true;
    }

    let Ok((mut p_tf, player)) = q.player_q.single_mut() else {
        return;
    };
    let forward = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0) * -Vec3::Z;
    let eye = p_tf.translation + Vec3::Y * 1.48;

    // 1. Peti Supply di Pinggir Jalan Aspal (z ~ 75.2)
    if let Ok((crate_tf, mut crate_vis)) = q.road_crate_q.single_mut() {
        let desired_vis = if ext.road_supply_available && !ext.carrying_supply_crate {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *crate_vis != desired_vis {
            *crate_vis = desired_vis;
        }
        if ext.road_supply_available && !ext.carrying_supply_crate {
            let to_crate = crate_tf.translation - eye;
            if to_crate.length() <= 3.2 && to_crate.normalize_or_zero().dot(forward) >= 0.78 {
                contextual.label = Some("Angkut Peti Supply Jalan Aspal");
                if controls.interact_just_pressed {
                    ext.road_supply_available = false;
                    ext.carrying_supply_crate = true;
                    mission.status_hint =
                        "Peti Supply Dinas diangkut! Bawa pulang ke Rak Logistik di teras Pos Sektor IV sebelum gelap."
                            .to_string();
                    return;
                }
            }
        }
    }

    // 2. Rak Logistik Base di Pos Sektor IV (membongkar peti supply & membuka alat ekspedisi)
    if let Ok(drop_tf) = q.dropoff_q.single() {
        let to_drop = drop_tf.translation - eye;
        if to_drop.length() <= 3.0 && to_drop.normalize_or_zero().dot(forward) >= 0.78 {
            if ext.carrying_supply_crate {
                contextual.label = Some("Bongkar Peti Supply di Base Pos");
                if controls.interact_just_pressed {
                    ext.carrying_supply_crate = false;
                    ext.supply_crates_delivered = ext.supply_crates_delivered.saturating_add(1);
                    inv.add_item(InvItemKind::Ration, 2);
                    inv.add_item(InvItemKind::Medkit, 1);
                    let unlocked = match ext.supply_crates_delivered {
                        1 => {
                            ext.has_machete = true;
                            ext.has_repeater_battery = true;
                            "Parang Babat Jalur + Baterai Repeater HT (untuk World 2)"
                        }
                        2 => {
                            ext.has_bolt_cutter_rope = true;
                            ext.has_bridge_planks = true;
                            "Pemotong Gembok, Tali Panjat & Papan Jembatan (untuk World 3–4)"
                        }
                        _ => {
                            ext.has_bolt_cutter_rope = true;
                            ext.has_bridge_planks = true;
                            ext.has_portable_lamp = true;
                            "Lampu Kerja Portabel Gua + Cadangan Baterai & BBM (untuk World 5–6)"
                        }
                    };
                    mission.status_hint = format!(
                        "Supply #{0} dibongkar di Base! +2 Ransum, +1 P3K & Alat baru: {1}.",
                        ext.supply_crates_delivered, unlocked
                    );
                    return;
                }
            } else {
                contextual.label = Some("Cek Stok Logistik & Alat Base");
                if controls.interact_just_pressed {
                    let next_drop = if ext.road_supply_available {
                        "ADA peti supply baru menunggu di pinggir Jalan Aspal (selatan Pos)!"
                    } else {
                        "Semua kiriman hari ini sudah diangkut. Tidur di Pos atau pulang dari ekspedisi untuk kiriman berikutnya."
                    };
                    mission.status_hint = format!(
                        "Logistik Base ({} peti tiba) — {}",
                        ext.supply_crates_delivered, next_drop
                    );
                    return;
                }
            }
        }
    }

    // 3. Papan Peta & Arsip Ekspedisi Multi-World di Pos Sektor IV
    if let Ok(board_tf) = q.board_q.single() {
        let to_board = board_tf.translation - eye;
        if to_board.length() <= 3.0 && to_board.normalize_or_zero().dot(forward) >= 0.78 {
            // Prioritas 1: Pecahkan urutan segel Patok Induk World 5 jika sudah difoto
            if ext.w5_patok_inspected && !ext.archive_seal_order_decoded {
                contextual.label = Some("Cocokkan Ukiran Patok di Arsip Base");
                if controls.interact_just_pressed {
                    ext.archive_seal_order_decoded = true;
                    ext.road_supply_available = true;
                    doc_overlay.open_document(
                        "URUTAN SEGEL PATOK INDUK WONO PETENG",
                        "Hasil Pencocokan Arsip Pak Darma • Pos Sektor IV",
                        "Foto ukiran dari Gua Petilasan cocok dengan buku catatan lama tahun 1984:\n\nUrutan pemasangan fragmen batu: TIMUR (Akar) -> BARAT (Sungai) -> UTARA (Puncak).\n\nKembali ke Gua Petilasan (World 5) untuk memulihkan Patok Induk sebelum malam Purnama Sura!",
                        false,
                    );
                    mission.status_hint =
                        "Urutan segel Patok Induk terpecahkan! Kembali ke World 5 lewat Papan Ekspedisi."
                            .to_string();
                    return;
                }
            }

            // Prioritas 2: Keberangkatan cepat ke World tertinggi yang sudah terbuka setelah persiapan di Base
            let next_target = if ext.w5_patok_restored {
                Some((
                    ActiveWorld::World6PuncakSura,
                    PendingStartTarget::World6Transition,
                    "Berangkat ke World 6: Puncak Wono Peteng",
                ))
            } else if ext.w4_tape2_collected {
                Some((
                    ActiveWorld::World5PetilasanGua,
                    PendingStartTarget::World5Transition,
                    "Berangkat ke World 5: Gua Petilasan Batu",
                ))
            } else if ext.w3_radio_tuned_steps >= 3 {
                Some((
                    ActiveWorld::World4MenaraApi,
                    PendingStartTarget::World4Transition,
                    "Berangkat ke World 4: Menara Pantau Api",
                ))
            } else if ext.ch2_repeater_powered || ch2_mission.log_book_found {
                Some((
                    ActiveWorld::World3DukuhSela,
                    PendingStartTarget::World3Transition,
                    "Berangkat ke World 3: Desa Kosong Dukuh Sela",
                ))
            } else {
                None
            };

            if let Some((dest_world, pending_tgt, label)) = next_target {
                contextual.label = Some(label);
                if controls.interact_just_pressed {
                    if ext.carrying_supply_crate {
                        mission.status_hint =
                            "Taruh dulu Peti Supply di Rak Logistik teras sebelum berangkat ekspedisi!"
                                .to_string();
                        return;
                    }
                    *active_world = dest_world;
                    let spawn_y = extended_world_walkable_height(0.0, -30.0, dest_world) + 0.08;
                    p_tf.translation = Vec3::new(0.0, spawn_y, -30.0);
                    pending_start.target = Some(pending_tgt);
                    pending_start.elapsed = 0.0;
                    *phase = GamePhase::Loading;
                    spawn_loading_screen_ui(&mut commands);
                }
            }
        }
    }
}

#[derive(SystemParam)]
struct ExtendedInteractionQueries<'w, 's> {
    player_q: Query<'w, 's, (&'static mut Transform, &'static PlayerRoot)>,
    inter_q: Query<'w, 's, (&'static Transform, &'static mut ExtendedInteractable), Without<PlayerRoot>>,
}

#[allow(clippy::too_many_arguments)]
fn update_extended_world_interactions(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut active_world: ResMut<ActiveWorld>,
    mut pending_start: ResMut<PendingGameStart>,
    controls: Res<PlayerControls>,
    game_assets: Res<GameAssets>,
    mut mission: ResMut<MissionState>,
    mut ext: ResMut<ExtendedStoryState>,
    mut contextual: ResMut<ContextualTarget>,
    mut doc_overlay: ResMut<DocumentOverlayState>,
    mut q: ExtendedInteractionQueries,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let Ok((mut p_tf, player)) = q.player_q.single_mut() else {
        return;
    };
    let forward = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0) * -Vec3::Z;
    let eye = p_tf.translation + Vec3::Y * 1.48;

    // Update jarak radar sinyal 4-bar untuk World 3–6
    let radar_target = match *active_world {
        ActiveWorld::World3DukuhSela => Vec2::new(1.8, 22.4),
        ActiveWorld::World4MenaraApi => Vec2::new(0.0, 34.0),
        ActiveWorld::World5PetilasanGua => Vec2::new(0.0, 48.0),
        ActiveWorld::World6PuncakSura => Vec2::new(0.0, 22.0),
        _ => Vec2::ZERO,
    };
    ext.active_world_signal_distance_m =
        Vec2::new(p_tf.translation.x, p_tf.translation.z).distance(radar_target);

    for (tf, mut item) in &mut q.inter_q {
        let to_item = tf.translation - eye;
        if to_item.length() > 3.4 || to_item.normalize_or_zero().dot(forward) < 0.78 {
            continue;
        }

        let label = match item.kind {
            ExtendedInteractableKind::ReturnToBasePosko => "Kembali ke Base (Pos Sektor IV)",
            ExtendedInteractableKind::W3HouseNote(_) => {
                if item.done {
                    continue;
                }
                "Periksa Rumah Tua & Ambil Catatan Sesepuh"
            }
            ExtendedInteractableKind::W3HallLantern => {
                if ext.w3_hall_lantern_lit {
                    continue;
                }
                "Nyalakan Lentera Darurat Balai Desa"
            }
            ExtendedInteractableKind::W3AmRadio => {
                if ext.w3_radio_tuned_steps >= 3 {
                    continue;
                }
                "Setel Frekuensi Radio AM Tabung"
            }
            ExtendedInteractableKind::W3CliffGateToWorld4 => {
                "Buka Gerbang Tebing -> World 4 (Menara Api)"
            }
            ExtendedInteractableKind::W4BridgePlank(_) => {
                if item.done {
                    continue;
                }
                "Perbaiki Papan Jembatan Gantung"
            }
            ExtendedInteractableKind::W4TowerCable(_) => {
                if item.done {
                    continue;
                }
                "Sambungkan Kabel Antena Menara"
            }
            ExtendedInteractableKind::W4AntennaDish => {
                if ext.w4_antenna_calibrated_steps >= 3 {
                    continue;
                }
                "Kalibrasi Piringan Pemancar SOS"
            }
            ExtendedInteractableKind::W4DarmaTape2 => {
                if ext.w4_tape2_collected {
                    continue;
                }
                "Putar Kaset Rekaman Ke-2 Pak Darma"
            }
            ExtendedInteractableKind::W4TrailToWorld5 => {
                "Turun ke World 5 (Petilasan Batu & Gua)"
            }
            ExtendedInteractableKind::W5CaveLamp(_) => {
                if item.done {
                    continue;
                }
                "Pasang Lampu Kerja Portabel Gua"
            }
            ExtendedInteractableKind::W5PatokFragment(_) => {
                if item.done {
                    continue;
                }
                "Ambil Fragmen Batu Patok"
            }
            ExtendedInteractableKind::W5PatokInduk => {
                if ext.w5_patok_restored {
                    continue;
                }
                if !ext.w5_patok_inspected {
                    "Foto & Periksa Ukiran Patok Induk"
                } else {
                    "Susun Ulang Segel Patok Induk"
                }
            }
            ExtendedInteractableKind::W5AscentToWorld6 => {
                "Naik ke World 6 (Puncak Wono Peteng)"
            }
            ExtendedInteractableKind::W6BoundaryLantern(_) => {
                if item.done {
                    continue;
                }
                "Nyalakan Lentera Batas Purnama"
            }
            ExtendedInteractableKind::W6PakDarmaPunden => {
                if ext.w6_darma_found {
                    continue;
                }
                "Hampiri Pak Darma di Punden Batu"
            }
            ExtendedInteractableKind::W6FinalizeEnding => "Selesaikan Ritual & Evakuasi Fajar",
        };

        contextual.label = Some(label);
        if !controls.interact_just_pressed {
            return;
        }

        match item.kind {
            ExtendedInteractableKind::ReturnToBasePosko => {
                // Memicu kiriman supply baru di pinggir jalan aspal saat pulang dari ekspedisi
                ext.road_supply_available = true;
                *active_world = ActiveWorld::Chapter1;
                p_tf.translation = Vec3::new(0.0, terrain_height_at(0.0, 14.0) + 0.08, 14.0);
                mission.status_hint =
                    "Kembali ke Pos Sektor IV! Cek SMS & pinggir Jalan Aspal untuk kiriman supply baru."
                        .to_string();
                pending_start.target = Some(PendingStartTarget::Chapter1Return);
                pending_start.elapsed = 0.0;
                *phase = GamePhase::Loading;
                spawn_loading_screen_ui(&mut commands);
            }
            ExtendedInteractableKind::W3HouseNote(idx) => {
                item.done = true;
                ext.w3_houses_searched = (ext.w3_houses_searched + 1).min(4);
                doc_overlay.open_document(
                    "CATATAN SESEPUH DUKUH SELA",
                    &format!("Rumah Panggung #{} • Desa Kosong", idx + 1),
                    "\"Tahun 1984 warga Dukuh Sela sepakat pindah setelah tugu batas di utara retak. Sebelum pergi, sesepuh menitipkan peta batas dan kunci jalur menara pada petugas hutan pertama.\"",
                    false,
                );
                ext.status_hint = format!(
                    "Catatan Dukuh Sela terkumpul ({}/4 rumah). Periksa Balai Desa untuk menyetel Radio AM.",
                    ext.w3_houses_searched
                );
            }
            ExtendedInteractableKind::W3HallLantern => {
                ext.w3_hall_lantern_lit = true;
                ext.status_hint =
                    "Lentera Balai Desa menyala! Sekarang setel frekuensi Radio AM Tabung di meja."
                        .to_string();
            }
            ExtendedInteractableKind::W3AmRadio => {
                if !ext.w3_hall_lantern_lit {
                    ext.status_hint =
                        "Terlalu gelap di Balai Desa. Nyalakan Lentera Darurat Balai Desa dulu."
                            .to_string();
                    return;
                }
                ext.w3_radio_tuned_steps = (ext.w3_radio_tuned_steps + 1).min(3);
                if ext.w3_radio_tuned_steps < 3 {
                    ext.status_hint = format!(
                        "Memutar frekuensi Radio AM ({}/3)... sinyal suara Pak Darma mulai terdengar di balik statis.",
                        ext.w3_radio_tuned_steps
                    );
                } else {
                    ext.road_supply_available = true;
                    doc_overlay.open_document(
                        "SIARAN DARURAT RADIO AM DUKUH SELA",
                        "Frekuensi 1040 kHz • Sinyal Terkunci",
                        "[Statis tebal... suara HT Pak Darma terputus-putus]\n\n\"...kalau ada yang dengar di Dukuh Sela, saya naik ke Menara Pantau Api! Gerbang tebing digembok—kembali ke Pos Sektor IV, ambil pemotong gembok dan papan jembatan dari peti supply di jalan aspal!\"",
                        true,
                    );
                    ext.status_hint =
                        "Lokasi Pak Darma terdeteksi di Menara Api! Pulang ke Pos Sektor IV untuk ambil Pemotong Gembok & Papan Jembatan di Jalan Aspal."
                            .to_string();
                }
            }
            ExtendedInteractableKind::W3CliffGateToWorld4 => {
                if ext.w3_radio_tuned_steps < 3 {
                    ext.status_hint =
                        "Setel Radio AM di Balai Desa (3 tahap) terlebih dahulu untuk mengetahui rute Menara."
                            .to_string();
                } else if !ext.has_bolt_cutter_rope {
                    ext.status_hint =
                        "Gerbang tebing digembok rantai tebal! Kembali ke Base (Pos Sektor IV) dan ambil Supply Jalan Aspal untuk Pemotong Gembok."
                            .to_string();
                } else {
                    *active_world = ActiveWorld::World4MenaraApi;
                    let y = extended_world_walkable_height(0.0, -30.0, ActiveWorld::World4MenaraApi)
                        + 0.08;
                    p_tf.translation = Vec3::new(0.0, y, -30.0);
                    pending_start.target = Some(PendingStartTarget::World4Transition);
                    pending_start.elapsed = 0.0;
                    *phase = GamePhase::Loading;
                    spawn_loading_screen_ui(&mut commands);
                }
            }
            ExtendedInteractableKind::W4BridgePlank(_) => {
                if !ext.has_bridge_planks {
                    ext.status_hint =
                        "Butuh Papan & Tali Jembatan dari Supply Jalan Aspal di Base Pos Sektor IV!"
                            .to_string();
                    return;
                }
                item.done = true;
                ext.w4_bridge_planks_fixed = (ext.w4_bridge_planks_fixed + 1).min(3);
                ext.status_hint = format!(
                    "Papan jembatan gantung diperbaiki ({}/3).",
                    ext.w4_bridge_planks_fixed
                );
            }
            ExtendedInteractableKind::W4TowerCable(_) => {
                item.done = true;
                ext.w4_tower_cables_fixed = (ext.w4_tower_cables_fixed + 1).min(2);
                ext.status_hint = format!(
                    "Kabel antena Menara Pantau tersambung ({}/2).",
                    ext.w4_tower_cables_fixed
                );
            }
            ExtendedInteractableKind::W4AntennaDish => {
                if ext.w4_tower_cables_fixed < 2 {
                    ext.status_hint =
                        "Sambungkan dulu 2 kotak kabel antena di dek menara sebelum kalibrasi!"
                            .to_string();
                    return;
                }
                ext.w4_antenna_calibrated_steps = (ext.w4_antenna_calibrated_steps + 1).min(3);
                if ext.w4_antenna_calibrated_steps < 3 {
                    mission.horror_tension = (mission.horror_tension + 0.15).min(1.0);
                    ext.status_hint = format!(
                        "Mengkalibrasi piringan pemancar SOS ({}/3)... kabut naik dan suara panggilan palsu bergema dari bawah menara!",
                        ext.w4_antenna_calibrated_steps
                    );
                } else {
                    ext.status_hint =
                        "Sinyal 4-bar terkunci penuh! Ambil & putar Kaset Rekaman Ke-2 Pak Darma di kabin puncak."
                            .to_string();
                }
            }
            ExtendedInteractableKind::W4DarmaTape2 => {
                if ext.w4_antenna_calibrated_steps < 3 {
                    ext.status_hint =
                        "Kalibrasi pemancar SOS (3 tahap) terlebih dahulu agar daya pemutar kaset kabin menyala."
                            .to_string();
                    return;
                }
                ext.w4_tape2_collected = true;
                ext.road_supply_available = true;
                doc_overlay.open_document(
                    "KASET REKAMAN KE-2 PAK DARMA",
                    "▶ MEMUTAR REKAMAN • KABIN MENARA PANTAU API",
                    "[Deru angin kencang di kabin kaca...]\n\n\"Para pembalak bukan cuma menebang pohon—mereka memecah Patok Induk di Gua Petilasan dan mengangkut tiga potong batunya. Saya turun ke sungai bawah tanah. Bawa lampu kerja portabel dari supply Pos Sektor IV, lalu susul saya ke Gua Petilasan!\"",
                    true,
                );
                ext.status_hint =
                    "Kaset Ke-2 didengar! Pulang ke Base untuk ambil Lampu Kerja Portabel atau turun langsung ke World 5."
                        .to_string();
            }
            ExtendedInteractableKind::W4TrailToWorld5 => {
                if !ext.w4_tape2_collected {
                    ext.status_hint =
                        "Selesaikan kalibrasi menara dan putar Kaset Ke-2 Pak Darma terlebih dahulu."
                            .to_string();
                } else {
                    *active_world = ActiveWorld::World5PetilasanGua;
                    let y = extended_world_walkable_height(
                        0.0,
                        -30.0,
                        ActiveWorld::World5PetilasanGua,
                    ) + 0.08;
                    p_tf.translation = Vec3::new(0.0, y, -30.0);
                    pending_start.target = Some(PendingStartTarget::World5Transition);
                    pending_start.elapsed = 0.0;
                    *phase = GamePhase::Loading;
                    spawn_loading_screen_ui(&mut commands);
                }
            }
            ExtendedInteractableKind::W5CaveLamp(_) => {
                if !ext.has_portable_lamp {
                    ext.status_hint =
                        "Butuh Lampu Kerja Portabel dari Supply Jalan Aspal di Pos Sektor IV!"
                            .to_string();
                    return;
                }
                item.done = true;
                ext.w5_cave_lamps_placed = (ext.w5_cave_lamps_placed + 1).min(3);
                commands.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.86, 0.56),
                        intensity: 4_200.0,
                        range: 16.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(tf.translation + Vec3::Y * 0.9),
                    WorldExtendedEntity,
                ));
                ext.status_hint = format!(
                    "Lampu kerja portabel terpasang ({}/3) menerangi percabangan gua.",
                    ext.w5_cave_lamps_placed
                );
            }
            ExtendedInteractableKind::W5PatokFragment(_) => {
                item.done = true;
                ext.w5_fragments_found = (ext.w5_fragments_found + 1).min(3);
                ext.status_hint = format!(
                    "Fragmen Batu Patok ditemukan ({}/3). Periksa Patok Induk di ujung gua!",
                    ext.w5_fragments_found
                );
            }
            ExtendedInteractableKind::W5PatokInduk => {
                if !ext.w5_patok_inspected {
                    ext.w5_patok_inspected = true;
                    doc_overlay.open_document(
                        "UKIRAN PATOK INDUK TERBELAH",
                        "Gua Petilasan Batu • Sungai Bawah Tanah",
                        "Tiga rongga fragmen batu memiliki ukiran aksara Jawa kuno yang tidak boleh dipasang terbalik.\n\nFoto ukiran tersimpan di HP! Kembali ke Pos Sektor IV (Base Hub) dan cocokkan di Papan Arsip Ekspedisi untuk mengetahui urutan pemasangan yang benar.",
                        false,
                    );
                    ext.status_hint =
                        "Foto ukiran tersimpan! Kembali ke Base (Pos Sektor IV) untuk mencocokkan urutan segel di Papan Arsip."
                            .to_string();
                } else if ext.w5_fragments_found < 3 {
                    ext.status_hint = format!(
                        "Kumpulkan dulu 3 Fragmen Batu Patok ({}/3) di sepanjang gua.",
                        ext.w5_fragments_found
                    );
                } else if !ext.archive_seal_order_decoded {
                    ext.status_hint =
                        "Urutan pemasangan belum diketahui! Kembali ke Pos Sektor IV dan periksa Papan Arsip Ekspedisi dulu."
                            .to_string();
                } else {
                    ext.w5_patok_restored = true;
                    let _ = spawn_audio(
                        &mut commands,
                        &game_assets,
                        "jumpscare_stinger",
                        PlaybackSettings::DESPAWN,
                        None,
                    );
                    ext.status_hint =
                        "Patok Induk dipulihkan! Jalan batu menuju Puncak Wono Peteng (World 6) kini terbuka!"
                            .to_string();
                }
            }
            ExtendedInteractableKind::W5AscentToWorld6 => {
                if !ext.w5_patok_restored {
                    ext.status_hint =
                        "Pulihkan dulu Patok Induk di ujung gua sebelum mendaki ke Puncak Wono Peteng."
                            .to_string();
                } else {
                    *active_world = ActiveWorld::World6PuncakSura;
                    let y = extended_world_walkable_height(
                        0.0,
                        -30.0,
                        ActiveWorld::World6PuncakSura,
                    ) + 0.08;
                    p_tf.translation = Vec3::new(0.0, y, -30.0);
                    pending_start.target = Some(PendingStartTarget::World6Transition);
                    pending_start.elapsed = 0.0;
                    *phase = GamePhase::Loading;
                    spawn_loading_screen_ui(&mut commands);
                }
            }
            ExtendedInteractableKind::W6BoundaryLantern(_) => {
                item.done = true;
                ext.w6_lanterns_lit = (ext.w6_lanterns_lit + 1).min(3);
                commands.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.72, 0.34),
                        intensity: 5_200.0,
                        range: 18.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(tf.translation + Vec3::Y * 1.1),
                    WorldExtendedEntity,
                ));
                ext.status_hint = format!(
                    "Lentera Batas Purnama menyala ({}/3). Kabut di sekitar punden mulai surut!",
                    ext.w6_lanterns_lit
                );
            }
            ExtendedInteractableKind::W6PakDarmaPunden => {
                if ext.w6_lanterns_lit < 3 {
                    ext.status_hint = format!(
                        "Nyalakan dulu 3 Lentera Batas Purnama ({}/3) agar suara tiruan tidak menipu di punden!",
                        ext.w6_lanterns_lit
                    );
                    return;
                }
                ext.w6_darma_found = true;
                doc_overlay.open_document(
                    "PERTEMUAN DI PUNDEN PURNAMA SURA",
                    "World 6 • Pak Darma Ditemukan",
                    "\"Bima... kamu benar-benar datang sampai ke puncak dan memulihkan Patok Induk,\" ucap Pak Darma sambil menahan luka di bahunya.\n\n\"Fajar sebentar lagi terbit. Jangan pernah menoleh bila ada yang memanggil nama kita dari belakang—mari menuju Gerbang Fajar di utara punden!\"",
                    false,
                );
                ext.status_hint =
                    "Pak Darma bersama Anda! Menuju Gerbang Fajar di utara punden untuk menyelesaikan cerita."
                        .to_string();
            }
            ExtendedInteractableKind::W6FinalizeEnding => {
                if !ext.w6_darma_found {
                    ext.status_hint =
                        "Nyalakan 3 Lentera Batas dan hampiri Pak Darma di tengah punden dulu."
                            .to_string();
                    return;
                }
                // Penentuan 3 Ending berdasarkan kepatuhan pantangan sepanjang 6 World
                let (ending_id, title, sub, body) = if mission.night_calls_answered == 0
                    && ext.w5_patok_restored
                    && mission.back_door_locked
                {
                    (
                        1u8,
                        "ENDING 1: SELAMAT & TERJAGA (GOOD ENDING)",
                        "Malam Purnama Sura Berakhir • Fajar di Jalan Aspal",
                        "Patok Induk Wono Peteng kembali utuh dan Anda mematuhi seluruh pantangan shift malam tanpa sekali pun menyahuti panggilan gelap.\n\nSaat sinar matahari pertama menembus kabut, Anda dan Pak Darma berhasil keluar bersama menuju Jalan Aspal Pos Sektor IV. Hutan kembali tenang di balik garis batasnya.",
                    )
                } else if mission.night_calls_answered <= 2 && ext.w5_patok_restored {
                    (
                        2u8,
                        "ENDING 2: PENGGANTI PENJAGA (FOLKLORE TWIST)",
                        "Perjanjian Batas Wono Peteng",
                        "Pak Darma berhasil keluar selamat menuju jalan aspal, tetapi karena Anda sempat menyahuti panggilan malam di hutan, gema nama Anda telah terikat pada garis batas.\n\nSaat fajar menyingsing, pintu Pos Sektor IV menutup perlahan—kini giliran Bima menjadi penjaga abadi Sektor IV.",
                    )
                } else {
                    (
                        3u8,
                        "ENDING 3: TERJEBAK KABUT (BAD ENDING)",
                        "Shift Baru Menanti Pengganti",
                        "Terlalu banyak pantangan yang dilanggar sepanjang 6 wilayah. Kabut tebal kembali menelan Punden Purnama sebelum fajar tiba.\n\nKeesokan paginya, sebuah peti supply baru diletakkan di pinggir jalan aspal—menunggu petugas pengganti berikutnya menerima SMS penugasan ke Pos Sektor IV.",
                    )
                };
                ext.w6_ending_reached = Some(ending_id);
                doc_overlay.open_document(title, sub, body, false);
                ext.status_hint = format!("{title} — Terima kasih telah menamatkan Wono Peteng!");
            }
        }
    }
}
