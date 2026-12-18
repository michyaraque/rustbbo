use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::window::Window;

use super::category::{CategoryData, ItemKind};
use super::editor::{Editor, GridContent, Side};
use super::parts::{PartsTab, TAB_BOY, TAB_GIRL, Tab, TabImage};
use super::wardrobe::{collection_colors, collection_text_color};
use crate::layouts::AvatarEditorLayouts;

pub const DEFAULT_LOCATION: (i32, i32) = (100, 30);
const MAIN_CONTENT: &str = "maincontent";
const CONTENT_AREA: &str = "contentArea";
const SIDE: &str = "sideContainer";
const THUMBS: &str = "thumbs";
const PALETTES: [&str; 2] = ["palette0", "palette1"];
const PALETTE_GAP: i32 = 10;
const ITEMGRID: &str = "_ITEMGRID";
const ITEMLIST: &str = "_ITEMLIST";
pub const PREVIEW: &str = "avatarWidget";
const SELECTED_BORDER: &str = "avatar_editor_editor_clr_13x21_3";
const UNSELECTED_BORDER: &str = "avatar_editor_editor_clr_13x21_1";
pub const COLORIZATION: &str = "avatar_editor_editor_clr_13x21_2";
const HOVER_BLEND: f32 = 0.5;
const INACTIVE_SUFFIX: &str = "_off";
pub const PART_PREFIX: &str = "part_";
pub const PART_BITMAP_PREFIX: &str = "part_bitmap_";
pub const COLOR_PREFIXES: [&str; 2] = ["colora_", "colorb_"];
pub const LOOK_PREFIX: &str = "look_";
pub const LOOK_BITMAP_PREFIX: &str = "look_bitmap_";
pub const NFT_PREFIX: &str = "nft_";
pub const NFT_BITMAP_PREFIX: &str = "nft_bitmap_";
pub const SLOT_PREFIX: &str = "slot_";
pub const SLOT_IMAGE_PREFIX: &str = "slot_image_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hovered {
    Part(usize),
    Color(usize, usize),
    SubTab(&'static str),
}

pub struct EditorView {
    pub window: Window,
    thumb: Node,
    swatch: Node,
    outfit: Node,
    slot: Node,
    column: Node,
    wardrobe: Node,
    containers: Vec<(Tab, Node)>,
    shown: Option<Tab>,
    pub hovered: Option<Hovered>,
    tab: Option<PartsTab>,
    content_width: i32,
    grid_shown: Option<GridContent>,
    effect_item: Node,
}

fn items_of(node: &mut Node) -> &mut Node {
    if node.find_tag(ITEMGRID).is_some() {
        return node.find_tag_mut(ITEMGRID).unwrap_or_else(|| unreachable!());
    }
    if node.find_tag(ITEMLIST).is_some() {
        return node.find_tag_mut(ITEMLIST).unwrap_or_else(|| unreachable!());
    }
    node
}

fn take_child(node: &mut Node, name: &str) -> Option<Node> {
    if let Some(i) = node.children.iter().position(|c| &*c.name == name) {
        return Some(node.children.remove(i));
    }
    node.children.iter_mut().find_map(|c| take_child(c, name))
}

fn remove_tab(node: &mut Node, name: &str) -> bool {
    if let Some(index) = node.children.iter().position(|c| &*c.name == name && &*c.kind == "tab_container_button") {
        let width = node.children.remove(index).rect.w;
        for sibling in &mut node.children[index..] {
            sibling.rect.x -= width;
        }
        return true;
    }
    node.children.iter_mut().any(|c| remove_tab(c, name))
}

fn set_asset(node: &mut Node, asset: &str) {
    node.vars.insert("asset_uri".into(), asset.into());
}

fn tab_image(node: &mut Node, name: &str, active: bool) {
    let Some(bitmap) = node.find_mut(name).and_then(|n| n.find_tag_mut("BITMAP")) else { return };
    let Some(base) = bitmap.var("asset_uri").map(|a| a.replace(INACTIVE_SUFFIX, "")) else { return };
    let asset = if active { base } else { format!("{base}{INACTIVE_SUFFIX}") };
    set_asset(bitmap, &asset);
}

