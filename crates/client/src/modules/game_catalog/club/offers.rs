use assets::gamedata::Variables;
use proto::messages::{ClubOffer, ClubOfferSource};
use ui::layout::Node;
use ui::window::Window;

use super::Writer;
use crate::content::localization::Params;
use crate::modules::game_catalog::price::{Price, fill_price};
use crate::session::club::{ClubLevel, Subscription};
use crate::windows::html_texts::HtmlTexts;

const PROMOTED_MONTHS: &str = "catalog.vip.buy.promo";
const OFFER_PREFIX: &str = "club_offer_";
const VIP_ICON: &str = "vip_icon_medium";
const BASIC_LIST: &str = "item_list_hc";
const VIP_LIST: &str = "item_list_vip";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyPage {
    Club,
    Vip,
    Loyalty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferClick {
    Buy(usize),
    Gift(usize),
    ClubWebPage,
    Benefits,
}

impl BuyPage {
    pub fn source(self) -> ClubOfferSource {
        match self {
            Self::Club => ClubOfferSource::BuyClubPage,
            Self::Vip => ClubOfferSource::BuyVipPage,
            Self::Loyalty => ClubOfferSource::LoyaltyPage,
        }
    }
}

pub fn classify(path: &[String]) -> Option<OfferClick> {
    let has = |name: &str| path.iter().any(|p| p == name);
    let offer = || path.iter().find_map(|p| p.strip_prefix(OFFER_PREFIX)?.parse().ok());
    if has("item_buy") {
        offer().map(OfferClick::Buy)
    } else if has("item_gift") {
        offer().map(OfferClick::Gift)
    } else if has("club_link") {
        Some(OfferClick::ClubWebPage)
    } else {
        has("vip_link").then_some(OfferClick::Benefits)
    }
}

fn promoted_months(variables: &Variables) -> Vec<i32> {
    let list = variables.get(PROMOTED_MONTHS).unwrap_or_default();
    list.split(',').filter_map(|m| m.trim().parse().ok()).filter(|&m| m > 0).collect()
}

pub fn listed(variables: &Variables, mut offers: Vec<ClubOffer>) -> Vec<ClubOffer> {
    let promoted = promoted_months(variables);
    offers.retain(|o| o.months > 0 && (promoted.is_empty() || promoted.contains(&o.months)));
    offers.sort_by_key(|o| o.months);
    offers
}

pub fn price(offer: &ClubOffer) -> Price {
    Price { credits: offer.credits, points: offer.points, points_type: offer.points_type }
}

fn caption(node: &mut Node, name: &str, text: String) {
    if let Some(n) = node.find_mut(name) {
        n.caption = text;
    }
}

fn club_item(writer: &Writer, offer: &ClubOffer) -> Node {
    let layouts = &writer.ui.catalog.club;
    let mut node = if offer.vip { layouts.vip_item.root.clone() } else { layouts.basic_item.root.clone() };
    caption(&mut node, "item_header", writer.text("catalog.club.item.header").fill_param("months", &offer.months.to_string()));
    caption(&mut node, "item_price", writer.text("catalog.club.price").fill_param("price", &offer.credits.to_string()));
    node
}

fn vip_item(writer: &Writer, offer: &ClubOffer) -> Node {
    let mut node = writer.ui.catalog.club.offer_item.root.clone();
    caption(&mut node, "item_header", writer.text("catalog.vip.item.header.months").fill_param("num_months", &offer.months.to_string()));
    if let Some(holder) = node.find_mut("item_price") {
        holder.children = vec![fill_price(&writer.ui.catalog.price.root, &price(offer), &writer.icons())];
    }
    if let Some(gift) = node.find_mut("item_gift") {
        gift.visible = offer.giftable;
    }
    if let Some(icon) = node.find_mut("vip_icon") {
        icon.vars.insert("asset_uri".into(), VIP_ICON.into());
    }
    node
}

fn fill_list(window: &mut Window, name: &str, items: Vec<Node>) {
    if let Some(list) = window.node_mut(name) {
        list.children = items;
    }
}

fn items(offers: &[ClubOffer], wanted: impl Fn(&ClubOffer) -> bool, build: impl Fn(&ClubOffer) -> Node) -> Vec<Node> {
    offers
        .iter()
        .enumerate()
        .filter(|(_, offer)| wanted(offer))
        .map(|(index, offer)| {
            let mut node = build(offer);
            node.name = format!("{OFFER_PREFIX}{index}").into();
            node
        })
        .collect()
}

pub fn show(writer: &mut Writer, window: &mut Window, html: &mut HtmlTexts, page: BuyPage, purse: &Subscription, offers: &[ClubOffer]) {
    match page {
        BuyPage::Club => show_club(writer, window, purse, offers),
        BuyPage::Vip | BuyPage::Loyalty => show_vip(writer, window, html, page, purse, offers),
    }
}

fn show_club(writer: &Writer, window: &mut Window, purse: &Subscription, offers: &[ClubOffer]) {
    let level = purse.level();
    let key = match level {
        ClubLevel::None => "none",
        ClubLevel::Club => "hc",
        ClubLevel::Vip => "vip",
    };
    window.caption("club_header", writer.text(&format!("catalog.club.buy.header.{key}")));
    window.caption("club_info", writer.text(&format!("catalog.club.buy.info.{key}")));
    if level == ClubLevel::None {
        window.show("club_remaining", false);
        window.show("club_remaining_bg", false);
    } else {
        let remaining = writer.text(&format!("catalog.club.buy.remaining.{key}")).fill_param("days", &purse.days_left().to_string());
        window.caption("club_remaining", remaining);
    }
    let mut basic = items(offers, |o| !o.vip, |o| club_item(writer, o));
    if level == ClubLevel::Vip {
        basic.insert(0, writer.ui.catalog.club.info_item.root.clone());
    }
    fill_list(window, BASIC_LIST, basic);
    fill_list(window, VIP_LIST, items(offers, |o| o.vip, |o| club_item(writer, o)));
}

fn show_vip(writer: &mut Writer, window: &mut Window, html: &mut HtmlTexts, page: BuyPage, purse: &Subscription, offers: &[ClubOffer]) {
    if purse.level() == ClubLevel::Vip {
        window.caption("vip_title", writer.text("catalog.vip.extend.title"));
        let info = writer.text("catalog.vip.extend.info").fill_param("days", &purse.days_left().to_string());
        html.set(window, writer.ui, writer.cache, "vip_info", &info);
    }
    if page == BuyPage::Vip {
        let link = writer.text("catalog.vip.buy.hccenter");
        html.set(window, writer.ui, writer.cache, "hccenter_link", &link);
    }
    fill_list(window, VIP_LIST, items(offers, |o| o.vip, |o| vip_item(writer, o)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(months: i32) -> ClubOffer {
        ClubOffer {
            id: months,
            product_code: "TEST_CLUB".into(),
            credits: 10,
            points: 0,
            points_type: 0,
            vip: true,
            months,
            extra_days: 0,
            giftable: false,
            days_left_after_purchase: 0,
            year: 2031,
            month: 1,
            day: 1,
        }
    }

    fn months(variables: &str) -> Vec<i32> {
        listed(&Variables::parse(variables), vec![offer(6), offer(3), offer(0), offer(1)]).iter().map(|o| o.months).collect()
    }

    #[test]
    fn offers_are_sorted_and_limited_to_the_promoted_months() {
        assert_eq!(months(""), [1, 3, 6]);
        assert_eq!(months("catalog.vip.buy.promo=1,3"), [1, 3]);
        assert_eq!(months("catalog.vip.buy.promo=x,-1"), [1, 3, 6]);
    }

    #[test]
    fn clicks_name_the_offer_and_the_button() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["item_list_vip", "club_offer_1", "item_buy"])), Some(OfferClick::Buy(1)));
        assert_eq!(classify(&path(&["item_list_vip", "club_offer_0", "item_gift"])), Some(OfferClick::Gift(0)));
        assert_eq!(classify(&path(&["clubBuyWidget", "club_link"])), Some(OfferClick::ClubWebPage));
        assert_eq!(classify(&path(&["loyaltyVipBuyWidget", "vip_link"])), Some(OfferClick::Benefits));
        assert_eq!(classify(&path(&["item_list_vip", "club_offer_0"])), None);
    }
}
