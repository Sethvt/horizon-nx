//! Nuit's JSON skyboxes (github.com/FlashyReese/nuit, MIT; formerly FabricSkyboxes) on the
//! engine's sky layers ([`horizon_client_render::custom_sky`]). A pack's `assets/<namespace>/sky/**/*.json` files
//! each define one skybox: Nuit's current schema (`assets/nuit/sky/`), its older drafts and
//! FabricSkyboxes' schema 2 (`assets/fabricskyboxes/sky/`) are all read. Each frame the skyboxes
//! whose conditions hold are drawn in layer order, faded by their time-of-day keyframes and
//! condition transitions, turned by their rotation, and they hide, keep or replace the vanilla
//! sun, moon and stars and tint the fog ([`horizon_client_render::custom_sky::Looks`]).
//!
//! The fade, rotation, condition and animation rules follow Nuit's own (its `Utils`,
//! `AbstractSkybox`, `Rotation`, `AnimatableTexture` and `DecorationBox`): THIRD_PARTY_NOTICES.md
//! carries its licence.

use std::collections::{HashMap, HashSet};

use glam::{Mat4, Quat};
use serde_json::Value;

use horizon_client_render::custom_sky::{
    self as engine, Blend, Draw, Image, Looks, Precipitation, SkyLayers, State, Submersion,
    Weather,
};
use horizon_client_render::resource_source::ResourceSource;

/// Textures past this many texels in all are left out (as the OptiFine skies' budget).
const TEXEL_BUDGET: u64 = 64 << 20;
const DEFAULT_SUN: &str = "minecraft:textures/environment/celestial/sun.png";
const DEFAULT_MOON: &str = "minecraft:textures/environment/celestial/moon/full_moon.png";
/// The vanilla bodies' textures in the older schemas.
const LEGACY_SUN: &str = "minecraft:textures/environment/sun.png";
const LEGACY_MOON: &str = "minecraft:textures/environment/moon_phases.png";
/// `nuit:default`: holds where no other skybox names the biome, dimension or sky.
const FALLBACK: &str = "nuit:default";

/// A pack's JSON skyboxes and their textures.
#[derive(Default)]
pub struct NuitSky {
    skyboxes: Vec<Skybox>,
    pub images: Vec<Image>,
    /// Added to every image index: the images of another format drawn from the same list
    /// come first.
    pub base: u16,
    /// Every biome, dimension and sky some skybox names, for [`FALLBACK`].
    named: Named,
}

#[derive(Default)]
struct Named {
    biomes: HashSet<String>,
    dimensions: HashSet<String>,
    skies: HashSet<String>,
}

struct Skybox {
    /// The file, for the order of equal layers and for logs.
    name: String,
    layer: i64,
    kind: Kind,
    blend: Blend,
    /// Fade keyframes over `fade_duration` ticks; none is always on.
    fade: Vec<(i64, f32)>,
    fade_duration: i64,
    max_alpha: f32,
    /// Condition transitions, in ticks.
    transition_in: f32,
    transition_out: f32,
    fog: Option<[f32; 3]>,
    show_in_dense_fog: bool,
    visible_underwater: bool,
    sun_sky_tint: bool,
    rotation: Rotation,
    clock: Clock,
    conditions: Conds,
    decorations: Decorations,
    legacy: bool,
}

enum Kind {
    /// `overworld`, `end` and `decorations`: nothing of its own (the vanilla sky is under it).
    Nothing,
    /// One whole skybox texture, or a series of them at `fps` (FabricSkyboxes' animated ones).
    Boxes { frames: Vec<u16>, fps: f32 },
    /// Nuit's `multi-textured`: sprite sheets over parts of the grid.
    Sheets(Vec<Sheet>),
}

struct Sheet {
    image: u16,
    window: [f32; 4],
    columns: u32,
    rows: u32,
    /// Each frame's milliseconds.
    durations: Vec<u64>,
    total: u64,
    interpolate: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Clock {
    Day,
    Game,
    Fixed(i64),
}

#[derive(Clone)]
enum Rotation {
    /// Nuit's: keyframed base orientation (`mapping`) and plane (`axis`), turning `speed` times
    /// a day about the plane, or following the sun.
    Keyed {
        sky: bool,
        mapping: Vec<(i64, Quat)>,
        axis: Vec<(i64, Quat)>,
        duration: i64,
        speed: f32,
    },
    /// FabricSkyboxes': `static` degrees, then turns about `axis` at `speed` per axis.
    Fixed {
        sky: bool,
        fixed: [f32; 3],
        axis: [f32; 3],
        shift: [f32; 3],
        speed: [f32; 3],
    },
}

/// A vanilla body's place in a skybox.
#[derive(Clone, Copy, PartialEq)]
enum Body {
    /// Not drawn while the skybox shows.
    Hidden,
    /// The vanilla body, as bright as the skybox.
    Vanilla,
    /// The pack's texture, drawn as a layer.
    Custom(u16),
}

struct Decorations {
    sun: Body,
    moon: Body,
    /// The custom moon is a 4x2 sheet of phases.
    moon_phases: bool,
    stars: bool,
    blend: Blend,
    /// Its own rotation (FabricSkyboxes'), else the skybox's.
    rotation: Option<Rotation>,
}

impl Decorations {
    const NONE: Self = Self {
        sun: Body::Hidden,
        moon: Body::Hidden,
        moon_phases: false,
        stars: false,
        blend: Blend::Add,
        rotation: None,
    };
    const VANILLA: Self = Self {
        sun: Body::Vanilla,
        moon: Body::Vanilla,
        moon_phases: false,
        stars: true,
        blend: Blend::Add,
        rotation: None,
    };
}

/// One condition: `entries`, or anything but them.
struct Cond<T> {
    excludes: bool,
    entries: Vec<T>,
}

#[derive(Clone, Copy, PartialEq)]
enum WeatherKind {
    Clear,
    Rain,
    Thunder,
    RainBiome,
    RainThunder,
    Snow,
    SnowThunder,
}

struct Conds {
    biomes: Cond<String>,
    skies: Cond<String>,
    dimensions: Cond<String>,
    effects: Cond<String>,
    weather: Cond<WeatherKind>,
    x: Cond<(f64, f64)>,
    y: Cond<(f64, f64)>,
    z: Cond<(f64, f64)>,
}

/// `ns:path` as a namespaced id (`minecraft` when bare).
fn id(text: &str) -> String {
    let text = text.trim().to_ascii_lowercase();
    if text.contains(':') {
        text
    } else {
        format!("minecraft:{text}")
    }
}

/// A texture id's file in the pack.
fn texture_path(text: &str) -> String {
    let full = id(text);
    let (ns, path) = full.split_once(':').unwrap_or(("minecraft", &full));
    format!("assets/{ns}/{}", path.trim_start_matches('/'))
}

fn f32_of(v: Option<&Value>, default: f32) -> f32 {
    v.and_then(Value::as_f64).map_or(default, |n| n as f32)
}

fn bool_of(v: Option<&Value>, default: bool) -> bool {
    v.and_then(Value::as_bool).unwrap_or(default)
}

fn vec3_of(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    (a.len() == 3).then(|| std::array::from_fn(|i| f32_of(a.get(i), 0.0)))
}

/// A map of tick strings to values, sorted by tick.
fn keyed<T>(v: Option<&Value>, value: impl Fn(&Value) -> Option<T>) -> Vec<(i64, T)> {
    let mut out: Vec<(i64, T)> = v
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.trim().parse::<f64>().ok()? as i64, value(v)?)))
        .collect();
    out.sort_by_key(|(k, _)| *k);
    out.dedup_by_key(|(k, _)| *k);
    out
}

