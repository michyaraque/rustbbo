use assets::gamedata::{FurniType, Gamedata};
use proto::messages::{CatalogOffer, CatalogProduct, NotEnoughBalance};

use crate::host::{Alert, AlertKind, Event};
use crate::session::wallet::{DUCKETS, Shortage};

const CATALOGUE_URL: &str = "image.library.catalogue.url";
const CATALOGUE_FALLBACK: &str = "${image.library.url}catalogue/";
const WALL: &str = "i";
const BADGE: &str = "b";

pub fn catalogue_url(gamedata: &Gamedata) -> String {
    gamedata.variables.get(CATALOGUE_URL).filter(|u| !u.is_empty()).unwrap_or_else(|| CATALOGUE_FALLBACK.to_string())
}

pub fn alert(kind: AlertKind, title: impl Into<String>, summary: impl Into<String>) -> Event {
    Event::Alert(Alert { kind, title: title.into(), summary: summary.into() })
}

pub fn not_enough(gamedata: &Gamedata, balance: &NotEnoughBalance) -> Option<Event> {
    if balance.credits {
        return Some(Shortage::Credits.alert(gamedata));
    }
    balance.points.then(|| Shortage::Points(balance.points_type.unwrap_or(DUCKETS)).alert(gamedata))
}

pub fn is_wall(offer: &CatalogOffer) -> bool {
    offer.products.first().is_some_and(|p| p.kind == WALL)
}

pub fn furni_of<'a>(gamedata: &'a Gamedata, offer: &CatalogOffer) -> Option<&'a FurniType> {
    product_furni(gamedata, offer.products.first()?)
}

pub fn is_badge(product: &CatalogProduct) -> bool {
    product.kind == BADGE
}

pub fn product_furni<'a>(gamedata: &'a Gamedata, product: &CatalogProduct) -> Option<&'a FurniType> {
    match product.kind.as_str() {
        WALL => gamedata.furnidata.wall(product.class_id),
        BADGE => None,
        _ => gamedata.furnidata.floor(product.class_id),
    }
}

pub fn product_name(furni: Option<&FurniType>, offer: &CatalogOffer) -> String {
    furni.map(|f| f.name.to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| offer.localization.clone())
}

pub fn bundle_or_multi(offer: &CatalogOffer) -> bool {
    let mut products = offer.products.iter().filter(|p| !is_badge(p));
    match (products.next(), products.next()) {
        (Some(_), Some(_)) => true,
        (Some(p), None) => p.count != 1,
        _ => false,
    }
}
