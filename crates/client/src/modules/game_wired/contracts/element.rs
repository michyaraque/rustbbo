use std::rc::Rc;

use assets::gamedata::Gamedata;
use proto::messages::{ChestItemType, TRADE_REQUIREMENT_COIN, TRADE_REQUIREMENT_FURNI, TradeRequirementNode};
use ui::layout::Node;
use ui::skin::Rect;

use super::NAME;
use super::items::{self, Item};
use super::rules::Key;
use crate::host::{Ctx, Focus};
use crate::modules::game_wired::controls::{NumberInput, TextInput};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, Form, HeaderOption, List, Radio, Text, keyed, section};
use crate::modules::game_wired::form_window::{FormWindow, Start};
use crate::modules::game_wired::hit::Hit;
use crate::modules::game_wired::menu::table::{Align, Column, Table, TableEvent};
use crate::modules::game_wired::style::StyleKind;

const FIELD: &str = "element";
const CELL_FIELD: &str = "element_cell";
const WIDTH: i32 = 420;
const FROM_CENTRE: i32 = 375;
const MAX_COINS: i32 = 100_000;
const MAX_FURNI: i32 = 500;
const AMOUNT_WIDTH: i32 = 80;
const INPUT_WIDTH: i32 = 150;
const SEARCH_CHARS: usize = 220;
const TABLE_HEIGHT: i32 = 234;
const TABLE_PREFIX: &str = "contract_item_";
const CODE_HINT: &str = "wiredcontracts.element.itemtype.furni_code.placeholder";
const COLUMNS: [(&str, f32); 3] = [("furni_name", 0.5), ("furni_code", 0.3), ("furni_type", 0.2)];

fn key(name: &str) -> Caption {
    Caption::key(format!("wiredcontracts.{name}"))
}

fn named(form: &Form, name: &str, input: ControlId) -> Block {
    let row = List::row(vec![Block::Text(Text::stretch(key(name))), Block::Control(input)]);
    Block::List(row.spaced(form.metrics().generic_horizontal_spacing))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Rule(Key),
    Node(Key),
}

pub struct ElementWindow {
    pub window: FormWindow,
    kind: ControlId,
    amount: ControlId,
    items: ControlId,
    code: ControlId,
    search: ControlId,
    slot: ControlId,
    pub icon: ControlId,
    searched: String,
    all: Vec<Rc<Item>>,
    table: Option<Table<Rc<Item>>>,
    selected: Option<ChestItemType>,
    target: Option<Target>,
}

impl ElementWindow {
    pub fn new() -> Self {
        let mut form = Form::styled(StyleKind::Ubuntu);
        let coin = (i32::from(TRADE_REQUIREMENT_COIN), key("element.type.0"));
        let furni = (i32::from(TRADE_REQUIREMENT_FURNI), key("element.type.1"));
        let kind = form.add(Control::Radio(Radio::new(vec![coin, furni])));
        let amount = form.add(Control::Number(NumberInput::new(1, 1, MAX_COINS, AMOUNT_WIDTH, 0, false)));
        let items = form.add(Control::Anchor);
        let mut code = TextInput::new(0);
        code.width = Some(INPUT_WIDTH);
        code.placeholder = Some(CODE_HINT.into());
        code.readonly = true;
        let code = form.add(Control::Input(code));
        let mut search = TextInput::new(SEARCH_CHARS);
        search.width = Some(INPUT_WIDTH);
        let search = form.add(Control::Input(search));
        let slot = Node { rect: Rect::new(0, 0, 0, TABLE_HEIGHT), ..Node::default() };
        let slot = form.add(Control::Embed(Box::new(slot)));
        let icon = form.add(Control::ItemIcon);
        let mut window = FormWindow::new(form, (NAME, FIELD), WIDTH, None);
        window.set_start(Start::Centre { dx: FROM_CENTRE });
        Self {
            window,
            kind,
            amount,
            items,
            code,
            search,
            slot,
            icon,
            searched: String::new(),
            all: Vec::new(),
            table: None,
            selected: None,
            target: None,
        }
    }

