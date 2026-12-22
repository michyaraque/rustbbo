use crate::layout::Node;
use crate::param::{EXPAND_TO_CHILDREN, H_CENTER, REFLECT_H, REFLECT_V, RESIZE_TO_CHILDREN, V_CENTER};
use crate::scrollbar::{self, Range};
use crate::skin::State;

const ITEMLIST: &str = "_ITEMLIST";
const ITEM_LISTS: [&str; 3] = ["itemlist", "itemlist_vertical", "itemlist_horizontal"];
const RESIZE_ON_ITEM_UPDATE: &str = "resize_on_item_update";
const SCALE_TO_FIT_ITEMS: &str = "scale_to_fit_items";
const ITEMGRID: &str = "_ITEMGRID";
pub const VERTICAL_SPACING: &str = "vertical_spacing";
const SCROLLBAR: &str = "_SCROLLBAR";
const AUTO_HIDE_SCROLL_BAR: &str = "auto_hide_scroll_bar";
const SCROLLABLE_LIST: &str = "scrollable_itemlist_vertical";
const SCROLLABLE_GRID: &str = "scrollable_itemgrid_vertical";

pub(crate) fn viewport(node: &Node) -> bool {
    node.has_tag(ITEMLIST) || node.has_tag(ITEMGRID) || node.scrolled
}

pub(crate) fn bind_scrollbars(node: &mut Node) {
    for i in 0..node.children.len() {
        if scrollbar::is_scrollbar(&node.children[i])
            && let Some(path) = scrollbar::target(node, i)
        {
            scrollbar::at_path_mut(node, &path).scrolled = true;
        }
    }
    node.children.iter_mut().for_each(bind_scrollbars);
}

fn sync_scrollbars(node: &mut Node) {
    for i in 0..node.children.len() {
        if !scrollbar::is_scrollbar(&node.children[i]) {
            continue;
        }
        let Some(path) = scrollbar::target(node, i) else { continue };
        let range = Range::of(scrollbar::at_path(node, &path));
        scrollbar::sync(&mut node.children[i], range);
    }
}

fn auto_hide_scrollbar(node: &mut Node) {
    let list = match &*node.kind {
        SCROLLABLE_LIST => node.children.iter().position(|c| c.has_tag(ITEMLIST)),
        SCROLLABLE_GRID => None,
        _ => return,
    };
    let Some(bar) = node.children.iter().position(|c| c.has_tag(SCROLLBAR)) else { return };
    let enabled = node.children[bar].state != State::Disabled || node.var(AUTO_HIDE_SCROLL_BAR) == Some("false");
    if enabled == node.children[bar].visible {
        return;
    }
    node.children[bar].visible = enabled;
    let Some(list) = list else { return };
    let width = if enabled { node.rect.w - node.children[bar].rect.w } else { node.rect.w };
    let list = &mut node.children[list];
    let height = list.rect.h;
    list.resize(width, height);
    arrange(list);
}

pub(crate) fn recenter(node: &mut Node, index: usize, before: (i32, i32)) {
    let (parent_w, parent_h) = (node.rect.w, node.rect.h);
    let child = &mut node.children[index];
    if child.rect.w != before.0 && child.params & H_CENTER == H_CENTER {
        child.rect.x = child.centered(parent_w, child.rect.w);
    }
    if child.rect.h != before.1 && child.params & V_CENTER == V_CENTER {
        child.rect.y = child.centered(parent_h, child.rect.h);
    }
}

pub(crate) fn reflect(node: &mut Node, index: usize, before: (i32, i32)) {
    if ITEM_LISTS.contains(&&*node.kind) {
        return;
    }
    let child = &node.children[index];
    let dw = if child.params & REFLECT_H != 0 { child.rect.w - before.0 } else { 0 };
    let dh = if child.params & REFLECT_V != 0 && child.visible { child.rect.h - before.1 } else { 0 };
    if dw == 0 && dh == 0 {
        return;
    }
    let old = (node.rect.w, node.rect.h);
    let (node_w, node_h) = (within(old.0 + dw, node.width_limits), within(old.1 + dh, node.height_limits));
    (node.rect.w, node.rect.h) = (node_w, node_h);
    let (dw, dh) = (node_w - old.0, node_h - old.1);
    for (j, sibling) in node.children.iter_mut().enumerate() {
        if j != index {
            sibling.follow_parent(dw, dh, (node_w, node_h));
        }
    }
}

pub(crate) fn within(size: i32, (min, max): (i32, i32)) -> i32 {
    let size = size.max(min);
    if max > 0 { size.min(max) } else { size }
}

fn fits_its_items(node: &Node) -> bool {
    node.params & RESIZE_TO_CHILDREN == RESIZE_TO_CHILDREN && node.var(SCALE_TO_FIT_ITEMS) == Some("true")
}

fn furthest(node: &Node, end: impl Fn(&Node) -> i32) -> i32 {
    node.children.iter().filter(|child| child.visible).map(end).max().unwrap_or(0)
}

