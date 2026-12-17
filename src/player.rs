use crate::assets::GameAssets;
use crate::audio::{AudioPlaybackOptions, spawn_audio};
use crate::meshes::{
    build_bima_hand_mesh, build_bima_sleeve_mesh, build_flashlight_body_mesh, ch2_terrain_height_at, terrain_height_at,
};
use crate::phone_system::{PhoneState, PhoneTab};
use crate::textures::GameMaterials;
use crate::world_ch1::{
    ArchiveTapeInteractable, BedInteractable, BoundaryPost, CabinInteriorLight,
    CabinPowerIndicator, CabinPowerPanel, CablePickup, CableStatus, ForbiddenNoteInteractable,
    ForagePickup, FuelJerrycanPickup, GeneratorIndicatorLed, GeneratorInteractable,
    GeneratorWorkLight, HingedDoor, PoskoSupplyPickup, PowerLineFault,
    HorrorAppearanceQueue, HorrorTrigger, HouseInteriorBulb, HouseInteriorLight,
    HouseLightSwitch, KitchenWindowInteractable, LogbookInteractable, PowerCableNetwork,
    PowerSurge, RadioInteractable, SavePointInteractable, SpatialAudioEmitter,
    WallCollider, ARCHIVE_DOOR_CENTER_X, HOUSE_INTERIOR_DOOR_WIDTH, INTRO_END_Z, INTRO_START_Z,
    remote_hut_walkable_height, KITCHEN_DOOR_CENTER_Z, KITCHEN_PARTITION_X, SIDE_DOOR_CENTER_Z,
};
use crate::{ActiveWorld, ChapterObjective, DayNightCycle, GamePaused, GamePhase, GraphicsSettings, InvItemKind, InventoryState, MissionState};
use bevy_seedling::prelude::SpatialListener3D;
use bevy::ecs::system::SystemParam;
#[cfg(not(target_os = "android"))]
use bevy::input::mouse::MouseMotion;
#[cfg(target_os = "android")]
use bevy::input::touch::{TouchInput, TouchPhase};
#[cfg(target_os = "android")]
use bevy::input::touch::Touches;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
#[cfg(target_os = "android")]
use bevy::ui_widgets::Button;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{EnvironmentMapLight, NotShadowCaster, ShadowFilteringMethod};
use bevy::post_process::bloom::Bloom;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::world_serialization::WorldAssetRoot;
#[cfg(not(target_os = "android"))]
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy::window::PrimaryWindow;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const INTRO_WALK_DURATION: f32 = 24.0;
pub(crate) const INTRO_DEPARTURE_DURATION: f32 = 10.0;
const PLAYER_COLLISION_RADIUS: f32 = 0.32;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerControls>()
            .init_resource::<StaminaState>()
            .init_resource::<TouchTracker>()
            .init_resource::<SprintCameraShake>()
            .init_resource::<ExhaustedAnimation>()
            .init_resource::<ContextualTarget>()
            .init_resource::<IntroJourney>()
            .init_resource::<HorrorCameraFocus>()
            .init_resource::<PowerCableNetwork>()
            .init_resource::<PlayerMeshCache>()
            .configure_sets(Update, PlayerInputSet)
            .add_systems(Update, spawn_bima_player.run_if(crate::game_has_started))
            .add_systems(
                Update,
                (
                    update_sleep_deprivation,
                    player_look_and_move,
                    update_contextual_target,
                    tag_bima_glb_rig_parts,
                    animate_bima_body_and_hands,
                    handle_world_interactions,
            handle_back_door_lock_toggle,
                )
                    .chain()
                    .after(PlayerInputSet)
                    .run_if(crate::game_has_started),
            );

        #[cfg(not(target_os = "android"))]
        app.add_systems(
            Update,
            (manage_cursor_lock, collect_desktop_controls)
                .chain()
                .in_set(PlayerInputSet),
        );

        #[cfg(target_os = "android")]
        app.add_systems(
            Update,
            setup_mobile_controls.run_if(crate::game_has_started),
        )
        .add_systems(
            Update,
            collect_mobile_controls.in_set(PlayerInputSet),
        )
        .add_systems(
            PostUpdate,
            sync_mobile_controls.run_if(crate::game_has_started),
        );
    }
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerInputSet;

#[derive(Resource, Default)]
pub struct PlayerControls {
    pub movement: Vec2,
    pub look_delta: Vec2,
    pub sprint_pressed: bool,
    pub interact_just_pressed: bool,
    pub flashlight_just_pressed: bool,
    pub flashlight_slot_toggled: bool,
    pub phone_just_pressed: bool,
    pub camera_just_pressed: bool,
    pub submit_just_pressed: bool,
    pub advance_just_pressed: bool,
    pub mouse_left_just_pressed: bool,
}

#[derive(Resource)]
pub struct IntroJourney {
    pub(crate) elapsed: f32,
    pub(crate) arrived: bool,
    pub(crate) briefing_complete: bool,
    pub(crate) departure_elapsed: f32,
    pub(crate) departure_finished: bool,
}

#[derive(Resource, Debug, Clone)]
pub struct HorrorCameraFocus {
    pub target_pos: Option<Vec3>,
    pub remaining: f32,
    pub duration: f32,
    pub trauma: f32,
    pub(crate) queued_targets: VecDeque<(Vec3, f32)>,
}

impl Default for HorrorCameraFocus {
    fn default() -> Self {
        Self {
            target_pos: None,
            remaining: 0.0,
            duration: 2.0,
            trauma: 0.0,
            queued_targets: VecDeque::new(),
        }
    }
}

impl HorrorCameraFocus {
    pub fn trigger(&mut self, target_pos: Vec3, duration: f32) {
        let duration = duration.clamp(1.8, 2.2);
        if self.remaining > 0.0 {
            self.queued_targets.push_back((target_pos, duration));
            return;
        }
        self.target_pos = Some(target_pos);
        self.duration = duration;
        self.remaining = self.duration;
    }

    pub fn is_active(&self) -> bool {
        self.remaining > 0.0 && self.target_pos.is_some()
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarriedCable {
    pub cable_id: u8,
}

impl Default for IntroJourney {
    fn default() -> Self {
        Self {
            elapsed: 0.0,
            arrived: true,
            briefing_complete: false,
            departure_elapsed: 0.0,
            departure_finished: false,
        }
    }
}

#[derive(Resource, Default)]
pub struct TouchTracker {
    pub analog_finger: Option<u64>,
    pub look_finger: Option<u64>,
    pub sprint_finger_id: Option<u64>,
    pub ui_fingers: HashSet<u64>,
    pub smoothed_look_delta: Vec2,
}

#[derive(Resource, Default)]
pub struct SprintCameraShake {
    pub timer: f32,
    pub intensity: f32,
}

#[derive(Resource, Default)]
pub struct ExhaustedAnimation {
    pub active: bool,
    pub timer: f32,
    pub intensity: f32,
    pub sfx_timer: f32,
}

#[derive(Resource)]
pub struct StaminaState {
    pub current: f32,
    pub recovery_delay: f32,
    pub exhausted: bool,
    pub exhausted_locked: bool,
    pub breath_phase: f32,
    pub fatigue_vignette_alpha: f32,
}

impl Default for StaminaState {
    fn default() -> Self {
        Self {
            current: 1.0,
            recovery_delay: 0.0,
            exhausted: false,
            exhausted_locked: false,
            breath_phase: 0.0,
            fatigue_vignette_alpha: 0.0,
        }
    }
}

#[derive(Resource, Default, Debug, Clone)]
pub struct ContextualTarget {
    pub label: Option<&'static str>,
}

#[derive(Component)]
pub struct PlayerRoot {
    pub yaw: f32,
    pub pitch: f32,
    pub walk_bob_timer: f32,
    pub sway_offset: Vec2,
    pub movement_velocity: Vec2,
    pub camera_bob: Vec2,
    pub camera_roll: f32,
}

#[derive(Component)]
pub struct PlayerCamera {
    pub base_fov: f32,
    pub(crate) focus_zoom: f32,
    pub(crate) sprint_fov_alpha: f32,
}

#[derive(Component)]
pub struct RightFlashlightArm {
    pub is_on: bool,
    pub raise_alpha: f32,
}

#[derive(Component)]
struct FlashlightInertia {
    world_rotation: Quat,
}

#[derive(Component)]
pub struct FlashlightBeam;

#[derive(Component)]
pub struct FlashlightLensMesh;

#[derive(Component)]
pub struct LeftPhoneArm {
    pub raise_alpha: f32,
}

#[derive(SystemParam)]
pub(crate) struct WorldInteractionQueries<'w, 's> {
    player: Query<
        'w,
        's,
        (
            Entity,
            &'static Transform,
            &'static PlayerRoot,
            Option<&'static CarriedCable>,
        ),
    >,
    doors: Query<'w, 's, (&'static mut HingedDoor, &'static Transform)>,
    archive_items: Query<
        'w,
        's,
        (
            &'static Transform,
            Option<&'static RadioInteractable>,
            Option<&'static LogbookInteractable>,
            Option<&'static ArchiveTapeInteractable>,
            Option<&'static ForbiddenNoteInteractable>,
        ),
        Or<(
            With<RadioInteractable>,
            With<LogbookInteractable>,
            With<ArchiveTapeInteractable>,
            With<ForbiddenNoteInteractable>,
        )>,
    >,
    boundary_posts: Query<'w, 's, (&'static BoundaryPost, &'static Transform)>,
    kitchen_window: Query<'w, 's, &'static Transform, With<KitchenWindowInteractable>>,
    bed: Query<'w, 's, &'static Transform, With<BedInteractable>>,
    save_point: Query<'w, 's, &'static Transform, With<SavePointInteractable>>,
    house_switches: Query<'w, 's, (&'static HouseLightSwitch, &'static Transform)>,
    house_bulbs:
        Query<'w, 's, &'static mut MeshMaterial3d<StandardMaterial>, With<HouseInteriorBulb>>,
    generator: Query<'w, 's, &'static Transform, With<GeneratorInteractable>>,
    generator_indicator: Query<
        'w,
        's,
        &'static mut MeshMaterial3d<StandardMaterial>,
        (With<GeneratorIndicatorLed>, Without<HouseInteriorBulb>),
    >,
    generator_light: Query<
        'w,
        's,
        &'static mut PointLight,
        (
            With<GeneratorWorkLight>,
            Without<HouseInteriorLight>,
            Without<CabinInteriorLight>,
        ),
    >,
    cabin_panels: Query<'w, 's, (&'static mut CabinPowerPanel, &'static Transform)>,
    cabin_indicators: Query<
        'w,
        's,
        (
            &'static CabinPowerIndicator,
            &'static mut MeshMaterial3d<StandardMaterial>,
        ),
        (
            Without<GeneratorIndicatorLed>,
            Without<FlashlightLensMesh>,
            Without<HouseInteriorBulb>,
        ),
    >,
    cabin_lights: Query<
        'w,
        's,
        (
            &'static CabinInteriorLight,
            &'static mut PointLight,
            Option<&'static mut PowerSurge>,
        ),
        Without<GeneratorWorkLight>,
    >,
    cable_pickups: Query<'w, 's, (&'static CablePickup, &'static Transform)>,
    forage_pickups: Query<
        'w,
        's,
        (&'static mut ForagePickup, &'static Transform, &'static mut Visibility),
        (Without<PlayerRoot>, Without<PoskoSupplyPickup>, Without<FuelJerrycanPickup>),
    >,
    posko_supplies: Query<
        'w,
        's,
        (&'static mut PoskoSupplyPickup, &'static Transform, &'static mut Visibility),
        (Without<PlayerRoot>, Without<ForagePickup>, Without<FuelJerrycanPickup>),
    >,
    fuel_jerrycans: Query<
        'w,
        's,
        (&'static mut FuelJerrycanPickup, &'static Transform, &'static mut Visibility),
        (Without<PlayerRoot>, Without<ForagePickup>, Without<PoskoSupplyPickup>),
    >,
    power_line_faults: Query<'w, 's, (&'static mut PowerLineFault, &'static Transform)>,
    flashlight_arm: Query<'w, 's, &'static mut RightFlashlightArm>,
    flashlight_beam: Query<'w, 's, &'static mut SpotLight, With<FlashlightBeam>>,
    flashlight_lens: Query<
        'w,
        's,
        &'static mut MeshMaterial3d<StandardMaterial>,
        (
            With<FlashlightLensMesh>,
            Without<GeneratorIndicatorLed>,
            Without<HouseInteriorBulb>,
        ),
    >,
}

#[derive(Component)]
pub struct BimaLowerBody;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum BimaRigPart {
    Torso,
    RightLeg,
    LeftLeg,
    RightArm,
    LeftArm,
}

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileJoystickVisual;

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileJoystickKnob;

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileActionButton(MobileAction);

#[cfg(target_os = "android")]
#[derive(Clone, Copy)]
enum MobileAction {
    Sprint,
    Interact,
    Phone,
    Flashlight,
    Camera,
    Submit,
}

#[cfg(not(target_os = "android"))]
fn collect_desktop_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: MessageReader<MouseMotion>,
    windows: Query<&CursorOptions, With<PrimaryWindow>>,
    mut controls: ResMut<PlayerControls>,
) {
    controls.movement = Vec2::new(
        keys.pressed(KeyCode::KeyD) as i32 as f32 - keys.pressed(KeyCode::KeyA) as i32 as f32,
        keys.pressed(KeyCode::KeyS) as i32 as f32 - keys.pressed(KeyCode::KeyW) as i32 as f32,
    )
    .clamp_length_max(1.0);
    controls.sprint_pressed = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    controls.look_delta = Vec2::ZERO;

    let cursor_locked = windows
        .single()
        .is_ok_and(|cursor| cursor.grab_mode == CursorGrabMode::Locked);
    for event in mouse_motion.read() {
        if cursor_locked {
            controls.look_delta += event.delta;
        }
    }

    controls.interact_just_pressed = keys.just_pressed(KeyCode::KeyE);
    controls.flashlight_just_pressed = keys.just_pressed(KeyCode::KeyF) || keys.just_pressed(KeyCode::Digit1);
    controls.phone_just_pressed =
        keys.just_pressed(KeyCode::KeyH) || keys.just_pressed(KeyCode::Tab);
    controls.camera_just_pressed = keys.just_pressed(KeyCode::KeyC);
    controls.submit_just_pressed = keys.just_pressed(KeyCode::Enter);
    controls.advance_just_pressed = keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::Enter)
        || mouse.just_pressed(MouseButton::Left);
    controls.mouse_left_just_pressed = mouse.just_pressed(MouseButton::Left);
}

#[cfg(target_os = "android")]
#[derive(Component)]
struct MobileInteractLabelText;

#[cfg(target_os = "android")]
fn setup_mobile_controls(
    mut commands: Commands,
    phase: Res<GamePhase>,
    assets: Res<GameAssets>,
    mut controls_spawned: Local<bool>,
) {
    if phase.is_pregame() || *controls_spawned {
        return;
    }
    *controls_spawned = true;

    // 1. Virtual Analog Stick (Bottom-Left)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                bottom: Val::Px(24.0),
                width: Val::Px(144.0),
                height: Val::Px(144.0),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(72.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.45)),
            MobileJoystickVisual,
        ))
        .with_children(|joystick| {
            joystick.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(45.0),
                    bottom: Val::Px(45.0),
                    width: Val::Px(54.0),
                    height: Val::Px(54.0),
                    border_radius: BorderRadius::all(Val::Px(27.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.55)),
                MobileJoystickVisual,
                MobileJoystickKnob,
            ));
        });

    // 2. Hold Sprint Button (Bottom-Right, white translucent circular icon button)
    spawn_mobile_action_button(
        &mut commands,
        "LARI",
        assets.ui_btn_sprint.clone(),
        MobileAction::Sprint,
        24.0,
        24.0,
        74.0,
        74.0,
    );
    // 3. Contextual Interact Button (Above Lari, hidden by default, white translucent pill + hand icon)
    spawn_mobile_action_button(
        &mut commands,
        "INTERAKSI",
        assets.ui_btn_interact.clone(),
        MobileAction::Interact,
        24.0,
        112.0,
        148.0,
        54.0,
    );
    // 4. Compact HP Button (Top-Right next to Pause, white translucent circular icon button)
    spawn_mobile_action_button(
        &mut commands,
        "HP",
        assets.ui_btn_phone.clone(),
        MobileAction::Phone,
        66.0,
        26.0,
        42.0,
        42.0,
    );
}

