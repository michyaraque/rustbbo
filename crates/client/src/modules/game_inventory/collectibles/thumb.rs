use proto::messages::CollectibleItem;
use ui::layout::Node;

use crate::collectibles::preview::icon;
use crate::imaging::product_icon::{Catalogue, ProductIcons};
use crate::modules::game_inventory::view::{THUMB_NORMAL, THUMB_UNSEEN};

const BACKGROUND: &str = "BG_COLOR";
const ICON: &str = "nft_icon";
const NUMBER: &str = "number";
const NUMBER_CONTAINER: &str = "number_container";
const OUTLINE: &str = "outline";
const LOCKED_BLEND: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenFace {
    pub free: usize,
    pub selected: bool,
    pub unseen: bool,
}

pub struct TokenThumb(Node);

impl TokenThumb {
    pub fn new(thumb: Node) -> Self {
        Self(thumb)
    }

    pub fn size(&self) -> (i32, i32) {
        (self.0.rect.w, self.0.rect.h)
    }

    pub fn node(
        &self,
        name: String,
        slot: &str,
        item: &CollectibleItem,
        face: TokenFace,
        icons: &mut ProductIcons,
        catalogue: &Catalogue,
    ) -> Node {
        let mut node = self.0.clone();
        node.name = name.into();
        if let Some(background) = node.find_tag_mut(BACKGROUND) {
            background.color = Some(if face.unseen { THUMB_UNSEEN } else { THUMB_NORMAL });
        }
        if let Some(widget) = node.find_mut(ICON) {
            icons.show(widget, slot, &icon(item), catalogue);
            if face.free == 0 {
                fade(widget);
            }
        }
        if let Some(container) = node.find_mut(NUMBER_CONTAINER) {
            container.visible = face.free > 1;
        }
        if let Some(number) = node.find_mut(NUMBER) {
            number.caption = face.free.to_string();
        }
        if let Some(outline) = node.find_mut(OUTLINE) {
            outline.visible = face.selected;
        }
        node
    }
}

fn fade(node: &mut Node) {
    node.blend = LOCKED_BLEND;
    node.children.iter_mut().for_each(fade);
}
