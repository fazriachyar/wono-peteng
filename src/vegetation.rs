use std::collections::{HashSet, VecDeque};
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy_flora::{
    BuildInBackground, FloraPlugin, FloraWind, ProceduralTree, TreeAge, TreeLod, TreePreset,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::meshes::terrain_height_at;
use crate::player::PlayerRoot;
use crate::GamePhase;

pub const CHUNK_SIZE_METERS: f32 = 12.0;
pub const GRASS_SHOW_RADIUS: f32 = 26.0;
pub const GRASS_HIDE_RADIUS: f32 = 28.0;
pub const TREE_SHOW_RADIUS: f32 = 44.0;
pub const TREE_HIDE_RADIUS: f32 = 48.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct GrassWindExtension {}

impl MaterialExtension for GrassWindExtension {
    fn vertex_shader() -> ShaderRef {
        "shaders/grass_wind.wesl".into()
    }
}

pub type GrassWindMaterial = ExtendedMaterial<StandardMaterial, GrassWindExtension>;

#[derive(Resource)]
pub struct SharedGrassMaterial(pub Handle<GrassWindMaterial>);

impl FromWorld for SharedGrassMaterial {
    fn from_world(world: &mut World) -> Self {
        let mut materials = world.resource_mut::<Assets<GrassWindMaterial>>();
        let handle = materials.add(ExtendedMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.88,
                reflectance: 0.08,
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
pub struct VegetationChunk {
    pub center: Vec2,
    pub is_grass: bool,
}

#[derive(Component)]
struct FloraCalibrated;

struct PreparedGrassChunk {
    center: Vec2,
    mesh: Mesh,
}

#[derive(Resource, Default)]
struct PendingVegetationQueue {
    grass_chunks: VecDeque<PreparedGrassChunk>,
    flora_spawns: VecDeque<FloraSpawnItem>,
}

struct FloraSpawnItem {
    pos: Vec2,
    gx: i32,
    gz: i32,
    idx: usize,
    is_understory: bool,
}

#[derive(Resource, Default)]
struct FloraCalibrationCache {
    calibrated_materials: HashSet<AssetId<StandardMaterial>>,
    grass_synced_from_flora: bool,
}

pub struct VegetationAtmospherePlugin;

impl Plugin for VegetationAtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<GrassWindMaterial>::default(),
            FloraPlugin,
        ))
        .init_resource::<SharedGrassMaterial>()
        .init_resource::<PendingVegetationQueue>()
        .init_resource::<FloraCalibrationCache>()
        .add_systems(
            Update,
            (
                manage_vegetation_lifecycle,
                stream_vegetation_chunks,
                calibrate_flora_materials,
                update_vegetation_chunk_lod,
                sync_flora_wind,
            ),
        );
    }
}

