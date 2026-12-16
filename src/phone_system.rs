use crate::assets::GameAssets;
use crate::audio::spawn_audio;
use crate::player::{
    ContextualTarget, IntroJourney, PlayerControls, PlayerInputSet, PlayerRoot, StaminaState,
};
use crate::textures::GameMaterials;
use crate::world_ch1::{GeneratorInteractable, LoggingStumpInteractable, NightAnomalyTarget};
use crate::{
    ActiveWorld, Ch2MissionState, ChapterObjective, DayNightCycle, GamePaused, GamePhase,
    InvItemKind, InventoryState, MissionState,
};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::ui_widgets::Button;
use std::collections::HashSet;

pub struct PhonePlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PhoneUpdateSet {
    Buttons,
    Input,
    Render,
}

impl Plugin for PhonePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameAssets>()
            .init_resource::<PhoneState>()
            .init_resource::<IntroJourney>()
            .init_resource::<QuestInfoBanner>()
            .add_systems(Update, setup_phone_hud.run_if(crate::game_has_started))
            .configure_sets(
                Update,
                (
                    PhoneUpdateSet::Buttons,
                    PhoneUpdateSet::Input,
                    PhoneUpdateSet::Render,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                handle_phone_ui_buttons.run_if(crate::game_has_started),
            )
            .add_systems(
                Update,
                update_cutscene_and_phone_input
                    .in_set(PhoneUpdateSet::Input)
                    .after(PlayerInputSet)
                    .run_if(crate::game_has_started),
            )
            .add_systems(
                Update,
                render_3d_phone_screen_texture
                    .in_set(PhoneUpdateSet::Render)
                    .run_if(crate::game_has_started),
            )
            .add_systems(
                Update,
                (
                    sync_hud_overlay.after(render_3d_phone_screen_texture),
                    sync_hunger_and_inventory_hud.after(sync_hud_overlay),
                ),
            )
            .add_systems(
                Update,
                (
                    sync_quest_panel_collapse,
                    update_quest_info_banner,
                    handle_phone_chat_scroll,
                )
                    .chain()
                    .after(render_3d_phone_screen_texture)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraTargetKind {
    Generator,
    LoggingStump,
    NightAnomaly,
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
                "Foto genset diterima, Bim. Sebelum menarik kabel, ikuti instruksi Pos Pusat: periksa empat patok batas dan foto bukti pembalakan liar di Patok 3 lewat kamera HP."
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
                "Pak Hendra: periksa 4 patok batas dan foto bukti pembalakan liar di Patok 3."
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
    day_shift_reported: bool,
    night_anomaly_photographed: bool,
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
            day_shift_reported: mission.day_shift_reported,
            night_anomaly_photographed: mission.night_anomaly_photographed,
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
    pub camera_target_kind: Option<CameraTargetKind>,
    pub unread_messages: u32,
    pub dirty_screen: bool,
    pub quest_collapsed: bool,
    pub scroll_to_bottom: bool,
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
            camera_target_kind: None,
            unread_messages: 0,
            dirty_screen: true,
            quest_collapsed: true,
            scroll_to_bottom: true,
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
    "Selamat datang di Sektor 4, Bima. Saya Pak Hendra, koordinator lapangan Polhut. Maaf baru sempat mengabari lewat HP.",
    "Mulai tugas hari ini kamu menggantikan Pak Darma yang hilang tanpa kabar minggu lalu, jadi tetap waspada selama di lapangan.",
    "Dari pinggir jalan aspal ini, ikuti jalan tanah lurus ke depan menuju posko. Cek 4 patok batas dan foto bukti tebangan liar di Patok 3.",
    "Jangan lupa kirim laporan sore lewat HP sebelum istirahat. Kalau malam listrik padam, nyalakan genset di belakang pos dan cek Radio HT.",
    "Jalur kabel ke tiga gubuk pantau juga sering bermasalah. Nanti sambungkan kabel cadangannya dari genset kalau dibutuhkan.",
    "Jaga kondisi ya, Bim. Kalau dengar suara memanggil dari balik pohon saat malam, abaikan saja—jangan pernah disahuti.",
];

#[derive(Component)]
struct HudTopBarText;

#[derive(Resource)]
pub struct QuestInfoBanner {
    pub timer: Timer,
    pub last_text: String,
    pub secondary_timer: Timer,
    pub secondary_text: String,
}

impl Default for QuestInfoBanner {
    fn default() -> Self {
        let mut timer = Timer::from_seconds(4.5, TimerMode::Once);
        timer.set_elapsed(timer.duration());
        let mut secondary_timer = Timer::from_seconds(4.5, TimerMode::Once);
        secondary_timer.set_elapsed(secondary_timer.duration());
        Self {
            timer,
            last_text: String::new(),
            secondary_timer,
            secondary_text: String::new(),
        }
    }
}

#[derive(Component)]
struct HudTopBarPanel;

#[derive(Component)]
struct HudPauseButton;

#[derive(Component)]
struct HudQuestToggleButton;

#[derive(Component)]
struct QuestDropdownPanel;

#[derive(Component)]
struct QuestInfoBannerRoot;

#[derive(Component)]
struct QuestInfoBannerText;

#[derive(Component)]
struct QuestInfoBannerSecondaryRoot;

#[derive(Component)]
struct QuestInfoBannerSecondaryText;

#[derive(Component)]
struct HudClockBannerRoot;

#[derive(Component)]
struct HudClockBannerText;

#[derive(Component)]
struct HudHealthText;

#[derive(Component)]
struct HudHealthBarFill;

#[derive(Component)]
struct HudStaminaText;

#[derive(Component)]
struct HudStaminaBarFill;

#[derive(Component)]
struct HudHungerText;

#[derive(Component)]
struct HudHungerBarFill;

#[derive(Component)]
struct HudHotbarRoot;

#[derive(Component)]
struct HudInvButton(usize);

#[derive(Component)]
struct HudInvIcon(usize);

#[derive(Component)]
struct HudInvText(usize);

#[derive(Component)]
struct HudTopPromptRoot;

#[derive(Component)]
struct HudTopPromptText;

#[derive(Resource, Clone)]
struct InvItemIcons {
    flashlight: Handle<Image>,
    ration: Handle<Image>,
    safe_forage: Handle<Image>,
    toxic_forage: Handle<Image>,
    medkit: Handle<Image>,
    fuel: Handle<Image>,
}

fn build_pixel_icon(images: &mut Assets<Image>, draw: impl Fn(usize, usize) -> [u8; 4]) -> Handle<Image> {
    let mut data = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let idx = (y * 16 + x) * 4;
            let px = draw(x, y);
            data[idx..idx + 4].copy_from_slice(&px);
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: 16,
            height: 16,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::nearest();
    images.add(img)
}

#[derive(Component)]
struct HudPhoneBadgeButton;

#[derive(Component)]
struct HudPhoneBadgeText;

#[derive(Component)]
struct HudCrosshair;

#[derive(Component)]
struct HudScreenFlash;

#[derive(Component)]
struct PhoneScreenRoot;

#[derive(Component)]
struct PhoneStatusText;

#[derive(Component)]
struct PhoneBodyText;

#[derive(Component)]
struct PhoneSmsTabText;

#[derive(Component)]
struct PhoneActionButton;

#[derive(Component)]
struct PhoneActionButtonText;

#[derive(Component)]
struct CameraViewfinderRoot;

#[derive(Component)]
struct ViewfinderBracket;

#[derive(Component)]
struct ViewfinderMetaText;

#[derive(Component)]
struct ViewfinderStatusText;

#[derive(Component)]
struct PhoneScrollContainer;

#[derive(Component)]
struct QuestToggleBtnText;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PhoneUiAction {
    OpenPhone,
    OpenSms,
    OpenObjective,
    OpenCamera,
    ClosePhone,
    ContextAction,
    SnapPhoto,
    ScrollUp,
    ScrollDown,
    ToggleQuestPanel,
    PauseGame,
}

fn setup_phone_hud(
    mut commands: Commands,
    phase: Res<GamePhase>,
    mut images: ResMut<Assets<Image>>,
    mut hud_spawned: Local<bool>,
) {
    if phase.is_pregame() || *hud_spawned {
        return;
    }
    *hud_spawned = true;

    let icons = InvItemIcons {
        flashlight: build_pixel_icon(&mut images, |x, y| {
            let d = x as i32 + y as i32;
            let diff = (x as i32 - y as i32).abs();
            // Angled flashlight: yellow lens top-right, dark metallic handle bottom-left
            if (10..=13).contains(&x) && (2..=5).contains(&y) && d <= 16 {
                if x >= 11 && y <= 4 {
                    [255, 238, 120, 255]
                } else {
                    [196, 178, 86, 255]
                }
            } else if (3..=11).contains(&x) && (4..=12).contains(&y) && diff <= 2 && d >= 10 && d <= 20 {
                if (8..=10).contains(&x) && (5..=7).contains(&y) {
                    [150, 162, 172, 255]
                } else {
                    [58, 66, 74, 255]
                }
            } else {
                [0, 0, 0, 0]
            }
        }),
        ration: build_pixel_icon(&mut images, |x, y| {
            if (3..=12).contains(&x) && (4..=12).contains(&y) {
                if x == 3 || x == 12 || y == 4 || y == 12 {
                    [78, 56, 36, 255]
                } else if y == 7 {
                    [204, 168, 92, 255]
                } else {
                    [154, 118, 72, 255]
                }
            } else {
                [0, 0, 0, 0]
            }
        }),
        safe_forage: build_pixel_icon(&mut images, |x, y| {
            let dx = x as i32 - 8;
            let dy = y as i32 - 6;
            if y <= 8 && dx * dx + dy * dy <= 22 {
                [198, 146, 76, 255]
            } else if (6..=9).contains(&x) && (8..=13).contains(&y) {
                [226, 214, 186, 255]
            } else {
                [0, 0, 0, 0]
            }
        }),
        toxic_forage: build_pixel_icon(&mut images, |x, y| {
            let dx = x as i32 - 8;
            let dy = y as i32 - 6;
            if y <= 8 && dx * dx + dy * dy <= 22 {
                if (x == 6 && y == 5) || (x == 10 && y == 6) || (x == 8 && y == 3) {
                    [245, 240, 230, 255]
                } else {
                    [208, 36, 36, 255]
                }
            } else if (6..=9).contains(&x) && (8..=13).contains(&y) {
                [218, 206, 188, 255]
            } else {
                [0, 0, 0, 0]
            }
        }),
        medkit: build_pixel_icon(&mut images, |x, y| {
            if (2..=13).contains(&x) && (4..=13).contains(&y) {
                if ((7..=8).contains(&x) && (6..=11).contains(&y))
                    || ((5..=10).contains(&x) && (8..=9).contains(&y))
                {
                    [210, 34, 34, 255]
                } else if x == 2 || x == 13 || y == 4 || y == 13 {
                    [165, 175, 180, 255]
                } else {
                    [238, 242, 245, 255]
                }
            } else if (6..=9).contains(&x) && y == 3 {
                [140, 148, 154, 255]
            } else {
                [0, 0, 0, 0]
            }
        }),
        fuel: build_pixel_icon(&mut images, |x, y| {
            if (4..=12).contains(&x) && (4..=13).contains(&y) {
                if x == 4 || x == 12 || y == 4 || y == 13 {
                    [130, 26, 22, 255]
                } else if (6..=10).contains(&x) && (7..=10).contains(&y) && (x == y || x + y == 16) {
                    [235, 190, 70, 255]
                } else {
                    [204, 44, 34, 255]
                }
            } else if (5..=7).contains(&x) && (2..=3).contains(&y) {
                [220, 180, 56, 255]
            } else {
                [0, 0, 0, 0]
            }
        }),
    };
    commands.insert_resource(icons.clone());

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(16.0),
                top: Val::Px(28.0),
                width: Val::Px(138.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.05, 0.45)),
            BorderColor::all(Color::srgba(0.28, 0.36, 0.32, 0.40)),
            Pickable::IGNORE,
            HudTopBarPanel,
        ))
        .with_children(|p| {
            p.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Nyawa: 100/100"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.72, 0.72)),
                    Pickable::IGNORE,
                    HudHealthText,
                ));
                row.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(7.0),
                        border_radius: BorderRadius::all(Val::Px(3.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.20, 0.05, 0.05, 0.85)),
                    Pickable::IGNORE,
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(3.5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.68, 0.14, 0.14)),
                        Pickable::IGNORE,
                        HudHealthBarFill,
                    ));
                });
            });

            p.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Napas: 100%"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.76, 0.94, 0.88)),
                    Pickable::IGNORE,
                    HudStaminaText,
                ));
                row.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(7.0),
                        border_radius: BorderRadius::all(Val::Px(3.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.12, 0.13, 0.85)),
                    Pickable::IGNORE,
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(3.5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.24, 0.78, 0.66)),
                        Pickable::IGNORE,
                        HudStaminaBarFill,
                    ));
                });
            });

            p.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("Lapar: 100%"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.86, 0.66)),
                    Pickable::IGNORE,
                    HudHungerText,
                ));
                row.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(7.0),
                        border_radius: BorderRadius::all(Val::Px(3.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.10, 0.05, 0.85)),
                    Pickable::IGNORE,
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(3.5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.86, 0.60, 0.22)),
                        Pickable::IGNORE,
                        HudHungerBarFill,
                    ));
                });
            });

        });

    // Stack vertikal di atas tengah: Prompt interaksi + notifikasi quest (stack ke bawah, tidak bertumpuk)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(64.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|stack| {
            stack
                .spawn((
                    Node {
                        display: Display::None,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                    Visibility::Hidden,
                    HudTopPromptRoot,
                ))
                .with_children(|wrap| {
                    wrap.spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.03, 0.76)),
                        BorderColor::all(Color::srgba(0.45, 0.72, 0.54, 0.72)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        pill.spawn((
                            Text::new(""),
                            TextFont {
                                font_size: FontSize::Px(13.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.92, 0.97, 0.91)),
                            Pickable::IGNORE,
                            HudTopPromptText,
                        ));
                    });
                });

            stack
                .spawn((
                    Node {
                        display: Display::None,
                        width: Val::Percent(68.0),
                        max_width: Val::Px(440.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::FlexStart,
                        ..default()
                    },
                    Pickable::IGNORE,
                    Visibility::Hidden,
                    QuestInfoBannerRoot,
                ))
                .with_children(|wrap| {
                    wrap.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.04, 0.78)),
                        BorderColor::all(Color::srgba(0.32, 0.56, 0.44, 0.65)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        pill.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                ..default()
                            },
                            Text::new(""),
                            TextFont {
                                font_size: FontSize::Px(12.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.92, 0.96, 0.91)),
                            TextLayout::justify(Justify::Center),
                            Pickable::IGNORE,
                            QuestInfoBannerText,
                        ));
                    });
                });

            stack
                .spawn((
                    Node {
                        display: Display::None,
                        width: Val::Percent(68.0),
                        max_width: Val::Px(440.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::FlexStart,
                        ..default()
                    },
                    Pickable::IGNORE,
                    Visibility::Hidden,
                    QuestInfoBannerSecondaryRoot,
                ))
                .with_children(|wrap| {
                    wrap.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.04, 0.72)),
                        BorderColor::all(Color::srgba(0.28, 0.48, 0.38, 0.55)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        pill.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                ..default()
                            },
                            Text::new(""),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.84, 0.90, 0.85)),
                            TextLayout::justify(Justify::Center),
                            Pickable::IGNORE,
                            QuestInfoBannerSecondaryText,
                        ));
                    });
                });
        });

    // Hotbar Inventory 4 slot ala Minecraft di tengah bawah (awalnya kotak kosong)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
            HudHotbarRoot,
        ))
        .with_children(|wrap| {
            wrap.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.03, 0.03, 0.62)),
                BorderColor::all(Color::srgba(0.30, 0.40, 0.35, 0.55)),
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                for slot in 0..5usize {
                    let is_flashlight_slot = slot == 0;
                    bar.spawn((
                        Button,
                        Interaction::None,
                        Node {
                            width: Val::Px(52.0),
                            height: Val::Px(52.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.07, 0.07, 0.72)),
                        BorderColor::all(Color::srgba(0.36, 0.44, 0.40, 0.60)),
                        HudInvButton(slot),
                    ))
                    .with_children(|cell| {
                        cell.spawn((
                            Text::new(format!("{}", slot + 1)),
                            TextFont {
                                font_size: FontSize::Px(9.5),
                                ..default()
                            },
                            TextColor(Color::srgba(0.68, 0.76, 0.72, 0.50)),
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(2.0),
                                left: Val::Px(4.0),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                        cell.spawn((
                            ImageNode::new(if is_flashlight_slot {
                                icons.flashlight.clone()
                            } else {
                                icons.ration.clone()
                            }),
                            Node {
                                width: Val::Px(34.0),
                                height: Val::Px(34.0),
                                ..default()
                            },
                            if is_flashlight_slot {
                                Visibility::Inherited
                            } else {
                                Visibility::Hidden
                            },
                            Pickable::IGNORE,
                            HudInvIcon(slot),
                        ));
                        cell.spawn((
                            Text::new(if is_flashlight_slot { "OFF" } else { "" }),
                            TextFont {
                                font_size: FontSize::Px(11.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.96, 0.98, 0.94)),
                            Node {
                                position_type: PositionType::Absolute,
                                bottom: Val::Px(2.0),
                                right: Val::Px(4.0),
                                ..default()
                            },
                            Pickable::IGNORE,
                            HudInvText(slot),
                        ));
                    });
                }
            });
        });

    commands
        .spawn((
            Button,
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(28.0),
                right: Val::Px(16.0),
                width: Val::Px(38.0),
                height: Val::Px(38.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.07, 0.06, 0.82)),
            BorderColor::all(Color::srgba(0.36, 0.56, 0.44, 0.78)),
            Pickable::default(),
            HudPauseButton,
            PhoneUiAction::PauseGame,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new("||"),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.96, 0.93)),
                Pickable::IGNORE,
            ));
        });

    commands
        .spawn((
            Button,
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(74.0),
                right: Val::Px(16.0),
                height: Val::Px(32.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.08, 0.06, 0.82)),
            BorderColor::all(Color::srgba(0.36, 0.64, 0.46, 0.80)),
            Pickable::default(),
            HudQuestToggleButton,
            PhoneUiAction::ToggleQuestPanel,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new("Quest 0/4"),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgb(0.86, 0.95, 0.88)),
                Pickable::IGNORE,
                QuestToggleBtnText,
            ));
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(112.0),
                right: Val::Px(16.0),
                width: Val::Px(265.0),
                max_width: Val::Percent(68.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.04, 0.86)),
            BorderColor::all(Color::srgba(0.32, 0.56, 0.44, 0.72)),
            Visibility::Hidden,
            Pickable::IGNORE,
            QuestDropdownPanel,
        ))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    width: Val::Percent(100.0),
                    ..default()
                },
                Text::new("WONO PETENG — CHAPTER 1"),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.86, 0.92, 0.87)),
                Pickable::IGNORE,
                HudTopBarText,
            ));
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(28.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            Pickable::IGNORE,
            Visibility::Hidden,
            HudClockBannerRoot,
        ))
        .with_children(|wrap| {
            wrap.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.04, 0.04, 0.62)),
                BorderColor::all(Color::srgba(0.32, 0.56, 0.44, 0.55)),
                Pickable::IGNORE,
            ))
            .with_children(|pill| {
                pill.spawn((
                    Text::new("DAY 1  •  08:00"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.90, 0.96, 0.90)),
                    Pickable::IGNORE,
                    HudClockBannerText,
                ));
            });
        });

    let badge_right = 62.0_f32;

    commands
        .spawn((
            Button,
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(badge_right),
                top: Val::Px(28.0),
                min_width: Val::Px(44.0),
                min_height: Val::Px(44.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.5)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.08, 0.06, 0.86)),
            BorderColor::all(Color::srgba(0.32, 0.68, 0.45, 0.85)),
            Pickable::default(),
            HudPhoneBadgeButton,
            PhoneUiAction::OpenPhone,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("HP BIMA [H]"),
                TextFont {
                    font_size: FontSize::Px(13.5),
                    ..default()
                },
                TextColor(Color::srgb(0.86, 0.96, 0.88)),
                Pickable::IGNORE,
                HudPhoneBadgeText,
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
            border_radius: BorderRadius::all(Val::Px(3.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.9, 0.95, 0.9, 0.65)),
        Pickable::IGNORE,
        HudCrosshair,
    ));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                width: Val::Px(420.0),
                max_width: Val::Percent(92.0),
                height: Val::Px(520.0),
                max_height: Val::Percent(88.0),
                margin: UiRect {
                    left: Val::Px(-210.0),
                    top: Val::Px(-260.0),
                    ..default()
                },
                padding: UiRect::all(Val::Px(14.0)),
                border: UiRect::all(Val::Px(2.5)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border_radius: BorderRadius::all(Val::Px(18.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.04, 0.95)),
            BorderColor::all(Color::srgba(0.32, 0.70, 0.46, 0.88)),
            Visibility::Hidden,
            Pickable::IGNORE,
            PhoneScreenRoot,
        ))
        .with_children(|phone_ui| {
            phone_ui
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.07, 0.12, 0.09, 0.95)),
                    Pickable::IGNORE,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        Text::new("SEKTOR IV | SINYAL 2/2 | BATERAI 100%"),
                        TextFont {
                            font_size: FontSize::Px(12.5),
                            ..default()
                        },
                        TextColor(Color::srgb(0.75, 0.94, 0.80)),
                        Pickable::IGNORE,
                        PhoneStatusText,
                    ));
                });

            phone_ui
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(6.0),
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|tabs| {
                    spawn_phone_tab_button(tabs, "Pesan", PhoneUiAction::OpenSms, true);
                    spawn_phone_tab_button(tabs, "Tugas", PhoneUiAction::OpenObjective, false);
                    spawn_phone_tab_button(tabs, "Kamera", PhoneUiAction::OpenCamera, false);
                    spawn_phone_tab_button(tabs, "Tutup", PhoneUiAction::ClosePhone, false);
                });

            phone_ui
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        min_height: Val::Px(0.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    ScrollPosition::default(),
                    PhoneScrollContainer,
                    BackgroundColor(Color::srgba(0.05, 0.09, 0.07, 0.92)),
                    BorderColor::all(Color::srgba(0.22, 0.44, 0.30, 0.65)),
                    Pickable::IGNORE,
                ))
                .with_children(|body| {
                    body.spawn((
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(Color::srgb(0.88, 0.97, 0.90)),
                        Pickable::IGNORE,
                        PhoneBodyText,
                    ));
                });

            phone_ui
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(8.0),
                        justify_content: JustifyContent::FlexEnd,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|scroll_bar| {
                    for (label, act) in [
                        ("^ Atas", PhoneUiAction::ScrollUp),
                        ("v Bawah", PhoneUiAction::ScrollDown),
                    ] {
                        scroll_bar
                            .spawn((
                                Button,
                                Interaction::None,
                                Node {
                                    min_width: Val::Px(44.0),
                                    min_height: Val::Px(44.0),
                                    padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.08, 0.14, 0.10, 0.92)),
                                BorderColor::all(Color::srgba(0.26, 0.52, 0.36, 0.72)),
                                Pickable::default(),
                                act,
                            ))
                            .with_children(|btn| {
                                btn.spawn((
                                    Text::new(label),
                                    TextFont {
                                        font_size: FontSize::Px(11.5),
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.80, 0.95, 0.85)),
                                    Pickable::IGNORE,
                                ));
                            });
                    }
                });

            phone_ui
                .spawn((
                    Button,
                    Interaction::None,
                    Node {
                        width: Val::Percent(100.0),
                        min_width: Val::Px(44.0),
                        min_height: Val::Px(44.0),
                        height: Val::Px(44.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.44, 0.24, 0.95)),
                    BorderColor::all(Color::srgba(0.45, 0.92, 0.60, 0.90)),
                    Visibility::Hidden,
                    Pickable::default(),
                    PhoneActionButton,
                    PhoneUiAction::ContextAction,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new("Lanjut"),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.95, 1.0, 0.96)),
                        Pickable::IGNORE,
                        PhoneActionButtonText,
                    ));
                });
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                ..default()
            },
            Visibility::Hidden,
            Pickable::IGNORE,
            CameraViewfinderRoot,
        ))
        .with_children(|vf| {
            vf.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(32.0),
                    top: Val::Px(96.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    column_gap: Val::Px(8.0),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.04, 0.04, 0.72)),
                Pickable::IGNORE,
            ))
            .with_children(|rec| {
                rec.spawn((
                    Node {
                        width: Val::Px(10.0),
                        height: Val::Px(10.0),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.94, 0.20, 0.18)),
                    Pickable::IGNORE,
                ));
                rec.spawn((
                    Text::new("REC  //  CAM-04 POLHUT"),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.96, 0.92, 0.90)),
                    Pickable::IGNORE,
                ));
            });

            vf.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(32.0),
                    top: Val::Px(96.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.04, 0.04, 0.72)),
                Pickable::IGNORE,
            ))
            .with_children(|meta| {
                meta.spawn((
                    Text::new("18:42 | X: 0.0 Z: 0.0 | FLASH: AUTO"),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.86, 0.96, 0.88)),
                    Pickable::IGNORE,
                    ViewfinderMetaText,
                ));
            });

            let bracket_color = BorderColor::all(Color::srgba(0.90, 0.96, 0.90, 0.85));
            spawn_focus_bracket(vf, true, true, bracket_color);
            spawn_focus_bracket(vf, false, true, bracket_color);
            spawn_focus_bracket(vf, true, false, bracket_color);
            spawn_focus_bracket(vf, false, false, bracket_color);

            vf.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    bottom: Val::Px(26.0),
                    width: Val::Px(480.0),
                    max_width: Val::Percent(90.0),
                    margin: UiRect {
                        left: Val::Px(-240.0),
                        ..default()
                    },
                    padding: UiRect::all(Val::Px(12.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.04, 0.03, 0.82)),
                BorderColor::all(Color::srgba(0.35, 0.72, 0.48, 0.65)),
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Text::new("Arahkan bidikan ke Genset, Tunggul Patok 3, atau Anomali Malam."),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.92, 0.98, 0.93)),
                    Pickable::IGNORE,
                    ViewfinderStatusText,
                ));
                bar.spawn((
                    Node {
                        column_gap: Val::Px(10.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((
                        Button,
                        Interaction::None,
                        Node {
                            min_width: Val::Px(44.0),
                            min_height: Val::Px(44.0),
                            padding: UiRect::axes(Val::Px(18.0), Val::Px(9.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.16, 0.50, 0.28, 0.95)),
                        BorderColor::all(Color::srgba(0.55, 0.96, 0.68, 0.95)),
                        Pickable::default(),
                        PhoneUiAction::SnapPhoto,
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("JEPRET FOTO [Klik/C]"),
                            TextFont {
                                font_size: FontSize::Px(13.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.98, 1.0, 0.98)),
                            Pickable::IGNORE,
                        ));
                    });

                    row.spawn((
                        Button,
                        Interaction::None,
                        Node {
                            min_width: Val::Px(44.0),
                            min_height: Val::Px(44.0),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.09, 0.14, 0.12, 0.92)),
                        BorderColor::all(Color::srgba(0.45, 0.65, 0.55, 0.75)),
                        Pickable::default(),
                        PhoneUiAction::OpenSms,
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("Chat HP"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.88, 0.96, 0.90)),
                            Pickable::IGNORE,
                        ));
                    });

                    row.spawn((
                        Button,
                        Interaction::None,
                        Node {
                            min_width: Val::Px(44.0),
                            min_height: Val::Px(44.0),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.18, 0.08, 0.08, 0.92)),
                        BorderColor::all(Color::srgba(0.70, 0.35, 0.35, 0.75)),
                        Pickable::default(),
                        PhoneUiAction::ClosePhone,
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("Tutup [H]"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.98, 0.88, 0.88)),
                            Pickable::IGNORE,
                        ));
                    });
                });
            });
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
        Pickable::IGNORE,
        HudScreenFlash,
    ));
}

