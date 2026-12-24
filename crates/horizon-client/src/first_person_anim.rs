//! First-person animations (Always and Forever): procedural motion layered on top of vanilla's
//! first-person hand and held-item poses. Nothing here replaces a vanilla pose; it adds a small
//! view-space transform per hand, eased with springs, for:
//!
//! - attack swings that cycle through three clips (a diagonal slash, a backhand sweep and an
//!   overhead chop) and a heavier critical-hit swing,
//! - mining loops that differ by tool (pickaxe forward swing, axe side chop, shovel dig),
//! - a reach forward when a block is placed or an item used on something,
//! - an eating and drinking bob,
//! - walking sway and a sprinting arm pump,
//! - camera-turn lag (inertia) of the held item,
//! - an item inspect on a key.
//!
//! The clips are driven by the vanilla swing progress, so their timing always matches the hit
//! and mining cadence the game already has (and works the same for clicks, controllers and
//! taps on Android's touch controls, which all start the same swing).
//!
//! Original procedural curves; the settings are `horizonFirstPersonAnimations` and
//! `horizonFirstPersonAnimationIntensity` in `options.txt`.
use crate::first_person::Hand;
use glam::{Mat4, Vec3};
use std::time::Instant;

/// What the held item is, for the mining loop and the attack clips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolKind {
    #[default]
    Empty,
    Sword,
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    /// A mace, trident or other heavy weapon: swings like an axe in combat.
    Heavy,
    Other,
}
impl ToolKind {
    pub fn of(item: Option<&str>) -> Self {
        let Some(id) = item else {
            return ToolKind::Empty;
        };
        let id = id.trim_start_matches("minecraft:");
        if id.ends_with("_sword") {
            ToolKind::Sword
        } else if id.ends_with("_pickaxe") {
            ToolKind::Pickaxe
        } else if id.ends_with("_axe") {
            ToolKind::Axe
        } else if id.ends_with("_shovel") {
            ToolKind::Shovel
        } else if id.ends_with("_hoe") {
            ToolKind::Hoe
        } else if id == "mace" || id == "trident" {
            ToolKind::Heavy
        } else {
            ToolKind::Other
        }
    }
}

/// Why the current swing started, decided when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clip {
    #[default]
    None,
    /// An attack swing: clip 0, 1 or 2 of the cycle.
    Attack(u8),
    Critical,
    Mine(ToolKind),
    Place,
}

/// What one frame tells the animation about the player.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput {
    pub enabled: bool,
    /// 0..2, 1 is the designed strength.
    pub intensity: f32,
    /// `Game::swings_started`: a change is a new swing.
    pub swings_started: u32,
    /// The current swing is the off hand's.
    pub swing_off_hand: bool,
    /// Whether a swing is playing.
    pub swinging: bool,
    /// A block is being broken (`Destroying.active`).
    pub mining: bool,
    /// Off the ground and falling, as `Player.canCriticalAttack` reads it (charge aside).
    pub falling: bool,
    /// The attack charge delay in seconds (`attack_strength::delay` / 20).
    pub charge_seconds: f32,
    /// The main hand's item id.
    pub main_tool: ToolKind,
    /// The interpolated walked distance (`walkDist`) and bob (`bob`, 0..0.1).
    pub walk: f32,
    pub bob: f32,
    pub sprinting: bool,
    /// The view's yaw and pitch in degrees.
    pub yaw: f32,
    pub pitch: f32,
    /// The inspect key is held (a press starts the inspect).
    pub inspect_down: bool,
    /// The selected hotbar slot: a change ends an inspect.
    pub main_slot: usize,
    /// A hand is using an item (eating, drawing a bow): no inspect then.
    pub using: bool,
}

/// A critically damped-ish spring toward a target, frame-rate independent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    fn step(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) -> f32 {
        // Semi-implicit Euler in small sub-steps keeps it stable at low frame rates.
        let steps = ((dt / 0.008).ceil() as i32).clamp(1, 16);
        let h = dt / steps as f32;
        for _ in 0..steps {
            let a = stiffness * (target - self.x) - damping * self.v;
            self.v += a * h;
            self.x += self.v * h;
        }
        self.x
    }
}

