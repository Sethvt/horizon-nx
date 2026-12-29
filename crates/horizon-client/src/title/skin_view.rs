//! Always and Forever: the player's own 3D skin on the right of the title screen's main page, their
//! name above it, turned by dragging it with the mouse or a finger (Seth's request, like
//! Sunrise 26.3's, without its Customize button). The game draws it (`Game::draw_title_skin`,
//! with the inventory preview's player model and the signed-in Ely.by skin); this keeps where it
//! is and how far it has been turned, and takes the title's press, drag and release.
use std::sync::Mutex;

struct State {
    /// Where it was last laid out (x0, y0, x1, y1, GUI pixels).
    rect: [f32; 4],
    /// Its turn, degrees.
    yaw: f32,
    /// The pointer's x while a drag that began on it lasts.
    drag: Option<f32>,
}

static STATE: Mutex<State> = Mutex::new(State {
    rect: [0.0; 4],
    yaw: 22.0,
    drag: None,
});

/// Degrees turned per GUI pixel dragged.
const TURN: f32 = 1.6;

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The box the model stands in on a GUI `w` x `h` (right of the main buttons, its feet beside
/// Options and Quit Game), its size (GUI pixels a block) and its turn. None when the room right
/// of the buttons is too narrow for it.
pub fn layout(w: f32, h: f32) -> Option<([f32; 4], f32, f32)> {
    let left = (w / 2.0 + 100.0 + 8.0).floor();
    let right = w - 6.0;
    let room = right - left;
    if room < 36.0 || h < 120.0 {
        return None;
    }
    let size = (room / 1.4).min(h * 0.4 / 1.8).clamp(12.0, 72.0);
    // `TitleScreen.init`: the buttons from `height / 4 + 48`, Options and Quit Game 72 + 12 below.
    let foot = (h / 4.0 + 48.0 + 84.0 + 20.0).min(h - 16.0 - 0.1 * size);
    let rect = [left, foot - 1.9 * size, right, foot + 0.1 * size];
    let mut s = state();
    s.rect = rect;
    Some((rect, size, s.yaw))
}

/// A press at (`x`, `y`) on the main page: true when it lands on the model, which then turns
/// with the drag.
pub fn press(x: f32, y: f32) -> bool {
    let mut s = state();
    let [x0, y0, x1, y1] = s.rect;
    let inside = x1 > x0 && (x0..x1).contains(&x) && (y0..y1).contains(&y);
    if inside {
        s.drag = Some(x);
    }
    inside
}

/// The pointer moved with the button held: true when it turned the model.
pub fn drag(x: f32) -> bool {
    let mut s = state();
    let Some(last) = s.drag else {
        return false;
    };
    s.yaw = (s.yaw + (x - last) * TURN).rem_euclid(360.0);
    s.drag = Some(x);
    true
}

/// The button was let go.
pub fn release() {
    state().drag = None;
}
