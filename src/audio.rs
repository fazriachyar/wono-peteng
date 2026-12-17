use crate::assets::GameAssets;
use crate::player::PlayerRoot;
use crate::{ActiveWorld, GamePhase};
use bevy::asset::{AssetServer, LoadState};
use bevy::prelude::*;
use bevy_seedling::prelude::{
    AudioSample, EffectsQuery, FastLowpassNode, HrtfNode, SampleEffects, SamplePlayer,
    SpatialBasicNode, Volume, VolumeNode, sample_effects,
};

/// Convert linear amplitude `[0.0..=4.0]` to `bevy_seedling::prelude::Volume::Decibels`.
#[inline]
pub fn linear_to_volume(linear: f32) -> Volume {
    if linear <= 0.0001 {
        Volume::Decibels(-96.0)
    } else {
        Volume::Decibels(20.0 * linear.clamp(0.0001, 4.0).log10())
    }
}

/// Unified playback options for `bevy_seedling` 0.9.0.
#[derive(Clone, Copy, Debug)]
pub struct AudioPlaybackOptions {
    pub looping: bool,
    pub volume: f32,
    pub spatial: bool,
    pub hrtf: bool,
    pub muffled_indoors: bool,
}

impl AudioPlaybackOptions {
    pub const fn once() -> Self {
        Self {
            looping: false,
            volume: 1.0,
            spatial: false,
            hrtf: false,
            muffled_indoors: false,
        }
    }

    pub const fn looping() -> Self {
        Self {
            looping: true,
            volume: 1.0,
            spatial: false,
            hrtf: false,
            muffled_indoors: false,
        }
    }

    pub const fn with_volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    pub const fn with_spatial(mut self, spatial: bool) -> Self {
        self.spatial = spatial;
        self
    }

    pub const fn with_hrtf(mut self, hrtf: bool) -> Self {
        self.hrtf = hrtf;
        if hrtf {
            self.spatial = true;
        }
        self
    }

    pub const fn with_indoor_muffle(mut self, muffled: bool) -> Self {
        self.muffled_indoors = muffled;
        self
    }
}

/// Marker for outdoor ambient audio entities routed through a dynamic `FastLowpassNode<2>`
/// so they sound realistically muffled when Bima enters the ranger house or a cave.
#[derive(Component)]
pub struct IndoorMuffledAudio {
    pub current_cutoff_hz: f32,
}

#[derive(Component)]
pub(crate) struct WavAudioFallback {
    primary: Handle<AudioSample>,
    source: Handle<AudioSample>,
    looping: bool,
    attempted: bool,
}

pub fn spawn_audio(
    commands: &mut Commands,
    assets: &GameAssets,
    cue: &'static str,
    options: AudioPlaybackOptions,
    transform: Option<Transform>,
) -> Option<Entity> {
    let Some(source) = assets.audio.get(cue) else {
        warn!("No audio asset is registered for cue: {cue}");
        return None;
    };

    let (handle, fallback) = match (&source.ogg, &source.wav_fallback) {
        (Some(ogg), fallback) => (ogg.clone(), fallback.clone()),
        (None, Some(wav)) => (wav.clone(), None),
        (None, None) => {
            warn!("No OGG or WAV file is available for audio cue: {cue}");
            return None;
        }
    };

    let player = if options.looping {
        SamplePlayer::new(handle.clone()).looping()
    } else {
        SamplePlayer::new(handle.clone())
    };
    let vol_node = VolumeNode {
        volume: linear_to_volume(options.volume),
        ..Default::default()
    };

    let entity_id = if options.spatial && options.hrtf {
        let tf = transform.unwrap_or_default();
        commands
            .spawn((
                player,
                tf,
                sample_effects![vol_node, HrtfNode::default()],
            ))
            .id()
    } else if options.spatial {
        let tf = transform.unwrap_or_default();
        commands
            .spawn((
                player,
                tf,
                sample_effects![vol_node, SpatialBasicNode::default()],
            ))
            .id()
    } else if options.muffled_indoors {
        commands
            .spawn((
                player,
                IndoorMuffledAudio {
                    current_cutoff_hz: 18_000.0,
                },
                sample_effects![vol_node, FastLowpassNode::<2>::from_cutoff_hz(18_000.0)],
            ))
            .id()
    } else {
        let mut ec = commands.spawn((player, sample_effects![vol_node]));
        if let Some(tf) = transform {
            ec.insert(tf);
        }
        ec.id()
    };

    if let Some(fallback_handle) = fallback {
        commands.entity(entity_id).insert(WavAudioFallback {
            primary: handle,
            source: fallback_handle,
            looping: options.looping,
            attempted: false,
        });
    }

    Some(entity_id)
}

pub fn resolve_failed_audio_players(
    asset_server: Res<AssetServer>,
    mut players: Query<(Entity, &mut WavAudioFallback)>,
    mut commands: Commands,
) {
    for (entity, mut fallback) in &mut players {
        if !matches!(
            asset_server.get_load_state(fallback.primary.id()),
            Some(LoadState::Failed(_))
        ) {
            continue;
        }

        if !fallback.attempted {
            warn!("OGG audio failed to load; using WAV fallback.");
            fallback.attempted = true;
            fallback.primary = fallback.source.clone();
            let replacement = if fallback.looping {
                SamplePlayer::new(fallback.source.clone()).looping()
            } else {
                SamplePlayer::new(fallback.source.clone())
            };
            commands.entity(entity).insert(replacement);
        } else {
            warn!("WAV fallback failed to load; skipping playback.");
            commands.entity(entity).despawn();
        }
    }
}

/// Smoothly muffles outdoor ambient audio via `FastLowpassNode<2>` when Bima steps inside
/// the World 1 ranger post or enters the World 2 / World 5 cave systems.
pub fn update_indoor_audio_muffling(
    time: Res<Time>,
    phase: Res<GamePhase>,
    active_world: Res<ActiveWorld>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut muffled_q: Query<(&mut IndoorMuffledAudio, &SampleEffects)>,
    mut lowpass_q: Query<&mut FastLowpassNode<2>>,
) {
    let target_cutoff = if *phase != GamePhase::Playing {
        18_000.0_f32
    } else if *active_world == ActiveWorld::World5PetilasanGua {
        980.0_f32
    } else if let Ok(p_tf) = player_q.single() {
        let pos = p_tf.translation;
        let inside_ch1_house = *active_world == ActiveWorld::Chapter1
            && pos.x.abs() < 5.35
            && pos.z.abs() < 5.35;
        let inside_ch2_cave = *active_world == ActiveWorld::Chapter2
            && pos.z > 40.5
            && pos.x.abs() < 6.2;
        if inside_ch1_house {
            640.0_f32
        } else if inside_ch2_cave {
            1_150.0_f32
        } else {
            18_000.0_f32
        }
    } else {
        18_000.0_f32
    };

    let blend = (1.0 - (-5.0 * time.delta_secs()).exp()).clamp(0.0, 1.0);
    for (mut muffled, effects) in &mut muffled_q {
        let next_cutoff = muffled.current_cutoff_hz
            + (target_cutoff - muffled.current_cutoff_hz) * blend;
        if (next_cutoff - muffled.current_cutoff_hz).abs() > 8.0 {
            muffled.current_cutoff_hz = next_cutoff;
            if let Ok(mut lp) = lowpass_q.get_effect_mut(effects) {
                *lp = FastLowpassNode::<2>::from_cutoff_hz(next_cutoff);
            }
        }
    }
}
