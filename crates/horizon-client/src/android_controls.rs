// Adapted from Horizon Android at fa548eb7abe91c194d3780e4580b9746323cd606 (MIT), through
// Starling 0.9.2 (sunrise-client-render/src/android_controls.rs and android_controls/layout.rs).
// Copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// See THIRD_PARTY_NOTICES.md and LICENSE.
//! Always and Forever's touch controls on Android: multitouch input turned into the engine's
//! existing controller actions (a `PadState` the pad module plays like a controller's), and the
//! buttons drawn over the HUD.
//!
//! This is the gameplay core of Starling's controls with its factory MCPE layout: the movement
//! joystick (dynamic, appearing under the thumb in the left quarter; a D-pad in `Mode::Dpad`),
//! the camera dragged anywhere else, Jump, Sneak (hold; double tap toggles on the D-pad), Sprint,
//! Attack (hold to mine; dragging on it turns the camera too) and Use, Inventory, Chat, Pause,
//! Perspective, and the swap-hands and shield buttons when enabled. A short tap on the world
//! attacks the mob under the crosshair at once, in every mode (Starling's tap on a mob); in
//! `Mode::Tap` a short tap on anything else uses and a long press attacks (mines), as Bedrock
//! does. Over a screen a Back button sits in the top corner (Escape). While a physical controller
//! plays, every touch control hides until a finger touches the screen again. Starling's editor,
//! presets, custom buttons, GoyControl style and imported layouts are not part of this port.
use crate::gamepad::{Button, PadState};
use crate::hud::{HudAtlas, HudBatch, rgba};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long a finger rests on the world before it counts as a hold (Tap mode's mining); lifted
/// sooner without dragging, it was a tap.
const HOLD_DELAY: Duration = Duration::from_millis(350);

/// The menu Back button's size as a fraction of the surface's height, before `button_scale`.
const MENU_BACK_SIZE: f32 = 0.10;
/// Its gap from the surface's edges, as a fraction of the height.
const MENU_BACK_MARGIN: f32 = 0.025;
/// Its least opacity: a Back button faded to nothing would still take taps.
const MENU_BACK_MIN_OPACITY: f32 = 0.35;

/// What a short tap on the world does (`TouchControls::world_tap_action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapAction {
    /// A left click: the mob under the crosshair is hit at once.
    Attack,
    /// A right click (tap to interact).
    Use,
}

/// How the player moves and aims.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Joystick, with Attack and Use buttons aiming at the crosshair (the factory default).
    #[default]
    Crosshair,
    /// Joystick, and a tap on the world uses, a hold attacks.
    Tap,
    /// The classic D-pad, with tap to interact.
    Dpad,
}
impl Mode {
    pub fn index(self) -> usize {
        match self {
            Self::Crosshair => 0,
            Self::Tap => 1,
            Self::Dpad => 2,
        }
    }
}

/// The built-in controls, in Starling's order (its saved layouts index them so).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    Move,
    Sprint,
    Jump,
    Sneak,
    Attack,
    Use,
    Chat,
    Pause,
    Settings,
    Inventory,
    Debug,
    Perspective,
    Offhand,
    Shield,
}
impl Control {
    pub const ALL: [Self; 14] = [
        Self::Move,
        Self::Sprint,
        Self::Jump,
        Self::Sneak,
        Self::Attack,
        Self::Use,
        Self::Chat,
        Self::Pause,
        Self::Settings,
        Self::Inventory,
        Self::Debug,
        Self::Perspective,
        Self::Offhand,
        Self::Shield,
    ];
}

/// Where a control sits: its centre as fractions of the surface, its size as a fraction of the
/// surface's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub center: [f32; 2],
    pub size: f32,
    pub opacity: f32,
    /// Dragging on this button also turns the camera.
    pub passthrough: bool,
    /// Tapping latches the button until tapped again.
    pub toggleable: bool,
    pub visible_in_game: bool,
    pub visible_in_menu: bool,
}
impl Placement {
    pub fn new(x: f32, y: f32, size: f32) -> Self {
        Self {
            center: [x, y],
            size,
            opacity: 0.65,
            passthrough: false,
            toggleable: false,
            visible_in_game: true,
            visible_in_menu: false,
        }
    }
    /// x, y, w, h as fractions of a surface of `aspect` (width / height).
    pub fn rect(self, aspect: f32) -> [f32; 4] {
        let sx = self.size / aspect.max(0.1);
        let sy = self.size;
        [self.center[0] - sx / 2.0, self.center[1] - sy / 2.0, sx, sy]
    }
}

