use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::light::NotShadowCaster;
use bevy::math::Vec3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{AsyncComputeTaskPool, Task, TaskPool};
use bevy_flora::{
    BackgroundPools, FloraPlugin, FloraShadows, FloraWind, LodDistances, LodSettings, PoolColors,
    PooledLook, PooledTree, TreePool, TreePreset,
};

use crate::meshes::{ch2_terrain_height_at, terrain_height_at};
use crate::player::{PlayerCamera, PlayerRoot};
use crate::textures::GameMaterials;
use crate::world_ch1::{Tree, WallCollider};
use crate::{ActiveWorld, GamePhase, GameplayVegetationState, GraphicsQuality, GraphicsSettings};

pub const CHUNK_SIZE_METERS: f32 = 12.0;
pub const FOREST_RADIUS_METERS: f32 = 103.0;
#[cfg(target_os = "android")]
pub const GRASS_SHOW_RADIUS: f32 = 18.0;
#[cfg(not(target_os = "android"))]
pub const GRASS_SHOW_RADIUS: f32 = 24.0;
#[cfg(target_os = "android")]
pub const GRASS_HIDE_RADIUS: f32 = 21.0;
#[cfg(not(target_os = "android"))]
pub const GRASS_HIDE_RADIUS: f32 = 27.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct GrassWindExtension {}

impl MaterialExtension for GrassWindExtension {
    fn vertex_shader() -> ShaderRef {
        "shaders/grass_wind.wesl".into()
    }
}

pub type GrassWindMaterial = ExtendedMaterial<StandardMaterial, GrassWindExtension>;

#[derive(Component)]
pub struct SkyCloud {
    pub speed: Vec2,
    pub base_y: f32,
    pub phase: f32,
}

#[derive(Resource)]
pub struct SharedGrassMaterial(pub Handle<GrassWindMaterial>);

impl FromWorld for SharedGrassMaterial {
    fn from_world(world: &mut World) -> Self {
        let grass_fiber = world
            .get_resource::<GameMaterials>()
            .map(|m| m.grass_fiber_texture.clone());
        let mut materials = world.resource_mut::<Assets<GrassWindMaterial>>();
        let handle = materials.add(ExtendedMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: grass_fiber,
                alpha_mode: AlphaMode::Mask(0.38),
                perceptual_roughness: 0.60,
                reflectance: 0.24,
                metallic: 0.0,
                double_sided: true,
                cull_mode: None,
                ..default()
            },
            extension: GrassWindExtension {},
        });
        Self(handle)
    }
}

#[derive(Component)]
pub struct ForestVegetationEntity;

#[derive(Component)]
pub struct ForestFloraEntity;

#[derive(Component)]
struct FloraSpawnedWorld(ActiveWorld);

#[derive(Component)]
pub struct VegetationChunk {
    pub center: Vec2,
    pub is_grass: bool,
}

#[derive(Component)]
pub struct FloraCullable {
    pub center: Vec2,
    pub max_dist_sq: f32,
    pub is_tall_tree: bool,
}

struct PreparedGrassMeshData {
    center: Vec2,
    mesh: Mesh,
    aabb: Aabb,
}

struct CachedGrassChunk {
    center: Vec2,
    mesh: Handle<Mesh>,
    aabb: Aabb,
}

#[derive(Resource, Default)]
pub struct VegetationPreloadState {
    started: bool,
    pub pools_ready: bool,
    pub grass_ready: bool,
    pine_pool: Option<Handle<TreePool>>,
    oak_pool: Option<Handle<TreePool>>,
    spruce_pool: Option<Handle<TreePool>>,
    fern_meshes: Vec<Handle<Mesh>>,
    shrub_meshes: Vec<Handle<Mesh>>,
    cloud_puff_mesh: Option<Handle<Mesh>>,
    grass_task: Option<Task<Vec<PreparedGrassMeshData>>>,
    prepared_grass: Vec<CachedGrassChunk>,
    ch2_prepared_grass: Vec<CachedGrassChunk>,
}

impl VegetationPreloadState {
    pub fn is_ready(&self) -> bool {
        self.pools_ready && self.grass_ready
    }

    pub fn progress_fraction(&self, pools: &Assets<TreePool>) -> f32 {
        let mut done = 0.0_f32;
        let handles = [
            self.pine_pool.as_ref(),
            self.oak_pool.as_ref(),
            self.spruce_pool.as_ref(),
        ];
        for h in handles.into_iter().flatten() {
            if pools.get(h).is_some() {
                done += 1.0;
            }
        }
        if self.grass_ready {
            done += 1.0;
        }
        (done / 4.0).clamp(0.0, 1.0)
    }
}

/// Fast, zero-allocation deterministic SplitMix64 PRNG for dense procedural placement.
#[derive(Clone, Copy)]
struct FastRng {
    state: u64,
}

impl FastRng {
    #[inline]
    fn from_seed(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / 16_777_216.0)
    }

    #[inline]
    fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + self.next_f32() * (max - min)
    }

    #[inline]
    fn gen_usize(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            0
        } else {
            ((self.next_u64() >> 32) as usize) % upper
        }
    }

    #[inline]
    fn gen_bool(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }
}

pub struct VegetationAtmospherePlugin;

impl Plugin for VegetationAtmospherePlugin {
    fn build(&self, app: &mut App) {
        let initial_shadow_radius = tree_shadow_radius(GraphicsSettings::default().quality);
        app.add_plugins((
            MaterialPlugin::<GrassWindMaterial>::default(),
            FloraPlugin,
        ))
        .insert_resource(FloraShadows {
            radius: initial_shadow_radius,
        })
        .init_resource::<SharedGrassMaterial>()
        .init_resource::<VegetationPreloadState>()
        .add_systems(
            Update,
            (
                prepare_vegetation_assets,
                sync_tree_shadow_budget,
                respawn_flora_on_world_switch.run_if(in_state(GameplayVegetationState::ActiveGameplay)),
                spawn_forest_vegetation.run_if(in_state(GameplayVegetationState::ActiveGameplay)),
                spawn_forest_flora_on_enter.run_if(in_state(GameplayVegetationState::ActiveGameplay)),
                update_vegetation_chunk_lod,
                sync_flora_wind,
                animate_clouds,
            ),
        )
        .add_systems(
            OnEnter(GameplayVegetationState::ActiveGameplay),
            (spawn_forest_vegetation, spawn_forest_flora_on_enter),
        )
        .add_systems(
            OnExit(GameplayVegetationState::ActiveGameplay),
            (despawn_forest_vegetation, despawn_forest_flora_on_exit),
        );
    }
}

#[inline]
fn tree_shadow_radius(quality: GraphicsQuality) -> f32 {
    if cfg!(target_os = "android") {
        0.0
    } else {
        match quality {
            GraphicsQuality::Low => 0.0,
            GraphicsQuality::Medium => 16.0,
            GraphicsQuality::High => 22.0,
        }
    }
}

fn sync_tree_shadow_budget(
    settings: Option<Res<GraphicsSettings>>,
    mut flora_shadows: Option<ResMut<FloraShadows>>,
) {
    let (Some(settings), Some(ref mut shadows)) = (settings, flora_shadows.as_mut()) else {
        return;
    };
    if !settings.is_changed() {
        return;
    }
    let desired = tree_shadow_radius(settings.quality);
    if (shadows.radius - desired).abs() > 0.01 {
        shadows.radius = desired;
    }
}

/// Analytical Signed Distance Field (SDF) exclusion mask:
/// returns `< 0.0` inside the dirt trail (`< 1.60m`), house dinas, porches,
/// genset pad, remote huts, or boundary posts so 0 grass blades or trees penetrate floors/roads.
/// For trees, require `>= 0.6` (which enforces `>= 2.20m` from the dirt trail axis).
pub fn sdf_exclusion_distance(x: f32, z: f32) -> f32 {
    // 1. Dirt patrol trail along X = 0, Z in [8.0, 76.0] (half-width 1.60m)
    let trail_dx = x.abs() - 1.60;
    let trail_dz = if z < 8.0 {
        8.0 - z
    } else if z > 76.0 {
        z - 76.0
    } else {
        -1.0
    };
    let d_trail = trail_dx.max(trail_dz);

    // 2. Main house dinas + front/back porches: X in [-9.4, 9.4], Z in [-9.6, 10.6]
    let d_house_x = x.abs() - 9.4;
    let d_house_z = (z - 0.5).abs() - 10.1;
    let d_house = d_house_x.max(d_house_z);

    // 3. Genset pad clearing behind house: (0.0, -8.4), radius ~3.8m
    let d_genset_x = x.abs() - 3.8;
    let d_genset_z = (z + 8.4).abs() - 3.6;
    let d_genset = d_genset_x.max(d_genset_z);

    // 3b. Rear corridor from behind genset straight to Gerbang Hutan Larangan (Z in [-79.5, -10.5])
    let rear_dx = x.abs() - 1.65;
    let rear_dz = if z < -79.5 {
        -79.5 - z
    } else if z > -10.5 {
        z + 10.5
    } else {
        -1.0
    };
    let d_rear_trail = rear_dx.max(rear_dz);

    // 4. Remote patrol huts (clearings of radius 5.5m)
    let huts = [
        Vec2::new(0.0, -57.0),
        Vec2::new(57.0, 0.0),
        Vec2::new(-57.0, 0.0),
        Vec2::new(-28.0, 26.0),
        Vec2::new(30.0, 38.0),
        Vec2::new(-22.0, 62.0),
    ];
    let p = Vec2::new(x, z);
    let mut d_huts = f32::MAX;
    for hut in huts {
        d_huts = d_huts.min(p.distance(hut) - 5.5);
    }

    // 5. Boundary posts ("patok batas", radius 2.2m)
    let posts = [
        Vec2::new(0.0, -44.0),
        Vec2::new(44.0, 0.0),
        Vec2::new(2.6, 44.0),
        Vec2::new(-44.0, 0.0),
    ];
    let mut d_posts = f32::MAX;
    for post in posts {
        d_posts = d_posts.min(p.distance(post) - 2.2);
    }

    // 6. Asphalt highway at front edge (Z in [74.8, 84.2])
    let d_highway = (z - 79.5).abs() - 4.7;

    d_trail
        .min(d_house)
        .min(d_genset)
        .min(d_rear_trail)
        .min(d_huts)
        .min(d_posts)
        .min(d_highway)
}