#[cfg(target_os = "android")]
#[allow(clippy::too_many_arguments)]
fn spawn_mobile_action_button(
    commands: &mut Commands,
    label: &'static str,
    icon: Option<Handle<Image>>,
    action: MobileAction,
    right: f32,
    y_offset: f32,
    width: f32,
    height: f32,
) {
    let (top, bottom) = if matches!(action, MobileAction::Phone) {
        (Val::Px(y_offset), Val::Auto)
    } else {
        (Val::Auto, Val::Px(y_offset))
    };
    let visibility = if matches!(action, MobileAction::Interact) {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    let radius = height * 0.5;
    let icon_px = match action {
        MobileAction::Sprint => 40.0,
        MobileAction::Interact => 26.0,
        MobileAction::Phone => 22.0,
        _ => 24.0,
    };
    commands
        .spawn((
            Button,
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(right),
                top,
                bottom,
                width: Val::Px(width),
                height: Val::Px(height),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(6.0),
                padding: UiRect::horizontal(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(radius)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.22)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.60)),
            visibility,
            MobileActionButton(action),
        ))
        .with_children(|button| {
            let has_icon = icon.is_some();
            if let Some(handle) = icon {
                button.spawn((
                    ImageNode::new(handle),
                    Node {
                        width: Val::Px(icon_px),
                        height: Val::Px(icon_px),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
            if matches!(action, MobileAction::Interact) || !has_icon {
                let mut text_cmd = button.spawn((
                    Text::new(label),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ));
                if matches!(action, MobileAction::Interact) {
                    text_cmd.insert(MobileInteractLabelText);
                }
            }
        });
}

#[cfg(target_os = "android")]
#[allow(clippy::too_many_arguments)]
fn collect_mobile_controls(
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    phone: Res<PhoneState>,
    touches: Res<Touches>,
    mut touch_ev: MessageReader<TouchInput>,
    windows: Query<&Window, With<PrimaryWindow>>,
    all_ui_buttons: Query<
        (
            Entity,
            &UiGlobalTransform,
            &ComputedNode,
            &InheritedVisibility,
        ),
        With<Button>,
    >,
    mobile_buttons: Query<(
        Entity,
        Ref<Interaction>,
        &MobileActionButton,
        &UiGlobalTransform,
        &ComputedNode,
        &InheritedVisibility,
    )>,
    mut knob_q: Query<&mut Node, With<MobileJoystickKnob>>,
    mut controls: ResMut<PlayerControls>,
    mut tracker: ResMut<TouchTracker>,
    mut pressed_buttons: Local<HashSet<Entity>>,
) {
    controls.movement = Vec2::ZERO;
    controls.look_delta = Vec2::ZERO;
    controls.sprint_pressed = false;
    controls.interact_just_pressed = false;
    controls.flashlight_just_pressed = false;
    controls.phone_just_pressed = false;
    controls.camera_just_pressed = false;
    controls.submit_just_pressed = false;
    controls.advance_just_pressed = touches.any_just_pressed();
    controls.mouse_left_just_pressed = false;

    if *phase != GamePhase::Playing || phone.is_open || paused.0 {
        touch_ev.clear();
        tracker.sprint_finger_id = None;
        tracker.analog_finger = None;
        tracker.look_finger = None;
        tracker.ui_fingers.clear();
        pressed_buttons.clear();
        return;
    }

    let mut active_ids = [0_u64; 12];
    let mut active_len = 0_usize;
    for t in touches.iter() {
        if active_len < active_ids.len() {
            active_ids[active_len] = t.id();
            active_len += 1;
        }
    }
    let is_active = |id: u64| active_ids[..active_len].contains(&id);
    tracker.ui_fingers.retain(|id| is_active(*id));
    if tracker
        .sprint_finger_id
        .is_some_and(|id| !is_active(id))
    {
        tracker.sprint_finger_id = None;
    }
    if tracker
        .analog_finger
        .is_some_and(|id| !is_active(id))
    {
        tracker.analog_finger = None;
    }
    if tracker
        .look_finger
        .is_some_and(|id| !is_active(id))
    {
        tracker.look_finger = None;
    }

    let sprint_bounds = mobile_buttons.iter().find_map(|(_, _, btn, gt, computed, vis)| {
        if matches!(btn.0, MobileAction::Sprint) && vis.get() {
            let inv = computed.inverse_scale_factor();
            Some((gt.affine().translation * inv, computed.size() * 0.5 * inv))
        } else {
            None
        }
    });

    for ev in touch_ev.read() {
        match ev.phase {
            TouchPhase::Started => {
                if let Some((center, half)) = sprint_bounds {
                    let pos = ev.position;
                    if (pos.x - center.x).abs() <= half.x + 18.0
                        && (pos.y - center.y).abs() <= half.y + 18.0
                    {
                        tracker.sprint_finger_id = Some(ev.id);
                        tracker.ui_fingers.insert(ev.id);
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                if tracker.sprint_finger_id == Some(ev.id) {
                    tracker.sprint_finger_id = None;
                }
            }
            TouchPhase::Moved => {}
        }
    }

    let (width, height) = windows
        .single()
        .map_or((1280.0, 720.0), |w| (w.width(), w.height()));
    let joystick_center = Vec2::new(96.0, height - 96.0);

    for touch in touches.iter_just_pressed() {
        if Some(touch.id()) == tracker.sprint_finger_id {
            continue;
        }
        let pos = touch.position();
        let hit_ui = all_ui_buttons.iter().any(|(_, gt, computed, vis)| {
            if !vis.get() {
                return false;
            }
            let inv = computed.inverse_scale_factor();
            let center = gt.affine().translation * inv;
            let half = computed.size() * 0.5 * inv;
            half.x > 1.0
                && half.y > 1.0
                && (pos.x - center.x).abs() <= half.x + 14.0
                && (pos.y - center.y).abs() <= half.y + 14.0
        });
        if hit_ui {
            tracker.ui_fingers.insert(touch.id());
            continue;
        }
        if pos.x < width * 0.45
            && (pos - joystick_center).length() < 120.0
            && tracker.analog_finger.is_none()
        {
            tracker.analog_finger = Some(touch.id());
        } else if tracker.look_finger.is_none() {
            tracker.look_finger = Some(touch.id());
        }
    }

    for touch in touches.iter() {
        let id = touch.id();
        if Some(id) == tracker.sprint_finger_id || tracker.ui_fingers.contains(&id) {
            continue;
        }
        if Some(id) == tracker.analog_finger {
            let offset = touch.position() - joystick_center;
            controls.movement = Vec2::new(offset.x, offset.y).clamp_length_max(56.0) / 56.0;
        } else if Some(id) == tracker.look_finger {
            controls.look_delta += touch.delta() * 1.35;
        }
    }

    if let Ok(mut knob) = knob_q.single_mut() {
        knob.left = Val::Px(45.0 + controls.movement.x * 32.0);
        knob.bottom = Val::Px(45.0 - controls.movement.y * 32.0);
    }

    controls.sprint_pressed = tracker.sprint_finger_id.is_some();

    for (entity, interaction, button, gt, computed, vis) in &mobile_buttons {
        let is_visible = vis.get();
        let inv = computed.inverse_scale_factor();
        let center = gt.affine().translation * inv;
        let half = computed.size() * 0.5 * inv;
        let touch_hit = is_visible
            && touches.iter().any(|t| {
                let pos = t.position();
                (pos.x - center.x).abs() <= half.x + 14.0
                    && (pos.y - center.y).abs() <= half.y + 14.0
            });
        let pressed = is_visible && (*interaction == Interaction::Pressed || touch_hit);
        let just_pressed = pressed && pressed_buttons.insert(entity);
        if !pressed {
            pressed_buttons.remove(&entity);
        }

        match button.0 {
            MobileAction::Sprint => controls.sprint_pressed |= pressed,
            MobileAction::Interact => controls.interact_just_pressed |= just_pressed,
            MobileAction::Phone => controls.phone_just_pressed |= just_pressed,
            MobileAction::Flashlight => controls.flashlight_just_pressed |= just_pressed,
            MobileAction::Camera => controls.camera_just_pressed |= just_pressed,
            MobileAction::Submit => controls.submit_just_pressed |= just_pressed,
        }
    }
}

#[cfg(target_os = "android")]
fn sync_mobile_controls(
    phase: Res<GamePhase>,
    paused: Res<GamePaused>,
    phone: Res<PhoneState>,
    contextual: Res<ContextualTarget>,
    mut last_label: Local<Option<&'static str>>,
    mut action_q: Query<(&MobileActionButton, &mut Visibility), Without<MobileJoystickVisual>>,
    mut interact_label_q: Query<&mut Text, With<MobileInteractLabelText>>,
    mut joystick_q: Query<
        &mut Visibility,
        (With<MobileJoystickVisual>, Without<MobileActionButton>),
    >,
) {
    let active = *phase == GamePhase::Playing && !phone.is_open && !paused.0;
    for (button, mut visibility) in &mut action_q {
        let target = match button.0 {
            MobileAction::Phone | MobileAction::Sprint => {
                if active {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                }
            }
            MobileAction::Interact => {
                if active && contextual.label.is_some() {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                }
            }
            MobileAction::Flashlight | MobileAction::Camera | MobileAction::Submit => {
                Visibility::Hidden
            }
        };
        if *visibility != target {
            *visibility = target;
        }
    }
    if let Some(label) = contextual.label {
        if *last_label != Some(label) {
            *last_label = Some(label);
            if let Ok(mut txt) = interact_label_q.single_mut() {
                let display = if label.starts_with("Angkut") {
                    "ANGKUT"
                } else if label.starts_with("Bongkar") {
                    "BONGKAR"
                } else if label.starts_with("Ambil") || label == "Petik" {
                    "AMBIL"
                } else {
                    label
                };
                if txt.0 != display {
                    txt.0.clear();
                    txt.0.push_str(display);
                }
            }
        }
    } else {
        *last_label = None;
    }
    let joy_target = if active {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut joystick_q {
        if *visibility != joy_target {
            *visibility = joy_target;
        }
    }
}

#[derive(Clone)]
struct CachedPlayerMeshes {
    hand_right: Handle<Mesh>,
    hand_left: Handle<Mesh>,
    sleeve: Handle<Mesh>,
    sleeve_cuff_tab: Handle<Mesh>,
    flashlight_body: Handle<Mesh>,
    flashlight_lens: Handle<Mesh>,
    torso_lower: Handle<Mesh>,
    belt_band: Handle<Mesh>,
    belt_buckle: Handle<Mesh>,
    leg_capsule: Handle<Mesh>,
    cargo_pocket: Handle<Mesh>,
    boot_cuff: Handle<Mesh>,
    shoe_box: Handle<Mesh>,
    wrist_watch: Handle<Mesh>,
    phone_chassis: Handle<Mesh>,
    phone_screen: Handle<Mesh>,
}

#[derive(Resource, Default)]
struct PlayerMeshCache(Option<CachedPlayerMeshes>);

impl PlayerMeshCache {
    fn get_or_init(&mut self, meshes: &mut Assets<Mesh>) -> CachedPlayerMeshes {
        self.0
            .get_or_insert_with(|| CachedPlayerMeshes {
                hand_right: meshes.add(build_bima_hand_mesh(false)),
                hand_left: meshes.add(build_bima_hand_mesh(true)),
                sleeve: meshes.add(build_bima_sleeve_mesh()),
                sleeve_cuff_tab: meshes.add(Cuboid::new(0.014, 0.008, 0.022)),
                flashlight_body: meshes.add(build_flashlight_body_mesh()),
                flashlight_lens: meshes.add(Cylinder::new(0.024, 0.004)),
                torso_lower: meshes.add(Capsule3d::new(0.15, 0.28)),
                belt_band: meshes.add(Cylinder::new(0.154, 0.048)),
                belt_buckle: meshes.add(Cuboid::new(0.052, 0.044, 0.018)),
                leg_capsule: meshes.add(Capsule3d::new(0.068, 0.62)),
                cargo_pocket: meshes.add(Cuboid::new(0.022, 0.13, 0.095)),
                boot_cuff: meshes.add(Cylinder::new(0.072, 0.11)),
                shoe_box: meshes.add(Cuboid::new(0.10, 0.09, 0.24)),
                wrist_watch: meshes.add(Cylinder::new(0.036, 0.018)),
                phone_chassis: meshes.add(Cuboid::new(0.084, 0.010, 0.156)),
                phone_screen: meshes.add(Plane3d::default().mesh().size(0.076, 0.144)),
            })
            .clone()
    }
}

fn spawn_bima_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mesh_cache: ResMut<PlayerMeshCache>,
    mut images: ResMut<Assets<Image>>,
    mut shared_env: Option<ResMut<crate::SharedEnvironmentMap>>,
    mats: Res<GameMaterials>,
    game_assets: Res<GameAssets>,
    settings: Res<GraphicsSettings>,
    phase: Res<GamePhase>,
    mission: Option<Res<MissionState>>,
    mut ckpt_override: Option<ResMut<crate::CheckpointSpawnOverride>>,
    existing_player: Query<(), With<PlayerRoot>>,
) {
    if phase.is_pregame() || !existing_player.is_empty() {
        return;
    }

    // New Game (ckpt_override.pos == None) SELALU spawn di pinggir Jalan Aspal (INTRO_START_Z).
    // Hanya Continue Save / Load Checkpoint yang memakai ckpt_override.pos (kamar tidur / posisi tersimpan).
    let _ = &mission;
    let (start_x, start_y, start_z) = if let Some(pos) = ckpt_override.as_mut().and_then(|c| c.pos.take()) {
        let safe = crate::sanitize_ch1_spawn(pos);
        (safe.x, safe.y, safe.z)
    } else {
        let sx = 0.0;
        let sz = INTRO_START_Z;
        (sx, terrain_height_at(sx, sz), sz)
    };

    let pm = mesh_cache.get_or_init(&mut meshes);

    commands
        .spawn((
            Transform::from_xyz(start_x, start_y, start_z),
            Visibility::default(),
            PlayerRoot {
                yaw: 0.0,
                pitch: -0.04,
                walk_bob_timer: 0.0,
                sway_offset: Vec2::ZERO,
                movement_velocity: Vec2::ZERO,
                camera_bob: Vec2::ZERO,
                camera_roll: 0.0,
            },
        ))
        .with_children(|player| {
            // 1. FISIK TUBUH BIMA (Model 3D GLB rigged dengan animasi jalan, fallback prosedural)
            let has_body_glb = game_assets.bima_body_scene.is_some();
            let body_root_tf = if has_body_glb {
                Transform::from_xyz(0.0, 0.73, 0.06)
            } else {
                Transform::from_xyz(0.0, 0.88, 0.04)
            };
            player
                .spawn((
                    body_root_tf,
                    Visibility::default(),
                    BimaLowerBody,
                ))
                .with_children(|body| {
                    if let Some(body_scene) = game_assets.bima_body_scene.clone() {
                        body.spawn((
                            WorldAssetRoot(body_scene),
                            Transform::from_rotation(Quat::from_rotation_y(PI))
                                .with_scale(Vec3::splat(0.73)),
                        ));
                    } else {
                    body.spawn((
                        Mesh3d(pm.torso_lower.clone()),
                        MeshMaterial3d(mats.bima_uniform.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, 0.04, 0.02).with_scale(Vec3::new(1.15, 1.0, 0.78)),
                    ));
                    // Ikat pinggang dinas Polhut gelap dengan gesper logam di bagian atas torso_lower
                    body.spawn((
                        Mesh3d(pm.belt_band.clone()),
                        MeshMaterial3d(mats.bima_boots.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, -0.08, 0.02).with_scale(Vec3::new(1.16, 1.0, 0.80)),
                    ));
                    body.spawn((
                        Mesh3d(pm.belt_buckle.clone()),
                        MeshMaterial3d(mats.brass_metal.clone()),
                        NotShadowCaster,
                        Transform::from_xyz(0.0, -0.08, -0.104),
                    ));
                    for side in [-0.105f32, 0.105f32] {
                        body.spawn((
                            Mesh3d(pm.leg_capsule.clone()),
                            MeshMaterial3d(mats.bima_trousers.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(side, -0.44, 0.0),
                        ));
                        // Saku kargo PDL di sisi luar paha
                        let pocket_x = side + side.signum() * 0.068;
                        body.spawn((
                            Mesh3d(pm.cargo_pocket.clone()),
                            MeshMaterial3d(mats.bima_trousers.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(pocket_x, -0.34, 0.0),
                        ));
                        // Kerah sepatu bot PDL kulit/karet gelap matte & bodi sepatu
                        body.spawn((
                            Mesh3d(pm.boot_cuff.clone()),
                            MeshMaterial3d(mats.bima_boots.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(side, -0.74, -0.005),
                        ));
                        body.spawn((
                            Mesh3d(pm.shoe_box.clone()),
                            MeshMaterial3d(mats.bima_boots.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(side, -0.82, -0.04),
                        ));
                    }
                    }
                });

            // 2. KAMERA MATA BIMA + LENGAN KANAN (SENTER) & LENGAN KIRI (HP)
            let is_low = matches!(settings.quality, crate::GraphicsQuality::Low);
            let mut cam_entity = player
                .spawn((
                    Camera3d::default(),
                    if is_low {
                        Tonemapping::Reinhard
                    } else {
                        Tonemapping::TonyMcMapface
                    },
                    ColorGrading {
                        global: ColorGradingGlobal {
                            exposure: -0.14,
                            temperature: -0.055,
                            tint: 0.012,
                            post_saturation: 0.74,
                            ..default()
                        },
                        shadows: ColorGradingSection {
                            saturation: 0.82,
                            contrast: 1.08,
                            gamma: 0.95,
                            ..default()
                        },
                        midtones: ColorGradingSection {
                            saturation: 0.84,
                            contrast: 1.06,
                            ..default()
                        },
                        highlights: ColorGradingSection {
                            saturation: 0.78,
                            gain: 0.92,
                            ..default()
                        },
                    },
                    Projection::Perspective(PerspectiveProjection {
                        fov: 70.0_f32.to_radians(),
                        ..default()
                    }),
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
                    SpatialListener3D,
                    Transform::from_xyz(0.0, 1.66, 0.0),
                    DistanceFog {
                        color: Color::srgb(0.04, 0.06, 0.11),
                        directional_light_color: Color::srgba(0.32, 0.42, 0.65, 0.45),
                        directional_light_exponent: 10.0,
                        falloff: FogFalloff::Exponential { density: 0.016 },
                    },
                    PlayerCamera {
                        base_fov: 70.0_f32.to_radians(),
                        focus_zoom: 0.0,
                        sprint_fov_alpha: 0.0,
                    },
                ));
            if !is_low {
                let env_light = match shared_env.as_deref_mut() {
                    Some(cache) => cache.get_or_create(&mut images),
                    None => EnvironmentMapLight::hemispherical_gradient(
                        &mut images,
                        Color::srgb(0.44, 0.64, 0.92),
                        Color::srgb(0.66, 0.74, 0.82),
                        Color::srgb(0.13, 0.17, 0.10),
                    )
                    .with_intensity(240.0),
                };
                cam_entity.insert((
                    Hdr,
                    env_light,
                    Bloom {
                        intensity: 0.14,
                        low_frequency_boost: 0.55,
                        ..Bloom::NATURAL
                    },
                ));
            }
            cam_entity.with_children(|cam| {
                    // --- TANGAN KANAN BIMA MEMEGANG SENTER 3D (GLB + animasi maju menyorot) ---
                    cam.spawn((
                        Transform::from_xyz(0.28, -0.44, -0.22),
                        Visibility::Hidden,
                        RightFlashlightArm {
                            is_on: false,
                            raise_alpha: 0.0,
                        },
                        FlashlightInertia {
                            world_rotation: Quat::from_rotation_x(-0.04),
                        },
                    ))
                    .with_children(|arm| {
                        if let Some(hand_scene) = game_assets.bima_hand_flashlight_scene.clone() {
                            arm.spawn((
                                WorldAssetRoot(hand_scene),
                                Transform::from_xyz(0.0, -0.02, 0.02)
                                    .with_rotation(Quat::from_euler(
                                        EulerRot::YXZ,
                                        PI - 0.14,
                                        0.82,
                                        0.435,
                                    ))
                                    .with_scale(Vec3::splat(0.30)),
                            ));
                            // Sumber cahaya diletakkan langsung di dalam reflektor lensa senter GLB (tanpa bulatan tempelan di luar)
                            arm.spawn((
                                SpotLight {
                                    color: Color::srgb(1.0, 0.96, 0.88),
                                    intensity: 0.0,
                                    range: 80.0,
                                    radius: 0.05,
                                    inner_angle: 0.32,
                                    outer_angle: 0.72,
                                    shadow_maps_enabled: settings.quality.shadows_enabled(),
                                    shadow_depth_bias: 0.03,
                                    shadow_normal_bias: 1.0,
                                    ..default()
                                },
                                Transform::from_xyz(-0.008, 0.064, -0.095),
                                FlashlightBeam,
                            ));
                        } else {
                            arm.spawn((
                                Mesh3d(pm.sleeve.clone()),
                                MeshMaterial3d(mats.bima_uniform.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(0.02, -0.02, 0.04).with_rotation(
                                    Quat::from_euler(EulerRot::YXZ, -0.18, 0.14, 0.0),
                                ),
                            ))
                            .with_children(|sleeve| {
                                sleeve.spawn((
                                    Mesh3d(pm.sleeve_cuff_tab.clone()),
                                    MeshMaterial3d(mats.bima_boots.clone()),
                                    NotShadowCaster,
                                    Transform::from_xyz(0.039, 0.0, 0.098),
                                ));
                            });
                            arm.spawn((
                                Mesh3d(pm.hand_right),
                                MeshMaterial3d(mats.bima_skin.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(0.0, 0.0, 0.02),
                            ));
                            arm.spawn((
                                Mesh3d(pm.flashlight_body),
                                MeshMaterial3d(mats.flashlight_body.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(0.0, 0.0, -0.02),
                            ))
                            .with_children(|fl| {
                                fl.spawn((
                                    Mesh3d(pm.flashlight_lens),
                                    MeshMaterial3d(mats.flashlight_lens_off.clone()),
                                    NotShadowCaster,
                                    Transform::from_xyz(0.0, 0.0, -0.146)
                                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                                    FlashlightLensMesh,
                                ));
                                fl.spawn((
                                    SpotLight {
                                        color: Color::srgb(1.0, 0.96, 0.88),
                                        intensity: 0.0,
                                        range: 80.0,
                                        radius: 0.05,
                                        inner_angle: 0.32,
                                        outer_angle: 0.72,
                                        shadow_maps_enabled: settings.quality.shadows_enabled(),
                                        shadow_depth_bias: 0.03,
                                        shadow_normal_bias: 1.0,
                                        ..default()
                                    },
                                    Transform::from_xyz(0.0, 0.0, -0.16),
                                    FlashlightBeam,
                                ));
                            });
                        }
                    });

                    // --- TANGAN KIRI BIMA MEMEGANG SMARTPHONE 3D (Model GLB baru) ---
                    cam.spawn((
                        Transform::from_xyz(-0.26, -0.44, -0.26),
                        Visibility::default(),
                        LeftPhoneArm { raise_alpha: 1.0 },
                    ))
                    .with_children(|arm| {
                        if let Some(phone_hand_scene) = game_assets.bima_hand_phone_scene.clone() {
                            arm.spawn((
                                WorldAssetRoot(phone_hand_scene),
                                Transform::IDENTITY,
                            ));
                        } else {
                            arm.spawn((
                                Mesh3d(pm.sleeve),
                                MeshMaterial3d(mats.bima_uniform.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(-0.02, -0.02, 0.04)
                                    .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.22, 0.16, 0.0)),
                            ))
                            .with_children(|sleeve| {
                                sleeve.spawn((
                                    Mesh3d(pm.sleeve_cuff_tab),
                                    MeshMaterial3d(mats.bima_boots.clone()),
                                    NotShadowCaster,
                                    Transform::from_xyz(-0.039, 0.0, 0.098),
                                ));
                            });
                            arm.spawn((
                                Mesh3d(pm.wrist_watch),
                                MeshMaterial3d(mats.dark_iron.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(0.0, 0.004, 0.072)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                            ));
                            arm.spawn((
                                Mesh3d(pm.hand_left),
                                MeshMaterial3d(mats.bima_skin.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(0.0, 0.0, 0.02),
                            ));
                        }
                        arm.spawn((
                            Mesh3d(pm.phone_chassis),
                            MeshMaterial3d(mats.phone_chassis.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(0.0, 0.014, -0.068),
                        ))
                        .with_children(|phone| {
                            phone.spawn((
                                Mesh3d(pm.phone_screen),
                                MeshMaterial3d(mats.phone_screen_mat.clone()),
                                NotShadowCaster,
                                Transform::from_xyz(0.0, 0.0056, 0.0),
                            ));
                            phone.spawn((
                                PointLight {
                                    color: Color::srgb(0.65, 0.88, 0.72),
                                    intensity: 18.0,
                                    range: 1.1,
                                    shadow_maps_enabled: false,
                                    ..default()
                                },
                                Transform::from_xyz(0.0, 0.08, 0.0),
                            ));
                        });
                    });
                });
        });
}

#[cfg(not(target_os = "android"))]
fn manage_cursor_lock(
    phase: Res<GamePhase>,
    mut paused: ResMut<GamePaused>,
    phone: Res<PhoneState>,
    mouse_btn: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if *phase == GamePhase::Playing && !phone.is_open && keys.just_pressed(KeyCode::Escape) {
        paused.0 = !paused.0;
    }
    let Ok(mut cursor) = windows.single_mut() else {
        return;
    };

    let should_unlock = *phase != GamePhase::Playing
        || paused.0
        || (phone.is_open && phone.active_tab != PhoneTab::Camera);
    if should_unlock {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    } else if mouse_btn.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

pub fn use_inventory_slot(
    slot: usize,
    inv: &mut InventoryState,
    mission: &mut MissionState,
    stamina: &mut StaminaState,
) -> bool {
    let Some(item) = inv.slots.get(slot).and_then(|s| *s) else {
        return false;
    };
    match item.kind {
        InvItemKind::Ration => {
            inv.consume_slot(slot);
            mission.hunger = (mission.hunger + 45.0).min(100.0);
            mission.health = (mission.health + 12.0).min(100.0);
            stamina.current = (stamina.current + 0.35).min(1.0);
            mission.status_hint = "Memakan Ransum Posko (+45 Lapar, +12 Nyawa).".to_string();
            true
        }
        InvItemKind::SafeForage => {
            inv.consume_slot(slot);
            mission.hunger = (mission.hunger + 28.0).min(100.0);
            mission.health = (mission.health + 8.0).min(100.0);
            stamina.current = (stamina.current + 0.25).min(1.0);
            mission.status_hint = "Memakan hasil hutan segar (+28 Lapar, +8 Nyawa).".to_string();
            true
        }
        InvItemKind::ToxicForage => {
            inv.consume_slot(slot);
            mission.hunger = (mission.hunger + 8.0).min(100.0);
            mission.poison_timer = 4.5;
            mission.status_hint = "Aduh! Jamur/berry liar itu beracun — perut terasa mual!".to_string();
            true
        }
        InvItemKind::Medkit => {
            inv.consume_slot(slot);
            mission.health = (mission.health + 45.0).min(100.0);
            mission.poison_timer = 0.0;
            mission.status_hint = "Menggunakan P3K (+45 Nyawa, racun dinetralkan).".to_string();
            true
        }
        InvItemKind::FuelJerrycan => {
            mission.status_hint =
                "Jeriken Solar: bawa dan tekan [E] di dekat Genset belakang pos untuk mengisi solar.".to_string();
            false
        }
        InvItemKind::ForestHerb => {
            inv.consume_slot(slot);
            mission.health = (mission.health + 16.0).min(100.0);
            mission.hunger = (mission.hunger + 10.0).min(100.0);
            mission.poison_timer = 0.0;
            mission.status_hint =
                "Mengunyah Daun Sirih Hutan (+16 Nyawa, +10 Lapar, racun dinetralkan).".to_string();
            true
        }
        InvItemKind::WildHoney => {
            inv.consume_slot(slot);
            mission.hunger = (mission.hunger + 36.0).min(100.0);
            mission.health = (mission.health + 22.0).min(100.0);
            stamina.current = (stamina.current + 0.65).min(1.0);
            mission.status_hint =
                "Meminum Madu Hutan Liar (+36 Lapar, +22 Nyawa, +65% Stamina).".to_string();
            true
        }
        InvItemKind::BambooWater => {
            inv.consume_slot(slot);
            stamina.current = 1.0;
            mission.hunger = (mission.hunger + 14.0).min(100.0);
            mission.health = (mission.health + 8.0).min(100.0);
            mission.status_hint =
                "Meminum Air Mata Air Bambu (Stamina penuh 100%, +14 Lapar, tubuh terasa segar).".to_string();
            true
        }
        InvItemKind::PineResin => {
            inv.consume_slot(slot);
            mission.health = (mission.health + 20.0).min(100.0);
            stamina.current = (stamina.current + 0.40).min(1.0);
            mission.poison_timer = (mission.poison_timer - 2.0).max(0.0);
            mission.status_hint =
                "Menghirup aroma hangat Getah Damar (+20 Nyawa, +40% Stamina, pikiran lebih tenang).".to_string();
            true
        }
    }
}

fn update_sleep_deprivation(
    mut commands: Commands,
    assets: Res<GameAssets>,
    time: Res<Time>,
    mut phase: ResMut<GamePhase>,
    paused: Option<Res<GamePaused>>,
    controls: Res<PlayerControls>,
    keys: Res<ButtonInput<KeyCode>>,
    cycle: Option<Res<DayNightCycle>>,
    mut mission: ResMut<MissionState>,
    mut inv: ResMut<InventoryState>,
    mut stamina: ResMut<StaminaState>,
    mut breath_sfx_timer: Local<f32>,
) {
    if paused.as_ref().is_some_and(|p| p.0) || *phase != GamePhase::Playing {
        return;
    }
    let dt = time.delta_secs();

    if keys.just_pressed(KeyCode::Digit2) {
        use_inventory_slot(0, &mut inv, &mut mission, &mut stamina);
    } else if keys.just_pressed(KeyCode::Digit3) {
        use_inventory_slot(1, &mut inv, &mut mission, &mut stamina);
    } else if keys.just_pressed(KeyCode::Digit4) {
        use_inventory_slot(2, &mut inv, &mut mission, &mut stamina);
    } else if keys.just_pressed(KeyCode::Digit5) {
        use_inventory_slot(3, &mut inv, &mut mission, &mut stamina);
    }

    let hunger_drain = if controls.sprint_pressed { 0.80 } else { 0.36 };
    mission.hunger = (mission.hunger - hunger_drain * dt).max(0.0);
    if mission.hunger <= 0.0 {
        mission.health = (mission.health - 1.5 * dt).max(0.0);
    }
    if mission.poison_timer > 0.0 {
        mission.poison_timer = (mission.poison_timer - dt).max(0.0);
        mission.health = (mission.health - 4.5 * dt).max(0.0);
    }

    let sleep_deprived = cycle
        .as_ref()
        .is_some_and(|c| c.hour_of_day >= 1.0 && c.hour_of_day < 6.0)
        && !mission.has_slept_tonight;

    if sleep_deprived {
        stamina.current = (stamina.current - dt * 0.06).max(0.0);
        if stamina.current <= f32::EPSILON {
            stamina.current = 0.0;
            stamina.exhausted = true;
            stamina.exhausted_locked = true;
        }
        if stamina.exhausted_locked {
            mission.health = (mission.health - 2.2 * dt).max(0.0);
            stamina.fatigue_vignette_alpha =
                0.22 + ((time.elapsed_secs() * 2.4).sin() * 0.5 + 0.5) * 0.24;
            *breath_sfx_timer += dt;
            if *breath_sfx_timer >= 3.0 {
                *breath_sfx_timer = 0.0;
                play_sfx(&mut commands, &assets, "breath_heavy");
            }
        }
    } else if mission.poison_timer > 0.0 || mission.hunger <= 0.0 {
        stamina.fatigue_vignette_alpha =
            0.18 + ((time.elapsed_secs() * 3.0).sin() * 0.5 + 0.5) * 0.18;
    } else {
        stamina.fatigue_vignette_alpha = (stamina.fatigue_vignette_alpha - dt * 0.8).max(0.0);
    }

    if mission.health <= 0.0 {
        mission.health = 0.0;
        *phase = GamePhase::GameOver;
    }
}

#[derive(SystemParam)]
struct CameraEffectsParams<'w, 's> {
    commands: Commands<'w, 's>,
    assets: Option<Res<'w, GameAssets>>,
    sprint_shake: Option<ResMut<'w, SprintCameraShake>>,
    exhausted_anim: Option<ResMut<'w, ExhaustedAnimation>>,
    active_world: Option<Res<'w, ActiveWorld>>,
}

fn player_look_and_move(
    time: Res<Time>,
    phase: Res<GamePhase>,
    paused: Option<Res<GamePaused>>,
    phone: Res<PhoneState>,
    controls: Res<PlayerControls>,
    settings: Option<Res<GraphicsSettings>>,
    mut tracker: ResMut<TouchTracker>,
    mut horror_focus: ResMut<HorrorCameraFocus>,
    mut stamina: ResMut<StaminaState>,
    mut intro_journey: ResMut<IntroJourney>,
    mut effects: CameraEffectsParams,
    mut player_q: Query<(&mut PlayerRoot, &mut Transform)>,
    mut cam_q: Query<(&mut Transform, &mut Projection, &mut PlayerCamera), (Without<PlayerRoot>,)>,
    colliders: Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
    doors: Query<&HingedDoor>,
    carried_cable_q: Query<(), With<CarriedCable>>,
) {
    if paused.as_ref().is_some_and(|p| p.0) {
        return;
    }
    let dt = time.delta_secs();
    let Ok((mut player, mut p_tf)) = player_q.single_mut() else {
        return;
    };
    let Ok((mut cam_tf, mut projection, mut camera)) = cam_q.single_mut() else {
        return;
    };

    let can_control =
        *phase == GamePhase::Playing && (!phone.is_open || phone.active_tab == PhoneTab::Camera);
    let focus_active = horror_focus.is_active();
    let focus_zoom_target = if focus_active {
        1.0
    } else if phone.is_open && phone.active_tab != PhoneTab::Camera {
        0.72
    } else {
        0.0
    };
    let zoom_blend = (1.0 - (-4.2 * dt).exp()).clamp(0.0, 1.0);
    camera.focus_zoom += (focus_zoom_target - camera.focus_zoom) * zoom_blend;
    let intro_walk_active = *phase == GamePhase::IntroSmsCutscene && !intro_journey.arrived;
    let look_blend = (1.0 - (-24.0 * dt).exp()).clamp(0.0, 1.0);
    if can_control && !focus_active {
        tracker.smoothed_look_delta = tracker
            .smoothed_look_delta
            .lerp(controls.look_delta, look_blend);
        let sens = settings.as_ref().map_or(1.0, |s| s.camera_sensitivity.multiplier());
        player.yaw -= tracker.smoothed_look_delta.x * 0.0024 * sens;
        player.pitch = (player.pitch - tracker.smoothed_look_delta.y * 0.0022 * sens)
            .clamp(-1.32, 1.32);
        player.sway_offset = player.sway_offset.lerp(
            Vec2::new(
                -tracker.smoothed_look_delta.x * 0.0008,
                tracker.smoothed_look_delta.y * 0.0008,
            ),
            (dt * 14.0).min(1.0),
        );
    } else if intro_walk_active {
        intro_journey.elapsed = (intro_journey.elapsed + dt).min(INTRO_WALK_DURATION);
        let progress = (intro_journey.elapsed / INTRO_WALK_DURATION).clamp(0.0, 1.0);
        p_tf.translation.x = 0.0;
        p_tf.translation.z = intro_walk_z(progress);
        resolve_horizontal_collisions(
            &mut p_tf.translation,
            PLAYER_COLLISION_RADIUS,
            &colliders,
            &doors,
        );

        let start_ease = smooth_progress(0.0, 0.08, progress);
        let finish_ease = 1.0 - smooth_progress(0.80, 1.0, progress);
        let speed_factor = start_ease * finish_ease;
        let look_weight = 1.0 - smooth_progress(0.76, 1.0, progress);
        let step_pitch_nod = -(player.walk_bob_timer * 2.0).cos() * 0.006 * speed_factor;
        player.yaw = ((intro_journey.elapsed * 0.52).sin() * 0.12
            + (intro_journey.elapsed * 0.23 + 1.1).sin() * 0.032)
            * look_weight;
        player.pitch = -0.035
            + (intro_journey.elapsed * 0.38).sin() * 0.015 * look_weight
            + step_pitch_nod;
        if progress >= 1.0 {
            intro_journey.arrived = true;
            player.yaw = 0.0;
            player.pitch = -0.02;
        }
    } else {
        player.sway_offset = player.sway_offset.lerp(Vec2::ZERO, (dt * 8.0).min(1.0));
    }

    p_tf.rotation = Quat::from_rotation_y(player.yaw);

    let mut move_input = if can_control {
        controls.movement.clamp_length_max(1.0)
    } else {
        Vec2::ZERO
    };
    if intro_walk_active {
        let progress = (intro_journey.elapsed / INTRO_WALK_DURATION).clamp(0.0, 1.0);
        let start_stop = smooth_progress(0.0, 0.08, progress);
        let finish_stop = 1.0 - smooth_progress(0.80, 1.0, progress);
        move_input = Vec2::new(0.0, -2.65 * start_stop * finish_stop);
    }

    let sprint_requested = can_control
        && controls.sprint_pressed
        && move_input.length_squared() > 0.01
        && !stamina.exhausted_locked;
    let sprinting = advance_stamina(&mut stamina, sprint_requested, dt);

    let speed = if sprinting {
        4.6 + (6.3 - 4.6) * stamina.current
    } else {
        3.0
    } * if sprinting && !carried_cable_q.is_empty() {
        0.82
    } else {
        1.0
    };
    let target_velocity = if intro_walk_active {
        move_input
    } else {
        move_input * speed
    };
    let acceleration = if move_input.length_squared() > 0.01 {
        11.5
    } else {
        8.5
    };
    let velocity_blend = (1.0 - (-acceleration * dt).exp()).clamp(0.0, 1.0);
    player.movement_velocity = player
        .movement_velocity
        .lerp(target_velocity, velocity_blend);

    if can_control && player.movement_velocity.length_squared() > 0.0025 {
        let local_velocity = Vec3::new(player.movement_velocity.x, 0.0, player.movement_velocity.y);
        let step = p_tf.rotation * local_velocity * dt;
        let radius = PLAYER_COLLISION_RADIUS;
        let next_x = Vec3::new(
            p_tf.translation.x + step.x,
            p_tf.translation.y,
            p_tf.translation.z,
        );
        if !collides_at(next_x, radius, &colliders, &doors) {
            p_tf.translation.x = next_x.x;
        }
        let next_z = Vec3::new(
            p_tf.translation.x,
            p_tf.translation.y,
            p_tf.translation.z + step.z,
        );
        if !collides_at(next_z, radius, &colliders, &doors) {
            p_tf.translation.z = next_z.z;
        }
    }

    let cur_world = effects.active_world.as_deref().copied().unwrap_or(ActiveWorld::Chapter1);
    let ground_y = compute_walkable_height(p_tf.translation.x, p_tf.translation.z, cur_world);
    if intro_walk_active {
        p_tf.translation.y = ground_y;
    } else {
        p_tf.translation.y += (ground_y - p_tf.translation.y) * (dt * 16.0).min(1.0);
    }

    let velocity_ratio = (player.movement_velocity.length() / 3.8).clamp(0.0, 1.0);
    let is_moving = velocity_ratio > 0.02;
    if is_moving {
        // Ritme langkah natural (~1.8 langkah/detik jalan, ~2.65 langkah/detik lari)
        let step_rate = if intro_walk_active {
            5.4 * (velocity_ratio / 0.68).clamp(0.35, 1.12)
        } else if sprinting {
            8.35
        } else {
            5.85
        };
        player.walk_bob_timer = (player.walk_bob_timer + dt * step_rate).rem_euclid(TAU * 8.0);
    }

    // Figure-8 head-bob halus tanpa patahan tajam `.abs()`
    let bob_y_amp = if sprinting { 0.026 } else { 0.016 } * velocity_ratio;
    let bob_x_amp = if sprinting { 0.015 } else { 0.009 } * velocity_ratio;
    let target_bob = if is_moving {
        Vec2::new(
            player.walk_bob_timer.sin() * bob_x_amp,
            -(player.walk_bob_timer * 2.0).cos() * bob_y_amp,
        )
    } else {
        Vec2::ZERO
    };
    let camera_blend = (1.0 - (-10.5 * dt).exp()).clamp(0.0, 1.0);
    player.camera_bob = player.camera_bob.lerp(target_bob, camera_blend);

    let step_sway_roll = if is_moving {
        let roll_amp = if sprinting { 0.0085 } else if intro_walk_active { 0.006 } else { 0.0035 };
        -player.walk_bob_timer.sin() * roll_amp * velocity_ratio
    } else {
        0.0
    };
    let target_roll =
        ((-player.movement_velocity.x / 3.8 * 0.024) + step_sway_roll).clamp(-0.028, 0.028);
    player.camera_roll += (target_roll - player.camera_roll) * camera_blend;
    cam_tf.translation = Vec3::new(player.camera_bob.x, 1.66 + player.camera_bob.y, 0.0);
    cam_tf.rotation =
        Quat::from_rotation_x(player.pitch) * Quat::from_rotation_z(player.camera_roll);

    if focus_active {
        if let Some(target_pos) = horror_focus.target_pos {
            let camera_world_position = p_tf.translation + p_tf.rotation * cam_tf.translation;
            if let Some((target_yaw, target_pitch)) =
                focus_angles(camera_world_position, target_pos)
            {
                let focus_blend = (1.0 - (-14.0 * dt).exp()).clamp(0.0, 1.0);
                let target_root_rotation = Quat::from_rotation_y(target_yaw);
                p_tf.rotation = p_tf.rotation.slerp(target_root_rotation, focus_blend);
                let root_forward = p_tf.rotation * -Vec3::Z;
                player.yaw = (-root_forward.x).atan2(-root_forward.z);

                cam_tf.rotation = cam_tf
                    .rotation
                    .slerp(Quat::from_rotation_x(target_pitch), focus_blend);
                let camera_forward = cam_tf.rotation * -Vec3::Z;
                player.pitch = camera_forward
                    .y
                    .atan2(Vec2::new(camera_forward.x, camera_forward.z).length());
                player.camera_roll *= 1.0 - focus_blend;

                let focus_elapsed =
                    (horror_focus.duration - horror_focus.remaining).clamp(0.0, 1.5);
                let shake_strength = 1.0 - focus_elapsed / 1.5;
                let shake_phase = time.elapsed_secs() * 37.0;
                cam_tf.translation.x += shake_phase.sin() * 0.008 * shake_strength;
                cam_tf.translation.y += (shake_phase * 1.31).cos() * 0.006 * shake_strength;
            }
        }
        horror_focus.remaining = (horror_focus.remaining - dt).max(0.0);
        if horror_focus.remaining == 0.0 {
            if let Some((target_pos, duration)) = horror_focus.queued_targets.pop_front() {
                horror_focus.target_pos = Some(target_pos);
                horror_focus.duration = duration;
                horror_focus.remaining = duration;
            } else {
                horror_focus.target_pos = None;
            }
        }
    }

    // SprintCameraShake (powered by `noiz` 0.6.0): ayunan handheld organik rendah-frekuensi
    // (menggantikan getaran kaku 11.5 Hz yang terasa aneh saat Bima berlari).
    if let Some(ref mut shake) = effects.sprint_shake {
        let target_intensity = if sprinting && is_moving {
            velocity_ratio
        } else {
            0.0
        };
        let shake_blend = (1.0 - (-7.5 * dt).exp()).clamp(0.0, 1.0);
        shake.intensity += (target_intensity - shake.intensity) * shake_blend;
        if shake.intensity > 0.002 {
            shake.timer += dt * 2.15;
            let nx = crate::noise_util::camera_noise_1d(shake.timer, 1.0);
            let ny = crate::noise_util::camera_noise_1d(shake.timer * 1.18, 2.0);
            let n_pitch = crate::noise_util::camera_noise_1d(shake.timer * 0.92, 3.0);
            let n_roll = crate::noise_util::camera_noise_1d(shake.timer * 0.85, 4.0);
            cam_tf.translation.x += nx * 0.0065 * shake.intensity;
            cam_tf.translation.y += ny * 0.0075 * shake.intensity;
            cam_tf.rotation = cam_tf.rotation
                * Quat::from_euler(
                    EulerRot::XYZ,
                    n_pitch * 0.0085 * shake.intensity,
                    0.0,
                    n_roll * 0.0095 * shake.intensity,
                );
        }
    }

    // ExhaustedAnimation: animasi terengah-engah & SFX napas saat napas habis hingga >= 25%
    let mut exhaust_fov_offset = 0.0_f32;
    if let Some(ref mut ex_anim) = effects.exhausted_anim {
        ex_anim.active = stamina.exhausted_locked;
        let target = if ex_anim.active { 1.0 } else { 0.0 };
        let ex_blend = (1.0 - (-6.5 * dt).exp()).clamp(0.0, 1.0);
        ex_anim.intensity += (target - ex_anim.intensity) * ex_blend;
        if ex_anim.intensity > 0.002 {
            ex_anim.timer = (ex_anim.timer + dt * 3.8).rem_euclid(TAU);
            let heave = ex_anim.timer.sin();
            cam_tf.translation.y += heave * 0.018 * ex_anim.intensity;
            cam_tf.rotation = cam_tf.rotation
                * Quat::from_rotation_x(heave * 0.024 * ex_anim.intensity);
            exhaust_fov_offset = heave * 1.8_f32.to_radians() * ex_anim.intensity;
        }
        if ex_anim.active && *phase == GamePhase::Playing {
            ex_anim.sfx_timer -= dt;
            if ex_anim.sfx_timer <= 0.0 {
                ex_anim.sfx_timer = 1.65;
                if let Some(ref assets_res) = effects.assets {
                    spawn_audio(
                        &mut effects.commands,
                        assets_res,
                        "breath_heavy",
                        AudioPlaybackOptions::once().with_volume(0.65),
                        None,
                    );
                }
            }
        } else {
            ex_anim.sfx_timer = 0.0;
        }
    }

    stamina.breath_phase = (stamina.breath_phase
        + dt * if stamina.exhausted {
            3.5
        } else if sprinting {
            2.8
        } else {
            1.35
        })
    .rem_euclid(TAU);
    let fatigue = 1.0 - stamina.current;
    let exhaust_sway = if stamina.exhausted && !stamina.exhausted_locked {
        stamina.breath_phase.sin() * 0.010
    } else {
        0.0
    };
    cam_tf.translation.y += exhaust_sway;
    horror_focus.trauma = (horror_focus.trauma - dt * 1.35).max(0.0);
    if horror_focus.trauma > 0.001 {
        let t_noise = time.elapsed_secs() * 14.5;
        let shake_amp = horror_focus.trauma * horror_focus.trauma * 0.048;
        let nx = crate::noise_util::camera_noise_1d(t_noise, 11.0);
        let ny = crate::noise_util::camera_noise_1d(t_noise * 1.13, 12.0);
        let rx = crate::noise_util::camera_noise_1d(t_noise * 1.27, 13.0);
        let ry = crate::noise_util::camera_noise_1d(t_noise * 0.94, 14.0);
        let rz = crate::noise_util::camera_noise_1d(t_noise * 1.41, 15.0);
        cam_tf.translation.x += nx * shake_amp;
        cam_tf.translation.y += ny * shake_amp;
        cam_tf.rotation = cam_tf.rotation
            * Quat::from_euler(
                EulerRot::XYZ,
                rx * shake_amp * 0.75,
                ry * shake_amp * 0.75,
                rz * shake_amp * 1.25,
            );
    }

    let fov_blend = (1.0 - (-6.5 * dt).exp()).clamp(0.0, 1.0);
    camera.sprint_fov_alpha += ((if sprinting { 1.0 } else { 0.0 }) - camera.sprint_fov_alpha) * fov_blend;
    let dynamic_base_fov = 70.0_f32.to_radians()
        + (75.5_f32.to_radians() - 70.0_f32.to_radians()) * camera.sprint_fov_alpha
        + exhaust_fov_offset;

    let breath_pulse = stamina.breath_phase.sin() * (0.0015 + fatigue * 0.0045);
    if let Projection::Perspective(perspective) = &mut *projection {
        let zoomed_fov =
            dynamic_base_fov + (60.0_f32.to_radians() - dynamic_base_fov) * camera.focus_zoom;
        perspective.fov = (zoomed_fov - fatigue * 0.028 + breath_pulse)
            .clamp(60.0_f32.to_radians() - 0.05, 83.0_f32.to_radians());
    }
}

fn focus_angles(camera_position: Vec3, target_position: Vec3) -> Option<(f32, f32)> {
    let direction = target_position - camera_position;
    if direction.length_squared() <= 0.0001 {
        return None;
    }
    let direction = direction.normalize();
    let yaw = (-direction.x).atan2(-direction.z);
    let horizontal_length = Vec2::new(direction.x, direction.z).length();
    let pitch = direction.y.atan2(horizontal_length);
    Some((yaw, pitch))
}

fn advance_stamina(stamina: &mut StaminaState, sprint_requested: bool, dt: f32) -> bool {
    let sprinting = sprint_requested
        && !stamina.exhausted
        && !stamina.exhausted_locked
        && stamina.current > 0.0;
    if sprinting {
        stamina.current = (stamina.current - dt * 0.24).max(0.0);
        stamina.recovery_delay = 1.2;
        if stamina.current <= f32::EPSILON {
            stamina.exhausted = true;
        }
    } else if !sprint_requested && !stamina.exhausted_locked {
        if stamina.recovery_delay > 0.0 {
            stamina.recovery_delay = (stamina.recovery_delay - dt).max(0.0);
        } else {
            stamina.current = (stamina.current + dt * 0.20).min(1.0);
            if stamina.exhausted && stamina.current >= 0.25 {
                stamina.exhausted = false;
            }
        }
    }

    sprinting
}

fn compute_walkable_height(x: f32, z: f32, world: ActiveWorld) -> f32 {
    if world == ActiveWorld::Chapter2 {
        return ch2_terrain_height_at(x, z);
    }
    if world != ActiveWorld::Chapter1 {
        return crate::world_extended::extended_world_walkable_height(x, z, world);
    }
    if x.abs() < 5.38 && z.abs() < 5.38 {
        return 0.14;
    }
    if (x.abs() < 2.8 && z >= 5.38 && z <= 7.5) || (x.abs() < 2.1 && z <= -5.38 && z >= -7.25) {
        return 0.12;
    }
    if let Some(hut_y) = remote_hut_walkable_height(x, z) {
        return hut_y;
    }
    terrain_height_at(x, z)
}

fn smooth_progress(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn intro_walk_z(progress: f32) -> f32 {
    let eased_progress = smooth_progress(0.0, 1.0, progress);
    INTRO_START_Z + (INTRO_END_Z - INTRO_START_Z) * eased_progress
}

fn collides_at(
    pos: Vec3,
    radius: f32,
    colliders: &Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
    doors: &Query<&HingedDoor>,
) -> bool {
    for door in doors {
        if door.is_open {
            continue;
        }
        match door.label {
            "Pintu Utama" => {
                if pos.x.abs() < 0.72 && (pos.z - 5.5).abs() < (0.18 + radius) {
                    return true;
                }
            }
            "Pintu Belakang" => {
                if pos.x.abs() < 0.72 && (pos.z + 5.5).abs() < (0.18 + radius) {
                    return true;
                }
            }
            "Pintu Kamar Tidur" => {
                if (pos.x - 1.6).abs() < (0.18 + radius)
                    && (pos.z - SIDE_DOOR_CENTER_Z).abs() < HOUSE_INTERIOR_DOOR_WIDTH * 0.5
                {
                    return true;
                }
            }
            "Pintu Ruang Arsip" => {
                if (pos.x - ARCHIVE_DOOR_CENTER_X).abs() < HOUSE_INTERIOR_DOOR_WIDTH * 0.5
                    && (pos.z - 0.6).abs() < (0.18 + radius)
                {
                    return true;
                }
            }
            "Pintu Dapur" => {
                if (pos.z - KITCHEN_DOOR_CENTER_Z).abs() < HOUSE_INTERIOR_DOOR_WIDTH * 0.5
                    && (pos.x - KITCHEN_PARTITION_X).abs() < (0.18 + radius)
                {
                    return true;
                }
            }
            _ => {}
        }
    }

    for (tf, col) in colliders {
        let dx = (pos.x - tf.translation.x).abs();
        let dz = (pos.z - tf.translation.z).abs();
        if dx < (col.half_extents.x + radius) && dz < (col.half_extents.z + radius) {
            return true;
        }
    }
    false
}

fn resolve_horizontal_collisions(
    pos: &mut Vec3,
    radius: f32,
    colliders: &Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
    doors: &Query<&HingedDoor>,
) {
    for (tf, col) in colliders {
        let diff_x = pos.x - tf.translation.x;
        let diff_z = pos.z - tf.translation.z;
        let limit_x = col.half_extents.x + radius;
        let limit_z = col.half_extents.z + radius;
        let pen_x = limit_x - diff_x.abs();
        let pen_z = limit_z - diff_z.abs();
        if pen_x > 0.0 && pen_z > 0.0 {
            if pen_x <= pen_z {
                let sign = if diff_x >= 0.0 { 1.0 } else { -1.0 };
                pos.x = tf.translation.x + sign * limit_x;
            } else {
                let sign = if diff_z >= 0.0 { 1.0 } else { -1.0 };
                pos.z = tf.translation.z + sign * limit_z;
            }
        }
    }

    for door in doors {
        if door.is_open {
            continue;
        }
        if door.label == "Pintu Utama" && pos.x.abs() < 0.72 {
            let diff_z = pos.z - 5.5;
            let limit_z = 0.18 + radius;
            if diff_z.abs() < limit_z {
                let sign = if diff_z >= 0.0 { 1.0 } else { -1.0 };
                pos.z = 5.5 + sign * limit_z;
            }
        }
    }
}

fn tag_bima_glb_rig_parts(
    mut commands: Commands,
    added_names: Query<(Entity, &Name), (Added<Name>, Without<BimaRigPart>)>,
    added_meshes: Query<Entity, (Added<Mesh3d>, Without<NotShadowCaster>)>,
    parents: Query<&ChildOf>,
    rig_roots: Query<(), Or<(With<BimaLowerBody>, With<RightFlashlightArm>, With<LeftPhoneArm>)>>,
) {
    for (entity, name) in &added_names {
        let part = match name.as_str() {
            "BimaTorso" => Some(BimaRigPart::Torso),
            "BimaRightLeg" => Some(BimaRigPart::RightLeg),
            "BimaLeftLeg" => Some(BimaRigPart::LeftLeg),
            "BimaRightArm" => Some(BimaRigPart::RightArm),
            "BimaLeftArm" => Some(BimaRigPart::LeftArm),
            _ => None,
        };
        if let Some(rig_part) = part {
            commands.entity(entity).insert(rig_part);
        }
    }

    for entity in &added_meshes {
        let mut cursor = entity;
        for _ in 0..8 {
            if let Ok(child_of) = parents.get(cursor) {
                let parent = child_of.parent();
                if rig_roots.contains(parent) {
                    commands.entity(entity).insert(NotShadowCaster);
                    break;
                }
                cursor = parent;
            } else {
                break;
            }
        }
    }
}

fn animate_bima_body_and_hands(
    time: Res<Time>,
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    mission: Res<MissionState>,
    cycle: Option<Res<crate::DayNightCycle>>,
    horror_focus: Res<HorrorCameraFocus>,
    mats: Res<GameMaterials>,
    player_q: Query<&PlayerRoot>,
    mut right_arm_q: Query<
        (
            &mut RightFlashlightArm,
            &mut Transform,
            &mut FlashlightInertia,
            &mut Visibility,
        ),
        (
            Without<LeftPhoneArm>,
            Without<BimaLowerBody>,
            Without<BimaRigPart>,
        ),
    >,
    mut left_arm_q: Query<
        (&mut LeftPhoneArm, &mut Transform),
        (
            Without<RightFlashlightArm>,
            Without<BimaLowerBody>,
            Without<BimaRigPart>,
        ),
    >,
    mut body_q: Query<
        &mut Transform,
        (
            With<BimaLowerBody>,
            Without<RightFlashlightArm>,
            Without<LeftPhoneArm>,
            Without<BimaRigPart>,
        ),
    >,
    mut rig_parts_q: Query<
        (&BimaRigPart, &mut Transform, &mut Visibility),
        (
            Without<RightFlashlightArm>,
            Without<LeftPhoneArm>,
            Without<BimaLowerBody>,
        ),
    >,
    mut beam_q: Query<&mut SpotLight, With<FlashlightBeam>>,
    mut lens_q: Query<&mut MeshMaterial3d<StandardMaterial>, With<FlashlightLensMesh>>,
    mut prev_daytime: Local<Option<bool>>,
) {
    let dt = time.delta_secs();
    let Ok(player) = player_q.single() else {
        return;
    };

    let walk_speed = player.movement_velocity.length();
    let walk_amp = (walk_speed / 3.8).clamp(0.0, 1.0);
    let bob_x = (player.walk_bob_timer).cos() * 0.012;
    let bob_y = (player.walk_bob_timer * 2.0).sin() * 0.010;

    let is_daytime = cycle.as_ref().map_or(mission.is_daytime, |c| c.is_daytime());
    let entered_night = *prev_daytime == Some(true) && !is_daytime;
    *prev_daytime = Some(is_daytime);

    let mut flashlight_active = false;
    if let Ok((mut arm, mut r_tf, mut inertia, mut r_vis)) = right_arm_q.single_mut() {
        if (horror_focus.is_active() || entered_night) && !arm.is_on {
            arm.is_on = true;
            for mut beam in &mut beam_q {
                beam.intensity = 950_000.0;
            }
            for mut lens in &mut lens_q {
                lens.0 = mats.flashlight_lens_on.clone();
            }
        }
        flashlight_active = arm.is_on;

        // Animasi mulus tangan kanan maju ke depan saat menyorot senter
        let target_raise = if arm.is_on { 1.0 } else { 0.0 };
        arm.raise_alpha += (target_raise - arm.raise_alpha) * (dt * 9.5).min(1.0);
        let smooth_raise = arm.raise_alpha * arm.raise_alpha * (3.0 - 2.0 * arm.raise_alpha);

        let lowered_pos = Vec3::new(0.28 + bob_x, -0.44 + bob_y, -0.20);
        let aimed_pos = Vec3::new(
            0.23 + bob_x + player.sway_offset.x,
            -0.23 + bob_y + player.sway_offset.y,
            -0.42,
        );
        let target_pos = lowered_pos.lerp(aimed_pos, smooth_raise);
        r_tf.translation = r_tf.translation.lerp(target_pos, (dt * 14.0).min(1.0));

        let camera_world_rotation = Quat::from_rotation_y(player.yaw)
            * Quat::from_rotation_x(player.pitch)
            * Quat::from_rotation_z(player.camera_roll);
        let raise_pitch = (1.0 - smooth_raise) * -0.42;
        let hand_sway = Quat::from_euler(
            EulerRot::YXZ,
            player.sway_offset.x * 1.8,
            player.sway_offset.y * 1.8 + raise_pitch,
            -0.06 + bob_x * 2.5,
        );
        let target_world_rotation = if horror_focus.is_active() {
            camera_world_rotation
        } else {
            camera_world_rotation * hand_sway
        };
        let inertia_speed = if horror_focus.is_active() { 16.0 } else { 8.0 };
        let inertia_blend = (1.0 - (-inertia_speed * dt).exp()).clamp(0.0, 1.0);
        inertia.world_rotation = inertia
            .world_rotation
            .slerp(target_world_rotation, inertia_blend);
        r_tf.rotation = camera_world_rotation.inverse() * inertia.world_rotation;

        if arm.is_on && horror_focus.trauma > 0.35 {
            for mut beam in &mut beam_q {
                beam.intensity = 1_250_000.0;
            }
        } else if arm.is_on {
            for mut beam in &mut beam_q {
                beam.intensity = 950_000.0;
            }
        }
        *r_vis = if arm.is_on || arm.raise_alpha > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    // Animasi tubuh Bima (kaki melangkah, lengan mengayun, badan ikut naik-turun saat berjalan)
    let stride = (player.walk_bob_timer).sin() * 0.36 * walk_amp;
    let arm_swing = (player.walk_bob_timer).sin() * 0.24 * walk_amp;
    let breath = (time.elapsed_secs() * 1.65).sin() * 0.008;
    let body_bounce = (player.walk_bob_timer * 2.0).sin().abs() * 0.022 * walk_amp;

    if let Ok(mut body_tf) = body_q.single_mut() {
        body_tf.translation.y = 0.73 + body_bounce + breath * 0.4;
        body_tf.rotation = Quat::from_euler(EulerRot::YXZ, stride * 0.08, 0.0, -stride * 0.03);
    }

    let rig_lerp = (dt * 12.0).min(1.0);
    for (part, mut tf, mut vis) in &mut rig_parts_q {
        match part {
            BimaRigPart::Torso => {
                let target = Quat::from_euler(EulerRot::YXZ, stride * 0.10, breath, stride * 0.03);
                tf.rotation = tf.rotation.slerp(target, rig_lerp);
            }
            BimaRigPart::RightLeg => {
                let target = Quat::from_rotation_x(stride);
                tf.rotation = tf.rotation.slerp(target, rig_lerp);
            }
            BimaRigPart::LeftLeg => {
                let target = Quat::from_rotation_x(-stride);
                tf.rotation = tf.rotation.slerp(target, rig_lerp);
            }
            BimaRigPart::RightArm => {
                *vis = if flashlight_active {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                let target = Quat::from_rotation_x(-arm_swing);
                tf.rotation = tf.rotation.slerp(target, rig_lerp);
            }
            BimaRigPart::LeftArm => {
                *vis = if phase.is_in_gameplay() && phone.is_open {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                let target = Quat::from_rotation_x(arm_swing);
                tf.rotation = tf.rotation.slerp(target, rig_lerp);
            }
        }
    }

    if let Ok((mut l_arm, mut l_tf)) = left_arm_q.single_mut() {
        let want_raised = phase.is_in_gameplay() && phone.is_open;
        let in_camera_mode = phone.is_open && phone.active_tab == PhoneTab::Camera;
        let target_alpha = if want_raised { 1.0 } else { 0.0 };
        l_arm.raise_alpha += (target_alpha - l_arm.raise_alpha) * (dt * 9.5).min(1.0);

        let lowered_pos = Vec3::new(-0.28 + bob_x, -0.46 + bob_y, -0.22);
        let lowered_rot = Quat::from_euler(EulerRot::YXZ, 0.25, -0.45, 0.15);

        let raised_pos = if in_camera_mode {
            Vec3::new(-0.18 + bob_x * 0.3, -0.22 + bob_y * 0.3, -0.28)
        } else {
            Vec3::new(
                -0.08 + bob_x * 0.3 + player.sway_offset.x * 0.4,
                -0.055 + bob_y * 0.3 + player.sway_offset.y * 0.4,
                -0.22,
            )
        };
        let raised_rot = if in_camera_mode {
            Quat::from_euler(EulerRot::YXZ, 0.0, 0.85, 0.04)
        } else {
            Quat::from_euler(EulerRot::YXZ, -0.10, 1.28, 0.04)
        };

        l_tf.translation = lowered_pos.lerp(raised_pos, l_arm.raise_alpha);
        l_tf.rotation = lowered_rot.slerp(raised_rot, l_arm.raise_alpha);
    }
}

fn play_sfx(commands: &mut Commands, assets: &GameAssets, cue: &'static str) {
    if let Some(entity) = spawn_audio(commands, assets, cue, AudioPlaybackOptions::once(), None) {
        commands.entity(entity).insert(crate::TransientGameplayAudio);
    }
}

fn play_loop(commands: &mut Commands, assets: &GameAssets, cue: &'static str, position: Vec3) {
    if let Some(entity) = spawn_audio(
        commands,
        assets,
        cue,
        AudioPlaybackOptions::looping()
            .with_spatial(true)
            .with_volume(0.76),
        Some(Transform::from_translation(position)),
    ) {
        commands.entity(entity).insert((
            SpatialAudioEmitter {
                base_volume: 0.76,
                reference_distance: 5.0,
            },
            crate::TransientGameplayAudio,
            crate::WorldCh1Entity,
        ));
    }
}

pub(crate) fn update_contextual_target(
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    mission: Res<MissionState>,
    cable_network: Res<PowerCableNetwork>,
    mut contextual: ResMut<ContextualTarget>,
    queries: WorldInteractionQueries,
) {
    contextual.label = None;
    if *phase != GamePhase::Playing || phone.is_open {
        return;
    }
    let Ok((_, p_tf, player, carried_cable)) = queries.player.single() else {
        return;
    };
    let forward = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0) * -Vec3::Z;
    let eye = p_tf.translation + Vec3::Y * 1.48;
    let max_dist = 2.5_f32;
    let min_dot = 0.88_f32;
    let mut best: Option<(&'static str, f32)> = None;

    let mut consider = |pos: Vec3, label: &'static str, radius_bonus: f32| {
        let to_obj = pos - eye;
        let dist = to_obj.length();
        if dist <= max_dist + radius_bonus && to_obj.normalize_or_zero().dot(forward) >= min_dot {
            if best.map_or(true, |(_, best_d)| dist < best_d) {
                best = Some((label, dist));
            }
        }
    };

    if let Ok(tf) = queries.save_point.single() {
        let to_s = tf.translation - eye;
        let d_s = to_s.length();
        if d_s < 1.95 && to_s.normalize_or_zero().dot(forward) > 0.80 {
            consider(tf.translation, "Save", 0.0);
        }
    }
    if let Ok(tf) = queries.bed.single() {
        consider(tf.translation, "Tidur", 0.2);
    }
    for (_sw, tf) in &queries.house_switches {
        consider(tf.translation, "Saklar Lampu", 0.0);
    }
    for (_post, tf) in &queries.boundary_posts {
        consider(tf.translation + Vec3::Y * 0.4, "Periksa Patok", 0.3);
    }
    for (tf, radio, logbook, tape, note) in &queries.archive_items {
        let lbl = if radio.is_some() {
            "Radio HT"
        } else if logbook.is_some() {
            "Buku Log"
        } else if tape.is_some() {
            "Putar Kaset"
        } else if note.is_some() {
            "Baca Catatan"
        } else {
            "Interaksi"
        };
        consider(tf.translation, lbl, 0.0);
    }
    if let Ok(tf) = queries.kitchen_window.single() {
        consider(tf.translation, "Periksa Jendela", 0.1);
    }
    for (door, tf) in &queries.doors {
        let center = tf.translation + Vec3::Y * 1.1 + (tf.rotation * Vec3::X) * 0.6;
        let lbl = if door.is_open { "Tutup Pintu" } else { "Buka Pintu" };
        consider(center, lbl, 0.1);
    }
    for (_panel, tf) in &queries.cabin_panels {
        consider(tf.translation + Vec3::Y * 0.1, "Pasang Kabel", 0.2);
    }
    if carried_cable.is_none() && cable_network.unlocked {
        for (pickup, tf) in &queries.cable_pickups {
            if cable_network.cables.get(pickup.0 as usize) == Some(&CableStatus::Available) {
                consider(tf.translation + Vec3::Y * 0.18, "Ambil Kabel", 0.2);
            }
        }
    }
    for (forage, tf, _) in &queries.forage_pickups {
        if !forage.collected {
            let lbl = match forage.label {
                "Jamur Hutan (Aman)" => "Ambil Jamur Hutan",
                "Jamur Merah Liar" => "Ambil Jamur Merah Liar",
                "Berry Hutan Segar" => "Ambil Berry Hutan",
                _ => "Ambil Berry Gelap Liar",
            };
            consider(tf.translation + Vec3::Y * 0.12, lbl, 0.1);
        }
    }
    for (sup, tf, _) in &queries.posko_supplies {
        if !sup.collected {
            let lbl = if sup.is_medkit { "Ambil Kotak P3K" } else { "Ambil Ransum Posko" };
            consider(tf.translation, lbl, 0.0);
        }
    }
    for (jc, tf, _) in &queries.fuel_jerrycans {
        if !jc.collected {
            consider(tf.translation + Vec3::Y * 0.15, "Ambil Jeriken Solar", 0.2);
        }
    }
    for (fault, tf) in &queries.power_line_faults {
        if !fault.repaired {
            consider(tf.translation, "Perbaiki Kabel", 0.2);
        }
    }
    if let Ok(tf) = queries.generator.single() {
        let lbl = if mission.is_daytime {
            "Cek Genset"
        } else if !mission.generator_running {
            "Nyalakan"
        } else {
            "Genset"
        };
        consider(tf.translation + Vec3::Y * 0.5, lbl, 0.3);
    }

    contextual.label = best.map(|(lbl, _)| lbl);
}


fn handle_back_door_lock_toggle(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<GamePhase>,
    game_assets: Res<GameAssets>,
    mut mission: ResMut<MissionState>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    mut doors: Query<(&mut HingedDoor, &Transform)>,
) {
    if *phase != GamePhase::Playing || !keys.just_pressed(KeyCode::KeyL) {
        return;
    }
    let Ok(cam_tf) = cam_q.single() else {
        return;
    };
    let eye = cam_tf.translation();
    for (mut door, d_tf) in &mut doors {
        if door.label != "Pintu Belakang" {
            continue;
        }
        let door_center = d_tf.translation + Vec3::Y * 1.1;
        if (door_center - eye).length() < 3.0 {
            mission.back_door_locked = !mission.back_door_locked;
            if mission.back_door_locked {
                door.is_open = false;
                mission.status_hint =
                    "Pintu Belakang DIKUNCI rapat. Aman untuk bertahan di dalam pos.".to_string();
            } else {
                mission.status_hint = "Kunci Pintu Belakang dibuka.".to_string();
            }
            play_sfx(&mut commands, &game_assets, "door_creak");
            return;
        }
    }
}

fn handle_world_interactions(
    mut commands: Commands,
    game_assets: Res<GameAssets>,
    mut controls: ResMut<PlayerControls>,
    phase: Res<GamePhase>,
    phone: Res<PhoneState>,
    mats: Res<GameMaterials>,
    mut mission: ResMut<MissionState>,
    mut doc_overlay: ResMut<crate::DocumentOverlayState>,
    mut ckpt_override: ResMut<crate::CheckpointSpawnOverride>,
    mut inv: ResMut<InventoryState>,
    mut stamina: ResMut<StaminaState>,
    mut cycle: Option<ResMut<DayNightCycle>>,
    mut cable_network: ResMut<PowerCableNetwork>,
    mut horror_appearances: ResMut<HorrorAppearanceQueue>,
    mut queries: WorldInteractionQueries,
) {
    if *phase != GamePhase::Playing {
        return;
    }

    if mission.generator_reply_received
        && mission.boundary_patrol_complete()
        && !cable_network.unlocked
    {
        cable_network.unlock();
        mission.status_hint =
            "Patroli selesai dan laporan terkirim. Ambil Kabel Daya di dekat genset.".to_string();
    }

    if controls.flashlight_just_pressed || controls.flashlight_slot_toggled {
        controls.flashlight_slot_toggled = false;
        if let Ok(mut arm) = queries.flashlight_arm.single_mut() {
            arm.is_on = !arm.is_on;
            if let Ok(mut beam) = queries.flashlight_beam.single_mut() {
                beam.intensity = if arm.is_on { 950_000.0 } else { 0.0 };
            }
            if let Ok(mut lens) = queries.flashlight_lens.single_mut() {
                lens.0 = if arm.is_on {
                    mats.flashlight_lens_on.clone()
                } else {
                    mats.flashlight_lens_off.clone()
                };
            }
        }
    }

    if phone.is_open || !controls.interact_just_pressed {
        return;
    }

    let Ok((player_entity, p_tf, player, carried_cable)) = queries.player.single() else {
        return;
    };
    let forward = Quat::from_rotation_y(player.yaw) * -Vec3::Z;
    let look_dir = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0) * -Vec3::Z;
    let eye = p_tf.translation + Vec3::Y * 1.48;

    // Prioritaskan cek Jendela Kamar/Dapur agar tidak tertimpa tombol Save di nakas sampingnya
    if let Ok(window_tf) = queries.kitchen_window.single() {
        let to_window = window_tf.translation - eye;
        if to_window.length() < 2.6 && to_window.normalize_or_zero().dot(look_dir) > 0.68 {
            if !mission.kitchen_knocks_completed {
                mission.status_hint =
                    "Jendela menghadap hutan. Tunggu sampai tiga ketukan berhenti."
                        .to_string();
            } else if !mission.archive_investigation_complete() {
                mission.status_hint =
                    "Selesaikan pemeriksaan Buku Log, Kaset, dan Catatan Larangan terlebih dahulu."
                        .to_string();
            } else {
                mission.kitchen_window_checked = true;
                mission.kitchen_horror_finished = false;
                mission.horror_tension = 1.0;
                mission.status_hint =
                    "Di balik kaca, sosok mengintip dari balik pohon hutan...".to_string();
                horror_appearances.request(
                    window_tf.translation,
                    Some(Vec3::NEG_Z),
                    HorrorTrigger::KitchenWindow,
                );
            }
            return;
        }
    }

    if let Ok(save_tf) = queries.save_point.single() {
        let to_save = save_tf.translation - eye;
        if to_save.length() < 1.95 && to_save.normalize_or_zero().dot(look_dir) > 0.80 {
            mission.save_count = mission.save_count.saturating_add(1);
            ckpt_override.manual_save_requested = true;
            play_sfx(&mut commands, &game_assets, "door_creak");
            mission.status_hint = format!(
                "Checkpoint tersimpan (#{}) di kamar Pos Sektor IV.",
                mission.save_count
            );
            return;
        }
    }

    if let Ok(bed_tf) = queries.bed.single() {
        let to_bed = bed_tf.translation - eye;
        if to_bed.length() < 2.6 && to_bed.normalize_or_zero().dot(forward) > 0.30 {
            let current_day = cycle.as_ref().map_or(1, |c| c.day_number);
            if mission.is_daytime && current_day == 1 && !mission.day_quests_complete() {
                mission.status_hint =
                    "Selesaikan tugas hari pertama dulu (cek 4 patok, laporkan kerusakan hutan, dan lapor shift selesai lewat HP) sebelum tidur."
                        .to_string();
                return;
            }
            if current_day == 1 && !mission.is_daytime && !mission.day1_night_complete() {
                mission.status_hint =
                    "Selesaikan tugas malam Hari 1 (Genset, Lampu, HT, 3 Kabel Gubuk, Arsip & Jendela Dapur) sebelum tidur."
                        .to_string();
                return;
            }
            if current_day == 2 && !mission.day2_quests_complete() {
                mission.status_hint =
                    "Selesaikan misi Hari 2 (Cek Ulang Patok 3, Ambil Logistik Pos, & Baca Arsip Pak Darma) sebelum tidur ke Hari 3."
                        .to_string();
                return;
            }
            mission.has_slept_tonight = true;
            stamina.exhausted_locked = false;
            stamina.exhausted = false;
            stamina.current = 1.0;
            stamina.fatigue_vignette_alpha = 0.0;
            mission.health = (mission.health + 45.0).min(100.0);
            if let Some(ref mut day_cycle) = cycle {
                let prev_day = day_cycle.day_number;
                day_cycle.sleep_to_next_phase();
                if day_cycle.is_daytime() {
                    mission.has_slept_tonight = false;
                }
                if day_cycle.day_number > prev_day {
                    inv.add_item(InvItemKind::Ration, 1);
                }
                mission.is_daytime = day_cycle.is_daytime();
                mission.chapter_time_minutes = ((day_cycle.hour_of_day * 60.0).round() as u16) % 1440;
                mission.status_hint = format!(
                    "Bima beristirahat. Waktu berganti ke {} ({}).",
                    day_cycle.phase_banner(),
                    day_cycle.clock_label()
                );
            } else {
                mission.is_daytime = !mission.is_daytime;
                mission.chapter_time_minutes = if mission.is_daytime { 420 } else { 1110 };
                mission.status_hint = if mission.is_daytime {
                    "Bima beristirahat. Siklus waktu berganti ke Siang (07:00).".to_string()
                } else {
                    "Bima beristirahat. Siklus waktu berganti ke Malam (18:30).".to_string()
                };
            }
            play_sfx(&mut commands, &game_assets, "door_creak");
            return;
        }
    }

    let mut closest_boundary: Option<(usize, f32)> = None;
    for (index, (_, post_tf)) in queries.boundary_posts.iter().enumerate() {
        let to_post = post_tf.translation - eye;
        let distance = to_post.length();
        if distance < 3.2
            && to_post.normalize().dot(forward) > 0.3
            && closest_boundary.map_or(true, |(_, best)| distance < best)
        {
            closest_boundary = Some((index, distance));
        }
    }
    if let Some((query_index, _)) = closest_boundary {
        if let Some((post, _)) = queries.boundary_posts.iter().nth(query_index) {
            let is_day1 = cycle.as_ref().is_none_or(|c| c.day_number == 1);
            if !is_day1 && !mission.is_daytime && mission.objective() != ChapterObjective::PatrolBoundaries {
                mission.status_hint = if mission.radio_instructions_received {
                    "Selesaikan laporan foto genset sebelum memulai patroli patok batas."
                        .to_string()
                } else {
                    "Periksa Radio HT di ruang arsip setelah genset dan lampu rumah menyala."
                        .to_string()
                };
                return;
            }
            let cur_day = cycle.as_ref().map_or(1, |c| c.day_number);
            if cur_day == 2 && post.0 == 2 && !mission.day2_patok_rechecked {
                mission.day2_patok_rechecked = true;
                mission.status_hint =
                    "Patok 3 dirusak ulang oleh pembalak! Jejak mereka mengarah ke Gerbang Hutan Larangan di belakang pos (searah genset)."
                        .to_string();
                return;
            }
            let Some(inspected) = mission.boundary_posts_inspected.get_mut(post.0) else {
                return;
            };
            if *inspected {
                mission.status_hint = format!(
                    "Patok {} sudah diperiksa. Arah patroli berikutnya: {}.",
                    post.0 + 1,
                    mission.next_boundary_direction()
                );
                return;
            }

            *inspected = true;
            mission.horror_tension = (mission.horror_tension + 0.07).min(0.9);
            mission.status_hint = match post.0 {
                0 => "Patok BATAS HUTAN LINDUNG - SEKTOR 4 (Utara): aman, tidak bergeser."
                    .to_string(),
                1 => "Patok BATAS HUTAN LINDUNG - SEKTOR 4 (Timur): aman, tidak bergeser."
                    .to_string(),
                2 => {
                    mission.logging_evidence_found = true;
                    "Patok Selatan: tunggul bergergaji, gelondongan, dan serbuk gergaji masih baru. Dokumentasikan lalu laporkan lewat HP."
                        .to_string()
                }
                3 => "Patok Barat: ditemukan jejak kaki telanjang berlumpur, kemenyan, dan bunga yang masih baru."
                    .to_string(),
                _ => "Patok batas diperiksa.".to_string(),
            };
            if post.0 == 3 && !mission.is_daytime {
                horror_appearances.request(p_tf.translation, None, HorrorTrigger::BoundaryOffering);
            }
            return;
        }
    }

    let mut closest_archive_item: Option<(usize, f32, f32)> = None;
    for (index, (item_tf, ..)) in queries.archive_items.iter().enumerate() {
        let to_item = item_tf.translation - eye;
        let distance = to_item.length();
        let aim_dot = to_item.normalize().dot(forward);
        if distance < 2.25
            && aim_dot > 0.72
            && closest_archive_item.map_or(true, |(_, best_dot, best_distance)| {
                aim_dot > best_dot + 0.001
                    || ((aim_dot - best_dot).abs() <= 0.001 && distance < best_distance)
            })
        {
            closest_archive_item = Some((index, aim_dot, distance));
        }
    }
    if let Some((index, _, _)) = closest_archive_item {
        if let Some((_, radio, logbook, tape, note)) = queries.archive_items.iter().nth(index) {
            if radio.is_some() {
                if !mission.generator_running || !mission.house_lights_on {
                    mission.status_hint =
                        "Radio HT belum aktif. Nyalakan genset dan saklar lampu rumah terlebih dahulu."
                            .to_string();
                } else if mission.radio_instructions_received {
                    mission.status_hint =
                        "Radio HT: Pos Pusat meminta patroli empat patok batas dan pemeriksaan jalur listrik."
                            .to_string();
                } else {
                    mission.radio_instructions_received = true;
                    mission.horror_tension = (mission.horror_tension + 0.05).min(0.8);
                    mission.status_hint =
                        "Radio HT Pos Pusat: periksa empat patok batas hutan lindung, dokumentasikan pembalakan liar, lalu laporkan melalui HP."
                            .to_string();
                }
            } else if logbook.is_some() {
                if mission.powered_hut_count() >= 3 {
                    mission.returned_to_post = true;
                }
                if !mission.returned_to_post {
                    mission.status_hint =
                        "Selesaikan patroli dan sambungkan listrik tiga gubuk sebelum memeriksa arsip."
                            .to_string();
                } else if mission.inspected_logbook {
                    mission.status_hint =
                        "Buku Log Pak Darma: Pos Sektor 4 berdiri tepat di atas batas antara wilayah manusia dan kawasan larangan hutan."
                            .to_string();
                } else {
                    mission.inspected_logbook = true;
                    mission.horror_tension = (mission.horror_tension + 0.14).min(0.95);
                    mission.status_hint =
                        "Buku Log Pak Darma: Pos Sektor 4 berdiri tepat di atas \"batas\" antara wilayah manusia dan kawasan larangan hutan."
                            .to_string();
                    doc_overlay.open_document(
                        "BUKU LOG PAK DARMA",
                        "Ruang Arsip • Pos Sektor IV",
                        "\"Catatan Pengawasan Sektor IV:\nPos ini dibangun tepat di atas garis batas antara wilayah manusia dan Hutan Larangan (Wono Peteng).\n\nTiga minggu terakhir, patok batas barat sering bergeser sendiri dan pembalak mulai masuk ke Patok 3. Bila listrik padam selepas tengah malam, kunci Pintu Belakang ([L]) dan jangan pernah membuka jendela.\"",
                        false,
                    );
                }
            } else if tape.is_some() {
                if !mission.returned_to_post || !mission.inspected_logbook {
                    mission.status_hint =
                        "Baca Buku Log Pak Darma terlebih dahulu setelah kembali ke Pos."
                            .to_string();
                } else if mission.archive_tape_played {
                    mission.status_hint =
                        "Kaset memutar rekaman napas dan langkah tergesa Pak Darma dari arah pintu belakang."
                            .to_string();
                } else {
                    mission.archive_tape_played = true;
                    mission.horror_tension = (mission.horror_tension + 0.08).min(1.0);
                    mission.status_hint =
                        "Kaset diputar: suara Pak Darma berbisik, \"Ada yang berdiri di luar. Jangan buka pintu belakang.\""
                            .to_string();
                    doc_overlay.open_document(
                        "KASET REKAMAN PAK DARMA",
                        "▶ MEMUTAR REKAMAN • TAPE-04 (00:17 WIB)",
                        "[Suara statis pita kaset... napas tergesa...]\n\n\"...Bim—atau siapa pun yang menggantikan saya... kalau kamu dengar ini, jam 12 malam jangan pernah buka pintu belakang. Ada yang berdiri di luar, menirukan suara orang yang kita kenal...\"\n\n[Terdengar tiga ketukan pelan di kaca, lalu pita berhenti.]",
                        true,
                    );
                }
            } else if note.is_some() {
                if mission.powered_hut_count() >= 3 {
                    mission.returned_to_post = true;
                }
                if !mission.returned_to_post
                    || !mission.inspected_logbook
                    || !mission.archive_tape_played
                {
                    mission.status_hint =
                        "Periksa Buku Log dan putar Kaset Rekaman sebelum membaca catatan larangan."
                            .to_string();
                } else if !mission.warning_note_read {
                    mission.warning_note_read = true;
                    if !mission.is_after_midnight() {
                        mission.chapter_time_minutes = 2;
                        if let Some(ref mut day_cycle) = cycle {
                            if !day_cycle.is_daytime() && day_cycle.hour_of_day >= 18.0 {
                                day_cycle.hour_of_day = 0.04;
                            }
                        }
                    }
                    mission.kitchen_knocks_started = true;
                    mission.kitchen_knock_count = 0;
                    mission.kitchen_knock_timer = 0.0;
                    mission.horror_tension = 1.0;
                    mission.kitchen_horror_finished = false;
                    mission.status_hint =
                        "Catatan: \"Jangan buka pintu belakang setelah pukul 12 malam, dan jangan pernah menjawab ketukan jendela.\""
                            .to_string();
                    doc_overlay.open_document(
                        "CATATAN LARANGAN POS SEKTOR IV",
                        "Tertempel di Dinding Ruang Arsip",
                        "ATURAN WAJIB SHIFT MALAM:\n1. Pastikan Pintu Belakang DIKUNCI ([L]) sebelum pukul 00:00 WIB.\n2. Jangan pernah menjawab suara yang memanggil namamu dari balik pohon.\n3. Jangan pernah membalas ketukan di jendela dapur setelah tengah malam.",
                        false,
                    );
                } else {
                    mission.status_hint =
                        "Tunggu tiga ketukan dari jendela dapur, lalu periksa jendela itu."
                            .to_string();
                }
            }
            return;
        }
    }

    if let Ok(window_tf) = queries.kitchen_window.single() {
        let to_window = window_tf.translation - eye;
        if to_window.length() < 2.6 && to_window.normalize().dot(forward) > 0.25 {
            if !mission.kitchen_knocks_completed {
                mission.status_hint =
                    "Jendela dapur menghadap hutan. Tunggu sampai tiga ketukan berhenti."
                        .to_string();
            } else if !mission.archive_investigation_complete() {
                mission.status_hint =
                    "Selesaikan pemeriksaan Buku Log, Kaset, dan Catatan Larangan terlebih dahulu."
                        .to_string();
            } else {
                mission.kitchen_window_checked = true;
                mission.kitchen_horror_finished = false;
                mission.horror_tension = 1.0;
                mission.status_hint =
                    "Di balik kaca, sosok mengintip dari balik pohon hutan...".to_string();
                horror_appearances.request(
                    window_tf.translation,
                    Some(Vec3::NEG_Z),
                    HorrorTrigger::KitchenWindow,
                );
            }
            return;
        }
    }

    let mut best_door: Option<(usize, f32)> = None;
    for (i, (_door, d_tf)) in queries.doors.iter().enumerate() {
        let door_center = d_tf.translation + Vec3::Y * 1.1 + (d_tf.rotation * Vec3::X) * 0.6;
        let to_door = door_center - eye;
        let dist = to_door.length();
        if dist < 2.6 && to_door.normalize_or_zero().dot(forward) > 0.35 {
            if best_door.map_or(true, |(_, d)| dist < d) {
                best_door = Some((i, dist));
            }
        }
    }

    if let Some((idx, _)) = best_door {
        if let Some((mut door, _)) = queries.doors.iter_mut().nth(idx) {
            if door.label == "Pintu Belakang" && mission.back_door_locked && !door.is_open {
                play_sfx(&mut commands, &game_assets, "door_creak");
                mission.status_hint =
                    "Pintu Belakang terkunci. Tekan [L] untuk membuka kunci.".to_string();
                return;
            }
            door.is_open = !door.is_open;
            play_sfx(&mut commands, &game_assets, "door_creak");
            mission.status_hint = if door.is_open {
                format!("{} dibuka.", door.label)
            } else {
                format!("{} ditutup.", door.label)
            };
            return;
        }
    }

    let mut closest_switch: Option<(usize, f32)> = None;
    for (index, (_switch, switch_tf)) in queries.house_switches.iter().enumerate() {
        let to_switch = switch_tf.translation - eye;
        let distance = to_switch.length();
        if distance < 2.2
            && to_switch.normalize_or_zero().dot(forward) > 0.55
            && closest_switch.map_or(true, |(_, best)| distance < best)
        {
            closest_switch = Some((index, distance));
        }
    }
    if let Some((index, _)) = closest_switch {
        if let Some((switch, _)) = queries.house_switches.iter().nth(index) {
            if !mission.generator_running {
                mission.status_hint = format!(
                    "{}: aliran listrik pos masih mati. Nyalakan genset terlebih dahulu.",
                    switch.label
                );
                return;
            }
            mission.house_lights_on = !mission.house_lights_on;
            mission.status_hint = if mission.house_lights_on {
                format!("{} ditekan. Lampu rumah dinyalakan.", switch.label)
            } else {
                format!("{} ditekan. Lampu rumah dimatikan.", switch.label)
            };
            play_sfx(&mut commands, &game_assets, "door_creak");
            for mut bulb in &mut queries.house_bulbs {
                bulb.0 = if mission.house_lights_on {
                    mats.flashlight_lens_on.clone()
                } else {
                    mats.flashlight_lens_off.clone()
                };
            }
            return;
        }
    }

    let mut best_panel: Option<(usize, f32)> = None;
    for (index, (_panel, panel_tf)) in queries.cabin_panels.iter().enumerate() {
        let to_panel = panel_tf.translation + Vec3::Y * 0.1 - eye;
        let distance = to_panel.length();
        if distance < 2.8 && to_panel.normalize().dot(forward) > 0.35 {
            if best_panel.map_or(true, |(_, best_distance)| distance < best_distance) {
                best_panel = Some((index, distance));
            }
        }
    }

    if let Some((index, _)) = best_panel {
        if let Some((mut panel, _)) = queries.cabin_panels.iter_mut().nth(index) {
            if panel.powered {
                mission.status_hint = format!("{} sudah mendapat aliran listrik.", panel.name);
                return;
            }
            let Some(carried_cable) = carried_cable else {
                mission.status_hint = format!(
                    "{}: ambil Kabel Daya dari dekat genset terlebih dahulu.",
                    panel.name
                );
                return;
            };
            if !cable_network.connect(carried_cable.cable_id, panel.id) {
                mission.status_hint =
                    "Kabel tidak dapat dipasang. Ambil ujung kabel yang tersedia.".to_string();
                return;
            }
            commands.entity(player_entity).remove::<CarriedCable>();
            panel.powered = true;
            if let Some(powered) = mission.powered_huts.get_mut(panel.id as usize) {
                *powered = true;
            }
            for (indicator, mut material) in &mut queries.cabin_indicators {
                if indicator.0 == panel.id {
                    material.0 = mats.indicator_on.clone();
                }
            }
            for (light, mut point_light, surge) in &mut queries.cabin_lights {
                if light.0 == panel.id {
                    point_light.intensity = 620.0;
                    if let Some(mut surge) = surge {
                        surge.timer = 0.8;
                    }
                }
            }
            mission.horror_tension = (mission.horror_tension + 0.08).min(1.0);
            mission.status_hint = format!(
                "Kabel tersambung ke {}. Gubuk menyala: {}/3.",
                panel.name,
                mission.powered_hut_count()
            );


            return;
        }
    }

    if carried_cable.is_none() && cable_network.unlocked {
        let mut closest_pickup: Option<(u8, f32)> = None;
        for (pickup, pickup_tf) in &queries.cable_pickups {
            if cable_network.cables.get(pickup.0 as usize) != Some(&CableStatus::Available) {
                continue;
            }
            let to_pickup = pickup_tf.translation + Vec3::Y * 0.18 - eye;
            let distance = to_pickup.length();
            if distance < 2.8
                && to_pickup.normalize().dot(forward) > 0.35
                && closest_pickup.map_or(true, |(_, best)| distance < best)
            {
                closest_pickup = Some((pickup.0, distance));
            }
        }

        if let Some((cable_id, _)) = closest_pickup {
            if cable_network.pick_up(cable_id) {
                commands
                    .entity(player_entity)
                    .insert(CarriedCable { cable_id });
                mission.status_hint = "Membawa Kabel Daya — Cari Gubuk di Hutan.".to_string();
                return;
            }
        }
    }

    for (mut forage, f_tf, mut f_vis) in &mut queries.forage_pickups {
        if forage.collected {
            continue;
        }
        let to_f = f_tf.translation + Vec3::Y * 0.1 - eye;
        if to_f.length() < 2.4 && to_f.normalize_or_zero().dot(forward) > 0.45 {
            let kind = forage.item_kind;
            if !inv.add_item(kind, 1) {
                mission.status_hint = "Tas penuh (4/4)! Pakai salah satu item [1-4] terlebih dahulu.".to_string();
                return;
            }
            forage.collected = true;
            *f_vis = Visibility::Hidden;
            mission.status_hint = format!("{} disimpan ke inventory.", forage.label);
            return;
        }
    }

    for (mut sup, s_tf, mut s_vis) in &mut queries.posko_supplies {
        if sup.collected {
            continue;
        }
        let to_s = s_tf.translation - eye;
        if to_s.length() < 2.2 && to_s.normalize_or_zero().dot(forward) > 0.45 {
            let kind = if sup.is_medkit {
                InvItemKind::Medkit
            } else {
                InvItemKind::Ration
            };
            if !inv.add_item(kind, 1) {
                mission.status_hint = "Tas penuh (4/4)! Pakai salah satu item [1-4] terlebih dahulu.".to_string();
                return;
            }
            sup.collected = true;
            *s_vis = Visibility::Hidden;
            mission.status_hint = if sup.is_medkit {
                "Kotak P3K disimpan ke inventory.".to_string()
            } else {
                "Ransum Posko disimpan ke inventory.".to_string()
            };
            return;
        }
    }

    for (mut jc, j_tf, mut j_vis) in &mut queries.fuel_jerrycans {
        if jc.collected {
            continue;
        }
        let to_j = j_tf.translation + Vec3::Y * 0.15 - eye;
        if to_j.length() < 2.5 && to_j.normalize_or_zero().dot(forward) > 0.40 {
            if !inv.add_item(InvItemKind::FuelJerrycan, 1) {
                mission.status_hint = "Tas penuh (4/4)! Pakai salah satu item [1-4] terlebih dahulu.".to_string();
                return;
            }
            jc.collected = true;
            *j_vis = Visibility::Hidden;
            mission.status_hint =
                "Jeriken solar diambil! Bawa ke genset belakang pos untuk mengisi ulang solar.".to_string();
            return;
        }
    }

    for (mut fault, fl_tf) in &mut queries.power_line_faults {
        if fault.repaired {
            continue;
        }
        let to_fl = fl_tf.translation - eye;
        if to_fl.length() < 2.8 && to_fl.normalize_or_zero().dot(forward) > 0.35 {
            fault.repaired = true;
            mission.day3_lines_repaired = (mission.day3_lines_repaired + 1).min(2);
            play_sfx(&mut commands, &game_assets, "door_creak");
            if mission.day3_quests_complete() {
                mission.day3_sos_received = true;
                mission.status_hint =
                    "Semua jalur listrik & solar pulih! HT menangkap sinyal SOS dari arah belakang pos — Gerbang Hutan Larangan kini dapat dimasuki."
                        .to_string();
            } else {
                mission.status_hint = format!(
                    "{} diperbaiki! Jalur listrik pulih ({}/2).",
                    fault.label, mission.day3_lines_repaired
                );
            }
            return;
        }
    }

    if let Ok(g_tf) = queries.generator.single() {
        let to_g = (g_tf.translation + Vec3::Y * 0.5) - eye;
        if to_g.length() < 2.8 && to_g.normalize().dot(forward) > 0.35 {
            if inv.has_item(InvItemKind::FuelJerrycan) && !mission.day3_fuel_refilled {
                inv.consume_kind(InvItemKind::FuelJerrycan);
                mission.day3_fuel_refilled = true;
                mission.generator_fuel_checked = true;
                play_sfx(&mut commands, &game_assets, "door_creak");
                if mission.day3_quests_complete() {
                    mission.day3_sos_received = true;
                    mission.status_hint =
                        "Solar genset terisi & listrik pulih! HT menangkap sinyal SOS dari arah belakang pos — buka Gerbang Hutan Larangan!"
                            .to_string();
                } else {
                    mission.status_hint =
                        "Solar genset berhasil diisi ulang penuh menggunakan jeriken!".to_string();
                }
                return;
            }
            if mission.is_daytime {
                mission.generator_fuel_checked = true;
                mission.status_hint = if mission.day_quests_complete() {
                    "Stok solar genset terisi 85% — cukup untuk malam ini. Semua tugas siang selesai, istirahatlah di kasur kamar belakang."
                        .to_string()
                } else {
                    "Stok solar genset terisi 85% — siap dipakai malam hari. Lanjutkan patroli patok batas."
                        .to_string()
                };
                return;
            }
            if !mission.generator_running {
                mission.generator_running = true;
                mission.horror_tension = 0.85;
                play_loop(
                    &mut commands,
                    &game_assets,
                    "generator_loop",
                    g_tf.translation,
                );
                mission.status_hint =
                    "Genset menyala! Tekan [C] untuk membuka kamera HP & memotret bukti."
                        .to_string();
                if let Ok(mut led) = queries.generator_indicator.single_mut() {
                    led.0 = mats.indicator_on.clone();
                }
                if let Ok(mut light) = queries.generator_light.single_mut() {
                    light.intensity = 420.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_4;

    #[derive(Resource, Default)]
    struct DoorwayProbe(Vec<bool>);

    fn validate_world_interaction_queries(_queries: WorldInteractionQueries) {}

    fn measure_doorway_clearance(
        mut results: ResMut<DoorwayProbe>,
        colliders: Query<(&Transform, &WallCollider), (Without<PlayerRoot>, Without<PlayerCamera>)>,
        doors: Query<&HingedDoor>,
    ) {
        let door_centers = [
            Vec3::new(-3.2, 0.0, 0.6),
            Vec3::new(-1.6, 0.0, -0.92),
            Vec3::new(1.6, 0.0, -0.92),
            Vec3::new(3.55, 0.0, -3.55),
        ];
        results.0 = door_centers
            .into_iter()
            .map(|position| !collides_at(position, PLAYER_COLLISION_RADIUS, &colliders, &doors))
            .collect();
    }

    #[test]
    fn interior_door_openings_allow_the_player_collision_radius() {
        assert!(PLAYER_COLLISION_RADIUS <= 0.32);
        assert!(HOUSE_INTERIOR_DOOR_WIDTH >= 1.35);

        let mut app = App::new();
        app.init_resource::<DoorwayProbe>()
            .add_systems(Update, measure_doorway_clearance);

        for (center, half_extents) in [
            (Vec3::new(-4.69, 0.0, 0.6), Vec3::new(0.81, 1.5, 0.11)),
            (Vec3::new(-1.71, 0.0, 0.6), Vec3::new(0.81, 1.5, 0.11)),
            (Vec3::new(-1.6, 0.0, -3.55), Vec3::new(0.11, 1.5, 1.95)),
            (Vec3::new(-1.6, 0.0, 0.18), Vec3::new(0.11, 1.5, 0.42)),
            (Vec3::new(1.6, 0.0, -3.55), Vec3::new(0.11, 1.5, 1.95)),
            (Vec3::new(1.6, 0.0, 0.18), Vec3::new(0.11, 1.5, 0.42)),
            (Vec3::new(3.55, 0.0, -4.865), Vec3::new(0.11, 1.5, 0.635)),
            (Vec3::new(3.55, 0.0, -2.235), Vec3::new(0.11, 1.5, 0.635)),
        ] {
            app.world_mut().spawn((
                Transform::from_translation(center),
                WallCollider { half_extents },
            ));
        }

        app.update();

        assert_eq!(
            app.world().resource::<DoorwayProbe>().0,
            vec![true, true, true, true]
        );
    }

    #[test]
    fn world_interaction_queries_are_disjoint() {
        let mut app = App::new();
        app.add_systems(Update, validate_world_interaction_queries);
        app.update();
    }

    #[test]
    fn stamina_requires_a_break_after_exhaustion() {
        let mut stamina = StaminaState::default();

        assert!(advance_stamina(&mut stamina, true, 1.0));
        assert!((stamina.current - 0.76).abs() < 0.001);
        assert!(advance_stamina(&mut stamina, true, 4.0));
        assert_eq!(stamina.current, 0.0);
        assert!(stamina.exhausted);
        assert!(!advance_stamina(&mut stamina, true, 1.0));
        assert_eq!(stamina.current, 0.0);

        advance_stamina(&mut stamina, false, 1.3);
        assert_eq!(stamina.current, 0.0);
        advance_stamina(&mut stamina, false, 1.0);
        assert!(stamina.current > 0.0);
        assert!(stamina.exhausted);
        advance_stamina(&mut stamina, false, 0.3);
        assert!(!stamina.exhausted);
    }

    #[test]
    fn intro_walk_moves_smoothly_from_the_road_to_the_porch() {
        assert!((intro_walk_z(0.0) - INTRO_START_Z).abs() < 0.001);
        assert!((intro_walk_z(0.5) - (INTRO_START_Z + INTRO_END_Z) * 0.5).abs() < 0.001);
        assert!((intro_walk_z(1.0) - INTRO_END_Z).abs() < 0.001);
        assert!(intro_walk_z(0.25) > intro_walk_z(0.75));
    }

    #[test]
    fn horror_focus_angles_point_camera_at_target() {
        let angles = focus_angles(Vec3::ZERO, Vec3::new(1.0, 1.0, -1.0));
        let Some((yaw, pitch)) = angles else {
            panic!("expected target angles");
        };
        assert!((yaw + FRAC_PI_4).abs() < 0.001);
        assert!((pitch - 0.61548).abs() < 0.001);
        assert!(focus_angles(Vec3::ZERO, Vec3::ZERO).is_none());
    }

    #[test]
    fn horror_focus_duration_is_bounded_and_does_not_restart_mid_event() {
        let mut focus = HorrorCameraFocus::default();
        focus.trigger(Vec3::X, 9.0);
        assert!((focus.duration - 2.2).abs() < 0.001);
        assert_eq!(focus.target_pos, Some(Vec3::X));
        focus.trigger(Vec3::Z, 1.7);
        assert_eq!(focus.target_pos, Some(Vec3::X));
        assert_eq!(focus.queued_targets.len(), 1);
        focus.queued_targets.clear();
        focus.remaining = 0.0;
        focus.trigger(Vec3::Z, 0.2);
        assert!((focus.duration - 1.8).abs() < 0.001);
        assert_eq!(focus.target_pos, Some(Vec3::Z));
    }

    #[test]
    fn active_horror_focus_overrides_manual_look_and_updates_player_angles() {
        let mut focus = HorrorCameraFocus::default();
        let target = Vec3::new(1.0, 2.0, -5.0);
        focus.trigger(target, 1.8);

        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(GamePhase::Playing)
            .insert_resource(PhoneState::default())
            .insert_resource(PlayerControls {
                look_delta: Vec2::new(2000.0, -1200.0),
                ..default()
            })
            .insert_resource(focus)
            .insert_resource(StaminaState::default())
            .insert_resource(IntroJourney::default())
            .add_systems(Update, player_look_and_move);
        let player = app
            .world_mut()
            .spawn((
                Transform::default(),
                PlayerRoot {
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
        let camera = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 1.66, 0.0),
                Projection::Perspective(PerspectiveProjection::default()),
                PlayerCamera {
                    base_fov: 70.0_f32.to_radians(),
                    focus_zoom: 0.0,
                    sprint_fov_alpha: 0.0,
                },
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.update();

        let player_root = app.world().get::<PlayerRoot>(player).expect("test assertion");
        let camera_tf = app.world().get::<Transform>(camera).expect("test assertion");
        let camera_fov = app
            .world()
            .get::<Projection>(camera)
            .and_then(|projection| match projection {
                Projection::Perspective(perspective) => Some(perspective.fov),
                _ => None,
            });
        let root_tf = app.world().get::<Transform>(player).expect("test assertion");
        let forward = root_tf.rotation * camera_tf.rotation * -Vec3::Z;
        let target_direction = (target - (root_tf.translation + Vec3::Y * 1.66)).normalize();
        assert!(player_root.yaw.abs() < 0.5);
        assert!(player_root.yaw < 0.0);
        assert!(forward.dot(target_direction) > 0.9);
        assert!(camera_fov.is_some_and(|fov| fov < 75.0_f32.to_radians()));
        assert!(camera_fov.is_some_and(|fov| fov > 60.0_f32.to_radians()));
        assert!(app.world().resource::<HorrorCameraFocus>().remaining < 1.8);
    }
}
