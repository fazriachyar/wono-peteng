use bevy::asset::AssetPlugin;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::camera::Exposure;
use bevy::ui::GlobalZIndex;
use bevy::window::{PresentMode, PrimaryWindow};

mod assets;
mod audio;
mod meshes;
mod phone_system;
mod player;
mod textures;
mod world_ch1;

use phone_system::PhonePlugin;
use player::{IntroJourney, PlayerPlugin};
use textures::ProceduralTexturesPlugin;
use world_ch1::WorldCh1Plugin;

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GamePhase {
    #[default]
    MainMenu,
    IntroSmsCutscene,
    Playing,
    ChapterComplete,
}

pub(crate) fn game_has_started(phase: Res<GamePhase>) -> bool {
    *phase != GamePhase::MainMenu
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

    fn label(self) -> &'static str {
        match self {
            Self::Low => "Rendah (HP)",
            Self::Medium => "Sedang",
            Self::High => "Tinggi",
        }
    }

    fn fog_density(self) -> f32 {
        match self {
            Self::Low => 0.050,
            Self::Medium => 0.046,
            Self::High => 0.042,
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

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsSettings {
    pub quality: GraphicsQuality,
    pub brightness: ScreenBrightness,
    pub display_mode: DisplayMode,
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
struct MainMenuCamera;

#[derive(Component)]
pub(crate) struct MainMenuPanel(MenuPage);

#[derive(Component, Clone, Copy)]
enum MenuAction {
    StartGame,
    OpenGraphics,
    OpenAbout,
    BackToMain,
    CycleQuality,
    CycleBrightness,
    CycleDisplayMode,
}

#[derive(Component, Clone, Copy)]
enum GraphicsLabel {
    Quality,
    Brightness,
    DisplayMode,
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
    pub generator_fuel_checked: bool,
    pub is_daytime: bool,
    pub save_count: u32,
    pub status_hint: String,
    pub horror_tension: f32,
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
            && self.generator_fuel_checked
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
            generator_fuel_checked: false,
            is_daytime: true,
            save_count: 0,
            status_hint: "Berjalan menuju teras Pos Pengawasan Sektor 4...".to_string(),
            horror_tension: 0.18,
        }
    }
}

#[bevy_main]
pub fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets::asset_root_path(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "WONO PETENG — Chapter 1: Pos Sektor IV (Enhanced)".to_string(),
                        resolution: (1366.0_f32, 768.0_f32).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.04, 0.055, 0.08)))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.42, 0.50, 0.68),
            brightness: 18.0,
        })
        .init_resource::<GamePhase>()
        .init_resource::<GraphicsSettings>()
        .init_resource::<MenuPage>()
        .init_resource::<DayNightCycle>()
        .insert_resource(MissionState::default())
        .add_plugins((
            ProceduralTexturesPlugin,
            WorldCh1Plugin,
            PlayerPlugin,
            PhonePlugin,
        ))
        .add_systems(Startup, setup_main_menu)
        .add_systems(
            Update,
            (
                handle_main_menu_interactions,
                sync_main_menu_panels,
                sync_graphics_labels,
                update_day_night_cycle,
                apply_graphics_settings,
                update_mission_progression,
                animate_horror_atmosphere,
            ),
        )
        .run();
}

