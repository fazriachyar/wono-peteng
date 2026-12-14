use crate::assets::GameAssets;
use crate::audio::spawn_audio;
use crate::player::{IntroJourney, PlayerControls, PlayerInputSet};
use crate::textures::GameMaterials;
use crate::world_ch1::GeneratorInteractable;
use crate::{ChapterObjective, GamePhase, MissionState};
use bevy::prelude::*;

pub struct PhonePlugin;

impl Plugin for PhonePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameAssets>()
            .init_resource::<PhoneState>()
            .init_resource::<IntroJourney>()
            .add_systems(Update, setup_phone_hud.run_if(crate::game_has_started))
            .add_systems(
                Update,
                (
                    update_cutscene_and_phone_input,
                    render_3d_phone_screen_texture,
                    sync_hud_overlay,
                )
                    .chain()
                    .after(PlayerInputSet)
                    .run_if(crate::game_has_started),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneTab {
    Sms,
    Objective,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingSms {
    GeneratorAcknowledgement,
    FirstCabin,
    SecondCabinWarning,
    FinalReturn,
}

impl PendingSms {
    fn message(self) -> &'static str {
        match self {
            Self::GeneratorAcknowledgement => {
                "Foto genset diterima, Bim. Sebelum menarik kabel, ikuti instruksi Pos Pusat: periksa empat patok batas dan laporkan bukti pembalakan liar lewat HP."
            }
            Self::FirstCabin => {
                "Bagus, Bim. Gubuk pertama sudah menyala. Tetap fokus dan lanjutkan ke dua gubuk lainnya."
            }
            Self::SecondCabinWarning => {
                "Kalau dengar suara yang manggil namamu dari balik pohon, jangan disahutin, Bim. Fokus pasang kabel terakhir."
            }
            Self::FinalReturn => {
                "Semua gubuk sudah menyala. Segera kembali masuk ke Pos Sektor IV, amankan diri, dan tutup shift malam. Jangan keluar lagi."
            }
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::GeneratorAcknowledgement => {
                "Pak Hendra: jalur listrik bawah tanah putus. Sambungkan kabel cadangan ke 3 gubuk."
            }
            Self::FirstCabin => "Pak Hendra: gubuk pertama menyala. Teruskan dengan hati-hati.",
            Self::SecondCabinWarning => {
                "Pak Hendra memperingatkan Bima agar tidak menyahut suara dari balik pohon."
            }
            Self::FinalReturn => "Pak Hendra meminta Bima segera kembali ke Pos Sektor IV.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MissionUiSnapshot {
    objective: ChapterObjective,
    boundary_posts: [bool; 4],
    logging_evidence_found: bool,
    logging_evidence_reported: bool,
    powered_huts: [bool; 3],
    final_return_sms_received: bool,
    returned_to_post: bool,
    inspected_logbook: bool,
    archive_tape_played: bool,
    warning_note_read: bool,
    kitchen_knock_count: u8,
    kitchen_knocks_completed: bool,
    kitchen_window_checked: bool,
    kitchen_horror_finished: bool,
}

impl From<&MissionState> for MissionUiSnapshot {
    fn from(mission: &MissionState) -> Self {
        Self {
            objective: mission.objective(),
            boundary_posts: mission.boundary_posts_inspected,
            logging_evidence_found: mission.logging_evidence_found,
            logging_evidence_reported: mission.logging_evidence_reported,
            powered_huts: mission.powered_huts,
            final_return_sms_received: mission.final_return_sms_received,
            returned_to_post: mission.returned_to_post,
            inspected_logbook: mission.inspected_logbook,
            archive_tape_played: mission.archive_tape_played,
            warning_note_read: mission.warning_note_read,
            kitchen_knock_count: mission.kitchen_knock_count,
            kitchen_knocks_completed: mission.kitchen_knocks_completed,
            kitchen_window_checked: mission.kitchen_window_checked,
            kitchen_horror_finished: mission.kitchen_horror_finished,
        }
    }
}

#[derive(Resource)]
pub struct PhoneState {
    pub is_open: bool,
    pub active_tab: PhoneTab,
    pub cutscene_step: usize,
    pub cutscene_timer: f32,
    pub camera_target_locked: bool,
    pub dirty_screen: bool,
    pub typing_active: bool,
    typing_elapsed: f32,
    typing_duration: f32,
    pending_sms: Option<PendingSms>,
    cable_sms_stage: usize,
    last_powered_hut_count: usize,
    incoming_messages: Vec<&'static str>,
    mission_snapshot: Option<MissionUiSnapshot>,
    signal_bars: u8,
    signal_timer: f32,
    signal_phase: f32,
    battery: f32,
    sms_effect_timer: f32,
    camera_flash_timer: f32,
}

impl Default for PhoneState {
    fn default() -> Self {
        Self {
            is_open: false,
            active_tab: PhoneTab::Sms,
            cutscene_step: 0,
            cutscene_timer: 0.0,
            camera_target_locked: false,
            dirty_screen: true,
            typing_active: false,
            typing_elapsed: 0.0,
            typing_duration: 0.0,
            pending_sms: None,
            cable_sms_stage: 0,
            last_powered_hut_count: 0,
            incoming_messages: Vec::new(),
            mission_snapshot: None,
            signal_bars: 2,
            signal_timer: 0.0,
            signal_phase: 0.0,
            battery: 1.0,
            sms_effect_timer: 0.0,
            camera_flash_timer: 0.0,
        }
    }
}

const INTRO_DIALOGUE_LINES: [&str; 6] = [
    "Selamat datang di Pos Pengawasan Sektor 4, Bima. Saya Pak Hendra, koordinator wilayah Polhut.",
    "Mulai malam ini kamu menggantikan Pak Darmo. Dia menghilang tanpa kabar; sampai sekarang belum ada yang tahu ke mana dia pergi.",
    "Nyalakan genset utama dan saklar lampu rumah dinas. Setelah itu, periksa panggilan radio HT dari Pos Pusat.",
    "Patroli patok batas hutan lindung dan pastikan tidak ada pembalakan liar.",
    "Jalur listrik ke tiga gubuk pantau putus. Sambungkan kabel cadangan dari genset ke masing-masing gubuk.",
    "Sopir pikap tidak mau bermalam di pos terpencil ini. Saya harus kembali. Jaga diri, Bim—kalau ada suara memanggil dari hutan, jangan disahuti.",
];

#[cfg(target_os = "android")]
const CONTROL_HINT: &str =
    "Kontrol: Joystick jalan | Geser untuk melihat | Tombol Lari/Pakai/HP/Senter/Kamera/Kirim";
#[cfg(not(target_os = "android"))]
const CONTROL_HINT: &str =
    "Kontrol: [WASD] Jalan | [E] Interaksi | [F] Senter | [H] HP/Tugas | [C] Kamera HP";

#[derive(Component)]
struct HudTopBarText;

#[derive(Component)]
struct HudTopBarPanel;

#[derive(Component)]
struct HudPhoneReaderPanel;

#[derive(Component)]
struct HudPhoneReaderText;

#[derive(Component)]
struct HudCrosshair;

#[derive(Component)]
struct HudScreenFlash;

fn setup_phone_hud(mut commands: Commands, phase: Res<GamePhase>, mut hud_spawned: Local<bool>) {
    if *phase == GamePhase::MainMenu || *hud_spawned {
        return;
    }
    *hud_spawned = true;

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(18.0),
                top: Val::Px(16.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.05, 0.72)),
            BorderColor(Color::srgba(0.28, 0.36, 0.32, 0.55)),
            BorderRadius::all(Val::Px(6.0)),
            HudTopBarPanel,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("WONO PETENG — CHAPTER 1"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.90, 0.85)),
                HudTopBarText,
            ));
        });

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(5.0),
            height: Val::Px(5.0),
            margin: UiRect {
                left: Val::Px(-2.5),
                top: Val::Px(-2.5),
                ..default()
            },
            ..default()
        },
        BackgroundColor(Color::srgba(0.9, 0.95, 0.9, 0.65)),
        BorderRadius::all(Val::Px(3.0)),
        HudCrosshair,
    ));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                bottom: Val::Px(24.0),
                width: Val::Px(430.0),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.03, 0.86)),
            BorderColor(Color::srgba(0.32, 0.62, 0.44, 0.70)),
            BorderRadius::all(Val::Px(10.0)),
            HudPhoneReaderPanel,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont {
                    font_size: 15.0,
                    ..default()
                },
                TextColor(Color::srgb(0.86, 0.96, 0.88)),
                HudPhoneReaderText,
            ));
        });

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.94, 0.98, 0.94, 0.0)),
        Visibility::Hidden,
        HudScreenFlash,
    ));
}