/// `[x, y, z]` degrees as Nuit turns them: x, then y, then z, about the world's axes.
fn quat_of(v: &Value) -> Option<Quat> {
    let [x, y, z] = vec3_of(Some(v))?.map(f32::to_radians);
    Some(Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x))
}

/// A condition: Nuit's `{ "excludes", "entries" }` or FabricSkyboxes' bare list.
fn cond<T>(v: Option<&Value>, entry: impl Fn(&Value) -> Option<T>) -> Cond<T> {
    let (excludes, list) = match v {
        Some(Value::Array(list)) => (false, Some(list)),
        Some(Value::Object(o)) => (
            bool_of(o.get("excludes"), false),
            o.get("entries").and_then(Value::as_array),
        ),
        _ => (false, None),
    };
    Cond {
        excludes,
        entries: list.into_iter().flatten().filter_map(entry).collect(),
    }
}

fn range_of(v: &Value) -> Option<(f64, f64)> {
    Some((v.get("min")?.as_f64()?, v.get("max")?.as_f64()?))
}

fn weather_of(v: &Value) -> Option<WeatherKind> {
    Some(match v.as_str()? {
        "clear" => WeatherKind::Clear,
        "rain" => WeatherKind::Rain,
        "thunder" => WeatherKind::Thunder,
        "rain_biome" => WeatherKind::RainBiome,
        "rain_thunder" => WeatherKind::RainThunder,
        // FabricSkyboxes' `snow` is any snowfall, Nuit's a snow biome's without thunder
        // (`NuitSky::shows`).
        "snow" => WeatherKind::Snow,
        "snow_thunder" => WeatherKind::SnowThunder,
        _ => return None,
    })
}

/// Nuit's blend modes (and FabricSkyboxes' `type`s) as the engine's.
fn blend_of(name: &str) -> Blend {
    match name {
        "add" | "decorations" => Blend::Add,
        "subtract" => Blend::Subtract,
        "multiply" => Blend::Multiply,
        "screen" => Blend::Screen,
        "burn" => Blend::Burn,
        "dodge" => Blend::Dodge,
        "replace" | "disable" => Blend::Replace,
        // `normal`, `alpha`, `""` and FabricSkyboxes' `custom` blenders.
        _ => Blend::Alpha,
    }
}

/// A blend given as a string (Nuit) or `{ "type": ... }` (the older schemas).
fn blend_field(v: Option<&Value>) -> Option<Blend> {
    match v? {
        Value::String(s) => Some(blend_of(s)),
        Value::Object(o) => o.get("type").and_then(Value::as_str).map(blend_of),
        _ => None,
    }
}

impl Rotation {
    fn parse(v: Option<&Value>, sky_default: bool) -> Self {
        let o = v.and_then(Value::as_object);
        let get = |k: &str| o.and_then(|o| o.get(k));
        let sky = bool_of(get("skyboxRotation"), sky_default);
        let legacy = ["static", "rotationSpeedX", "rotationSpeedY", "rotationSpeedZ"]
            .iter()
            .any(|k| get(k).is_some())
            || get("axis").is_some_and(Value::is_array);
        if legacy {
            return Self::Fixed {
                sky,
                fixed: vec3_of(get("static")).unwrap_or_default(),
                axis: vec3_of(get("axis")).unwrap_or_default(),
                shift: vec3_of(get("timeShift").or_else(|| get("timeshift"))).unwrap_or_default(),
                speed: [
                    f32_of(get("rotationSpeedX"), 0.0),
                    f32_of(get("rotationSpeedY").or_else(|| get("rotationSpeed")), 0.0),
                    f32_of(get("rotationSpeedZ"), 0.0),
                ],
            };
        }
        Self::Keyed {
            sky,
            mapping: keyed(get("mapping"), quat_of),
            axis: keyed(get("axis"), quat_of),
            duration: get("duration").and_then(Value::as_i64).unwrap_or(24000).max(1),
            speed: f32_of(get("speed"), 1.0),
        }
    }

    fn is_identity(&self) -> bool {
        match self {
            Self::Keyed { mapping, axis, .. } => mapping.is_empty() && axis.is_empty(),
            Self::Fixed {
                fixed, axis, speed, ..
            } => *fixed == [0.0; 3] && *axis == [0.0; 3] && *speed == [0.0; 3],
        }
    }

    /// The skybox's turn at `ticks` of its clock, with the sun `sun_degrees` past noon.
    fn quat(&self, ticks: f64, sun_degrees: f64) -> Quat {
        match self {
            Self::Keyed {
                sky,
                mapping,
                axis,
                duration,
                speed,
            } => {
                let cycle = ticks.rem_euclid(*duration as f64);
                let mut out = Quat::IDENTITY;
                if let Some(a) = interpolate_quat(axis, cycle, *duration) {
                    let turn = time_rotation(f64::from(*speed), *sky, ticks, sun_degrees);
                    out = a * Quat::from_rotation_y((turn as f32).to_radians()) * a.conjugate();
                }
                if let Some(m) = interpolate_quat(mapping, cycle, *duration) {
                    out *= m;
                }
                out
            }
            Self::Fixed {
                sky,
                fixed,
                axis,
                shift,
                speed,
            } => {
                let r = |a: [f32; 3]| {
                    Quat::from_rotation_x(a[0].to_radians())
                        * Quat::from_rotation_y(a[1].to_radians())
                        * Quat::from_rotation_z(a[2].to_radians())
                };
                let t: [f32; 3] = std::array::from_fn(|i| {
                    time_rotation(
                        f64::from(speed[i]),
                        *sky,
                        ticks + f64::from(shift[i]),
                        sun_degrees,
                    ) as f32
                });
                let back = Quat::from_rotation_z(-axis[2].to_radians())
                    * Quat::from_rotation_y(-axis[1].to_radians())
                    * Quat::from_rotation_x(-axis[0].to_radians());
                r(*fixed) * r(*axis) * r(t) * back
            }
        }
    }
}

