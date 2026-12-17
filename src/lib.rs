use bevy::app::AppExit;
use bevy::asset::{AssetPlugin, AssetServer};
use bevy_seedling::prelude::{SeedlingPlugins, SpatialListener3D};
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::light::{EnvironmentMapLight, ShadowFilteringMethod};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::picking::Pickable;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::ui::{GlobalZIndex, UiGlobalTransform};
use bevy::ui_widgets::Button;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
#[cfg(target_os = "android")]
use bevy::window::WindowFocused;
use bevy_flora::TreePool;

mod assets;
mod audio;
mod dialogue;
mod meshes;
mod noise_util;
mod phone_system;
mod player;
mod textures;
mod vegetation;
mod vfx;
mod worlds;

pub(crate) use worlds::ch1 as world_ch1;
pub(crate) use worlds::ch2 as world_ch2;
pub(crate) use worlds::ch3 as world_ch3;
pub(crate) use worlds::ch4 as world_ch4;
pub(crate) use worlds::ch5 as world_ch5;
pub(crate) use worlds::ch6 as world_ch6;
pub(crate) use worlds::extended as world_extended;

use assets::GameAssets;
use dialogue::DialogueVoicePlugin;
use phone_system::PhonePlugin;
use player::{IntroJourney, PlayerPlugin};
use textures::{ProceduralTexturesPlugin, TexturesPreloadState};
use vegetation::{VegetationAtmospherePlugin, VegetationPreloadState};
use vfx::VfxPlugin;
use world_ch1::WorldCh1Plugin;
use world_ch2::WorldCh2Plugin;
use world_extended::WorldExtendedPlugin;

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GamePhase {
    #[default]
    Loading,
    MainMenu,
    IntroSmsCutscene,
    Playing,
    ChapterComplete,
    GameOver,
}

impl GamePhase {
    #[inline]
    pub fn is_pregame(self) -> bool {
        matches!(self, Self::Loading | Self::MainMenu | Self::GameOver)
    }