fn play_phone_sfx(commands: &mut Commands, assets: &GameAssets, cue: &'static str) {
    spawn_audio(commands, assets, cue, PlaybackSettings::DESPAWN, None);
}

fn update_cutscene_and_phone_input(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    controls: Res<PlayerControls>,
    mut intro_journey: ResMut<IntroJourney>,
    mut phase: ResMut<GamePhase>,
    mut phone: ResMut<PhoneState>,
    mut mission: ResMut<MissionState>,
    cam_q: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: Query<&GlobalTransform, With<GeneratorInteractable>>,
) {
    let dt = time.delta_secs();
    let mission_snapshot = MissionUiSnapshot::from(&*mission);
    if phone.mission_snapshot != Some(mission_snapshot) {
        phone.mission_snapshot = Some(mission_snapshot);
        phone.dirty_screen = true;
    }

    phone.signal_timer += dt;
    phone.signal_phase += dt * 2.8;
    if phone.signal_timer >= 0.55 {
        phone.signal_timer %= 0.55;
        let next_bars = if phone.signal_phase.sin() > 0.25 {
            2
        } else {
            1
        };
        if next_bars != phone.signal_bars {
            phone.signal_bars = next_bars;
            phone.dirty_screen = true;
        }
    }

    phone.sms_effect_timer = (phone.sms_effect_timer - dt).max(0.0);
    phone.camera_flash_timer = (phone.camera_flash_timer - dt).max(0.0);
    let screen_active = *phase == GamePhase::Playing && phone.is_open;
    let active_tab = phone.active_tab;
    let battery_percent_before = (phone.battery * 100.0).floor() as u8;
    drain_battery(&mut phone.battery, dt, screen_active, active_tab);
    if (phone.battery * 100.0).floor() as u8 != battery_percent_before {
        phone.dirty_screen = true;
    }

    if let Some(pending_sms) = phone.pending_sms {
        phone.typing_elapsed += dt;
        if phone.typing_elapsed >= phone.typing_duration {
            phone.pending_sms = None;
            phone.typing_active = false;
            phone.is_open = true;
            phone.active_tab = PhoneTab::Sms;
            phone.incoming_messages.push(pending_sms.message());
            phone.dirty_screen = true;
            mission.status_hint = pending_sms.status().to_string();
            match pending_sms {
                PendingSms::GeneratorAcknowledgement => {
                    mission.generator_reply_received = true;
                }
                PendingSms::FirstCabin | PendingSms::SecondCabinWarning => {}
                PendingSms::FinalReturn => {
                    mission.final_return_sms_received = true;
                }
            }
            trigger_incoming_sms(&mut phone);
            play_phone_sfx(&mut commands, &assets, "sms_ringtone");
        }
    }

    if *phase == GamePhase::IntroSmsCutscene {
        if !intro_journey.arrived {
            phone.cutscene_timer = 0.0;
            return;
        }

        if intro_journey.briefing_complete {
            intro_journey.departure_finished = true;
            *phase = GamePhase::Playing;
            phone.is_open = false;
            phone.dirty_screen = true;
            mission.status_hint =
                "Briefing serah terima pos diterima. Dekati Pintu Utama Pos Sektor IV lalu tekan [E]."
                    .to_string();
            return;
        }

        if phone.cutscene_step == 0 {
            phone.cutscene_step = 1;
            phone.cutscene_timer = 0.0;
            phone.active_tab = PhoneTab::Sms;
            phone.is_open = true;
            trigger_incoming_sms(&mut phone);
            play_phone_sfx(&mut commands, &assets, "sms_ringtone");
            mission.status_hint =
                "Notifikasi pesan masuk dari Pak Hendra! Baca briefing serah terima pos di HP."
                    .to_string();
            phone.dirty_screen = true;
            return;
        }

        phone.cutscene_timer += dt;
        let advance_dialogue = controls.advance_just_pressed
            || controls.submit_just_pressed
            || controls.interact_just_pressed
            || controls.phone_just_pressed;
        if advance_dialogue || phone.cutscene_timer >= 5.5 {
            phone.cutscene_timer = 0.0;
            if phone.cutscene_step < INTRO_DIALOGUE_LINES.len() {
                phone.cutscene_step += 1;
                phone.dirty_screen = true;
            } else {
                intro_journey.briefing_complete = true;
                intro_journey.departure_finished = true;
                *phase = GamePhase::Playing;
                phone.is_open = false;
                phone.dirty_screen = true;
                mission.status_hint =
                    "Briefing serah terima pos diterima. Dekati Pintu Utama Pos Sektor IV lalu tekan [E]."
                        .to_string();
            }
        }
        return;
    }

    if *phase != GamePhase::Playing {
        return;
    }

    let powered_huts = mission.powered_hut_count().min(3);
    if phone.last_powered_hut_count != powered_huts {
        phone.last_powered_hut_count = powered_huts;
        phone.dirty_screen = true;
    }
    let next_cable_sms_stage = phone.cable_sms_stage + 1;
    if mission.generator_reply_received
        && mission.boundary_patrol_complete()
        && powered_huts >= next_cable_sms_stage
        && next_cable_sms_stage <= 3
        && phone.pending_sms.is_none()
    {
        phone.cable_sms_stage = next_cable_sms_stage;
        phone.pending_sms = Some(match next_cable_sms_stage {
            1 => PendingSms::FirstCabin,
            2 => PendingSms::SecondCabinWarning,
            _ => PendingSms::FinalReturn,
        });
        phone.typing_active = true;
        phone.typing_elapsed = 0.0;
        phone.typing_duration = 2.2;
        phone.dirty_screen = true;
    }

    if phone.is_open && phone.active_tab == PhoneTab::Camera {
        let locked = match (cam_q.get_single(), genset_q.get_single()) {
            (Ok(cam_gt), Ok(gen_gt)) => is_target_framed(
                cam_gt.translation(),
                cam_gt.forward().as_vec3(),
                gen_gt.translation() + Vec3::Y * 0.45,
            ),
            _ => false,
        };
        if locked != phone.camera_target_locked {
            phone.camera_target_locked = locked;
            phone.dirty_screen = true;
        }
    }

    if controls.phone_just_pressed {
        if phone.is_open && phone.active_tab != PhoneTab::Camera {
            phone.is_open = false;
        } else {
            phone.is_open = true;
            phone.active_tab = if mission.generator_running && !mission.generator_photographed {
                PhoneTab::Objective
            } else {
                PhoneTab::Sms
            };
        }
        phone.dirty_screen = true;
    }

    if controls.camera_just_pressed {
        if phone.is_open && phone.active_tab == PhoneTab::Camera {
            try_snap_evidence_photo(
                &mut commands,
                &assets,
                &mut phone,
                &mut mission,
                &cam_q,
                &genset_q,
            );
        } else {
            phone.is_open = true;
            phone.active_tab = PhoneTab::Camera;
            phone.dirty_screen = true;
        }
    }

    if phone.is_open && phone.active_tab == PhoneTab::Camera {
        if controls.mouse_left_just_pressed {
            try_snap_evidence_photo(
                &mut commands,
                &assets,
                &mut phone,
                &mut mission,
                &cam_q,
                &genset_q,
            );
        }
    }

    if phone.is_open
        && phone.active_tab != PhoneTab::Camera
        && mission.logging_evidence_found
        && !mission.logging_evidence_reported
        && controls.submit_just_pressed
    {
        mission.logging_evidence_reported = true;
        mission.status_hint =
            "Bukti pembalakan liar terkirim ke Pos Pusat. Jalur kabel ke tiga gubuk kini menjadi tugas berikutnya."
                .to_string();
        phone.incoming_messages.push(
            "Laporan pembalakan liar dan foto tunggul diterima, Bim. Pos Pusat mencatat temuan di Patok Selatan.",
        );
        phone.active_tab = PhoneTab::Sms;
        phone.dirty_screen = true;
        trigger_incoming_sms(&mut phone);
        play_phone_sfx(&mut commands, &assets, "sms_ringtone");
    } else if phone.is_open
        && mission.generator_photographed
        && !mission.report_sent
        && controls.submit_just_pressed
    {
        mission.report_sent = true;
        mission.status_hint = "Laporan terkirim. Menunggu balasan Pak Hendra...".to_string();
        phone.active_tab = PhoneTab::Sms;
        phone.typing_active = true;
        phone.typing_elapsed = 0.0;
        phone.typing_duration = 2.35;
        phone.pending_sms = Some(PendingSms::GeneratorAcknowledgement);
        phone.dirty_screen = true;
    }
}

