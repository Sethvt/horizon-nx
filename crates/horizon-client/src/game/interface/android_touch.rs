// game-module-cfg: target_os = "android"
// Adapted from Horizon Android at fa548eb7abe91c194d3780e4580b9746323cd606 (MIT), through
// Starling 0.9.2 (sunrise-client-gameplay/src/game/starling/touch and window_handler.rs).
// Copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// See THIRD_PARTY_NOTICES.md and LICENSE.
//! Always and Forever on Android: fingers and the phone's window.
//!
//! In the world, fingers play the touch controls (`horizon_client::android_controls`): their pad
//! joins the controllers' in `poll_pads`, a drag turns the camera as the grabbed mouse does, and
//! a tap on the hotbar picks its slot. Over a screen (the title, menus, the inventory, chat), one
//! finger is the mouse: it moves the pointer, presses the left button where it lands and lets go
//! where it lifts, so buttons, slots and sliders work as with a mouse. The phone's Back key is
//! Escape, and so is the Back button drawn in the top corner over a screen in a world (the
//! inventory, a chest, the pause menu: containers have no close button of their own). A short
//! tap on the world hits the mob under the crosshair at once (`TapAction`). While a physical
//! controller plays, the touch controls hide; the first touch brings them back and hands the
//! menus back to the finger. The window's surface goes with Android's Suspended and comes back
//! with Resumed.
use super::*;
use horizon_client::android_controls::{
    Settings, TapAction, TouchControls, camera_counts, hotbar_slot,
};
use std::cell::RefCell;

/// The launcher's control settings (Settings > Controls), written next to `launch-args.txt`.
const TOUCH_SETTINGS: &str = "touch-controls.txt";

/// The touch settings the launcher wrote into the app's files folder (`HORIZON_PRIVATE`, set by
/// horizon-android before the game starts), over the factory ones. A missing file or key keeps
/// the factory value.
fn launcher_touch_settings() -> Settings {
    let mut settings = Settings::default();
    let Some(dir) = std::env::var_os("HORIZON_PRIVATE") else {
        return settings;
    };
    let path = std::path::Path::new(&dir).join(TOUCH_SETTINGS);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            settings.apply_text(&text);
            horizon_client::android_host::progress(&format!(
                "touch: settings from {} ({:?})",
                path.display(),
                settings.mode
            ));
        }
        Err(_) => horizon_client::android_host::progress("touch: factory settings"),
    }
    settings
}

/// The touch state of the game on this thread (the phone runs one game, on the activity's
/// thread).
struct TouchState {
    controls: TouchControls,
    /// The finger playing the mouse over a screen, while it is down.
    pointer: Option<u64>,
    /// The device of the last touch, for the mouse events the pointer finger makes.
    device: Option<winit::event::DeviceId>,
    /// The finger on the menu Back button, while it is down: lifted on it, it backs out.
    back: Option<u64>,
}

impl Default for TouchState {
    fn default() -> Self {
        let mut controls = TouchControls::default();
        controls.settings = launcher_touch_settings();
        Self {
            controls,
            pointer: None,
            device: None,
            back: None,
        }
    }
}

thread_local! {
    static TOUCH: RefCell<TouchState> = RefCell::new(TouchState::default());
}

/// The phone's Back key as Escape (pause, close a screen, back out of a menu); winit reports it
/// as the browser's Back, which no binding knows.
pub(super) fn android_back_as_escape(mut event: WindowEvent) -> WindowEvent {
    use winit::keyboard::{Key, NamedKey};
    if let WindowEvent::KeyboardInput { event: key, .. } = &mut event
        && key.logical_key == Key::Named(NamedKey::BrowserBack)
    {
        key.logical_key = Key::Named(NamedKey::Escape);
        key.physical_key = PhysicalKey::Code(KeyCode::Escape);
        key.text = None;
    }
    event
}

