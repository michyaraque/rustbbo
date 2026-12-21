use assets::gamedata::{Gamedata, color_index};
use proto::messages::{CatalogOffer, ClubGiftInfo, ClubGiftTerms};
use render::Quad;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::Writer;
use crate::content::localization::Params;
use crate::engine::assets::AssetStore;
use crate::imaging::furni_image::FurniImages;
use crate::modules::game_catalog::product::{furni_of, product_name};
use crate::session::club::Subscription;

const LIST: &str = "gift_list";
const GIFT_PREFIX: &str = "club_gift_";
const ICON_PREFIX: &str = "club_gift_icon_";
const DAYS_IN_MONTH: i32 = 31;
const LONG: &str = ".long";

fn split(days: i32) -> (i32, i32) {
    (days / DAYS_IN_MONTH, days % DAYS_IN_MONTH)
}

fn duration(writer: &Writer, key: &str, days: i32) -> String {
    let (months, rest) = split(days);
    let suffix = if days >= DAYS_IN_MONTH { LONG } else { "" };
    writer.text(&format!("{key}{suffix}")).fill_param("days", &rest.to_string()).fill_param("months", &months.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Requirement {
    Vip(i32),
    Club(i32),
    Met,
}

fn requirement(terms: &ClubGiftTerms, purse: &Subscription) -> Requirement {
    let past = if terms.vip { purse.past_vip_days } else { purse.past_days() };
    match terms.days_required.saturating_sub(past) {
        missing if terms.selectable || missing <= 0 => Requirement::Met,
        missing if terms.vip => Requirement::Vip(missing),
        missing => Requirement::Club(missing),
    }
}

fn info_text(writer: &Writer, info: &ClubGiftInfo, purse: &Subscription) -> String {
    if info.available > 0 {
        writer.text("catalog.club_gift.available").fill_param("amount", &info.available.to_string())
    } else if info.days_until_next > 0 {
        writer.text("catalog.club_gift.days_until_next").fill_param("days", &info.days_until_next.to_string())
    } else if purse.days > 0 {
        writer.text("catalog.club_gift.not_available")
    } else {
        writer.text("catalog.club_gift.no_club")
    }
}

pub fn gift_at(path: &[String]) -> Option<usize> {
    path.iter().any(|p| p == "select_button").then(|| path.iter().find_map(|p| p.strip_prefix(GIFT_PREFIX)?.parse().ok())).flatten()
}

pub fn selectable(terms: &ClubGiftTerms, available: i32) -> bool {
    terms.selectable && available > 0
}

pub fn terms_of<'a>(info: &'a ClubGiftInfo, offer: &CatalogOffer) -> Option<&'a ClubGiftTerms> {
    info.terms.iter().rfind(|t| t.offer_id == offer.id)
}

fn item(writer: &Writer, index: usize, offer: &CatalogOffer, terms: &ClubGiftTerms, available: i32, purse: &Subscription) -> Node {
    let mut node = writer.ui.catalog.club.gift_item.root.clone();
    node.name = format!("{GIFT_PREFIX}{index}").into();
    let furni = furni_of(writer.gamedata, offer);
    let requirement = match requirement(terms, purse) {
        Requirement::Vip(days) => duration(writer, "catalog.club_gift.vip_missing", days),
        Requirement::Club(days) => duration(writer, "catalog.club_gift.club_missing", days),
        Requirement::Met if available > 0 => writer.text("catalog.club_gift.selectable"),
        Requirement::Met => String::new(),
    };
    let description = furni.map(|f| f.description.to_string()).unwrap_or_default();
    for (name, text) in [("gift_name", product_name(furni, offer)), ("gift_desc", description), ("months_required", requirement)] {
        if let Some(n) = node.find_mut(name) {
            n.caption = text;
        }
    }
    if let Some(icon) = node.find_mut("vip_icon") {
        icon.visible = terms.vip;
    }
    if let Some(button) = node.find_mut("select_button") {
        button.state = if selectable(terms, available) { State::Default } else { State::Disabled };
    }
    show_count(&mut node, offer);
    if let Some(image) = node.find_mut("image") {
        image.name = format!("{ICON_PREFIX}{index}").into();
    }
    node
}

pub fn show_count(node: &mut Node, offer: &CatalogOffer) {
    let count = match offer.products.as_slice() {
        [product] => product.count,
        _ => 1,
    };
    if let Some(container) = node.find_mut("multiContainer") {
        container.visible = count > 1;
    }
    if let Some(counter) = node.find_mut("multiCounter").filter(|_| count > 1) {
        counter.caption = format!("x{count}");
    }
}

pub fn show(writer: &Writer, window: &mut Window, info: &ClubGiftInfo, purse: &Subscription) {
    window.caption("info_text", info_text(writer, info, purse));
    window.caption("past_club_days", duration(writer, "catalog.club_gift.past_club", purse.past_days()));
    window.caption("past_vip_days", duration(writer, "catalog.club_gift.past_vip", purse.past_vip_days));
    let items = info
        .offers
        .iter()
        .enumerate()
        .filter(|(_, offer)| !offer.products.is_empty())
        .filter_map(|(index, offer)| Some(item(writer, index, offer, terms_of(info, offer)?, info.available, purse)))
        .collect();
    if let Some(list) = window.node_mut(LIST).and_then(|l| l.find_tag_mut("_ITEMLIST")) {
        list.children = items;
    }
}

#[derive(Default)]
pub struct GiftIcons {
    images: FurniImages,
    slots: Vec<(String, Vec<Quad>)>,
}

impl GiftIcons {
    pub fn draw(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, window: &Window, offers: &[CatalogOffer]) {
        self.slots.resize_with(offers.len(), Default::default);
        for (index, (slot, offer)) in self.slots.iter_mut().zip(offers).enumerate() {
            slot.0 = format!("{ICON_PREFIX}{index}");
            slot.1.clear();
            if let (Some(kind), Some(area)) = (furni_of(gamedata, offer), window.rect_of(&slot.0)) {
                let center = [(area.w / 2) as f32, (area.h / 2) as f32];
                self.images.icon(assets, gamedata, &kind.classname, color_index(&kind.classname), center, &mut slot.1);
            }
        }
    }

    pub fn slots(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.slots.iter().map(|(name, quads)| (name.as_str(), quads.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(vip: bool, days_required: i32, selectable: bool) -> ClubGiftTerms {
        ClubGiftTerms { offer_id: 1, vip, days_required, selectable }
    }

    #[test]
    fn requirements_count_past_days_of_their_kind() {
        let mut purse = Subscription::default();
        (purse.past_club_days, purse.past_vip_days) = (20, 10);
        assert_eq!(requirement(&terms(true, 31, false), &purse), Requirement::Vip(21));
        assert_eq!(requirement(&terms(false, 62, false), &purse), Requirement::Club(32));
        assert_eq!(requirement(&terms(false, 30, false), &purse), Requirement::Met);
        assert_eq!(requirement(&terms(true, 31, true), &purse), Requirement::Met);
    }

    #[test]
    fn days_split_into_months_of_thirty_one_days() {
        assert_eq!(split(30), (0, 30));
        assert_eq!(split(64), (2, 2));
    }

    #[test]
    fn gifts_are_picked_with_their_button() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(gift_at(&path(&["gift_list", "club_gift_2", "select_button"])), Some(2));
        assert_eq!(gift_at(&path(&["gift_list", "club_gift_2"])), None);
        assert!(!selectable(&terms(false, 0, true), 0));
    }
}
