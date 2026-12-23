mod offer;
pub mod rewards;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::TargetedOfferData;
use proto::wire::Reader;

use self::offer::{Offer, TrackingState, time_left};
use self::view::{Kind, OfferClick, OfferView, Texts};
use crate::session::activity_points::{CurrencyIcons, flag};
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_offers";
const QUANTITY_FIELD: &str = "quantity_input";
const TARGETED_OFFER_SLOT: usize = 13;
const UPDATE_PERIOD: f32 = 1.0;
const VARIATION: &str = "targeted_offer_dialog_variation_xml";
const VARIATION_VIEW: &str = "targeted_offer_dialog_variation";
const IMAGE_LIBRARY: &str = "image.library.url";
const DISCLAIMER: &str = "disclaimer.credit_spending.enabled";
const LOG_CATEGORY: &str = "TargetedOffers";
const LOG_TYPE: &str = "FLASH.UNKNOWN";
const CREDITS_CLICKED: &str = "targeted.offer.open.credits.page.clicked";

#[derive(Default)]
pub struct Offers {
    offer: Option<Offer>,
    view: Option<OfferView>,
    clock: f32,
    typed: Option<String>,
    placed: bool,
}

impl ModuleDef<Client> for Offers {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Targeted offers: the minimized toolbar extension, the offer dialog and its purchase confirmation")
        .autoload(37)
        .packets(&["TargetedOffer", "TargetedOfferNotFound"])
        .layer(112);
}

fn now(ctx: &Ctx) -> f64 {
    ctx.state.ui.time
}

impl Offers {
    fn destroy_view(&mut self, ctx: &mut Ctx) {
        if self.view.take().is_some_and(|v| v.kind == Kind::Minimized) {
            ctx.state.extensions.detach(Extension::TargetedOffer);
        }
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
        self.typed = None;
    }

    fn set_state(ctx: &mut Ctx, id: i32, state: TrackingState) {
        ctx.send("SetTargetedOfferState", |w| {
            w.int(id).int(state as i32);
        });
    }

    fn build(&mut self, ctx: &mut Ctx, kind: Kind, quantity: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(offer) = self.offer.as_ref() else { return };
        let gamedata = &boot.gamedata;
        let library = gamedata.variables.get(IMAGE_LIBRARY).unwrap_or_default();
        let texts = Texts { texts: &gamedata.texts, image_library: &library };
        let layouts = &boot.content.ui.offers;
        let mut view = match kind {
            Kind::Minimized => OfferView::minimized(&layouts.minimized.root, offer, &texts),
            Kind::Dialog => {
                let preview =
                    gamedata.variables.get(&format!("targeted.offer.override.preview_image.{}", offer.data.id)).unwrap_or_default();
                let layout = gamedata.variables.get(&format!("targeted.offer.override.layout.{}", offer.data.id)).unwrap_or_default();
                let variation = if layout == VARIATION { ctx.state.instantiate(VARIATION_VIEW) } else { None };
                OfferView::dialog(variation.as_ref().unwrap_or(&layouts.dialog.root), offer, quantity, &texts, &preview)
            }
            Kind::Confirmation => {
                let icons = CurrencyIcons::new(gamedata.clone());
                let disclaimer = flag(&gamedata.variables, DISCLAIMER);
                OfferView::confirmation(
                    &layouts.confirmation.root,
                    &boot.content.ui.catalog.price.root,
                    offer,
                    quantity,
                    &texts,
                    &icons,
                    disclaimer,
                )
            }
        };
        if kind == Kind::Dialog {
            view.update_price(offer);
            view.update_buttons(offer, &ctx.state.wallet);
        }
        crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        self.view = Some(view);
        self.placed = false;
        self.clock = 0.0;
        if self.view.as_ref().is_some_and(|v| v.timed()) {
            self.refresh_time(ctx);
        }
    }

    fn minimize(&mut self, ctx: &mut Ctx) {
        self.destroy_view(ctx);
        self.build(ctx, Kind::Minimized, 1);
        if let Some(id) = self.offer.as_ref().map(|o| o.data.id) {
            Self::set_state(ctx, id, TrackingState::Minimized);
        }
    }

    fn maximize(&mut self, ctx: &mut Ctx) {
        if self.view.as_ref().is_some_and(|v| v.kind == Kind::Dialog) {
            return;
        }
        self.destroy_view(ctx);
        let Some(offer) = self.offer.as_ref() else { return };
        if offer.is_expired(now(ctx)) {
            return;
        }
        let id = offer.data.id;
        self.build(ctx, Kind::Dialog, 1);
        Self::set_state(ctx, id, TrackingState::OfferOpened);
    }

