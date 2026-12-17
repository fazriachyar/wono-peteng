use crate::assets::GameAssets;
use crate::audio::{AudioPlaybackOptions, spawn_audio};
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
use std::fmt::Write;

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
                    sync_android_phone_ui.after(sync_hud_overlay),
                    sync_document_overlay.after(sync_android_phone_ui),
                    sync_hunger_and_inventory_hud.after(sync_android_phone_ui),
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
    Home,
    Sms,
    Objective,
    Gallery,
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

#[derive(Component)]
struct PhoneBodyFrame;

#[derive(Component)]
struct PhoneHomeView;

#[derive(Component)]
struct PhoneAppView;

#[derive(Component)]
struct PhoneStatusClockText;

#[derive(Component)]
struct PhoneStatusBatteryText;

#[derive(Component)]
struct PhoneHomeClockText;

#[derive(Component)]
struct PhoneHomeSummaryText;

#[derive(Component)]
struct PhoneAppTitleText;

#[derive(Component)]
struct PhoneAppBackButton;

#[derive(Component)]
struct PhoneSmsBadgeRoot;

#[derive(Component)]
struct PhoneSmsBadgeText;

#[derive(Component, Clone, Copy)]
struct SignalBarSegment(u8);

#[derive(Component)]
struct DocumentOverlayRoot;

#[derive(Component)]
struct DocumentOverlayCard;

#[derive(Component)]
struct DocumentOverlayTitleText;

#[derive(Component)]
struct DocumentOverlaySubText;

#[derive(Component)]
struct DocumentOverlayBodyText;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PhoneUiAction {
    OpenPhone,
    OpenHome,
    OpenSms,
    OpenObjective,
    OpenGallery,
    OpenCamera,
    ClosePhone,
    ClosePhoneBackdrop,
    CloseDocumentOverlay,
    ContextAction,
    SnapPhoto,
    ScrollUp,
    ScrollDown,
    ToggleQuestPanel,
    PauseGame,
}

fn spawn_signal_bars(parent: &mut ChildSpawnerCommands, bar_width: f32, max_height: f32) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                column_gap: Val::Px(2.0),
                height: Val::Px(max_height),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|bars| {
            let heights = [0.34_f32, 0.56, 0.78, 1.0];
            for (idx, frac) in heights.iter().enumerate() {
                bars.spawn((
                    Node {
                        width: Val::Px(bar_width),
                        height: Val::Px((max_height * *frac).round()),
                        border_radius: BorderRadius::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(if idx < 2 {
                        Color::srgba(0.78, 0.98, 0.84, 0.96)
                    } else {
                        Color::srgba(0.60, 0.68, 0.64, 0.30)
                    }),
                    Pickable::IGNORE,
                    SignalBarSegment(idx as u8),
                ));
            }
        });
}

fn spawn_android_app_icon(
    parent: &mut ChildSpawnerCommands,
    label: &'static str,
    icon_handle: Option<Handle<Image>>,
    fallback_bg: Color,
    action: PhoneUiAction,
    is_sms: bool,
) {
    parent
        .spawn((
            Button,
            Interaction::None,
            Node {
                width: Val::Px(68.0),
                min_width: Val::Px(56.0),
                min_height: Val::Px(80.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(4.0)),
                border_radius: BorderRadius::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Pickable::default(),
            action,
        ))
        .with_children(|tile| {
            let mut icon_box = tile.spawn((
                Node {
                    width: Val::Px(50.0),
                    height: Val::Px(50.0),
                    border_radius: BorderRadius::all(Val::Px(13.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(if icon_handle.is_some() {
                    Color::NONE
                } else {
                    fallback_bg
                }),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
                Pickable::IGNORE,
            ));
            if let Some(handle) = icon_handle {
                icon_box.insert(ImageNode::new(handle));
            }
            if is_sms {
                icon_box.with_children(|badge_host| {
                    badge_host
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                right: Val::Px(-5.0),
                                top: Val::Px(-5.0),
                                min_width: Val::Px(20.0),
                                height: Val::Px(20.0),
                                padding: UiRect::horizontal(Val::Px(5.0)),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border_radius: BorderRadius::all(Val::Px(10.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.90, 0.20, 0.18)),
                            BorderColor::all(Color::srgb(0.98, 0.98, 0.98)),
                            Visibility::Hidden,
                            Pickable::IGNORE,
                            PhoneSmsBadgeRoot,
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new("1"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                                Pickable::IGNORE,
                                PhoneSmsBadgeText,
                            ));
                        });
                });
            }

            let mut label_cmd = tile.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.96, 0.98, 0.97)),
                TextShadow {
                    offset: Vec2::new(0.0, 1.2),
                    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                },
                Pickable::IGNORE,
            ));
            if is_sms {
                label_cmd.insert(PhoneSmsTabText);
            }
        });
}