fn spawn_phone_tab_button(
    parent: &mut ChildSpawnerCommands,
    label: &'static str,
    action: PhoneUiAction,
    is_sms_tab: bool,
) {
    let mut entity_cmds = parent.spawn((
        Button,
        Interaction::None,
        Node {
            flex_grow: 1.0,
            min_width: Val::Px(44.0),
            min_height: Val::Px(44.0),
            height: Val::Px(44.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.14, 0.11, 0.95)),
        BorderColor::all(Color::srgba(0.32, 0.58, 0.42, 0.75)),
        Pickable::default(),
        action,
    ));
    entity_cmds.with_children(|btn| {
        let mut text_cmds = btn.spawn((
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::srgb(0.90, 0.98, 0.92)),
            Pickable::IGNORE,
        ));
        if is_sms_tab {
            text_cmds.insert(PhoneSmsTabText);
        }
    });
}

fn spawn_focus_bracket(
    parent: &mut ChildSpawnerCommands,
    is_left: bool,
    is_top: bool,
    border_color: BorderColor,
) {
    let border = UiRect {
        left: if is_left { Val::Px(3.0) } else { Val::Px(0.0) },
        right: if !is_left { Val::Px(3.0) } else { Val::Px(0.0) },
        top: if is_top { Val::Px(3.0) } else { Val::Px(0.0) },
        bottom: if !is_top { Val::Px(3.0) } else { Val::Px(0.0) },
    };
    parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: if is_left {
                Val::Percent(32.0)
            } else {
                Val::Auto
            },
            right: if !is_left {
                Val::Percent(32.0)
            } else {
                Val::Auto
            },
            top: if is_top {
                Val::Percent(26.0)
            } else {
                Val::Auto
            },
            bottom: if !is_top {
                Val::Percent(28.0)
            } else {
                Val::Auto
            },
            width: Val::Px(34.0),
            height: Val::Px(34.0),
            border,
            ..default()
        },
        border_color,
        Pickable::IGNORE,
        ViewfinderBracket,
    ));
}

