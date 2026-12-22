use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PurchaseMintToken, PurchaseNftStoreOffer, parse_nft_purchase_failed};
use proto::wire::Reader;

use super::confirm::{self, Answer, Confirmation, Purchase};
use super::price::Price;
use super::product::alert;
use crate::collectibles::names::item_name;
use crate::collectibles::preview::ProductPreview;
use crate::collectibles::purchase::CollectiblePurchase;
use crate::content::localization::fill;
use crate::host::{AlertKind, Client, Ctx, Event, Frame};
use crate::session::activity_points::{EMERALD, SILVER};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::windows::dialog::Dialog;
use crate::windows::panel::wheel;
use crate::windows::{WindowPainter, autosize};

const PRODUCT_IMAGE: &str = "nft_image";
const PREVIEW_SLOT: &str = "collectible_order_preview";
const TOKENS_IMAGE: &str = "minting_token_large";
const STAMP_ICON: &str = "icon_curator_stamp_large_png";
const TITLE_COLOR: u32 = 0x2A_2A_2A;

struct Order {
    purchase: CollectiblePurchase,
    confirmation: Dialog,
    preview: ProductPreview,
    sent: bool,
}

#[derive(Default)]
pub struct CollectibleOrders {
    order: Option<Order>,
}

impl ModuleDef<Client> for CollectibleOrders {
    const MANIFEST: Manifest = Manifest::new("game_catalog_collectible_order")
        .describe("Confirmation of what is bought in the collector hub")
        .deps(&["game_catalog"])
        .autoload(41)
        .packets(&["NftStorePurchase", "PurchaseOK", "PurchaseError"])
        .layer(113);
}

impl Order {
    fn new(ctx: &mut Ctx, purchase: CollectiblePurchase) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let (code, points, points_type) = match &purchase {
            CollectiblePurchase::Tokens { offer, .. } => (&offer.product_code, offer.silver, SILVER),
            CollectiblePurchase::Product { offer, .. } => (&offer.product_code, offer.emeralds, EMERALD),
        };
        let name = boot.content.products.name(code).unwrap_or(code);
        let nothing = Purchase { page_id: -1, offer_id: 0, extra: String::new(), quantity: 1, class: String::new(), color: 0 };
        let price = Price { credits: 0, points, points_type };
        let screen = ctx.state.screen.size();
        let mut confirmation = Confirmation::new(&boot.content.ui.catalog, nothing, name, price, None, &boot.gamedata, screen);
        confirmation.window.root.colorize(TITLE_COLOR);
        let mut preview = ProductPreview::new(PREVIEW_SLOT);
        match &purchase {
            CollectiblePurchase::Tokens { .. } => confirmation.show_picture(TOKENS_IMAGE),
            CollectiblePurchase::Product { offer, .. } => {
                if let Some(widget) = confirmation.window.node_mut(PRODUCT_IMAGE) {
                    widget.visible = true;
                    ProductPreview::build(ctx.state, widget, PREVIEW_SLOT);
                    preview.show(widget, ctx.state, &offer.item);
                }
            }
        }
        let origin = confirmation.window.origin;
        let confirmation = Dialog::at(confirmation.window, origin, &mut ctx.state.ui);
        Some(Self { purchase, confirmation, preview, sent: false })
    }

    fn send(&mut self, ctx: &mut Ctx) {
        self.sent = true;
        for button in ["buy_button", "cancel_button"] {
            self.confirmation.window.enable(button, false);
        }
        match &self.purchase {
            CollectiblePurchase::Tokens { offer, wallet } => {
                ctx.post(&PurchaseMintToken { offer_id: offer.offer_id, wallet: wallet.clone() });
            }
            CollectiblePurchase::Product { offer, wallet } => {
                ctx.post(&PurchaseNftStoreOffer { product_code: offer.product_code.clone(), wallet: wallet.clone() });
            }
        }
    }
}

impl CollectibleOrders {
    fn finished(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let order = self.order.take();
        if !matches!(parse_nft_purchase_failed(r), Ok(false)) {
            ctx.emit(alert(AlertKind::Alert, "${catalog.alert.purchaseerror.title}", "${notification.nft.purchase.error}"));
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let bought = match order.map(|order| order.purchase) {
            Some(CollectiblePurchase::Product { offer, .. }) => item_name(&boot.gamedata, &offer.item),
            Some(CollectiblePurchase::Tokens { .. }) | None => "unknown".into(),
        };
        let text = boot.gamedata.texts.get("notifications.text.purchase.ok").unwrap_or_default();
        let icon = NotificationIcon::Asset(STAMP_ICON.into());
        ctx.emit(Event::Notify(Notification::new(fill(&text, "productName", &bought), NotificationStyle::Info).icon(icon)));
    }
}

impl Module<Client> for CollectibleOrders {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "NftStorePurchase" {
            self.finished(ctx, r);
        } else {
            self.order = None;
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::BuyCollectible(purchase) = event {
            self.order = Order::new(ctx, (**purchase).clone());
            return;
        }
        let Some(order) = self.order.as_mut() else { return };
        if let Event::Wheel { steps, x, y } = *event {
            wheel(&mut order.confirmation.window, steps, x as i32, y as i32);
        }
        match order.confirmation.handle(&ctx.state.ui, event).and_then(|path| confirm::classify(&path)) {
            Some(Answer::Cancel) => self.order = None,
            Some(Answer::Disclaimer) if !order.sent => confirm::toggle_disclaimer(&mut order.confirmation.window),
            Some(Answer::Buy) if !order.sent && confirm::accepted(&order.confirmation.window) => order.send(ctx),
            Some(Answer::Buy | Answer::Disclaimer) | None => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(order) = self.order.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        order.preview.draw(state, now_ms);
        let window = &mut order.confirmation.window;
        autosize(window, &boot.content.ui, &mut state.text);
        let slots = [(order.preview.slot(), order.preview.quads())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(window, &mut state.ui);
    }
}
