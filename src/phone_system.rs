use crate::assets::GameAssets;
use crate::audio::spawn_audio;
use crate::player::{PlayerControls, PlayerInputSet};
use crate::textures::GameMaterials;
use crate::world_ch1::GeneratorInteractable;
use crate::{GamePhase, MissionState};
use bevy::prelude::*;

pub struct PhonePlugin;

impl Plugin for PhonePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameAssets>()
            .init_resource::<PhoneState>()
            .add_systems(Startup, setup_phone_hud)
            .add_systems(
                Update,
                (
                    update_cutscene_and_phone_input,
                    render_3d_phone_screen_texture,
                    sync_hud_overlay,
                )
                    .chain()
                    .after(PlayerInputSet),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneTab {
    Sms,
    Objective,
    Camera,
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
    pending_report_reply: bool,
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
            is_open: true,
            active_tab: PhoneTab::Sms,
            cutscene_step: 1,
            cutscene_timer: 0.0,
            camera_target_locked: false,
            dirty_screen: true,
            typing_active: false,
            typing_elapsed: 0.0,
            typing_duration: 0.0,
            pending_report_reply: false,
            signal_bars: 2,
            signal_timer: 0.0,
            signal_phase: 0.0,
            battery: 1.0,
            sms_effect_timer: 0.0,
            camera_flash_timer: 0.0,
        }
    }
}

