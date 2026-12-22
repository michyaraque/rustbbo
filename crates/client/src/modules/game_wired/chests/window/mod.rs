mod access;
mod bubble;
mod clicks;
mod grid;

use assets::gamedata::{Furnidata, Gamedata, color_index};
use proto::messages::ChestStorage;
use render::{DrawList, Quad};
use ui::layout::Node;
use ui::param::{H_STRETCH, V_STRETCH};
use ui::window::{Context, Window};

use self::grid::Icon;
use super::data::{self, Capacity, ChestKind, ChestStuff};
use super::storage::Storages;
use crate::content::UiContent;
use crate::content::layouts::ChestLayouts;
use crate::content::localization::fill;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::host::{Frame, State};
use crate::imaging::furni_image::{FurniImages, FurniLook, item_class};
use crate::windows::rich_html::RichText;
use crate::windows::{WindowPainter, autosize, disable_choices};

pub use self::access::Rights;
pub use self::clicks::{Click, classify};

pub const CAPACITY_INPUT: &str = "capacity_input";
pub const WITHDRAW_INPUT: &str = "withdraw_input";
pub const SEARCH_INPUT: &str = "search_input";
pub const LOCK: &str = "lock_chest_cbx";
pub const AUTO_LOCK: &str = "auto_lock_chest_cbx";
const PREVIEW: &str = "preview_image";
const CONTENTS: &str = "chest_contents";
const LIST: &str = "main_list";
const GRID: &str = "grid_items";
const ITEM_GRID: &str = "_ITEMGRID";
const TEMPLATE: &str = "furni_template";
const ITEM_PREFIX: &str = "chest_item_";
const ICON_CENTER: [f32; 2] = [20.0, 20.0];
const SEARCH_MIN_GROUPS: usize = 31;
const SEARCH_OFFSET: i32 = 28;
const DARK_COINS: &str = "wf_storage_coins1";
const BALANCES: [(i32, &str); 4] = [(0, "zero"), (1, "low"), (20, "medium"), (100, "high")];
const WIRED_ONLY: [&str; 3] = ["locking_options", "capacity_override_container", "lock_info_button"];
const READERS_ONLY: [&str; 6] = [
    "settings_button",
    "notification_settings_button",
    "capacity_options",
    "upgrade_capacity_container",
    "view_logs_btn",
    "withdraw_all_btn",
];

pub fn balance(coins: i32) -> &'static str {
    BALANCES.iter().rev().find(|(min, _)| coins >= *min).map_or(BALANCES[0].1, |(_, name)| name)
}

pub struct ChestWindow {
    pub window: Window,
    pub bubble: Window,
    pub kind: ChestKind,
    pub storages: Storages,
    pub coins: i32,
    pub locked: bool,
    pub auto_locked: bool,
    pub capacity: String,
    pub withdraw: String,
    pub search: String,
    query: String,
    template: Node,
    margins: (i32, i32),
    furni_size: Option<(i32, i32)>,
    icons: Vec<Icon>,
    hovered: Option<u32>,
    images: FurniImages,
    preview: Vec<Quad>,
    grid_dirty: bool,
    rules: Vec<(&'static str, RichText)>,
    rules_text: DrawList,
    pub activate: bool,
}

pub struct Look<'a> {
    pub ui: &'a UiContent,
    pub gamedata: &'a Gamedata,
    pub stuff: ChestStuff<'a>,
    pub rights: Rights,
    pub class: &'a str,
    pub starter: bool,
}

impl Look<'_> {
    fn text(&self, key: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_default()
    }

    pub fn max_capacity(&self, kind: ChestKind) -> i32 {
        let capacity = Capacity::of(&self.gamedata.variables, kind);
        if self.starter { capacity.starter } else { capacity.at(self.stuff.level()) }
    }
}