/// Analytical Signed Distance Field (SDF) exclusion mask:
/// returns `< 0.0` inside the dirt trail (`< 1.60m`), house dinas, porches,
/// genset pad, or remote huts so 0 grass blades or trees penetrate floors/roads.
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

    // 3. Genset pad clearing: X in [8.5, 16.5], Z in [-5.0, 5.0]
    let d_genset_x = (x - 12.5).abs() - 4.0;
    let d_genset_z = z.abs() - 5.0;
    let d_genset = d_genset_x.max(d_genset_z);

    // 4. Remote patrol huts (3 clearings of radius 5.0m)
    let huts = [
        Vec2::new(-28.0, 26.0),
        Vec2::new(30.0, 38.0),
        Vec2::new(-22.0, 62.0),
    ];
    let p = Vec2::new(x, z);
    let mut d_huts = f32::MAX;
    for hut in huts {
        d_huts = d_huts.min(p.distance(hut) - 5.0);
    }

    d_trail.min(d_house).min(d_genset).min(d_huts)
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
        (sum / norm).clamp(0.15, 0.98)
    } else {
        0.5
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

/// Bridson's Poisson Disk Sampling modulated by FBM density inside a 12m x 12m chunk.
fn bridson_poisson_chunk(center_x: f32, center_z: f32, gx: i32, gz: i32) -> Vec<(f32, f32)> {
    let min_dist = if cfg!(target_os = "android") {
        0.26_f32
    } else {
        0.21_f32
    };
    let cell_size = min_dist / std::f32::consts::SQRT_2;
    let grid_dim = (CHUNK_SIZE_METERS / cell_size).ceil() as usize + 1;
    let mut grid: Vec<Option<usize>> = vec![None; grid_dim * grid_dim];
    let mut samples: Vec<(f32, f32)> = Vec::with_capacity(1_400);
    let mut active: Vec<usize> = Vec::with_capacity(256);

    let seed = (gx.wrapping_mul(73_856_093) ^ gz.wrapping_mul(19_349_663)) as u64;
    let mut rng = StdRng::seed_from_u64(seed.wrapping_add(0x9E37_79B9_7F4A_7C15));
    let half = CHUNK_SIZE_METERS * 0.5;
    let max_samples = if cfg!(target_os = "android") {
        820_usize
    } else {
        1_150_usize
    };

    // Seed initial points across the chunk to guarantee coverage around exclusion zones
    for sy in 0..3 {
        for sx in 0..3 {
            let lx = -half + (sx as f32 + 0.5) * (CHUNK_SIZE_METERS / 3.0);
            let lz = -half + (sy as f32 + 0.5) * (CHUNK_SIZE_METERS / 3.0);
            let cx = ((lx + half) / cell_size) as usize;
            let cz = ((lz + half) / cell_size) as usize;
            let gidx = cz.min(grid_dim - 1) * grid_dim + cx.min(grid_dim - 1);
            if grid[gidx].is_none() {
                let idx = samples.len();
                samples.push((lx, lz));
                active.push(idx);
                grid[gidx] = Some(idx);
            }
        }
    }

    let k_attempts = 14_usize;
    while !active.is_empty() && samples.len() < max_samples {
        let a_idx = rng.gen_range(0..active.len());
        let (px, pz) = samples[active[a_idx]];
        let mut found = false;

        for _ in 0..k_attempts {
            let angle = rng.gen_range(0.0..TAU);
            let radius = rng.gen_range(min_dist..(min_dist * 2.0));
            let nx = px + angle.cos() * radius;
            let nz = pz + angle.sin() * radius;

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
                for xx in min_x..=max_x {
                    if let Some(s_idx) = grid[zz * grid_dim + xx] {
                        let (sx, sz) = samples[s_idx];
                        let d2 = (sx - nx) * (sx - nx) + (sz - nz) * (sz - nz);
                        if d2 < min_dist * min_dist {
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
                grid[gz_c as usize * grid_dim + gx_c as usize] = Some(idx);
                found = true;
                break;
            }
        }

        if !found {
            active.swap_remove(a_idx);
        }
    }

    // Filter by SDF exclusion mask + FBM density and sort by Morton Z-order
    let mut filtered: Vec<(u32, f32, f32)> = Vec::with_capacity(samples.len());
    for (lx, lz) in samples {
        let wx = center_x + lx;
        let wz = center_z + lz;
        if sdf_exclusion_distance(wx, wz) < 0.0 {
            continue;
        }
        let density = fbm_density(wx, wz);
        if rng.gen_range(0.0_f32..1.0_f32) > density {
            continue;
        }
        let qx = (((lx + half) / CHUNK_SIZE_METERS).clamp(0.0, 0.999) * 1023.0) as u32;
        let qz = (((lz + half) / CHUNK_SIZE_METERS).clamp(0.0, 0.999) * 1023.0) as u32;
        filtered.push((morton_z_order(qx, qz), lx, lz));
    }

    filtered.sort_unstable_by_key(|item| item.0);
    filtered.into_iter().map(|(_, lx, lz)| (lx, lz)).collect()
}

fn build_grass_chunk_mesh(center_x: f32, center_z: f32, gx: i32, gz: i32) -> Option<Mesh> {
    let clumps = bridson_poisson_chunk(center_x, center_z, gx, gz);
    if clumps.is_empty() {
        return None;
    }

    let blades_per_clump = 2_usize;
    let total_blades = clumps.len() * blades_per_clump;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(total_blades * 7);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(total_blades * 7);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(total_blades * 7);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(total_blades * 7);
    let mut indices: Vec<u32> = Vec::with_capacity(total_blades * 15);

    let seed = (gx.wrapping_mul(19_349_663) ^ gz.wrapping_mul(83_492_791)) as u64;
    let mut rng = StdRng::seed_from_u64(seed.wrapping_add(0x517C_C1B7_2722_0A95));

    for (lx_c, lz_c) in clumps {
        for _ in 0..blades_per_clump {
            let lx = lx_c + rng.gen_range(-0.07_f32..0.07_f32);
            let lz = lz_c + rng.gen_range(-0.07_f32..0.07_f32);
            let wx = center_x + lx;
            let wz = center_z + lz;
            let ground_y = terrain_height_at(wx, wz);

            let yaw = rng.gen_range(0.0..TAU);
            let dir_x = yaw.cos();
            let dir_z = yaw.sin();
            let right_x = -dir_z;
            let right_z = dir_x;

            let blade_h = rng.gen_range(0.30_f32..0.64_f32);
            let blade_w = rng.gen_range(0.032_f32..0.054_f32);
            let bend = rng.gen_range(0.06_f32..0.18_f32);
            let dry_tint = rng.gen_range(0.0_f32..1.0_f32);

            let root_col = [0.04, 0.06, 0.03, 1.0];
            let mid_col = [
                0.11 + dry_tint * 0.05,
                0.18 + dry_tint * 0.04,
                0.08 + dry_tint * 0.02,
                1.0,
            ];
            let upper_col = [
                0.17 + dry_tint * 0.07,
                0.22 + dry_tint * 0.04,
                0.10 + dry_tint * 0.03,
                1.0,
            ];
            let tip_col = [
                0.23 + dry_tint * 0.10,
                0.25 + dry_tint * 0.05,
                0.11 + dry_tint * 0.04,
                1.0,
            ];

            let base_idx = positions.len() as u32;
            let n_vec = Vec3::new(dir_x * 0.22, 0.97, dir_z * 0.22)
                .normalize()
                .to_array();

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

                positions.push([cx - right_x * hw, cy, cz - right_z * hw]);
                positions.push([cx + right_x * hw, cy, cz + right_z * hw]);
                normals.push(n_vec);
                normals.push(n_vec);
                uvs.push([0.0, t]);
                uvs.push([1.0, t]);
                colors.push(seg_c[s]);
                colors.push(seg_c[s]);
            }

            positions.push([lx + dir_x * bend, ground_y + blade_h, lz + dir_z * bend]);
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

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Some(mesh)
}

fn manage_vegetation_lifecycle(
    mut commands: Commands,
    phase: Res<GamePhase>,
    mut last_phase: Local<Option<GamePhase>>,
    mut queue: ResMut<PendingVegetationQueue>,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
) {
    if *last_phase == Some(*phase) {
        return;
    }
    *last_phase = Some(*phase);

    if *phase != GamePhase::Playing {
        queue.grass_chunks.clear();
        queue.flora_spawns.clear();
        for entity in &existing_veg {
            commands.entity(entity).despawn();
        }
        return;
    }

    if !existing_veg.is_empty() || !queue.grass_chunks.is_empty() || !queue.flora_spawns.is_empty() {
        return;
    }

    let mut grass_coords: Vec<(f32, Vec2, i32, i32)> = Vec::new();
    let mut flora_coords: Vec<(f32, FloraSpawnItem)> = Vec::new();

    let half_grid = 3_i32;
    let max_trees_per_chunk = if cfg!(target_os = "android") { 2 } else { 3 };
    let tree_offsets = [
        Vec2::new(-3.8, -3.4),
        Vec2::new(3.6, 3.9),
        Vec2::new(-2.8, 4.2),
    ];
    let shrub_offsets = [
        Vec2::new(-1.8, 2.2),
        Vec2::new(2.1, -2.6),
    ];

    for gx in -half_grid..=half_grid {
        for gz in -half_grid..=half_grid {
            let cx = gx as f32 * CHUNK_SIZE_METERS;
            let cz = gz as f32 * CHUNK_SIZE_METERS;
            let center = Vec2::new(cx, cz);
            let dist = center.length();

            if dist <= GRASS_HIDE_RADIUS + CHUNK_SIZE_METERS {
                grass_coords.push((dist, center, gx, gz));
            }

            if (-8.0..=8.0).contains(&cx) && (-8.0..=8.0).contains(&cz) {
                continue;
            }

            for (idx, offset) in tree_offsets.iter().take(max_trees_per_chunk).enumerate() {
                let tx = cx + offset.x;
                let tz = cz + offset.y;
                if sdf_exclusion_distance(tx, tz) < 1.2 {
                    continue;
                }
                let pos = Vec2::new(tx, tz);
                let d_origin = pos.length();
                if d_origin < 14.0 || d_origin > TREE_HIDE_RADIUS {
                    continue;
                }
                flora_coords.push((
                    d_origin,
                    FloraSpawnItem {
                        pos,
                        gx,
                        gz,
                        idx,
                        is_understory: false,
                    },
                ));
            }

            for (idx, offset) in shrub_offsets.iter().enumerate() {
                let sx = cx + offset.x;
                let sz = cz + offset.y;
                if sdf_exclusion_distance(sx, sz) < 0.6 {
                    continue;
                }
                let pos = Vec2::new(sx, sz);
                let d_origin = pos.length();
                if d_origin < 11.5 || d_origin > TREE_HIDE_RADIUS {
                    continue;
                }
                flora_coords.push((
                    d_origin,
                    FloraSpawnItem {
                        pos,
                        gx,
                        gz,
                        idx: idx + 10,
                        is_understory: true,
                    },
                ));
            }
        }
    }

    grass_coords.sort_by(|a, b| a.0.total_cmp(&b.0));
    flora_coords.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Build all Bridson Poisson + Morton-sorted chunk meshes in parallel using std::thread::scope
    let prepared: Vec<Option<PreparedGrassChunk>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(grass_coords.len());
        for (_, center, gx, gz) in &grass_coords {
            let cx = center.x;
            let cz = center.y;
            let gx_v = *gx;
            let gz_v = *gz;
            handles.push(scope.spawn(move || {
                build_grass_chunk_mesh(cx, cz, gx_v, gz_v).map(|mesh| PreparedGrassChunk {
                    center: Vec2::new(cx, cz),
                    mesh,
                })
            }));
        }
        let mut out = Vec::with_capacity(handles.len());
        for h in handles {
            if let Ok(item) = h.join() {
                out.push(item);
            }
        }
        out
    });

    for item in prepared.into_iter().flatten() {
        queue.grass_chunks.push_back(item);
    }
    for (_, item) in flora_coords {
        queue.flora_spawns.push_back(item);
    }
}

fn stream_vegetation_chunks(
    mut commands: Commands,
    phase: Res<GamePhase>,
    mut meshes: ResMut<Assets<Mesh>>,
    grass_mat: Res<SharedGrassMaterial>,
    mut queue: ResMut<PendingVegetationQueue>,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    if let Some(chunk) = queue.grass_chunks.pop_front() {
        commands.spawn((
            Mesh3d(meshes.add(chunk.mesh)),
            MeshMaterial3d(grass_mat.0.clone()),
            NotShadowCaster,
            Transform::from_xyz(chunk.center.x, 0.0, chunk.center.y),
            VegetationChunk {
                center: chunk.center,
                is_grass: true,
            },
            ForestVegetationEntity,
        ));
        return;
    }

    let flora_per_frame = if cfg!(target_os = "android") { 1 } else { 2 };
    for _ in 0..flora_per_frame {
        let Some(item) = queue.flora_spawns.pop_front() else {
            break;
        };
        let mut params = if (item.gx + item.gz + item.idx as i32) % 3 == 0 {
            TreePreset::Oak.params()
        } else {
            TreePreset::Pine.params()
        };
        params.seed = item.gx.wrapping_mul(73_856_093)
            ^ item.gz.wrapping_mul(19_349_663)
            ^ (item.idx as i32).wrapping_mul(83_492_791);

        let y = terrain_height_at(item.pos.x, item.pos.y);
        let (age, scale) = if item.is_understory {
            (TreeAge(0.32 * params.mature_at()), 0.58)
        } else {
            (TreeAge(f32::INFINITY), 1.0)
        };

        commands.spawn((
            ProceduralTree(params),
            age,
            TreeLod::default(),
            BuildInBackground,
            Transform::from_xyz(item.pos.x, y, item.pos.y).with_scale(Vec3::splat(scale)),
            VegetationChunk {
                center: item.pos,
                is_grass: false,
            },
            ForestVegetationEntity,
        ));
    }
}

/// Calibrates `bevy_flora` wood and leaf `StandardMaterial`s to prevent plastic glare:
/// `reflectance: 0.08`, `perceptual_roughness: 0.86..=0.94`, `metallic: 0.0`,
/// and `AlphaMode::Mask(0.45)` on foliage. Also binds `bevy_flora` foliage texture to grass.
fn calibrate_flora_materials(
    mut commands: Commands,
    flora_trees: Query<(Entity, &Children), (With<ProceduralTree>, Without<FloraCalibrated>)>,
    child_mats: Query<&MeshMaterial3d<StandardMaterial>>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut grass_mats: ResMut<Assets<GrassWindMaterial>>,
    shared_grass: Res<SharedGrassMaterial>,
    mut cache: ResMut<FloraCalibrationCache>,
) {
    for (tree_entity, children) in &flora_trees {
        if children.is_empty() {
            continue;
        }
        let mut calibrated_any = false;
        for child in children.iter() {
            let Ok(mat_handle) = child_mats.get(child) else {
                continue;
            };
            calibrated_any = true;
            let mat_id = mat_handle.0.id();
            if cache.calibrated_materials.contains(&mat_id) {
                continue;
            }
            if let Some(mut mat) = std_mats.get_mut(&mat_handle.0) {
                mat.reflectance = 0.08;
                mat.metallic = 0.0;
                mat.perceptual_roughness = mat.perceptual_roughness.clamp(0.86, 0.94);

                let is_foliage = mat.alpha_mode != AlphaMode::Opaque || mat.double_sided;
                if is_foliage {
                    mat.alpha_mode = AlphaMode::Mask(0.45);
                    if !cache.grass_synced_from_flora {
                        if let Some(ref flora_tex) = mat.base_color_texture {
                            if let Some(mut grass_mat) = grass_mats.get_mut(&shared_grass.0) {
                                grass_mat.base.base_color_texture = Some(flora_tex.clone());
                                grass_mat.base.alpha_mode = AlphaMode::Mask(0.45);
                                cache.grass_synced_from_flora = true;
                            }
                        }
                    }
                }
                cache.calibrated_materials.insert(mat_id);
            }
        }
        if calibrated_any {
            commands.entity(tree_entity).insert(FloraCalibrated);
        }
    }
}

/// Zero-allocation distance hysteresis culling:
/// Grass: <= 26m Visible, > 28m Hidden; Trees/Understory: <= 44m Visible, > 48m Hidden.
fn update_vegetation_chunk_lod(
    phase: Res<GamePhase>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut chunks_q: Query<(&VegetationChunk, &mut Visibility)>,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let Ok(player_tf) = player_q.single() else {
        return;
    };
    let player_xz = Vec2::new(player_tf.translation.x, player_tf.translation.z);

    for (chunk, mut vis) in &mut chunks_q {
        let dist = chunk.center.distance(player_xz);
        let (show_r, hide_r) = if chunk.is_grass {
            (GRASS_SHOW_RADIUS, GRASS_HIDE_RADIUS)
        } else {
            (TREE_SHOW_RADIUS, TREE_HIDE_RADIUS)
        };

        if dist <= show_r && *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        } else if dist > hide_r && *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_flora_wind(
    phase: Res<GamePhase>,
    time: Res<Time>,
    mut flora_wind: ResMut<FloraWind>,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let t = time.elapsed_secs();
    let gust = 0.35 + 0.25 * (t * 0.37).sin() + 0.15 * (t * 0.91).cos();
    flora_wind.strength = gust.clamp(0.15, 0.85);
    flora_wind.direction = Vec2::new((t * 0.08).cos(), (t * 0.08).sin()).normalize_or_zero();
}
