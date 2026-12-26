//! The resource pack formats vanilla doesn't read (OptiFine's, Polytone's, Nuit's skyboxes) on the engine's
//! extension points ([`horizon_client_render::pack_hooks`]). Platform code (docs/layers.md): the
//! startup installs it ([`install`]) before any pack loads, and nothing in the engine names it.

mod colors;
mod creative_tabs;
mod custom_sky;
mod item_bars;
#[cfg(test)]
mod lightmap_tests;
mod lightmaps;
mod nuit;

use horizon_client_render::resource_source::ResourceSource;
use std::path::Path;
use std::sync::Arc;

use horizon_client_render::pack_hooks::PackFormats;

/// OptiFine's and Polytone's formats.
pub struct Formats;

impl PackFormats for Formats {
    fn colors(
        &self,
        root: &ResourceSource,
    ) -> Option<horizon_client_render::pack_palette::PackColors> {
        Some(colors::read(root))
    }

    fn emissive_suffix(&self, root: &ResourceSource) -> Option<String> {
        Some(horizon_optifine::emissive::suffix(root))
    }

    fn custom_sky(
        &self,
        root: &horizon_client_render::resource_source::ResourceSource,
    ) -> Option<Arc<dyn horizon_client_render::custom_sky::SkyLayers>> {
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

    fn lightmaps(
        &self,
        root: &ResourceSource,
    ) -> Option<Arc<dyn horizon_client_render::pack_hooks::Lightmaps>> {
        lightmaps::load(root)
    }

    fn item_bars(
        &self,
        root: &ResourceSource,
    ) -> Option<Arc<dyn horizon_client_render::pack_palette::ItemBars>> {
        item_bars::read(root)
    }

    fn mob_textures(
        &self,
        root: &ResourceSource,
    ) -> Option<horizon_client_render::pack_hooks::MobPackTextures> {
        Some(horizon_optifine::mob_textures::scan(root).into())
    }

    fn creative_tab_modifiers(
        &self,
        root: &Path,
    ) -> Vec<Box<dyn horizon_client_render::pack_hooks::TabModifier>> {
        creative_tabs::read(root)
    }
}

/// A pack with OptiFine's sky layers and JSON skyboxes: the skyboxes over the layers, sharing
/// the OptiFine layers' image list.
struct Both {
    optifine: custom_sky::CustomSky,
    skyboxes: nuit::NuitSky,
}

impl horizon_client_render::custom_sky::SkyLayers for Both {
    fn images(&self) -> &[horizon_client_render::custom_sky::Image] {
        &self.optifine.images
    }

    fn has(&self, world: i32) -> bool {
        self.optifine.has(world) || self.skyboxes.has(world)
    }

    fn draws(
        &self,
        world: i32,
        conditions: &horizon_client_render::custom_sky::Conditions,
        sun_turns: f32,
        seconds: f32,
        state: &mut horizon_client_render::custom_sky::State,
        out: &mut Vec<horizon_client_render::custom_sky::Draw>,
    ) {
        self.optifine
            .draws(world, conditions, sun_turns, seconds, state, out);
        self.skyboxes
            .append(world, conditions, sun_turns, seconds, state, out);
    }
}

/// Installs these formats ([`horizon_client_render::pack_hooks::install`]); the game does at startup.
pub fn install() {
    horizon_client_render::pack_hooks::install(&Formats);
}
