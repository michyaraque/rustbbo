mod views;

use assets::aliases::ObjectAliases;
use assets::gamedata::Gamedata;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CatalogProduct, ClubGiftSelected};
use proto::wire::Reader;
use ui::window::Window;

use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::club::GIFTS_PAGE;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const RECEIVED: &str = "notifications.text.club_gift.received";
const CLUB_ICON: i32 = 13;
const LINK: &str = "cancel_link";
const LINK_REGION: &str = "cancel_link_region";
const LINK_COLOR: &str = "0xffffff";
const LINK_HOVER_COLOR: &str = "0xbae1f9";

#[derive(Default)]
pub struct GiftNotification {
    window: Option<Window>,
    cancelled: bool,
}

impl ModuleDef<Client> for GiftNotification {
    const MANIFEST: Manifest = Manifest::new("game_club_gift_notification")
        .views(views::VIEWS)
        .describe("Reminder to pick the monthly club gift")
        .deps(&["game_club"])
        .autoload(44)
        .layer(96)
        .packets(&["ClubGiftNotification", "ClubGiftSelected"]);
}

fn product_icon(gamedata: &Gamedata, aliases: &ObjectAliases, product: &CatalogProduct) -> Option<String> {
    let furnidata = &gamedata.furnidata;
    let kind = match product.kind.as_str() {
        "s" => furnidata.floor(product.class_id)?,
        "i" => furnidata.wall(product.class_id)?,
        "e" => return Some(format!("fx_icon_{}_png", product.class_id)),
        _ => return None,
    };
    gamedata.furni_icon_url(&kind.classname, aliases)
}

impl GiftNotification {
    fn show(&mut self, ctx: &mut Ctx) {
        if self.window.is_some() || self.cancelled {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let mut window = Window::new(ui.club.gift.root.clone());
        if let Some(icon) = window.node_mut("club_icon") {
            icon.style = CLUB_ICON;
        }
        crate::windows::autosize(&mut window, ui, &mut ctx.state.text);
        window.anchored = true;
        self.window = Some(window);
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.window = None;
        ctx.state.extensions.detach(Extension::ClubGift);
    }

    fn gift_selected(ctx: &mut Ctx, selected: &ClubGiftSelected) {
        let (Some(product), Some(boot)) = (selected.products.first(), ctx.state.boot.as_ref()) else { return };
        let text = boot.gamedata.texts.get(RECEIVED).unwrap_or_default();
        let icon = product_icon(&boot.gamedata, &ctx.state.assets.aliases, product).map_or(NotificationIcon::Style, NotificationIcon::Asset);
        ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info).icon(icon)));
    }
}

impl Module<Client> for GiftNotification {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "ClubGiftNotification" => {
                if r.int().is_ok_and(|gifts| gifts > 0) {
                    self.show(ctx);
                }
            }
            _ => {
                if let Ok(selected) = ClubGiftSelected::parse(r) {
                    Self::gift_selected(ctx, &selected);
                }
            }
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(window) = self.window.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                window.hover(x, y, false);
                let over = window.rect_of(LINK_REGION).is_some_and(|r| r.contains(x, y));
                if let Some(link) = window.node_mut(LINK) {
                    link.vars.insert("text_color".into(), if over { LINK_HOVER_COLOR } else { LINK_COLOR }.into());
                }
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let Some(path) = window.accepts(&ctx.state.ui, x, y).then(|| window.hit(x, y)).flatten() else { return };
                if named(&path, "open_catalog_button") {
                    ctx.emit(Event::OpenCatalogPage(GIFTS_PAGE.into()));
                    self.close(ctx);
                } else if named(&path, LINK_REGION) {
                    self.cancelled = true;
                    self.close(ctx);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.clone()) else { return };
        let state = &mut *ctx.state;
        state.extensions.attach(Extension::ClubGift, window.root.rect.h);
        let Some(top) = state.extensions.top(Extension::ClubGift) else { return };
        window.origin = (Extensions::left(state.screen.width), top);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
