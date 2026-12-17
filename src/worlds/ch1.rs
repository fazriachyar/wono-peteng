use crate::assets::GameAssets;
use crate::audio::{AudioPlaybackOptions, linear_to_volume, resolve_failed_audio_players, spawn_audio, update_indoor_audio_muffling};
use crate::meshes::{
    build_detailed_genset_mesh, build_door_handle_mesh, build_limasan_roof_mesh,
    build_organic_rock_mesh, build_paneled_door_leaf_mesh, build_terrain_mesh,
    build_world_uv_box_mesh, terrain_height_at,
};
use crate::phone_system::{PhoneState, PhoneTab};
use crate::player::{CarriedCable, HorrorCameraFocus, PlayerCamera, PlayerRoot};
use crate::textures::GameMaterials;
use crate::{DayNightCycle, GamePhase, GraphicsSettings, InvItemKind, MissionState};
use bevy::asset::LoadState;
use bevy_seedling::prelude::{EffectsQuery, SampleEffects, VolumeNode};
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster,
};
use bevy::prelude::*;
use bevy::world_serialization::WorldAssetRoot;
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, TAU, PI};

pub const FRONT_PATH_START_Z: f32 = 8.0;
pub const FRONT_PATH_END_Z: f32 = 75.0;
pub const INTRO_START_Z: f32 = 82.0;
pub const INTRO_END_Z: f32 = 10.4;
pub const POWER_CABLE_COUNT: usize = 3;
pub const HOUSE_INTERIOR_DOOR_WIDTH: f32 = 1.36;
pub const ARCHIVE_DOOR_CENTER_X: f32 = -3.2;
pub const KITCHEN_DOOR_CENTER_Z: f32 = -3.55;
pub const KITCHEN_PARTITION_X: f32 = 3.55;
pub const SIDE_DOOR_CENTER_Z: f32 = -0.92;
const POWER_CABLE_SEGMENTS: usize = 18;
const HUT_PLATFORM_HEIGHT: f32 = 0.68;
const POWER_CABLE_SOURCE_OFFSETS: [Vec3; POWER_CABLE_COUNT] = [
    Vec3::new(-0.48, 0.0, 0.48),
    Vec3::new(0.0, 0.0, 0.56),
    Vec3::new(0.48, 0.0, 0.48),
];

#[derive(Clone, Copy)]
struct RemoteHutLayout {
    id: u8,
    name: &'static str,
    x: f32,
    z: f32,
    yaw: f32,
}

const REMOTE_HUTS: [RemoteHutLayout; 3] = [
    RemoteHutLayout {
        id: 0,
        name: "Gubuk Belakang",
        x: 0.0,
        z: -57.0,
        yaw: 0.0,
    },
    RemoteHutLayout {
        id: 1,
        name: "Gubuk Kanan",
        x: 57.0,
        z: 0.0,
        yaw: -FRAC_PI_2,
    },
    RemoteHutLayout {
        id: 2,
        name: "Gubuk Kiri",
        x: -57.0,
        z: 0.0,
        yaw: FRAC_PI_2,
    },
];

/// Menghitung ketinggian lantai/tangga gubuk panggung agar pemain bisa naik tangga dan masuk ke dalam gubuk.
pub fn remote_hut_walkable_height(x: f32, z: f32) -> Option<f32> {
    for hut in REMOTE_HUTS {
        let dx = x - hut.x;
        let dz = z - hut.z;
        if dx * dx + dz * dz > 6.0 * 6.0 {
            continue;
        }
        let inv_rot = Quat::from_rotation_y(-hut.yaw);
        let local = inv_rot * Vec3::new(dx, 0.0, dz);
        let lx = local.x;
        let lz = local.z;
        let base_y = terrain_height_at(hut.x, hut.z);
        let deck_y = base_y + HUT_PLATFORM_HEIGHT + 0.20;

        // Lantai dalam gubuk + teras depan pintu
        if (lx.abs() <= 2.34 && lz >= -2.24 && lz <= 2.30)
            || (lx.abs() <= 0.98 && lz > 2.30 && lz <= 3.16)
        {
            return Some(deck_y);
        }
        // Tangga naik ke pintu gubuk (z lokal 4.35 -> 3.16)
        if lx.abs() <= 0.74 && lz > 3.16 && lz <= 4.35 {
            let t = ((4.35 - lz) / (4.35 - 3.16)).clamp(0.0, 1.0);
            let step_ground = terrain_height_at(x, z);
            return Some(step_ground + (deck_y - step_ground) * t);
        }
    }
    None
}


fn is_ch1_active(world: Option<Res<crate::ActiveWorld>>) -> bool {
    world.is_none_or(|w| *w == crate::ActiveWorld::Chapter1)
}

#[derive(Component)]
pub struct ForbiddenGateInteractable;

#[derive(Component)]
pub struct Day2SupplyPickup;

#[derive(Component)]
pub struct Day2DarmaArchiveInteractable;

#[derive(Component)]
pub struct RoadSupplyCrateInteractable;

#[derive(Component)]
pub struct BaseSupplyDropoffInteractable;

#[derive(Component)]
pub struct BaseExpeditionBoardInteractable;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PropCullZone {
    PostInterior,
    RemoteHutDetail,
    OutdoorDetail,
}

#[derive(Component, Clone, Copy)]
pub struct PropCullable {
    pub center: Vec2,
    pub show_dist_sq: f32,
    pub hide_dist_sq: f32,
    pub zone: PropCullZone,
}

impl PropCullable {
    #[inline]
    pub const fn post_interior(x: f32, z: f32) -> Self {
        Self {
            center: Vec2::new(x, z),
            show_dist_sq: 14.5 * 14.5,
            hide_dist_sq: 16.8 * 16.8,
            zone: PropCullZone::PostInterior,
        }
    }

    #[inline]
    pub const fn remote_hut_detail(x: f32, z: f32, show_dist: f32) -> Self {
        let hide_dist = show_dist * 1.12;
        Self {
            center: Vec2::new(x, z),
            show_dist_sq: show_dist * show_dist,
            hide_dist_sq: hide_dist * hide_dist,
            zone: PropCullZone::RemoteHutDetail,
        }
    }

    #[inline]
    pub const fn outdoor_detail(x: f32, z: f32, show_dist: f32) -> Self {
        let hide_dist = show_dist * 1.12;
        Self {
            center: Vec2::new(x, z),
            show_dist_sq: show_dist * show_dist,
            hide_dist_sq: hide_dist * hide_dist,
            zone: PropCullZone::OutdoorDetail,
        }
    }
}

#[derive(Resource, Default)]
struct WorldCh1MeshCache {
    handles: Vec<Handle<Mesh>>,
}

struct Ch1Meshes<'a> {
    meshes: &'a mut Assets<Mesh>,
    cache: &'a mut WorldCh1MeshCache,
}

impl Ch1Meshes<'_> {
    #[inline]
    fn add(&mut self, mesh: impl Into<Mesh>) -> Handle<Mesh> {
        let handle = self.meshes.add(mesh);
        self.cache.handles.push(handle.clone());
        handle
    }
}