impl EditorView {
    pub fn new(layouts: &AvatarEditorLayouts, user_name: &str, hidden: &[Tab]) -> Option<Self> {
        let mut content = layouts.content.root.clone();
        if let Some(tabs) = content.find_mut("mainTabs") {
            for tab in hidden {
                remove_tab(tabs, tab.name());
            }
        }
        let thumb = take_child(&mut content, "thumb_template")?;
        let swatch = take_child(&mut content, "palette_template")?;
        if let Some(name) = content.find_mut("avatar_name") {
            name.caption = user_name.to_string();
        }
        if let Some(change) = content.find_mut("avatar_name_change") {
            change.visible = false;
        }
        let mut containers = Vec::new();
        for tab in Tab::ALL {
            if let Some(area) = content.find_mut(CONTENT_AREA)
                && let Some(container) = take_child(area, &tab.container())
            {
                containers.push((tab, container));
            }
        }
        if let Some(preview) = content.find_mut(PREVIEW) {
            preview.kind = "bitmap".into();
            preview.params &= !PARENT_CONTEXT;
            preview.children.clear();
        }
        let mut wardrobe = layouts.wardrobe.root.clone();
        let mut column = wardrobe.find("slots_column_template")?.clone();
        let slot = take_child(&mut column, "slot_template")?;
        items_of(&mut column).children.clear();
        if let Some(list) = wardrobe.find_mut("slots_columns_list") {
            items_of(list).children.clear();
        }
        let content_width = content.rect.w;
        let mut frame = layouts.frame.root.clone();
        let main = frame.find_mut(MAIN_CONTENT)?;
        main.children = vec![content];
        let mut window = Window::new(frame);
        window.origin = DEFAULT_LOCATION;
        let mut view = Self {
            window,
            thumb,
            swatch,
            outfit: layouts.outfit.root.clone(),
            slot,
            column,
            wardrobe,
            containers,
            shown: None,
            hovered: None,
            tab: None,
            content_width,
            grid_shown: None,
            effect_item: layouts.effect_item.root.clone(),
        };
        view.fit_frame();
        Some(view)
    }

    fn content(&mut self) -> Option<&mut Node> {
        self.window.root.find_mut("avatarEditorContent")
    }

    fn fit_frame(&mut self) {
        let width = self.content_width;
        let Some(main) = self.window.root.find(MAIN_CONTENT) else { return };
        let (dw, dh) = (width - main.rect.w, self.content_height() - main.rect.h);
        let (w, h) = (self.window.root.rect.w + dw, self.window.root.rect.h + dh);
        self.window.root.resize(w, h);
        if let Some(content) = self.content() {
            content.rect.w = width;
        }
    }

    fn content_height(&self) -> i32 {
        self.window.root.find("avatarEditorContent").map_or(0, |c| c.rect.h)
    }

    pub fn sync(&mut self, editor: &Editor, membership_club: bool) {
        self.sync_side(editor);
        self.sync_category(editor);
        for image in editor.images.iter().copied() {
            self.apply_tab_image(image);
        }
        self.sync_grid(editor);
        self.sync_tabs(editor, membership_club);
        self.window.arrange();
    }

    fn apply_tab_image(&mut self, image: TabImage) {
        let tab = image.tab.tab();
        let target = if self.shown == Some(tab) {
            self.window.root.find_mut(&tab.container())
        } else {
            self.containers.iter_mut().find(|(t, _)| *t == tab).map(|(_, n)| n)
        };
        if let Some(target) = target {
            tab_image(target, image.name, image.active);
        }
    }