const INSPECT_SECONDS: f32 = 2.4;

/// The per-player animation state (kept by the game next to the swing).
#[derive(Clone, Debug, Default)]
pub struct FirstPersonAnim {
    last_frame: Option<Instant>,
    last_swings: u32,
    /// The `swings_started` value right after the last swing a use started.
    use_swing: Option<u32>,
    inspect_was_down: bool,
    last_main: (usize, ToolKind),
    clip: Clip,
    clip_off_hand: bool,
    next_attack: u8,
    last_attack: Option<Instant>,
    // Camera-turn inertia.
    last_view: Option<[f32; 2]>,
    yaw_lag: Spring,
    pitch_lag: Spring,
    // Smoothed walking and sprinting weights.
    walk_weight: Spring,
    sprint_weight: Spring,
    // Item inspect: seconds since it started, None when not inspecting.
    inspect: Option<f32>,
    // A clock for the eating bob.
    clock: f32,
    // The frame's inputs the pose reads.
    input: FrameInput,
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn ease_out_cubic(t: f32) -> f32 {
    let t = 1.0 - t.clamp(0.0, 1.0);
    1.0 - t * t * t
}
/// A swing curve over progress `p` (0..1): pulls back by `windup` for the first `w` of the swing,
/// strikes through to 1 by `s`, then settles back to 0.
fn strike(p: f32, w: f32, s: f32, windup: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    if p < w {
        -windup * ease_in_out(p / w)
    } else if p < s {
        let t = ease_out_cubic((p - w) / (s - w));
        -windup + (1.0 + windup) * t
    } else {
        1.0 - ease_in_out((p - s) / (1.0 - s))
    }
}
/// A smooth bump over `p`: 0 at both ends, 1 in the middle.
fn bump(p: f32) -> f32 {
    (p.clamp(0.0, 1.0) * std::f32::consts::PI).sin()
}

/// A view-space pose offset: rotations (degrees, about X, Y and Z) around the hand, then a move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    rot: Vec3,
    pos: Vec3,
}
impl std::ops::AddAssign for Pose {
    fn add_assign(&mut self, o: Pose) {
        self.rot += o.rot;
        self.pos += o.pos;
    }
}
impl std::ops::Mul<f32> for Pose {
    type Output = Pose;
    fn mul(self, k: f32) -> Pose {
        Pose {
            rot: self.rot * k,
            pos: self.pos * k,
        }
    }
}
fn pose(rx: f32, ry: f32, rz: f32, x: f32, y: f32, z: f32) -> Pose {
    Pose {
        rot: Vec3::new(rx, ry, rz),
        pos: Vec3::new(x, y, z),
    }
}