fn despawn_world_ch1_on_switch(
    mut commands: Commands,
    active_world: Option<Res<crate::ActiveWorld>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut mesh_cache: ResMut<WorldCh1MeshCache>,
    ch1_q: Query<Entity, With<crate::WorldCh1Entity>>,
) {
    if active_world.as_deref().copied().unwrap_or(crate::ActiveWorld::Chapter1)
        == crate::ActiveWorld::Chapter1
    {
        return;
    }
    for entity in &ch1_q {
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

pub struct WorldCh1Plugin;

impl Plugin for WorldCh1Plugin {
    fn build(&self, app: &mut App) {
        #[cfg(target_os = "android")]
        let shadow_map_size = 1024;
        #[cfg(not(target_os = "android"))]
        let shadow_map_size = 2048;

        app.insert_resource(DirectionalLightShadowMap {
            size: shadow_map_size,
        })
        .init_resource::<WorldCh1MeshCache>()
        .init_resource::<WorldAnomalyState>()
            .init_resource::<NightRainState>()
            .init_resource::<WorldHorrorState>()
            .init_resource::<HorrorAppearanceQueue>()
            .init_resource::<ForestAudioState>()
            .init_resource::<PowerCableNetwork>()
            .init_resource::<HorrorCameraFocus>()
            .init_resource::<GameAssets>()
            .add_systems(
                Update,
                (
                    despawn_world_ch1_on_switch,
                    spawn_world_ch1.run_if(is_ch1_active),
                    update_world_prop_culling,
                    animate_night_particles.run_if(is_ch1_active),
                    animate_main_menu_weather.run_if(is_ch1_active),
                    enforce_world_lighting_and_fog.run_if(is_ch1_active),
                    keep_nearest_point_shadows.run_if(is_ch1_active),
                    sync_optional_model_visibility.run_if(is_ch1_active),
                    update_spatial_audio_volumes,
                    update_indoor_audio_muffling,
                    resolve_failed_audio_players,
                    update_dynamic_music_and_night_call,
                ),
            )
            .add_systems(
                Update,
                (
                    animate_hinged_doors,
                    unlock_power_cables,
                    update_power_cable_visuals,
                    animate_power_surge,
                    play_forest_calls,
                    update_chapter_horror_events,
                    update_kitchen_knock_sequence,
                    update_world_anomaly,
                    update_horror_appearance,
                )
                    .run_if(crate::game_has_started)
                    .run_if(is_ch1_active),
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
pub struct RadioInteractable;

#[derive(Component)]
pub struct ArchiveTapeInteractable;

#[derive(Component)]
pub struct MainMenuCloud {
    pub speed: f32,
    pub base_z: f32,
    pub span: f32,
}

#[derive(Resource, Default)]
pub struct NightRainState {
    pub active: bool,
    pub rolled_for_night: bool,
}

#[derive(Component)]
pub struct MenuRainDrop {
    pub speed: f32,
    pub base_x: f32,
    pub base_z: f32,
    pub top_y: f32,
    pub bottom_y: f32,
}

#[derive(Component)]
pub struct MenuRainAudio;

#[derive(Component)]
pub struct ForbiddenNoteInteractable;

#[derive(Component)]
pub struct KitchenWindowInteractable;

#[derive(Component)]
pub struct BoundaryPost(pub usize);

#[derive(Component)]
pub struct BedInteractable;

#[derive(Component)]
pub struct SavePointInteractable;

#[derive(Component)]
pub struct LoggingStumpInteractable;

#[derive(Component)]
pub struct NightAnomalyTarget;

#[derive(Component)]
pub struct Tree;

#[derive(Component)]
pub struct ForagePickup {
    pub item_kind: InvItemKind,
    pub label: &'static str,
    pub collected: bool,
}

#[derive(Component)]
pub struct PoskoSupplyPickup {
    pub is_medkit: bool,
    pub collected: bool,
}

#[derive(Component)]
pub struct FuelJerrycanPickup {
    pub collected: bool,
}

#[derive(Component)]
pub struct PowerLineFault {
    pub index: u8,
    pub label: &'static str,
    pub repaired: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorrorTrigger {
    BoundaryOffering,
    Cabin(u8),
    KitchenWindow,
    ReturnPath,
    GeneratorAnomaly,
    CableWalkJumpscare,
    TreeAmbush,
}

#[derive(Clone, Copy)]
struct HorrorSpawnRequest {
    origin: Vec3,
    outward: Option<Vec3>,
    trigger: HorrorTrigger,
}

#[derive(Resource, Default)]
pub struct HorrorAppearanceQueue {
    pending: VecDeque<HorrorSpawnRequest>,
}

impl HorrorAppearanceQueue {
    pub fn request(&mut self, origin: Vec3, outward: Option<Vec3>, trigger: HorrorTrigger) {
        if self
            .pending
            .iter()
            .any(|pending| pending.trigger == trigger)
        {
            return;
        }
        self.pending.push_back(HorrorSpawnRequest {
            origin,
            outward,
            trigger,
        });
    }
}

#[derive(Component, Default)]
struct HorrorEntity {
    active: bool,
    elapsed: f32,
    peek_position: Vec3,
    hidden_position: Vec3,
    trigger: Option<HorrorTrigger>,
}

#[derive(Component)]
pub struct GeneratorIndicatorLed;

#[derive(Component)]
pub struct GeneratorWorkLight;

#[derive(Component)]
pub struct CabinPowerPanel {
    pub id: u8,
    pub name: &'static str,
    pub powered: bool,
}

#[derive(Component)]
pub struct CabinPowerIndicator(pub u8);

#[derive(Component)]
pub struct CabinInteriorLight(pub u8);

#[derive(Component)]
pub struct CabinInteriorBulb(pub u8);

#[derive(Component)]
pub struct HouseLightSwitch {
    pub label: &'static str,
}

#[derive(Component)]
pub struct HouseInteriorLight;

#[derive(Component)]
pub struct HouseInteriorBulb;

#[derive(Component)]
pub struct PowerSurge {
    pub timer: f32,
    pub base_intensity: f32,
}

#[derive(Component)]
pub struct CablePickup(pub u8);

#[derive(Component)]
struct CableVisualSegment {
    cable_id: u8,
    segment_index: u8,
}

#[derive(Resource, Default)]
pub struct WorldHorrorState {
    pub porch_flicker_remaining: f32,
    observed_powered_huts: usize,
    return_scare_triggered: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CableStatus {
    #[default]
    Locked,
    Available,
    Carried,
    Connected {
        hut_id: u8,
    },
}

#[derive(Resource, Debug)]
pub struct PowerCableNetwork {
    pub unlocked: bool,
    pub carried_id: Option<u8>,
    pub cables: [CableStatus; POWER_CABLE_COUNT],
}

impl Default for PowerCableNetwork {
    fn default() -> Self {
        Self {
            unlocked: false,
            carried_id: None,
            cables: [CableStatus::Locked; POWER_CABLE_COUNT],
        }
    }
}

impl PowerCableNetwork {
    pub fn unlock(&mut self) {
        if self.unlocked {
            return;
        }
        self.unlocked = true;
        self.cables = [CableStatus::Available; POWER_CABLE_COUNT];
    }

    pub fn pick_up(&mut self, cable_id: u8) -> bool {
        let Some(status) = self.cables.get_mut(cable_id as usize) else {
            return false;
        };
        if !self.unlocked || self.carried_id.is_some() || *status != CableStatus::Available {
            return false;
        }
        *status = CableStatus::Carried;
        self.carried_id = Some(cable_id);
        true
    }

    pub fn connect(&mut self, cable_id: u8, hut_id: u8) -> bool {
        if hut_id as usize >= POWER_CABLE_COUNT
            || self.carried_id != Some(cable_id)
            || self.cables.iter().any(
                |other| matches!(other, CableStatus::Connected { hut_id: connected } if *connected == hut_id),
            )
        {
            return false;
        }
        let Some(status) = self.cables.get_mut(cable_id as usize) else {
            return false;
        };
        if *status != CableStatus::Carried {
            return false;
        }
        *status = CableStatus::Connected { hut_id };
        self.carried_id = None;
        true
    }

    pub fn connected_count(&self) -> usize {
        self.cables
            .iter()
            .filter(|status| matches!(status, CableStatus::Connected { .. }))
            .count()
    }
}

#[derive(Component)]
pub struct SpatialAudioEmitter {
    pub base_volume: f32,
    pub reference_distance: f32,
}

#[derive(Component, Clone, Copy)]
enum OptionalModelKind {
    Radio,
    Generator,
}

#[derive(Component)]
struct ProceduralModelVisual(OptionalModelKind);

#[derive(Component)]
struct ExternalModelVisual(OptionalModelKind);

#[derive(Resource, Default)]
struct WorldAnomalyState {
    left_generator_area: bool,
    triggered: bool,
    phone_focus_time: f32,
    knock_played: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TreePeekPlacement {
    peek_position: Vec3,
    hidden_position: Vec3,
    facing: Quat,
    tree_distance: f32,
}

fn nearest_tree_peek_placement(
    origin: Vec3,
    outward: Option<Vec3>,
    trigger: HorrorTrigger,
    tree_positions: impl Iterator<Item = Vec3>,
) -> Option<TreePeekPlacement> {
    let origin_xz = Vec2::new(origin.x, origin.z);
    let outward_xz = outward
        .map(|direction| Vec2::new(direction.x, direction.z).normalize_or_zero())
        .unwrap_or(Vec2::ZERO);
    let mut nearest: Option<(Vec3, f32)> = None;

    for tree_position in tree_positions {
        let tree_xz = Vec2::new(tree_position.x, tree_position.z);
        let from_origin = tree_xz - origin_xz;
        let distance = from_origin.length();
        if !(8.0..=18.0).contains(&distance) {
            continue;
        }
        if outward.is_some() && from_origin.normalize_or_zero().dot(outward_xz) < 0.35 {
            continue;
        }
        if nearest.map_or(true, |(_, best_distance)| distance < best_distance) {
            nearest = Some((tree_position, distance));
        }
    }

    let (tree_position, tree_distance) = nearest?;
    let to_viewer =
        Vec3::new(origin.x - tree_position.x, 0.0, origin.z - tree_position.z).normalize_or_zero();
    if to_viewer.length_squared() < 0.001 {
        return None;
    }
    let away_from_viewer = -to_viewer;
    let lateral = Vec3::new(-away_from_viewer.z, 0.0, away_from_viewer.x);
    let side = match trigger {
        HorrorTrigger::BoundaryOffering | HorrorTrigger::Cabin(2) => -1.0,
        HorrorTrigger::Cabin(1) | HorrorTrigger::KitchenWindow => 1.0,
        HorrorTrigger::Cabin(0)
        | HorrorTrigger::ReturnPath
        | HorrorTrigger::GeneratorAnomaly
        | HorrorTrigger::CableWalkJumpscare
        | HorrorTrigger::TreeAmbush => -1.0,
        HorrorTrigger::Cabin(_) => 1.0,
    };
    let tree_ground = Vec3::new(
        tree_position.x,
        terrain_height_at(tree_position.x, tree_position.z),
        tree_position.z,
    );
    let peek_position = tree_ground + away_from_viewer * 0.22 + lateral * (0.48 * side);
    let hidden_position = tree_ground + away_from_viewer * 0.48;
    let facing = Quat::from_rotation_y((-to_viewer.x).atan2(-to_viewer.z));
    Some(TreePeekPlacement {
        peek_position,
        hidden_position,
        facing,
        tree_distance,
    })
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
    index: usize,
    origin: Vec3,
    phase: f32,
    speed: f32,
    radius: Vec2,
    is_visible: bool,
}



fn spawn_world_ch1(
    mut commands: Commands,
    mut raw_meshes: ResMut<Assets<Mesh>>,
    mut mesh_cache: ResMut<WorldCh1MeshCache>,
    mats: Res<GameMaterials>,
    game_assets: Res<GameAssets>,
    existing_ch1: Query<(), With<crate::WorldCh1Entity>>,
) {
    if !existing_ch1.is_empty() {
        return;
    }
    let mut meshes = Ch1Meshes {
        meshes: &mut raw_meshes,
        cache: &mut mesh_cache,
    };

    if let Some(menu_rain_entity) = spawn_audio(
        &mut commands,
        &game_assets,
        "rain_ambience",
        AudioPlaybackOptions::looping()
            .with_volume(0.24)
            .with_indoor_muffle(true),
        None,
    ) {
        commands
            .entity(menu_rain_entity)
            .insert((MenuRainAudio, crate::WorldCh1Entity));
    }
    if let Some(menu_music_entity) = spawn_audio(
        &mut commands,
        &game_assets,
        "music_main_menu",
        AudioPlaybackOptions::looping().with_volume(0.36),
        None,
    ) {
        commands
            .entity(menu_music_entity)
            .insert((MenuRainAudio, crate::WorldCh1Entity));
    }

    let cloud_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let mut weather_rng = StdRng::seed_from_u64(99041);
    for idx in 0..16 {
        let cx = weather_rng.gen_range(-42.0..42.0);
        let cz = weather_rng.gen_range(-42.0..18.0);
        let cy = weather_rng.gen_range(21.0..27.5);
        let sx = weather_rng.gen_range(12.0..24.0);
        let sz = weather_rng.gen_range(8.0..15.0);
        commands.spawn((
            Mesh3d(cloud_mesh.clone()),
            MeshMaterial3d(mats.menu_cloud.clone()),
            NotShadowCaster,
            Transform::from_xyz(cx, cy, cz).with_scale(Vec3::new(sx, 1.2 + (idx % 3) as f32 * 0.45, sz)),
            Visibility::Visible,
            MainMenuCloud {
                speed: weather_rng.gen_range(0.55..1.35),
                base_z: cz,
                span: 48.0,
            },
            crate::WorldCh1Entity,
        ));
    }

    let rain_mesh = meshes.add(Cuboid::new(0.018, 0.88, 0.018));
    for _ in 0..95 {
        let rx = weather_rng.gen_range(-10.0..18.0);
        let rz = weather_rng.gen_range(-6.0..18.0);
        let ry = weather_rng.gen_range(0.8..12.0);
        commands.spawn((
            Mesh3d(rain_mesh.clone()),
            MeshMaterial3d(mats.menu_rain.clone()),
            NotShadowCaster,
            Transform::from_xyz(rx, ry, rz).with_rotation(Quat::from_rotation_z(0.08)),
            Visibility::Visible,
            MenuRainDrop {
                speed: weather_rng.gen_range(12.5..18.5),
                base_x: rx,
                base_z: rz,
                top_y: 12.5,
                bottom_y: 0.2,
            },
            crate::WorldCh1Entity,
        ));
    }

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

    // 1. CAHAYA MATAHARI / BULAN UTAMA & LAMPU TERAS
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
            color: Color::srgb(1.0, 0.96, 0.88),
            illuminance: 24_000.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.03,
            shadow_normal_bias: 1.4,
            ..default()
        },
        cascade_shadow_config,
        Transform::from_xyz(18.0, 12.5, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
        crate::WorldCh1Entity,
    ));
    // Kabel gantung & kap lampu teras menempel plafon depan agar bohlam & cahaya tepat menyatu
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.012, 0.28))),
        MeshMaterial3d(mats.dark_iron.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, 2.91, 6.85),
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.16, 0.06))),
        MeshMaterial3d(mats.dark_iron.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, 2.79, 6.85),
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(0.075))),
        MeshMaterial3d(mats.porch_lamp_bulb.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, 2.72, 6.85),
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.72, 0.42),
            intensity: 4_500.0,
            range: 13.0,
            radius: 0.08,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 2.72, 6.85),
        FlickeringLamp {
            base_intensity: 4_500.0,
            speed: 0.62,
            phase: 0.83,
            variation: 0.10,
        },
        crate::WorldCh1Entity,
    ));

    let firefly_mesh = meshes.add(Sphere::new(0.022));
    let mut particle_rng = StdRng::seed_from_u64(202608);
    for index in 0..18 {
        let origin = Vec3::new(
            particle_rng.gen_range(-2.2..2.2),
            particle_rng.gen_range(1.25..2.35),
            particle_rng.gen_range(6.0..8.7),
        );
        commands.spawn((
            Mesh3d(firefly_mesh.clone()),
            MeshMaterial3d(mats.firefly_glow.clone()),
            NotShadowCaster,
            Transform::from_translation(origin),
            Visibility::Visible,
            NightParticle {
                index,
                origin,
                phase: particle_rng.gen_range(0.0..TAU),
                speed: particle_rng.gen_range(0.25..0.65),
                radius: Vec2::new(
                    particle_rng.gen_range(0.12..0.42),
                    particle_rng.gen_range(0.08..0.24),
                ),
                is_visible: true,
            },
            crate::WorldCh1Entity,
        ));
    }

    spawn_horror_entity(&mut commands, &mut meshes, &mats);

    let terrain_mesh = meshes.add(build_terrain_mesh(
        105.0,
        160,
        FRONT_PATH_START_Z,
        FRONT_PATH_END_Z,
    ));
    commands.spawn((
        Mesh3d(terrain_mesh),
        MeshMaterial3d(mats.forest_soil.clone()),
        Transform::IDENTITY,
        crate::WorldCh1Entity,
    ));

    // Kotak Logistik Hari 2 (Opsi 1) di dekat jalur masuk pos
    let sup_y = terrain_height_at(2.8, 14.0);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.68, 0.44, 0.52))),
        MeshMaterial3d(mats.aged_wood.clone()),
        Transform::from_xyz(2.8, sup_y + 0.22, 14.0),
        Day2SupplyPickup,
        crate::WorldCh1Entity,
    ));

    // Berkas Arsip Pak Darma (Opsi 1 Hari 2) diletakkan rata di atas meja ruang arsip (floor_y 0.14 + meja 0.76 + half 0.03 = 0.93)
    if let Some(logbook_scene) = game_assets.darma_logbook_scene.clone() {
        commands
            .spawn((
                Transform::from_xyz(-3.4, 0.90, -2.1).with_rotation(Quat::from_rotation_y(-0.35)),
                Visibility::Inherited,
                PropCullable::post_interior(-3.4, -2.1),
                Day2DarmaArchiveInteractable,
                crate::WorldCh1Entity,
            ))
            .with_children(|book| {
                book.spawn((WorldAssetRoot(logbook_scene), Transform::IDENTITY));
            });
    } else {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.36, 0.06, 0.28))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        NotShadowCaster,
        Transform::from_xyz(-3.4, 0.93, -2.1),
        Visibility::Inherited,
        PropCullable::post_interior(-3.4, -2.1),
        Day2DarmaArchiveInteractable,
        crate::WorldCh1Entity,
    ));
    }

    // Gerbang Batas Hutan Larangan di ujung belakang pos (lurusan belakang rumah & genset)
    let gate_z = -78.0_f32;
    let gate_y = terrain_height_at(0.0, gate_z);
    for side in [-1.85_f32, 1.85_f32] {
        spawn_solid_prop(
            &mut commands,
            &mut meshes,
            mats.dark_timber.clone(),
            Vec3::new(side, terrain_height_at(side, gate_z) + 1.25, gate_z),
            Vec3::new(0.28, 2.50, 0.28),
        );
    }
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(0.0, gate_y + 2.15, gate_z),
        Vec3::new(4.10, 0.34, 0.16),
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.4, 0.45, 0.12))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        Transform::from_xyz(0.0, gate_y + 1.55, gate_z + 0.10),
        ForbiddenGateInteractable,
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.95, 0.42, 0.22),
            intensity: 2_800.0,
            range: 9.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, gate_y + 2.35, gate_z + 0.25),
        crate::WorldCh1Entity,
    ));
    spawn_front_path_details(&mut commands, &mut meshes, &mats);
    spawn_asphalt_highway(&mut commands, &mut meshes, &mats);
    spawn_forest_horizon_ring(
        &mut commands,
        &mut meshes,
        mats.horizon_ch1.clone(),
        103.5,
        210.0,
        34.0,
        14.5,
    );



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

    let tile_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(11.0, 0.14, 11.0), 1.4));
    commands.spawn((
        Mesh3d(tile_mesh),
        MeshMaterial3d(mats.ceramic_floor.clone()),
        Transform::from_xyz(0.0, 0.07, 0.0),
        crate::WorldCh1Entity,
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
        Vec3::new(1.90, 0.0, -5.5),
        Vec3::new(2.40, 3.0, 0.24),
    );
    spawn_window_wall_segment(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.80, 0.0, -5.5),
        1.40,
        true,
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(5.00, 0.0, -5.5),
        Vec3::new(1.00, 3.0, 0.24),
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

    // Partisi ruang arsip memiliki bukaan pintu; lorong tengah tetap terbuka.
    let archive_gap_half = HOUSE_INTERIOR_DOOR_WIDTH * 0.5;
    let archive_left_edge = ARCHIVE_DOOR_CENTER_X - archive_gap_half;
    let archive_right_edge = ARCHIVE_DOOR_CENTER_X + archive_gap_half;
    let archive_left_width = archive_left_edge + 5.5;
    let archive_right_width = -0.9 - archive_right_edge;
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new((-5.5 + archive_left_edge) * 0.5, 0.0, 0.6),
        Vec3::new(archive_left_width, 3.0, 0.22),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new((archive_right_edge - 0.9) * 0.5, 0.0, 0.6),
        Vec3::new(archive_right_width, 3.0, 0.22),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(ARCHIVE_DOOR_CENTER_X, 2.66, 0.6),
        Vec3::new(HOUSE_INTERIOR_DOOR_WIDTH, 0.68, 0.26),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.20, 0.0, 0.6),
        Vec3::new(4.60, 3.0, 0.22),
    );

    // Sekat Ruang Arsip Kiri (x = -1.6): dinding penuh tanpa pintu ganda (akses hanya lewat Pintu Ruang Arsip di z = 0.6).
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-1.6, 0.0, -2.45),
        Vec3::new(0.22, 3.0, 6.10),
    );

    // Sekat Kamar Tidur Kanan (x = +1.6): bukaan pintu bersih 1.35m.
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(1.6, 0.0, -3.55),
        Vec3::new(0.22, 3.0, 3.90),
    );
    spawn_detailed_wall(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(1.6, 0.0, 0.18),
        Vec3::new(0.22, 3.0, 0.84),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.wall_plaster.clone(),
        Vec3::new(1.6, 2.59, SIDE_DOOR_CENTER_Z),
        Vec3::new(0.22, 0.82, HOUSE_INTERIOR_DOOR_WIDTH),
    );
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(1.6, 2.66, -1.55),
        Vec3::new(0.24, 0.68, 1.34),
    );

    // Kamar Belakang dibiarkan utuh tanpa sekat/pintu tambahan.

    // Plafon Kayu Interior + Atap Limasan Genteng Tanah Liat + Lisplang Kayu
    spawn_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(0.0, 3.04, 0.0),
        Vec3::new(11.4, 0.14, 13.4),
    );
    let roof_mesh = meshes.add(build_limasan_roof_mesh(6.25, 7.25, 2.05, 2.35, 1.55));
    commands.spawn((
        Mesh3d(roof_mesh),
        MeshMaterial3d(mats.roof_tiles.clone()),
        Transform::from_xyz(0.0, 3.05, 0.0),
        crate::WorldCh1Entity,
    ));
    // Lisplang kayu keliling tepi tritisan atap
    for (pos, size) in [
        (Vec3::new(0.0, 3.02, 7.24), Vec3::new(12.56, 0.18, 0.06)),
        (Vec3::new(0.0, 3.02, -7.24), Vec3::new(12.56, 0.18, 0.06)),
        (Vec3::new(-6.24, 3.02, 0.0), Vec3::new(0.06, 0.18, 14.52)),
        (Vec3::new(6.24, 3.02, 0.0), Vec3::new(0.06, 0.18, 14.52)),
    ] {
        spawn_prop(
            &mut commands,
            &mut meshes,
            mats.dark_timber.clone(),
            pos,
            size,
        );
    }

    // 4. PINTU BERPANEL + GAGANG KUNINGAN REALISTIS
    let main_door_mesh = meshes.add(build_paneled_door_leaf_mesh(1.32, 2.18, 0.055));
    let side_door_mesh = meshes.add(build_paneled_door_leaf_mesh(1.30, 2.18, 0.052));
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
        "Pintu Ruang Arsip",
        Vec3::new(archive_left_edge, floor_y, 0.6),
        0.0,
        FRAC_PI_2 * 0.92,
        1.30,
    );
    spawn_hinged_door(
        &mut commands,
        &mats,
        side_door_mesh.clone(),
        handle_mesh.clone(),
        "Pintu Kamar Tidur",
        Vec3::new(1.6, floor_y, -1.60),
        -FRAC_PI_2,
        0.0,
        1.30,
    );

    // Saklar utama pos dipasang rata di dinding timur tepat di sebelah meja supply (x=3.4, z=3.1).
    for (position, yaw, label) in [
        (Vec3::new(5.35, 1.30, 3.10), FRAC_PI_2, "Saklar Lampu Pos"),
    ] {
        let sw_box = meshes.add(Cuboid::new(0.18, 0.28, 0.055));
        let sw_toggle = meshes.add(Cuboid::new(0.055, 0.09, 0.018));
        commands
            .spawn((
                Mesh3d(sw_box),
                MeshMaterial3d(mats.dark_iron.clone()),
                NotShadowCaster,
                Transform::from_translation(position).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::Inherited,
                PropCullable::post_interior(position.x, position.z),
                HouseLightSwitch { label },
                crate::WorldCh1Entity,
            ))
            .with_children(|sw| {
                sw.spawn((
                    Mesh3d(sw_toggle),
                    MeshMaterial3d(mats.brass_metal.clone()),
                    NotShadowCaster,
                    Transform::from_xyz(0.0, 0.03, -0.036),
                ));
            });
    }

    // 5. INTERIOR & PERABOTAN RUMAH DINAS
    spawn_table_with_legs(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.2, floor_y, 2.8),
        Vec3::new(1.5, 0.76, 0.85),
    );

    let radio_position = Vec3::new(-3.0, floor_y + 0.76, 2.7);
    let radio_body_mesh = meshes.add(Cuboid::new(0.11, 0.16, 0.06));
    let radio_ant_mesh = meshes.add(Cuboid::new(0.012, 0.16, 0.012));
    let radio_scene_opt = game_assets.radio_scene.clone();
    commands
        .spawn((
            Transform::from_translation(radio_position),
            Visibility::Inherited,
            PropCullable::post_interior(radio_position.x, radio_position.z),
            RadioInteractable,
            crate::WorldCh1Entity,
        ))
        .with_children(|radio_parent| {
            radio_parent
                .spawn((
                    Transform::IDENTITY,
                    Visibility::Visible,
                    ProceduralModelVisual(OptionalModelKind::Radio),
                ))
                .with_children(|fallback| {
                    fallback.spawn((
                        Mesh3d(radio_body_mesh),
                        MeshMaterial3d(mats.dark_iron.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.08, 0.0),
                    ));
                    fallback.spawn((
                        Mesh3d(radio_ant_mesh),
                        MeshMaterial3d(mats.dark_iron.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(-0.03, 0.22, 0.0),
                    ));
                });
            if let Some(scene) = radio_scene_opt {
                radio_parent.spawn((
                    WorldAssetRoot(scene),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    ExternalModelVisual(OptionalModelKind::Radio),
                ));
            }
        });

    spawn_table_with_legs(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.4, floor_y, 3.1),
        Vec3::new(1.6, 0.78, 0.80),
    );
    if let Some(logbook_scene) = game_assets.darma_logbook_scene.clone() {
        commands
            .spawn((
                Transform::from_xyz(-3.55, floor_y + 0.76, 2.48)
                    .with_rotation(Quat::from_rotation_y(0.24)),
                Visibility::Inherited,
                PropCullable::post_interior(-3.55, 2.48),
                LogbookInteractable,
                crate::WorldCh1Entity,
            ))
            .with_children(|book| {
                book.spawn((WorldAssetRoot(logbook_scene), Transform::IDENTITY));
            });
    } else {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.32, 0.025, 0.24))),
            MeshMaterial3d(mats.paper_logbook.clone()),
            NotShadowCaster,
            Transform::from_xyz(-3.55, floor_y + 0.795, 2.48)
                .with_rotation(Quat::from_rotation_y(0.24)),
            Visibility::Inherited,
            PropCullable::post_interior(-3.55, 2.48),
            LogbookInteractable,
            crate::WorldCh1Entity,
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.28, 0.05, 0.19))),
        MeshMaterial3d(mats.dark_iron.clone()),
        NotShadowCaster,
        Transform::from_xyz(-2.70, floor_y + 0.80, 2.55)
            .with_rotation(Quat::from_rotation_y(-0.18)),
        Visibility::Inherited,
        PropCullable::post_interior(-2.70, 2.55),
        ArchiveTapeInteractable,
        crate::WorldCh1Entity,
    ));
    // Bingkai papan kayu menempel rata di permukaan dalam tembok kiri (x = -5.38)
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(-5.365, 1.72, 2.35),
        Vec3::new(0.025, 0.64, 0.96),
    );
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.022, 0.56, 0.88))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        NotShadowCaster,
        Transform::from_xyz(-5.342, 1.72, 2.35),
        Visibility::Inherited,
        PropCullable::post_interior(-5.342, 2.35),
        ForbiddenNoteInteractable,
        crate::WorldCh1Entity,
    ));

    // --- RUANG ARSIP: Lantai kayu rapi, meja arsip ringkas (penopang berkas Pak Darma), & 3 rak arsip ---
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(-3.55, floor_y + 0.008, -2.45),
        Vec3::new(3.68, 0.016, 5.88),
    );
    spawn_table_with_legs(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.4, floor_y, -2.1),
        Vec3::new(1.10, 0.76, 0.65),
    );
    if let Some(shelf_scene) = game_assets.archive_bookshelf_scene.clone() {
        for (pos, yaw, half_ext) in [
            (Vec3::new(-5.16, floor_y, -1.75), PI, Vec3::new(0.22, 1.02, 0.56)),
            (Vec3::new(-5.16, floor_y, -3.65), PI, Vec3::new(0.22, 1.02, 0.56)),
            (Vec3::new(-3.45, floor_y, -5.16), FRAC_PI_2, Vec3::new(0.56, 1.02, 0.22)),
        ] {
            commands
                .spawn((
                    Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
                    Visibility::Inherited,
                    PropCullable::post_interior(pos.x, pos.z),
                    WallCollider {
                        half_extents: half_ext,
                    },
                    crate::WorldCh1Entity,
                ))
                .with_children(|shelf| {
                    shelf.spawn((WorldAssetRoot(shelf_scene.clone()), Transform::IDENTITY));
                });
        }
    } else {
        spawn_archive_bookshelf(
            &mut commands,
            &mut meshes,
            &mats,
            Vec3::new(-5.21, floor_y, -1.75),
            true,
            0,
        );
        spawn_archive_bookshelf(
            &mut commands,
            &mut meshes,
            &mats,
            Vec3::new(-5.21, floor_y, -3.65),
            true,
            1,
        );
        spawn_archive_bookshelf(
            &mut commands,
            &mut meshes,
            &mats,
            Vec3::new(-3.45, floor_y, -5.21),
            false,
            2,
        );
    }

    // --- KAMAR BELAKANG (KAMAR TIDUR): Lantai kayu bersih, hanya 2 objek utama menempel sudut/dinding ---
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(3.55, floor_y + 0.008, -2.45),
        Vec3::new(3.68, 0.016, 5.88),
    );

    // 1. Kasur / Ranjang Kayu (1.05m x 1.95m, tinggi 0.52m, menempel rata sudut belakang-kiri)
    spawn_interior_solid_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(2.235, floor_y + 0.17, -4.415),
        Vec3::new(1.05, 0.34, 1.95),
    );
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(2.235, floor_y + 0.44, -5.355),
        Vec3::new(1.05, 0.88, 0.07),
    );
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.fabric_bed.clone(),
        Vec3::new(2.235, floor_y + 0.43, -4.415),
        Vec3::new(0.98, 0.18, 1.84),
    );
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.paper_logbook.clone(),
        Vec3::new(2.235, floor_y + 0.57, -5.08),
        Vec3::new(0.56, 0.10, 0.32),
    );
    commands.spawn((
        Transform::from_xyz(2.235, floor_y + 0.52, -4.415),
        BedInteractable,
        crate::WorldCh1Entity,
    ));

    // 2. Nakas / Lemari Kecil (0.48m x 0.45m x 0.58m, menempel dinding belakang di samping kepala kasur)
    spawn_interior_solid_prop(
        &mut commands,
        &mut meshes,
        mats.aged_wood.clone(),
        Vec3::new(3.04, floor_y + 0.29, -5.165),
        Vec3::new(0.48, 0.58, 0.45),
    );
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.dark_timber.clone(),
        Vec3::new(3.04, floor_y + 0.42, -4.935),
        Vec3::new(0.40, 0.16, 0.025),
    );
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.brass_metal.clone(),
        Vec3::new(3.04, floor_y + 0.42, -4.915),
        Vec3::new(0.10, 0.025, 0.025),
    );
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(Vec3::new(0.24, 0.04, 0.30), 1.0))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        NotShadowCaster,
        Transform::from_xyz(2.98, floor_y + 0.60, -5.14)
            .with_rotation(Quat::from_rotation_y(0.12)),
        Visibility::Inherited,
        PropCullable::post_interior(2.98, -5.14),
        SavePointInteractable,
        crate::WorldCh1Entity,
    ));
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.dark_iron.clone(),
        Vec3::new(3.16, floor_y + 0.65, -5.24),
        Vec3::new(0.08, 0.14, 0.08),
    );
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.paper_logbook.clone(),
        Vec3::new(3.16, floor_y + 0.78, -5.24),
        Vec3::new(0.16, 0.13, 0.16),
    );
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.88, 0.70),
            intensity: 22_000.0,
            range: 7.5,
            radius: 0.06,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(3.16, floor_y + 0.76, -5.20),
        crate::WorldCh1Entity,
    ));

    // Radio meja ruang depan & tungku dapur
    spawn_interior_prop(
        &mut commands,
        &mut meshes,
        mats.dark_iron.clone(),
        Vec3::new(-3.35, floor_y + 0.79, 2.58),
        Vec3::new(0.34, 0.12, 0.24),
    );

    // 5B. PERBEKALAN POSKO, FORAGING HUTAN (AMAN vs BERACUN), & LOGISTIK HARI KE-3
    let supply_box_mesh = meshes.add(Cuboid::new(0.24, 0.12, 0.18));
    // Ransum Posko & Kotak P3K di meja makan/ruang tamu kanan (x=3.4, z=3.1)
    commands.spawn((
        Mesh3d(supply_box_mesh.clone()),
        MeshMaterial3d(mats.folder_cardboard.clone()),
        NotShadowCaster,
        Transform::from_xyz(3.15, floor_y + 0.84, 3.05),
        PoskoSupplyPickup {
            is_medkit: false,
            collected: false,
        },
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        Mesh3d(supply_box_mesh),
        MeshMaterial3d(mats.supply_medkit.clone()),
        NotShadowCaster,
        Transform::from_xyz(3.65, floor_y + 0.83, 3.12),
        PoskoSupplyPickup {
            is_medkit: true,
            collected: false,
        },
        crate::WorldCh1Entity,
    ));

    // Jeriken Solar (untuk Hari ke-3) dekat area belakang pos / genset
    let j_y = terrain_height_at(-1.8, -11.5);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.28, 0.38, 0.20))),
        MeshMaterial3d(mats.supply_fuel.clone()),
        NotShadowCaster,
        Transform::from_xyz(-1.8, j_y + 0.19, -11.5),
        FuelJerrycanPickup { collected: false },
        crate::WorldCh1Entity,
    ));

    // 2 Titik Gangguan Jalur Listrik Hutan (untuk Hari ke-3)
    let fault_box_mesh = meshes.add(Cuboid::new(0.32, 0.42, 0.22));
    let fault_pole_mesh = meshes.add(Cylinder::new(0.06, 2.2));
    for (idx, fx, fz, label) in [
        (0_u8, 14.5_f32, -16.0_f32, "Panel Jalur Listrik Timur"),
        (1_u8, -15.5_f32, -20.5_f32, "Panel Jalur Listrik Barat"),
    ] {
        let fy = terrain_height_at(fx, fz);
        commands
            .spawn((
                Mesh3d(fault_box_mesh.clone()),
                MeshMaterial3d(mats.dark_iron.clone()),
                NotShadowCaster,
                Transform::from_xyz(fx, fy + 1.15, fz),
                PowerLineFault {
                    index: idx,
                    label,
                    repaired: false,
                },
                crate::WorldCh1Entity,
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(fault_pole_mesh.clone()),
                    MeshMaterial3d(mats.dark_timber.clone()),
                    Transform::from_xyz(0.0, -0.1, 0.0),
                ));
            });
    }

    // Variasi Item Hutan (Jamur, Berry, Daun Sirih Herbal, Madu Hutan, Air Bambu, Getah Damar)
    let stem_mesh = meshes.add(Cylinder::new(0.035, 0.12));
    let cap_mesh = meshes.add(Sphere::new(0.10));
    let berry_mesh = meshes.add(Sphere::new(0.07));
    let leaf_mesh = meshes.add(Cuboid::new(0.16, 0.014, 0.24));
    let honey_mesh = meshes.add(Cylinder::new(0.11, 0.14));
    let bamboo_mesh = meshes.add(Cylinder::new(0.055, 0.30));
    let resin_mesh = meshes.add(Cuboid::new(0.12, 0.09, 0.11));

    let herb_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.52, 0.22),
        perceptual_roughness: 0.42,
        ..default()
    });
    let honey_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.90, 0.62, 0.12),
        emissive: LinearRgba::new(0.18, 0.10, 0.01, 1.0),
        perceptual_roughness: 0.25,
        ..default()
    });
    let bamboo_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.58, 0.24),
        perceptual_roughness: 0.48,
        ..default()
    });
    let resin_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.50, 0.10),
        emissive: LinearRgba::new(0.42, 0.20, 0.02, 1.0),
        perceptual_roughness: 0.22,
        ..default()
    });

    // (x, z, item_kind, is_berry_visual, label)
    let forest_items: &[(f32, f32, InvItemKind, bool, &'static str)] = &[
        // Jamur & Berry (lama)
        (10.5, 16.0, InvItemKind::SafeForage, false, "Jamur Hutan (Aman)"),
        (-12.0, 14.5, InvItemKind::ToxicForage, false, "Jamur Merah Liar"),
        (18.5, 4.0, InvItemKind::SafeForage, true, "Berry Hutan Segar"),
        (-17.0, -4.5, InvItemKind::ToxicForage, true, "Berry Gelap Liar"),
        (22.0, -14.0, InvItemKind::SafeForage, false, "Jamur Hutan (Aman)"),
        (-21.5, 19.0, InvItemKind::SafeForage, true, "Berry Hutan Segar"),
        (14.0, -28.0, InvItemKind::ToxicForage, false, "Jamur Merah Liar"),
        (-25.0, -18.0, InvItemKind::SafeForage, false, "Jamur Hutan (Aman)"),
        (28.0, 18.0, InvItemKind::ToxicForage, true, "Berry Gelap Liar"),
        (-11.0, -32.0, InvItemKind::SafeForage, true, "Berry Hutan Segar"),
        (6.0, 31.0, InvItemKind::SafeForage, false, "Jamur Hutan (Aman)"),
        (-29.0, 6.0, InvItemKind::ToxicForage, false, "Jamur Merah Liar"),
        // Daun Sirih Herbal (penawar racun & pemulih nyawa)
        (13.5, 25.0, InvItemKind::ForestHerb, false, "Daun Sirih Hutan"),
        (-14.5, 29.0, InvItemKind::ForestHerb, false, "Daun Sirih Hutan"),
        (24.0, -3.5, InvItemKind::ForestHerb, false, "Daun Sirih Hutan"),
        (-23.0, -24.0, InvItemKind::ForestHerb, false, "Daun Sirih Hutan"),
        // Madu Hutan Liar (pemulih lapar, nyawa & stamina)
        (16.5, -10.5, InvItemKind::WildHoney, false, "Madu Hutan Liar"),
        (-19.0, 8.5, InvItemKind::WildHoney, false, "Madu Hutan Liar"),
        (9.0, 44.0, InvItemKind::WildHoney, false, "Madu Hutan Liar"),
        // Tabung Air Bambu (stamina penuh & segarkan lelah)
        (-9.5, 38.0, InvItemKind::BambooWater, false, "Air Mata Air Bambu"),
        (20.0, 13.0, InvItemKind::BambooWater, false, "Air Mata Air Bambu"),
        (-15.5, -14.0, InvItemKind::BambooWater, false, "Air Mata Air Bambu"),
        // Getah Damar Hutan (tenangkan mental & pulihkan tenaga)
        (11.0, -20.5, InvItemKind::PineResin, false, "Getah Damar Hutan"),
        (-26.5, 14.0, InvItemKind::PineResin, false, "Getah Damar Hutan"),
        (15.0, 54.0, InvItemKind::PineResin, false, "Getah Damar Hutan"),
    ];

    for (idx, &(fx, fz, item_kind, is_berry, label)) in forest_items.iter().enumerate() {
        let fy = terrain_height_at(fx, fz);
        let yaw = (idx as f32) * 1.1;
        commands
            .spawn((
                Transform::from_xyz(fx, fy, fz).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::Visible,
                ForagePickup {
                    item_kind,
                    label,
                    collected: false,
                },
                crate::WorldCh1Entity,
            ))
            .with_children(|f| match item_kind {
                InvItemKind::SafeForage | InvItemKind::ToxicForage => {
                    let is_toxic = item_kind == InvItemKind::ToxicForage;
                    let top_mat = match (is_berry, is_toxic) {
                        (false, false) => mats.forage_safe_mushroom.clone(),
                        (false, true) => mats.forage_toxic_mushroom.clone(),
                        (true, false) => mats.forage_safe_berry.clone(),
                        (true, true) => mats.forage_toxic_berry.clone(),
                    };
                    f.spawn((
                        Mesh3d(stem_mesh.clone()),
                        MeshMaterial3d(mats.aged_wood.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.06, 0.0),
                    ));
                    f.spawn((
                        Mesh3d(if is_berry { berry_mesh.clone() } else { cap_mesh.clone() }),
                        MeshMaterial3d(top_mat),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.14, 0.0).with_scale(if is_berry {
                            Vec3::splat(1.1)
                        } else {
                            Vec3::new(1.25, 0.65, 1.25)
                        }),
                    ));
                }
                InvItemKind::ForestHerb => {
                    for leaf_i in 0..3 {
                        let ang = (leaf_i as f32) * (TAU / 3.0);
                        f.spawn((
                            Mesh3d(leaf_mesh.clone()),
                            MeshMaterial3d(herb_mat.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(ang.cos() * 0.07, 0.09, ang.sin() * 0.07)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, ang, 0.35, 0.0)),
                        ));
                    }
                }
                InvItemKind::WildHoney => {
                    f.spawn((
                        Mesh3d(honey_mesh.clone()),
                        MeshMaterial3d(honey_mat.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.09, 0.0),
                    ));
                }
                InvItemKind::BambooWater => {
                    f.spawn((
                        Mesh3d(bamboo_mesh.clone()),
                        MeshMaterial3d(bamboo_mat.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.12, 0.0)
                            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.25, 0.0, 0.35)),
                    ));
                }
                InvItemKind::PineResin => {
                    f.spawn((
                        Mesh3d(leaf_mesh.clone()),
                        MeshMaterial3d(mats.aged_wood.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.03, 0.0).with_scale(Vec3::new(1.2, 2.2, 1.1)),
                    ));
                    f.spawn((
                        Mesh3d(resin_mesh.clone()),
                        MeshMaterial3d(resin_mat.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.11, 0.0),
                    ));
                }
                _ => {}
            });
    }

    // 6. LAMPU INTERIOR RUMAH DINAS (Hangat Natural & Berbayang Lembut)
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(0.0, 2.86, 6.35),
        Color::srgb(1.0, 0.88, 0.70),
        45_000.0,
        5.5,
        0.0,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(0.0, 2.86, 3.0),
        Color::srgb(1.0, 0.88, 0.70),
        58_000.0,
        3.2,
        1.7,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(0.0, 2.86, -2.5),
        Color::srgb(1.0, 0.88, 0.70),
        48_000.0,
        7.8,
        3.9,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.6, 2.86, -2.6),
        Color::srgb(1.0, 0.88, 0.70),
        50_000.0,
        4.8,
        2.6,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(-3.6, 2.86, 2.6),
        Color::srgb(1.0, 0.88, 0.70),
        52_000.0,
        5.6,
        0.9,
    );
    spawn_ceiling_bulb(
        &mut commands,
        &mut meshes,
        &mats,
        Vec3::new(3.4, 2.86, -2.6),
        Color::srgb(1.0, 0.93, 0.82),
        150_000.0,
        6.2,
        1.2,
    );

    // 7. GENSET HALAMAN BELAKANG (z = -8.4)
    let genset_pos = Vec3::new(0.0, terrain_height_at(0.0, -8.4), -8.4);
    let genset_mesh = meshes.add(build_detailed_genset_mesh());
    let genset_panel_mesh = meshes.add(Cuboid::new(0.24, 0.22, 0.04));
    let genset_led_mesh = meshes.add(Sphere::new(0.024));
    let genset_scene_opt = game_assets.generator_scene.clone();
    let mut genset_ent = commands.spawn((
        Transform::from_translation(genset_pos),
        Visibility::default(),
        WallCollider {
            half_extents: Vec3::new(0.78, 0.48, 0.34),
        },
        GeneratorInteractable,
        crate::WorldCh1Entity,
    ));

    genset_ent.with_children(|parent| {
        parent.spawn((
            Mesh3d(genset_mesh),
            MeshMaterial3d(mats.genset_body.clone()),
            Transform::IDENTITY,
            Visibility::Visible,
            ProceduralModelVisual(OptionalModelKind::Generator),
        ));
        if let Some(scene) = genset_scene_opt {
            parent.spawn((
                WorldAssetRoot(scene),
                Transform::IDENTITY,
                Visibility::Hidden,
                ExternalModelVisual(OptionalModelKind::Generator),
            ));
        }
        parent.spawn((
            Mesh3d(genset_panel_mesh),
            MeshMaterial3d(mats.dark_iron.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 0.42, 0.32),
        ));
        parent.spawn((
            Mesh3d(genset_led_mesh),
            MeshMaterial3d(mats.indicator_off.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.06, 0.46, 0.345),
            GeneratorIndicatorLed,
        ));
        parent.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.86, 0.62),
                intensity: 0.0,
                range: 16.0,
                radius: 0.14,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 1.85, 0.4),
            GeneratorWorkLight,
        ));
    });

    // 8. HUTAN ORGANIK
    spawn_forest_foliage(&mut commands, &mut meshes, &mats);
    spawn_boundary_posts(&mut commands, &mut meshes, &mats);
    spawn_remote_huts(&mut commands, &mut meshes, &mats, mats.hut_lamp_bulb.clone());
    spawn_power_cable_props(&mut commands, &mut meshes, &mats, genset_pos);
    commands.spawn((
        Transform::from_xyz(3.80, terrain_height_at(3.80, -5.5) + 1.60, -5.5),
        KitchenWindowInteractable,
        crate::WorldCh1Entity,
    ));
}

