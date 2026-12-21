mod coins;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ClubExtendOffer, PurchaseBasicMembershipExtension, PurchaseVipMembershipExtension};
use proto::wire::Reader;

use self::coins::CoinSpin;
use self::view::{Click, ExtensionView, classify};
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::wallet::not_enough;
use crate::windows::WindowPainter;

const LOG_CATEGORY: &str = "Catalog";
const LOG_TYPE: &str = "dialog_show";
const VIP_ACTION: &str = "vip.membership.extension.purchase";
const BASIC_ACTION: &str = "basic.membership.extension.purchase";

#[derive(Default)]
pub struct Extension {
    view: Option<ExtensionView>,
    coin: CoinSpin,
}

impl ModuleDef<Client> for Extension {
    const MANIFEST: Manifest = Manifest::new("game_club_extension")
        .views(views::VIEWS)
        .describe("Discount offer to extend the club membership")
        .deps(&["game_club"])
        .autoload(42)
        .layer(114)
        .packets(&["ClubExtendOffer"]);
}

impl Extension {
    fn show(&mut self, ctx: &mut Ctx, offer: ClubExtendOffer) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let action = if offer.offer.vip { VIP_ACTION } else { BASIC_ACTION };
        self.view = Some(ExtensionView::new(&boot.content.ui, &mut ctx.state.text, &boot.gamedata, offer));
        self.coin = CoinSpin::default();
        ctx.send("EventLog", |w| {
            w.str(LOG_CATEGORY).str(LOG_TYPE).str(action).str("").int(0);
        });
    }

    fn buy(&mut self, ctx: &mut Ctx) {
        let Some(offer) = self.view.as_ref().map(|v| &v.offer.offer) else { return };
        if let Some(balance) = ctx.state.wallet.missing_for(offer.credits, 0, offer.points_type) {
            if let Some(event) = ctx.state.boot.as_ref().and_then(|b| not_enough(&b.gamedata, &balance)) {
                ctx.emit(event);
            }
            return;
        }
        let offer_id = offer.id;
        if offer.vip {
            ctx.post(&PurchaseVipMembershipExtension { offer_id });
        } else {
            ctx.post(&PurchaseBasicMembershipExtension { offer_id });
        }
        self.view = None;
    }
}

impl Module<Client> for Extension {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if let Ok(offer) = ClubExtendOffer::parse(r) {
            self.show(ctx, offer);
        }
    }

    fn update(&mut self, _: &mut Ctx, dt: f32) {
        if let Some(view) = self.view.as_mut() {
            self.coin.advance(dt);
            view.spin(self.coin.image());
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(view) = self.view.as_mut() else { return };
        match *event {
            Event::Press { x, y } => {
                view.dialog.press(&ctx.state.ui, x as i32, y as i32);
            }
            Event::Release { .. } => view.dialog.release(),
            Event::Hover { x, y } => view.hover(x as i32, y as i32),
            Event::Click { x, y } => match view.dialog.clicked(&ctx.state.ui, x as i32, y as i32).as_deref().and_then(classify) {
                Some(Click::Buy) => self.buy(ctx),
                Some(Click::Later) => self.view = None,
                None => {}
            },
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.clone()) else { return };
        view.dialog.place(ctx);
        let state = &mut *ctx.state;
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut view.dialog.window, &mut state.ui);
    }
}
