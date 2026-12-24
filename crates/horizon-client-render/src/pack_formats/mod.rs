//! The resource pack formats vanilla doesn't read (OptiFine's, Polytone's, Nuit's skyboxes) on the engine's
//! extension points ([`crate::pack_hooks`]). This is platform code (docs/layers.md) kept in this
//! crate until the platform's executable installs it: it uses only the crate's public API, so it
//! moves to a platform crate unchanged, and nothing else in the crate names it.

mod colors;
mod custom_sky;
mod item_bars;
mod nuit;

use crate::resource_source::ResourceSource;
use std::sync::Arc;

use crate::pack_hooks::PackFormats;

/// OptiFine's and Polytone's formats.
pub struct Formats;

impl PackFormats for Formats {
    fn colors(&self, root: &ResourceSource) -> Option<crate::pack_palette::PackColors> {
        Some(colors::read(root))
    }

    fn emissive_suffix(&self, root: &ResourceSource) -> Option<String> {
        Some(horizon_optifine::emissive::suffix(root))
    }

    fn custom_sky(
        &self,
        root: &crate::resource_source::ResourceSource,
    ) -> Option<Arc<dyn crate::custom_sky::SkyLayers>> {
        let sky = custom_sky::CustomSky::load(root);
        let mut skyboxes = nuit::NuitSky::load(root);
        match (sky.is_empty(), skyboxes.is_empty()) {
            (true, true) => None,
            (false, true) => Some(Arc::new(sky) as _),
            (true, false) => Some(Arc::new(skyboxes) as _),
            (false, false) => {
                // One list of images: the OptiFine layers' first.
                let mut both = Both { optifine: sky, skyboxes: Default::default() };
                skyboxes.base = both.optifine.images.len() as u16;
                both.optifine.images.append(&mut skyboxes.images);
                both.skyboxes = skyboxes;
                Some(Arc::new(both) as _)
            }
        }
    }

    fn item_bars(&self, root: &ResourceSource) -> Option<Arc<dyn crate::pack_palette::ItemBars>> {
        item_bars::read(root)
    }
}

/// A pack with OptiFine's sky layers and JSON skyboxes: the skyboxes over the layers, sharing
/// the OptiFine layers' image list.
struct Both {
    optifine: custom_sky::CustomSky,
    skyboxes: nuit::NuitSky,
}

impl crate::custom_sky::SkyLayers for Both {
    fn images(&self) -> &[crate::custom_sky::Image] {
        &self.optifine.images
    }

    fn has(&self, world: i32) -> bool {
        self.optifine.has(world) || self.skyboxes.has(world)
    }

    fn draws(
        &self,
        world: i32,
        conditions: &crate::custom_sky::Conditions,
        sun_turns: f32,
        seconds: f32,
        state: &mut crate::custom_sky::State,
        out: &mut Vec<crate::custom_sky::Draw>,
    ) {
        self.optifine
            .draws(world, conditions, sun_turns, seconds, state, out);
        self.skyboxes
            .append(world, conditions, sun_turns, seconds, state, out);
    }
}

/// Installs these formats ([`crate::pack_hooks::install`]); the game does at startup.
pub fn install() {
    crate::pack_hooks::install(&Formats);
}