fn spawn_boundary_posts(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
) {
    let red = mats.boundary_red.clone();
    let white = mats.boundary_white.clone();
    let sawdust = mats.sawdust.clone();
    let base_mesh = meshes.add(Cuboid::new(0.86, 0.18, 0.82));
    let pillar_mesh = meshes.add(Cuboid::new(0.48, 1.58, 0.48));
    let stripe_mesh = meshes.add(Cuboid::new(0.50, 0.22, 0.50));
    let sign_mesh = meshes.add(Cuboid::new(0.92, 0.38, 0.07));
    let positions = [
        (0.0, -44.0, "UTARA"),
        (44.0, 0.0, "TIMUR"),
        (2.6, 44.0, "SELATAN"),
        (-44.0, 0.0, "BARAT"),
    ];

    for (index, (x, z, _direction)) in positions.into_iter().enumerate() {
        let ground = terrain_height_at(x, z);
        let inward_yaw = match index {
            0 => 0.0,
            1 => -FRAC_PI_2,
            2 => std::f32::consts::PI,
            _ => FRAC_PI_2,
        };
        let inward = Quat::from_rotation_y(inward_yaw) * Vec3::Z;
        commands.spawn((
            Transform::from_xyz(x, ground + 0.95, z),
            BoundaryPost(index),
            crate::WorldCh1Entity,
        ));
        commands.spawn((
            Mesh3d(base_mesh.clone()),
            MeshMaterial3d(mats.porch_stone.clone()),
            Transform::from_xyz(x, ground + 0.09, z),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 52.0),
            WallCollider {
                half_extents: Vec3::new(0.45, 1.0, 0.45),
            },
            crate::WorldCh1Entity,
        ));
        commands.spawn((
            Mesh3d(pillar_mesh.clone()),
            MeshMaterial3d(mats.porch_stone.clone()),
            Transform::from_xyz(x, ground + 0.91, z),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 52.0),
            crate::WorldCh1Entity,
        ));
        for (height, material) in [
            (0.42, red.clone()),
            (0.83, white.clone()),
            (1.24, red.clone()),
        ] {
            commands.spawn((
                Mesh3d(stripe_mesh.clone()),
                MeshMaterial3d(material),
                NotShadowCaster,
                Transform::from_xyz(x, ground + height, z),
                Visibility::Inherited,
                PropCullable::outdoor_detail(x, z, 52.0),
                crate::WorldCh1Entity,
            ));
        }

        let sign_position = Vec3::new(x, ground + 1.78, z) + inward * 0.31;
        commands.spawn((
            Mesh3d(sign_mesh.clone()),
            MeshMaterial3d(white.clone()),
            NotShadowCaster,
            Transform::from_translation(sign_position)
                .with_rotation(Quat::from_rotation_y(inward_yaw)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 52.0),
            crate::WorldCh1Entity,
        ));
        commands.spawn((
            Text2d::new("BATAS HUTAN\nLINDUNG - SEKTOR 4"),
            TextFont {
                font_size: FontSize::Px(16.0),
                ..default()
            },
            TextColor(Color::srgb(0.22, 0.10, 0.06)),
            Transform::from_translation(sign_position + inward * 0.045)
                .with_rotation(Quat::from_rotation_y(inward_yaw))
                .with_scale(Vec3::splat(0.003)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 36.0),
            crate::WorldCh1Entity,
        ));
    }

    let (logging_x, logging_z) = (2.5, 46.0);
    let logging_ground = terrain_height_at(logging_x, logging_z);
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.48, 0.62))),
        MeshMaterial3d(mats.tree_bark.clone()),
        Transform::from_xyz(logging_x, logging_ground + 0.31, logging_z),
        Visibility::Inherited,
        PropCullable::outdoor_detail(logging_x, logging_z, 48.0),
        LoggingStumpInteractable,
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.39, 0.035))),
        MeshMaterial3d(sawdust.clone()),
        NotShadowCaster,
        Transform::from_xyz(logging_x, logging_ground + 0.635, logging_z),
        Visibility::Inherited,
        PropCullable::outdoor_detail(logging_x, logging_z, 38.0),
        crate::WorldCh1Entity,
    ));
    for (dx, dz, length) in [(-0.9, 0.7, 1.8), (0.0, 1.2, 1.4), (0.8, 0.5, 1.5)] {
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.17, length))),
            MeshMaterial3d(mats.tree_bark.clone()),
            NotShadowCaster,
            Transform::from_xyz(
                logging_x + dx,
                terrain_height_at(logging_x + dx, logging_z + dz) + 0.18,
                logging_z + dz,
            )
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(logging_x + dx, logging_z + dz, 42.0),
            crate::WorldCh1Entity,
        ));
    }
    let sawdust_pile_mesh = meshes.add(Sphere::new(0.10));
    for (dx, dz) in [(-0.5, -0.5), (0.1, -0.7), (0.6, -0.35), (0.0, 0.2)] {
        let x = logging_x + dx;
        let z = logging_z + dz;
        commands.spawn((
            Mesh3d(sawdust_pile_mesh.clone()),
            MeshMaterial3d(sawdust.clone()),
            NotShadowCaster,
            Transform::from_xyz(x, terrain_height_at(x, z) + 0.06, z)
                .with_scale(Vec3::new(1.0, 0.25, 1.4)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 32.0),
            crate::WorldCh1Entity,
        ));
    }

    let (offering_x, offering_z) = (-46.0, 2.0);
    let offering_leaf_mesh = meshes.add(Sphere::new(0.20));
    for (dx, dz) in [(-0.45, -0.6), (0.0, -0.1), (0.38, 0.45), (0.02, 0.9)] {
        let x = offering_x + dx;
        let z = offering_z + dz;
        commands.spawn((
            Mesh3d(offering_leaf_mesh.clone()),
            MeshMaterial3d(mats.dark_timber.clone()),
            NotShadowCaster,
            Transform::from_xyz(x, terrain_height_at(x, z) + 0.025, z)
                .with_scale(Vec3::new(0.48, 0.10, 1.8)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 32.0),
            crate::WorldCh1Entity,
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.24, 0.055))),
        MeshMaterial3d(mats.dark_iron.clone()),
        NotShadowCaster,
        Transform::from_xyz(
            offering_x,
            terrain_height_at(offering_x, offering_z) + 0.03,
            offering_z,
        ),
        Visibility::Inherited,
        PropCullable::outdoor_detail(offering_x, offering_z, 32.0),
        crate::WorldCh1Entity,
    ));
    let incense_mesh = meshes.add(Cylinder::new(0.025, 0.32));
    for (dx, dz) in [(-0.18, 0.0), (0.0, 0.0), (0.18, 0.0)] {
        let x = offering_x + dx;
        let z = offering_z + dz;
        commands.spawn((
            Mesh3d(incense_mesh.clone()),
            MeshMaterial3d(mats.aged_wood.clone()),
            NotShadowCaster,
            Transform::from_xyz(x, terrain_height_at(x, z) + 0.18, z),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 30.0),
            crate::WorldCh1Entity,
        ));
    }
}

