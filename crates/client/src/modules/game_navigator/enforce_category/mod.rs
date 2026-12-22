mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{FlatCategory, RoomEntryInfo, UpdateRoomCategoryAndTradeSettings, parse_flat_categories};
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::Window;

use super::create::selectable_categories;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::dialog::named;
use crate::windows::dropdown::{DropPopup, Menus, populate};
use crate::windows::{WindowPainter, autosize, modal, panel};

const VIEW: &str = "enforce_category";
const CATEGORY: &str = "category";
const TRADE: &str = "trade_mode";
const OK: &str = "ok";
const CLOSE: &str = "header_button_close";
const TRADE_MODES: [&str; 3] = [
    "navigator.roomsettings.trade_not_allowed",
    "navigator.roomsettings.trade_not_with_Controller",
    "navigator.roomsettings.trade_allowed",
];

struct Choice {
    window: Window,
    categories: Vec<i32>,
    menu: Option<DropPopup>,
}

impl Menus for Choice {
    const MENUS: &'static [&'static str] = &[CATEGORY, TRADE];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

#[derive(Default)]
pub struct EnforceCategory {
    categories: Vec<FlatCategory>,
    room_id: i32,
    choice: Option<Choice>,
}

impl ModuleDef<Client> for EnforceCategory {
    const MANIFEST: Manifest = Manifest::new("game_navigator_enforce_category")
        .views(views::VIEWS)
        .describe("Category and trading rules the hotel asks a room for")
        .deps(&["game_navigator"])
        .autoload(41)
        .layer(152)
        .packets(&["UserFlatCats", "RoomEntryInfo", "ShowEnforceRoomCategoryDialog"]);
}

fn hide_close(dialog: &mut Node) {
    if let Some(close) = dialog.find_mut(CLOSE) {
        close.visible = false;
    }
}

impl Choice {
    fn open(ctx: &mut Ctx, categories: &[FlatCategory]) -> Option<Self> {
        let mut root = ctx.state.instantiate(VIEW)?;
        hide_close(&mut root);
        let boot = ctx.state.boot.clone()?;
        let texts = &boot.gamedata.texts;
        let security = ctx.state.me.as_ref().map_or(0, |me| me.security_level);
        let listed: Vec<&FlatCategory> = selectable_categories(categories, security).collect();
        let mut window = modal::window(root);
        let name = |category: &&FlatCategory| ui::layout::localize(&category.name, |key| texts.get(key));
        populate(&mut window, CATEGORY, listed.iter().map(name).collect(), 0);
        populate(&mut window, TRADE, TRADE_MODES.iter().map(|key| texts.get(key).unwrap_or_default()).collect(), 0);
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        ctx.state.ui.activate(window.id());
        Some(Self { window, categories: listed.iter().map(|category| category.id).collect(), menu: None })
    }

    fn update(&self, room_id: i32) -> Option<UpdateRoomCategoryAndTradeSettings> {
        let category_id = *self.categories.get(self.selection(CATEGORY).unwrap_or(0))?;
        let trade_mode = i32::try_from(self.selection(TRADE).unwrap_or(0)).ok()?;
        Some(UpdateRoomCategoryAndTradeSettings { room_id, category_id, trade_mode })
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        if let Some(menu) = self.menu.take() {
            if let Some(index) = menu.picked(x, y) {
                self.select(menu.menu, index);
            }
            if menu.window.contains(x, y) {
                return false;
            }
        }
        let Some(path) = panel::clicked(&self.window, &ctx.state.ui, x, y) else { return false };
        if let Some(menu) = self.menu_at(&path) {
            let state = &mut *ctx.state;
            if let Some(boot) = state.boot.as_ref() {
                self.menu = DropPopup::open(&boot.content.ui, &mut state.text, &self.window, menu, state.ui.desktop);
                if let Some(menu) = self.menu.as_mut() {
                    menu.window.context = self.window.context;
                }
            }
        }
        named(&path, OK)
    }
}

impl Module<Client> for EnforceCategory {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "UserFlatCats" => self.categories = parse_flat_categories(r).unwrap_or_default(),
            "RoomEntryInfo" => self.room_id = RoomEntryInfo::parse(r).map_or(0, |entry| entry.room_id),
            _ => self.choice = Choice::open(ctx, &self.categories),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(choice) = self.choice.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => {
                choice.window.hover(x as i32, y as i32, false);
                if let Some(menu) = choice.menu.as_mut() {
                    menu.window.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } if choice.click(ctx, x as i32, y as i32) => {
                if let Some(update) = choice.update(self.room_id) {
                    ctx.post(&update);
                }
                self.choice = None;
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(choice) = self.choice.as_mut() else { return };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        modal::fit(&mut choice.window, state.screen.size());
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut choice.window, &mut state.ui);
        if let Some(menu) = choice.menu.as_mut() {
            painter.window(&mut menu.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_category_and_no_trading_are_sent_unless_others_are_chosen() {
        let items = vec![String::new(); TRADE_MODES.len()];
        let menu =
            |name: &str, selection| Node { name: name.into(), kind: "dropmenu".into(), items: items.clone(), selection, ..Node::default() };
        let choice = |category, trade| Choice {
            window: Window::new(Node { children: vec![menu(CATEGORY, category), menu(TRADE, trade)], ..Node::default() }),
            categories: vec![4, 9],
            menu: None,
        };
        let sent = |choice: Choice| choice.update(3).map(|update| (update.room_id, update.category_id, update.trade_mode));
        assert_eq!(sent(choice(None, None)), Some((3, 4, 0)));
        assert_eq!(sent(choice(Some(1), Some(2))), Some((3, 9, 2)));
        assert_eq!(sent(Choice { categories: Vec::new(), ..choice(None, None) }), None);
    }
}
