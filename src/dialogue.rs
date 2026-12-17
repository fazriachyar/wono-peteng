use crate::assets::GameAssets;
use crate::audio::{AudioPlaybackOptions, spawn_audio};
use crate::player::PlayerRoot;
use crate::{ActiveWorld, DayNightCycle, GamePhase, MissionState, TransientGameplayAudio};
use bevy::prelude::*;
use std::f32::consts::TAU;

pub struct DialogueVoicePlugin;

impl Plugin for DialogueVoicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DialogueDirectorState>()
            .add_systems(
                Update,
                (
                    tick_voice_ttl_cleanup,
                    drive_monologues_and_ghost_voices,
                )
                    .chain(),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceChannel {
    Bima,
    RadioNpc,
    Ghost,
}

/// Active spoken voice entity with a strict TTL watchdog so entities never leak
/// even if the platform audio device is muted, paused, or switches worlds.
#[derive(Component)]
pub struct ActiveVoiceLine {
    pub channel: VoiceChannel,
    pub remaining_secs: f32,
}

#[derive(Resource)]
pub struct DialogueDirectorState {
    pub played_intro: bool,
    pub played_logbook: bool,
    pub played_radio: bool,
    pub played_darma_tape: bool,
    pub played_genset: bool,
    pub played_world2: bool,
    pub played_world3: bool,
    pub played_world4: bool,
    pub played_world5: bool,
    pub played_world6: bool,
    pub prev_night_call_active: bool,
    pub pending_fear_reaction_timer: f32,
    pub pending_radio_distress_timer: f32,
    pub self_talk_cooldown: f32,
    pub self_talk_index: u8,
    pub ghost_ambient_cooldown: f32,
    pub ghost_call_index: u8,
    pub last_world: ActiveWorld,
}

impl Default for DialogueDirectorState {
    fn default() -> Self {
        Self {
            played_intro: false,
            played_logbook: false,
            played_radio: false,
            played_darma_tape: false,
            played_genset: false,
            played_world2: false,
            played_world3: false,
            played_world4: false,
            played_world5: false,
            played_world6: false,
            prev_night_call_active: false,
            pending_fear_reaction_timer: 0.0,
            pending_radio_distress_timer: 0.0,
            self_talk_cooldown: 42.0,
            self_talk_index: 0,
            ghost_ambient_cooldown: 65.0,
            ghost_call_index: 0,
            last_world: ActiveWorld::Chapter1,
        }
    }
}

fn play_voice_on_channel(
    commands: &mut Commands,
    assets: &GameAssets,
    active_voices: &Query<(Entity, &ActiveVoiceLine)>,
    channel: VoiceChannel,
    cue: &'static str,
    volume: f32,
    ttl_secs: f32,
    spatial_pos: Option<Vec3>,
) {
    // Despawn any previous voice on the same channel to avoid overlap & memory leaks.
    for (ent, active) in active_voices {
        if active.channel == channel {
            commands.entity(ent).despawn();
        }
    }

    let mut options = AudioPlaybackOptions::once().with_volume(volume);
    let tf = if let Some(pos) = spatial_pos {
        options = options.with_hrtf(true);
        Some(Transform::from_translation(pos))
    } else {
        None
    };

    if let Some(ent) = spawn_audio(commands, assets, cue, options, tf) {
        commands.entity(ent).insert((
            ActiveVoiceLine {
                channel,
                remaining_secs: ttl_secs,
            },
            TransientGameplayAudio,
        ));
    }
}

fn tick_voice_ttl_cleanup(
    mut commands: Commands,
    time: Res<Time>,
    phase: Res<GamePhase>,
    mut voices: Query<(Entity, &mut ActiveVoiceLine)>,
    mut state: ResMut<DialogueDirectorState>,
) {
    if phase.is_pregame() {
        for (ent, _) in &voices {
            commands.entity(ent).despawn();
        }
        if *phase == GamePhase::MainMenu {
            *state = DialogueDirectorState::default();
        }
        return;
    }

    let dt = time.delta_secs();
    for (ent, mut voice) in &mut voices {
        voice.remaining_secs -= dt;
        if voice.remaining_secs <= 0.0 {
            commands.entity(ent).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_monologues_and_ghost_voices(
    mut commands: Commands,
    time: Res<Time>,
    phase: Res<GamePhase>,
    active_world: Res<ActiveWorld>,
    assets: Res<GameAssets>,
    cycle: Option<Res<DayNightCycle>>,
    mut mission: ResMut<MissionState>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    active_voices: Query<(Entity, &ActiveVoiceLine)>,
    mut state: ResMut<DialogueDirectorState>,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    let dt = time.delta_secs();
    let player_pos = player_q.single().map_or(Vec3::ZERO, |t| t.translation);
    let player_forward = player_q
        .single()
        .map_or(-Vec3::Z, |t| (t.rotation * -Vec3::Z).normalize_or_zero());

    // 1. Intro arrival monologue (World 1)
    if !state.played_intro && *active_world == ActiveWorld::Chapter1 {
        state.played_intro = true;
        play_voice_on_channel(
            &mut commands,
            &assets,
            &active_voices,
            VoiceChannel::Bima,
            "voice_bima_intro",
            0.88,
            13.5,
            None,
        );
        mission.status_hint =
            "Bima: \"Hujan makin deras... Itu Pos Sektor IV di depan. Kenapa suasananya sepi sekali ya?\""
                .to_string();
    }

    // 2. Per-world arrival monologues (Worlds 2..6)
    if state.last_world != *active_world {
        state.last_world = *active_world;
        match *active_world {
            ActiveWorld::Chapter2 if !state.played_world2 => {
                state.played_world2 = true;
                play_voice_on_channel(
                    &mut commands,
                    &assets,
                    &active_voices,
                    VoiceChannel::Bima,
                    "voice_bima_world2_forest",
                    0.88,
                    13.0,
                    None,
                );
                mission.status_hint =
                    "Bima: \"Ini batas Hutan Larangan... Kabutnya tebal sekali, di ujung lembah ada mulut gua batu.\""
                        .to_string();
            }
            ActiveWorld::World3DukuhSela if !state.played_world3 => {
                state.played_world3 = true;
                play_voice_on_channel(
                    &mut commands,
                    &assets,
                    &active_voices,
                    VoiceChannel::Bima,
                    "voice_bima_world3_village",
                    0.88,
                    11.0,
                    None,
                );
                mission.status_hint =
                    "Bima: \"Dukuh Sela... rumah-rumah kayu ini kosong, tapi beberapa pintunya seperti baru dibuka orang.\""
                        .to_string();
            }
            ActiveWorld::World4MenaraApi if !state.played_world4 => {
                state.played_world4 = true;
                play_voice_on_channel(
                    &mut commands,
                    &assets,
                    &active_voices,
                    VoiceChannel::Bima,
                    "voice_bima_world4_tower",
                    0.88,
                    11.5,
                    None,
                );
                mission.status_hint =
                    "Bima: \"Itu Menara Pantau Api. Kalau jembatan dan antenanya diperbaiki, sinyal darurat bisa tembus.\""
                        .to_string();
            }
            ActiveWorld::World5PetilasanGua if !state.played_world5 => {
                state.played_world5 = true;
                play_voice_on_channel(
                    &mut commands,
                    &assets,
                    &active_voices,
                    VoiceChannel::Bima,
                    "voice_bima_world5_cave",
                    0.88,
                    12.5,
                    None,
                );
                mission.status_hint =
                    "Bima: \"Suara air di bawah tanah... Patok batas tua pasti tersembunyi di dekat petilasan batu.\""
                        .to_string();
            }
            ActiveWorld::World6PuncakSura if !state.played_world6 => {
                state.played_world6 = true;
                play_voice_on_channel(
                    &mut commands,
                    &assets,
                    &active_voices,
                    VoiceChannel::Bima,
                    "voice_bima_world6_peak",
                    0.90,
                    12.0,
                    None,
                );
                mission.status_hint =
                    "Bima: \"Puncak Wono Peteng... Semua misteri dan peringatan Pak Darma mengarah ke punden ini.\""
                        .to_string();
            }
            _ => {}
        }
    }

    // 3. Discovery & Clue monologues + Pak Darma radio/tape dialogues
    if !state.played_logbook && (mission.inspected_logbook || mission.warning_note_read) {
        state.played_logbook = true;
        play_voice_on_channel(
            &mut commands,
            &assets,
            &active_voices,
            VoiceChannel::Bima,
            "voice_bima_clue_logbook",
            0.88,
            14.0,
            None,
        );
        mission.status_hint =
            "Bima: \"Buku catatan Pak Darma... Kenapa tulisannya makin gemetar? 'Jangan sahuti panggilan malam'...\""
                .to_string();
    }

    if !state.played_radio && mission.radio_instructions_received {
        state.played_radio = true;
        state.pending_radio_distress_timer = 8.8;
        play_voice_on_channel(
            &mut commands,
            &assets,
            &active_voices,
            VoiceChannel::Bima,
            "voice_bima_clue_radio",
            0.88,
            10.0,
            None,
        );
    }

    if state.pending_radio_distress_timer > 0.0 {
        state.pending_radio_distress_timer -= dt;
        if state.pending_radio_distress_timer <= 0.0 {
            play_voice_on_channel(
                &mut commands,
                &assets,
                &active_voices,
                VoiceChannel::RadioNpc,
                "voice_darma_radio_distress",
                0.86,
                14.5,
                None,
            );
            mission.status_hint =
                "Radio HT (Pak Darma): \"Bima... kabut Hutan Larangan turun ke pos! Pulihkan segel patok di gua sebelum fajar!\""
                    .to_string();
        }
    }

    if !state.played_darma_tape && mission.archive_tape_played {
        state.played_darma_tape = true;
        play_voice_on_channel(
            &mut commands,
            &assets,
            &active_voices,
            VoiceChannel::RadioNpc,
            "voice_darma_tape",
            0.90,
            25.0,
            None,
        );
        mission.status_hint =
            "Kaset Arsip (Pak Darma): \"Kunci pintu belakang sebelum tengah malam, jaga patok, dan JANGAN sahuti panggilan namamu.\""
                .to_string();
    }

    if !state.played_genset && (mission.generator_fuel_checked || mission.generator_running) {
        state.played_genset = true;
        play_voice_on_channel(
            &mut commands,
            &assets,
            &active_voices,
            VoiceChannel::Bima,
            "voice_bima_power_genset",
            0.88,
            11.0,
            None,
        );
    }

    // 4. 3D HRTF Ghost calling Bima's name on night_call_active + Bima's fear reaction
    if mission.night_call_active && !state.prev_night_call_active {
        let ghost_cue = match state.ghost_call_index % 3 {
            0 => "voice_ghost_call_1",
            1 => "voice_ghost_call_2",
            _ => "voice_ghost_call_3",
        };
        state.ghost_call_index = state.ghost_call_index.wrapping_add(1);

        // Place ghost voice 9.5m behind-left/right of Bima for chilling 3D HRTF localization
        let side = if state.ghost_call_index % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let right = Vec3::new(-player_forward.z, 0.0, player_forward.x).normalize_or_zero();
        let ghost_pos = player_pos - player_forward * 8.5 + right * (side * 5.2) + Vec3::Y * 1.9;

        play_voice_on_channel(
            &mut commands,
            &assets,
            &active_voices,
            VoiceChannel::Ghost,
            ghost_cue,
            0.92,
            12.0,
            Some(ghost_pos),
        );
        state.pending_fear_reaction_timer = 4.2;
    }
    state.prev_night_call_active = mission.night_call_active;

    if state.pending_fear_reaction_timer > 0.0 {
        state.pending_fear_reaction_timer -= dt;
        if state.pending_fear_reaction_timer <= 0.0 {
            play_voice_on_channel(
                &mut commands,
                &assets,
                &active_voices,
                VoiceChannel::Bima,
                "voice_bima_fear_reaction",
                0.90,
                11.0,
                None,
            );
        }
    }

    // 5. Ambient 3D HRTF Ghost whispers in dark worlds / night forest
    let is_night = cycle.as_ref().map_or(!mission.is_daytime, |c| !c.is_daytime());
    let haunted_zone = is_night
        || matches!(
            *active_world,
            ActiveWorld::Chapter2
                | ActiveWorld::World3DukuhSela
                | ActiveWorld::World5PetilasanGua
                | ActiveWorld::World6PuncakSura
        );
    if haunted_zone && !mission.night_call_active {
        state.ghost_ambient_cooldown -= dt;
        if state.ghost_ambient_cooldown <= 0.0 {
            state.ghost_ambient_cooldown = 88.0;
            let ghost_cue = match state.ghost_call_index % 3 {
                0 => "voice_ghost_call_1",
                1 => "voice_ghost_call_2",
                _ => "voice_ghost_call_3",
            };
            state.ghost_call_index = state.ghost_call_index.wrapping_add(1);
            let angle = (time.elapsed_secs() * 0.73).rem_euclid(TAU);
            let ghost_pos = player_pos + Vec3::new(angle.cos() * 12.5, 2.2, angle.sin() * 12.5);
            play_voice_on_channel(
                &mut commands,
                &assets,
                &active_voices,
                VoiceChannel::Ghost,
                ghost_cue,
                0.68,
                12.0,
                Some(ghost_pos),
            );
        }
    }

    // 6. Periodic Bima self-talk monologues while exploring alone
    let bima_busy = active_voices
        .iter()
        .any(|(_, v)| v.channel == VoiceChannel::Bima || v.channel == VoiceChannel::RadioNpc);
    if !bima_busy {
        state.self_talk_cooldown -= dt;
        if state.self_talk_cooldown <= 0.0 {
            state.self_talk_cooldown = 78.0;
            let tense = is_night || *active_world != ActiveWorld::Chapter1;
            let (cue, subtitle, ttl) = if tense && state.self_talk_index % 2 == 1 {
                (
                    "voice_bima_self_talk_2",
                    "Bima: \"Perasaanku tidak enak... Seperti ada yang ikut berjalan pelan di balik pepohonan.\"",
                    8.0,
                )
            } else {
                (
                    "voice_bima_self_talk_1",
                    "Bima: \"Tenang, Bima... cuma angin dan suara jangkrik. Fokus cek pos dan catat laporan.\"",
                    10.5,
                )
            };
            state.self_talk_index = state.self_talk_index.wrapping_add(1);
            play_voice_on_channel(
                &mut commands,
                &assets,
                &active_voices,
                VoiceChannel::Bima,
                cue,
                0.80,
                ttl,
                None,
            );
            if !mission.night_call_active {
                mission.status_hint = subtitle.to_string();
            }
        }
    }
}
