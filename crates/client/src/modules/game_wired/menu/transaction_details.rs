use assets::gamedata::{Gamedata, base_class, color_index};
use proto::messages::{ChestItemType, WiredTransactionDetails};
use render::Quad;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::window::{Context, Window};

use super::Env;
use crate::content::UiContent;
use crate::imaging::furni_image::FurniImages;
use crate::host::{Frame, State};
use crate::windows::WindowPainter;

const ITEM_PREFIX: &str = "transaction_item_";
const SLOT_PREFIX: &str = "transaction_icon_";
const MISSING_ITEM: &str = "(missing item name)";
const BORDER: u32 = 0xCB_CB_CB;
const BORDER_HOVER: u32 = 0xD6_D6_D6;
const ICON_CENTER: [f32; 2] = [20.0, 20.0];
const FONT_LARGE_COUNT: i32 = 1000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemKind {
    Furni,
    Coins,
    Incomplete,
}

struct DetailCell {
    name: String,
    slot: String,
    kind: ItemKind,
    item: Option<ChestItemType>,
    quads: Vec<Quad>,
}

struct DetailsView {
    window: Window,
    bubble: Window,
    bubble_visible: bool,
    withdraw_template: Node,
    deposit_template: Node,
    cells: Vec<DetailCell>,
    images: FurniImages,
    hovered: Option<usize>,
    relayout: bool,
    shown: bool,
}

fn furni_name(env: &Env, item: &ChestItemType) -> String {
    let Some(boot) = env.ctx.state.boot.as_ref() else { return MISSING_ITEM.into() };
    let kind = if item.is_wall_item { boot.gamedata.furnidata.wall(item.type_id) } else { boot.gamedata.furnidata.floor(item.type_id) };
    kind.map_or_else(|| MISSING_ITEM.to_string(), |kind| kind.name.to_string())
}

fn item_tooltip(env: &Env, kind: ItemKind, item: Option<&ChestItemType>) -> String {
    match kind {
        ItemKind::Furni => item.map_or_else(|| MISSING_ITEM.to_string(), |item| furni_name(env, item)),
        ItemKind::Coins => env.loc("wiredcontracts.element.type.0"),
        ItemKind::Incomplete => env.loc("wiredchests.log_details.incomplete_data"),
    }
}

fn item_cell(template: &Node, index: usize, kind: ItemKind, item: Option<ChestItemType>, count: i32, env: &Env) -> (Node, DetailCell) {
    let name = format!("{ITEM_PREFIX}{index}");
    let slot = format!("{SLOT_PREFIX}{index}");
    let mut node = template.clone();
    node.name = name.clone().into();
    node.visible = true;
    let tooltip = item_tooltip(env, kind, item.as_ref());
    node.vars.insert(TOOL_TIP_CAPTION.into(), tooltip.into());
    if let Some(border) = node.find_mut("border") {
        border.color = Some(BORDER);
    }
    let furni = kind == ItemKind::Furni;
    if let Some(icon) = node.find_mut("furni_icon") {
        icon.visible = furni;
        if furni {
            icon.kind = "bitmap".into();
            icon.name = slot.clone().into();
        }
    }
    if let Some(coins) = node.find_mut("coins_icon") {
        coins.visible = kind == ItemKind::Coins;
    }
    if let Some(text) = node.find_mut("incomplete_text") {
        text.visible = kind == ItemKind::Incomplete;
        if kind == ItemKind::Incomplete {
            text.caption = format!("+{count}");
            let size = if count >= FONT_LARGE_COUNT { "12" } else { "16" };
            text.vars.insert("font_size".into(), size.into());
        }
    }
    if let Some(number) = node.find_mut("number_container") {
        number.visible = kind != ItemKind::Incomplete && count > 1;
    }
    if let Some(quantity) = node.find_mut("furni_quantity")
        && kind != ItemKind::Incomplete
    {
        quantity.caption = count.to_string();
    }
    (node, DetailCell { name, slot, kind, item, quads: Vec::new() })
}

struct Side<'a> {
    container: &'a str,
    template: &'a Node,
    coins: i32,
    furnis: &'a [(ChestItemType, i32)],
    furni_count: i32,
    incomplete: bool,
}