fn drain_battery(battery: &mut f32, elapsed: f32, screen_active: bool, active_tab: PhoneTab) {
    if screen_active {
        let drain_rate = if active_tab == PhoneTab::Camera {
            0.0035
        } else {
            0.0015
        };
        *battery = (*battery - drain_rate * elapsed).max(0.0);
    }
}

fn trigger_incoming_sms(phone: &mut PhoneState) {
    phone.sms_effect_timer = 0.32;
    phone.dirty_screen = true;
}

fn typing_dots(elapsed: f32) -> &'static str {
    match (elapsed * 2.0) as usize % 3 {
        0 => ".",
        1 => "..",
        _ => "...",
    }
}

fn try_snap_evidence_photo(
    commands: &mut Commands,
    assets: &GameAssets,
    phone: &mut PhoneState,
    mission: &mut MissionState,
    cam_q: &Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: &Query<&GlobalTransform, With<GeneratorInteractable>>,
) {
    let locked = match (cam_q.get_single(), genset_q.get_single()) {
        (Ok(cam_gt), Ok(gen_gt)) => is_target_framed(
            cam_gt.translation(),
            cam_gt.forward().as_vec3(),
            gen_gt.translation() + Vec3::Y * 0.45,
        ),
        _ => false,
    };
    if !locked {
        phone.camera_target_locked = false;
        phone.dirty_screen = true;
        mission.status_hint =
            "Arahkan kamera HP tepat ke arah genset di halaman belakang.".to_string();
        return;
    }
    phone.camera_target_locked = true;
    if !mission.generator_running {
        mission.status_hint =
            "Genset masih mati! Tekan [E] pada genset untuk menyalakannya dulu sebelum difoto."
                .to_string();
        return;
    }
    play_phone_sfx(commands, assets, "camera_shutter");
    phone.camera_flash_timer = 0.14;
    mission.generator_photographed = true;
    mission.status_hint =
        "Foto bukti genset menyala tersimpan! Tekan [Enter] untuk kirim laporan ke Pak Hendra."
            .to_string();
    phone.dirty_screen = true;
}

