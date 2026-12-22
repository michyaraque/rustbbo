use assets::fetch::Http;
use assets::gamedata::Gamedata;
use avatar::actions::Actions;
use avatar::animation::Animations;
use avatar::compose::Inputs;
use avatar::effects::{EffectAnimation, EffectMap, Effects};
use avatar::figure::{FigureData, FigureMap};
use avatar::geometry::AvatarGeometry;

use super::bundle::Bundle;
use super::includes::Include;

const ACTION_OFFSETS: [&str; 2] = ["lay", "swim"];
const SNOW_SUITS: &str = include_str!("snow_suits.xml");

pub struct AvatarContent {
    pub figure: FigureData,
    pub map: FigureMap,
    pub animations: Animations,
    pub actions: Actions,
    pub geometry: AvatarGeometry,
    pub effects: Effects,
    pub effect_map: EffectMap,
    pub render_lib: Bundle,
}

impl AvatarContent {
    pub fn inputs(&self) -> Inputs<'_> {
        self.inputs_with(&self.effects)
    }

    pub fn inputs_with<'a>(&'a self, effects: &'a Effects) -> Inputs<'a> {
        Inputs {
            data: &self.figure,
            map: &self.map,
            animations: &self.animations,
            actions: &self.actions,
            geometry: &self.geometry,
            effects,
            effect_map: &self.effect_map,
        }
    }

    pub async fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let figure_url = gamedata.figure_data_url().ok_or("gamedata has no figurepartlist_json")?;
        let mut figure = FigureData::parse_json(&http.get_text(figure_url).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let map_url = gamedata.figure_map_url().ok_or("no figure map url")?;
        let mut map = FigureMap::parse(&http.get_text(&map_url).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let lib = Bundle::load(http, root, "avatar-render-lib").await?;
        figure.add_built_in(&lib.text(http, "HabboAvatarFigure").await?).map_err(|e| e.to_string())?;
        figure.add_built_in(SNOW_SUITS).map_err(|e| e.to_string())?;
        let animations = Animations::parse(&lib.text(http, "HabboAvatarAnimation").await?).map_err(|e| e.to_string())?;
        let geometry = AvatarGeometry::parse(&lib.text(http, "HabboAvatarGeometry").await?).map_err(|e| e.to_string())?;
        let actions_url = gamedata.avatar_actions_url().ok_or("no avatar actions url")?;
        let actions_xml = http.get_text(&actions_url).await.map_err(|e| e.to_string())?;
        let mut actions = Actions::parse(&actions_xml, &lib.text(http, "HabboAvatarPartSets").await?).map_err(|e| e.to_string())?;
        for state in ACTION_OFFSETS {
            let xml = lib.text(http, &format!("action_offset_{state}")).await?;
            actions.add_offsets(state, &xml).map_err(|e| e.to_string())?;
        }
        let effect_map = match gamedata.effect_map_url() {
            Some(url) => match http.get_text(&url).await {
                Ok(xml) => EffectMap::parse(&xml, &mut map).map_err(|e| e.to_string())?,
                Err(e) => {
                    log::warn!("effect map: {e}");
                    EffectMap::default()
                }
            },
            None => EffectMap::default(),
        };
        let mut effects = Effects::default();
        for n in 1..=4 {
            let json = Include::json(http, root, &format!("Dance{n}")).await?;
            if let Some(dance) = EffectAnimation::parse(&json).map_err(|e| e.to_string())? {
                effects.register(dance);
            }
        }
        let gesture = lib.text(http, "dance_sixseven_animation").await?;
        effects.register(EffectAnimation::parse_xml(&gesture).map_err(|e| e.to_string())?);
        log::info!(
            "avatar data: {} sets, {} figure libraries, {} actions, {} effects mapped, {} dances",
            figure.set_count(),
            map.len(),
            actions.len(),
            effect_map.len(),
            effects.len()
        );
        Ok(Self { figure, map, animations, actions, geometry, effects, effect_map, render_lib: lib })
    }
}