/// Exclusion mask for Chapter 2 (Hutan Larangan): keeps dirt trail, logger camp, cliffs, and cave interior clear.
pub fn ch2_sdf_exclusion_distance(x: f32, z: f32) -> f32 {
    // 1. Winding entry trail along X = 0, Z in [-40.0, 42.0] (half-width 1.65m)
    let trail_dx = x.abs() - 1.65;
    let trail_dz = if z < -40.0 {
        -40.0 - z
    } else if z > 42.0 {
        z - 42.0
    } else {
        -1.0
    };
    let d_trail = trail_dx.max(trail_dz);

    // 2. Abandoned logger camp clearing around (-7.5, -4.0), radius 4.2m
    let d_camp = Vec2::new(x, z).distance(Vec2::new(-7.5, -4.0)) - 4.2;

    // 3. Cave entrance clearing & interior (z >= 37.0)
    let d_cave = 37.0 - z;

    // 4. Steep side cliffs (|x| >= 20.5) & rear cliff (z <= -40.5)
    let d_side_cliff = 20.5 - x.abs();
    let d_back_cliff = z + 40.5;

    d_trail.min(d_camp).min(d_cave).min(d_side_cliff).min(d_back_cliff)
}


#[inline]
fn hash2_f(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn smooth_lerp(a: f32, b: f32, t: f32) -> f32 {
    let s = t * t * (3.0 - 2.0 * t);
    a + (b - a) * s
}

fn fbm_density(x: f32, z: f32) -> f32 {
    let mut sum = 0.0_f32;
    let mut amp = 0.5_f32;
    let mut freq = 0.11_f32;
    let mut norm = 0.0_f32;
    for oct in 0..3_u32 {
        let sx = x * freq;
        let sz = z * freq;
        let xi = sx.floor() as i32;
        let zi = sz.floor() as i32;
        let xf = sx - xi as f32;
        let zf = sz - zi as f32;
        let seed = 313_u32.wrapping_add(oct * 97);
        let v00 = hash2_f(xi, zi, seed);
        let v10 = hash2_f(xi + 1, zi, seed);
        let v01 = hash2_f(xi, zi + 1, seed);
        let v11 = hash2_f(xi + 1, zi + 1, seed);
        let n0 = smooth_lerp(v00, v10, xf);
        let n1 = smooth_lerp(v01, v11, xf);
        sum += smooth_lerp(n0, n1, zf) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.05;
    }
    if norm > 0.0 {
        (sum / norm).clamp(0.48, 0.99)
    } else {
        0.65
    }
}

/// 2D Morton Z-order interleaving for 10-bit coordinates (0..1023).
#[inline]
fn morton_z_order(x: u32, y: u32) -> u32 {
    #[inline]
    fn part1by1(mut n: u32) -> u32 {
        n &= 0x0000_03ff;
        n = (n ^ (n << 8)) & 0x000f_00ff;
        n = (n ^ (n << 4)) & 0x030c_30c3;
        n = (n ^ (n << 2)) & 0x0924_9249;
        n
    }
    part1by1(x) | (part1by1(y) << 1)
}

/// Bridson's Poisson Disk Sampling across a 2D square region `[-half_extent, half_extent]^2`.
fn bridson_poisson_region(
    half_extent: f32,
    min_dist: f32,
    seed: u64,
    max_samples: usize,
) -> Vec<Vec2> {
    let span = half_extent * 2.0;
    let cell_size = (min_dist / std::f32::consts::SQRT_2).max(0.1);
    let grid_dim = (span / cell_size).ceil() as usize + 1;
    let mut grid: Vec<i32> = vec![-1; grid_dim * grid_dim];
    let mut samples: Vec<Vec2> = Vec::with_capacity(max_samples.min(4_096));
    let mut active: Vec<usize> = Vec::with_capacity(512);
    let mut rng = FastRng::from_seed(seed);
    let min_dist_sq = min_dist * min_dist;

    for sy in 0..4 {
        for sx in 0..4 {
            let x = -half_extent + (sx as f32 + 0.5) * (span / 4.0);
            let z = -half_extent + (sy as f32 + 0.5) * (span / 4.0);
            let cx = ((x + half_extent) / cell_size) as usize;
            let cz = ((z + half_extent) / cell_size) as usize;
            let gidx = cz.min(grid_dim - 1) * grid_dim + cx.min(grid_dim - 1);
            if grid[gidx] < 0 {
                let idx = samples.len();
                samples.push(Vec2::new(x, z));
                active.push(idx);
                grid[gidx] = idx as i32;
            }
        }
    }

    let k_attempts = 18_usize;
    while !active.is_empty() && samples.len() < max_samples {
        let a_idx = rng.gen_usize(active.len());
        let p = samples[active[a_idx]];
        let mut found = false;

        for _ in 0..k_attempts {
            let angle = rng.range_f32(0.0, TAU);
            let radius = rng.range_f32(min_dist, min_dist * 2.0);
            let (sin_a, cos_a) = angle.sin_cos();
            let nx = p.x + cos_a * radius;
            let nz = p.y + sin_a * radius;

            if nx < -half_extent || nx >= half_extent || nz < -half_extent || nz >= half_extent {
                continue;
            }

            let gx_c = ((nx + half_extent) / cell_size) as isize;
            let gz_c = ((nz + half_extent) / cell_size) as isize;
            if gx_c < 0 || gz_c < 0 || gx_c >= grid_dim as isize || gz_c >= grid_dim as isize {
                continue;
            }

            let mut too_close = false;
            let min_x = (gx_c - 2).max(0) as usize;
            let max_x = (gx_c + 2).min(grid_dim as isize - 1) as usize;
            let min_z = (gz_c - 2).max(0) as usize;
            let max_z = (gz_c + 2).min(grid_dim as isize - 1) as usize;

            'neighbor: for zz in min_z..=max_z {
                let row = zz * grid_dim;
                for xx in min_x..=max_x {
                    let s_idx = grid[row + xx];
                    if s_idx >= 0 {
                        let s = samples[s_idx as usize];
                        let dx = s.x - nx;
                        let dz = s.y - nz;
                        if dx * dx + dz * dz < min_dist_sq {
                            too_close = true;
                            break 'neighbor;
                        }
                    }
                }
            }

            if !too_close {
                let idx = samples.len();
                samples.push(Vec2::new(nx, nz));
                active.push(idx);
                grid[gz_c as usize * grid_dim + gx_c as usize] = idx as i32;
                found = true;
                break;
            }
        }

        if !found {
            active.swap_remove(a_idx);
        }
    }

    samples
}

/// Bridson's Poisson Disk Sampling modulated by FBM density inside a 12m x 12m chunk.
/// Uses flat i32 sentinel grid and SplitMix64 FastRng for maximum throughput.
fn bridson_poisson_chunk(center_x: f32, center_z: f32, gx: i32, gz: i32, is_ch2: bool) -> Vec<(f32, f32)> {
    let min_dist = if cfg!(target_os = "android") {
        0.138_f32
    } else {
        0.11_f32
    };
    let min_dist_sq = min_dist * min_dist;
    let cell_size = min_dist / std::f32::consts::SQRT_2;
    let grid_dim = (CHUNK_SIZE_METERS / cell_size).ceil() as usize + 1;
    let mut grid: Vec<i32> = vec![-1; grid_dim * grid_dim];
    let max_samples = if cfg!(target_os = "android") {
        1_250_usize
    } else {
        2_150_usize
    };
    let mut samples: Vec<(f32, f32)> = Vec::with_capacity(max_samples);
    let mut active: Vec<usize> = Vec::with_capacity(256);

    let seed = (gx.wrapping_mul(73_856_093) ^ gz.wrapping_mul(19_349_663)) as u64;
    let mut rng = FastRng::from_seed(seed);
    let half = CHUNK_SIZE_METERS * 0.5;

    for sy in 0..3 {
        for sx in 0..3 {
            let lx = -half + (sx as f32 + 0.5) * (CHUNK_SIZE_METERS / 3.0);
            let lz = -half + (sy as f32 + 0.5) * (CHUNK_SIZE_METERS / 3.0);
            let cx = ((lx + half) / cell_size) as usize;
            let cz = ((lz + half) / cell_size) as usize;
            let gidx = cz.min(grid_dim - 1) * grid_dim + cx.min(grid_dim - 1);
            if grid[gidx] < 0 {
                let idx = samples.len();
                samples.push((lx, lz));
                active.push(idx);
                grid[gidx] = idx as i32;
            }
        }
    }

    let k_attempts = 12_usize;
    while !active.is_empty() && samples.len() < max_samples {
        let a_idx = rng.gen_usize(active.len());
        let (px, pz) = samples[active[a_idx]];
        let mut found = false;

        for _ in 0..k_attempts {
            let angle = rng.range_f32(0.0, TAU);
            let radius = rng.range_f32(min_dist, min_dist * 2.0);
            let (sin_a, cos_a) = angle.sin_cos();
            let nx = px + cos_a * radius;
            let nz = pz + sin_a * radius;

            if nx < -half || nx >= half || nz < -half || nz >= half {
                continue;
            }

            let gx_c = ((nx + half) / cell_size) as isize;
            let gz_c = ((nz + half) / cell_size) as isize;
            if gx_c < 0 || gz_c < 0 || gx_c >= grid_dim as isize || gz_c >= grid_dim as isize {
                continue;
            }

            let mut too_close = false;
            let min_x = (gx_c - 2).max(0) as usize;
            let max_x = (gx_c + 2).min(grid_dim as isize - 1) as usize;
            let min_z = (gz_c - 2).max(0) as usize;
            let max_z = (gz_c + 2).min(grid_dim as isize - 1) as usize;

            'neighbor: for zz in min_z..=max_z {
                let row = zz * grid_dim;
                for xx in min_x..=max_x {
                    let s_idx = grid[row + xx];
                    if s_idx >= 0 {
                        let (sx, sz) = samples[s_idx as usize];
                        let dx = sx - nx;
                        let dz = sz - nz;
                        if dx * dx + dz * dz < min_dist_sq {
                            too_close = true;
                            break 'neighbor;
                        }
                    }
                }
            }

            if !too_close {
                let idx = samples.len();
                samples.push((nx, nz));
                active.push(idx);
                grid[gz_c as usize * grid_dim + gx_c as usize] = idx as i32;
                found = true;
                break;
            }
        }

        if !found {
            active.swap_remove(a_idx);
        }
    }

    let mut filtered: Vec<(u32, f32, f32)> = Vec::with_capacity(samples.len());
    for (lx, lz) in samples {
        let wx = center_x + lx;
        let wz = center_z + lz;
        let excl = if is_ch2 { ch2_sdf_exclusion_distance(wx, wz) } else { sdf_exclusion_distance(wx, wz) };
        if excl < 0.0 {
            continue;
        }
        let density = (0.38 + fbm_density(wx, wz) * 0.62).clamp(0.38, 1.0);
        if rng.next_f32() > density {
            continue;
        }
        let qx = (((lx + half) / CHUNK_SIZE_METERS).clamp(0.0, 0.999) * 1023.0) as u32;
        let qz = (((lz + half) / CHUNK_SIZE_METERS).clamp(0.0, 0.999) * 1023.0) as u32;
        filtered.push((morton_z_order(qx, qz), lx, lz));
    }

    filtered.sort_unstable_by_key(|item| item.0);
    filtered.into_iter().map(|(_, lx, lz)| (lx, lz)).collect()
}

