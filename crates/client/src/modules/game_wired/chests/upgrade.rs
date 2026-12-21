use assets::gamedata::{Gamedata, color_index};
use render::Quad;
use ui::window::Window;

use super::data::{Capacity, ChestKind, UpgradeCost};
use crate::content::localization::fill;
use crate::host::{Boot, Ctx, Frame};
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::session::activity_points::DIAMONDS;
use crate::windows::dropdown::{self, DropPopup};
use crate::windows::{WindowPainter, autosize, disable_section};

const AMOUNT: &str = "amount_selection_dropmenu";
const IMAGE: &str = "product_image";
const ERROR: &str = "error_text";
const BUY: &str = "buy_button";
const CLOSE: [&str; 2] = ["header_button_close", "cancel_button"];
const STARTER_REASON: &str = "wiredchests.upgrade.wired.error.reason.rookie_chest";
const FULL_REASON: &str = "wiredchests.upgrade.error.reason.at_capacity";
const POOR_REASON: &str = "wiredchests.upgrade.error.reason.not_enough_currency";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chest {
    pub id: i32,
    pub kind: ChestKind,
    pub class: Box<str>,
    pub level: i32,
    pub starter: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Capacity,
    Wired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bought {
    Capacity { chest_id: i32, amount: i32 },
    Wired,
}

pub struct UpgradeWindow {
    window: Window,
    chest: Chest,
    purpose: Purpose,
    amount: i32,
    popup: Option<DropPopup>,
    drag: Option<(i32, i32)>,
    images: FurniImages,
    image: Vec<Quad>,
    activate: bool,
}

fn text(gamedata: &Gamedata, key: &str) -> String {
    gamedata.texts.get(key).unwrap_or_else(|| key.to_string())
}

impl UpgradeWindow {
    pub fn open(ctx: &mut Ctx, boot: &Boot, purpose: Purpose, chest: Chest) -> Self {
        let layouts = &boot.content.ui.chests;
        let layout = match purpose {
            Purpose::Capacity => &layouts.upgrade,
            Purpose::Wired => &layouts.wired_upgrade,
        };
        let mut view = Self {
            window: Window::new(layout.root.clone()),
            chest,
            purpose,
            amount: 1,
            popup: None,
            drag: None,
            images: FurniImages::default(),
            image: Vec::new(),
            activate: true,
        };
        if purpose == Purpose::Capacity {
            let capacity = Capacity::of(&boot.gamedata.variables, view.chest.kind);
            dropdown::populate(&mut view.window, AMOUNT, (1..=capacity.choices(view.chest.level)).map(|i| i.to_string()).collect(), 0);
            if let Some(menu) = view.window.node_mut(AMOUNT) {
                disable_section(menu, view.chest.level >= capacity.max_upgrades);
            }
        }
        view.refresh(ctx, boot);
        view.window.center(ctx.state.screen.size());
        view
    }

    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    fn refresh(&mut self, ctx: &mut Ctx, boot: &Boot) {
        let gamedata = &boot.gamedata;
        let reason = match self.purpose {
            Purpose::Wired => self.chest.starter.then_some(STARTER_REASON),
            Purpose::Capacity => self.refresh_capacity(ctx, gamedata),
        };
        let key = match self.purpose {
            Purpose::Wired => "wiredchests.upgrade.wired.error",
            Purpose::Capacity => "wiredchests.upgrade.error",
        };
        self.window.show(ERROR, reason.is_some());
        self.window.enable(BUY, reason.is_none());
        if let Some(reason) = reason {
            self.window.caption(ERROR, fill(&text(gamedata, key), "reason", &text(gamedata, reason)));
        }
        autosize(&mut self.window, &boot.content.ui, &mut ctx.state.text);
    }

    fn refresh_capacity(&mut self, ctx: &Ctx, gamedata: &Gamedata) -> Option<&'static str> {
        let capacity = Capacity::of(&gamedata.variables, self.chest.kind);
        let cost = UpgradeCost::of(&gamedata.variables);
        let (credits, diamonds) = (cost.credits * self.amount, cost.diamonds * self.amount);
        let extra = capacity.upgrade * self.amount;
        let current = capacity.at(self.chest.level);
        for (node, key, param, value) in [
            ("product_name", "wiredchests.upgrade.capacity.extra", "purchase_capacity", extra),
            ("current_capacity", "wiredchests.upgrade.capacity.current", "current_capacity", current),
            ("new_capacity", "wiredchests.upgrade.capacity.new", "new_capacity", current + extra),
        ] {
            self.window.caption(node, fill(&text(gamedata, key), param, &value.to_string()));
        }
        self.window.caption("price_credits", credits.to_string());
        self.window.caption("price_diamonds", diamonds.to_string());
        self.window.show("price_credits", cost.credits != 0);
        self.window.show("price_diamonds", cost.diamonds != 0);
        self.window.show("plus", cost.credits != 0 && cost.diamonds != 0);
        let wallet = &ctx.state.wallet;
        if self.chest.level >= capacity.max_upgrades {
            Some(FULL_REASON)
        } else if wallet.credits < credits || wallet.points(DIAMONDS) < diamonds {
            Some(POOR_REASON)
        } else {
            None
        }
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let w = &self.window;
        self.drag = (w.accepts(&ctx.state.ui, x, y) && w.drag_handle(x, y)).then(|| (x - w.origin.0, y - w.origin.1));
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some((dx, dy)) = self.drag {
            self.window.origin = (x - dx, y - dy);
        }
        self.window.hover(x, y, false);
        if let Some(popup) = self.popup.as_mut() {
            popup.window.hover(x, y, false);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, boot: &Boot, x: i32, y: i32) -> (bool, Option<Bought>) {
        if let Some(popup) = self.popup.take()
            && popup.window.contains(x, y)
        {
            if let Some(index) = popup.picked(x, y) {
                self.amount = index as i32 + 1;
                if let Some(menu) = self.window.node_mut(AMOUNT) {
                    ui::dropmenu::select(menu, index);
                }
                self.refresh(ctx, boot);
            }
            return (true, None);
        }
        let Some(path) = self.window.accepts(&ctx.state.ui, x, y).then(|| self.window.hit(x, y)).flatten() else { return (true, None) };
        let on = |name: &str| path.iter().any(|p| p == name);
        if CLOSE.iter().any(|name| on(name)) {
            return (false, None);
        }
        if on(AMOUNT) {
            self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &self.window, AMOUNT, ctx.state.ui.desktop);
            return (true, None);
        }
        if !on(BUY) {
            return (true, None);
        }
        self.window.enable(BUY, false);
        let bought = match self.purpose {
            Purpose::Capacity => Bought::Capacity { chest_id: self.chest.id, amount: self.amount },
            Purpose::Wired => Bought::Wired,
        };
        (true, Some(bought))
    }

    pub fn draw(&mut self, ctx: &mut Ctx, boot: &Boot, frame: &mut Frame) {
        let state = &mut *ctx.state;
        self.image.clear();
        if let Some(rect) = self.window.rect_of(IMAGE) {
            let look = FurniLook { class: &self.chest.class, state: 0, color: color_index(&self.chest.class) };
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            self.images.preview(&mut state.assets, &boot.gamedata, look, center, &mut self.image);
        }
        let slots: [(&str, &[Quad]); 1] = [(IMAGE, &self.image)];
        let mut painter =
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        painter.window(&mut self.window, &mut state.ui);
        if std::mem::take(&mut self.activate) {
            state.ui.activate(self.window.id());
        }
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
