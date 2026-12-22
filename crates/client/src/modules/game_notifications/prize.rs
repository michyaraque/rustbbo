use proto::messages::CollectibleItem;
use ui::window::Window;

use crate::collectibles::names::rarity_color;
use crate::collectibles::preview::icon;
use crate::host::Boot;
use crate::imaging::product_icon::{Catalogue, ProductIcons};

const ICON: &str = "icon_widget";
const SLOT: &str = "prize_icon";
const RARITY: &str = "rarity_text";
const RARITY_KEY: &str = "collectibles.item.rarity";

fn rarity_caption(label: &str, rarity: &str) -> String {
    format!("{label}: {rarity}")
}

pub fn show(window: &mut Window, item: &CollectibleItem, boot: &Boot) -> ProductIcons {
    let mut icons = ProductIcons::default();
    let catalogue = Catalogue { ui: &boot.content.ui, chat: &boot.content.chat, gamedata: &boot.gamedata };
    if let Some(widget) = window.node_mut(ICON) {
        icons.show(widget, SLOT, &icon(item), &catalogue);
    }
    if let Some(rarity) = window.node_mut(RARITY) {
        let label = boot.gamedata.texts.get(RARITY_KEY).unwrap_or_default();
        rarity.set_caption(&rarity_caption(&label, &item.rarity));
        rarity.colorize(rarity_color(&item.rarity));
    }
    window.arrange();
    icons
}
