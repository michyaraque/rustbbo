use super::category::{Category, Menu};
use super::{
    BOT_PREFIX, BUY_RENTED, CLEAR_FILTER, CONTENT, EXTEND_RENT, FILTER_INPUT, GOTO_ROOM, NEXT_ITEM, PET_PREFIX, PLACE_BUTTON, TOKEN_PREFIX,
    USE_BUTTON, VIEW_ITEM,
};
use crate::modules::game_inventory::badges_view::BADGE_PREFIX;
use crate::modules::game_inventory::by_room;
use crate::modules::game_inventory::collectibles::{COUNT_INPUT, OFFER_BUTTON};
use crate::modules::game_inventory::pages::PAGE_PREFIX;
use crate::session::rent::RentRequest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    OpenShop,
    TitleBar,
    Tab(Category),
    Menu(Menu),
    Filter(Category),
    ClearFilter(Category),
    Place,
    Sell,
    Rent(RentRequest),
    GoToItem,
    Select(usize),
    Page(usize),
    Room(by_room::RoomClick),
    Token(usize),
    TokenPage(usize),
    OfferTokens,
    TokenCount,
    Preview,
    Badge(String),
    BadgePage(usize),
    WearBadge,
    Pet(i32),
    PetPlace,
    PetPreview,
    PetHoliday,
    Bot(i32),
    BotPlace,
    BotPreview,
    NextItem,
    ViewItem,
    Use,
}

pub(in crate::modules::game_inventory) fn has(path: &[String], name: &str) -> bool {
    path.iter().any(|p| p == name)
}

fn id_after(path: &[String], prefix: &str) -> Option<i32> {
    path.iter().find_map(|p| p.strip_prefix(prefix).and_then(|i| i.parse().ok()))
}

pub fn classify(path: &[String]) -> Option<Click> {
    if has(path, "header_button_close") {
        return Some(Click::Close);
    }
    if has(path, "open_catalog_btn") {
        return Some(Click::OpenShop);
    }
    if path.last().is_some_and(|name| name == "titlebar") {
        return Some(Click::TitleBar);
    }
    let Some(tab) = path.iter().skip_while(|p| *p != CONTENT).nth(1) else {
        return Category::ALL.into_iter().find(|c| has(path, c.name())).map(Click::Tab);
    };
    let category = Category::from_name(tab)?;
    if let Some(menu) = Menu::ALL.into_iter().find(|m| m.category() == category && has(path, m.name())) {
        return Some(Click::Menu(menu));
    }
    if has(path, CLEAR_FILTER) {
        return Some(Click::ClearFilter(category));
    }
    if has(path, FILTER_INPUT) {
        return Some(Click::Filter(category));
    }
    match category {
        Category::Furni => {
            if has(path, "furni_preview_region") {
                return Some(Click::Preview);
            }
            if has(path, PLACE_BUTTON) {
                return Some(Click::Place);
            }
            if has(path, GOTO_ROOM) {
                return Some(Click::GoToItem);
            }
            if has(path, EXTEND_RENT) {
                return Some(Click::Rent(RentRequest::Extend));
            }
            if has(path, BUY_RENTED) {
                return Some(Click::Rent(RentRequest::Buyout));
            }
            if has(path, "sell_btn") {
                return Some(Click::Sell);
            }
            if has(path, USE_BUTTON) {
                return Some(Click::Use);
            }
            if has(path, NEXT_ITEM) {
                return Some(Click::NextItem);
            }
            if has(path, VIEW_ITEM) {
                return Some(Click::ViewItem);
            }
            if let Some(page) = path.iter().find_map(|p| p.strip_prefix(PAGE_PREFIX)?.parse().ok()) {
                return Some(Click::Page(page));
            }
            path.iter().find_map(|p| p.strip_prefix("thumb_").and_then(|i| i.parse().ok())).map(Click::Select)
        }
        Category::Rooms => by_room::classify(path),
        Category::Collectibles => {
            if has(path, OFFER_BUTTON) {
                return Some(Click::OfferTokens);
            }
            if has(path, COUNT_INPUT) {
                return Some(Click::TokenCount);
            }
            if let Some(page) = path.iter().find_map(|p| p.strip_prefix(PAGE_PREFIX)?.parse().ok()) {
                return Some(Click::TokenPage(page));
            }
            path.iter().find_map(|p| p.strip_prefix(TOKEN_PREFIX)?.parse().ok()).map(Click::Token)
        }
        Category::Pets => {
            if has(path, "place_button") {
                return Some(Click::PetPlace);
            }
            if has(path, "retire_pet_button") {
                return Some(Click::PetHoliday);
            }
            if has(path, "preview_image") {
                return Some(Click::PetPreview);
            }
            id_after(path, PET_PREFIX).map(Click::Pet)
        }
        Category::Bots => {
            if has(path, "place_button") {
                return Some(Click::BotPlace);
            }
            if has(path, "preview_image") {
                return Some(Click::BotPreview);
            }
            id_after(path, BOT_PREFIX).map(Click::Bot)
        }
        Category::Badges => {
            if has(path, "wearBadge_button") {
                return Some(Click::WearBadge);
            }
            if let Some(page) = path.iter().find_map(|p| p.strip_prefix(PAGE_PREFIX)?.parse().ok()) {
                return Some(Click::BadgePage(page));
            }
            path.iter()
                .find_map(|p| p.strip_prefix(BADGE_PREFIX))
                .map(|c| Click::Badge(c.to_string()))
        }
    }
}
