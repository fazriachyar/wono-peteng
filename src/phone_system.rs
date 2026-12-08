use crate::textures::GameMaterials;
use crate::world_ch1::GeneratorInteractable;
use crate::{GamePhase, MissionState};
use bevy::prelude::*;

pub struct PhonePlugin;

impl Plugin for PhonePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PhoneState>()
            .add_systems(Startup, setup_phone_hud)
            .add_systems(
                Update,
                (
                    update_cutscene_and_phone_input,
                    render_3d_phone_screen_texture,
                    sync_hud_overlay,
                ),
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
        }
    }
}

const INTRO_SMS_LINES: [&str; 4] = [
    "Pak Hendra: Bima, kamu sudah tiba di Pos Sektor IV Wono Peteng?",
    "Pak Hendra: Jalur listrik utama putus tertimpa pohon tumbang di lereng timur.",
    "Pak Hendra: Masuk ke rumah dinas, tembus ke halaman belakang, nyalakan genset cadangan.",
    "Pak Hendra: Foto genset yang menyala lewat HP ini lalu kirim ke saya. Hati-hati kabut turun.",
];

#[derive(Component)]
struct HudTopBarText;

#[derive(Component)]
struct HudPhoneReaderPanel;

#[derive(Component)]
struct HudPhoneReaderText;

#[derive(Component)]
struct HudCrosshair;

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
}

fn play_phone_sfx(commands: &mut Commands, asset_server: &AssetServer, rel_path: &'static str) {
    commands.spawn((
        AudioPlayer::new(asset_server.load(rel_path)),
        PlaybackSettings::DESPAWN,
    ));
}