fn build_grass_chunk_mesh(
    center_x: f32,
    center_z: f32,
    gx: i32,
    gz: i32,
    is_ch2: bool,
) -> Option<PreparedGrassMeshData> {
    let clumps = bridson_poisson_chunk(center_x, center_z, gx, gz, is_ch2);
    if clumps.is_empty() {
        return None;
    }

    let blades_per_clump = if cfg!(target_os = "android") {
        3_usize
    } else {
        4_usize
    };
    let two_segment = true;
    let verts_per_blade = if two_segment { 5_usize } else { 7_usize };
    let tris_per_blade = if two_segment { 9_usize } else { 15_usize };

    // Extra capacity for lightweight low-poly tropical forest fern clusters (~10% of clumps, 0 extra draw calls)
    let total_blades = clumps.len() * blades_per_clump + (clumps.len() / 3);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(total_blades * verts_per_blade);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(total_blades * verts_per_blade);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(total_blades * verts_per_blade);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(total_blades * verts_per_blade);
    let mut indices: Vec<u32> = Vec::with_capacity(total_blades * tris_per_blade);

    let seed = (gx.wrapping_mul(19_349_663) ^ gz.wrapping_mul(83_492_791)) as u64;
    let mut rng = FastRng::from_seed(seed ^ 0x517C_C1B7_2722_0A95);

    let mut min_pt = Vec3A::splat(f32::MAX);
    let mut max_pt = Vec3A::splat(f32::MIN);

    for (lx_c, lz_c) in clumps {
        for _ in 0..blades_per_clump {
            let lx = lx_c + rng.range_f32(-0.08, 0.08);
            let lz = lz_c + rng.range_f32(-0.08, 0.08);
            let wx = center_x + lx;
            let wz = center_z + lz;
            let ground_y = if is_ch2 { ch2_terrain_height_at(wx, wz) } else { terrain_height_at(wx, wz) };

            let yaw = rng.range_f32(0.0, TAU);
            let (dir_z, dir_x) = yaw.sin_cos();
            let right_x = -dir_z;
            let right_z = dir_x;

            let blade_h = rng.range_f32(0.34, 0.88);
            let blade_w = rng.range_f32(0.064, 0.108);
            let bend = rng.range_f32(0.09, 0.28);
            let dry_tint = rng.next_f32();
            let lush_tint = rng.next_f32();

            // Natural tropical forest grass linear-space colors (shaded earthy root -> lush/sun-kissed tip)
            let root_col = [0.055, 0.095, 0.032, 1.0];
            let mid_col = [
                0.11 + dry_tint * 0.07,
                0.22 + lush_tint * 0.08 + dry_tint * 0.02,
                0.058 + lush_tint * 0.022,
                1.0,
            ];
            let upper_col = [
                0.17 + dry_tint * 0.09,
                0.29 + lush_tint * 0.09 + dry_tint * 0.025,
                0.078 + dry_tint * 0.028,
                1.0,
            ];
            let tip_col = [
                0.24 + dry_tint * 0.14,
                0.35 + lush_tint * 0.09 + dry_tint * 0.03,
                0.095 + dry_tint * 0.045,
                1.0,
            ];

            let base_idx = positions.len() as u32;
            let n_root = Vec3::new(dir_x * 0.12, 0.99, dir_z * 0.12)
                .normalize()
                .to_array();
            let n_vec = Vec3::new(dir_x * 0.28, 0.96, dir_z * 0.28)
                .normalize()
                .to_array();
            let n_tip = Vec3::new(dir_x * 0.44, 0.90, dir_z * 0.44)
                .normalize()
                .to_array();

            if two_segment {
                let seg_t = [0.0_f32, 0.48];
                let seg_w = [1.0_f32, 0.58];
                let seg_c = [root_col, upper_col];
                for s in 0..2 {
                    let t = seg_t[s];
                    let hw = blade_w * 0.5 * seg_w[s];
                    let fwd = bend * t * t;
                    let cx = lx + dir_x * fwd;
                    let cy = ground_y + blade_h * t;
                    let cz = lz + dir_z * fwd;

                    let p_l = [cx - right_x * hw, cy, cz - right_z * hw];
                    let p_r = [cx + right_x * hw, cy, cz + right_z * hw];
                    min_pt = min_pt.min(Vec3A::from(p_l)).min(Vec3A::from(p_r));
                    max_pt = max_pt.max(Vec3A::from(p_l)).max(Vec3A::from(p_r));

                    let n_seg = if s == 0 { n_root } else { n_vec };
                    positions.push(p_l);
                    positions.push(p_r);
                    normals.push(n_seg);
                    normals.push(n_seg);
                    uvs.push([0.0, t]);
                    uvs.push([1.0, t]);
                    colors.push(seg_c[s]);
                    colors.push(seg_c[s]);
                }
                let p_tip = [lx + dir_x * bend, ground_y + blade_h, lz + dir_z * bend];
                min_pt = min_pt.min(Vec3A::from(p_tip));
                max_pt = max_pt.max(Vec3A::from(p_tip));
                positions.push(p_tip);
                normals.push(n_tip);
                uvs.push([0.5, 1.0]);
                colors.push(tip_col);

                indices.extend_from_slice(&[
                    base_idx,
                    base_idx + 1,
                    base_idx + 2,
                    base_idx + 1,
                    base_idx + 3,
                    base_idx + 2,
                    base_idx + 2,
                    base_idx + 3,
                    base_idx + 4,
                ]);
            } else {
                let seg_t = [0.0_f32, 0.34, 0.68];
                let seg_w = [1.0_f32, 0.72, 0.38];
                let seg_c = [root_col, mid_col, upper_col];

                for s in 0..3 {
                    let t = seg_t[s];
                    let hw = blade_w * 0.5 * seg_w[s];
                    let fwd = bend * t * t;
                    let cx = lx + dir_x * fwd;
                    let cy = ground_y + blade_h * t;
                    let cz = lz + dir_z * fwd;

                    let p_l = [cx - right_x * hw, cy, cz - right_z * hw];
                    let p_r = [cx + right_x * hw, cy, cz + right_z * hw];
                    min_pt = min_pt.min(Vec3A::from(p_l)).min(Vec3A::from(p_r));
                    max_pt = max_pt.max(Vec3A::from(p_l)).max(Vec3A::from(p_r));

                    positions.push(p_l);
                    positions.push(p_r);
                    normals.push(n_vec);
                    normals.push(n_vec);
                    uvs.push([0.0, t]);
                    uvs.push([1.0, t]);
                    colors.push(seg_c[s]);
                    colors.push(seg_c[s]);
                }

                let p_tip = [lx + dir_x * bend, ground_y + blade_h, lz + dir_z * bend];
                min_pt = min_pt.min(Vec3A::from(p_tip));
                max_pt = max_pt.max(Vec3A::from(p_tip));
                positions.push(p_tip);
                normals.push(n_vec);
                uvs.push([0.5, 1.0]);
                colors.push(tip_col);

                indices.extend_from_slice(&[
                    base_idx,
                    base_idx + 1,
                    base_idx + 2,
                    base_idx + 1,
                    base_idx + 3,
                    base_idx + 2,
                    base_idx + 2,
                    base_idx + 3,
                    base_idx + 4,
                    base_idx + 3,
                    base_idx + 5,
                    base_idx + 4,
                    base_idx + 4,
                    base_idx + 5,
                    base_idx + 6,
                ]);
            }
        }
        // ~9% of clumps also sprout a low-poly 4-frond tropical forest fern (zero extra draw calls)
        if rng.next_f32() < 0.09 {
            let fx = lx_c;
            let fz = lz_c;
            let wx = center_x + fx;
            let wz = center_z + fz;
            let ground_y = if is_ch2 {
                ch2_terrain_height_at(wx, wz)
            } else {
                terrain_height_at(wx, wz)
            };
            let base_yaw = rng.range_f32(0.0, TAU);
            let fern_root = [0.032, 0.078, 0.024, 1.0];
            let fern_mid = [0.065, 0.195, 0.052, 1.0];
            let fern_tip = [0.125, 0.285, 0.075, 1.0];

            for f_i in 0..4 {
                let fyaw = base_yaw + (f_i as f32) * (TAU * 0.25) + rng.range_f32(-0.22, 0.22);
                let (dir_z, dir_x) = fyaw.sin_cos();
                let right_x = -dir_z;
                let right_z = dir_x;
                let fh = rng.range_f32(0.32, 0.56);
                let fw = rng.range_f32(0.14, 0.22);
                let fbend = rng.range_f32(0.34, 0.52);

                let b_idx = positions.len() as u32;
                let n_up = Vec3::new(dir_x * 0.25, 0.96, dir_z * 0.25).normalize().to_array();
                let seg_t = [0.0_f32, 0.52];
                let seg_w = [0.45_f32, 1.0];
                let seg_c = [fern_root, fern_mid];
                for s in 0..2 {
                    let t = seg_t[s];
                    let hw = fw * 0.5 * seg_w[s];
                    let fwd = fbend * t;
                    let cx = fx + dir_x * fwd;
                    let cy = ground_y + fh * (t * 1.15 - 0.15 * t * t);
                    let cz = fz + dir_z * fwd;
                    let p_l = [cx - right_x * hw, cy, cz - right_z * hw];
                    let p_r = [cx + right_x * hw, cy, cz + right_z * hw];
                    min_pt = min_pt.min(Vec3A::from(p_l)).min(Vec3A::from(p_r));
                    max_pt = max_pt.max(Vec3A::from(p_l)).max(Vec3A::from(p_r));
                    positions.push(p_l);
                    positions.push(p_r);
                    normals.push(n_up);
                    normals.push(n_up);
                    uvs.push([0.0, t]);
                    uvs.push([1.0, t]);
                    colors.push(seg_c[s]);
                    colors.push(seg_c[s]);
                }
                let p_tip = [fx + dir_x * fbend * 1.12, ground_y + fh * 0.82, fz + dir_z * fbend * 1.12];
                min_pt = min_pt.min(Vec3A::from(p_tip));
                max_pt = max_pt.max(Vec3A::from(p_tip));
                positions.push(p_tip);
                normals.push(n_up);
                uvs.push([0.5, 1.0]);
                colors.push(fern_tip);
                indices.extend_from_slice(&[
                    b_idx,
                    b_idx + 1,
                    b_idx + 2,
                    b_idx + 1,
                    b_idx + 3,
                    b_idx + 2,
                    b_idx + 2,
                    b_idx + 3,
                    b_idx + 4,
                ]);
            }
        }
    }

    // Pad slightly for vertex-shader wind sway bounds
    min_pt -= Vec3A::new(0.35, 0.20, 0.35);
    max_pt += Vec3A::new(0.35, 0.20, 0.35);
    let aabb = Aabb::from_min_max(Vec3::from(min_pt), Vec3::from(max_pt));

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Some(PreparedGrassMeshData {
        center: Vec2::new(center_x, center_z),
        mesh,
        aabb,
    })
}