fn setup_main_menu(mut commands: Commands, settings: Res<GraphicsSettings>) {
    commands.spawn((Camera2d::default(), Msaa::Off, MainMenuCamera));
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.008, 0.012, 0.018, 0.82)),
            GlobalZIndex(100),
            MainMenuRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Percent(90.0),
                    max_width: Val::Px(500.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.015, 0.025, 0.032, 0.78)),
                BorderColor(Color::srgba(0.31, 0.42, 0.39, 0.68)),
                BorderRadius::all(Val::Px(12.0)),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("WONO PETENG"),
                    TextFont {
                        font_size: 46.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.84, 0.91, 0.84)),
                ));
                card.spawn((
                    Text::new("Chapter 1: Pos Sektor IV"),
                    TextFont {
                        font_size: 22.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.63, 0.72, 0.67)),
                ));

                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(16.0),
                        margin: UiRect::top(Val::Px(14.0)),
                        ..default()
                    },
                    MainMenuPanel(MenuPage::Main),
                ))
                .with_children(|panel| {
                    spawn_menu_button(panel, "Mulai Game", MenuAction::StartGame);
                    spawn_menu_button(panel, "Pengaturan Grafis", MenuAction::OpenGraphics);
                    spawn_menu_button(panel, "Tentang", MenuAction::OpenAbout);
                });

                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(16.0),
                        margin: UiRect::top(Val::Px(14.0)),
                        ..default()
                    },
                    MainMenuPanel(MenuPage::Graphics),
                    Visibility::Hidden,
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("PENGATURAN GRAFIS"),
                        TextFont {
                            font_size: 23.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.82, 0.89, 0.83)),
                    ));
                    spawn_graphics_button(
                        panel,
                        &format!("Kualitas Grafis: {}", settings.quality.label()),
                        MenuAction::CycleQuality,
                        GraphicsLabel::Quality,
                    );
                    spawn_graphics_button(
                        panel,
                        &format!("Kecerahan Layar: {}", settings.brightness.label()),
                        MenuAction::CycleBrightness,
                        GraphicsLabel::Brightness,
                    );
                    spawn_graphics_button(
                        panel,
                        &format!("Mode Layar: {}", settings.display_mode.label()),
                        MenuAction::CycleDisplayMode,
                        GraphicsLabel::DisplayMode,
                    );
                    spawn_menu_button(panel, "Kembali", MenuAction::BackToMain);
                });

                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(18.0),
                        margin: UiRect::top(Val::Px(14.0)),
                        ..default()
                    },
                    MainMenuPanel(MenuPage::About),
                    Visibility::Hidden,
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("TENTANG"),
                        TextFont {
                            font_size: 24.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.82, 0.89, 0.83)),
                    ));
                    panel.spawn((
                        Text::new("dibuat oleh @fazriachyar"),
                        TextFont {
                            font_size: 20.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.76, 0.84, 0.78)),
                    ));
                    spawn_menu_button(panel, "Kembali", MenuAction::BackToMain);
                });
            });
        });
}

fn spawn_menu_button(parent: &mut ChildBuilder, label: &str, action: MenuAction) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Percent(70.0),
                max_width: Val::Px(340.0),
                min_width: Val::Px(240.0),
                height: Val::Px(64.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.12, 0.11, 0.94)),
            BorderColor(Color::srgba(0.32, 0.43, 0.37, 0.8)),
            BorderRadius::all(Val::Px(8.0)),
            action,
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: 19.0,
                    ..default()
                },
                TextColor(Color::srgb(0.88, 0.93, 0.88)),
            ));
        });
}

fn spawn_graphics_button(
    parent: &mut ChildBuilder,
    label: &str,
    action: MenuAction,
    graphics_label: GraphicsLabel,
) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Percent(70.0),
                max_width: Val::Px(340.0),
                min_width: Val::Px(240.0),
                height: Val::Px(64.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.12, 0.11, 0.94)),
            BorderColor(Color::srgba(0.32, 0.43, 0.37, 0.8)),
            BorderRadius::all(Val::Px(8.0)),
            action,
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: 17.0,
                    ..default()
                },
                TextColor(Color::srgb(0.88, 0.93, 0.88)),
                GraphicsLabelText(graphics_label),
            ));
        });
}