/// The touch settings this port keeps, at Starling's factory values.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub mode: Mode,
    pub split_controls: bool,
    pub left_handed: bool,
    pub sprint_with_joystick: bool,
    pub sprint_button: bool,
    pub sprint_toggle: bool,
    pub swap_jump_sneak: bool,
    pub offhand_button: bool,
    pub shield_button: bool,
    /// Gestures on the world (tap to use, hold to attack) in crosshair mode too.
    pub crosshair_gestures: bool,
    /// Dragging on Attack and Use turns the camera.
    pub attack_button_look: bool,
    pub dynamic_joystick: bool,
    pub dynamic_area_x: f32,
    pub dynamic_area_y: f32,
    pub sensitivity: f32,
    pub invert_y: bool,
    /// A tap on Sneak latches it until tapped again (a double tap on the D-pad), whatever the
    /// game's own Sneak setting says.
    pub toggle_sneak: bool,
    /// Every control's size, times this (the launcher's "Button size").
    pub button_scale: f32,
    /// Every control's opacity, times this (the launcher's "Button opacity").
    pub button_opacity: f32,
    /// 0 automatic, 1 always shown, 2 hidden, per control.
    pub button_visibility: [u8; 14],
    pub layouts: [[Placement; 14]; 3],
}
impl Default for Settings {
    fn default() -> Self {
        let base = [
            Placement::new(0.13, 0.76, 0.32),
            Placement::new(0.72, 0.78, 0.105),
            Placement::new(0.92, 0.78, 0.16),
            Placement::new(0.81, 0.86, 0.115),
            Placement::new(0.80, 0.64, 0.16),
            Placement::new(0.92, 0.52, 0.16),
            Placement::new(0.46, 0.055, 0.075),
            Placement::new(0.50, 0.055, 0.075),
            Placement::new(0.54, 0.055, 0.075),
            Placement::new(0.73, 0.95, 0.075),
            Placement::new(0.42, 0.055, 0.075),
            Placement::new(0.58, 0.055, 0.075),
            Placement::new(0.80, 0.96, 0.075),
            Placement::new(0.92, 0.36, 0.12),
        ];
        let mut layouts = [base; 3];
        layouts[2][Control::Sneak as usize] = Placement::new(0.13, 0.76, 0.10);
        layouts[2][Control::Jump as usize] = Placement::new(0.90, 0.78, 0.14);
        for row in &mut layouts {
            row[Control::Attack as usize].passthrough = true;
        }
        let mut button_visibility = [0; 14];
        // Starling's control hub and debug toggle need its settings screens and F3, which this
        // port leaves out: hidden.
        button_visibility[Control::Settings as usize] = 2;
        button_visibility[Control::Debug as usize] = 2;
        Self {
            mode: Mode::Crosshair,
            split_controls: false,
            left_handed: false,
            sprint_with_joystick: false,
            sprint_button: true,
            sprint_toggle: false,
            swap_jump_sneak: false,
            offhand_button: false,
            shield_button: true,
            crosshair_gestures: false,
            attack_button_look: true,
            dynamic_joystick: true,
            dynamic_area_x: 0.25,
            dynamic_area_y: 1.0,
            sensitivity: 1.0,
            invert_y: false,
            toggle_sneak: false,
            button_scale: 1.0,
            button_opacity: 1.0,
            button_visibility,
            layouts,
        }
    }
}
impl Settings {
    pub fn crosshair(&self) -> bool {
        self.mode == Mode::Crosshair || self.split_controls
    }
    pub fn visible(&self, c: Control) -> bool {
        match self.button_visibility[c as usize] {
            1 => return true,
            2 => return false,
            _ => {}
        }
        match c {
            Control::Offhand => self.offhand_button,
            Control::Shield => self.shield_button && !self.visible(Control::Use),
            Control::Attack | Control::Use => self.crosshair(),
            Control::Sprint => {
                self.sprint_button && self.mode != Mode::Dpad && !self.sprint_with_joystick
            }
            _ => true,
        }
    }
    pub fn slot(&self, c: Control) -> usize {
        match c {
            Control::Jump if self.mode == Mode::Dpad && self.swap_jump_sneak => {
                Control::Sneak as usize
            }
            Control::Sneak if self.mode == Mode::Dpad && self.swap_jump_sneak => {
                Control::Jump as usize
            }
            _ => c as usize,
        }
    }
    pub fn placement(&self, c: Control) -> Placement {
        let mut p = self.layouts[self.mode.index()][self.slot(c)];
        if self.left_handed {
            p.center[0] = 1.0 - p.center[0];
        }
        p.size *= self.button_scale.clamp(0.25, 3.0);
        p.opacity *= self.button_opacity.clamp(0.0, 1.0);
        p
    }

    /// The launcher's `touch-controls.txt`: `key=value` lines over these settings. Unknown keys,
    /// blank lines, `#` comments and values that don't parse leave the setting as it was.
    pub fn apply_text(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            self.apply(key.trim(), value.trim());
        }
    }

    /// One `key=value` of [`Self::apply_text`]; false when the key or value isn't known.
    pub fn apply(&mut self, key: &str, value: &str) -> bool {
        let flag = || match value.to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "yes" => Some(true),
            "0" | "false" | "off" | "no" => Some(false),
            _ => None,
        };
        let number = |lo: f32, hi: f32| {
            value
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(lo, hi))
        };
        let shown = |s: &mut Self, c: Control| {
            flag().map(|on| s.button_visibility[c as usize] = if on { 0 } else { 2 })
        };
        let done = match key {
            "mode" => match value.to_ascii_lowercase().as_str() {
                "crosshair" | "0" => Some(Mode::Crosshair),
                "tap" | "1" => Some(Mode::Tap),
                "dpad" | "2" => Some(Mode::Dpad),
                _ => None,
            }
            .map(|m| self.mode = m),
            "dynamic_joystick" => flag().map(|v| self.dynamic_joystick = v),
            "sprint_button" => flag().map(|v| self.sprint_button = v),
            "sprint_with_joystick" => flag().map(|v| self.sprint_with_joystick = v),
            "sprint_toggle" => flag().map(|v| self.sprint_toggle = v),
            "swap_jump_sneak" => flag().map(|v| self.swap_jump_sneak = v),
            "toggle_sneak" => flag().map(|v| self.toggle_sneak = v),
            "split_controls" => flag().map(|v| self.split_controls = v),
            "crosshair_gestures" => flag().map(|v| self.crosshair_gestures = v),
            "attack_button_look" => flag().map(|v| self.attack_button_look = v),
            "left_handed" => flag().map(|v| self.left_handed = v),
            "offhand_button" => flag().map(|v| self.offhand_button = v),
            "shield_button" => flag().map(|v| self.shield_button = v),
            "invert_y" => flag().map(|v| self.invert_y = v),
            "chat_button" => shown(self, Control::Chat),
            "perspective_button" => shown(self, Control::Perspective),
            "sensitivity" => number(0.05, 5.0).map(|v| self.sensitivity = v),
            "button_scale" => number(0.25, 3.0).map(|v| self.button_scale = v),
            "button_opacity" => number(0.0, 1.0).map(|v| self.button_opacity = v),
            "dynamic_area" => number(0.05, 1.0).map(|v| self.dynamic_area_x = v),
            _ => None,
        };
        done.is_some()
    }
}