    #[inline]
    pub fn is_in_gameplay(self) -> bool {
        !self.is_pregame()
    }
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameplayVegetationState {
    #[default]
    MainMenu,
    ActiveGameplay,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveWorld {
    #[default]
    Chapter1,
    Chapter2,
    World3DukuhSela,
    World4MenaraApi,
    World5PetilasanGua,
    World6PuncakSura,
}

#[derive(Component)]
pub struct WorldCh1Entity;

#[derive(Component)]
pub struct WorldCh2Entity;

#[derive(Component)]
pub struct WorldExtendedEntity;

#[derive(Resource, Debug, Clone)]
pub struct ExtendedStoryState {
    // Base Hub & Supply Jalan Aspal
    pub road_supply_available: bool,
    pub carrying_supply_crate: bool,
    pub supply_crates_delivered: u32,
    pub last_supply_drop_day: u32,
    pub has_machete: bool,
    pub has_repeater_battery: bool,
    pub has_bolt_cutter_rope: bool,
    pub has_bridge_planks: bool,
    pub has_portable_lamp: bool,
    pub archive_seal_order_decoded: bool,
    // World 2 aktivitas lanjutan
    pub ch2_path_clears: u8,
    pub ch2_trail_markers_placed: u8,
    pub ch2_repeater_powered: bool,
    // World 3 — Desa Kosong Dukuh Sela
    pub w3_houses_searched: u8,
    pub w3_hall_lantern_lit: bool,
    pub w3_radio_tuned_steps: u8,
    // World 4 — Menara Pantau Api & Lembah Kabut
    pub w4_bridge_planks_fixed: u8,
    pub w4_tower_cables_fixed: u8,
    pub w4_antenna_calibrated_steps: u8,
    pub w4_tape2_collected: bool,
    // World 5 — Petilasan Batu & Sungai Bawah Tanah
    pub w5_cave_lamps_placed: u8,
    pub w5_fragments_found: u8,
    pub w5_patok_inspected: bool,
    pub w5_patok_restored: bool,
    // World 6 — Puncak Wono Peteng: Malam Purnama Sura
    pub w6_lanterns_lit: u8,
    pub w6_darma_found: bool,
    pub w6_ending_reached: Option<u8>,
    pub active_world_signal_distance_m: f32,
    pub status_hint: String,
}

impl Default for ExtendedStoryState {
    fn default() -> Self {
        Self {
            road_supply_available: true,
            carrying_supply_crate: false,
            supply_crates_delivered: 0,
            last_supply_drop_day: 1,
            has_machete: false,
            has_repeater_battery: false,
            has_bolt_cutter_rope: false,
            has_bridge_planks: false,
            has_portable_lamp: false,
            archive_seal_order_decoded: false,
            ch2_path_clears: 0,
            ch2_trail_markers_placed: 0,
            ch2_repeater_powered: false,
            w3_houses_searched: 0,
            w3_hall_lantern_lit: false,
            w3_radio_tuned_steps: 0,
            w4_bridge_planks_fixed: 0,
            w4_tower_cables_fixed: 0,
            w4_antenna_calibrated_steps: 0,
            w4_tape2_collected: false,
            w5_cave_lamps_placed: 0,
            w5_fragments_found: 0,
            w5_patok_inspected: false,
            w5_patok_restored: false,
            w6_lanterns_lit: 0,
            w6_darma_found: false,
            w6_ending_reached: None,
            active_world_signal_distance_m: 95.0,
            status_hint: String::new(),
        }
    }
}

#[derive(Component)]
pub struct TransientGameplayAudio;

#[derive(Resource, Default)]
pub struct SharedEnvironmentMap(Option<EnvironmentMapLight>);

impl SharedEnvironmentMap {
    pub fn get_or_create(&mut self, images: &mut Assets<Image>) -> EnvironmentMapLight {
        self.0
            .get_or_insert_with(|| {
                EnvironmentMapLight::hemispherical_gradient(
                    images,
                    Color::srgb(0.44, 0.64, 0.92),
                    Color::srgb(0.66, 0.74, 0.82),
                    Color::srgb(0.13, 0.17, 0.10),
                )
                .with_intensity(240.0)
            })
            .clone()
    }
}

#[derive(Resource, Default, Debug, Clone)]
pub struct Ch2MissionState {
    pub entered: bool,
    pub camp_clue_found: bool,
    pub badge_clue_found: bool,
    pub log_book_found: bool,
    pub escaped_forest: bool,
    pub signal_distance_m: f32,
    pub status_hint: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PendingStartTarget {
    NewGame,
    ContinueSave,
    Chapter2Transition,
    Chapter1Return,
    World3Transition,
    World4Transition,
    World5Transition,
    World6Transition,
}

#[derive(Resource, Default, Debug)]
pub struct PendingGameStart {
    pub target: Option<PendingStartTarget>,
    pub elapsed: f32,
}

pub(crate) fn game_has_started(phase: Res<GamePhase>) -> bool {
    phase.is_in_gameplay()
}

fn sync_gameplay_vegetation_state(
    phase: Res<GamePhase>,
    active_world: Option<Res<ActiveWorld>>,
    mut next_state: ResMut<NextState<GameplayVegetationState>>,
) {
    let uses_flora = active_world.is_none_or(|w| {
        matches!(
            *w,
            ActiveWorld::Chapter1
                | ActiveWorld::Chapter2
                | ActiveWorld::World3DukuhSela
                | ActiveWorld::World4MenaraApi
                | ActiveWorld::World6PuncakSura
        )
    });
    let desired = if phase.is_pregame() || !uses_flora {
        GameplayVegetationState::MainMenu
    } else {
        GameplayVegetationState::ActiveGameplay
    };
    next_state.set_if_different(desired);
}

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GamePaused(pub bool);

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
enum PausePage {
    #[default]
    Menu,
    Settings,
}

#[derive(Component)]
struct PauseOverlayRoot;

#[derive(Component)]
struct PauseOverlayPanel(PausePage);

#[derive(Component, Clone, Copy)]
enum PauseAction {
    ResumeGame,
    OpenSettings,
    BackToPauseMenu,
    ReturnToMainMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsQuality {
    Low,
    Medium,
    High,
}

impl GraphicsQuality {
    fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::Medium => Self::Low,
            Self::High => Self::Medium,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Low => "Rendah (HP)",
            Self::Medium => "Sedang",
            Self::High => "Tinggi",
        }
    }

    fn fog_density(self) -> f32 {
        match self {
            Self::Low => 0.018,
            Self::Medium => 0.016,
            Self::High => 0.014,
        }
    }

    fn shadows_enabled(self) -> bool {
        !matches!(self, Self::Low)
    }

    pub(crate) fn particle_count(self) -> usize {
        match self {
            Self::Low => 6,
            Self::Medium => 12,
            Self::High => 18,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenBrightness {
    Dim,
    Normal,
    Bright,
}

impl ScreenBrightness {
    fn next(self) -> Self {
        match self {
            Self::Dim => Self::Normal,
            Self::Normal => Self::Bright,
            Self::Bright => Self::Dim,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Dim => Self::Bright,
            Self::Normal => Self::Dim,
            Self::Bright => Self::Normal,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Dim => "Redup",
            Self::Normal => "Normal",
            Self::Bright => "Terang",
        }
    }

    fn ev100(self) -> f32 {
        match self {
            Self::Dim => 10.5,
            Self::Normal => Exposure::EV100_BLENDER,
            Self::Bright => 8.8,
        }
    }

    fn ambient_brightness(self) -> f32 {
        match self {
            Self::Dim => 12.0,
            Self::Normal => 18.0,
            Self::Bright => 22.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    AutoVsync,
    PowerSaver,
}

impl DisplayMode {
    fn next(self) -> Self {
        match self {
            Self::AutoVsync => Self::PowerSaver,
            Self::PowerSaver => Self::AutoVsync,
        }
    }

    fn prev(self) -> Self {
        self.next()
    }

    fn label(self) -> &'static str {
        match self {
            Self::AutoVsync => "Auto (VSync)",
            Self::PowerSaver => "Hemat Daya",
        }
    }

    fn present_mode(self) -> PresentMode {
        match self {
            Self::AutoVsync => PresentMode::AutoVsync,
            Self::PowerSaver => PresentMode::Fifo,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraSensitivity {
    Low,
    #[default]
    Normal,
    High,
}

impl CameraSensitivity {
    fn next(self) -> Self {
        match self {
            Self::Low => Self::Normal,
            Self::Normal => Self::High,
            Self::High => Self::Low,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::Normal => Self::Low,
            Self::High => Self::Normal,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Low => "Rendah",
            Self::Normal => "Normal",
            Self::High => "Tinggi",
        }
    }

    pub fn multiplier(self) -> f32 {
        match self {
            Self::Low => 0.65,
            Self::Normal => 1.0,
            Self::High => 1.45,
        }
    }
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsSettings {
    pub quality: GraphicsQuality,
    pub brightness: ScreenBrightness,
    pub display_mode: DisplayMode,
    pub camera_sensitivity: CameraSensitivity,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        #[cfg(target_os = "android")]
        let quality = GraphicsQuality::Low;
        #[cfg(not(target_os = "android"))]
        let quality = GraphicsQuality::Medium;

        Self {
            quality,
            brightness: ScreenBrightness::Normal,
            display_mode: DisplayMode::AutoVsync,
            camera_sensitivity: CameraSensitivity::Normal,
        }
    }
}

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
enum MenuPage {
    #[default]
    Main,
    Graphics,
    About,
}

#[derive(Component)]
pub(crate) struct MainMenuRoot;

#[derive(Component)]
struct MainMenuBackdropSlot;

#[derive(Component)]
struct MainMenuAppIconSlot;

#[derive(Component)]
struct MainMenuCamera;

#[derive(Component)]
struct MainMenuLeftPanel;

#[derive(Component)]
struct MainMenuTitleText;

#[derive(Component)]
struct MainMenuSubtitleText;

#[derive(Component)]
struct MainMenuButtonContainer;

#[derive(Component)]
struct LoadingScreenRoot;

#[derive(Component)]
struct LoadingCamera;

#[derive(Component)]
struct LoadingBarFill;

#[derive(Component)]
struct LoadingPercentText;

#[derive(Component)]
struct LoadingStatusText;

#[derive(Component)]
pub(crate) struct MainMenuPanel(MenuPage);

#[derive(Component)]
struct SettingsScrollContainer;

#[derive(Component)]
struct SettingsScrollContent;

#[derive(Component)]
struct SettingsScrollbarTrack;

#[derive(Component)]
struct SettingsScrollbarThumb;

#[derive(Component)]
struct SettingsScrollThumb;

#[derive(Component, Clone, Copy)]
enum MenuAction {
    StartGame,
    ContinueSave,
    OpenGraphics,
    QuitGame,
    BackToMain,
    CycleQuality,
    PrevQuality,
    CycleBrightness,
    PrevBrightness,
    CycleDisplayMode,
    PrevDisplayMode,
    CycleSensitivity,
    PrevSensitivity,
}

impl MenuAction {
    fn belongs_to_page(self, page: MenuPage) -> bool {
        match self {
            Self::StartGame | Self::ContinueSave | Self::OpenGraphics => page == MenuPage::Main,
            Self::QuitGame => page == MenuPage::Main,
            Self::BackToMain
            | Self::CycleQuality
            | Self::PrevQuality
            | Self::CycleBrightness
            | Self::PrevBrightness
            | Self::CycleDisplayMode
            | Self::PrevDisplayMode
            | Self::CycleSensitivity
            | Self::PrevSensitivity => page == MenuPage::Graphics,
        }
    }
}

#[derive(Component, Clone, Copy)]
enum GraphicsLabel {
    Quality,
    Brightness,
    DisplayMode,
    Sensitivity,
}

#[derive(Component)]
pub(crate) struct GraphicsLabelText(GraphicsLabel);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimePhase {
    Day,
    Night,
}

#[derive(Resource, Debug, Clone)]
pub struct DayNightCycle {
    pub day_number: u32,
    pub hour_of_day: f32,
    pub time_speed: f32,
}

impl Default for DayNightCycle {
    fn default() -> Self {
        Self {
            day_number: 1,
            hour_of_day: 15.5, // 15:30 Siang hari saat tiba di Pos Sektor 4
            time_speed: 0.012,
        }
    }
}

impl DayNightCycle {
    pub fn phase(&self) -> TimePhase {
        if (6.0..18.0).contains(&self.hour_of_day) {
            TimePhase::Day
        } else {
            TimePhase::Night
        }
    }

    pub fn is_daytime(&self) -> bool {
        self.phase() == TimePhase::Day
    }

    pub fn night_factor(&self) -> f32 {
        let h = self.hour_of_day.rem_euclid(24.0);
        if (7.5..16.5).contains(&h) {
            0.0
        } else if (6.0..7.5).contains(&h) {
            1.0 - ((h - 6.0) / 1.5).clamp(0.0, 1.0)
        } else if (16.5..18.5).contains(&h) {
            ((h - 16.5) / 2.0).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    pub fn clock_label(&self) -> String {
        let h_wrapped = self.hour_of_day.rem_euclid(24.0);
        let hour = (h_wrapped.floor() as u32) % 24;
        let minute = ((h_wrapped.fract() * 60.0).floor() as u32) % 60;
        format!("{hour:02}:{minute:02}")
    }

    pub fn phase_banner(&self) -> String {
        format!(
            "HARI {} - {}",
            self.day_number,
            if self.is_daytime() { "SIANG" } else { "MALAM" }
        )
    }

    pub fn advance(&mut self, dt_secs: f32) {
        self.hour_of_day += dt_secs * self.time_speed;
        while self.hour_of_day >= 24.0 {
            self.hour_of_day -= 24.0;
            self.day_number = self.day_number.saturating_add(1);
        }
    }

    pub fn sleep_to_next_phase(&mut self) {
        if self.is_daytime() {
            self.hour_of_day = 18.25;
        } else {
            if self.hour_of_day >= 18.0 {
                self.day_number = self.day_number.saturating_add(1);
            }
            self.hour_of_day = 6.5;
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct MissionState {
    pub arrived_at_post: bool,
    pub entered_house: bool,
    pub inspected_logbook: bool,
    pub archive_tape_played: bool,
    pub warning_note_read: bool,
    pub reached_backyard: bool,
    pub generator_running: bool,
    pub house_lights_on: bool,
    pub radio_instructions_received: bool,
    pub generator_photographed: bool,
    pub report_sent: bool,
    pub generator_reply_received: bool,
    pub boundary_posts_inspected: [bool; 4],
    pub logging_evidence_found: bool,
    pub logging_evidence_reported: bool,
    pub night_anomaly_photographed: bool,
    pub powered_huts: [bool; 3],
    pub final_return_sms_received: bool,
    pub returned_to_post: bool,
    pub kitchen_knocks_started: bool,
    pub kitchen_knock_count: u8,
    pub kitchen_knock_timer: f32,
    pub kitchen_knocks_completed: bool,
    pub kitchen_window_checked: bool,
    pub kitchen_horror_finished: bool,
    pub chapter_time_minutes: u16,
    pub health: f32,
    pub hunger: f32,
    pub poison_timer: f32,
    pub generator_fuel_checked: bool,
    pub day_shift_reported: bool,
    pub day2_patok_rechecked: bool,
    pub day2_supply_collected: bool,
    pub day2_darma_note_read: bool,
    pub day3_fuel_refilled: bool,
    pub day3_lines_repaired: u8,
    pub day3_sos_received: bool,
    pub is_daytime: bool,
    pub has_slept_tonight: bool,
    pub save_count: u32,
    pub status_hint: String,
    pub horror_tension: f32,
    pub back_door_locked: bool,
    pub night_calls_answered: u32,
    pub night_call_active: bool,
    pub night_call_timer: f32,
}

#[derive(Resource, Default, Clone, Debug)]
pub struct DocumentOverlayState {
    pub is_open: bool,
    pub is_cassette: bool,
    pub title: String,
    pub subtitle: String,
    pub body: String,
}

impl DocumentOverlayState {
    pub fn open_document(&mut self, title: &str, subtitle: &str, body: &str, is_cassette: bool) {
        self.is_open = true;
        self.is_cassette = is_cassette;
        self.title.clear();
        self.title.push_str(title);
        self.subtitle.clear();
        self.subtitle.push_str(subtitle);
        self.body.clear();
        self.body.push_str(body);
    }
    pub fn close(&mut self) {
        self.is_open = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChapterObjective {
    RestorePower,
    PatrolBoundaries,
    ConnectCabins,
    InvestigateArchive,
    InspectKitchenWindow,
    Complete,
}

impl ChapterObjective {
    pub fn index(self) -> usize {
        match self {
            Self::RestorePower => 1,
            Self::PatrolBoundaries => 2,
            Self::ConnectCabins => 3,
            Self::InvestigateArchive => 4,
            Self::InspectKitchenWindow => 5,
            Self::Complete => 5,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::RestorePower => "Pulihkan listrik pos",
            Self::PatrolBoundaries => "Patroli empat patok batas",
            Self::ConnectCabins => "Sambungkan kabel ke tiga gubuk",
            Self::InvestigateArchive => "Periksa ruang arsip",
            Self::InspectKitchenWindow => "Periksa jendela dapur",
            Self::Complete => "Chapter 1 selesai",
        }
    }
}

impl MissionState {
    pub fn powered_hut_count(&self) -> usize {
        self.powered_huts.iter().filter(|powered| **powered).count()
    }

    pub fn boundary_posts_inspected_count(&self) -> usize {
        self.boundary_posts_inspected
            .iter()
            .filter(|inspected| **inspected)
            .count()
    }

    pub fn day1_night_complete(&self) -> bool {
        self.generator_running
            && self.house_lights_on
            && self.radio_instructions_received
            && self.powered_hut_count() == 3
            && self.archive_investigation_complete()
            && self.kitchen_window_checked
    }

    pub fn day2_quests_complete(&self) -> bool {
        self.day2_patok_rechecked && self.day2_supply_collected && self.day2_darma_note_read
    }

    pub fn day3_quests_complete(&self) -> bool {
        self.day3_fuel_refilled && self.day3_lines_repaired >= 2
    }

    pub fn boundary_patrol_complete(&self) -> bool {
        self.boundary_posts_inspected
            .iter()
            .all(|inspected| *inspected)
            && self.logging_evidence_found
            && self.logging_evidence_reported
    }

    pub fn archive_investigation_complete(&self) -> bool {
        self.inspected_logbook && self.archive_tape_played && self.warning_note_read
    }

    pub fn day_quests_complete(&self) -> bool {
        self.arrived_at_post
            && self.boundary_posts_inspected.iter().all(|inspected| *inspected)
            && self.logging_evidence_reported
            && self.day_shift_reported
    }

    pub fn night_quests_complete(&self) -> bool {
        self.generator_running
            && self.house_lights_on
            && self.powered_hut_count() == 3
            && self.archive_investigation_complete()
            && self.kitchen_window_checked
    }

    pub fn objective(&self) -> ChapterObjective {
        if !(self.generator_running
            && self.house_lights_on
            && self.radio_instructions_received
            && self.generator_photographed
            && self.report_sent
            && self.generator_reply_received)
        {
            ChapterObjective::RestorePower
        } else if !self.boundary_patrol_complete() {
            ChapterObjective::PatrolBoundaries
        } else if self.powered_hut_count() < 3 || !self.final_return_sms_received {
            ChapterObjective::ConnectCabins
        } else if !self.returned_to_post || !self.archive_investigation_complete() {
            ChapterObjective::InvestigateArchive
        } else if !self.kitchen_window_checked || !self.kitchen_horror_finished {
            ChapterObjective::InspectKitchenWindow
        } else {
            ChapterObjective::Complete
        }
    }

    pub fn next_boundary_direction(&self) -> &'static str {
        const DIRECTIONS: [&str; 4] = ["Utara", "Timur", "Selatan", "Barat"];
        self.boundary_posts_inspected
            .iter()
            .position(|inspected| !inspected)
            .map_or_else(
                || {
                    if self.logging_evidence_found && !self.logging_evidence_reported {
                        "Laporkan bukti via HP"
                    } else {
                        "Patroli selesai"
                    }
                },
                |index| DIRECTIONS[index],
            )
    }

    pub fn chapter_time_label(&self) -> String {
        format!(
            "{:02}:{:02} WIB",
            self.chapter_time_minutes / 60,
            self.chapter_time_minutes % 60
        )
    }

    pub fn is_after_midnight(&self) -> bool {
        self.chapter_time_minutes < 12 * 60
    }

    pub fn next_hut_direction(&self) -> &'static str {
        const DIRECTIONS: [&str; 3] = [
            "Utara / belakang rumah",
            "Timur / kanan rumah",
            "Barat / kiri rumah",
        ];
        self.powered_huts
            .iter()
            .position(|powered| !powered)
            .map_or("Kembali ke Pos Sektor IV", |index| DIRECTIONS[index])
    }
}

impl Default for MissionState {
    fn default() -> Self {
        Self {
            arrived_at_post: false,
            entered_house: false,
            inspected_logbook: false,
            archive_tape_played: false,
            warning_note_read: false,
            reached_backyard: false,
            generator_running: false,
            house_lights_on: false,
            radio_instructions_received: false,
            generator_photographed: false,
            report_sent: false,
            generator_reply_received: false,
            boundary_posts_inspected: [false; 4],
            logging_evidence_found: false,
            logging_evidence_reported: false,
            night_anomaly_photographed: false,
            powered_huts: [false; 3],
            final_return_sms_received: false,
            returned_to_post: false,
            kitchen_knocks_started: false,
            kitchen_knock_count: 0,
            kitchen_knock_timer: 0.0,
            kitchen_knocks_completed: false,
            kitchen_window_checked: false,
            kitchen_horror_finished: false,
            chapter_time_minutes: 102,
            health: 100.0,
            hunger: 100.0,
            poison_timer: 0.0,
            generator_fuel_checked: false,
            day_shift_reported: false,
            day2_patok_rechecked: false,
            day2_supply_collected: false,
            day2_darma_note_read: false,
            day3_fuel_refilled: false,
            day3_lines_repaired: 0,
            day3_sos_received: false,
            is_daytime: true,
            has_slept_tonight: false,
            save_count: 0,
            status_hint: "Berjalan menuju teras Pos Pengawasan Sektor 4...".to_string(),
            horror_tension: 0.18,
            back_door_locked: false,
            night_calls_answered: 0,
            night_call_active: false,
            night_call_timer: 0.0,
        }
    }
}

pub fn save_file_path() -> std::path::PathBuf {
    std::env::temp_dir().join("wono_peteng_save.txt")
}

pub fn has_save_file() -> bool {
    save_file_path().is_file()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvItemKind {
    Ration,
    SafeForage,
    ToxicForage,
    Medkit,
    FuelJerrycan,
    ForestHerb,
    WildHoney,
    BambooWater,
    PineResin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvSlot {
    pub kind: InvItemKind,
    pub count: u8,
}

#[derive(Resource, Debug, Clone, Default)]
pub struct InventoryState {
    pub slots: [Option<InvSlot>; 4],
}

impl InventoryState {
    pub fn add_item(&mut self, kind: InvItemKind, amount: u8) -> bool {
        if amount == 0 {
            return true;
        }
        for slot in &mut self.slots {
            if let Some(existing) = slot {
                if existing.kind == kind {
                    existing.count = existing.count.saturating_add(amount);
                    return true;
                }
            }
        }
        for slot in &mut self.slots {
            if slot.is_none() {
                *slot = Some(InvSlot { kind, count: amount });
                return true;
            }
        }
        false
    }

    pub fn consume_slot(&mut self, idx: usize) -> Option<InvItemKind> {
        let slot = self.slots.get_mut(idx)?;
        let item = slot.as_mut()?;
        let kind = item.kind;
        if item.count <= 1 {
            *slot = None;
        } else {
            item.count -= 1;
        }
        Some(kind)
    }

    pub fn has_item(&self, kind: InvItemKind) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| s.kind == kind && s.count > 0)
    }

    pub fn consume_kind(&mut self, kind: InvItemKind) -> bool {
        for slot in &mut self.slots {
            if let Some(item) = slot {
                if item.kind == kind && item.count > 0 {
                    if item.count <= 1 {
                        *slot = None;
                    } else {
                        item.count -= 1;
                    }
                    return true;
                }
            }
        }
        false
    }
}

pub fn save_game_state(mission: &MissionState, cycle: &DayNightCycle) -> bool {
    let payload = format!(
        "day_number={}\nhour_of_day={:.4}\nsave_count={}\nhealth={:.2}\nhunger={:.2}\ngenerator_fuel_checked={}\nday_shift_reported={}\nday2_patok_rechecked={}\nday2_supply_collected={}\nday2_darma_note_read={}\nday3_fuel_refilled={}\nday3_lines_repaired={}\nday3_sos_received={}\ngenerator_running={}\nhouse_lights_on={}\nradio_instructions_received={}\nlogging_evidence_found={}\nlogging_evidence_reported={}\nboundary_0={}\nboundary_1={}\nboundary_2={}\nboundary_3={}\nhut_0={}\nhut_1={}\nhut_2={}\n",
        cycle.day_number,
        cycle.hour_of_day,
        mission.save_count,
        mission.health,
        mission.hunger,
        mission.generator_fuel_checked,
        mission.day_shift_reported,
        mission.day2_patok_rechecked,
        mission.day2_supply_collected,
        mission.day2_darma_note_read,
        mission.day3_fuel_refilled,
        mission.day3_lines_repaired,
        mission.day3_sos_received,
        mission.generator_running,
        mission.house_lights_on,
        mission.radio_instructions_received,
        mission.logging_evidence_found,
        mission.logging_evidence_reported,
        mission.boundary_posts_inspected[0],
        mission.boundary_posts_inspected[1],
        mission.boundary_posts_inspected[2],
        mission.boundary_posts_inspected[3],
        mission.powered_huts[0],
        mission.powered_huts[1],
        mission.powered_huts[2],
    );
    std::fs::write(save_file_path(), payload).is_ok()
}

pub fn load_game_state(mission: &mut MissionState, cycle: &mut DayNightCycle) -> bool {
    let Ok(content) = std::fs::read_to_string(save_file_path()) else {
        return false;
    };
    for line in content.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "day_number" => {
                if let Ok(val) = v.parse::<u32>() {
                    cycle.day_number = val.max(1);
                }
            }
            "hour_of_day" => {
                if let Ok(val) = v.parse::<f32>() {
                    cycle.hour_of_day = val.rem_euclid(24.0);
                }
            }
            "save_count" => {
                if let Ok(val) = v.parse::<u32>() {
                    mission.save_count = val;
                }
            }
            "health" => {
                if let Ok(val) = v.parse::<f32>() {
                    mission.health = val.clamp(0.0, 100.0);
                }
            }
            "generator_fuel_checked" => mission.generator_fuel_checked = v == "true",
            "hunger" => {
                if let Ok(val) = v.parse::<f32>() {
                    mission.hunger = val.clamp(0.0, 100.0);
                }
            }
            "day_shift_reported" => mission.day_shift_reported = v == "true",
            "day2_patok_rechecked" => mission.day2_patok_rechecked = v == "true",
            "day2_supply_collected" => mission.day2_supply_collected = v == "true",
            "day2_darma_note_read" => mission.day2_darma_note_read = v == "true",
            "day3_fuel_refilled" => mission.day3_fuel_refilled = v == "true",
            "day3_lines_repaired" => {
                if let Ok(val) = v.parse::<u8>() {
                    mission.day3_lines_repaired = val.min(2);
                }
            }
            "day3_sos_received" => mission.day3_sos_received = v == "true",
            "generator_running" => mission.generator_running = v == "true",
            "house_lights_on" => mission.house_lights_on = v == "true",
            "radio_instructions_received" => mission.radio_instructions_received = v == "true",
            "logging_evidence_found" => mission.logging_evidence_found = v == "true",
            "logging_evidence_reported" => mission.logging_evidence_reported = v == "true",
            "boundary_0" => mission.boundary_posts_inspected[0] = v == "true",
            "boundary_1" => mission.boundary_posts_inspected[1] = v == "true",
            "boundary_2" => mission.boundary_posts_inspected[2] = v == "true",
            "boundary_3" => mission.boundary_posts_inspected[3] = v == "true",
            "hut_0" => mission.powered_huts[0] = v == "true",
            "hut_1" => mission.powered_huts[1] = v == "true",
            "hut_2" => mission.powered_huts[2] = v == "true",
            _ => {}
        }
    }
    mission.is_daytime = cycle.is_daytime();
    mission.chapter_time_minutes = ((cycle.hour_of_day * 60.0).round() as u16) % 1440;
    mission.arrived_at_post = true;
    mission.status_hint = format!(
        "Save dimuat ({}, {}). Lanjutkan tugas jaga Pos Sektor IV.",
        cycle.phase_banner(),
        cycle.clock_label()
    );
    true
}

#[derive(Resource, Default, Debug, Clone)]
pub struct CheckpointSpawnOverride {
    pub pos: Option<Vec3>,
    pub manual_save_requested: bool,
    pub pending_checkpoint_load: bool,
}

fn active_world_to_code(world: ActiveWorld) -> u8 {
    match world {
        ActiveWorld::Chapter1 => 1,
        ActiveWorld::Chapter2 => 2,
        ActiveWorld::World3DukuhSela => 3,
        ActiveWorld::World4MenaraApi => 4,
        ActiveWorld::World5PetilasanGua => 5,
        ActiveWorld::World6PuncakSura => 6,
    }
}

fn code_to_active_world(code: u8) -> ActiveWorld {
    match code {
        2 => ActiveWorld::Chapter2,
        3 => ActiveWorld::World3DukuhSela,
        4 => ActiveWorld::World4MenaraApi,
        5 => ActiveWorld::World5PetilasanGua,
        6 => ActiveWorld::World6PuncakSura,
        _ => ActiveWorld::Chapter1,
    }
}

/// Fungsi khusus penyimpanan checkpoint cerita penuh (Base Hub, World 1-6, logistik & posisi pemain).
/// Tinggal dipanggil kapan saja setiap ada progres cerita baru.
/// Titik berdiri aman di tengah lantai kamar tidur Pos Sektor IV (100% bebas collider kasur & nakas).
pub const BEDROOM_SAFE_SPAWN: Vec3 = Vec3::new(3.65, 0.25, -3.20);

/// Memastikan posisi spawn/save di Chapter 1 tidak pernah berada di dalam collider Kasur atau Nakas kamar tidur.
pub fn sanitize_ch1_spawn(pos: Vec3) -> Vec3 {
    // Kasur: x in [1.71..2.76], z in [-5.39..-3.44] + radius pemain 0.34m
    let in_bed = (1.36..=3.12).contains(&pos.x) && (-5.72..=-3.08).contains(&pos.z);
    // Nakas (Save Point): x in [2.80..3.28], z in [-5.39..-4.94] + radius pemain 0.34m
    let in_nightstand = (2.45..=3.62).contains(&pos.x) && (-5.72..=-4.58).contains(&pos.z);
    if in_bed || in_nightstand {
        BEDROOM_SAFE_SPAWN
    } else {
        pos
    }
}

pub fn save_story_checkpoint(
    mission: &MissionState,
    cycle: &DayNightCycle,
    active_world: ActiveWorld,
    ch2: &Ch2MissionState,
    ext: &ExtendedStoryState,
    player_pos: Option<Vec3>,
) -> bool {
    let raw_pos = player_pos.unwrap_or(BEDROOM_SAFE_SPAWN);
    let pos = if active_world == ActiveWorld::Chapter1 {
        sanitize_ch1_spawn(raw_pos)
    } else {
        raw_pos
    };
    let payload = format!(
        concat!(
            "day_number={}
hour_of_day={:.4}
save_count={}
health={:.2}
hunger={:.2}
",
            "generator_fuel_checked={}
day_shift_reported={}
day2_patok_rechecked={}
",
            "day2_supply_collected={}
day2_darma_note_read={}
day3_fuel_refilled={}
",
            "day3_lines_repaired={}
day3_sos_received={}
generator_running={}
",
            "house_lights_on={}
radio_instructions_received={}
logging_evidence_found={}
",
            "logging_evidence_reported={}
boundary_0={}
boundary_1={}
boundary_2={}
boundary_3={}
",
            "hut_0={}
hut_1={}
hut_2={}
",
            "inspected_logbook={}
archive_tape_played={}
warning_note_read={}
",
            "kitchen_window_checked={}
returned_to_post={}
back_door_locked={}
",
            "night_calls_answered={}
active_world={}
ckpt_x={:.3}
ckpt_y={:.3}
ckpt_z={:.3}
",
            "ch2_entered={}
ch2_camp={}
ch2_badge={}
ch2_log={}
ch2_escaped={}
",
            "ext_road_supply={}
ext_crates={}
ext_drop_day={}
ext_machete={}
ext_rep_bat={}
",
            "ext_bolt_rope={}
ext_planks={}
ext_lamp={}
ext_seal_dec={}
",
            "ext_ch2_clears={}
ext_ch2_markers={}
ext_ch2_rep={}
",
            "ext_w3_houses={}
ext_w3_lantern={}
ext_w3_radio={}
",
            "ext_w4_bridge={}
ext_w4_cables={}
ext_w4_cal={}
ext_w4_tape2={}
",
            "ext_w5_lamps={}
ext_w5_frags={}
ext_w5_insp={}
ext_w5_rest={}
",
            "ext_w6_lanterns={}
ext_w6_darma={}
ext_w6_ending={}
"
        ),
        cycle.day_number,
        cycle.hour_of_day,
        mission.save_count,
        mission.health.max(35.0),
        mission.hunger.max(35.0),
        mission.generator_fuel_checked,
        mission.day_shift_reported,
        mission.day2_patok_rechecked,
        mission.day2_supply_collected,
        mission.day2_darma_note_read,
        mission.day3_fuel_refilled,
        mission.day3_lines_repaired,
        mission.day3_sos_received,
        mission.generator_running,
        mission.house_lights_on,
        mission.radio_instructions_received,
        mission.logging_evidence_found,
        mission.logging_evidence_reported,
        mission.boundary_posts_inspected[0],
        mission.boundary_posts_inspected[1],
        mission.boundary_posts_inspected[2],
        mission.boundary_posts_inspected[3],
        mission.powered_huts[0],
        mission.powered_huts[1],
        mission.powered_huts[2],
        mission.inspected_logbook,
        mission.archive_tape_played,
        mission.warning_note_read,
        mission.kitchen_window_checked,
        mission.returned_to_post,
        mission.back_door_locked,
        mission.night_calls_answered,
        active_world_to_code(active_world),
        pos.x,
        pos.y,
        pos.z,
        ch2.entered,
        ch2.camp_clue_found,
        ch2.badge_clue_found,
        ch2.log_book_found,
        ch2.escaped_forest,
        ext.road_supply_available,
        ext.supply_crates_delivered,
        ext.last_supply_drop_day,
        ext.has_machete,
        ext.has_repeater_battery,
        ext.has_bolt_cutter_rope,
        ext.has_bridge_planks,
        ext.has_portable_lamp,
        ext.archive_seal_order_decoded,
        ext.ch2_path_clears,
        ext.ch2_trail_markers_placed,
        ext.ch2_repeater_powered,
        ext.w3_houses_searched,
        ext.w3_hall_lantern_lit,
        ext.w3_radio_tuned_steps,
        ext.w4_bridge_planks_fixed,
        ext.w4_tower_cables_fixed,
        ext.w4_antenna_calibrated_steps,
        ext.w4_tape2_collected,
        ext.w5_cave_lamps_placed,
        ext.w5_fragments_found,
        ext.w5_patok_inspected,
        ext.w5_patok_restored,
        ext.w6_lanterns_lit,
        ext.w6_darma_found,
        ext.w6_ending_reached.unwrap_or(0),
    );
    std::fs::write(save_file_path(), payload).is_ok()
}

/// Memuat checkpoint cerita penuh dari penyimpanan agar Game Over & Continue kembali tepat di progres terakhir.
pub fn load_story_checkpoint(
    mission: &mut MissionState,
    cycle: &mut DayNightCycle,
    active_world: &mut ActiveWorld,
    ch2: &mut Ch2MissionState,
    ext: &mut ExtendedStoryState,
    spawn_override: &mut CheckpointSpawnOverride,
) -> bool {
    if !load_game_state(mission, cycle) {
        return false;
    }
    let Ok(content) = std::fs::read_to_string(save_file_path()) else {
        return false;
    };
    let mut cx: Option<f32> = None;
    let mut cy: Option<f32> = None;
    let mut cz: Option<f32> = None;
    for line in content.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "inspected_logbook" => mission.inspected_logbook = v == "true",
            "archive_tape_played" => mission.archive_tape_played = v == "true",
            "warning_note_read" => mission.warning_note_read = v == "true",
            "kitchen_window_checked" => mission.kitchen_window_checked = v == "true",
            "returned_to_post" => mission.returned_to_post = v == "true",
            "back_door_locked" => mission.back_door_locked = v == "true",
            "night_calls_answered" => {
                if let Ok(val) = v.parse::<u32>() {
                    mission.night_calls_answered = val;
                }
            }
            "active_world" => {
                if let Ok(val) = v.parse::<u8>() {
                    *active_world = code_to_active_world(val);
                }
            }
            "ckpt_x" => cx = v.parse::<f32>().ok(),
            "ckpt_y" => cy = v.parse::<f32>().ok(),
            "ckpt_z" => cz = v.parse::<f32>().ok(),
            "ch2_entered" => ch2.entered = v == "true",
            "ch2_camp" => ch2.camp_clue_found = v == "true",
            "ch2_badge" => ch2.badge_clue_found = v == "true",
            "ch2_log" => ch2.log_book_found = v == "true",
            "ch2_escaped" => ch2.escaped_forest = v == "true",
            "ext_road_supply" => ext.road_supply_available = v == "true",
            "ext_crates" => {
                if let Ok(val) = v.parse::<u32>() {
                    ext.supply_crates_delivered = val;
                }
            }
            "ext_drop_day" => {
                if let Ok(val) = v.parse::<u32>() {
                    ext.last_supply_drop_day = val.max(1);
                }
            }
            "ext_machete" => ext.has_machete = v == "true",
            "ext_rep_bat" => ext.has_repeater_battery = v == "true",
            "ext_bolt_rope" => ext.has_bolt_cutter_rope = v == "true",
            "ext_planks" => ext.has_bridge_planks = v == "true",
            "ext_lamp" => ext.has_portable_lamp = v == "true",
            "ext_seal_dec" => ext.archive_seal_order_decoded = v == "true",
            "ext_ch2_clears" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.ch2_path_clears = val.min(3);
                }
            }
            "ext_ch2_markers" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.ch2_trail_markers_placed = val.min(3);
                }
            }
            "ext_ch2_rep" => ext.ch2_repeater_powered = v == "true",
            "ext_w3_houses" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w3_houses_searched = val.min(4);
                }
            }
            "ext_w3_lantern" => ext.w3_hall_lantern_lit = v == "true",
            "ext_w3_radio" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w3_radio_tuned_steps = val.min(3);
                }
            }
            "ext_w4_bridge" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w4_bridge_planks_fixed = val.min(3);
                }
            }
            "ext_w4_cables" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w4_tower_cables_fixed = val.min(2);
                }
            }
            "ext_w4_cal" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w4_antenna_calibrated_steps = val.min(3);
                }
            }
            "ext_w4_tape2" => ext.w4_tape2_collected = v == "true",
            "ext_w5_lamps" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w5_cave_lamps_placed = val.min(3);
                }
            }
            "ext_w5_frags" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w5_fragments_found = val.min(3);
                }
            }
            "ext_w5_insp" => ext.w5_patok_inspected = v == "true",
            "ext_w5_rest" => ext.w5_patok_restored = v == "true",
            "ext_w6_lanterns" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w6_lanterns_lit = val.min(3);
                }
            }
            "ext_w6_darma" => ext.w6_darma_found = v == "true",
            "ext_w6_ending" => {
                if let Ok(val) = v.parse::<u8>() {
                    ext.w6_ending_reached = if val > 0 { Some(val) } else { None };
                }
            }
            _ => {}
        }
    }
    if let (Some(x), Some(y), Some(z)) = (cx, cy, cz) {
        let loaded = Vec3::new(x, y, z);
        let safe = if *active_world == ActiveWorld::Chapter1 {
            sanitize_ch1_spawn(loaded)
        } else {
            loaded
        };
        spawn_override.pos = Some(safe);
    } else if *active_world == ActiveWorld::Chapter1 {
        spawn_override.pos = Some(BEDROOM_SAFE_SPAWN);
    }
    mission.health = mission.health.max(80.0);
    mission.hunger = mission.hunger.max(70.0);
    mission.status_hint = format!(
        "Checkpoint dimuat ({}, {}). Melanjutkan progres cerita terakhir.",
        cycle.phase_banner(),
        cycle.clock_label()
    );
    true
}

