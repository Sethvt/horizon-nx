//! Custom skies (`horizon_client::custom_sky`: OptiFine's format, Nuit's and FabricSkyboxes'
//! JSON skyboxes): each frame, the layers of the world's sky whose day, weather, biome, place and
//! dimension hold at the camera, handed to the renderer, which draws them over the vanilla sky.
//! A pack without layers hands it none. The skyboxes also hide or keep the vanilla sun, moon,
//! stars and sunrise and tint the fog ([`horizon_client::custom_sky::Looks`]).
use super::*;
use horizon_client::custom_sky::{Conditions, Looks, Precipitation, Submersion, Weather};

/// The layers' eased brightness between frames, and when the last frame was.
#[derive(Default)]
pub(super) struct CustomSkyView {
    state: horizon_client::custom_sky::State,
    last: Option<std::time::Instant>,
}

impl Game<'_> {
    /// Fills the renderer's custom sky layers for this frame; `camera` is the eye's position.
    /// Nothing for the title screen, the Nether (it has no sky) or a sky a shader pack draws.
    pub(super) fn custom_sky_frame(
        &mut self,
        camera: [f64; 3],
        sky: &horizon_client::environment::Sky,
        (rain, thunder): (f32, f32),
        title: bool,
    ) {
        let Some(mut draws) = self
            .renderer
            .as_mut()
            .map(|r| std::mem::take(r.custom_sky_draws()))
        else {
            return;
        };
        draws.clear();
        let world = match self.dim {
            Dim::Overworld | Dim::Extra(_) => Some(0),
            Dim::End => Some(1),
            Dim::Nether => None,
        };
        let now = std::time::Instant::now();
        let seconds = self
            .custom_sky
            .last
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let mut drawn = false;
        if let Some(world) =
            world.filter(|&w| !title && self.settings.horizon.sky && self.pack.custom_sky.has(w))
        {
            drawn = true;
            let mut state = std::mem::take(&mut self.custom_sky.state);
            // Level.isThundering / isRaining.
            let weather = if thunder > 0.9 && rain > 0.2 {
                Weather::Thunder
            } else if rain > 0.2 {
                Weather::Rain
            } else {
                Weather::Clear
            };
            let (bx, by, bz) = (
                camera[0].floor() as i32,
                camera[1].floor() as i32,
                camera[2].floor() as i32,
            );
            // `Biome.getPrecipitationAt` (game/world/weather.rs's `precipitation`).
            let snows = self.world.chunks.get(&(bx >> 4, bz >> 4)).and_then(|chunk| {
                self.res
                    .biomes()
                    .get(chunk.biome(bx, by, bz))
                    .snows_at(bx, by, bz)
            });
            let precipitation = match snows {
                Some(true) => Precipitation::Snow,
                Some(false) => Precipitation::Rain,
                None => Precipitation::None,
            };
            let effects: Vec<&str> = self
                .potions
                .effects
                .list
                .iter()
                .map(|e| &*e.id)
                .collect();
            let submersion = match self.camera_submersion(camera) {
                horizon_client::fog::FogType::Water => Submersion::Water,
                horizon_client::fog::FogType::Lava => Submersion::Lava,
                horizon_client::fog::FogType::PowderSnow => Submersion::PowderSnow,
                _ => Submersion::Air,
            };
            let conditions = Conditions {
                day_time: self.view_day_time(),
                game_time: self.world.game_time,
                weather,
                biome: self.biome_at(camera),
                y: by,
                x: camera[0],
                z: camera[2],
                dimension: self.dim.id(),
                precipitation,
                effects: &effects,
                submersion,
                dense_fog: self.boss_overlay.should_create_world_fog(),
                skyboxes: self.settings.horizon.custom_skyboxes,
            };
            self.pack.custom_sky.draws(
                world,
                &conditions,
                sky.sun_angle / 360.0,
                seconds,
                &mut state,
                &mut draws,
            );
            self.custom_sky.state = state;
        }
        if !drawn {
            self.custom_sky.state.looks = Looks::default();
        }
        if let Some(renderer) = self.renderer.as_mut() {
            *renderer.custom_sky_draws() = draws;
        }
    }
}

impl Game<'_> {
    /// The frame's skyboxes on the vanilla sky's other parts: the sun's and moon's quads
    /// (`celestial_geometry`: the moon's at the low HDR tier) fade by their visibility, as do the
    /// stars and the sunrise glow.
    pub(super) fn custom_sky_looks(
        &self,
        celestial: &mut [Vertex],
        stars: &mut Option<(glam::Mat4, f32)>,
        sky: &mut horizon_client::environment::Sky,
    ) {
        let looks = self.custom_sky.state.looks;
        if looks == Looks::default() {
            return;
        }
        for v in celestial.iter_mut() {
            let moon = (v.layer >> 16) as u8 == horizon_client::mesher::LOW;
            let shown = if moon { looks.moon } else { looks.sun };
            let alpha = ((v.color >> 24) as f32 * shown.clamp(0.0, 1.0)).round() as u32;
            v.color = (v.color & 0x00FF_FFFF) | alpha.min(255) << 24;
        }
        if let Some((_, brightness)) = stars.as_mut() {
            *brightness *= looks.stars.clamp(0.0, 1.0);
        }
        *stars = stars.filter(|(_, b)| *b > 0.0);
        sky.sunrise_color[3] *= looks.sunrise.clamp(0.0, 1.0);
    }

    /// The fog colour under the frame's skyboxes' (Nuit's `fog.modifyColors`), in air only.
    pub(super) fn custom_sky_fog(&self, fog_type: horizon_client::fog::FogType, color: [f32; 4]) -> [f32; 4] {
        let looks = &self.custom_sky.state.looks;
        if looks.fog.is_none() || !matches!(fog_type, horizon_client::fog::FogType::Atmospheric) {
            return color;
        }
        let [r, g, b] = looks.fog_color([color[0], color[1], color[2]]);
        [r, g, b, color[3]]
    }
}
