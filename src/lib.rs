use bevy::asset::AssetPlugin;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

mod assets;
mod audio;
mod meshes;
mod phone_system;
mod player;
mod textures;
mod world_ch1;

use phone_system::PhonePlugin;
use player::PlayerPlugin;
use textures::ProceduralTexturesPlugin;
use world_ch1::WorldCh1Plugin;

#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum GamePhase {
    IntroSmsCutscene,
    Playing,
    ChapterComplete,
}

#[derive(Resource, Debug, Clone)]
pub struct MissionState {
    pub entered_house: bool,
    pub inspected_logbook: bool,
    pub reached_backyard: bool,
    pub generator_running: bool,
    pub generator_photographed: bool,
    pub report_sent: bool,
    pub status_hint: String,
    pub horror_tension: f32,
}

impl Default for MissionState {
    fn default() -> Self {
        Self {
            entered_house: false,
            inspected_logbook: false,
            reached_backyard: false,
            generator_running: false,
            generator_photographed: false,
            report_sent: false,
            status_hint: "Baca pesan SMS dari Pak Hendra...".to_string(),
            horror_tension: 0.18,
        }
    }
}

#[bevy_main]
pub fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets::asset_root_path(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "WONO PETENG — Chapter 1: Pos Sektor IV (Enhanced)".to_string(),
                        resolution: (1366.0_f32, 768.0_f32).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.04, 0.055, 0.08)))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.55, 0.65, 0.8),
            brightness: 400.0, // Naikkan dari 20.0 (coba kisaran 300.0 - 600.0)
        })
        .insert_resource(GamePhase::IntroSmsCutscene)
        .insert_resource(MissionState::default())
        .add_plugins((
            ProceduralTexturesPlugin,
            WorldCh1Plugin,
            PlayerPlugin,
            PhonePlugin,
        ))
        .add_systems(
            Update,
            (update_mission_progression, animate_horror_atmosphere),
        )
        .run();
}

fn update_mission_progression(
    phase: Res<GamePhase>,
    mut mission: ResMut<MissionState>,
    player_q: Query<&Transform, With<player::PlayerRoot>>,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    let Ok(player_tf) = player_q.get_single() else {
        return;
    };
    let p = player_tf.translation;

    if !mission.entered_house && p.x.abs() < 5.2 && p.z > -5.2 && p.z < 5.2 {
        mission.entered_house = true;
        mission.horror_tension = 0.36;
        if !mission.generator_running {
            mission.status_hint =
                "Periksa ruang jaga & telusuri lorong menuju pintu belakang untuk menyalakan genset."
                    .to_string();
        }
    }

    if !mission.reached_backyard && p.z < -5.8 && p.x.abs() < 9.0 {
        mission.reached_backyard = true;
        mission.horror_tension = 0.58;
        if !mission.generator_running {
            mission.status_hint =
                "Dekati genset di halaman belakang lalu tekan [E] untuk menghidupkannya."
                    .to_string();
        }
    }
}

fn animate_horror_atmosphere(
    time: Res<Time>,
    mission: Res<MissionState>,
    mut fog_q: Query<&mut DistanceFog>,
    mut flicker_q: Query<(&mut PointLight, &world_ch1::FlickeringLamp)>,
) {
    let t = time.elapsed_secs();

    if let Ok(mut fog) = fog_q.get_single_mut() {
        let base_density = if mission.generator_running {
            0.032
        } else {
            0.032 + (mission.horror_tension - 0.18).max(0.0) * 0.004
        };
        fog.falloff = FogFalloff::Exponential {
            density: base_density + (t * 0.28).sin() * 0.001,
        };
    }

    for (mut light, lamp) in &mut flicker_q {
        let wave = (t * lamp.speed + lamp.phase).sin() * 0.5 + 0.5;
        let irregular = (t * lamp.speed * 2.73 + lamp.phase * 5.31).sin() * 0.5 + 0.5;
        let pulse = ((t * lamp.speed * 4.7 + lamp.phase * 2.1).sin())
            .max(0.0)
            .powi(10);
        let instability = if mission.generator_running { 1.15 } else { 1.0 };
        let fluctuation = 0.55 * (1.0 - wave) + 0.45 * (1.0 - irregular) + 0.2 * pulse;
        let factor = (1.0 - lamp.variation * instability * fluctuation).clamp(0.88, 1.0);
        light.intensity = lamp.base_intensity * factor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mission_app(phase: GamePhase, position: Vec3) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(phase)
            .insert_resource(MissionState::default())
            .add_systems(Update, update_mission_progression);

        let player = app
            .world_mut()
            .spawn((
                Transform::from_translation(position),
                player::PlayerRoot {
                    yaw: 0.0,
                    pitch: 0.0,
                    walk_bob_timer: 0.0,
                    sway_offset: Vec2::ZERO,
                    movement_velocity: Vec2::ZERO,
                    camera_bob: Vec2::ZERO,
                    camera_roll: 0.0,
                },
            ))
            .id();

        (app, player)
    }

    #[test]
    fn mission_progression_waits_until_playing() {
        let (mut app, _) = mission_app(GamePhase::IntroSmsCutscene, Vec3::new(0.0, 0.0, 0.0));

        app.update();

        let mission = app.world().resource::<MissionState>();
        assert!(!mission.entered_house);
        assert!(!mission.reached_backyard);
    }

    #[test]
    fn mission_progression_records_house_then_backyard() {
        let (mut app, player) = mission_app(GamePhase::Playing, Vec3::new(0.0, 0.0, 0.0));

        app.update();
        {
            let mission = app.world().resource::<MissionState>();
            assert!(mission.entered_house);
            assert!(!mission.reached_backyard);
            assert_eq!(mission.horror_tension, 0.36);
            assert!(mission.status_hint.contains("ruang jaga"));
        }

        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = Vec3::new(0.0, 0.0, -6.0);
        app.update();

        let mission = app.world().resource::<MissionState>();
        assert!(mission.entered_house);
        assert!(mission.reached_backyard);
        assert_eq!(mission.horror_tension, 0.58);
        assert!(mission.status_hint.contains("genset"));
    }

    #[test]
    fn horror_atmosphere_responds_to_generator_state() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(MissionState::default())
            .add_systems(Update, animate_horror_atmosphere);

        let fog = app.world_mut().spawn(DistanceFog::default()).id();
        let lamp = app
            .world_mut()
            .spawn((
                PointLight {
                    intensity: 100.0,
                    ..default()
                },
                world_ch1::FlickeringLamp {
                    base_intensity: 100.0,
                    speed: 1.0,
                    phase: 0.0,
                    variation: 0.15,
                },
            ))
            .id();

        app.update();
        let initial_density = match app.world().get::<DistanceFog>(fog).unwrap().falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        let initial_intensity = app.world().get::<PointLight>(lamp).unwrap().intensity;
        assert!((initial_density - 0.032).abs() < 0.0001);
        assert!((initial_intensity - 92.5).abs() < 0.01);

        app.world_mut()
            .resource_mut::<MissionState>()
            .generator_running = true;
        app.update();

        let running_density = match app.world().get::<DistanceFog>(fog).unwrap().falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        let running_intensity = app.world().get::<PointLight>(lamp).unwrap().intensity;
        assert!((running_density - 0.032).abs() < 0.0001);
        assert!(running_intensity < initial_intensity);
    }
}