    fn lay_out(&mut self, can_write: bool) {
        let shown = self.table.as_ref().map_or(0, Table::len);
        let form = &mut self.window.form;
        let count = Caption::Params { key: "wiredcontracts.element.show_count".into(), params: vec![("amount", shown.to_string())] };
        let list = List::vertical(vec![
            named(form, "element.itemtype.furni_code", self.code),
            named(form, "element.itemtype.search", self.search),
            Block::Control(self.slot),
            Block::Text(Text { half: true, ..Text::multiline(count) }),
        ])
        .spaced(form.metrics().generic_vertical_spacing);
        let mut items = keyed(section(key("element.itemtype.selection"), Block::List(list)), self.items);
        if let Block::Section(s) = &mut items {
            s.right.push(HeaderOption::Icon(self.icon));
        }
        let kind = section(key("element.type"), Block::Control(self.kind));
        let amount = section(key("element.amount"), Block::Control(self.amount));
        form.blocks = vec![Block::Columns(vec![kind, amount]), items, Block::Footer { save_disabled: !can_write }];
        self.window.refresh();
    }

    pub fn open(&mut self, gamedata: &Gamedata, table: &Node, target: Target, node: Option<&TradeRequirementNode>, can_write: bool) {
        if self.table.is_none() {
            let text = |key: String| gamedata.texts.get(&key).unwrap_or(key);
            let title = |name: &str| text(format!("wiredcontracts.element.itemtype.col.{name}"));
            let columns = COLUMNS.iter().map(|(name, width)| Column::new(title(name), *width, Align::None)).collect();
            self.table = Some(Table::new(table, TABLE_PREFIX, columns, true, true));
            self.all = items::catalogue(gamedata);
            self.filter("");
        }
        self.target = Some(target);
        self.window.title = key(if node.is_some() { "edit_element.title" } else { "add_element.title" });
        if let Some(input) = self.window.form.input_mut(self.search) {
            input.set("");
        }
        self.apply_search();
        if let Some(table) = self.table.as_mut() {
            table.reset_scrolling_next_update();
        }
        self.select(gamedata, node.and_then(|n| n.item_type.clone()));
        if let Some(radio) = self.window.form.radio_mut(self.kind) {
            radio.select(i32::from(node.map_or(TRADE_REQUIREMENT_COIN, |n| n.kind)));
        }
        if let Some(amount) = self.window.form.number_mut(self.amount) {
            amount.set_value(node.map_or(1, |n| n.amount));
        }
        self.sync();
        self.lay_out(can_write);
        self.window.show();
    }

    fn filter(&mut self, typed: &str) {
        if let Some(table) = self.table.as_mut() {
            table.set_rows(items::search(&self.all, typed), 0.0);
        }
        self.searched = typed.to_string();
    }

    pub fn apply_search(&mut self) -> bool {
        let typed = self.window.form.input(self.search).map(|t| items::search_text(&t.text).to_string()).unwrap_or_default();
        if typed == self.searched {
            return false;
        }
        self.filter(&typed);
        true
    }

    pub fn searched(&mut self, can_write: bool) {
        if self.apply_search() {
            self.lay_out(can_write);
        }
    }

    fn select(&mut self, gamedata: &Gamedata, item: Option<ChestItemType>) {
        let code = item.as_ref().and_then(|i| items::code_of(gamedata, i));
        self.selected = item.filter(|_| code.is_some());
        if let Some(input) = self.window.form.input_mut(self.code) {
            input.set(&code.unwrap_or_default());
        }
        self.window.refresh();
    }

    fn furni(&self) -> bool {
        self.window.form.radio(self.kind).is_some_and(|r| r.selected == i32::from(TRADE_REQUIREMENT_FURNI))
    }

