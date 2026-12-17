use std::f32::consts::TAU;

use bevy::asset::{AssetServer, LoadState, RenderAssetUsages};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};

use crate::assets::GameAssets;
use crate::{GraphicsQuality, GraphicsSettings};

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TexturesPreloadState {
    pub external_textures_applied: bool,
}

pub struct ProceduralTexturesPlugin;

impl Plugin for ProceduralTexturesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameMaterials>()
            .init_resource::<TexturesPreloadState>()
            .add_systems(Update, apply_external_textures);
    }
}

#[derive(Resource)]
pub struct GameMaterials {
    pub wall_plaster: Handle<StandardMaterial>,
    pub wall_wainscot: Handle<StandardMaterial>,
    pub ceramic_floor: Handle<StandardMaterial>,
    pub porch_stone: Handle<StandardMaterial>,
    pub aged_wood: Handle<StandardMaterial>,
    pub dark_timber: Handle<StandardMaterial>,
    pub roof_tiles: Handle<StandardMaterial>,
    pub brass_metal: Handle<StandardMaterial>,
    pub dark_iron: Handle<StandardMaterial>,
    pub genset_body: Handle<StandardMaterial>,
    pub glass_window: Handle<StandardMaterial>,
    pub forest_soil: Handle<StandardMaterial>,
    pub dirt_trail: Handle<StandardMaterial>,
    pub forest_leaf: Handle<StandardMaterial>,
    pub tree_bark: Handle<StandardMaterial>,
    pub grass_foliage: Handle<StandardMaterial>,
    pub grass_fiber_texture: Handle<Image>,
    pub rock_moss: Handle<StandardMaterial>,
    pub bima_skin: Handle<StandardMaterial>,
    pub bima_uniform: Handle<StandardMaterial>,
    pub bima_trousers: Handle<StandardMaterial>,
    pub bima_boots: Handle<StandardMaterial>,
    pub flashlight_body: Handle<StandardMaterial>,
    pub flashlight_lens_on: Handle<StandardMaterial>,
    pub flashlight_lens_off: Handle<StandardMaterial>,
    pub phone_chassis: Handle<StandardMaterial>,
    pub phone_screen_mat: Handle<StandardMaterial>,
    pub phone_screen_image: Handle<Image>,
    pub fabric_bed: Handle<StandardMaterial>,
    pub paper_logbook: Handle<StandardMaterial>,
    pub indicator_off: Handle<StandardMaterial>,
    pub indicator_on: Handle<StandardMaterial>,
    pub folder_cardboard: Handle<StandardMaterial>,
    pub folder_dark_green: Handle<StandardMaterial>,
    pub folder_dull_gray: Handle<StandardMaterial>,
    pub foliage_fern: Handle<StandardMaterial>,
    pub foliage_shrub: Handle<StandardMaterial>,
    pub sky_cloud: Handle<StandardMaterial>,
    pub menu_cloud: Handle<StandardMaterial>,
    pub menu_rain: Handle<StandardMaterial>,
    pub porch_lamp_bulb: Handle<StandardMaterial>,
    pub hut_lamp_bulb: Handle<StandardMaterial>,
    pub firefly_glow: Handle<StandardMaterial>,
    pub forage_safe_mushroom: Handle<StandardMaterial>,
    pub forage_toxic_mushroom: Handle<StandardMaterial>,
    pub forage_safe_berry: Handle<StandardMaterial>,
    pub forage_toxic_berry: Handle<StandardMaterial>,
    pub forage_herb: Handle<StandardMaterial>,
    pub forage_honey: Handle<StandardMaterial>,
    pub forage_bamboo: Handle<StandardMaterial>,
    pub forage_resin: Handle<StandardMaterial>,
    pub supply_medkit: Handle<StandardMaterial>,
    pub supply_fuel: Handle<StandardMaterial>,
    pub boundary_red: Handle<StandardMaterial>,
    pub boundary_white: Handle<StandardMaterial>,
    pub sawdust: Handle<StandardMaterial>,
    pub horror_cloth: Handle<StandardMaterial>,
    pub horror_eyes: Handle<StandardMaterial>,
    pub highway_asphalt: Handle<StandardMaterial>,
    pub highway_shoulder: Handle<StandardMaterial>,
    pub highway_stripe: Handle<StandardMaterial>,
    pub horizon_ch1: Handle<StandardMaterial>,
    pub horizon_ch2: Handle<StandardMaterial>,
    pub ch2_rock: Handle<StandardMaterial>,
    pub ch2_camp_tarp: Handle<StandardMaterial>,
    pub ch2_clue_glow: Handle<StandardMaterial>,
    pub ch2_guardian: Handle<StandardMaterial>,
    pub river_water: Handle<StandardMaterial>,
    pub cave_limestone: Handle<StandardMaterial>,
    pub village_wood_aged: Handle<StandardMaterial>,
    pub village_house_wall: Handle<StandardMaterial>,
    pub village_door_wood: Handle<StandardMaterial>,
}

enum GeneratedTex {
    Pbr(Image, Image, Image),
    Single(Image),
}

impl FromWorld for GameMaterials {
    fn from_world(world: &mut World) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;

        let quality = world
            .get_resource::<GraphicsSettings>()
            .map_or_else(|| GraphicsSettings::default().quality, |s| s.quality);
        let horizon_initial = world
            .get_resource::<GameAssets>()
            .and_then(|a| a.forest_horizon.clone());

