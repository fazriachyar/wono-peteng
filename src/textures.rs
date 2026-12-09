use crate::assets::GameAssets;
use bevy::asset::{AssetServer, LoadState};
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub struct ProceduralTexturesPlugin;

impl Plugin for ProceduralTexturesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameAssets>()
            .init_resource::<GameMaterials>()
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
    pub brass_metal: Handle<StandardMaterial>,
    pub dark_iron: Handle<StandardMaterial>,
    pub genset_body: Handle<StandardMaterial>,
    pub glass_window: Handle<StandardMaterial>,
    pub forest_soil: Handle<StandardMaterial>,
    pub forest_leaf: Handle<StandardMaterial>,
    pub tree_bark: Handle<StandardMaterial>,
    pub pine_foliage: Handle<StandardMaterial>,
    pub grass_foliage: Handle<StandardMaterial>,
    pub rock_moss: Handle<StandardMaterial>,
    pub bima_skin: Handle<StandardMaterial>,
    pub bima_uniform: Handle<StandardMaterial>,
    pub bima_trousers: Handle<StandardMaterial>,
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
}

impl FromWorld for GameMaterials {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();

        let plaster = build_plaster_pbr(&mut images, false);
        let wainscot = build_plaster_pbr(&mut images, true);
        let ceramic = build_ceramic_tile_pbr(&mut images);
        let stone = build_stone_pbr(&mut images);
        let wood = build_wood_pbr(&mut images, [106, 70, 44], [68, 42, 24], 0.44);
        let dark_wood = build_wood_pbr(&mut images, [56, 38, 26], [34, 22, 15], 0.56);
        let brass = build_metal_pbr(&mut images, [192, 156, 84], 0.26, 0.90);
        let iron = build_metal_pbr(&mut images, [52, 56, 62], 0.52, 0.78);
        let genset = build_metal_pbr(&mut images, [144, 48, 38], 0.44, 0.56);
        let soil = build_forest_soil_pbr(&mut images);
        let bark = build_bark_pbr(&mut images);
        let canopy = build_foliage_cluster_pbr(&mut images);
        let grass_tex = build_grass_blade_rgba(&mut images);
        let rock = build_rock_pbr(&mut images);
        let skin = build_fabric_or_skin_pbr(&mut images, [176, 128, 98], 0.62, false);
        let uniform = build_fabric_or_skin_pbr(&mut images, [54, 68, 48], 0.86, true);
        let trousers = build_fabric_or_skin_pbr(&mut images, [36, 42, 34], 0.88, true);
        let flashlight = build_metal_pbr(&mut images, [28, 30, 34], 0.36, 0.86);
        let fabric = build_fabric_or_skin_pbr(&mut images, [118, 112, 102], 0.90, true);
        let paper = build_fabric_or_skin_pbr(&mut images, [196, 184, 154], 0.85, false);

        let initial_phone_img = create_rgba_image(
            256,
            448,
            vec![16; 256 * 448 * 4],
            TextureFormat::Rgba8UnormSrgb,
            false,
        );
        let phone_screen_image = images.add(initial_phone_img);

        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();