fn update_cutscene_and_phone_input(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut phase: ResMut<GamePhase>,
    mut phone: ResMut<PhoneState>,
    mut mission: ResMut<MissionState>,
    cam_q: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: Query<&GlobalTransform, With<GeneratorInteractable>>,
) {
    let dt = time.delta_secs();

    if *phase == GamePhase::IntroSmsCutscene {
        phone.cutscene_timer += dt;
        let advance = keys.just_pressed(KeyCode::Space)
            || keys.just_pressed(KeyCode::Enter)
            || mouse.just_pressed(MouseButton::Left);

        if phone.cutscene_step < INTRO_SMS_LINES.len() && (phone.cutscene_timer >= 2.2 || advance) {
            phone.cutscene_timer = 0.0;
            phone.cutscene_step += 1;
            phone.dirty_screen = true;
            play_phone_sfx(&mut commands, &asset_server, "audio/sms_ringtone.wav");
        } else if phone.cutscene_step >= INTRO_SMS_LINES.len()
            && (keys.just_pressed(KeyCode::Enter)
                || keys.just_pressed(KeyCode::Space)
                || mouse.just_pressed(MouseButton::Left)
                || keys.just_pressed(KeyCode::KeyH))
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

    if keys.just_pressed(KeyCode::KeyH) || keys.just_pressed(KeyCode::Tab) {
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

    if keys.just_pressed(KeyCode::KeyC) {
        if phone.is_open && phone.active_tab == PhoneTab::Camera {
            try_snap_evidence_photo(&mut commands, &asset_server, &mut phone, &mut mission);
        } else {
            phone.is_open = true;
            phone.active_tab = PhoneTab::Camera;
            phone.dirty_screen = true;
        }
    }

    if phone.is_open && phone.active_tab == PhoneTab::Camera {
        let mut locked = false;
        if let (Ok(cam_gt), Ok(gen_gt)) = (cam_q.get_single(), genset_q.get_single()) {
            let cam_pos = cam_gt.translation();
            let forward = cam_gt.forward().as_vec3();
            let to_gen = (gen_gt.translation() + Vec3::Y * 0.45) - cam_pos;
            let dist = to_gen.length();
            if dist < 4.5 && to_gen.normalize().dot(forward) > 0.78 {
                locked = true;
            }
        }
        if locked != phone.camera_target_locked {
            phone.camera_target_locked = locked;
            phone.dirty_screen = true;
        }

        if mouse.just_pressed(MouseButton::Left) {
            try_snap_evidence_photo(&mut commands, &asset_server, &mut phone, &mut mission);
        }
    }

    if phone.is_open
        && mission.generator_photographed
        && !mission.report_sent
        && keys.just_pressed(KeyCode::Enter)
    {
        mission.report_sent = true;
        mission.status_hint =
            "Laporan terkirim! Pak Hendra: 'Bagus Bima, siaga di pos sampai patroli pagi.'"
                .to_string();
        phone.active_tab = PhoneTab::Sms;
        phone.dirty_screen = true;
        play_phone_sfx(&mut commands, &asset_server, "audio/sms_ringtone.wav");
        *phase = GamePhase::ChapterComplete;
    }
}

fn try_snap_evidence_photo(
    commands: &mut Commands,
    asset_server: &AssetServer,
    phone: &mut PhoneState,
    mission: &mut MissionState,
) {
    if !phone.camera_target_locked {
        mission.status_hint =
            "Arahkan kamera HP tepat ke arah genset di halaman belakang.".to_string();
        return;
    }
    if !mission.generator_running {
        mission.status_hint =
            "Genset masih mati! Tekan [E] pada genset untuk menyalakannya dulu sebelum difoto."
                .to_string();
        return;
    }
    play_phone_sfx(commands, asset_server, "audio/camera_shutter.wav");
    mission.generator_photographed = true;
    mission.status_hint =
        "Foto bukti genset menyala tersimpan! Tekan [Enter] untuk kirim laporan ke Pak Hendra."
            .to_string();
    phone.dirty_screen = true;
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

    for bar in 0..4 {
        let bx = 205 + bar * 9;
        let bh = 6 + bar * 3;
        let col = if bar < 2 { [90, 220, 130] } else { [45, 70, 55] };
        fill_rect(data, w, h, bx, 24 - bh, 5, bh, col);
    }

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
            if mission.report_sent {
                fill_rect(data, w, h, 44, 354, 196, 56, [34, 92, 58]);
                fill_rect(data, w, h, 56, 372, 165, 7, [200, 255, 210]);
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
            let frame_col = if phone.camera_target_locked && mission.generator_running {
                [70, 245, 120]
            } else if phone.camera_target_locked {
                [240, 195, 65]
            } else {
                [180, 195, 185]
            };
            fill_rect(data, w, h, 22, 56, 212, 4, frame_col);
            fill_rect(data, w, h, 22, 340, 212, 4, frame_col);
            fill_rect(data, w, h, 22, 56, 4, 288, frame_col);
            fill_rect(data, w, h, 230, 56, 4, 288, frame_col);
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
    mut panel_q: Query<&mut Visibility, With<HudPhoneReaderPanel>>,
    mut reader_q: Query<&mut Text, (With<HudPhoneReaderText>, Without<HudTopBarText>)>,
) {
    if let Ok(mut top_text) = top_q.get_single_mut() {
        let phase_tag = match *phase {
            GamePhase::IntroSmsCutscene => "CUTSCENE SMS",
            GamePhase::Playing => "PATROLI MALAM",
            GamePhase::ChapterComplete => "CHAPTER 1 SELESAI",
        };
        top_text.0 = format!(
            "[{}] {}
Kontrol: [WASD] Jalan | [E] Interaksi | [F] Senter | [H] HP/Tugas | [C] Kamera HP",
            phase_tag, mission.status_hint
        );
    }

    let show_reader = *phase == GamePhase::IntroSmsCutscene
        || *phase == GamePhase::ChapterComplete
        || phone.is_open;

    if let Ok(mut vis) = panel_q.get_single_mut() {
        *vis = if show_reader {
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
            let mut msg = String::from("HP BIMA — PESAN MASUK (PAK HENDRA)
----------------------------------------
");
            for line in &INTRO_SMS_LINES[..count] {
                msg.push_str(line);
                msg.push_str("

");
            }
            if count < INTRO_SMS_LINES.len() {
                msg.push_str("[Tekan SPASI untuk lanjut membaca...]");
            } else {
                msg.push_str("[Tekan ENTER atau H untuk menurunkan HP & mulai tugas]");
            }
            body_text.0 = msg;
            return;
        }

        if *phase == GamePhase::ChapterComplete {
            body_text.0 = "HP BIMA — LAPORAN TERKIRIM
----------------------------------------
[FOTO BUKTI TERKIRIM KE PAK HENDRA]

Pak Hendra: \"Foto diterima, Bima. Genset sudah aman. Tetap waspada di dalam pos, jangan keluar jauh ke bukit kabut malam ini.\"

=== CHAPTER 1 SELESAI ===".to_string();
            return;
        }

        body_text.0 = match phone.active_tab {
            PhoneTab::Sms => {
                let mut msg = String::from("HP BIMA — SMS PAK HENDRA  ([H] Tutup | [C] Kamera)
----------------------------------------
");
                for line in &INTRO_SMS_LINES {
                    msg.push_str(line);
                    msg.push('\n');
                }
                msg
            }
            PhoneTab::Objective => format!(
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
                if mission.generator_photographed { "x" } else { " " },
                if mission.report_sent { "x" } else { " " },
            ),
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
                format!(
                    "HP BIMA — KAMERA BUKTI LAPANGAN
----------------------------------------
Status Bidikan: {}

[C] / Klik Kiri: Jepret Foto | [Enter]: Kirim | [H]: Tutup",
                    target_status
                )
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;

    #[test]
    fn left_click_starts_game_after_final_intro_message() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .insert_resource(GamePhase::IntroSmsCutscene)
            .insert_resource(PhoneState {
                cutscene_step: INTRO_SMS_LINES.len(),
                ..default()
            })
            .insert_resource(MissionState::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, update_cutscene_and_phone_input);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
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