        // Schedule heavy 512x512 textures first (LPT) across worker threads in one scope.
        let job_order: [usize; 24] = [
            0, 1, 4, 5, 9, 10, 11, 23, // 512x512 heavy PBR sets (incl. terracotta clay roof tiles)
            2, 3, 6, 7, 8, 14, 15, 16, 17, 18, 19, 20, 22, // 256x256 PBR sets (incl. Bima PDL boots)
            12, 13, 21, // grass alpha, grass fiber, pinnate fern frond
        ];
        let next_idx = AtomicUsize::new(0);
        let results: Mutex<Vec<(usize, GeneratedTex)>> = Mutex::new(Vec::with_capacity(24));
        let worker_count = std::thread::available_parallelism()
            .map_or(4, |c| c.get())
            .clamp(2, 8)
            .min(job_order.len());

        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                scope.spawn(|| {
                    loop {
                        let slot = next_idx.fetch_add(1, Ordering::Relaxed);
                        if slot >= job_order.len() {
                            break;
                        }
                        let id = job_order[slot];
                        let tex = match id {
                            0 => build_plaster_pbr(false, quality),
                            1 => build_plaster_pbr(true, quality),
                            2 => build_ceramic_tile_pbr(quality),
                            3 => build_stone_pbr(quality),
                            4 => build_wood_pbr([86, 65, 48], [52, 39, 30], 0.92, quality),
                            5 => build_wood_pbr([56, 43, 34], [34, 26, 20], 0.94, quality),
                            6 => build_metal_pbr([176, 142, 78], 0.28, 0.90, quality),
                            7 => build_metal_pbr([48, 52, 58], 0.54, 0.78, quality),
                            8 => build_metal_pbr([132, 46, 36], 0.46, 0.58, quality),
                            9 => build_forest_soil_pbr(quality),
                            10 => build_dirt_trail_pbr(quality),
                            11 => build_bark_pbr(quality),
                            12 => GeneratedTex::Single(build_grass_blade_rgba(quality)),
                            13 => GeneratedTex::Single(build_grass_fiber_rgba(quality)),
                            14 => build_rock_pbr(quality),
                            15 => build_skin_pbr(quality),
                            16 => build_polhut_uniform_pbr(quality),
                            17 => build_polhut_trousers_pbr(quality),
                            18 => build_metal_pbr([28, 30, 34], 0.36, 0.86, quality),
                            19 => build_fabric_or_skin_pbr([108, 102, 92], 0.90, true, quality),
                            21 => GeneratedTex::Single(build_fern_frond_rgba(quality)),
                            22 => build_pdl_boots_pbr(quality),
                            23 => build_clay_roof_tiles_pbr(quality),
                            _ => build_fabric_or_skin_pbr([184, 172, 144], 0.85, false, quality),
                        };
                        if let Ok(mut guard) = results.lock() {
                            guard.push((id, tex));
                        }
                    }
                });
            }
        });

        let mut images = world.resource_mut::<Assets<Image>>();
        let mut pbr_handles: [Option<(Handle<Image>, Handle<Image>, Handle<Image>)>; 24] =
            std::array::from_fn(|_| None);
        let mut grass_tex_opt: Option<Handle<Image>> = None;
        let mut grass_fiber_opt: Option<Handle<Image>> = None;
        let mut fern_tex_opt: Option<Handle<Image>> = None;

        if let Ok(mut list) = results.into_inner() {
            for (id, tex) in list.drain(..) {
                match tex {
                    GeneratedTex::Pbr(a, n, mr) => {
                        pbr_handles[id] = Some((images.add(a), images.add(n), images.add(mr)));
                    }
                    GeneratedTex::Single(img) => {
                        let h = images.add(img);
                        if id == 12 {
                            grass_tex_opt = Some(h);
                        } else if id == 13 {
                            grass_fiber_opt = Some(h);
                        } else if id == 21 {
                            fern_tex_opt = Some(h);
                        }
                    }
                }
            }
        }

        let mut take_pbr = |id: usize| -> (Handle<Image>, Handle<Image>, Handle<Image>) {
            pbr_handles[id]
                .take()
                .unwrap_or_else(|| (Handle::default(), Handle::default(), Handle::default()))
        };

        let plaster = take_pbr(0);
        let wainscot = take_pbr(1);
        let ceramic = take_pbr(2);
        let stone = take_pbr(3);
        let wood = take_pbr(4);
        let dark_wood = take_pbr(5);
        let brass = take_pbr(6);
        let iron = take_pbr(7);
        let genset = take_pbr(8);
        let soil = take_pbr(9);
        let trail = take_pbr(10);
        let bark = take_pbr(11);
        let grass_tex = grass_tex_opt.unwrap_or_default();
        let grass_fiber_texture = grass_fiber_opt.unwrap_or_default();
        let fern_tex = fern_tex_opt.unwrap_or_default();
        let rock = take_pbr(14);
        let skin = take_pbr(15);
        let uniform = take_pbr(16);
        let trousers = take_pbr(17);
        let flashlight = take_pbr(18);
        let fabric = take_pbr(19);
        let paper = take_pbr(20);
        let boots = take_pbr(22);
        let roof = take_pbr(23);

        let initial_phone_img = create_dynamic_rgba_image(
            256,
            448,
            vec![16; 256 * 448 * 4],
            TextureFormat::Rgba8UnormSrgb,
        );
        let phone_screen_image = images.add(initial_phone_img);

        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();

        Self {
            wall_plaster: materials.add(StandardMaterial {
                base_color_texture: Some(plaster.0),
                normal_map_texture: Some(plaster.1),
                metallic_roughness_texture: Some(plaster.2),
                perceptual_roughness: 0.92,
                reflectance: 0.08,
                metallic: 0.0,
                ..default()
            }),
            wall_wainscot: materials.add(StandardMaterial {
                base_color_texture: Some(wainscot.0),
                normal_map_texture: Some(wainscot.1),
                metallic_roughness_texture: Some(wainscot.2),
                perceptual_roughness: 0.92,
                reflectance: 0.08,
                metallic: 0.0,
                ..default()
            }),
            ceramic_floor: materials.add(StandardMaterial {
                base_color_texture: Some(ceramic.0),
                normal_map_texture: Some(ceramic.1),
                metallic_roughness_texture: Some(ceramic.2),
                perceptual_roughness: 0.84,
                reflectance: 0.12,
                metallic: 0.0,
                ..default()
            }),
            porch_stone: materials.add(StandardMaterial {
                base_color_texture: Some(stone.0.clone()),
                normal_map_texture: Some(stone.1.clone()),
                metallic_roughness_texture: Some(stone.2.clone()),
                perceptual_roughness: 0.92,
                reflectance: 0.08,
                metallic: 0.0,
                ..default()
            }),
            aged_wood: materials.add(StandardMaterial {
                base_color_texture: Some(wood.0),
                normal_map_texture: Some(wood.1.clone()),
                metallic_roughness_texture: Some(wood.2),
                perceptual_roughness: 0.88,
                reflectance: 0.09,
                metallic: 0.0,
                ..default()
            }),
            dark_timber: materials.add(StandardMaterial {
                base_color_texture: Some(dark_wood.0),
                normal_map_texture: Some(dark_wood.1),
                metallic_roughness_texture: Some(dark_wood.2),
                perceptual_roughness: 0.90,
                reflectance: 0.08,
                metallic: 0.0,
                ..default()
            }),
            roof_tiles: materials.add(StandardMaterial {
                base_color_texture: Some(roof.0),
                normal_map_texture: Some(roof.1),
                metallic_roughness_texture: Some(roof.2),
                perceptual_roughness: 1.0,
                reflectance: 0.12,
                metallic: 0.0,
                ..default()
            }),
            brass_metal: materials.add(StandardMaterial {
                base_color_texture: Some(brass.0),
                normal_map_texture: Some(brass.1),
                metallic_roughness_texture: Some(brass.2),
                perceptual_roughness: 1.0,
                metallic: 1.0,
                ..default()
            }),
            dark_iron: materials.add(StandardMaterial {
                base_color_texture: Some(iron.0),
                normal_map_texture: Some(iron.1),
                metallic_roughness_texture: Some(iron.2),
                perceptual_roughness: 1.0,
                metallic: 1.0,
                ..default()
            }),
            genset_body: materials.add(StandardMaterial {
                base_color_texture: Some(genset.0),
                normal_map_texture: Some(genset.1),
                metallic_roughness_texture: Some(genset.2),
                perceptual_roughness: 1.0,
                metallic: 1.0,
                ..default()
            }),
            glass_window: materials.add(StandardMaterial {
                base_color: Color::srgba(0.68, 0.78, 0.84, 0.28),
                perceptual_roughness: 0.16,
                reflectance: 0.20,
                metallic: 0.0,
                double_sided: false,
                cull_mode: Some(Face::Back),
                alpha_mode: AlphaMode::Blend,
                ..default()
            }),
            forest_soil: materials.add(StandardMaterial {
                base_color_texture: Some(soil.0),
                normal_map_texture: Some(soil.1),
                metallic_roughness_texture: Some(soil.2),
                perceptual_roughness: 0.94,
                reflectance: 0.07,
                metallic: 0.0,
                ..default()
            }),
            dirt_trail: materials.add(StandardMaterial {
                base_color_texture: Some(trail.0),
                normal_map_texture: Some(trail.1),
                metallic_roughness_texture: Some(trail.2),
                perceptual_roughness: 0.92,
                reflectance: 0.08,
                metallic: 0.0,
                ..default()
            }),
            forest_leaf: materials.add(StandardMaterial {
                base_color: Color::srgb(0.22, 0.20, 0.10),
                perceptual_roughness: 0.94,
                reflectance: 0.06,
                metallic: 0.0,
                ..default()
            }),
            tree_bark: materials.add(StandardMaterial {
                base_color_texture: Some(bark.0),
                normal_map_texture: Some(bark.1),
                metallic_roughness_texture: Some(bark.2),
                perceptual_roughness: 0.95,
                reflectance: 0.07,
                metallic: 0.0,
                ..default()
            }),
            grass_foliage: materials.add(StandardMaterial {
                base_color: Color::srgb(0.84, 0.90, 0.76),
                base_color_texture: Some(grass_tex.clone()),
                #[cfg(not(target_os = "android"))]
                alpha_mode: AlphaMode::AlphaToCoverage,
                #[cfg(target_os = "android")]
                alpha_mode: AlphaMode::Mask(0.42),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.66,
                reflectance: 0.20,
                metallic: 0.0,
                ..default()
            }),
            grass_fiber_texture,
            rock_moss: materials.add(StandardMaterial {
                base_color_texture: Some(rock.0),
                normal_map_texture: Some(rock.1.clone()),
                metallic_roughness_texture: Some(rock.2.clone()),
                perceptual_roughness: 0.92,
                reflectance: 0.09,
                metallic: 0.0,
                ..default()
            }),
            bima_skin: materials.add(StandardMaterial {
                base_color_texture: Some(skin.0),
                normal_map_texture: Some(skin.1),
                metallic_roughness_texture: Some(skin.2),
                perceptual_roughness: 1.0,
                reflectance: 0.24,
                metallic: 0.0,
                ..default()
            }),
            bima_uniform: materials.add(StandardMaterial {
                base_color_texture: Some(uniform.0),
                normal_map_texture: Some(uniform.1),
                metallic_roughness_texture: Some(uniform.2),
                perceptual_roughness: 1.0,
                reflectance: 0.10,
                metallic: 0.0,
                ..default()
            }),
            bima_trousers: materials.add(StandardMaterial {
                base_color_texture: Some(trousers.0),
                normal_map_texture: Some(trousers.1),
                metallic_roughness_texture: Some(trousers.2),
                perceptual_roughness: 1.0,
                reflectance: 0.09,
                metallic: 0.0,
                ..default()
            }),
            bima_boots: materials.add(StandardMaterial {
                base_color_texture: Some(boots.0),
                normal_map_texture: Some(boots.1),
                metallic_roughness_texture: Some(boots.2),
                perceptual_roughness: 1.0,
                reflectance: 0.14,
                metallic: 0.0,
                ..default()
            }),
            flashlight_body: materials.add(StandardMaterial {
                base_color_texture: Some(flashlight.0),
                normal_map_texture: Some(flashlight.1),
                metallic_roughness_texture: Some(flashlight.2),
                perceptual_roughness: 1.0,
                metallic: 1.0,
                ..default()
            }),
            flashlight_lens_on: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.96, 0.86),
                emissive: LinearRgba::rgb(4.5, 4.2, 3.4),
                perceptual_roughness: 0.1,
                ..default()
            }),
            flashlight_lens_off: materials.add(StandardMaterial {
                base_color: Color::srgb(0.45, 0.48, 0.52),
                perceptual_roughness: 0.15,
                metallic: 0.6,
                ..default()
            }),
            phone_chassis: materials.add(StandardMaterial {
                base_color: Color::srgb(0.08, 0.09, 0.10),
                perceptual_roughness: 0.32,
                metallic: 0.72,
                ..default()
            }),
            phone_screen_mat: materials.add(StandardMaterial {
                base_color_texture: Some(phone_screen_image.clone()),
                emissive_texture: Some(phone_screen_image.clone()),
                emissive: LinearRgba::rgb(1.35, 1.45, 1.35),
                perceptual_roughness: 0.15,
                ..default()
            }),
            phone_screen_image,
            fabric_bed: materials.add(StandardMaterial {
                base_color_texture: Some(fabric.0),
                normal_map_texture: Some(fabric.1.clone()),
                metallic_roughness_texture: Some(fabric.2.clone()),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            paper_logbook: materials.add(StandardMaterial {
                base_color_texture: Some(paper.0),
                normal_map_texture: Some(paper.1),
                metallic_roughness_texture: Some(paper.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            indicator_off: materials.add(StandardMaterial {
                base_color: Color::srgb(0.35, 0.06, 0.05),
                emissive: LinearRgba::rgb(0.4, 0.03, 0.02),
                ..default()
            }),
            indicator_on: materials.add(StandardMaterial {
                base_color: Color::srgb(0.15, 0.95, 0.30),
                emissive: LinearRgba::rgb(0.4, 3.5, 0.7),
                ..default()
            }),
            folder_cardboard: materials.add(StandardMaterial {
                base_color: Color::srgb(0.42, 0.32, 0.21),
                perceptual_roughness: 0.90,
                metallic: 0.0,
                ..default()
            }),
            folder_dark_green: materials.add(StandardMaterial {
                base_color: Color::srgb(0.16, 0.25, 0.18),
                perceptual_roughness: 0.90,
                metallic: 0.0,
                ..default()
            }),
            folder_dull_gray: materials.add(StandardMaterial {
                base_color: Color::srgb(0.30, 0.31, 0.32),
                perceptual_roughness: 0.90,
                metallic: 0.0,
                ..default()
            }),
            foliage_fern: materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(fern_tex),
                alpha_mode: AlphaMode::Mask(0.42),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.62,
                reflectance: 0.22,
                metallic: 0.0,
                ..default()
            }),
            foliage_shrub: materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(grass_tex),
                alpha_mode: AlphaMode::Mask(0.42),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.72,
                reflectance: 0.16,
                metallic: 0.0,
                ..default()
            }),
            sky_cloud: materials.add(StandardMaterial {
                base_color: Color::srgb(0.88, 0.91, 0.96),
                perceptual_roughness: 0.95,
                reflectance: 0.04,
                cull_mode: Some(Face::Back),
                ..default()
            }),
            menu_cloud: materials.add(StandardMaterial {
                base_color: Color::srgba(0.56, 0.62, 0.70, 0.52),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: Some(Face::Back),
                ..default()
            }),
            menu_rain: materials.add(StandardMaterial {
                base_color: Color::srgba(0.72, 0.80, 0.88, 0.42),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: Some(Face::Back),
                ..default()
            }),
            porch_lamp_bulb: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.72, 0.40),
                emissive: LinearRgba::rgb(2.8, 1.5, 0.55),
                reflectance: 0.08,
                ..default()
            }),
            hut_lamp_bulb: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.72, 0.38),
                emissive: LinearRgba::rgb(3.0, 1.6, 0.55),
                unlit: true,
                ..default()
            }),
            firefly_glow: materials.add(StandardMaterial {
                base_color: Color::srgb(0.55, 0.72, 0.28),
                emissive: LinearRgba::rgb(0.55, 0.78, 0.20),
                unlit: true,
                ..default()
            }),
            forage_safe_mushroom: materials.add(StandardMaterial {
                base_color: Color::srgb(0.76, 0.58, 0.34),
                perceptual_roughness: 0.78,
                ..default()
            }),
            forage_toxic_mushroom: materials.add(StandardMaterial {
                base_color: Color::srgb(0.82, 0.16, 0.14),
                perceptual_roughness: 0.45,
                ..default()
            }),
            forage_safe_berry: materials.add(StandardMaterial {
                base_color: Color::srgb(0.88, 0.42, 0.12),
                perceptual_roughness: 0.55,
                ..default()
            }),
            forage_toxic_berry: materials.add(StandardMaterial {
                base_color: Color::srgb(0.26, 0.10, 0.34),
                perceptual_roughness: 0.32,
                ..default()
            }),
            forage_herb: materials.add(StandardMaterial {
                base_color: Color::srgb(0.16, 0.52, 0.22),
                perceptual_roughness: 0.42,
                ..default()
            }),
            forage_honey: materials.add(StandardMaterial {
                base_color: Color::srgb(0.90, 0.62, 0.12),
                emissive: LinearRgba::new(0.18, 0.10, 0.01, 1.0),
                perceptual_roughness: 0.25,
                ..default()
            }),
            forage_bamboo: materials.add(StandardMaterial {
                base_color: Color::srgb(0.32, 0.58, 0.24),
                perceptual_roughness: 0.48,
                ..default()
            }),
            forage_resin: materials.add(StandardMaterial {
                base_color: Color::srgb(0.88, 0.50, 0.10),
                emissive: LinearRgba::new(0.42, 0.20, 0.02, 1.0),
                perceptual_roughness: 0.22,
                ..default()
            }),
            supply_medkit: materials.add(StandardMaterial {
                base_color: Color::srgb(0.86, 0.88, 0.90),
                perceptual_roughness: 0.55,
                ..default()
            }),
            supply_fuel: materials.add(StandardMaterial {
                base_color: Color::srgb(0.78, 0.18, 0.14),
                perceptual_roughness: 0.45,
                metallic: 0.35,
                ..default()
            }),
            boundary_red: materials.add(StandardMaterial {
                base_color: Color::srgb(0.68, 0.075, 0.055),
                perceptual_roughness: 0.88,
                reflectance: 0.09,
                ..default()
            }),
            boundary_white: materials.add(StandardMaterial {
                base_color: Color::srgb(0.88, 0.83, 0.68),
                perceptual_roughness: 0.90,
                reflectance: 0.10,
                ..default()
            }),
            sawdust: materials.add(StandardMaterial {
                base_color: Color::srgb(0.48, 0.30, 0.13),
                perceptual_roughness: 1.0,
                reflectance: 0.06,
                ..default()
            }),
            horror_cloth: materials.add(StandardMaterial {
                base_color: Color::srgba(0.012, 0.014, 0.018, 0.94),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: Some(Face::Back),
                ..default()
            }),
            horror_eyes: materials.add(StandardMaterial {
                base_color: Color::srgb(0.82, 0.16, 0.075),
                emissive: LinearRgba::rgb(3.4, 0.20, 0.045),
                unlit: true,
                ..default()
            }),
            highway_asphalt: materials.add(StandardMaterial {
                base_color: Color::srgb(0.28, 0.29, 0.32),
                base_color_texture: Some(stone.0),
                normal_map_texture: Some(stone.1),
                metallic_roughness_texture: Some(stone.2),
                perceptual_roughness: 0.90,
                reflectance: 0.06,
                ..default()
            }),
            highway_shoulder: materials.add(StandardMaterial {
                base_color: Color::srgb(0.32, 0.27, 0.20),
                perceptual_roughness: 0.96,
                reflectance: 0.04,
                ..default()
            }),
            highway_stripe: materials.add(StandardMaterial {
                base_color: Color::srgb(0.78, 0.75, 0.62),
                perceptual_roughness: 0.72,
                reflectance: 0.10,
                ..default()
            }),
            horizon_ch1: materials.add(StandardMaterial {
                base_color: Color::srgb(0.75, 0.80, 0.78),
                base_color_texture: horizon_initial.clone(),
                alpha_mode: AlphaMode::Mask(0.45),
                double_sided: false,
                cull_mode: Some(Face::Back),
                perceptual_roughness: 0.96,
                reflectance: 0.02,
                ..default()
            }),
            horizon_ch2: materials.add(StandardMaterial {
                base_color: Color::srgb(0.45, 0.52, 0.50),
                base_color_texture: horizon_initial,
                alpha_mode: AlphaMode::Mask(0.45),
                double_sided: false,
                cull_mode: Some(Face::Back),
                perceptual_roughness: 0.96,
                reflectance: 0.02,
                ..default()
            }),
            ch2_rock: materials.add(StandardMaterial {
                base_color: Color::srgb(0.68, 0.70, 0.66),
                normal_map_texture: Some(rock.1.clone()),
                metallic_roughness_texture: Some(rock.2.clone()),
                perceptual_roughness: 0.92,
                reflectance: 0.08,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            ch2_camp_tarp: materials.add(StandardMaterial {
                base_color: Color::srgb(0.20, 0.32, 0.38),
                normal_map_texture: Some(fabric.1.clone()),
                perceptual_roughness: 0.90,
                reflectance: 0.06,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            ch2_clue_glow: materials.add(StandardMaterial {
                base_color: Color::srgb(0.95, 0.84, 0.48),
                emissive: LinearRgba::rgb(0.55, 0.42, 0.12),
                perceptual_roughness: 0.60,
                ..default()
            }),
            ch2_guardian: materials.add(StandardMaterial {
                base_color: Color::srgb(0.04, 0.04, 0.05),
                emissive: LinearRgba::rgb(0.18, 0.02, 0.02),
                perceptual_roughness: 0.95,
                ..default()
            }),
            river_water: materials.add(StandardMaterial {
                base_color: Color::srgb(0.58, 0.74, 0.80),
                emissive: LinearRgba::rgb(0.02, 0.05, 0.065),
                perceptual_roughness: 0.14,
                reflectance: 0.72,
                metallic: 0.06,
                ..default()
            }),
            cave_limestone: materials.add(StandardMaterial {
                base_color: Color::srgb(0.74, 0.76, 0.72),
                normal_map_texture: Some(rock.1.clone()),
                metallic_roughness_texture: Some(rock.2.clone()),
                perceptual_roughness: 0.90,
                reflectance: 0.08,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            village_wood_aged: materials.add(StandardMaterial {
                base_color: Color::srgb(0.84, 0.80, 0.76),
                normal_map_texture: Some(wood.1.clone()),
                perceptual_roughness: 0.88,
                reflectance: 0.08,
                ..default()
            }),
            village_house_wall: materials.add(StandardMaterial {
                base_color: Color::srgb(0.90, 0.86, 0.82),
                normal_map_texture: Some(wood.1.clone()),
                perceptual_roughness: 0.86,
                reflectance: 0.08,
                ..default()
            }),
            village_door_wood: materials.add(StandardMaterial {
                base_color: Color::srgb(0.94, 0.90, 0.86),
                normal_map_texture: Some(wood.1.clone()),
                perceptual_roughness: 0.82,
                reflectance: 0.12,
                ..default()
            }),
        }
    }
}

fn apply_external_textures(
    asset_server: Option<Res<AssetServer>>,
    assets: Option<Res<GameAssets>>,
    settings: Option<Res<GraphicsSettings>>,
    game_materials: Res<GameMaterials>,
    mut preload_state: ResMut<TexturesPreloadState>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if preload_state.external_textures_applied {
        return;
    }
    let (Some(asset_server), Some(assets)) = (asset_server, assets) else {
        preload_state.external_textures_applied = true;
        return;
    };

    let quality = settings
        .as_ref()
        .map_or_else(|| GraphicsSettings::default().quality, |s| s.quality);
    let aniso = anisotropy_for_quality(quality);

    let mut all_settled = true;
    for handle in assets.image_handles() {
        match asset_server.get_load_state(handle.id()) {
            Some(LoadState::Loaded) => {
                if let Some(mut img) = images.get_mut(handle) {
                    upgrade_image_mipmaps_in_place(&mut img);
                    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        address_mode_u: ImageAddressMode::Repeat,
                        address_mode_v: ImageAddressMode::Repeat,
                        mag_filter: ImageFilterMode::Linear,
                        min_filter: ImageFilterMode::Linear,
                        mipmap_filter: ImageFilterMode::Linear,
                        anisotropy_clamp: aniso,
                        ..Default::default()
                    });
                }
            }
            Some(LoadState::Failed(_)) => {}
            _ => {
                all_settled = false;
            }
        }
    }

    if let Some(ref horizon_handle) = assets.forest_horizon {
        match asset_server.get_load_state(horizon_handle.id()) {
            Some(LoadState::Loaded) => {
                if let Some(mut img) = images.get_mut(horizon_handle) {
                    upgrade_image_mipmaps_in_place(&mut img);
                    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        address_mode_u: ImageAddressMode::ClampToEdge,
                        address_mode_v: ImageAddressMode::ClampToEdge,
                        mag_filter: ImageFilterMode::Linear,
                        min_filter: ImageFilterMode::Linear,
                        mipmap_filter: ImageFilterMode::Linear,
                        anisotropy_clamp: aniso,
                        ..Default::default()
                    });
                }
            }
            Some(LoadState::Failed(_)) => {}
            _ => {
                all_settled = false;
            }
        }
    }

    apply_base_color_texture(
        &asset_server,
        assets.rusted_metal.as_ref(),
        &mut materials,
        &[&game_materials.genset_body],
    );
    apply_base_color_texture(
        &asset_server,
        assets.tree_bark.as_ref(),
        &mut materials,
        &[&game_materials.tree_bark],
    );
    apply_base_color_texture(
        &asset_server,
        assets.tree_foliage.as_ref(),
        &mut materials,
        &[&game_materials.forest_leaf],
    );
    apply_base_color_texture(
        &asset_server,
        assets.forest_horizon.as_ref(),
        &mut materials,
        &[&game_materials.horizon_ch1, &game_materials.horizon_ch2],
    );
    apply_base_color_texture(
        &asset_server,
        assets.river_water.as_ref(),
        &mut materials,
        &[&game_materials.river_water],
    );
    apply_base_color_texture(
        &asset_server,
        assets.cave_limestone.as_ref(),
        &mut materials,
        &[&game_materials.cave_limestone, &game_materials.ch2_rock],
    );
    apply_base_color_texture(
        &asset_server,
        assets.village_wood_aged.as_ref(),
        &mut materials,
        &[&game_materials.village_wood_aged],
    );
    apply_base_color_texture(
        &asset_server,
        assets.village_house_wall.as_ref(),
        &mut materials,
        &[&game_materials.village_house_wall],
    );
    if let Some(ref door_handle) = assets.village_door_wood {
        if matches!(asset_server.get_load_state(door_handle.id()), Some(LoadState::Loaded)) {
            if let Some(mut img) = images.get_mut(door_handle) {
                img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::ClampToEdge,
                    address_mode_v: ImageAddressMode::ClampToEdge,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: aniso,
                    ..Default::default()
                });
            }
        }
    }
    apply_base_color_texture(
        &asset_server,
        assets.village_door_wood.as_ref(),
        &mut materials,
        &[&game_materials.village_door_wood],
    );

    if all_settled {
        preload_state.external_textures_applied = true;
    }
}

