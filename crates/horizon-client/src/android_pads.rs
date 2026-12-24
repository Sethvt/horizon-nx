//! Physical controllers on Android (Xbox, PlayStation, generic Bluetooth HID), the way Starling
//! reads them: gilrs has no Android backend, and winit 0.30's Android backend makes touches of a
//! controller's sticks and unknown keys of its buttons. The patched winit (third_party/winit)
//! hands each input event to [`hook`] before it does; a controller's key and joystick events are
//! taken here, kept as `horizon_client_input::gamepad::android::AndroidPads`, and answered as
//! handled, so winit never sees them. Taken, a pad's B (`KEYCODE_BUTTON_B`, or the Back a few pads
//! send for it) never reaches android_touch.rs's Back-as-Escape, and Android makes no fallback
//! Back of it.
//!
//! The game reads them in its pad path (game/interface/pad, `Pads::read`), merged with the touch
//! controls, so menus, play, prompts and connection notices all go through its own bindings.
//!
//! A controller's name and USB ids (for its glyphs) and whether Android still knows it come from
//! `android.view.InputDevice` through JNI, which needs `unsafe`; crates/horizon-android does that
//! and hands it over with [`set_describer`].
use horizon_client_input::gamepad::PadState;
use horizon_client_input::gamepad::android::{self as pad, AndroidPads, Axes};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use winit::platform::android::activity::InputStatus;
use winit::platform::android::activity::input::{Axis, InputEvent, KeyAction, KeyEvent, MotionEvent};

/// What Android says of a controller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PadInfo {
    pub name: String,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
}

/// A controller's [`PadInfo`] by Android's device id, `None` once Android no longer knows it.
pub type Describer = fn(i32) -> Option<PadInfo>;

/// How often the controllers heard from are checked for still being there (a call into Java each).
const GONE_CHECK: Duration = Duration::from_secs(2);

struct Known {
    device: i32,
    info: PadInfo,
}

struct State {
    pads: AndroidPads,
    known: Vec<Known>,
    last_check: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    pads: AndroidPads::new(),
    known: Vec::new(),
    last_check: None,
});
static DESCRIBER: OnceLock<Describer> = OnceLock::new();

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The JNI side (crates/horizon-android), once at the start.
pub fn set_describer(describer: Describer) {
    let _ = DESCRIBER.set(describer);
}

fn describe(device: i32) -> Option<PadInfo> {
    match DESCRIBER.get() {
        Some(describe) => describe(device),
        None => Some(PadInfo {
            name: format!("Controller {device}"),
            ..PadInfo::default()
        }),
    }
}

/// Gives winit the hook (before the event loop is built; the first one set stays).
pub fn install() {
    winit::platform::android::set_input_hook(hook);
}

/// The hook: a controller's events are taken (handled); the others go on to winit.
fn hook(event: &InputEvent<'_>) -> Option<InputStatus> {
    match event {
        InputEvent::KeyEvent(key) => key_input(key),
        InputEvent::MotionEvent(motion) => motion_input(motion),
        _ => None,
    }
}

fn key_input(key: &KeyEvent<'_>) -> Option<InputStatus> {
    let source: u32 = key.source().into();
    let code = u32::from(key.key_code()) as i32;
    let button = pad::pad_key(source, code)?;
    let down = match key.action() {
        KeyAction::Down => true,
        KeyAction::Up => false,
        // Neither a press nor a release, but still the pad's: winit must not make a key of it.
        _ => return Some(InputStatus::Handled),
    };
    state().pads.key(key.device_id(), button, down);
    Some(InputStatus::Handled)
}

fn motion_input(motion: &MotionEvent<'_>) -> Option<InputStatus> {
    let source: u32 = motion.source().into();
    if !pad::joystick(source) {
        return None;
    }
    if motion.pointer_count() > 0 {
        let pointer = motion.pointer_at_index(0);
        let axis = |a| pointer.axis_value(a);
        let axes = Axes {
            x: axis(Axis::X),
            y: axis(Axis::Y),
            z: axis(Axis::Z),
            rz: axis(Axis::Rz),
            hat_x: axis(Axis::HatX),
            hat_y: axis(Axis::HatY),
            ltrigger: axis(Axis::Ltrigger),
            rtrigger: axis(Axis::Rtrigger),
            brake: axis(Axis::Brake),
            gas: axis(Axis::Gas),
        };
        state().pads.motion(motion.device_id(), axes);
    }
    Some(InputStatus::Handled)
}

/// What changed since the last [`poll`], and what plays now.
#[derive(Clone, Debug, Default)]
pub struct Poll {
    /// Controllers heard from for the first time.
    pub connected: Vec<PadInfo>,
    /// Controllers Android no longer knows; `true` for the one that was playing.
    pub disconnected: Vec<bool>,
    /// The controller used last, its id, what Android says of it, and its state.
    pub active: Option<(i32, PadInfo, PadState)>,
    /// A controller that is there, when none was used yet (for the settings screen).
    pub first: Option<PadInfo>,
}

/// Once per game poll.
pub fn poll() -> Poll {
    let mut out = Poll::default();
    let mut s = state();
    for device in s.pads.take_new() {
        let info = describe(device).unwrap_or_default();
        log::info!(
            "Controller connected: {} (vendor {:?}, product {:?}, Android device {device})",
            info.name,
            info.vendor,
            info.product
        );
        out.connected.push(info.clone());
        s.known.push(Known { device, info });
    }
    let now = Instant::now();
    if DESCRIBER.get().is_some()
        && s.last_check.is_none_or(|at| now.duration_since(at) >= GONE_CHECK)
    {
        s.last_check = Some(now);
        let gone: Vec<i32> = s
            .known
            .iter()
            .map(|k| k.device)
            .filter(|d| describe(*d).is_none())
            .collect();
        for device in gone {
            log::info!("Controller disconnected: Android device {device}");
            out.disconnected.push(s.pads.remove(device));
            s.known.retain(|k| k.device != device);
        }
    }
    let info_of = |s: &State, device: i32| {
        s.known
            .iter()
            .find(|k| k.device == device)
            .map(|k| k.info.clone())
            .unwrap_or_default()
    };
    out.active = s
        .pads
        .active()
        .map(|(device, state)| (device, info_of(&s, device), state));
    out.first = s.known.first().map(|k| k.info.clone());
    out
}

/// Every controller lets go (the window went away): no button stays held across it.
pub fn release_all() {
    state().pads.release_all();
}
