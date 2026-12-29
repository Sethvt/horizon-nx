// game-module-cfg: target_os = "android"
//! Always and Forever on Android: Luvy Duvy Settings > Touch Controls.
//!
//! The touch-control choices the launcher's Settings > Controls page used to hold, in the game's
//! own settings. They live in the app's `files/touch-controls.txt` (`HORIZON_PRIVATE`), the same
//! `key=value` lines the launcher wrote (`SettingsPage.touchControlsText`) and the game reads as it
//! starts (`android_controls::Settings::apply_text`). Each change rewrites that file and hands the
//! new settings to the touch controls at once (`android_touch.rs` takes them on its next poll).
use horizon_hooks::pages::{Act, Label, Page, Place, Row};
use std::sync::Mutex;
use horizon_client::android_controls::Settings;

const FILE: &str = "touch-controls.txt";

/// The control styles as the file names them, and their labels.
const MODES: [&str; 3] = ["crosshair", "tap", "dpad"];
const MODE_NAMES: [&str; 3] = [
    "Joystick + crosshair buttons",
    "Joystick + tap to use, hold to break",
    "D-pad",
];

/// A switch: its key, label, explanation, factory value, and the styles it applies to (empty: all).
/// The launcher's `SettingsPage.TOGGLES`, in its order.
struct Toggle {
    key: &'static str,
    title: &'static str,
    help: &'static str,
    def: bool,
    modes: &'static [&'static str],
}

const JOY: &[&str] = &["crosshair", "tap"];
const ALL: &[&str] = &[];

const TOGGLES: [Toggle; 15] = [
    Toggle { key: "dynamic_joystick", title: "Dynamic joystick", help: "The joystick appears under your thumb anywhere in the left side.", def: true, modes: JOY },
    Toggle { key: "sprint_button", title: "Sprint button", help: "Show a Sprint button.", def: true, modes: JOY },
    Toggle { key: "sprint_toggle", title: "Tap Sprint to toggle", help: "Sprint stays on until you tap it again.", def: false, modes: JOY },
    Toggle { key: "sprint_with_joystick", title: "Sprint by pushing the joystick fully", help: "Push past the joystick's edge to sprint (hides the Sprint button).", def: false, modes: JOY },
    Toggle { key: "swap_jump_sneak", title: "Swap Jump and Sneak", help: "Puts Sneak where Jump is on the D-pad.", def: false, modes: &["dpad"] },
    Toggle { key: "toggle_sneak", title: "Toggle sneak", help: "Tap Sneak to crouch and tap again to stand (double tap on the D-pad).", def: false, modes: ALL },
    Toggle { key: "split_controls", title: "Attack and Use buttons", help: "Show the crosshair's Attack and Use buttons with tap controls too.", def: false, modes: &["tap", "dpad"] },
    Toggle { key: "crosshair_gestures", title: "Tap and hold the world", help: "Tap to use and hold to break with crosshair buttons too.", def: false, modes: &["crosshair"] },
    Toggle { key: "attack_button_look", title: "Look while holding Attack or Use", help: "Dragging a finger on Attack or Use also turns the camera.", def: true, modes: ALL },
    Toggle { key: "invert_y", title: "Invert look up and down", help: "Dragging up looks down.", def: false, modes: ALL },
    Toggle { key: "left_handed", title: "Left-handed", help: "Mirrors the buttons left to right.", def: false, modes: ALL },
    Toggle { key: "shield_button", title: "Shield button", help: "A Use button while holding a shield.", def: true, modes: ALL },
    Toggle { key: "offhand_button", title: "Swap hands button", help: "Swaps the items in your hands.", def: false, modes: ALL },
    Toggle { key: "chat_button", title: "Chat button", help: "Show the Chat button at the top.", def: true, modes: ALL },
    Toggle { key: "perspective_button", title: "Perspective button", help: "Show the camera view button at the top.", def: true, modes: ALL },
];

