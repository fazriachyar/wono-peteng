use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_flora::{BuildInBackground, FloraPlugin, FloraWind, ProceduralTree, TreeAge, TreeLod, TreePreset};
use bevy_grass::prelude::*;

use crate::player::PlayerRoot;
use crate::GamePhase;

#[cfg(target_os = "android")]
pub const CHUNK_SIZE_METERS: f32 = 10.0;
#[cfg(not(target_os = "android"))]
pub const CHUNK_SIZE_METERS: f32 = 12.0;

#[cfg(target_os = "android")]
pub const GRASS_MAX_RADIUS: f32 = 16.0;
#[cfg(not(target_os = "android"))]
pub const GRASS_MAX_RADIUS: f32 = 22.0;

#[cfg(target_os = "android")]
pub const CHUNK_CULL_RADIUS: f32 = 38.0;
#[cfg(not(target_os = "android"))]
pub const CHUNK_CULL_RADIUS: f32 = 48.0;

#[derive(Component)]
pub struct ForestVegetationEntity;

#[derive(Component)]
pub struct VegetationChunk {
    pub center: Vec2,
    pub is_grass: bool,
}

#[derive(Resource, Default)]
struct PendingVegetationQueue {
    grass_chunks: VecDeque<Vec2>,
    tree_spawns: VecDeque<(Vec2, i32, i32, usize)>,
    frame_counter: u32,
}

pub struct VegetationAtmospherePlugin;

impl Plugin for VegetationAtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            GrassPlugins.build().disable::<FarGrassPlugin>(),
            FloraPlugin,
        ))
        .init_resource::<PendingVegetationQueue>()
        .add_systems(
            Update,
            (
                manage_vegetation_lifecycle,
                stream_vegetation_chunks,
                update_vegetation_chunk_lod,
                sync_vegetation_wind,
            ),
        );
    }
}

/// Returns `true` for coordinates inside the house, porches, dirt road, or genset clearing
/// so dense grass and procedural trees never clip into walls or walkways.
pub fn is_excluded_from_vegetation(x: f32, z: f32) -> bool {
    if (-9.2..=9.2).contains(&x) && (-9.5..=10.5).contains(&z) {
        return true;
    }
    if x.abs() < 1.8 && (8.5..=46.0).contains(&z) {
        return true;
    }
    if (8.5..=16.5).contains(&x) && (-5.0..=5.0).contains(&z) {
        return true;
    }
    false
}

fn manage_vegetation_lifecycle(
    mut commands: Commands,
    phase: Res<GamePhase>,
    mut last_phase: Local<Option<GamePhase>>,
    mut grass_settings: ResMut<GrassSettings>,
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
        queue.frame_counter = 0;
        for entity in &existing_veg {
            commands.entity(entity).despawn();
        }
        return;
    }

    if !existing_veg.is_empty() || !queue.grass_chunks.is_empty() || !queue.tree_spawns.is_empty() {
        return;
    }

    #[cfg(target_os = "android")]
    {
        *grass_settings = GrassSettings::LOW;
    }
    #[cfg(not(target_os = "android"))]
    {
        *grass_settings = GrassSettings::MEDIUM;
    }

    let mut grass_candidates: Vec<(f32, Vec2)> = Vec::new();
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

            if (-8.0..=8.0).contains(&cx) && (-8.0..=8.0).contains(&cz) {
                continue;
            }

            let center = Vec2::new(cx, cz);
            let dist = center.length();

            if !is_excluded_from_vegetation(cx, cz) && dist <= GRASS_MAX_RADIUS + CHUNK_SIZE_METERS {
                grass_candidates.push((dist, center));
            }

            for (idx, offset) in tree_offsets.iter().take(max_trees_per_chunk).enumerate() {
                let tx = cx + offset.x;
                let tz = cz + offset.y;
                if is_excluded_from_vegetation(tx, tz) {
                    continue;
                }
                let pos = Vec2::new(tx, tz);
                let dist_from_origin = pos.length();
                if dist_from_origin < 13.5 || dist_from_origin > CHUNK_CULL_RADIUS {
                    continue;
                }
                tree_candidates.push((dist_from_origin, pos, gx, gz, idx));
            }
        }
    }

    grass_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    tree_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

    for (_, center) in grass_candidates {
        queue.grass_chunks.push_back(center);
    }
    for (_, pos, gx, gz, idx) in tree_candidates {
        queue.tree_spawns.push_back((pos, gx, gz, idx));
    }
}

fn stream_vegetation_chunks(
    mut commands: Commands,
    phase: Res<GamePhase>,
    mut styles: ResMut<Assets<GrassStyle>>,
    mut queue: ResMut<PendingVegetationQueue>,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    queue.frame_counter = queue.frame_counter.wrapping_add(1);

    let grass_interval = if cfg!(target_os = "android") { 3 } else { 1 };
    if queue.frame_counter % grass_interval == 0 {
        if let Some(center) = queue.grass_chunks.pop_front() {
            commands.spawn((
                GrassField::new(
                    Vec2::splat(CHUNK_SIZE_METERS),
                    GrassStyle::MEADOW,
                    &mut styles,
                ),
                Transform::from_xyz(center.x, 0.0, center.y),
                VegetationChunk {
                    center,
                    is_grass: true,
                },
                ForestVegetationEntity,
            ));
            return;
        }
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
        params.seed = gx.wrapping_mul(73856093)
            ^ gz.wrapping_mul(19349663)
            ^ (idx as i32).wrapping_mul(83492791);

        commands.spawn((
            ProceduralTree(params),
            TreeAge(f32::INFINITY),
            TreeLod::default(),
            BuildInBackground,
            Transform::from_xyz(pos.x, 0.0, pos.y),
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
        let desired = if chunk.is_grass {
            if dist <= GRASS_MAX_RADIUS + CHUNK_SIZE_METERS * 0.5 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            }
        } else if dist <= CHUNK_CULL_RADIUS {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };

        if *vis != desired {
            *vis = desired;
        }
    }
}

fn sync_vegetation_wind(
    phase: Res<GamePhase>,
    time: Res<Time>,
    mut flora_wind: ResMut<FloraWind>,
    mut grass_wind: ResMut<GrassWind>,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let t = time.elapsed_secs();
    let gust = 0.35 + 0.25 * (t * 0.37).sin() + 0.15 * (t * 0.91).cos();
    flora_wind.strength = gust.clamp(0.15, 0.85);
    flora_wind.direction = Vec2::new((t * 0.08).cos(), (t * 0.08).sin()).normalize_or_zero();

    *grass_wind = if gust > 0.6 {
        GrassWind::GUSTY
    } else {
        GrassWind::BREEZE
    };
}