impl FirstPersonAnim {
    /// A use (placing a block, using an item on something) swung the hand: `swings` is
    /// `swings_started` after it.
    pub fn note_use_swing(&mut self, swings: u32) {
        self.use_swing = Some(swings);
    }
    /// Advances the springs and clips by the time since the last frame.
    pub fn update(&mut self, input: FrameInput) {
        let now = Instant::now();
        let dt = self
            .last_frame
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32())
            .min(0.1);
        self.last_frame = Some(now);
        self.clock = (self.clock + dt) % 3600.0;
        // A new swing: decide its clip once, from what started it.
        if input.swings_started != self.last_swings {
            self.last_swings = input.swings_started;
            self.clip_off_hand = input.swing_off_hand;
            self.clip = if self.use_swing == Some(input.swings_started) {
                Clip::Place
            } else if input.mining {
                Clip::Mine(input.main_tool)
            } else {
                let charged = self.last_attack.is_none_or(|t| {
                    now.duration_since(t).as_secs_f32() >= input.charge_seconds * 0.9
                });
                self.last_attack = Some(now);
                if input.falling && charged {
                    Clip::Critical
                } else {
                    let clip = self.next_attack;
                    self.next_attack = (self.next_attack + 1) % 3;
                    Clip::Attack(clip)
                }
            };
            // Swinging ends an inspect.
            self.inspect = None;
        }
        if !input.swinging {
            self.clip = Clip::None;
        }
        // The inspect: on the key, while nothing else is going on.
        let pressed = input.inspect_down && !self.inspect_was_down;
        self.inspect_was_down = input.inspect_down;
        if pressed && !input.using && !input.swinging {
            self.inspect = Some(0.0);
        }
        let main = (input.main_slot, input.main_tool);
        let main_changed = main != self.last_main;
        self.last_main = main;
        if main_changed || input.using {
            self.inspect = None;
        }
        if let Some(t) = &mut self.inspect {
            *t += dt;
            if *t >= INSPECT_SECONDS {
                self.inspect = None;
            }
        }
        // The camera-turn lag: the item trails the turn and springs back.
        let view = [input.yaw, input.pitch];
        let (mut yaw_target, mut pitch_target) = (0.0, 0.0);
        if let Some([yaw, pitch]) = self.last_view
            && dt > 0.0
        {
            let mut d_yaw = (view[0] - yaw) % 360.0;
            if d_yaw > 180.0 {
                d_yaw -= 360.0;
            } else if d_yaw < -180.0 {
                d_yaw += 360.0;
            }
            // Degrees per second, scaled to a lag of a few degrees.
            yaw_target = (-d_yaw / dt * 0.012).clamp(-9.0, 9.0);
            pitch_target = (-(view[1] - pitch) / dt * 0.010).clamp(-7.0, 7.0);
        }
        if dt > 0.0 || self.last_view.is_none() {
            self.last_view = Some(view);
        }
        self.yaw_lag.step(yaw_target, 120.0, 14.0, dt);
        self.pitch_lag.step(pitch_target, 120.0, 14.0, dt);
        let walking = (input.bob / 0.1).clamp(0.0, 1.0);
        self.walk_weight.step(walking, 60.0, 15.0, dt);
        self.sprint_weight.step(
            f32::from(u8::from(input.sprinting && walking > 0.3)),
            40.0,
            12.0,
            dt,
        );
        self.input = input;
    }

    /// The view-space transform for `hand` (drawn on the `left` arm or the right), to multiply
    /// in between the view and vanilla's hand pose. `swing` is the vanilla swing progress of
    /// this hand (0 when it isn't the swinging hand); `eating` that this hand is eating or
    /// drinking. Identity when the animations are off.
    pub fn hand_transform(&self, hand: Hand, left: bool, swing: f32, eating: bool) -> Mat4 {
        let input = &self.input;
        if !input.enabled || input.intensity <= 0.0 {
            return Mat4::IDENTITY;
        }
        let k = input.intensity.clamp(0.0, 2.0);
        let mut p = Pose::default();
        // The swing clips, on the hand that swings.
        if (hand == Hand::Off) == self.clip_off_hand && input.swinging && swing > 0.0 {
            p += self.clip_pose(swing);
        }
        // Eating and drinking: a quick bob and a little wobble toward the mouth.
        if eating {
            let t = self.clock * 13.0;
            p += pose(
                3.0 * t.sin(),
                0.0,
                2.5 * (t * 0.5).sin(),
                0.0,
                0.018 * t.sin().abs() - 0.006,
                0.0,
            );
        }
        // Walking: a soft figure eight; sprinting: the arm pumps and the item tips forward.
        let walk = self.walk_weight.x.clamp(0.0, 1.0);
        let sprint = self.sprint_weight.x.clamp(0.0, 1.0);
        let phase = input.walk * std::f32::consts::PI;
        let side = if hand == Hand::Main { 1.0 } else { -1.0 };
        p += pose(
            1.5 * (phase * 2.0).cos(),
            0.0,
            2.0 * phase.sin(),
            0.012 * phase.sin(),
            0.010 * (phase * 2.0).cos().abs(),
            0.0,
        ) * (walk * (1.0 - sprint));
        p += pose(
            -14.0 * phase.sin() * side - 10.0,
            4.0 * phase.sin(),
            -4.0,
            0.02 * phase.sin(),
            -0.035 + 0.02 * (phase * 2.0).cos().abs(),
            -0.03 * phase.sin() * side,
        ) * sprint;
        // The camera-turn lag (both hands): turn with the trailing angle and drift a little.
        p += pose(
            self.pitch_lag.x,
            self.yaw_lag.x,
            -self.yaw_lag.x * 0.4,
            self.yaw_lag.x * 0.003,
            -self.pitch_lag.x * 0.003,
            0.0,
        );
        // The inspect, on the main hand: raise it toward the middle, turn it to show its side,
        // tip it over, then bring it back.
        if hand == Hand::Main
            && let Some(t) = self.inspect
        {
            let u = t / INSPECT_SECONDS;
            let up = ease_in_out(u / 0.2) * (1.0 - ease_in_out((u - 0.8) / 0.2));
            let turn = ease_in_out((u - 0.15) / 0.35) - ease_in_out((u - 0.55) / 0.3);
            let flip = bump((u - 0.45) / 0.35);
            p += pose(
                -15.0 * up + 25.0 * flip,
                -75.0 * turn,
                25.0 * up - 20.0 * flip,
                -0.16 * up,
                0.10 * up,
                0.08 * up,
            );
        }
        let mut p = p * k;
        // The left arm mirrors the right.
        if left {
            p.rot.y = -p.rot.y;
            p.rot.z = -p.rot.z;
            p.pos.x = -p.pos.x;
        }
        let pivot = Vec3::new(if left { -0.56 } else { 0.56 }, -0.52, -0.72);
        Mat4::from_translation(p.pos + pivot)
            * Mat4::from_rotation_y(p.rot.y.to_radians())
            * Mat4::from_rotation_x(p.rot.x.to_radians())
            * Mat4::from_rotation_z(p.rot.z.to_radians())
            * Mat4::from_translation(-pivot)
    }

    /// The pose of the current clip at swing progress `s` (for the right arm).
    fn clip_pose(&self, s: f32) -> Pose {
        match self.clip {
            Clip::None => Pose::default(),
            // A diagonal slash, upper right to lower left.
            Clip::Attack(0) => {
                let v = strike(s, 0.2, 0.5, 0.35);
                pose(
                    -18.0 * v,
                    22.0 * v,
                    28.0 * v,
                    -0.10 * v,
                    0.03 * v,
                    -0.04 * v,
                )
            }
            // A backhand sweep, left to right.
            Clip::Attack(1) => {
                let v = strike(s, 0.2, 0.5, 0.35);
                pose(
                    -8.0 * v,
                    -30.0 * v,
                    -18.0 * v,
                    0.07 * v,
                    0.02 * v,
                    -0.05 * v,
                )
            }
            // An overhead chop straight down.
            Clip::Attack(_) => {
                let v = strike(s, 0.25, 0.55, 0.45);
                pose(
                    -34.0 * v,
                    4.0 * v,
                    6.0 * v,
                    -0.03 * v,
                    0.07 * bump(s) - 0.05 * v,
                    -0.06 * v,
                )
            }
            // The critical hit: a bigger, lunging overhead strike.
            Clip::Critical => {
                let v = strike(s, 0.3, 0.55, 0.6);
                pose(
                    -52.0 * v,
                    10.0 * v,
                    14.0 * v,
                    -0.06 * v,
                    0.10 * bump(s) - 0.08 * v,
                    -0.14 * v,
                )
            }
            Clip::Mine(tool) => match tool {
                // Pickaxe: a forward swing, tip down into the block.
                ToolKind::Pickaxe => {
                    let v = strike(s, 0.3, 0.6, 0.4);
                    pose(
                        -38.0 * v,
                        0.0,
                        6.0 * v,
                        0.0,
                        0.04 * bump(s) - 0.03 * v,
                        -0.06 * v,
                    )
                }
                // Axe: a sideways chop.
                ToolKind::Axe | ToolKind::Heavy => {
                    let v = strike(s, 0.3, 0.6, 0.45);
                    pose(-10.0 * v, 32.0 * v, 30.0 * v, -0.10 * v, 0.0, -0.04 * v)
                }
                // Shovel and hoe: a push in and a scoop up.
                ToolKind::Shovel | ToolKind::Hoe => {
                    let push = bump(s / 0.6);
                    let scoop = bump((s - 0.45) / 0.55);
                    pose(
                        18.0 * push - 22.0 * scoop,
                        0.0,
                        -6.0 * push,
                        -0.02 * push,
                        -0.06 * push + 0.05 * scoop,
                        -0.12 * push,
                    )
                }
                // Anything else (a hand, a sword on a block): a lighter punch.
                _ => {
                    let v = strike(s, 0.25, 0.55, 0.3);
                    pose(-16.0 * v, 6.0 * v, 8.0 * v, -0.03 * v, 0.0, -0.08 * v)
                }
            },
            // Placing: a reach forward and back.
            Clip::Place => {
                let v = bump(s);
                pose(-10.0 * v, 4.0 * v, 0.0, -0.04 * v, 0.02 * v, -0.12 * v)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_identity() {
        let mut anim = FirstPersonAnim::default();
        anim.update(FrameInput {
            enabled: false,
            intensity: 1.0,
            bob: 0.1,
            ..Default::default()
        });
        assert_eq!(
            anim.hand_transform(Hand::Main, false, 0.5, true),
            Mat4::IDENTITY
        );
    }

    #[test]
    fn attack_swings_cycle_through_three_clips() {
        let mut anim = FirstPersonAnim::default();
        let mut seen = Vec::new();
        for n in 1..=4 {
            anim.update(FrameInput {
                enabled: true,
                intensity: 1.0,
                swings_started: n,
                swinging: true,
                ..Default::default()
            });
            seen.push(anim.clip);
        }
        assert_eq!(
            seen,
            [
                Clip::Attack(0),
                Clip::Attack(1),
                Clip::Attack(2),
                Clip::Attack(0)
            ]
        );
    }

    #[test]
    fn a_use_swing_reaches_and_mining_follows_the_tool() {
        let mut anim = FirstPersonAnim::default();
        anim.note_use_swing(1);
        anim.update(FrameInput {
            enabled: true,
            swings_started: 1,
            swinging: true,
            ..Default::default()
        });
        assert_eq!(anim.clip, Clip::Place);
        anim.update(FrameInput {
            enabled: true,
            swings_started: 2,
            mining: true,
            main_tool: ToolKind::of(Some("minecraft:iron_axe")),
            swinging: true,
            ..Default::default()
        });
        assert_eq!(anim.clip, Clip::Mine(ToolKind::Axe));
    }

    #[test]
    fn tools_are_told_apart() {
        assert_eq!(
            ToolKind::of(Some("minecraft:diamond_pickaxe")),
            ToolKind::Pickaxe
        );
        assert_eq!(ToolKind::of(Some("minecraft:wooden_axe")), ToolKind::Axe);
        assert_eq!(
            ToolKind::of(Some("minecraft:stone_shovel")),
            ToolKind::Shovel
        );
        assert_eq!(
            ToolKind::of(Some("minecraft:netherite_sword")),
            ToolKind::Sword
        );
        assert_eq!(ToolKind::of(None), ToolKind::Empty);
    }

    #[test]
    fn strike_starts_and_ends_at_rest() {
        assert!(strike(0.0, 0.2, 0.5, 0.3).abs() < 1e-6);
        assert!(strike(1.0, 0.2, 0.5, 0.3).abs() < 1e-6);
        assert!((strike(0.5, 0.2, 0.5, 0.3) - 1.0).abs() < 1e-6);
    }
}