fn is_target_framed(camera_position: Vec3, camera_forward: Vec3, target_position: Vec3) -> bool {
    let to_target = target_position - camera_position;
    let distance = to_target.length();
    distance > 0.1 && distance < 4.5 && to_target.normalize().dot(camera_forward.normalize()) > 0.88
}

fn render_3d_phone_screen_texture(
    mut phone: ResMut<PhoneState>,
    mission: Res<MissionState>,
    mats: Res<GameMaterials>,
    mut images: ResMut<Assets<Image>>,
) {
    if !phone.dirty_screen {
        return;
    }
    let Some(img) = images.get_mut(&mats.phone_screen_image) else {
        return;
    };
    let data = &mut img.data;

    let w = 256usize;
    let h = 448usize;
    if data.len() < w * h * 4 {
        return;
    }

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let is_status_bar = y < 34;
            let (r, g, b) = if is_status_bar {
                (14, 34, 24)
            } else if phone.active_tab == PhoneTab::Camera {
                (18, 24, 22)
            } else {
                (10, 18, 15)
            };
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = 255;
        }
    }

    for bar in 0..2 {
        let bx = 207 + bar * 10;
        let bh = 8 + bar * 6;
        let col = if bar < phone.signal_bars as usize {
            [90, 220, 130]
        } else {
            [45, 70, 55]
        };
        fill_rect(data, w, h, bx, 24 - bh, 5, bh, col);
    }
    let battery_fill = (phone.battery.clamp(0.0, 1.0) * 10.0).round() as usize;
    let battery_color = if phone.battery <= 0.2 {
        [235, 82, 72]
    } else {
        [120, 220, 145]
    };
    fill_rect(data, w, h, 234, 8, 15, 13, [120, 145, 128]);
    fill_rect(data, w, h, 236, 10, 11, 9, [20, 35, 25]);
    fill_rect(data, w, h, 236, 10, battery_fill, 9, battery_color);
    fill_rect(data, w, h, 249, 12, 2, 5, [120, 145, 128]);

    match phone.active_tab {
        PhoneTab::Sms => {
            let count = phone.cutscene_step.min(INTRO_DIALOGUE_LINES.len());
            for i in 0..count {
                let y0 = 52 + i * 74;
                fill_rect(data, w, h, 16, y0, 206, 60, [24, 56, 40]);
                fill_rect(data, w, h, 24, y0 + 14, 170, 6, [150, 235, 175]);
                fill_rect(data, w, h, 24, y0 + 28, 184, 5, [110, 195, 135]);
                fill_rect(data, w, h, 24, y0 + 40, 140, 5, [110, 195, 135]);
            }
            if phone.typing_active {
                fill_rect(data, w, h, 18, 346, 220, 32, [25, 52, 39]);
                let pulse = ((phone.typing_elapsed * 4.0) as usize % 3) + 1;
                for dot in 0..pulse {
                    fill_rect(data, w, h, 94 + dot * 18, 359, 7, 7, [175, 235, 185]);
                }
            }
            if mission.report_sent && phone.pending_sms.is_none() {
                fill_rect(data, w, h, 44, 386, 196, 48, [34, 92, 58]);
                fill_rect(data, w, h, 56, 402, 165, 7, [200, 255, 210]);
            }
        }
        PhoneTab::Objective => {
            fill_rect(data, w, h, 18, 52, 220, 28, [26, 62, 44]);
            let first_objective_complete = mission.objective() != ChapterObjective::RestorePower;
            let checks = [
                first_objective_complete,
                mission.boundary_patrol_complete(),
                mission.powered_hut_count() == 3 && mission.final_return_sms_received,
                mission.returned_to_post && mission.archive_investigation_complete(),
                mission.kitchen_window_checked && mission.kitchen_horror_finished,
            ];
            for (i, done) in checks.iter().enumerate() {
                let y0 = 92 + i * 48;
                let box_col = if *done { [65, 225, 115] } else { [80, 95, 85] };
                fill_rect(data, w, h, 20, y0, 20, 20, box_col);
                fill_rect(data, w, h, 50, y0 + 5, 176, 8, [160, 210, 175]);
            }
            for index in 0..3 {
                let powered = mission.powered_huts[index];
                fill_rect(
                    data,
                    w,
                    h,
                    24 + index * 36,
                    402,
                    24,
                    12,
                    if powered {
                        [65, 225, 115]
                    } else {
                        [65, 82, 70]
                    },
                );
            }
        }
        PhoneTab::Camera => {
            let frame_col = if phone.camera_flash_timer > 0.0 {
                [235, 255, 238]
            } else if phone.camera_target_locked && mission.generator_running {
                [70, 245, 120]
            } else if phone.camera_target_locked {
                [240, 195, 65]
            } else {
                [180, 195, 185]
            };
            for corner_x in [22, 218] {
                let edge_x = if corner_x == 22 {
                    corner_x
                } else {
                    corner_x + 12
                };
                fill_rect(data, w, h, edge_x, 56, 18, 3, frame_col);
                fill_rect(data, w, h, edge_x, 337, 18, 3, frame_col);
            }
            for corner_y in [56, 322] {
                fill_rect(data, w, h, 22, corner_y, 3, 18, frame_col);
                fill_rect(data, w, h, 227, corner_y, 3, 18, frame_col);
            }
            fill_rect(data, w, h, 122, 184, 12, 2, frame_col);
            fill_rect(data, w, h, 127, 179, 2, 12, frame_col);
            fill_rect(data, w, h, 27, 38, 6, 6, [235, 65, 58]);
            fill_rect(data, w, h, 37, 39, 34, 4, [215, 225, 215]);
            fill_rect(data, w, h, 191, 38, 28, 4, [195, 220, 205]);
            fill_rect(data, w, h, 108, 366, 40, 40, [225, 235, 228]);
        }
    }

    phone.dirty_screen = false;
}

