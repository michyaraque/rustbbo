use ui::layout::Node;

use crate::modules::game_hotel_view::kit::{Action, Kit, caption, colorize, image};
use crate::modules::game_hotel_view::live::Live;

const TARGET: &str = "landing.view.catalog.promo.target";
const IMAGE: &str = "landing.view.catalog.promo.image.uri";
const BUTTON: &str = "open_page_button";
const CAPTIONS: [(&str, &str); 3] = [
    ("catalog_promo_caption", "landing.view.catalog.promo.caption"),
    ("catalog_promo_info", "landing.view.catalog.promo.info"),
    (BUTTON, "landing.view.catalog.open.page"),
];

pub struct CatalogPromo {
    node: Node,
}

impl CatalogPromo {
    pub fn build(kit: &mut Kit, view: &str) -> Option<Self> {
        let mut node = kit.widget(view)?;
        let (target, picture) = (kit.property(TARGET), kit.property(IMAGE));
        node.visible = !(target.is_empty() && picture.is_empty());
        image(&mut node, "picture", picture);
        for (name, key) in CAPTIONS {
            let key = format!("{key}.{target}");
            if kit.texts.raw(&key).is_some() {
                caption(&mut node, name, kit.localize(&key));
            }
        }
        if let Some(button) = node.find_mut(BUTTON).filter(|_| !target.is_empty()) {
            button.name = kit.actions.register(Action::Catalog(target));
        }
        colorize(&mut node, &kit.config.common);
        Some(Self { node: kit.autosize(node) })
    }
}

impl Live for CatalogPromo {
    fn node(&self) -> &Node {
        &self.node
    }
}
