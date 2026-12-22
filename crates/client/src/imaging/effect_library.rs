use std::fmt::Write;

use assets::gamedata::Gamedata;
use avatar::effects::{EffectAnimation, Effects};

use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;

#[derive(Debug, Default)]
pub struct EffectLibrary {
    effects: Option<Effects>,
    key: String,
}

impl EffectLibrary {
    pub fn effects<'a>(&'a self, content: &'a AvatarContent) -> &'a Effects {
        self.effects.as_ref().unwrap_or(&content.effects)
    }

    pub fn load(&mut self, content: &AvatarContent, gamedata: &Gamedata, assets: &mut AssetStore, id: u32) -> bool {
        let effects = self.effects.get_or_insert_with(|| content.effects.clone());
        self.key.clear();
        let _ = write!(self.key, "fx.{id}");
        if effects.find(&self.key).is_some() {
            return true;
        }
        let mut parsed = Vec::new();
        for &library in content.effect_map.libraries(&self.key[3..]) {
            let (name, revision) = (content.map.name(library), content.map.revision(library));
            if assets.is_failed(name) {
                continue;
            }
            let Some(loaded) = assets.library(name, || gamedata.figure_url(name, revision)) else { return false };
            parsed.extend(loaded.library.animations.as_ref().and_then(EffectAnimation::from_animations));
        }
        if !parsed.iter().any(|animation| *animation.name == *self.key) {
            parsed.push(EffectAnimation::empty(&self.key));
        }
        for animation in parsed {
            effects.register(animation);
        }
        true
    }
}
