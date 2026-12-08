use bevy::asset::{Asset, AssetServer};
use bevy::audio::AudioSource;
use bevy::prelude::*;
use bevy::scene::Scene;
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

#[derive(Resource)]
pub struct GameAssets {
    pub radio_scene: Option<Handle<Scene>>,
    pub generator_scene: Option<Handle<Scene>>,
    pub pine_tree_scene: Option<Handle<Scene>>,
    pub weathered_wall: Option<Handle<Image>>,
    pub heritage_tile: Option<Handle<Image>>,
    pub wood_teak: Option<Handle<Image>>,
    pub rusted_metal: Option<Handle<Image>>,
    pub forest_ground: Option<Handle<Image>>,
    pub tree_bark: Option<Handle<Image>>,
    pub tree_foliage: Option<Handle<Image>>,
    pub audio: HashMap<&'static str, AudioAsset>,
}

#[cfg(test)]
impl GameAssets {
    pub(crate) fn empty() -> Self {
        Self {
            radio_scene: None,
            generator_scene: None,
            pine_tree_scene: None,
            weathered_wall: None,
            heritage_tile: None,
            wood_teak: None,
            rusted_metal: None,
            forest_ground: None,
            tree_bark: None,
            tree_foliage: None,
            audio: HashMap::new(),
        }
    }
}

pub struct AudioAsset {
    pub ogg: Option<Handle<AudioSource>>,
    pub wav_fallback: Option<Handle<AudioSource>>,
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
        let audio = audio_files
            .into_iter()
            .map(|(key, ogg, wav)| {
                (
                    key,
                    AudioAsset {
                        ogg: load_optional(asset_server, ogg),
                        wav_fallback: load_optional(asset_server, wav),
                    },
                )
            })
            .collect();

        Self {
            radio_scene: load_optional(asset_server, "models/radio_ht.glb#Scene0"),
            generator_scene: load_optional(asset_server, "models/genset.glb#Scene0"),
            pine_tree_scene: load_optional(asset_server, "models/pine_tree.glb#Scene0"),
            weathered_wall: load_optional(asset_server, "textures/weathered_wall.png"),
            heritage_tile: load_optional(asset_server, "textures/heritage_tile.png"),
            wood_teak: load_optional(asset_server, "textures/wood_teak.png"),
            rusted_metal: load_optional(asset_server, "textures/rusted_metal.png"),
            forest_ground: load_optional(asset_server, "textures/forest_ground.png"),
            tree_bark: load_optional(asset_server, "textures/tree_bark.png"),
            tree_foliage: load_optional(asset_server, "textures/tree_foliage.png"),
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
}
