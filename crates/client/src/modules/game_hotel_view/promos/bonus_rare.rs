use proto::messages::BonusRareInfo;
use ui::layout::Node;
use ui::skin::Rect;

use crate::modules::game_hotel_view::kit::{Action, Kit, caption, colorize, image};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request};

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

impl BonusRare {
    pub fn build(kit: &mut Kit, out: &mut Outbox) -> Self {
        out.push(Request::BonusRare);
        let mut template = kit.layouts().bonus_rare.root.clone();
        colorize(&mut template, &kit.config.common);
        if let Some(button) = template.find_mut("buy_button") {
            button.name = kit.actions.register(Action::Credits);
        }
        template.name = kit.actions.widget_name();
        template.visible = false;
        Self { node: kit.autosize(template.clone()), template, info: None, stale: false }
    }
}

impl Live for BonusRare {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        out.push(Request::BonusRare);
    }

    fn receive(&mut self, reply: &Reply, _: &mut Outbox) {
        if let Reply::BonusRare(info) = reply {
            self.info = Some(info.clone());
            self.stale = true;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let Some(info) = self.info.as_ref().filter(|_| std::mem::take(&mut self.stale)) else { return false };
        let mut node = self.template.clone();
        node.visible = info.class_id != NO_PRODUCT;
        if let Some(name) = kit.products.name(&info.product_code) {
            image(&mut node, "promo_image", kit.property(IMAGE_VARIABLE));
            let (total, required) = (info.total_coins.to_string(), info.coins_still_required.to_string());
            caption(&mut node, "header", kit.text_with(HEADER_KEY, &[("rarename", name), ("amount", &total)]));
            caption(&mut node, "status", kit.text_with(STATUS_KEY, &[("amount", &required), ("total", &total)]));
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
