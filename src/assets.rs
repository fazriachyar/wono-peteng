use bevy::asset::{Asset, AssetServer, LoadState, RecursiveDependencyLoadState};
use bevy::audio::AudioSource;
use bevy::prelude::*;
use bevy::shader::Shader;
use bevy::world_serialization::WorldAsset;
use std::collections::HashMap;
#[cfg(not(target_os = "android"))]
use std::path::Path;

pub(crate) fn asset_root_path() -> String {
    #[cfg(target_os = "android")]
    {
        "assets".to_owned()
    }

    #[cfg(not(target_os = "android"))]
    {
        let mut candidates = Vec::with_capacity(3);
        match std::env::current_dir() {
            Ok(directory) => candidates.push(directory.join("assets")),
            Err(error) => warn!("Could not resolve current directory for assets: {error}"),
        }
        match std::env::current_exe() {
            Ok(executable) => {
                let mut directory = executable.parent();
                while let Some(path) = directory {
                    candidates.push(path.join("assets"));
                    directory = path.parent();
                }
            }
            Err(error) => warn!("Could not resolve executable directory for assets: {error}"),
        }

        if let Some(root) = candidates.into_iter().find(|path| path.is_dir()) {
            return root.to_string_lossy().into_owned();
        }

        warn!("Could not find the assets directory; falling back to the default path.");
        "assets".to_owned()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AssetLoadProgress {
    pub loaded: usize,
    pub total: usize,
}

impl AssetLoadProgress {
    pub fn is_complete(self) -> bool {
        self.loaded >= self.total
    }

    pub fn fraction(self) -> f32 {
        if self.total == 0 {
            1.0
        } else {
            (self.loaded as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }
}

#[derive(Resource)]
pub struct GameAssets {
    pub radio_scene: Option<Handle<WorldAsset>>,
    pub generator_scene: Option<Handle<WorldAsset>>,
    pub bima_body_scene: Option<Handle<WorldAsset>>,
    pub bima_hand_flashlight_scene: Option<Handle<WorldAsset>>,
    pub bima_hand_phone_scene: Option<Handle<WorldAsset>>,
    pub darma_logbook_scene: Option<Handle<WorldAsset>>,
    pub archive_bookshelf_scene: Option<Handle<WorldAsset>>,
    pub weathered_wall: Option<Handle<Image>>,
    pub heritage_tile: Option<Handle<Image>>,
    pub wood_teak: Option<Handle<Image>>,
    pub rusted_metal: Option<Handle<Image>>,
    pub forest_ground: Option<Handle<Image>>,
    pub tree_bark: Option<Handle<Image>>,
    pub tree_foliage: Option<Handle<Image>>,
    pub forest_horizon: Option<Handle<Image>>,
    pub phone_wallpaper: Option<Handle<Image>>,
    pub phone_icon_messages: Option<Handle<Image>>,
    pub phone_icon_notes: Option<Handle<Image>>,
    pub phone_icon_camera: Option<Handle<Image>>,
    pub phone_icon_gallery: Option<Handle<Image>>,
    pub river_water: Option<Handle<Image>>,
    pub cave_limestone: Option<Handle<Image>>,
    pub village_wood_aged: Option<Handle<Image>>,
    pub village_house_wall: Option<Handle<Image>>,
    pub village_door_wood: Option<Handle<Image>>,
    pub grass_wind_shader: Option<Handle<Shader>>,
    pub audio: HashMap<&'static str, AudioAsset>,
}

#[cfg(test)]
impl GameAssets {
    pub(crate) fn empty() -> Self {
        Self {
            radio_scene: None,
            generator_scene: None,
            bima_body_scene: None,
            bima_hand_flashlight_scene: None,
            bima_hand_phone_scene: None,
            darma_logbook_scene: None,
            archive_bookshelf_scene: None,
            weathered_wall: None,
            heritage_tile: None,
            wood_teak: None,
            rusted_metal: None,
            forest_ground: None,
            tree_bark: None,
            tree_foliage: None,
            forest_horizon: None,
            phone_wallpaper: None,
            phone_icon_messages: None,
            phone_icon_notes: None,
            phone_icon_camera: None,
            phone_icon_gallery: None,
            river_water: None,
            cave_limestone: None,
            village_wood_aged: None,
            village_house_wall: None,
            village_door_wood: None,
            grass_wind_shader: None,
            audio: HashMap::new(),
        }
    }
}

impl GameAssets {
    /// Collects all external image handles tracked by `GameAssets`.
    pub fn image_handles(&self) -> impl Iterator<Item = &Handle<Image>> {
        [
            self.weathered_wall.as_ref(),
            self.heritage_tile.as_ref(),
            self.wood_teak.as_ref(),
            self.rusted_metal.as_ref(),
            self.forest_ground.as_ref(),
            self.tree_bark.as_ref(),
            self.tree_foliage.as_ref(),
            self.phone_wallpaper.as_ref(),
            self.phone_icon_messages.as_ref(),
            self.phone_icon_notes.as_ref(),
            self.phone_icon_camera.as_ref(),
            self.phone_icon_gallery.as_ref(),
            self.river_water.as_ref(),
            self.cave_limestone.as_ref(),
            self.village_wood_aged.as_ref(),
            self.village_house_wall.as_ref(),
            self.village_door_wood.as_ref(),
        ]
        .into_iter()
        .flatten()
    }

    /// Reports how many external assets (textures, shaders, 3D scenes, and audio)
    /// have settled (`Loaded` or `Failed`) out of the total tracked set.
    pub fn load_progress(&self, asset_server: &AssetServer) -> AssetLoadProgress {
        let mut total = 0_usize;
        let mut loaded = 0_usize;

        for handle in self.image_handles() {
            total += 1;
            if is_settled_state(asset_server.get_load_state(handle.id())) {
                loaded += 1;
            }
        }

        if let Some(ref horizon) = self.forest_horizon {
            total += 1;
            if is_settled_state(asset_server.get_load_state(horizon.id())) {
                loaded += 1;
            }
        }

        if let Some(ref shader) = self.grass_wind_shader {
            total += 1;
            if is_settled_state(asset_server.get_load_state(shader.id())) {
                loaded += 1;
            }
        }

        for scene in [
            &self.radio_scene,
            &self.generator_scene,
            &self.bima_body_scene,
            &self.bima_hand_flashlight_scene,
            &self.bima_hand_phone_scene,
            &self.darma_logbook_scene,
            &self.archive_bookshelf_scene,
        ] {
            if let Some(handle) = scene {
                total += 1;
                if matches!(
                    asset_server.get_recursive_dependency_load_state(handle.id()),
                    Some(
                        RecursiveDependencyLoadState::Loaded
                            | RecursiveDependencyLoadState::Failed(_)
                    )
                ) {
                    loaded += 1;
                }
            }
        }

        for audio in self.audio.values() {
            if audio.is_procedural {
                continue;
            }
            for handle in [&audio.ogg, &audio.wav_fallback] {
                if let Some(h) = handle {
                    total += 1;
                    if is_settled_state(asset_server.get_load_state(h.id())) {
                        loaded += 1;
                    }
                }
            }
        }

        AssetLoadProgress { loaded, total }
    }
}

fn is_settled_state(state: Option<LoadState>) -> bool {
    matches!(state, Some(LoadState::Loaded | LoadState::Failed(_)))
}

pub struct AudioAsset {
    pub ogg: Option<Handle<AudioSource>>,
    pub wav_fallback: Option<Handle<AudioSource>>,
    pub(crate) is_procedural: bool,
}

impl FromWorld for GameAssets {
    fn from_world(world: &mut World) -> Self {
        let asset_server = world.resource::<AssetServer>();
        let audio_files = [
            (
                "rain_ambience",
                "audio/rain_ambience.ogg",
                "audio/rain_ambience.wav",
            ),
            (
                "generator_loop",
                "audio/generator_loop.ogg",
                "audio/generator_loop.wav",
            ),
            (
                "night_crickets",
                "audio/night_crickets.ogg",
                "audio/night_crickets.wav",
            ),
            (
                "leaves_wind",
                "audio/leaves_wind.ogg",
                "audio/leaves_wind.wav",
            ),
            (
                "distant_night_bird",
                "audio/distant_night_bird.ogg",
                "audio/distant_night_bird.wav",
            ),
            (
                "branch_snap",
                "audio/branch_snap.ogg",
                "audio/branch_snap.wav",
            ),
            ("wall_knock", "audio/wall_knock.ogg", "audio/wall_knock.wav"),
            ("door_creak", "audio/door_creak.ogg", "audio/door_creak.wav"),
            ("music_main_menu", "audio/music_main_menu.ogg", "audio/music_main_menu.wav"),
            ("music_intro_fade", "audio/music_intro_fade.ogg", "audio/music_intro_fade.wav"),
            ("music_jumpscare", "audio/music_jumpscare.ogg", "audio/music_jumpscare.wav"),
            ("music_forbidden_forest", "audio/music_forbidden_forest.ogg", "audio/music_forbidden_forest.wav"),
            ("music_world3_dukuh_sela", "audio/music_world3_dukuh_sela.ogg", "audio/music_world3_dukuh_sela.wav"),
            ("music_world4_menara_api", "audio/music_world4_menara_api.ogg", "audio/music_world4_menara_api.wav"),
            ("music_world5_petilasan_gua", "audio/music_world5_petilasan_gua.ogg", "audio/music_world5_petilasan_gua.wav"),
            ("music_world6_puncak_sura", "audio/music_world6_puncak_sura.ogg", "audio/music_world6_puncak_sura.wav"),
            (
                "sms_ringtone",
                "audio/sms_ringtone.ogg",
                "audio/sms_ringtone.wav",
            ),
            (
                "camera_shutter",
                "audio/camera_shutter.ogg",
                "audio/camera_shutter.wav",
            ),
            (
                "footsteps_horror",
                "audio/footsteps_horror.ogg",
                "audio/footsteps_horror.wav",
            ),
            ("kentongan", "audio/kentongan.ogg", "audio/kentongan.wav"),
        ];
        let mut audio: HashMap<&'static str, AudioAsset> = audio_files
            .into_iter()
            .map(|(key, ogg, wav)| {
                (
                    key,
                    AudioAsset {
                        ogg: load_optional(asset_server, ogg),
                        wav_fallback: load_optional(asset_server, wav),
                        is_procedural: false,
                    },
                )
            })
            .collect();

        let radio_scene = load_optional(asset_server, "models/radio_ht.glb#Scene0");
        let generator_scene = load_optional(asset_server, "models/genset.glb#Scene0");
        let bima_body_scene = load_optional(asset_server, "models/bima_body.glb#Scene0");
        let bima_hand_flashlight_scene =
            load_optional(asset_server, "models/bima_hand_flashlight.glb#Scene0");
        let bima_hand_phone_scene =
            load_optional(asset_server, "models/bima_hand_phone.glb#Scene0");
        let darma_logbook_scene =
            load_optional(asset_server, "models/darma_logbook.glb#Scene0");
        let archive_bookshelf_scene =
            load_optional(asset_server, "models/archive_bookshelf.glb#Scene0");
        let weathered_wall = load_optional(asset_server, "textures/weathered_wall.png");
        let heritage_tile = load_optional(asset_server, "textures/heritage_tile.png");
        let wood_teak = load_optional(asset_server, "textures/wood_teak.png");
        let rusted_metal = load_optional(asset_server, "textures/rusted_metal.png");
        let forest_ground = load_optional(asset_server, "textures/forest_ground.png");
        let tree_bark = load_optional(asset_server, "textures/tree_bark.png");
        let tree_foliage = load_optional(asset_server, "textures/tree_foliage.png");
        let forest_horizon = load_optional(asset_server, "textures/forest_horizon.png");
        let phone_wallpaper = load_optional(asset_server, "textures/phone_wallpaper.png");
        let phone_icon_messages = load_optional(asset_server, "textures/phone_icon_messages.png");
        let phone_icon_notes = load_optional(asset_server, "textures/phone_icon_notes.png");
        let phone_icon_camera = load_optional(asset_server, "textures/phone_icon_camera.png");
        let phone_icon_gallery = load_optional(asset_server, "textures/phone_icon_gallery.png");
        let river_water = load_optional(asset_server, "textures/river_water.png");
        let cave_limestone = load_optional(asset_server, "textures/cave_limestone.png");
        let village_wood_aged = load_optional(asset_server, "textures/village_wood_aged.png");
        let village_house_wall = load_optional(asset_server, "textures/village_house_wall.png");
        let village_door_wood = load_optional(asset_server, "textures/village_door_wood.png");
        let grass_wind_shader = load_optional(asset_server, "shaders/grass_wind.wesl");

        let mut audio_assets = world.resource_mut::<Assets<AudioSource>>();
        let stinger_handle = audio_assets.add(build_jumpscare_stinger_wav());
        audio.insert(
            "jumpscare_stinger",
            AudioAsset {
                ogg: None,
                wav_fallback: Some(stinger_handle),
                is_procedural: true,
            },
        );
        let breath_handle = audio_assets.add(build_heavy_breath_wav());
        audio.insert(
            "breath_heavy",
            AudioAsset {
                ogg: None,
                wav_fallback: Some(breath_handle),
                is_procedural: true,
            },
        );

        Self {
            radio_scene,
            generator_scene,
            bima_body_scene,
            bima_hand_flashlight_scene,
            bima_hand_phone_scene,
            darma_logbook_scene,
            archive_bookshelf_scene,
            weathered_wall,
            heritage_tile,
            wood_teak,
            rusted_metal,
            forest_ground,
            tree_bark,
            tree_foliage,
            forest_horizon,
            phone_wallpaper,
            phone_icon_messages,
            phone_icon_notes,
            phone_icon_camera,
            phone_icon_gallery,
            river_water,
            cave_limestone,
            village_wood_aged,
            village_house_wall,
            village_door_wood,
            grass_wind_shader,
            audio,
        }
    }
}

fn encode_pcm16_wav(samples: &[f32], sample_rate: u32) -> AudioSource {
    let data_bytes_len = (samples.len() * 2) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes_len);
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&riff_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // Mono
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes_len.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }
    AudioSource {
        bytes: std::sync::Arc::from(bytes.into_boxed_slice()),
    }
}

fn build_jumpscare_stinger_wav() -> AudioSource {
    let sr = 22_050_u32;
    let dur = 0.85_f32;
    let count = (sr as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut seed: u32 = 0x51A7_E913;
    for i in 0..count {
        let t = i as f32 / sr as f32;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;

        let attack = (t / 0.012).min(1.0);
        let screech_env = attack * (-t * 3.8).exp();
        let sub_env = attack * (-t * 2.6).exp();

        // Dissonant high screech + FM metallic shriek
        let fm = (t * std::f32::consts::TAU * 68.0).sin() * 180.0;
        let hi_a = (t * std::f32::consts::TAU * (1380.0 + fm)).sin();
        let hi_b = (t * std::f32::consts::TAU * 1945.0).sin();
        let hi_c = (t * std::f32::consts::TAU * 2630.0).sin();
        let screech = (hi_a * 0.45 + hi_b * 0.35 + hi_c * 0.20) * screech_env * 0.72;

        // Heavy sub-bass thump
        let sub_freq = 56.0 - t * 26.0;
        let sub = (t * std::f32::consts::TAU * sub_freq).sin() * sub_env * 0.85;

        // Harsh transient burst
        let burst = noise * (-t * 14.0).exp() * 0.45;
        samples.push((screech + sub + burst).tanh());
    }
    encode_pcm16_wav(&samples, sr)
}

fn build_heavy_breath_wav() -> AudioSource {
    let sr = 22_050_u32;
    let dur = 1.25_f32;
    let count = (sr as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut seed: u32 = 0x19B3_77C1;
    let mut lp = 0.0_f32;
    for i in 0..count {
        let t = i as f32 / sr as f32;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
        lp = lp * 0.84 + noise * 0.16;
        let env = if t < 0.45 {
            (t / 0.18).min(1.0) * (1.0 - ((t - 0.18).max(0.0) / 0.27).min(1.0)) * 0.55
        } else {
            let e = t - 0.45;
            (e / 0.12).min(1.0) * (-e * 2.8).exp() * 0.85
        };
        let rasp = (t * std::f32::consts::TAU * 115.0).sin() * 0.18;
        samples.push((lp * 2.2 + rasp) * env);
    }
    encode_pcm16_wav(&samples, sr)
}

fn load_optional<T: Asset>(
    asset_server: &AssetServer,
    rel_path: &'static str,
) -> Option<Handle<T>> {
    #[cfg(not(target_os = "android"))]
    {
        let file_path = rel_path.split_once('#').map_or(rel_path, |(path, _)| path);
        if !Path::new(&asset_root_path()).join(file_path).is_file() {
            warn!("Optional asset is missing; procedural fallback will be used: {rel_path}");
            return None;
        }
    }

    Some(asset_server.load(rel_path))
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn asset_root_resolves_the_project_assets_directory() {
        assert!(Path::new(&asset_root_path()).join("audio").is_dir());
    }

    #[test]
    fn forest_horizon_png_decodes_cleanly() {
        let path = Path::new(&asset_root_path()).join("textures/forest_horizon.png");
        let bytes = std::fs::read(&path).expect("forest_horizon.png should exist");
        let img = Image::from_buffer(
            &bytes,
            bevy::image::ImageType::Extension("png"),
            bevy::image::CompressedImageFormats::NONE,
            true,
            bevy::image::ImageSampler::Default,
            bevy::asset::RenderAssetUsages::default(),
        )
        .expect("forest_horizon.png should decode as a valid PNG image");
        assert_eq!(img.width(), 2048);
        assert_eq!(img.height(), 512);
    }
}