fn setup_phone_hud(
    mut commands: Commands,
    phase: Res<GamePhase>,
    assets: Res<GameAssets>,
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
                    column_gap: Val::Px(10.0),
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
                spawn_signal_bars(pill, 3.0, 12.0);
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

    // --- UI HP ANDROID REALISTIS (Home Screen Wallpaper + Ikon Aplikasi + Klik Luar untuk Keluar) ---
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.02, 0.44)),
            Visibility::Hidden,
            Pickable::IGNORE,
            PhoneScreenRoot,
        ))
        .with_children(|overlay| {
            // Area luar HP: klik/ketuk di luar bingkai HP langsung menutup HP
            overlay.spawn((
                Button,
                Interaction::None,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                Pickable::default(),
                PhoneUiAction::ClosePhoneBackdrop,
            ));

            // Bingkai bodi smartphone Android matte-titanium (menyerap klik agar tidak menutup HP)
            overlay
                .spawn((
                    Node {
                        width: Val::Px(340.0),
                        max_width: Val::Percent(90.0),
                        height: Val::Px(640.0),
                        max_height: Val::Percent(89.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(3.0)),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(Val::Px(36.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.06, 0.07, 0.08)),
                    BorderColor::all(Color::srgba(0.32, 0.36, 0.40, 0.92)),
                    Pickable::default(),
                    PhoneBodyFrame,
                ))
                .with_children(|bezel| {
                    // Layar utama HP dengan wallpaper Android hutan malam hasil Gemini
                    let mut screen_cmd = bezel.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            overflow: Overflow::clip(),
                            border_radius: BorderRadius::all(Val::Px(26.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.05, 0.09, 0.11)),
                        Pickable::IGNORE,
                    ));
                    if let Some(wp) = assets.phone_wallpaper.clone() {
                        screen_cmd.insert(ImageNode::new(wp));
                    }
                    screen_cmd.with_children(|screen| {
                        // 1. Android Status Bar (Jam live kiri | Punch-hole kamera tengah | Bar Sinyal + Baterai kanan)
                        screen
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(34.0),
                                    padding: UiRect::axes(Val::Px(16.0), Val::Px(6.0)),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.02, 0.04, 0.05, 0.52)),
                                Pickable::IGNORE,
                            ))
                            .with_children(|sbar| {
                                sbar.spawn((
                                    Text::new("08:00"),
                                    TextFont {
                                        font_size: FontSize::Px(13.0),
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.95, 0.98, 0.96)),
                                    Pickable::IGNORE,
                                    PhoneStatusClockText,
                                ));
                                sbar.spawn((
                                    Node {
                                        width: Val::Px(11.0),
                                        height: Val::Px(11.0),
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.02, 0.02, 0.03)),
                                    BorderColor::all(Color::srgba(0.28, 0.34, 0.38, 0.85)),
                                    Pickable::IGNORE,
                                ));
                                sbar.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(7.0),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|right_ind| {
                                    spawn_signal_bars(right_ind, 3.0, 12.0);
                                    right_ind.spawn((
                                        Text::new("100%"),
                                        TextFont {
                                            font_size: FontSize::Px(12.0),
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.88, 0.97, 0.90)),
                                        Pickable::IGNORE,
                                        PhoneStatusBatteryText,
                                    ));
                                });
                            });

                        // 2. ANDROID HOME SCREEN (Wallpaper + Widget Jam + 3 Ikon Aplikasi)
                        screen
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    flex_grow: 1.0,
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    padding: UiRect {
                                        left: Val::Px(16.0),
                                        right: Val::Px(16.0),
                                        top: Val::Px(32.0),
                                        bottom: Val::Px(12.0),
                                    },
                                    ..default()
                                },
                                Visibility::Inherited,
                                Pickable::IGNORE,
                                PhoneHomeView,
                            ))
                            .with_children(|home| {
                                // Widget Jam Besar & Tanggal Android
                                home.spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: Val::Px(4.0),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|clock_box| {
                                    clock_box.spawn((
                                        Text::new("08:00"),
                                        TextFont {
                                            font_size: FontSize::Px(48.0),
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.97, 0.99, 0.98)),
                                        TextShadow {
                                            offset: Vec2::new(0.0, 2.0),
                                            color: Color::srgba(0.0, 0.0, 0.0, 0.65),
                                        },
                                        Pickable::IGNORE,
                                        PhoneHomeClockText,
                                    ));
                                    clock_box.spawn((
                                        Text::new("HARI 1  •  SIANG  •  POS SEKTOR IV"),
                                        TextFont {
                                            font_size: FontSize::Px(12.0),
                                            ..default()
                                        },
                                        TextColor(Color::srgba(0.86, 0.96, 0.90, 0.92)),
                                        TextShadow {
                                            offset: Vec2::new(0.0, 1.0),
                                            color: Color::srgba(0.0, 0.0, 0.0, 0.70),
                                        },
                                        Pickable::IGNORE,
                                        PhoneStatusText,
                                    ));
                                });

                                // Kartu ringkasan kaca transparan
                                home.spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(16.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.04, 0.08, 0.09, 0.56)),
                                    BorderColor::all(Color::srgba(0.65, 0.85, 0.76, 0.24)),
                                    Pickable::IGNORE,
                                ))
                                .with_children(|card| {
                                    card.spawn((
                                        Text::new("Pos Sektor IV • Sentuh ikon aplikasi"),
                                        TextFont {
                                            font_size: FontSize::Px(12.0),
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.90, 0.96, 0.93)),
                                        Pickable::IGNORE,
                                        PhoneHomeSummaryText,
                                    ));
                                });

                                // Bagian bawah Home Screen: Dock 3 Ikon Aplikasi + Petunjuk Keluar + Gesture Bar
                                home.spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: Val::Px(12.0),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|bottom| {
                                    bottom
                                        .spawn((
                                            Node {
                                                width: Val::Percent(100.0),
                                                padding: UiRect::axes(Val::Px(8.0), Val::Px(12.0)),
                                                border: UiRect::all(Val::Px(1.0)),
                                                border_radius: BorderRadius::all(Val::Px(22.0)),
                                                flex_direction: FlexDirection::Row,
                                                justify_content: JustifyContent::SpaceAround,
                                                align_items: AlignItems::Center,
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.05, 0.09, 0.10, 0.58)),
                                            BorderColor::all(Color::srgba(0.70, 0.88, 0.80, 0.20)),
                                            Pickable::IGNORE,
                                        ))
                                        .with_children(|dock| {
                                            spawn_android_app_icon(
                                                dock,
                                                "Pesan",
                                                assets.phone_icon_messages.clone(),
                                                Color::srgb(0.10, 0.62, 0.42),
                                                PhoneUiAction::OpenSms,
                                                true,
                                            );
                                            spawn_android_app_icon(
                                                dock,
                                                "Catatan",
                                                assets.phone_icon_notes.clone(),
                                                Color::srgb(0.84, 0.48, 0.10),
                                                PhoneUiAction::OpenObjective,
                                                false,
                                            );
                                            spawn_android_app_icon(
                                                dock,
                                                "Galeri",
                                                assets.phone_icon_gallery.clone(),
                                                Color::srgb(0.32, 0.22, 0.62),
                                                PhoneUiAction::OpenGallery,
                                                false,
                                            );
                                            spawn_android_app_icon(
                                                dock,
                                                "Kamera",
                                                assets.phone_icon_camera.clone(),
                                                Color::srgb(0.24, 0.34, 0.46),
                                                PhoneUiAction::OpenCamera,
                                                false,
                                            );
                                        });

                                    bottom.spawn((
                                        Text::new("Ketuk di luar HP untuk keluar"),
                                        TextFont {
                                            font_size: FontSize::Px(10.5),
                                            ..default()
                                        },
                                        TextColor(Color::srgba(0.82, 0.90, 0.86, 0.72)),
                                        Pickable::IGNORE,
                                    ));

                                    bottom.spawn((
                                        Node {
                                            width: Val::Px(104.0),
                                            height: Val::Px(4.0),
                                            border_radius: BorderRadius::all(Val::Px(2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.95, 0.98, 0.96, 0.78)),
                                        Pickable::IGNORE,
                                    ));
                                });
                            });

                        // 3. ANDROID APP VIEW (Halaman Aplikasi Pesan / Catatan Tugas)
                        screen
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    flex_grow: 1.0,
                                    min_height: Val::Px(0.0),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(8.0),
                                    padding: UiRect {
                                        left: Val::Px(12.0),
                                        right: Val::Px(12.0),
                                        top: Val::Px(8.0),
                                        bottom: Val::Px(10.0),
                                    },
                                    display: Display::None,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.05, 0.08, 0.08, 0.95)),
                                Visibility::Hidden,
                                Pickable::IGNORE,
                                PhoneAppView,
                            ))
                            .with_children(|app_view| {
                                app_view
                                    .spawn((
                                        Node {
                                            width: Val::Percent(100.0),
                                            padding: UiRect::axes(Val::Px(4.0), Val::Px(4.0)),
                                            column_gap: Val::Px(8.0),
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ))
                                    .with_children(|hdr| {
                                        hdr.spawn((
                                            Button,
                                            Interaction::None,
                                            Node {
                                                min_width: Val::Px(44.0),
                                                min_height: Val::Px(36.0),
                                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                                align_items: AlignItems::Center,
                                                justify_content: JustifyContent::Center,
                                                border_radius: BorderRadius::all(Val::Px(10.0)),
                                                border: UiRect::all(Val::Px(1.0)),
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.10, 0.17, 0.14, 0.92)),
                                            BorderColor::all(Color::srgba(0.32, 0.56, 0.44, 0.65)),
                                            Pickable::default(),
                                            PhoneAppBackButton,
                                            PhoneUiAction::OpenHome,
                                        ))
                                        .with_children(|b| {
                                            b.spawn((
                                                Text::new("< Home"),
                                                TextFont {
                                                    font_size: FontSize::Px(12.0),
                                                    ..default()
                                                },
                                                TextColor(Color::srgb(0.88, 0.97, 0.92)),
                                                Pickable::IGNORE,
                                            ));
                                        });

                                        hdr.spawn((
                                            Text::new("Pesan • Pak Hendra"),
                                            TextFont {
                                                font_size: FontSize::Px(14.5),
                                                ..default()
                                            },
                                            TextColor(Color::srgb(0.94, 0.98, 0.95)),
                                            Pickable::IGNORE,
                                            PhoneAppTitleText,
                                        ));
                                    });

                                app_view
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
                                            border_radius: BorderRadius::all(Val::Px(14.0)),
                                            ..default()
                                        },
                                        ScrollPosition::default(),
                                        PhoneScrollContainer,
                                        BackgroundColor(Color::srgba(0.08, 0.12, 0.11, 0.95)),
                                        BorderColor::all(Color::srgba(0.24, 0.42, 0.34, 0.55)),
                                        Pickable::IGNORE,
                                    ))
                                    .with_children(|body| {
                                        body.spawn((
                                            Text::new(""),
                                            TextFont {
                                                font_size: FontSize::Px(13.0),
                                                ..default()
                                            },
                                            TextColor(Color::srgb(0.90, 0.97, 0.92)),
                                            Pickable::IGNORE,
                                            PhoneBodyText,
                                        ));
                                    });

                                app_view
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
                                                        min_height: Val::Px(34.0),
                                                        padding: UiRect::axes(
                                                            Val::Px(10.0),
                                                            Val::Px(4.0),
                                                        ),
                                                        border: UiRect::all(Val::Px(1.0)),
                                                        align_items: AlignItems::Center,
                                                        justify_content: JustifyContent::Center,
                                                        border_radius: BorderRadius::all(
                                                            Val::Px(8.0),
                                                        ),
                                                        ..default()
                                                    },
                                                    BackgroundColor(Color::srgba(
                                                        0.09, 0.15, 0.12, 0.92,
                                                    )),
                                                    BorderColor::all(Color::srgba(
                                                        0.28, 0.50, 0.38, 0.65,
                                                    )),
                                                    Pickable::default(),
                                                    act,
                                                ))
                                                .with_children(|btn| {
                                                    btn.spawn((
                                                        Text::new(label),
                                                        TextFont {
                                                            font_size: FontSize::Px(11.0),
                                                            ..default()
                                                        },
                                                        TextColor(Color::srgb(0.84, 0.96, 0.88)),
                                                        Pickable::IGNORE,
                                                    ));
                                                });
                                        }
                                    });

                                app_view
                                    .spawn((
                                        Button,
                                        Interaction::None,
                                        Node {
                                            width: Val::Percent(100.0),
                                            min_width: Val::Px(44.0),
                                            min_height: Val::Px(40.0),
                                            height: Val::Px(40.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(12.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.12, 0.48, 0.28, 0.96)),
                                        BorderColor::all(Color::srgba(0.45, 0.92, 0.62, 0.88)),
                                        Visibility::Hidden,
                                        Pickable::default(),
                                        PhoneActionButton,
                                        PhoneUiAction::ContextAction,
                                    ))
                                    .with_children(|btn| {
                                        btn.spawn((
                                            Text::new("Lanjut"),
                                            TextFont {
                                                font_size: FontSize::Px(13.5),
                                                ..default()
                                            },
                                            TextColor(Color::srgb(0.96, 1.0, 0.97)),
                                            Pickable::IGNORE,
                                            PhoneActionButtonText,
                                        ));
                                    });

                                app_view
                                    .spawn((
                                        Node {
                                            width: Val::Percent(100.0),
                                            padding: UiRect::top(Val::Px(4.0)),
                                            justify_content: JustifyContent::SpaceAround,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ))
                                    .with_children(|nav| {
                                        for (lbl, act) in [
                                            ("◀", PhoneUiAction::OpenHome),
                                            ("●", PhoneUiAction::OpenHome),
                                            ("✕", PhoneUiAction::ClosePhone),
                                        ] {
                                            nav.spawn((
                                                Button,
                                                Interaction::None,
                                                Node {
                                                    width: Val::Px(56.0),
                                                    height: Val::Px(28.0),
                                                    align_items: AlignItems::Center,
                                                    justify_content: JustifyContent::Center,
                                                    border_radius: BorderRadius::all(Val::Px(8.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(
                                                    1.0, 1.0, 1.0, 0.06,
                                                )),
                                                Pickable::default(),
                                                act,
                                            ))
                                            .with_children(|nb| {
                                                nb.spawn((
                                                    Text::new(lbl),
                                                    TextFont {
                                                        font_size: FontSize::Px(13.0),
                                                        ..default()
                                                    },
                                                    TextColor(Color::srgba(
                                                        0.90, 0.96, 0.92, 0.85,
                                                    )),
                                                    Pickable::IGNORE,
                                                ));
                                            });
                                        }
                                    });
                            });
                    });
                });
        });

    // --- OVERLAY BACA DOKUMEN & PEMUTAR KASET DIEGETIC ---
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.02, 0.68)),
            Visibility::Hidden,
            Pickable::IGNORE,
            DocumentOverlayRoot,
        ))
        .with_children(|ov| {
            ov.spawn((
                Node {
                    width: Val::Px(460.0),
                    max_width: Val::Percent(92.0),
                    padding: UiRect::all(Val::Px(22.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.11, 0.09, 0.07, 0.97)),
                BorderColor::all(Color::srgba(0.66, 0.56, 0.40, 0.85)),
                Pickable::default(),
                DocumentOverlayCard,
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("DOKUMEN ARSIP"),
                    TextFont {
                        font_size: FontSize::Px(17.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.96, 0.89, 0.74)),
                    Pickable::IGNORE,
                    DocumentOverlayTitleText,
                ));
                card.spawn((
                    Text::new("Pos Sektor IV"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.76, 0.72, 0.60)),
                    Pickable::IGNORE,
                    DocumentOverlaySubText,
                ));
                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(1.5),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.62, 0.52, 0.36, 0.45)),
                    Pickable::IGNORE,
                ));
                card.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.93, 0.90, 0.84)),
                    Pickable::IGNORE,
                    DocumentOverlayBodyText,
                ));
                card.spawn((
                    Button,
                    Interaction::None,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(40.0),
                        margin: UiRect::top(Val::Px(6.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.22, 0.17, 0.12, 0.95)),
                    BorderColor::all(Color::srgba(0.72, 0.60, 0.42, 0.80)),
                    Pickable::default(),
                    PhoneUiAction::CloseDocumentOverlay,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new("Tutup Dokumen [Esc]"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.92, 0.84)),
                        Pickable::IGNORE,
                    ));
                });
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
                        PhoneUiAction::OpenHome,
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("Beranda"),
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
    if let Some(entity) = spawn_audio(commands, assets, cue, AudioPlaybackOptions::once(), None) {
        commands.entity(entity).insert(crate::TransientGameplayAudio);
    }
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
    mut doc_overlay: ResMut<crate::DocumentOverlayState>,
    phone_body_q: Query<
        (&UiGlobalTransform, &ComputedNode, &InheritedVisibility),
        (With<PhoneBodyFrame>, Without<PhoneUiAction>),
    >,
    mut toggle_cooldown: Local<f32>,
) {
    *toggle_cooldown = (*toggle_cooldown - ui.time.delta_secs()).max(0.0);
    let mut touch_starts = [Vec2::ZERO; 10];
    let mut touch_count = 0usize;
    for ev in ui.touch_ev.read() {
        if ev.phase == TouchPhase::Started && touch_count < touch_starts.len() {
            touch_starts[touch_count] = ev.position;
            touch_count += 1;
        }
    }
    if ui.paused.0 {
        return;
    }
    let active_touches = &touch_starts[..touch_count];
    let mut fired_entities = [Entity::PLACEHOLDER; 16];
    let mut fired_count = 0usize;
    let phone_body_rect = phone_body_q.single().ok().and_then(|(gt, comp, vis)| {
        if vis.get() {
            let inv = comp.inverse_scale_factor();
            Some((gt.affine().translation * inv, comp.size() * 0.5 * inv))
        } else {
            None
        }
    });

    for (entity, interaction, action, gt, computed, vis) in &ui.interactions {
        let inv_scale = computed.inverse_scale_factor();
        let center = gt.affine().translation * inv_scale;
        let half = computed.size() * 0.5 * inv_scale;
        let touch_pressed = if *action == PhoneUiAction::ClosePhoneBackdrop {
            vis.get()
                && active_touches.iter().any(|p| {
                    phone_body_rect.is_none_or(|(bc, bh)| {
                        (p.x - bc.x).abs() > bh.x || (p.y - bc.y).abs() > bh.y
                    })
                })
        } else {
            vis.get()
                && active_touches.iter().any(|p| {
                    (p.x - center.x).abs() <= half.x + 14.0
                        && (p.y - center.y).abs() <= half.y + 14.0
                })
        };
        let ui_pressed = vis.get() && *interaction == Interaction::Pressed;
        if !(touch_pressed || ui_pressed) || fired_entities[..fired_count].contains(&entity) {
            continue;
        }
        if fired_count < fired_entities.len() {
            fired_entities[fired_count] = entity;
            fired_count += 1;
        }
        match action {
            PhoneUiAction::OpenPhone => {
                if *ui.phase == GamePhase::Playing && *toggle_cooldown <= 0.0 {
                    ui.phone.is_open = !ui.phone.is_open;
                    if ui.phone.is_open {
                        ui.phone.active_tab = PhoneTab::Home;
                    }
                    ui.phone.dirty_screen = true;
                    *toggle_cooldown = 0.22;
                    ui.controls.phone_just_pressed = false;
                    ui.controls.advance_just_pressed = false;
                }
            }
            PhoneUiAction::OpenHome => {
                if *ui.phase == GamePhase::Playing && *toggle_cooldown <= 0.0 {
                    ui.phone.is_open = true;
                    ui.phone.active_tab = PhoneTab::Home;
                    ui.phone.dirty_screen = true;
                    *toggle_cooldown = 0.16;
                    ui.controls.phone_just_pressed = false;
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
            PhoneUiAction::OpenGallery => {
                ui.phone.is_open = true;
                ui.phone.active_tab = PhoneTab::Gallery;
                ui.phone.dirty_screen = true;
                *toggle_cooldown = 0.22;
                ui.controls.phone_just_pressed = false;
            }
            PhoneUiAction::CloseDocumentOverlay => {
                doc_overlay.close();
                *toggle_cooldown = 0.18;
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
            PhoneUiAction::ClosePhone | PhoneUiAction::ClosePhoneBackdrop => {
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

fn extract_clock_parts(
    cycle: Option<&DayNightCycle>,
    mission: &MissionState,
) -> (u32, bool, u32, u32, bool) {
    if let Some(c) = cycle {
        let h_wrapped = c.hour_of_day.rem_euclid(24.0);
        let hour = (h_wrapped.floor() as u32) % 24;
        let minute = ((h_wrapped.fract() * 60.0).floor() as u32) % 60;
        (c.day_number, c.is_daytime(), hour, minute, false)
    } else {
        let hour = u32::from(mission.chapter_time_minutes / 60);
        let minute = u32::from(mission.chapter_time_minutes % 60);
        (1, mission.is_daytime, hour, minute, true)
    }
}

#[allow(clippy::too_many_arguments)]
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
    mut last_counts: Local<Option<(usize, usize)>>,
) {
    if let Ok(mut toggle_txt) = toggle_q.single_mut() {
        let is_day = cycle.as_ref().map_or(mission.is_daytime, |c| c.is_daytime());
        let counts = if is_day {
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
        if *last_counts != Some(counts) {
            *last_counts = Some(counts);
            toggle_txt.0.clear();
            let _ = write!(toggle_txt.0, "Quest {}/{}", counts.0, counts.1);
        }
    }
    if let Ok((mut dd_node, mut dd_vis)) = dropdown_q.single_mut() {
        let show =
            *phase == GamePhase::Playing && !paused.0 && !phone.is_open && !phone.quest_collapsed;
        let desired_display = if show { Display::Flex } else { Display::None };
        let desired_vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if dd_node.display != desired_display {
            dd_node.display = desired_display;
        }
        if *dd_vis != desired_vis {
            *dd_vis = desired_vis;
        }
    }
}

#[allow(clippy::too_many_arguments)]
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
    mut last_clock_key: Local<Option<(u32, u32, u32, bool)>>,
) {
    let show_clock = *phase == GamePhase::Playing && !paused.0 && !phone.is_open;
    if let Ok(mut c_vis) = clock_root_q.single_mut() {
        let desired_vis = if show_clock {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *c_vis != desired_vis {
            *c_vis = desired_vis;
        }
    }
    if show_clock {
        if let Ok(mut c_txt) = clock_text_q.single_mut() {
            let (day_num, _is_day, hour, minute, wib) =
                extract_clock_parts(cycle.as_deref(), &mission);
            let clock_key = (day_num, hour, minute, wib);
            if *last_clock_key != Some(clock_key) {
                *last_clock_key = Some(clock_key);
                c_txt.0.clear();
                if wib {
                    let _ = write!(c_txt.0, "DAY {day_num}  •  {hour:02}:{minute:02} WIB");
                } else {
                    let _ = write!(c_txt.0, "DAY {day_num}  •  {hour:02}:{minute:02}");
                }
            }
        }
    }

    if phase.is_pregame() {
        if let Ok((mut vis, mut node)) = root_q.single_mut() {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        if let Ok((mut vis, mut node)) = sec_root_q.single_mut() {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        return;
    }

    let banner = &mut *banner;
    if !mission.status_hint.is_empty() && mission.status_hint != banner.last_text {
        if !banner.timer.is_finished() && !banner.last_text.is_empty() {
            banner.secondary_text.clear();
            banner.secondary_text.push_str(&banner.last_text);
            banner.secondary_timer = banner.timer.clone();
            if let Ok(mut sec_txt) = sec_text_q.single_mut() {
                sec_txt.0.clear();
                sec_txt.0.push_str(&banner.secondary_text);
            }
        }
        banner.last_text.clear();
        banner.last_text.push_str(&mission.status_hint);
        banner.timer.reset();
        if let Ok(mut txt) = text_q.single_mut() {
            txt.0.clear();
            txt.0.push_str(&banner.last_text);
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
        let desired_vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let desired_display = if show { Display::Flex } else { Display::None };
        if *vis != desired_vis {
            *vis = desired_vis;
        }
        if node.display != desired_display {
            node.display = desired_display;
        }
    }

    if let Ok((mut vis, mut node)) = sec_root_q.single_mut() {
        let show_sec = *phase == GamePhase::Playing
            && !paused.0
            && !phone.is_open
            && !banner.secondary_timer.is_finished()
            && !banner.secondary_text.is_empty();
        let desired_vis = if show_sec {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let desired_display = if show_sec { Display::Flex } else { Display::None };
        if *vis != desired_vis {
            *vis = desired_vis;
        }
        if node.display != desired_display {
            node.display = desired_display;
        }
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
            phone.active_tab = PhoneTab::Home;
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
                    PhoneTab::Home => (12, 24, 30),
                    PhoneTab::Sms => (10, 22, 16),
                    PhoneTab::Objective => (14, 24, 20),
                    PhoneTab::Gallery => (16, 14, 28),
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
        PhoneTab::Home => {
            fill_rect(data, w, h, 56, 76, 144, 26, [220, 238, 230]);
            fill_rect(data, w, h, 78, 114, 100, 10, [140, 190, 170]);
            fill_rect(data, w, h, 24, 316, 56, 56, [30, 175, 118]);
            fill_rect(data, w, h, 100, 316, 56, 56, [226, 138, 34]);
            fill_rect(data, w, h, 176, 316, 56, 56, [74, 106, 138]);
        }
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
        PhoneTab::Gallery => {
            fill_rect(data, w, h, 18, 52, 220, 26, [52, 38, 92]);
            for i in 0..3 {
                let y0 = 92 + i * 74;
                fill_rect(data, w, h, 20, y0, 216, 62, [30, 26, 50]);
                fill_rect(data, w, h, 28, y0 + 10, 56, 42, [70, 95, 118]);
                fill_rect(data, w, h, 96, y0 + 16, 126, 8, [195, 188, 235]);
                fill_rect(data, w, h, 96, y0 + 34, 96, 6, [145, 140, 185]);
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

fn pack_mission_hud_bits(mission: &MissionState, briefing_complete: bool) -> u32 {
    let flags: [bool; 28] = [
        briefing_complete,
        mission.boundary_posts_inspected[0],
        mission.boundary_posts_inspected[1],
        mission.boundary_posts_inspected[2],
        mission.boundary_posts_inspected[3],
        mission.logging_evidence_found,
        mission.logging_evidence_reported,
        mission.day_shift_reported,
        mission.generator_running,
        mission.house_lights_on,
        mission.radio_instructions_received,
        mission.generator_photographed,
        mission.report_sent,
        mission.night_anomaly_photographed,
        mission.powered_huts[0],
        mission.powered_huts[1],
        mission.powered_huts[2],
        mission.final_return_sms_received,
        mission.returned_to_post,
        mission.inspected_logbook,
        mission.archive_tape_played,
        mission.warning_note_read,
        mission.kitchen_window_checked,
        mission.day2_patok_rechecked,
        mission.day2_supply_collected,
        mission.day2_darma_note_read,
        mission.day3_fuel_refilled,
        mission.day3_sos_received,
    ];
    let mut bits = 0u32;
    for (idx, flag) in flags.into_iter().enumerate() {
        if flag {
            bits |= 1u32 << idx;
        }
    }
    bits
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TopQuestCacheKey {
    phase: GamePhase,
    is_ch2: bool,
    cur_day: u32,
    is_day: bool,
    mission_bits: u32,
    day3_lines_repaired: u8,
    ch2_flags: u8,
    ch2_signal_dist_m: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PhoneBodyCacheKey {
    phase: GamePhase,
    active_tab: PhoneTab,
    cutscene_step: usize,
    incoming_len: usize,
    last_incoming_ptr: usize,
    typing_dots_state: u8,
    low_battery: bool,
    day_num: u32,
    is_day: bool,
    mission_bits: u32,
    day3_lines_repaired: u8,
}

#[derive(Default)]
struct HudOverlayCache {
    last_hp: Option<u32>,
    last_stamina: Option<(bool, bool, u32)>,
    last_top_quest: Option<TopQuestCacheKey>,
    last_unread_badge: Option<u32>,
    last_crosshair_target: Option<bool>,
    last_vf_meta: Option<(u32, u32, bool, i32, i32, bool)>,
    last_vf_status: Option<(Option<CameraTargetKind>, bool)>,
    last_phone_status: Option<(u32, bool, u32, u32, bool, u8, u8)>,
    last_sms_tab_unread: Option<u32>,
    last_phone_body: Option<PhoneBodyCacheKey>,
    last_action_label: Option<&'static str>,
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
    ext_story: Option<Res<crate::ExtendedStoryState>>,
    cycle: Option<Res<DayNightCycle>>,
    stamina: Option<Res<StaminaState>>,
    contextual: Option<Res<ContextualTarget>>,
    mut hud: HudCoreQueries,
    mut phone_ui: PhoneUiQueries,
    mut cache: Local<HudOverlayCache>,
) {
    let battery_percent = (phone.battery.clamp(0.0, 1.0) * 100.0).round() as u8;
    let low_battery = phone.battery <= 0.2;
    let (day_num, is_day, clock_hour, clock_min, clock_wib) =
        extract_clock_parts(cycle.as_deref(), &mission);
    let mission_bits = pack_mission_hud_bits(&mission, intro_journey.briefing_complete);

    let health_pct = mission.health.clamp(0.0, 100.0);
    let health_u32 = health_pct.round() as u32;
    if let Ok(mut hp_txt) = hud.health_text_q.single_mut() {
        if cache.last_hp != Some(health_u32) {
            cache.last_hp = Some(health_u32);
            hp_txt.0.clear();
            let _ = write!(hp_txt.0, "Nyawa: {health_u32}/100");
        }
    }
    if let Ok(mut hp_bar) = hud.health_bar_q.single_mut() {
        let desired_w = Val::Percent(health_pct);
        if hp_bar.width != desired_w {
            hp_bar.width = desired_w;
        }
    }

    let stamina_frac = stamina.as_ref().map_or(1.0, |s| s.current.clamp(0.0, 1.0));
    let stamina_locked = stamina.as_ref().is_some_and(|s| s.exhausted_locked);
    let stamina_exhausted = stamina
        .as_ref()
        .is_some_and(|s| s.exhausted || s.exhausted_locked);
    let stamina_u32 = (stamina_frac * 100.0).round() as u32;
    if let Ok(mut st_txt) = hud.stamina_text_q.single_mut() {
        let st_key = (stamina_locked, stamina_exhausted, stamina_u32);
        if cache.last_stamina != Some(st_key) {
            cache.last_stamina = Some(st_key);
            st_txt.0.clear();
            if stamina_locked {
                st_txt.0.push_str("Napas: LELAH!");
            } else if stamina_exhausted {
                st_txt.0.push_str("Napas: ENGAH");
            } else {
                let _ = write!(st_txt.0, "Napas: {stamina_u32}%");
            }
        }
    }
    if let Ok((mut st_bar, mut st_col)) = hud.stamina_bar_q.single_mut() {
        let desired_w = Val::Percent(stamina_frac * 100.0);
        if st_bar.width != desired_w {
            st_bar.width = desired_w;
        }
        let desired_col = if stamina_exhausted {
            Color::srgb(0.88, 0.34, 0.22)
        } else {
            Color::srgb(0.24, 0.78, 0.66)
        };
        if st_col.0 != desired_col {
            st_col.0 = desired_col;
        }
    }

    if let Ok(mut top_text) = hud.top_q.single_mut() {
        let is_ch2 = active_world
            .as_deref()
            .copied()
            .unwrap_or(ActiveWorld::Chapter1)
            == ActiveWorld::Chapter2;
        let (camp_clue_found, badge_clue_found, log_book_found, signal_dist_m) = ch2_mission
            .as_deref()
            .map_or((false, false, false, 0), |c| {
                let dist = if c.camp_clue_found && !c.log_book_found {
                    c.signal_distance_m.round_ties_even() as i32
                } else {
                    0
                };
                (
                    c.camp_clue_found,
                    c.badge_clue_found,
                    c.log_book_found,
                    dist,
                )
            });
        let ch2_flags = u8::from(camp_clue_found)
            | (u8::from(badge_clue_found) << 1)
            | (u8::from(log_book_found) << 2);
        let top_key = TopQuestCacheKey {
            phase: *phase,
            is_ch2,
            cur_day: day_num,
            is_day,
            mission_bits,
            day3_lines_repaired: mission.day3_lines_repaired,
            ch2_flags,
            ch2_signal_dist_m: signal_dist_m,
        };
        if cache.last_top_quest != Some(top_key) {
            cache.last_top_quest = Some(top_key);
            top_text.0.clear();
            match *phase {
                GamePhase::Loading => top_text.0.push_str("MEMUAT..."),
                GamePhase::MainMenu => top_text.0.push_str("MENU UTAMA"),
                GamePhase::IntroSmsCutscene => top_text
                    .0
                    .push_str("SERAH TERIMA POS\n[ ] Buka pesan Pak Hendra di HP"),
                GamePhase::ChapterComplete => top_text.0.push_str("CHAPTER 1 SELESAI"),
                GamePhase::GameOver => top_text.0.push_str("GAME OVER"),
                GamePhase::Playing => {
                    if is_ch2 {
                        let q1 = if camp_clue_found { "x" } else { " " };
                        let q2 = if badge_clue_found { "x" } else { " " };
                        let q3 = if log_book_found { "x" } else { " " };
                        let _ = write!(
                            top_text.0,
                            "HUTAN LARANGAN (Ch. 2):\n[{q1}] Periksa Kamp Pembalak\n[{q2}] Cek Jejak Petugas (Lencana)\n[{q3}] Ambil Buku Log di Gua"
                        );
                        if camp_clue_found && !log_book_found {
                            let _ = write!(
                                top_text.0,
                                "\nSinyal SOS Pak Darma: {signal_dist_m} m"
                            );
                        }
                    } else if day_num == 2 {
                        let q1 = if mission.day2_patok_rechecked { "x" } else { " " };
                        let q2 = if mission.day2_supply_collected { "x" } else { " " };
                        let q3 = if mission.day2_darma_note_read { "x" } else { " " };
                        let _ = write!(
                            top_text.0,
                            "Misi Hari 2:\n[{q1}] Cek ulang Patok 3 (dirusak)\n[{q2}] Ambil Logistik di depan pos\n[{q3}] Baca arsip Pak Darma & tidur"
                        );
                    } else if day_num >= 3 {
                        let q1 = if mission.day3_fuel_refilled { "x" } else { " " };
                        let q2 = if mission.day3_lines_repaired >= 2 { "x" } else { " " };
                        let q3 = if mission.day3_sos_received { "x" } else { " " };
                        let _ = write!(
                            top_text.0,
                            "Misi Hari 3:\n[{q1}] Isi ulang solar genset\n[{q2}] Perbaiki jalur listrik ({}/2)\n[{q3}] Masuk Gerbang Hutan Larangan",
                            mission.day3_lines_repaired
                        );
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
                        let _ = write!(
                            top_text.0,
                            "Misi Hari 1:\n[{q_sms}] Baca penugasan Pak Hendra\n[{q_patok}] Cek 4 Patok Batas ({}/4)\n[{q_foto}] Laporkan kerusakan hutan Patok 3\n[{q_shift}] Lapor shift selesai via HP & tidur",
                            mission.boundary_posts_inspected_count(),
                        );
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
                        let _ = write!(
                            top_text.0,
                            "Misi Malam:\n[{q_power}] Nyalakan genset, lampu & HT\n[{q_cables}] Sambungkan kabel 3 gubuk ({}/3)\n[{q_archive}] Investigasi arsip & jendela dapur",
                            mission.powered_hut_count(),
                        );
                    }
                }
            }
        }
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
        let desired_left = Val::Px(16.0 + shake_x);
        let desired_top = Val::Px(28.0 + shake_y);
        if node.left != desired_left {
            node.left = desired_left;
        }
        if node.top != desired_top {
            node.top = desired_top;
        }
        let desired_vis = if hide_gameplay_hud {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != desired_vis {
            *visibility = desired_vis;
        }
    }

    let show_top_buttons = *phase == GamePhase::Playing && !phone.is_open && !paused.0;
    let desired_btn_vis = if show_top_buttons {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    if let Ok(mut vis) = hud.pause_btn_q.single_mut() {
        if *vis != desired_btn_vis {
            *vis = desired_btn_vis;
        }
    }

    if let Ok(mut vis) = hud.quest_btn_q.single_mut() {
        if *vis != desired_btn_vis {
            *vis = desired_btn_vis;
        }
    }

    if let Ok((mut vis, mut bg, mut border)) = hud.badge_btn_q.single_mut() {
        let desired_badge_vis = if cfg!(not(target_os = "android")) && show_top_buttons {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != desired_badge_vis {
            *vis = desired_badge_vis;
        }
        let (desired_bg, desired_border) = if phone.unread_messages > 0 {
            (
                Color::srgba(0.14, 0.42, 0.24, 0.94),
                BorderColor::all(Color::srgba(0.45, 0.96, 0.62, 0.95)),
            )
        } else {
            (
                Color::srgba(0.04, 0.08, 0.06, 0.84),
                BorderColor::all(Color::srgba(0.32, 0.68, 0.45, 0.80)),
            )
        };
        if bg.0 != desired_bg {
            bg.0 = desired_bg;
        }
        if *border != desired_border {
            *border = desired_border;
        }
    }
    if let Ok(mut badge_txt) = hud.badge_text_q.single_mut() {
        if cache.last_unread_badge != Some(phone.unread_messages) {
            cache.last_unread_badge = Some(phone.unread_messages);
            badge_txt.0.clear();
            if phone.unread_messages > 0 {
                let _ = write!(badge_txt.0, "PESAN BARU ({}) [H]", phone.unread_messages);
            } else {
                badge_txt.0.push_str("HP BIMA [H]");
            }
        }
    }

    let show_camera_vf =
        *phase == GamePhase::Playing && phone.is_open && phone.active_tab == PhoneTab::Camera;
    let show_phone_screen = phase.is_in_gameplay()
        && !show_camera_vf
        && ((*phase == GamePhase::IntroSmsCutscene && intro_journey.arrived)
            || *phase == GamePhase::ChapterComplete
            || phone.is_open);

    if let Ok((mut vis, mut ch_node, mut ch_bg)) = hud.crosshair_q.single_mut() {
        let desired_vis = if show_top_buttons && !show_phone_screen {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *vis != desired_vis {
            *vis = desired_vis;
        }
        let has_target = contextual.as_ref().is_some_and(|c| c.label.is_some());
        if cache.last_crosshair_target != Some(has_target) {
            cache.last_crosshair_target = Some(has_target);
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
    }

    if let Ok(mut vis) = phone_ui.phone_root_q.single_mut() {
        let desired_vis = if show_phone_screen {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *vis != desired_vis {
            *vis = desired_vis;
        }
    }

    if let Ok(mut vis) = phone_ui.viewfinder_root_q.single_mut() {
        let desired_vis = if show_camera_vf {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *vis != desired_vis {
            *vis = desired_vis;
        }
    }

    if show_camera_vf {
        let bracket_col = BorderColor::all(if phone.camera_target_locked {
            Color::srgba(0.25, 0.95, 0.45, 0.95)
        } else {
            Color::srgba(0.92, 0.96, 0.92, 0.85)
        });
        for mut b_col in &mut phone_ui.bracket_q {
            if *b_col != bracket_col {
                *b_col = bracket_col;
            }
        }
        if let Ok(mut meta_txt) = phone_ui.vf_meta_q.single_mut() {
            let pos = hud
                .player_q
                .single()
                .map_or(Vec3::ZERO, |tf| tf.translation);
            let pos_x_tenths = (pos.x * 10.0).round() as i32;
            let pos_z_tenths = (pos.z * 10.0).round() as i32;
            let flash_active = phone.camera_flash_timer > 0.0;
            let meta_key = (
                clock_hour,
                clock_min,
                clock_wib,
                pos_x_tenths,
                pos_z_tenths,
                flash_active,
            );
            if cache.last_vf_meta != Some(meta_key) {
                cache.last_vf_meta = Some(meta_key);
                let flash_str = if flash_active { "AKTIF" } else { "AUTO" };
                meta_txt.0.clear();
                if clock_wib {
                    let _ = write!(
                        meta_txt.0,
                        "{clock_hour:02}:{clock_min:02} WIB | X: {:.1}  Z: {:.1} | FLASH: {flash_str}",
                        pos.x, pos.z
                    );
                } else {
                    let _ = write!(
                        meta_txt.0,
                        "{clock_hour:02}:{clock_min:02} | X: {:.1}  Z: {:.1} | FLASH: {flash_str}",
                        pos.x, pos.z
                    );
                }
            }
        }
        if let Ok(mut status_txt) = phone_ui.vf_status_q.single_mut() {
            let vf_status_key = (phone.camera_target_kind, mission.generator_running);
            if cache.last_vf_status != Some(vf_status_key) {
                cache.last_vf_status = Some(vf_status_key);
                let label = match phone.camera_target_kind {
                    Some(CameraTargetKind::Generator) => {
                        if !mission.generator_running {
                            "TERKUNCI: GENSET (Mati — nyalakan dulu dengan [E])"
                        } else {
                            "TERKUNCI: GENSET MENYALA — Tekan Jepret Foto!"
                        }
                    }
                    Some(CameraTargetKind::LoggingStump) => {
                        "TERKUNCI: TUNGGUL PEMBALAKAN PATOK 3 — Tekan Jepret Foto!"
                    }
                    Some(CameraTargetKind::NightAnomaly) => {
                        "TERKUNCI: ANOMALI MALAM — Tekan Jepret Foto!"
                    }
                    None => "Arahkan bidikan ke Genset, Tunggul Patok 3, atau Anomali Malam.",
                };
                status_txt.0.clear();
                status_txt.0.push_str(label);
            }
        }
    }

    if show_phone_screen {
        let phase_time_str = if is_day { "SIANG" } else { "MALAM" };
        if let Ok(mut status_txt) = phone_ui.phone_status_q.single_mut() {
            let status_key = (
                day_num,
                is_day,
                clock_hour,
                clock_min,
                clock_wib,
                phone.signal_bars,
                battery_percent,
            );
            if cache.last_phone_status != Some(status_key) {
                cache.last_phone_status = Some(status_key);
                status_txt.0.clear();
                let _ = write!(
                    status_txt.0,
                    "HARI {day_num}  •  {phase_time_str}  •  POS SEKTOR IV"
                );
            }
        }
        if let Ok(mut sms_tab_txt) = phone_ui.sms_tab_q.single_mut() {
            if cache.last_sms_tab_unread != Some(phone.unread_messages) {
                cache.last_sms_tab_unread = Some(phone.unread_messages);
                sms_tab_txt.0.clear();
                if phone.unread_messages > 0 {
                    let _ = write!(sms_tab_txt.0, "Pesan ({})", phone.unread_messages);
                } else {
                    sms_tab_txt.0.push_str("Pesan");
                }
            }
        }

        let action_label: Option<&'static str> = if *phase == GamePhase::IntroSmsCutscene {
            let count = phone.cutscene_step.min(INTRO_DIALOGUE_LINES.len());
            Some(if count < INTRO_DIALOGUE_LINES.len() {
                "Lanjut Pesan [Enter]"
            } else {
                "Mulai Tugas Jaga [Enter]"
            })
        } else if *phase != GamePhase::ChapterComplete && phone.active_tab == PhoneTab::Sms {
            if (mission.logging_evidence_found && !mission.logging_evidence_reported)
                || (mission.generator_photographed && !mission.report_sent)
            {
                Some("Kirim Konfirmasi Tugas [Enter]")
            } else if mission.boundary_patrol_complete()
                && mission.logging_evidence_reported
                && !mission.day_shift_reported
            {
                Some("Lapor Shift Selesai [Enter]")
            } else {
                None
            }
        } else {
            None
        };

        if let Ok(mut body_txt) = phone_ui.phone_body_q.single_mut() {
            let typing_dots_state = if phone.typing_active {
                1 + (((phone.typing_elapsed * 2.0) as usize % 3) as u8)
            } else {
                0
            };
            let body_key = PhoneBodyCacheKey {
                phase: *phase,
                active_tab: phone.active_tab,
                cutscene_step: phone.cutscene_step,
                incoming_len: phone.incoming_messages.len(),
                last_incoming_ptr: phone
                    .incoming_messages
                    .last()
                    .map_or(0, |s| s.as_ptr() as usize),
                typing_dots_state,
                low_battery,
                day_num,
                is_day,
                mission_bits,
                day3_lines_repaired: mission.day3_lines_repaired,
            };
            if cache.last_phone_body != Some(body_key) {
                cache.last_phone_body = Some(body_key);
                body_txt.0.clear();
                if *phase == GamePhase::IntroSmsCutscene {
                    let count = phone.cutscene_step.min(INTRO_DIALOGUE_LINES.len());
                    body_txt.0.push_str(
                        "CHAT PAK HENDRA — SERAH TERIMA POS\n----------------------------------------\n",
                    );
                    for (i, line) in INTRO_DIALOGUE_LINES.iter().take(count).enumerate() {
                        if i > 0 {
                            body_txt.0.push('\n');
                        }
                        body_txt.0.push_str("Pak Hendra: \"");
                        body_txt.0.push_str(line);
                        body_txt.0.push_str("\"\n");
                    }
                } else if *phase == GamePhase::ChapterComplete {
                    body_txt.0.push_str(
                        "CHAT PAK HENDRA — SHIFT MALAM SELESAI\n----------------------------------------\n[3/3 GUBUK MENYALA | ARSIP DIPERIKSA | JENDELA DAPUR DIPERIKSA]\n\nPak Hendra: \"Terima kasih, Bima. Tetap di dalam pos sampai regu pagi tiba.\"\n\n=== CHAPTER 1 SELESAI ===",
                    );
                } else {
                    match phone.active_tab {
                        PhoneTab::Sms => {
                            body_txt.0.push_str(
                                "CHAT PAK HENDRA\n----------------------------------------\n",
                            );
                            for line in &INTRO_DIALOGUE_LINES {
                                body_txt.0.push_str("Pak Hendra: ");
                                body_txt.0.push_str(line);
                                body_txt.0.push('\n');
                            }
                            if mission.generator_photographed || mission.report_sent {
                                body_txt.0.push_str(
                                    "\nBima: [Foto] Genset menyala sudah dikirim, Pak.\n",
                                );
                            }
                            if mission.logging_evidence_reported {
                                body_txt.0.push_str(
                                    "\nBima: [Foto] Bukti tunggul pembalakan Patok 3 sudah dikirim, Pak.\n",
                                );
                            }
                            if mission.day_shift_reported {
                                body_txt.0.push_str(
                                    "\nBima: Shift sore selesai, Pak. Semua patok sudah dicek dan kerusakan hutan sudah dilaporkan.\n",
                                );
                            }
                            if mission.night_anomaly_photographed {
                                body_txt.0.push_str(
                                    "\nBima: [Foto] Sosok anomali malam di sekitar pos tertangkap kamera!\n",
                                );
                            }
                            for reply in &phone.incoming_messages {
                                body_txt.0.push_str("\nPak Hendra: \"");
                                body_txt.0.push_str(reply);
                                body_txt.0.push_str("\"\n");
                            }
                            if phone.typing_active {
                                body_txt.0.push_str("\nPak Hendra sedang mengetik");
                                body_txt.0.push_str(typing_dots(phone.typing_elapsed));
                            }
                            if low_battery {
                                body_txt
                                    .0
                                    .push_str("\nPERINGATAN: Baterai HP di bawah 20%!");
                            }
                        }
                        PhoneTab::Objective => {
                            let _ = write!(
                                body_txt.0,
                                "DAFTAR TUGAS — HARI {day_num} - {phase_time_str}\n----------------------------------------\n[HARI 1 — RUTINITAS SIANG & SORE]\n[{}] Baca pesan penugasan Pak Hendra\n[{}] Patroli 4 Patok Batas (Patok {}/4 | Arah: {})\n[{}] Foto bukti pembalakan Patok 3 lewat Kamera HP\n[{}] Lapor shift selesai lewat HP lalu tidur di kamar belakang\n\n[HARI 2 & MALAM — JAGA & SURVIVAL]\n[{}] Nyalakan genset, saklar lampu pos & Radio HT\n[{}] Sambungkan kabel daya 3 gubuk (Gubuk {}/3 | Arah: {})\n[{}] Investigasi arsip ({} Log | {} Kaset | {} Catatan)\n[{}] Periksa jendela dapur setelah tiga ketukan\n\n[HARI 3 — LOGISTIK & PERBAIKAN LISTRIK]\n[{}] Isi ulang solar genset pakai jeriken\n[{}] Perbaiki jalur listrik hutan ({}/2)",
                                if intro_journey.briefing_complete { "x" } else { " " },
                                if mission.boundary_patrol_complete() { "x" } else { " " },
                                mission.boundary_posts_inspected_count(),
                                mission.next_boundary_direction(),
                                if mission.logging_evidence_reported { "x" } else { " " },
                                if mission.day_shift_reported { "x" } else { " " },
                                if mission.generator_running
                                    && mission.house_lights_on
                                    && mission.radio_instructions_received
                                {
                                    "x"
                                } else {
                                    " "
                                },
                                if mission.powered_hut_count() == 3
                                    && mission.final_return_sms_received
                                {
                                    "x"
                                } else {
                                    " "
                                },
                                mission.powered_hut_count(),
                                mission.next_hut_direction(),
                                if mission.returned_to_post
                                    && mission.archive_investigation_complete()
                                {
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
                            );
                        }
                        PhoneTab::Gallery => {
                            let _ = write!(
                                body_txt.0,
                                "GALERI FOTO BUKTI & ARSIP POLHUT\n----------------------------------------\n[FOTO BUKTI LAPANGAN]\n• Foto Genset Pos: {}\n• Foto Pembalakan Patok 3: {}\n• Foto Anomali Malam: {}\n\n[ARSIP & DOKUMEN TERKUMPUL]\n• Buku Log Pos Sektor IV: {}\n• Transkrip Kaset Pak Darma: {}\n• Catatan Larangan 00:00 WIB: {}\n• Catatan Pembalak (Hutan Larangan): {}\n• Lencana & Senter Pak Darma: {}\n• Buku Log Gua Hutan Larangan: {}\n\n[CATATAN KEAMANAN SHIFT]\n• Pintu Belakang: {}\n• Suara Malam Disahuti: {} kali{}",
                                if mission.generator_photographed { "TERSIMPAN (Dilaporkan)" } else { "Belum difoto" },
                                if mission.logging_evidence_found { "TERSIMPAN (Patok 3)" } else { "Belum difoto" },
                                if mission.night_anomaly_photographed { "TERSIMPAN (Sosok Hutan)" } else { "Belum tertangkap" },
                                if mission.inspected_logbook { "Dibaca — Pos berdiri di atas batas Wono Peteng" } else { "Belum diperiksa" },
                                if mission.archive_tape_played { "Diputar — 'Jangan buka pintu belakang'" } else { "Belum diputar" },
                                if mission.warning_note_read { "Dibaca — Kunci pintu [L] & abaikan ketukan" } else { "Belum dibaca" },
                                if ch2_mission.as_deref().is_some_and(|c| c.camp_clue_found) { "Ditemukan — Pembalak melihat petugas menuju gua" } else { "Belum ditemukan" },
                                if ch2_mission.as_deref().is_some_and(|c| c.badge_clue_found) { "Ditemukan — Register DARMA-04 (Jalur Tebing)" } else { "Belum ditemukan" },
                                if ch2_mission.as_deref().is_some_and(|c| c.log_book_found) { "Ditemukan — Patok 3 adalah penanda batas lama" } else { "Belum ditemukan" },
                                if mission.back_door_locked { "TERKUNCI RAPAT" } else { "Belum dikunci (tekan [L] dekat pintu)" },
                                mission.night_calls_answered,
                                if mission.night_calls_answered > 0 { " (Waspada: Pantangan terlanggar!)" } else { " (Patuh pantangan)" },
                            );
                            if let Some(ext) = ext_story.as_deref() {
                                let _ = write!(
                                    body_txt.0,
                                    "

[LOGISTIK BASE & EKSPEDISI 6 WORLD]
• Supply Jalan Aspal diantar: {} peti ({})
• W2: Tebas {}/3 | Pita {}/3 | Repeater: {}
• W3 Dukuh Sela: Rumah {}/4 | Radio AM: {}/3
• W4 Menara Api: Jembatan {}/3 | Kabel {}/2 | Kalibrasi {}/3
• W5 Gua Petilasan: Lampu {}/3 | Fragmen {}/3 | Segel: {}
• W6 Puncak Sura: Lentera {}/3 | Ending: {}",
                                    ext.supply_crates_delivered,
                                    if ext.carrying_supply_crate { "Sedang mengangkut peti!" } else if ext.road_supply_available { "Ada peti baru di Jalan Aspal" } else { "Stok Base aman" },
                                    ext.ch2_path_clears,
                                    ext.ch2_trail_markers_placed,
                                    if ext.ch2_repeater_powered { "ON" } else { "OFF" },
                                    ext.w3_houses_searched,
                                    ext.w3_radio_tuned_steps,
                                    ext.w4_bridge_planks_fixed,
                                    ext.w4_tower_cables_fixed,
                                    ext.w4_antenna_calibrated_steps,
                                    ext.w5_cave_lamps_placed,
                                    ext.w5_fragments_found,
                                    if ext.w5_patok_restored { "PULIH" } else if ext.archive_seal_order_decoded { "Urutan terpecahkan" } else { "Belum cocok di Base" },
                                    ext.w6_lanterns_lit,
                                    match ext.w6_ending_reached {
                                        Some(1) => "1 — Selamat & Terjaga",
                                        Some(2) => "2 — Pengganti Penjaga",
                                        Some(3) => "3 — Terjebak Kabut",
                                        _ => "Belum tercapai",
                                    }
                                );
                            }
                        }
                        PhoneTab::Home | PhoneTab::Camera => {}
                    }
                }
            }
        }

        if let Ok(mut btn_vis) = phone_ui.action_btn_q.single_mut() {
            let desired_vis = if action_label.is_some() {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *btn_vis != desired_vis {
                *btn_vis = desired_vis;
            }
        }
        if let Ok(mut btn_txt) = phone_ui.action_text_q.single_mut() {
            let lbl = action_label.unwrap_or("");
            if cache.last_action_label != Some(lbl) {
                cache.last_action_label = Some(lbl);
                btn_txt.0.clear();
                btn_txt.0.push_str(lbl);
            }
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
            color.0 = Color::srgba(0.94, 0.98, 0.94, flash_alpha);
            if *visibility != Visibility::Visible {
                *visibility = Visibility::Visible;
            }
        } else if fatigue_vignette > 0.005 && *phase == GamePhase::Playing {
            color.0 = Color::srgba(0.02, 0.01, 0.03, fatigue_vignette);
            if *visibility != Visibility::Visible {
                *visibility = Visibility::Visible;
            }
        } else if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
struct AndroidPhoneUiQueries<'w, 's> {
    home_view_q: Query<
        'w,
        's,
        (&'static mut Visibility, &'static mut Node),
        (
            With<PhoneHomeView>,
            Without<PhoneAppView>,
            Without<PhoneAppBackButton>,
            Without<PhoneSmsBadgeRoot>,
        ),
    >,
    app_view_q: Query<
        'w,
        's,
        (&'static mut Visibility, &'static mut Node),
        (
            With<PhoneAppView>,
            Without<PhoneHomeView>,
            Without<PhoneAppBackButton>,
            Without<PhoneSmsBadgeRoot>,
        ),
    >,
    back_btn_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<PhoneAppBackButton>,
            Without<PhoneHomeView>,
            Without<PhoneAppView>,
            Without<PhoneSmsBadgeRoot>,
        ),
    >,
    sms_badge_root_q: Query<
        'w,
        's,
        &'static mut Visibility,
        (
            With<PhoneSmsBadgeRoot>,
            Without<PhoneHomeView>,
            Without<PhoneAppView>,
            Without<PhoneAppBackButton>,
        ),
    >,
    status_clock_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneStatusClockText>,
            Without<PhoneHomeClockText>,
            Without<PhoneStatusBatteryText>,
            Without<PhoneHomeSummaryText>,
            Without<PhoneAppTitleText>,
            Without<PhoneSmsBadgeText>,
        ),
    >,
    home_clock_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneHomeClockText>,
            Without<PhoneStatusClockText>,
            Without<PhoneStatusBatteryText>,
            Without<PhoneHomeSummaryText>,
            Without<PhoneAppTitleText>,
            Without<PhoneSmsBadgeText>,
        ),
    >,
    battery_text_q: Query<
        'w,
        's,
        (&'static mut Text, &'static mut TextColor),
        (
            With<PhoneStatusBatteryText>,
            Without<PhoneStatusClockText>,
            Without<PhoneHomeClockText>,
            Without<PhoneHomeSummaryText>,
            Without<PhoneAppTitleText>,
            Without<PhoneSmsBadgeText>,
        ),
    >,
    summary_text_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneHomeSummaryText>,
            Without<PhoneStatusClockText>,
            Without<PhoneHomeClockText>,
            Without<PhoneStatusBatteryText>,
            Without<PhoneAppTitleText>,
            Without<PhoneSmsBadgeText>,
        ),
    >,
    app_title_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneAppTitleText>,
            Without<PhoneStatusClockText>,
            Without<PhoneHomeClockText>,
            Without<PhoneStatusBatteryText>,
            Without<PhoneHomeSummaryText>,
            Without<PhoneSmsBadgeText>,
        ),
    >,
    sms_badge_text_q: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PhoneSmsBadgeText>,
            Without<PhoneStatusClockText>,
            Without<PhoneHomeClockText>,
            Without<PhoneStatusBatteryText>,
            Without<PhoneHomeSummaryText>,
            Without<PhoneAppTitleText>,
        ),
    >,
    signal_bars_q: Query<'w, 's, (&'static SignalBarSegment, &'static mut BackgroundColor)>,
}

#[derive(Default)]
struct AndroidPhoneUiCache {
    last_signal: Option<u8>,
    last_clock: Option<(u32, u32)>,
    last_battery: Option<u8>,
}

#[allow(clippy::too_many_arguments)]
fn sync_android_phone_ui(
    phase: Res<GamePhase>,
    active_world: Res<ActiveWorld>,
    intro_journey: Res<IntroJourney>,
    mut phone: ResMut<PhoneState>,
    mission: Res<MissionState>,
    ch2_mission: Res<Ch2MissionState>,
    ext_story: Option<Res<crate::ExtendedStoryState>>,
    cycle: Option<Res<DayNightCycle>>,
    player_q: Query<&Transform, With<PlayerRoot>>,
    mut q: AndroidPhoneUiQueries,
    mut cache: Local<AndroidPhoneUiCache>,
) {
    // Radar Sinyal SOS Real-Time (Hari 3 menuju Gerbang Hutan Larangan & Chapter 2 menuju Gua Pak Darma)
    let sos_distance_m: Option<f32> = if *active_world == ActiveWorld::Chapter2 {
        Some(ch2_mission.signal_distance_m)
    } else if *active_world != ActiveWorld::Chapter1 {
        ext_story.as_deref().map(|e| e.active_world_signal_distance_m)
    } else if mission.day3_sos_received {
        let p = player_q.single().map_or(Vec3::ZERO, |t| t.translation);
        Some(Vec2::new(p.x, p.z).distance(Vec2::new(0.0, -36.0)))
    } else {
        None
    };
    if let Some(dist) = sos_distance_m {
        let radar_bars: u8 = if dist <= 16.0 {
            4
        } else if dist <= 34.0 {
            3
        } else if dist <= 56.0 {
            2
        } else {
            1
        };
        if phone.signal_bars != radar_bars {
            phone.signal_bars = radar_bars;
        }
    }
    if cache.last_signal != Some(phone.signal_bars) {
        cache.last_signal = Some(phone.signal_bars);
        for (seg, mut bg) in &mut q.signal_bars_q {
            bg.0 = if seg.0 < phone.signal_bars {
                Color::srgba(0.76, 0.98, 0.84, 0.96)
            } else {
                Color::srgba(0.60, 0.68, 0.64, 0.28)
            };
        }
    }

    let (_day_num, _is_day, hour, minute, _wib) = extract_clock_parts(cycle.as_deref(), &mission);
    if cache.last_clock != Some((hour, minute)) {
        cache.last_clock = Some((hour, minute));
        if let Ok(mut t) = q.status_clock_q.single_mut() {
            t.0.clear();
            let _ = write!(t.0, "{hour:02}:{minute:02}");
        }
        if let Ok(mut t) = q.home_clock_q.single_mut() {
            t.0.clear();
            let _ = write!(t.0, "{hour:02}:{minute:02}");
        }
    }

    let batt = (phone.battery * 100.0).round().clamp(0.0, 100.0) as u8;
    if cache.last_battery != Some(batt) {
        cache.last_battery = Some(batt);
        if let Ok((mut t, mut col)) = q.battery_text_q.single_mut() {
            t.0.clear();
            let _ = write!(t.0, "{batt}%");
            col.0 = if batt <= 20 {
                Color::srgb(0.96, 0.40, 0.36)
            } else {
                Color::srgb(0.88, 0.97, 0.90)
            };
        }
    }

    let forced_chat = (*phase == GamePhase::IntroSmsCutscene && intro_journey.arrived)
        || *phase == GamePhase::ChapterComplete;
    let show_home = !forced_chat && phone.active_tab == PhoneTab::Home;

    if let Ok((mut vis, mut node)) = q.home_view_q.single_mut() {
        let want_vis = if show_home {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let want_disp = if show_home {
            Display::Flex
        } else {
            Display::None
        };
        if *vis != want_vis {
            *vis = want_vis;
        }
        if node.display != want_disp {
            node.display = want_disp;
        }
    }

    if let Ok((mut vis, mut node)) = q.app_view_q.single_mut() {
        let want_vis = if !show_home {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let want_disp = if !show_home {
            Display::Flex
        } else {
            Display::None
        };
        if *vis != want_vis {
            *vis = want_vis;
        }
        if node.display != want_disp {
            node.display = want_disp;
        }
    }

    if let Ok(mut vis) = q.back_btn_q.single_mut() {
        let want_vis = if forced_chat {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *vis != want_vis {
            *vis = want_vis;
        }
    }

    if let Ok(mut vis) = q.sms_badge_root_q.single_mut() {
        let want_vis = if phone.unread_messages > 0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want_vis {
            *vis = want_vis;
        }
    }
    if phone.unread_messages > 0 {
        if let Ok(mut t) = q.sms_badge_text_q.single_mut() {
            let s = phone.unread_messages.to_string();
            if t.0 != s {
                t.0 = s;
            }
        }
    }
    if let Ok(mut t) = q.summary_text_q.single_mut() {
        let desired = if let Some(dist) = sos_distance_m {
            format!("Radar SOS Pak Darma: {}/4 ({:.0} m)", phone.signal_bars, dist)
        } else if phone.unread_messages > 0 {
            format!("{} pesan baru dari Pak Hendra", phone.unread_messages)
        } else if phone.typing_active {
            "Pak Hendra sedang mengetik...".to_owned()
        } else {
            "Sinyal Hutan Lemah • Sentuh ikon aplikasi".to_owned()
        };
        if t.0 != desired {
            t.0 = desired;
        }
    }

    if let Ok(mut t) = q.app_title_q.single_mut() {
        let desired = if *phase == GamePhase::IntroSmsCutscene {
            "Pesan • Serah Terima Pos"
        } else if *phase == GamePhase::ChapterComplete {
            "Pesan • Shift Selesai"
        } else {
            match phone.active_tab {
                PhoneTab::Objective => "Catatan Tugas • Polhut",
                PhoneTab::Gallery => "Galeri & Arsip • Polhut",
                _ => "Pesan • Pak Hendra",
            }
        };
        if t.0 != desired {
            t.0.clear();
            t.0.push_str(desired);
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_document_overlay(
    keys: Res<ButtonInput<KeyCode>>,
    mut doc: ResMut<crate::DocumentOverlayState>,
    mut root_q: Query<&mut Visibility, With<DocumentOverlayRoot>>,
    mut card_q: Query<(&mut BackgroundColor, &mut BorderColor), With<DocumentOverlayCard>>,
    mut title_q: Query<
        &mut Text,
        (
            With<DocumentOverlayTitleText>,
            Without<DocumentOverlaySubText>,
            Without<DocumentOverlayBodyText>,
        ),
    >,
    mut sub_q: Query<
        &mut Text,
        (
            With<DocumentOverlaySubText>,
            Without<DocumentOverlayTitleText>,
            Without<DocumentOverlayBodyText>,
        ),
    >,
    mut body_q: Query<
        &mut Text,
        (
            With<DocumentOverlayBodyText>,
            Without<DocumentOverlayTitleText>,
            Without<DocumentOverlaySubText>,
        ),
    >,
) {
    if doc.is_open && keys.just_pressed(KeyCode::Escape) {
        doc.close();
    }
    if let Ok(mut vis) = root_q.single_mut() {
        let want = if doc.is_open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
    }
    if !doc.is_open || !doc.is_changed() {
        return;
    }
    if let Ok((mut bg, mut border)) = card_q.single_mut() {
        if doc.is_cassette {
            bg.0 = Color::srgba(0.07, 0.09, 0.11, 0.97);
            *border = BorderColor::all(Color::srgba(0.42, 0.72, 0.58, 0.88));
        } else {
            bg.0 = Color::srgba(0.11, 0.09, 0.07, 0.97);
            *border = BorderColor::all(Color::srgba(0.66, 0.56, 0.40, 0.85));
        }
    }
    if let Ok(mut t) = title_q.single_mut() {
        t.0.clear();
        t.0.push_str(&doc.title);
    }
    if let Ok(mut t) = sub_q.single_mut() {
        t.0.clear();
        t.0.push_str(&doc.subtitle);
    }
    if let Ok(mut t) = body_q.single_mut() {
        t.0.clear();
        t.0.push_str(&doc.body);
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

#[derive(Default)]
struct HungerInvHudCache {
    last_show_hud: Option<bool>,
    last_prompt_lbl: Option<Option<&'static str>>,
    last_hunger_text: Option<(u32, u8)>,
    last_inv_slots: Option<(bool, bool, [Option<crate::InvSlot>; 4])>,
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
    mut cache: Local<HungerInvHudCache>,
    mut q: HungerInvHudQueries,
) {
    let show_hud = *phase == GamePhase::Playing && !paused.0 && !phone.is_open;
    if cache.last_show_hud != Some(show_hud) {
        cache.last_show_hud = Some(show_hud);
        let desired_vis = if show_hud {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for mut vis in &mut q.hotbar_q {
            if *vis != desired_vis {
                *vis = desired_vis;
            }
        }
    }

    let prompt_lbl = if show_hud {
        contextual.as_ref().and_then(|c| c.label)
    } else {
        None
    };
    if cache.last_prompt_lbl != Some(prompt_lbl) {
        cache.last_prompt_lbl = Some(prompt_lbl);
        let (desired_vis, desired_display) = if prompt_lbl.is_some() {
            (Visibility::Inherited, Display::Flex)
        } else {
            (Visibility::Hidden, Display::None)
        };
        for (mut vis, mut node) in &mut q.prompt_root_q {
            if *vis != desired_vis {
                *vis = desired_vis;
            }
            if node.display != desired_display {
                node.display = desired_display;
            }
        }
        if let Some(lbl) = prompt_lbl {
            if let Ok(mut txt) = q.prompt_txt_q.single_mut() {
                txt.0.clear();
                if cfg!(target_os = "android") {
                    let _ = write!(txt.0, "Ketuk tombol — {lbl}");
                } else {
                    let _ = write!(txt.0, "Tekan [E] untuk {lbl}");
                }
            }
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
        let desired_col = if is_pressed {
            Color::srgba(0.18, 0.34, 0.24, 0.90)
        } else if slot == 0 && flashlight_on {
            Color::srgba(0.24, 0.28, 0.12, 0.86)
        } else if *interaction == Interaction::Hovered {
            Color::srgba(0.10, 0.16, 0.14, 0.84)
        } else {
            Color::srgba(0.05, 0.07, 0.07, 0.72)
        };
        if bg.0 != desired_col {
            bg.0 = desired_col;
        }
    }

    let hunger_pct = mission.hunger.clamp(0.0, 100.0);
    let hunger_u32 = hunger_pct.round() as u32;
    let hunger_state = if mission.poison_timer > 0.0 {
        2u8
    } else if hunger_pct <= 15.0 {
        1u8
    } else {
        0u8
    };
    if let Ok(mut txt) = q.hunger_txt_q.single_mut() {
        let hunger_key = (hunger_u32, hunger_state);
        if cache.last_hunger_text != Some(hunger_key) {
            cache.last_hunger_text = Some(hunger_key);
            txt.0.clear();
            match hunger_state {
                2 => {
                    let _ = write!(txt.0, "Lapar: {hunger_u32}% (RACUN!)");
                }
                1 => {
                    let _ = write!(txt.0, "Lapar: {hunger_u32}% (LAPAR!)");
                }
                _ => {
                    let _ = write!(txt.0, "Lapar: {hunger_u32}%");
                }
            }
        }
    }
    if let Ok((mut bar, mut col)) = q.hunger_bar_q.single_mut() {
        let desired_w = Val::Percent(hunger_pct);
        if bar.width != desired_w {
            bar.width = desired_w;
        }
        let desired_col = if mission.poison_timer > 0.0 {
            Color::srgb(0.64, 0.24, 0.72)
        } else if hunger_pct <= 20.0 {
            Color::srgb(0.86, 0.28, 0.18)
        } else {
            Color::srgb(0.86, 0.60, 0.22)
        };
        if col.0 != desired_col {
            col.0 = desired_col;
        }
    }

    let inv_key = (icons.is_some(), flashlight_on, inv.slots);
    if cache.last_inv_slots != Some(inv_key) {
        cache.last_inv_slots = Some(inv_key);
        if let Some(ref icons) = icons {
            for (icon_slot, mut img_node, mut vis) in &mut q.inv_icon_q {
                if icon_slot.0 == 0 {
                    img_node.image = icons.flashlight.clone();
                    if *vis != Visibility::Inherited {
                        *vis = Visibility::Inherited;
                    }
                } else if let Some(item) = inv.slots.get(icon_slot.0 - 1).and_then(|s| *s) {
                    img_node.image = match item.kind {
                        InvItemKind::Ration => icons.ration.clone(),
                        InvItemKind::SafeForage => icons.safe_forage.clone(),
                        InvItemKind::ToxicForage => icons.toxic_forage.clone(),
                        InvItemKind::Medkit => icons.medkit.clone(),
                        InvItemKind::FuelJerrycan => icons.fuel.clone(),
                    };
                    if *vis != Visibility::Inherited {
                        *vis = Visibility::Inherited;
                    }
                } else if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }

        for (slot_lbl, mut txt) in &mut q.inv_txt_q {
            txt.0.clear();
            if slot_lbl.0 == 0 {
                txt.0.push_str(if flashlight_on { "ON" } else { "OFF" });
            } else if let Some(item) = inv.slots.get(slot_lbl.0 - 1).and_then(|s| *s) {
                if item.count > 1 {
                    let _ = write!(txt.0, "x{}", item.count);
                }
            }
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
    fn hud_text_cache_rewrites_only_when_value_changes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GamePhase::Playing)
            .insert_resource(GamePaused::default())
            .insert_resource(PhoneState::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(MissionState::default())
            .add_systems(Update, sync_hud_overlay);
        let hp = app
            .world_mut()
            .spawn((Text::new(""), HudHealthText))
            .id();

        app.update();
        assert_eq!(app.world().get::<Text>(hp).map(|t| t.0.as_str()), Some("Nyawa: 100/100"));
        let tick_after_first = app
            .world_mut()
            .entity(hp)
            .get_ref::<Text>()
            .map(|t| t.last_changed());

        app.update();
        let tick_after_second = app
            .world_mut()
            .entity(hp)
            .get_ref::<Text>()
            .map(|t| t.last_changed());
        assert_eq!(tick_after_first, tick_after_second, "unchanged HP must not dirty Text");

        app.world_mut().resource_mut::<MissionState>().health = 63.4;
        app.update();
        assert_eq!(app.world().get::<Text>(hp).map(|t| t.0.as_str()), Some("Nyawa: 63/100"));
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