fn handle_main_menu_interactions(
    mut commands: Commands,
    mut phase: ResMut<GamePhase>,
    mut page: ResMut<MenuPage>,
    mut settings: ResMut<GraphicsSettings>,
    mut buttons: Query<
        (
            &Interaction,
            &MenuAction,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    menu_root_q: Query<Entity, (With<MainMenuRoot>, Without<MainMenuPanel>)>,
    menu_camera_q: Query<Entity, With<MainMenuCamera>>,
) {
    for (interaction, action, mut background, mut border) in &mut buttons {
        if *phase != GamePhase::MainMenu {
            continue;
        }
        match *interaction {
            Interaction::Pressed => {
                match action {
                    MenuAction::StartGame => {
                        *phase = GamePhase::IntroSmsCutscene;
                        if let Ok(root) = menu_root_q.get_single() {
                            commands.entity(root).despawn_recursive();
                        }
                        for camera in &menu_camera_q {
                            commands.entity(camera).despawn();
                        }
                    }
                    MenuAction::OpenGraphics => *page = MenuPage::Graphics,
                    MenuAction::OpenAbout => *page = MenuPage::About,
                    MenuAction::BackToMain => *page = MenuPage::Main,
                    MenuAction::CycleQuality => settings.quality = settings.quality.next(),
                    MenuAction::CycleBrightness => settings.brightness = settings.brightness.next(),
                    MenuAction::CycleDisplayMode => {
                        settings.display_mode = settings.display_mode.next()
                    }
                }
                *background = BackgroundColor(Color::srgb(0.18, 0.27, 0.21));
                *border = BorderColor(Color::srgb(0.63, 0.76, 0.60));
            }
            Interaction::Hovered => {
                *background = BackgroundColor(Color::srgb(0.12, 0.18, 0.15));
                *border = BorderColor(Color::srgb(0.48, 0.62, 0.50));
            }
            Interaction::None => {
                *background = BackgroundColor(Color::srgba(0.08, 0.12, 0.11, 0.94));
                *border = BorderColor(Color::srgba(0.32, 0.43, 0.37, 0.8));
            }
        }
    }
}

fn sync_main_menu_panels(
    phase: Res<GamePhase>,
    page: Res<MenuPage>,
    mut root_q: Query<(&mut Node, &mut Visibility), (With<MainMenuRoot>, Without<MainMenuPanel>)>,
    mut panels: Query<
        (&MainMenuPanel, &mut Visibility),
        (With<MainMenuPanel>, Without<MainMenuRoot>),
    >,
) {
    if *phase != GamePhase::MainMenu {
        if let Ok((mut node, mut visibility)) = root_q.get_single_mut() {
            node.display = Display::None;
            *visibility = Visibility::Hidden;
        }
        return;
    }

    if let Ok((mut node, mut visibility)) = root_q.get_single_mut() {
        node.display = Display::Flex;
        *visibility = Visibility::Visible;
    }
    for (panel, mut visibility) in &mut panels {
        *visibility = if panel.0 == *page {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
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
        };
        let heading = match label.0 {
            GraphicsLabel::Quality => "Kualitas Grafis",
            GraphicsLabel::Brightness => "Kecerahan Layar",
            GraphicsLabel::DisplayMode => "Mode Layar",
        };
        text.0 = format!("{heading}: {value}");
    }
}

fn update_day_night_cycle(
    time: Res<Time>,
    phase: Res<GamePhase>,
    mut cycle: ResMut<DayNightCycle>,
    mut mission: ResMut<MissionState>,
) {
    if *phase == GamePhase::Playing {
        cycle.advance(time.delta_secs());
    }
    mission.is_daytime = cycle.is_daytime();
    let wrapped = cycle.hour_of_day.rem_euclid(24.0);
    mission.chapter_time_minutes = ((wrapped * 60.0).round() as u16) % 1440;
}

fn apply_graphics_settings(
    settings: Res<GraphicsSettings>,
    cycle: Res<DayNightCycle>,
    mut ambient: ResMut<AmbientLight>,
    mut clear_color: ResMut<ClearColor>,
    mut camera_q: Query<&mut Exposure, With<player::PlayerCamera>>,
    mut window_q: Query<&mut Window, With<PrimaryWindow>>,
) {
    let night = cycle.night_factor();
    let day = 1.0 - night;
    ambient.brightness = settings.brightness.ambient_brightness() * (1.0 + day * 3.2);
    ambient.color = Color::srgb(
        0.42 + day * 0.50,
        0.50 + day * 0.44,
        0.68 + day * 0.28,
    );
    clear_color.0 = Color::srgb(
        0.03 + day * 0.43,
        0.045 + day * 0.61,
        0.07 + day * 0.77,
    );

    if !settings.is_changed() {
        return;
    }

    for mut exposure in &mut camera_q {
        exposure.ev100 = settings.brightness.ev100();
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
        let Ok(player_tf) = player_q.get_single() else {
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
    mission: Res<MissionState>,
    cycle: Res<DayNightCycle>,
    settings: Res<GraphicsSettings>,
    events: Res<world_ch1::WorldHorrorState>,
    mut fog_q: Query<&mut DistanceFog>,
    mut flicker_q: Query<(
        &mut PointLight,
        &world_ch1::FlickeringLamp,
        Option<&world_ch1::HouseInteriorLight>,
    )>,
    mut directional_q: Query<&mut DirectionalLight>,
) {
    let t = time.elapsed_secs();
    let night_progress = cycle.night_factor();
    let day = 1.0 - night_progress;

    if let Ok(mut fog) = fog_q.get_single_mut() {
        let night_density = if mission.generator_running {
            settings.quality.fog_density() + mission.powered_hut_count() as f32 * 0.0015
        } else {
            settings.quality.fog_density() * 1.24 + (mission.horror_tension - 0.18).max(0.0) * 0.004
        };
        let day_density = 0.0045;
        let transitioned_density = day_density + (night_density - day_density) * night_progress;
        fog.falloff = FogFalloff::Exponential {
            density: transitioned_density + (t * 0.28).sin() * 0.0006,
        };
    }

    for mut light in &mut directional_q {
        light.shadows_enabled = settings.quality.shadows_enabled();
        light.illuminance = 12.0 + day * 4_188.0;
        light.color = Color::srgb(
            0.48 + day * 0.52,
            0.59 + day * 0.35,
            0.82 + day * 0.02,
        );
    }

    for (mut light, lamp, house_light) in &mut flicker_q {
        if house_light.is_some() && !(mission.house_lights_on && mission.generator_running) {
            light.intensity = 0.0;
            continue;
        }
        let wave = (t * lamp.speed + lamp.phase).sin() * 0.5 + 0.5;
        let irregular = (t * lamp.speed * 2.73 + lamp.phase * 5.31).sin() * 0.5 + 0.5;
        let pulse = ((t * lamp.speed * 4.7 + lamp.phase * 2.1).sin())
            .max(0.0)
            .powi(10);
        let instability = if mission.generator_running { 1.15 } else { 1.0 };
        let fluctuation = 0.55 * (1.0 - wave) + 0.45 * (1.0 - irregular) + 0.2 * pulse;
        let factor = (1.0 - lamp.variation * instability * fluctuation).clamp(0.88, 1.0);
        let event_flicker = if events.porch_flicker_remaining > 0.0 {
            world_ch1::porch_flicker_factor(t)
        } else {
            1.0
        };
        let base_intensity = if house_light.is_some() {
            1_800.0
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
            Interaction::Pressed,
            MenuAction::StartGame,
            BackgroundColor(Color::BLACK),
            BorderColor(Color::BLACK),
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
            .insert_resource(AmbientLight {
                color: Color::WHITE,
                brightness: 400.0,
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

        assert!((app.world().get::<Exposure>(camera).unwrap().ev100 - 8.8).abs() < 0.001);
        assert_eq!(
            app.world().get::<Window>(window).unwrap().present_mode,
            PresentMode::Fifo
        );
        assert_eq!(app.world().resource::<AmbientLight>().brightness, 35.2);

        app.world_mut()
            .resource_mut::<IntroJourney>()
            .departure_elapsed = player::INTRO_DEPARTURE_DURATION;
        app.update();

        assert_eq!(app.world().resource::<AmbientLight>().brightness, 22.0);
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
            .unwrap()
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
        let initial_density = match app.world().get::<DistanceFog>(fog).unwrap().falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        let initial_intensity = app.world().get::<PointLight>(lamp).unwrap().intensity;
        assert_eq!(
            app.world().get::<PointLight>(house_lamp).unwrap().intensity,
            0.0
        );
        assert!((initial_density - GraphicsQuality::Medium.fog_density() * 1.24).abs() < 0.0001);
        assert!((initial_intensity - 92.5).abs() < 0.01);

        app.world_mut()
            .resource_mut::<MissionState>()
            .generator_running = true;
        app.update();

        let running_density = match app.world().get::<DistanceFog>(fog).unwrap().falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        let running_intensity = app.world().get::<PointLight>(lamp).unwrap().intensity;
        assert!((running_density - GraphicsQuality::Medium.fog_density()).abs() < 0.0001);
        assert!(running_intensity < initial_intensity);
        assert_eq!(
            app.world().get::<PointLight>(house_lamp).unwrap().intensity,
            0.0
        );

        app.world_mut()
            .resource_mut::<MissionState>()
            .house_lights_on = true;
        app.update();
        assert!(app.world().get::<PointLight>(house_lamp).unwrap().intensity > 1_500.0);

        app.world_mut()
            .resource_mut::<MissionState>()
            .house_lights_on = false;
        app.update();
        assert_eq!(
            app.world().get::<PointLight>(house_lamp).unwrap().intensity,
            0.0
        );

        app.world_mut().resource_mut::<MissionState>().powered_huts = [true; 3];
        app.update();
        let final_density = match app.world().get::<DistanceFog>(fog).unwrap().falloff {
            FogFalloff::Exponential { density } => density,
            _ => panic!("expected exponential fog"),
        };
        assert!(final_density > running_density);
    }
}
