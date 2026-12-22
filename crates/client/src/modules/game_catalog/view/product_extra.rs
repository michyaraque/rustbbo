use ui::layout::Node;
use ui::skin::Rect;

use super::page::{product_panel, product_view};
use super::{CatalogView, set_var};

const EXTRA: &str = "dynamic_badge";
const BACKGROUND: &str = "asset_image";
const BADGE: &str = "badge_image";
const CHAT_STYLE: &str = "chat_style";
const MARGIN_X: i32 = 6;
const MARGIN_Y: i32 = 44;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductExtra {
    Badge(String),
    ChatStyle(Option<String>),
    NinjaEffect,
}

impl ProductExtra {
    fn background(&self) -> (&'static str, (i32, i32)) {
        match self {
            Self::Badge(_) => ("catalogue_badge_background", (42, 42)),
            Self::ChatStyle(_) => ("catalogue_chatstyle_background", (60, 42)),
            Self::NinjaEffect => ("catalogue_effects_ninja", (36, 36)),
        }
    }

    fn place(&self, panel: Rect) -> (i32, i32) {
        let (width, height) = self.background().1;
        let y = match self {
            Self::NinjaEffect => MARGIN_Y,
            Self::Badge(_) | Self::ChatStyle(_) => panel.h - height - MARGIN_Y,
        };
        (panel.w - width - MARGIN_X, y)
    }

    fn node(&self, template: &Node, panel: Rect) -> Node {
        let mut extra = template.clone();
        extra.name = EXTRA.into();
        let (asset, (width, height)) = self.background();
        extra.resize(width, height);
        (extra.rect.x, extra.rect.y) = self.place(panel);
        if let Some(background) = extra.find_mut(BACKGROUND) {
            background.resize(width, height);
            set_var(background, "asset_uri", asset);
        }
        let (badge, style) = match self {
            Self::Badge(url) => (Some(url), None),
            Self::ChatStyle(url) => (None, url.as_ref()),
            Self::NinjaEffect => (None, None),
        };
        for (name, picture) in [(BADGE, badge), (CHAT_STYLE, style)] {
            let Some(node) = extra.find_mut(name) else { continue };
            node.visible = picture.is_some();
            if let Some(url) = picture {
                node.kind = "static_bitmap".into();
                set_var(node, "asset_uri", url);
                set_var(node, "pivot_point", "center");
            }
        }
        extra
    }
}

impl CatalogView {
    pub fn show_extra(&mut self, extra: Option<&ProductExtra>) {
        let Some(panel) = product_view(&mut self.window.root).and_then(product_panel) else { return };
        panel.children.retain(|child| &*child.name != EXTRA);
        if let Some(extra) = extra {
            let node = extra.node(&self.templates.extra, panel.rect);
            panel.children.push(node);
        }
        self.window.arrange();
        self.place_badge();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extra_sits_over_the_price_and_the_ninja_effect_near_the_top() {
        let panel = Rect::new(0, 0, 360, 348);
        assert_eq!(ProductExtra::Badge(String::new()).place(panel), (312, 262));
        assert_eq!(ProductExtra::ChatStyle(None).place(panel), (294, 262));
        assert_eq!(ProductExtra::NinjaEffect.place(panel), (318, 44));
    }
}