        Self {
            wall_plaster: materials.add(StandardMaterial {
                base_color_texture: Some(plaster.0),
                normal_map_texture: Some(plaster.1),
                metallic_roughness_texture: Some(plaster.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            wall_wainscot: materials.add(StandardMaterial {
                base_color_texture: Some(wainscot.0),
                normal_map_texture: Some(wainscot.1),
                metallic_roughness_texture: Some(wainscot.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            ceramic_floor: materials.add(StandardMaterial {
                base_color_texture: Some(ceramic.0),
                normal_map_texture: Some(ceramic.1),
                metallic_roughness_texture: Some(ceramic.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            porch_stone: materials.add(StandardMaterial {
                base_color_texture: Some(stone.0),
                normal_map_texture: Some(stone.1),
                metallic_roughness_texture: Some(stone.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            aged_wood: materials.add(StandardMaterial {
                base_color_texture: Some(wood.0),
                normal_map_texture: Some(wood.1),
                metallic_roughness_texture: Some(wood.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            dark_timber: materials.add(StandardMaterial {
                base_color_texture: Some(dark_wood.0),
                normal_map_texture: Some(dark_wood.1),
                metallic_roughness_texture: Some(dark_wood.2),
                perceptual_roughness: 1.0,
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
                base_color: Color::srgba(0.32, 0.42, 0.48, 0.28),
                perceptual_roughness: 0.12,
                metallic: 0.1,
                alpha_mode: AlphaMode::Blend,
                ..default()
            }),
            forest_soil: materials.add(StandardMaterial {
                base_color_texture: Some(soil.0),
                normal_map_texture: Some(soil.1),
                metallic_roughness_texture: Some(soil.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            forest_leaf: materials.add(StandardMaterial {
                base_color: Color::srgb(0.30, 0.17, 0.075),
                perceptual_roughness: 0.96,
                ..default()
            }),
            tree_bark: materials.add(StandardMaterial {
                base_color_texture: Some(bark.0),
                normal_map_texture: Some(bark.1),
                metallic_roughness_texture: Some(bark.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            pine_foliage: materials.add(StandardMaterial {
                base_color_texture: Some(canopy.0),
                normal_map_texture: Some(canopy.1),
                metallic_roughness_texture: Some(canopy.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            grass_foliage: materials.add(StandardMaterial {
                base_color_texture: Some(grass_tex),
                alpha_mode: AlphaMode::Mask(0.42),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.78,
                ..default()
            }),
            rock_moss: materials.add(StandardMaterial {
                base_color_texture: Some(rock.0),
                normal_map_texture: Some(rock.1),
                metallic_roughness_texture: Some(rock.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            bima_skin: materials.add(StandardMaterial {
                base_color_texture: Some(skin.0),
                normal_map_texture: Some(skin.1),
                metallic_roughness_texture: Some(skin.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            bima_uniform: materials.add(StandardMaterial {
                base_color_texture: Some(uniform.0),
                normal_map_texture: Some(uniform.1),
                metallic_roughness_texture: Some(uniform.2),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            bima_trousers: materials.add(StandardMaterial {
                base_color_texture: Some(trousers.0),
                normal_map_texture: Some(trousers.1),
                metallic_roughness_texture: Some(trousers.2),
                perceptual_roughness: 1.0,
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
                normal_map_texture: Some(fabric.1),
                metallic_roughness_texture: Some(fabric.2),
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
        }
    }
}

fn apply_external_textures(
    asset_server: Res<AssetServer>,
    assets: Res<GameAssets>,
    game_materials: Res<GameMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    apply_base_color_texture(
        &asset_server,
        assets.weathered_wall.as_ref(),
        &mut materials,
        &[&game_materials.wall_plaster, &game_materials.wall_wainscot],
    );
    apply_base_color_texture(
        &asset_server,
        assets.heritage_tile.as_ref(),
        &mut materials,
        &[&game_materials.ceramic_floor],
    );
    apply_base_color_texture(
        &asset_server,
        assets.wood_teak.as_ref(),
        &mut materials,
        &[&game_materials.aged_wood, &game_materials.dark_timber],
    );
    apply_base_color_texture(
        &asset_server,
        assets.rusted_metal.as_ref(),
        &mut materials,
        &[&game_materials.genset_body],
    );
    apply_base_color_texture(
        &asset_server,
        assets.forest_ground.as_ref(),
        &mut materials,
        &[&game_materials.forest_soil],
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
        &[&game_materials.pine_foliage],
    );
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
        if let Some(material) = materials.get_mut(*handle) {
            if material.base_color_texture.as_ref() != Some(texture) {
                material.base_color_texture = Some(texture.clone());
            }
        }
    }
}

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) as f32) / (u32::MAX as f32)
}

fn value_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - x.floor();
    let yf = y - y.floor();
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);

    let x0 = xi.rem_euclid(period);
    let x1 = (xi + 1).rem_euclid(period);
    let y0 = yi.rem_euclid(period);
    let y1 = (yi + 1).rem_euclid(period);

    let a = hash2(x0, y0, seed);
    let b = hash2(x1, y0, seed);
    let c = hash2(x0, y1, seed);
    let d = hash2(x1, y1, seed);

    let ab = a + (b - a) * u;
    let cd = c + (d - c) * u;
    ab + (cd - ab) * v
}

fn fbm_tileable(u: f32, v: f32, base_freq: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut freq = base_freq;
    for i in 0..octaves {
        sum += amp * value_noise(u * freq as f32, v * freq as f32, freq, seed + i * 31);
        norm += amp;
        amp *= 0.5;
        freq *= 2;
    }
    sum / norm
}

fn create_rgba_image(
    width: u32,
    height: u32,
    data: Vec<u8>,
    format: TextureFormat,
    repeat: bool,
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
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let mode = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

fn height_to_normal_map(heights: &[f32], w: u32, h: u32, strength: f32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let xm = (x + w - 1) % w;
            let xp = (x + 1) % w;
            let ym = (y + h - 1) % h;
            let yp = (y + 1) % h;

            let hl = heights[(y * w + xm) as usize];
            let hr = heights[(y * w + xp) as usize];
            let hu = heights[(ym * w + x) as usize];
            let hd = heights[(yp * w + x) as usize];

            let dx = (hl - hr) * strength;
            let dy = (hu - hd) * strength;
            let dz = 1.0f32;
            let len = (dx * dx + dy * dy + dz * dz).sqrt();

            let idx = ((y * w + x) * 4) as usize;
            out[idx] = (((dx / len) * 0.5 + 0.5) * 255.0) as u8;
            out[idx + 1] = (((dy / len) * 0.5 + 0.5) * 255.0) as u8;
            out[idx + 2] = (((dz / len) * 0.5 + 0.5) * 255.0) as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

fn pack_pbr_bundle(
    images: &mut Assets<Image>,
    w: u32,
    h: u32,
    albedo: Vec<u8>,
    heights: Vec<f32>,
    roughness: Vec<f32>,
    metallic: Vec<f32>,
    normal_strength: f32,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let normal_bytes = height_to_normal_map(&heights, w, h, normal_strength);
    let mut mr_bytes = vec![0u8; (w * h * 4) as usize];
    for i in 0..(w * h) as usize {
        mr_bytes[i * 4] = 255;
        mr_bytes[i * 4 + 1] = (roughness[i].clamp(0.04, 1.0) * 255.0) as u8;
        mr_bytes[i * 4 + 2] = (metallic[i].clamp(0.0, 1.0) * 255.0) as u8;
        mr_bytes[i * 4 + 3] = 255;
    }

    let a_h = images.add(create_rgba_image(
        w,
        h,
        albedo,
        TextureFormat::Rgba8UnormSrgb,
        true,
    ));
    let n_h = images.add(create_rgba_image(
        w,
        h,
        normal_bytes,
        TextureFormat::Rgba8Unorm,
        true,
    ));
    let mr_h = images.add(create_rgba_image(
        w,
        h,
        mr_bytes,
        TextureFormat::Rgba8Unorm,
        true,
    ));
    (a_h, n_h, mr_h)
}

fn build_plaster_pbr(
    images: &mut Assets<Image>,
    is_wainscot: bool,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 256u32;
    let h = 256u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;

            let coarse = fbm_tileable(u, v, 4, 4, 101);
            let fine = fbm_tileable(u, v, 24, 3, 202);
            let damp = fbm_tileable(u * 0.5, v * 0.5, 3, 3, 303);
            let crack_raw = (fbm_tileable(u, v, 8, 3, 404) - 0.5).abs();
            let crack = if crack_raw < 0.018 {
                1.0 - crack_raw / 0.018
            } else {
                0.0
            };

            let stain = (damp * 0.75 + (1.0 - v) * 0.25).clamp(0.0, 1.0);
            let h_val = coarse * 0.45 + fine * 0.55 - crack * 0.45;
            heights[idx] = h_val;

            let (base_r, base_g, base_b) = if is_wainscot {
                (56.0, 74.0, 62.0)
            } else {
                (178.0, 174.0, 162.0)
            };

            let grime = 1.0 - stain * 0.36 - crack * 0.32 + (fine - 0.5) * 0.14;
            albedo[idx * 4] = (base_r * grime).clamp(18.0, 235.0) as u8;
            albedo[idx * 4 + 1] = (base_g * grime).clamp(18.0, 235.0) as u8;
            albedo[idx * 4 + 2] = (base_b * (grime - stain * 0.05)).clamp(18.0, 235.0) as u8;
            albedo[idx * 4 + 3] = 255;

            rough[idx] = (0.76 + fine * 0.18 - stain * 0.12).clamp(0.45, 0.96);
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 2.4)
}

fn build_ceramic_tile_pbr(
    images: &mut Assets<Image>,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 256u32;
    let h = 256u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.02f32; n];

    let tiles = 2.0f32;
    for y in 0..h {
        let v = y as f32 / h as f32;
        let tv = (v * tiles).fract();
        let tile_y = (v * tiles).floor() as i32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let tu = (u * tiles).fract();
            let tile_x = (u * tiles).floor() as i32;
            let idx = (y * w + x) as usize;

            let edge_dist = tu.min(1.0 - tu).min(tv.min(1.0 - tv));
            let is_grout = edge_dist < 0.028;
            let bevel = ((edge_dist - 0.028) / 0.035).clamp(0.0, 1.0);

            let speckle = fbm_tileable(u, v, 32, 3, 505);
            let dirt = fbm_tileable(u, v, 4, 3, 606);
            let tile_var = hash2(tile_x, tile_y, 707) * 0.07;

            if is_grout {
                heights[idx] = 0.05 + speckle * 0.08;
                let g = (46.0 + speckle * 24.0) as u8;
                albedo[idx * 4] = g;
                albedo[idx * 4 + 1] = g.saturating_sub(2);
                albedo[idx * 4 + 2] = g.saturating_sub(5);
                albedo[idx * 4 + 3] = 255;
                rough[idx] = 0.94;
            } else {
                heights[idx] = 0.55 + bevel * 0.35 + (speckle - 0.5) * 0.08;
                let shade = 0.86 + tile_var - dirt * 0.16 + (speckle - 0.5) * 0.08;
                albedo[idx * 4] = (176.0 * shade).clamp(40.0, 225.0) as u8;
                albedo[idx * 4 + 1] = (172.0 * shade).clamp(40.0, 222.0) as u8;
                albedo[idx * 4 + 2] = (160.0 * shade).clamp(40.0, 212.0) as u8;
                albedo[idx * 4 + 3] = 255;
                rough[idx] = (0.22 + dirt * 0.24 + (1.0 - bevel) * 0.25).clamp(0.16, 0.68);
            }
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 3.6)
}

fn build_stone_pbr(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 256u32;
    let h = 256u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let n1 = fbm_tileable(u, v, 8, 4, 811);
            let n2 = fbm_tileable(u, v, 24, 2, 812);
            let moss = (fbm_tileable(u, v, 4, 3, 813) - 0.58).max(0.0) * 2.2;
            heights[idx] = n1 * 0.7 + n2 * 0.3;

            let base = 86.0 + n1 * 48.0 + (n2 - 0.5) * 20.0;
            albedo[idx * 4] = (base * (1.0 - moss * 0.35)).clamp(20.0, 190.0) as u8;
            albedo[idx * 4 + 1] = (base * (1.0 + moss * 0.15)).clamp(20.0, 195.0) as u8;
            albedo[idx * 4 + 2] = (base * 0.94 * (1.0 - moss * 0.4)).clamp(20.0, 180.0) as u8;
            albedo[idx * 4 + 3] = 255;
            rough[idx] = (0.78 + n2 * 0.16).clamp(0.55, 0.96);
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 3.2)
}

fn build_wood_pbr(
    images: &mut Assets<Image>,
    c_light: [u8; 3],
    c_dark: [u8; 3],
    base_rough: f32,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 256u32;
    let h = 256u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;

            let warp = fbm_tileable(u, v, 4, 3, 901) * 0.16;
            let rings = ((u + warp) * 18.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let micro = fbm_tileable(u * 4.0, v * 0.5, 16, 2, 902);
            let grain = rings * 0.72 + micro * 0.28;

            heights[idx] = grain;
            for ch in 0..3 {
                let l = c_light[ch] as f32;
                let d = c_dark[ch] as f32;
                albedo[idx * 4 + ch] = (d + (l - d) * grain).clamp(10.0, 240.0) as u8;
            }
            albedo[idx * 4 + 3] = 255;
            rough[idx] = (base_rough + (1.0 - grain) * 0.22).clamp(0.24, 0.88);
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 2.5)
}

fn build_metal_pbr(
    images: &mut Assets<Image>,
    tint: [u8; 3],
    base_rough: f32,
    metallic_val: f32,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 128u32;
    let h = 128u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![metallic_val; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let brush = fbm_tileable(u * 0.5, v * 4.0, 16, 2, 1001);
            let wear = fbm_tileable(u, v, 4, 3, 1002);
            heights[idx] = brush * 0.6 + wear * 0.4;
            let s = 0.78 + brush * 0.26 - wear * 0.14;
            for ch in 0..3 {
                albedo[idx * 4 + ch] = ((tint[ch] as f32) * s).clamp(10.0, 250.0) as u8;
            }
            albedo[idx * 4 + 3] = 255;
            rough[idx] = (base_rough + wear * 0.22).clamp(0.14, 0.85);
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 1.8)
}

fn build_forest_soil_pbr(
    images: &mut Assets<Image>,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 256u32;
    let h = 256u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let clods = fbm_tileable(u, v, 12, 4, 1101);
            let pebbles = fbm_tileable(u, v, 32, 2, 1102);
            let moss = (fbm_tileable(u, v, 4, 3, 1103) - 0.52).max(0.0) * 2.1;
            let wetness = (fbm_tileable(u * 1.8, v * 2.2, 6, 3, 1104) - 0.56).max(0.0) * 2.0;

            heights[idx] = clods * 0.65 + pebbles * 0.35;
            let damp = 1.0 - wetness * 0.20;
            let soil_r = (46.0 + clods * 34.0 + pebbles * 18.0) * damp;
            let soil_g = (36.0 + clods * 28.0 + moss * 34.0) * damp;
            let soil_b = (24.0 + clods * 18.0) * damp;

            albedo[idx * 4] = soil_r.clamp(12.0, 160.0) as u8;
            albedo[idx * 4 + 1] = soil_g.clamp(12.0, 165.0) as u8;
            albedo[idx * 4 + 2] = soil_b.clamp(10.0, 130.0) as u8;
            albedo[idx * 4 + 3] = 255;
            rough[idx] = (0.84 + pebbles * 0.12 - moss * 0.08 - wetness * 0.20).clamp(0.46, 0.98);
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 4.2)
}

fn build_bark_pbr(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 256u32;
    let h = 256u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let furrow = fbm_tileable(u * 2.5, v * 0.35, 12, 4, 1201);
            let moss = (fbm_tileable(u, v, 4, 3, 1202) - 0.60).max(0.0) * 2.4;
            heights[idx] = furrow;

            let b = 34.0 + furrow * 48.0;
            albedo[idx * 4] = (b * (1.0 - moss * 0.35)).clamp(14.0, 145.0) as u8;
            albedo[idx * 4 + 1] = (b * 0.86 + moss * 36.0).clamp(14.0, 150.0) as u8;
            albedo[idx * 4 + 2] = (b * 0.72 * (1.0 - moss * 0.4)).clamp(12.0, 125.0) as u8;
            albedo[idx * 4 + 3] = 255;
            rough[idx] = 0.90;
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 4.8)
}

fn build_foliage_cluster_pbr(
    images: &mut Assets<Image>,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 128u32;
    let h = 128u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let rough = vec![0.82f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let needles = fbm_tileable(u, v, 16, 3, 1301);
            heights[idx] = needles;
            albedo[idx * 4] = (22.0 + needles * 24.0) as u8;
            albedo[idx * 4 + 1] = (38.0 + needles * 44.0) as u8;
            albedo[idx * 4 + 2] = (24.0 + needles * 22.0) as u8;
            albedo[idx * 4 + 3] = 255;
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 3.0)
}

fn build_grass_blade_rgba(images: &mut Assets<Image>) -> Handle<Image> {
    let w = 128u32;
    let h = 128u32;
    let mut data = vec![0u8; (w * h * 4) as usize];

    for y in 0..h {
        let v = y as f32 / h as f32;
        let height_t = 1.0 - v;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = ((y * w + x) * 4) as usize;

            let mut alpha = 0u8;
            let blades = [0.18f32, 0.36, 0.52, 0.68, 0.84];
            for (bi, &bx) in blades.iter().enumerate() {
                let sway = (height_t * 2.2 + bi as f32).sin() * 0.04 * height_t;
                let max_h = 0.72 + (bi as f32 * 0.07) % 0.26;
                if height_t <= max_h {
                    let half_w = 0.042 * (1.0 - height_t / max_h).powf(0.65);
                    if (u - (bx + sway)).abs() <= half_w {
                        alpha = 255;
                    }
                }
            }

            let shade = 0.45 + height_t * 0.55;
            data[idx] = (34.0 * shade) as u8;
            data[idx + 1] = (68.0 * shade + height_t * 18.0) as u8;
            data[idx + 2] = (30.0 * shade) as u8;
            data[idx + 3] = alpha;
        }
    }
    images.add(create_rgba_image(
        w,
        h,
        data,
        TextureFormat::Rgba8UnormSrgb,
        false,
    ))
}

fn build_rock_pbr(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 128u32;
    let h = 128u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let rough = vec![0.88f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let crag = fbm_tileable(u, v, 8, 4, 1401);
            let moss = (fbm_tileable(u, v, 4, 2, 1402) - 0.5).max(0.0) * 1.8;
            heights[idx] = crag;
            let g = 58.0 + crag * 46.0;
            albedo[idx * 4] = (g * (1.0 - moss * 0.3)) as u8;
            albedo[idx * 4 + 1] = (g + moss * 34.0).min(170.0) as u8;
            albedo[idx * 4 + 2] = (g * 0.95 * (1.0 - moss * 0.35)) as u8;
            albedo[idx * 4 + 3] = 255;
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 3.8)
}

fn build_fabric_or_skin_pbr(
    images: &mut Assets<Image>,
    tint: [u8; 3],
    base_rough: f32,
    woven: bool,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let w = 128u32;
    let h = 128u32;
    let n = (w * h) as usize;
    let mut albedo = vec![0u8; n * 4];
    let mut heights = vec![0.0f32; n];
    let mut rough = vec![0.0f32; n];
    let metal = vec![0.0f32; n];

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let idx = (y * w + x) as usize;
            let micro = if woven {
                ((x % 2) ^ (y % 2)) as f32 * 0.35 + fbm_tileable(u, v, 16, 2, 1501) * 0.65
            } else {
                fbm_tileable(u, v, 24, 3, 1502)
            };
            heights[idx] = micro;
            let s = 0.88 + micro * 0.22;
            for ch in 0..3 {
                albedo[idx * 4 + ch] = ((tint[ch] as f32) * s).clamp(10.0, 245.0) as u8;
            }
            albedo[idx * 4 + 3] = 255;
            rough[idx] = base_rough;
        }
    }
    pack_pbr_bundle(images, w, h, albedo, heights, rough, metal, 1.4)
}