/// Sistem otomatis memanggil `save_story_checkpoint` setiap kali ada progres cerita baru di World 1-6.
#[allow(clippy::too_many_arguments)]
fn auto_save_story_checkpoint_system(
    phase: Res<GamePhase>,
    mut active_world: ResMut<ActiveWorld>,
    mut mission: ResMut<MissionState>,
    mut ch2: ResMut<Ch2MissionState>,
    mut ext: ResMut<ExtendedStoryState>,
    mut cycle: Option<ResMut<DayNightCycle>>,
    mut ckpt_override: ResMut<CheckpointSpawnOverride>,
    mut player_q: Query<&mut Transform, With<player::PlayerRoot>>,
    mut last_fingerprint: Local<Option<u64>>,
) {
    if ckpt_override.pending_checkpoint_load {
        ckpt_override.pending_checkpoint_load = false;
        if let Some(ref mut c) = cycle {
            load_story_checkpoint(
                &mut mission,
                c,
                &mut active_world,
                &mut ch2,
                &mut ext,
                &mut ckpt_override,
            );
        }
        if let (Ok(mut p_tf), Some(pos)) = (player_q.single_mut(), ckpt_override.pos.take()) {
            p_tf.translation = pos;
        }
        *last_fingerprint = None;
        return;
    }
    if let (Ok(mut p_tf), Some(pos)) = (player_q.single_mut(), ckpt_override.pos.take()) {
        p_tf.translation = pos;
    }
    if *phase != GamePhase::Playing {
        return;
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    active_world_to_code(*active_world).hash(&mut h);
    cycle.as_ref().map_or(1, |c| c.day_number).hash(&mut h);
    mission.generator_running.hash(&mut h);
    mission.house_lights_on.hash(&mut h);
    mission.radio_instructions_received.hash(&mut h);
    mission.logging_evidence_found.hash(&mut h);
    mission.logging_evidence_reported.hash(&mut h);
    mission.day_shift_reported.hash(&mut h);
    mission.boundary_posts_inspected.hash(&mut h);
    mission.powered_huts.hash(&mut h);
    mission.inspected_logbook.hash(&mut h);
    mission.archive_tape_played.hash(&mut h);
    mission.warning_note_read.hash(&mut h);
    mission.kitchen_window_checked.hash(&mut h);
    mission.back_door_locked.hash(&mut h);
    mission.day2_patok_rechecked.hash(&mut h);
    mission.day2_supply_collected.hash(&mut h);
    mission.day2_darma_note_read.hash(&mut h);
    mission.day3_fuel_refilled.hash(&mut h);
    mission.day3_lines_repaired.hash(&mut h);
    mission.day3_sos_received.hash(&mut h);
    ch2.camp_clue_found.hash(&mut h);
    ch2.badge_clue_found.hash(&mut h);
    ch2.log_book_found.hash(&mut h);
    ch2.escaped_forest.hash(&mut h);
    ext.supply_crates_delivered.hash(&mut h);
    ext.ch2_path_clears.hash(&mut h);
    ext.ch2_trail_markers_placed.hash(&mut h);
    ext.ch2_repeater_powered.hash(&mut h);
    ext.w3_houses_searched.hash(&mut h);
    ext.w3_hall_lantern_lit.hash(&mut h);
    ext.w3_radio_tuned_steps.hash(&mut h);
    ext.w4_bridge_planks_fixed.hash(&mut h);
    ext.w4_tower_cables_fixed.hash(&mut h);
    ext.w4_antenna_calibrated_steps.hash(&mut h);
    ext.w4_tape2_collected.hash(&mut h);
    ext.w5_cave_lamps_placed.hash(&mut h);
    ext.w5_fragments_found.hash(&mut h);
    ext.w5_patok_inspected.hash(&mut h);
    ext.archive_seal_order_decoded.hash(&mut h);
    ext.w5_patok_restored.hash(&mut h);
    ext.w6_lanterns_lit.hash(&mut h);
    ext.w6_darma_found.hash(&mut h);
    ext.w6_ending_reached.hash(&mut h);
    let fp = h.finish();

    let manual = ckpt_override.manual_save_requested;
    if manual {
        ckpt_override.manual_save_requested = false;
    }
    if manual || last_fingerprint.is_some_and(|prev| prev != fp) {
        let default_cycle = DayNightCycle::default();
        let active_cycle = cycle.as_deref().unwrap_or(&default_cycle);
        let p_pos = player_q.single().ok().map(|t| t.translation);
        save_story_checkpoint(&mission, active_cycle, *active_world, &ch2, &ext, p_pos);
        *last_fingerprint = Some(fp);
    } else if last_fingerprint.is_none() {
        *last_fingerprint = Some(fp);
    }
}

fn apply_checkpoint_spawn_override(
    phase: Res<GamePhase>,
    mut override_res: ResMut<CheckpointSpawnOverride>,
    mut player_q: Query<&mut Transform, With<player::PlayerRoot>>,
) {
    if *phase != GamePhase::Playing {
        return;
    }
    let Some(pos) = override_res.pos else {
        return;
    };
    if let Ok(mut tf) = player_q.single_mut() {
        tf.translation = pos;
        override_res.pos = None;
    }
}


#[cfg(target_os = "android")]
fn is_mali_android_gpu() -> bool {
    unsafe extern "C" {
        fn __system_property_get(
            name: *const std::ffi::c_char,
            value: *mut std::ffi::c_char,
        ) -> std::ffi::c_int;
    }

    let read_prop = |prop: &[u8]| -> String {
        let mut buf = [0_u8; 128];
        let len = unsafe {
            __system_property_get(
                prop.as_ptr().cast::<std::ffi::c_char>(),
                buf.as_mut_ptr().cast::<std::ffi::c_char>(),
            )
        };
        if len > 0 {
            let len = (len as usize).min(buf.len());
            String::from_utf8_lossy(&buf[..len]).to_ascii_lowercase()
        } else {
            String::new()
        }
    };

    let vulkan_hw = read_prop(b"ro.hardware.vulkan\0");
    let egl_hw = read_prop(b"ro.hardware.egl\0");
    let board = read_prop(b"ro.board.platform\0");

    if vulkan_hw.contains("adreno") || egl_hw.contains("adreno") {
        return false;
    }
    vulkan_hw.contains("mali")
        || egl_hw.contains("mali")
        || board.starts_with("mt")
        || board.starts_with("exynos")
        || std::path::Path::new("/dev/mali0").exists()
}

#[cfg(target_os = "android")]
fn android_render_plugin() -> bevy::render::RenderPlugin {
    use bevy::render::settings::{Backends, WgpuSettings};
    bevy::render::RenderPlugin {
        render_creation: WgpuSettings {
            backends: Some(Backends::VULKAN),
            ..default()
        }
        .into(),
        ..default()
    }
}

#[bevy_main]
pub fn main() {
    let default_plugins = DefaultPlugins
        .set(AssetPlugin {
            file_path: assets::asset_root_path(),
            ..default()
        })
        .set(ImagePlugin::default_linear())
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "Wono Peteng".to_string(),
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Current),
                resizable: false,
                ..default()
            }),
            ..default()
        });
    #[cfg(target_os = "android")]
    let default_plugins = default_plugins.set(android_render_plugin());

    let mut app = App::new();
    app.set_error_handler(bevy::ecs::error::warn);
    app.add_plugins(default_plugins);
    #[cfg(target_os = "android")]
    if is_mali_android_gpu() {
        use bevy::render::batching::gpu_preprocessing::{
            GpuPreprocessingMode, GpuPreprocessingSupport,
        };
        use bevy::render::RenderApp;
        app.sub_app_mut(RenderApp)
            .insert_resource(GpuPreprocessingSupport {
                max_supported_mode: GpuPreprocessingMode::None,
            });
    }
    app
        .insert_resource(ClearColor(Color::srgb(0.04, 0.055, 0.08)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.42, 0.50, 0.68),
            brightness: 18.0,
            affects_lightmapped_meshes: true,
        })
        .init_resource::<GamePhase>()
        .init_state::<GameplayVegetationState>()
        .init_resource::<GamePaused>()
        .init_resource::<GraphicsSettings>()
        .init_resource::<MenuPage>()
        .init_resource::<PausePage>()
        .init_resource::<DayNightCycle>()
        .insert_resource(MissionState::default())
        .init_resource::<InventoryState>()
        .init_resource::<PendingGameStart>()
        .init_resource::<ActiveWorld>()
        .init_resource::<Ch2MissionState>()
        .init_resource::<DocumentOverlayState>()
        .init_resource::<ExtendedStoryState>()
        .init_resource::<CheckpointSpawnOverride>()
        .init_resource::<SharedEnvironmentMap>()
        .add_plugins((
            SeedlingPlugins,
            ProceduralTexturesPlugin,
            WorldCh1Plugin,
            WorldCh2Plugin,
            WorldExtendedPlugin,
            VfxPlugin,
            DialogueVoicePlugin,
            PlayerPlugin,
            PhonePlugin,
            VegetationAtmospherePlugin,
        ))
        .add_systems(
            Startup,
            (
                configure_cluster_settings,
                setup_loading_screen,
                setup_pause_overlay,
                setup_game_over_overlay,
                #[cfg(target_os = "android")]
                enable_android_immersive_fullscreen,
            ),
        )
        .add_systems(
            Update,
            (
                update_loading_screen,
                animate_main_menu_camera,
                attach_main_menu_artwork,
                scroll_settings_panel_system,
                handle_main_menu_interactions,
                handle_pause_interactions,
                handle_game_over_interactions,
                sync_main_menu_panels,
                sync_pause_overlay,
                sync_game_over_overlay,
                auto_save_story_checkpoint_system,
                apply_checkpoint_spawn_override,
                sync_graphics_labels,
                update_day_night_cycle,
                apply_graphics_settings,
                update_mission_progression,
                animate_horror_atmosphere,
                sync_gameplay_vegetation_state,
                #[cfg(target_os = "android")]
                sync_android_immersive_fullscreen,
            )
                .chain(),
        )
        .run();
}