/// `Utils.calculateRotation`: degrees turned `speed` times a day, or the sun's angle.
fn time_rotation(speed: f64, sky: bool, ticks: f64, sun_degrees: f64) -> f64 {
    if speed == 0.0 {
        0.0
    } else if !sky {
        sun_degrees
    } else {
        360.0 * (ticks / (24000.0 / speed)).rem_euclid(1.0)
    }
}

/// `Utils.findClosestKeyframes`: the keyframes at or before `t` and after it, wrapping round.
fn closest<T>(keys: &[(i64, T)], t: f64) -> Option<(usize, usize)> {
    if keys.is_empty() {
        return None;
    }
    let lower = keys.iter().rposition(|(k, _)| (*k as f64) <= t);
    let higher = keys.iter().position(|(k, _)| (*k as f64) > t);
    Some(match (lower, higher) {
        (Some(l), Some(h)) => (l, h),
        _ => (keys.len() - 1, 0),
    })
}

/// How far `t` is from keyframe `a` toward `b` over a `duration` cycle, 0 to 1.
fn progress(a: i64, b: i64, t: f64, duration: i64) -> f32 {
    let (span, passed) = if a > b {
        let passed = if t < b as f64 {
            (duration - a) as f64 + t
        } else {
            t - a as f64
        };
        ((duration - a + b) as f64, passed)
    } else {
        ((b - a) as f64, t - a as f64)
    };
    if span <= 0.0 {
        1.0
    } else {
        (passed / span).clamp(0.0, 1.0) as f32
    }
}

/// `Utils.calculateInterpolatedAlpha` at `t` of the cycle.
fn interpolate_alpha(keys: &[(i64, f32)], t: f64, duration: i64) -> f32 {
    let Some((a, b)) = closest(keys, t) else {
        return 1.0;
    };
    let ((ka, va), (kb, vb)) = (keys[a], keys[b]);
    if va == vb || ka == kb {
        return vb;
    }
    va + progress(ka, kb, t, duration) * (vb - va)
}

fn interpolate_quat(keys: &[(i64, Quat)], t: f64, duration: i64) -> Option<Quat> {
    let (a, b) = closest(keys, t)?;
    if keys.len() == 1 {
        return Some(keys[0].1);
    }
    let ((ka, qa), (kb, qb)) = (keys[a], keys[b]);
    Some(qa.lerp(qb, progress(ka, kb, t, duration)))
}

/// Loads a skybox's textures into `images`, once per file.
struct Textures<'a> {
    root: &'a ResourceSource,
    images: &'a mut Vec<Image>,
    loaded: HashMap<String, Option<u16>>,
    texels: u64,
}

impl Textures<'_> {
    fn decode(&self, path: &str) -> Option<(u32, u32, Vec<u8>)> {
        let bytes = self
            .root
            .read(path)
            .or_else(|_| self.root.read(&format!("{path}.png")))
            .ok()?;
        match horizon_client_render::hud::decode_image_bytes(&bytes) {
            Ok(image) => Some(image),
            Err(e) => {
                log::warn!("{path}: {e:#}");
                None
            }
        }
    }

    fn push(&mut self, image: Image, name: &str) -> Option<u16> {
        let texels = u64::from(image.width) * u64::from(image.height);
        if self.texels + texels > TEXEL_BUDGET || self.images.len() >= usize::from(u16::MAX) {
            log::warn!("{name}: past the custom sky's texture budget");
            return None;
        }
        self.texels += texels;
        self.images.push(image);
        Some((self.images.len() - 1) as u16)
    }

    /// The texture `texture` names (an id), as an image index.
    fn texture(&mut self, texture: &str) -> Option<u16> {
        let path = texture_path(texture);
        if let Some(index) = self.loaded.get(&path) {
            return *index;
        }
        let index = match self.decode(&path) {
            Some((width, height, rgba)) => self.push(
                Image {
                    width,
                    height,
                    rgba,
                },
                &path,
            ),
            None => {
                log::warn!("{path}: skybox texture not found");
                None
            }
        };
        self.loaded.insert(path, index);
        index
    }

    /// FabricSkyboxes' six face textures in the 3x2 grid, each scaled to the largest face.
    fn faces(&mut self, faces: &Value) -> Option<u16> {
        // The grid's cells in order: bottom, top, south in the top row; west, north, east below.
        const CELLS: [(&str, u32, u32); 6] = [
            ("bottom", 0, 0),
            ("top", 1, 0),
            ("south", 2, 0),
            ("west", 0, 1),
            ("north", 1, 1),
            ("east", 2, 1),
        ];
        let decoded: Vec<_> = CELLS
            .iter()
            .map(|(name, ..)| {
                faces
                    .get(*name)
                    .and_then(Value::as_str)
                    .and_then(|t| self.decode(&texture_path(t)))
            })
            .collect();
        let size = decoded
            .iter()
            .flatten()
            .map(|(w, h, _)| (*w).max(*h))
            .max()?
            .min(4096);
        let (width, height) = (size * 3, size * 2);
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for ((_, col, row), face) in CELLS.iter().zip(&decoded) {
            let Some((w, h, pixels)) = face else { continue };
            for y in 0..size {
                for x in 0..size {
                    let (sx, sy) = (x * w / size, y * h / size);
                    let from = ((sy * w + sx) * 4) as usize;
                    let to = (((row * size + y) * width + col * size + x) * 4) as usize;
                    rgba[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
                }
            }
        }
        self.push(
            Image {
                width,
                height,
                rgba,
            },
            "skybox faces",
        )
    }

    /// A one-texel image of `color`, RGBA 0 to 1.
    fn color(&mut self, color: [f32; 4]) -> Option<u16> {
        let rgba = color
            .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
            .to_vec();
        self.push(
            Image {
                width: 1,
                height: 1,
                rgba,
            },
            "monocolor skybox",
        )
    }
}