fn play_phone_sfx(commands: &mut Commands, assets: &GameAssets, cue: &'static str) {
    spawn_audio(commands, assets, cue, PlaybackSettings::DESPAWN, None);
}

#[allow(clippy::too_many_arguments)]
#[derive(SystemParam)]
struct PhoneUiSystemParams<'w, 's> {
    assets: Res<'w, GameAssets>,
    time: Res<'w, Time>,
    touch_ev: MessageReader<'w, 's, TouchInput>,
    controls: ResMut<'w, PlayerControls>,
    phase: ResMut<'w, GamePhase>,
    paused: ResMut<'w, GamePaused>,
    intro_journey: ResMut<'w, IntroJourney>,
    phone: ResMut<'w, PhoneState>,
    mission: ResMut<'w, MissionState>,
    cam_q: Query<'w, 's, &'static GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: Query<'w, 's, &'static GlobalTransform, With<GeneratorInteractable>>,
    stump_q: Query<'w, 's, &'static GlobalTransform, With<LoggingStumpInteractable>>,
    anomaly_q: Query<'w, 's, (&'static GlobalTransform, &'static Visibility), With<NightAnomalyTarget>>,
    scroll_q: Query<
        'w,
        's,
        (&'static mut ScrollPosition, &'static ComputedNode),
        (With<PhoneScrollContainer>, Without<PhoneBodyText>),
    >,
    body_computed_q: Query<
        'w,
        's,
        &'static ComputedNode,
        (With<PhoneBodyText>, Without<PhoneScrollContainer>),
    >,
    interactions: Query<
        'w,
        's,
        (
            Entity,
            &'static Interaction,
            &'static PhoneUiAction,
            &'static UiGlobalTransform,
            &'static ComputedNode,
            &'static InheritedVisibility,
        ),
    >,
}