fn fill_rect(
    data: &mut [u8],
    w: usize,
    h: usize,
    x0: usize,
    y0: usize,
    rw: usize,
    rh: usize,
    rgb: [u8; 3],
) {
    for y in y0..(y0 + rh).min(h) {
        for x in x0..(x0 + rw).min(w) {
            let idx = (y * w + x) * 4;
            data[idx] = rgb[0];
            data[idx + 1] = rgb[1];
            data[idx + 2] = rgb[2];
            data[idx + 3] = 255;
        }
    }
}

fn sync_hud_overlay(
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    intro_journey: Res<IntroJourney>,
    mission: Res<MissionState>,
    mut top_q: Query<
        &mut Text,
        (
            With<HudTopBarText>,
            Without<HudPhoneReaderText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    mut top_panel_q: Query<
        (&mut Node, &mut Visibility),
        (
            With<HudTopBarPanel>,
            Without<HudPhoneReaderPanel>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    mut panel_q: Query<
        (&mut Visibility, &mut Node),
        (
            With<HudPhoneReaderPanel>,
            Without<HudTopBarPanel>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    mut reader_q: Query<
        &mut Text,
        (
            With<HudPhoneReaderText>,
            Without<HudTopBarText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    mut crosshair_q: Query<
        &mut Visibility,
        (
            With<HudCrosshair>,
            Without<HudTopBarPanel>,
            Without<HudPhoneReaderPanel>,
            Without<HudScreenFlash>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    mut flash_q: Query<
        (&mut BackgroundColor, &mut Visibility),
        (
            With<HudScreenFlash>,
            Without<HudPhoneReaderPanel>,
            Without<HudTopBarPanel>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
) {
    let battery_percent = (phone.battery.clamp(0.0, 1.0) * 100.0).round() as u8;
    let battery_warning = if phone.battery <= 0.2 {
        "\nPERINGATAN: Baterai HP di bawah 20%!"
    } else {
        ""
    };
    let typing_notice = if phone.typing_active {
        format!(
            "\nPak Hendra sedang mengetik{}",
            typing_dots(phone.typing_elapsed)
        )
    } else {
        String::new()
    };

    if let Ok(mut top_text) = top_q.get_single_mut() {
        let phase_tag = match *phase {
            GamePhase::MainMenu => "MENU UTAMA",
            GamePhase::IntroSmsCutscene => "SERAH TERIMA",
            GamePhase::Playing => "PATROLI MALAM",
            GamePhase::ChapterComplete => "CHAPTER 1 SELESAI",
        };
        let cable_progress = if mission.generator_reply_received
            || mission.powered_hut_count() > 0
            || mission.final_return_sms_received
        {
            format!(
                "\nGubuk menyala: {}/3 | Arah: {}",
                mission.powered_hut_count(),
                mission.next_hut_direction()
            )
        } else {
            String::new()
        };
        let objective = mission.objective();
        let boundary_progress = if objective == ChapterObjective::PatrolBoundaries
            || mission.boundary_posts_inspected_count() > 0
        {
            format!(
                "\nPatok batas: {}/4 | Arah berikutnya: {}",
                mission.boundary_posts_inspected_count(),
                mission.next_boundary_direction()
            )
        } else {
            String::new()
        };
        top_text.0 = format!(
            "[{}] {}\nObjektif {}/5: {}{}{}\nSinyal: {}/2 | Baterai: {}%{}{}",
            phase_tag,
            mission.status_hint,
            objective.index(),
            objective.title(),
            cable_progress,
            boundary_progress,
            phone.signal_bars,
            battery_percent,
            battery_warning,
            typing_notice
        );
        top_text.0.push_str(&format!("\n{}", CONTROL_HINT));
    }

    let show_reader = *phase != GamePhase::MainMenu
        && (*phase == GamePhase::IntroSmsCutscene
            || *phase == GamePhase::ChapterComplete
            || phone.is_open);

    let elapsed = (0.32 - phone.sms_effect_timer).max(0.0);
    let shake_strength = if phone.sms_effect_timer > 0.0 {
        2.5 * (phone.sms_effect_timer / 0.32)
    } else {
        0.0
    };
    let shake_x = (elapsed * 92.0).sin() * shake_strength;
    let shake_y = (elapsed * 117.0).cos() * shake_strength;

    if let Ok((mut node, mut visibility)) = top_panel_q.get_single_mut() {
        node.left = Val::Px(18.0 + shake_x);
        node.top = Val::Px(16.0 + shake_y);
        *visibility = if *phase == GamePhase::MainMenu {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    if let Ok(mut visibility) = crosshair_q.get_single_mut() {
        *visibility = if *phase == GamePhase::MainMenu {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    if let Ok((mut vis, mut node)) = panel_q.get_single_mut() {
        *vis = if show_reader {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        node.right = Val::Px(24.0 - shake_x);
        node.bottom = Val::Px(24.0 + shake_y);
    }

    let sms_flash = (phone.sms_effect_timer / 0.32).clamp(0.0, 1.0) * 0.09;
    let camera_flash = (phone.camera_flash_timer / 0.14).clamp(0.0, 1.0) * 0.45;
    let flash_alpha = sms_flash.max(camera_flash);
    if let Ok((mut color, mut visibility)) = flash_q.get_single_mut() {
        *color = BackgroundColor(Color::srgba(0.94, 0.98, 0.94, flash_alpha));
        *visibility = if flash_alpha > 0.005 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if !show_reader {
        return;
    }

    if let Ok(mut body_text) = reader_q.get_single_mut() {
        if *phase == GamePhase::IntroSmsCutscene {
            let count = phone.cutscene_step.min(INTRO_DIALOGUE_LINES.len());
            let mut msg = String::from(
                "NOTIFIKASI PESAN MASUK — PAK HENDRA (SERAH TERIMA POS)
----------------------------------------
",
            );
            if !intro_journey.arrived {
                msg.push_str("[Bima sedang berjalan menyusuri jalan tanah menuju teras Pos Sektor IV...]");
            } else if intro_journey.briefing_complete {
                msg.push_str("[Serah terima pos selesai. Memulai tugas jaga malam...]");
            } else if let Some(line) = count
                .checked_sub(1)
                .and_then(|index| INTRO_DIALOGUE_LINES.get(index))
            {
                msg.push_str("SMS Masuk — Pak Hendra:\n\"");
                msg.push_str(line);
                msg.push_str("\"\n\n[ENTER / SPASI / tombol interaksi: lanjut]");
            } else {
                msg.push_str("[Membuka pesan masuk dari Pak Hendra...]");
            }
            append_phone_status(&mut msg, &phone, &mission, battery_percent, battery_warning);
            body_text.0 = msg;
            return;
        }

        if *phase == GamePhase::ChapterComplete {
            let mut msg = "HP BIMA — SHIFT MALAM SELESAI
----------------------------------------
[3/3 GUBUK MENYALA | ARSIP DIPERIKSA | JENDELA DAPUR DIPERIKSA]

Pak Hendra: \"Terima kasih, Bima. Tetap di dalam pos sampai regu pagi tiba.\"

=== CHAPTER 1 SELESAI ==="
                .to_string();
            append_phone_status(&mut msg, &phone, &mission, battery_percent, battery_warning);
            body_text.0 = msg;
            return;
        }

        body_text.0 = match phone.active_tab {
            PhoneTab::Sms => {
                let mut msg = String::from(
                    "HP BIMA — SMS PAK HENDRA  ([H] Tutup | [C] Kamera)
----------------------------------------
",
                );
                for line in &INTRO_DIALOGUE_LINES {
                    msg.push_str(line);
                    msg.push('\n');
                }
                if mission.report_sent {
                    msg.push_str("\nBima: Foto genset sudah saya kirim, Pak.\n");
                }
                for reply in &phone.incoming_messages {
                    msg.push_str("\nPak Hendra: \"");
                    msg.push_str(reply);
                    msg.push_str("\"\n");
                }
                if phone.typing_active {
                    msg.push_str("\nPak Hendra sedang mengetik");
                    msg.push_str(typing_dots(phone.typing_elapsed));
                    msg.push('\n');
                }
                append_phone_status(&mut msg, &phone, &mission, battery_percent, battery_warning);
                msg
            }
            PhoneTab::Objective => {
                let mut msg = format!(
                    "HP BIMA — CHAPTER 1: SERAH TERIMA
----------------------------------------
[{}] 1. Pulihkan listrik pos
Genset, saklar, Radio HT, foto dan laporan.

[{}] 2. Patroli batas hutan
Patok: {}/4 | Arah: {}
Laporkan bukti Patok Selatan lewat HP.

[{}] 3. Sambungkan kabel cadangan
Gubuk: {}/3 | Arah: {}

[{}] 4. Investigasi arsip
{} Buku Log | {} Kaset | {} Catatan

[{}] 5. Periksa jendela dapur
Lakukan setelah tiga ketukan.

[H] Tutup HP | [C] Buka Kamera",
                    if mission.objective() != ChapterObjective::RestorePower {
                        "x"
                    } else {
                        " "
                    },
                    if mission.boundary_patrol_complete() {
                        "x"
                    } else {
                        " "
                    },
                    mission.boundary_posts_inspected_count(),
                    mission.next_boundary_direction(),
                    if mission.powered_hut_count() == 3 && mission.final_return_sms_received {
                        "x"
                    } else {
                        " "
                    },
                    mission.powered_hut_count(),
                    mission.next_hut_direction(),
                    if mission.returned_to_post && mission.archive_investigation_complete() {
                        "x"
                    } else {
                        " "
                    },
                    if mission.inspected_logbook { "x" } else { " " },
                    if mission.archive_tape_played {
                        "x"
                    } else {
                        " "
                    },
                    if mission.warning_note_read { "x" } else { " " },
                    if mission.kitchen_window_checked {
                        "x"
                    } else {
                        " "
                    },
                );
                append_phone_status(&mut msg, &phone, &mission, battery_percent, battery_warning);
                msg
            }
            PhoneTab::Camera => {
                let target_status = if !phone.camera_target_locked {
                    "Mencari objek... Arahkan ke GENSET."
                } else if !mission.generator_running {
                    "GENSET TERDETEKSI — Status: MATI (Nyalakan dulu pakai [E]!)"
                } else if !mission.generator_photographed {
                    "GENSET TERDETEKSI — Status: MENYALA (Tekan [C] / Klik untuk Foto!)"
                } else {
                    "FOTO TERSIMPAN — Tekan [Enter] untuk kirim ke Pak Hendra!"
                };
                let flash_status = if phone.camera_flash_timer > 0.0 {
                    "FLASH: DISPARANDO"
                } else {
                    "FLASH: AUTO"
                };
                format!(
                    "HP BIMA — KAMERA BUKTI LAPANGAN
----------------------------------------
{} | REC [ON] | {}
Status Bidikan: {}

[C] / Klik Kiri: Jepret Foto | [Enter]: Kirim | [H]: Tutup
{}{}",
                    mission.chapter_time_label(),
                    flash_status,
                    target_status,
                    battery_warning,
                    typing_notice
                )
            }
        };
    }
}

fn append_phone_status(
    msg: &mut String,
    phone: &PhoneState,
    mission: &MissionState,
    battery_percent: u8,
    warning: &str,
) {
    msg.push_str(&format!(
        "\n\n{} | Sinyal: {}/2 bar | Baterai: {}%{}",
        mission.chapter_time_label(),
        phone.signal_bars,
        battery_percent,
        warning
    ));
    if phone.active_tab != PhoneTab::Objective {
        msg.push_str(&format!(
            "\nObjektif {}/5: {}",
            mission.objective().index(),
            mission.objective().title()
        ));
        if mission.objective() == ChapterObjective::PatrolBoundaries
            || mission.boundary_posts_inspected_count() > 0
        {
            msg.push_str(&format!(
                "\nPatok: {}/4 | Arah: {}",
                mission.boundary_posts_inspected_count(),
                mission.next_boundary_direction()
            ));
        }
    }
    if phone.active_tab != PhoneTab::Objective
        && (mission.generator_reply_received || mission.powered_hut_count() > 0)
    {
        msg.push_str(&format!(
            "\nGubuk menyala: {}/3 | Arah: {}",
            mission.powered_hut_count(),
            mission.next_hut_direction()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;

    #[test]
    fn opening_dialogue_starts_after_bima_arrives_and_advances_on_input() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::IntroSmsCutscene)
            .insert_resource(PhoneState::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(MissionState::default())
            .insert_resource(PlayerControls::default())
            .add_systems(Update, update_cutscene_and_phone_input);

        app.update();
        assert_eq!(app.world().resource::<PhoneState>().cutscene_step, 0);

        app.world_mut().resource_mut::<IntroJourney>().arrived = true;
        app.update();
        assert_eq!(app.world().resource::<PhoneState>().cutscene_step, 1);

        app.world_mut()
            .resource_mut::<PlayerControls>()
            .advance_just_pressed = true;
        app.update();
        assert_eq!(app.world().resource::<PhoneState>().cutscene_step, 2);
    }

    #[test]
    fn generator_acknowledgement_starts_the_cable_stage_without_completing_chapter() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::Playing)
            .insert_resource(PlayerControls::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(MissionState::default())
            .insert_resource(PhoneState {
                pending_sms: Some(PendingSms::GeneratorAcknowledgement),
                typing_active: true,
                typing_duration: 0.1,
                ..default()
            })
            .add_systems(Update, update_cutscene_and_phone_input);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.2));

        app.update();

        let mission = app.world().resource::<MissionState>();
        let phone = app.world().resource::<PhoneState>();
        assert!(mission.generator_reply_received);
        assert!(!mission.final_return_sms_received);
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);
        assert_eq!(phone.incoming_messages.len(), 1);
        assert!(phone.incoming_messages[0].contains("empat patok batas"));
    }

    #[test]
    fn sending_a_phone_report_unlocks_the_patrol_objective_gate() {
        let mut mission = MissionState::default();
        mission.logging_evidence_found = true;
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::Playing)
            .insert_resource(PlayerControls {
                submit_just_pressed: true,
                ..default()
            })
            .insert_resource(IntroJourney::default())
            .insert_resource(mission)
            .insert_resource(PhoneState {
                is_open: true,
                active_tab: PhoneTab::Sms,
                ..default()
            })
            .add_systems(Update, update_cutscene_and_phone_input);

        app.update();

        let mission = app.world().resource::<MissionState>();
        let phone = app.world().resource::<PhoneState>();
        assert!(mission.logging_evidence_reported);
        assert!(mission.status_hint.contains("terkirim"));
        assert!(phone.incoming_messages[0].contains("Laporan pembalakan liar"));
    }

    #[test]
    fn cabin_sms_escalation_is_ordered_through_the_final_return_message() {
        let mut mission = MissionState::default();
        mission.generator_reply_received = true;
        mission.powered_huts[0] = true;

        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::Playing)
            .insert_resource(PlayerControls::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(mission)
            .insert_resource(PhoneState::default())
            .add_systems(Update, update_cutscene_and_phone_input);

        app.update();
        assert_eq!(
            app.world().resource::<PhoneState>().pending_sms,
            None,
            "cabin messages wait until the patrol report is complete"
        );

        {
            let mut mission = app.world_mut().resource_mut::<MissionState>();
            mission.boundary_posts_inspected = [true; 4];
            mission.logging_evidence_found = true;
            mission.logging_evidence_reported = true;
        }
        app.update();
        assert_eq!(
            app.world().resource::<PhoneState>().pending_sms,
            Some(PendingSms::FirstCabin)
        );

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(2.3));
        app.update();
        assert_eq!(
            app.world().resource::<PhoneState>().incoming_messages,
            vec![PendingSms::FirstCabin.message()]
        );
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);

        app.world_mut().resource_mut::<MissionState>().powered_huts[1] = true;
        app.update();
        assert_eq!(
            app.world().resource::<PhoneState>().pending_sms,
            Some(PendingSms::SecondCabinWarning)
        );

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(2.3));
        app.update();
        let phone = app.world().resource::<PhoneState>();
        assert!(phone
            .incoming_messages
            .last()
            .is_some_and(|message| message.contains("jangan disahutin")));
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);

        app.world_mut().resource_mut::<MissionState>().powered_huts[2] = true;
        app.update();
        assert_eq!(
            app.world().resource::<PhoneState>().pending_sms,
            Some(PendingSms::FinalReturn)
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(2.3));
        app.update();
        assert!(
            app.world()
                .resource::<MissionState>()
                .final_return_sms_received
        );
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);
    }

    #[test]
    fn hud_overlay_queries_are_disjoint() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GamePhase::Playing)
            .insert_resource(PhoneState::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(MissionState::default())
            .add_systems(Update, sync_hud_overlay);

        app.update();
    }

    #[test]
    fn phone_battery_drains_faster_in_camera_mode_and_stops_when_closed() {
        let mut battery = 1.0;
        drain_battery(&mut battery, 10.0, false, PhoneTab::Camera);
        assert_eq!(battery, 1.0);

        drain_battery(&mut battery, 10.0, true, PhoneTab::Sms);
        let after_sms = battery;
        drain_battery(&mut battery, 10.0, true, PhoneTab::Camera);

        assert!(battery < after_sms);
        assert!((0.0..1.0).contains(&battery));
    }

    #[test]
    fn evidence_camera_must_be_pointed_at_the_generator() {
        let origin = Vec3::ZERO;
        assert!(is_target_framed(
            origin,
            -Vec3::Z,
            Vec3::new(0.0, 0.0, -3.0)
        ));
        assert!(!is_target_framed(
            origin,
            -Vec3::Z,
            Vec3::new(2.0, 0.0, -3.0)
        ));
        assert!(!is_target_framed(
            origin,
            Vec3::Z,
            Vec3::new(0.0, 0.0, -3.0)
        ));
        assert!(!is_target_framed(
            origin,
            -Vec3::Z,
            Vec3::new(0.0, 0.0, -5.0)
        ));
    }

    #[test]
    fn briefing_completion_transitions_from_sms_notification_to_gameplay() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::IntroSmsCutscene)
            .insert_resource(IntroJourney {
                elapsed: 24.0,
                arrived: true,
                ..default()
            })
            .insert_resource(PhoneState {
                cutscene_step: INTRO_DIALOGUE_LINES.len(),
                ..default()
            })
            .insert_resource(MissionState::default())
            .insert_resource(PlayerControls {
                advance_just_pressed: true,
                ..default()
            })
            .add_systems(Update, update_cutscene_and_phone_input);

        app.update();

        assert!(app.world().resource::<IntroJourney>().briefing_complete);
        assert!(app.world().resource::<IntroJourney>().departure_finished);
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);
        assert!(!app.world().resource::<PhoneState>().is_open);
    }
}