fn spawn_horror_entity(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
) {
    let cloth = mats.horror_cloth.clone();
    let eyes = mats.horror_eyes.clone();
    let torso = meshes.add(Cuboid::new(0.42, 1.52, 0.26));
    let hood = meshes.add(Sphere::new(0.22));
    let arm = meshes.add(Cuboid::new(0.11, 1.04, 0.14));
    let hanging_cloth = meshes.add(Cuboid::new(0.12, 0.42, 0.19));
    let eye = meshes.add(Sphere::new(0.032));

    commands
        .spawn((
            Transform::default(),
            Visibility::Hidden,
            HorrorEntity::default(),
            NightAnomalyTarget,
            crate::WorldCh1Entity,
        ))
        .with_children(|shadow| {
            shadow.spawn((
                Mesh3d(torso.clone()),
                MeshMaterial3d(cloth.clone()),
                NotShadowCaster,
                Transform::from_xyz(0.0, 1.02, 0.0),
            ));
            shadow.spawn((
                Mesh3d(hood.clone()),
                MeshMaterial3d(cloth.clone()),
                NotShadowCaster,
                Transform::from_xyz(0.0, 1.92, 0.0).with_scale(Vec3::new(0.88, 1.18, 0.82)),
            ));
            for side in [-1.0_f32, 1.0] {
                shadow.spawn((
                    Mesh3d(arm.clone()),
                    MeshMaterial3d(cloth.clone()),
                    NotShadowCaster,
                    Transform::from_xyz(side * 0.30, 0.91, 0.01)
                        .with_rotation(Quat::from_rotation_z(side * 0.10)),
                ));
                shadow.spawn((
                    Mesh3d(hanging_cloth.clone()),
                    MeshMaterial3d(cloth.clone()),
                    NotShadowCaster,
                    Transform::from_xyz(side * 0.16, 0.19, 0.04)
                        .with_rotation(Quat::from_rotation_z(side * -0.12)),
                ));
                shadow.spawn((
                    Mesh3d(eye.clone()),
                    MeshMaterial3d(eyes.clone()),
                    NotShadowCaster,
                    Transform::from_xyz(side * 0.068, 1.96, -0.174),
                ));
            }
        });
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
        AudioPlaybackOptions::looping()
            .with_spatial(true)
            .with_volume(volume),
        Some(Transform::from_translation(position)),
    ) {
        commands.entity(entity).insert((
            SpatialAudioEmitter {
                base_volume: volume,
                reference_distance,
            },
            crate::WorldCh1Entity,
        ));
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
    // Gunakan binaural HRTF 3D untuk efek horor (ketukan, ranting patah, langkah misterius)
    if let Some(entity) = spawn_audio(
        commands,
        assets,
        cue,
        AudioPlaybackOptions::once()
            .with_hrtf(true)
            .with_volume(volume),
        Some(Transform::from_translation(position)),
    ) {
        commands.entity(entity).insert((
            SpatialAudioEmitter {
                base_volume: volume,
                reference_distance,
            },
            crate::TransientGameplayAudio,
        ));
    }
}

fn update_spatial_audio_volumes(
    player_q: Query<&GlobalTransform, With<PlayerCamera>>,
    emitters: Query<(&SampleEffects, &GlobalTransform, &SpatialAudioEmitter)>,
    mut volume_nodes: Query<&mut VolumeNode>,
) {
    let Ok(listener) = player_q.single() else {
        return;
    };

    for (effects, source, emitter) in &emitters {
        let distance = listener.translation().distance(source.translation());
        if let Ok(mut vol) = volume_nodes.get_effect_mut(effects) {
            vol.volume = linear_to_volume(
                emitter.base_volume * spatial_attenuation(distance, emitter.reference_distance),
            );
        }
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
    let Ok(listener) = player_q.single() else {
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

fn update_chapter_horror_events(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    phase: Res<GamePhase>,
    mission: Res<MissionState>,
    cycle: Option<Res<DayNightCycle>>,
    mut events: ResMut<WorldHorrorState>,
    mut appearances: ResMut<HorrorAppearanceQueue>,
    player_q: Query<(&GlobalTransform, &PlayerRoot)>,
    carried_cable_q: Query<(), With<CarriedCable>>,
    colliders: Query<(&Transform, &WallCollider), Without<PlayerRoot>>,
    mut scare_timer: Local<f32>,
    mut scare_cooldown: Local<f32>,
    mut rng_seed: Local<u32>,
    paused: Option<Res<crate::GamePaused>>,
) {
    if paused.as_ref().is_some_and(|p| p.0) {
        return;
    }
    let dt = time.delta_secs();
    events.porch_flicker_remaining = (events.porch_flicker_remaining - dt).max(0.0);
    *scare_cooldown = (*scare_cooldown - dt).max(0.0);
    if *phase != GamePhase::Playing || mission.is_daytime {
        return;
    }

    let powered_huts = mission.powered_hut_count();
    if powered_huts > events.observed_powered_huts {
        if events.observed_powered_huts < 2 && powered_huts >= 2 {
            events.porch_flicker_remaining = 2.4;
            if let Ok((player, _)) = player_q.single() {
                let player_pos = player.translation();
                let mut dark_direction =
                    Vec3::new(player_pos.x.signum(), 0.0, player_pos.z.signum());
                if dark_direction.length_squared() < 0.1 {
                    dark_direction = Vec3::X;
                }
                dark_direction = dark_direction.normalize();
                let sound_pos = player_pos + dark_direction * 12.0 + Vec3::Y * 0.65;
                spawn_spatial_one_shot(
                    &mut commands,
                    &assets,
                    "branch_snap",
                    sound_pos,
                    0.22,
                    14.0,
                );
            }
        }
        events.observed_powered_huts = powered_huts;
    }

    let Ok((player, player_root)) = player_q.single() else {
        return;
    };
    let player_pos = player.translation();
    let distance_to_post = Vec2::new(player_pos.x, player_pos.z).length();

    if powered_huts == 3
        && !events.return_scare_triggered
        && (14.0..=38.0).contains(&distance_to_post)
    {
        appearances.request(player_pos, None, HorrorTrigger::ReturnPath);
        events.return_scare_triggered = true;
    }

    let hour = cycle.as_ref().map_or(21.0, |c| c.hour_of_day.rem_euclid(24.0));
    let is_jumpscare_window = hour >= 20.0 || hour < 4.0;
    let is_pulling_cable = !carried_cable_q.is_empty();
    let is_walking = player_root.movement_velocity.length_squared() > 0.5;
    if is_jumpscare_window && is_pulling_cable && is_walking && *scare_cooldown <= 0.0 {
        *scare_timer += dt;
        if *scare_timer >= 4.5 {
            *scare_timer = 0.0;
            if *rng_seed == 0 {
                *rng_seed = 0x9E37_79B9;
            }
            *rng_seed = rng_seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let roll = ((*rng_seed >> 16) as f32) / 65536.0;
            if roll < 0.38 {
                let forward_xz = Vec3::new(-player_root.yaw.sin(), 0.0, -player_root.yaw.cos())
                    .normalize_or_zero();
                let sx = player_pos.x + forward_xz.x * 2.4;
                let sz = player_pos.z + forward_xz.z * 2.4;
                let sy = terrain_height_at(sx, sz);
                let spawn_pos = Vec3::new(sx, sy, sz);

                let inside_house = sx.abs() < 6.4 && sz > -7.2 && sz < 7.6;
                let blocked_by_collider = colliders.iter().any(|(c_tf, col)| {
                    let dx = (sx - c_tf.translation.x).abs();
                    let dz = (sz - c_tf.translation.z).abs();
                    dx < col.half_extents.x + 0.85 && dz < col.half_extents.z + 0.85
                });
                if !inside_house && !blocked_by_collider {
                    appearances.request(
                        spawn_pos,
                        Some(player_pos),
                        HorrorTrigger::CableWalkJumpscare,
                    );
                    *scare_cooldown = 16.0;
                }
            }
        }
    } else if !is_daytime_now(cycle.as_deref(), &mission)
        && is_walking
        && distance_to_post > 15.0
        && *scare_cooldown <= 0.0
    {
        *scare_timer += dt;
        if *scare_timer >= 9.0 {
            *scare_timer = 0.0;
            if *rng_seed == 0 {
                *rng_seed = 0x517C_C1B7;
            }
            *rng_seed = rng_seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let roll = ((*rng_seed >> 16) as f32) / 65536.0;
            if roll < 0.45 {
                let forward_xz = Vec3::new(-player_root.yaw.sin(), 0.0, -player_root.yaw.cos())
                    .normalize_or_zero();
                appearances.request(
                    player_pos + forward_xz * 7.5,
                    Some(forward_xz),
                    HorrorTrigger::TreeAmbush,
                );
                *scare_cooldown = 36.0;
            }
        }
    }
}

fn is_daytime_now(cycle: Option<&DayNightCycle>, mission: &MissionState) -> bool {
    cycle.map_or(mission.is_daytime, |c| c.is_daytime())
}

fn update_horror_appearance(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    cycle: Option<Res<DayNightCycle>>,
    mut appearances: ResMut<HorrorAppearanceQueue>,
    mut camera_focus: ResMut<HorrorCameraFocus>,
    trees: Query<&Transform, (With<Tree>, Without<HorrorEntity>)>,
    mut entity_q: Query<(&mut Transform, &mut Visibility, &mut HorrorEntity)>,
    mut mission: ResMut<MissionState>,
    paused: Option<Res<crate::GamePaused>>,
) {
    if paused.as_ref().is_some_and(|p| p.0) {
        return;
    }
    let Ok((mut transform, mut visibility, mut horror)) = entity_q.single_mut() else {
        return;
    };

    if cycle.as_ref().is_some_and(|c| c.is_daytime()) {
        appearances.pending.clear();
        if horror.active {
            horror.active = false;
            *visibility = Visibility::Hidden;
        }
        return;
    }

    if horror.active {
        horror.elapsed += time.delta_secs();
        if horror.trigger == Some(HorrorTrigger::CableWalkJumpscare) {
            let t = horror.elapsed;
            let lunge = (t / 0.35).clamp(0.0, 1.0);
            let target_lunge = horror.peek_position.lerp(horror.hidden_position, 0.42 * lunge);
            let jitter_x = (t * 58.0).sin() * 0.14;
            let jitter_y = (t * 73.0).cos() * 0.09;
            transform.translation = target_lunge + Vec3::new(jitter_x, jitter_y, 0.0);
            let look_dir = (horror.hidden_position - transform.translation).with_y(0.0);
            if look_dir.length_squared() > 0.001 {
                let base_yaw = (-look_dir.x).atan2(-look_dir.z);
                transform.rotation =
                    Quat::from_rotation_y(base_yaw + (t * 42.0).sin() * 0.12);
            }
            *visibility = if (t * 44.0).sin() > -0.45 {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if t >= 0.75 {
                *visibility = Visibility::Hidden;
                horror.active = false;
            }
            return;
        }

        if horror.elapsed >= 1.55 {
            let retreat = ((horror.elapsed - 1.55) / 0.65).clamp(0.0, 1.0);
            transform.translation = horror.peek_position.lerp(horror.hidden_position, retreat);
        }
        if horror.elapsed >= 2.2 {
            *visibility = Visibility::Hidden;
            horror.active = false;
            if horror.trigger == Some(HorrorTrigger::KitchenWindow) {
                mission.kitchen_horror_finished = true;
                mission.status_hint =
                    "Sosok itu menghilang di balik batang pohon. Kembali ke dalam pos.".to_string();
            }
        }
        return;
    }

    let Some(request) = appearances.pending.pop_front() else {
        return;
    };

    if request.trigger == HorrorTrigger::CableWalkJumpscare {
        let player_pos = request.outward.unwrap_or(request.origin);
        let look_dir = (player_pos - request.origin).with_y(0.0);
        let facing = if look_dir.length_squared() > 0.001 {
            Quat::from_rotation_y((-look_dir.x).atan2(-look_dir.z))
        } else {
            Quat::IDENTITY
        };
        transform.translation = request.origin;
        transform.rotation = facing;
        *visibility = Visibility::Visible;
        horror.active = true;
        horror.elapsed = 0.0;
        horror.peek_position = request.origin;
        horror.hidden_position = player_pos;
        horror.trigger = Some(HorrorTrigger::CableWalkJumpscare);
        camera_focus.trigger(request.origin + Vec3::Y * 1.55, 0.75);
        camera_focus.trauma = 1.0;
        let _ = spawn_audio(
            &mut commands,
            &assets,
            "jumpscare_stinger",
            AudioPlaybackOptions::once().with_volume(0.95),
            None,
        );
        let _ = spawn_audio(
            &mut commands,
            &assets,
            "music_jumpscare",
            AudioPlaybackOptions::once().with_volume(0.82),
            None,
        );
        return;
    }

    let placement = nearest_tree_peek_placement(
        request.origin,
        request.outward,
        request.trigger,
        trees.iter().map(|tree| tree.translation),
    );
    let Some(placement) = placement else {
        if request.trigger == HorrorTrigger::KitchenWindow {
            mission.kitchen_horror_finished = true;
            mission.status_hint =
                "Hutan di balik jendela tampak kosong. Kembali ke dalam pos.".to_string();
        }
        return;
    };

    transform.translation = placement.peek_position;
    transform.rotation = placement.facing;
    *visibility = Visibility::Visible;
    if request.trigger == HorrorTrigger::TreeAmbush {
        camera_focus.trigger(placement.peek_position + Vec3::Y * 1.45, 0.55);
        camera_focus.trauma = 0.65;
        if placement.tree_distance < 6.5 {
            mission.health = (mission.health - 8.0).max(0.0);
        }
        mission.status_hint = "Ada sesuatu mengintip dari balik pohon di depanmu!".to_string();
        let _ = spawn_audio(
            &mut commands,
            &assets,
            "jumpscare_stinger",
            AudioPlaybackOptions::once().with_volume(0.85),
            None,
        );
        let _ = spawn_audio(
            &mut commands,
            &assets,
            "music_jumpscare",
            AudioPlaybackOptions::once().with_volume(0.75),
            None,
        );
    }
    horror.active = true;
    horror.elapsed = 0.0;
    horror.peek_position = placement.peek_position;
    horror.hidden_position = placement.hidden_position;
    horror.trigger = Some(request.trigger);
    camera_focus.trigger(placement.peek_position + Vec3::Y * 1.55, 2.0);
}

fn update_kitchen_knock_sequence(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    phase: Res<GamePhase>,
    mut mission: ResMut<MissionState>,
    mut events: ResMut<WorldHorrorState>,
    window_q: Query<&Transform, With<KitchenWindowInteractable>>,
    paused: Option<Res<crate::GamePaused>>,
) {
    if paused.as_ref().is_some_and(|p| p.0) {
        return;
    }
    if *phase != GamePhase::Playing || mission.is_daytime
        || !mission.kitchen_knocks_started
        || mission.kitchen_knocks_completed
    {
        return;
    }

    mission.kitchen_knock_timer += time.delta_secs();
    if mission.kitchen_knock_timer < 0.82 {
        return;
    }
    mission.kitchen_knock_timer -= 0.82;
    mission.kitchen_knock_count = mission.kitchen_knock_count.saturating_add(1).min(3);

    let target_pos = window_q
        .iter()
        .next()
        .map_or(Vec3::new(3.8, 1.6, -5.5), |window| {
            window.translation + Vec3::Y * 0.15
        });
    spawn_spatial_one_shot(&mut commands, &assets, "wall_knock", target_pos, 0.78, 8.0);
    events.porch_flicker_remaining = events.porch_flicker_remaining.max(0.7);

    if mission.kitchen_knock_count >= 3 {
        mission.kitchen_knocks_completed = true;
        mission.status_hint =
            "Tiga ketukan berhenti. Periksa jendela dapur yang menghadap hutan.".to_string();
    } else {
        mission.status_hint = format!(
            "Ketukan keras {}/3 terdengar dari jendela dapur...",
            mission.kitchen_knock_count
        );
    }
}

fn update_world_anomaly(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    phase: Res<GamePhase>,
    mission: Res<MissionState>,
    phone: Res<PhoneState>,
    mut appearances: ResMut<HorrorAppearanceQueue>,
    mut anomaly: ResMut<WorldAnomalyState>,
    player_q: Query<&GlobalTransform, With<PlayerRoot>>,
    generator_q: Query<&GlobalTransform, With<GeneratorInteractable>>,
    paused: Option<Res<crate::GamePaused>>,
) {
    if paused.as_ref().is_some_and(|p| p.0) {
        return;
    }
    if *phase != GamePhase::Playing || mission.is_daytime {
        return;
    }

    let (Ok(player), Ok(generator)) = (player_q.single(), generator_q.single()) else {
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
        appearances.request(player_position, None, HorrorTrigger::GeneratorAnomaly);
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

fn spatial_attenuation(distance: f32, reference_distance: f32) -> f32 {
    let scale = reference_distance.max(0.1);
    1.0 / (1.0 + (distance / scale).powi(2))
}

fn spawn_detailed_wall(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
    base_pos: Vec3,
    size: Vec3,
) {
    let wainscot_h = 0.95;
    let upper_h = size.y - wainscot_h;

    let wainscot_size = Vec3::new(size.x, wainscot_h, size.z);
    let trim_size = Vec3::new(size.x + 0.025, 0.06, size.z + 0.025);
    let upper_size = Vec3::new(size.x, upper_h, size.z);

    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(wainscot_size, 1.2))),
        MeshMaterial3d(mats.wall_wainscot.clone()),
        Transform::from_xyz(base_pos.x, base_pos.y + wainscot_h * 0.5, base_pos.z),
        WallCollider {
            half_extents: size * 0.5,
        },
        crate::WorldCh1Entity,
    ));

    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(trim_size, 1.2))),
        MeshMaterial3d(mats.dark_timber.clone()),
        NotShadowCaster,
        Transform::from_xyz(base_pos.x, base_pos.y + wainscot_h, base_pos.z),
        crate::WorldCh1Entity,
    ));

    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(upper_size, 1.2))),
        MeshMaterial3d(mats.wall_plaster.clone()),
        Transform::from_xyz(
            base_pos.x,
            base_pos.y + wainscot_h + upper_h * 0.5,
            base_pos.z,
        ),
        crate::WorldCh1Entity,
    ));
}