pub fn contains([x, y, w, h]: [f32; 4], p: [f32; 2]) -> bool {
    (x..=x + w).contains(&p[0]) && (y..=y + h).contains(&p[1])
}

/// Equal physical drags turn equally on either axis: a drag (fractions of the surface) as mouse
/// counts, which the game's mouse sensitivity then scales as it does a mouse's. A drag across the
/// whole long side turns about 315 degrees at the default sensitivity, as Starling's camera does
/// (180 degrees times its 1.75 thumb boost; one count turns 0.15 degrees at the default).
pub fn camera_counts(delta: [f32; 2], width: u32, height: u32, s: &Settings) -> [f64; 2] {
    let scale = width.max(height).max(1) as f32;
    let counts = 180.0 * 1.75 / 0.15 * s.sensitivity;
    let invert = if s.invert_y { -1.0 } else { 1.0 };
    [
        f64::from(delta[0] * width as f32 / scale * counts),
        f64::from(delta[1] * height as f32 / scale * counts * invert),
    ]
}

/// The hotbar slot under `point`, in GUI units of a `width` x `height` GUI.
pub fn hotbar_slot(width: f32, height: f32, point: [f32; 2]) -> Option<usize> {
    let x = point[0] - (width / 2.0 - 91.0);
    (point[1] >= height - 23.0 && point[1] < height && (0.0..182.0).contains(&x))
        .then(|| ((x - 1.0).max(0.0) / 20.0).min(8.0) as usize)
}

#[derive(Clone, Copy, Debug)]
enum Role {
    Move([f32; 2]),
    Look {
        start: [f32; 2],
        since: Instant,
        dragged: bool,
        committed: bool,
    },
    Ignore,
    Shield,
    Button(Button),
}

/// The fingers on the controls and what they hold.
pub struct TouchControls {
    pub settings: Settings,
    /// A screen is open over the world: only `visible_in_menu` controls take fingers.
    pub in_menu: bool,
    pub shield_available: bool,
    /// The player flies: Sneak holds to descend instead of toggling.
    pub vertical_movement: bool,
    pub toggle_crouch: bool,
    /// The player's own crouch and sprint, shown on their buttons.
    pub sneaking: bool,
    pub sprinting: bool,
    /// A physical controller plays: no control is drawn until a finger touches the screen.
    controller_hidden: bool,
    fingers: BTreeMap<u64, (Role, [f32; 2])>,
    latched_controls: u16,
    sprint_latched: bool,
    last_sneak_tap: Option<Instant>,
    /// Buttons pressed for one poll (taps).
    pending: PadState,
    /// A short tap on the world, for the game's next poll ([`Self::take_world_tap`]).
    pending_tap: bool,
    aspect: f32,
}

impl Default for TouchControls {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            in_menu: false,
            shield_available: false,
            vertical_movement: false,
            toggle_crouch: false,
            sneaking: false,
            sprinting: false,
            controller_hidden: false,
            fingers: BTreeMap::new(),
            latched_controls: 0,
            sprint_latched: false,
            last_sneak_tap: None,
            pending: PadState::default(),
            pending_tap: false,
            aspect: 16.0 / 9.0,
        }
    }
}