fn handle_phone_ui_buttons(
    mut commands: Commands,
    mut ui: PhoneUiSystemParams,
    mut toggle_cooldown: Local<f32>,
) {
    *toggle_cooldown = (*toggle_cooldown - ui.time.delta_secs()).max(0.0);
    let touch_starts: Vec<Vec2> = ui.touch_ev
        .read()
        .filter(|ev| ev.phase == TouchPhase::Started)
        .map(|ev| ev.position)
        .collect();
    if ui.paused.0 {
        return;
    }
    let mut fired_entities = HashSet::new();
    for (entity, interaction, action, gt, computed, vis) in &ui.interactions {
        let inv_scale = computed.inverse_scale_factor();
        let center = gt.affine().translation * inv_scale;
        let half = computed.size() * 0.5 * inv_scale;
        let touch_pressed = vis.get()
            && touch_starts.iter().any(|p| {
                (p.x - center.x).abs() <= half.x + 14.0
                    && (p.y - center.y).abs() <= half.y + 14.0
            });
        let ui_pressed = vis.get() && *interaction == Interaction::Pressed;
        if !(touch_pressed || ui_pressed) || !fired_entities.insert(entity) {
            continue;
        }
        match action {
            PhoneUiAction::OpenPhone => {
                if *ui.phase == GamePhase::Playing && *toggle_cooldown <= 0.0 {
                    ui.phone.is_open = !ui.phone.is_open;
                    if ui.phone.is_open && ui.phone.active_tab == PhoneTab::Sms {
                        ui.phone.unread_messages = 0;
                    }
                    ui.phone.dirty_screen = true;
                    *toggle_cooldown = 0.22;
                    ui.controls.phone_just_pressed = false;
                    ui.controls.advance_just_pressed = false;
                }
            }
            PhoneUiAction::OpenSms => {
                ui.phone.is_open = true;
                ui.phone.active_tab = PhoneTab::Sms;
                ui.phone.unread_messages = 0;
                ui.phone.dirty_screen = true;
                *toggle_cooldown = 0.22;
                ui.controls.phone_just_pressed = false;
            }
            PhoneUiAction::OpenObjective => {
                ui.phone.is_open = true;
                ui.phone.active_tab = PhoneTab::Objective;
                ui.phone.dirty_screen = true;
                *toggle_cooldown = 0.22;
                ui.controls.phone_just_pressed = false;
            }
            PhoneUiAction::OpenCamera => {
                if *ui.phase == GamePhase::Playing {
                    ui.phone.is_open = true;
                    ui.phone.active_tab = PhoneTab::Camera;
                    ui.phone.dirty_screen = true;
                    *toggle_cooldown = 0.22;
                    ui.controls.phone_just_pressed = false;
                    ui.controls.camera_just_pressed = false;
                }
            }
            PhoneUiAction::ClosePhone => {
                if *toggle_cooldown > 0.0 {
                    continue;
                }
                if *ui.phase == GamePhase::IntroSmsCutscene && ui.intro_journey.arrived {
                    ui.intro_journey.briefing_complete = true;
                    ui.intro_journey.departure_finished = true;
                    *ui.phase = GamePhase::Playing;
                }
                ui.phone.is_open = false;
                ui.phone.dirty_screen = true;
                *toggle_cooldown = 0.22;
                ui.controls.phone_just_pressed = false;
                ui.controls.camera_just_pressed = false;
                ui.controls.submit_just_pressed = false;
                ui.controls.mouse_left_just_pressed = false;
                ui.controls.advance_just_pressed = false;
            }
            PhoneUiAction::ContextAction => {
                if *ui.phase == GamePhase::IntroSmsCutscene && ui.intro_journey.arrived {
                    ui.phone.cutscene_timer = 0.0;
                    if ui.phone.cutscene_step < INTRO_DIALOGUE_LINES.len() {
                        ui.phone.cutscene_step += 1;
                        ui.phone.dirty_screen = true;
                    } else {
                        ui.intro_journey.briefing_complete = true;
                        ui.intro_journey.departure_finished = true;
                        *ui.phase = GamePhase::Playing;
                        ui.phone.is_open = false;
                        ui.phone.unread_messages = 0;
                        ui.phone.dirty_screen = true;
                        ui.mission.status_hint =
                            "Briefing diterima! Ikuti jalan tanah di depan menuju Pos Sektor IV."
                                .to_string();
                    }
                } else if *ui.phase == GamePhase::Playing {
                    submit_pending_phone_report(
                        &mut commands,
                        &ui.assets,
                        &mut ui.phone,
                        &mut ui.mission,
                    );
                }
            }
            PhoneUiAction::SnapPhoto => {
                if *ui.phase == GamePhase::Playing && ui.phone.active_tab == PhoneTab::Camera {
                    try_snap_evidence_photo(
                        &mut commands,
                        &ui.assets,
                        &mut ui.phone,
                        &mut ui.mission,
                        &ui.cam_q,
                        &ui.genset_q,
                        &ui.stump_q,
                        &ui.anomaly_q,
                    );
                }
            }
            PhoneUiAction::ScrollUp => {
                if let Ok((mut scroll, computed)) = ui.scroll_q.single_mut() {
                    let content_h = ui.body_computed_q
                        .single()
                        .map_or(0.0, |c| c.size().y + 24.0);
                    let max_y = (content_h - computed.size().y).max(0.0);
                    scroll.0.y = (scroll.0.y - 96.0).clamp(0.0, max_y);
                    ui.phone.scroll_to_bottom = false;
                }
            }
            PhoneUiAction::ScrollDown => {
                if let Ok((mut scroll, computed)) = ui.scroll_q.single_mut() {
                    let content_h = ui.body_computed_q
                        .single()
                        .map_or(0.0, |c| c.size().y + 24.0);
                    let max_y = (content_h - computed.size().y).max(0.0);
                    scroll.0.y = (scroll.0.y + 96.0).clamp(0.0, max_y);
                    ui.phone.scroll_to_bottom = false;
                }
            }
            PhoneUiAction::ToggleQuestPanel => {
                ui.phone.quest_collapsed = !ui.phone.quest_collapsed;
            }
            PhoneUiAction::PauseGame => {
                ui.paused.0 = !ui.paused.0;
            }
        }
    }
}

