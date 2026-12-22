use framework::{Manifest, Module, ModuleDef};
use proto::messages::games::GameTokenOffer;
use proto::wire::Reader;
use render::Quad;

use super::{SnowWarEvent, TokenPack};
use crate::host::{Client, Ctx, Event, Flight, Frame, ToolbarIcon};
use crate::imaging::image_box;
use crate::modules::game_catalog::price::{Price, fill_price};
use crate::session::activity_points::CurrencyIcons;
use crate::windows::dialog::{Dialog, named};
use crate::windows::panel::is_close;
use crate::windows::{WindowPainter, autosize};

const PURCHASED: &str = "PurchaseOK";
const PICTURE: &str = "snowwar_tokens_10";
const PICTURE_SLOT: &str = "product_image";
const COLOR: u32 = 0x418DB0;
const REMOVED: [&str; 2] = ["disclaimer", "quantity"];
const HIDDEN: [&str; 3] = ["nft_image", "raffle_container", "freeQuantity"];
const BUY: &str = "buy_button";
const CANCEL: &str = "cancel_button";

#[derive(Default)]
pub struct TokenPurchase {
    open: Option<(Dialog, TokenPack)>,
}

impl ModuleDef<Client> for TokenPurchase {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_tokens")
        .describe("Purchase confirmation of the snowball fight games")
        .deps(&["game_snowwar"])
        .autoload(49)
        .layer(155)
        .packets(&[PURCHASED, "PurchaseError"]);
}

impl TokenPurchase {
    fn confirm(&mut self, ctx: &mut Ctx, offer: &GameTokenOffer) {
        let (Some(pack), Some(boot)) = (TokenPack::of(&offer.localization_id), ctx.state.boot.clone()) else { return };
        let layouts = &boot.content.ui.catalog;
        let mut root = layouts.confirmation.root.clone();
        root.colorize(COLOR);
        for name in REMOVED {
            root.take(name);
        }
        for name in HIDDEN {
            if let Some(node) = root.find_mut(name) {
                node.visible = false;
            }
        }
        let name = boot.content.products.name(&offer.localization_id).unwrap_or(&offer.localization_id);
        if let Some(node) = root.find_mut("product_name") {
            node.set_caption(name);
        }
        let price = Price { credits: offer.credits, points: offer.activity_points, points_type: offer.activity_point_type };
        if let Some(holder) = root.find_mut("purchase_cost_box") {
            holder.children = vec![fill_price(&layouts.price.root, &price, &CurrencyIcons::new(boot.gamedata.clone()))];
        }
        super::pictures::picture(&mut root, PICTURE_SLOT, PICTURE);
        let mut window = ui::window::Window::new(root);
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        self.open = Some((Dialog::new(window), pack));
    }

    fn answer(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some((dialog, pack)) = self.open.as_mut() else { return };
        if named(path, BUY) {
            dialog.window.enable(BUY, false);
            dialog.window.enable(CANCEL, false);
            ctx.state.snow_war.purchase_tokens(*pack, ctx.bus);
        } else if named(path, CANCEL) || is_close(path) {
            self.open = None;
        }
    }
}

impl Module<Client> for TokenPurchase {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, _: &mut Reader) {
        let Some((dialog, _)) = self.open.take() else { return };
        if name != PURCHASED {
            return;
        }
        if let (Some(rect), Some(picture)) = (dialog.window.rect_of(PICTURE_SLOT), ctx.state.assets.peek_image(PICTURE)) {
            let mut image = vec![Quad::sprite(picture, 0.0, 0.0, false)];
            image_box::centre(&mut image, (rect.w, rect.h));
            ctx.emit(Event::FlyToIcon(Box::new(Flight { icon: ToolbarIcon::Inventory, from: (rect.x, rect.y), image })));
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::SnowWar(SnowWarEvent::TokenPurchaseRequested(offer)) = event {
            return self.confirm(ctx, offer);
        }
        let Some((dialog, _)) = self.open.as_mut() else { return };
        if let Some(path) = dialog.handle(&ctx.state.ui, event) {
            self.answer(ctx, &path);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some((dialog, _)) = self.open.as_mut() else { return };
        dialog.place(ctx);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut dialog.window, &mut state.ui);
    }
}