fn configure_cluster_settings(
    cluster_settings: Option<ResMut<bevy::light::cluster::GlobalClusterSettings>>,
) {
    if let Some(mut settings) = cluster_settings {
        settings.gpu_clustering = None;
    }
}

fn setup_loading_screen(mut commands: Commands) {
    spawn_loading_screen_ui(&mut commands);
}

pub(crate) fn spawn_loading_screen_ui(commands: &mut Commands) {
    commands.spawn((Camera2d, LoadingCamera));
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(24.0)),
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.032, 0.028, 0.026)),
            GlobalZIndex(500),
            LoadingScreenRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("WONO PETENG"),
                TextFont {
                    font_size: FontSize::Px(40.0),
                    ..default()
                },
                TextColor(Color::srgb(0.97, 0.93, 0.86)),
            ));
            root.spawn((
                Text::new("Pos Pengawasan Hutan • Sektor IV"),
                TextFont {
                    font_size: FontSize::Px(15.5),
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.66, 0.38)),
            ));

            root.spawn((
                Node {
                    width: Val::Percent(82.0),
                    max_width: Val::Px(420.0),
                    height: Val::Px(12.0),
                    margin: UiRect::top(Val::Px(12.0)),
                    padding: UiRect::all(Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.09, 0.075, 0.065, 0.95)),
                BorderColor::all(Color::srgba(0.76, 0.58, 0.34, 0.62)),
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.88, 0.64, 0.28)),
                    LoadingBarFill,
                ));
            });

            root.spawn((
                Text::new("0%"),
                TextFont {
                    font_size: FontSize::Px(14.5),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.88, 0.80)),
                LoadingPercentText,
            ));

            root.spawn((
                Text::new("Menyiapkan tekstur & aset hutan..."),
                TextFont {
                    font_size: FontSize::Px(13.5),
                    ..default()
                },
                TextColor(Color::srgba(0.70, 0.78, 0.73, 0.88)),
                LoadingStatusText,
            ));
        });
}

#[derive(bevy::ecs::system::SystemParam)]
struct LoadingUiQueries<'w, 's> {
    loading_root_q: Query<'w, 's, Entity, With<LoadingScreenRoot>>,
    loading_cam_q: Query<'w, 's, Entity, With<LoadingCamera>>,
    bar_q: Query<'w, 's, &'static mut Node, With<LoadingBarFill>>,
    pct_q: Query<'w, 's, &'static mut Text, (With<LoadingPercentText>, Without<LoadingStatusText>)>,
    status_q: Query<'w, 's, &'static mut Text, (With<LoadingStatusText>, Without<LoadingPercentText>)>,
}

#[allow(clippy::too_many_arguments)]
fn update_loading_screen(
    mut commands: Commands,
    time: Res<Time>,
    mut phase: ResMut<GamePhase>,
    mut pending_start: ResMut<PendingGameStart>,
    settings: Res<GraphicsSettings>,
    asset_server: Option<Res<AssetServer>>,
    game_assets: Option<Res<GameAssets>>,
    textures_preload: Option<Res<TexturesPreloadState>>,
    veg_preload: Option<Res<VegetationPreloadState>>,
    tree_pools: Option<Res<Assets<TreePool>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut shared_env: Option<ResMut<SharedEnvironmentMap>>,
    mut ui: LoadingUiQueries,
) {
    if *phase != GamePhase::Loading {
        return;
    }

    let asset_progress = match (asset_server.as_deref(), game_assets.as_deref()) {
        (Some(server), Some(assets)) => assets.load_progress(server),
        _ => assets::AssetLoadProgress {
            loaded: 1,
            total: 1,
        },
    };
    let textures_applied = textures_preload
        .as_ref()
        .is_some_and(|t| t.external_textures_applied)
        || asset_server.is_none();
    let veg_ready = veg_preload.as_ref().is_none_or(|v| v.is_ready());
    let veg_frac = match (veg_preload.as_deref(), tree_pools.as_deref()) {
        (Some(v), Some(p)) => v.progress_fraction(p),
        _ => 1.0,
    };

    if let Some(target) = pending_start.target {
        pending_start.elapsed += time.delta_secs();
        let ready = asset_progress.is_complete() && textures_applied && veg_ready;
        let anim_frac = (pending_start.elapsed / 0.85).clamp(0.0, 1.0);
        let overall = if ready {
            anim_frac
        } else {
            (anim_frac * 0.85).min(0.85)
        };
        let pct = (overall * 100.0).round() as u32;

        for mut node in &mut ui.bar_q {
            node.width = Val::Percent(overall * 100.0);
        }
        for mut txt in &mut ui.pct_q {
            txt.0 = format!("{pct}%");
        }
        for mut txt in &mut ui.status_q {
            txt.0 = match target {
                PendingStartTarget::NewGame => {
                    "Menyiapkan Pos Sektor IV & vegetasi hutan...".to_string()
                }
                PendingStartTarget::ContinueSave => {
                    "Memuat data patroli tersimpan...".to_string()
                }
                PendingStartTarget::Chapter2Transition => {
                    "Memasuki Hutan Larangan (Chapter 2)...".to_string()
                }
                PendingStartTarget::Chapter1Return => {
                    "Kembali ke Pos Sektor IV (Base Hub)...".to_string()
                }
                PendingStartTarget::World3Transition => {
                    "Memasuki World 3: Desa Kosong Dukuh Sela...".to_string()
                }
                PendingStartTarget::World4Transition => {
                    "Mendaki World 4: Menara Pantau Api & Lembah Kabut...".to_string()
                }
                PendingStartTarget::World5Transition => {
                    "Menuruni World 5: Petilasan Batu & Sungai Bawah Tanah...".to_string()
                }
                PendingStartTarget::World6Transition => {
                    "Menuju World 6: Puncak Wono Peteng (Malam Purnama Sura)...".to_string()
                }
            };
        }

        if ready && anim_frac >= 1.0 {
            for entity in &ui.loading_root_q {
                commands.entity(entity).despawn();
            }
            for entity in &ui.loading_cam_q {
                commands.entity(entity).despawn();
            }
            pending_start.target = None;
            pending_start.elapsed = 0.0;
            if target == PendingStartTarget::ContinueSave {
                commands.insert_resource(CheckpointSpawnOverride {
                    pos: None,
                    manual_save_requested: false,
                    pending_checkpoint_load: true,
                });
            } else if target == PendingStartTarget::NewGame {
                commands.insert_resource(CheckpointSpawnOverride::default());
                commands.insert_resource(ActiveWorld::Chapter1);
                commands.insert_resource(Ch2MissionState::default());
                commands.insert_resource(ExtendedStoryState::default());
            }
            *phase = match target {
                PendingStartTarget::NewGame => GamePhase::IntroSmsCutscene,
                PendingStartTarget::ContinueSave
                | PendingStartTarget::Chapter2Transition
                | PendingStartTarget::Chapter1Return
                | PendingStartTarget::World3Transition
                | PendingStartTarget::World4Transition
                | PendingStartTarget::World5Transition
                | PendingStartTarget::World6Transition => GamePhase::Playing,
            };
        }
        return;
    }

    let overall = (asset_progress.fraction() * 0.55
        + if textures_applied { 0.15 } else { 0.0 }
        + veg_frac * 0.30)
        .clamp(0.0, 1.0);
    let pct = (overall * 100.0).round() as u32;

    for mut node in &mut ui.bar_q {
        node.width = Val::Percent(overall * 100.0);
    }
    for mut txt in &mut ui.pct_q {
        txt.0 = format!("{pct}%");
    }
    for mut txt in &mut ui.status_q {
        txt.0 = if !asset_progress.is_complete() {
            format!(
                "Memuat tekstur & aset lingkungan... ({}/{})",
                asset_progress.loaded, asset_progress.total
            )
        } else if !textures_applied {
            "Mengikat tekstur ke material 3D...".to_string()
        } else if !veg_ready {
            "Menyiapkan vegetasi & pepohonan hutan...".to_string()
        } else {
            "Semua tekstur siap!".to_string()
        };
    }

    if asset_progress.is_complete() && textures_applied && veg_ready {
        for entity in &ui.loading_root_q {
            commands.entity(entity).despawn();
        }
        for entity in &ui.loading_cam_q {
            commands.entity(entity).despawn();
        }
        *phase = GamePhase::MainMenu;
        if let Some(ref mut imgs) = images {
            spawn_main_menu_ui_and_camera(&mut commands, imgs, shared_env.as_deref_mut(), &settings);
        }
    }
}

fn spawn_main_menu_ui_and_camera(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    shared_env: Option<&mut SharedEnvironmentMap>,
    settings: &GraphicsSettings,
) {
    let is_low = settings.quality == GraphicsQuality::Low;
    let mut cam = commands.spawn((
        Camera3d::default(),
        if is_low {
            Tonemapping::Reinhard
        } else {
            Tonemapping::TonyMcMapface
        },
        ColorGrading {
            global: ColorGradingGlobal {
                exposure: 0.0,
                temperature: -0.02,
                tint: 0.005,
                post_saturation: 0.96,
                ..default()
            },
            shadows: ColorGradingSection {
                saturation: 0.96,
                contrast: 1.00,
                gamma: 1.04,
                ..default()
            },
            midtones: ColorGradingSection {
                saturation: 0.98,
                contrast: 1.02,
                ..default()
            },
            highlights: ColorGradingSection {
                saturation: 0.92,
                gain: 0.98,
                ..default()
            },
        },
        #[cfg(target_os = "android")]
        Msaa::Off,
        #[cfg(target_os = "android")]
        bevy::render::view::NoIndirectDrawing,
        #[cfg(not(target_os = "android"))]
        Msaa::Sample4,
        #[cfg(target_os = "android")]
        ShadowFilteringMethod::Hardware2x2,
        #[cfg(not(target_os = "android"))]
        ShadowFilteringMethod::Gaussian,
        Exposure {
            ev100: settings.brightness.ev100(),
        },
        DistanceFog {
            color: Color::srgb(0.26, 0.34, 0.44),
            directional_light_color: Color::srgba(0.65, 0.72, 0.88, 0.45),
            directional_light_exponent: 10.0,
            falloff: FogFalloff::Exponential { density: 0.014 },
        },
        SpatialListener3D,
        Transform::from_xyz(6.4, 2.2, 13.8).looking_at(Vec3::new(0.0, 2.1, 3.2), Vec3::Y),
        MainMenuCamera,
    ));
    if !is_low {
        let env_light = match shared_env {
            Some(cache) => cache.get_or_create(images),
            None => EnvironmentMapLight::hemispherical_gradient(
                images,
                Color::srgb(0.44, 0.64, 0.92),
                Color::srgb(0.66, 0.74, 0.82),
                Color::srgb(0.13, 0.17, 0.10),
            )
            .with_intensity(240.0),
        };
        cam.insert((
            Hdr,
            env_light,
            Bloom {
                intensity: 0.14,
                low_frequency_boost: 0.55,
                ..Bloom::NATURAL
            },
        ));
    }

    let save_exists = has_save_file();

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                ..default()
            },
            BackgroundColor(Color::NONE),
            GlobalZIndex(100),
            MainMenuRoot,
        ))
        .with_children(|root| {
            // Fullscreen cinematic key-art backdrop (populated by attach_main_menu_artwork)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.03, 0.025, 0.022)),
                Pickable::IGNORE,
                MainMenuBackdropSlot,
            ));

            // Left frosted obsidian scrim keeping the haunted outpost key-art open on the right
            root.spawn((
                Node {
                    width: Val::Percent(44.0),
                    min_width: Val::Px(310.0),
                    max_width: Val::Px(460.0),
                    height: Val::Percent(100.0),
                    padding: UiRect {
                        left: Val::Px(36.0),
                        right: Val::Px(28.0),
                        top: Val::Px(32.0),
                        bottom: Val::Px(24.0),
                    },
                    border: UiRect::right(Val::Px(1.0)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.035, 0.030, 0.026, 0.82)),
                BorderColor::all(Color::srgba(0.84, 0.66, 0.38, 0.22)),
            ))
            .with_children(|left| {
                // Header: App Emblem + Cinematic Title & Warm Amber Accent
                left.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|brand| {
                        brand.spawn((
                            Node {
                                width: Val::Px(52.0),
                                height: Val::Px(52.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(12.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.12, 0.09, 0.06, 0.90)),
                            BorderColor::all(Color::srgba(0.88, 0.68, 0.36, 0.72)),
                            Pickable::IGNORE,
                            MainMenuAppIconSlot,
                        ));
                        brand.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|t| {
                            t.spawn((
                                Text::new("WONO PETENG"),
                                TextFont {
                                    font_size: FontSize::Px(40.0),
                                    ..default()
                                },
                                TextColor(Color::srgb(0.97, 0.94, 0.87)),
                            ));
                            t.spawn((
                                Text::new("Pos Pengawasan Hutan • Sektor IV"),
                                TextFont {
                                    font_size: FontSize::Px(14.5),
                                    ..default()
                                },
                                TextColor(Color::srgb(0.86, 0.68, 0.38)),
                            ));
                        });
                    });
                    // Thin warm amber accent bar
                    hdr.spawn((
                        Node {
                            width: Val::Px(88.0),
                            height: Val::Px(2.5),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.88, 0.64, 0.28, 0.85)),
                        Pickable::IGNORE,
                    ));
                });

                // Menu Panels (Main & Pengaturan)
                left.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|panels_host| {
                    panels_host
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(12.0),
                                ..default()
                            },
                            MainMenuPanel(MenuPage::Main),
                        ))
                        .with_children(|panel| {
                            spawn_menu_button(
                                panel,
                                "Mulai Tugas Baru",
                                MenuAction::StartGame,
                                true,
                            );
                            spawn_menu_button(
                                panel,
                                if save_exists {
                                    "Lanjutkan Save"
                                } else {
                                    "Lanjutkan Save (Kosong)"
                                },
                                MenuAction::ContinueSave,
                                save_exists,
                            );
                            spawn_menu_button(
                                panel,
                                "Pengaturan",
                                MenuAction::OpenGraphics,
                                true,
                            );
                            spawn_menu_button(panel, "Keluar Game", MenuAction::QuitGame, true);
                        });

                });

                left.spawn(Node {
                    height: Val::Px(8.0),
                    ..default()
                });
            });

            // Soft gradient-like transition strip into the live 3D forest scene
            root.spawn((
                Node {
                    width: Val::Px(110.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.035, 0.030, 0.026, 0.26)),
            ));

            // Centered responsive modal overlay for Pengaturan (Settings)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.005, 0.010, 0.014, 0.80)),
                GlobalZIndex(110),
                MainMenuPanel(MenuPage::Graphics),
                Visibility::Hidden,
            ))
            .with_children(|modal| {
                modal
                    .spawn((
                        Node {
                            width: Val::Percent(90.0),
                            max_width: Val::Px(520.0),
                            max_height: Val::Vh(76.0),
                            padding: UiRect::all(Val::Px(16.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(10.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.055, 0.048, 0.044, 0.96)),
                        BorderColor::all(Color::srgba(0.82, 0.64, 0.38, 0.58)),
                    ))
                    .with_children(|panel| {
                        panel.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            Text::new("PENGATURAN"),
                            TextFont {
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.88, 0.94, 0.89)),
                        ));

                        spawn_settings_scroll_list(panel, settings);

                        // Pinned footer button
                        panel
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                flex_shrink: 0.0,
                                padding: UiRect::top(Val::Px(4.0)),
                                ..default()
                            })
                            .with_children(|footer| {
                                footer
                                    .spawn((
                                        Button,
                                        Interaction::None,
                                        Node {
                                            width: Val::Percent(100.0),
                                            height: Val::Px(44.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(8.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.36, 0.22, 0.10, 0.92)),
                                        BorderColor::all(Color::srgba(0.90, 0.68, 0.34, 0.82)),
                                        MenuAction::BackToMain,
                                    ))
                                    .with_children(|btn| {
                                        btn.spawn((
                                            Text::new("Simpan & Kembali"),
                                            TextFont {
                                                font_size: FontSize::Px(15.0),
                                                ..default()
                                            },
                                            TextColor(Color::srgb(0.92, 0.96, 0.92)),
                                        ));
                                    });
                            });
                    });
            });

            // Creator credit at bottom-right corner of Main Menu
            root.spawn((
                Text::new("made by @fazriachyar"),
                TextFont {
                    font_size: FontSize::Px(13.5),
                    ..default()
                },
                TextColor(Color::srgba(0.84, 0.87, 0.85, 0.75)),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(20.0),
                    bottom: Val::Px(18.0),
                    ..default()
                },
            ));
        });
}