/// A slider: key, label, range and factory value in percent (100 = factory). Written as a
/// multiplier (`1.00`), as the launcher wrote it.
struct Slider {
    key: &'static str,
    title: &'static str,
    min: i32,
    max: i32,
    def: i32,
}

const SLIDERS: [Slider; 3] = [
    Slider { key: "sensitivity", title: "Camera sensitivity", min: 10, max: 300, def: 100 },
    Slider { key: "button_scale", title: "Button size", min: 50, max: 200, def: 100 },
    Slider { key: "button_opacity", title: "Button opacity", min: 10, max: 100, def: 100 },
];

#[derive(Clone)]
struct Model {
    mode: usize,
    toggles: [bool; 15],
    sliders: [i32; 3],
}

impl Default for Model {
    fn default() -> Self {
        Self {
            mode: 0,
            toggles: std::array::from_fn(|i| TOGGLES[i].def),
            sliders: std::array::from_fn(|i| SLIDERS[i].def),
        }
    }
}

impl Model {
    /// The file's lines over the factory choices; what it doesn't say keeps the factory value.
    fn parse(text: &str) -> Self {
        let mut m = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim().to_ascii_lowercase());
            if key == "mode" {
                if let Some(i) = MODES.iter().position(|m| *m == value) {
                    m.mode = i;
                }
            } else if let Some(i) = TOGGLES.iter().position(|t| t.key == key) {
                match value.as_str() {
                    "1" | "true" | "on" | "yes" => m.toggles[i] = true,
                    "0" | "false" | "off" | "no" => m.toggles[i] = false,
                    _ => {}
                }
            } else if let Some(i) = SLIDERS.iter().position(|s| s.key == key) {
                if let Ok(v) = value.parse::<f32>()
                    && v.is_finite()
                {
                    let s = &SLIDERS[i];
                    m.sliders[i] = ((v * 100.0).round() as i32).clamp(s.min, s.max);
                }
            }
        }
        m
    }

    /// The file, in the launcher's format.
    fn text(&self) -> String {
        let mut out =
            String::from("# Always and Forever touch controls (Luvy Duvy Settings > Touch Controls)\n");
        out.push_str(&format!("mode={}\n", MODES[self.mode]));
        for (t, on) in TOGGLES.iter().zip(self.toggles) {
            out.push_str(&format!("{}={}\n", t.key, on));
        }
        for (s, v) in SLIDERS.iter().zip(self.sliders) {
            out.push_str(&format!("{}={:.2}\n", s.key, v as f32 / 100.0));
        }
        out
    }

    /// The switches that apply to the current style, as indices into `TOGGLES`.
    fn shown(&self) -> Vec<usize> {
        let mode = MODES[self.mode];
        (0..TOGGLES.len())
            .filter(|&i| TOGGLES[i].modes.is_empty() || TOGGLES[i].modes.contains(&mode))
            .collect()
    }
}

/// What a row of the page is.
enum Item {
    Heading,
    Mode,
    Toggle(usize),
    Slider(usize),
    Reset,
}

fn items(m: &Model) -> Vec<Item> {
    let mut items = vec![Item::Heading, Item::Mode];
    items.extend(m.shown().into_iter().map(Item::Toggle));
    items.extend((0..SLIDERS.len()).map(Item::Slider));
    items.push(Item::Reset);
    items
}

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("HORIZON_PRIVATE").map(|dir| std::path::Path::new(&dir).join(FILE))
}

/// The page's choices, read from the file the first time the page is asked for.
static MODEL: Mutex<Option<Model>> = Mutex::new(None);
/// New settings for the touch controls, waiting for their next poll.
static CHANGED: Mutex<Option<Settings>> = Mutex::new(None);

fn with_model<R>(f: impl FnOnce(&mut Model) -> R) -> R {
    let mut guard = MODEL.lock().unwrap_or_else(|e| e.into_inner());
    let model = guard.get_or_insert_with(|| {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| Model::parse(&text))
            .unwrap_or_default()
    });
    f(model)
}