fn tall_tree_lod_settings() -> LodSettings {
    #[cfg(target_os = "android")]
    let distances = LodDistances {
        lod1: 14.0,
        lod2: 28.0,
        impostor: 44.0,
    };
    #[cfg(not(target_os = "android"))]
    let distances = LodDistances {
        lod1: 8.0,
        lod2: 16.0,
        impostor: 24.0,
    };
    LodSettings {
        distances,
        impostor_shadows: false,
        ..default()
    }
}

#[allow(dead_code)]
fn understory_lod_settings() -> LodSettings {
    #[cfg(target_os = "android")]
    let distances = LodDistances {
        lod1: 10.0,
        lod2: 20.0,
        impostor: 30.0,
    };
    #[cfg(not(target_os = "android"))]
    let distances = LodDistances {
        lod1: 12.0,
        lod2: 24.0,
        impostor: 38.0,
    };
    LodSettings {
        distances,
        impostor_shadows: false,
        ..default()
    }
}

fn build_all_grass_chunks_parallel() -> Vec<PreparedGrassMeshData> {
    let half_grid = 8_i32;
    let mut grass_coords: Vec<(Vec2, i32, i32)> = Vec::with_capacity(144);
    for gx in -half_grid..=half_grid {
        for gz in -half_grid..=half_grid {
            let cx = gx as f32 * CHUNK_SIZE_METERS;
            let cz = gz as f32 * CHUNK_SIZE_METERS;
            let center = Vec2::new(cx, cz);
            if center.length() <= FOREST_RADIUS_METERS + CHUNK_SIZE_METERS {
                grass_coords.push((center, gx, gz));
            }
        }
    }

    std::thread::scope(|scope| {
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .clamp(2, 8);
        let chunk_len = (grass_coords.len() + threads - 1) / threads;
        let mut handles = Vec::with_capacity(threads);
        for slice in grass_coords.chunks(chunk_len.max(1)) {
            handles.push(scope.spawn(move || {
                let mut local = Vec::with_capacity(slice.len());
                for &(center, gx, gz) in slice {
                    if let Some(built) = build_grass_chunk_mesh(center.x, center.y, gx, gz, false) {
                        local.push(built);
                    }
                }
                local
            }));
        }
        let mut out = Vec::with_capacity(grass_coords.len());
        for h in handles {
            if let Ok(mut items) = h.join() {
                out.append(&mut items);
            }
        }
        out
    })
}


fn build_all_ch2_grass_chunks_parallel() -> Vec<PreparedGrassMeshData> {
    let mut grass_coords: Vec<(Vec2, i32, i32)> = Vec::with_capacity(32);
    for gx in -2_i32..=2_i32 {
        for gz in -3_i32..=3_i32 {
            let cx = gx as f32 * CHUNK_SIZE_METERS;
            let cz = gz as f32 * CHUNK_SIZE_METERS;
            grass_coords.push((Vec2::new(cx, cz), gx, gz));
        }
    }

    std::thread::scope(|scope| {
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .clamp(2, 6);
        let chunk_len = (grass_coords.len() + threads - 1) / threads;
        let mut handles = Vec::with_capacity(threads);
        for slice in grass_coords.chunks(chunk_len.max(1)) {
            handles.push(scope.spawn(move || {
                let mut local = Vec::with_capacity(slice.len());
                for &(center, gx, gz) in slice {
                    if let Some(built) = build_grass_chunk_mesh(center.x, center.y, gx, gz, true) {
                        local.push(built);
                    }
                }
                local
            }));
        }
        let mut out = Vec::with_capacity(grass_coords.len());
        for h in handles {
            if let Ok(mut items) = h.join() {
                out.append(&mut items);
            }
        }
        out
    })
}

/// Pre-builds all `TreePool` variants and grass chunk meshes asynchronously during startup/loading
/// so entering gameplay is instantaneous with zero hitching and complete textures.

