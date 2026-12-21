use proto::messages::BonusRareInfo;
use ui::layout::Node;
use ui::skin::Rect;

use super::config::property;
use super::kit::{Action, Kit, colorize};
use crate::content::localization::Params;

const HEADER_KEY: &str = "landing.view.bonus.rare.header";
const STATUS_KEY: &str = "landing.view.bonus.rare.status";
const IMAGE_VARIABLE: &str = "landing.view.bonus.rare.image.uri";
const NO_PRODUCT: i32 = -1;

pub struct BonusRare {
    pub node: Node,
    template: Node,
    info: Option<BonusRareInfo>,
    stale: bool,
}

fn progress(track: Rect, done: i32, total: i32) -> Option<(i32, i32)> {
    let filled = (total > 0).then(|| (f64::from(done) / f64::from(total) * f64::from(track.w)) as i32)?;
    Some((filled, track.x + filled))
}

fn set_progress(node: &mut Node, done: i32, total: i32) {
    let Some((width, end)) = node.find("bar_a_bkg").and_then(|track| progress(track.rect, done, total)) else { return };
    if let Some(fill) = node.find_mut("bar_a_c") {
        fill.rect.w = width;
    }
    if let Some(edge) = node.find_mut("bar_a_r") {
        edge.rect.x = end;
    }
}

fn caption(node: &mut Node, name: &str, text: String) {
    if let Some(label) = node.find_mut(name) {
        label.caption = text;
    }
}

impl BonusRare {
    pub fn build(kit: &mut Kit) -> Self {
        let mut template = kit.layouts().bonus_rare.root.clone();
        colorize(&mut template, &kit.config.common);
        if let Some(button) = template.find_mut("buy_button") {
            button.name = kit.actions.register(Action::Credits);
        }
        template.visible = false;
        Self { node: kit.autosize(template.clone()), template, info: None, stale: false }
    }

    pub fn on_info(&mut self, info: &BonusRareInfo) {
        self.info = Some(info.clone());
        self.stale = true;
    }

    pub fn prepare(&mut self, kit: &mut Kit) -> bool {
        let Some(info) = self.info.as_ref().filter(|_| std::mem::take(&mut self.stale)) else { return false };
        let mut node = self.template.clone();
        node.visible = info.class_id != NO_PRODUCT;
        if let Some(name) = kit.products.name(&info.product_code) {
            if let Some(image) = node.find_mut("promo_image") {
                image.vars.insert("asset_uri".into(), property(kit.variables, IMAGE_VARIABLE).into());
            }
            let (total, required) = (info.total_coins.to_string(), info.coins_still_required.to_string());
            caption(&mut node, "header", kit.localize(HEADER_KEY).fill_param("rarename", name).fill_param("amount", &total));
            caption(&mut node, "status", kit.localize(STATUS_KEY).fill_param("amount", &required).fill_param("total", &total));
            set_progress(&mut node, info.total_coins - info.coins_still_required, info.total_coins);
        }
        self.node = kit.autosize(node);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_fills_with_the_coins_already_bought() {
        let track = Rect::new(4, 3, 292, 17);
        assert_eq!(progress(track, 100, 120), Some((243, 247)));
        assert_eq!(progress(track, 0, 120), Some((0, 4)));
        assert_eq!(progress(track, 0, 0), None);
    }
}