const INTRO_SMS_LINES: [&str; 4] = [
    "Pak Hendra: Bima, kamu sudah tiba di Pos Sektor IV Wono Peteng?",
    "Pak Hendra: Jalur listrik utama putus tertimpa pohon tumbang di lereng timur.",
    "Pak Hendra: Masuk ke rumah dinas, tembus ke halaman belakang, nyalakan genset cadangan.",
    "Pak Hendra: Foto genset yang menyala lewat HP ini lalu kirim ke saya. Hati-hati kabut turun.",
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

fn setup_phone_hud(mut commands: Commands) {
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
    mut phase: ResMut<GamePhase>,
    mut phone: ResMut<PhoneState>,
    mut mission: ResMut<MissionState>,
    cam_q: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: Query<&GlobalTransform, With<GeneratorInteractable>>,
) {
    let dt = time.delta_secs();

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

    if phone.pending_report_reply {
        phone.typing_elapsed += dt;
        if phone.typing_elapsed >= phone.typing_duration {
            phone.pending_report_reply = false;
            phone.typing_active = false;
            phone.is_open = true;
            phone.active_tab = PhoneTab::Sms;
            phone.dirty_screen = true;
            mission.status_hint =
                "Pak Hendra: 'Foto diterima, Bima. Genset sudah aman. Tetap waspada di dalam pos.'"
                    .to_string();
            *phase = GamePhase::ChapterComplete;
            trigger_incoming_sms(&mut phone);
            play_phone_sfx(&mut commands, &assets, "sms_ringtone");
        }
    }

    if *phase == GamePhase::IntroSmsCutscene {
        if phone.typing_active {
            phone.typing_elapsed += dt;
            if phone.typing_elapsed >= phone.typing_duration {
                phone.typing_active = false;
                phone.typing_elapsed = 0.0;
                phone.cutscene_step = (phone.cutscene_step + 1).min(INTRO_SMS_LINES.len());
                phone.cutscene_timer = 0.0;
                phone.dirty_screen = true;
                trigger_incoming_sms(&mut phone);
                play_phone_sfx(&mut commands, &assets, "sms_ringtone");
            }
        } else if phone.cutscene_step < INTRO_SMS_LINES.len() {
            phone.cutscene_timer += dt;
            if phone.cutscene_timer >= 2.2 || controls.advance_just_pressed {
                phone.typing_active = true;
                phone.typing_elapsed = 0.0;
                phone.typing_duration = typing_duration(phone.cutscene_step);
                phone.dirty_screen = true;
            }
        } else if phone.cutscene_step >= INTRO_SMS_LINES.len()
            && (controls.advance_just_pressed || controls.phone_just_pressed)
        {
            *phase = GamePhase::Playing;
            phone.is_open = false;
            phone.dirty_screen = true;
            mission.status_hint =
                "Klik layar untuk kunci kamera. Dekati Pintu Utama lalu tekan [E].".to_string();
        }
        return;
    }

    if *phase != GamePhase::Playing {
        return;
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
        phone.pending_report_reply = true;
        phone.dirty_screen = true;
    }
}

fn typing_duration(message_index: usize) -> f32 {
    1.65 + (message_index % 4) as f32 * 0.35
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
            let count = phone.cutscene_step.min(INTRO_SMS_LINES.len());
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
            if mission.report_sent && !phone.pending_report_reply {
                fill_rect(data, w, h, 44, 386, 196, 48, [34, 92, 58]);
                fill_rect(data, w, h, 56, 402, 165, 7, [200, 255, 210]);
            }
        }
        PhoneTab::Objective => {
            fill_rect(data, w, h, 18, 52, 220, 28, [26, 62, 44]);
            let checks = [
                mission.entered_house,
                mission.inspected_logbook,
                mission.reached_backyard,
                mission.generator_running,
                mission.generator_photographed,
                mission.report_sent,
            ];
            for (i, done) in checks.iter().enumerate() {
                let y0 = 92 + i * 48;
                let box_col = if *done { [65, 225, 115] } else { [80, 95, 85] };
                fill_rect(data, w, h, 20, y0, 20, 20, box_col);
                fill_rect(data, w, h, 50, y0 + 5, 176, 8, [160, 210, 175]);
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
    mission: Res<MissionState>,
    mut top_q: Query<&mut Text, With<HudTopBarText>>,
    mut top_panel_q: Query<&mut Node, (With<HudTopBarPanel>, Without<HudPhoneReaderPanel>)>,
    mut panel_q: Query<
        (&mut Visibility, &mut Node),
        (
            With<HudPhoneReaderPanel>,
            Without<HudTopBarPanel>,
            Without<HudScreenFlash>,
        ),
    >,
    mut reader_q: Query<&mut Text, (With<HudPhoneReaderText>, Without<HudTopBarText>)>,
    mut flash_q: Query<
        (&mut BackgroundColor, &mut Visibility),
        (With<HudScreenFlash>, Without<HudPhoneReaderPanel>),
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
            GamePhase::IntroSmsCutscene => "CUTSCENE SMS",
            GamePhase::Playing => "PATROLI MALAM",
            GamePhase::ChapterComplete => "CHAPTER 1 SELESAI",
        };
        top_text.0 = format!(
            "[{}] {}\nSinyal: {}/2 | Baterai: {}%{}{}",
            phase_tag,
            mission.status_hint,
            phone.signal_bars,
            battery_percent,
            battery_warning,
            typing_notice
        );
        top_text.0.push_str(&format!("\n{}", CONTROL_HINT));
    }

    let show_reader = *phase == GamePhase::IntroSmsCutscene
        || *phase == GamePhase::ChapterComplete
        || phone.is_open;

    let elapsed = (0.32 - phone.sms_effect_timer).max(0.0);
    let shake_strength = if phone.sms_effect_timer > 0.0 {
        2.5 * (phone.sms_effect_timer / 0.32)
    } else {
        0.0
    };
    let shake_x = (elapsed * 92.0).sin() * shake_strength;
    let shake_y = (elapsed * 117.0).cos() * shake_strength;

    if let Ok(mut node) = top_panel_q.get_single_mut() {
        node.left = Val::Px(18.0 + shake_x);
        node.top = Val::Px(16.0 + shake_y);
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
            let count = phone.cutscene_step.min(INTRO_SMS_LINES.len());
            let mut msg = String::from(
                "HP BIMA — PESAN MASUK (PAK HENDRA)
----------------------------------------
",
            );
            for line in &INTRO_SMS_LINES[..count] {
                msg.push_str(line);

                msg.push_str(
                    "

",
                );
            }
            if phone.typing_active {
                msg.push_str("Pak Hendra sedang mengetik");
                msg.push_str(typing_dots(phone.typing_elapsed));
            } else if count < INTRO_SMS_LINES.len() {
                msg.push_str("[Menunggu pesan berikutnya... Tekan SPASI untuk meminta balasan]");
            } else {
                msg.push_str("[Tekan ENTER atau H untuk menurunkan HP & mulai tugas]");
            }
            append_phone_status(&mut msg, &phone, battery_percent, battery_warning);
            body_text.0 = msg;
            return;
        }

        if *phase == GamePhase::ChapterComplete {
            let mut msg = "HP BIMA — LAPORAN TERKIRIM
----------------------------------------
[FOTO BUKTI TERKIRIM KE PAK HENDRA]

Pak Hendra: \"Foto diterima, Bima. Genset sudah aman. Tetap waspada di dalam pos, jangan keluar jauh ke bukit kabut malam ini.\"

=== CHAPTER 1 SELESAI ===".to_string();
            append_phone_status(&mut msg, &phone, battery_percent, battery_warning);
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
                for line in &INTRO_SMS_LINES {
                    msg.push_str(line);
                    msg.push('\n');
                }
                if mission.report_sent {
                    msg.push_str("\nBima: Foto genset sudah saya kirim, Pak.\n");
                }
                if phone.typing_active {
                    msg.push_str("\nPak Hendra sedang mengetik");
                    msg.push_str(typing_dots(phone.typing_elapsed));
                    msg.push('\n');
                } else if *phase == GamePhase::ChapterComplete {
                    msg.push_str("\nPak Hendra: Foto diterima, Bima. Tetap waspada.\n");
                }
                append_phone_status(&mut msg, &phone, battery_percent, battery_warning);
                msg
            }
            PhoneTab::Objective => {
                let mut msg = format!(
                    "HP BIMA — DAFTAR TUGAS SHIFT MALAM
----------------------------------------
[{}] Masuk ke rumah dinas
[{}] Periksa buku log patroli (opsional)
[{}] Menuju halaman belakang
[{}] Nyalakan genset cadangan ([E])
[{}] Foto bukti genset menyala ([C])
[{}] Kirim laporan ke Pak Hendra ([Enter])

[H] Tutup HP | [C] Buka Kamera",
                    if mission.entered_house { "x" } else { " " },
                    if mission.inspected_logbook { "x" } else { " " },
                    if mission.reached_backyard { "x" } else { " " },
                    if mission.generator_running { "x" } else { " " },
                    if mission.generator_photographed {
                        "x"
                    } else {
                        " "
                    },
                    if mission.report_sent { "x" } else { " " },
                );
                append_phone_status(&mut msg, &phone, battery_percent, battery_warning);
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
01:42 WIB | REC [ON] | {}
Status Bidikan: {}

[C] / Klik Kiri: Jepret Foto | [Enter]: Kirim | [H]: Tutup
{}{}",
                    flash_status, target_status, battery_warning, typing_notice
                )
            }
        };
    }
}