fn sync_quest_panel_collapse(
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    phone: Res<PhoneState>,
    intro_journey: Res<IntroJourney>,
    mission: Res<MissionState>,
    _active_world: Option<Res<ActiveWorld>>,
    _ch2_mission: Option<Res<Ch2MissionState>>,
    cycle: Option<Res<DayNightCycle>>,
    mut dropdown_q: Query<(&mut Node, &mut Visibility), With<QuestDropdownPanel>>,
    mut toggle_q: Query<&mut Text, With<QuestToggleBtnText>>,
) {
    if let Ok(mut toggle_txt) = toggle_q.single_mut() {
        let is_day = cycle.as_ref().map_or(mission.is_daytime, |c| c.is_daytime());
        let (done, total) = if is_day {
            let count = usize::from(intro_journey.briefing_complete)
                + usize::from(mission.boundary_patrol_complete())
                + usize::from(mission.logging_evidence_reported)
                + usize::from(mission.day_shift_reported);
            (count, 4)
        } else {
            let count = usize::from(
                mission.generator_running
                    && mission.house_lights_on
                    && mission.radio_instructions_received,
            ) + usize::from(mission.powered_hut_count() == 3)
                + usize::from(
                    mission.archive_investigation_complete() && mission.kitchen_window_checked,
                );
            (count, 3)
        };
        toggle_txt.0 = format!("Quest {done}/{total}");
    }
    if let Ok((mut dd_node, mut dd_vis)) = dropdown_q.single_mut() {
        let show =
            *phase == GamePhase::Playing && !paused.0 && !phone.is_open && !phone.quest_collapsed;
        dd_node.display = if show { Display::Flex } else { Display::None };
        *dd_vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn update_quest_info_banner(
    time: Res<Time>,
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    phone: Res<PhoneState>,
    mission: Res<MissionState>,
    cycle: Option<Res<DayNightCycle>>,
    mut banner: ResMut<QuestInfoBanner>,
    mut root_q: Query<
        (&mut Visibility, &mut Node),
        (
            With<QuestInfoBannerRoot>,
            Without<HudClockBannerRoot>,
            Without<QuestInfoBannerSecondaryRoot>,
        ),
    >,
    mut text_q: Query<
        &mut Text,
        (
            With<QuestInfoBannerText>,
            Without<HudClockBannerText>,
            Without<QuestInfoBannerSecondaryText>,
        ),
    >,
    mut sec_root_q: Query<
        (&mut Visibility, &mut Node),
        (
            With<QuestInfoBannerSecondaryRoot>,
            Without<QuestInfoBannerRoot>,
            Without<HudClockBannerRoot>,
        ),
    >,
    mut sec_text_q: Query<
        &mut Text,
        (
            With<QuestInfoBannerSecondaryText>,
            Without<QuestInfoBannerText>,
            Without<HudClockBannerText>,
        ),
    >,
    mut clock_root_q: Query<
        &mut Visibility,
        (
            With<HudClockBannerRoot>,
            Without<QuestInfoBannerRoot>,
            Without<QuestInfoBannerSecondaryRoot>,
        ),
    >,
    mut clock_text_q: Query<
        &mut Text,
        (
            With<HudClockBannerText>,
            Without<QuestInfoBannerText>,
            Without<QuestInfoBannerSecondaryText>,
        ),
    >,
) {
    let show_clock = *phase == GamePhase::Playing && !paused.0 && !phone.is_open;
    if let Ok(mut c_vis) = clock_root_q.single_mut() {
        *c_vis = if show_clock {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if show_clock {
        if let Ok(mut c_txt) = clock_text_q.single_mut() {
            let day_num = cycle.as_ref().map_or(1, |c| c.day_number);
            let clock_str = cycle
                .as_ref()
                .map_or_else(|| mission.chapter_time_label(), |c| c.clock_label());
            c_txt.0 = format!("DAY {}  •  {}", day_num, clock_str);
        }
    }

    if phase.is_pregame() {
        if let Ok((mut vis, mut node)) = root_q.single_mut() {
            *vis = Visibility::Hidden;
            node.display = Display::None;
        }
        if let Ok((mut vis, mut node)) = sec_root_q.single_mut() {
            *vis = Visibility::Hidden;
            node.display = Display::None;
        }
        return;
    }

    if !mission.status_hint.is_empty() && mission.status_hint != banner.last_text {
        if !banner.timer.is_finished() && !banner.last_text.is_empty() {
            banner.secondary_text = banner.last_text.clone();
            banner.secondary_timer = banner.timer.clone();
            if let Ok(mut sec_txt) = sec_text_q.single_mut() {
                sec_txt.0 = banner.secondary_text.clone();
            }
        }
        banner.last_text = mission.status_hint.clone();
        banner.timer.reset();
        if let Ok(mut txt) = text_q.single_mut() {
            txt.0 = banner.last_text.clone();
        }
    }

    if !paused.0 {
        banner.timer.tick(time.delta());
        banner.secondary_timer.tick(time.delta());
    }

    if let Ok((mut vis, mut node)) = root_q.single_mut() {
        let show = *phase == GamePhase::Playing
            && !paused.0
            && !phone.is_open
            && !banner.timer.is_finished()
            && !banner.last_text.is_empty();
        *vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        node.display = if show { Display::Flex } else { Display::None };
    }

    if let Ok((mut vis, mut node)) = sec_root_q.single_mut() {
        let show_sec = *phase == GamePhase::Playing
            && !paused.0
            && !phone.is_open
            && !banner.secondary_timer.is_finished()
            && !banner.secondary_text.is_empty();
        *vis = if show_sec {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        node.display = if show_sec { Display::Flex } else { Display::None };
    }
}

fn handle_phone_chat_scroll(
    phase: Res<GamePhase>,
    mut phone: ResMut<PhoneState>,
    mut wheel_ev: MessageReader<MouseWheel>,
    mut scroll_q: Query<
        (&mut ScrollPosition, &ComputedNode),
        (With<PhoneScrollContainer>, Without<PhoneBodyText>),
    >,
    body_computed_q: Query<&ComputedNode, (With<PhoneBodyText>, Without<PhoneScrollContainer>)>,
    mut last_msg_key: Local<(usize, usize, bool)>,
) {
    let is_sms_visible = phase.is_in_gameplay()
        && ((*phase == GamePhase::IntroSmsCutscene)
            || (phone.is_open && phone.active_tab == PhoneTab::Sms));
    let key = (phone.cutscene_step, phone.incoming_messages.len(), is_sms_visible);
    if key != *last_msg_key {
        *last_msg_key = key;
        if is_sms_visible {
            phone.scroll_to_bottom = true;
        }
    }

    let Ok((mut scroll, computed)) = scroll_q.single_mut() else {
        return;
    };
    let content_h = body_computed_q
        .single()
        .map_or(0.0, |c| c.size().y + 24.0);
    let max_y = (content_h - computed.size().y).max(0.0);

    if is_sms_visible || phone.is_open {
        let mut delta = 0.0_f32;
        for ev in wheel_ev.read() {
            delta += match ev.unit {
                MouseScrollUnit::Line => ev.y * 34.0,
                MouseScrollUnit::Pixel => ev.y,
            };
        }
        if delta.abs() > 0.01 {
            scroll.0.y = (scroll.0.y - delta).clamp(0.0, max_y);
            phone.scroll_to_bottom = false;
        }
    } else {
        wheel_ev.clear();
    }

    if phone.scroll_to_bottom && max_y > 0.0 {
        scroll.0.y = max_y;
        phone.scroll_to_bottom = false;
    } else {
        scroll.0.y = scroll.0.y.clamp(0.0, max_y);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_cutscene_and_phone_input(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    paused: Res<GamePaused>,
    controls: Res<PlayerControls>,
    mut intro_journey: ResMut<IntroJourney>,
    mut phase: ResMut<GamePhase>,
    mut phone: ResMut<PhoneState>,
    mut mission: ResMut<MissionState>,
    cam_q: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: Query<&GlobalTransform, With<GeneratorInteractable>>,
    stump_q: Query<&GlobalTransform, With<LoggingStumpInteractable>>,
    anomaly_q: Query<(&GlobalTransform, &Visibility), With<NightAnomalyTarget>>,
    mut toggle_cooldown: Local<f32>,
) {
    if paused.0 {
        return;
    }
    let dt = time.delta_secs();
    *toggle_cooldown = (*toggle_cooldown - dt).max(0.0);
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
            phone.incoming_messages.push(pending_sms.message());
            if !phone.is_open || phone.active_tab != PhoneTab::Sms {
                phone.unread_messages = phone.unread_messages.saturating_add(1);
            }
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
            phone.unread_messages = 0;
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
            phone.unread_messages = 0;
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
                phone.unread_messages = 0;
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
        let detected = detect_framed_target(&cam_q, &genset_q, &stump_q, &anomaly_q);
        let locked = detected.is_some();
        if locked != phone.camera_target_locked || detected != phone.camera_target_kind {
            phone.camera_target_locked = locked;
            phone.camera_target_kind = detected;
            phone.dirty_screen = true;
        }
    }

    if controls.phone_just_pressed && *toggle_cooldown <= 0.0 {
        if phone.is_open {
            phone.is_open = false;
        } else {
            phone.is_open = true;
            phone.active_tab = if mission.generator_running && !mission.generator_photographed {
                PhoneTab::Objective
            } else {
                phone.unread_messages = 0;
                PhoneTab::Sms
            };
        }
        phone.dirty_screen = true;
        *toggle_cooldown = 0.22;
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
                &stump_q,
                &anomaly_q,
            );
        } else {
            phone.is_open = true;
            phone.active_tab = PhoneTab::Camera;
            phone.dirty_screen = true;
        }
    }

    if phone.is_open
        && phone.active_tab == PhoneTab::Camera
        && (controls.mouse_left_just_pressed || controls.submit_just_pressed)
    {
        try_snap_evidence_photo(
            &mut commands,
            &assets,
            &mut phone,
            &mut mission,
            &cam_q,
            &genset_q,
            &stump_q,
            &anomaly_q,
        );
    }

    if phone.is_open && phone.active_tab != PhoneTab::Camera && controls.submit_just_pressed {
        submit_pending_phone_report(&mut commands, &assets, &mut phone, &mut mission);
    }
}

fn submit_pending_phone_report(
    commands: &mut Commands,
    assets: &GameAssets,
    phone: &mut PhoneState,
    mission: &mut MissionState,
) {
    if mission.logging_evidence_found && !mission.logging_evidence_reported {
        mission.logging_evidence_reported = true;
        mission.status_hint =
            "Bukti pembalakan liar terkirim ke Pos Pusat. Jalur kabel ke tiga gubuk kini menjadi tugas berikutnya."
                .to_string();
        phone.incoming_messages.push(
            "Laporan pembalakan liar dan foto tunggul diterima, Bim. Pos Pusat mencatat temuan di Patok Selatan.",
        );
        phone.active_tab = PhoneTab::Sms;
        phone.unread_messages = 0;
        trigger_incoming_sms(phone);
        play_phone_sfx(commands, assets, "sms_ringtone");
    } else if mission.generator_photographed && !mission.report_sent {
        mission.report_sent = true;
        mission.status_hint = "Laporan terkirim. Menunggu balasan Pak Hendra...".to_string();
        phone.active_tab = PhoneTab::Sms;
        phone.unread_messages = 0;
        phone.typing_active = true;
        phone.typing_elapsed = 0.0;
        phone.typing_duration = 1.8;
        phone.pending_sms = Some(PendingSms::GeneratorAcknowledgement);
        phone.dirty_screen = true;
    } else if mission.boundary_patrol_complete()
        && mission.logging_evidence_reported
        && !mission.day_shift_reported
    {
        mission.day_shift_reported = true;
        mission.status_hint =
            "Laporan shift sore terkirim ke Pak Hendra. Sekarang masuk kamar belakang dan tidur di kasur."
                .to_string();
        phone.incoming_messages.push(
            "Laporan shift sore diterima, Bim. Kerja bagus hari ini. Kunci pintu pos dan istirahatlah di kamar belakang.",
        );
        phone.active_tab = PhoneTab::Sms;
        phone.unread_messages = 0;
        trigger_incoming_sms(phone);
        play_phone_sfx(commands, assets, "sms_ringtone");
    }
}

fn detect_framed_target(
    cam_q: &Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: &Query<&GlobalTransform, With<GeneratorInteractable>>,
    stump_q: &Query<&GlobalTransform, With<LoggingStumpInteractable>>,
    anomaly_q: &Query<(&GlobalTransform, &Visibility), With<NightAnomalyTarget>>,
) -> Option<CameraTargetKind> {
    let Ok(cam_gt) = cam_q.single() else {
        return None;
    };
    let cam_pos = cam_gt.translation();
    let cam_fwd = cam_gt.forward().as_vec3();

    if let Ok(gen_gt) = genset_q.single() {
        if is_target_framed(cam_pos, cam_fwd, gen_gt.translation() + Vec3::Y * 0.45) {
            return Some(CameraTargetKind::Generator);
        }
    }
    if let Ok(stump_gt) = stump_q.single() {
        if is_target_framed_range(
            cam_pos,
            cam_fwd,
            stump_gt.translation() + Vec3::Y * 0.25,
            6.0,
        ) {
            return Some(CameraTargetKind::LoggingStump);
        }
    }
    for (anom_gt, vis) in anomaly_q {
        if *vis == Visibility::Visible
            && is_target_framed_range(
                cam_pos,
                cam_fwd,
                anom_gt.translation() + Vec3::Y * 1.1,
                22.0,
            )
        {
            return Some(CameraTargetKind::NightAnomaly);
        }
    }
    None
}

fn drain_battery(battery: &mut f32, elapsed: f32, screen_active: bool, active_tab: PhoneTab) {
    if screen_active {
        let drain_rate = if active_tab == PhoneTab::Camera {
            0.0035
        } else {
            0.0015
        };
        *battery = (*battery - drain_rate * elapsed).max(0.05);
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

#[allow(clippy::too_many_arguments)]
fn try_snap_evidence_photo(
    commands: &mut Commands,
    assets: &GameAssets,
    phone: &mut PhoneState,
    mission: &mut MissionState,
    cam_q: &Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    genset_q: &Query<&GlobalTransform, With<GeneratorInteractable>>,
    stump_q: &Query<&GlobalTransform, With<LoggingStumpInteractable>>,
    anomaly_q: &Query<(&GlobalTransform, &Visibility), With<NightAnomalyTarget>>,
) {
    let Some(target) = detect_framed_target(cam_q, genset_q, stump_q, anomaly_q) else {
        phone.camera_target_locked = false;
        phone.camera_target_kind = None;
        phone.dirty_screen = true;
        mission.status_hint =
            "Arahkan kamera HP ke Genset, Tunggul Patok 3, atau Anomali Malam.".to_string();
        return;
    };

    phone.camera_target_locked = true;
    phone.camera_target_kind = Some(target);

    match target {
        CameraTargetKind::Generator => {
            if !mission.generator_running {
                mission.status_hint =
                    "Genset masih mati! Tekan [E] pada genset untuk menyalakannya dulu."
                        .to_string();
                return;
            }
            play_phone_sfx(commands, assets, "camera_shutter");
            phone.camera_flash_timer = 0.14;
            mission.generator_photographed = true;
            if !mission.report_sent {
                mission.report_sent = true;
                phone.active_tab = PhoneTab::Sms;
                phone.unread_messages = 0;
                phone.typing_active = true;
                phone.typing_elapsed = 0.0;
                phone.typing_duration = 1.8;
                phone.pending_sms = Some(PendingSms::GeneratorAcknowledgement);
                mission.status_hint =
                    "Foto genset menyala terkirim otomatis ke chat Pak Hendra!".to_string();
            } else {
                mission.status_hint = "Foto genset berhasil disimpan.".to_string();
            }
        }
        CameraTargetKind::LoggingStump => {
            play_phone_sfx(commands, assets, "camera_shutter");
            phone.camera_flash_timer = 0.14;
            mission.logging_evidence_found = true;
            if !mission.logging_evidence_reported {
                mission.logging_evidence_reported = true;
                phone.incoming_messages.push(
                    "Foto bukti tunggul Patok 3 diterima, Bim. Pos Pusat mencatat temuan pembalakan liar.",
                );
                phone.active_tab = PhoneTab::Sms;
                phone.unread_messages = 0;
                trigger_incoming_sms(phone);
                play_phone_sfx(commands, assets, "sms_ringtone");
                mission.status_hint =
                    "Foto tunggul Patok 3 terkirim otomatis ke chat Pak Hendra!".to_string();
            } else {
                mission.status_hint = "Foto tunggul Patok 3 tersimpan.".to_string();
            }
        }
        CameraTargetKind::NightAnomaly => {
            play_phone_sfx(commands, assets, "camera_shutter");
            phone.camera_flash_timer = 0.14;
            if !mission.night_anomaly_photographed {
                mission.night_anomaly_photographed = true;
                phone.incoming_messages.push(
                    "Foto anomali malam diterima, Bim. Jangan dekati sosok itu dan tetap waspada!",
                );
                phone.active_tab = PhoneTab::Sms;
                phone.unread_messages = 0;
                trigger_incoming_sms(phone);
                play_phone_sfx(commands, assets, "sms_ringtone");
                mission.status_hint =
                    "Foto anomali malam terkirim otomatis ke chat Pak Hendra!".to_string();
            } else {
                mission.status_hint = "Foto anomali malam tersimpan.".to_string();
            }
        }
    }
    phone.dirty_screen = true;
}

fn is_target_framed(camera_position: Vec3, camera_forward: Vec3, target_position: Vec3) -> bool {
    is_target_framed_range(camera_position, camera_forward, target_position, 4.5)
}

fn is_target_framed_range(
    camera_position: Vec3,
    camera_forward: Vec3,
    target_position: Vec3,
    max_distance: f32,
) -> bool {
    let to_target = target_position - camera_position;
    let distance = to_target.length();
    distance > 0.1
        && distance < max_distance
        && to_target.normalize_or_zero().dot(camera_forward.normalize_or_zero()) > 0.86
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
    let Some(mut img) = images.get_mut(&mats.phone_screen_image) else {
        return;
    };
    let Some(data) = img.data.as_mut() else {
        return;
    };

    let w = 256usize;
    let h = 448usize;
    if data.len() < w * h * 4 {
        return;
    }

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let (r, g, b) = if y < 34 {
                (14, 24, 18)
            } else if y > h - 50 {
                (12, 20, 15)
            } else {
                match phone.active_tab {
                    PhoneTab::Sms => (10, 22, 16),
                    PhoneTab::Objective => (14, 24, 20),
                    PhoneTab::Camera => (6, 12, 10),
                }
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
        }
        PhoneTab::Camera => {
            let bracket = if phone.camera_target_locked {
                [85, 245, 130]
            } else {
                [215, 230, 215]
            };
            fill_rect(data, w, h, 26, 70, 24, 4, bracket);
            fill_rect(data, w, h, 26, 70, 4, 24, bracket);
            fill_rect(data, w, h, 206, 70, 24, 4, bracket);
            fill_rect(data, w, h, 226, 70, 4, 24, bracket);
            fill_rect(data, w, h, 26, 326, 24, 4, bracket);
            fill_rect(data, w, h, 26, 306, 4, 24, bracket);
            fill_rect(data, w, h, 206, 326, 24, 4, bracket);
            fill_rect(data, w, h, 226, 306, 4, 24, bracket);
            fill_rect(data, w, h, 24, 44, 10, 10, [235, 55, 55]);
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
    color: [u8; 3],
) {
    for y in y0..(y0 + rh).min(h) {
        for x in x0..(x0 + rw).min(w) {
            let idx = (y * w + x) * 4;
            data[idx] = color[0];
            data[idx + 1] = color[1];
            data[idx + 2] = color[2];
            data[idx + 3] = 255;
        }
    }
}

#[derive(SystemParam)]
struct HudCoreQueries<'w, 's> {
    player_q: Query<'w, 's, &'static Transform, With<PlayerRoot>>,
    top_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    health_text_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudHealthText>,
            Without<HudTopBarText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    stamina_text_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudStaminaText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    health_bar_q: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudTopBarPanel>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    stamina_bar_q: Query<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<HudStaminaBarFill>,
            Without<HudHealthBarFill>,
            Without<HudTopBarPanel>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    top_panel_q: Query<
        'w,
        's,
        (&'static mut Node, &'static mut Visibility),
        (
            With<HudTopBarPanel>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    pause_btn_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudTopBarPanel>,
            Without<HudPhoneBadgeButton>,
            Without<HudCrosshair>,
            Without<HudScreenFlash>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    quest_btn_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<HudQuestToggleButton>,
            Without<HudPauseButton>,
            Without<HudTopBarPanel>,
            Without<HudPhoneBadgeButton>,
            Without<HudCrosshair>,
            Without<HudScreenFlash>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    badge_btn_q: Query<
        'w,
        's,
        (
            &'static mut Visibility,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        (
            With<HudPhoneBadgeButton>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudTopBarPanel>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    badge_text_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudPhoneBadgeText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    crosshair_q: Query<
        'w,
        's,
        (
            &'static mut Visibility,
            &'static mut Node,
            &'static mut BackgroundColor,
        ),
        (
            With<HudCrosshair>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudTopBarPanel>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    flash_q: Query<
        'w,
        's,
        (&'static mut BackgroundColor, &'static mut Visibility),
        (
            With<HudScreenFlash>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudPhoneBadgeButton>,
            Without<HudTopBarPanel>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
}

#[derive(SystemParam)]
struct PhoneUiQueries<'w, 's> {
    phone_root_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<PhoneScreenRoot>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudTopBarPanel>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneActionButton>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    phone_status_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneStatusText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    phone_body_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneBodyText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    sms_tab_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneSmsTabText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    action_btn_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<PhoneActionButton>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudTopBarPanel>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneScreenRoot>,
            Without<CameraViewfinderRoot>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    action_text_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneActionButtonText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<ViewfinderMetaText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    viewfinder_root_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<CameraViewfinderRoot>,
            Without<HudPauseButton>,
            Without<HudQuestToggleButton>,
            Without<HudTopBarPanel>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudPhoneBadgeButton>,
            Without<PhoneScreenRoot>,
            Without<PhoneActionButton>,
            Without<HudScreenFlash>,
            Without<HudCrosshair>,
            Without<crate::MainMenuRoot>,
            Without<crate::MainMenuPanel>,
        ),
    >,
    bracket_q: Query<
        'w,
        's,
        &'static mut BorderColor,
        (With<ViewfinderBracket>, Without<HudPhoneBadgeButton>),
    >,
    vf_meta_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<ViewfinderMetaText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderStatusText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
    vf_status_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<ViewfinderStatusText>,
            Without<HudTopBarText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudPhoneBadgeText>,
            Without<PhoneStatusText>,
            Without<PhoneBodyText>,
            Without<PhoneSmsTabText>,
            Without<PhoneActionButtonText>,
            Without<ViewfinderMetaText>,
            Without<crate::GraphicsLabelText>,
        ),
    >,
}

#[allow(clippy::too_many_arguments)]
fn sync_hud_overlay(
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    phone: Res<PhoneState>,
    intro_journey: Res<IntroJourney>,
    mission: Res<MissionState>,
    active_world: Option<Res<ActiveWorld>>,
    ch2_mission: Option<Res<Ch2MissionState>>,
    cycle: Option<Res<DayNightCycle>>,
    stamina: Option<Res<StaminaState>>,
    contextual: Option<Res<ContextualTarget>>,
    mut hud: HudCoreQueries,
    mut phone_ui: PhoneUiQueries,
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

    let health_pct = mission.health.clamp(0.0, 100.0);
    if let Ok(mut hp_txt) = hud.health_text_q.single_mut() {
        hp_txt.0 = format!("Nyawa: {}/100", health_pct.round() as u32);
    }
    if let Ok(mut hp_bar) = hud.health_bar_q.single_mut() {
        hp_bar.width = Val::Percent(health_pct);
    }

    let stamina_frac = stamina.as_ref().map_or(1.0, |s| s.current.clamp(0.0, 1.0));
    let stamina_locked = stamina.as_ref().is_some_and(|s| s.exhausted_locked);
    let stamina_exhausted = stamina
        .as_ref()
        .is_some_and(|s| s.exhausted || s.exhausted_locked);
    if let Ok(mut st_txt) = hud.stamina_text_q.single_mut() {
        st_txt.0 = if stamina_locked {
            "Napas: LELAH!".to_string()
        } else if stamina_exhausted {
            "Napas: ENGAH".to_string()
        } else {
            format!("Napas: {}%", (stamina_frac * 100.0).round() as u32)
        };
    }
    if let Ok((mut st_bar, mut st_col)) = hud.stamina_bar_q.single_mut() {
        st_bar.width = Val::Percent(stamina_frac * 100.0);
        st_col.0 = if stamina_exhausted {
            Color::srgb(0.88, 0.34, 0.22)
        } else {
            Color::srgb(0.24, 0.78, 0.66)
        };
    }

    let phase_banner = cycle.as_ref().map_or_else(
        || {
            if mission.is_daytime {
                "HARI 1 - SIANG".to_string()
            } else {
                "HARI 1 - MALAM".to_string()
            }
        },
        |c| c.phase_banner(),
    );
    let clock_label = cycle
        .as_ref()
        .map_or_else(|| mission.chapter_time_label(), |c| c.clock_label());

    if let Ok(mut top_text) = hud.top_q.single_mut() {
        let quest_lines = match *phase {
            GamePhase::Loading => "MEMUAT...".to_string(),
            GamePhase::MainMenu => "MENU UTAMA".to_string(),
            GamePhase::IntroSmsCutscene => {
                "SERAH TERIMA POS\n[ ] Buka pesan Pak Hendra di HP".to_string()
            }
            GamePhase::ChapterComplete => "CHAPTER 1 SELESAI".to_string(),
            GamePhase::GameOver => "GAME OVER".to_string(),
            GamePhase::Playing => {
                let is_ch2 = active_world
                    .as_deref()
                    .copied()
                    .unwrap_or(ActiveWorld::Chapter1)
                    == ActiveWorld::Chapter2;
                if is_ch2 {
                    let ch2 = ch2_mission.as_deref().cloned().unwrap_or_default();
                    let q1 = if ch2.camp_clue_found { "x" } else { " " };
                    let q2 = if ch2.badge_clue_found { "x" } else { " " };
                    let q3 = if ch2.log_book_found { "x" } else { " " };
                    let sig_line = if ch2.camp_clue_found && !ch2.log_book_found {
                        format!("\nSinyal SOS Pak Darma: {:.0} m", ch2.signal_distance_m)
                    } else {
                        String::new()
                    };
                    format!(
                        "HUTAN LARANGAN (Ch. 2):\n[{}] Periksa Kamp Pembalak\n[{}] Cek Jejak Petugas (Lencana)\n[{}] Ambil Buku Log di Gua{}",
                        q1, q2, q3, sig_line
                    )
                } else {
                let cur_day = cycle.as_ref().map_or(1, |c| c.day_number);
                let is_day = cycle.as_ref().map_or(mission.is_daytime, |c| c.is_daytime());
                if cur_day == 2 {
                    let q1 = if mission.day2_patok_rechecked { "x" } else { " " };
                    let q2 = if mission.day2_supply_collected { "x" } else { " " };
                    let q3 = if mission.day2_darma_note_read { "x" } else { " " };
                    format!(
                        "Misi Hari 2:\n[{}] Cek ulang Patok 3 (dirusak)\n[{}] Ambil Logistik di depan pos\n[{}] Baca arsip Pak Darma & tidur",
                        q1, q2, q3
                    )
                } else if cur_day >= 3 {
                    let q1 = if mission.day3_fuel_refilled { "x" } else { " " };
                    let q2 = if mission.day3_lines_repaired >= 2 { "x" } else { " " };
                    let q3 = if mission.day3_sos_received { "x" } else { " " };
                    format!(
                        "Misi Hari 3:\n[{}] Isi ulang solar genset\n[{}] Perbaiki jalur listrik ({}/2)\n[{}] Masuk Gerbang Hutan Larangan",
                        q1, q2, mission.day3_lines_repaired, q3
                    )
                } else if is_day {
                    let q_sms = if intro_journey.briefing_complete {
                        "x"
                    } else {
                        " "
                    };
                    let q_patok = if mission.boundary_patrol_complete() {
                        "x"
                    } else {
                        " "
                    };
                    let q_foto = if mission.logging_evidence_reported {
                        "x"
                    } else {
                        " "
                    };
                    let q_shift = if mission.day_shift_reported {
                        "x"
                    } else {
                        " "
                    };
                    format!(
                        "Misi Hari 1:\n[{}] Baca penugasan Pak Hendra\n[{}] Cek 4 Patok Batas ({}/4)\n[{}] Laporkan kerusakan hutan Patok 3\n[{}] Lapor shift selesai via HP & tidur",
                        q_sms,
                        q_patok,
                        mission.boundary_posts_inspected_count(),
                        q_foto,
                        q_shift,
                    )
                } else {
                    let q_power = if mission.generator_running
                        && mission.house_lights_on
                        && mission.radio_instructions_received
                    {
                        "x"
                    } else {
                        " "
                    };
                    let q_cables = if mission.powered_hut_count() == 3 {
                        "x"
                    } else {
                        " "
                    };
                    let q_archive = if mission.archive_investigation_complete()
                        && mission.kitchen_window_checked
                    {
                        "x"
                    } else {
                        " "
                    };
                    format!(
                        "Misi Malam:\n[{}] Nyalakan genset, lampu & HT\n[{}] Sambungkan kabel 3 gubuk ({}/3)\n[{}] Investigasi arsip & jendela dapur",
                        q_power,
                        q_cables,
                        mission.powered_hut_count(),
                        q_archive,
                    )
                }
                }
            }
        };
        top_text.0 = quest_lines;
    }

    let elapsed = (0.32 - phone.sms_effect_timer).max(0.0);
    let shake_strength = if phone.sms_effect_timer > 0.0 {
        2.5 * (phone.sms_effect_timer / 0.32)
    } else {
        0.0
    };
    let shake_x = (elapsed * 92.0).sin() * shake_strength;
    let shake_y = (elapsed * 117.0).cos() * shake_strength;

    let hide_gameplay_hud = phase.is_pregame() || phone.is_open || paused.0;

    if let Ok((mut node, mut visibility)) = hud.top_panel_q.single_mut() {
        node.left = Val::Px(16.0 + shake_x);
        node.top = Val::Px(28.0 + shake_y);
        *visibility = if hide_gameplay_hud {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }

    if let Ok(mut vis) = hud.pause_btn_q.single_mut() {
        *vis = if *phase == GamePhase::Playing && !phone.is_open && !paused.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if let Ok(mut vis) = hud.quest_btn_q.single_mut() {
        *vis = if *phase == GamePhase::Playing && !phone.is_open && !paused.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if let Ok((mut vis, mut bg, mut border)) = hud.badge_btn_q.single_mut() {
        *vis = if cfg!(not(target_os = "android"))
            && *phase == GamePhase::Playing
            && !phone.is_open
            && !paused.0
        {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if phone.unread_messages > 0 {
            *bg = BackgroundColor(Color::srgba(0.14, 0.42, 0.24, 0.94));
            *border = BorderColor::all(Color::srgba(0.45, 0.96, 0.62, 0.95));
        } else {
            *bg = BackgroundColor(Color::srgba(0.04, 0.08, 0.06, 0.84));
            *border = BorderColor::all(Color::srgba(0.32, 0.68, 0.45, 0.80));
        }
    }
    if let Ok(mut badge_txt) = hud.badge_text_q.single_mut() {
        badge_txt.0 = if phone.unread_messages > 0 {
            format!("PESAN BARU ({}) [H]", phone.unread_messages)
        } else {
            "HP BIMA [H]".to_string()
        };
    }

    let show_camera_vf =
        *phase == GamePhase::Playing && phone.is_open && phone.active_tab == PhoneTab::Camera;
    let show_phone_screen = phase.is_in_gameplay()
        && !show_camera_vf
        && ((*phase == GamePhase::IntroSmsCutscene && intro_journey.arrived)
            || *phase == GamePhase::ChapterComplete
            || phone.is_open);

    if let Ok((mut vis, mut ch_node, mut ch_bg)) = hud.crosshair_q.single_mut() {
        *vis = if *phase == GamePhase::Playing && !phone.is_open && !paused.0 && !show_phone_screen {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let has_target = contextual.as_ref().is_some_and(|c| c.label.is_some());
        if has_target {
            ch_node.width = Val::Px(10.0);
            ch_node.height = Val::Px(10.0);
            ch_node.margin = UiRect {
                left: Val::Px(-5.0),
                top: Val::Px(-5.0),
                ..default()
            };
            ch_bg.0 = Color::srgba(0.95, 1.0, 0.80, 0.96);
        } else {
            ch_node.width = Val::Px(5.0);
            ch_node.height = Val::Px(5.0);
            ch_node.margin = UiRect {
                left: Val::Px(-2.5),
                top: Val::Px(-2.5),
                ..default()
            };
            ch_bg.0 = Color::srgba(0.9, 0.95, 0.9, 0.65);
        }
    }

    if let Ok(mut vis) = phone_ui.phone_root_q.single_mut() {
        *vis = if show_phone_screen {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if let Ok(mut vis) = phone_ui.viewfinder_root_q.single_mut() {
        *vis = if show_camera_vf {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if show_camera_vf {
        let bracket_col = if phone.camera_target_locked {
            Color::srgba(0.25, 0.95, 0.45, 0.95)
        } else {
            Color::srgba(0.92, 0.96, 0.92, 0.85)
        };
        for mut b_col in &mut phone_ui.bracket_q {
            *b_col = BorderColor::all(bracket_col);
        }
        if let Ok(mut meta_txt) = phone_ui.vf_meta_q.single_mut() {
            let pos = hud
                .player_q
                .single()
                .map_or(Vec3::ZERO, |tf| tf.translation);
            let flash_str = if phone.camera_flash_timer > 0.0 {
                "AKTIF"
            } else {
                "AUTO"
            };
            meta_txt.0 = format!(
                "{} | X: {:.1}  Z: {:.1} | FLASH: {}",
                clock_label, pos.x, pos.z, flash_str
            );
        }
        if let Ok(mut status_txt) = phone_ui.vf_status_q.single_mut() {
            status_txt.0 = match phone.camera_target_kind {
                Some(CameraTargetKind::Generator) => {
                    if !mission.generator_running {
                        "TERKUNCI: GENSET (Mati — nyalakan dulu dengan [E])".to_string()
                    } else {
                        "TERKUNCI: GENSET MENYALA — Tekan Jepret Foto!".to_string()
                    }
                }
                Some(CameraTargetKind::LoggingStump) => {
                    "TERKUNCI: TUNGGUL PEMBALAKAN PATOK 3 — Tekan Jepret Foto!".to_string()
                }
                Some(CameraTargetKind::NightAnomaly) => {
                    "TERKUNCI: ANOMALI MALAM — Tekan Jepret Foto!".to_string()
                }
                None => {
                    "Arahkan bidikan ke Genset, Tunggul Patok 3, atau Anomali Malam.".to_string()
                }
            };
        }
    }

    if show_phone_screen {
        if let Ok(mut status_txt) = phone_ui.phone_status_q.single_mut() {
            status_txt.0 = format!(
                "{} | {} | Sinyal {}/2 | Baterai {}%",
                phase_banner, clock_label, phone.signal_bars, battery_percent
            );
        }
        if let Ok(mut sms_tab_txt) = phone_ui.sms_tab_q.single_mut() {
            sms_tab_txt.0 = if phone.unread_messages > 0 {
                format!("Pesan ({})", phone.unread_messages)
            } else {
                "Pesan".to_string()
            };
        }

        let mut show_action = false;
        let mut action_label = String::new();

        if let Ok(mut body_txt) = phone_ui.phone_body_q.single_mut() {
            if *phase == GamePhase::IntroSmsCutscene {
                let count = phone.cutscene_step.min(INTRO_DIALOGUE_LINES.len());
                let mut msg = String::from(
                    "CHAT PAK HENDRA — SERAH TERIMA POS\n----------------------------------------\n",
                );
                for (i, line) in INTRO_DIALOGUE_LINES.iter().take(count).enumerate() {
                    if i > 0 {
                        msg.push('\n');
                    }
                    msg.push_str("Pak Hendra: \"");
                    msg.push_str(line);
                    msg.push_str("\"\n");
                }
                show_action = true;
                action_label = if count < INTRO_DIALOGUE_LINES.len() {
                    "Lanjut Pesan [Enter]".to_string()
                } else {
                    "Mulai Tugas Jaga [Enter]".to_string()
                };
                body_txt.0 = msg;
            } else if *phase == GamePhase::ChapterComplete {
                body_txt.0 = "CHAT PAK HENDRA — SHIFT MALAM SELESAI\n----------------------------------------\n[3/3 GUBUK MENYALA | ARSIP DIPERIKSA | JENDELA DAPUR DIPERIKSA]\n\nPak Hendra: \"Terima kasih, Bima. Tetap di dalam pos sampai regu pagi tiba.\"\n\n=== CHAPTER 1 SELESAI ===".to_string();
            } else {
                body_txt.0 = match phone.active_tab {
                    PhoneTab::Sms => {
                        let mut msg = String::from(
                            "CHAT PAK HENDRA\n----------------------------------------\n",
                        );
                        for line in &INTRO_DIALOGUE_LINES {
                            msg.push_str("Pak Hendra: ");
                            msg.push_str(line);
                            msg.push('\n');
                        }
                        if mission.generator_photographed || mission.report_sent {
                            msg.push_str("\nBima: [Foto] Genset menyala sudah dikirim, Pak.\n");
                        }
                        if mission.logging_evidence_reported {
                            msg.push_str(
                                "\nBima: [Foto] Bukti tunggul pembalakan Patok 3 sudah dikirim, Pak.\n",
                            );
                        }
                        if mission.day_shift_reported {
                            msg.push_str(
                                "\nBima: Shift sore selesai, Pak. Semua patok sudah dicek dan kerusakan hutan sudah dilaporkan.\n",
                            );
                        }
                        if mission.night_anomaly_photographed {
                            msg.push_str(
                                "\nBima: [Foto] Sosok anomali malam di sekitar pos tertangkap kamera!\n",
                            );
                        }
                        for reply in &phone.incoming_messages {
                            msg.push_str("\nPak Hendra: \"");
                            msg.push_str(reply);
                            msg.push_str("\"\n");
                        }
                        if phone.typing_active {
                            msg.push_str(&typing_notice);
                        }
                        if !battery_warning.is_empty() {
                            msg.push_str(battery_warning);
                        }
                        if (mission.logging_evidence_found && !mission.logging_evidence_reported)
                            || (mission.generator_photographed && !mission.report_sent)
                        {
                            show_action = true;
                            action_label = "Kirim Konfirmasi Tugas [Enter]".to_string();
                        } else if mission.boundary_patrol_complete()
                            && mission.logging_evidence_reported
                            && !mission.day_shift_reported
                        {
                            show_action = true;
                            action_label = "Lapor Shift Selesai [Enter]".to_string();
                        }
                        msg
                    }
                    PhoneTab::Objective => format!(
                        "DAFTAR TUGAS — {}\n----------------------------------------\n[HARI 1 — RUTINITAS SIANG & SORE]\n[{}] Baca pesan penugasan Pak Hendra\n[{}] Patroli 4 Patok Batas (Patok {}/4 | Arah: {})\n[{}] Foto bukti pembalakan Patok 3 lewat Kamera HP\n[{}] Lapor shift selesai lewat HP lalu tidur di kamar belakang\n\n[HARI 2 & MALAM — JAGA & SURVIVAL]\n[{}] Nyalakan genset, saklar lampu pos & Radio HT\n[{}] Sambungkan kabel daya 3 gubuk (Gubuk {}/3 | Arah: {})\n[{}] Investigasi arsip ({} Log | {} Kaset | {} Catatan)\n[{}] Periksa jendela dapur setelah tiga ketukan\n\n[HARI 3 — LOGISTIK & PERBAIKAN LISTRIK]\n[{}] Isi ulang solar genset pakai jeriken\n[{}] Perbaiki jalur listrik hutan ({}/2)",
                        phase_banner,
                        if intro_journey.briefing_complete { "x" } else { " " },
                        if mission.boundary_patrol_complete() { "x" } else { " " },
                        mission.boundary_posts_inspected_count(),
                        mission.next_boundary_direction(),
                        if mission.logging_evidence_reported { "x" } else { " " },
                        if mission.day_shift_reported { "x" } else { " " },
                        if mission.generator_running && mission.house_lights_on && mission.radio_instructions_received {
                            "x"
                        } else {
                            " "
                        },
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
                        if mission.archive_tape_played { "x" } else { " " },
                        if mission.warning_note_read { "x" } else { " " },
                        if mission.kitchen_window_checked { "x" } else { " " },
                        if mission.day3_fuel_refilled { "x" } else { " " },
                        if mission.day3_lines_repaired >= 2 { "x" } else { " " },
                        mission.day3_lines_repaired,
                    ),
                    PhoneTab::Camera => String::new(),
                };
            }
        }

        if let Ok(mut btn_vis) = phone_ui.action_btn_q.single_mut() {
            *btn_vis = if show_action {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
        if let Ok(mut btn_txt) = phone_ui.action_text_q.single_mut() {
            btn_txt.0 = action_label;
        }
    }

    let sms_flash = (phone.sms_effect_timer / 0.32).clamp(0.0, 1.0) * 0.09;
    let camera_flash = (phone.camera_flash_timer / 0.14).clamp(0.0, 1.0) * 0.45;
    let flash_alpha = sms_flash.max(camera_flash);
    let fatigue_vignette = stamina
        .as_ref()
        .map_or(0.0, |s| s.fatigue_vignette_alpha.clamp(0.0, 0.62));
    if let Ok((mut color, mut visibility)) = hud.flash_q.single_mut() {
        if flash_alpha > 0.005 {
            *color = BackgroundColor(Color::srgba(0.94, 0.98, 0.94, flash_alpha));
            *visibility = Visibility::Visible;
        } else if fatigue_vignette > 0.005 && *phase == GamePhase::Playing {
            *color = BackgroundColor(Color::srgba(0.02, 0.01, 0.03, fatigue_vignette));
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

#[derive(SystemParam)]
struct HungerInvHudQueries<'w, 's> {
    flashlight_q: Query<'w, 's, &'static crate::player::RightFlashlightArm>,
    hotbar_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<HudHotbarRoot>,
            Without<HudTopPromptRoot>,
            Without<HudInvIcon>,
        ),
    >,
    prompt_root_q: Query<
        'w,
        's,
        (&'static mut Visibility, &'static mut Node),
        (
            With<HudTopPromptRoot>,
            Without<HudHotbarRoot>,
            Without<HudInvIcon>,
            Without<HudHungerBarFill>,
        ),
    >,
    prompt_txt_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudTopPromptText>,
            Without<HudHungerText>,
            Without<HudInvText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudTopBarText>,
        ),
    >,
    hunger_txt_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudHungerText>,
            Without<HudInvText>,
            Without<HudTopPromptText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudTopBarText>,
        ),
    >,
    hunger_bar_q: Query<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<HudHungerBarFill>,
            Without<HudHealthBarFill>,
            Without<HudStaminaBarFill>,
            Without<HudInvButton>,
            Without<HudTopPromptRoot>,
        ),
    >,
    inv_btn_q: Query<
        'w,
        's,
        (
            &'static HudInvButton,
            &'static Interaction,
            &'static mut BackgroundColor,
        ),
        Without<HudHungerBarFill>,
    >,
    inv_icon_q: Query<
        'w,
        's,
        (
            &'static HudInvIcon,
            &'static mut ImageNode,
            &'static mut Visibility,
        ),
        (Without<HudHotbarRoot>, Without<HudTopPromptRoot>),
    >,
    inv_txt_q: Query<
        'w,
        's,
        (&'static HudInvText, &'static mut Text),
        (
            Without<HudHungerText>,
            Without<HudTopPromptText>,
            Without<HudHealthText>,
            Without<HudStaminaText>,
            Without<HudTopBarText>,
        ),
    >,
}

#[allow(clippy::too_many_arguments)]
fn sync_hunger_and_inventory_hud(
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    phone: Res<PhoneState>,
    contextual: Option<Res<ContextualTarget>>,
    icons: Option<Res<InvItemIcons>>,
    mut controls: ResMut<PlayerControls>,
    mut mission: ResMut<MissionState>,
    mut inv: ResMut<InventoryState>,
    mut stamina: ResMut<StaminaState>,
    mut prev_pressed: Local<[bool; 5]>,
    mut q: HungerInvHudQueries,
) {
    let show_hud = *phase == GamePhase::Playing && !paused.0 && !phone.is_open;
    for mut vis in &mut q.hotbar_q {
        *vis = if show_hud {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    let prompt_lbl = if show_hud {
        contextual.as_ref().and_then(|c| c.label)
    } else {
        None
    };
    for (mut vis, mut node) in &mut q.prompt_root_q {
        if prompt_lbl.is_some() {
            *vis = Visibility::Inherited;
            node.display = Display::Flex;
        } else {
            *vis = Visibility::Hidden;
            node.display = Display::None;
        }
    }
    if let Some(lbl) = prompt_lbl {
        if let Ok(mut txt) = q.prompt_txt_q.single_mut() {
            txt.0 = if cfg!(target_os = "android") {
                format!("Ketuk tombol — {lbl}")
            } else {
                format!("Tekan [E] untuk {lbl}")
            };
        }
    }

    if !show_hud {
        *prev_pressed = [false; 5];
        return;
    }

    let flashlight_on = q.flashlight_q.single().is_ok_and(|arm| arm.is_on);

    for (btn, interaction, mut bg) in &mut q.inv_btn_q {
        let slot = btn.0.min(4);
        let is_pressed = *interaction == Interaction::Pressed;
        if is_pressed && !prev_pressed[slot] {
            if slot == 0 {
                controls.flashlight_slot_toggled = true;
            } else {
                crate::player::use_inventory_slot(slot - 1, &mut inv, &mut mission, &mut stamina);
            }
        }
        prev_pressed[slot] = is_pressed;
        bg.0 = if is_pressed {
            Color::srgba(0.18, 0.34, 0.24, 0.90)
        } else if slot == 0 && flashlight_on {
            Color::srgba(0.24, 0.28, 0.12, 0.86)
        } else if *interaction == Interaction::Hovered {
            Color::srgba(0.10, 0.16, 0.14, 0.84)
        } else {
            Color::srgba(0.05, 0.07, 0.07, 0.72)
        };
    }

    let hunger_pct = mission.hunger.clamp(0.0, 100.0);
    if let Ok(mut txt) = q.hunger_txt_q.single_mut() {
        txt.0 = if mission.poison_timer > 0.0 {
            format!("Lapar: {}% (RACUN!)", hunger_pct.round() as u32)
        } else if hunger_pct <= 15.0 {
            format!("Lapar: {}% (LAPAR!)", hunger_pct.round() as u32)
        } else {
            format!("Lapar: {}%", hunger_pct.round() as u32)
        };
    }
    if let Ok((mut bar, mut col)) = q.hunger_bar_q.single_mut() {
        bar.width = Val::Percent(hunger_pct);
        col.0 = if mission.poison_timer > 0.0 {
            Color::srgb(0.64, 0.24, 0.72)
        } else if hunger_pct <= 20.0 {
            Color::srgb(0.86, 0.28, 0.18)
        } else {
            Color::srgb(0.86, 0.60, 0.22)
        };
    }

    if let Some(ref icons) = icons {
        for (icon_slot, mut img_node, mut vis) in &mut q.inv_icon_q {
            if icon_slot.0 == 0 {
                img_node.image = icons.flashlight.clone();
                *vis = Visibility::Inherited;
            } else if let Some(item) = inv.slots.get(icon_slot.0 - 1).and_then(|s| *s) {
                img_node.image = match item.kind {
                    InvItemKind::Ration => icons.ration.clone(),
                    InvItemKind::SafeForage => icons.safe_forage.clone(),
                    InvItemKind::ToxicForage => icons.toxic_forage.clone(),
                    InvItemKind::Medkit => icons.medkit.clone(),
                    InvItemKind::FuelJerrycan => icons.fuel.clone(),
                };
                *vis = Visibility::Inherited;
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }

    for (slot_lbl, mut txt) in &mut q.inv_txt_q {
        if slot_lbl.0 == 0 {
            txt.0 = if flashlight_on {
                "ON".to_string()
            } else {
                "OFF".to_string()
            };
        } else if let Some(item) = inv.slots.get(slot_lbl.0 - 1).and_then(|s| *s) {
            txt.0 = if item.count > 1 {
                format!("x{}", item.count)
            } else {
                String::new()
            };
        } else {
            txt.0.clear();
        }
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
            .insert_resource(GamePaused::default())
            .insert_resource(PhoneState::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(MissionState::default())
            .insert_resource(QuestInfoBanner::default())
            .insert_resource(PlayerControls::default())
            .insert_resource(InventoryState::default())
            .insert_resource(StaminaState::default())
            .add_systems(
                Update,
                (
                    sync_hud_overlay,
                    sync_hunger_and_inventory_hud,
                    update_quest_info_banner,
                    sync_quest_panel_collapse,
                ),
            );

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
            -Vec3::Z,
            Vec3::new(0.0, 0.0, -3.0)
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