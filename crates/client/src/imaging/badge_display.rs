use assets::furni::Visualization;
use assets::gamedata::base_class;
use proto::messages::StuffValues;
use render::TexRect;

use crate::content::UiContent;
use crate::engine::assets::AssetStore;

const BADGE_ALBUM: &str = "${image.library.url}album1584/";
const BADGE: usize = 1;

pub fn badge_url(code: &str) -> String {
    format!("{BADGE_ALBUM}{code}.png")
}

pub fn shown_badge(assets: &mut AssetStore, content: &UiContent, class: &str, values: &StuffValues) -> Option<TexRect> {
    let model = assets.peek(base_class(class))?.library.furni.as_ref()?;
    let StuffValues::Strings(values) = values else { return None };
    let code = values.get(BADGE).filter(|code| model.visualization == Visualization::BadgeDisplay && !code.is_empty())?;
    let name = badge_url(code);
    assets.image(&name, || content.url(&name))
}