fn build_static_fern_mesh(variant: usize) -> Mesh {
    // Rosette of gracefully arched tropical fern fronds (outer drooping ring + inner upright shoots)
    let frond_count = 8 + (variant % 3) * 2;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(frond_count * 9);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(frond_count * 9);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(frond_count * 9);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(frond_count * 9);
    let mut indices: Vec<u32> = Vec::with_capacity(frond_count * 21);

    let mut rng = FastRng::from_seed(91_001 + variant as u64 * 1_337);
    for i in 0..frond_count {
        let is_inner = i % 3 == 0;
        let angle = (i as f32 / frond_count as f32) * TAU + rng.range_f32(-0.18, 0.18);
        let len = if is_inner {
            rng.range_f32(0.42, 0.62)
        } else {
            rng.range_f32(0.68, 1.02)
        };
        let arch = if is_inner {
            rng.range_f32(0.36, 0.54)
        } else {
            rng.range_f32(0.28, 0.48)
        };
        let half_w = if is_inner {
            rng.range_f32(0.14, 0.20)
        } else {
            rng.range_f32(0.20, 0.30)
        };
        let (sin_a, cos_a) = angle.sin_cos();
        let rx = -sin_a;
        let rz = cos_a;
        let g_var = rng.range_f32(-0.05, 0.06);

        let base = positions.len() as u32;
        // 4 longitudinal stations along parabolic fern arch + pointed apex
        let stations: [(f32, f32, f32, [f32; 4]); 4] = [
            (0.00, 0.45, 0.00, [0.58, 0.66 + g_var, 0.52, 1.0]),
            (0.30, 0.95, 0.03, [0.76, 0.85 + g_var, 0.68, 1.0]),
            (0.64, 1.00, 0.04, [0.90, 0.97 + g_var, 0.80, 1.0]),
            (0.88, 0.65, 0.02, [0.96, 1.03 + g_var, 0.85, 1.0]),
        ];

        for &(t, w_scale, v_lift, col) in &stations {
            let r = len * t;
            // Smooth tropical frond arch: rises briskly then droops gracefully toward tip
            let y = 0.03 + arch * (t * std::f32::consts::PI * 0.88).sin() + (1.0 - t) * 0.02;
            let slope = arch * (t * std::f32::consts::PI * 0.88).cos() * (std::f32::consts::PI * 0.88) / len;
            let hw = half_w * w_scale;

            let p_l = [cos_a * r - rx * hw, y + v_lift, sin_a * r - rz * hw];
            let p_r = [cos_a * r + rx * hw, y + v_lift, sin_a * r + rz * hw];
            // Smooth curved normal perpendicular to arch + gentle V-fold tilt
            let n_l = Vec3::new(-cos_a * slope * 0.45 + rx * 0.18, 1.0, -sin_a * slope * 0.45 + rz * 0.18)
                .normalize()
                .to_array();
            let n_r = Vec3::new(-cos_a * slope * 0.45 - rx * 0.18, 1.0, -sin_a * slope * 0.45 - rz * 0.18)
                .normalize()
                .to_array();

            positions.push(p_l);
            positions.push(p_r);
            normals.push(n_l);
            normals.push(n_r);
            uvs.push([0.0, t]);
            uvs.push([1.0, t]);
            colors.push(col);
            colors.push(col);
        }

        let tip_y = 0.03 + arch * (std::f32::consts::PI * 0.88).sin();
        let tip = [cos_a * len, tip_y, sin_a * len];
        let n_tip = Vec3::new(cos_a * 0.45, 0.89, sin_a * 0.45).normalize().to_array();
        positions.push(tip);
        normals.push(n_tip);
        uvs.push([0.5, 1.0]);
        colors.push([1.00, 1.06 + g_var, 0.88, 1.0]);

        indices.extend_from_slice(&[
            base, base + 1, base + 2,
            base + 1, base + 3, base + 2,
            base + 2, base + 3, base + 4,
            base + 3, base + 5, base + 4,
            base + 4, base + 5, base + 6,
            base + 5, base + 7, base + 6,
            base + 6, base + 7, base + 8,
        ]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn build_static_shrub_mesh(variant: usize) -> Mesh {
    let cluster_count = 6 + (variant % 3) * 2;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut rng = FastRng::from_seed(77_201 + variant as u64 * 2_111);
    for i in 0..cluster_count {
        let angle = (i as f32 / cluster_count as f32) * TAU + rng.range_f32(-0.25, 0.25);
        let dist = rng.range_f32(0.08, 0.42);
        let cx = angle.cos() * dist;
        let cz = angle.sin() * dist;
        // Tanam pangkal rumpun langsung ke tanah (y_bot <= 0.0) agar tidak melayang di lereng
        let y_bot = rng.range_f32(-0.08, -0.02);
        let w = rng.range_f32(0.26, 0.44);
        let h = rng.range_f32(0.38, 0.66);
        let y_top = y_bot + h;
        let g_var = rng.range_f32(-0.03, 0.04);

        for card in 0..2 {
            let yaw = angle + (card as f32) * std::f32::consts::FRAC_PI_2;
            let (s, c) = yaw.sin_cos();
            let base = positions.len() as u32;
            let p0 = [cx - c * w, y_bot, cz - s * w];
            let p1 = [cx + c * w, y_bot, cz + s * w];
            let p2 = [cx + c * w * 0.78, y_top, cz + s * w * 0.78];
            let p3 = [cx - c * w * 0.78, y_top, cz - s * w * 0.78];
            positions.extend_from_slice(&[p0, p1, p2, p3]);
            normals.extend_from_slice(&[[0.0, 0.9, 0.15]; 4]);
            uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
            colors.extend_from_slice(&[
                [0.55, 0.64 + g_var, 0.50, 1.0],
                [0.55, 0.64 + g_var, 0.50, 1.0],
                [0.90, 0.98 + g_var, 0.82, 1.0],
                [0.90, 0.98 + g_var, 0.82, 1.0],
            ]);
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn prepare_vegetation_assets(
    mut state: ResMut<VegetationPreloadState>,
    mut bg_pools: BackgroundPools,
    pools_asset: Option<ResMut<Assets<TreePool>>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    asset_server: Option<Res<AssetServer>>,
) {
    if asset_server.is_none() || pools_asset.is_none() || meshes.is_none() {
        state.pools_ready = true;
        state.grass_ready = true;
        return;
    }

    if !state.started {
        state.started = true;
        let tall_lod = tall_tree_lod_settings();

        let mut pine = TreePreset::Pine.params();
        pine.seed = 10_103;
        let mut oak = TreePreset::Oak.params();
        oak.seed = 20_207;
        let mut spruce = TreePreset::Spruce.params();
        spruce.seed = 30_311;

        state.pine_pool = Some(bg_pools.build(&pine, 3, f32::INFINITY, &tall_lod));
        state.oak_pool = Some(bg_pools.build(&oak, 3, f32::INFINITY, &tall_lod));
        state.spruce_pool = Some(bg_pools.build(&spruce, 3, f32::INFINITY, &tall_lod));

        if let Some(ref mut mesh_assets) = meshes {
            state.fern_meshes = (0..3).map(|v| mesh_assets.add(build_static_fern_mesh(v))).collect();
            state.shrub_meshes = (0..3).map(|v| mesh_assets.add(build_static_shrub_mesh(v))).collect();
            state.cloud_puff_mesh = Some(
                mesh_assets.add(Sphere::new(1.0).mesh().ico(1).expect("cloud ico mesh")),
            );
        }

        state.grass_task = Some(
            AsyncComputeTaskPool::get_or_init(TaskPool::default)
                .spawn(async move { build_all_grass_chunks_parallel() }),
        );
    }

    if !state.grass_ready {
        if let Some(ref mut task) = state.grass_task {
            if let Some(built_chunks) = check_ready(task) {
                if let Some(ref mut mesh_assets) = meshes {
                    state.prepared_grass = built_chunks
                        .into_iter()
                        .map(|c| CachedGrassChunk {
                            center: c.center,
                            mesh: mesh_assets.add(c.mesh),
                            aabb: c.aabb,
                        })
                        .collect();
                }
                state.grass_task = None;
                state.grass_ready = true;
            }
        }
    }

    if !state.pools_ready {
        if let Some(mut pools) = pools_asset {
            let handles = [
                state.pine_pool.as_ref(),
                state.oak_pool.as_ref(),
                state.spruce_pool.as_ref(),
            ];
            let all_loaded = handles
                .into_iter()
                .all(|h| h.is_some_and(|handle| pools.get(handle).is_some()));

            if all_loaded {
                // Add slight natural forest palette variations across looks so adjacent trees vary subtly
                if let Some(ref pine_h) = state.pine_pool {
                    if let Some(mut pool) = pools.get_mut(pine_h) {
                        pool.add_look(PoolColors {
                            wood: Color::srgb(0.24, 0.17, 0.12),
                            leaves: Color::srgb(0.11, 0.22, 0.10),
                            unlit: false,
                        });
                        pool.add_look(PoolColors {
                            wood: Color::srgb(0.20, 0.14, 0.10),
                            leaves: Color::srgb(0.15, 0.25, 0.11),
                            unlit: false,
                        });
                    }
                }
                if let Some(ref oak_h) = state.oak_pool {
                    if let Some(mut pool) = pools.get_mut(oak_h) {
                        pool.add_look(PoolColors {
                            wood: Color::srgb(0.26, 0.20, 0.14),
                            leaves: Color::srgb(0.14, 0.24, 0.10),
                            unlit: false,
                        });
                        pool.add_look(PoolColors {
                            wood: Color::srgb(0.22, 0.18, 0.13),
                            leaves: Color::srgb(0.18, 0.24, 0.09),
                            unlit: false,
                        });
                    }
                }
                state.pools_ready = true;
            }
        }
    }
}

fn despawn_forest_vegetation(
    mut commands: Commands,
    active_world: Option<Res<ActiveWorld>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut preload: Option<ResMut<VegetationPreloadState>>,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
) {
    for entity in &existing_veg {
        commands.entity(entity).despawn();
    }
    let in_ch2 = active_world
        .as_deref()
        .copied()
        .unwrap_or(ActiveWorld::Chapter1)
        == ActiveWorld::Chapter2;
    if !in_ch2 {
        if let (Some(ref mut mesh_assets), Some(ref mut state)) = (meshes.as_mut(), preload.as_mut())
        {
            for chunk in state.ch2_prepared_grass.drain(..) {
                mesh_assets.remove(&chunk.mesh);
            }
        }
    }
}

fn spawn_forest_vegetation(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    grass_mat: Res<SharedGrassMaterial>,
    active_world: Option<Res<ActiveWorld>>,
    mut preload: ResMut<VegetationPreloadState>,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
    player_q: Query<&Transform, With<PlayerRoot>>,
) {
    if !existing_veg.is_empty() {
        return;
    }

    let cur_world = active_world
        .as_deref()
        .copied()
        .unwrap_or(ActiveWorld::Chapter1);
    if !matches!(cur_world, ActiveWorld::Chapter1 | ActiveWorld::Chapter2) {
        return;
    }
    let is_ch2 = cur_world == ActiveWorld::Chapter2;

    if is_ch2 {
        if preload.ch2_prepared_grass.is_empty() {
            let built = build_all_ch2_grass_chunks_parallel();
            preload.ch2_prepared_grass = built
                .into_iter()
                .map(|c| CachedGrassChunk {
                    center: c.center,
                    mesh: meshes.add(c.mesh),
                    aabb: c.aabb,
                })
                .collect();
        }
    } else if !preload.grass_ready {
        let built = build_all_grass_chunks_parallel();
        preload.prepared_grass = built
            .into_iter()
            .map(|c| CachedGrassChunk {
                center: c.center,
                mesh: meshes.add(c.mesh),
                aabb: c.aabb,
            })
            .collect();
        preload.grass_task = None;
        preload.grass_ready = true;
    }

    let player_xz = player_q
        .single()
        .map(|tf| Vec2::new(tf.translation.x, tf.translation.z))
        .unwrap_or(if is_ch2 { Vec2::new(0.0, -36.0) } else { Vec2::new(0.0, 74.0) });
    let hide_sq = GRASS_HIDE_RADIUS * GRASS_HIDE_RADIUS;

    let chunks_iter = if is_ch2 {
        &preload.ch2_prepared_grass
    } else {
        &preload.prepared_grass
    };
    for chunk in chunks_iter {
        let vis = if chunk.center.distance_squared(player_xz) <= hide_sq {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        commands.spawn((
            Mesh3d(chunk.mesh.clone()),
            MeshMaterial3d(grass_mat.0.clone()),
            NotShadowCaster,
            chunk.aabb,
            Transform::from_xyz(chunk.center.x, 0.0, chunk.center.y),
            vis,
            VegetationChunk {
                center: chunk.center,
                is_grass: true,
            },
            ForestVegetationEntity,
        ));
    }
}

fn world_flora_height(x: f32, z: f32, world: ActiveWorld) -> f32 {
    match world {
        ActiveWorld::Chapter1 => terrain_height_at(x, z),
        ActiveWorld::Chapter2 => ch2_terrain_height_at(x, z),
        ActiveWorld::World3DukuhSela => crate::world_ch3::terrain_height(x, z),
        ActiveWorld::World4MenaraApi => crate::world_ch4::terrain_height(x, z),
        ActiveWorld::World6PuncakSura => crate::world_ch6::terrain_height(x, z),
        ActiveWorld::World5PetilasanGua => crate::world_ch5::terrain_height(x, z),
    }
}

fn world_flora_excluded(x: f32, z: f32, world: ActiveWorld) -> bool {
    match world {
        ActiveWorld::Chapter1 => sdf_exclusion_distance(x, z) < 0.6,
        ActiveWorld::Chapter2 => {
            ch2_sdf_exclusion_distance(x, z) < 0.6 || (z >= 37.0 && x.abs() <= 14.0)
        }
        ActiveWorld::World3DukuhSela => {
            if x.abs() > 56.0 || z < -48.0 || z > 52.0 {
                return true;
            }
            if x.abs() < 5.0 && (-38.0..=42.0).contains(&z) {
                return true;
            }
            let clears: [(f32, f32, f32); 6] = [
                (-10.5, -18.0, 6.4),
                (10.5, -12.0, 6.4),
                (-11.0, 2.0, 6.4),
                (11.0, 8.0, 6.4),
                (5.5, -2.0, 3.6),
                (0.0, 22.0, 8.2),
            ];
            clears.iter().any(|&(cx, cz, r)| Vec2::new(x - cx, z - cz).length() < r)
        }
        ActiveWorld::World4MenaraApi => {
            if x.abs() > 56.0 || z < -46.0 || z > 54.0 {
                return true;
            }
            if x.abs() < 5.0 && (-38.0..=48.0).contains(&z) {
                return true;
            }
            if (-8.0..=10.0).contains(&z) {
                return true;
            }
            Vec2::new(x, z - 31.0).length() < 8.5
        }
        ActiveWorld::World6PuncakSura => {
            if x.abs() > 56.0 || z < -46.0 || z > 56.0 {
                return true;
            }
            if Vec2::new(x, z - 22.0).length() < 16.5 {
                return true;
            }
            if x.abs() < 5.0 && (-38.0..=22.0).contains(&z) {
                return true;
            }
            Vec2::new(x, z - 36.0).length() < 6.0
        }
        ActiveWorld::World5PetilasanGua => true,
    }
}

fn respawn_flora_on_world_switch(
    mut commands: Commands,
    active_world: Option<Res<ActiveWorld>>,
    tag_q: Query<&FloraSpawnedWorld>,
    existing_flora: Query<Entity, With<ForestFloraEntity>>,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
) {
    let cur = active_world
        .as_deref()
        .copied()
        .unwrap_or(ActiveWorld::Chapter1);
    if let Some(spawned) = tag_q.iter().next() {
        if spawned.0 != cur {
            for entity in &existing_flora {
                commands.entity(entity).despawn();
            }
            for entity in &existing_veg {
                commands.entity(entity).despawn();
            }
        }
    }
}

pub fn despawn_forest_flora_on_exit(
    mut commands: Commands,
    existing_flora: Query<Entity, With<ForestFloraEntity>>,
) {
    for entity in &existing_flora {
        commands.entity(entity).despawn();
    }
}

pub fn spawn_forest_flora_on_enter(
    mut commands: Commands,
    mut bg_pools: BackgroundPools,
    mut meshes: ResMut<Assets<Mesh>>,
    game_mats: Res<GameMaterials>,
    active_world: Option<Res<ActiveWorld>>,
    mut preload: ResMut<VegetationPreloadState>,
    existing_flora: Query<Entity, With<ForestFloraEntity>>,
) {
    if !existing_flora.is_empty() {
        return;
    }
    let cur_world = active_world
        .as_deref()
        .copied()
        .unwrap_or(ActiveWorld::Chapter1);
    if cur_world == ActiveWorld::World5PetilasanGua {
        return;
    }
    commands.spawn((FloraSpawnedWorld(cur_world), ForestFloraEntity));
    let is_ch2 = cur_world == ActiveWorld::Chapter2;
    let is_ext_world = matches!(
        cur_world,
        ActiveWorld::World3DukuhSela
            | ActiveWorld::World4MenaraApi
            | ActiveWorld::World6PuncakSura
    );

    let tall_lod = tall_tree_lod_settings();

    let pine_pool = preload
        .pine_pool
        .get_or_insert_with(|| {
            let mut p = TreePreset::Pine.params();
            p.seed = 10_103;
            bg_pools.build(&p, 3, f32::INFINITY, &tall_lod)
        })
        .clone();
    let oak_pool = preload
        .oak_pool
        .get_or_insert_with(|| {
            let mut p = TreePreset::Oak.params();
            p.seed = 20_207;
            bg_pools.build(&p, 3, f32::INFINITY, &tall_lod)
        })
        .clone();
    let spruce_pool = preload
        .spruce_pool
        .get_or_insert_with(|| {
            let mut p = TreePreset::Spruce.params();
            p.seed = 30_311;
            bg_pools.build(&p, 3, f32::INFINITY, &tall_lod)
        })
        .clone();

    if preload.fern_meshes.is_empty() {
        preload.fern_meshes = (0..3).map(|v| meshes.add(build_static_fern_mesh(v))).collect();
    }
    if preload.shrub_meshes.is_empty() {
        preload.shrub_meshes = (0..3).map(|v| meshes.add(build_static_shrub_mesh(v))).collect();
    }
    let fern_mat = game_mats.foliage_fern.clone();
    let shrub_mat = game_mats.foliage_shrub.clone();
    let fern_meshes = preload.fern_meshes.clone();
    let shrub_meshes = preload.shrub_meshes.clone();

    // 1. Dense tall canopy forest via Bridson's Poisson Disk Sampling + GPU-instanced TreePool (3 variants each)
    // Chapter 2 (Hutan Larangan) is noticeably denser & taller than Chapter 1 around the ranger post.
    let tree_spacing = if is_ext_world {
        if cfg!(target_os = "android") { 5.2_f32 } else { 4.2_f32 }
    } else if is_ch2 {
        if cfg!(target_os = "android") { 2.75_f32 } else { 2.35_f32 }
    } else if cfg!(target_os = "android") {
        3.6_f32
    } else {
        3.0_f32
    };
    let max_tree_samples = if is_ext_world { 1_800 } else if is_ch2 { 6_800 } else { 5_500 };
    let tree_candidates =
        bridson_poisson_region(FOREST_RADIUS_METERS, tree_spacing, 2026_0911, max_tree_samples);
    let mut tree_rng = FastRng::from_seed(2026_0912);
    let max_tilt_rad = 3.5_f32.to_radians();

    let mut placed_trees: Vec<Vec2> = Vec::with_capacity(tree_candidates.len());
    for (idx, pos) in tree_candidates.into_iter().enumerate() {
        if pos.x.abs() > FOREST_RADIUS_METERS || pos.y.abs() > FOREST_RADIUS_METERS {
            continue;
        }
        if world_flora_excluded(pos.x, pos.y, cur_world) {
            continue;
        }
        if cur_world == ActiveWorld::Chapter1 && pos.y > 84.5 && pos.y < 93.0 && !tree_rng.gen_bool(0.35) {
            continue;
        }
        placed_trees.push(pos);

        let (pool, look_idx) = match idx % 7 {
            0 | 3 => (oak_pool.clone(), (idx % 3) as u32),
            1 | 4 | 6 => (pine_pool.clone(), (idx % 3) as u32),
            _ => (spruce_pool.clone(), 0),
        };

        let sample_h = |sx: f32, sz: f32| world_flora_height(sx, sz, cur_world);
        let y = sample_h(pos.x, pos.y)
            .min(sample_h(pos.x - 0.60, pos.y))
            .min(sample_h(pos.x + 0.60, pos.y))
            .min(sample_h(pos.x, pos.y - 0.60))
            .min(sample_h(pos.x, pos.y + 0.60))
            - 0.55;
        let yaw = tree_rng.range_f32(0.0, TAU);
        let tilt_x = tree_rng.range_f32(-max_tilt_rad, max_tilt_rad);
        let tilt_z = tree_rng.range_f32(-max_tilt_rad, max_tilt_rad);
        let is_perimeter = pos.x.abs() >= 93.0 || pos.y.abs() >= 93.0;
        let target_height = if is_perimeter {
            tree_rng.range_f32(12.0, 16.5)
        } else if is_ch2 {
            tree_rng.range_f32(7.5, 15.5)
        } else {
            tree_rng.range_f32(5.5, 13.5)
        };
        let scale_y = (target_height / 8.8_f32).clamp(0.62, 1.52);
        let scale_xz = scale_y * tree_rng.range_f32(0.85, 1.18);

        let mut tree_cmd = commands.spawn((
            PooledTree {
                pool,
                variant: idx as u32,
            },
            PooledLook(look_idx),
            Transform::from_xyz(pos.x, y, pos.y)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, tilt_x, tilt_z))
                .with_scale(Vec3::new(scale_xz, scale_y, scale_xz)),
            Visibility::Inherited,
            Tree,
            WallCollider {
                half_extents: Vec3::new(0.32 * scale_xz, 2.5, 0.32 * scale_xz),
            },
            ForestFloraEntity,
        ));
        let tree_max_dist = if cfg!(target_os = "android") { 62.0_f32 } else { 82.0_f32 };
        tree_cmd.insert(FloraCullable {
            center: pos,
            max_dist_sq: tree_max_dist * tree_max_dist,
            is_tall_tree: true,
        });
    }

    // 2. Dense understory shrubs & forest ferns distributed evenly across the entire forest
    let understory_limit = if is_ch2 {
        if cfg!(target_os = "android") { 1_380_usize } else { 2_200_usize }
    } else if cfg!(target_os = "android") {
        1_120_usize
    } else {
        1_850_usize
    };
    let mut understory_count = 0_usize;
    let tree_stride = (placed_trees.len() / understory_limit.max(1)).max(1);
    for (t_idx, tree_pos) in placed_trees.iter().enumerate().step_by(tree_stride) {
        if understory_count >= understory_limit {
            break;
        }
        let bushes_here = if cfg!(target_os = "android") { 3 } else { 4 };
        for b_idx in 0..bushes_here {
            if understory_count >= understory_limit {
                break;
            }
            if !tree_rng.gen_bool(0.85) {
                continue;
            }
            let angle = tree_rng.range_f32(0.0, TAU);
            let dist = tree_rng.range_f32(0.95, 3.10);
            let bx = tree_pos.x + angle.cos() * dist;
            let bz = tree_pos.y + angle.sin() * dist;
            if world_flora_excluded(bx, bz, cur_world) {
                continue;
            }
            if bx.abs() > FOREST_RADIUS_METERS || bz.abs() > FOREST_RADIUS_METERS {
                continue;
            }
            let is_fern = (t_idx + b_idx) % 2 == 0;
            let v_idx = (t_idx * 7 + b_idx) % 3;
            let (mesh, mat) = if is_fern {
                (fern_meshes[v_idx].clone(), fern_mat.clone())
            } else {
                (shrub_meshes[v_idx].clone(), shrub_mat.clone())
            };
            let by = world_flora_height(bx, bz, cur_world)
                .min(world_flora_height(bx - 0.35, bz, cur_world))
                .min(world_flora_height(bx + 0.35, bz, cur_world))
                - 0.16;
            let s_xz = if is_fern {
                tree_rng.range_f32(1.08, 1.72)
            } else {
                tree_rng.range_f32(0.95, 1.55)
            };
            let s_y = if is_fern {
                tree_rng.range_f32(0.95, 1.55)
            } else {
                tree_rng.range_f32(0.82, 1.32)
            };

            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                NotShadowCaster,
                Transform::from_xyz(bx, by, bz)
                    .with_rotation(Quat::from_rotation_y(tree_rng.range_f32(0.0, TAU)))
                    .with_scale(Vec3::new(s_xz, s_y, s_xz)),
                Visibility::Inherited,
                FloraCullable {
                    center: Vec2::new(bx, bz),
                    max_dist_sq: 36.0 * 36.0,
                    is_tall_tree: false,
                },
                ForestFloraEntity,
            ));
            understory_count += 1;
        }
    }

    // 3. Lush static ferns & shrubs flanking front & rear dirt trails (Chapter 1)
    if !is_ch2 {
    for step in 0..48 {
        let z = -76.0 + step as f32 * 1.52 + tree_rng.range_f32(-0.35, 0.35);
        for side in [-1.0_f32, 1.0_f32] {
            if tree_rng.gen_bool(0.28) {
                continue;
            }
            let x = side * tree_rng.range_f32(2.0, 4.1);
            if sdf_exclusion_distance(x, z) < 0.05 {
                continue;
            }
            let is_fern = (step + if side > 0.0 { 1 } else { 0 }) % 2 == 0;
            let v_idx = (step * 5 + if side > 0.0 { 1 } else { 0 }) % 3;
            let (mesh, mat) = if is_fern {
                (fern_meshes[v_idx].clone(), fern_mat.clone())
            } else {
                (shrub_meshes[v_idx].clone(), shrub_mat.clone())
            };
            let y = terrain_height_at(x, z) - if is_fern { 0.05 } else { 0.09 };
            let s_xz = tree_rng.range_f32(0.85, 1.35);
            let s_y = tree_rng.range_f32(0.75, 1.20);
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                NotShadowCaster,
                Transform::from_xyz(x, y, z)
                    .with_rotation(Quat::from_rotation_y(tree_rng.range_f32(0.0, TAU)))
                    .with_scale(Vec3::new(s_xz, s_y, s_xz)),
                Visibility::Inherited,
                FloraCullable {
                    center: Vec2::new(x, z),
                    max_dist_sq: 36.0 * 36.0,
                    is_tall_tree: false,
                },
                ForestFloraEntity,
            ));
        }
    }
    for step in 0..36 {
        let z = 11.0 + step as f32 * 2.0 + tree_rng.range_f32(-0.5, 0.5);
        for side in [-1.0_f32, 1.0_f32] {
            if tree_rng.gen_bool(0.25) {
                continue;
            }
            let x = side * tree_rng.range_f32(2.05, 4.30);
            if sdf_exclusion_distance(x, z) < 0.05 {
                continue;
            }
            let is_fern = (step + if side > 0.0 { 1 } else { 0 }) % 2 == 0;
            let v_idx = (step * 3 + if side > 0.0 { 1 } else { 0 }) % 3;
            let (mesh, mat) = if is_fern {
                (fern_meshes[v_idx].clone(), fern_mat.clone())
            } else {
                (shrub_meshes[v_idx].clone(), shrub_mat.clone())
            };
            let y = terrain_height_at(x, z) - if is_fern { 0.05 } else { 0.09 };
            let s_xz = tree_rng.range_f32(0.85, 1.35);
            let s_y = tree_rng.range_f32(0.70, 1.15);

            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                NotShadowCaster,
                Transform::from_xyz(x, y, z)
                    .with_rotation(Quat::from_rotation_y(tree_rng.range_f32(0.0, TAU)))
                    .with_scale(Vec3::new(s_xz, s_y, s_xz)),
                Visibility::Inherited,
                FloraCullable {
                    center: Vec2::new(x, z),
                    max_dist_sq: 36.0 * 36.0,
                    is_tall_tree: false,
                },
                ForestFloraEntity,
            ));
        }
    }
    }

    // 3b. Dense tall perimeter trees sealing the outer map edges (leaving asphalt road ends clear)
    if cur_world == ActiveWorld::Chapter1 {
        let perim_step = 2.8_f32;
        let mut p_idx = 0_u32;
        for side in [-1.0_f32, 1.0_f32] {
            let mut coord = -101.0_f32;
            while coord <= 101.0_f32 {
                for (px, pz) in [(side * 99.5, coord), (coord, side * 99.5)] {
                    p_idx = p_idx.wrapping_add(1);
                    if (pz - 79.5).abs() < 5.5 {
                        continue;
                    }
                    let y = terrain_height_at(px, pz)
                        .min(terrain_height_at(px - 0.65, pz))
                        .min(terrain_height_at(px + 0.65, pz))
                        .min(terrain_height_at(px, pz - 0.65))
                        .min(terrain_height_at(px, pz + 0.65))
                        - 0.55;
                    let (pool, look_idx) = match p_idx % 3 {
                        0 => (pine_pool.clone(), (p_idx % 3) as u32),
                        1 => (spruce_pool.clone(), 0),
                        _ => (oak_pool.clone(), (p_idx % 3) as u32),
                    };
                    let th = tree_rng.range_f32(13.0, 17.5);
                    let sy = (th / 8.8_f32).clamp(1.2, 1.95);
                    let sxz = sy * tree_rng.range_f32(0.90, 1.15);
                    commands.spawn((
                        PooledTree { pool, variant: p_idx },
                        PooledLook(look_idx),
                        Transform::from_xyz(px, y, pz)
                            .with_rotation(Quat::from_rotation_y(tree_rng.range_f32(0.0, TAU)))
                            .with_scale(Vec3::new(sxz, sy, sxz)),
                        Visibility::Inherited,
                        NotShadowCaster,
                        FloraCullable {
                            center: Vec2::new(px, pz),
                            max_dist_sq: 88.0 * 88.0,
                            is_tall_tree: true,
                        },
                        ForestFloraEntity,
                    ));
                }
                coord += perim_step;
            }
        }
    }

    // 3c. Procedural 3D drifting clouds (World 1 & World 2) — reuse shared material & cached puff mesh
    let cloud_mat = game_mats.sky_cloud.clone();
    let puff_mesh = preload
        .cloud_puff_mesh
        .get_or_insert_with(|| {
            meshes.add(Sphere::new(1.0).mesh().ico(1).expect("cloud ico mesh"))
        })
        .clone();
    let cloud_count = if cfg!(target_os = "android") { 14 } else { 22 };
    for c_i in 0..cloud_count {
        let cx = tree_rng.range_f32(-90.0, 90.0);
        let cz = tree_rng.range_f32(-90.0, 90.0);
        let cy = tree_rng.range_f32(36.0, 50.0);
        let c_scale = tree_rng.range_f32(1.0, 1.85);
        commands
            .spawn((
                Transform::from_xyz(cx, cy, cz),
                Visibility::Inherited,
                SkyCloud {
                    speed: Vec2::new(tree_rng.range_f32(0.45, 1.05), tree_rng.range_f32(-0.25, 0.25)),
                    base_y: cy,
                    phase: c_i as f32 * 0.85,
                },
                ForestFloraEntity,
            ))
            .with_children(|cloud| {
                for puff_idx in 0..4 {
                    let ox = (puff_idx as f32 - 1.5) * 3.1 * c_scale;
                    let oy = if puff_idx == 1 || puff_idx == 2 { 0.8 * c_scale } else { 0.0 };
                    let oz = ((puff_idx % 2) as f32 - 0.5) * 2.2 * c_scale;
                    let r_xz = (3.4 + (puff_idx % 2) as f32 * 1.1) * c_scale;
                    let r_y = (1.35 + if puff_idx == 1 { 0.55 } else { 0.0 }) * c_scale;
                    cloud.spawn((
                        Mesh3d(puff_mesh.clone()),
                        MeshMaterial3d(cloud_mat.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(ox, oy, oz).with_scale(Vec3::new(r_xz, r_y, r_xz * 0.82)),
                    ));
                }
            });
    }
}

