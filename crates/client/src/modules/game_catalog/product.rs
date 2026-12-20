use assets::gamedata::{FurniType, Gamedata};
use proto::messages::{CatalogOffer, CatalogProduct, NotEnoughBalance};

use crate::host::{Alert, AlertKind, Event};

const CATALOGUE_URL: &str = "image.library.catalogue.url";
const CATALOGUE_FALLBACK: &str = "${image.library.url}catalogue/";
const WALL: &str = "i";
const BADGE: &str = "b";
const DUCKETS: i32 = 0;
const CURRENCY_NAME: &str = "%currencyname%";

pub fn catalogue_url(gamedata: &Gamedata) -> String {
    gamedata.variables.get(CATALOGUE_URL).filter(|u| !u.is_empty()).unwrap_or_else(|| CATALOGUE_FALLBACK.to_string())
}

pub fn alert(kind: AlertKind, title: impl Into<String>, summary: impl Into<String>) -> Event {
    Event::Alert(Alert { kind, title: title.into(), summary: summary.into() })
}

pub fn not_enough(gamedata: &Gamedata, balance: &NotEnoughBalance) -> Option<Event> {
    if balance.credits {
        return Some(alert(AlertKind::Confirm, "${catalog.alert.notenough.title}", "${catalog.alert.notenough.credits.description}"));
    }
    if !balance.points {
        return None;
    }
    let kind = balance.points_type.unwrap_or(DUCKETS);
    let name = crate::session::activity_points::name(kind, gamedata);
    let text = |key: &str| gamedata.texts.get(key).unwrap_or_default().replace(CURRENCY_NAME, &name);
    let dialog = if kind == DUCKETS { AlertKind::Confirm } else { AlertKind::Alert };
    Some(alert(dialog, text("catalog.alert.notenough.activitypoints.title"), text("catalog.alert.notenough.activitypoints.description")))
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
