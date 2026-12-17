use bevy::asset::{Asset, AssetServer, LoadState, RecursiveDependencyLoadState};
use bevy_seedling::prelude::AudioSample;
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
    pub ui_btn_sprint: Option<Handle<Image>>,
    pub ui_btn_interact: Option<Handle<Image>>,
    pub ui_btn_phone: Option<Handle<Image>>,
    pub ui_btn_pause: Option<Handle<Image>>,
    pub ui_btn_quest: Option<Handle<Image>>,
    pub ui_app_icon: Option<Handle<Image>>,
    pub ui_main_menu_bg: Option<Handle<Image>>,
    pub ui_quest_bg: Option<Handle<Image>>,
    pub item_icon_flashlight: Option<Handle<Image>>,
    pub item_icon_ration: Option<Handle<Image>>,
    pub item_icon_berry: Option<Handle<Image>>,
    pub item_icon_mushroom: Option<Handle<Image>>,
    pub item_icon_medkit: Option<Handle<Image>>,
    pub item_icon_fuel: Option<Handle<Image>>,
    pub item_icon_herb: Option<Handle<Image>>,
    pub item_icon_honey: Option<Handle<Image>>,
    pub item_icon_bamboo_water: Option<Handle<Image>>,
    pub item_icon_resin: Option<Handle<Image>>,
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
            ui_btn_sprint: None,
            ui_btn_interact: None,
            ui_btn_phone: None,
            ui_btn_pause: None,
            ui_btn_quest: None,
            ui_app_icon: None,
            ui_main_menu_bg: None,
            ui_quest_bg: None,
            item_icon_flashlight: None,
            item_icon_ration: None,
            item_icon_berry: None,
            item_icon_mushroom: None,
            item_icon_medkit: None,
            item_icon_fuel: None,
            item_icon_herb: None,
            item_icon_honey: None,
            item_icon_bamboo_water: None,
            item_icon_resin: None,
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
            self.ui_btn_sprint.as_ref(),
            self.ui_btn_interact.as_ref(),
            self.ui_btn_phone.as_ref(),
            self.ui_btn_pause.as_ref(),
            self.ui_btn_quest.as_ref(),
            self.ui_app_icon.as_ref(),
            self.ui_main_menu_bg.as_ref(),
            self.ui_quest_bg.as_ref(),
            self.item_icon_flashlight.as_ref(),
            self.item_icon_ration.as_ref(),
            self.item_icon_berry.as_ref(),
            self.item_icon_mushroom.as_ref(),
            self.item_icon_medkit.as_ref(),
            self.item_icon_fuel.as_ref(),
            self.item_icon_herb.as_ref(),
            self.item_icon_honey.as_ref(),
            self.item_icon_bamboo_water.as_ref(),
            self.item_icon_resin.as_ref(),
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
    pub ogg: Option<Handle<AudioSample>>,
    pub wav_fallback: Option<Handle<AudioSample>>,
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
            ("voice_bima_intro", "audio/voices/voice_bima_intro.ogg", "audio/voices/voice_bima_intro.ogg"),
            ("voice_bima_self_talk_1", "audio/voices/voice_bima_self_talk_1.ogg", "audio/voices/voice_bima_self_talk_1.ogg"),
            ("voice_bima_self_talk_2", "audio/voices/voice_bima_self_talk_2.ogg", "audio/voices/voice_bima_self_talk_2.ogg"),
            ("voice_bima_clue_logbook", "audio/voices/voice_bima_clue_logbook.ogg", "audio/voices/voice_bima_clue_logbook.ogg"),
            ("voice_bima_clue_radio", "audio/voices/voice_bima_clue_radio.ogg", "audio/voices/voice_bima_clue_radio.ogg"),
            ("voice_bima_power_genset", "audio/voices/voice_bima_power_genset.ogg", "audio/voices/voice_bima_power_genset.ogg"),
            ("voice_bima_world2_forest", "audio/voices/voice_bima_world2_forest.ogg", "audio/voices/voice_bima_world2_forest.ogg"),
            ("voice_bima_world3_village", "audio/voices/voice_bima_world3_village.ogg", "audio/voices/voice_bima_world3_village.ogg"),
            ("voice_bima_world4_tower", "audio/voices/voice_bima_world4_tower.ogg", "audio/voices/voice_bima_world4_tower.ogg"),
            ("voice_bima_world5_cave", "audio/voices/voice_bima_world5_cave.ogg", "audio/voices/voice_bima_world5_cave.ogg"),
            ("voice_bima_world6_peak", "audio/voices/voice_bima_world6_peak.ogg", "audio/voices/voice_bima_world6_peak.ogg"),
            ("voice_bima_fear_reaction", "audio/voices/voice_bima_fear_reaction.ogg", "audio/voices/voice_bima_fear_reaction.ogg"),
            ("voice_darma_tape", "audio/voices/voice_darma_tape.ogg", "audio/voices/voice_darma_tape.ogg"),
            ("voice_darma_radio_distress", "audio/voices/voice_darma_radio_distress.ogg", "audio/voices/voice_darma_radio_distress.ogg"),
            ("voice_ghost_call_1", "audio/voices/voice_ghost_call_1.ogg", "audio/voices/voice_ghost_call_1.ogg"),
            ("voice_ghost_call_2", "audio/voices/voice_ghost_call_2.ogg", "audio/voices/voice_ghost_call_2.ogg"),
            ("voice_ghost_call_3", "audio/voices/voice_ghost_call_3.ogg", "audio/voices/voice_ghost_call_3.ogg"),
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
        let ui_btn_sprint = load_optional(asset_server, "textures/ui/btn_sprint.png");
        let ui_btn_interact = load_optional(asset_server, "textures/ui/btn_interact.png");
        let ui_btn_phone = load_optional(asset_server, "textures/ui/btn_phone.png");
        let ui_btn_pause = load_optional(asset_server, "textures/ui/btn_pause.png");
        let ui_btn_quest = load_optional(asset_server, "textures/ui/btn_quest.png");
        let ui_app_icon = load_optional(asset_server, "textures/ui/app_icon.png");
        let ui_main_menu_bg = load_optional(asset_server, "textures/ui/main_menu_bg.png");
        let ui_quest_bg = load_optional(asset_server, "textures/ui/quest_paper_bg.png");
        let item_icon_flashlight = load_optional(asset_server, "textures/items/item_flashlight.png");
        let item_icon_ration = load_optional(asset_server, "textures/items/item_ration.png");
        let item_icon_berry = load_optional(asset_server, "textures/items/item_berry.png");
        let item_icon_mushroom = load_optional(asset_server, "textures/items/item_mushroom.png");
        let item_icon_medkit = load_optional(asset_server, "textures/items/item_medkit.png");
        let item_icon_fuel = load_optional(asset_server, "textures/items/item_fuel.png");
        let item_icon_herb = load_optional(asset_server, "textures/items/item_herb.png");
        let item_icon_honey = load_optional(asset_server, "textures/items/item_honey.png");
        let item_icon_bamboo_water = load_optional(asset_server, "textures/items/item_bamboo_water.png");
        let item_icon_resin = load_optional(asset_server, "textures/items/item_resin.png");
        let grass_wind_shader = load_optional(asset_server, "shaders/grass_wind.wesl");

        let stinger_handle = load_optional(asset_server, "audio/jumpscare_stinger.wav");
        audio.insert(
            "jumpscare_stinger",
            AudioAsset {
                ogg: None,
                wav_fallback: stinger_handle,
                is_procedural: false,
            },
        );
        let breath_handle = load_optional(asset_server, "audio/breath_heavy.wav");
        audio.insert(
            "breath_heavy",
            AudioAsset {
                ogg: None,
                wav_fallback: breath_handle,
                is_procedural: false,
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
            ui_btn_sprint,
            ui_btn_interact,
            ui_btn_phone,
            ui_btn_pause,
            ui_btn_quest,
            ui_app_icon,
            ui_main_menu_bg,
            ui_quest_bg,
            item_icon_flashlight,
            item_icon_ration,
            item_icon_berry,
            item_icon_mushroom,
            item_icon_medkit,
            item_icon_fuel,
            item_icon_herb,
            item_icon_honey,
            item_icon_bamboo_water,
            item_icon_resin,
            grass_wind_shader,
            audio,
        }
    }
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