fn attach_main_menu_artwork(
    mut commands: Commands,
    assets: Option<Res<crate::assets::GameAssets>>,
    backdrop_q: Query<Entity, (With<MainMenuBackdropSlot>, Without<ImageNode>)>,
    icon_q: Query<Entity, (With<MainMenuAppIconSlot>, Without<ImageNode>)>,
) {
    let Some(assets) = assets else {
        return;
    };
    if let Some(bg) = assets.ui_main_menu_bg.as_ref() {
        for entity in &backdrop_q {
            commands.entity(entity).insert(ImageNode::new(bg.clone()));
        }
    }
    if let Some(icon) = assets.ui_app_icon.as_ref() {
        for entity in &icon_q {
            commands.entity(entity).insert(ImageNode::new(icon.clone()));
        }
    }
}

fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    enabled: bool,
) {
    let is_primary = matches!(action, MenuAction::StartGame);
    let bg = if !enabled {
        Color::srgba(0.06, 0.055, 0.05, 0.42)
    } else if is_primary {
        Color::srgba(0.38, 0.22, 0.09, 0.88)
    } else {
        Color::srgba(0.08, 0.072, 0.065, 0.82)
    };
    let border = if !enabled {
        Color::srgba(0.35, 0.30, 0.26, 0.28)
    } else if is_primary {
        Color::srgba(0.92, 0.68, 0.34, 0.85)
    } else {
        Color::srgba(0.76, 0.60, 0.38, 0.42)
    };
    let text_col = if enabled {
        Color::srgb(0.96, 0.93, 0.87)
    } else {
        Color::srgba(0.62, 0.58, 0.52, 0.52)
    };
    parent
        .spawn((
            Button,
            Interaction::None,
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(320.0),
                height: Val::Px(50.0),
                justify_content: JustifyContent::FlexStart,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(18.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            action,
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(17.5),
                    ..default()
                },
                TextColor(text_col),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_settings_scroll_list(panel: &mut ChildSpawnerCommands, settings: &GraphicsSettings) {
    panel
        .spawn(Node {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            min_height: Val::Px(0.0),
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    min_height: Val::Px(0.0),
                    height: Val::Percent(100.0),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    ..default()
                },
                ScrollPosition::default(),
                SettingsScrollContainer,
            ))
            .with_children(|scroll_box| {
                scroll_box
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(10.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        SettingsScrollContent,
                    ))
                    .with_children(|list| {
                    spawn_setting_row(
                        list,
                        "Sensitivitas Kamera",
                        "Kecepatan putaran kamera saat menggeser layar.",
                        settings.camera_sensitivity.label(),
                        MenuAction::PrevSensitivity,
                        MenuAction::CycleSensitivity,
                        GraphicsLabel::Sensitivity,
                    );
                    spawn_setting_row(
                        list,
                        "Kualitas Grafis",
                        "Atur detail bayangan, kabut hutan, dan rintik hujan.",
                        settings.quality.label(),
                        MenuAction::PrevQuality,
                        MenuAction::CycleQuality,
                        GraphicsLabel::Quality,
                    );
                    spawn_setting_row(
                        list,
                        "Kecerahan Layar",
                        "Sesuaikan tingkat pencahayaan dan eksposur malam.",
                        settings.brightness.label(),
                        MenuAction::PrevBrightness,
                        MenuAction::CycleBrightness,
                        GraphicsLabel::Brightness,
                    );
                    spawn_setting_row(
                        list,
                        "Mode Layar",
                        "Pilih sinkronisasi otomatis atau mode hemat daya.",
                        settings.display_mode.label(),
                        MenuAction::PrevDisplayMode,
                        MenuAction::CycleDisplayMode,
                        GraphicsLabel::DisplayMode,
                    );
                });
            });
            row.spawn((
                Node {
                    width: Val::Px(14.0),
                    height: Val::Percent(100.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(7.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.05, 0.05, 0.88)),
                BorderColor::all(Color::srgba(0.24, 0.36, 0.30, 0.65)),
                SettingsScrollbarTrack,
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(1.5),
                        right: Val::Px(1.5),
                        top: Val::Px(0.0),
                        height: Val::Px(48.0),
                        border_radius: BorderRadius::all(Val::Px(5.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.45, 0.68, 0.56)),
                    Pickable::IGNORE,
                    SettingsScrollbarThumb,
                ));
            });
        });
}

fn spawn_setting_row(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    description: &str,
    value_label: &str,
    prev_action: MenuAction,
    next_action: MenuAction,
    graphics_label: GraphicsLabel,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.065, 0.06, 0.82)),
            BorderColor::all(Color::srgba(0.24, 0.35, 0.30, 0.65)),
        ))
        .with_children(|card| {
            card.spawn((
                Node {
                    width: Val::Percent(100.0),
                    ..default()
                },
                Text::new(title),
                TextFont {
                    font_size: FontSize::Px(14.5),
                    ..default()
                },
                TextColor(Color::srgb(0.90, 0.95, 0.90)),
            ));
            card.spawn((
                Node {
                    width: Val::Percent(100.0),
                    ..default()
                },
                Text::new(description),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgba(0.72, 0.80, 0.75, 0.88)),
            ));
            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|controls| {
                spawn_stepper_button(controls, "-", prev_action);
                controls
                    .spawn((
                        Button,
                        Interaction::None,
                        Node {
                            flex_grow: 1.0,
                            height: Val::Px(38.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(Val::Px(10.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.07, 0.11, 0.10, 0.88)),
                        BorderColor::all(Color::srgba(0.34, 0.48, 0.40, 0.78)),
                        next_action,
                    ))
                    .with_children(|val_btn| {
                        val_btn.spawn((
                            Text::new(value_label),
                            TextFont {
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.88, 0.93, 0.88)),
                            GraphicsLabelText(graphics_label),
                        ));
                    });
                spawn_stepper_button(controls, "+", next_action);
            });
        });
}

fn spawn_stepper_button(parent: &mut ChildSpawnerCommands, symbol: &str, action: MenuAction) {
    parent
        .spawn((
            Button,
            Interaction::None,
            Node {
                width: Val::Px(42.0),
                height: Val::Px(38.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.11, 0.10, 0.88)),
            BorderColor::all(Color::srgba(0.34, 0.48, 0.40, 0.78)),
            action,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(symbol),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.96, 0.92)),
                Pickable::IGNORE,
            ));
        });
}

fn animate_main_menu_camera(
    time: Res<Time>,
    phase: Res<GamePhase>,
    mut cam_q: Query<&mut Transform, With<MainMenuCamera>>,
) {
    if *phase != GamePhase::MainMenu {
        return;
    }
    let t = time.elapsed_secs();
    let orbit_angle = (t * 0.085).sin() * 0.32 + 0.36;
    let radius = 11.4 + (t * 0.055).sin() * 1.4;
    let target = Vec3::new(0.0, 2.05, 3.3);
    let cam_pos = Vec3::new(
        orbit_angle.sin() * radius,
        2.15 + (t * 0.13).sin() * 0.24,
        3.3 + orbit_angle.cos() * radius,
    );
    for mut tf in &mut cam_q {
        *tf = Transform::from_translation(cam_pos).looking_at(target, Vec3::Y);
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_main_menu_interactions(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut pending_start: ResMut<PendingGameStart>,
    mut page: ResMut<MenuPage>,
    mut settings: ResMut<GraphicsSettings>,
    mut mission: Option<ResMut<MissionState>>,
    mut cycle: Option<ResMut<DayNightCycle>>,
    mut intro: Option<ResMut<IntroJourney>>,
    mut inv: Option<ResMut<InventoryState>>,
    touches: Option<Res<Touches>>,
    mut exit_writer: MessageWriter<AppExit>,
    mut buttons: Query<
        (
            Entity,
            Ref<Interaction>,
            &MenuAction,
            &mut BackgroundColor,
            &mut BorderColor,
            Option<&UiGlobalTransform>,
            Option<&ComputedNode>,
            Option<&InheritedVisibility>,
        ),
        With<Button>,
    >,
    menu_root_q: Query<Entity, (With<MainMenuRoot>, Without<MainMenuPanel>)>,
    menu_camera_q: Query<Entity, With<MainMenuCamera>>,
) {
    for (entity, interaction, action, mut background, mut border, gt_opt, computed_opt, vis_opt) in &mut buttons {
        if *phase != GamePhase::MainMenu || !action.belongs_to_page(*page) {
            continue;
        }
        let is_visible = vis_opt.is_none_or(|v| v.get());
        if !is_visible {
            continue;
        }
        let is_disabled_continue = matches!(action, MenuAction::ContinueSave) && !has_save_file();
        if is_disabled_continue {
            continue;
        }
        let touch_pressed = match (touches.as_ref(), gt_opt, computed_opt) {
            (Some(touches_res), Some(gt), Some(computed)) => {
                let center = gt.affine().translation;
                let half = computed.size() * 0.5;
                touches_res.iter_just_pressed().any(|t| {
                    let p = t.position();
                    (p.x - center.x).abs() <= half.x + 14.0
                        && (p.y - center.y).abs() <= half.y + 14.0
                })
            }
            _ => false,
        };
        let effective = if touch_pressed {
            Interaction::Pressed
        } else if interaction.is_changed() {
            *interaction
        } else {
            continue;
        };
        let _ = entity;
        match effective {
            Interaction::Pressed => {
                match action {
                    MenuAction::StartGame => {
                        if let Some(ref mut m) = mission {
                            **m = MissionState::default();
                        }
                        if let Some(ref mut c) = cycle {
                            **c = DayNightCycle::default();
                        }
                        if let Some(ref mut i) = intro {
                            **i = IntroJourney::default();
                        }
                        if let Some(ref mut inventory) = inv {
                            **inventory = InventoryState::default();
                        }
                        pending_start.target = Some(PendingStartTarget::NewGame);
                        pending_start.elapsed = 0.0;
                        *phase = GamePhase::Loading;
                        if let Ok(root) = menu_root_q.single() {
                            commands.entity(root).despawn();
                        }
                        for camera in &menu_camera_q {
                            commands.entity(camera).despawn();
                        }
                        spawn_loading_screen_ui(&mut commands);
                    }
                    MenuAction::ContinueSave => {
                        if let (Some(ref mut m), Some(ref mut c)) = (mission.as_mut(), cycle.as_mut()) {
                            if load_game_state(m, c) {
                                if let Some(ref mut i) = intro {
                                    i.elapsed = 24.0;
                                    i.arrived = true;
                                    i.briefing_complete = true;
                                    i.departure_finished = true;
                                }
                                pending_start.target = Some(PendingStartTarget::ContinueSave);
                                pending_start.elapsed = 0.0;
                                *phase = GamePhase::Loading;
                                if let Ok(root) = menu_root_q.single() {
                                    commands.entity(root).despawn();
                                }
                                for camera in &menu_camera_q {
                                    commands.entity(camera).despawn();
                                }
                                spawn_loading_screen_ui(&mut commands);
                            }
                        }
                    }
                    MenuAction::OpenGraphics => *page = MenuPage::Graphics,
                    MenuAction::QuitGame => {
                        exit_writer.write(AppExit::Success);
                        #[cfg(target_os = "android")]
                        force_exit_android_app();
                    }
                    MenuAction::BackToMain => *page = MenuPage::Main,
                    MenuAction::CycleQuality => settings.quality = settings.quality.next(),
                    MenuAction::PrevQuality => settings.quality = settings.quality.prev(),
                    MenuAction::CycleBrightness => settings.brightness = settings.brightness.next(),
                    MenuAction::PrevBrightness => settings.brightness = settings.brightness.prev(),
                    MenuAction::CycleDisplayMode => {
                        settings.display_mode = settings.display_mode.next()
                    }
                    MenuAction::PrevDisplayMode => {
                        settings.display_mode = settings.display_mode.prev()
                    }
                    MenuAction::CycleSensitivity => {
                        settings.camera_sensitivity = settings.camera_sensitivity.next()
                    }
                    MenuAction::PrevSensitivity => {
                        settings.camera_sensitivity = settings.camera_sensitivity.prev()
                    }
                }
                *background = BackgroundColor(Color::srgb(0.36, 0.22, 0.10));
                *border = BorderColor::all(Color::srgb(0.95, 0.76, 0.44));
            }
            Interaction::Hovered => {
                *background = BackgroundColor(Color::srgb(0.20, 0.15, 0.11));
                *border = BorderColor::all(Color::srgb(0.88, 0.68, 0.38));
            }
            Interaction::None => {
                *background = BackgroundColor(Color::srgba(0.08, 0.072, 0.065, 0.82));
                *border = BorderColor::all(Color::srgba(0.76, 0.60, 0.38, 0.42));
            }
        }
    }
}

#[derive(Default)]
struct SettingsTouchDrag {
    finger: Option<u64>,
    last_y: f32,
    dragging_thumb: bool,
    mouse_dragging_thumb: bool,
}

#[allow(clippy::too_many_arguments)]
fn scroll_settings_panel_system(
    phase: Res<GamePhase>,
    page: Res<MenuPage>,
    paused: Res<GamePaused>,
    pause_page: Res<PausePage>,
    mouse_btn: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    mut wheel_ev: MessageReader<MouseWheel>,
    mut touch_ev: MessageReader<TouchInput>,
    mut drag: Local<SettingsTouchDrag>,
    mut scroll_q: Query<
        (&mut ScrollPosition, &ComputedNode, &UiGlobalTransform, &InheritedVisibility),
        (
            With<SettingsScrollContainer>,
            Without<SettingsScrollContent>,
            Without<SettingsScrollbarTrack>,
            Without<SettingsScrollbarThumb>,
        ),
    >,
    content_q: Query<
        (&ComputedNode, &InheritedVisibility),
        (
            With<SettingsScrollContent>,
            Without<SettingsScrollContainer>,
            Without<SettingsScrollbarTrack>,
            Without<SettingsScrollbarThumb>,
        ),
    >,
    track_q: Query<
        (&ComputedNode, &UiGlobalTransform, &InheritedVisibility),
        (
            With<SettingsScrollbarTrack>,
            Without<SettingsScrollContainer>,
            Without<SettingsScrollContent>,
            Without<SettingsScrollbarThumb>,
        ),
    >,
    mut thumb_q: Query<
        (&mut Node, &mut Visibility),
        (
            With<SettingsScrollbarThumb>,
            Without<SettingsScrollbarTrack>,
            Without<SettingsScrollContainer>,
            Without<SettingsScrollContent>,
        ),
    >,
) {
    let settings_active = (*phase == GamePhase::MainMenu && *page == MenuPage::Graphics)
        || (*phase != GamePhase::MainMenu && paused.0 && *pause_page == PausePage::Settings);
    if !settings_active {
        wheel_ev.clear();
        touch_ev.clear();
        drag.finger = None;
        drag.dragging_thumb = false;
        drag.mouse_dragging_thumb = false;
        return;
    }

    let mut wheel_delta = 0.0_f32;
    for ev in wheel_ev.read() {
        wheel_delta += match ev.unit {
            MouseScrollUnit::Line => ev.y * 34.0,
            MouseScrollUnit::Pixel => ev.y,
        };
    }

    let touch_events: Vec<TouchInput> = touch_ev.read().copied().collect();
    let content_h = content_q
        .iter()
        .find(|(_, vis)| vis.get())
        .map_or(0.0, |(c, _)| c.size().y);
    let active_track = track_q
        .iter()
        .find(|(_, _, vis)| vis.get())
        .map(|(c, gt, _)| (c.size(), gt.affine().translation));
    let cursor_pos = windows.single().ok().and_then(|w| w.cursor_position());

    for (mut scroll_pos, computed, gt, vis) in &mut scroll_q {
        if !vis.get() {
            continue;
        }
        let view_h = computed.size().y.max(1.0);
        let max_y = (content_h - view_h).max(0.0);
        if wheel_delta.abs() > 0.01 {
            scroll_pos.0.y = (scroll_pos.0.y - wheel_delta).clamp(0.0, max_y);
        }

        if let Some((track_size, track_center)) = active_track {
            let track_top = track_center.y - track_size.y * 0.5;
            let track_left = track_center.x - track_size.x * 0.5 - 12.0;
            let track_right = track_center.x + track_size.x * 0.5 + 12.0;
            let track_bottom = track_center.y + track_size.y * 0.5;

            if mouse_btn.just_pressed(MouseButton::Left) {
                if let Some(cp) = cursor_pos {
                    if cp.x >= track_left
                        && cp.x <= track_right
                        && cp.y >= track_top
                        && cp.y <= track_bottom
                    {
                        drag.mouse_dragging_thumb = true;
                    }
                }
            }
            if !mouse_btn.pressed(MouseButton::Left) {
                drag.mouse_dragging_thumb = false;
            }
            if drag.mouse_dragging_thumb && max_y > 0.5 {
                if let Some(cp) = cursor_pos {
                    let ratio = ((cp.y - track_top) / track_size.y.max(1.0)).clamp(0.0, 1.0);
                    scroll_pos.0.y = ratio * max_y;
                }
            }
        }

        let center = gt.affine().translation;
        let half = computed.size() * 0.5;
        for ev in &touch_events {
            match ev.phase {
                TouchPhase::Started => {
                    let p = ev.position;
                    if let Some((track_size, track_center)) = active_track {
                        let in_track = (p.x - track_center.x).abs() <= track_size.x * 0.5 + 14.0
                            && (p.y - track_center.y).abs() <= track_size.y * 0.5;
                        if drag.finger.is_none() && in_track {
                            drag.finger = Some(ev.id);
                            drag.last_y = p.y;
                            drag.dragging_thumb = true;
                            if max_y > 0.5 {
                                let track_top = track_center.y - track_size.y * 0.5;
                                let ratio = ((p.y - track_top) / track_size.y.max(1.0)).clamp(0.0, 1.0);
                                scroll_pos.0.y = ratio * max_y;
                            }
                            continue;
                        }
                    }
                    if drag.finger.is_none()
                        && (p.x - center.x).abs() <= half.x
                        && (p.y - center.y).abs() <= half.y
                    {
                        drag.finger = Some(ev.id);
                        drag.last_y = p.y;
                        drag.dragging_thumb = false;
                    }
                }
                TouchPhase::Moved => {
                    if drag.finger == Some(ev.id) {
                        if drag.dragging_thumb {
                            if let Some((track_size, track_center)) = active_track {
                                if max_y > 0.5 {
                                    let track_top = track_center.y - track_size.y * 0.5;
                                    let ratio = ((ev.position.y - track_top) / track_size.y.max(1.0)).clamp(0.0, 1.0);
                                    scroll_pos.0.y = ratio * max_y;
                                }
                            }
                        } else {
                            let dy = ev.position.y - drag.last_y;
                            drag.last_y = ev.position.y;
                            if dy.abs() > 0.01 {
                                scroll_pos.0.y = (scroll_pos.0.y - dy).clamp(0.0, max_y);
                            }
                        }
                    }
                }
                TouchPhase::Ended | TouchPhase::Canceled => {
                    if drag.finger == Some(ev.id) {
                        drag.finger = None;
                        drag.dragging_thumb = false;
                    }
                }
            }
        }
        scroll_pos.0.y = scroll_pos.0.y.clamp(0.0, max_y);

        if let Some((track_size, _)) = active_track {
            let track_h = track_size.y.max(40.0);
            let thumb_h = if content_h > view_h {
                (track_h * (view_h / content_h)).clamp(34.0, track_h)
            } else {
                track_h
            };
            let travel = (track_h - thumb_h).max(0.0);
            let ratio = if max_y > 0.5 {
                (scroll_pos.0.y / max_y).clamp(0.0, 1.0)
            } else {
                0.0
            };
            for (mut thumb_node, mut thumb_vis) in &mut thumb_q {
                if max_y <= 1.0 {
                    *thumb_vis = Visibility::Hidden;
                } else {
                    *thumb_vis = Visibility::Inherited;
                    thumb_node.height = Val::Px(thumb_h);
                    thumb_node.top = Val::Px(travel * ratio);
                }
            }
        }
    }
}

fn setup_pause_overlay(mut commands: Commands, settings: Res<GraphicsSettings>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.005, 0.010, 0.014, 0.80)),
            GlobalZIndex(130),
            Visibility::Hidden,
            PauseOverlayRoot,
        ))
        .with_children(|root| {
            // Pause Menu card
            root.spawn((
                Node {
                    width: Val::Percent(88.0),
                    max_width: Val::Px(340.0),
                    padding: UiRect::all(Val::Px(18.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.055, 0.048, 0.044, 0.96)),
                BorderColor::all(Color::srgba(0.82, 0.64, 0.38, 0.58)),
                PauseOverlayPanel(PausePage::Menu),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("PERMAINAN DIJEDA"),
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.88, 0.94, 0.89)),
                ));
                spawn_pause_button(card, "Lanjutkan", PauseAction::ResumeGame);
                spawn_pause_button(card, "Pengaturan", PauseAction::OpenSettings);
                spawn_pause_button(card, "Keluar ke Main Menu", PauseAction::ReturnToMainMenu);
            });

            // Pause Settings card (reuses responsive scrollable settings list)
            root.spawn((
                Node {
                    width: Val::Percent(90.0),
                    max_width: Val::Px(520.0),
                    max_height: Val::Vh(76.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(1.5)),
                    display: Display::None,
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.055, 0.048, 0.044, 0.96)),
                BorderColor::all(Color::srgba(0.82, 0.64, 0.38, 0.58)),
                PauseOverlayPanel(PausePage::Settings),
                Visibility::Hidden,
            ))
            .with_children(|panel| {
                panel.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Text::new("PENGATURAN"),
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.88, 0.94, 0.89)),
                ));
                spawn_settings_scroll_list(panel, &settings);
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_shrink: 0.0,
                        padding: UiRect::top(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|footer| {
                        spawn_pause_button(footer, "Simpan & Kembali", PauseAction::BackToPauseMenu);
                    });
            });
        });
}