fn append_phone_status(msg: &mut String, phone: &PhoneState, battery_percent: u8, warning: &str) {
    msg.push_str(&format!(
        "\n\nSinyal: {}/2 bar | Baterai: {}%{}",
        phone.signal_bars, battery_percent, warning
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;

    #[test]
    fn incoming_message_waits_for_a_typing_delay() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::IntroSmsCutscene)
            .insert_resource(PhoneState::default())
            .insert_resource(MissionState::default())
            .insert_resource(PlayerControls {
                advance_just_pressed: true,
                ..default()
            })
            .add_systems(Update, update_cutscene_and_phone_input);

        app.update();

        let phone = app.world().resource::<PhoneState>();
        assert_eq!(phone.cutscene_step, 1);
        assert!(phone.typing_active);
        assert!((1.5..=3.0).contains(&phone.typing_duration));
    }

    #[test]
    fn hud_overlay_queries_are_disjoint() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GamePhase::Playing)
            .insert_resource(PhoneState::default())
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
    fn advance_input_starts_game_after_final_intro_message() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .insert_resource(GameAssets::empty())
            .insert_resource(GamePhase::IntroSmsCutscene)
            .insert_resource(PhoneState {
                cutscene_step: INTRO_SMS_LINES.len(),
                ..default()
            })
            .insert_resource(MissionState::default())
            .insert_resource(PlayerControls {
                advance_just_pressed: true,
                ..default()
            })
            .add_systems(Update, update_cutscene_and_phone_input);

        app.update();

        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);
        assert!(!app.world().resource::<PhoneState>().is_open);
        assert!(app
            .world()
            .resource::<MissionState>()
            .status_hint
            .contains("Pintu Utama"));
    }
}