impl TouchControls {
    /// A physical controller connected or sent input: the touch controls hide.
    pub fn hide_for_controller(&mut self) {
        self.controller_hidden = true;
    }
    /// The controller went away: the touch controls show again.
    pub fn show(&mut self) {
        self.controller_hidden = false;
    }
    /// The controls are hidden for a controller.
    pub fn hidden(&self) -> bool {
        self.controller_hidden
    }
    /// A finger touched the screen: the controls show again. True when they were hidden.
    pub fn touch_started(&mut self) -> bool {
        std::mem::replace(&mut self.controller_hidden, false)
    }
    /// The Back button over a screen: x, y, w, h as fractions of the surface, in the top right
    /// corner (top left when left-handed), sized and faded with the other buttons.
    pub fn menu_back_rect(&self) -> [f32; 4] {
        let aspect = self.aspect();
        let size = (MENU_BACK_SIZE * self.settings.button_scale.clamp(0.25, 3.0)).min(0.4);
        let (w, h) = (size / aspect, size);
        let margin_x = MENU_BACK_MARGIN / aspect;
        let x = if self.settings.left_handed {
            margin_x
        } else {
            1.0 - w - margin_x
        };
        [x.clamp(0.0, (1.0 - w).max(0.0)), MENU_BACK_MARGIN, w, h]
    }
    /// Whether `point` (fractions of the surface) is on the Back button, a little generously:
    /// it sits in a corner a thumb reaches at an angle.
    pub fn menu_back_at(&self, point: [f32; 2]) -> bool {
        let [x, y, w, h] = self.menu_back_rect();
        let slack = h * 0.2;
        contains(
            [x - slack / self.aspect(), y - slack, w + 2.0 * slack / self.aspect(), h + 2.0 * slack],
            point,
        )
    }
    /// The Back button's opacity: the controls' own, never less than a faint plate.
    pub fn menu_back_opacity(&self) -> f32 {
        (0.65 * self.settings.button_opacity.clamp(0.0, 1.0)).max(MENU_BACK_MIN_OPACITY)
    }
    /// The surface's size, for the controls' proportions.
    pub fn viewport(&mut self, width: u32, height: u32) {
        self.aspect = width.max(1) as f32 / height.max(1) as f32;
    }
    pub fn aspect(&self) -> f32 {
        if self.aspect > 0.0 {
            self.aspect
        } else {
            16.0 / 9.0
        }
    }
    /// Flight uses hold-to-descend, even with a toggled sneak.
    pub fn set_vertical_movement(&mut self, flying: bool) {
        if flying && !self.vertical_movement {
            self.latched_controls &= !(1 << (Control::Sneak as u16));
            self.last_sneak_tap = None;
        }
        self.vertical_movement = flying;
    }
    pub fn crosshair(&self) -> bool {
        self.settings.crosshair()
    }
    fn dynamic_joystick(&self) -> bool {
        self.settings.dynamic_joystick && self.settings.mode != Mode::Dpad
    }
    /// Where a dynamic joystick may appear: x, y, w, h as fractions of the surface.
    pub fn dynamic_area(&self) -> [f32; 4] {
        let move_control = self.placement(Control::Move);
        let left = move_control.center[0] < 0.5;
        let width = self.settings.dynamic_area_x.clamp(0.0, 1.0);
        let height = self.settings.dynamic_area_y.clamp(0.0, 1.0);
        let y = (move_control.center[1] - height / 2.0).clamp(0.0, 1.0 - height);
        [if left { 0.0 } else { 1.0 - width }, y, width, height]
    }
    pub fn visible(&self, c: Control) -> bool {
        if c == Control::Shield && !self.shield_available {
            return false;
        }
        self.settings.visible(c)
    }
    pub fn visible_for_state(&self, c: Control) -> bool {
        if !self.visible(c) {
            return false;
        }
        let p = self.placement(c);
        if self.in_menu {
            p.visible_in_menu
        } else {
            p.visible_in_game
        }
    }
    pub fn opacity(&self, c: Control) -> f32 {
        self.placement(c).opacity.clamp(0.0, 1.0)
    }
    /// A control's placement, kept inside the surface.
    pub fn placement(&self, c: Control) -> Placement {
        let mut p = self.settings.placement(c);
        let half = [p.size / self.aspect() * 0.5, p.size * 0.5];
        for axis in 0..2 {
            p.center[axis] = p.center[axis].clamp(half[axis].min(0.5), (1.0 - half[axis]).max(0.5));
        }
        p
    }
    /// The control under `point`, the topmost first.
    pub fn control_at(&self, point: [f32; 2]) -> Option<Control> {
        Control::ALL.into_iter().rev().find(|c| {
            if !self.visible_for_state(*c) {
                return false;
            }
            if *c == Control::Move && self.dynamic_joystick() {
                let area = self.dynamic_area();
                return area[2] > 0.0
                    && area[3] > 0.0
                    && !self.fingers.values().any(|(role, _)| matches!(role, Role::Move(_)))
                    && contains(area, point);
            }
            contains(self.placement(*c).rect(self.aspect()), point)
        })
    }
    pub fn owns_pointer(&self, id: u64) -> bool {
        self.fingers.contains_key(&id)
    }
    /// A finger the game took for itself (a hotbar tap): the controls leave it alone until it
    /// ends.
    pub fn ignore(&mut self, id: u64) {
        self.fingers.insert(id, (Role::Ignore, [0.0; 2]));
    }
    /// Any finger is on the controls.
    pub fn has_fingers(&self) -> bool {
        !self.fingers.is_empty()
    }
    fn button(c: Control) -> Option<Button> {
        Some(match c {
            Control::Sprint => Button::LeftStick,
            Control::Jump => Button::South,
            Control::Sneak => Button::RightStick,
            Control::Attack => Button::RightTrigger,
            Control::Use | Control::Shield => Button::LeftTrigger,
            Control::Pause => Button::Start,
            Control::Inventory => Button::North,
            _ => return None,
        })
    }
    /// A one-poll press of `button` (the pad's chat, perspective and swap-hands bindings).
    pub fn tap(&mut self, button: Button) {
        self.pending.set(button, true);
    }
    /// A finger at `point` (fractions of the surface) started, moved or ended. Returns the
    /// camera turn it makes, in fractions of the surface.
    pub fn update(&mut self, id: u64, point: [f32; 2], started: bool, ended: bool) -> [f32; 2] {
        if ended {
            if let Some((
                Role::Look {
                    since, dragged, ..
                },
                _,
            )) = self.fingers.remove(&id)
                && !dragged
                && since.elapsed() < HOLD_DELAY
            {
                // Every mode: a tap on a mob hits it (`world_tap_action`).
                self.pending_tap = true;
            }
            return [0.0; 2];
        }
        if started {
            let control = self.control_at(point);
            let role = match control {
                Some(Control::Move)
                    if !self.fingers.values().any(|(r, _)| matches!(r, Role::Move(_))) =>
                {
                    let anchor = if self.dynamic_joystick() {
                        [point[0].clamp(0.02, 0.98), point[1].clamp(0.02, 0.98)]
                    } else {
                        self.placement(Control::Move).center
                    };
                    Role::Move(anchor)
                }
                Some(Control::Shield) => {
                    self.pending.triggers[0] = 1.0;
                    Role::Shield
                }
                Some(Control::Offhand) => {
                    self.tap(Button::West);
                    Role::Ignore
                }
                Some(Control::Chat) => {
                    self.tap(Button::DPadUp);
                    Role::Ignore
                }
                Some(Control::Perspective) => {
                    self.tap(Button::Select);
                    Role::Ignore
                }
                Some(Control::Settings | Control::Debug) => Role::Ignore,
                Some(Control::Sneak)
                    if self.settings.mode == Mode::Dpad
                        && (self.toggle_crouch || self.settings.toggle_sneak)
                        && !self.vertical_movement =>
                {
                    // The classic D-pad toggles crouching on a double tap.
                    let now = Instant::now();
                    if self
                        .last_sneak_tap
                        .take()
                        .is_some_and(|t| now.duration_since(t) < Duration::from_millis(300))
                    {
                        if self.toggle_crouch {
                            // The game's own toggle takes the press.
                            Role::Button(Button::RightStick)
                        } else {
                            self.latched_controls ^= 1 << (Control::Sneak as u16);
                            Role::Ignore
                        }
                    } else {
                        self.last_sneak_tap = Some(now);
                        Role::Ignore
                    }
                }
                Some(Control::Sneak)
                    if self.settings.toggle_sneak
                        && !self.toggle_crouch
                        && !self.vertical_movement =>
                {
                    // Toggle sneak with the game holding to sneak: the button latches.
                    self.latched_controls ^= 1 << (Control::Sneak as u16);
                    Role::Ignore
                }
                Some(Control::Sprint)
                    if self.settings.sprint_toggle
                        || self.placement(Control::Sprint).toggleable =>
                {
                    self.sprint_latched = !self.sprint_latched;
                    Role::Ignore
                }
                Some(Control::Sneak) if self.vertical_movement => Role::Button(Button::RightStick),
                Some(c) if self.placement(c).toggleable => {
                    self.latched_controls ^= 1 << (c as u16);
                    Role::Ignore
                }
                Some(c) => Self::button(c).map_or(Role::Ignore, Role::Button),
                None if self.in_menu => Role::Ignore,
                None => Role::Look {
                    start: point,
                    since: Instant::now(),
                    dragged: false,
                    committed: false,
                },
            };
            self.fingers.insert(id, (role, point));
            if let Role::Button(button) = role {
                match button {
                    Button::LeftTrigger => self.pending.triggers[0] = 1.0,
                    Button::RightTrigger => self.pending.triggers[1] = 1.0,
                    _ => self.pending.set(button, true),
                }
            }
            return [0.0; 2];
        }
        let aspect = self.aspect();
        let passthrough_here = self
            .control_at(point)
            .is_some_and(|c| self.placement(c).passthrough);
        let attack_look = self.settings.attack_button_look && self.crosshair();
        let Some((role, previous)) = self.fingers.get_mut(&id) else {
            return [0.0; 2];
        };
        match role {
            Role::Look {
                start,
                dragged,
                since,
                committed,
            } => {
                *dragged |= ((point[0] - start[0]) * aspect).hypot(point[1] - start[1]) > 0.010;
                if !*dragged && since.elapsed() >= HOLD_DELAY {
                    *committed = true;
                }
                if *dragged {
                    let d = [point[0] - previous[0], point[1] - previous[1]];
                    *previous = point;
                    d
                } else {
                    [0.0; 2]
                }
            }
            Role::Button(Button::RightTrigger | Button::LeftTrigger) | Role::Shield
                if attack_look || passthrough_here =>
            {
                let d = [point[0] - previous[0], point[1] - previous[1]];
                *previous = point;
                d
            }
            _ => {
                *previous = point;
                [0.0; 2]
            }
        }
    }
    /// Every finger lets go (the window went away, a screen took the fingers).
    pub fn clear(&mut self) {
        self.fingers.clear();
        self.latched_controls = 0;
        self.last_sneak_tap = None;
        self.sprint_latched = false;
        self.pending = PadState::default();
        self.pending_tap = false;
    }
    /// A short tap on the world ended since the last call (lifted before [`HOLD_DELAY`] without
    /// turning the camera). The game decides what it does with [`Self::world_tap_action`], since
    /// only it knows what the crosshair is on.
    pub fn take_world_tap(&mut self) -> bool {
        std::mem::take(&mut self.pending_tap)
    }
    /// What a short tap on the world does, as Starling decides it: on a mob it attacks, at once
    /// and in every mode (a left click, for one poll); elsewhere it uses where gestures are on
    /// (Tap and D-pad modes, crosshair gestures), and does nothing in plain crosshair mode, so a
    /// tap never breaks a block in creative. Holding still mines (`poll_state`).
    pub fn world_tap_action(&self, on_entity: bool) -> Option<TapAction> {
        if on_entity {
            Some(TapAction::Attack)
        } else if !self.crosshair() || self.settings.crosshair_gestures {
            Some(TapAction::Use)
        } else {
            None
        }
    }
    /// The fingers' pad for this poll: what they hold, the taps since the last poll, and the
    /// world gestures' long press (attacks while held: mining). A short world tap is the game's
    /// to act on ([`Self::take_world_tap`]).
    pub fn poll_state(&mut self) -> PadState {
        let mut state = self.state().merge(&std::mem::take(&mut self.pending));
        if !self.crosshair() || self.settings.crosshair_gestures {
            for (role, _) in self.fingers.values_mut() {
                if let Role::Look {
                    since,
                    dragged,
                    committed,
                    ..
                } = role
                {
                    if !*dragged && since.elapsed() >= HOLD_DELAY {
                        *committed = true;
                    }
                    if *committed {
                        state.triggers[1] = 1.0;
                        break;
                    }
                }
            }
        }
        state
    }
    /// What the fingers and latches hold now.
    pub fn state(&self) -> PadState {
        let mut state = PadState::default();
        if (self.settings.sprint_toggle || self.placement(Control::Sprint).toggleable)
            && self.settings.sprint_button
            && self.sprint_latched
        {
            state.set(Button::LeftStick, true);
        }
        if self.latched_controls != 0 {
            for c in Control::ALL {
                if (self.latched_controls & (1 << (c as u16))) != 0
                    && let Some(bt) = Self::button(c)
                {
                    match bt {
                        Button::LeftTrigger => state.triggers[0] = 1.0,
                        Button::RightTrigger => state.triggers[1] = 1.0,
                        other => state.set(other, true),
                    }
                }
            }
        }
        for (role, point) in self.fingers.values() {
            match role {
                Role::Move(anchor) => {
                    let radius = self.placement(Control::Move).size / 2.0;
                    state.left = [
                        (point[0] - anchor[0]) * self.aspect() / radius,
                        (anchor[1] - point[1]) / radius,
                    ];
                    if self.settings.mode == Mode::Dpad {
                        state.left = state
                            .left
                            .map(|v| if v.abs() < 1.0 / 3.0 { 0.0 } else { v.signum() });
                    }
                    // Bedrock starts auto sprint beyond the joystick background, and stops it
                    // as soon as the finger returns inside it.
                    let sprint = state.left[1] > 1.0;
                    let length = state.left[0].hypot(state.left[1]).max(1.0);
                    state.left = state.left.map(|v| v / length);
                    if self.settings.mode != Mode::Dpad && self.settings.sprint_with_joystick && sprint
                    {
                        state.set(Button::LeftStick, true);
                    }
                }
                Role::Button(Button::LeftTrigger) | Role::Shield => state.triggers[0] = 1.0,
                Role::Button(Button::RightTrigger) => state.triggers[1] = 1.0,
                Role::Button(b) => state.set(*b, true),
                _ => {}
            }
        }
        state
    }
    fn held(&self, c: Control) -> bool {
        let latched = (self.latched_controls & (1 << (c as u16))) != 0;
        latched
            || match c {
                Control::Sneak => self.sneaking,
                Control::Sprint => self.sprinting || self.sprint_latched,
                _ => Self::button(c).is_some_and(|b| {
                    self.fingers
                        .values()
                        .any(|(r, _)| matches!(r, Role::Button(x) if *x == b))
                }),
            }
    }
    /// The Back button over a screen, in the batch's GUI units; lighter while a finger holds it.
    pub fn draw_menu_back(&self, b: &mut HudBatch, a: &HudAtlas, held: bool) {
        if self.controller_hidden {
            return;
        }
        let [x, y, rw, rh] = self.menu_back_rect();
        let rect = [x * b.width, y * b.height, rw * b.width, rh * b.height];
        let alpha = self.menu_back_opacity();
        plate(b, a, rect, alpha, held);
        draw_glyph(b, a, rect, ARROW_LEFT, rgba(255, 255, 255, (235.0 * alpha) as u8));
    }
    /// The controls over the HUD, in the batch's GUI units.
    pub fn draw(&self, b: &mut HudBatch, a: &HudAtlas) {
        if self.controller_hidden {
            return;
        }
        let (w, h) = (b.width, b.height);
        let aspect = self.aspect();
        for c in Control::ALL {
            if !self.visible_for_state(c) {
                continue;
            }
            let p = self.placement(c);
            let alpha = self.opacity(c);
            if c == Control::Move {
                self.draw_move(b, a, p, alpha);
                continue;
            }
            let [x, y, rw, rh] = p.rect(aspect);
            let rect = [x * w, y * h, rw * w, rh * h];
            let held = self.held(c);
            plate(b, a, rect, alpha, held);
            let ink = if held {
                rgba(230, 230, 230, (255.0 * alpha) as u8)
            } else {
                rgba(255, 255, 255, (235.0 * alpha) as u8)
            };
            if let Some(glyph) = glyph(c) {
                draw_glyph(b, a, rect, glyph, ink);
            }
        }
    }
    fn draw_move(&self, b: &mut HudBatch, a: &HudAtlas, p: Placement, alpha: f32) {
        let (w, h) = (b.width, b.height);
        let finger = self.fingers.values().find_map(|(role, point)| match role {
            Role::Move(anchor) => Some((*anchor, *point)),
            _ => None,
        });
        // A dynamic joystick shows where it rests until a thumb brings it.
        let center = finger.map_or(p.center, |(anchor, _)| anchor);
        let radius = p.size / 2.0 * h;
        let c = [center[0] * w, center[1] * h];
        if self.settings.mode == Mode::Dpad {
            // Four arrows around the middle, as the classic D-pad.
            let cell = radius * 2.0 / 3.0;
            for (dx, dy, glyph) in [
                (0.0, -1.0, ARROW_UP),
                (0.0, 1.0, ARROW_DOWN),
                (-1.0, 0.0, ARROW_LEFT),
                (1.0, 0.0, ARROW_RIGHT),
            ] {
                let rect = [
                    c[0] + dx * cell - cell / 2.0,
                    c[1] + dy * cell - cell / 2.0,
                    cell,
                    cell,
                ];
                plate(b, a, rect, alpha, false);
                draw_glyph(b, a, rect, glyph, rgba(255, 255, 255, (235.0 * alpha) as u8));
            }
            return;
        }
        disc(b, a, c, radius, rgba(30, 30, 30, (120.0 * alpha) as u8));
        ring(b, a, c, radius, radius * 0.06, rgba(200, 200, 200, (160.0 * alpha) as u8));
        let knob = match finger {
            Some((anchor, point)) => {
                let mut d = [(point[0] - anchor[0]) * w, (point[1] - anchor[1]) * h];
                let len = d[0].hypot(d[1]);
                if len > radius {
                    d = d.map(|v| v / len * radius);
                }
                [c[0] + d[0], c[1] + d[1]]
            }
            None => c,
        };
        disc(b, a, knob, radius * 0.42, rgba(220, 220, 220, (170.0 * alpha) as u8));
    }
}