#[derive(Default, Clone, Copy)]
struct VegCullCache {
    last_pos: Option<Vec2>,
    last_fwd: Vec2,
    in_post_house: bool,
    in_ch2_cave: bool,
}

/// Distance-squared + camera view-cone frustum culling (with radial & angular hysteresis)
/// plus indoor/outdoor zone culling for grass chunks, trees, understory flora, and `SkyCloud`s.
fn update_vegetation_chunk_lod(
    phase: Res<GamePhase>,
    active_world: Option<Res<ActiveWorld>>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    mut cache: Local<VegCullCache>,
    mut chunks_q: Query<
        (&VegetationChunk, &mut Visibility),
        (Without<FloraCullable>, Without<SkyCloud>),
    >,
    mut flora_q: Query<
        (&FloraCullable, &mut Visibility),
        (Without<VegetationChunk>, Without<SkyCloud>),
    >,
    mut clouds_q: Query<
        (&Transform, &mut Visibility),
        (With<SkyCloud>, Without<VegetationChunk>, Without<FloraCullable>),
    >,
) {
    if !phase.is_in_gameplay() {
        cache.last_pos = None;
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

    let is_ch2 = active_world
        .as_deref()
        .copied()
        .unwrap_or(ActiveWorld::Chapter1)
        == ActiveWorld::Chapter2;

    let next_in_house = !is_ch2
        && if cache.in_post_house {
            player_xz.x.abs() <= 5.55 && player_xz.y >= -5.55 && player_xz.y <= 5.55
        } else {
            player_xz.x.abs() <= 5.15 && player_xz.y >= -5.15 && player_xz.y <= 5.15
        };
    let next_in_cave = is_ch2
        && if cache.in_ch2_cave {
            player_xz.y >= 41.2
        } else {
            player_xz.y >= 43.0
        };
    let zone_changed =
        next_in_house != cache.in_post_house || next_in_cave != cache.in_ch2_cave;

    if !zone_changed {
        if let Some(prev_pos) = cache.last_pos {
            let moved_sq = player_xz.distance_squared(prev_pos);
            let turned = cache.last_fwd.dot(cam_fwd_xz) < 0.996;
            if moved_sq < 0.25 && !turned {
                return;
            }
        }
    }
    cache.last_pos = Some(player_xz);
    cache.last_fwd = cam_fwd_xz;
    cache.in_post_house = next_in_house;
    cache.in_ch2_cave = next_in_cave;

    let near_bubble_sq = 7.5_f32 * 7.5_f32;
    let (grass_show_sq, grass_hide_sq) = if next_in_house || next_in_cave {
        (13.0_f32 * 13.0_f32, 15.5_f32 * 15.5_f32)
    } else {
        (
            GRASS_SHOW_RADIUS * GRASS_SHOW_RADIUS,
            GRASS_HIDE_RADIUS * GRASS_HIDE_RADIUS,
        )
    };

    for (chunk, mut vis) in &mut chunks_q {
        if !chunk.is_grass {
            continue;
        }
        let offset = chunk.center - player_xz;
        let dist_sq = offset.length_squared();
        let currently_shown = *vis != Visibility::Hidden;
        let dot_thresh = if currently_shown { -0.34 } else { -0.18 };
        let dist_thresh = if currently_shown {
            grass_hide_sq
        } else {
            grass_show_sq
        };

        let in_cone = dist_sq <= near_bubble_sq
            || cam_fwd_xz == Vec2::ZERO
            || offset.normalize_or_zero().dot(cam_fwd_xz) >= dot_thresh;
        let want_visible = in_cone && dist_sq <= dist_thresh;
        let target = if want_visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != target {
            *vis = target;
        }
    }

    let tall_bubble_sq = 20.0_f32 * 20.0_f32;
    let indoor_understory_sq = 16.0_f32 * 16.0_f32;
    let indoor_tree_sq = 38.0_f32 * 38.0_f32;

    for (flora, mut vis) in &mut flora_q {
        if next_in_cave && flora.center.y < 24.0 {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        let offset = flora.center - player_xz;
        let dist_sq = offset.length_squared();
        let base_max_sq = if next_in_house {
            if flora.is_tall_tree {
                flora.max_dist_sq.min(indoor_tree_sq)
            } else {
                flora.max_dist_sq.min(indoor_understory_sq)
            }
        } else {
            flora.max_dist_sq
        };

        let currently_shown = *vis != Visibility::Hidden;
        let dist_limit_sq = if currently_shown {
            base_max_sq * 1.14
        } else {
            base_max_sq
        };
        let bubble = if flora.is_tall_tree {
            tall_bubble_sq
        } else {
            near_bubble_sq
        };
        let base_dot = if flora.is_tall_tree { -0.28 } else { -0.18 };
        let dot_thresh = if currently_shown {
            base_dot - 0.14
        } else {
            base_dot
        };

        let want_visible = dist_sq <= dist_limit_sq
            && (dist_sq <= bubble
                || cam_fwd_xz == Vec2::ZERO
                || offset.normalize_or_zero().dot(cam_fwd_xz) >= dot_thresh);
        let target = if want_visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != target {
            *vis = target;
        }
    }

    let cloud_bubble_sq = 34.0_f32 * 34.0_f32;
    let cloud_show_sq = 104.0_f32 * 104.0_f32;
    let cloud_hide_sq = 116.0_f32 * 116.0_f32;
    for (cloud_tf, mut vis) in &mut clouds_q {
        if next_in_house || next_in_cave {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        let cloud_xz = Vec2::new(cloud_tf.translation.x, cloud_tf.translation.z);
        let offset = cloud_xz - player_xz;
        let dist_sq = offset.length_squared();
        let currently_shown = *vis != Visibility::Hidden;
        let dist_limit = if currently_shown {
            cloud_hide_sq
        } else {
            cloud_show_sq
        };
        let dot_limit = if currently_shown { -0.46 } else { -0.30 };
        let want_visible = dist_sq <= dist_limit
            && (dist_sq <= cloud_bubble_sq
                || cam_fwd_xz == Vec2::ZERO
                || offset.normalize_or_zero().dot(cam_fwd_xz) >= dot_limit);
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

fn sync_flora_wind(
    phase: Res<GamePhase>,
    time: Res<Time>,
    mut flora_wind: ResMut<FloraWind>,
) {
    if !phase.is_in_gameplay() {
        return;
    }
    let t = time.elapsed_secs();
    let gust = 0.35 + 0.25 * (t * 0.37).sin() + 0.15 * (t * 0.91).cos();
    flora_wind.strength = gust.clamp(0.15, 0.85);
    flora_wind.direction = Vec2::new((t * 0.08).cos(), (t * 0.08).sin()).normalize_or_zero();
}

fn animate_clouds(
    time: Res<Time>,
    cycle: Option<Res<crate::DayNightCycle>>,
    active_world: Option<Res<ActiveWorld>>,
    game_mats: Option<Res<GameMaterials>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut clouds_q: Query<(&mut Transform, &SkyCloud)>,
    mut last_tint_key: Local<Option<(bool, i32)>>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut tf, cloud) in &mut clouds_q {
        tf.translation.x += cloud.speed.x * dt;
        tf.translation.z += cloud.speed.y * dt;
        tf.translation.y = cloud.base_y + (t * 0.25 + cloud.phase).sin() * 0.35;
        if tf.translation.x > 102.0 {
            tf.translation.x = -102.0;
        }
        if tf.translation.z > 102.0 {
            tf.translation.z = -102.0;
        } else if tf.translation.z < -102.0 {
            tf.translation.z = 102.0;
        }
    }
    if let (Some(gm), Some(mut mats)) = (game_mats, materials) {
        let is_ch2 = active_world
            .as_deref()
            .copied()
            .unwrap_or(ActiveWorld::Chapter1)
            == ActiveWorld::Chapter2;
        let day = 1.0 - cycle.as_ref().map_or(0.0, |c| c.night_factor());
        let quantized_day = (day * 200.0).round() as i32;
        let key = (is_ch2, quantized_day);
        if *last_tint_key != Some(key) {
            *last_tint_key = Some(key);
            if let Some(mut mat) = mats.get_mut(&gm.sky_cloud) {
                mat.base_color = if is_ch2 {
                    Color::srgb(0.28 + day * 0.22, 0.32 + day * 0.24, 0.38 + day * 0.24)
                } else {
                    Color::srgb(0.14 + day * 0.78, 0.17 + day * 0.76, 0.24 + day * 0.72)
                };
            }
        }
    }
}