/// Whether a skybox file is in one of the older schemas (Nuit's drafts, FabricSkyboxes').
fn is_legacy(json: &Value, name: &str) -> bool {
    let props = json.get("properties");
    let fade = props.and_then(|p| p.get("fade"));
    name.contains("/fabricskyboxes/")
        || json.get("schemaVersion").and_then(Value::as_i64) == Some(2)
        || json.get("decorations").is_some()
        || json.get("blend").is_some()
        || json.get("textures").is_some()
        || props.is_some_and(|p| p.get("priority").is_some() || p.get("changeFog").is_some())
        || fade.is_some_and(|f| f.get("alwaysOn").is_some() || f.get("startFadeIn").is_some())
        || json
            .get("conditions")
            .is_some_and(|c| c.get("worlds").is_some() || c.get("weathers").is_some())
}

impl NuitSky {
    /// The JSON skyboxes of the overlay at `root`. A file that does not parse, or whose
    /// textures do not load, is dropped with a warning.
    pub fn load(root: &ResourceSource) -> Self {
        let mut out = Self::default();
        let mut files: Vec<String> = root
            .list_under("assets", &["sky"])
            .into_iter()
            .filter(|f| f.ends_with(".json"))
            .collect();
        files.sort();
        files.dedup();
        let mut textures = Textures {
            root,
            images: &mut out.images,
            loaded: HashMap::new(),
            texels: 0,
        };
        for file in files {
            let json = match root.read(&file).map(|b| serde_json::from_slice::<Value>(&b)) {
                Ok(Ok(json)) => json,
                Ok(Err(e)) => {
                    log::warn!("{file}: {e}");
                    continue;
                }
                Err(e) => {
                    log::warn!("{file}: {e}");
                    continue;
                }
            };
            match Skybox::parse(&json, &file, &mut textures) {
                Some(skybox) => out.skyboxes.push(skybox),
                None => log::warn!("{file}: not a skybox this game draws"),
            }
        }
        // Lower layers first; equal ones in file order.
        out.skyboxes
            .sort_by(|a, b| a.layer.cmp(&b.layer).then_with(|| a.name.cmp(&b.name)));
        for s in &out.skyboxes {
            let c = &s.conditions;
            out.named.biomes.extend(c.biomes.entries.iter().cloned());
            out.named
                .dimensions
                .extend(c.dimensions.entries.iter().cloned());
            out.named.skies.extend(c.skies.entries.iter().cloned());
        }
        if !out.skyboxes.is_empty() {
            log::info!(
                "custom skyboxes: {} skyboxes, {} textures",
                out.skyboxes.len(),
                out.images.len()
            );
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.skyboxes.is_empty()
    }
}

impl Skybox {
    fn parse(json: &Value, name: &str, textures: &mut Textures) -> Option<Self> {
        let legacy = is_legacy(json, name);
        let kind_name = json.get("type")?.as_str()?;
        let kind_name = kind_name.strip_prefix("nuit:").unwrap_or(kind_name);
        let empty = Value::Null;
        let props = json.get("properties").unwrap_or(&empty);
        let p = |k: &str| props.get(k);
        let decorations_box = kind_name == "decorations";
        let blend = blend_field(p("blend"))
            .or_else(|| blend_field(json.get("blend")))
            .unwrap_or(if decorations_box {
                Blend::Add
            } else {
                Blend::Alpha
            });
        let kind = match kind_name {
            "overworld" | "end" | "decorations" => Kind::Nothing,
            "monocolor" => {
                let c = json.get("color");
                let channel = |k: &str, d: f32| f32_of(c.and_then(|c| c.get(k)), d);
                let alpha = channel("alpha", if c.is_some() { 1.0 } else { 0.0 });
                let color = [channel("red", 0.0), channel("green", 0.0), channel("blue", 0.0), alpha];
                Kind::Boxes {
                    frames: vec![textures.color(color)?],
                    fps: 0.0,
                }
            }
            "square-textured" | "single-sprite-square-textured" => {
                let image = match (json.get("texture"), json.get("textures")) {
                    (Some(Value::String(t)), _) => textures.texture(t)?,
                    (_, Some(faces)) => textures.faces(faces)?,
                    _ => return None,
                };
                Kind::Boxes {
                    frames: vec![image],
                    fps: 0.0,
                }
            }
            "animated-square-textured" | "single-sprite-animated-square-textured" => {
                let frames: Vec<u16> = json
                    .get("animationTextures")?
                    .as_array()?
                    .iter()
                    .filter_map(|frame| match frame {
                        Value::String(t) => textures.texture(t),
                        faces @ Value::Object(_) => textures.faces(faces),
                        _ => None,
                    })
                    .collect();
                if frames.is_empty() {
                    return None;
                }
                Kind::Boxes {
                    frames,
                    fps: f32_of(json.get("fps"), 1.0).max(0.0),
                }
            }
            "multi-textured" | "multi-texture" => {
                let sheets: Vec<Sheet> = json
                    .get("animatableTextures")
                    .or_else(|| json.get("animations"))
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|a| Sheet::parse(a, textures))
                    .collect();
                if sheets.is_empty() {
                    return None;
                }
                Kind::Sheets(sheets)
            }
            _ => return None,
        };
        // Fade: Nuit's keyframes, or FabricSkyboxes' four times.
        let fade_json = p("fade");
        let f = |k: &str| fade_json.and_then(|f| f.get(k));
        let mut fade = keyed(f("keyFrames"), |v| v.as_f64().map(|a| a.clamp(0.0, 1.0) as f32));
        let fade_duration = f("duration").and_then(Value::as_i64).unwrap_or(24000).max(1);
        if f("startFadeIn").is_some() {
            let t = |k: &str| f(k).and_then(Value::as_i64).unwrap_or(0).rem_euclid(24000);
            let mut keys = vec![
                (t("startFadeIn"), 0.0),
                (t("endFadeIn"), 1.0),
                (t("startFadeOut"), 1.0),
                (t("endFadeOut"), 0.0),
            ];
            keys.sort_by_key(|(k, _)| *k);
            keys.dedup_by_key(|(k, _)| *k);
            fade = keys;
        }
        if bool_of(f("alwaysOn"), false) {
            fade.clear();
        }
        fade.retain(|(k, _)| (0..fade_duration).contains(k));
        let ticks = |k: &str, legacy_speed: Option<&str>| -> f32 {
            if let Some(d) = p(k).and_then(Value::as_f64) {
                return (d as f32).max(1.0);
            }
            // FabricSkyboxes' `transitionSpeed`: the share of full brightness a tick moves.
            match legacy_speed.and_then(|s| p(s)).and_then(Value::as_f64) {
                Some(speed) if speed > 0.0 => (1.0 / speed as f32).max(1.0),
                _ => 20.0,
            }
        };
        let transition_in = ticks("transitionInDuration", Some("transitionSpeed"));
        let transition_out = ticks("transitionOutDuration", Some("transitionSpeed"));
        // Fog: Nuit's `fog` object, or FabricSkyboxes' `changeFog` and `fogColors`.
        let fog_json = p("fog");
        let fg = |k: &str| fog_json.and_then(|f| f.get(k));
        let fog = if bool_of(fg("modifyColors"), false) {
            Some([f32_of(fg("red"), 0.0), f32_of(fg("green"), 0.0), f32_of(fg("blue"), 0.0)])
        } else if bool_of(p("changeFog"), false) {
            let c = p("fogColors");
            let ch = |k: &str| f32_of(c.and_then(|c| c.get(k)), 0.0);
            Some([ch("red"), ch("green"), ch("blue")])
        } else {
            None
        };
        let show_in_dense_fog = bool_of(fg("showInDenseFog").or_else(|| p("inThickFog")), true);
        let clock = match p("clock") {
            Some(Value::String(s)) if s == "game_time" => Clock::Game,
            Some(Value::Object(o)) if o.get("type").and_then(Value::as_str) == Some("fixed") => {
                Clock::Fixed(o.get("time").and_then(Value::as_i64).unwrap_or(0))
            }
            _ => Clock::Day,
        };
        let rotation = Rotation::parse(p("rotation"), !decorations_box);
        let decorations = if decorations_box {
            Decorations::parse(json, false, textures)
        } else if let Some(d) = json.get("decorations") {
            Decorations::parse(d, true, textures)
        } else if legacy {
            // The older schemas keep the vanilla sun, moon and stars unless told otherwise.
            Decorations::VANILLA
        } else {
            Decorations::NONE
        };
        let conditions = Conds::parse(json.get("conditions"));
        Some(Self {
            name: name.to_owned(),
            layer: p("layer")
                .or_else(|| p("priority"))
                .and_then(Value::as_i64)
                .unwrap_or(0),
            kind,
            blend,
            fade,
            fade_duration,
            max_alpha: f32_of(p("maxAlpha"), 1.0).clamp(0.0, 1.0),
            transition_in,
            transition_out,
            fog,
            show_in_dense_fog,
            visible_underwater: bool_of(p("visibleUnderwater"), true),
            sun_sky_tint: bool_of(p("sunSkyTint"), true),
            rotation,
            clock,
            conditions,
            decorations,
            legacy,
        })
    }