fn class_of(furnidata: &Furnidata, storage: &ChestStorage) -> Option<String> {
    let item = &storage.item_type;
    item_class(furnidata, item.is_wall_item, item.type_id, &item.legacy_poster_id)
}

impl ChestWindow {
    pub fn new(layouts: &ChestLayouts) -> Option<Self> {
        let mut root = layouts.window.root.clone();
        let mut bubble = Window::new(root.take("lock_info_bubble")?).in_context(Context::Popups);
        bubble.visible = false;
        let height = |name: &str| root.find(name).map_or(0, |n| n.rect.h);
        let margins = (root.rect.w - root.find(CONTENTS)?.rect.w, root.rect.h - height(LIST));
        let mut furni = layouts.furni.root.clone();
        let template = furni.find_mut(GRID)?.find_tag_mut(ITEM_GRID)?.take(TEMPLATE)?;
        Some(Self {
            window: Window::new(root),
            bubble,
            kind: ChestKind::Furni,
            storages: Storages::default(),
            coins: 0,
            locked: false,
            auto_locked: false,
            capacity: String::new(),
            withdraw: "1".into(),
            search: String::new(),
            query: String::new(),
            template,
            margins,
            furni_size: None,
            icons: Vec::new(),
            hovered: None,
            images: FurniImages::default(),
            preview: Vec::new(),
            grid_dirty: true,
            rules: Vec::new(),
            rules_text: DrawList::default(),
            activate: true,
        })
    }

    pub fn set_kind(&mut self, layouts: &ChestLayouts, kind: ChestKind) {
        self.kind = kind;
        self.activate = true;
        let layout = match kind {
            ChestKind::Furni => &layouts.furni,
            ChestKind::Coins => &layouts.coins,
        };
        let mut view = layout.root.clone();
        if let Some(grid) = view.find_mut(GRID).and_then(|g| g.find_tag_mut(ITEM_GRID)) {
            grid.children.clear();
        }
        let resizable = kind == ChestKind::Furni;
        let (w, h) = self.furni_size.filter(|_| resizable).unwrap_or((view.rect.w, view.rect.h));
        self.window.set_scalable(resizable);
        let root = &mut self.window.root;
        let height = root.rect.h;
        if let Some(contents) = root.find_mut(CONTENTS) {
            contents.children.clear();
        }
        root.resize(w + self.margins.0, height);
        if resizable {
            view.resize(w, h);
            view.params |= H_STRETCH | V_STRETCH;
        }
        if let Some(contents) = root.find_mut(CONTENTS) {
            contents.rect.h = h;
            contents.children = vec![view];
        }
        self.search.clear();
        self.query.clear();
        self.withdraw = "1".into();
        self.icons.clear();
        self.grid_dirty = true;
    }

    fn header_and_footer(&self) -> i32 {
        ["header", "footer"].iter().filter_map(|n| self.window.root.find(n)).map(|n| n.rect.h).sum()
    }

    pub fn follow_resize(&mut self) {
        if self.window.take_resize().is_none() {
            return;
        }
        let height = self.window.root.rect.h - self.margins.1 - self.header_and_footer();
        if let Some(contents) = self.window.node_mut(CONTENTS).filter(|c| c.rect.h != height) {
            let width = contents.rect.w;
            contents.resize(width, height);
        }
        self.furni_size = self.window.root.find(CONTENTS).map(|c| (c.rect.w, c.rect.h));
        self.window.arrange();
    }

    fn fit(&mut self, look: &Look, text: &mut TextCache) {
        autosize(&mut self.window, look.ui, text);
        let height = self.window.root.find(LIST).map_or(0, |n| n.rect.h) + self.margins.1;
        let width = self.window.root.rect.w;
        self.window.root.resize(width, height);
        self.window.arrange();
    }