fn spawn_pause_button(parent: &mut ChildSpawnerCommands, label: &str, action: PauseAction) {
    parent
        .spawn((
            Button,
            Interaction::None,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(44.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.085, 0.075, 0.90)),
            BorderColor::all(Color::srgba(0.80, 0.62, 0.36, 0.58)),
            action,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.96, 0.92)),
                Pickable::IGNORE,
            ));
        });
}

#[derive(bevy::ecs::system::SystemParam)]
struct PauseReturnCleanup<'w, 's> {
    images: Option<ResMut<'w, Assets<Image>>>,
    shared_env: Option<ResMut<'w, SharedEnvironmentMap>>,
    player_root_q: Query<'w, 's, Entity, With<player::PlayerRoot>>,
    transient_audio_q: Query<'w, 's, Entity, With<TransientGameplayAudio>>,
    menu_root_q: Query<'w, 's, Entity, (With<MainMenuRoot>, Without<MainMenuPanel>)>,
    menu_camera_q: Query<'w, 's, Entity, With<MainMenuCamera>>,
}

#[allow(clippy::too_many_arguments)]
fn handle_pause_interactions(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut active_world: ResMut<ActiveWorld>,
    mut ch2_mission: ResMut<Ch2MissionState>,
    mut page: ResMut<MenuPage>,
    mut paused: ResMut<GamePaused>,
    mut pause_page: ResMut<PausePage>,
    mut settings: ResMut<GraphicsSettings>,
    mut phone: ResMut<phone_system::PhoneState>,
    mut cleanup: PauseReturnCleanup,
    touches: Option<Res<Touches>>,
    mut pause_buttons: Query<
        (
            Ref<Interaction>,
            &PauseAction,
            &mut BackgroundColor,
            &mut BorderColor,
            Option<&UiGlobalTransform>,
            Option<&ComputedNode>,
            Option<&InheritedVisibility>,
        ),
        (With<Button>, Without<MenuAction>),
    >,
    mut setting_buttons: Query<
        (
            Ref<Interaction>,
            &MenuAction,
            &mut BackgroundColor,
            &mut BorderColor,
            Option<&UiGlobalTransform>,
            Option<&ComputedNode>,
            Option<&InheritedVisibility>,
        ),
        (With<Button>, Without<PauseAction>),
    >,
) {
    if *phase == GamePhase::MainMenu || !paused.0 {
        return;
    }

    for (interaction, action, mut bg, mut border, gt_opt, computed_opt, vis_opt) in &mut pause_buttons {
        if !vis_opt.is_none_or(|v| v.get()) {
            continue;
        }
        let touch_pressed = match (touches.as_ref(), gt_opt, computed_opt) {
            (Some(touches_res), Some(gt), Some(computed)) => {
                let center = gt.affine().translation;
                let half = computed.size() * 0.5;
                touches_res.iter_just_pressed().any(|t| {
                    let p = t.position();
                    (p.x - center.x).abs() <= half.x + 14.0
                        && (p.y - center.y).abs() <= half.y + 14.0
                })
            }
            _ => false,
        };
        let effective = if touch_pressed {
            Interaction::Pressed
        } else if interaction.is_changed() {
            *interaction
        } else {
            continue;
        };
        match effective {
            Interaction::Pressed => {
                match action {
                    PauseAction::ResumeGame => {
                        paused.0 = false;
                        *pause_page = PausePage::Menu;
                    }
                    PauseAction::OpenSettings => {
                        *pause_page = PausePage::Settings;
                    }
                    PauseAction::BackToPauseMenu => {
                        *pause_page = PausePage::Menu;
                    }
                    PauseAction::ReturnToMainMenu => {
                        *active_world = ActiveWorld::Chapter1;
                        *ch2_mission = Ch2MissionState::default();
                        for player_entity in &cleanup.player_root_q {
                            commands.entity(player_entity).despawn();
                        }
                        for audio_entity in &cleanup.transient_audio_q {
                            commands.entity(audio_entity).despawn();
                        }
                        for root in &cleanup.menu_root_q {
                            commands.entity(root).despawn();
                        }
                        for cam in &cleanup.menu_camera_q {
                            commands.entity(cam).despawn();
                        }
                        paused.0 = false;
                        *pause_page = PausePage::Menu;
                        phone.is_open = false;
                        *page = MenuPage::Main;
                        *phase = GamePhase::MainMenu;
                        let PauseReturnCleanup {
                            images, shared_env, ..
                        } = &mut cleanup;
                        if let Some(imgs) = images.as_mut() {
                            spawn_main_menu_ui_and_camera(
                                &mut commands,
                                imgs,
                                shared_env.as_deref_mut(),
                                &settings,
                            );
                        }
                    }
                }
                *bg = BackgroundColor(Color::srgb(0.36, 0.22, 0.10));
                *border = BorderColor::all(Color::srgb(0.95, 0.76, 0.44));
            }
            Interaction::Hovered => {
                *bg = BackgroundColor(Color::srgb(0.20, 0.15, 0.11));
                *border = BorderColor::all(Color::srgb(0.88, 0.68, 0.38));
            }
            Interaction::None => {
                *bg = BackgroundColor(Color::srgba(0.10, 0.085, 0.075, 0.90));
                *border = BorderColor::all(Color::srgba(0.80, 0.62, 0.36, 0.58));
            }
        }
    }

    if *pause_page == PausePage::Settings {
        for (interaction, action, mut bg, mut border, gt_opt, computed_opt, vis_opt) in
            &mut setting_buttons
        {
            if !action.belongs_to_page(MenuPage::Graphics) || !vis_opt.is_none_or(|v| v.get()) {
                continue;
            }
            let touch_pressed = match (touches.as_ref(), gt_opt, computed_opt) {
                (Some(touches_res), Some(gt), Some(computed)) => {
                    let center = gt.affine().translation;
                    let half = computed.size() * 0.5;
                    touches_res.iter_just_pressed().any(|t| {
                        let p = t.position();
                        (p.x - center.x).abs() <= half.x + 14.0
                            && (p.y - center.y).abs() <= half.y + 14.0
                    })
                }
                _ => false,
            };
            let effective = if touch_pressed {
                Interaction::Pressed
            } else if interaction.is_changed() {
                *interaction
            } else {
                continue;
            };
            match effective {
                Interaction::Pressed => {
                    match action {
                        MenuAction::CycleQuality => settings.quality = settings.quality.next(),
                        MenuAction::PrevQuality => settings.quality = settings.quality.prev(),
                        MenuAction::CycleBrightness => {
                            settings.brightness = settings.brightness.next()
                        }
                        MenuAction::PrevBrightness => {
                            settings.brightness = settings.brightness.prev()
                        }
                        MenuAction::CycleDisplayMode => {
                            settings.display_mode = settings.display_mode.next()
                        }
                        MenuAction::PrevDisplayMode => {
                            settings.display_mode = settings.display_mode.prev()
                        }
                        MenuAction::CycleSensitivity => {
                            settings.camera_sensitivity = settings.camera_sensitivity.next()
                        }
                        MenuAction::PrevSensitivity => {
                            settings.camera_sensitivity = settings.camera_sensitivity.prev()
                        }
                        _ => {}
                    }
                    *bg = BackgroundColor(Color::srgb(0.18, 0.29, 0.22));
                    *border = BorderColor::all(Color::srgb(0.63, 0.78, 0.62));
                }
                Interaction::Hovered => {
                    *bg = BackgroundColor(Color::srgb(0.12, 0.18, 0.15));
                    *border = BorderColor::all(Color::srgb(0.48, 0.64, 0.52));
                }
                Interaction::None => {
                    *bg = BackgroundColor(Color::srgba(0.07, 0.11, 0.10, 0.88));
                    *border = BorderColor::all(Color::srgba(0.34, 0.48, 0.40, 0.78));
                }
            }
        }
    }
}

fn sync_pause_overlay(
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    pause_page: Res<PausePage>,
    mut root_q: Query<(&mut Node, &mut Visibility), (With<PauseOverlayRoot>, Without<PauseOverlayPanel>)>,
    mut panels_q: Query<
        (&PauseOverlayPanel, &mut Node, &mut Visibility),
        (With<PauseOverlayPanel>, Without<PauseOverlayRoot>),
    >,
) {
    let show = *phase != GamePhase::MainMenu && paused.0;
    let desired_root_display = if show { Display::Flex } else { Display::None };
    let desired_root_vis = if show {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    if let Ok((mut node, mut vis)) = root_q.single_mut() {
        if node.display != desired_root_display {
            node.display = desired_root_display;
        }
        if *vis != desired_root_vis {
            *vis = desired_root_vis;
        }
    }
    for (panel, mut node, mut vis) in &mut panels_q {
        let active = show && panel.0 == *pause_page;
        let desired_display = if active { Display::Flex } else { Display::None };
        let desired_vis = if active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if node.display != desired_display {
            node.display = desired_display;
        }
        if *vis != desired_vis {
            *vis = desired_vis;
        }
    }
}


#[derive(Component)]
struct GameOverOverlayRoot;

#[derive(Component, Clone, Copy)]
enum GameOverAction {
    LoadLastSave,
    ReturnToMainMenu,
}

fn setup_game_over_overlay(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.01, 0.01, 0.86)),
            Visibility::Hidden,
            GlobalZIndex(260),
            GameOverOverlayRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(360.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.02, 0.02, 0.96)),
                BorderColor::all(Color::srgba(0.75, 0.22, 0.20, 0.85)),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("GAME OVER"),
                    TextFont {
                        font_size: FontSize::Px(32.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.28, 0.24)),
                ));
                card.spawn((
                    Text::new("Bima kehabisan nyawa di tengah hutan."),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(Color::srgba(0.88, 0.82, 0.80, 0.88)),
                ));
                for (label, action) in [
                    ("Lanjutkan dari Checkpoint", GameOverAction::LoadLastSave),
                    ("Kembali ke Main Menu", GameOverAction::ReturnToMainMenu),
                ] {
                    card.spawn((
                        Button,
                        Interaction::None,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(46.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.12, 0.05, 0.05, 0.92)),
                        BorderColor::all(Color::srgba(0.55, 0.26, 0.24, 0.82)),
                        action,
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new(label),
                            TextFont {
                                font_size: FontSize::Px(15.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.96, 0.92, 0.90)),
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
        });
}