    /// The skybox's clock now, in ticks.
    fn ticks(&self, c: &engine::Conditions) -> f64 {
        match self.clock {
            Clock::Day => c.day_time as f64,
            Clock::Game => c.game_time as f64,
            Clock::Fixed(t) => t as f64,
        }
    }

    /// Its time-of-day fade, 0 to 1.
    fn fade(&self, c: &engine::Conditions) -> f32 {
        if self.fade.is_empty() {
            return 1.0;
        }
        let t = self.ticks(c).rem_euclid(self.fade_duration as f64).floor();
        interpolate_alpha(&self.fade, t, self.fade_duration)
    }
}

impl Sheet {
    fn parse(v: &Value, textures: &mut Textures) -> Option<Self> {
        let image = textures.texture(v.get("texture")?.as_str()?)?;
        let uv = v.get("uvRange");
        let u = |k: &str, d: f32| f32_of(uv.and_then(|r| r.get(k)), d).clamp(0.0, 1.0);
        let window = [u("minU", 0.0), u("minV", 0.0), u("maxU", 1.0), u("maxV", 1.0)];
        let columns = v.get("gridColumns").and_then(Value::as_u64).unwrap_or(1).clamp(1, 4096) as u32;
        let rows = v.get("gridRows").and_then(Value::as_u64).unwrap_or(1).clamp(1, 4096) as u32;
        let duration = v.get("duration").and_then(Value::as_u64).unwrap_or(24000).max(1);
        let overrides = keyed(v.get("frameDuration"), Value::as_u64);
        let durations: Vec<u64> = (1..=columns * rows)
            .map(|frame| {
                overrides
                    .iter()
                    .find(|(k, _)| *k == i64::from(frame))
                    .map_or(duration, |(_, d)| *d)
                    .max(1)
            })
            .collect();
        Some(Self {
            image,
            window,
            columns,
            rows,
            total: durations.iter().sum::<u64>().max(1),
            durations,
            interpolate: bool_of(v.get("interpolate"), false),
        })
    }

