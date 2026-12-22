mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ExtendRentOrBuyoutFurni, ExtendRentOrBuyoutStripItem, FurniRentOrBuyoutOffer, GetRentOrBuyoutOffer};
use proto::wire::Reader;
use render::Quad;

use super::dialog::Dialog;
use super::picture::{Picture, PicturePainter};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::session::rent::{RentOrder, RentRequest, RentedItem};
use crate::session::wallet::{Shortage, Wallet};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_rent_confirmation";
const VIEW: &str = "rent_confirmation";
const IMAGE: &str = "image";
const PRICE: &str = "price_amount";
const CURRENCY: &str = "price_type";
const CREDITS_ICON: &str = "toolbar_credit_icon_0";
const BUYOUT_TITLE: &str = "rent.confirmation.title.buyout";
const BUY: &str = "catalog.purchase_confirmation.buy";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Rented {
    item: RentedItem,
    wall_item: bool,
    class: String,
    name: String,
}

struct Offered {
    dialog: Dialog,
    buyout: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Accept,
    Close,
}

#[derive(Default)]
pub struct RentConfirmation {
    rented: Option<Rented>,
    offered: Option<Offered>,
    painter: PicturePainter,
    image: Vec<Quad>,
    drawn_epoch: Option<u64>,
}

impl ModuleDef<Client> for RentConfirmation {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Confirmation before the rent of a furni is extended or the furni is bought")
        .deps(&["game_furni"])
        .packets(&["FurniRentOrBuyoutOffer"])
        .layer(96);
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "ok_button" => Some(Click::Accept),
        "cancel_button" | "header_button_close" => Some(Click::Close),
        _ => None,
    })
}

fn shortage(wallet: &Wallet, offer: &FurniRentOrBuyoutOffer) -> Option<Shortage> {
    if wallet.credits < offer.credits {
        return Some(Shortage::Credits);
    }
    (wallet.points(offer.points_type) < offer.points).then_some(Shortage::Points(offer.points_type))
}

fn rented(state: &State, order: RentOrder) -> Option<Rented> {
    let furnidata = &state.boot.as_ref()?.gamedata.furnidata;
    let RentOrder { item, type_id, wall: wall_item, .. } = order;
    let kind = if wall_item { furnidata.wall(type_id) } else { furnidata.floor(type_id) }?;
    Some(Rented { item, wall_item, class: kind.classname.to_string(), name: kind.name.to_string() })
}

impl RentConfirmation {
    fn ask(&mut self, ctx: &mut Ctx, order: RentOrder) {
        self.offered = None;
        let Some(rented) = rented(ctx.state, order) else { return };
        let buyout = order.request == RentRequest::Buyout;
        ctx.post(&GetRentOrBuyoutOffer { wall_item: rented.wall_item, furni_type: rented.class.clone(), buyout });
        self.rented = Some(rented);
    }

    fn show(&mut self, ctx: &mut Ctx, offer: &FurniRentOrBuyoutOffer) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(rented) = self.rented.as_ref().filter(|rented| rented.class == offer.furni_type) else { return };
        if let Some(shortage) = shortage(&ctx.state.wallet, offer) {
            return ctx.emit(shortage.alert(&boot.gamedata));
        }
        let Some(mut root) = ctx.state.instantiate(VIEW) else { return };
        let price = if offer.credits > 0 { offer.credits } else { offer.points };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        for (node, caption) in [(PRICE, price.to_string()), ("furni_name", rented.name.clone())] {
            if let Some(node) = root.find_mut(node) {
                node.set_caption(&caption);
            }
        }
        if offer.credits > 0
            && let Some(icon) = root.find_mut(CURRENCY)
        {
            icon.vars.insert("asset_uri".into(), CREDITS_ICON.into());
        }
        if offer.buyout {
            root.set_caption(&text(BUYOUT_TITLE));
            if let Some(description) = root.find_mut("rental_description") {
                description.visible = false;
            }
            if let Some(accept) = root.find_mut("ok_button") {
                accept.set_caption(&text(BUY));
            }
        }
        self.drawn_epoch = None;
        self.image.clear();
        let dialog = Dialog::centered(ui::window::Window::new(root), ctx.state);
        self.offered = Some(Offered { dialog, buyout: offer.buyout });
    }

    fn draw_image(&mut self, state: &mut State) {
        let (Some(rented), Some(offered)) = (self.rented.as_ref(), self.offered.as_ref()) else { return };
        let epoch = state.assets.epoch();
        if self.drawn_epoch == Some(epoch) {
            return;
        }
        let size = offered.dialog.window.rect_of(IMAGE).map_or((0, 0), |rect| (rect.w, rect.h));
        let complete = self.painter.paint(state, &Picture::Furni(rented.class.clone()), size, &mut self.image);
        self.drawn_epoch = complete.then_some(epoch);
    }
}

impl Module<Client> for RentConfirmation {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match FurniRentOrBuyoutOffer::parse(r) {
            Ok(offer) => self.show(ctx, &offer),
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let &Event::RentConfirmation(order) = event {
            return self.ask(ctx, order);
        }
        let Some(offered) = self.offered.as_mut() else { return };
        let Some(click) = offered.dialog.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) else { return };
        if let (Click::Accept, Some(rented)) = (click, self.rented.as_ref()) {
            let buyout = offered.buyout;
            match rented.item {
                RentedItem::Placed(furni_id) => ctx.post(&ExtendRentOrBuyoutFurni { wall_item: rented.wall_item, furni_id, buyout }),
                RentedItem::Stored(item_id) => ctx.post(&ExtendRentOrBuyoutStripItem { item_id, buyout }),
            }
        }
        self.offered = None;
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.offered.is_none() {
            return;
        }
        let state = &mut *ctx.state;
        self.draw_image(state);
        let (Some(offered), Some(boot)) = (self.offered.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(IMAGE, &self.image)])
            .window(&mut offered.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(credits: i32, points: i32) -> FurniRentOrBuyoutOffer {
        FurniRentOrBuyoutOffer { wall_item: false, furni_type: "throne".into(), buyout: false, credits, points, points_type: 5 }
    }

    #[test]
    fn an_offer_out_of_reach_is_refused_with_its_currency() {
        let mut wallet = Wallet::default();
        wallet.credits = 10;
        wallet.set_points(5, 3);
        assert_eq!(shortage(&wallet, &offer(11, 0)), Some(Shortage::Credits));
        assert_eq!(shortage(&wallet, &offer(0, 4)), Some(Shortage::Points(5)));
        assert_eq!(shortage(&wallet, &offer(10, 3)), None);
    }

    #[test]
    fn only_the_buttons_answer() {
        let path = |name: &str| vec!["frame".to_string(), name.to_string()];
        assert_eq!(classify(&path("ok_button")), Some(Click::Accept));
        assert_eq!(classify(&path("header_button_close")), Some(Click::Close));
        assert_eq!(classify(&path("image")), None);
    }
}