/// A button's plate: Bedrock's grey square with a darker edge, lighter when held.
fn plate(b: &mut HudBatch, a: &HudAtlas, [x, y, w, h]: [f32; 4], alpha: f32, held: bool) {
    let edge = (w.min(h) * 0.06).max(0.5);
    b.fill(a, x, y, w, h, rgba(20, 20, 20, (150.0 * alpha) as u8));
    let face = if held {
        rgba(170, 170, 170, (170.0 * alpha) as u8)
    } else {
        rgba(110, 110, 110, (120.0 * alpha) as u8)
    };
    b.fill(a, x + edge, y + edge, w - 2.0 * edge, h - 2.0 * edge, face);
}

/// A filled circle, as a fan of quads.
fn disc(b: &mut HudBatch, a: &HudAtlas, c: [f32; 2], r: f32, color: u32) {
    const STEPS: usize = 24;
    let at = |i: usize| {
        let t = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        [c[0] + r * t.cos(), c[1] + r * t.sin()]
    };
    for i in 0..STEPS {
        let (p0, p1) = (at(i), at(i + 1));
        b.fill_quad(a, [c, p0, p1, p1], color);
    }
}

/// A circle's outline, `width` thick.
fn ring(b: &mut HudBatch, a: &HudAtlas, c: [f32; 2], r: f32, width: f32, color: u32) {
    const STEPS: usize = 32;
    let at = |i: usize, radius: f32| {
        let t = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        [c[0] + radius * t.cos(), c[1] + radius * t.sin()]
    };
    for i in 0..STEPS {
        b.fill_quad(
            a,
            [at(i, r - width), at(i, r), at(i + 1, r), at(i + 1, r - width)],
            color,
        );
    }
}

