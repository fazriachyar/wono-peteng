use bevy::ecs::system::SystemParam;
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
        app.init_resource::<WorldExtendedMeshCache>().add_systems(
            Update,
            (
                despawn_world_extended_on_switch,
                spawn_world_extended.run_if(is_extended_world_active),
                update_base_hub_supply_and_expedition.run_if(is_ch1_base_active),
                update_extended_world_interactions.run_if(is_extended_world_active),
                animate_village_doors.run_if(is_extended_world_active),
                update_extended_atmosphere.run_if(is_extended_world_active),
                debug_world_travel_shortcuts,
            )
                .run_if(crate::game_has_started),
        );
    }
}

/// Cache handle mesh per World 3–6 agar seluruh mesh dibersihkan dari Assets<Mesh> saat pindah world (zero memory leak).
#[derive(Resource, Default)]
pub struct WorldExtendedMeshCache {
    pub handles: Vec<Handle<Mesh>>,
}

impl WorldExtendedMeshCache {
    pub fn add(&mut self, meshes: &mut Assets<Mesh>, mesh: impl Into<Mesh>) -> Handle<Mesh> {
        let handle = meshes.add(mesh);
        self.handles.push(handle.clone());
        handle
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

/// Ketinggian permukaan jalan/jembatan/dek menara untuk World 1–6 (didelegasikan ke modul masing-masing world).
pub fn extended_world_walkable_height(x: f32, z: f32, world: ActiveWorld) -> f32 {
    match world {
        ActiveWorld::World3DukuhSela => crate::world_ch3::walkable_height(x, z),
        ActiveWorld::World4MenaraApi => crate::world_ch4::walkable_height(x, z),
        ActiveWorld::World5PetilasanGua => crate::world_ch5::walkable_height(x, z),
        ActiveWorld::World6PuncakSura => crate::world_ch6::walkable_height(x, z),
        ActiveWorld::Chapter2 => ch2_terrain_height_at(x, z),
        ActiveWorld::Chapter1 => terrain_height_at(x, z),
    }
}

#[derive(Component)]
struct ExtendedSpawnedWorld(ActiveWorld);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExtendedInteractableKind {
    // World 3 — Desa Kosong Dukuh Sela
    W3HouseNote(u8),
    W3HouseDoor(u8),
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
pub(crate) struct ExtendedInteractable {
    pub(crate) kind: ExtendedInteractableKind,
    pub(crate) done: bool,
}

/// Pintu kayu rumah desa World 3 yang dapat dibuka-tutup secara halus pada engselnya.
#[derive(Component)]
pub(crate) struct VillageDoor {
    pub(crate) is_open: bool,
    pub(crate) current_angle: f32,
    pub(crate) base_yaw: f32,
    pub(crate) open_sign: f32,
    pub(crate) hinge_pos: Vec3,
    pub(crate) door_width: f32,
    pub(crate) closed_half_extents: Vec3,
}

fn despawn_world_extended_on_switch(
    mut commands: Commands,
    active_world: Option<Res<ActiveWorld>>,
    phase: Res<GamePhase>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut mesh_cache: ResMut<WorldExtendedMeshCache>,
    ext_q: Query<Entity, With<WorldExtendedEntity>>,
    tag_q: Query<&ExtendedSpawnedWorld>,
) {
    if ext_q.is_empty() && mesh_cache.handles.is_empty() {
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
        if let Some(ref mut mesh_assets) = meshes {
            for handle in mesh_cache.handles.drain(..) {
                mesh_assets.remove(&handle);
            }
        } else {
            mesh_cache.handles.clear();
        }
    }
}

/// Spawn box ber-UV dunia (tiling presisi tanpa tekstur melar) dan terdaftar di mesh cache.
pub(crate) fn spawn_ext_box(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut WorldExtendedMeshCache,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
    collider: bool,
) -> Entity {
    let mesh = mesh_cache.add(meshes, build_world_uv_box_mesh(size, 1.4));
    let mut ec = commands.spawn((
        Mesh3d(mesh),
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

/// 4 variasi spesies pohon hutan Indonesia (dibangun dari shared mesh palette agar performa super lancar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeVariant {
    /// Pohon Jati / Rimba tropis tinggi dengan cabang & 3 gugus kanopi lebar.
    JatiRimba,
    /// Pohon Pinus / Cemara gunung bertingkat kerucut (khas lereng pegunungan Jawa).
    PinusGunung,
    /// Pohon Beringin tua berbatang tebal dengan akar banir menancap kuat & tajuk rimbun.
    BeringinTua,
    /// Pohon kering/mati meranggas dengan ranting patah (menambah atmosfer horor realistis).
    PohonMati,
}

/// Palette mesh pohon yang dibuat SEKALI per World lalu di-share ke puluhan pohon (hemat VRAM & GPU instancing-friendly).
pub(crate) struct SharedTreeMeshes {
    pub(crate) trunk_unit: Handle<Mesh>,
    pub(crate) branch_unit: Handle<Mesh>,
    pub(crate) pine_cone: Handle<Mesh>,
    pub(crate) canopy_lobe: Handle<Mesh>,
    pub(crate) root_buttress: Handle<Mesh>,
}

impl SharedTreeMeshes {
    pub(crate) fn new(meshes: &mut Assets<Mesh>, mesh_cache: &mut WorldExtendedMeshCache) -> Self {
        Self {
            trunk_unit: mesh_cache.add(meshes, Cylinder::new(0.24, 1.0)),
            branch_unit: mesh_cache.add(meshes, Cylinder::new(0.11, 1.0)),
            pine_cone: mesh_cache.add(meshes, Cone::new(1.0, 1.0)),
            canopy_lobe: mesh_cache.add(meshes, Sphere::new(1.0)),
            root_buttress: mesh_cache.add(meshes, Cone::new(0.45, 1.4)),
        }
    }
}

/// Mengambil ketinggian tanah minimum dari 5 titik di sekitar pangkal pohon agar tidak pernah melayang di lereng miring.
pub(crate) fn grounded_tree_y(x: f32, z: f32, height_fn: impl Fn(f32, f32) -> f32) -> f32 {
    let r = 0.65_f32;
    height_fn(x, z)
        .min(height_fn(x - r, z))
        .min(height_fn(x + r, z))
        .min(height_fn(x, z - r))
        .min(height_fn(x, z + r))
}

/// Spawn satu pohon grounded sesuai variasi spesies dengan pangkal batang ditanam 0.85 m ke bawah tanah.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_grounded_tree_variant(
    commands: &mut Commands,
    palette: &SharedTreeMeshes,
    mats: &GameMaterials,
    variant: TreeVariant,
    tx: f32,
    min_ground_y: f32,
    tz: f32,
    trunk_height: f32,
    yaw: f32,
) {
    let embed = 0.85_f32;
    let total_h = trunk_height + embed;
    let rot_y = Quat::from_rotation_y(yaw);

    match variant {
        TreeVariant::JatiRimba => {
            // Batang utama tegak sedikit miring alami
            let lean = Quat::from_euler(EulerRot::YXZ, yaw, 0.03, -0.02);
            commands.spawn((
                Mesh3d(palette.trunk_unit.clone()),
                MeshMaterial3d(mats.tree_bark.clone()),
                Transform::from_xyz(tx, min_ground_y + total_h * 0.5 - embed, tz)
                    .with_rotation(lean)
                    .with_scale(Vec3::new(1.05, total_h, 1.05)),
                WallCollider {
                    half_extents: Vec3::new(0.28, total_h * 0.5, 0.28),
                },
                WorldExtendedEntity,
            ));
            // 2 dahan samping
            for (side, pitch, h_frac) in [(-1.0_f32, 0.58_f32, 0.72_f32), (1.0_f32, -0.52_f32, 0.80_f32)] {
                let off = rot_y * Vec3::new(side * 0.65, trunk_height * h_frac, 0.15);
                commands.spawn((
                    Mesh3d(palette.branch_unit.clone()),
                    MeshMaterial3d(mats.tree_bark.clone()),
                    Transform::from_xyz(tx + off.x, min_ground_y + off.y, tz + off.z)
                        .with_rotation(rot_y * Quat::from_rotation_z(pitch))
                        .with_scale(Vec3::new(0.85, 2.2, 0.85)),
                    WorldExtendedEntity,
                ));
            }
            // 3 gugus kanopi daun asimetris lebar
            let r = (trunk_height * 0.34).clamp(1.7, 2.9);
            for (local_off, sc) in [
                (Vec3::new(0.0, trunk_height + r * 0.18, 0.0), Vec3::new(r * 1.18, r * 0.68, r * 1.12)),
                (Vec3::new(r * 0.48, trunk_height + r * 0.02, -r * 0.28), Vec3::new(r * 0.82, r * 0.56, r * 0.82)),
                (Vec3::new(-r * 0.36, trunk_height + r * 0.58, r * 0.22), Vec3::new(r * 0.76, r * 0.60, r * 0.76)),
            ] {
                let w_off = rot_y * local_off;
                commands.spawn((
                    Mesh3d(palette.canopy_lobe.clone()),
                    MeshMaterial3d(mats.forest_leaf.clone()),
                    Transform::from_xyz(tx + w_off.x, min_ground_y + w_off.y, tz + w_off.z)
                        .with_scale(sc),
                    WorldExtendedEntity,
                ));
            }
        }
        TreeVariant::PinusGunung => {
            // Batang cemara/pinus lurus
            commands.spawn((
                Mesh3d(palette.trunk_unit.clone()),
                MeshMaterial3d(mats.tree_bark.clone()),
                Transform::from_xyz(tx, min_ground_y + total_h * 0.5 - embed, tz)
                    .with_scale(Vec3::new(0.88, total_h, 0.88)),
                WallCollider {
                    half_extents: Vec3::new(0.24, total_h * 0.5, 0.24),
                },
                WorldExtendedEntity,
            ));
            // 4 tingkat kerucut daun cemara bertingkat makin tirus ke puncak
            let tiers: [(f32, f32, f32); 4] = [
                (0.46, 2.35, 2.55),
                (0.66, 1.90, 2.35),
                (0.84, 1.42, 2.15),
                (1.00, 0.92, 1.85),
            ];
            for (h_frac, rad, cone_h) in tiers {
                commands.spawn((
                    Mesh3d(palette.pine_cone.clone()),
                    MeshMaterial3d(mats.forest_leaf.clone()),
                    Transform::from_xyz(tx, min_ground_y + trunk_height * h_frac + cone_h * 0.35, tz)
                        .with_rotation(rot_y)
                        .with_scale(Vec3::new(rad, cone_h, rad)),
                    WorldExtendedEntity,
                ));
            }
        }
        TreeVariant::BeringinTua => {
            // Batang tebal beringin tua
            commands.spawn((
                Mesh3d(palette.trunk_unit.clone()),
                MeshMaterial3d(mats.tree_bark.clone()),
                Transform::from_xyz(tx, min_ground_y + total_h * 0.5 - embed, tz)
                    .with_scale(Vec3::new(1.75, total_h, 1.75)),
                WallCollider {
                    half_extents: Vec3::new(0.46, total_h * 0.5, 0.46),
                },
                WorldExtendedEntity,
            ));
            // 3 akar banir besar menancap kuat ke tanah di sekeliling pangkal
            for k in 0..3 {
                let ang = yaw + (k as f32) * (std::f32::consts::TAU / 3.0);
                let rx = tx + ang.cos() * 0.52;
                let rz = tz + ang.sin() * 0.52;
                commands.spawn((
                    Mesh3d(palette.root_buttress.clone()),
                    MeshMaterial3d(mats.tree_bark.clone()),
                    Transform::from_xyz(rx, min_ground_y + 0.25, rz)
                        .with_rotation(Quat::from_rotation_y(-ang) * Quat::from_rotation_z(0.28)),
                    WorldExtendedEntity,
                ));
            }
            // Tajuk rimbun sangat lebar (3 gugus besar)
            let r = (trunk_height * 0.42).clamp(2.2, 3.6);
            for (local_off, sc) in [
                (Vec3::new(0.0, trunk_height + r * 0.12, 0.0), Vec3::new(r * 1.35, r * 0.62, r * 1.30)),
                (Vec3::new(r * 0.55, trunk_height - r * 0.05, r * 0.30), Vec3::new(r * 0.90, r * 0.55, r * 0.88)),
                (Vec3::new(-r * 0.52, trunk_height - r * 0.02, -r * 0.32), Vec3::new(r * 0.88, r * 0.52, r * 0.92)),
            ] {
                let w_off = rot_y * local_off;
                commands.spawn((
                    Mesh3d(palette.canopy_lobe.clone()),
                    MeshMaterial3d(mats.forest_leaf.clone()),
                    Transform::from_xyz(tx + w_off.x, min_ground_y + w_off.y, tz + w_off.z)
                        .with_scale(sc),
                    WorldExtendedEntity,
                ));
            }
        }
        TreeVariant::PohonMati => {
            // Batang tua miring kering tanpa daun
            let lean = Quat::from_euler(EulerRot::YXZ, yaw, 0.09, -0.07);
            commands.spawn((
                Mesh3d(palette.trunk_unit.clone()),
                MeshMaterial3d(mats.tree_bark.clone()),
                Transform::from_xyz(tx, min_ground_y + total_h * 0.5 - embed, tz)
                    .with_rotation(lean)
                    .with_scale(Vec3::new(0.95, total_h * 0.92, 0.95)),
                WallCollider {
                    half_extents: Vec3::new(0.26, total_h * 0.46, 0.26),
                },
                WorldExtendedEntity,
            ));
            // 3 ranting patah kering menjulur dramatis
            for (side, z_off, pitch, h_frac, len) in [
                (-1.0_f32, 0.15_f32, 0.72_f32, 0.62_f32, 2.4_f32),
                (1.0_f32, -0.20_f32, -0.64_f32, 0.74_f32, 2.1_f32),
                (-0.4_f32, -0.35_f32, 0.42_f32, 0.86_f32, 1.7_f32),
            ] {
                let off = rot_y * Vec3::new(side * 0.72, trunk_height * h_frac, z_off);
                commands.spawn((
                    Mesh3d(palette.branch_unit.clone()),
                    MeshMaterial3d(mats.tree_bark.clone()),
                    Transform::from_xyz(tx + off.x, min_ground_y + off.y, tz + off.z)
                        .with_rotation(rot_y * Quat::from_rotation_z(pitch))
                        .with_scale(Vec3::new(0.75, len, 0.75)),
                    WorldExtendedEntity,
                ));
            }
        }
    }
}

/// Sistem animasi halus ayunan engsel pintu rumah kayu desa World 3 + toggle collider otomatis saat terbuka/tertutup.
fn animate_village_doors(
    time: Res<Time>,
    mut door_q: Query<(&mut VillageDoor, &mut Transform, &mut WallCollider)>,
) {
    let dt = time.delta_secs().clamp(0.0, 0.05);
    for (mut door, mut tf, mut collider) in &mut door_q {
        let target = if door.is_open {
            door.open_sign * 1.48
        } else {
            0.0
        };
        let diff = target - door.current_angle;
        if diff.abs() > 0.002 {
            door.current_angle += diff * (dt * 7.5).min(1.0);
        } else {
            door.current_angle = target;
        }
        let total_yaw = door.base_yaw + door.current_angle;
        let rot = Quat::from_rotation_y(total_yaw);
        let center_offset = rot * Vec3::new(door.door_width * 0.5, 0.0, 0.0);
        tf.translation = door.hinge_pos + center_offset;
        tf.rotation = rot;
        // Nonaktifkan collider ketika pintu terbuka lebar agar pemain bebas keluar-masuk
        if door.current_angle.abs() > 0.75 {
            collider.half_extents = Vec3::ZERO;
        } else {
            collider.half_extents = door.closed_half_extents;
        }
    }
}

fn spawn_return_gate(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut WorldExtendedMeshCache,
    mats: &GameMaterials,
    pos: Vec3,
) {
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_wood_aged.clone(),
        pos + Vec3::new(-1.5, 1.3, 0.0),
        Vec3::new(0.24, 2.6, 0.24),
        true,
    );
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_wood_aged.clone(),
        pos + Vec3::new(1.5, 1.3, 0.0),
        Vec3::new(0.24, 2.6, 0.24),
        true,
    );
    spawn_ext_box(
        commands,
        meshes,
        mesh_cache,
        mats.village_wood_aged.clone(),
        pos + Vec3::new(0.0, 2.55, 0.0),
        Vec3::new(3.4, 0.28, 0.22),
        false,
    );
    let sign_mesh = mesh_cache.add(meshes, build_world_uv_box_mesh(Vec3::new(1.3, 0.44, 0.14), 1.0));
    commands.spawn((
        Mesh3d(sign_mesh),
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
    mut mesh_cache: ResMut<WorldExtendedMeshCache>,
    mats: Res<GameMaterials>,
    existing: Query<(), With<WorldExtendedEntity>>,
) {
    if !existing.is_empty() {
        return;
    }

    let world = *active_world;
    commands.spawn((ExtendedSpawnedWorld(world), WorldExtendedEntity));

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

    // Gerbang kembali ke Base (Pos Sektor IV) di selatan setiap World (mengikuti heightmap)
    let return_pos = Vec3::new(0.0, extended_world_walkable_height(0.0, -34.0, world), -34.0);
    spawn_return_gate(&mut commands, &mut meshes, &mut mesh_cache, &mats, return_pos);

    match world {
        ActiveWorld::World3DukuhSela => {
            crate::world_ch3::spawn_world_ch3(&mut commands, &mut meshes, &mut mesh_cache, &mats);
        }
        ActiveWorld::World4MenaraApi => {
            crate::world_ch4::spawn_world_ch4(&mut commands, &mut meshes, &mut mesh_cache, &mats);
        }
        ActiveWorld::World5PetilasanGua => {
            crate::world_ch5::spawn_world_ch5(&mut commands, &mut meshes, &mut mesh_cache, &mats);
        }
        ActiveWorld::World6PuncakSura => {
            crate::world_ch6::spawn_world_ch6(&mut commands, &mut meshes, &mut mesh_cache, &mats);
        }
        _ => {}
    }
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
    inter_q: Query<
        'w,
        's,
        (&'static Transform, &'static mut ExtendedInteractable, Option<&'static mut VillageDoor>),
        Without<PlayerRoot>,
    >,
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

    for (tf, mut item, mut maybe_door) in &mut q.inter_q {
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
            ExtendedInteractableKind::W3HouseDoor(_) => {
                if maybe_door.as_ref().is_some_and(|d| d.is_open) {
                    "Tutup Pintu Rumah Kayu"
                } else {
                    "Buka Pintu Rumah Kayu"
                }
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
            ExtendedInteractableKind::W3HouseDoor(_) => {
                if let Some(ref mut door) = maybe_door {
                    door.is_open = !door.is_open;
                    let _ = spawn_audio(
                        &mut commands,
                        &game_assets,
                        "door_creak",
                        PlaybackSettings::DESPAWN,
                        None,
                    );
                }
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


#[derive(Default)]
struct DebugTravelState {
    enabled: bool,
}

#[derive(SystemParam)]
struct DebugTravelParams<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    phase: ResMut<'w, GamePhase>,
    active_world: ResMut<'w, ActiveWorld>,
    pending_start: ResMut<'w, PendingGameStart>,
    mission: ResMut<'w, MissionState>,
    ch2: ResMut<'w, Ch2MissionState>,
    ext: ResMut<'w, ExtendedStoryState>,
    cycle: Option<ResMut<'w, DayNightCycle>>,
    player_q: Query<'w, 's, &'static mut Transform, With<PlayerRoot>>,
}

/// Mode Debugging khusus testing lintas World (aktif di debug maupun release via tombol F9).
/// F9: Toggle Debug Mode | F10: Unlock semua World & alat ekspedisi | F1-F6: Teleport World 1-6 | F7: Toggle Siang/00:05 WIB
fn debug_world_travel_shortcuts(
    mut commands: Commands,
    mut p: DebugTravelParams,
    mut dbg: Local<DebugTravelState>,
) {
    if *p.phase != GamePhase::Playing {
        return;
    }

    if p.keys.just_pressed(KeyCode::F9) {
        dbg.enabled = !dbg.enabled;
        let msg = if dbg.enabled {
            "[DEBUG ON] F10: Unlock Semua World & Alat | F1-F6: Teleport World 1-6 | F7: Siang/00:05 WIB"
        } else {
            "[DEBUG OFF] Mode debugging dinonaktifkan."
        };
        p.mission.status_hint = msg.to_string();
        p.ext.status_hint = msg.to_string();
        return;
    }

    if !dbg.enabled {
        return;
    }

    // F10: Unlock seluruh syarat perjalanan lintas World, alat ekspedisi, & pulihkan HP
    if p.keys.just_pressed(KeyCode::F10) {
        p.mission.health = 100.0;
        p.mission.hunger = 100.0;
        p.mission.arrived_at_post = true;
        p.mission.generator_running = true;
        p.mission.house_lights_on = true;
        p.mission.returned_to_post = true;
        p.mission.day3_fuel_refilled = true;
        p.mission.day3_lines_repaired = 2;
        p.mission.day3_sos_received = true;
        if let Some(ref mut c) = p.cycle {
            if c.day_number < 3 {
                c.day_number = 3;
            }
        }
        p.ch2.camp_clue_found = true;
        p.ch2.badge_clue_found = true;
        p.ch2.log_book_found = true;
        p.ext.road_supply_available = true;
        p.ext.has_machete = true;
        p.ext.has_repeater_battery = true;
        p.ext.has_bolt_cutter_rope = true;
        p.ext.has_bridge_planks = true;
        p.ext.has_portable_lamp = true;
        p.ext.archive_seal_order_decoded = true;
        p.ext.ch2_repeater_powered = true;
        p.ext.w3_radio_tuned_steps = 3;
        p.ext.w4_tape2_collected = true;
        p.ext.w5_patok_restored = true;
        let msg = "[DEBUG] Semua World (1-6), gerbang, alat ekspedisi, & HP 100% telah dibuka! Tekan F1-F6 untuk teleport.";
        p.mission.status_hint = msg.to_string();
        p.ext.status_hint = msg.to_string();
        return;
    }

    // F7: Toggle Siang (09:00 WIB) <-> Tengah Malam (00:05 WIB)
    if p.keys.just_pressed(KeyCode::F7) {
        if let Some(ref mut c) = p.cycle {
            if c.is_daytime() {
                c.hour_of_day = 0.08;
                p.mission.is_daytime = false;
                p.mission.chapter_time_minutes = 5;
                p.mission.status_hint = "[DEBUG] Waktu diubah ke 00:05 WIB (Tengah Malam).".to_string();
            } else {
                c.hour_of_day = 9.0;
                p.mission.is_daytime = true;
                p.mission.chapter_time_minutes = 9 * 60;
                p.mission.status_hint = "[DEBUG] Waktu diubah ke 09:00 WIB (Pagi Cerah).".to_string();
            }
        }
        return;
    }

    // F1-F6: Teleport langsung antar World 1-6
    let dest = if p.keys.just_pressed(KeyCode::F1) {
        Some((
            ActiveWorld::Chapter1,
            PendingStartTarget::Chapter1Return,
            Vec3::new(0.0, terrain_height_at(0.0, 14.0) + 0.08, 14.0),
            "[DEBUG] Teleport ke World 1: Pos Sektor IV (Base Hub).",
        ))
    } else if p.keys.just_pressed(KeyCode::F2) {
        Some((
            ActiveWorld::Chapter2,
            PendingStartTarget::Chapter2Transition,
            Vec3::new(0.0, ch2_terrain_height_at(0.0, -36.0) + 0.08, -36.0),
            "[DEBUG] Teleport ke World 2: Hutan Larangan & Mulut Gua.",
        ))
    } else if p.keys.just_pressed(KeyCode::F3) {
        Some((
            ActiveWorld::World3DukuhSela,
            PendingStartTarget::World3Transition,
            Vec3::new(
                0.0,
                extended_world_walkable_height(0.0, -30.0, ActiveWorld::World3DukuhSela) + 0.08,
                -30.0,
            ),
            "[DEBUG] Teleport ke World 3: Desa Kosong Dukuh Sela.",
        ))
    } else if p.keys.just_pressed(KeyCode::F4) {
        Some((
            ActiveWorld::World4MenaraApi,
            PendingStartTarget::World4Transition,
            Vec3::new(
                0.0,
                extended_world_walkable_height(0.0, -30.0, ActiveWorld::World4MenaraApi) + 0.08,
                -30.0,
            ),
            "[DEBUG] Teleport ke World 4: Menara Pantau Api & Lembah Kabut.",
        ))
    } else if p.keys.just_pressed(KeyCode::F5) {
        Some((
            ActiveWorld::World5PetilasanGua,
            PendingStartTarget::World5Transition,
            Vec3::new(
                0.0,
                extended_world_walkable_height(0.0, -30.0, ActiveWorld::World5PetilasanGua) + 0.08,
                -30.0,
            ),
            "[DEBUG] Teleport ke World 5: Petilasan Batu & Sungai Bawah Tanah.",
        ))
    } else if p.keys.just_pressed(KeyCode::F6) {
        Some((
            ActiveWorld::World6PuncakSura,
            PendingStartTarget::World6Transition,
            Vec3::new(
                0.0,
                extended_world_walkable_height(0.0, -30.0, ActiveWorld::World6PuncakSura) + 0.08,
                -30.0,
            ),
            "[DEBUG] Teleport ke World 6: Puncak Wono Peteng (Malam Purnama Sura).",
        ))
    } else {
        None
    };

    if let Some((target_world, pending_tgt, spawn_pos, hint)) = dest {
        *p.active_world = target_world;
        if let Ok(mut tf) = p.player_q.single_mut() {
            tf.translation = spawn_pos;
        }
        p.mission.status_hint = hint.to_string();
        p.ext.status_hint = hint.to_string();
        p.pending_start.target = Some(pending_tgt);
        p.pending_start.elapsed = 0.0;
        *p.phase = GamePhase::Loading;
        spawn_loading_screen_ui(&mut commands);
    }
}
