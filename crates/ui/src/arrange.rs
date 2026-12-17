use crate::layout::Node;
use crate::param::{
    ALIGN_BOTTOM, ALIGN_CENTER, ALIGN_MIDDLE, ALIGN_RIGHT, EXPAND_TO_CHILDREN, H_CENTER, REFLECT_H, REFLECT_V, RESIZE_TO_CHILDREN,
};
use crate::scrollbar::{self, Range};

const ITEMLIST: &str = "_ITEMLIST";
const RESIZE_ON_ITEM_UPDATE: &str = "resize_on_item_update";
const ITEMGRID: &str = "_ITEMGRID";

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

fn realign(node: &mut Node, old: (i32, i32)) {
    let (dw, dh) = (node.rect.w - old.0, node.rect.h - old.1);
    match node.params & ALIGN_CENTER {
        ALIGN_CENTER => node.rect.x -= dw / 2,
        ALIGN_RIGHT => node.rect.x -= dw,
        _ => {}
    }
    match node.params & ALIGN_MIDDLE {
        ALIGN_MIDDLE => node.rect.y -= dh / 2,
        ALIGN_BOTTOM => node.rect.y -= dh,
        _ => {}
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
        let dw = if child.params & REFLECT_H != 0 { child.rect.w - before.0 } else { 0 };
        let dh = if child.params & REFLECT_V != 0 && child.visible { child.rect.h - before.1 } else { 0 };
        if dw != 0 || dh != 0 {
            node.rect.w += dw;
            node.rect.h += dh;
            for (j, sibling) in node.children.iter_mut().enumerate() {
                if j != i {
                    sibling.follow_parent(dw, dh);
                }
            }
        }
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
            if !viewport {
                node.rect.h = node.extent;
            }
        }
        "itemlist_horizontal" | "tab_selector" => {
            let mut x = 0;
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.x = x;
                x += c.rect.w + spacing;
            }
            if &*node.kind == "itemlist_horizontal" {
                node.rect.w = (x - spacing).max(0);
            }
        }
        "boxsizer" => {
            let pad_x = node.var("padding_horizontal").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let pad_y = node.var("padding_vertical").and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let mut x = pad_x;
            for c in node.children.iter_mut().filter(|c| c.visible) {
                c.rect.x = x;
                c.rect.y = pad_y;
                x += c.rect.w + spacing;
            }
        }
        "itemgrid_vertical" => {
            let (width, top) = (node.rect.w, if viewport(node) { -node.scroll } else { 0 });
            let (mut x, mut y, mut row) = (0, top, 0);
            for c in node.children.iter_mut().filter(|c| c.visible) {
                if x > 0 && x + c.rect.w > width {
                    x = 0;
                    y += row + spacing;
                    row = 0;
                }
                c.rect.x = x;
                c.rect.y = y;
                x += c.rect.w + spacing;
                row = row.max(c.rect.h);
            }
            node.extent = (y + row - top).max(0);
            if !viewport(node) && node.var(RESIZE_ON_ITEM_UPDATE) == Some("true") {
                node.rect.h = node.extent;
            }
        }
        _ => {}
    }
    sync_scrollbars(node);
    let accommodates =
        !matches!(&*node.kind, "itemlist" | "itemlist_vertical" | "itemlist_horizontal" | "tab_selector" | "itemgrid_vertical");
    if accommodates && node.params & EXPAND_TO_CHILDREN != 0 {
        let bottom = node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0);
        let right = node.children.iter().filter(|c| c.visible).map(|c| c.rect.x + c.rect.w).max().unwrap_or(0);
        if node.params & RESIZE_TO_CHILDREN == RESIZE_TO_CHILDREN && right > 0 {
            node.rect.w = right;
            node.rect.h = bottom;
        } else {
            node.rect.h = node.rect.h.max(bottom);
            node.rect.w = node.rect.w.max(right);
        }
    }
    realign(node, old);
}
