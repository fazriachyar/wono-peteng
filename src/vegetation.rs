use std::collections::VecDeque;
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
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
pub const GRASS_CULL_RADIUS: f32 = 36.0;
pub const TREE_CULL_RADIUS: f32 = 46.0;

#[cfg(target_os = "android")]
const BLADES_PER_CHUNK: usize = 1_650;
#[cfg(not(target_os = "android"))]
const BLADES_PER_CHUNK: usize = 2_200;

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
                perceptual_roughness: 0.85,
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

#[derive(Resource, Default)]
struct PendingVegetationQueue {
    grass_chunks: VecDeque<(Vec2, i32, i32)>,
    tree_spawns: VecDeque<(Vec2, i32, i32, usize)>,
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
        .add_systems(
            Update,
            (
                manage_vegetation_lifecycle,
                stream_vegetation_chunks,
                update_vegetation_chunk_lod,
                sync_flora_wind,
            ),
        );
    }
}

/// Exclusion mask: keeps the dirt trail (radius < 1.65m), house & porches,
/// and genset clearing 100% free of grass blades and trees.
pub fn is_excluded_from_vegetation(x: f32, z: f32) -> bool {
    if (-9.4..=9.4).contains(&x) && (-9.6..=10.6).contains(&z) {
        return true;
    }
    if x.abs() < 1.65 && (8.0..=48.0).contains(&z) {
        return true;
    }
    if (8.5..=16.5).contains(&x) && (-5.0..=5.0).contains(&z) {
        return true;
    }
    false
}

