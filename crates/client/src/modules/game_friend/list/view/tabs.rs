use ui::layout::Node;

use super::super::model::{Requests, TabId};
use super::colors::{tab_background, tab_text_color};
use super::nodes::{HEADER_ARROW_DOWN, HEADER_ARROW_RIGHT, place_arrow, prepare_bitmap, refresh_button, set_enabled, set_text_color};
use super::rows::{friend_rows, request_rows, search_rows};
use super::{Face, Field, ITEMLIST_TAG, Input, LIST, LIST_MARGIN, Measure, SCROLLBAR_WIDTH, SCROLLER_INSET, sync_scroller};
use crate::content::FriendListLayouts;

pub(super) const PAGER_ROW: i32 = 15;
pub(super) const PAGELINK_PAD: i32 = 5;

pub(super) fn refresh_header(
    header: &mut Node,
    tab: TabId,
    selected: bool,
    highlighted: bool,
    count: usize,
    width: i32,
    measure: &mut impl Measure,
) -> Option<i32> {
    header.rect.w = width;
    let mut height = None;
    for (name, visible) in [("hdr_hilite", highlighted), (tab.header_picture(), !highlighted)] {
        let size = measure.image_size(&format!("{name}_png"));
        let Some(bitmap) = header.find_mut(name) else { continue };
        bitmap.visible = visible;
        if !visible {
            continue;
        }
        bitmap.vars.insert("asset_uri".into(), format!("{name}_png").into());
        bitmap.rect.w = width;
        if let Some((_, h)) = size {
            bitmap.rect.h = h;
            height = Some(h);
        }
    }
    if let Some(h) = height {
        header.rect.h = h;
    }
    let black = tab == TabId::Friends && !highlighted;
    let mut header_arrow = None;
    for (arrow, visible, offset) in [
        ("arrow_down_black", selected && black, HEADER_ARROW_DOWN),
        ("arrow_right_black", !selected && black, HEADER_ARROW_RIGHT),
        ("arrow_down_white", selected && !black, HEADER_ARROW_DOWN),
        ("arrow_right_white", !selected && !black, HEADER_ARROW_RIGHT),
    ] {
        refresh_button(header, arrow, visible);
        if visible {
            header_arrow = Some((arrow, offset));
        }
    }
    if let Some(caption) = header.find_mut("caption_text") {
        caption.caption = format!("{} ({count})", measure.text(tab.name_key()));
        set_text_color(caption, tab_text_color(highlighted, tab));
    }
    if let Some((arrow, offset)) = header_arrow {
        place_arrow(header, "caption_text", arrow, offset, measure);
    }
    height
}

pub(super) fn tab_content(
    layouts: &FriendListLayouts,
    input: &Input,
    tab: TabId,
    measure: &mut impl Measure,
    faces: &mut Vec<Face>,
) -> Node {
    let mut content = layouts.tab_content.root.clone();
    content.background = true;
    content.color = Some(tab_background(tab));
    let mut footer = match tab {
        TabId::Friends => friends_footer(layouts, input),
        TabId::Requests => requests_footer(layouts, input.requests),
        TabId::Search => search_footer(layouts, input.query),
    };
    footer.name = "tab_footer".into();
    let width = input.tabs.content_width();
    let height = input.tabs.content_height;
    content.resize(width, height.max(0));
    let list_y = content.find("list").map_or(0, |l| l.rect.y);
    let list_height = (height - list_y - footer.rect.h).max(0);
    footer.rect.y = height - footer.rect.h;
    let footer_height = footer.rect.h;
    footer.resize(width, footer_height);
    let rows = match tab {
        TabId::Friends => friend_rows(layouts, input, measure, faces),
        TabId::Requests => request_rows(layouts, input.requests, measure),
        TabId::Search => search_rows(layouts, input, measure, faces),
    };
    let extent: i32 = rows.iter().map(|r| r.rect.h).sum();
    let scrollable = extent > list_height;
    let entry_width = width - LIST_MARGIN - if scrollable { SCROLLBAR_WIDTH } else { 0 };
    if let Some(list) = content.find_mut("list") {
        list.resize(width, list_height);
        if let Some(scroller) = list.find_mut("scroller") {
            scroller.rect.x = width - SCROLLER_INSET;
            let w = scroller.rect.w;
            scroller.resize(w, list_height);
            scroller.visible = scrollable;
        }
        if let Some(items) = list.find_mut(LIST) {
            items.resize(entry_width, list_height);
            items.color = Some(tab_background(tab));
            if !items.has_tag(ITEMLIST_TAG) {
                items.tags.push(ITEMLIST_TAG.into());
            }
            items.scroll = input.scroll.clamp(0, (extent - list_height).max(0));
            items.children = rows
                .into_iter()
                .map(|mut r| {
                    let h = r.rect.h;
                    r.resize(entry_width, h);
                    r
                })
                .collect();
        }
    }
    sync_scroller(&mut content, extent, list_height, input.scroll.clamp(0, (extent - list_height).max(0)));
    content.children.push(footer);
    content
}

fn friends_footer(layouts: &FriendListLayouts, input: &Input) -> Node {
    let mut footer = layouts.friends_footer.root.clone();
    for name in ["open_minimail", "open_homepage", "room_invite", "search", "remove_friend"] {
        if let Some(icon) = footer.find_mut(&format!("button_{name}")).and_then(|b| b.find_mut("icon")) {
            prepare_bitmap(icon, name);
        }
    }
    let selected = input.friends.selected().len();
    set_enabled(&mut footer, "button_open_minimail", input.options.embedded_minimail || selected == 1);
    set_enabled(&mut footer, "button_open_homepage", selected == 1);
    set_enabled(&mut footer, "button_room_invite", selected > 0);
    set_enabled(&mut footer, "button_remove_friend", selected > 0);
    let filter_open = input.filter_field.is_some();
    if let Some(b) = footer.find_mut("button_search") {
        b.visible = !filter_open;
    }
    if let Some(clear) = footer.find_mut("clear_input_region") {
        clear.visible = filter_open;
    }
    if let Some(field) = footer.find_mut("friend_search") {
        field.visible = filter_open;
        if let Some(filter) = input.filter_field {
            field.caption = filter.text.clone();
            field.vars.insert("caret".into(), if filter.focused { "true" } else { "false" }.into());
        }
    }
    footer
}

fn requests_footer(layouts: &FriendListLayouts, requests: &Requests) -> Node {
    let mut footer = layouts.requests_footer.root.clone();
    let open = requests.open_count() > 0;
    set_enabled(&mut footer, "accept_all_but", open);
    set_enabled(&mut footer, "reject_all_but", open);
    footer
}

fn search_footer(layouts: &FriendListLayouts, query: &Field) -> Node {
    let mut footer = layouts.search_footer.root.clone();
    refresh_button(&mut footer, "search", true);
    if let Some(field) = footer.find_mut("search_str") {
        field.caption = query.text.clone();
        field.vars.insert("caret".into(), if query.focused { "true" } else { "false" }.into());
    }
    footer
}