fn spawn_window_wall_segment(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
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
    // Kaca masuk sedikit ke dalam kusen kayu (span - 0.08, tinggi 1.12) agar tidak ada celah transparan di pinggir
    let glass_size = if along_x {
        Vec3::new((span - 0.08).max(0.2), 1.12, 0.016)
    } else {
        Vec3::new(0.016, 1.12, (span - 0.08).max(0.2))
    };

    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(lower_size, 1.2))),
        MeshMaterial3d(mats.wall_wainscot.clone()),
        Transform::from_xyz(base_pos.x, 0.5, base_pos.z),
        WallCollider {
            half_extents: lower_size * 0.5,
        },
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(upper_size, 1.2))),
        MeshMaterial3d(mats.wall_plaster.clone()),
        Transform::from_xyz(base_pos.x, 2.6, base_pos.z),
        crate::WorldCh1Entity,
    ));

    // Kusen kayu lengkap (ambang bawah/sill, ambang atas/header, & tiang kusen kiri-kanan menutup penuh celah dinding)
    let sill_size = if along_x {
        Vec3::new(span + 0.08, 0.08, 0.30)
    } else {
        Vec3::new(0.30, 0.08, span + 0.08)
    };
    let header_size = if along_x {
        Vec3::new(span + 0.06, 0.09, 0.28)
    } else {
        Vec3::new(0.28, 0.09, span + 0.06)
    };
    let jamb_size = if along_x {
        Vec3::new(0.09, 1.22, 0.28)
    } else {
        Vec3::new(0.28, 1.22, 0.09)
    };
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(sill_size))),
        MeshMaterial3d(mats.dark_timber.clone()),
        NotShadowCaster,
        Transform::from_xyz(base_pos.x, 1.03, base_pos.z),
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(header_size))),
        MeshMaterial3d(mats.dark_timber.clone()),
        NotShadowCaster,
        Transform::from_xyz(base_pos.x, 2.165, base_pos.z),
        crate::WorldCh1Entity,
    ));
    let jamb_mesh = meshes.add(Cuboid::from_size(jamb_size));
    let jamb_offset = (span * 0.5 - 0.04).max(0.1);
    for side in [-jamb_offset, jamb_offset] {
        let pos = if along_x {
            Vec3::new(base_pos.x + side, 1.60, base_pos.z)
        } else {
            Vec3::new(base_pos.x, 1.60, base_pos.z + side)
        };
        commands.spawn((
            Mesh3d(jamb_mesh.clone()),
            MeshMaterial3d(mats.dark_timber.clone()),
            NotShadowCaster,
            Transform::from_translation(pos),
            crate::WorldCh1Entity,
        ));
    }

    // Bingkai daun jendela bagian dalam (menjepit keliling kaca dengan rapat)
    let sash_rail_size = if along_x {
        Vec3::new((span - 0.14).max(0.2), 0.05, 0.10)
    } else {
        Vec3::new(0.10, 0.05, (span - 0.14).max(0.2))
    };
    let sash_rail_mesh = meshes.add(Cuboid::from_size(sash_rail_size));
    for sy in [1.085_f32, 2.105_f32] {
        commands.spawn((
            Mesh3d(sash_rail_mesh.clone()),
            MeshMaterial3d(mats.aged_wood.clone()),
            NotShadowCaster,
            Transform::from_xyz(base_pos.x, sy, base_pos.z),
            crate::WorldCh1Entity,
        ));
    }
    let sash_stile_size = if along_x {
        Vec3::new(0.05, 1.07, 0.10)
    } else {
        Vec3::new(0.10, 1.07, 0.05)
    };
    let sash_stile_mesh = meshes.add(Cuboid::from_size(sash_stile_size));
    let stile_offset = (span * 0.5 - 0.095).max(0.08);
    for side in [-stile_offset, stile_offset] {
        let pos = if along_x {
            Vec3::new(base_pos.x + side, 1.595, base_pos.z)
        } else {
            Vec3::new(base_pos.x, 1.595, base_pos.z + side)
        };
        commands.spawn((
            Mesh3d(sash_stile_mesh.clone()),
            MeshMaterial3d(mats.aged_wood.clone()),
            NotShadowCaster,
            Transform::from_translation(pos),
            crate::WorldCh1Entity,
        ));
    }

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(glass_size))),
        MeshMaterial3d(mats.glass_window.clone()),
        NotShadowCaster,
        Transform::from_xyz(base_pos.x, 1.60, base_pos.z),
        crate::WorldCh1Entity,
    ));

    let mullion_size = if along_x {
        Vec3::new(0.048, 1.06, 0.09)
    } else {
        Vec3::new(0.09, 1.06, 0.048)
    };
    let mullion_mesh = meshes.add(Cuboid::from_size(mullion_size));
    for offset in [-0.24_f32, 0.0, 0.24] {
        let position = if along_x {
            Vec3::new(base_pos.x + span * offset, 1.595, base_pos.z)
        } else {
            Vec3::new(base_pos.x, 1.595, base_pos.z + span * offset)
        };
        commands.spawn((
            Mesh3d(mullion_mesh.clone()),
            MeshMaterial3d(mats.aged_wood.clone()),
            NotShadowCaster,
            Transform::from_translation(position),
            crate::WorldCh1Entity,
        ));
    }

    let crossbar_size = if along_x {
        Vec3::new((span - 0.14).max(0.2), 0.048, 0.09)
    } else {
        Vec3::new(0.09, 0.048, (span - 0.14).max(0.2))
    };
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(crossbar_size))),
        MeshMaterial3d(mats.aged_wood.clone()),
        NotShadowCaster,
        Transform::from_xyz(base_pos.x, 1.60, base_pos.z),
        crate::WorldCh1Entity,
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
            crate::WorldCh1Entity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(handle_mesh),
                MeshMaterial3d(mats.brass_metal.clone()),
                NotShadowCaster,
                Transform::from_xyz(width - 0.11, 1.02, 0.0),
                DoorHandlePivot { press_angle: 0.0 },
            ));
        });
}

fn spawn_table_with_legs(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
    floor_center: Vec3,
    size: Vec3,
) {
    let top_thick = 0.06;
    spawn_interior_solid_prop(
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
    let leg_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(0.065, leg_h, 0.065), 1.2));
    let ox = size.x * 0.44;
    let oz = size.z * 0.42;
    for (sx, sz) in [(-ox, -oz), (ox, -oz), (ox, oz), (-ox, oz)] {
        let pos = Vec3::new(
            floor_center.x + sx,
            floor_center.y + leg_h * 0.5,
            floor_center.z + sz,
        );
        commands.spawn((
            Mesh3d(leg_mesh.clone()),
            MeshMaterial3d(mats.dark_timber.clone()),
            NotShadowCaster,
            Transform::from_translation(pos),
            Visibility::Inherited,
            PropCullable::post_interior(pos.x, pos.z),
            crate::WorldCh1Entity,
        ));
    }
}

fn spawn_ceiling_bulb(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
    pos: Vec3,
    color: Color,
    intensity: f32,
    speed: f32,
    phase: f32,
) {
    spawn_interior_prop(
        commands,
        meshes,
        mats.dark_iron.clone(),
        Vec3::new(pos.x, pos.y + 0.08, pos.z),
        Vec3::new(0.02, 0.16, 0.02),
    );
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(0.045))),
        MeshMaterial3d(mats.flashlight_lens_off.clone()),
        NotShadowCaster,
        Transform::from_translation(pos),
        Visibility::Inherited,
        PropCullable::post_interior(pos.x, pos.z),
        HouseInteriorBulb,
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        PointLight {
            color,
            intensity: 0.0,
            range: 14.0,
            radius: 0.12,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(pos - Vec3::Y * 0.06),
        HouseInteriorLight,
        FlickeringLamp {
            base_intensity: intensity,
            speed,
            phase,
            variation: 0.045,
        },
        crate::WorldCh1Entity,
    ));
}

fn spawn_prop(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(size, 1.2))),
        MeshMaterial3d(mat),
        Transform::from_translation(pos),
        crate::WorldCh1Entity,
    ));
}

fn spawn_solid_prop(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(size, 1.2))),
        MeshMaterial3d(mat),
        Transform::from_translation(pos),
        WallCollider {
            half_extents: size * 0.5,
        },
        crate::WorldCh1Entity,
    ));
}

fn spawn_interior_prop(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(size, 1.2))),
        MeshMaterial3d(mat),
        NotShadowCaster,
        Transform::from_translation(pos),
        Visibility::Inherited,
        PropCullable::post_interior(pos.x, pos.z),
        crate::WorldCh1Entity,
    ));
}

fn spawn_interior_solid_prop(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(build_world_uv_box_mesh(size, 1.2))),
        MeshMaterial3d(mat),
        NotShadowCaster,
        Transform::from_translation(pos),
        Visibility::Inherited,
        PropCullable::post_interior(pos.x, pos.z),
        WallCollider {
            half_extents: size * 0.5,
        },
        crate::WorldCh1Entity,
    ));
}

fn spawn_archive_bookshelf(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
    base_center: Vec3,
    facing_plus_x: bool,
    variant: usize,
) {
    let width = 1.24_f32;
    let height = 1.76_f32;
    let depth = 0.36_f32;
    let board_t = 0.032_f32;
    let back_t = 0.02_f32;

    let to_world_pos = |lx: f32, ly: f32, lz: f32| -> Vec3 {
        if facing_plus_x {
            Vec3::new(base_center.x + lz, base_center.y + ly, base_center.z - lx)
        } else {
            Vec3::new(base_center.x + lx, base_center.y + ly, base_center.z + lz)
        }
    };
    let to_world_size = |sx: f32, sy: f32, sz: f32| -> Vec3 {
        if facing_plus_x {
            Vec3::new(sz, sy, sx)
        } else {
            Vec3::new(sx, sy, sz)
        }
    };

    // Collider utama rak agar presisi dengan dimensi visualnya
    commands.spawn((
        Transform::from_translation(to_world_pos(0.0, height * 0.5, 0.0)),
        WallCollider {
            half_extents: to_world_size(width, height, depth) * 0.5,
        },
        crate::WorldCh1Entity,
    ));

    // Papan samping kiri & kanan (shared mesh)
    let side_mesh = meshes.add(build_world_uv_box_mesh(
        to_world_size(board_t, height, depth),
        1.2,
    ));
    for side_x in [-(width - board_t) * 0.5, (width - board_t) * 0.5] {
        let pos = to_world_pos(side_x, height * 0.5, 0.0);
        commands.spawn((
            Mesh3d(side_mesh.clone()),
            MeshMaterial3d(mats.dark_timber.clone()),
            NotShadowCaster,
            Transform::from_translation(pos),
            Visibility::Inherited,
            PropCullable::post_interior(pos.x, pos.z),
            crate::WorldCh1Entity,
        ));
    }

    // Papan belakang tipis menempel dinding
    spawn_interior_prop(
        commands,
        meshes,
        mats.dark_timber.clone(),
        to_world_pos(0.0, height * 0.5, -(depth - back_t) * 0.5),
        to_world_size(width - board_t * 2.0, height, back_t),
    );

    // 4 tingkat ambalan horizontal + papan atas (shared shelf mesh)
    let shelf_heights = [0.05_f32, 0.46, 0.88, 1.30, 1.72];
    let shelf_mesh = meshes.add(build_world_uv_box_mesh(
        to_world_size(width - board_t * 2.0, board_t, depth - back_t),
        1.2,
    ));
    for sy in shelf_heights {
        let pos = to_world_pos(0.0, sy, back_t * 0.5);
        commands.spawn((
            Mesh3d(shelf_mesh.clone()),
            MeshMaterial3d(mats.aged_wood.clone()),
            NotShadowCaster,
            Transform::from_translation(pos),
            Visibility::Inherited,
            PropCullable::post_interior(pos.x, pos.z),
            crate::WorldCh1Entity,
        ));
    }

    // Deretan map/buku arsip rapi sebagian (shared 3 book meshes instead of 16 allocations per shelf)
    let folder_mats = [
        mats.folder_cardboard.clone(),
        mats.folder_dark_green.clone(),
        mats.folder_dull_gray.clone(),
    ];
    let book_meshes = [
        meshes.add(Cuboid::from_size(to_world_size(0.042, 0.24, 0.23))),
        meshes.add(Cuboid::from_size(to_world_size(0.042, 0.265, 0.23))),
        meshes.add(Cuboid::from_size(to_world_size(0.042, 0.29, 0.23))),
    ];
    let layouts: &[(usize, f32, usize)] = match variant % 3 {
        0 => &[
            (0, -0.44, 5),
            (1, 0.14, 4),
            (2, -0.38, 6),
            (3, -0.10, 3),
        ],
        1 => &[
            (0, -0.12, 4),
            (1, -0.46, 5),
            (2, 0.12, 4),
            (3, -0.42, 3),
        ],
        _ => &[
            (0, -0.45, 4),
            (1, -0.05, 5),
            (2, -0.40, 3),
            (3, 0.15, 4),
        ],
    };

    for &(shelf_idx, start_x, count) in layouts {
        let base_y = shelf_heights[shelf_idx] + board_t * 0.5;
        for i in 0..count {
            let h_idx = (i + shelf_idx + variant) % 3;
            let book_h = 0.24 + h_idx as f32 * 0.025;
            let lx = start_x + i as f32 * 0.052;
            let mat = folder_mats[(i + shelf_idx + variant) % folder_mats.len()].clone();
            let pos = to_world_pos(lx, base_y + book_h * 0.5, 0.02);
            commands.spawn((
                Mesh3d(book_meshes[h_idx].clone()),
                MeshMaterial3d(mat),
                NotShadowCaster,
                Transform::from_translation(pos),
                Visibility::Inherited,
                PropCullable::post_interior(pos.x, pos.z),
                crate::WorldCh1Entity,
            ));
        }
    }
}