impl Side<'_> {
    fn fill(&self, root: &mut Node, env: &Env, cells: &mut Vec<DetailCell>) {
        let mut nodes = Vec::new();
        let add = |nodes: &mut Vec<Node>, cells: &mut Vec<DetailCell>, kind, item, count| {
            let (node, cell) = item_cell(self.template, cells.len(), kind, item, count, env);
            nodes.push(node);
            cells.push(cell);
        };
        if self.coins != 0 {
            add(&mut nodes, cells, ItemKind::Coins, None, self.coins);
        }
        let mut shown = 0;
        for (item, count) in self.furnis {
            add(&mut nodes, cells, ItemKind::Furni, Some(item.clone()), *count);
            shown += *count;
        }
        if self.incomplete && shown < self.furni_count {
            add(&mut nodes, cells, ItemKind::Incomplete, None, self.furni_count - shown);
        }
        let empty = nodes.is_empty();
        if let Some(grid) = root.find_mut(self.container).and_then(|c| c.find_tag_mut("_ITEMGRID")) {
            grid.children = nodes;
        }
        if let Some(text) = root.find_mut(self.container).and_then(|c| c.find_mut("empty_text")) {
            text.visible = empty;
        }
    }
}

impl DetailsView {
    fn new(layout: &Node) -> Option<Self> {
        let mut root = layout.clone();
        let bubble = root.take("extra_info_bubble")?;
        let withdraw_template = root.find_mut("withdrawals_container")?.find_tag_mut("_ITEMGRID")?.take("furni_template")?;
        let deposit_template = root.find_mut("deposits_container")?.find_tag_mut("_ITEMGRID")?.take("furni_template")?;
        let mut window = Window::new(root);
        window.visible = false;
        let mut bubble = Window::new(bubble).in_context(Context::Popups);
        bubble.visible = false;
        Some(Self {
            window,
            bubble,
            bubble_visible: false,
            withdraw_template,
            deposit_template,
            cells: Vec::new(),
            images: FurniImages::default(),
            hovered: None,
            relayout: true,
            shown: false,
        })
    }

    fn set_pair(root: &mut Node, pair: &str, value: String) {
        if let Some(node) = root.find_mut(pair).and_then(|p| p.children.get_mut(1)) {
            node.caption = value;
        }
    }

    fn update(&mut self, env: &Env, details: WiredTransactionDetails) {
        let info = &details.transaction_info;
        let root = &mut self.window.root;
        Self::set_pair(root, "transaction_type_pair", env.loc(&format!("wired_transactions.type.{}", info.transaction_type)));
        Self::set_pair(root, "timestamp_pair", info.readable_timestamp.clone());
        Self::set_pair(root, "room_id_pair", info.flat_id.to_string());
        Self::set_pair(root, "chest_ids_pair", details.chest_ids.iter().map(i32::to_string).collect::<Vec<_>>().join(", "));
        Self::set_pair(root, "username_pair", info.user_name.clone());
        let extra = if info.definition_info.is_empty() { "-".to_string() } else { info.definition_info.clone() };
        Self::set_pair(root, "extra_pair", extra);
        let mut cells = Vec::new();
        Side {
            container: "withdrawals_container",
            template: &self.withdraw_template,
            coins: info.withdraw_coins_count,
            furnis: &details.withdrawn_furnis,
            furni_count: info.withdraw_furni_count,
            incomplete: details.is_incomplete_data,
        }
        .fill(root, env, &mut cells);
        Side {
            container: "deposits_container",
            template: &self.deposit_template,
            coins: info.deposit_coins_count,
            furnis: &details.deposited_furnis,
            furni_count: info.deposit_furni_count,
            incomplete: details.is_incomplete_data,
        }
        .fill(root, env, &mut cells);
        self.cells = cells;
        self.hovered = None;
        self.bubble_visible = false;
        self.bubble.visible = false;
        self.bubble.root.visible = false;
        self.relayout = true;
    }

    fn clear_items(&mut self) {
        self.cells.clear();
        for container in ["withdrawals_container", "deposits_container"] {
            if let Some(grid) = self.window.root.find_mut(container).and_then(|c| c.find_tag_mut("_ITEMGRID")) {
                grid.children.clear();
            }
        }
    }

    fn show(&mut self, screen: (i32, i32)) {
        if !self.shown {
            self.shown = true;
            self.window.visible = true;
            self.window.center(screen);
        }
    }

    fn hide(&mut self) {
        self.shown = false;
        self.window.visible = false;
        self.bubble_visible = false;
        self.bubble.visible = false;
        self.bubble.root.visible = false;
        self.hovered = None;
        self.clear_items();
    }

    fn show_bubble(&mut self) {
        let Some(button) = self.window.rect_of("extra_info_button") else { return };
        self.bubble.root.visible = true;
        let r = self.bubble.root.rect;
        let at = (button.x + button.w + 3, button.y + 1 + button.h / 2 - r.h / 2);
        self.bubble.origin = (at.0 - r.x, at.1 - r.y);
        self.bubble.visible = true;
        self.bubble_visible = true;
        self.bubble.arrange();
    }