    /// The frame at `millis` and how far it has blended into the next (when interpolated).
    fn frame(&self, millis: f64) -> (u32, f32) {
        if self.durations.len() <= 1 {
            return (0, 0.0);
        }
        let t = millis.rem_euclid(self.total as f64);
        let mut start = 0.0;
        for (i, d) in self.durations.iter().enumerate() {
            let end = start + *d as f64;
            if t < end || i + 1 == self.durations.len() {
                let blend = if self.interpolate {
                    ((t - start) / *d as f64).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                return (i as u32, blend);
            }
            start = end;
        }
        (0, 0.0)
    }

    /// Frame `i`'s cell of the sheet (`AnimatableTexture.calculateFrameUVRange`: down each
    /// column first).
    fn cell(&self, i: u32) -> [f32; 4] {
        let (w, h) = (1.0 / self.columns as f32, 1.0 / self.rows as f32);
        let (u, v) = ((i / self.rows) as f32 * w, (i % self.rows) as f32 * h);
        [u, v, u + w, v + h]
    }
}

impl Decorations {
    /// Nuit's `decorations` skybox (`legacy` false: shows only what it names), or the older
    /// schemas' `decorations` object.
    fn parse(v: &Value, legacy: bool, textures: &mut Textures) -> Self {
        let body = |show: &str, texture: &str, defaults: [&str; 2], textures: &mut Textures| {
            if !bool_of(v.get(show), false) {
                return Body::Hidden;
            }
            match v.get(texture).and_then(Value::as_str).map(id) {
                None => Body::Vanilla,
                Some(t) if defaults.contains(&t.as_str()) => Body::Vanilla,
                Some(t) => textures.texture(&t).map_or(Body::Vanilla, Body::Custom),
            }
        };
        let moon = body("showMoon", "moon", [DEFAULT_MOON, LEGACY_MOON], textures);
        Self {
            sun: body("showSun", "sun", [DEFAULT_SUN, LEGACY_SUN], textures),
            moon,
            // Nuit cuts a moon that is not the vanilla one from a 4x2 sheet of phases, as the
            // older vanilla `moon_phases.png`.
            moon_phases: matches!(moon, Body::Custom(_)),
            stars: bool_of(v.get("showStars"), false),
            blend: blend_field(v.get("blend")).unwrap_or(Blend::Add),
            rotation: legacy
                .then(|| v.get("rotation"))
                .flatten()
                .map(|r| Rotation::parse(Some(r), false)),
        }
    }
}

impl Conds {
    fn parse(v: Option<&Value>) -> Self {
        let get = |k: &str| v.and_then(|v| v.get(k));
        let ids = |k: &str| cond(get(k), |e| e.as_str().map(id));
        let mut skies = ids("skyboxes");
        if skies.entries.is_empty() {
            // `worlds`: the older schemas' sky effects.
            skies = cond(get("worlds"), |e| {
                Some(match id(e.as_str()?).as_str() {
                    "minecraft:the_nether" | "minecraft:nether" => "minecraft:none".to_owned(),
                    "minecraft:the_end" => "minecraft:end".to_owned(),
                    other => other.to_owned(),
                })
            });
        }
        let mut y = cond(get("yRanges"), range_of);
        if y.entries.is_empty() {
            y = cond(get("heights"), range_of);
        }
        Self {
            biomes: ids("biomes"),
            skies,
            dimensions: ids("dimensions"),
            effects: ids("effects"),
            weather: cond(get("weather").or_else(|| get("weathers")), weather_of),
            x: cond(get("xRanges"), range_of),
            y,
            z: cond(get("zRanges"), range_of),
        }
    }
}

/// An id condition: empty, or (`excludes` aside) naming `value`, or [`FALLBACK`] where no
/// skybox names it.
fn holds(c: &Cond<String>, value: &str, named: &HashSet<String>) -> bool {
    c.entries.is_empty()
        || c.excludes
            ^ (c.entries.iter().any(|e| e == value)
                || c.entries.iter().any(|e| e == FALLBACK) && !named.contains(value))
}

fn in_ranges(c: &Cond<(f64, f64)>, value: f64) -> bool {
    c.entries.is_empty()
        || c.excludes ^ c.entries.iter().any(|(min, max)| value >= *min && value < *max)
}

/// The vanilla sky a world draws, as Nuit's `skyboxes` names it.
fn sky_id(world: i32) -> &'static str {
    match world {
        0 => "minecraft:overworld",
        1 => "minecraft:end",
        _ => "minecraft:none",
    }
}

fn has_effect(effects: &[&str], wanted: &str) -> bool {
    let bare = wanted.strip_prefix("minecraft:").unwrap_or(wanted);
    effects
        .iter()
        .any(|e| *e == wanted || e.strip_prefix("minecraft:").unwrap_or(e) == bare)
}

impl NuitSky {
    /// `AbstractSkybox.checkConditions` (and `checkProperties`) at the camera.
    fn shows(&self, s: &Skybox, world: i32, c: &engine::Conditions) -> bool {
        let k = &s.conditions;
        let n = &self.named;
        let effects = if k.effects.entries.is_empty() {
            !has_effect(c.effects, "blindness") && !has_effect(c.effects, "darkness")
        } else {
            k.effects.excludes ^ !k.effects.entries.iter().any(|e| has_effect(c.effects, e))
        };
        let raining = c.weather != Weather::Clear;
        let thunder = c.weather == Weather::Thunder;
        let now = match (raining, c.precipitation, thunder) {
            (false, ..) => WeatherKind::Clear,
            (true, Precipitation::None, false) => WeatherKind::Rain,
            (true, Precipitation::None, true) => WeatherKind::Thunder,
            (true, Precipitation::Rain, false) => WeatherKind::RainBiome,
            (true, Precipitation::Rain, true) => WeatherKind::RainThunder,
            (true, Precipitation::Snow, false) => WeatherKind::Snow,
            (true, Precipitation::Snow, true) => WeatherKind::SnowThunder,
        };
        let weather = k.weather.entries.is_empty()
            || k.weather.excludes
                ^ k.weather.entries.iter().any(|w| {
                    *w == now
                        || s.legacy
                            && match w {
                                // FabricSkyboxes': rain anywhere it isn't snow, any thunder.
                                WeatherKind::Rain => {
                                    matches!(now, WeatherKind::Rain | WeatherKind::RainBiome)
                                }
                                WeatherKind::Thunder => matches!(
                                    now,
                                    WeatherKind::Thunder
                                        | WeatherKind::RainThunder
                                        | WeatherKind::SnowThunder
                                ),
                                WeatherKind::Snow => now == WeatherKind::SnowThunder,
                                _ => false,
                            }
                });
        let fluid = match c.submersion {
            Submersion::Air => true,
            Submersion::Water => s.visible_underwater,
            Submersion::Lava | Submersion::PowderSnow => false,
        };
        holds(&k.dimensions, c.dimension, &n.dimensions)
            && holds(&k.skies, sky_id(world), &n.skies)
            && holds(&k.biomes, c.biome, &n.biomes)
            && in_ranges(&k.x, c.x)
            && in_ranges(&k.y, f64::from(c.y))
            && in_ranges(&k.z, c.z)
            && weather
            && effects
            && fluid
            && (!c.dense_fog || s.show_in_dense_fog)
    }
}

/// The vanilla bodies' frame (`SkyRenderer.renderSunMoonAndStars`): Y -90°, then X by the sun.
fn body_frame(sun_turns: f32) -> Mat4 {
    Mat4::from_rotation_y((-90.0f32).to_radians())
        * Mat4::from_rotation_x(sun_turns * std::f32::consts::TAU)
}

/// The sun's place in the grid: the middle 60 of the top face's 200 (`DecorationBox.renderSun`),
/// its texture upside down there.
const SUN_WINDOW: [f32; 4] = [
    (1.0 + 0.35) / 3.0,
    0.35 * 0.5,
    (1.0 + 0.65) / 3.0,
    0.65 * 0.5,
];
/// The moon's: the middle 40 of the bottom face's 200, mirrored (`renderMoon`).
const MOON_WINDOW: [f32; 4] = [0.4 / 3.0, 0.4 * 0.5, 0.6 / 3.0, 0.6 * 0.5];