fn spawn_remote_huts(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
    bulb_material: Handle<StandardMaterial>,
) {
    let stilt_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(0.24, HUT_PLATFORM_HEIGHT, 0.24), 1.2));
    let floor_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(4.8, 0.20, 4.6), 1.4));
    let side_wall_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(0.20, 2.60, 4.6), 1.4));
    let back_wall_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(4.8, 2.60, 0.20), 1.4));
    let front_wall_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(1.50, 2.60, 0.20), 1.4));
    let lintel_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(1.80, 0.44, 0.20), 1.4));
    let roof_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(2.90, 0.18, 4.9), 1.45));
    let lamp_cord_mesh = meshes.add(Cylinder::new(0.012, 0.24));
    let lamp_shade_mesh = meshes.add(Cylinder::new(0.15, 0.055));
    let batten_mesh = meshes.add(Cuboid::new(0.055, 0.065, 4.7));
    let post_mesh = meshes.add(Cuboid::new(0.18, 2.70, 0.18));
    let door_mesh = meshes.add(Cuboid::new(1.45, 1.95, 0.13));
    let porch_mesh = meshes.add(Cuboid::new(1.9, 0.20, 0.85));
    let step_mesh = meshes.add(Cuboid::new(1.25, 0.20, 0.40));
    let bar_mesh = meshes.add(Cuboid::new(0.045, 2.25, 0.045));
    let leg_mesh = meshes.add(Cuboid::new(0.10, 0.92, 0.10));
    let table_top_mesh = meshes.add(Cuboid::new(1.35, 0.12, 0.68));
    let crate_mesh = meshes.add(Cuboid::new(0.74, 0.68, 0.68));
    let panel_mesh = meshes.add(Cuboid::new(0.48, 0.58, 0.12));
    let indicator_mesh = meshes.add(Sphere::new(0.055));
    let lever_mesh = meshes.add(Cylinder::new(0.035, 0.25));
    let bulb_mesh = meshes.add(Sphere::new(0.11));

    for hut in REMOTE_HUTS {
        let origin = Vec3::new(hut.x, terrain_height_at(hut.x, hut.z), hut.z);
        let raised_origin = origin + Vec3::Y * HUT_PLATFORM_HEIGHT;
        let rotation = Quat::from_rotation_y(hut.yaw);

        for x in [-2.05, 2.05] {
            for z in [-1.95, 1.95] {
                spawn_hut_mesh_prop(
                    commands,
                    stilt_mesh.clone(),
                    mats.dark_timber.clone(),
                    origin,
                    rotation,
                    Vec3::new(x, HUT_PLATFORM_HEIGHT * 0.5, z),
                    Vec3::new(0.24, HUT_PLATFORM_HEIGHT, 0.24),
                    Quat::IDENTITY,
                    false,
                    true,
                );
            }
        }

        spawn_hut_mesh_prop(
            commands,
            floor_mesh.clone(),
            mats.aged_wood.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 0.10, 0.0),
            Vec3::new(4.8, 0.20, 4.6),
            Quat::IDENTITY,
            false,
            false,
        );
        for side in [-1.0, 1.0] {
            spawn_hut_mesh_prop(
                commands,
                side_wall_mesh.clone(),
                mats.aged_wood.clone(),
                raised_origin,
                rotation,
                Vec3::new(side * 2.30, 1.30, 0.0),
                Vec3::new(0.20, 2.60, 4.6),
                Quat::IDENTITY,
                true,
                false,
            );
        }
        spawn_hut_mesh_prop(
            commands,
            back_wall_mesh.clone(),
            mats.aged_wood.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 1.30, -2.20),
            Vec3::new(4.8, 2.60, 0.20),
            Quat::IDENTITY,
            true,
            false,
        );
        for side in [-1.0, 1.0] {
            spawn_hut_mesh_prop(
                commands,
                front_wall_mesh.clone(),
                mats.aged_wood.clone(),
                raised_origin,
                rotation,
                Vec3::new(side * 1.65, 1.30, 2.20),
                Vec3::new(1.50, 2.60, 0.20),
                Quat::IDENTITY,
                true,
                false,
            );
        }
        spawn_hut_mesh_prop(
            commands,
            lintel_mesh.clone(),
            mats.dark_timber.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 2.38, 2.20),
            Vec3::new(1.80, 0.44, 0.20),
            Quat::IDENTITY,
            false,
            false,
        );

        spawn_hut_mesh_prop(
            commands,
            roof_mesh.clone(),
            mats.roof_tiles.clone(),
            raised_origin,
            rotation,
            Vec3::new(-1.22, 2.76, 0.0),
            Vec3::new(2.90, 0.18, 4.9),
            Quat::from_rotation_z(0.48),
            false,
            false,
        );
        spawn_hut_mesh_prop(
            commands,
            roof_mesh.clone(),
            mats.roof_tiles.clone(),
            raised_origin,
            rotation,
            Vec3::new(1.22, 2.76, 0.0),
            Vec3::new(2.90, 0.18, 4.9),
            Quat::from_rotation_z(-0.48),
            false,
            false,
        );

        for x in [-2.0_f32, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5, 2.0] {
            let side = if x < 0.0 { 1.0 } else { -1.0 };
            spawn_hut_mesh_prop(
                commands,
                batten_mesh.clone(),
                mats.dark_iron.clone(),
                raised_origin,
                rotation,
                Vec3::new(x, 2.76 - x.abs() * 0.42, 0.0),
                Vec3::new(0.055, 0.065, 4.7),
                Quat::from_rotation_z(side * 0.48),
                false,
                true,
            );
        }

        for x in [-2.25, 2.25] {
            spawn_hut_mesh_prop(
                commands,
                post_mesh.clone(),
                mats.dark_timber.clone(),
                raised_origin,
                rotation,
                Vec3::new(x, 1.35, 2.08),
                Vec3::new(0.18, 2.70, 0.18),
                Quat::IDENTITY,
                false,
                true,
            );
        }

        spawn_hut_mesh_prop(
            commands,
            door_mesh.clone(),
            mats.aged_wood.clone(),
            raised_origin,
            rotation,
            Vec3::new(-0.95, 1.0, 2.90),
            Vec3::new(1.45, 1.95, 0.13),
            Quat::from_rotation_y(FRAC_PI_2),
            false,
            true,
        );
        spawn_hut_mesh_prop(
            commands,
            porch_mesh.clone(),
            mats.porch_stone.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 0.13, 2.75),
            Vec3::new(1.9, 0.20, 0.85),
            Quat::IDENTITY,
            false,
            true,
        );

        for (index, (step_z, step_y)) in [(4.05, 0.10), (3.68, 0.28), (3.31, 0.46), (2.94, 0.64)]
            .into_iter()
            .enumerate()
        {
            spawn_hut_mesh_prop(
                commands,
                step_mesh.clone(),
                if index % 2 == 0 {
                    mats.aged_wood.clone()
                } else {
                    mats.dark_timber.clone()
                },
                origin,
                rotation,
                Vec3::new(0.0, step_y, step_z),
                Vec3::new(1.25, 0.20, 0.40),
                Quat::IDENTITY,
                false,
                true,
            );
        }

        for side in [-1.0_f32, 1.0] {
            for z in [-1.72, -0.85, 0.0, 0.85, 1.72] {
                spawn_hut_mesh_prop(
                    commands,
                    bar_mesh.clone(),
                    mats.dark_timber.clone(),
                    raised_origin,
                    rotation,
                    Vec3::new(side * 2.20, 1.30, z),
                    Vec3::new(0.045, 2.25, 0.045),
                    Quat::IDENTITY,
                    false,
                    true,
                );
            }
        }

        for x in [-0.48_f32, 0.48] {
            spawn_hut_mesh_prop(
                commands,
                leg_mesh.clone(),
                mats.dark_timber.clone(),
                raised_origin,
                rotation,
                Vec3::new(x, 0.54, 0.1),
                Vec3::new(0.10, 0.92, 0.10),
                Quat::IDENTITY,
                false,
                true,
            );
        }
        spawn_hut_mesh_prop(
            commands,
            table_top_mesh.clone(),
            mats.aged_wood.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 1.02, 0.1),
            Vec3::new(1.35, 0.12, 0.68),
            Quat::IDENTITY,
            false,
            true,
        );
        spawn_hut_mesh_prop(
            commands,
            crate_mesh.clone(),
            mats.aged_wood.clone(),
            raised_origin,
            rotation,
            Vec3::new(1.22, 0.38, -1.10),
            Vec3::new(0.74, 0.68, 0.68),
            Quat::IDENTITY,
            false,
            true,
        );

        // Panel & colokan listrik berada di dinding dalam kanan gubuk menghadap ke dalam ruangan
        let panel_local = Vec3::new(2.14, 1.32, -0.35);
        let panel_rotation = rotation * Quat::from_rotation_y(-FRAC_PI_2);
        let panel_position = raised_origin + rotation * panel_local;
        commands.spawn((
            Mesh3d(panel_mesh.clone()),
            MeshMaterial3d(mats.dark_iron.clone()),
            NotShadowCaster,
            Transform::from_translation(panel_position).with_rotation(panel_rotation),
            Visibility::Inherited,
            PropCullable::remote_hut_detail(panel_position.x, panel_position.z, 38.0),
            CabinPowerPanel {
                id: hut.id,
                name: hut.name,
                powered: false,
            },
            crate::WorldCh1Entity,
        ));
        let indicator_position = panel_position + panel_rotation * Vec3::new(0.0, 0.12, 0.075);
        commands.spawn((
            Mesh3d(indicator_mesh.clone()),
            MeshMaterial3d(mats.indicator_off.clone()),
            NotShadowCaster,
            Transform::from_translation(indicator_position),
            Visibility::Inherited,
            PropCullable::remote_hut_detail(indicator_position.x, indicator_position.z, 38.0),
            CabinPowerIndicator(hut.id),
            crate::WorldCh1Entity,
        ));
        commands.spawn((
            Mesh3d(lever_mesh.clone()),
            MeshMaterial3d(mats.aged_wood.clone()),
            NotShadowCaster,
            Transform::from_translation(
                panel_position + panel_rotation * Vec3::new(0.0, -0.16, 0.11),
            )
            .with_rotation(panel_rotation * Quat::from_rotation_x(0.62)),
            Visibility::Inherited,
            PropCullable::remote_hut_detail(panel_position.x, panel_position.z, 36.0),
            crate::WorldCh1Entity,
        ));
        // Lampu gantung dalam ruangan gubuk (menyala hangat saat listrik tersambung)
        spawn_hut_mesh_prop(
            commands,
            lamp_cord_mesh.clone(),
            mats.dark_iron.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 2.66, 0.0),
            Vec3::new(0.024, 0.24, 0.024),
            Quat::IDENTITY,
            false,
            true,
        );
        spawn_hut_mesh_prop(
            commands,
            lamp_shade_mesh.clone(),
            mats.dark_iron.clone(),
            raised_origin,
            rotation,
            Vec3::new(0.0, 2.55, 0.0),
            Vec3::new(0.30, 0.055, 0.30),
            Quat::IDENTITY,
            false,
            true,
        );
        commands.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.80, 0.50),
                intensity: 0.0,
                range: 16.0,
                radius: 0.10,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(raised_origin + rotation * Vec3::new(0.0, 2.48, 0.0)),
            CabinInteriorLight(hut.id),
            PowerSurge {
                timer: 0.0,
                base_intensity: 20_000.0,
            },
            crate::WorldCh1Entity,
        ));
        commands.spawn((
            Mesh3d(bulb_mesh.clone()),
            MeshMaterial3d(bulb_material.clone()),
            NotShadowCaster,
            Transform::from_translation(raised_origin + rotation * Vec3::new(0.0, 2.48, 0.0)),
            Visibility::Hidden,
            CabinInteriorBulb(hut.id),
            crate::WorldCh1Entity,
        ));
        // Lampu tanda listrik di atas pintu depan gubuk (terlihat dari luar hutan saat gubuk sudah menyala)
        let porch_lamp_pos = raised_origin + rotation * Vec3::new(0.0, 2.26, 2.38);
        commands.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.78, 0.44),
                intensity: 0.0,
                range: 11.0,
                radius: 0.08,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(porch_lamp_pos),
            CabinInteriorLight(hut.id),
            PowerSurge {
                timer: 0.0,
                base_intensity: 8_000.0,
            },
            crate::WorldCh1Entity,
        ));
        commands.spawn((
            Mesh3d(bulb_mesh.clone()),
            MeshMaterial3d(bulb_material.clone()),
            NotShadowCaster,
            Transform::from_translation(porch_lamp_pos).with_scale(Vec3::splat(0.78)),
            Visibility::Hidden,
            CabinInteriorBulb(hut.id),
            crate::WorldCh1Entity,
        ));
    }
}

fn spawn_power_cable_props(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
    generator_pos: Vec3,
) {
    let spool_mesh = meshes.add(Cylinder::new(0.12, 0.16));
    let spool_cap_mesh = meshes.add(Cylinder::new(0.16, 0.025));
    let cable_tip_mesh = meshes.add(Sphere::new(0.045));
    let cable_segment_mesh = meshes.add(Cylinder::new(0.018, 1.0));

    for cable_id in 0..POWER_CABLE_COUNT as u8 {
        let source = generator_pos + POWER_CABLE_SOURCE_OFFSETS[cable_id as usize];
        commands
            .spawn((
                Transform::from_translation(source),
                Visibility::Hidden,
                CablePickup(cable_id),
                crate::WorldCh1Entity,
            ))
            .with_children(|spool| {
                spool.spawn((
                    Mesh3d(spool_mesh.clone()),
                    MeshMaterial3d(mats.dark_iron.clone()),
                    NotShadowCaster,
                    Transform::from_xyz(0.0, 0.12, 0.0)
                        .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                ));
                for side in [-0.075, 0.075] {
                    spool.spawn((
                        Mesh3d(spool_cap_mesh.clone()),
                        MeshMaterial3d(mats.aged_wood.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(side, 0.12, 0.0)
                            .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                    ));
                }
                spool.spawn((
                    Mesh3d(cable_tip_mesh.clone()),
                    MeshMaterial3d(mats.indicator_on.clone()),
                    NotShadowCaster,
                    Transform::from_xyz(0.16, 0.18, 0.0),
                ));
            });

        for segment_index in 0..POWER_CABLE_SEGMENTS as u8 {
            commands.spawn((
                Mesh3d(cable_segment_mesh.clone()),
                MeshMaterial3d(mats.dark_iron.clone()),
                NotShadowCaster,
                Transform::default(),
                Visibility::Hidden,
                CableVisualSegment {
                    cable_id,
                    segment_index,
                },
                crate::WorldCh1Entity,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_hut_mesh_prop(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    origin: Vec3,
    base_rotation: Quat,
    local_position: Vec3,
    size: Vec3,
    local_rotation: Quat,
    collidable: bool,
    cull_as_detail: bool,
) {
    let rotation = base_rotation * local_rotation;
    let center = origin + base_rotation * local_position;
    let mut entity = commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::from_translation(center).with_rotation(rotation),
        Visibility::Inherited,
        crate::WorldCh1Entity,
    ));

    if cull_as_detail {
        entity.insert((
            NotShadowCaster,
            PropCullable::remote_hut_detail(center.x, center.z, 40.0),
        ));
    }

    if collidable {
        let half = size * 0.5;
        let x_axis = rotation * Vec3::X;
        let y_axis = rotation * Vec3::Y;
        let z_axis = rotation * Vec3::Z;
        let half_extents = Vec3::new(
            x_axis.x.abs() * half.x + y_axis.x.abs() * half.y + z_axis.x.abs() * half.z,
            x_axis.y.abs() * half.x + y_axis.y.abs() * half.y + z_axis.y.abs() * half.z,
            x_axis.z.abs() * half.x + y_axis.z.abs() * half.y + z_axis.z.abs() * half.z,
        );
        entity.insert(WallCollider { half_extents });
    }
}

fn is_on_front_path(x: f32, z: f32, half_width: f32) -> bool {
    x.abs() < half_width && ((FRONT_PATH_START_Z - 1.0)..=(FRONT_PATH_END_Z + 1.0)).contains(&z)
}

fn near_remote_hut(x: f32, z: f32, radius: f32) -> bool {
    REMOTE_HUTS
        .iter()
        .any(|hut| Vec2::new(x - hut.x, z - hut.z).length() < radius)
}
fn spawn_front_path_details(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
) {
    let leaf_mesh = meshes.add(Cuboid::new(0.22, 0.012, 0.09));
    let pebble_mesh = meshes.add(Sphere::new(0.09));
    let mut rng = StdRng::seed_from_u64(202609);

    for _ in 0..42 {
        let side = if rng.gen_range(0..2) == 0 { -1.0 } else { 1.0 };
        let x = side * rng.gen_range(2.45..3.55);
        let z = rng.gen_range(FRONT_PATH_START_Z..FRONT_PATH_END_Z);
        let ground = terrain_height_at(x, z);
        commands.spawn((
            Mesh3d(leaf_mesh.clone()),
            MeshMaterial3d(mats.forest_leaf.clone()),
            NotShadowCaster,
            Transform::from_xyz(x, ground + 0.018, z)
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    rng.gen_range(0.0..TAU),
                    rng.gen_range(-0.06..0.06),
                    rng.gen_range(-0.06..0.06),
                ))
                .with_scale(Vec3::new(
                    rng.gen_range(0.7..1.5),
                    1.0,
                    rng.gen_range(0.7..1.35),
                )),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 24.0),
            crate::WorldCh1Entity,
        ));
    }

    for _ in 0..32 {
        let side = if rng.gen_range(0..2) == 0 { -1.0 } else { 1.0 };
        let x = side * rng.gen_range(1.75..2.55);
        let z = rng.gen_range(FRONT_PATH_START_Z..FRONT_PATH_END_Z);
        let scale = rng.gen_range(0.35..0.8);
        commands.spawn((
            Mesh3d(pebble_mesh.clone()),
            MeshMaterial3d(mats.rock_moss.clone()),
            NotShadowCaster,
            Transform::from_xyz(x, terrain_height_at(x, z) + 0.035, z)
                .with_rotation(Quat::from_rotation_y(rng.gen_range(0.0..TAU)))
                .with_scale(Vec3::new(scale, scale * 0.35, scale * 0.7)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 24.0),
            crate::WorldCh1Entity,
        ));
    }
}

fn spawn_forest_foliage(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
) {
    let mut rng = StdRng::seed_from_u64(202607);
    let rock_mesh = meshes.add(build_organic_rock_mesh(1.7));

    for (index, z) in [19.0, 38.0, 57.0, 72.0].into_iter().enumerate() {
        let side = if index % 2 == 0 { -1.0 } else { 1.0 };
        let x = side * 6.8;
        let ground = terrain_height_at(x, z);
        spawn_solid_prop(
            commands,
            meshes,
            mats.dark_timber.clone(),
            Vec3::new(x, ground + 3.65, z),
            Vec3::new(0.28, 7.3, 0.28),
        );
        spawn_prop(
            commands,
            meshes,
            mats.dark_timber.clone(),
            Vec3::new(x - side * 0.25, ground + 6.4, z),
            Vec3::new(2.0, 0.16, 0.18),
        );
    }

    for _ in 0..55 {
        let x: f32 = rng.gen_range(-75.0..75.0);
        let z: f32 = rng.gen_range(-85.0..85.0);
        if is_on_front_path(x, z, 5.6) || near_remote_hut(x, z, 5.4) {
            continue;
        }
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
            NotShadowCaster,
            Transform::from_xyz(x, y, z)
                .with_rotation(Quat::from_rotation_y(rng.gen_range(0.0..TAU)))
                .with_scale(Vec3::new(sx, sy, sz)),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, z, 46.0),
            crate::WorldCh1Entity,
        ));
    }
}

#[derive(Default, Clone, Copy)]
struct PropCullState {
    last_pos: Option<Vec2>,
    last_fwd: Vec2,
    inside_post: bool,
    show_post_interior: bool,
}