    fn dismiss_bubble(&mut self, x: i32, y: i32) {
        if !self.bubble_visible {
            return;
        }
        let button = self.window.rect_of("extra_info_button");
        let on_button = button.is_some_and(|r| r.contains(x, y));
        if !on_button {
            self.bubble_visible = false;
            self.bubble.visible = false;
            self.bubble.root.visible = false;
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let hovered = self
            .window
            .hit(x, y)
            .and_then(|path| path.iter().find_map(|p| p.strip_prefix(ITEM_PREFIX).and_then(|s| s.parse::<usize>().ok())));
        if hovered == self.hovered {
            return;
        }
        if let Some(old) = self.hovered {
            self.set_border(old, false);
        }
        if let Some(index) = hovered {
            self.set_border(index, true);
        }
        self.hovered = hovered;
    }

    fn set_border(&mut self, index: usize, hovered: bool) {
        let Some(name) = self.cells.get(index).map(|c| c.name.clone()) else { return };
        if let Some(border) = self.window.root.find_mut(&name).and_then(|n| n.find_mut("border")) {
            border.color = Some(if hovered { BORDER_HOVER } else { BORDER });
        }
    }

    fn click(&mut self, path: &[String]) {
        let name = path.last().map(String::as_str).unwrap_or_default();
        match name {
            "header_button_close" => self.hide(),
            "extra_info_button" => self.show_bubble(),
            _ => {}
        }
    }

    fn ensure_icons(&mut self, assets: &mut crate::engine::assets::AssetStore, gamedata: &Gamedata) {
        for cell in &mut self.cells {
            if cell.kind != ItemKind::Furni || !cell.quads.is_empty() {
                continue;
            }
            let Some(item) = cell.item.as_ref() else { continue };
            let kind = if item.is_wall_item { gamedata.furnidata.wall(item.type_id) } else { gamedata.furnidata.floor(item.type_id) };
            let Some(kind) = kind else { continue };
            let base = base_class(&kind.classname);
            if assets.is_failed(base) {
                continue;
            }
            let mut quads = Vec::new();
            let color = color_index(&kind.classname);
            self.images.icon_with(assets, gamedata, &kind.classname, color, None, ICON_CENTER, &mut quads);
            cell.quads = quads;
        }
    }

    fn draw(&mut self, ui: &UiContent, gamedata: &Gamedata, state: &mut State, frame: &mut Frame) {
        if !self.shown {
            return;
        }
        self.ensure_icons(&mut state.assets, gamedata);
        if std::mem::take(&mut self.relayout) {
            crate::windows::autosize(&mut self.window, ui, &mut state.text);
            self.window.arrange();
        }
        if self.bubble_visible {
            crate::windows::autosize(&mut self.bubble, ui, &mut state.text);
            self.bubble.arrange();
        }
        let slots: Vec<(&str, &[Quad])> = self.cells.iter().map(|c| (c.slot.as_str(), c.quads.as_slice())).collect();
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        painter.window(&mut self.window, &mut state.ui);
        if self.bubble_visible {
            painter.passive(&self.bubble, &mut state.ui);
        }
    }
}

#[derive(Default)]
pub struct TransactionDetails {
    view: Option<DetailsView>,
}

impl TransactionDetails {
    pub fn on_details(&mut self, env: &Env, layout: &Node, details: WiredTransactionDetails, screen: (i32, i32)) {
        let view = match self.view.as_mut() {
            Some(view) => view,
            None => {
                let Some(view) = DetailsView::new(layout) else { return };
                self.view.insert(view)
            }
        };
        view.update(env, details);
        view.show(screen);
    }

    pub fn window(&self) -> Option<&Window> {
        self.view.as_ref().map(|v| &v.window)
    }

    pub fn window_mut(&mut self) -> Option<&mut Window> {
        self.view.as_mut().map(|v| &mut v.window)
    }

    pub fn click(&mut self, path: &[String]) {
        if let Some(view) = self.view.as_mut() {
            view.click(path);
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if let Some(view) = self.view.as_mut() {
            view.hover(x, y);
        }
    }

    pub fn dismiss_bubble(&mut self, x: i32, y: i32) {
        if let Some(view) = self.view.as_mut() {
            view.dismiss_bubble(x, y);
        }
    }

    pub fn hide(&mut self) {
        if let Some(view) = self.view.as_mut() {
            view.hide();
        }
    }

    pub fn draw(&mut self, ui: &UiContent, gamedata: &Gamedata, state: &mut State, frame: &mut Frame) {
        if let Some(view) = self.view.as_mut() {
            view.draw(ui, gamedata, state, frame);
        }
    }
}