    pub fn sync(&mut self) {
        let furni = self.furni();
        self.window.form.set_section_disabled(self.items, !furni);
        self.window.refresh();
    }

    pub fn selected(&self) -> Option<&ChestItemType> {
        self.selected.as_ref()
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        self.window.press(ctx, x, y);
        let path = self.window.window().filter(|w| w.accepts(&ctx.state.ui, x, y)).and_then(|w| w.hit(x, y)).unwrap_or_default();
        let enabled = self.window.form.enabled_controls().contains(&self.slot);
        let Some(table) = self.table.as_mut().filter(|_| enabled) else { return };
        let clicked = table.press_or_away(&path).into_iter().find_map(|e| match e {
            TableEvent::Clicked(row) => table.rows().get(row).map(|r| r.kind.clone()),
            _ => None,
        });
        if let (Some(item), Some(boot)) = (clicked, ctx.state.boot.as_ref()) {
            self.select(&boot.gamedata, Some(item));
        }
    }

    fn node(&self) -> TradeRequirementNode {
        let furni = self.furni();
        TradeRequirementNode {
            kind: if furni { TRADE_REQUIREMENT_FURNI } else { TRADE_REQUIREMENT_COIN },
            amount: self.window.form.number(self.amount).map_or(1, |n| n.value),
            item_type: self.selected.clone().filter(|_| furni),
        }
    }

    pub fn save(&self, gamedata: &Gamedata) -> Result<Option<(Target, TradeRequirementNode)>, Caption> {
        let node = self.node();
        if node.kind == TRADE_REQUIREMENT_FURNI {
            if node.amount > MAX_FURNI {
                return Err(Caption::Params {
                    key: "wiredcontracts.element.too_many_items".into(),
                    params: vec![("amount", MAX_FURNI.to_string())],
                });
            }
            let furnidata = &gamedata.furnidata;
            let kind =
                node.item_type.as_ref().and_then(|i| if i.is_wall_item { furnidata.wall(i.type_id) } else { furnidata.floor(i.type_id) });
            if !kind.is_some_and(|k| k.tradeable) {
                return Err(key("element.item_not_allowed"));
            }
        }
        Ok(self.target.map(|target| (target, node)))
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        if let Some(window) = self.window.window() {
            self.window.set_start(Start::At(window.origin));
        }
        self.window.hide(ctx);
        self.target = None;
    }

    pub fn double_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let path = self.window.window().filter(|w| w.accepts(&ctx.state.ui, x, y)).and_then(|w| w.hit(x, y)).unwrap_or_default();
        if !self.window.form.enabled_controls().contains(&self.slot) {
            return;
        }
        if let Some(text) = self.table.as_mut().and_then(|t| t.double_click(&path)) {
            ctx.state.focus = Some(Focus::new(NAME, CELL_FIELD, text));
        }
    }

    pub fn end_inspection(&mut self, ctx: &Ctx) {
        if !ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, CELL_FIELD))
            && let Some(table) = self.table.as_mut()
        {
            table.cancel_edit();
        }
    }

    pub fn render_table(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let enabled = self.window.form.enabled_controls().contains(&self.slot);
        let (Some(window), Some(table)) = (self.window.prepare(ctx), self.table.as_mut()) else { return };
        let Some(slot) = window.root.find_mut(&Hit::Embed(self.slot).name()) else { return };
        let fresh = slot.children.first().is_none_or(|c| c.children.is_empty());
        if !fresh {
            table.sync_scroll(slot);
            if !table.is_dirty() {
                return;
            }
        }
        let (ui, text) = (&boot.content.ui, &mut ctx.state.text);
        table.render(slot, 0.0, |n| crate::windows::text_width(ui, text, n));
        let mut fitted = ui::window::Window::new(std::mem::take(slot));
        crate::windows::autosize(&mut fitted, ui, text);
        *slot = fitted.root;
        if !enabled {
            crate::windows::disable_choices(slot, true);
        }
    }
}
