use proto::messages::NextLimitedOffer;
use ui::layout::Node;

use crate::modules::game_hotel_view::count::Countdown;
use crate::modules::game_hotel_view::kit::{Action, Kit, caption, colorize, show};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request, named};

const DISABLED: &str = "next.limited.rare.countdown.widget.disabled";
const GET: &str = "get";
const COUNTDOWN: &str = "countdown";
const BUTTONS: [&str; 2] = [GET, "catalogue_button"];
const REFRESH_PERIOD: f64 = 30.0;
const GRACE: f64 = 1.0;

pub struct NextLimited {
    node: Node,
    offer: Option<NextLimitedOffer>,
    countdown: Countdown,
    enabled: bool,
    asked: Option<f64>,
    ask_at: Option<f64>,
    stale: bool,
}

impl NextLimited {
    pub fn build(kit: &mut Kit, out: &mut Outbox) -> Option<Self> {
        let mut node = kit.widget("next_ltd_available")?;
        colorize(&mut node, &kit.config.common);
        node.visible = false;
        let widget = Self {
            node: kit.autosize(node),
            offer: None,
            countdown: Countdown::default(),
            enabled: !kit.flag(DISABLED),
            asked: None,
            ask_at: None,
            stale: false,
        };
        widget.ask(out);
        Some(widget)
    }

    fn ask(&self, out: &mut Outbox) {
        if self.enabled {
            out.push(Request::NextLimited);
        }
    }

    fn write(&mut self, kit: &Kit) {
        let Some(offer) = &self.offer else { return };
        if let Some(name) = kit.products.name(&offer.product) {
            caption(&mut self.node, GET, name.to_owned());
        }
        let on_sale = offer.is_on_sale();
        self.node.visible = on_sale || offer.appears_in_seconds > 0;
        if self.node.visible {
            show(&mut self.node, GET, on_sale);
            show(&mut self.node, COUNTDOWN, !on_sale);
        }
    }
}

impl Live for NextLimited {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        if self.asked.is_none_or(|asked| asked + REFRESH_PERIOD < out.now) {
            self.asked = Some(out.now);
            self.ask(out);
        }
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        if let Reply::NextLimited(offer) = reply {
            self.countdown.start(offer.appears_in_seconds, out.now);
            if offer.appears_in_seconds > 0 {
                self.ask_at = Some(out.now + f64::from(offer.appears_in_seconds) + GRACE);
            }
            self.offer = Some(offer.clone());
            self.stale = true;
        }
    }

    fn prepare(&mut self, kit: &mut Kit, out: &mut Outbox) -> bool {
        if self.ask_at.take_if(|at| *at <= kit.now).is_some() {
            self.ask(out);
        }
        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.write(kit);
        }
        if !stale && !(self.node.visible && self.countdown.is_outdated(kit.now)) {
            return false;
        }
        if let Some(widget) = self.node.find_mut(COUNTDOWN) {
            self.countdown.write(kit, widget);
        }
        self.node = kit.autosize(std::mem::take(&mut self.node));
        true
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        let Some(offer) = self.offer.as_ref().filter(|offer| offer.is_on_sale()) else { return };
        if BUTTONS.iter().any(|button| named(path, button)) {
            out.perform(Action::CatalogOffer { page_id: offer.page_id, offer_id: offer.offer_id });
        }
    }
}