fn apply_base_color_texture(
    asset_server: &AssetServer,
    texture: Option<&Handle<Image>>,
    materials: &mut Assets<StandardMaterial>,
    targets: &[&Handle<StandardMaterial>],
) {
    let Some(texture) = texture else {
        return;
    };
    if !matches!(
        asset_server.get_load_state(texture.id()),
        Some(LoadState::Loaded)
    ) {
        return;
    }

    for handle in targets {
        if let Some(mut material) = materials.get_mut(*handle) {
            if material.base_color_texture.as_ref() != Some(texture) {
                material.base_color_texture = Some(texture.clone());
            }
        }
    }
}

#[inline]
fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn hash2_vec(x: i32, y: i32, seed: u32) -> (f32, f32) {
    (
        hash2(x, y, seed),
        hash2(x.wrapping_add(17), y.wrapping_sub(31), seed.wrapping_add(97)),
    )
}

#[inline]
fn smooth_lerp(a: f32, b: f32, t: f32) -> f32 {
    let s = t * t * (3.0 - 2.0 * t);
    a + (b - a) * s
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;

    let v00 = hash2(xi, yi, seed);
    let v10 = hash2(xi + 1, yi, seed);
    let v01 = hash2(xi, yi + 1, seed);
    let v11 = hash2(xi + 1, yi + 1, seed);

    let nx0 = smooth_lerp(v00, v10, xf);
    let nx1 = smooth_lerp(v01, v11, xf);
    smooth_lerp(nx0, nx1, yf)
}

fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut freq = 1.0f32;
    let mut norm = 0.0f32;
    for i in 0..octaves {
        sum += value_noise(x * freq, y * freq, seed.wrapping_add(i * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.02;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.5
    }
}

fn domain_warped_fbm(x: f32, y: f32, octaves: u32, seed: u32, warp_strength: f32) -> f32 {
    let wx = fbm(x + 1.7, y + 9.2, 3, seed.wrapping_add(13)) - 0.5;
    let wy = fbm(x + 8.3, y + 2.8, 3, seed.wrapping_add(37)) - 0.5;
    fbm(
        x + wx * warp_strength,
        y + wy * warp_strength,
        octaves,
        seed.wrapping_add(73),
    )
}

/// Returns `(f1, edge_distance)` where `f1` is nearest cell center distance
/// and `edge_distance = f2 - f1` highlights cracks and pebble boundaries.
fn worley_cellular(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut f1 = 99.0_f32;
    let mut f2 = 99.0_f32;

    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = xi + dx;
            let cy = yi + dy;
            let (ox, oy) = hash2_vec(cx, cy, seed);
            let px = cx as f32 + ox;
            let py = cy as f32 + oy;
            let d = ((px - x) * (px - x) + (py - y) * (py - y)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1.min(1.4), (f2 - f1).clamp(0.0, 1.4))
}

#[inline]
fn to_u8(v: f32) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

#[inline]
pub(crate) fn pbr_albedo_size(base_size: u32, quality: GraphicsQuality) -> u32 {
    match quality {
        GraphicsQuality::Low => (base_size / 2).clamp(64, 256),
        GraphicsQuality::Medium | GraphicsQuality::High => base_size.min(512),
    }
}

#[inline]
pub(crate) fn pbr_aux_size(albedo_size: u32, quality: GraphicsQuality) -> u32 {
    match quality {
        GraphicsQuality::Low => (albedo_size / 2).clamp(64, 128),
        GraphicsQuality::Medium => (albedo_size / 2).clamp(128, 256),
        GraphicsQuality::High => albedo_size,
    }
}

#[inline]
fn anisotropy_for_quality(quality: GraphicsQuality) -> u16 {
    match quality {
        GraphicsQuality::Low => 4,
        GraphicsQuality::Medium => 8,
        GraphicsQuality::High => 16,
    }
}

/// Builds a box-filtered RGBA8 mipmap chain in-place for power-of-two textures.
pub(crate) fn build_rgba8_mip_chain(mut data: Vec<u8>, width: u32, height: u32) -> (Vec<u8>, u32) {
    if !width.is_power_of_two()
        || !height.is_power_of_two()
        || width < 2
        || height < 2
        || data.len() != (width as usize) * (height as usize) * 4
    {
        return (data, 1);
    }

    let mip_levels = width.max(height).ilog2() + 1;
    let total_bytes: usize = (0..mip_levels)
        .map(|lvl| ((width >> lvl).max(1) as usize) * ((height >> lvl).max(1) as usize) * 4)
        .sum();
    data.reserve(total_bytes.saturating_sub(data.len()));

    let mut prev_offset = 0_usize;
    let mut prev_w = width as usize;
    let mut prev_h = height as usize;

    for _ in 1..mip_levels {
        let next_w = (prev_w >> 1).max(1);
        let next_h = (prev_h >> 1).max(1);
        let next_offset = data.len();
        data.resize(next_offset + next_w * next_h * 4, 0);
        let (src_all, dst) = data.split_at_mut(next_offset);
        let src = &src_all[prev_offset..prev_offset + prev_w * prev_h * 4];

        for ny in 0..next_h {
            let sy0 = (ny * 2).min(prev_h - 1);
            let sy1 = (ny * 2 + 1).min(prev_h - 1);
            for nx in 0..next_w {
                let sx0 = (nx * 2).min(prev_w - 1);
                let sx1 = (nx * 2 + 1).min(prev_w - 1);
                let i00 = (sy0 * prev_w + sx0) * 4;
                let i10 = (sy0 * prev_w + sx1) * 4;
                let i01 = (sy1 * prev_w + sx0) * 4;
                let i11 = (sy1 * prev_w + sx1) * 4;
                let out_i = (ny * next_w + nx) * 4;
                for c in 0..4 {
                    let sum = u16::from(src[i00 + c])
                        + u16::from(src[i10 + c])
                        + u16::from(src[i01 + c])
                        + u16::from(src[i11 + c]);
                    dst[out_i + c] = ((sum + 2) >> 2) as u8;
                }
            }
        }

        prev_offset = next_offset;
        prev_w = next_w;
        prev_h = next_h;
    }

    (data, mip_levels)
}

fn upgrade_image_mipmaps_in_place(img: &mut Image) {
    if img.texture_descriptor.mip_level_count > 1 {
        return;
    }
    if !matches!(
        img.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    ) {
        return;
    }
    let w = img.texture_descriptor.size.width;
    let h = img.texture_descriptor.size.height;
    let Some(raw) = img.data.take() else {
        return;
    };
    let (with_mips, mip_levels) = build_rgba8_mip_chain(raw, w, h);
    img.data = Some(with_mips);
    img.texture_descriptor.mip_level_count = mip_levels;
}

fn create_dynamic_rgba_image(
    width: u32,
    height: u32,
    data: Vec<u8>,
    format: TextureFormat,
) -> Image {
    let mut img = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Nearest,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

fn create_rgba_image_with_usage(
    width: u32,
    height: u32,
    data: Vec<u8>,
    format: TextureFormat,
    repeat: bool,
    quality: GraphicsQuality,
    usages: RenderAssetUsages,
) -> Image {
    let (mip_data, mip_levels) = build_rgba8_mip_chain(data, width, height);
    let mut img = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        mip_data,
        format,
        usages,
    );
    img.texture_descriptor.mip_level_count = mip_levels;
    let mode = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: anisotropy_for_quality(quality),
        ..ImageSamplerDescriptor::linear()
    });
    img
}

/// Cache-friendly row-major 3x3 Sobel Tangent-Space Normal Generator.
fn sobel_normal_map(heights: &[f32], w: u32, h: u32, strength: f32) -> Vec<u8> {
    let w_usize = w as usize;
    let h_usize = h as usize;
    let mut out = vec![0u8; w_usize * h_usize * 4];
    let scale = strength * 0.25;

    for y in 0..h_usize {
        let ym = if y == 0 { h_usize - 1 } else { y - 1 };
        let yp = if y + 1 == h_usize { 0 } else { y + 1 };
        let row_m = ym * w_usize;
        let row_0 = y * w_usize;
        let row_p = yp * w_usize;

        for x in 0..w_usize {
            let xm = if x == 0 { w_usize - 1 } else { x - 1 };
            let xp = if x + 1 == w_usize { 0 } else { x + 1 };

            let tl = heights[row_m + xm];
            let tc = heights[row_m + x];
            let tr = heights[row_m + xp];
            let ml = heights[row_0 + xm];
            let mr = heights[row_0 + xp];
            let bl = heights[row_p + xm];
            let bc = heights[row_p + x];
            let br = heights[row_p + xp];

            let gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
            let gy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);

            let dx = -gx * scale;
            let dy = -gy * scale;
            let dz = 1.0_f32;
            let inv_len = 1.0_f32 / (dx * dx + dy * dy + dz * dz).sqrt();

            let idx = (row_0 + x) * 4;
            out[idx] = to_u8(((dx * inv_len) * 0.5 + 0.5) * 255.0);
            out[idx + 1] = to_u8(((dy * inv_len) * 0.5 + 0.5) * 255.0);
            out[idx + 2] = to_u8(((dz * inv_len) * 0.5 + 0.5) * 255.0);
            out[idx + 3] = 255;
        }
    }

    out
}

fn generate_pbr_raw<F>(
    w: u32,
    h: u32,
    normal_strength: f32,
    quality: GraphicsQuality,
    pixel_fn: F,
) -> GeneratedTex
where
    F: Fn(u32, u32, u32, u32) -> ([u8; 4], f32, f32, f32),
{
    let aux_w = pbr_aux_size(w, quality);
    let aux_h = pbr_aux_size(h, quality);
    let n = (w * h) as usize;
    let aux_n = (aux_w * aux_h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0_f32; aux_n];
    let mut mr_bytes = vec![0u8; aux_n * 4];
    let w_usize = w as usize;
    let aux_w_usize = aux_w as usize;

    if aux_w == w && aux_h == h {
        for y in 0..h {
            let row = y as usize * w_usize;
            for x in 0..w {
                let (rgba, height, rough, metal) = pixel_fn(x, y, w, h);
                let p = row + x as usize;
                let p4 = p * 4;
                albedo[p4..p4 + 4].copy_from_slice(&rgba);
                heights[p] = height;
                mr_bytes[p4] = 255;
                mr_bytes[p4 + 1] = to_u8(rough.clamp(0.04, 1.0) * 255.0);
                mr_bytes[p4 + 2] = to_u8(metal.clamp(0.0, 1.0) * 255.0);
                mr_bytes[p4 + 3] = 255;
            }
        }
    } else {
        let mut rough_acc = vec![0.0_f32; aux_n];
        let mut metal_acc = vec![0.0_f32; aux_n];
        let mut counts = vec![0_u16; aux_n];
        for y in 0..h {
            let row = y as usize * w_usize;
            let ay = ((y * aux_h) / h) as usize;
            let aux_row = ay * aux_w_usize;
            for x in 0..w {
                let (rgba, height, rough, metal) = pixel_fn(x, y, w, h);
                let p = row + x as usize;
                let p4 = p * 4;
                albedo[p4..p4 + 4].copy_from_slice(&rgba);

                let ax = ((x * aux_w) / w) as usize;
                let ap = aux_row + ax;
                heights[ap] += height;
                rough_acc[ap] += rough.clamp(0.04, 1.0);
                metal_acc[ap] += metal.clamp(0.0, 1.0);
                counts[ap] = counts[ap].saturating_add(1);
            }
        }
        for i in 0..aux_n {
            let inv = 1.0 / f32::from(counts[i].max(1));
            heights[i] *= inv;
            let p4 = i * 4;
            mr_bytes[p4] = 255;
            mr_bytes[p4 + 1] = to_u8(rough_acc[i] * inv * 255.0);
            mr_bytes[p4 + 2] = to_u8(metal_acc[i] * inv * 255.0);
            mr_bytes[p4 + 3] = 255;
        }
    }

    let scale_ratio = (aux_w as f32 / w.max(1) as f32).clamp(0.25, 1.0);
    let normal_bytes = sobel_normal_map(&heights, aux_w, aux_h, normal_strength * scale_ratio);
    drop(heights);

    GeneratedTex::Pbr(
        create_rgba_image_with_usage(
            w,
            h,
            albedo,
            TextureFormat::Rgba8UnormSrgb,
            true,
            quality,
            RenderAssetUsages::RENDER_WORLD,
        ),
        create_rgba_image_with_usage(
            aux_w,
            aux_h,
            normal_bytes,
            TextureFormat::Rgba8Unorm,
            true,
            quality,
            RenderAssetUsages::RENDER_WORLD,
        ),
        create_rgba_image_with_usage(
            aux_w,
            aux_h,
            mr_bytes,
            TextureFormat::Rgba8Unorm,
            true,
            quality,
            RenderAssetUsages::RENDER_WORLD,
        ),
    )
}