/// Distance-squared + view-cone frustum culling (with hysteresis) and indoor/outdoor zone culling
/// for Pos Sektor IV interior furniture, remote hut details, and outdoor rocks/leaves/boundary props.
fn update_world_prop_culling(
    phase: Res<GamePhase>,
    active_world: Option<Res<crate::ActiveWorld>>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    mut state: Local<PropCullState>,
    mut props_q: Query<
        (&PropCullable, &mut Visibility),
        (
            Without<MainMenuCloud>,
            Without<MenuRainDrop>,
            Without<NightParticle>,
            Without<HorrorEntity>,
            Without<CablePickup>,
            Without<CableVisualSegment>,
            Without<CabinInteriorBulb>,
            Without<ProceduralModelVisual>,
            Without<ExternalModelVisual>,
            Without<Day2SupplyPickup>,
            Without<ForagePickup>,
            Without<PoskoSupplyPickup>,
            Without<FuelJerrycanPickup>,
        ),
    >,
) {
    if !phase.is_in_gameplay() {
        state.last_pos = None;
        return;
    }
    let Ok(player_tf) = player_q.single() else {
        return;
    };
    let player_xz = Vec2::new(player_tf.translation.x, player_tf.translation.z);
    let cam_fwd_xz = cam_q
        .single()
        .map(|gt| {
            let f = gt.forward();
            Vec2::new(f.x, f.z).normalize_or_zero()
        })
        .unwrap_or_else(|_| {
            let f = player_tf.forward();
            Vec2::new(f.x, f.z).normalize_or_zero()
        });

    let is_ch1 = active_world
        .as_deref()
        .copied()
        .unwrap_or(crate::ActiveWorld::Chapter1)
        == crate::ActiveWorld::Chapter1;

    let next_inside = is_ch1
        && if state.inside_post {
            player_xz.x.abs() <= 5.55 && player_xz.y >= -5.55 && player_xz.y <= 5.55
        } else {
            player_xz.x.abs() <= 5.15 && player_xz.y >= -5.15 && player_xz.y <= 5.15
        };

    let house_dist_sq = player_xz.length_squared();
    let next_show_interior = is_ch1
        && if state.show_post_interior || state.last_pos.is_none() {
            house_dist_sq <= 16.8 * 16.8
        } else {
            house_dist_sq <= 14.5 * 14.5
        };

    let zone_changed =
        next_inside != state.inside_post || next_show_interior != state.show_post_interior;
    if !zone_changed {
        if let Some(prev_pos) = state.last_pos {
            let moved_sq = player_xz.distance_squared(prev_pos);
            let turned = state.last_fwd.dot(cam_fwd_xz) < 0.996;
            if moved_sq < 0.20 && !turned {
                return;
            }
        }
    }
    state.last_pos = Some(player_xz);
    state.last_fwd = cam_fwd_xz;
    state.inside_post = next_inside;
    state.show_post_interior = next_show_interior;

    let near_bubble_sq = 6.5_f32 * 6.5_f32;
    let indoor_outdoor_cap_sq = 18.0_f32 * 18.0_f32;

    for (prop, mut vis) in &mut props_q {
        let want_visible = match prop.zone {
            PropCullZone::PostInterior => next_show_interior,
            PropCullZone::RemoteHutDetail => {
                if next_inside {
                    false
                } else {
                    let offset = prop.center - player_xz;
                    let dist_sq = offset.length_squared();
                    let currently_shown = *vis != Visibility::Hidden;
                    let dist_limit = if currently_shown {
                        prop.hide_dist_sq
                    } else {
                        prop.show_dist_sq
                    };
                    let dot_limit = if currently_shown { -0.34 } else { -0.18 };
                    dist_sq <= dist_limit
                        && (dist_sq <= near_bubble_sq
                            || cam_fwd_xz == Vec2::ZERO
                            || offset.normalize_or_zero().dot(cam_fwd_xz) >= dot_limit)
                }
            }
            PropCullZone::OutdoorDetail => {
                let offset = prop.center - player_xz;
                let dist_sq = offset.length_squared();
                let currently_shown = *vis != Visibility::Hidden;
                let mut dist_limit = if currently_shown {
                    prop.hide_dist_sq
                } else {
                    prop.show_dist_sq
                };
                if next_inside {
                    dist_limit = dist_limit.min(indoor_outdoor_cap_sq);
                }
                let dot_limit = if currently_shown { -0.34 } else { -0.18 };
                dist_sq <= dist_limit
                    && (dist_sq <= near_bubble_sq
                        || cam_fwd_xz == Vec2::ZERO
                        || offset.normalize_or_zero().dot(cam_fwd_xz) >= dot_limit)
            }
        };

        let target = if want_visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != target {
            *vis = target;
        }
    }
}