impl SkyLayers for NuitSky {
    fn images(&self) -> &[Image] {
        &self.images
    }

    fn has(&self, world: i32) -> bool {
        self.skyboxes
            .iter()
            .any(|s| holds(&s.conditions.skies, sky_id(world), &self.named.skies))
    }

    fn draws(
        &self,
        world: i32,
        c: &engine::Conditions,
        sun_turns: f32,
        seconds: f32,
        state: &mut State,
        out: &mut Vec<Draw>,
    ) {
        out.clear();
        self.append(world, c, sun_turns, seconds, state, out);
    }
}

impl NuitSky {
    /// [`SkyLayers::draws`] without clearing `out`: another format's layers may be under them.
    pub fn append(
        &self,
        world: i32,
        c: &engine::Conditions,
        sun_turns: f32,
        seconds: f32,
        state: &mut State,
        out: &mut Vec<Draw>,
    ) {
        state.looks = Looks::default();
        if !c.skyboxes {
            state.skyboxes_world = None;
            state.skyboxes.clear();
            return;
        }
        state.clock += f64::from(seconds.max(0.0));
        // A new world (or pack) starts each skybox where its conditions put it: no fade in.
        let snap =
            state.skyboxes_world != Some(world) || state.skyboxes.len() != self.skyboxes.len();
        if snap {
            state.skyboxes_world = Some(world);
            state.skyboxes.clear();
            state.skyboxes.resize(self.skyboxes.len(), 0.0);
        }
        let sun_degrees = f64::from(sun_turns) * 360.0;
        let base = self.base;
        let mut hide = [1.0f32; 3]; // sun, moon, stars: what the hiding skyboxes leave
        let mut keep = [0.0f32; 3]; // and what the ones that keep them show
        let mut sunrise = 1.0f32;
        let mut fog: Option<[f32; 4]> = None;
        for (s, condition) in self.skyboxes.iter().zip(&mut state.skyboxes) {
            let target = if self.shows(s, world, c) { 1.0 } else { 0.0 };
            *condition = if snap {
                target
            } else {
                // `Utils.calculateConditionAlphaValue`: a step of 1/duration a tick.
                let duration = if target > *condition {
                    s.transition_in
                } else {
                    s.transition_out
                };
                let step = seconds.max(0.0) * 20.0 / duration;
                if target > *condition {
                    (*condition + step).min(1.0)
                } else {
                    (*condition - step).max(0.0)
                }
            };
            let alpha = (s.fade(c) * *condition * s.max_alpha).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let d = &s.decorations;
            for (i, body) in [d.sun, d.moon].into_iter().enumerate() {
                if body == Body::Vanilla {
                    keep[i] = keep[i].max(alpha);
                } else {
                    hide[i] *= 1.0 - alpha;
                }
            }
            if d.stars {
                keep[2] = keep[2].max(alpha);
            } else {
                hide[2] *= 1.0 - alpha;
            }
            if !s.sun_sky_tint {
                sunrise *= 1.0 - alpha;
            }
            if let Some([r, g, b]) = s.fog {
                // `Utils.alphaBlendFogColors`, kept premultiplied.
                let [pr, pg, pb, pa] = fog.unwrap_or_default();
                let keep = 1.0 - alpha;
                fog = Some([
                    r * alpha + pr * keep,
                    g * alpha + pg * keep,
                    b * alpha + pb * keep,
                    alpha + pa * keep,
                ]);
            }
            let ticks = s.ticks(c);
            let turn = if s.rotation.is_identity() {
                Mat4::IDENTITY
            } else {
                Mat4::from_quat(s.rotation.quat(ticks, sun_degrees))
            };
            let mut push = |image: u16, brightness: f32, rotation: Mat4, window, source, blend| {
                if brightness > 0.0 {
                    out.push(Draw {
                        image: image + base,
                        blend,
                        brightness,
                        rotation,
                        window,
                        source,
                    });
                }
            };
            match &s.kind {
                Kind::Nothing => {}
                Kind::Boxes { frames, fps } => {
                    let i = if frames.len() > 1 && *fps > 0.0 {
                        (state.clock * f64::from(*fps)) as usize % frames.len()
                    } else {
                        0
                    };
                    push(frames[i], alpha, turn, engine::WHOLE, engine::WHOLE, s.blend);
                }
                Kind::Sheets(sheets) => {
                    // Game time plus the frame's, 50 ms a tick.
                    let millis = c.game_time as f64 * 50.0 + state.clock.fract() * 1000.0;
                    for sheet in sheets {
                        let (frame, blend) = sheet.frame(millis);
                        let next = (frame + 1) % (sheet.columns * sheet.rows);
                        push(
                            sheet.image,
                            alpha * (1.0 - blend),
                            turn,
                            sheet.window,
                            sheet.cell(frame),
                            s.blend,
                        );
                        push(
                            sheet.image,
                            alpha * blend,
                            turn,
                            sheet.window,
                            sheet.cell(next),
                            s.blend,
                        );
                    }
                }
            }
            // The pack's own sun and moon, on the vanilla bodies' path.
            if matches!(d.sun, Body::Custom(_)) || matches!(d.moon, Body::Custom(_)) {
                let own = match &d.rotation {
                    Some(r) if !r.is_identity() => Mat4::from_quat(r.quat(ticks, sun_degrees)),
                    Some(_) => Mat4::IDENTITY,
                    None => turn,
                };
                let frame = own * body_frame(sun_turns);
                let blend = if s.legacy || s.decorations.rotation.is_some() {
                    d.blend
                } else {
                    s.blend
                };
                if let Body::Custom(sun) = d.sun {
                    push(sun, alpha, frame, SUN_WINDOW, [0.0, 1.0, 1.0, 0.0], blend);
                }
                if let Body::Custom(moon) = d.moon {
                    let phase = (c.day_time.div_euclid(24000).rem_euclid(8)) as f32;
                    let source = if d.moon_phases {
                        let (x, y) = (phase % 4.0, (phase / 4.0).floor());
                        [(x + 1.0) / 4.0, y / 2.0, x / 4.0, (y + 1.0) / 2.0]
                    } else {
                        [1.0, 0.0, 0.0, 1.0]
                    };
                    push(moon, alpha, frame, MOON_WINDOW, source, blend);
                }
            }
        }
        let shown = |i: usize| hide[i].max(keep[i]);
        state.looks = Looks {
            sun: shown(0),
            moon: shown(1),
            stars: shown(2),
            sunrise,
            fog,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client_render::custom_sky::Conditions;
    use glam::Vec3;

    fn png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&rgba.repeat((w * h) as usize))
            .unwrap();
        writer.finish().unwrap();
        bytes
    }