fn build_plaster_pbr(wainscot_dark: bool, quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    generate_pbr_raw(w, h, 3.8, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let coarse = domain_warped_fbm(u * 7.5, v * 7.5, 4, 11, 1.35);
        let fine = fbm(u * 38.0, v * 38.0, 3, 29);
        let (_, crack) = worley_cellular(u * 10.0, v * 10.0, 41);
        let crack_line = (1.0 - (crack * 14.0).clamp(0.0, 1.0)).powf(2.4);

        // Damp stain gradient toward bottom of wall
        let damp_band = ((v - 0.62) / 0.38).clamp(0.0, 1.0);
        let damp_noise = fbm(u * 6.0, v * 4.5, 3, 53);
        let damp = (damp_band * (0.45 + damp_noise * 0.75)).clamp(0.0, 0.85);

        let base = if wainscot_dark {
            [72.0_f32, 82.0, 74.0]
        } else {
            [138.0_f32, 134.0, 122.0]
        };
        let tone = (0.76 + coarse * 0.28 + fine * 0.12 - crack_line * 0.16)
            * (1.0 - damp * 0.34);

        let r = to_u8(base[0] * tone - damp * 14.0);
        let g = to_u8(base[1] * tone - damp * 8.0);
        let b = to_u8(base[2] * tone - damp * 16.0);

        let height = 0.5 + (coarse - 0.5) * 0.45 + (fine - 0.5) * 0.28 - crack_line * 0.32;
        let rough = (0.86 + (1.0 - coarse) * 0.08 - damp * 0.16).clamp(0.64, 0.96);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

fn build_ceramic_tile_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    generate_pbr_raw(w, h, 3.2, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        // 4x4 ubin tegel/keramik posko klasik (dengan world-UV 1.4m -> ~35cm per ubin)
        let tx = (u * 4.0).fract();
        let ty = (v * 4.0).fract();
        let tile_id_x = (u * 4.0).floor() as i32;
        let tile_id_y = (v * 4.0).floor() as i32;

        let edge_d = tx.min(1.0 - tx).min(ty.min(1.0 - ty));
        let grout = edge_d < 0.022;
        let bevel = ((edge_d - 0.022) / 0.032).clamp(0.0, 1.0);

        let grime = domain_warped_fbm(u * 16.0, v * 16.0, 4, 83, 1.05);
        let speckle = fbm(u * 68.0, v * 68.0, 3, 97);
        let tile_var = hash2(tile_id_x, tile_id_y, 51) * 0.065 - 0.032;

        let rgba = if grout {
            let g = 52.0 + grime * 18.0;
            [to_u8(g), to_u8(g - 2.0), to_u8(g - 5.0), 255]
        } else {
            // Keramik krem-abu klasik posko kehutanan dengan bintik teraso halus
            let speck_mod = if speckle > 0.66 { -0.07 } else if speckle < 0.30 { 0.05 } else { 0.0 };
            let shade = (0.84 + grime * 0.16 + tile_var + speck_mod) * (0.90 + 0.10 * bevel);
            [
                to_u8(142.0 * shade),
                to_u8(136.0 * shade),
                to_u8(122.0 * shade),
                255,
            ]
        };
        let height = if grout { 0.16 } else { 0.66 + bevel * 0.18 + grime * 0.06 };
        let rough = if grout { 0.94 } else { (0.50 + grime * 0.24 - bevel * 0.05).clamp(0.42, 0.84) };
        (rgba, height, rough, 0.0)
    })
}

fn build_stone_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    generate_pbr_raw(w, h, 4.4, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let n = domain_warped_fbm(u * 11.0, v * 11.0, 4, 131, 1.2);
        let (_, edge) = worley_cellular(u * 7.5, v * 7.5, 149);
        let moss = fbm(u * 6.0, v * 6.0, 3, 163);
        let moss_mask = ((moss - 0.58) * 3.2).clamp(0.0, 0.55);

        let stone_v = 74.0 + n * 42.0 - (1.0 - (edge * 8.0).clamp(0.0, 1.0)) * 18.0;
        let r = to_u8(stone_v * (1.0 - moss_mask) + 46.0 * moss_mask);
        let g = to_u8((stone_v + 2.0) * (1.0 - moss_mask) + 64.0 * moss_mask);
        let b = to_u8((stone_v + 4.0) * (1.0 - moss_mask) + 38.0 * moss_mask);
        (
            [r, g, b, 255],
            n * 0.7 + edge * 0.25,
            0.80 + (1.0 - n) * 0.15,
            0.0,
        )
    })
}

fn build_wood_pbr(
    base_rgb: [u8; 3],
    dark_rgb: [u8; 3],
    base_roughness: f32,
    quality: GraphicsQuality,
) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    let seed_base = (base_rgb[0] as u32).wrapping_mul(31).wrapping_add(base_rgb[1] as u32);
    generate_pbr_raw(w, h, 4.2, quality, move |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        let plank_count = 6.0_f32;
        let plank_u = (u * plank_count).fract();
        let plank_id = (u * plank_count).floor() as i32;
        let plank_seam = plank_u < 0.022 || plank_u > 0.978;

        let plank_shift = hash2(plank_id, 7, seed_base) * 3.5;
        let grain_warp = domain_warped_fbm(u * 14.0, v * 3.5 + plank_shift, 4, seed_base + 19, 1.4);
        let ring = ((u * 26.0 + grain_warp * 5.2).sin() * 0.5 + 0.5).powf(1.3);
        let micro = fbm(u * 48.0, v * 12.0, 3, seed_base + 77);
        let plank_tone = 0.88 + hash2(plank_id, 13, seed_base) * 0.24;

        let damp_bottom = ((v - 0.70) / 0.30).clamp(0.0, 1.0) * 0.38;
        let blend = (ring * 0.72 + micro * 0.28).clamp(0.0, 1.0);

        let rgba = if plank_seam {
            [
                to_u8(dark_rgb[0] as f32 * 0.45),
                to_u8(dark_rgb[1] as f32 * 0.45),
                to_u8(dark_rgb[2] as f32 * 0.45),
                255,
            ]
        } else {
            let mix = |a: u8, b: u8| -> u8 {
                let c = (b as f32 + (a as f32 - b as f32) * blend) * plank_tone * (1.0 - damp_bottom);
                to_u8(c)
            };
            [
                mix(base_rgb[0], dark_rgb[0]),
                mix(base_rgb[1], dark_rgb[1]),
                mix(base_rgb[2], dark_rgb[2]),
                255,
            ]
        };

        let height = if plank_seam {
            0.12
        } else {
            0.45 + ring * 0.35 + micro * 0.20
        };
        let rough = if plank_seam {
            0.96
        } else {
            (base_roughness - ring * 0.10 - damp_bottom * 0.22).clamp(0.62, 0.97)
        };
        (rgba, height, rough, 0.0)
    })
}

fn build_metal_pbr(
    base_rgb: [u8; 3],
    base_roughness: f32,
    metallic_val: f32,
    quality: GraphicsQuality,
) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    let seed = (base_rgb[0] as u32).wrapping_mul(17);
    generate_pbr_raw(w, h, 2.2, quality, move |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let brush = fbm(u * 52.0, v * 6.0, 3, seed + 5);
        let rust = domain_warped_fbm(u * 9.0, v * 9.0, 4, seed + 41, 1.3);
        let rust_mask = ((rust - 0.62) * 3.0).clamp(0.0, 0.72);

        let shade = 0.82 + brush * 0.30;
        let r = to_u8(base_rgb[0] as f32 * shade * (1.0 - rust_mask) + 92.0 * rust_mask);
        let g = to_u8(base_rgb[1] as f32 * shade * (1.0 - rust_mask) + 46.0 * rust_mask);
        let b = to_u8(base_rgb[2] as f32 * shade * (1.0 - rust_mask) + 32.0 * rust_mask);

        let height = brush * 0.55 + rust * 0.45;
        let rough = (base_roughness + rust_mask * 0.48).clamp(0.18, 0.96);
        let metal = (metallic_val * (1.0 - rust_mask * 0.85)).clamp(0.0, 1.0);
        ([r, g, b, 255], height, rough, metal)
    })
}