    fn sync_side(&mut self, editor: &Editor) {
        let wardrobe = (editor.side == Side::Wardrobe).then(|| self.build_wardrobe(editor));
        let width = match &wardrobe {
            Some(node) => node.rect.w,
            None => 1,
        };
        let Some(side) = self.window.root.find_mut(SIDE) else { return };
        let had = !side.children.is_empty();
        side.children = wardrobe.into_iter().collect();
        side.rect.w = width;
        let right = side.rect.x + width;
        let mut content = self.content_width;
        if had && editor.side == Side::Nothing {
            content -= self.wardrobe.rect.w;
        }
        self.content_width = content.max(right);
        self.fit_frame();
    }

    fn build_wardrobe(&self, editor: &Editor) -> Node {
        let mut root = self.wardrobe.clone();
        let mut columns: Vec<Node> = (0..editor.wardrobe.columns()).map(|_| self.column.clone()).collect();
        for (index, slot) in editor.wardrobe.slots.iter().enumerate() {
            let Some(column) = columns.get_mut(index / super::wardrobe::SLOTS_PER_COLUMN) else { continue };
            let mut node = self.slot.clone();
            node.name = format!("{SLOT_PREFIX}{}", slot.id).into();
            if let Some(image) = node.find_mut("image") {
                image.name = format!("{SLOT_IMAGE_PREFIX}{}", slot.id).into();
            }
            if let Some((set, get)) = slot.buttons {
                if let Some(n) = node.find_mut("set_button") {
                    n.visible = set;
                }
                if let Some(n) = node.find_mut("get_button") {
                    n.visible = get;
                }
            }
            items_of(column).children.push(node);
        }
        if let Some(list) = root.find_mut("slots_columns_list") {
            items_of(list).children = columns;
        }
        root.visible = true;
        root
    }

