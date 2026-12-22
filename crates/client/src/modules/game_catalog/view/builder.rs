use ui::layout::Node;

use super::{CatalogView, set_var};
use crate::content::{CatalogLayouts, UiContent};
use crate::engine::text::TextCache;
use crate::modules::game_catalog::price::{Price, fill_price};

const WIDGET: &str = "builderWidget";
const PURCHASE: &str = "purchaseWidget";
const PLACE_ONE: &str = "place_one";
const PLACE_MANY: &str = "place_many";
const ERROR_CONTAINER: &str = "error_container";
const ERROR_ICON: &str = "error_icon";
const ERROR_MESSAGE: &str = "error_message";
const ADDONS_LIST: &str = "addons_list";
const LOYALTY_LIST: &str = "loyalty_list";
const TRIAL_WARNING: &str = "trial_warning";
const ITEM_BUY: &str = "item_buy";
pub const BUY_PREFIX: &str = "builder_buy_";
const SUBSCRIBE_BIG: &str = "subscribe_button_big";
const SUBSCRIBE: &str = "subscribe_button";
const SUBSCRIBE_SMS: &str = "subscribe_button_sms";
const TRY: &str = "try_button";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscriptionClick {
    Subscribe,
    SubscribeByPhone,
}

impl SubscriptionClick {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            SUBSCRIBE_BIG | SUBSCRIBE => Some(Self::Subscribe),
            SUBSCRIBE_SMS => Some(Self::SubscribeByPhone),
            _ => None,
        }
    }
}

pub fn attach_builder(page: &mut Node, layouts: &CatalogLayouts) {
    if let Some(holder) = page.find_mut(WIDGET) {
        let mut view = layouts.builder_widget.root.clone();
        view.rect.x = 0;
        view.rect.y = 0;
        match holder.children.first_mut() {
            Some(first) => *first = view,
            None => holder.children.push(view),
        }
        holder.visible = true;
    }
    if let Some(purchase) = page.find_mut(PURCHASE) {
        purchase.visible = false;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuilderError {
    Hidden,
    Shown { icon: &'static str, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuilderWidget {
    pub enabled: bool,
    pub error: BuilderError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SubscriptionButtons {
    pub big: bool,
    pub small: bool,
    pub try_page: bool,
    pub sms: bool,
}

impl SubscriptionButtons {
    pub fn of(member: bool, try_page_exists: bool, sms_page: bool) -> Self {
        let mut buttons =
            if member || !try_page_exists { Self { big: true, ..Self::default() } } else { Self { try_page: true, ..Self::default() } };
        if sms_page {
            buttons.sms = true;
            if buttons.big {
                buttons.big = false;
                buttons.small = false;
            }
        }
        buttons
    }
}

pub struct ListEntry {
    pub header: String,
    pub price: Price,
    pub enabled: bool,
}

impl CatalogView {
    pub fn set_builder_header(&mut self, ui: &UiContent, cache: &mut TextCache, title: &str, membership: &str, limit: &str) {
        self.window.caption("builder.header.title", title);
        for (name, html) in [("builder.header.status.membership", membership), ("builder.header.status.limit", limit)] {
            self.status.set(&mut self.window, ui, cache, name, html);
        }
    }

    pub fn set_builder_widget(&mut self, widget: &BuilderWidget) {
        if self.window.root.find(WIDGET).is_none_or(|w| !w.visible) {
            return;
        }
        self.window.enable(PLACE_ONE, widget.enabled);
        self.window.enable(PLACE_MANY, widget.enabled);
        match &widget.error {
            BuilderError::Hidden => self.window.show(ERROR_CONTAINER, false),
            BuilderError::Shown { icon, message } => {
                self.window.show(ERROR_CONTAINER, true);
                if let Some(n) = self.window.node_mut(ERROR_ICON) {
                    set_var(n, "asset_uri", icon);
                }
                self.window.caption(ERROR_MESSAGE, message.clone());
            }
        }
        self.window.arrange();
    }

    pub fn set_subscription(&mut self, buttons: SubscriptionButtons) {
        if self.window.root.find(TRY).is_none() {
            return;
        }
        self.window.show(SUBSCRIBE_BIG, buttons.big);
        self.window.show(SUBSCRIBE, buttons.small);
        self.window.show(TRY, buttons.try_page);
        self.window.show(SUBSCRIBE_SMS, buttons.sms);
        if buttons.sms && !buttons.try_page {
            let at = self.window.root.find(TRY).map(|t| (t.rect.x, t.rect.y));
            if let (Some((x, y)), Some(sms)) = (at, self.window.node_mut(SUBSCRIBE_SMS)) {
                sms.rect.x = x;
                sms.rect.y = y;
            }
        }
        self.window.arrange();
    }

    pub fn set_builder_list(&mut self, entries: &[ListEntry], member: bool) {
        self.window.show(TRIAL_WARNING, !member);
        let price_template = self.templates.price.clone();
        let currency = &self.currency;
        for (name, loyalty) in [(ADDONS_LIST, false), (LOYALTY_LIST, true)] {
            let Some(list) = self.window.root.find_mut(name).and_then(|l| l.find_tag_mut("_ITEMLIST")) else { continue };
            if list.children.is_empty() {
                continue;
            }
            let template = list.children.remove(0);
            list.children = entries
                .iter()
                .enumerate()
                .map(|(i, entry)| {
                    let mut item = template.clone();
                    if let Some(n) = item.find_mut("item_header") {
                        n.caption = entry.header.clone();
                    }
                    if let Some(n) = item.find_mut(ITEM_BUY) {
                        n.name = format!("{BUY_PREFIX}{i}").into();
                        if !entry.enabled && !loyalty {
                            n.state = ui::skin::State::Disabled;
                        }
                    }
                    if loyalty {
                        if let Some(box_) = item.find_mut("item_cost_box") {
                            box_.children = vec![fill_price(&price_template, &entry.price, currency)];
                        }
                    } else {
                        if let Some(n) = item.find_mut("item_price") {
                            n.caption = entry.price.credits.to_string();
                        }
                        if entry.price.points > 0 {
                            for part in ["diamonds_icon", "diamonds_price"] {
                                if let Some(n) = item.find_mut(part) {
                                    n.visible = true;
                                }
                            }
                            if let Some(n) = item.find_mut("diamonds_price") {
                                n.caption = entry.price.points.to_string();
                            }
                        }
                    }
                    item
                })
                .collect();
        }
        self.window.arrange();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_subscription_button_has_its_own_way_in() {
        let clicks = [SUBSCRIBE_BIG, SUBSCRIBE, SUBSCRIBE_SMS, TRY].map(SubscriptionClick::named);
        let (web, phone) = (SubscriptionClick::Subscribe, SubscriptionClick::SubscribeByPhone);
        assert_eq!(clicks, [Some(web), Some(web), Some(phone), None]);
    }

    #[test]
    fn subscription_buttons_follow_the_membership_and_pages() {
        assert_eq!(SubscriptionButtons::of(true, true, false), SubscriptionButtons { big: true, ..Default::default() });
        assert_eq!(SubscriptionButtons::of(false, true, false), SubscriptionButtons { try_page: true, ..Default::default() });
        assert_eq!(SubscriptionButtons::of(false, false, false), SubscriptionButtons { big: true, ..Default::default() });
        assert_eq!(SubscriptionButtons::of(true, true, true), SubscriptionButtons { sms: true, ..Default::default() });
        assert_eq!(SubscriptionButtons::of(false, true, true), SubscriptionButtons { try_page: true, sms: true, ..Default::default() });
    }
}
