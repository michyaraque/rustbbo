mod value;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::CreditFurniRedeem;
use ui::window::Window;

use self::value::CreditValue;
use super::actions;
use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_credit";
const POSITION: (i32, i32) = (100, 100);
const INFO_URL: &str = "widget.furni.info.url";
const EMERALDS_ENABLED: &str = "nft.credit.converting.enabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    Exchange,
    ReadMore,
}

struct Offer {
    object_id: i32,
    dialog: Dialog,
}

#[derive(Default)]
pub struct CreditFurniDialog {
    offer: Option<Offer>,
}

impl ModuleDef<Client> for CreditFurniDialog {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Exchanging credit furni for its value").deps(&["game_furni"]).layer(96);
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "cancel" | "header_button_close" => Some(Click::Close),
        "exchange" => Some(Click::Exchange),
        "link" => Some(Click::ReadMore),
        _ => None,
    })
}

impl CreditFurniDialog {
    fn show(&mut self, ctx: &mut Ctx, object_id: i32) {
        let state = &mut *ctx.state;
        let (Some(boot), Some(furni)) = (state.boot.as_ref(), state.furni.floor.get(&object_id)) else { return };
        if !actions::is_owner(state, object_id) {
            return;
        }
        let model = state.assets.peek(assets::gamedata::base_class(&furni.class)).and_then(|loaded| loaded.library.furni.as_ref());
        let Some(value) = model.map(|model| CreditValue::of(model, &furni.class)) else { return };
        if matches!(value, CreditValue::Emeralds(_)) && !boot.gamedata.variables.boolean(EMERALDS_ENABLED) {
            return;
        }
        let mut window = Window::new(boot.content.ui.gifts.credit_redeem.root.clone());
        window.origin = POSITION;
        window.caption("exchange_text", value.description(&boot.gamedata.texts));
        window.show("link", matches!(value, CreditValue::Credits(_)));
        self.offer = Some(Offer { object_id, dialog: Dialog::open(window, state) });
    }

    fn act(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => self.offer = None,
            Click::Exchange => {
                if let Some(offer) = self.offer.take() {
                    ctx.post(&CreditFurniRedeem { object_id: offer.object_id });
                }
            }
            Click::ReadMore => {
                let url = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(INFO_URL));
                if let Some(url) = url.filter(|url| url.starts_with("http")) {
                    browser::open(&url);
                }
            }
        }
    }
}

impl Module<Client> for CreditFurniDialog {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::CreditFurni } => self.show(ctx, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => self.offer = None,
            _ => {
                let Some(offer) = self.offer.as_mut() else { return };
                if let Some(click) = offer.dialog.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) {
                    self.act(ctx, click);
                }
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(offer), Some(boot)) = (self.offer.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut offer.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_map_to_exchange_actions() {
        let path = |name: &str| vec!["creditExchangeTitle".to_string(), name.to_string()];
        assert_eq!(classify(&path("exchange")), Some(Click::Exchange));
        assert_eq!(classify(&path("cancel")), Some(Click::Close));
        assert_eq!(classify(&path("link")), Some(Click::ReadMore));
        assert_eq!(classify(&path("exchange_text")), None);
    }
}
