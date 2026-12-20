use proto::messages::{GroupColor, GroupEditorData};
use ui::layout::Node;

use super::colors::ColorGrid;
use super::editor::BadgeEditor;
use super::layers::{LAYER_COUNT, LayerOptions, grid_part, grid_part_index};
use super::pictures::{PartPicture, Pictures};
use crate::content::layouts::GroupManageLayouts;

pub const LAYER_PREFIX: &str = "badge_layer_";
pub const COLOR_PREFIX: &str = "color_";
pub const PART_PREFIX: &str = "part_";
pub const PART_GRID: &str = "part_select_grid";
const EDIT_LIST: &str = "part_edit_list";
const ASSET: &str = "asset_uri";
const PART_ADD: &str = "badge_part_add";
const PART_EMPTY: &str = "badge_part_empty";
const PART_PICKER: &str = "badge_part_picker";
const COLOR_BACKGROUND: &str = "color_chooser_bg";
const COLOR_FOREGROUND: &str = "color_chooser_fg";
const COLOR_SELECTED: &str = "color_chooser_selected";
const COLOR_ITEM_BACKGROUND: u32 = 0xBEBBA5;
const PART_BACKGROUND: u32 = 0xE9E9E1;
const PART_HOVER: u32 = 0xD8D8C9;
const PICKER_STEP: i32 = 14;

pub fn items_mut(node: &mut Node) -> &mut Vec<Node> {
    match ["_ITEMLIST", "_ITEMGRID"].into_iter().find(|t| node.find_tag(t).is_some()) {
        Some(tag) => &mut node.find_tag_mut(tag).expect("tag found above").children,
        None => &mut node.children,
    }
}

pub fn set_asset(node: &mut Node, asset: Option<&str>) {
    match asset {
        Some(asset) if node.var(ASSET) != Some(asset) => {
            node.vars.insert(ASSET.into(), asset.into());
        }
        None if node.var(ASSET).is_some() => {
            node.vars.remove(ASSET);
        }
        _ => {}
    }
}

fn show(node: &mut Node, name: &str, visible: bool) {
    if let Some(n) = node.find_mut(name) {
        n.visible = visible;
    }
}

pub fn color_items(template: &Node, colors: &[GroupColor]) -> Vec<Node> {
    colors
        .iter()
        .enumerate()
        .map(|(index, color)| {
            let mut item = template.clone();
            item.name = format!("{COLOR_PREFIX}{index}").into();
            item.background = true;
            item.color = Some(COLOR_ITEM_BACKGROUND);
            item.alpha = 255;
            for (name, asset, visible) in
                [("background", COLOR_BACKGROUND, true), ("foreground", COLOR_FOREGROUND, true), ("selected", COLOR_SELECTED, false)]
            {
                if let Some(n) = item.find_mut(name) {
                    n.kind = "static_bitmap".into();
                    set_asset(n, Some(asset));
                    n.visible = visible;
                    if name == "foreground" {
                        n.color = Some(color.color);
                    }
                }
            }
            item
        })
        .collect()
}

pub fn apply_colors(grid: &mut Node, colors: &ColorGrid) {
    for (index, item) in items_mut(grid).iter_mut().enumerate() {
        show(item, "selected", index as i32 == colors.selected);
    }
}

fn layer_row(layouts: &GroupManageLayouts, layer: usize, colors: &[GroupColor]) -> Node {
    let mut row = layouts.badge_layer.root.clone();
    row.name = format!("{LAYER_PREFIX}{layer}").into();
    for (name, asset) in [("part_preview", PART_ADD), ("position_picker", "position_picker"), ("position_grid", "position_grid")] {
        if let Some(n) = row.find_mut(name) {
            n.kind = "static_bitmap".into();
            set_asset(n, Some(asset));
            n.visible = layer != 0 || name == "part_preview";
        }
    }
    if let Some(grid) = row.find_mut("color_selector") {
        *items_mut(grid) = color_items(&layouts.color_item.root, colors);
    }
    row
}

pub fn build(layouts: &GroupManageLayouts, data: &GroupEditorData) -> Node {
    let mut root = layouts.badge_editor.root.clone();
    show(&mut root, "part_select", false);
    if let Some(list) = root.find_mut(EDIT_LIST) {
        let items = items_mut(list);
        for layer in 0..LAYER_COUNT {
            let row = layer_row(layouts, layer, &data.badge_colors);
            if layer == 0 { items.push(row) } else { items.insert(0, row) }
        }
    }
    root
}

