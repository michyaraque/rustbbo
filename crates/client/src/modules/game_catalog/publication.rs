use std::sync::Arc;

use assets::gamedata::Gamedata;
use proto::messages::CatalogPublished;
use proto::wire::Reader;

use super::Catalog;
use super::mode::CatalogType;
use crate::host::{Ctx, Event};
use crate::session::activity_points::CurrencyIcons;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const PUBLISHED: &str = "${catalog.alert.published.description}";
const PUBLISHED_ICON: &str = "if_icon_temp_png";

impl Catalog {
    pub(super) fn published(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        if let Ok(published) = CatalogPublished::parse(r) {
            self.furnidata.request(ctx, &published.furnidata_hash);
        }
        let mut was_open = false;
        for mode in [CatalogType::Normal, CatalogType::Builder] {
            let mut reopen = false;
            self.in_mode(ctx, mode, |c, _| {
                c.index_awaited.answered();
                c.navigation = None;
                c.page = None;
                reopen = std::mem::take(&mut c.visible);
            });
            if reopen {
                was_open = true;
                self.toggle_catalog(ctx, mode, true, true);
            }
        }
        if !was_open {
            let icon = NotificationIcon::Asset(PUBLISHED_ICON.into());
            ctx.emit(Event::Notify(Notification::new(PUBLISHED, NotificationStyle::Info).icon(icon)));
        }
    }

    pub(super) fn use_gamedata(&mut self, ctx: &mut Ctx, gamedata: Arc<Gamedata>) {
        let Some(boot) = ctx.state.boot.as_mut() else { return };
        let replaced = std::mem::replace(&mut boot.gamedata, gamedata);
        platform::task::spawn("furnidata", async move || drop(replaced));
        self.show_currency(ctx);
        ctx.emit(Event::FurnidataUpdated);
    }

    pub(super) fn show_currency(&mut self, ctx: &mut Ctx) {
        let Some(gamedata) = ctx.state.boot.as_ref().map(|boot| boot.gamedata.clone()) else { return };
        for mode in [CatalogType::Normal, CatalogType::Builder] {
            self.in_mode(ctx, mode, |c, _| {
                if let Some(view) = c.view.as_mut() {
                    view.currency = CurrencyIcons::new(gamedata.clone());
                }
            });
        }
    }
}