    fn sync_category(&mut self, editor: &Editor) {
        let wanted = editor.current;
        if wanted != self.shown {
            if let Some(old) = self.shown.take()
                && let Some(area) = self.window.root.find_mut(CONTENT_AREA)
                && let Some(node) = take_child(area, &old.container())
                && let Some(slot) = self.containers.iter_mut().find(|(t, _)| *t == old)
            {
                slot.1 = node;
            }
            if let Some(tab) = wanted
                && let Some((_, node)) = self.containers.iter().find(|(t, _)| *t == tab)
            {
                let mut node = node.clone();
                node.visible = true;
                if let Some(area) = self.window.root.find_mut(CONTENT_AREA) {
                    area.children = vec![node];
                }
                self.shown = Some(tab);
            }
        }
        self.tab = wanted.and_then(Tab::parts);
        if let Some(PartsTab::Generic) = self.tab
            && let Some(container) = self.window.root.find_mut(&Tab::Generic.container())
        {
            tab_image(container, TAB_BOY, editor.gender == super::figure::Gender::Male);
            tab_image(container, TAB_GIRL, editor.gender == super::figure::Gender::Female);
        }
        if let Some(Tab::HotLooks) = self.shown {
            let items = self.outfits(editor.hot_looks.shown.iter().map(|_| None), LOOK_PREFIX, LOOK_BITMAP_PREFIX);
            if let Some(grid) = self.window.root.find_mut(&Tab::HotLooks.container()).and_then(|c| c.find_mut("hotlooks")) {
                items_of(grid).children = items;
            }
        }
        if let Some(Tab::Nfts) = self.shown {
            let colors = editor
                .nfts
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| Some((collection_colors(&item.contract_key), editor.nfts.selected == Some(i))));
            let items = self.outfits(colors, NFT_PREFIX, NFT_BITMAP_PREFIX);
            if let Some(grid) = self.window.root.find_mut(&Tab::Nfts.container()).and_then(|c| c.find_mut("nfts")) {
                items_of(grid).children = items;
            }
        }
    }

    fn outfits(
        &self,
        colors: impl Iterator<Item = Option<(super::wardrobe::OutfitColors, bool)>>,
        prefix: &str,
        bitmap: &str,
    ) -> Vec<Node> {
        colors
            .enumerate()
            .map(|(i, colors)| {
                let mut node = self.outfit.clone();
                node.name = format!("{prefix}{i}").into();
                if let Some(image) = node.find_mut("bitmap") {
                    image.name = format!("{bitmap}{i}").into();
                }
                if let Some((colors, active)) = colors {
                    if let Some(button) = node.find_mut("button") {
                        let argb = if active { colors.active_background } else { colors.background };
                        button.color = Some(argb & 0xFF_FFFF);
                    }
                    if let (Some(gradient), Some((normal, on))) = (node.find_mut("outfit_gradient"), colors.gradient) {
                        gradient.visible = true;
                        gradient.color = Some((if active { on } else { normal }) & 0xFF_FFFF);
                    }
                }
                node
            })
            .collect()
    }

    fn sync_grid(&mut self, editor: &Editor) {
        let grid = editor.grid;
        let data = match grid.content {
            Some(GridContent::Parts(tab, kind)) => editor.parts[tab as usize].category(kind),
            _ => None,
        };
        let parts = match grid.content {
            Some(GridContent::Effects) => super::effects::grid_nodes(&self.effect_item, &editor.effects.grid),
            _ => data.map(|d| self.part_nodes(d)).unwrap_or_default(),
        };
        let swatches = data.map(|d| [self.swatch_nodes(d, 0), self.swatch_nodes(d, 1)]).unwrap_or_default();
        let thumbs_width = self.window.root.find(THUMBS).map_or(0, |t| t.rect.w);
        let moved = self.grid_shown != grid.content;
        self.grid_shown = grid.content;
        let Some(container) = self.window.root.find_mut("grid_container") else { return };
        container.visible = grid.visible;
        if let Some(thumbs) = container.find_mut(THUMBS) {
            if moved {
                thumbs.scroll = 0;
                items_of(thumbs).scroll = 0;
            }
            items_of(thumbs).children = parts;
        }
        let half = (thumbs_width - PALETTE_GAP) / 2;
        let mut left_right = 0;
        for (layer, (name, nodes)) in PALETTES.iter().zip(swatches).enumerate() {
            let Some(palette) = container.find_mut(name) else { continue };
            palette.visible = grid.palettes[layer];
            if layer == 0 {
                let width = if grid.split { half } else { thumbs_width };
                palette.resize(width, palette.rect.h);
                left_right = palette.rect.x + palette.rect.w;
            } else if grid.split {
                palette.resize(half, palette.rect.h);
                palette.rect.x = left_right + PALETTE_GAP;
            }
            items_of(palette).children = nodes;
        }
        for name in ["content_title", "content_notification"] {
            if let Some(n) = container.find_mut(name) {
                n.visible = grid.empty;
            }
        }
        if let Some(params) = self.window.root.find_mut("effectParamsContainer") {
            params.visible = editor.current == Some(Tab::Effects);
        }
    }

    fn part_nodes(&self, data: &CategoryData) -> Vec<Node> {
        data.parts
            .iter()
            .enumerate()
            .map(|(i, part)| {
                let mut node = self.thumb.clone();
                node.name = format!("{PART_PREFIX}{i}").into();
                if let Some(bitmap) = node.find_mut("bitmap") {
                    bitmap.name = format!("{PART_BITMAP_PREFIX}{i}").into();
                }
                let set = part.set.filter(|_| part.kind == ItemKind::Part);
                if let Some(icon) = node.find_tag_mut("CLUB_ICON") {
                    icon.visible = set.is_some_and(|s| s.club > 0);
                }
                if let Some(icon) = node.find_tag_mut("SELLABLE_ICON") {
                    icon.visible = set.is_some_and(|s| s.sellable);
                }
                if let Some(hover) = node.find_tag_mut("BG_COLOR") {
                    hover.visible = part.selected;
                    hover.blend = 1.0;
                }
                node
            })
            .collect()
    }

    fn swatch_nodes(&self, data: &CategoryData, layer: usize) -> Vec<Node> {
        data.palette(layer)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let mut node = self.swatch.clone();
                node.name = format!("{}{i}", COLOR_PREFIXES[layer]).into();
                if let Some(color) = node.find_tag_mut("COLOR_IMAGE") {
                    set_asset(color, COLORIZATION);
                    color.color = Some(item.color.rgb & 0xFF_FFFF);
                }
                if let Some(border) = node.find_tag_mut("BORDER") {
                    set_asset(border, if item.selected { SELECTED_BORDER } else { UNSELECTED_BORDER });
                }
                if let Some(icon) = node.find_tag_mut("CLUB_ICON") {
                    icon.visible = item.color.club > 0;
                }
                node
            })
            .collect()
    }

    fn sync_tabs(&mut self, editor: &Editor, has_session: bool) {
        for tab in Tab::ALL {
            self.window.select(tab.name(), editor.current == Some(tab));
        }
        if has_session {
            self.window.show("wardrobeButtonContainer", editor.side_enabled);
        }
        self.window.enable("wardrobe", !editor.wardrobe_disabled);
        self.window.enable("save", editor.save_enabled);
        self.window.show("collectible_avatar_info", editor.collectible_info);
        if editor.collectible_info
            && let Some(item) = editor.nfts.selected.and_then(|i| editor.nfts.items.get(i))
            && let Some(text) = self.window.root.find_mut("avatar_info_text")
        {
            text.vars.insert("text_color".into(), format!("0x{:06x}", collection_text_color(&item.contract_key) & 0xFF_FFFF).into());
        }
    }

    pub fn set_collectible_text(&mut self, text: String) {
        self.window.caption("avatar_info_text", text);
    }

    pub fn hover(&mut self, hovered: Option<Hovered>, editor: &Editor) {
        if hovered == self.hovered {
            return;
        }
        if let Some(old) = self.hovered.take() {
            self.highlight(old, false, editor);
        }
        if let Some(new) = hovered {
            self.highlight(new, true, editor);
        }
        self.hovered = hovered;
    }

    fn highlight(&mut self, hovered: Hovered, on: bool, editor: &Editor) {
        let data = match editor.grid.content {
            Some(GridContent::Parts(tab, kind)) => editor.parts[tab as usize].category(kind),
            _ => None,
        };
        match hovered {
            Hovered::Part(i) => {
                let selected = match editor.grid.content {
                    Some(GridContent::Effects) => editor.effects.grid.selected == Some(i),
                    _ => data.and_then(|d| d.parts.get(i)).is_some_and(|p| p.selected),
                };
                if let Some(hover) = self.window.root.find_mut(&format!("{PART_PREFIX}{i}")).and_then(|n| n.find_tag_mut("BG_COLOR")) {
                    if !selected {
                        hover.visible = on;
                    }
                    hover.blend = if on && !selected { HOVER_BLEND } else { 1.0 };
                }
            }
            Hovered::Color(layer, i) => {
                let selected = data.and_then(|d| d.palette(layer)).and_then(|p| p.get(i)).is_some_and(|c| c.selected);
                if let Some(border) =
                    self.window.root.find_mut(&format!("{}{i}", COLOR_PREFIXES[layer])).and_then(|n| n.find_tag_mut("BORDER"))
                {
                    set_asset(border, if on || selected { SELECTED_BORDER } else { UNSELECTED_BORDER });
                }
            }
            Hovered::SubTab(name) => {
                let Some(tab) = self.tab else { return };
                let current = editor.parts[tab as usize].current_tab_name;
                let Some(container) = self.window.root.find_mut(&tab.tab().container()) else { return };
                match tab {
                    PartsTab::Generic if !on => {
                        tab_image(container, TAB_BOY, editor.gender == super::figure::Gender::Male);
                        tab_image(container, TAB_GIRL, editor.gender == super::figure::Gender::Female);
                    }
                    _ if on => tab_image(container, name, true),
                    _ if current != Some(name) => tab_image(container, name, false),
                    _ => {}
                }
            }
        }
    }

    pub fn parts_tab(&self) -> Option<PartsTab> {
        self.tab
    }
}