fn build_forest_soil_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    generate_pbr_raw(w, h, 5.2, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let macro_n = domain_warped_fbm(u * 7.0, v * 7.0, 5, 401, 1.5);
        let micro_n = fbm(u * 42.0, v * 42.0, 3, 409);
        let (pebble_f1, pebble_edge) = worley_cellular(u * 22.0, v * 22.0, 419);
        let pebble = (1.0 - (pebble_f1 * 2.1).clamp(0.0, 1.0)).powf(2.0);
        let leaf_litter = ((fbm(u * 18.0, v * 18.0, 3, 431) - 0.60) * 3.5).clamp(0.0, 0.65);

        // Moisture map: low roughness (0.60) on damp mud patches, up to 0.95 on dry litter/soil
        let moisture_raw = domain_warped_fbm(u * 4.5, v * 4.5, 4, 443, 1.2);
        let moisture = ((moisture_raw - 0.42) * 2.4).clamp(0.0, 1.0);

        let base_r = 38.0 + macro_n * 28.0 + micro_n * 14.0 + pebble * 22.0;
        let base_g = 33.0 + macro_n * 24.0 + micro_n * 12.0 + pebble * 18.0;
        let base_b = 24.0 + macro_n * 16.0 + micro_n * 9.0 + pebble * 14.0;

        let wet_darken = 1.0 - moisture * 0.28;
        let r = to_u8((base_r * (1.0 - leaf_litter) + 64.0 * leaf_litter) * wet_darken);
        let g = to_u8((base_g * (1.0 - leaf_litter) + 52.0 * leaf_litter) * wet_darken);
        let b = to_u8((base_b * (1.0 - leaf_litter) + 28.0 * leaf_litter) * wet_darken);

        let height = macro_n * 0.48 + micro_n * 0.27 + pebble * 0.20 + pebble_edge * 0.05;
        let rough = (0.95 - moisture * 0.35 + leaf_litter * 0.05).clamp(0.60, 0.96);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

fn build_dirt_trail_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    generate_pbr_raw(w, h, 4.8, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // Subtle compacted wheel/foot ruts along U = 0.25 and 0.75
        let rut_l = (-((u - 0.28) * 9.0).powi(2)).exp();
        let rut_r = (-((u - 0.72) * 9.0).powi(2)).exp();
        let rut = (rut_l + rut_r).clamp(0.0, 1.0);

        let soil_n = domain_warped_fbm(u * 9.0, v * 9.0, 5, 503, 1.3);
        let grit = fbm(u * 48.0, v * 48.0, 3, 521);
        let (pebble_f1, _) = worley_cellular(u * 26.0, v * 26.0, 541);
        let pebble = (1.0 - (pebble_f1 * 2.2).clamp(0.0, 1.0)).powf(2.2);

        let puddle = (rut * 0.65 + (1.0 - soil_n) * 0.35).clamp(0.0, 1.0);
        let wet = ((puddle - 0.48) * 2.6).clamp(0.0, 1.0);
        let wet_darken = 1.0 - wet * 0.30;

        let r = to_u8((58.0 + soil_n * 32.0 + grit * 14.0 + pebble * 26.0) * wet_darken);
        let g = to_u8((46.0 + soil_n * 26.0 + grit * 12.0 + pebble * 22.0) * wet_darken);
        let b = to_u8((34.0 + soil_n * 18.0 + grit * 8.0 + pebble * 18.0) * wet_darken);

        let height = soil_n * 0.45 + grit * 0.25 + pebble * 0.22 - rut * 0.18;
        let rough = (0.93 - wet * 0.33).clamp(0.60, 0.95);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

fn build_bark_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    generate_pbr_raw(w, h, 6.5, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // Deep vertical bark furrows using domain-warped FBM + anisotropic Worley cells
        let warp = domain_warped_fbm(u * 12.0, v * 4.0, 4, 601, 1.45);
        let (_, ridge_edge) = worley_cellular(u * 16.0 + warp * 1.4, v * 3.8, 613);
        let furrow = (ridge_edge * 2.6).clamp(0.0, 1.0);
        let micro = fbm(u * 44.0, v * 18.0, 3, 631);

        let moss_noise = domain_warped_fbm(u * 6.5, v * 5.0, 4, 647, 1.1);
        let moss_mask = ((moss_noise - 0.56) * 2.8 * (0.45 + (1.0 - furrow) * 0.55)).clamp(0.0, 0.72);

        let bark_shade = 0.42 + furrow * 0.46 + micro * 0.16;
        let bark_r = 56.0 * bark_shade;
        let bark_g = 46.0 * bark_shade;
        let bark_b = 38.0 * bark_shade;

        let r = to_u8(bark_r * (1.0 - moss_mask) + 36.0 * moss_mask);
        let g = to_u8(bark_g * (1.0 - moss_mask) + 54.0 * moss_mask);
        let b = to_u8(bark_b * (1.0 - moss_mask) + 30.0 * moss_mask);

        let height = furrow * 0.72 + micro * 0.22 + warp * 0.06;
        let rough = (0.88 + (1.0 - furrow) * 0.08).clamp(0.88, 0.96);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

/// Natural multi-leaf / grass-clump alpha-masked texture for shrubs and grass cards.
fn build_grass_blade_rgba(quality: GraphicsQuality) -> Image {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    let mut data = vec![0u8; (w * h * 4) as usize];
    // 7 organic overlapping tapered blades / shrub leaves radiating upward
    const BLADES: [(f32, f32, f32, f32, f32); 7] = [
        (0.16, 0.78, 0.11, -0.22, 0.92),
        (0.28, 0.90, 0.12, -0.11, 1.00),
        (0.41, 0.95, 0.13, -0.04, 1.04),
        (0.52, 0.98, 0.13, 0.03, 1.06),
        (0.64, 0.92, 0.12, 0.10, 0.98),
        (0.76, 0.86, 0.11, 0.18, 0.95),
        (0.86, 0.74, 0.10, 0.25, 0.88),
    ];
    for y in 0..h {
        // v = 0 at base, v = 1 at tip
        let v = y as f32 / (h - 1).max(1) as f32;
        for x in 0..w {
            let u = x as f32 / (w - 1).max(1) as f32;
            let micro = fbm(u * 18.0, v * 12.0, 3, 809);
            let mottle = fbm(u * 7.0, v * 7.0, 2, 811);

            let mut best_alpha = 0.0_f32;
            let mut best_vein = 0.0_f32;
            let mut best_tone = 1.0_f32;
            for &(cx, height, half_w, lean, tone) in &BLADES {
                let h_t = v / height;
                if h_t > 1.02 {
                    continue;
                }
                let curve_x = cx + lean * h_t * h_t + (h_t * 3.14).sin() * 0.015;
                // Natural leaf/blade profile: slight swell at lower-mid, tapering smoothly to pointed tip
                let width_profile = (1.0 - h_t.clamp(0.0, 1.0).powf(1.35))
                    * (0.68 + 0.32 * (h_t.clamp(0.0, 1.0) * std::f32::consts::PI).sin());
                let cur_hw = (half_w * width_profile).max(0.004);
                let dist = (u - curve_x).abs() / cur_hw;
                let edge_noise = (micro - 0.5) * 0.16;
                let a = (1.0 - (dist + edge_noise - 0.78) * 5.2).clamp(0.0, 1.0);
                if a > best_alpha {
                    best_alpha = a;
                    let midrib = (1.0 - (dist * 4.5).clamp(0.0, 1.0)) * 0.16;
                    let lateral = (((h_t * 26.0 - dist * 5.0).sin() * 0.5 + 0.5) * 0.06)
                        * (1.0 - dist.clamp(0.0, 1.0));
                    best_vein = midrib + lateral;
                    best_tone = tone;
                }
            }

            let root_ao = 0.56 + 0.44 * v.powf(0.65);
            let sun_tip = 1.0 + v * v * 0.16;
            let shade = (root_ao * best_tone + best_vein + (mottle - 0.5) * 0.14) * sun_tip;
            let dry = ((v - 0.74) * 2.2 * mottle).clamp(0.0, 0.30);

            let r = to_u8((66.0 + dry * 54.0 + micro * 16.0) * shade);
            let g = to_u8((108.0 + dry * 20.0 + micro * 22.0) * shade);
            let b = to_u8((44.0 + dry * 8.0 + micro * 12.0) * shade);
            let idx = ((y * w + x) * 4) as usize;
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = to_u8(best_alpha * 255.0);
        }
    }
    create_rgba_image_with_usage(
        w,
        h,
        data,
        TextureFormat::Rgba8UnormSrgb,
        false,
        quality,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Longitudinal alpha-masked grass-blade fiber texture (central midrib, parallel veins, root AO & tip sheen)
/// for tapered 3D grass chunk meshes. Kept bright neutral-green so per-blade vertex colors tint cleanly.
fn build_grass_fiber_rgba(quality: GraphicsQuality) -> Image {
    let w = pbr_albedo_size(64, quality);
    let h = pbr_albedo_size(128, quality);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let v = y as f32 / (h - 1).max(1) as f32;
        for x in 0..w {
            let u = x as f32 / (w - 1).max(1) as f32;
            let center_dist = (u - 0.5).abs() * 2.0; // 0 at center, 1 at edge

            // Parallel monocot grass veins + crisp central midrib crease
            let fine_veins = ((u * TAU * 9.0).cos() * 0.5 + 0.5).powf(1.2) * 0.11;
            let midrib_ridge = (1.0 - (center_dist * 5.5).clamp(0.0, 1.0)).powf(1.6) * 0.16;
            let midrib_shadow =
                (1.0 - ((center_dist - 0.16).abs() * 9.0).clamp(0.0, 1.0)) * 0.08;
            let micro = fbm(u * 14.0, v * 7.0, 3, 823);

            // Subtle root-to-tip gradient so base blends into soil and tip catches sunlight
            let vertical_grad = 0.72 + 0.24 * v.powf(0.75) + 0.08 * v * v;
            let edge_darken = 1.0 - center_dist.powf(2.4) * 0.14;
            let shade = (0.86 + fine_veins + midrib_ridge - midrib_shadow + (micro - 0.5) * 0.10)
                * vertical_grad
                * edge_darken;

            // Smooth blade silhouette taper near left/right margins and tip
            let tip_taper = (1.0 - v * 0.18).max(0.15);
            let edge_dist = (1.0 - center_dist / tip_taper).clamp(0.0, 1.0);
            let alpha = (edge_dist * 9.5).clamp(0.0, 1.0);

            let warm_tip = (v * v * 0.14).clamp(0.0, 0.14);
            let idx = ((y * w + x) * 4) as usize;
            data[idx] = to_u8((216.0 + warm_tip * 28.0) * shade);
            data[idx + 1] = to_u8((242.0 + warm_tip * 8.0) * shade);
            data[idx + 2] = to_u8((196.0 - warm_tip * 18.0) * shade);
            data[idx + 3] = to_u8(alpha * 255.0);
        }
    }
    create_rgba_image_with_usage(
        w,
        h,
        data,
        TextureFormat::Rgba8UnormSrgb,
        false,
        quality,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Dedicated tropical pinnate fern frond texture (central rachis + symmetric tapered pinnae leaflets
/// with fine venation and serrated margins) for 3D arched fern meshes.
fn build_fern_frond_rgba(quality: GraphicsQuality) -> Image {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    let mut data = vec![0u8; (w * h * 4) as usize];
    const PINNA_PAIRS: usize = 13;

    for y in 0..h {
        // v = 0 at stem base, v = 1 at frond apex
        let v = y as f32 / (h - 1).max(1) as f32;
        for x in 0..w {
            let u = x as f32 / (w - 1).max(1) as f32;

            // Gentle organic S-curve along the central stem (rachis)
            let stem_x = 0.5 + (v * std::f32::consts::PI * 1.35).sin() * 0.018;
            let dx = u - stem_x;
            let adx = dx.abs();
            let side = if dx >= 0.0 { 1.0_f32 } else { -1.0_f32 };

            let micro = fbm(u * 24.0, v * 24.0, 3, 853);
            let mottle = fbm(u * 8.0, v * 8.0, 2, 863);

            // Central rachis (stem) running from v=0.0 to v=0.96
            let rachis_hw = (0.017 * (1.0 - v * 0.78)).max(0.003);
            let rachis_alpha = if v <= 0.97 {
                (1.0 - (adx / rachis_hw - 0.65) * 4.5).clamp(0.0, 1.0)
            } else {
                0.0
            };

            // Evaluate 13 pairs of angled, slightly alternating pinnae (leaflets)
            let mut pinna_alpha = 0.0_f32;
            let mut pinna_midrib = 0.0_f32;
            let mut pinna_s = 0.0_f32;
            for i in 0..PINNA_PAIRS {
                let frac = i as f32 / (PINNA_PAIRS - 1) as f32;
                // Slight natural alternation between left and right pinnae
                let stagger = if side > 0.0 { 0.0 } else { 0.014 };
                let base_v = 0.09 + frac * 0.82 + stagger * (1.0 - frac * 0.6);

                // Overall tropical fern silhouette: widest at lower-mid, tapering smoothly to apex
                let env = (frac * std::f32::consts::PI * 0.92 + 0.22).sin().max(0.0)
                    * (1.0 - frac * 0.62);
                let pinna_len = (0.45 * env + 0.045).clamp(0.05, 0.46);
                let pinna_angle = 0.34 + frac * 0.30; // sweeps forward toward tip

                // Project pixel into pinna local coords: s along leaflet [0..1], t across leaflet
                let s = adx / pinna_len;
                if s < -0.02 || s > 1.04 {
                    continue;
                }
                let s_clamped = s.clamp(0.0, 1.0);
                // Slight natural upward sweep along each leaflet
                let leaflet_v = base_v + adx * pinna_angle + s_clamped * s_clamped * 0.025;
                let dv = (v - leaflet_v).abs();

                // Leaflet half-width with subtle fern pinnule lobing/serration
                let serration = 1.0 + 0.14 * (s_clamped * TAU * 5.0).sin();
                let width_env = (1.0 - s_clamped.powf(1.45))
                    * (0.45 + 0.55 * (s_clamped * std::f32::consts::PI).sin().sqrt());
                let max_hw = (0.042 * (1.0 - frac * 0.45) * width_env * serration).max(0.003);

                let dist_across = dv / max_hw;
                let a = (1.0 - (dist_across + (micro - 0.5) * 0.14 - 0.78) * 5.5).clamp(0.0, 1.0);
                if a > pinna_alpha {
                    pinna_alpha = a;
                    pinna_midrib = (1.0 - (dist_across * 4.2).clamp(0.0, 1.0)) * 0.15;
                    pinna_s = s_clamped;
                }
            }

            // Small pointed terminal leaflet at apex (v in 0.88..0.99)
            let apex_t = ((v - 0.88) / 0.11).clamp(0.0, 1.0);
            let apex_alpha = if v >= 0.88 && v <= 0.995 {
                let apex_hw = 0.065 * (1.0 - apex_t.powf(1.2));
                (1.0 - (adx / apex_hw.max(0.002) - 0.72) * 5.0).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let alpha = rachis_alpha.max(pinna_alpha).max(apex_alpha);

            // Color: fibrous olive-brownish stem vs vibrant natural tropical fern green leaflets
            let is_stem = (rachis_alpha * (1.0 - pinna_alpha * 0.65)).clamp(0.0, 1.0);
            let vein_highlight = pinna_midrib + (micro - 0.5) * 0.10;
            let tip_freshness = (v * 0.24 + pinna_s * 0.16).clamp(0.0, 0.38);
            let leaf_shade = 0.74 + 0.26 * v.powf(0.6) + vein_highlight + (mottle - 0.5) * 0.14;

            let leaf_r = (58.0 + tip_freshness * 52.0) * leaf_shade;
            let leaf_g = (118.0 + tip_freshness * 58.0) * leaf_shade;
            let leaf_b = (42.0 + tip_freshness * 16.0) * leaf_shade;

            let stem_r = (76.0 + micro * 18.0) * (0.72 + 0.28 * v);
            let stem_g = (88.0 + micro * 18.0) * (0.72 + 0.28 * v);
            let stem_b = (44.0 + micro * 10.0) * (0.72 + 0.28 * v);

            let r = to_u8(leaf_r * (1.0 - is_stem) + stem_r * is_stem);
            let g = to_u8(leaf_g * (1.0 - is_stem) + stem_g * is_stem);
            let b = to_u8(leaf_b * (1.0 - is_stem) + stem_b * is_stem);

            let idx = ((y * w + x) * 4) as usize;
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = to_u8(alpha * 255.0);
        }
    }
    create_rgba_image_with_usage(
        w,
        h,
        data,
        TextureFormat::Rgba8UnormSrgb,
        false,
        quality,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn build_rock_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    generate_pbr_raw(w, h, 5.2, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let n = domain_warped_fbm(u * 11.0, v * 11.0, 4, 907, 1.35);
        let (_, crack) = worley_cellular(u * 9.0, v * 9.0, 919);
        let moss = fbm(u * 6.5, v * 6.5, 3, 937);
        let moss_mask = ((moss - 0.52) * 2.8).clamp(0.0, 0.72);

        let rock_v = 68.0 + n * 38.0 - (1.0 - (crack * 10.0).clamp(0.0, 1.0)) * 18.0;
        let r = to_u8(rock_v * (1.0 - moss_mask) + 42.0 * moss_mask);
        let g = to_u8((rock_v + 2.0) * (1.0 - moss_mask) + 60.0 * moss_mask);
        let b = to_u8((rock_v + 4.0) * (1.0 - moss_mask) + 34.0 * moss_mask);
        ([r, g, b, 255], n * 0.75 + crack * 0.25, 0.88 - moss_mask * 0.08, 0.0)
    })
}

fn build_fabric_or_skin_pbr(
    base_rgb: [u8; 3],
    base_roughness: f32,
    weave: bool,
    quality: GraphicsQuality,
) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    let seed = (base_rgb[0] as u32).wrapping_add(19);
    generate_pbr_raw(w, h, 2.0, quality, move |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let n = fbm(u * 14.0, v * 14.0, 4, seed);
        let wv = if weave {
            ((u * TAU * 32.0).sin() * (v * TAU * 32.0).cos()) * 0.06
        } else {
            0.0
        };
        let shade = 0.88 + n * 0.22 + wv;
        let r = to_u8(base_rgb[0] as f32 * shade);
        let g = to_u8(base_rgb[1] as f32 * shade);
        let b = to_u8(base_rgb[2] as f32 * shade);
        ([r, g, b, 255], 0.5 + n * 0.25 + wv, base_roughness, 0.0)
    })
}

/// Natural Indonesian sawo matang skin PBR (fine pores, knuckle/palm creases, warm crevice shading).
fn build_skin_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    generate_pbr_raw(w, h, 1.65, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // Multi-scale dermal pores & organic pigmentation variation
        let pore_fine = fbm(u * 58.0, v * 58.0, 3, 991);
        let dermis = domain_warped_fbm(u * 16.0, v * 16.0, 3, 997, 0.65);
        let tone_macro = fbm(u * 4.5, v * 4.5, 2, 1009);

        // Knuckle & palmar transverse fold creases (subtle recessed skin lines)
        let crease_warp = (dermis - 0.5) * 0.06;
        let knuckle_a = (-(((v + crease_warp - 0.32) * 28.0).powi(2))).exp();
        let knuckle_b = (-(((v + crease_warp - 0.64) * 26.0).powi(2))).exp();
        let fine_lines = (((v * TAU * 18.0 + dermis * 4.5).sin() * 0.5 + 0.5).powf(4.0)) * 0.22;
        let crease = ((knuckle_a + knuckle_b) * 0.55 + fine_lines * 0.45).clamp(0.0, 1.0);

        // Subtle warm inter-finger & dorsal-hand tonal shift
        let warmth = (0.35 + tone_macro * 0.45 + crease * 0.30).clamp(0.0, 1.0);
        let shade = 0.90 + tone_macro * 0.12 + (dermis - 0.5) * 0.07 + (pore_fine - 0.5) * 0.045
            - crease * 0.11;

        // Sawo matang palette: warm medium brown with healthy subsurface ochre/reddish crease warmth
        let r = to_u8((156.0 + warmth * 12.0) * shade);
        let g = to_u8((108.0 + warmth * 4.0 - crease * 6.0) * shade);
        let b = to_u8((75.0 - warmth * 4.0 - crease * 8.0) * shade);

        let height = 0.52 + (pore_fine - 0.5) * 0.16 + (dermis - 0.5) * 0.10 - crease * 0.28;
        // Natural matte-satin skin roughness (0.58-0.76) prevents plastic glare under flashlight/phone light
        let rough = (0.62 + (1.0 - tone_macro) * 0.06 + crease * 0.10 + (pore_fine - 0.5) * 0.06)
            .clamp(0.58, 0.78);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

/// Indonesian Polisi Hutan (Polhut) field uniform PBR: deep forest olive-drab ripstop/drill fabric,
/// stitched cuffs & pocket seams, subtle drape folds, and light lower-hem forest dust.
fn build_polhut_uniform_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    generate_pbr_raw(w, h, 2.8, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // Diagonal cotton-drill twill + crosshatched ripstop reinforcement threads
        let twill = (((u * 44.0 + v * 44.0) * TAU).sin() * 0.5 + 0.5) * 0.09;
        let rip_u = ((u * 20.0).fract() - 0.5).abs();
        let rip_v = ((v * 20.0).fract() - 0.5).abs();
        let ripstop = if rip_u < 0.055 || rip_v < 0.055 { 0.12 } else { 0.0 };

        let drape = domain_warped_fbm(u * 5.5, v * 5.5, 4, 1021, 0.85);
        let micro = fbm(u * 30.0, v * 30.0, 3, 1033);

        // Stitched cuff/hem borders near v edges + twin-needle vertical placket/seam
        let cuff_band = if v < 0.10 || v > 0.90 { 1.0_f32 } else { 0.0 };
        let cuff_seam = (-(((v - 0.10) * 95.0).powi(2))).exp()
            + (-(((v - 0.90) * 95.0).powi(2))).exp();
        let vertical_seam = (-(((u - 0.50) * 90.0).powi(2))).exp()
            + (-(((u - 0.475) * 140.0).powi(2))).exp() * 0.6;

        // Subtle chest/sleeve pocket flap outline
        let in_pocket_u = u > 0.16 && u < 0.36;
        let pocket_flap = if in_pocket_u {
            (-(((v - 0.42) * 80.0).powi(2))).exp()
                + (-(((v - 0.58) * 80.0).powi(2))).exp() * 0.7
        } else {
            0.0
        };
        let seam_groove = (cuff_seam + vertical_seam * 0.85 + pocket_flap).clamp(0.0, 1.0);

        // Light forest dust / dry soil weathering along the lower shirt hem
        let dust_noise = fbm(u * 10.0, v * 10.0, 3, 1049);
        let dust_mask = (((v - 0.72) * 3.4) * (0.45 + dust_noise * 0.85)).clamp(0.0, 0.38);

        let shade = (0.86 + drape * 0.20 + twill + ripstop * 0.45 + (micro - 0.5) * 0.08
            - cuff_band * 0.06
            - seam_groove * 0.16)
            .clamp(0.55, 1.18);

        // Deep Polhut forest olive-drab green blended gently with warm soil dust at bottom
        let base_r = 62.0 * shade;
        let base_g = 78.0 * shade;
        let base_b = 48.0 * shade;

        let r = to_u8(base_r * (1.0 - dust_mask) + (96.0 + dust_noise * 18.0) * dust_mask);
        let g = to_u8(base_g * (1.0 - dust_mask) + (84.0 + dust_noise * 14.0) * dust_mask);
        let b = to_u8(base_b * (1.0 - dust_mask) + (62.0 + dust_noise * 10.0) * dust_mask);

        let height = 0.50 + twill * 0.55 + ripstop * 0.45 + (drape - 0.5) * 0.24
            - seam_groove * 0.32
            + cuff_band * 0.08;
        let rough = (0.88 + ripstop * 0.04 + dust_mask * 0.08 + (micro - 0.5) * 0.04)
            .clamp(0.84, 0.97);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

/// Indonesian Polhut PDL field trousers PBR: heavy dark forest-green drill fabric, side seams,
/// thigh cargo pocket detailing, and light forest mud/soil weathering on the lower calf.
fn build_polhut_trousers_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    generate_pbr_raw(w, h, 3.0, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // Heavy twill drill weave + sturdy ripstop grid
        let twill = (((u * 40.0 - v * 40.0) * TAU).sin() * 0.5 + 0.5) * 0.10;
        let rip_u = ((u * 18.0).fract() - 0.5).abs();
        let rip_v = ((v * 18.0).fract() - 0.5).abs();
        let ripstop = if rip_u < 0.055 || rip_v < 0.055 { 0.13 } else { 0.0 };

        let folds = domain_warped_fbm(u * 5.0, v * 6.5, 4, 1061, 0.90);
        let micro = fbm(u * 28.0, v * 28.0, 3, 1069);

        // Outer side seam running vertically at u ~ 0.25 and u ~ 0.75
        let side_seam = (-(((u - 0.25) * 90.0).powi(2))).exp()
            + (-(((u - 0.75) * 90.0).powi(2))).exp();

        // Thigh cargo pocket border & top flap (v in 0.28..0.52)
        let in_cargo_v = v > 0.28 && v < 0.52;
        let in_cargo_u = (u > 0.16 && u < 0.34) || (u > 0.66 && u < 0.84);
        let cargo_flap = if in_cargo_u {
            (-(((v - 0.32) * 85.0).powi(2))).exp()
                + (-(((v - 0.52) * 85.0).powi(2))).exp() * 0.75
        } else {
            0.0
        };
        let cargo_side = if in_cargo_v {
            (-(((u - 0.16) * 95.0).powi(2))).exp()
                + (-(((u - 0.34) * 95.0).powi(2))).exp()
                + (-(((u - 0.66) * 95.0).powi(2))).exp()
                + (-(((u - 0.84) * 95.0).powi(2))).exp()
        } else {
            0.0
        };
        let seam = (side_seam * 0.85 + cargo_flap + cargo_side * 0.75).clamp(0.0, 1.0);

        // Thin damp forest mud/earth splatter along the lower calf (v > 0.72)
        let mud_n = domain_warped_fbm(u * 12.0, v * 12.0, 3, 1087, 1.1);
        let mud_mask = (((v - 0.70) * 3.6) * (mud_n - 0.22).max(0.0) * 1.45).clamp(0.0, 0.58);

        let shade = (0.85 + folds * 0.22 + twill + ripstop * 0.40 + (micro - 0.5) * 0.08
            - seam * 0.18)
            .clamp(0.52, 1.18);

        // Deep dark Polhut field trousers (dark forest olive-slate)
        let base_r = 38.0 * shade;
        let base_g = 48.0 * shade;
        let base_b = 34.0 * shade;

        let mud_r = 64.0 + mud_n * 22.0;
        let mud_g = 52.0 + mud_n * 16.0;
        let mud_b = 36.0 + mud_n * 10.0;

        let r = to_u8(base_r * (1.0 - mud_mask) + mud_r * mud_mask);
        let g = to_u8(base_g * (1.0 - mud_mask) + mud_g * mud_mask);
        let b = to_u8(base_b * (1.0 - mud_mask) + mud_b * mud_mask);

        let height = 0.50 + twill * 0.55 + ripstop * 0.45 + (folds - 0.5) * 0.24 - seam * 0.34
            + mud_mask * 0.10;
        let rough = (0.89 + ripstop * 0.04 - mud_mask * 0.10 + (micro - 0.5) * 0.04)
            .clamp(0.76, 0.97);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

/// Matte dark leather & rubber PDL tactical boots PBR (creased leather grain, stitched welt, muddy lug sole).
fn build_pdl_boots_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(256, quality);
    let h = w;
    generate_pbr_raw(w, h, 3.4, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // Pebble-grained full-grain leather + flex creases across vamp/ankle
        let (cell_f1, _) = worley_cellular(u * 38.0, v * 38.0, 1091);
        let grain = (1.0 - (cell_f1 * 2.1).clamp(0.0, 1.0)) * 0.16;
        let flex_crease = domain_warped_fbm(u * 7.0, v * 14.0, 3, 1097, 1.2);
        let micro = fbm(u * 32.0, v * 32.0, 3, 1103);

        // Stitched welt border separating leather upper (v < 0.72) from lugged rubber sole (v >= 0.72)
        let welt_seam = (-(((v - 0.72) * 85.0).powi(2))).exp();
        let is_sole = ((v - 0.72) * 35.0).clamp(0.0, 1.0);
        let tread = (((u * 26.0).sin() * 0.5 + 0.5).powf(2.0)) * is_sole;

        // Forest mud/soil encrusted along sole and lower leather edge
        let mud_n = domain_warped_fbm(u * 11.0, v * 11.0, 3, 1109, 1.0);
        let mud_height = ((v - 0.58) * 3.2).clamp(0.0, 1.0);
        let mud_mask = (mud_height * (mud_n - 0.18).max(0.0) * 1.45).clamp(0.0, 0.65);

        let leather_shade = 0.80 + flex_crease * 0.24 + grain * 0.50 + (micro - 0.5) * 0.08
            - welt_seam * 0.25;
        let sole_shade = 0.72 + tread * 0.22 + (micro - 0.5) * 0.10;

        let upper_r = 34.0 * leather_shade;
        let upper_g = 31.0 * leather_shade;
        let upper_b = 28.0 * leather_shade;

        let sole_r = 26.0 * sole_shade;
        let sole_g = 26.0 * sole_shade;
        let sole_b = 25.0 * sole_shade;

        let base_r = upper_r * (1.0 - is_sole) + sole_r * is_sole;
        let base_g = upper_g * (1.0 - is_sole) + sole_g * is_sole;
        let base_b = upper_b * (1.0 - is_sole) + sole_b * is_sole;

        let mud_r = 68.0 + mud_n * 24.0;
        let mud_g = 54.0 + mud_n * 18.0;
        let mud_b = 36.0 + mud_n * 12.0;

        let r = to_u8(base_r * (1.0 - mud_mask) + mud_r * mud_mask);
        let g = to_u8(base_g * (1.0 - mud_mask) + mud_g * mud_mask);
        let b = to_u8(base_b * (1.0 - mud_mask) + mud_b * mud_mask);

        let height = (0.48 + grain * 0.65 + (flex_crease - 0.5) * 0.28) * (1.0 - is_sole)
            + (0.36 + tread * 0.45) * is_sole
            - welt_seam * 0.35
            + mud_mask * 0.14;
        // High matte roughness: worn matte leather (~0.80) + matte rubber sole & dry mud (~0.93)
        let rough = (0.80 + is_sole * 0.12 + mud_mask * 0.08 + (1.0 - flex_crease) * 0.05)
            .clamp(0.76, 0.96);
        ([r, g, b, 255], height, rough, 0.0)
    })
}


/// Indonesian weathered terracotta clay roof tiles (genteng tanah liat) PBR:
/// overlapping corrugated courses, per-tile firing tint, soot streaks, and highland forest moss.
fn build_clay_roof_tiles_pbr(quality: GraphicsQuality) -> GeneratedTex {
    let w = pbr_albedo_size(512, quality);
    let h = w;
    generate_pbr_raw(w, h, 4.8, quality, |x, y, w, h| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;

        // 8 tile columns across U, 6 overlapping horizontal courses along V
        let cols = 8.0_f32;
        let rows = 6.0_f32;
        let row_f = v * rows;
        let row_idx = row_f.floor();
        let row_t = row_f.fract(); // 0 at bottom overlap lip -> 1 at upper tuck

        // Subtle half-tile stagger every alternate row like traditional genteng
        let col_f = u * cols + (row_idx as i32 % 2) as f32 * 0.5;
        let col_idx = col_f.floor();
        let col_t = col_f.fract();

        // Deterministic per-tile firing variation
        let tile_hash = hash2(col_idx as i32 + 17, row_idx as i32 + 31, 1217);
        let tile_tone = 0.86 + tile_hash * 0.28;

        // Curved terracotta S-wave / barrel flute profile + vertical interlock channel
        let flute = ((col_t * TAU).cos() * 0.5 + 0.5).powf(0.85);
        let interlock = (1.0 - (col_t * 14.0).clamp(0.0, 1.0))
            .max(1.0 - ((1.0 - col_t) * 14.0).clamp(0.0, 1.0));

        // Horizontal overlap shadow lip at bottom of each course (row_t near 0)
        let overlap_step = (row_t * 1.15).clamp(0.0, 1.0);
        let overlap_shadow = (1.0 - (row_t * 7.5).clamp(0.0, 1.0)) * 0.34;

        let clay_grain = fbm(u * 42.0, v * 42.0, 3, 1223);
        let weather = domain_warped_fbm(u * 6.0, v * 6.0, 4, 1231, 1.1);
        let moss_n = fbm(u * 14.0, v * 14.0, 3, 1249);
        // Forest moss gathers in tile interlock channels and overlap lips
        let moss_mask = ((moss_n - 0.52) * 2.6 * (0.35 + interlock * 0.55 + overlap_shadow * 1.4))
            .clamp(0.0, 0.58);
        let soot = ((weather - 0.52) * 1.8).clamp(0.0, 0.34);

        let shade = (0.76 + flute * 0.24 - interlock * 0.18 - overlap_shadow - soot * 0.28
            + (clay_grain - 0.5) * 0.10)
            * tile_tone;

        // Warm Indonesian terracotta clay palette
        let clay_r = (158.0 + (tile_hash - 0.5) * 26.0) * shade;
        let clay_g = (78.0 + (tile_hash - 0.5) * 16.0) * shade;
        let clay_b = (50.0 + (tile_hash - 0.5) * 10.0) * shade;

        let moss_r = 46.0 + moss_n * 18.0;
        let moss_g = 68.0 + moss_n * 24.0;
        let moss_b = 34.0 + moss_n * 12.0;

        let r = to_u8(clay_r * (1.0 - moss_mask) + moss_r * moss_mask);
        let g = to_u8(clay_g * (1.0 - moss_mask) + moss_g * moss_mask);
        let b = to_u8(clay_b * (1.0 - moss_mask) + moss_b * moss_mask);

        let height = 0.25 + flute * 0.42 + (1.0 - overlap_step) * 0.24 - interlock * 0.22
            + (clay_grain - 0.5) * 0.08;
        let rough = (0.82 + soot * 0.08 + moss_mask * 0.10 + (clay_grain - 0.5) * 0.06)
            .clamp(0.76, 0.96);
        ([r, g, b, 255], height, rough, 0.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbr_resolution_scales_with_graphics_quality() {
        assert_eq!(pbr_albedo_size(512, GraphicsQuality::Low), 256);
        assert_eq!(pbr_albedo_size(1024, GraphicsQuality::Low), 256);
        assert_eq!(pbr_aux_size(256, GraphicsQuality::Low), 128);
        assert_eq!(pbr_albedo_size(1024, GraphicsQuality::Medium), 512);
        assert_eq!(pbr_albedo_size(1024, GraphicsQuality::High), 512);
        assert_eq!(pbr_aux_size(512, GraphicsQuality::Medium), 256);
    }

    #[test]
    fn mip_chain_has_full_level_count_and_exact_byte_length() {
        let (square, levels) = build_rgba8_mip_chain(vec![128u8; 256 * 256 * 4], 256, 256);
        assert_eq!(levels, 9);
        let expected: usize = (0..9).map(|l| ((256usize >> l).max(1)).pow(2) * 4).sum();
        assert_eq!(square.len(), expected);

        let (wide, levels) = build_rgba8_mip_chain(vec![200u8; 2048 * 512 * 4], 2048, 512);
        assert_eq!(levels, 12);
        let expected: usize = (0..12)
            .map(|l| (2048usize >> l).max(1) * (512usize >> l).max(1) * 4)
            .sum();
        assert_eq!(wide.len(), expected);
        // Uniform input must stay uniform at the smallest mip.
        assert!(wide[wide.len() - 4..].iter().all(|&b| b == 200));
    }

    #[test]
    fn non_power_of_two_textures_keep_a_single_level() {
        let (data, levels) = build_rgba8_mip_chain(vec![0u8; 300 * 200 * 4], 300, 200);
        assert_eq!(levels, 1);
        assert_eq!(data.len(), 300 * 200 * 4);
    }
}