/// Draws a glyph (rows of `#` and `.`) centred in `rect`, filling about 60% of it.
fn draw_glyph(b: &mut HudBatch, a: &HudAtlas, [x, y, w, h]: [f32; 4], glyph: &str, ink: u32) {
    let rows: Vec<&str> = glyph.lines().collect();
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if rows.is_empty() || cols == 0 {
        return;
    }
    let cell = (w * 0.6 / cols as f32).min(h * 0.6 / rows.len() as f32);
    let ox = x + (w - cell * cols as f32) / 2.0;
    let oy = y + (h - cell * rows.len() as f32) / 2.0;
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                b.fill(a, ox + i as f32 * cell, oy + j as f32 * cell, cell, cell, ink);
            }
        }
    }
}

const ARROW_UP: &str = "....##....\n...####...\n..######..\n.########.\n##########\n....##....\n....##....\n....##....";
const ARROW_DOWN: &str = "....##....\n....##....\n....##....\n##########\n.########.\n..######..\n...####...\n....##....";
const ARROW_LEFT: &str = "...#....\n..##....\n.#######\n########\n.#######\n..##....\n...#....";
const ARROW_RIGHT: &str = "....#...\n....##..\n#######.\n########\n#######.\n....##..\n....#...";

/// The icon on each button. Pause, Inventory, Chat, Perspective and Swap Hands are Starling's own
/// glyphs (bedrock_touch.rs `GLYPHS`); the rest are drawn for this port in the same style.
fn glyph(c: Control) -> Option<&'static str> {
    Some(match c {
        Control::Jump => ARROW_UP,
        Control::Sneak => "##......##\n.##....##.\n..##..##..\n...####...\n....##....\n..........\n##########",
        Control::Sprint => "##...##...\n.##...##..\n..##...##.\n...##...##\n..##...##.\n.##...##..\n##...##...",
        Control::Attack => {
            "........###\n.......###.\n......###..\n.....###...\n#...###....\n.#.###.....\n..###......\n.#.#.......\n#...#......"
        }
        Control::Use | Control::Shield => {
            "..######..\n.#......#.\n#..####..#\n#.#....#.#\n#.#....#.#\n#..####..#\n.#......#.\n..######.."
        }
        Control::Pause => {
            "###..###\n###..###\n###..###\n###..###\n###..###\n###..###\n###..###\n###..###"
        }
        Control::Inventory => "##..##..##\n##..##..##",
        Control::Chat => {
            ".##########.\n#..........#\n#.########.#\n#..........#\n#.######...#\n#..........#\n.###.######.\n...#.#......\n...##......."
        }
        Control::Perspective => {
            "...######...\n.##......##.\n#....##....#\n#...####...#\n#....##....#\n.##......##.\n...######..."
        }
        Control::Offhand => {
            "...#........\n..##........\n.##########.\n..##........\n...#........\n........#...\n........##..\n.##########.\n........##..\n........#..."
        }
        Control::Move | Control::Settings | Control::Debug => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumb_in_the_left_quarter_moves_and_elsewhere_turns() {
        let mut t = TouchControls::default();
        t.viewport(1920, 1080);
        assert_eq!(t.control_at([0.1, 0.7]), Some(Control::Move));
        t.update(1, [0.1, 0.7], true, false);
        t.update(1, [0.1, 0.55], false, false);
        assert!(t.poll_state().left[1] > 0.5);
        t.update(2, [0.5, 0.4], true, false);
        let turn = t.update(2, [0.55, 0.4], false, false);
        assert!(turn[0] > 0.0);
    }

    #[test]
    fn jump_holds_south_until_let_go() {
        let mut t = TouchControls::default();
        t.viewport(1920, 1080);
        let jump = t.placement(Control::Jump).center;
        t.update(3, jump, true, false);
        assert!(t.poll_state().held(Button::South));
        t.update(3, jump, false, true);
        assert!(!t.poll_state().held(Button::South));
    }

    #[test]
    fn the_launchers_file_sets_what_it_names() {
        let mut s = Settings::default();
        s.apply_text(
            "# comment\nmode=dpad\ndynamic_joystick=0\nsensitivity=1.5\nbutton_scale=9\n\
             button_opacity=abc\nnonsense=1\nchat_button=false\nswap_jump_sneak=true\n",
        );
        assert_eq!(s.mode, Mode::Dpad);
        assert!(!s.dynamic_joystick);
        assert_eq!(s.sensitivity, 1.5);
        assert_eq!(s.button_scale, 3.0);
        assert_eq!(s.button_opacity, 1.0);
        assert!(s.swap_jump_sneak);
        assert!(!s.visible(Control::Chat));
        assert!(!s.apply("mode", "sideways"));
    }

    #[test]
    fn toggle_sneak_latches_on_a_tap() {
        let mut t = TouchControls::default();
        t.viewport(1920, 1080);
        t.settings.toggle_sneak = true;
        let sneak = t.placement(Control::Sneak).center;
        t.update(4, sneak, true, false);
        t.update(4, sneak, false, true);
        assert!(t.poll_state().held(Button::RightStick));
        t.update(5, sneak, true, false);
        t.update(5, sneak, false, true);
        assert!(!t.poll_state().held(Button::RightStick));
    }

    #[test]
    fn a_quick_tap_on_the_world_is_a_tap_in_every_mode() {
        for mode in [Mode::Crosshair, Mode::Tap, Mode::Dpad] {
            let mut t = TouchControls::default();
            t.viewport(1920, 1080);
            t.settings.mode = mode;
            t.update(7, [0.5, 0.4], true, false);
            t.update(7, [0.5, 0.4], false, true);
            assert!(t.take_world_tap(), "{mode:?}");
            assert!(!t.take_world_tap(), "a tap is taken once");
            // The tap itself presses nothing: the game turns it into an attack or a use.
            let state = t.poll_state();
            assert_eq!(state.triggers, [0.0, 0.0], "{mode:?}");
        }
    }

    #[test]
    fn a_tap_on_a_mob_attacks_and_elsewhere_follows_the_mode() {
        let mut t = TouchControls::default();
        assert_eq!(t.world_tap_action(true), Some(TapAction::Attack));
        assert_eq!(t.world_tap_action(false), None);
        t.settings.crosshair_gestures = true;
        assert_eq!(t.world_tap_action(false), Some(TapAction::Use));
        t.settings.crosshair_gestures = false;
        t.settings.mode = Mode::Tap;
        assert_eq!(t.world_tap_action(true), Some(TapAction::Attack));
        assert_eq!(t.world_tap_action(false), Some(TapAction::Use));
    }

    #[test]
    fn a_drag_or_a_hold_is_no_tap_and_the_hold_still_mines() {
        let mut t = TouchControls::default();
        t.viewport(1920, 1080);
        t.settings.mode = Mode::Tap;
        t.update(8, [0.5, 0.4], true, false);
        t.update(8, [0.6, 0.4], false, false);
        t.update(8, [0.6, 0.4], false, true);
        assert!(!t.take_world_tap());
        t.update(9, [0.5, 0.4], true, false);
        std::thread::sleep(HOLD_DELAY + Duration::from_millis(30));
        assert_eq!(t.poll_state().triggers[1], 1.0, "a long press attacks while held");
        t.update(9, [0.5, 0.4], false, true);
        assert!(!t.take_world_tap());
        assert_eq!(t.poll_state().triggers[1], 0.0);
    }

    #[test]
    fn a_controller_hides_the_controls_until_a_touch() {
        let mut t = TouchControls::default();
        assert!(!t.hidden());
        t.hide_for_controller();
        assert!(t.hidden());
        assert!(t.touch_started());
        assert!(!t.hidden());
        assert!(!t.touch_started());
        t.hide_for_controller();
        t.show();
        assert!(!t.hidden());
    }

    #[test]
    fn the_menu_back_button_sits_in_the_top_corner_and_scales() {
        let mut t = TouchControls::default();
        t.viewport(2400, 1080);
        let [x, y, w, h] = t.menu_back_rect();
        assert!(x + w <= 1.0 && x + w > 0.95, "right edge {}", x + w);
        assert!(y > 0.0 && y < 0.05);
        assert!((h - MENU_BACK_SIZE).abs() < 1e-6);
        assert!((w * t.aspect() - h).abs() < 1e-5, "square on screen");
        assert!(t.menu_back_at([x + w / 2.0, y + h / 2.0]));
        assert!(!t.menu_back_at([0.5, 0.5]));
        t.settings.button_scale = 2.0;
        assert!((t.menu_back_rect()[3] - 2.0 * MENU_BACK_SIZE).abs() < 1e-6);
        t.settings.left_handed = true;
        assert!(t.menu_back_rect()[0] < 0.05);
        t.settings.button_opacity = 0.0;
        assert_eq!(t.menu_back_opacity(), MENU_BACK_MIN_OPACITY);
        t.settings.button_opacity = 1.0;
        assert!(t.menu_back_opacity() > MENU_BACK_MIN_OPACITY);
    }

    #[test]
    fn hotbar_slots_follow_the_bar() {
        assert_eq!(hotbar_slot(427.0, 240.0, [213.5, 230.0]), Some(4));
        assert_eq!(hotbar_slot(427.0, 240.0, [213.5, 200.0]), None);
    }
}