fn build_grass_chunk_mesh(center_x: f32, center_z: f32, gx: i32, gz: i32) -> Option<Mesh> {
    let seed = (gx.wrapping_mul(73_856_093) ^ gz.wrapping_mul(19_349_663)) as u64;
    let mut rng = StdRng::seed_from_u64(seed.wrapping_add(0x9E37_79B9_7F4A_7C15));

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(BLADES_PER_CHUNK * 7);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(BLADES_PER_CHUNK * 7);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(BLADES_PER_CHUNK * 7);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(BLADES_PER_CHUNK * 7);
    let mut indices: Vec<u32> = Vec::with_capacity(BLADES_PER_CHUNK * 15);

    let half = CHUNK_SIZE_METERS * 0.5;
    let mut spawned = 0usize;

    for _ in 0..BLADES_PER_CHUNK {
        let lx = rng.gen_range(-half..half);
        let lz = rng.gen_range(-half..half);
        let wx = center_x + lx;
        let wz = center_z + lz;

        if is_excluded_from_vegetation(wx, wz) {
            continue;
        }

        let ground_y = terrain_height_at(wx, wz);
        let yaw = rng.gen_range(0.0..TAU);
        let dir_x = yaw.cos();
        let dir_z = yaw.sin();
        let right_x = -dir_z;
        let right_z = dir_x;

        let blade_h = rng.gen_range(0.32_f32..0.68_f32);
        let blade_w = rng.gen_range(0.032_f32..0.056_f32);
        let bend = rng.gen_range(0.06_f32..0.19_f32);
        let dry_tint = rng.gen_range(0.0_f32..1.0_f32);

        let root_col = [0.04, 0.06, 0.03, 1.0];
        let mid_col = [
            0.11 + dry_tint * 0.05,
            0.18 + dry_tint * 0.04,
            0.08 + dry_tint * 0.02,
            1.0,
        ];
        let upper_col = [
            0.17 + dry_tint * 0.08,
            0.23 + dry_tint * 0.04,
            0.10 + dry_tint * 0.03,
            1.0,
        ];
        let tip_col = [
            0.24 + dry_tint * 0.11,
            0.26 + dry_tint * 0.05,
            0.12 + dry_tint * 0.04,
            1.0,
        ];

        let base_idx = positions.len() as u32;
        let n_vec = Vec3::new(dir_x * 0.25, 0.96, dir_z * 0.25)
            .normalize()
            .to_array();

        // 3-segment curved grass blade (3 quads + 1 tip triangle = 7 vertices, 15 indices)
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

        // Tip vertex (t = 1.0)
        positions.push([lx + dir_x * bend, ground_y + blade_h, lz + dir_z * bend]);
        normals.push(n_vec);
        uvs.push([0.5, 1.0]);
        colors.push(tip_col);

        // Segment 0 -> 1
        indices.extend_from_slice(&[
            base_idx,
            base_idx + 1,
            base_idx + 2,
            base_idx + 1,
            base_idx + 3,
            base_idx + 2,
        ]);
        // Segment 1 -> 2
        indices.extend_from_slice(&[
            base_idx + 2,
            base_idx + 3,
            base_idx + 4,
            base_idx + 3,
            base_idx + 5,
            base_idx + 4,
        ]);
        // Segment 2 -> Tip
        indices.extend_from_slice(&[base_idx + 4, base_idx + 5, base_idx + 6]);

        spawned += 1;
    }

    if spawned == 0 {
        return None;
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
        queue.tree_spawns.clear();
        for entity in &existing_veg {
            commands.entity(entity).despawn();
        }
        return;
    }

    if !existing_veg.is_empty() || !queue.grass_chunks.is_empty() || !queue.tree_spawns.is_empty() {
        return;
    }

    let mut grass_candidates: Vec<(f32, Vec2, i32, i32)> = Vec::new();
    let mut tree_candidates: Vec<(f32, Vec2, i32, i32, usize)> = Vec::new();

    let half_grid = 3_i32;
    let max_trees_per_chunk = if cfg!(target_os = "android") { 2 } else { 3 };
    let tree_offsets = [
        Vec2::new(-3.8, -3.4),
        Vec2::new(3.6, 3.9),
        Vec2::new(-2.8, 4.2),
    ];

    for gx in -half_grid..=half_grid {
        for gz in -half_grid..=half_grid {
            let cx = gx as f32 * CHUNK_SIZE_METERS;
            let cz = gz as f32 * CHUNK_SIZE_METERS;
            let center = Vec2::new(cx, cz);
            let dist = center.length();

            if dist <= GRASS_CULL_RADIUS + CHUNK_SIZE_METERS {
                grass_candidates.push((dist, center, gx, gz));
            }

            if (-8.0..=8.0).contains(&cx) && (-8.0..=8.0).contains(&cz) {
                continue;
            }

            for (idx, offset) in tree_offsets.iter().take(max_trees_per_chunk).enumerate() {
                let tx = cx + offset.x;
                let tz = cz + offset.y;
                if is_excluded_from_vegetation(tx, tz) {
                    continue;
                }
                let pos = Vec2::new(tx, tz);
                let dist_from_origin = pos.length();
                if dist_from_origin < 14.0 || dist_from_origin > TREE_CULL_RADIUS {
                    continue;
                }
                tree_candidates.push((dist_from_origin, pos, gx, gz, idx));
            }
        }
    }

    grass_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    tree_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

    for (_, center, gx, gz) in grass_candidates {
        queue.grass_chunks.push_back((center, gx, gz));
    }
    for (_, pos, gx, gz, idx) in tree_candidates {
        queue.tree_spawns.push_back((pos, gx, gz, idx));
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

    if let Some((center, gx, gz)) = queue.grass_chunks.pop_front() {
        if let Some(chunk_mesh) = build_grass_chunk_mesh(center.x, center.y, gx, gz) {
            commands.spawn((
                Mesh3d(meshes.add(chunk_mesh)),
                MeshMaterial3d(grass_mat.0.clone()),
                Transform::from_xyz(center.x, 0.0, center.y),
                VegetationChunk {
                    center,
                    is_grass: true,
                },
                ForestVegetationEntity,
            ));
        }
        return;
    }

    let trees_per_frame = if cfg!(target_os = "android") { 1 } else { 2 };
    for _ in 0..trees_per_frame {
        let Some((pos, gx, gz, idx)) = queue.tree_spawns.pop_front() else {
            break;
        };
        let mut params = if (gx + gz + idx as i32) % 3 == 0 {
            TreePreset::Oak.params()
        } else {
            TreePreset::Pine.params()
        };
        params.seed = gx.wrapping_mul(73_856_093)
            ^ gz.wrapping_mul(19_349_663)
            ^ (idx as i32).wrapping_mul(83_492_791);

        let y = terrain_height_at(pos.x, pos.y);
        commands.spawn((
            ProceduralTree(params),
            TreeAge(f32::INFINITY),
            TreeLod::default(),
            BuildInBackground,
            Transform::from_xyz(pos.x, y, pos.y),
            VegetationChunk {
                center: pos,
                is_grass: false,
            },
            ForestVegetationEntity,
        ));
    }
}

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
        let max_r = if chunk.is_grass {
            GRASS_CULL_RADIUS + CHUNK_SIZE_METERS * 0.5
        } else {
            TREE_CULL_RADIUS
        };
        let desired = if dist <= max_r {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != desired {
            *vis = desired;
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
