use crate::assets::GameAssets;
use bevy::asset::{AssetServer, LoadState};
use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings};
use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct WavAudioFallback {
    source: Handle<AudioSource>,
    attempted: bool,
}

pub fn spawn_audio(
    commands: &mut Commands,
    assets: &GameAssets,
    cue: &'static str,
    settings: PlaybackSettings,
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

    let mut entity = commands.spawn((AudioPlayer::new(handle), settings));
    if let Some(fallback) = fallback {
        entity.insert(WavAudioFallback {
            source: fallback,
            attempted: false,
        });
    }
    if let Some(transform) = transform {
        entity.insert(transform);
    }
    Some(entity.id())
}

pub fn resolve_failed_audio_players(
    asset_server: Res<AssetServer>,
    mut players: Query<(
        Entity,
        &mut AudioPlayer<AudioSource>,
        Option<&mut WavAudioFallback>,
    )>,
    mut commands: Commands,
) {
    for (entity, mut player, fallback) in &mut players {
        if !matches!(
            asset_server.get_load_state(player.0.id()),
            Some(LoadState::Failed(_))
        ) {
            continue;
        }

        if let Some(mut fallback) = fallback {
            if !fallback.attempted {
                warn!("OGG audio failed to load; using WAV fallback.");
                player.0 = fallback.source.clone();
                fallback.attempted = true;
            } else {
                warn!("WAV fallback failed to load; skipping playback.");
                commands.entity(entity).despawn();
            }
        } else {
            warn!("Audio source failed to load; skipping playback.");
            commands.entity(entity).despawn();
        }
    }
}
