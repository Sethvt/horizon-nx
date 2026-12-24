//! Custom sky layers: skyboxes a pack draws over the vanilla sky, in formats vanilla doesn't read
//! (OptiFine's, Nuit's and FabricSkyboxes' JSON skyboxes), which the platform's pack formats fill ([`crate::pack_hooks`]). The layers'
//! textures are read once with the pack; each frame the game asks for the layers to draw, their
//! brightness and rotation ([`SkyLayers::draws`]), and `gfx::custom_sky` draws them over the
//! vanilla sky. A pack without layers keeps the vanilla sky.

use crate::resource_source::ResourceSource;
use std::sync::Arc;

use glam::Mat4;

/// A layer's texture, RGBA8: the skybox's six faces in a 3x2 grid, bottom, top and south in the
/// top row, west, north and east below (`gfx::custom_sky`'s faces).
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// How a layer mixes with what is drawn below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Add,
    Subtract,
    Multiply,
    Dodge,
    Burn,
    Screen,
    Replace,
    Overlay,
    Alpha,
}

/// The whole of a skybox's 3x2 grid, or of a texture: [`Draw::window`] and [`Draw::source`]'s
/// default.
pub const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// One layer of a frame: which texture, with which blend, how bright and turned how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub image: u16,
    pub blend: Blend,
    pub brightness: f32,
    /// Camera-relative world from the skybox's space.
    pub rotation: Mat4,
    /// The part of the skybox's 3x2 grid the layer covers (`[u0, v0, u1, v1]`); the sky outside
    /// it is left as it was. [`WHOLE`] for a whole skybox.
    pub window: [f32; 4],
    /// The part of the texture `window` shows, stretched over it: one frame of a sprite sheet.
    /// [`WHOLE`] for the whole texture.
    pub source: [f32; 4],
}

/// The weather of a frame: thunder is a storm's rain, so it is only `Thunder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    Thunder,
}

/// What falls from the sky at the camera when it rains (`Biome.getPrecipitationAt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Precipitation {
    #[default]
    None,
    Rain,
    Snow,
}

/// What the camera is in (`Camera.getFluidInCamera`'s fog type).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Submersion {
    #[default]
    Air,
    Water,
    Lava,
    PowderSnow,
}

/// What a frame's layers may depend on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Conditions<'a> {
    /// Ticks of the day, counting the days.
    pub day_time: i64,
    /// Ticks the world has run (`Level.getGameTime`), for animations.
    pub game_time: i64,
    pub weather: Weather,
    /// The biome at the camera, namespaced.
    pub biome: &'a str,
    /// The camera's block height.
    pub y: i32,
    /// The camera's position across the world (east, south).
    pub x: f64,
    pub z: f64,
    /// The dimension, namespaced (`minecraft:overworld`).
    pub dimension: &'a str,
    pub precipitation: Precipitation,
    /// The camera entity's effects, namespaced or bare (`minecraft:night_vision`, `blindness`).
    pub effects: &'a [&'a str],
    pub submersion: Submersion,
    /// Thick fog over the world (a boss bar's, or the dimension's).
    pub dense_fog: bool,
    /// Whether skyboxes in the JSON formats (Nuit's, FabricSkyboxes') draw: the Custom
    /// Skyboxes option.
    pub skyboxes: bool,
}

/// How the frame's skyboxes change the vanilla sky's other parts, eased with their layers. The
/// default leaves them as they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looks {
    /// The vanilla sun's, moon's and stars' visibility, 0 to 1.
    pub sun: f32,
    pub moon: f32,
    pub stars: f32,
    /// The vanilla sunrise and sunset glow's visibility, 0 to 1.
    pub sunrise: f32,
    /// A fog colour mixed over the vanilla one: premultiplied RGB and its cover, 0 to 1.
    pub fog: Option<[f32; 4]>,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            sun: 1.0,
            moon: 1.0,
            stars: 1.0,
            sunrise: 1.0,
            fog: None,
        }
    }
}

impl Looks {
    /// `color` (RGB) under the skyboxes' fog colour.
    pub fn fog_color(&self, color: [f32; 3]) -> [f32; 3] {
        match self.fog {
            Some([r, g, b, cover]) => {
                let keep = 1.0 - cover.clamp(0.0, 1.0);
                [r + color[0] * keep, g + color[1] * keep, b + color[2] * keep]
                    .map(|c| c.clamp(0.0, 1.0))
            }
            None => color,
        }
    }
}

/// The eased brightness of each layer, kept by the game between frames.
#[derive(Default)]
pub struct State {
    /// The world the layers were last drawn for.
    pub world: Option<i32>,
    /// Each layer's eased visibility, 0 to 1.
    pub eased: Vec<f32>,
    /// The JSON skyboxes' eased visibility, kept apart from `eased` when a pack has both
    /// formats.
    pub skyboxes: Vec<f32>,
    /// The world the JSON skyboxes were last drawn for.
    pub skyboxes_world: Option<i32>,
    /// Seconds the layers have been drawn for, for animations timed in real time.
    pub clock: f64,
    /// How this frame's layers change the rest of the sky; [`SkyLayers::draws`] sets it.
    pub looks: Looks,
}

/// A pack's custom sky layers, by world (`0` the Overworld, `1` the End).
pub trait SkyLayers: Send + Sync {
    /// Every layer's texture: [`Draw::image`] indexes it.
    fn images(&self) -> &[Image];
    /// Whether `world` has layers.
    fn has(&self, world: i32) -> bool;
    /// This frame's layers of `world` into `out` (cleared first), in drawing order, eased by
    /// `seconds` since the last frame. `sun_turns` is the sun's angle over 360° (`0` at noon).
    fn draws(
        &self,
        world: i32,
        conditions: &Conditions,
        sun_turns: f32,
        seconds: f32,
        state: &mut State,
        out: &mut Vec<Draw>,
    );
}

/// No layers: the vanilla sky.
struct NoLayers;

impl SkyLayers for NoLayers {
    fn images(&self) -> &[Image] {
        &[]
    }

    fn has(&self, _: i32) -> bool {
        false
    }

    fn draws(&self, _: i32, _: &Conditions, _: f32, _: f32, s: &mut State, out: &mut Vec<Draw>) {
        out.clear();
        s.world = None;
        s.looks = Looks::default();
    }
}

/// The custom sky layers of the overlay at `root`, from the installed pack formats.
pub fn load(root: &ResourceSource) -> Arc<dyn SkyLayers> {
    crate::pack_hooks::formats()
        .custom_sky(root)
        .unwrap_or_else(|| Arc::new(NoLayers))
}
