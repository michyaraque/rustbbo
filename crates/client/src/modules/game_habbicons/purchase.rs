use render::Quad;
use ui::layout::{Layout, Node, localize};
use ui::window::Window;

use super::model::{Entry, SetModel};
use crate::activity_points::{CREDITS, CurrencyIcons};
use crate::habbicons::store::Store;
use crate::habbicons::{ImageKey, placed_quad, solid_quad};
use crate::host::{Boot, Frame, State};
use crate::localization::Params;
use crate::windows::{WindowPainter, disable_section};

const RETRY_ENABLE_MS: f64 = 500.0;
const FALLBACK_COLOR: u32 = 9408399;
const PRODUCT_IMAGE: &str = "product_image";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurchaseAction {
    Close,
    BuyHabbicon(i32),
    BuyCollection(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Habbicon(i32),
    Collection(i32),
}

pub struct PurchaseView {
    pub window: Window,
    target: Target,
    pending: bool,
    retry_at: Option<f64>,
    placed: bool,
    image: Vec<Quad>,
}

fn caption(root: &mut Node, name: &str, text: String) {
    if let Some(n) = root.find_mut(name) {
        n.caption = text;
    }
}

fn show(root: &mut Node, name: &str, visible: bool) {
    if let Some(n) = root.find_mut(name) {
        n.visible = visible;
    }
}

fn params(texts: &impl Fn(&str) -> Option<String>, key: &str, fallback: &str, values: &[(&str, &str)]) -> String {
    let mut text = texts(key).unwrap_or_else(|| fallback.to_string());
    for (name, value) in values {
        text = text.fill_param(name, value);
    }
    text
}

fn missing(e: &Entry) -> bool {
    !e.owned && !e.favorite && !e.claimable
}

fn inline_price(amount: i32, currency: i32) -> String {
    if currency == CREDITS { format!("{amount}c") } else { amount.to_string() }
}

fn update_price(root: &mut Node, credits: i32, points: i32, kind: i32, icons: &CurrencyIcons) {
    show(root, "price_credits_row", credits > 0 || points <= 0);
    caption(root, "price_amount", credits.max(0).to_string());
    show(root, "price_activity_points_row", points > 0);
    caption(root, "price_activity_points_amount", points.max(0).to_string());
    if let Some(icon) = root.find_mut("price_activity_points_icon") {
        icon.style = icons.style(kind, true);
    }
}

impl PurchaseView {
    fn new(layout: &Layout, target: Target) -> Self {
        let mut window = Window::new(layout.root.clone());
        window.visible = true;
        Self { window, target, pending: false, retry_at: None, placed: false, image: Vec::new() }
    }

    pub fn habbicon(layout: &Layout, item: Entry, store: &Store, texts: &impl Fn(&str) -> Option<String>, icons: &CurrencyIcons) -> Self {
        let mut view = Self::new(layout, Target::Habbicon(item.habbicon_id));
        let lookup = |k: &str| texts(k);
        let collection = store.collection(item.collection_id);
        let total = collection.map_or(0, |c| c.habbicons.len() as i32);
        let receive = match collection {
            Some(c) if total > 0 => {
                let owned = c.habbicons.iter().filter(|h| h.state.is_owned()).count() as i32;
                let progress = total.min(owned + 1).to_string();
                params(texts, "habbicon_purchase.confirm.habbicon.progress", "Progress after buy: %progress% / %total%", &[
                    ("progress", &progress),
                    ("total", &total.to_string()),
                ])
            }
            _ => params(texts, "habbicon_purchase.confirm.habbicon.set", "Set: %set_name%", &[("set_name", &item.collection_title)]),
        };
        let root = &mut view.window.root;
        caption(root, "product_name", item.name.clone());
        caption(root, "description_text", localize("${habbicon_purchase.confirm.habbicon.desc}", lookup));
        caption(root, "preview_label", item.collection_title.clone());
        show(root, "receive_row", true);
        caption(root, "receive_text", receive);
        show(root, "normal_price_row", false);
        show(root, "discount_row", false);
        caption(root, "price_label", localize("${catalog.purchase.confirmation.dialog.cost}", lookup));
        update_price(root, item.price_credits, item.price_activity_points, item.activity_point_type, icons);
        view.set_pending(false);
        view
    }

    pub fn set(layout: &Layout, set: SetModel, texts: &impl Fn(&str) -> Option<String>, icons: &CurrencyIcons) -> Self {
        let mut view = Self::new(layout, Target::Collection(set.collection_id));
        let lookup = |k: &str| texts(k);
        let count = set.habbicons.iter().filter(|e| missing(e)).count();
        let price = if set.price_credits > 0 { set.price_credits } else { set.price_activity_points.max(0) };
        let individual: i32 =
            set.habbicons.iter().filter(|e| missing(e)).map(|e| if e.price_credits > 0 { e.price_credits } else { e.price_activity_points.max(0) }).sum();
        let discount = individual - price;
        let currency = if set.price_credits > 0 { CREDITS } else { set.activity_point_type };
        let receive = if count == 1 {
            params(texts, "habbicon_purchase.confirm.set.receive.one", "You'll receive 1 Habbicon", &[("count", "1")])
        } else {
            params(texts, "habbicon_purchase.confirm.set.receive", "You'll receive %count% Habbicons", &[("count", &count.to_string())])
        };
        let root = &mut view.window.root;
        caption(root, "product_name", set.title.clone());
        caption(root, "description_text", params(texts, "habbicon_purchase.confirm.set.desc", "Buy the %set_name% set?", &[("set_name", &set.title)]));
        caption(root, "preview_label", localize("${habbicon_purchase.confirm.set.preview}", lookup));
        show(root, "receive_row", true);
        caption(root, "receive_text", receive);
        caption(root, "price_label", localize("${habbicon_purchase.confirm.set_price}", lookup));
        update_price(root, set.price_credits, set.price_activity_points, set.activity_point_type, icons);
        show(root, "normal_price_row", individual > price);
        caption(root, "normal_price_amount", inline_price(individual, currency));
        show(root, "discount_row", discount > 0);
        caption(root, "discount_amount", inline_price(discount.max(0), currency));
        view.set_pending(false);
        view
    }

    fn set_pending(&mut self, pending: bool) {
        self.pending = pending;
        for name in ["confirm_button", "cancel_button", "header_button_close"] {
            if let Some(n) = self.window.root.find_mut(name) {
                disable_section(n, pending);
            }
        }
    }

    pub fn purchase_failed(&mut self, now: f64) {
        self.retry_at = Some(now + RETRY_ENABLE_MS / 1000.0);
    }

    pub fn tick(&mut self, now: f64) {
        if self.retry_at.is_some_and(|at| now >= at) {
            self.retry_at = None;
            self.set_pending(false);
        }
    }

    pub fn press(&mut self, ui: &ui::window::Frame, x: i32, y: i32) -> Option<PurchaseAction> {
        if !self.window.accepts(ui, x, y) {
            return None;
        }
        let path = self.window.hit(x, y)?;
        let on = |name: &str| path.iter().any(|p| p == name);
        if on("confirm_button") {
            if self.pending {
                return None;
            }
            self.set_pending(true);
            return Some(match self.target {
                Target::Habbicon(id) => PurchaseAction::BuyHabbicon(id),
                Target::Collection(id) => PurchaseAction::BuyCollection(id),
            });
        }
        if (on("cancel_button") || on("header_button_close")) && !self.pending {
            return Some(PurchaseAction::Close);
        }
        None
    }

    pub fn draw(&mut self, boot: &Boot, state: &mut State, frame: &mut Frame) {
        if !self.placed {
            let b = self.window.root.rect;
            self.window.origin = ((state.screen.width as i32 - b.w) / 2 - b.x, (state.screen.height as i32 - b.h) / 2 - b.y);
            state.ui.activate(self.window.id());
            self.placed = true;
        }
        self.image.clear();
        let key = match self.target {
            Target::Habbicon(id) => ImageKey::preview(id),
            Target::Collection(id) => ImageKey::Collection { id, outlined: false },
        };
        let tex = state.habbicons.library.image(&mut state.assets, key);
        let quad = match (tex, self.window.root.find(PRODUCT_IMAGE)) {
            (Some(tex), Some(node)) => placed_quad(tex, node),
            _ => solid_quad(state.screen.white, 40, 40, FALLBACK_COLOR),
        };
        self.image.push(quad);
        let slots = [(PRODUCT_IMAGE, self.image.as_slice())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut self.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_prices_mark_credits() {
        assert_eq!(inline_price(12, CREDITS), "12c");
        assert_eq!(inline_price(12, 5), "12");
        assert!(missing(&Entry::default()));
    }
}
