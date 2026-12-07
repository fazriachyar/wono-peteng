use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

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
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "WONO PETENG — Chapter 1: Pos Sektor IV (Enhanced)".to_string(),
                resolution: (1366.0_f32, 768.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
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
        .add_systems(Update, (update_mission_progression, animate_horror_atmosphere))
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
            0.052
        } else {
            0.038 + mission.horror_tension * 0.014
        };
        fog.falloff = FogFalloff::Exponential {
            density: base_density + (t * 0.28).sin() * 0.0025,
        };
    }

    for (mut light, lamp) in &mut flicker_q {
        let wave = (t * lamp.speed + lamp.phase).sin() * 0.5 + 0.5;
        let spike = ((t * 17.3 + lamp.phase * 3.1).sin() * (t * 29.7).cos()).max(0.0);
        let instability = if mission.generator_running {
            0.38
        } else {
            0.15
        };
        let factor =
            (1.0 - instability * (1.0 - wave) - instability * 1.45 * spike.powi(4)).max(0.10);
        light.intensity = lamp.base_intensity * factor;
    }
}
