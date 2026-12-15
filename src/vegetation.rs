use std::collections::HashSet;
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy_flora::{FloraPlugin, FloraWind, ProceduralTree, TreeAge, TreeLod, TreePreset};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::meshes::terrain_height_at;
use crate::player::PlayerRoot;
use crate::world_ch1::{Tree, WallCollider};
use crate::{GamePhase, GameplayVegetationState};

pub const CHUNK_SIZE_METERS: f32 = 12.0;
pub const FOREST_RADIUS_METERS: f32 = 75.0;
#[cfg(target_os = "android")]
pub const GRASS_SHOW_RADIUS: f32 = 18.0;
#[cfg(not(target_os = "android"))]
pub const GRASS_SHOW_RADIUS: f32 = 26.0;
#[cfg(target_os = "android")]
pub const GRASS_HIDE_RADIUS: f32 = 20.0;
#[cfg(not(target_os = "android"))]
pub const GRASS_HIDE_RADIUS: f32 = 28.0;
#[cfg(target_os = "android")]
pub const TREE_SHOW_RADIUS: f32 = 36.0;
#[cfg(not(target_os = "android"))]
pub const TREE_SHOW_RADIUS: f32 = 48.0;
#[cfg(target_os = "android")]
pub const TREE_HIDE_RADIUS: f32 = 40.0;
#[cfg(not(target_os = "android"))]
pub const TREE_HIDE_RADIUS: f32 = 52.0;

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
pub struct ForestFloraEntity;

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
        .init_resource::<FloraCalibrationCache>()
        .add_systems(
            OnEnter(GameplayVegetationState::ActiveGameplay),
            (spawn_forest_vegetation, spawn_forest_flora_on_enter),
        )
        .add_systems(
            OnExit(GameplayVegetationState::ActiveGameplay),
            (despawn_forest_vegetation, despawn_forest_flora_on_exit),
        )
        .add_systems(
            Update,
            (
                calibrate_flora_materials,
                update_vegetation_chunk_lod,
                sync_flora_wind,
            ),
        );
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

    // 3. Genset pad clearing: X in [8.5, 16.5], Z in [-5.0, 5.0]
    let d_genset_x = (x - 12.5).abs() - 4.0;
    let d_genset_z = z.abs() - 5.0;
    let d_genset = d_genset_x.max(d_genset_z);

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

    d_trail.min(d_house).min(d_genset).min(d_huts).min(d_posts)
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