/// Writes the file and hands the settings it makes to the touch controls.
fn save(m: &Model) {
    let text = m.text();
    if let Some(p) = path() {
        let tmp = p.with_extension("txt.tmp");
        let written = std::fs::write(&tmp, &text).and_then(|()| std::fs::rename(&tmp, &p));
        if let Err(e) = written {
            log::warn!("Touch Controls: couldn't write {}: {e}", p.display());
        }
    }
    let mut settings = Settings::default();
    settings.apply_text(&text);
    *CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = Some(settings);
}

/// The settings the page changed since the last call, for `android_touch_pad`.
pub(super) fn take_changed() -> Option<Settings> {
    CHANGED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

pub(super) struct TouchPage;
pub(super) static PAGE: TouchPage = TouchPage;

impl Page for TouchPage {
    fn id(&self) -> &'static str {
        "always-and-forever.touch_controls"
    }
    fn title(&self) -> &'static str {
        "Touch Controls"
    }
    fn place(&self) -> Place {
        Place::HorizonSettings
    }
    fn rows(&self, rows: &mut Vec<Row>) {
        with_model(|m| {
            for item in items(m) {
                rows.push(match item {
                    Item::Heading => Row::Heading("Touch Controls"),
                    Item::Mode => Row::Cycle {
                        label: "Control style",
                        value: Label::Value(MODE_NAMES[m.mode].to_owned()),
                    },
                    Item::Toggle(i) => Row::Toggle {
                        label: TOGGLES[i].title,
                        on: m.toggles[i],
                    },
                    Item::Slider(i) => {
                        let s = &SLIDERS[i];
                        let v = m.sliders[i];
                        Row::Slider {
                            label: s.title,
                            value: (v - s.min) as f32 / (s.max - s.min) as f32,
                            text: Label::Value(format!("{v}%")),
                        }
                    }
                    Item::Reset => Row::button("Reset touch controls"),
                });
            }
        });
    }
    fn act(&self, row: usize, act: Act) {
        with_model(|m| {
            let list = items(m);
            let Some(item) = list.get(row) else {
                return;
            };
            match (item, act) {
                (Item::Mode, Act::Press) => m.mode = (m.mode + 1) % MODES.len(),
                (Item::Mode, Act::PressBack) => m.mode = (m.mode + MODES.len() - 1) % MODES.len(),
                (Item::Toggle(i), Act::Press | Act::PressBack) => m.toggles[*i] = !m.toggles[*i],
                (Item::Slider(i), Act::Slide(at)) => {
                    let s = &SLIDERS[*i];
                    let v = s.min as f32 + at.clamp(0.0, 1.0) * (s.max - s.min) as f32;
                    m.sliders[*i] = (((v / 5.0).round() * 5.0) as i32).clamp(s.min, s.max);
                }
                (Item::Reset, Act::Press) => *m = Model::default(),
                _ => return,
            }
            save(m);
        });
    }
    fn tooltip(&self, row: usize) -> Option<Label> {
        with_model(|m| match items(m).get(row)? {
            Item::Mode => Some(Label::Value(
                "How the touch controls play: a joystick with crosshair buttons, a joystick with tap to use and hold to break, or the classic D-pad.".to_owned(),
            )),
            Item::Toggle(i) => Some(Label::Value(TOGGLES[*i].help.to_owned())),
            Item::Reset => Some(Label::Value("Puts every touch control choice back to its factory value.".to_owned())),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_round_trips_in_the_launchers_format() {
        let mut m = Model::default();
        m.mode = 2;
        m.toggles[10] = true;
        m.sliders[0] = 150;
        let text = m.text();
        assert!(text.contains("mode=dpad\n"));
        assert!(text.contains("left_handed=true\n"));
        assert!(text.contains("sensitivity=1.50\n"));
        let back = Model::parse(&text);
        assert_eq!((back.mode, back.toggles, back.sliders), (m.mode, m.toggles, m.sliders));
    }
}