pub fn picture(options: &LayerOptions, data: Option<&GroupEditorData>) -> Option<PartPicture> {
    let data = data?;
    let valid_color = usize::try_from(options.color).is_ok_and(|i| i < data.badge_colors.len());
    grid_part(options, data, options.part).filter(|_| valid_color)?;
    PartPicture::of(options)
}

fn part_items(template: &Node, count: usize) -> Vec<Node> {
    (0..count)
        .map(|index| {
            let mut item = template.clone();
            item.name = format!("{PART_PREFIX}{index}").into();
            for name in ["part", "selected"] {
                if let Some(n) = item.find_mut(name) {
                    n.kind = "static_bitmap".into();
                }
            }
            item
        })
        .collect()
}

pub struct Applied<'a> {
    pub data: Option<&'a GroupEditorData>,
    pub part_item: &'a Node,
    pub built: &'a mut u32,
}

fn apply_part_grid(editor: &BadgeEditor, grid: &mut Node, pictures: &mut Pictures, applied: &mut Applied) {
    let state = &editor.grid;
    if *applied.built != state.built {
        *applied.built = state.built;
        *items_mut(grid) = part_items(applied.part_item, state.items);
        grid.scroll = 0;
    }
    let Some(visuals) = state.visuals else { return };
    for (index, item) in items_mut(grid).iter_mut().enumerate() {
        let options = LayerOptions { part: grid_part_index(&visuals, index), ..visuals };
        let asset = match picture(&options, applied.data) {
            Some(p) => Some(pictures.part(p)),
            None if options.part < 0 => Some(PART_EMPTY.to_string()),
            None => None,
        };
        if let Some(n) = item.find_mut("part") {
            set_asset(n, asset.as_deref());
        }
        if let Some(n) = item.find_mut("selected") {
            set_asset(n, Some(PART_PICKER));
            n.visible = state.marker == Some(index);
        }
        if let Some(n) = item.find_mut("background") {
            if state.hovered == Some(index) {
                n.color = Some(PART_HOVER);
            } else if n.color == Some(PART_HOVER) {
                n.color = Some(PART_BACKGROUND);
            }
        }
    }
}

pub fn apply(editor: &BadgeEditor, root: &mut Node, pictures: &mut Pictures, applied: &mut Applied) {
    show(root, "part_edit", !editor.selecting);
    show(root, "part_select", editor.selecting);
    for layer in 0..LAYER_COUNT {
        let options = editor.layers[layer];
        let preview = picture(&options, applied.data).map(|p| pictures.part(p));
        if let Some(row) = root.find_mut(&format!("{LAYER_PREFIX}{layer}")) {
            if let Some(n) = row.find_mut("part_preview") {
                set_asset(n, Some(preview.as_deref().unwrap_or(PART_ADD)));
            }
            if let Some(n) = row.find_mut("position_picker") {
                n.rect.x = options.grid.0 * PICKER_STEP + 1;
                n.rect.y = options.grid.1 * PICKER_STEP + 1;
            }
            if let Some(grid) = row.find_mut("color_selector") {
                apply_colors(grid, &editor.grids[layer]);
            }
        }
        let shown = editor.previews[layer].and_then(|o| picture(&o, applied.data)).map(|p| pictures.part(p));
        if let Some(n) = root.find_mut("guild_badge").and_then(|b| b.find_mut(&format!("layer_{layer}"))) {
            n.kind = "static_bitmap".into();
            n.visible = shown.is_some();
            set_asset(n, shown.as_deref());
        }
    }
    if let Some(grid) = root.find_mut(PART_GRID) {
        apply_part_grid(editor, grid, pictures, applied);
    }
}

pub fn badge_preview(editor: &BadgeEditor, data: Option<&GroupEditorData>, pictures: &mut Pictures) -> String {
    let parts: Vec<PartPicture> = editor.previews.iter().flatten().filter_map(|o| picture(o, data)).collect();
    pictures.stack(parts)
}

pub fn index_after(path: &[String], prefix: &str) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(prefix).and_then(|i| i.parse().ok()))
}
