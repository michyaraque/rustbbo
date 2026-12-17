use ui::layout::Node;

use super::view::InventoryView;

pub const BADGE_PREFIX: &str = "owned_badge:";
const BADGES: &str = "badges";
const BADGE_ALBUM: &str = "${image.library.url}album1584/";
const THUMB_NORMAL: u32 = 0xCCCCCC;
const THUMB_UNSEEN: u32 = 0x9CCB65;
const HIDDEN: [&str; 4] = ["item_grid_pages", "myBadgesTitle", "achievements_score_container", "badgeRarityBorder"];
const THUMB_PARTS_HIDDEN: [&str; 2] = ["bitmap", "number_container"];

pub struct BadgeThumb<'a> {
    pub code: &'a str,
    pub selected: bool,
    pub unseen: bool,
}

pub struct BadgeDetails {
    pub code: String,
    pub name: String,
    pub description: String,
    pub rarity: String,
    pub rarity_color: u32,
    pub owners: Option<String>,
    pub button: String,
    pub enabled: bool,
}

pub fn badge_url(code: &str) -> String {
    format!("{BADGE_ALBUM}{code}.png")
}

fn badge_image(node: &mut Node, code: &str) {
    node.kind = "static_bitmap".into();
    node.visible = true;
    node.vars.insert("asset_uri".into(), badge_url(code).into());
    node.vars.insert("pivot_point".into(), "center".into());
    node.vars.insert("stretched_x".into(), "false".into());
    node.vars.insert("stretched_y".into(), "false".into());
}

impl InventoryView {
    pub fn prepare_badges(&mut self) {
        let Some(area) = self.window.root.find_mut("contentArea").and_then(|a| a.children.iter_mut().find(|c| &*c.name == BADGES)) else {
            return;
        };
        for name in HIDDEN {
            if let Some(n) = area.find_mut(name) {
                n.visible = false;
            }
        }
    }

    fn badge_thumb(&self, thumb: &BadgeThumb) -> Node {
        let mut node = self.thumb.clone();
        node.name = format!("{BADGE_PREFIX}{}", thumb.code).into();
        for name in THUMB_PARTS_HIDDEN {
            if let Some(n) = node.find_mut(name) {
                n.visible = false;
            }
        }
        if let Some(bg) = node.find_tag_mut("BG_COLOR") {
            bg.color = Some(if thumb.unseen { THUMB_UNSEEN } else { THUMB_NORMAL });
        }
        if let Some(n) = node.find_mut("badge") {
            badge_image(n, thumb.code);
        }
        if let Some(n) = node.find_mut("outline") {
            n.visible = thumb.selected;
        }
        node
    }

    pub fn set_badges(&mut self, inactive: &[BadgeThumb], worn: &[BadgeThumb]) {
        let inactive: Vec<Node> = inactive.iter().map(|t| self.badge_thumb(t)).collect();
        let worn: Vec<Node> = worn.iter().map(|t| self.badge_thumb(t)).collect();
        if let Some(grid) = self.window.root.find_mut("inactive_items").and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = inactive;
        }
        if let Some(grid) = self.window.root.find_mut("active_items") {
            grid.children = worn;
        }
        self.window.arrange();
    }

    pub fn set_badge_details(&mut self, details: Option<&BadgeDetails>, wear: &str) {
        let window = &mut self.window;
        if let Some(image) = window.node_mut("badge_image") {
            match details {
                Some(d) => badge_image(image, &d.code),
                None => image.visible = false,
            }
        }
        window.caption("badgeName", details.map(|d| d.name.clone()).unwrap_or_default());
        let description = details.map(|d| d.description.clone()).unwrap_or_default();
        window.show("badgeDescription", !description.is_empty());
        window.caption("badgeDescription", description);
        window.show("badgeRarityTag", details.is_some());
        if let Some(d) = details {
            window.caption("badgeRarity", d.rarity.clone());
            if let Some(tag) = window.node_mut("badgeRarityTag") {
                tag.color = Some(d.rarity_color);
            }
        }
        let owners = details.and_then(|d| d.owners.clone());
        window.show("badgeOwnerCount", owners.is_some());
        window.caption("badgeOwnerCount", owners.unwrap_or_default());
        if let Some(button) = window.node_mut("wearBadge_button") {
            button.set_caption(details.map_or(wear, |d| d.button.as_str()));
        }
        window.enable("wearBadge_button", details.is_some_and(|d| d.enabled));
        window.arrange();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::bitmap::BitmapFit;
    use ui::layout::Layout;
    use ui::skin::Rect;

    #[test]
    fn badge_images_keep_their_size_and_centre_like_the_badge_widget() {
        let xml = r#"<layout name="t" width="44" height="44"><window><region x="0" y="0" width="44" height="44" params="0" style="0" name="badge"/></window></layout>"#;
        let mut layout = Layout::parse(xml, |_| None).unwrap();
        let node = layout.root.find_mut("badge").unwrap();
        badge_image(node, "TST01");
        let p = BitmapFit::from_node(node).place((39, 41), Rect::new(0, 0, 44, 44)).unwrap();
        assert_eq!((p.x, p.y, p.w, p.h), (2.0, 1.0, 39.0, 41.0));
    }
}
