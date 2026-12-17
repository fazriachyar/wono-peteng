use bevy::math::Vec2;
use noiz::prelude::{DynamicSampleable, Noise, common_noise};

/// Multi-octave 2D Perlin FBM powered by `noiz` 0.6.0 (range approx [-1.0, 1.0]).
#[inline]
pub fn fbm_2d(p: Vec2, seed_offset: Vec2, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
    let noise = Noise::<common_noise::Perlin>::default();
    let mut sum = 0.0_f32;
    let mut amp = 1.0_f32;
    let mut freq = 1.0_f32;
    let mut norm = 0.0_f32;
    for i in 0..octaves {
        let shift = seed_offset + Vec2::new(i as f32 * 37.13, i as f32 * 19.71);
        let v: f32 = noise.sample_dyn(p * freq + shift);
        sum += v * amp;
        norm += amp;
        amp *= gain;
        freq *= lacunarity;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// Ridged 2D Perlin noise in [0.0, 1.0] for karst limestone crevices and organic rock cliffs.
#[inline]
pub fn ridge_2d(p: Vec2, seed_offset: Vec2) -> f32 {
    let n = fbm_2d(p, seed_offset, 3, 2.05, 0.5);
    (1.0 - n.abs()).clamp(0.0, 1.0)
}

/// Smooth 1D organic camera noise in [-1.0, 1.0] powered by `noiz` 0.6.0.
/// Used for natural handheld sprint sway, stamina fatigue drift, and horror trauma shake.
#[inline]
pub fn camera_noise_1d(t: f32, channel: f32) -> f32 {
    let noise = Noise::<common_noise::Perlin>::default();
    noise.sample_dyn(Vec2::new(t, channel * 13.37 + 4.19))
}