    fn pack(tag: &str, files: &[(&str, &[u8])]) -> NuitSky {
        let root = std::env::temp_dir().join(format!("horizon-nuit-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (name, bytes) in files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let sky = NuitSky::load(&ResourceSource::directory(root.clone()));
        let _ = std::fs::remove_dir_all(root);
        sky
    }

    fn at(day_time: i64) -> Conditions<'static> {
        Conditions {
            day_time,
            biome: "minecraft:plains",
            dimension: "minecraft:overworld",
            y: 64,
            skyboxes: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_keyframed_skybox_fades_by_the_time_of_day_and_hides_the_vanilla_sun() {
        let sky = pack(
            "fade",
            &[
                ("assets/example/textures/sky/day.png", &png(6, 4, [9, 9, 9, 255])),
                (
                    "assets/nuit/sky/day.json",
                    br#"{"schemaVersion":1,"type":"square-textured",
                        "texture":"example:textures/sky/day.png",
                        "properties":{"fade":{"keyFrames":{"0":0.0,"1000":1.0,"12000":1.0,"13000":0.0}}}}"#,
                ),
            ],
        );
        assert!(sky.has(0));
        let (mut state, mut out) = (State::default(), Vec::new());
        sky.draws(0, &at(500), 0.0, 0.0, &mut state, &mut out);
        assert_eq!(out.len(), 1);
        assert!((out[0].brightness - 0.5).abs() < 1e-6);
        assert!((state.looks.sun - 0.5).abs() < 1e-6, "half covered");
        sky.draws(0, &at(18000), 0.0, 0.0, &mut state, &mut out);
        assert!(out.is_empty(), "night: faded out");
        assert_eq!(state.looks, Looks::default());
    }

    #[test]
    fn fabricskyboxes_faces_fill_the_grid_and_keep_the_vanilla_bodies() {
        let red = png(2, 2, [255, 0, 0, 255]);
        let blue = png(4, 4, [0, 0, 255, 255]);
        let sky = pack(
            "faces",
            &[
                ("assets/fabricskyboxes/textures/r.png", &red),
                ("assets/fabricskyboxes/textures/b.png", &blue),
                (
                    "assets/fabricskyboxes/sky/sky.json",
                    br#"{"schemaVersion":2,"type":"square-textured",
                        "textures":{"north":"fabricskyboxes:textures/r.png","south":"fabricskyboxes:textures/b.png",
                        "east":"fabricskyboxes:textures/b.png","west":"fabricskyboxes:textures/b.png",
                        "top":"fabricskyboxes:textures/b.png","bottom":"fabricskyboxes:textures/b.png"},
                        "properties":{"fade":{"alwaysOn":true}},
                        "conditions":{"weather":["rain"]}}"#,
                ),
            ],
        );
        let image = &sky.images[0];
        assert_eq!((image.width, image.height), (12, 8));
        // North is the middle of the bottom row.
        let texel = |x: u32, y: u32| &image.rgba[((y * 12 + x) * 4) as usize..][..4];
        assert_eq!(texel(5, 5), [255, 0, 0, 255]);
        assert_eq!(texel(1, 1), [0, 0, 255, 255]);
        let (mut state, mut out) = (State::default(), Vec::new());
        sky.draws(0, &at(6000), 0.0, 0.0, &mut state, &mut out);
        assert!(out.is_empty(), "only in the rain");
        let rain = Conditions {
            weather: Weather::Rain,
            precipitation: Precipitation::Rain,
            ..at(6000)
        };
        // Faded in over its second (20 ticks).
        sky.draws(0, &rain, 0.0, 1.0, &mut state, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(state.looks.sun, 1.0, "the older schema keeps the vanilla sun");
    }

    #[test]
    fn the_default_biome_holds_where_no_other_skybox_names_the_biome() {
        let tex = png(3, 2, [1, 2, 3, 255]);
        let sky = pack(
            "biomes",
            &[
                ("assets/nuit/textures/a.png", &tex),
                (
                    "assets/nuit/sky/desert.json",
                    br#"{"schemaVersion":1,"type":"monocolor","color":{"red":1,"green":0,"blue":0},
                        "conditions":{"biomes":{"entries":["minecraft:desert"]}}}"#,
                ),
                (
                    "assets/nuit/sky/other.json",
                    br#"{"schemaVersion":1,"type":"monocolor","color":{"red":0,"green":0,"blue":1},
                        "properties":{"layer":1},
                        "conditions":{"biomes":{"entries":["nuit:default"]}}}"#,
                ),
            ],
        );
        let (mut state, mut out) = (State::default(), Vec::new());
        let desert = Conditions {
            biome: "minecraft:desert",
            ..at(6000)
        };
        sky.draws(0, &desert, 0.0, 0.0, &mut state, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(sky.images[usize::from(out[0].image)].rgba, [255, 0, 0, 255]);
        sky.draws(0, &at(6000), 0.0, 1.0, &mut state, &mut out);
        assert_eq!(out.len(), 1, "plains: only the fallback");
        assert_eq!(sky.images[usize::from(out[0].image)].rgba, [0, 0, 255, 255]);
    }

    #[test]
    fn an_axis_keyframe_turns_the_skybox_a_quarter_by_noon() {
        let sky = pack(
            "turn",
            &[
                ("assets/nuit/textures/a.png", &png(3, 2, [1, 2, 3, 255])),
                (
                    "assets/nuit/sky/a.json",
                    br#"{"schemaVersion":1,"type":"square-textured","texture":"nuit:textures/a.png",
                        "properties":{"rotation":{"axis":{"0":[0,0,0]},"speed":1.0}}}"#,
                ),
            ],
        );
        let (mut state, mut out) = (State::default(), Vec::new());
        sky.draws(0, &at(6000), 0.0, 0.0, &mut state, &mut out);
        let east = out[0].rotation.transform_vector3(Vec3::X);
        // A quarter turn about +Y takes east to north (-Z).
        assert!((east - Vec3::NEG_Z).length() < 1e-5, "{east}");
    }
}