fn raise_to_top(node: &mut Node) -> i32 {
    let above = node.children.iter().filter(|child| child.visible).map(|child| -child.rect.y).max().unwrap_or(0).max(0);
    if above > 0 {
        node.rect.y -= above;
        node.children.iter_mut().for_each(|child| child.rect.y += above);
    }
    above
}

pub fn grid_columns(width: i32, cell: i32, spacing: i32) -> usize {
    ((width + 2 * spacing) / (cell + spacing).max(1)).max(1) as usize
}

fn hold_scroll(node: &mut Node) {
    let beyond = node.scroll - Range::of(node).max();
    if beyond > 0 {
        node.scroll -= beyond;
        node.children.iter_mut().filter(|child| child.visible).for_each(|child| child.rect.y += beyond);
    }
}

pub(crate) fn arrange(node: &mut Node) {
    let old = (node.rect.w, node.rect.h);
    let width = node.rect.w;
    for i in 0..node.children.len() {
        let child = &mut node.children[i];
        let before = (child.rect.w, child.rect.h);
        arrange(child);
        if &*child.kind == "label" && child.params & H_CENTER == H_CENTER && child.rect.w > width {
            child.rect.x = 0;
            child.rect.w = width;
        }
        reflect(node, i, before);
    }
    let spacing = node.var("spacing").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    match &*node.kind {
        "itemlist" | "itemlist_vertical" => {
            let viewport = viewport(node);
            let mut y = if viewport { -node.scroll } else { 0 };
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.y = y;
                y += c.rect.h + spacing;
            }
            node.extent = (y - spacing + if viewport { node.scroll } else { 0 }).max(0);
            if viewport {
                hold_scroll(node);
            } else {
                node.rect.h = within(node.extent, node.height_limits);
                if fits_its_items(node) {
                    node.rect.w = within(node.rect.w.max(furthest(node, |child| child.rect.x + child.rect.w)), node.width_limits);
                }
            }
        }
        "itemlist_horizontal" | "tab_selector" => {
            let mut x = 0;
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.x = x;
                x += c.rect.w + spacing;
            }
            let keeps_width = node.background && node.var(RESIZE_ON_ITEM_UPDATE) != Some("true");
            if &*node.kind == "itemlist_horizontal" && !keeps_width {
                node.rect.w = within((x - spacing).max(0), node.width_limits);
            }
            if fits_its_items(node) {
                node.rect.h = within(node.rect.h.max(furthest(node, |child| child.rect.y + child.rect.h)), node.height_limits);
            }
        }
        "boxsizer" => {
            let pad_x = node.var("padding_horizontal").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let pad_y = node.var("padding_vertical").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let vertical = node.var("vertical") == Some("true");
            let (mut x, mut y) = (pad_x, pad_y);
            for c in node.children.iter_mut().filter(|c| c.visible) {
                (c.rect.x, c.rect.y) = (x, y);
                if vertical {
                    y += c.rect.h + spacing;
                } else {
                    x += c.rect.w + spacing;
                }
            }
        }
        "itemgrid_vertical" => {
            let (width, top) = (node.rect.w, if viewport(node) { -node.scroll } else { 0 });
            let row_spacing = node.var(VERTICAL_SPACING).and_then(|s| s.parse::<i32>().ok()).unwrap_or(spacing);
            let (mut x, mut y, mut row) = (0, top, 0);
            for c in node.children.iter_mut().filter(|c| c.visible) {
                if x > 0 && x - spacing + c.rect.w > width {
                    x = 0;
                    y += row + row_spacing;
                    row = 0;
                }
                c.rect.x = x;
                c.rect.y = y;
                x += c.rect.w + spacing;
                row = row.max(c.rect.h);
            }
            node.extent = (y + row - top).max(0);
            if viewport(node) {
                hold_scroll(node);
            } else if node.var(RESIZE_ON_ITEM_UPDATE) == Some("true") {
                node.rect.h = node.extent;
            }
        }
        _ => {}
    }
    sync_scrollbars(node);
    auto_hide_scrollbar(node);
    let accommodates =
        !matches!(&*node.kind, "itemlist" | "itemlist_vertical" | "itemlist_horizontal" | "tab_selector" | "itemgrid_vertical");
    if accommodates && node.params & EXPAND_TO_CHILDREN != 0 {
        let bottom = node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0);
        let right = node.children.iter().filter(|c| c.visible).map(|c| c.rect.x + c.rect.w).max().unwrap_or(0);
        if node.params & RESIZE_TO_CHILDREN == RESIZE_TO_CHILDREN && right > 0 {
            let above = raise_to_top(node);
            node.rect.w = within(right, node.width_limits);
            node.rect.h = within(bottom + above, node.height_limits);
        } else {
            node.rect.h = node.rect.h.max(bottom);
            node.rect.w = node.rect.w.max(right);
        }
    }
    node.realign(old);
}