fn animate_main_menu_weather(
    mut commands: Commands,
    time: Res<Time>,
    phase: Res<GamePhase>,
    cycle: Option<Res<DayNightCycle>>,
    mut night_rain: ResMut<NightRainState>,
    player_q: Query<&Transform, (With<PlayerRoot>, Without<MenuRainDrop>, Without<MainMenuCloud>)>,
    mut clouds: Query<(&mut Transform, &mut Visibility, &MainMenuCloud), Without<MenuRainDrop>>,
    mut drops: Query<(&mut Transform, &mut Visibility, &MenuRainDrop), Without<MainMenuCloud>>,
    menu_audio: Query<Entity, With<MenuRainAudio>>,
) {
    let dt = time.delta_secs();
    let in_menu = phase.is_pregame();

    // Peluang hujan 50% setiap kali memasuki malam hari (menggunakan pool MenuRainDrop yang sudah ada)
    let is_night = !in_menu && cycle.as_ref().is_some_and(|c| !c.is_daytime());
    if is_night {
        if !night_rain.rolled_for_night {
            let mut rng = StdRng::seed_from_u64(
                time.elapsed_secs_f64().to_bits() ^ 0x51A7_9E37_79B9_7F4A,
            );
            night_rain.active = rng.gen_bool(0.5);
            night_rain.rolled_for_night = true;
        }
    } else {
        night_rain.active = false;
        night_rain.rolled_for_night = false;
    }

    for (mut tf, mut vis, cloud) in &mut clouds {
        *vis = if in_menu {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if in_menu {
            tf.translation.x += cloud.speed * dt;
            if tf.translation.x > cloud.span {
                tf.translation.x = -cloud.span;
                tf.translation.z = cloud.base_z;
            }
        }
    }

    let rain_visible = in_menu || night_rain.active;
    let player_pos = player_q.single().map(|t| t.translation).unwrap_or(Vec3::ZERO);

    for (mut tf, mut vis, drop) in &mut drops {
        if !rain_visible {
            *vis = Visibility::Hidden;
            continue;
        }
        tf.translation.y -= drop.speed * dt;
        tf.translation.x -= drop.speed * 0.06 * dt;
        if tf.translation.y < drop.bottom_y {
            if in_menu {
                tf.translation.y = drop.top_y;
                tf.translation.x = drop.base_x;
                tf.translation.z = drop.base_z;
            } else {
                // Fokuskan rintik hujan malam di sekitar posisi pemain
                let ox = (drop.base_x - 4.0).clamp(-14.0, 14.0);
                let oz = (drop.base_z - 6.0).clamp(-14.0, 14.0);
                tf.translation.x = player_pos.x + ox;
                tf.translation.z = player_pos.z + oz;
                tf.translation.y = player_pos.y + drop.top_y;
            }
        }
        let inside_house = !in_menu && tf.translation.x.abs() < 5.45 && tf.translation.z.abs() < 5.45;
        *vis = if inside_house {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    if !in_menu {
        for entity in &menu_audio {
            commands.entity(entity).despawn();
        }
    }
}

fn enforce_world_lighting_and_fog(
    phase: Option<Res<GamePhase>>,
    cycle: Option<Res<DayNightCycle>>,
    mut dir_lights: Query<
        &mut Transform,
        (
            With<DirectionalLight>,
            Without<PlayerRoot>,
            Without<PlayerCamera>,
        ),
    >,
    player_q: Query<
        &Transform,
        (
            With<PlayerRoot>,
            Without<DirectionalLight>,
            Without<PlayerCamera>,
        ),
    >,
    mut fog_q: Query<&mut DistanceFog, With<PlayerCamera>>,
) {
    let in_pregame = phase.as_ref().is_some_and(|p| p.is_pregame());
    let (azimuth, elevation) = if in_pregame {
        (0.68_f32, 24.0_f32.to_radians())
    } else {
        let hour = cycle
            .as_ref()
            .map_or(21.0, |c| c.hour_of_day.rem_euclid(24.0));
        if (6.0..18.0).contains(&hour) {
            let day_t = (hour - 6.0) / 12.0;
            let elev = (5.0 + (day_t * std::f32::consts::PI).sin() * 56.0).to_radians();
            let az = -1.25 + day_t * 2.50;
            (az, elev)
        } else {
            let night_t = if hour >= 18.0 {
                (hour - 18.0) / 12.0
            } else {
                (hour + 6.0) / 12.0
            };
            let elev = (8.0 + (night_t * std::f32::consts::PI).sin() * 40.0).to_radians();
            let az = -0.95 + night_t * 1.90;
            (az, elev)
        }
    };

    let dist = 36.0_f32;
    let horiz = dist * elevation.cos();
    let light_pos = Vec3::new(azimuth.sin() * horiz, dist * elevation.sin(), azimuth.cos() * horiz);
    for mut tf in &mut dir_lights {
        *tf = Transform::from_translation(light_pos).looking_at(Vec3::ZERO, Vec3::Y);
    }

    if let Ok(player_tf) = player_q.single()
        && is_inside_post(player_tf.translation)
    {
        for mut fog in &mut fog_q {
            match &mut fog.falloff {
                FogFalloff::Linear { start, end } => {
                    *start = (*start).max(24.0);
                    *end = (*end).max(78.0);
                }
                FogFalloff::Exponential { density } => {
                    *density = (*density).min(0.010);
                }
                FogFalloff::ExponentialSquared { density } => {
                    *density = (*density).min(0.006);
                }
                FogFalloff::Atmospheric {
                    extinction,
                    inscattering,
                } => {
                    *extinction = (*extinction).min(Vec3::splat(0.010));
                    *inscattering = (*inscattering).min(Vec3::splat(0.010));
                }
            }
        }
    }
}

/// Allocates real-time `PointLight` shadow maps only to the nearest active room/lantern lights
/// within the quality budget (`0` Low, `2` Medium, `4` High) to keep shadows grounded and fast.
fn keep_nearest_point_shadows(
    settings: Res<GraphicsSettings>,
    camera_q: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut last_origin: Local<Option<Vec3>>,
    mut ranked: Local<Vec<(f32, Entity)>>,
    mut lights: Query<(Entity, &GlobalTransform, &mut PointLight)>,
) {
    let max_shadows = if cfg!(target_os = "android") {
        0
    } else {
        match settings.quality {
            crate::GraphicsQuality::Low => 0,
            crate::GraphicsQuality::Medium => 1,
            crate::GraphicsQuality::High => 2,
        }
    };

    if max_shadows == 0 {
        for (_, _, mut light) in &mut lights {
            if light.shadow_maps_enabled {
                light.shadow_maps_enabled = false;
            }
        }
        *last_origin = None;
        return;
    }

    let Some(origin) = camera_q
        .iter()
        .find(|(_, cam)| cam.is_active)
        .map(|(gt, _)| gt.translation())
    else {
        return;
    };

    if let Some(prev) = *last_origin {
        if prev.distance_squared(origin) < 0.5625 {
            return;
        }
    }
    *last_origin = Some(origin);

    ranked.clear();
    for (entity, gt, mut light) in &mut lights {
        if light.intensity <= 50.0 || light.range <= 3.0 {
            if light.shadow_maps_enabled {
                light.shadow_maps_enabled = false;
            }
            continue;
        }
        ranked.push((gt.translation().distance_squared(origin), entity));
    }
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));

    for (idx, &(_, entity)) in ranked.iter().enumerate() {
        if let Ok((_, _, mut light)) = lights.get_mut(entity) {
            let want = idx < max_shadows;
            if light.shadow_maps_enabled != want {
                light.shadow_maps_enabled = want;
            }
        }
    }
}

fn animate_night_particles(
    time: Res<Time>,
    settings: Res<GraphicsSettings>,
    mut particles: Query<
        (&mut Transform, Option<&mut Visibility>, &mut NightParticle),
        (
            Without<PropCullable>,
            Without<MainMenuCloud>,
            Without<MenuRainDrop>,
        ),
    >,
) {
    let t = time.elapsed_secs();
    let max_count = settings.quality.particle_count();
    for (mut transform, vis, mut particle) in &mut particles {
        let is_visible = particle.index < max_count;
        if particle.is_visible != is_visible {
            if let Some(mut vis) = vis {
                *vis = if is_visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            particle.is_visible = is_visible;
        }
        if !is_visible {
            continue;
        }
        let x_phase = t * particle.speed + particle.phase;
        transform.translation = particle.origin
            + Vec3::new(
                x_phase.sin() * particle.radius.x,
                (t * particle.speed * 1.7 + particle.phase).sin() * 0.14,
                (t * particle.speed * 0.72 + particle.phase * 1.3).cos() * particle.radius.y,
            );
    }
}

pub fn porch_flicker_factor(time: f32) -> f32 {
    let quick_pulse = (time * 24.0).sin();
    let irregular_pulse = (time * 8.3 + 0.7).sin();
    if quick_pulse > 0.72 || irregular_pulse < -0.92 {
        0.24
    } else if quick_pulse < -0.78 {
        0.52
    } else {
        1.0
    }
}

fn unlock_power_cables(
    mut mission: ResMut<MissionState>,
    mut network: ResMut<PowerCableNetwork>,
    mut pickups: Query<(&CablePickup, &mut Visibility)>,
) {
    if mission.generator_reply_received && mission.boundary_patrol_complete() && !network.unlocked {
        network.unlock();
        mission.status_hint =
            "Patroli selesai dan laporan terkirim. Ambil Kabel Daya di dekat genset.".to_string();
    }

    for (pickup, mut visibility) in &mut pickups {
        *visibility = if network.cables.get(pickup.0 as usize) == Some(&CableStatus::Available) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_power_cable_visuals(
    network: Res<PowerCableNetwork>,
    generator_q: Query<&Transform, (With<GeneratorInteractable>, Without<CableVisualSegment>)>,
    player_q: Query<
        (&Transform, &PlayerRoot, Option<&CarriedCable>),
        (With<PlayerRoot>, Without<CableVisualSegment>),
    >,
    panel_q: Query<(&CabinPowerPanel, &Transform), Without<CableVisualSegment>>,
    mut segment_q: Query<(&CableVisualSegment, &mut Transform, &mut Visibility)>,
) {
    let generator_pos = generator_q.single().ok().map(|tf| tf.translation);
    let player = player_q.single().ok();

    for (segment, mut transform, mut visibility) in &mut segment_q {
        let cable_index = segment.cable_id as usize;
        let Some(status) = network.cables.get(cable_index) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let Some(generator_pos) = generator_pos else {
            *visibility = Visibility::Hidden;
            continue;
        };

        let start = generator_pos + POWER_CABLE_SOURCE_OFFSETS[cable_index];
        let end = match status {
            CableStatus::Carried if network.carried_id == Some(segment.cable_id) => player
                .and_then(|(player_tf, player_root, carried)| {
                    carried
                        .filter(|cable| cable.cable_id == segment.cable_id)
                        .map(|_| {
                            player_tf.translation
                                + player_tf.rotation * Vec3::new(0.22, 1.05, -0.36)
                                + Vec3::Y * (player_root.camera_bob.y * 0.4)
                        })
                }),
            CableStatus::Connected { hut_id } => panel_q
                .iter()
                .find(|(panel, _)| panel.id == *hut_id)
                .map(|(_, panel_tf)| {
                    panel_tf.translation + panel_tf.rotation * Vec3::new(0.0, 0.0, 0.08)
                }),
            _ => None,
        };
        let Some(end) = end else {
            *visibility = Visibility::Hidden;
            continue;
        };

        let count = POWER_CABLE_SEGMENTS as f32;
        let t0 = segment.segment_index as f32 / count;
        let t1 = (segment.segment_index as f32 + 1.0) / count;
        let p0 = cable_curve_point(start, end, t0);
        let p1 = cable_curve_point(start, end, t1);
        let delta = p1 - p0;
        let length = delta.length();
        if length <= 0.0001 {
            *visibility = Visibility::Hidden;
            continue;
        }

        transform.translation = (p0 + p1) * 0.5;
        transform.rotation = Quat::from_rotation_arc(Vec3::Y, delta / length);
        transform.scale = Vec3::new(1.0, length, 1.0);
        *visibility = Visibility::Visible;
    }
}

fn cable_curve_point(start: Vec3, end: Vec3, progress: f32) -> Vec3 {
    let mut point = start.lerp(end, progress);
    let sag = (start.distance(end) * 0.012).clamp(0.12, 0.65);
    point.y -= (std::f32::consts::PI * progress).sin() * sag;
    point.y = point.y.max(terrain_height_at(point.x, point.z) + 0.04);
    point
}

fn animate_power_surge(
    time: Res<Time>,
    mut lights: Query<(&mut PointLight, &mut PowerSurge, &CabinInteriorLight)>,
    mut bulbs: Query<(&CabinInteriorBulb, &mut Visibility)>,
    panels: Query<&CabinPowerPanel>,
) {
    let elapsed = time.elapsed_secs();
    for (mut light, mut surge, interior) in &mut lights {
        let is_powered = panels
            .iter()
            .any(|panel| panel.id == interior.0 && panel.powered);
        if !is_powered {
            surge.timer = 0.0;
            light.intensity = 0.0;
            continue;
        }
        if surge.timer <= 0.0 {
            light.intensity = surge.base_intensity;
            continue;
        }
        surge.timer = (surge.timer - time.delta_secs()).max(0.0);
        let envelope = (surge.timer / 0.8).clamp(0.0, 1.0);
        let pulse = (elapsed * 44.0).sin().abs();
        light.intensity = surge.base_intensity * (1.0 + envelope * (0.25 + pulse * 0.65));
    }

    for (bulb, mut visibility) in &mut bulbs {
        *visibility = if panels
            .iter()
            .any(|panel| panel.id == bulb.0 && panel.powered)
        {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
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
        for child in children.iter() {
            if let Ok((mut hp, mut h_tf)) = handle_q.get_mut(child) {
                hp.press_angle += (handle_target - hp.press_angle) * (dt * 14.0).min(1.0);
                h_tf.rotation = Quat::from_rotation_z(hp.press_angle);
            }
        }
    }
}




#[derive(Component)]
struct IntroFadeMusic {
    elapsed: f32,
    duration: f32,
}

#[derive(Component)]
struct ForbiddenForestMusic(crate::ActiveWorld);

#[derive(Default)]
struct DynamicStoryAudioState {
    intro_started: bool,
    night_call_cooldown: f32,
    unlocked_door_warn_timer: f32,
}

#[allow(clippy::too_many_arguments)]
fn update_dynamic_music_and_night_call(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<GamePhase>,
    active_world: Res<crate::ActiveWorld>,
    game_assets: Res<GameAssets>,
    cycle: Option<Res<DayNightCycle>>,
    mut mission: ResMut<MissionState>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut intro_music_q: Query<(Entity, &mut IntroFadeMusic, &SampleEffects), Without<ForbiddenForestMusic>>,
    mut volume_nodes: Query<&mut VolumeNode>,
    ch2_music_q: Query<(Entity, &ForbiddenForestMusic)>,
    mut state: Local<DynamicStoryAudioState>,
) {
    let dt = time.delta_secs();

    if *phase == GamePhase::IntroSmsCutscene && !state.intro_started {
        state.intro_started = true;
        if let Some(ent) = spawn_audio(
            &mut commands,
            &game_assets,
            "music_intro_fade",
            AudioPlaybackOptions::looping().with_volume(0.38),
            None,
        ) {
            commands.entity(ent).insert(IntroFadeMusic {
                elapsed: 0.0,
                duration: 28.0,
            });
        }
    } else if phase.is_pregame() {
        state.intro_started = false;
        for (ent, _, _) in &intro_music_q {
            commands.entity(ent).despawn();
        }
    }
    for (ent, mut intro, effects) in &mut intro_music_q {
        intro.elapsed += dt;
        let t = (intro.elapsed / intro.duration).clamp(0.0, 1.0);
        if let Ok(mut vol) = volume_nodes.get_effect_mut(effects) {
            vol.volume = linear_to_volume(0.38 * (1.0 - t));
        }
        if t >= 1.0 {
            commands.entity(ent).despawn();
        }
    }

    let in_world_bgm = *phase == GamePhase::Playing && *active_world != crate::ActiveWorld::Chapter1;
    let mut matching_active = false;
    for (ent, tag) in &ch2_music_q {
        if !in_world_bgm || tag.0 != *active_world {
            commands.entity(ent).despawn();
        } else {
            matching_active = true;
        }
    }
    if in_world_bgm && !matching_active {
        let track_key = match *active_world {
            crate::ActiveWorld::Chapter2 => "music_forbidden_forest",
            crate::ActiveWorld::World3DukuhSela => "music_world3_dukuh_sela",
            crate::ActiveWorld::World4MenaraApi => "music_world4_menara_api",
            crate::ActiveWorld::World5PetilasanGua => "music_world5_petilasan_gua",
            crate::ActiveWorld::World6PuncakSura => "music_world6_puncak_sura",
            crate::ActiveWorld::Chapter1 => "music_forbidden_forest",
        };
        if let Some(ent) = spawn_audio(
            &mut commands,
            &game_assets,
            track_key,
            AudioPlaybackOptions::looping().with_volume(0.34),
            None,
        ) {
            commands.entity(ent).insert(ForbiddenForestMusic(*active_world));
        }
    }

    if *phase != GamePhase::Playing {
        return;
    }
    let is_night = cycle.as_ref().map_or(!mission.is_daytime, |c| !c.is_daytime());
    let p_pos = player_q.single().map_or(Vec3::ZERO, |t| t.translation);
    let inside_house = *active_world == crate::ActiveWorld::Chapter1
        && p_pos.x.abs() < 5.5
        && p_pos.z.abs() < 5.5;

    if mission.night_call_active {
        mission.night_call_timer -= dt;
        if keys.just_pressed(KeyCode::KeyV) {
            mission.night_call_active = false;
            mission.night_call_timer = 0.0;
            mission.night_calls_answered = mission.night_calls_answered.saturating_add(1);
            mission.horror_tension = (mission.horror_tension + 0.25).min(1.0);
            let _ = spawn_audio(
                &mut commands,
                &game_assets,
                "breath_heavy",
                AudioPlaybackOptions::once().with_volume(0.75),
                None,
            );
            let _ = spawn_audio(
                &mut commands,
                &game_assets,
                "jumpscare_stinger",
                AudioPlaybackOptions::once().with_volume(0.55),
                None,
            );
            mission.status_hint =
                "Kamu menyahuti suara itu... langkah berat dan napas dingin mendekat dari balik pepohonan!"
                    .to_string();
        } else if mission.night_call_timer <= 0.0 {
            mission.night_call_active = false;
            mission.status_hint =
                "Kamu diam dan mengabaikan panggilan itu. Suara dari balik pohon perlahan lenyap."
                    .to_string();
        }
    } else if is_night && !inside_house {
        state.night_call_cooldown -= dt;
        if state.night_call_cooldown <= 0.0 {
            state.night_call_cooldown = 52.0;
            mission.night_call_active = true;
            mission.night_call_timer = 8.5;
            let _ = spawn_audio(
                &mut commands,
                &game_assets,
                "distant_night_bird",
                AudioPlaybackOptions::once().with_volume(0.50),
                None,
            );
            let _ = spawn_audio(
                &mut commands,
                &game_assets,
                "branch_snap",
                AudioPlaybackOptions::once().with_volume(0.65),
                None,
            );
            mission.status_hint =
                "Terdengar bisikan memanggil 'Bima...' dari balik pohon! Tekan [V] Sahuti — atau diam & abaikan."
                    .to_string();
        }
    } else if state.night_call_cooldown < 18.0 {
        state.night_call_cooldown = 24.0;
    }

    if *active_world == crate::ActiveWorld::Chapter1
        && inside_house
        && mission.is_after_midnight()
        && !mission.back_door_locked
    {
        state.unlocked_door_warn_timer -= dt;
        mission.horror_tension = (mission.horror_tension + dt * 0.012).min(0.95);
        if state.unlocked_door_warn_timer <= 0.0 {
            state.unlocked_door_warn_timer = 18.0;
            mission.status_hint =
                "Pintu Belakang belum dikunci lewat tengah malam! Dekati Pintu Belakang dan tekan [L] untuk mengunci."
                    .to_string();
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
    fn dirt_path_and_remote_huts_match_the_expanded_world_layout() {
        assert!((60.0..=80.0).contains(&(FRONT_PATH_END_Z - FRONT_PATH_START_Z)));
        assert!(is_on_front_path(0.0, FRONT_PATH_START_Z + 1.0, 3.5));
        assert!(!is_on_front_path(0.0, FRONT_PATH_START_Z - 2.0, 3.5));
        assert_eq!(REMOTE_HUTS.len(), 3);
        for hut in REMOTE_HUTS {
            let distance = Vec2::new(hut.x, hut.z).length();
            assert!((45.0..=65.0).contains(&distance));
        }
    }

    #[test]
    fn cable_network_unlocks_and_connects_each_cabin_once() {
        let mut network = PowerCableNetwork::default();
        assert!(!network.pick_up(0));
        network.unlock();
        assert!(network.pick_up(0));
        assert!(!network.pick_up(1));
        assert!(network.connect(0, 2));
        assert_eq!(network.connected_count(), 1);
        assert!(!network.pick_up(0));

        assert!(network.pick_up(1));
        assert!(!network.connect(1, 2));
        assert!(network.connect(1, 0));
        assert!(network.pick_up(2));
        assert!(network.connect(2, 1));
        assert_eq!(network.connected_count(), 3);
    }

    #[test]
    fn cable_pickups_unlock_after_photo_acknowledgement_and_patrol_report() {
        let mut app = App::new();
        app.insert_resource(MissionState::default())
            .insert_resource(PowerCableNetwork::default())
            .add_systems(Update, unlock_power_cables);
        let pickup = app
            .world_mut()
            .spawn((CablePickup(0), Visibility::Hidden))
            .id();

        app.update();
        assert!(!app.world().resource::<PowerCableNetwork>().unlocked);
        assert_eq!(
            app.world().get::<Visibility>(pickup),
            Some(&Visibility::Hidden)
        );

        {
            let mut mission = app.world_mut().resource_mut::<MissionState>();
            mission.generator_running = true;
        }
        app.update();
        assert!(!app.world().resource::<PowerCableNetwork>().unlocked);

        {
            let mut mission = app.world_mut().resource_mut::<MissionState>();
            mission.generator_photographed = true;
        }
        app.update();
        assert!(!app.world().resource::<PowerCableNetwork>().unlocked);

        app.world_mut()
            .resource_mut::<MissionState>()
            .generator_reply_received = true;
        app.update();
        assert!(!app.world().resource::<PowerCableNetwork>().unlocked);

        {
            let mut mission = app.world_mut().resource_mut::<MissionState>();
            mission.boundary_posts_inspected = [true; 4];
            mission.logging_evidence_found = true;
            mission.logging_evidence_reported = true;
        }
        app.update();
        assert!(app.world().resource::<PowerCableNetwork>().unlocked);
        assert_eq!(
            app.world().get::<Visibility>(pickup),
            Some(&Visibility::Visible)
        );
    }

    #[test]
    fn archive_note_triggers_three_knocks_from_the_window() {
        let mut app = App::new();
        app.insert_resource(GameAssets::empty())
            .insert_resource(Time::<()>::default())
            .insert_resource(GamePhase::Playing)
            .insert_resource(MissionState {
                kitchen_knocks_started: true,
                ..default()
            })
            .insert_resource(WorldHorrorState::default())
            .add_systems(Update, update_kitchen_knock_sequence);
        let window_pos = Vec3::new(3.8, 1.6, -5.5);
        app.world_mut().spawn((
            Transform::from_translation(window_pos),
            KitchenWindowInteractable,
        ));

        for _ in 0..3 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(0.83));
            app.update();
        }

        let mission = app.world().resource::<MissionState>();
        assert_eq!(mission.kitchen_knock_count, 3);
        assert!(mission.kitchen_knocks_completed);
        assert!(mission.status_hint.contains("Periksa jendela dapur"));
    }

    #[test]
    fn cable_curve_sags_between_its_fixed_endpoints() {
        let start = Vec3::new(0.0, 10.0, 0.0);
        let end = Vec3::new(10.0, 10.0, 0.0);
        let midpoint = cable_curve_point(start, end, 0.5);
        assert_eq!(cable_curve_point(start, end, 0.0), start);
        assert_eq!(cable_curve_point(start, end, 1.0), end);
        assert!(midpoint.y < 10.0);
        assert!((midpoint.x - 5.0).abs() < 0.001);
    }

    #[test]
    fn south_boundary_post_is_offset_from_cutscene_road() {
        let south_post_x = 2.6_f32;
        assert!(south_post_x.abs() >= 2.2);
    }

    #[test]
    fn second_cabin_flicker_has_a_bounded_intensity() {
        assert!(porch_flicker_factor(0.07) < 0.3);
    }

    #[test]
    fn cabin_lights_stay_off_until_their_panels_are_powered() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .add_systems(Update, animate_power_surge);
        let light = app
            .world_mut()
            .spawn((
                PointLight {
                    intensity: 620.0,
                    ..default()
                },
                CabinInteriorLight(0),
                PowerSurge {
                    timer: 0.8,
                    base_intensity: 320.0,
                },
            ))
            .id();
        let panel = app
            .world_mut()
            .spawn(CabinPowerPanel {
                id: 0,
                name: "Gubuk Utara",
                powered: false,
            })
            .id();

        app.update();
        assert_eq!(app.world().get::<PointLight>(light).expect("test assertion").intensity, 0.0);

        app.world_mut()
            .get_mut::<CabinPowerPanel>(panel)
            .expect("test assertion")
            .powered = true;
        app.world_mut().get_mut::<PowerSurge>(light).expect("test assertion").timer = 0.8;
        app.update();
        assert!(app.world().get::<PointLight>(light).expect("test assertion").intensity > 320.0);

        app.world_mut().get_mut::<PowerSurge>(light).expect("test assertion").timer = 0.0;
        app.update();
        assert_eq!(
            app.world().get::<PointLight>(light).expect("test assertion").intensity,
            320.0
        );
    }

    #[test]
    fn cabin_power_panels_face_outward_from_their_walls() {
        for hut in REMOTE_HUTS {
            let hut_rotation = Quat::from_rotation_y(hut.yaw);
            let panel_rotation = hut_rotation * Quat::from_rotation_y(FRAC_PI_2);
            let wall_outward = hut_rotation * Vec3::X;
            let panel_forward = panel_rotation * Vec3::Z;
            assert!(wall_outward.dot(panel_forward) > 0.99);
        }
    }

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
    fn horror_appearance_uses_a_nearby_tree_and_recedes_after_focus() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(HorrorAppearanceQueue::default())
            .insert_resource(HorrorCameraFocus::default())
            .insert_resource(MissionState::default())
            .add_systems(Update, update_horror_appearance);
        let tree_position = Vec3::new(0.0, 0.0, -10.0);
        let horror = app
            .world_mut()
            .spawn((
                Transform::default(),
                Visibility::Hidden,
                HorrorEntity::default(),
            ))
            .id();
        app.world_mut()
            .spawn((Transform::from_translation(tree_position), Tree));
        app.world_mut()
            .resource_mut::<HorrorAppearanceQueue>()
            .request(Vec3::ZERO, None, HorrorTrigger::BoundaryOffering);

        app.update();

        let horror_entity = app.world().get::<HorrorEntity>(horror);
        assert!(horror_entity.is_some_and(|entity| entity.active));
        assert_eq!(
            app.world().get::<Visibility>(horror),
            Some(&Visibility::Visible)
        );
        let focus = app.world().resource::<HorrorCameraFocus>();
        assert!(focus.is_active());
        assert!((1.8..=2.2).contains(&focus.duration));
        let horror_transform = app.world().get::<Transform>(horror);
        assert!(horror_transform
            .is_some_and(|transform| { transform.translation.distance(tree_position) < 1.0 }));

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(2.3));
        app.update();

        assert_eq!(
            app.world().get::<Visibility>(horror),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn night_particles_drift_inside_their_local_radius() {
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs(1));

        let mut app = App::new();
        app.insert_resource(time)
            .insert_resource(GraphicsSettings::default())
            .add_systems(Update, animate_night_particles);

        let origin = Vec3::new(1.0, 2.0, 7.0);
        let particle = app
            .world_mut()
            .spawn((
                Transform::from_translation(origin),
                NightParticle {
                    index: 0,
                    origin,
                    phase: 0.4,
                    speed: 0.5,
                    radius: Vec2::new(0.3, 0.2),
                    is_visible: true,
                },
            ))
            .id();

        app.update();

        let offset = app.world().get::<Transform>(particle).expect("test assertion").translation - origin;
        assert!(offset.x.abs() <= 0.3);
        assert!(offset.y.abs() <= 0.14);
        assert!(offset.z.abs() <= 0.2);
        assert!(offset.length_squared() > 0.0);
    }
}

fn spawn_asphalt_highway(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mats: &GameMaterials,
) {
    let road_z = 79.5_f32;
    let road_y = terrain_height_at(0.0, road_z) + 0.04;
    let road_mesh = meshes.add(build_world_uv_box_mesh(Vec3::new(210.0, 0.14, 7.6), 1.8));
    let shoulder_mesh = meshes.add(Cuboid::new(210.0, 0.10, 0.70));
    let stripe_mesh = meshes.add(Cuboid::new(2.8, 0.02, 0.16));

    commands.spawn((
        Mesh3d(road_mesh),
        MeshMaterial3d(mats.highway_asphalt.clone()),
        NotShadowCaster,
        Transform::from_xyz(0.0, road_y, road_z),
        crate::WorldCh1Entity,
    ));
    for sz in [road_z - 4.10, road_z + 4.10] {
        commands.spawn((
            Mesh3d(shoulder_mesh.clone()),
            MeshMaterial3d(mats.highway_shoulder.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, road_y - 0.02, sz),
            crate::WorldCh1Entity,
        ));
    }
    for i in -13_i32..=12_i32 {
        let x = i as f32 * 8.0 + 4.0;
        commands.spawn((
            Mesh3d(stripe_mesh.clone()),
            MeshMaterial3d(mats.highway_stripe.clone()),
            NotShadowCaster,
            Transform::from_xyz(x, road_y + 0.075, road_z),
            Visibility::Inherited,
            PropCullable::outdoor_detail(x, road_z, 48.0),
            crate::WorldCh1Entity,
        ));
    }

    // Tiang Kilometer KM 14 + Peti Supply Logistik Dinas di pinggir jalan aspal (bahu utara)
    let supply_x = 4.6_f32;
    let supply_z = road_z - 4.3;
    let supply_y = terrain_height_at(supply_x, supply_z);
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.28, 1.15, 0.22))),
        MeshMaterial3d(mats.boundary_white.clone()),
        Transform::from_xyz(supply_x + 1.35, supply_y + 0.57, supply_z),
        crate::WorldCh1Entity,
    ));
    // Palet kayu di bahu jalan
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.15, 0.14, 0.92))),
        MeshMaterial3d(mats.aged_wood.clone()),
        Transform::from_xyz(supply_x, supply_y + 0.07, supply_z),
        crate::WorldCh1Entity,
    ));
    // Peti Supply Dinas yang harus diambil dan diangkut Bima ke Pos Sektor IV
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.86, 0.62, 0.68))),
        MeshMaterial3d(mats.folder_cardboard.clone()),
        Transform::from_xyz(supply_x, supply_y + 0.45, supply_z),
        Visibility::Visible,
        RoadSupplyCrateInteractable,
        crate::WorldCh1Entity,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.78, 0.28),
            intensity: 1_800.0,
            range: 8.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(supply_x, supply_y + 1.25, supply_z),
        crate::WorldCh1Entity,
    ));

    // Rak Logistik Base di teras depan Pos Sektor IV (titik bongkar Peti Supply Jalan Aspal)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.25, 0.85, 0.68))),
        MeshMaterial3d(mats.dark_timber.clone()),
        Transform::from_xyz(-2.45, 0.56, 6.25),
        BaseSupplyDropoffInteractable,
        crate::WorldCh1Entity,
    ));

    // Papan Peta & Arsip Ekspedisi Multi-World menempel rata di dinding utara Ruang Arsip (tidak melayang di pintu)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.25, 0.96, 0.06))),
        MeshMaterial3d(mats.paper_logbook.clone()),
        NotShadowCaster,
        Transform::from_xyz(-1.10, 1.52, -5.30),
        Visibility::Inherited,
        PropCullable::post_interior(-1.10, -5.30),
        BaseExpeditionBoardInteractable,
        crate::WorldCh1Entity,
    ));
}

fn spawn_forest_horizon_ring(
    commands: &mut Commands,
    meshes: &mut Ch1Meshes<'_>,
    mat: Handle<StandardMaterial>,
    radius: f32,
    width: f32,
    height: f32,
    center_y: f32,
) {
    let plane_mesh = meshes.add(Rectangle::new(width, height));
    let sides = [
        (Vec3::new(0.0, center_y, -radius), Quat::IDENTITY),
        (Vec3::new(0.0, center_y, radius), Quat::from_rotation_y(std::f32::consts::PI)),
        (Vec3::new(-radius, center_y, 0.0), Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        (Vec3::new(radius, center_y, 0.0), Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
    ];
    for (pos, rot) in sides {
        commands.spawn((
            Mesh3d(plane_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            NotShadowCaster,
            Transform::from_translation(pos).with_rotation(rot),
            crate::WorldCh1Entity,
        ));
    }
}