    fn refresh_time(&mut self, ctx: &mut Ctx) {
        let (Some(offer), Some(view)) = (self.offer.as_ref(), self.view.as_mut()) else { return };
        let seconds = offer.seconds_remaining(now(ctx));
        let texts = ctx.state.boot.as_ref().map(|b| b.gamedata.clone());
        view.set_time_left(time_left(seconds, |k| texts.as_ref().and_then(|t| t.texts.get(k))));
        if let Some(boot) = ctx.state.boot.as_ref() {
            crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        }
        if seconds == 0 {
            self.destroy_view(ctx);
        }
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|v| v.window.accepts(&ctx.state.ui, x, y)) else { return };
        let Some(click) = view.window.hit(x, y).and_then(|p| view.classify(&p)) else { return };
        let quantity = view.quantity;
        match click {
            OfferClick::Maximize | OfferClick::Cancel => self.maximize(ctx),
            OfferClick::Minimize => self.minimize(ctx),
            OfferClick::GetCredits => {
                let identifier = self.offer.as_ref().map(|o| o.data.identifier.clone()).unwrap_or_default();
                ctx.send("EventLog", |w| {
                    w.str(LOG_CATEGORY).str(LOG_TYPE).str(CREDITS_CLICKED).str(&identifier).int(0);
                });
                log::info!("offers: the credits web page is not ported");
            }
            OfferClick::Buy => {
                if self.offer.as_ref().is_some_and(|o| o.quantity_valid(quantity)) {
                    self.destroy_view(ctx);
                    self.build(ctx, Kind::Confirmation, quantity);
                }
            }
            OfferClick::Confirm => self.purchase(ctx, quantity),
            OfferClick::Quantity => {
                ctx.state.focus = Some(Focus::new(NAME, QUANTITY_FIELD, quantity.to_string()));
                self.typed = Some(quantity.to_string());
            }
        }
    }

    fn purchase(&mut self, ctx: &mut Ctx, quantity: i32) {
        let Some(offer) = self.offer.as_mut() else { return };
        let id = offer.data.id;
        ctx.send("PurchaseTargetedOffer", |w| {
            w.int(id).int(quantity);
        });
        offer.purchased(quantity);
        if offer.data.purchase_limit > 0 {
            self.minimize(ctx);
        } else {
            self.destroy_view(ctx);
        }
    }

    fn track_quantity(&mut self, ctx: &mut Ctx) {
        let (Some(offer), Some(view)) = (self.offer.as_ref(), self.view.as_mut()) else { return };
        let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, QUANTITY_FIELD)) else {
            if self.typed.take().is_some() {
                view.window.caption(QUANTITY_FIELD, view.quantity.to_string());
            }
            return;
        };
        if self.typed.as_deref() == Some(focus.text.as_str()) {
            return;
        }
        if let Some(reverted) = view.typed_quantity(offer, &focus.text) {
            focus.text = reverted;
        }
        self.typed = Some(focus.text.clone());
        view.window.caption(QUANTITY_FIELD, focus.text.clone());
        view.update_price(offer);
        view.update_buttons(offer, &ctx.state.wallet);
        if let Some(boot) = ctx.state.boot.as_ref() {
            crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        }
    }
}

impl Module<Client> for Offers {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name != "TargetedOffer" {
            return;
        }
        let Ok(data) = TargetedOfferData::parse(r) else { return };
        let minimized = data.tracking_state == TrackingState::MINIMIZED;
        self.offer = Some(Offer::new(data, now(ctx)));
        if minimized {
            self.minimize(ctx);
        } else {
            self.maximize(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::LanguageChanged = event {
            if self.view.as_ref().is_some_and(|view| view.kind == Kind::Minimized) {
                self.destroy_view(ctx);
                self.build(ctx, Kind::Minimized, 1);
            }
            return;
        }
        match *event {
            Event::Authenticated { .. } => ctx.send("GetNextTargetedOffer", |_| {}),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Hover { x, y } => {
                if let Some(view) = self.view.as_mut() {
                    view.window.hover(x as i32, y as i32, false);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if !self.view.as_ref().is_some_and(|v| v.timed()) {
            return;
        }
        self.clock += dt;
        if self.clock >= UPDATE_PERIOD {
            self.clock -= UPDATE_PERIOD;
            self.refresh_time(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.track_quantity(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let Some(view) = self.view.as_mut() else { return };
        if view.kind == Kind::Minimized {
            state.extensions.attach_at(Extension::TargetedOffer, view.window.root.rect.h, TARGETED_OFFER_SLOT);
            let Some(top) = state.extensions.top(Extension::TargetedOffer) else { return };
            view.window.origin = (Extensions::left(state.screen.width), top);
            view.window.anchored = true;
        } else if !self.placed {
            view.window.anchored = false;
            view.window.center(state.screen.size());
            state.ui.activate(view.window.id());
            self.placed = true;
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut view.window, &mut state.ui);
    }
}
