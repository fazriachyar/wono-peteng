use bevy::light::{atmosphere::ScatteringMedium, Atmosphere};
use bevy::prelude::*;
use bevy_elements::{CivilDate, Climate, ElementsPlugins, WorldClock};
use bevy_flora::{BuildInBackground, FloraPlugin, FloraWind, ProceduralTree, TreeAge, TreeLod, TreePreset};
use bevy_grass::prelude::*;

use crate::player::PlayerRoot;
use crate::{DayNightCycle, GamePhase};

pub const CHUNK_SIZE_METERS: f32 = 16.0;
pub const GRASS_MAX_RADIUS: f32 = 24.0;
pub const TREE_MID_RADIUS: f32 = 48.0;
pub const CHUNK_CULL_RADIUS: f32 = 55.0;

#[derive(Component)]
pub struct ForestVegetationEntity;

#[derive(Component)]
pub struct VegetationChunk {
    pub center: Vec2,
    pub is_grass: bool,
}

#[derive(Component)]
pub struct PhysicalAtmosphereMarker;

pub struct VegetationAtmospherePlugin;

impl Plugin for VegetationAtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            GrassPlugins.build().disable::<FarGrassPlugin>(),
            FloraPlugin,
            ElementsPlugins,
        ))
        .insert_resource(WorldClock::new(CivilDate::new(2026, 6, 21)).at_hour(17.5))
        .insert_resource(Climate::temperate())
        .add_systems(Startup, setup_menu_atmosphere)
        .add_systems(
            Update,
            (
                manage_vegetation_lifecycle,
                update_vegetation_chunk_lod,
                sync_vegetation_wind_and_clock,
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

fn setup_menu_atmosphere(
    mut commands: Commands,
    mut scattering_mediums: ResMut<Assets<ScatteringMedium>>,
    existing_atmo: Query<Entity, With<PhysicalAtmosphereMarker>>,
    mut clock: ResMut<WorldClock>,
) {
    *clock = WorldClock::new(CivilDate::new(2026, 6, 21)).at_hour(17.25);

    if existing_atmo.is_empty() {
        commands.spawn((
            Atmosphere::earth(scattering_mediums.add(ScatteringMedium::default())),
            PhysicalAtmosphereMarker,
        ));
    }
}

fn manage_vegetation_lifecycle(
    mut commands: Commands,
    phase: Res<GamePhase>,
    mut last_phase: Local<Option<GamePhase>>,
    mut styles: ResMut<Assets<GrassStyle>>,
    mut grass_settings: ResMut<GrassSettings>,
    existing_veg: Query<Entity, With<ForestVegetationEntity>>,
) {
    if *last_phase == Some(*phase) {
        return;
    }
    *last_phase = Some(*phase);

    if *phase != GamePhase::Playing {
        for entity in &existing_veg {
            commands.entity(entity).despawn();
        }
        return;
    }

    if !existing_veg.is_empty() {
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

    let half_grid = 3;
    for gx in -half_grid..=half_grid {
        for gz in -half_grid..=half_grid {
            let cx = gx as f32 * CHUNK_SIZE_METERS;
            let cz = gz as f32 * CHUNK_SIZE_METERS;

            if (-8.0..=8.0).contains(&cx) && (-8.0..=8.0).contains(&cz) {
                continue;
            }

            if !is_excluded_from_vegetation(cx, cz) {
                commands.spawn((
                    GrassField::new(Vec2::splat(CHUNK_SIZE_METERS), GrassStyle::MEADOW, &mut styles),
                    Transform::from_xyz(cx, 0.0, cz),
                    VegetationChunk {
                        center: Vec2::new(cx, cz),
                        is_grass: true,
                    },
                    ForestVegetationEntity,
                ));
            }

            let tree_offsets = [
                Vec2::new(-4.8, -4.2),
                Vec2::new(4.5, 4.9),
                Vec2::new(-3.6, 5.4),
            ];
            for (idx, offset) in tree_offsets.iter().enumerate() {
                let tx = cx + offset.x;
                let tz = cz + offset.y;
                if is_excluded_from_vegetation(tx, tz) {
                    continue;
                }
                let dist_from_origin = Vec2::new(tx, tz).length();
                if dist_from_origin < 13.5 || dist_from_origin > CHUNK_CULL_RADIUS {
                    continue;
                }

                let mut params = if (gx + gz + idx as i32) % 3 == 0 {
                    TreePreset::Oak.params()
                } else {
                    TreePreset::Pine.params()
                };
                params.seed = gx.wrapping_mul(73856093) ^ gz.wrapping_mul(19349663) ^ (idx as i32).wrapping_mul(83492791);

                commands.spawn((
                    ProceduralTree(params),
                    TreeAge(f32::INFINITY),
                    TreeLod::default(),
                    BuildInBackground,
                    Transform::from_xyz(tx, 0.0, tz),
                    VegetationChunk {
                        center: Vec2::new(tx, tz),
                        is_grass: false,
                    },
                    ForestVegetationEntity,
                ));
            }
        }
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
            if dist <= GRASS_MAX_RADIUS + CHUNK_SIZE_METERS * 0.75 {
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

fn sync_vegetation_wind_and_clock(
    phase: Res<GamePhase>,
    time: Res<Time>,
    day_night: Res<DayNightCycle>,
    mut clock: ResMut<WorldClock>,
    mut flora_wind: ResMut<FloraWind>,
    mut grass_wind: ResMut<GrassWind>,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let hour = day_night.hour_of_day.rem_euclid(24.0);
    *clock = WorldClock::new(CivilDate::new(2026, 6, 21)).at_hour(hour.into());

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
