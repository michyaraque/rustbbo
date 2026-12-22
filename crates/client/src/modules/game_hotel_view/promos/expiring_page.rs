use proto::messages::ExpiringCatalogPage;
use ui::layout::Node;

use crate::modules::game_hotel_view::count::Countdown;
use crate::modules::game_hotel_view::kit::{Action, Kit, caption, colorize, image, position_after_and_stretch};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request, named};

const BUTTON: &str = "open_catalog_button";
const COUNTDOWN: &str = "countdown_widget";
const TEXTS: &str = "landing.view.pageexpiry.page";
const REFRESH_PERIOD: f64 = 30.0;

pub struct ExpiringPage {
    node: Node,
    page: ExpiringCatalogPage,
    countdown: Countdown,
    asked: Option<f64>,
    stale: bool,
}

fn picture(page: &ExpiringCatalogPage) -> String {
    if page.image.is_empty() {
        format!("${{image.library.url}}reception/catalog_teaser_{}.png", page.name)
    } else {
        format!("${{image.library.url}}{}", page.image)
    }
}

impl ExpiringPage {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("expiring_catalog_page")?;
        colorize(&mut node, &kit.config.common);
        let mut node = kit.autosize(node);
        position_after_and_stretch(&mut node, "page_expiry_title", "hdr_line");
        node.visible = false;
        Some(Self { node, page: ExpiringCatalogPage::default(), countdown: Countdown::default(), asked: None, stale: false })
    }

    fn count(&mut self, kit: &Kit) {
        if let Some(widget) = self.node.find_mut(COUNTDOWN) {
            self.countdown.write(kit, widget);
        }
    }
}

impl Live for ExpiringPage {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        if self.asked.is_none_or(|asked| asked + REFRESH_PERIOD < out.now) {
            self.asked = Some(out.now);
            out.push(Request::ExpiringPage);
        }
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        if let Reply::ExpiringPage(page) = reply {
            self.countdown.start(page.seconds_left, out.now);
            self.page = page.clone();
            self.stale = true;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.node.visible = !self.page.name.is_empty();
        }
        if !self.node.visible || !(stale || self.countdown.is_outdated(kit.now)) {
            return stale;
        }
        self.count(kit);
        if stale {
            for (name, part) in [("page_header_txt", "header"), ("page_desc_txt", "desc")] {
                caption(&mut self.node, name, kit.localize(&format!("{TEXTS}.{}.{part}", self.page.name)));
            }
            image(&mut self.node, "promo_bitmap", picture(&self.page));
        }
        self.node = kit.autosize(std::mem::take(&mut self.node));
        true
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        if named(path, BUTTON) {
            out.perform(Action::Catalog(self.page.name.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_without_a_picture_shows_its_teaser() {
        let page = |image: &str| ExpiringCatalogPage { name: "plants".into(), seconds_left: 1, image: image.into() };
        assert_eq!(picture(&page("")), "${image.library.url}reception/catalog_teaser_plants.png");
        assert_eq!(picture(&page("reception/x.png")), "${image.library.url}reception/x.png");
    }
}