    pub fn load_options(&mut self, stuff: ChestStuff) {
        self.locked = stuff.not_off(data::LOCKED);
        self.auto_locked = stuff.not_off(data::AUTO_LOCK);
        self.capacity = stuff.text(data::CAPACITY).to_string();
    }

    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    fn count(&self) -> i32 {
        match self.kind {
            ChestKind::Furni => self.storages.count() as i32,
            ChestKind::Coins => self.coins.max(0),
        }
    }

    pub fn can_withdraw(&self, rights: Rights) -> bool {
        !self.is_empty() && rights.can_edit() && (!self.locked || rights.owner)
    }

    fn disable(&mut self, name: &str, disabled: bool) {
        if let Some(node) = self.window.node_mut(name) {
            disable_choices(node, disabled);
        }
    }

    pub fn refresh(&mut self, look: &Look, text: &mut TextCache) {
        let (stuff, rights) = (look.stuff, look.rights);
        let (read, wired) = (rights.can_read(), stuff.on(data::WIRED_ENABLED));
        for name in READERS_ONLY {
            self.window.show(name, read);
        }
        for name in WIRED_ONLY {
            self.window.show(name, read && wired);
        }
        self.window.show("item_count_text", read && !wired);
        self.window.show("item_count_text_bottom", !read);
        if let Some(button) = self.window.node_mut("start_deposit_btn") {
            button.set_caption(&look.text(if read { "wiredchests.start_deposit" } else { "wiredchests.donate" }));
        }
        let (count, total) = (self.count().to_string(), stuff.number(data::CAPACITY).to_string());
        for (node, key) in [("item_count_text", "wiredchests.space_used2"), ("item_count_text_bottom", "wiredchests.space_used")] {
            self.window.caption(node, fill(&fill(&look.text(key), "count", &count), "total", &total));
        }
        self.window.caption(
            "max_capacity_txt",
            fill(&look.text("wiredchests.max_capacity"), "max_capacity", &look.max_capacity(self.kind).to_string()),
        );
        let name = stuff.text(data::NAME);
        self.window.root.set_caption(&if name.is_empty() { look.text(self.kind.title()) } else { name.to_string() });
        let description = stuff.text(data::DESCRIPTION);
        let description = if description.is_empty() { look.text("wiredchests.description_placeholder") } else { description.to_string() };
        self.window.caption("desc", description);
        self.window.select(LOCK, self.locked);
        self.window.select(AUTO_LOCK, self.auto_locked);
        let owner = rights.owner;
        self.disable(LOCK, !owner && (!rights.room_owner || self.locked));
        self.disable(AUTO_LOCK, !owner);
        self.disable("capacity_input_border", !owner);
        self.disable("withdraw_all_btn", !self.can_withdraw(rights));
        let donations = stuff.on(data::EVERYONE_CAN_DONATE);
        self.disable("start_deposit_btn", !donations && (!rights.can_edit() || (self.locked && !owner)));
        self.disable("view_logs_btn", !read);
        self.disable("settings_button", !owner);
        self.disable("notification_settings_button", !owner);
        self.disable("upgrade_capacity_btn", look.starter || !owner);
        let tip = match (look.starter, owner) {
            (true, _) => look.text("wiredchests.upgrade.result.error.10"),
            (false, true) => String::new(),
            (false, false) => look.text("wiredchests.upgrade.error.reason.not_owner"),
        };
        if let Some(region) = self.window.node_mut("upgrade_capacity_region") {
            region.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tip.into());
        }
        match self.kind {
            ChestKind::Furni => self.refresh_furni(look),
            ChestKind::Coins => self.refresh_coins(look),
        }
        self.fit(look, text);
        if self.kind == ChestKind::Coins {
            self.center_balance();
        }
    }

    fn refresh_coins(&mut self, look: &Look) {
        self.disable("withdraw_btn", !self.can_withdraw(look.rights));
        self.window.caption("coins_amount_txt", self.coins.to_string());
        let theme = if look.class == DARK_COINS { "dark" } else { "light" };
        let image = format!("wired_chests_images_{theme}_coins_chest_balance_{}", balance(self.coins));
        if let Some(background) = self.window.node_mut("bg_img") {
            background.vars.insert("asset_uri".into(), image.into());
        }
    }

    fn center_balance(&mut self) {
        let Some(parent) = self.window.root.find("balance_cont").map(|n| n.rect.w) else { return };
        if let Some(list) = self.window.node_mut("balance_container") {
            list.rect.x = parent / 2 - list.rect.w / 2;
        }
    }

    fn refresh_search(&mut self) {
        let wanted = self.storages.groups().len() >= SEARCH_MIN_GROUPS;
        let shown = self.window.root.find("search_border").is_some_and(|n| n.visible);
        if shown != wanted {
            self.window.show("search_border", wanted);
            self.window.show("clear_search_button", false);
            self.search.clear();
            self.query.clear();
            let offset = if wanted { SEARCH_OFFSET } else { -SEARCH_OFFSET };
            if let Some(grid) = self.window.node_mut(GRID) {
                grid.rect.y += offset;
                let (w, h) = (grid.rect.w, grid.rect.h - offset);
                grid.resize(w, h);
            }
        }
        self.window.show("search_placeholder", self.search.is_empty());
    }

    pub fn apply_search(&mut self) {
        self.query.clone_from(&self.search);
        self.grid_dirty = true;
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
        self.apply_search();
    }

    pub fn contents_changed(&mut self) {
        self.grid_dirty = true;
    }

    pub fn show_field(&mut self, field: &str, focused: bool) {
        let value = match field {
            CAPACITY_INPUT => &self.capacity,
            WITHDRAW_INPUT => &self.withdraw,
            _ => &self.search,
        };
        if let Some(input) = self.window.root.find_mut(field) {
            input.caption.clone_from(value);
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
    }

    fn preview_look(&self, furnidata: &Furnidata) -> Option<(String, u16)> {
        let class = class_of(furnidata, self.storages.selected()?.sample())?;
        let color = color_index(&class);
        Some((class, color))
    }

    pub fn images(&mut self, gamedata: &Gamedata, assets: &mut AssetStore) {
        self.preview.clear();
        if self.kind != ChestKind::Furni {
            return;
        }
        if let (Some((class, color)), Some(rect)) = (self.preview_look(&gamedata.furnidata), self.window.rect_of(PREVIEW)) {
            let look = FurniLook { class: &class, state: 0, color };
            self.images.preview(assets, gamedata, look, [(rect.w / 2) as f32, (rect.h / 2) as f32], &mut self.preview);
        }
        for icon in &mut self.icons {
            if !icon.quads.is_empty() {
                continue;
            }
            let Some(group) = self.storages.groups().iter().find(|g| g.key == icon.key) else { continue };
            let Some(class) = class_of(&gamedata.furnidata, group.sample()) else { continue };
            self.images.icon(assets, gamedata, &class, color_index(&class), ICON_CENTER, &mut icon.quads);
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame) {
        let Self { window, bubble, preview, icons, rules, rules_text, .. } = self;
        if bubble.visible {
            rules_text.clear();
            for (area, rule) in rules.iter().filter_map(|(name, rule)| bubble.rect_of(name).map(|area| (area, rule))) {
                rule.draw(&mut state.text, rules_text, area.x, area.y);
            }
        }
        let mut slots: Vec<(&str, &[Quad])> = vec![(PREVIEW, preview.as_slice())];
        slots.extend(icons.iter().map(|icon| (icon.slot.as_str(), icon.quads.as_slice())));
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        painter.window(window, &mut state.ui);
        if bubble.visible {
            painter.with_content(&rules_text.quads).window(bubble, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pile_of_coins_follows_the_balance() {
        assert_eq!([0, 1, 19, 20, 99, 100, 5000].map(balance), ["zero", "low", "low", "medium", "medium", "high", "high"]);
    }
}
