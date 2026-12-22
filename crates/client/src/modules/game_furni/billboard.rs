use proto::messages::StuffValues;

use super::actions::logic_of;
use crate::engine::browser;
use crate::host::{Ctx, Event};

const LOGIC: &str = "furniture_bb";
const CLICK_URL: &str = "clickUrl";
const GAMES: &str = "NAVIGATOR_GAMES";
const PAGE: &str = "CATALOG_PAGE:";
const OPEN_PAGE: &str = "catalog/open/";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Advert {
    Web(String),
    Client(String),
}

fn clicked(url: &str) -> Option<Advert> {
    match url {
        "" | GAMES => None,
        url if url.starts_with("http") => Some(Advert::Web(url.to_owned())),
        url if url.starts_with(PAGE) => None,
        url => Some(Advert::Client(url.to_owned())),
    }
}

fn double_clicked(url: &str) -> Option<Advert> {
    url.strip_prefix(PAGE).map(|page| Advert::Client(format!("{OPEN_PAGE}{page}")))
}

fn follow(ctx: &mut Ctx, id: i32, read: fn(&str) -> Option<Advert>) {
    if logic_of(ctx.state, id) != Some(LOGIC) {
        return;
    }
    let Some(furni) = ctx.state.furni.floor.get(&id) else { return };
    let values: &StuffValues = &furni.object.data.values;
    match values.get(CLICK_URL).and_then(read) {
        Some(Advert::Web(url)) => {
            if let Some(boot) = ctx.state.boot.as_ref() {
                browser::open_link(&boot.gamedata.variables, &url);
            }
        }
        Some(Advert::Client(link)) => ctx.emit(Event::ClientLink(link)),
        None => {}
    }
}

pub fn click(ctx: &mut Ctx, id: i32) {
    follow(ctx, id, clicked);
}

pub fn double_click(ctx: &mut Ctx, id: i32) {
    follow(ctx, id, double_clicked);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_click_follows_links_and_two_open_shop_pages() {
        assert_eq!(clicked("https://site.test/a"), Some(Advert::Web("https://site.test/a".into())));
        assert_eq!(clicked("navigator/goto/7"), Some(Advert::Client("navigator/goto/7".into())));
        assert_eq!((clicked(""), clicked("CATALOG_PAGE:lamps")), (None, None));
        assert_eq!(double_clicked("CATALOG_PAGE:lamps"), Some(Advert::Client("catalog/open/lamps".into())));
        assert_eq!(double_clicked("https://site.test/a"), None);
    }
}
