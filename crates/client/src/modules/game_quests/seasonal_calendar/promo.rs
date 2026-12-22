use assets::gamedata::color_index;
use proto::messages::SeasonalCalendarDailyOffer;
use render::Quad;
use ui::layout::Node;
use ui::window::Window;

use crate::content::localization::Params;
use crate::host::{Boot, State};
use crate::imaging::furni_image::{FurniImages, FurniLook, item_class};
use crate::windows::text_width;

pub const BUY: &str = "buy_button";
pub const PREVIEW: &str = "furni_preview";
const PREVIEW_FRAME: &str = "furni_preview_frame";
const BALANCE: &str = "your_balance_txt";
const BALANCE_KEY: &str = "quests.seasonalcalendar.promo.balance";
const CURRENCY: &str = "seasonalQuestCalendar.currency";
const CURRENCY_ICONS: &str = "currency_icon_cont";
const WALL_ITEM: &str = "i";
const FLOOR_ITEM: &str = "s";

struct Offer {
    page_id: i32,
    offer_id: i32,
    class: Option<String>,
}

#[derive(Default)]
pub struct Promo {
    offer: Option<Offer>,
    currency: i32,
    balance: Option<i32>,
    images: FurniImages,
    quads: Vec<Quad>,
    drawn: Option<u64>,
}

fn clip_preview(root: &mut Node) {
    let Some(preview) = root.find_mut(PREVIEW) else { return };
    let mut picture = preview.clone();
    (picture.rect.x, picture.rect.y) = (0, 0);
    preview.kind = "container".into();
    preview.name = PREVIEW_FRAME.into();
    preview.children = vec![picture];
}

impl Promo {
    pub fn prepare(&mut self, window: &mut Window, boot: &Boot) {
        clip_preview(&mut window.root);
        window.enable(BUY, false);
        self.currency = boot.gamedata.variables.get(CURRENCY).and_then(|currency| currency.trim().parse().ok()).unwrap_or(0);
        if let Some(icons) = window.node_mut(CURRENCY_ICONS) {
            let shown = format!("currency_icon_{}", self.currency);
            for icon in &mut icons.children {
                icon.visible = *icon.name == *shown;
            }
        }
    }

    pub fn show_balance(&mut self, window: &mut Window, state: &mut State) -> bool {
        let balance = state.wallet.points(self.currency);
        if self.balance.replace(balance) == Some(balance) {
            return false;
        }
        let Some(boot) = state.boot.as_ref() else { return false };
        let text = boot.gamedata.texts.get(BALANCE_KEY).unwrap_or_default().fill_param("amount", &balance.to_string());
        window.caption(BALANCE, text);
        let right = window.root.find(BALANCE).map(|label| label.rect.x + text_width(&boot.content.ui, &mut state.text, label));
        if let (Some(right), Some(icons)) = (right, window.node_mut(CURRENCY_ICONS)) {
            icons.rect.x = right + 2 * crate::windows::GUTTER as i32;
        }
        true
    }

    pub fn receive(&mut self, window: &mut Window, boot: &Boot, daily: &SeasonalCalendarDailyOffer) {
        window.enable(BUY, true);
        let Some(name) = boot.content.products.name(&daily.offer.localization) else { return };
        window.caption("promo_info", name);
        let class = daily.offer.products.first().and_then(|product| match product.kind.as_str() {
            WALL_ITEM => item_class(&boot.gamedata.furnidata, true, product.class_id, &product.extra),
            FLOOR_ITEM => item_class(&boot.gamedata.furnidata, false, product.class_id, ""),
            _ => None,
        });
        self.offer = Some(Offer { page_id: daily.page_id, offer_id: daily.offer.id, class });
        self.drawn = None;
    }

    pub fn page_and_offer(&self) -> Option<(i32, i32)> {
        self.offer.as_ref().map(|offer| (offer.page_id, offer.offer_id))
    }

    pub fn draw(&mut self, state: &mut State, window: &Window) {
        let (Some(boot), Some(class)) = (state.boot.as_ref(), self.offer.as_ref().and_then(|offer| offer.class.as_deref())) else { return };
        if self.drawn == Some(state.assets.epoch()) {
            return;
        }
        let Some(area) = window.root.find(PREVIEW).map(|node| node.rect) else { return };
        self.quads.clear();
        let look = FurniLook { class, state: 0, color: color_index(class) };
        let centre = [(area.w / 2) as f32, (area.h / 2) as f32];
        self.images.preview(&mut state.assets, &boot.gamedata, look, centre, &mut self.quads);
        self.drawn = (!self.quads.is_empty()).then(|| state.assets.epoch());
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }
}