/// Bridson's Poisson Disk Sampling across a 2D square region `[-half_extent, half_extent]^2`.
fn bridson_poisson_region(half_extent: f32, min_dist: f32, seed: u64, max_samples: usize) -> Vec<Vec2> {
    let span = half_extent * 2.0;
    let cell_size = (min_dist / std::f32::consts::SQRT_2).max(0.1);
    let grid_dim = (span / cell_size).ceil() as usize + 1;
    let mut grid: Vec<Option<usize>> = vec![None; grid_dim * grid_dim];
    let mut samples: Vec<Vec2> = Vec::with_capacity(max_samples.min(2_048));
    let mut active: Vec<usize> = Vec::with_capacity(256);
    let mut rng = StdRng::seed_from_u64(seed);

    for sy in 0..4 {
        for sx in 0..4 {
            let x = -half_extent + (sx as f32 + 0.5) * (span / 4.0);
            let z = -half_extent + (sy as f32 + 0.5) * (span / 4.0);
            let cx = ((x + half_extent) / cell_size) as usize;
            let cz = ((z + half_extent) / cell_size) as usize;
            let gidx = cz.min(grid_dim - 1) * grid_dim + cx.min(grid_dim - 1);
            if grid[gidx].is_none() {
                let idx = samples.len();
                samples.push(Vec2::new(x, z));
                active.push(idx);
                grid[gidx] = Some(idx);
            }
        }
    }

    let k_attempts = 16_usize;
    while !active.is_empty() && samples.len() < max_samples {
        let a_idx = rng.gen_range(0..active.len());
        let p = samples[active[a_idx]];
        let mut found = false;

        for _ in 0..k_attempts {
            let angle = rng.gen_range(0.0..TAU);
            let radius = rng.gen_range(min_dist..(min_dist * 2.0));
            let nx = p.x + angle.cos() * radius;
            let nz = p.y + angle.sin() * radius;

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
                for xx in min_x..=max_x {
                    if let Some(s_idx) = grid[zz * grid_dim + xx] {
                        let s = samples[s_idx];
                        let d2 = (s.x - nx) * (s.x - nx) + (s.y - nz) * (s.y - nz);
                        if d2 < min_dist * min_dist {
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
                grid[gz_c as usize * grid_dim + gx_c as usize] = Some(idx);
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

fn despawn_forest_vegetation(
    mut commands: Commands,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
) {
    for entity in &existing_veg {
        commands.entity(entity).despawn();
    }
}

fn spawn_forest_vegetation(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    grass_mat: Res<SharedGrassMaterial>,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
    player_q: Query<&Transform, With<PlayerRoot>>,
) {
    if !existing_veg.is_empty() {
        return;
    }

    let player_xz = player_q
        .single()
        .map(|tf| Vec2::new(tf.translation.x, tf.translation.z))
        .unwrap_or(Vec2::new(0.0, 74.0));

    // 1. Dense grass chunks (12m x 12m) across full 75m forest radius
    let half_grid = 6_i32;
    let mut grass_coords: Vec<(Vec2, i32, i32)> = Vec::new();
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

    let prepared_grass: Vec<Option<PreparedGrassChunk>> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(grass_coords.len());
        for &(center, gx, gz) in &grass_coords {
            handles.push(scope.spawn(move || {
                build_grass_chunk_mesh(center.x, center.y, gx, gz)
                    .map(|mesh| PreparedGrassChunk { center, mesh })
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

    for chunk in prepared_grass.into_iter().flatten() {
        let vis = if chunk.center.distance(player_xz) <= GRASS_HIDE_RADIUS {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        commands.spawn((
            Mesh3d(meshes.add(chunk.mesh)),
            MeshMaterial3d(grass_mat.0.clone()),
            NotShadowCaster,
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
    existing_flora: Query<Entity, With<ForestFloraEntity>>,
    player_q: Query<&Transform, With<PlayerRoot>>,
) {
    if !existing_flora.is_empty() {
        return;
    }

    let player_xz = player_q
        .single()
        .map(|tf| Vec2::new(tf.translation.x, tf.translation.z))
        .unwrap_or(Vec2::new(0.0, 74.0));

    // Full-grown adult forest trees (5.0m - 12.5m height) via Bridson's Poisson Disk Sampling
    let tree_spacing = if cfg!(target_os = "android") {
        6.2_f32
    } else {
        5.0_f32
    };
    let tree_candidates =
        bridson_poisson_region(FOREST_RADIUS_METERS, tree_spacing, 2026_0911, 700);
    let mut tree_rng = StdRng::seed_from_u64(2026_0912);
    let max_tilt_rad = 3.5_f32.to_radians();

    let mut placed_trees: Vec<Vec2> = Vec::with_capacity(tree_candidates.len());
    for (idx, pos) in tree_candidates.into_iter().enumerate() {
        if pos.length() > FOREST_RADIUS_METERS {
            continue;
        }
        if sdf_exclusion_distance(pos.x, pos.y) < 0.6 {
            continue;
        }
        placed_trees.push(pos);

        let mut params = if idx % 3 == 0 {
            TreePreset::Oak.params()
        } else {
            TreePreset::Pine.params()
        };
        params.seed = (pos.x.to_bits() ^ pos.y.to_bits().rotate_left(13) ^ idx as u32) as i32;

        let y = terrain_height_at(pos.x, pos.y) - 0.10;
        let yaw = tree_rng.gen_range(0.0..TAU);
        let tilt_x = tree_rng.gen_range(-max_tilt_rad..max_tilt_rad);
        let tilt_z = tree_rng.gen_range(-max_tilt_rad..max_tilt_rad);
        let target_height = tree_rng.gen_range(5.0_f32..12.5_f32);
        let scale_y = (target_height / 8.8_f32).clamp(0.60, 1.45);
        let scale_xz = scale_y * tree_rng.gen_range(0.85_f32..1.18_f32);
        let vis = if pos.distance(player_xz) <= TREE_HIDE_RADIUS {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

        commands.spawn((
            ProceduralTree(params),
            TreeAge(f32::INFINITY),
            TreeLod::default(),
            Transform::from_xyz(pos.x, y, pos.y)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, tilt_x, tilt_z))
                .with_scale(Vec3::new(scale_xz, scale_y, scale_xz)),
            vis,
            Tree,
            WallCollider {
                half_extents: Vec3::new(0.32 * scale_xz, 2.5, 0.32 * scale_xz),
            },
            VegetationChunk {
                center: pos,
                is_grass: false,
            },
            ForestFloraEntity,
        ));
    }

    // Understory bushes & forest ferns around tree bases and path edges
    let understory_limit = if cfg!(target_os = "android") {
        96_usize
    } else {
        280_usize
    };
    let mut understory_count = 0_usize;
    for (t_idx, tree_pos) in placed_trees.iter().enumerate() {
        if understory_count >= understory_limit {
            break;
        }
        let bushes_here = if cfg!(target_os = "android") { 1 } else { 2 };
        for b_idx in 0..bushes_here {
            if understory_count >= understory_limit {
                break;
            }
            if !tree_rng.gen_bool(0.68) {
                continue;
            }
            let angle = tree_rng.gen_range(0.0..TAU);
            let dist = tree_rng.gen_range(1.1_f32..2.8_f32);
            let bx = tree_pos.x + angle.cos() * dist;
            let bz = tree_pos.y + angle.sin() * dist;
            if sdf_exclusion_distance(bx, bz) < 0.0 {
                continue;
            }
            let b_pos = Vec2::new(bx, bz);
            if b_pos.length() > FOREST_RADIUS_METERS {
                continue;
            }
            let mut params = if (t_idx + b_idx) % 2 == 0 {
                TreePreset::Oak.params()
            } else {
                TreePreset::Pine.params()
            };
            params.seed = ((t_idx * 97 + b_idx * 31) as i32).wrapping_mul(265_443_576);
            let mature_age = params.mature_at();
            let by = terrain_height_at(bx, bz) - 0.06;
            let s_xz = tree_rng.gen_range(0.55_f32..0.88_f32);
            let s_y = tree_rng.gen_range(0.36_f32..0.58_f32);
            let vis = if b_pos.distance(player_xz) <= TREE_HIDE_RADIUS {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };

            commands.spawn((
                ProceduralTree(params),
                TreeAge(0.32 * mature_age),
                TreeLod::default(),
                Transform::from_xyz(bx, by, bz)
                    .with_rotation(Quat::from_rotation_y(tree_rng.gen_range(0.0..TAU)))
                    .with_scale(Vec3::new(s_xz, s_y, s_xz)),
                vis,
                VegetationChunk {
                    center: b_pos,
                    is_grass: false,
                },
                ForestFloraEntity,
            ));
            understory_count += 1;
        }
    }

    // Extra bushes/ferns flanking the dirt patrol trail (x in [2.1..4.2], z in [11.0..73.0])
    for step in 0..16 {
        let z = 11.5 + step as f32 * 3.9 + tree_rng.gen_range(-0.6_f32..0.6_f32);
        for side in [-1.0_f32, 1.0_f32] {
            if tree_rng.gen_bool(0.35) {
                continue;
            }
            let x = side * tree_rng.gen_range(2.15_f32..4.10_f32);
            if sdf_exclusion_distance(x, z) < 0.0 {
                continue;
            }
            let pos = Vec2::new(x, z);
            let mut params = TreePreset::Oak.params();
            params.seed = (step * 131 + if side > 0.0 { 17 } else { 53 }) as i32;
            let mature_age = params.mature_at();
            let y = terrain_height_at(x, z) - 0.06;
            let s_xz = tree_rng.gen_range(0.50_f32..0.78_f32);
            let s_y = tree_rng.gen_range(0.34_f32..0.52_f32);
            let vis = if pos.distance(player_xz) <= TREE_HIDE_RADIUS {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };

            commands.spawn((
                ProceduralTree(params),
                TreeAge(0.32 * mature_age),
                TreeLod::default(),
                Transform::from_xyz(x, y, z)
                    .with_rotation(Quat::from_rotation_y(tree_rng.gen_range(0.0..TAU)))
                    .with_scale(Vec3::new(s_xz, s_y, s_xz)),
                vis,
                VegetationChunk {
                    center: pos,
                    is_grass: false,
                },
                ForestFloraEntity,
            ));
        }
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
/// Grass: <= 26m Visible, > 28m Hidden; Trees/Understory: <= 48m Visible, > 52m Hidden.
fn update_vegetation_chunk_lod(
    phase: Res<GamePhase>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut chunks_q: Query<(&VegetationChunk, &mut Visibility)>,
) {
    if *phase == GamePhase::MainMenu {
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
    if *phase == GamePhase::MainMenu {
        return;
    }
    let t = time.elapsed_secs();
    let gust = 0.35 + 0.25 * (t * 0.37).sin() + 0.15 * (t * 0.91).cos();
    flora_wind.strength = gust.clamp(0.15, 0.85);
    flora_wind.direction = Vec2::new((t * 0.08).cos(), (t * 0.08).sin()).normalize_or_zero();
}