fn sync_game_over_overlay(
    phase: Res<GamePhase>,
    mut root_q: Query<(&mut Node, &mut Visibility), With<GameOverOverlayRoot>>,
) {
    let show = *phase == GamePhase::GameOver;
    let desired_display = if show { Display::Flex } else { Display::None };
    let desired_vis = if show {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for (mut node, mut vis) in &mut root_q {
        if node.display != desired_display {
            node.display = desired_display;
        }
        if *vis != desired_vis {
            *vis = desired_vis;
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct GameOverStateParams<'w> {
    active_world: ResMut<'w, ActiveWorld>,
    ch2_mission: ResMut<'w, Ch2MissionState>,
    ext_story: ResMut<'w, ExtendedStoryState>,
    mission: ResMut<'w, MissionState>,
    cycle: ResMut<'w, DayNightCycle>,
    spawn_override: ResMut<'w, CheckpointSpawnOverride>,
    doc_overlay: ResMut<'w, DocumentOverlayState>,
}

#[allow(clippy::too_many_arguments)]
fn handle_game_over_interactions(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut state: GameOverStateParams,
    mut page: ResMut<MenuPage>,
    settings: Res<GraphicsSettings>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut shared_env: Option<ResMut<SharedEnvironmentMap>>,
    touches: Option<Res<Touches>>,
    mut buttons: Query<
        (
            Ref<Interaction>,
            &GameOverAction,
            &mut BackgroundColor,
            &mut BorderColor,
            Option<&UiGlobalTransform>,
            Option<&ComputedNode>,
            Option<&InheritedVisibility>,
        ),
        With<Button>,
    >,
    player_root_q: Query<Entity, With<player::PlayerRoot>>,
    transient_audio_q: Query<Entity, With<TransientGameplayAudio>>,
) {
    if *phase != GamePhase::GameOver {
        return;
    }
    for (interaction, action, mut bg, mut border, gt_opt, computed_opt, vis_opt) in &mut buttons {
        if !vis_opt.is_none_or(|v| v.get()) {
            continue;
        }
        let touch_pressed = match (touches.as_ref(), gt_opt, computed_opt) {
            (Some(touches_res), Some(gt), Some(computed)) => {
                let center = gt.affine().translation;
                let half = computed.size() * 0.5;
                touches_res.iter_just_pressed().any(|t| {
                    let p = t.position();
                    (p.x - center.x).abs() <= half.x + 14.0
                        && (p.y - center.y).abs() <= half.y + 14.0
                })
            }
            _ => false,
        };
        let effective = if touch_pressed {
            Interaction::Pressed
        } else if interaction.is_changed() {
            *interaction
        } else {
            continue;
        };
        match effective {
            Interaction::Pressed => match action {
                GameOverAction::LoadLastSave => {
                    state.doc_overlay.close();
                    for audio_entity in &transient_audio_q {
                        commands.entity(audio_entity).despawn();
                    }
                    if load_story_checkpoint(
                        &mut state.mission,
                        &mut state.cycle,
                        &mut state.active_world,
                        &mut state.ch2_mission,
                        &mut state.ext_story,
                        &mut state.spawn_override,
                    ) {
                        for e in &player_root_q {
                            commands.entity(e).despawn();
                        }
                        *phase = GamePhase::Playing;
                    } else {
                        *state.active_world = ActiveWorld::Chapter1;
                        *state.ch2_mission = Ch2MissionState::default();
                        *state.ext_story = ExtendedStoryState::default();
                        *state.mission = MissionState::default();
                        *state.cycle = DayNightCycle::default();
                        state.spawn_override.pos = None;
                        for e in &player_root_q {
                            commands.entity(e).despawn();
                        }
                        *phase = GamePhase::IntroSmsCutscene;
                    }
                }
                GameOverAction::ReturnToMainMenu => {
                    state.doc_overlay.close();
                    *state.active_world = ActiveWorld::Chapter1;
                    *state.ch2_mission = Ch2MissionState::default();
                    *state.ext_story = ExtendedStoryState::default();
                    state.spawn_override.pos = None;
                    for e in &player_root_q {
                        commands.entity(e).despawn();
                    }
                    for audio_entity in &transient_audio_q {
                        commands.entity(audio_entity).despawn();
                    }
                    *page = MenuPage::Main;
                    *phase = GamePhase::MainMenu;
                    if let Some(ref mut imgs) = images {
                        spawn_main_menu_ui_and_camera(
                            &mut commands,
                            imgs,
                            shared_env.as_deref_mut(),
                            &settings,
                        );
                    }
                }
            },
            Interaction::Hovered => {
                *bg = BackgroundColor(Color::srgb(0.22, 0.08, 0.08));
                *border = BorderColor::all(Color::srgb(0.85, 0.35, 0.32));
            }
            Interaction::None => {
                *bg = BackgroundColor(Color::srgba(0.12, 0.05, 0.05, 0.92));
                *border = BorderColor::all(Color::srgba(0.55, 0.26, 0.24, 0.82));
            }
        }
    }
}

fn sync_main_menu_panels(
    phase: Res<GamePhase>,
    page: Res<MenuPage>,
    mut root_q: Query<(&mut Node, &mut Visibility), (With<MainMenuRoot>, Without<MainMenuPanel>)>,
    mut panels: Query<
        (&MainMenuPanel, &mut Node, &mut Visibility),
        (With<MainMenuPanel>, Without<MainMenuRoot>),
    >,
) {
    if *phase != GamePhase::MainMenu {
        if let Ok((mut node, mut visibility)) = root_q.single_mut() {
            if node.display != Display::None {
                node.display = Display::None;
            }
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    }

    if let Ok((mut node, mut visibility)) = root_q.single_mut() {
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        if *visibility != Visibility::Visible {
            *visibility = Visibility::Visible;
        }
    }
    for (panel, mut node, mut visibility) in &mut panels {
        let (desired_display, desired_vis) = if panel.0 == *page {
            (Display::Flex, Visibility::Visible)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != desired_display {
            node.display = desired_display;
        }
        if *visibility != desired_vis {
            *visibility = desired_vis;
        }
    }
}

fn sync_graphics_labels(
    settings: Res<GraphicsSettings>,
    mut labels: Query<(&GraphicsLabelText, &mut Text)>,
) {
    if !settings.is_changed() {
        return;
    }
    for (label, mut text) in &mut labels {
        let value = match label.0 {
            GraphicsLabel::Quality => settings.quality.label(),
            GraphicsLabel::Brightness => settings.brightness.label(),
            GraphicsLabel::DisplayMode => settings.display_mode.label(),
            GraphicsLabel::Sensitivity => settings.camera_sensitivity.label(),
        };
        text.0 = value.to_string();
    }
}

fn update_day_night_cycle(
    time: Res<Time>,
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    mut cycle: ResMut<DayNightCycle>,
    mut mission: ResMut<MissionState>,
    mut prev_daytime: Local<Option<bool>>,
) {
    if *phase == GamePhase::Playing && !paused.0 {
        cycle.advance(time.delta_secs());
    }
    let is_day = cycle.is_daytime();
    if *prev_daytime == Some(true) && !is_day {
        mission.has_slept_tonight = false;
    }
    *prev_daytime = Some(is_day);
    if mission.is_daytime != is_day {
        mission.is_daytime = is_day;
    }
    let wrapped = cycle.hour_of_day.rem_euclid(24.0);
    let minutes = ((wrapped * 60.0).round() as u16) % 1440;
    if mission.chapter_time_minutes != minutes {
        mission.chapter_time_minutes = minutes;
    }
}

#[cfg(target_os = "android")]
fn enable_android_immersive_fullscreen() {
    let ctx = ndk_context::android_context();
    let vm_ptr = ctx.vm();
    let activity_ptr = ctx.context();
    if vm_ptr.is_null() || activity_ptr.is_null() {
        return;
    }
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm_ptr.cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { jni::objects::JObject::from_raw(activity_ptr.cast()) };
    if let Ok(window_val) = env.call_method(&activity, "getWindow", "()Landroid/view/Window;", &[]) {
        if let Ok(window) = window_val.l() {
            if let Ok(decor_val) =
                env.call_method(&window, "getDecorView", "()Landroid/view/View;", &[])
            {
                if let Ok(decor_view) = decor_val.l() {
                    let flags: i32 = 0x1000 | 0x4 | 0x2 | 0x100 | 0x200 | 0x400;
                    let _ = env.call_method(
                        &decor_view,
                        "setSystemUiVisibility",
                        "(I)V",
                        &[jni::objects::JValue::Int(flags)],
                    );
                }
            }
        }
    }
    let _ = env.exception_clear();
    std::mem::forget(activity);
}

#[cfg(target_os = "android")]
fn force_exit_android_app() -> ! {
    let ctx = ndk_context::android_context();
    let vm_ptr = ctx.vm();
    let activity_ptr = ctx.context();
    if !vm_ptr.is_null() && !activity_ptr.is_null() {
        if let Ok(vm) = unsafe { jni::JavaVM::from_raw(vm_ptr.cast()) } {
            if let Ok(mut env) = vm.attach_current_thread() {
                let activity = unsafe { jni::objects::JObject::from_raw(activity_ptr.cast()) };
                let _ = env.call_method(&activity, "finishAndRemoveTask", "()V", &[]);
                let _ = env.exception_clear();
                std::mem::forget(activity);
            }
        }
    }
    std::process::exit(0);
}

#[cfg(target_os = "android")]
fn sync_android_immersive_fullscreen(mut focus_events: MessageReader<WindowFocused>) {
    for ev in focus_events.read() {
        if ev.focused {
            enable_android_immersive_fullscreen();
        }
    }
}

fn apply_graphics_settings(
    mut commands: Commands,
    settings: Res<GraphicsSettings>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut shared_env: Option<ResMut<SharedEnvironmentMap>>,
    mut camera_q: Query<
        (
            Entity,
            &mut Exposure,
            Option<&mut Tonemapping>,
            Option<&Hdr>,
            Option<&EnvironmentMapLight>,
            Option<&Bloom>,
        ),
        Or<(With<player::PlayerCamera>, With<MainMenuCamera>)>,
    >,
    mut window_q: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !settings.is_changed() {
        return;
    }

    let is_low = settings.quality == GraphicsQuality::Low;
    for (cam_entity, mut exposure, tonemapping, has_hdr, has_env, has_bloom) in &mut camera_q {
        exposure.ev100 = settings.brightness.ev100();
        if let Some(mut tm) = tonemapping {
            *tm = if is_low {
                Tonemapping::Reinhard
            } else {
                Tonemapping::TonyMcMapface
            };
        }
        if is_low {
            if has_hdr.is_some() {
                commands.entity(cam_entity).remove::<Hdr>();
            }
            if has_env.is_some() {
                commands.entity(cam_entity).remove::<EnvironmentMapLight>();
            }
            if has_bloom.is_some() {
                commands.entity(cam_entity).remove::<Bloom>();
            }
        } else {
            if has_hdr.is_none() {
                commands.entity(cam_entity).insert(Hdr);
            }
            if has_env.is_none() {
                if let Some(ref mut imgs) = images {
                    let env_light = match shared_env.as_deref_mut() {
                        Some(cache) => cache.get_or_create(imgs.as_mut()),
                        None => EnvironmentMapLight::hemispherical_gradient(
                            imgs.as_mut(),
                            Color::srgb(0.44, 0.64, 0.92),
                            Color::srgb(0.66, 0.74, 0.82),
                            Color::srgb(0.13, 0.17, 0.10),
                        )
                        .with_intensity(240.0),
                    };
                    commands.entity(cam_entity).insert(env_light);
                }
            }
            if has_bloom.is_none() {
                commands.entity(cam_entity).insert(Bloom {
                    intensity: 0.14,
                    low_frequency_boost: 0.55,
                    ..Bloom::NATURAL
                });
            }
        }
    }
    for mut window in &mut window_q {
        window.present_mode = settings.display_mode.present_mode();
    }
}

fn update_mission_progression(
    mut phase: ResMut<GamePhase>,
    intro_journey: Res<IntroJourney>,
    mut mission: ResMut<MissionState>,
    player_q: Query<&Transform, With<player::PlayerRoot>>,
) {
    if intro_journey.arrived && !mission.arrived_at_post {
        mission.arrived_at_post = true;
        mission.status_hint =
            "Bima tiba di teras Pos Sektor IV. Pesan masuk di HP dari Pak Hendra!".to_string();
    }

    if *phase == GamePhase::Playing {
        let Ok(player_tf) = player_q.single() else {
            return;
        };
        let p = player_tf.translation;

        if !mission.entered_house && p.x.abs() < 5.2 && p.z > -5.2 && p.z < 5.2 {
            mission.entered_house = true;
            mission.horror_tension = 0.36;
            if !mission.generator_running {
                mission.status_hint =
                    "Periksa ruang jaga & telusuri lorong menuju pintu belakang untuk menyalakan genset."
                        .to_string();
            }
        }

        if !mission.reached_backyard && p.z < -5.8 && p.x.abs() < 9.0 {
            mission.reached_backyard = true;
            mission.horror_tension = 0.58;
            if !mission.generator_running {
                mission.status_hint =
                    "Dekati genset di halaman belakang lalu tekan [E] untuk menghidupkannya."
                        .to_string();
            }
        }

        if !mission.returned_to_post
            && mission.powered_hut_count() == 3
            && mission.final_return_sms_received
            && p.x.abs() < 5.2
            && p.z > -5.2
            && p.z < 5.2
        {
            mission.returned_to_post = true;
            mission.horror_tension = 1.0;
            mission.status_hint =
                "Bima kembali ke Pos Sektor IV. Periksa ruang arsip dan peninggalan Pak Darmo."
                    .to_string();
        }
    }

    if mission.kitchen_window_checked
        && mission.kitchen_horror_finished
        && mission.returned_to_post
        && mission.powered_hut_count() == 3
        && mission.final_return_sms_received
        && mission.archive_investigation_complete()
        && mission.kitchen_knocks_completed
        && *phase == GamePhase::Playing
    {
        *phase = GamePhase::ChapterComplete;
    }
}

fn animate_horror_atmosphere(
    time: Res<Time>,
    phase: Option<Res<GamePhase>>,
    mission: Res<MissionState>,
    cycle: Option<Res<DayNightCycle>>,
    settings: Res<GraphicsSettings>,
    events: Res<world_ch1::WorldHorrorState>,
    mut clear_color: Option<ResMut<ClearColor>>,
    mut ambient: Option<ResMut<GlobalAmbientLight>>,
    player_q: Query<&Transform, With<player::PlayerRoot>>,
    mut env_map_q: Query<&mut EnvironmentMapLight, With<player::PlayerCamera>>,
    mut fog_q: Query<&mut DistanceFog>,
    mut flicker_q: Query<(
        &mut PointLight,
        &world_ch1::FlickeringLamp,
        Option<&world_ch1::HouseInteriorLight>,
    )>,
    mut directional_q: Query<&mut DirectionalLight>,
) {
    let t = time.elapsed_secs();
    let in_main_menu = phase.as_ref().is_some_and(|p| **p == GamePhase::MainMenu);
    let hour = cycle
        .as_ref()
        .map_or(21.0, |c| c.hour_of_day.rem_euclid(24.0));
    let night_progress = if in_main_menu {
        0.55
    } else {
        cycle.as_ref().map_or(1.0, |c| c.night_factor())
    };
    let day = 1.0 - night_progress;

    // Smooth sun/moon elevation arcs & twilight golden-hour factor
    let is_sun_up = (6.0..18.0).contains(&hour);
    let sun_arc = if is_sun_up {
        (((hour - 6.0) / 12.0) * std::f32::consts::PI).sin().max(0.0)
    } else {
        0.0
    };
    let moon_arc = if !is_sun_up {
        let night_t = if hour >= 18.0 {
            (hour - 18.0) / 12.0
        } else {
            (hour + 6.0) / 12.0
        };
        (night_t * std::f32::consts::PI).sin().max(0.0)
    } else {
        0.0
    };
    let twilight = if in_main_menu {
        0.15
    } else {
        let dawn = (1.0 - ((hour - 6.5).abs() / 1.4)).clamp(0.0, 1.0);
        let dusk = (1.0 - ((hour - 17.5).abs() / 1.4)).clamp(0.0, 1.0);
        dawn.max(dusk)
    };

    let inside_house = !in_main_menu
        && player_q.single().is_ok_and(|tf| {
            tf.translation.x.abs() <= 5.6
                && tf.translation.z >= -5.6
                && tf.translation.z <= 7.2
        });

    if in_main_menu {
        if let Some(ref mut cc) = clear_color {
            cc.0 = Color::srgb(0.20, 0.26, 0.34);
        }
        if let Some(ref mut amb) = ambient {
            amb.color = Color::srgb(0.58, 0.66, 0.78);
            amb.brightness = 280.0;
        }
    } else {
        // Natural tropical highland sky: crisp pale azure at midday, warm peach-gold at dawn/dusk
        let sky_r = 0.010 + day * 0.510 + twilight * 0.24;
        let sky_g = 0.014 + day * 0.666 + twilight * 0.11;
        let sky_b = 0.024 + day * 0.836 - twilight * 0.08;
        if let Some(ref mut cc) = clear_color {
            cc.0 = Color::srgb(sky_r.clamp(0.0, 1.0), sky_g.clamp(0.0, 1.0), sky_b.clamp(0.0, 1.0));
        }
        if let Some(ref mut amb) = ambient {
            // Cool sky-blue shadow fill during daytime so shadows retain depth & contrast
            // instead of being washed out by flat white ambient.
            amb.color = Color::srgb(
                (0.30 + day * 0.26 + twilight * 0.18).clamp(0.0, 1.0),
                (0.36 + day * 0.34 + twilight * 0.06).clamp(0.0, 1.0),
                (0.50 + day * 0.40 - twilight * 0.14).clamp(0.0, 1.0),
            );
            let night_amb = (settings.brightness.ambient_brightness() * 0.75).clamp(10.0, 24.0);
            let day_amb = if settings.quality == GraphicsQuality::Low {
                420.0
            } else {
                240.0
            };
            amb.brightness = night_amb + day * (day_amb - night_amb);
        }
    }

    for mut env in &mut env_map_q {
        // Hemispherical sky-to-forest-floor IBL provides realistic directional fill in daylight
        env.intensity = 45.0 + day * 480.0;
    }

    if let Ok(mut fog) = fog_q.single_mut() {
        if in_main_menu {
            fog.color = Color::srgb(0.20, 0.26, 0.34);
            fog.directional_light_color = Color::srgba(0.45, 0.52, 0.65, 0.30);
            fog.directional_light_exponent = 10.0;
            fog.falloff = FogFalloff::Exponential {
                density: 0.014 + (t * 0.28).sin() * 0.0004,
            };
        } else if inside_house {
            fog.color = Color::srgb(
                0.012 + day * 0.26,
                0.016 + day * 0.31,
                0.024 + day * 0.36,
            );
            fog.directional_light_color = Color::srgba(
                0.06 + day * 0.36,
                0.08 + day * 0.34,
                0.12 + day * 0.28,
                0.10 + day * 0.16,
            );
            fog.directional_light_exponent = 10.0;
            fog.falloff = FogFalloff::Linear {
                start: 35.0,
                end: 95.0,
            };
        } else {
            let night_density = if mission.generator_running {
                settings.quality.fog_density() + mission.powered_hut_count() as f32 * 0.001
            } else {
                settings.quality.fog_density() * 1.12 + (mission.horror_tension - 0.18).max(0.0) * 0.0025
            };
            // Humid highland forest aerial perspective in daytime (gives depth & softens distant trees)
            let day_density = 0.0052;
            let transitioned_density = day_density + (night_density - day_density) * night_progress;
            fog.color = Color::srgb(
                (0.012 + day * 0.568 + twilight * 0.24).clamp(0.0, 1.0),
                (0.016 + day * 0.674 + twilight * 0.11).clamp(0.0, 1.0),
                (0.026 + day * 0.754 - twilight * 0.08).clamp(0.0, 1.0),
            );
            // Warm sunlit Mie inscattering toward the sun in daylight
            fog.directional_light_color = Color::srgba(
                (0.10 + day * 0.90).clamp(0.0, 1.0),
                (0.14 + day * 0.76 - twilight * 0.12).clamp(0.0, 1.0),
                (0.22 + day * 0.50 - twilight * 0.22).clamp(0.0, 1.0),
                0.14 + day * 0.42,
            );
            fog.directional_light_exponent = 10.0 + day * 4.0;
            fog.falloff = FogFalloff::Exponential {
                density: transitioned_density + (t * 0.28).sin() * 0.0003,
            };
        }
    }

    for mut light in &mut directional_q {
        light.shadow_maps_enabled = settings.quality.shadows_enabled();
        if in_main_menu {
            light.illuminance = 1_600.0;
            light.color = Color::srgb(0.76, 0.80, 0.88);
        } else if is_sun_up {
            // Physically-balanced tropical daylight curve: warm golden hour near horizon,
            // crisp sunlit key at midday contrasting against cool hemispherical sky shadows.
            let warmth = (1.0 - (sun_arc / 0.48).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            light.illuminance = 2_200.0 + sun_arc.powf(0.85) * 21_800.0;
            light.color = Color::srgb(
                1.0,
                0.96 - warmth * 0.28,
                0.88 - warmth * 0.46,
            );
        } else {
            // Natural silver-blue moonlight without overexposing or inverting darks
            light.illuminance = 75.0 + moon_arc * 165.0;
            light.color = Color::srgb(0.62, 0.72, 0.88);
        }
    }

    for (mut light, lamp, house_light) in &mut flicker_q {
        if house_light.is_some() && !(mission.house_lights_on && mission.generator_running) {
            light.intensity = 0.0;
            continue;
        }
        let wave = (t * lamp.speed * 0.65 + lamp.phase).sin() * 0.5 + 0.5;
        let irregular = (t * lamp.speed * 1.35 + lamp.phase * 3.17).sin() * 0.5 + 0.5;
        let instability = if mission.generator_running { 1.05 } else { 1.0 };
        let fluctuation = 0.60 * (1.0 - wave) + 0.40 * (1.0 - irregular);
        let factor = (1.0 - lamp.variation * 0.45 * instability * fluctuation).clamp(0.95, 1.0);
        let event_flicker = if events.porch_flicker_remaining > 0.0 {
            world_ch1::porch_flicker_factor(t)
        } else {
            1.0
        };
        let base_intensity = if house_light.is_some() {
            lamp.base_intensity.max(135_000.0)
        } else {
            lamp.base_intensity
        };
        light.intensity = base_intensity * factor * event_flicker;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_starts_in_the_main_menu_with_platform_appropriate_quality() {
        assert_eq!(GamePhase::default(), GamePhase::MainMenu);
        #[cfg(target_os = "android")]
        assert_eq!(GraphicsSettings::default().quality, GraphicsQuality::Low);
        #[cfg(not(target_os = "android"))]
        assert_eq!(GraphicsSettings::default().quality, GraphicsQuality::Medium);
        assert_eq!(ScreenBrightness::Normal.ev100(), Exposure::EV100_BLENDER);
    }

    #[test]
    fn starting_from_the_menu_enters_the_intro_cutscene() {
        let mut app = App::new();
        app.insert_resource(GamePhase::MainMenu)
            .insert_resource(MenuPage::Main)
            .insert_resource(GraphicsSettings::default())
            .add_systems(Update, handle_main_menu_interactions);

        let root = app
            .world_mut()
            .spawn((MainMenuRoot, Visibility::Visible))
            .id();
        let menu_camera = app.world_mut().spawn(MainMenuCamera).id();
        app.world_mut().spawn((
            Button,
            Interaction::None,
            Interaction::Pressed,
            MenuAction::StartGame,
            BackgroundColor(Color::BLACK),
            BorderColor::all(Color::BLACK),
        ));

        app.update();

        assert_eq!(
            *app.world().resource::<GamePhase>(),
            GamePhase::IntroSmsCutscene
        );
        assert!(app.world().get_entity(root).is_err());
        assert!(app.world().get_entity(menu_camera).is_err());
    }

    #[test]
    fn brightness_and_vsync_settings_apply_to_camera_window_and_ambient_light() {
        let mut app = App::new();
        app.insert_resource(GraphicsSettings::default())
            .insert_resource(IntroJourney::default())
            .insert_resource(GlobalAmbientLight {
                color: Color::WHITE,
                brightness: 400.0,
                affects_lightmapped_meshes: true,
            })
            .insert_resource(ClearColor(Color::BLACK))
            .add_systems(Update, apply_graphics_settings);

        let camera = app
            .world_mut()
            .spawn((
                Exposure { ev100: 0.0 },
                player::PlayerCamera {
                    base_fov: std::f32::consts::FRAC_PI_4,
                    focus_zoom: 0.0,
                    sprint_fov_alpha: 0.0,
                },
            ))
            .id();
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        {
            let mut settings = app.world_mut().resource_mut::<GraphicsSettings>();
            settings.brightness = ScreenBrightness::Bright;
            settings.display_mode = DisplayMode::PowerSaver;
        }

        app.update();

        assert!((app.world().get::<Exposure>(camera).expect("test assertion").ev100 - 8.8).abs() < 0.001);
        assert_eq!(
            app.world().get::<Window>(window).expect("test assertion").present_mode,
            PresentMode::Fifo
        );
        assert_eq!(app.world().resource::<GlobalAmbientLight>().brightness, 35.2);

        app.world_mut()
            .resource_mut::<IntroJourney>()
            .departure_elapsed = player::INTRO_DEPARTURE_DURATION;
        app.update();

        assert_eq!(app.world().resource::<GlobalAmbientLight>().brightness, 22.0);
    }

    fn mission_app(phase: GamePhase, position: Vec3) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(phase)
            .insert_resource(MissionState::default())
            .insert_resource(IntroJourney::default())
            .add_systems(Update, update_mission_progression);

        let player = app
            .world_mut()
            .spawn((
                Transform::from_translation(position),
                player::PlayerRoot {
                    yaw: 0.0,
                    pitch: 0.0,
                    walk_bob_timer: 0.0,
                    sway_offset: Vec2::ZERO,
                    movement_velocity: Vec2::ZERO,
                    camera_bob: Vec2::ZERO,
                    camera_roll: 0.0,
                },
            ))
            .id();

        (app, player)
    }

    #[test]
    fn mission_progression_waits_until_playing() {
        let (mut app, _) = mission_app(GamePhase::IntroSmsCutscene, Vec3::new(0.0, 0.0, 0.0));

        app.update();

        let mission = app.world().resource::<MissionState>();
        assert!(!mission.entered_house);
        assert!(!mission.reached_backyard);
    }

    #[test]
    fn mission_progression_records_house_then_backyard() {
        let (mut app, player) = mission_app(GamePhase::Playing, Vec3::new(0.0, 0.0, 0.0));

        app.update();
        {
            let mission = app.world().resource::<MissionState>();
            assert!(mission.entered_house);
            assert!(!mission.reached_backyard);
            assert_eq!(mission.horror_tension, 0.36);
            assert!(mission.status_hint.contains("ruang jaga"));
        }

        app.world_mut()
            .get_mut::<Transform>(player)
            .expect("test assertion")
            .translation = Vec3::new(0.0, 0.0, -6.0);
        app.update();

        let mission = app.world().resource::<MissionState>();
        assert!(mission.entered_house);
        assert!(mission.reached_backyard);
        assert_eq!(mission.horror_tension, 0.58);
        assert!(mission.status_hint.contains("genset"));
    }

    #[test]
    fn arrival_is_recorded_when_the_intro_journey_finishes() {
        let (mut app, _) = mission_app(GamePhase::IntroSmsCutscene, Vec3::new(0.0, 0.0, 12.0));
        app.world_mut().resource_mut::<IntroJourney>().arrived = true;

        app.update();

        assert!(app.world().resource::<MissionState>().arrived_at_post);
        assert_eq!(
            *app.world().resource::<GamePhase>(),
            GamePhase::IntroSmsCutscene
        );
    }

    #[test]
    fn chapter_completion_requires_archive_investigation_and_window_check() {
        let (mut app, _) = mission_app(GamePhase::Playing, Vec3::ZERO);
        {
            let mut mission = app.world_mut().resource_mut::<MissionState>();
            mission.powered_huts = [true; 3];
            mission.final_return_sms_received = false;
        }

        app.update();
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);
        assert!(!app.world().resource::<MissionState>().returned_to_post);

        app.world_mut()
            .resource_mut::<MissionState>()
            .final_return_sms_received = true;
        app.update();

        assert!(app.world().resource::<MissionState>().returned_to_post);
        assert_eq!(*app.world().resource::<GamePhase>(), GamePhase::Playing);

        {
            let mut mission = app.world_mut().resource_mut::<MissionState>();
            mission.inspected_logbook = true;
            mission.archive_tape_played = true;
            mission.warning_note_read = true;
            mission.kitchen_knocks_completed = true;
            mission.kitchen_window_checked = true;
            mission.kitchen_horror_finished = true;
        }
        app.update();

        assert_eq!(
            *app.world().resource::<GamePhase>(),
            GamePhase::ChapterComplete
        );
    }

    #[test]
    fn chapter_objectives_advance_only_after_each_required_gate() {
        let mut mission = MissionState::default();
        assert_eq!(mission.objective(), ChapterObjective::RestorePower);

        mission.generator_running = true;
        mission.house_lights_on = true;
        mission.radio_instructions_received = true;
        mission.generator_photographed = true;
        mission.report_sent = true;
        mission.generator_reply_received = true;
        assert_eq!(mission.objective(), ChapterObjective::PatrolBoundaries);

        mission.boundary_posts_inspected = [true; 4];
        mission.logging_evidence_found = true;
        assert_eq!(mission.objective(), ChapterObjective::PatrolBoundaries);
        mission.logging_evidence_reported = true;
        assert_eq!(mission.objective(), ChapterObjective::ConnectCabins);

        mission.powered_huts = [true; 3];
        mission.final_return_sms_received = true;
        assert_eq!(mission.objective(), ChapterObjective::InvestigateArchive);
        mission.returned_to_post = true;
        mission.inspected_logbook = true;
        mission.archive_tape_played = true;
        mission.warning_note_read = true;
        assert_eq!(mission.objective(), ChapterObjective::InspectKitchenWindow);

        mission.kitchen_knocks_completed = true;
        mission.kitchen_window_checked = true;
        mission.kitchen_horror_finished = true;
        assert_eq!(mission.objective(), ChapterObjective::Complete);
    }

    #[test]
    fn boundary_patrol_reports_evidence_before_unlocking_cables() {
        let mut mission = MissionState::default();
        mission.boundary_posts_inspected = [true; 4];
        mission.logging_evidence_found = true;
        assert_eq!(mission.boundary_posts_inspected_count(), 4);
        assert_eq!(mission.next_boundary_direction(), "Laporkan bukti via HP");
        assert!(!mission.boundary_patrol_complete());

        mission.logging_evidence_reported = true;
        assert!(mission.boundary_patrol_complete());
        assert_eq!(mission.next_boundary_direction(), "Patroli selesai");
    }

    #[test]
    fn horror_atmosphere_responds_to_generator_state() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(MissionState::default())
            .insert_resource(IntroJourney {
                departure_elapsed: player::INTRO_DEPARTURE_DURATION,
                ..default()
            })
            .insert_resource(GraphicsSettings::default())
            .insert_resource(world_ch1::WorldHorrorState::default())
            .add_systems(Update, animate_horror_atmosphere);

        let fog = app.world_mut().spawn(DistanceFog::default()).id();
        let lamp = app
            .world_mut()
            .spawn((
                PointLight {
                    intensity: 100.0,
                    ..default()
                },
                world_ch1::FlickeringLamp {
                    base_intensity: 100.0,
                    speed: 1.0,
                    phase: 0.0,
                    variation: 0.15,
                },
            ))
            .id();
        let house_lamp = app
            .world_mut()
            .spawn((
                PointLight {
                    intensity: 1_800.0,
                    ..default()
                },
                world_ch1::FlickeringLamp {
                    base_intensity: 180.0,
                    speed: 1.0,
                    phase: 0.0,
                    variation: 0.05,
                },
                world_ch1::HouseInteriorLight,
            ))
            .id();

        app.update();
        let initial_density = match app.world().get::<DistanceFog>(fog).expect("test assertion").falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        let initial_intensity = app.world().get::<PointLight>(lamp).expect("test assertion").intensity;
        assert_eq!(
            app.world().get::<PointLight>(house_lamp).expect("test assertion").intensity,
            0.0
        );
        assert!((initial_density - GraphicsQuality::Medium.fog_density() * 1.12).abs() < 0.0001);
        assert!((initial_intensity - 92.5).abs() < 0.01);

        app.world_mut()
            .resource_mut::<MissionState>()
            .generator_running = true;
        app.update();

        let running_density = match app.world().get::<DistanceFog>(fog).expect("test assertion").falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        let running_intensity = app.world().get::<PointLight>(lamp).expect("test assertion").intensity;
        assert!((running_density - GraphicsQuality::Medium.fog_density()).abs() < 0.0001);
        assert!(running_intensity < initial_intensity);
        assert_eq!(
            app.world().get::<PointLight>(house_lamp).expect("test assertion").intensity,
            0.0
        );

        app.world_mut()
            .resource_mut::<MissionState>()
            .house_lights_on = true;
        app.update();
        assert!(app.world().get::<PointLight>(house_lamp).expect("test assertion").intensity > 1_500.0);

        app.world_mut()
            .resource_mut::<MissionState>()
            .house_lights_on = false;
        app.update();
        assert_eq!(
            app.world().get::<PointLight>(house_lamp).expect("test assertion").intensity,
            0.0
        );

        app.world_mut().resource_mut::<MissionState>().powered_huts = [true; 3];
        app.update();
        let final_density = match app.world().get::<DistanceFog>(fog).expect("test assertion").falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        assert!(final_density > running_density);
    }
}