impl Game<'_> {
    /// The world is on screen with nothing over it: fingers play the controls.
    fn touch_playing(&self) -> bool {
        self.title.is_none() && self.screen == Screen::Playing && self.player.is_some()
    }
    /// The Back button shows over a screen in a world (not the title's own screens, which have
    /// their Back and Cancel buttons), unless a controller plays.
    fn touch_back_shown(&self) -> bool {
        !self.touch_playing()
            && self.player.is_some()
            && self.pad_in_menu()
            && !TOUCH.with(|t| t.borrow().controls.hidden())
    }
    /// A controller connected or sent input: the touch controls hide until the next touch.
    pub(super) fn android_touch_controller_active(&mut self) {
        TOUCH.with(|t| t.borrow_mut().controls.hide_for_controller());
    }
    /// The controller that played went away: the touch controls come back.
    pub(super) fn android_touch_controller_gone(&mut self) {
        TOUCH.with(|t| t.borrow_mut().controls.show());
    }
    /// The drawable surface's size in pixels.
    fn touch_surface(&self) -> [u32; 2] {
        match (&self.renderer, &self.window) {
            (Some(r), _) => [r.config.width.max(1), r.config.height.max(1)],
            (None, Some(w)) => {
                let size = w.inner_size();
                [size.width.max(1), size.height.max(1)]
            }
            (None, None) => [1, 1],
        }
    }
    /// winit's `Touch`, before anything else sees the event.
    pub(super) fn android_touch(
        &mut self,
        event_loop: &dyn EventLoopCtl,
        id: WindowId,
        touch: winit::event::Touch,
    ) {
        use winit::event::TouchPhase;
        let size = self.touch_surface();
        let point = [
            (touch.location.x / f64::from(size[0])) as f32,
            (touch.location.y / f64::from(size[1])) as f32,
        ];
        let started = touch.phase == TouchPhase::Started;
        let ended = matches!(touch.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let playing = self.touch_playing();
        let (owned, pointer, back) = TOUCH.with(|t| {
            let mut t = t.borrow_mut();
            t.device = Some(touch.device_id);
            t.controls.viewport(size[0], size[1]);
            if started {
                // A finger on the screen: the controls show again.
                t.controls.touch_started();
            }
            (t.controls.owns_pointer(touch.id), t.pointer, t.back)
        });
        self.last_input = Instant::now();
        // The finger takes over from a controller: the menus' cursor and the pad's held buttons
        // let go, as when the mouse moves on a computer.
        if started && self.pad.in_use {
            self.pad_yield_input(event_loop);
        }
        // The Back button over a screen: Escape when the finger lifts on it.
        if back == Some(touch.id) {
            if ended {
                let on_it = TOUCH.with(|t| {
                    let mut t = t.borrow_mut();
                    t.back = None;
                    t.controls.menu_back_at(point)
                });
                if on_it && !self.touch_playing() && let Err(e) = self.pad_back() {
                    log::warn!("touch: Back: {e}");
                }
            }
            return;
        }
        if started
            && !playing
            && !owned
            && pointer.is_none()
            && self.touch_back_shown()
            && TOUCH.with(|t| t.borrow().controls.menu_back_at(point))
        {
            TOUCH.with(|t| t.borrow_mut().back = Some(touch.id));
            return;
        }
        // The finger that is the mouse stays the mouse until it lifts, whatever opens.
        if pointer == Some(touch.id) || (!owned && !playing) {
            self.touch_pointer(event_loop, id, touch, started, ended, pointer);
            return;
        }
        if !playing && !owned {
            return;
        }
        // A tap on the hotbar picks its slot, as a number key does.
        if started && playing {
            let gui = Self::gui_metrics(size, self.settings.gui_scale_inputs());
            let at = [point[0] * gui.width, point[1] * gui.height];
            if let Some(slot) = hotbar_slot(gui.width, gui.height, at)
                && TOUCH.with(|t| t.borrow().controls.control_at(point).is_none())
            {
                if !self.spectator() {
                    self.selected = slot;
                }
                TOUCH.with(|t| t.borrow_mut().controls.ignore(touch.id));
                return;
            }
        }
        let turn = TOUCH.with(|t| {
            let mut t = t.borrow_mut();
            t.controls.viewport(size[0], size[1]);
            t.controls.update(touch.id, point, started, ended)
        });
        if playing && turn != [0.0; 2] {
            let settings = TOUCH.with(|t| t.borrow().controls.settings.clone());
            let [dx, dy] = camera_counts(turn, size[0], size[1], &settings);
            // MouseHandler.onMove with the pointer grabbed: applied once per frame.
            self.mouse.add_motion(dx, dy);
        }
    }
    /// One finger as the mouse over a screen: the pointer moves where it is, the left button goes
    /// down where it lands and up where it lifts.
    fn touch_pointer(
        &mut self,
        event_loop: &dyn EventLoopCtl,
        id: WindowId,
        touch: winit::event::Touch,
        started: bool,
        ended: bool,
        pointer: Option<u64>,
    ) {
        if started && pointer.is_some() {
            // A second finger while one is the mouse: ignored.
            return;
        }
        let device_id = touch.device_id;
        let moved = WindowEvent::CursorMoved {
            device_id,
            position: touch.location,
        };
        self.handle_window_event(event_loop, id, moved, input_trace::InputOrigin::User);
        if started {
            TOUCH.with(|t| t.borrow_mut().pointer = Some(touch.id));
            self.handle_window_event(
                event_loop,
                id,
                WindowEvent::MouseInput {
                    device_id,
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                },
                input_trace::InputOrigin::User,
            );
        } else if ended {
            TOUCH.with(|t| t.borrow_mut().pointer = None);
            self.handle_window_event(
                event_loop,
                id,
                WindowEvent::MouseInput {
                    device_id,
                    state: ElementState::Released,
                    button: MouseButton::Left,
                },
                input_trace::InputOrigin::User,
            );
        }
    }
    /// The touch controls' pad for this poll (`poll_pads` joins it to the controllers'). Over a
    /// screen the controls hold nothing: a screen that opened under a finger lets go of it.
    pub(super) fn android_touch_pad(&mut self) -> horizon_client::gamepad::PadState {
        let playing = self.touch_playing();
        let sneaking = self.keys.held(horizon_client::actions::Action::Sneak);
        let flying = self
            .player
            .as_ref()
            .is_some_and(|p| p.flying);
        let (mut state, tap) = TOUCH.with(|t| {
            let mut t = t.borrow_mut();
            let controls = &mut t.controls;
            controls.in_menu = !playing;
            controls.sneaking = sneaking;
            controls.toggle_crouch = self.settings.toggle_crouch;
            controls.set_vertical_movement(flying);
            if !playing && controls.has_fingers() {
                controls.clear();
            }
            let tap = controls.take_world_tap();
            (controls.poll_state(), tap)
        });
        // A short tap on the world: on a mob it is a left click now (Starling's tap on a mob,
        // `remote_start_attack`), with no hold to wait for; elsewhere the mode decides. The
        // trigger is pressed for this one poll, and the pad holds its release for a tick.
        if tap && playing {
            let on_entity = self.pick_entity_hit().is_some();
            let action = TOUCH.with(|t| t.borrow().controls.world_tap_action(on_entity));
            match action {
                Some(TapAction::Attack) => state.triggers[1] = 1.0,
                Some(TapAction::Use) => state.triggers[0] = 1.0,
                None => {}
            }
        }
        state
    }
    /// The touch controls over the world's HUD, or the Back button over a screen.
    pub(super) fn android_touch_draw(&mut self, batch: &mut HudBatch) {
        let playing = self.touch_playing();
        let back = !playing && self.touch_back_shown();
        if !playing && !back {
            return;
        }
        let size = self.touch_surface();
        TOUCH.with(|t| {
            let mut t = t.borrow_mut();
            t.controls.viewport(size[0], size[1]);
            if playing {
                t.controls.draw(batch, &self.gui.atlas);
            } else {
                let held = t.back.is_some();
                t.controls.draw_menu_back(batch, &self.gui.atlas, held);
            }
        });
    }
    /// Android took the window away: its surface goes now, while the native window still
    /// exists, and every finger lets go.
    pub(super) fn android_window_suspended(&mut self) {
        horizon_client::android_host::progress("game: suspended, surface dropped");
        if let Some(renderer) = &mut self.renderer {
            renderer.suspend();
        }
        TOUCH.with(|t| {
            let mut t = t.borrow_mut();
            t.controls.clear();
            t.pointer = None;
            t.back = None;
        });
        // A controller's releases while the window is gone never come: nothing stays held.
        horizon_client::android_pads::release_all();
    }
    /// Android gave the window back: a new surface on it, at its size now, and a frame.
    pub(super) fn android_window_resumed(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let size = window.inner_size();
        horizon_client::android_host::progress(&format!(
            "game: resumed at {}x{}",
            size.width, size.height
        ));
        if let Some(renderer) = &mut self.renderer
            && renderer.detached
            && let Err(e) = renderer.resume(size.width, size.height)
        {
            horizon_client::android_host::progress(&format!(
                "game: the window's surface did not come back: {e}"
            ));
        }
        window.request_redraw();
    }
}
