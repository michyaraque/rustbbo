use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::Friend;
use ui::layout::Node;
use ui::skin::State;

use super::model::{Category, FriendEntry, Friends, OFFLINE, ONLINE, PAGE_SIZE, Request, RequestState, Requests, Search, TabId, Tabs};
use crate::content::FriendListLayouts;
use crate::content::localization::Params;

const SELECTED_BG: u32 = 4290306812 & 0xFF_FFFF;
const FRIEND_TEXT: u32 = 4278190080 & 0xFF_FFFF;
const ROW_HEIGHT: i32 = 20;
const PAGER_ROW: i32 = 15;
const PAGELINK_PAD: i32 = 5;
const SCROLLER_INSET: i32 = 27;
const SCROLLBAR_WIDTH: i32 = 22;
const LIST_MARGIN: i32 = 10;
const FRAME_CHROME: i32 = 30;
const HEADER_ARROW_DOWN: i32 = 12;
const HEADER_ARROW_RIGHT: i32 = 15;
const CATEGORY_ARROW_DOWN: i32 = 6;
const CATEGORY_ARROW_RIGHT: i32 = 9;
const SELECT_ALL_MIN: usize = 5;
const LIST: &str = "list_content";
const ITEMLIST_TAG: &str = "_ITEMLIST";

fn row_shading(tab: TabId, odd: bool) -> u32 {
    let argb: u32 = match (tab, odd) {
        (TabId::Friends | TabId::Requests, true) => 4294967295,
        (TabId::Friends | TabId::Requests, false) => 4293848814,
        (TabId::Search, true) => 4290164406,
        (TabId::Search, false) => 4288651167,
    };
    argb & 0xFF_FFFF
}

fn tab_text_color(highlighted: bool, tab: TabId) -> u32 {
    let argb: u32 = match (highlighted, tab) {
        (true, _) => 4294967295,
        (false, TabId::Friends) => 4278190080,
        (false, TabId::Requests) => 4294375158,
        (false, TabId::Search) => 4293914607,
    };
    argb & 0xFF_FFFF
}

fn tab_background(tab: TabId) -> u32 {
    let argb: u32 = match tab {
        TabId::Friends | TabId::Requests => 4294967295,
        TabId::Search => 4290164406,
    };
    argb & 0xFF_FFFF
}

fn relationship_asset(status: i16) -> &'static str {
    match status {
        1 => "relationship_status_heart",
        2 => "relationship_status_smile",
        3 => "relationship_status_bobba",
        _ => "relationship_status_none",
    }
}

#[derive(Debug, Clone, Default)]
pub struct Field {
    pub text: String,
    pub focused: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub select_all: bool,
    pub relationships: bool,
    pub persisted_messages: bool,
    pub category_management: bool,
    pub embedded_minimail: bool,
}

pub struct Input<'a> {
    pub tabs: &'a Tabs,
    pub friends: &'a mut Friends,
    pub requests: &'a Requests,
    pub search: &'a Search,
    pub filter_field: Option<&'a Field>,
    pub filter: &'a str,
    pub query: &'a Field,
    pub me: i32,
    pub options: Options,
    pub info: &'a str,
    pub scroll: i32,
}

pub enum Portrait {
    Avatar(Vec<FigureEntry>),
    GroupBadge(String),
}

pub struct Face {
    pub slot: String,
    pub portrait: Portrait,
}

impl Portrait {
    fn of(friend: &Friend) -> Self {
        if friend.id < 0 { Self::GroupBadge(friend.figure.clone()) } else { Self::Avatar(parse_figure(&friend.figure)) }
    }
}

pub trait Measure {
    fn text_width(&mut self, node: &Node) -> i32;
    fn image_size(&mut self, asset: &str) -> Option<(i32, i32)>;
    fn text(&self, key: &str) -> String;
}

pub const RELATIONSHIP_REGION: &str = "relationship_status";

pub fn friend_row_name(id: i32) -> String {
    format!("friend_{id}")
}

pub fn face_slot(id: i32) -> String {
    format!("face_{id}")
}

fn hide_children(node: &mut Node) {
    for c in &mut node.children {
        c.visible = false;
    }
}

fn show<'a>(node: &'a mut Node, name: &str, visible: bool) -> Option<&'a mut Node> {
    let child = node.find_mut(name)?;
    child.visible = visible;
    visible.then_some(child)
}

pub(super) fn prepare_bitmap(node: &mut Node, asset: &str) {
    let target = if matches!(&*node.kind, "bitmap" | "static_bitmap") { Some(node) } else { node.find_tag_mut("bitmap") };
    let Some(bitmap) = target else { return };
    bitmap.vars.insert("asset_uri".into(), format!("{asset}_png").into());
    bitmap.vars.insert("fit_size_to_contents".into(), "true".into());
}

fn refresh_button(node: &mut Node, name: &str, visible: bool) {
    if let Some(button) = show(node, name, visible) {
        prepare_bitmap(button, name);
    }
}

fn set_text_color(node: &mut Node, color: u32) {
    node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
}

fn lowest_point(node: &Node) -> i32 {
    node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0)
}

fn place_arrow(node: &mut Node, caption: &str, arrow: &str, offset: i32, measure: &mut impl Measure) {
    let width = node.find(caption).map_or(0, |c| measure.text_width(c));
    if let Some(a) = node.find_mut(arrow).filter(|a| a.visible) {
        a.rect.x = width + offset;
    }
}

fn set_eye(row: &mut Node, over: bool) {
    if let Some(off) = row.find_mut("icon_eye_off") {
        off.visible = !over;
    }
    if let Some(on) = row.find_mut("icon_eye_over") {
        on.visible = over;
    }
}

pub fn hover_eye(root: &mut Node, row: &str, over: bool) {
    if let Some(r) = root.find_mut(row) {
        set_eye(r, over);
    }
}

pub struct Built {
    pub root: Node,
    pub faces: Vec<Face>,
    pub complete: bool,
}

pub fn build(layouts: &FriendListLayouts, input: Input, measure: &mut impl Measure) -> Built {
    let mut root = layouts.window.root.clone();
    let mut faces = Vec::new();
    let mut complete = true;
    let tabs = input.tabs;
    let content_width = tabs.content_width();
    if let Some(button) = root.find_mut("open_edit_ctgs_but") {
        button.visible = input.options.category_management;
        refresh_button(button, "open_edit_ctgs", true);
    }
    if let Some(info) = root.find_mut("info_text") {
        info.caption = input.info.to_string();
    }
    let mut main_height = 0;
    if let Some(main) = root.find_mut("main_content") {
        main.rect.w = content_width;
        let mut y = 1;
        for tab in TabId::ALL {
            let Some(node) = main.find_mut(&format!("flt_{}", tab as i32)) else { continue };
            if tab == TabId::Requests && input.requests.list.is_empty() {
                node.visible = false;
                continue;
            }
            node.visible = true;
            node.rect.w = content_width;
            node.rect.y = y;
            let flags = tabs.flags(tab);
            let count = match tab {
                TabId::Friends => input.friends.count(true),
                TabId::Requests => input.requests.open_count(),
                TabId::Search => input.search.count(),
            };
            let header_height = match node.find_mut("header") {
                Some(header) => {
                    let h = refresh_header(header, tab, flags.selected, flags.highlighted, count, content_width, measure);
                    complete &= h.is_some();
                    h.unwrap_or(header.rect.h)
                }
                None => 0,
            };
            node.children.retain(|c| &*c.name != "tab_content");
            if flags.selected {
                let content = tab_content(layouts, &input, tab, measure, &mut faces);
                node.children.push(content);
            }
            node.rect.h = header_height + if flags.selected { tabs.content_height } else { 0 };
            y += node.rect.h;
        }
        main.rect.h = y + 1;
        let height = main.rect.h;
        if let Some(bg) = main.find_mut("bg") {
            bg.rect.w = content_width;
            bg.rect.h = height;
        }
        main_height = main.rect.y + main.rect.h;
    }
    let content_height = match root.find_tag_mut("_CONTENT").and_then(|c| c.children.iter_mut().find(|n| &*n.name == "footer")) {
        Some(footer) => {
            footer.rect.y = main_height;
            footer.rect.w = tabs.window_width;
            footer.rect.y + footer.rect.h
        }
        None => main_height,
    };
    root.resize(tabs.window_width, content_height + FRAME_CHROME);
    Built { root, faces, complete }
}

fn refresh_header(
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

fn tab_content(layouts: &FriendListLayouts, input: &Input, tab: TabId, measure: &mut impl Measure, faces: &mut Vec<Face>) -> Node {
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

fn sync_scroller(content: &mut Node, extent: i32, visible: i32, scroll: i32) {
    let Some(track) = content.find_mut("scroller").and_then(|s| s.find_mut("slider_track")) else { return };
    let track_h = track.rect.h;
    let Some(bar) = track.find_mut("slider_bar") else { return };
    let (h, y) = if extent <= visible || extent == 0 {
        (track_h, 0)
    } else {
        let h = (track_h * visible / extent).clamp(12, track_h.max(12));
        (h, (track_h - h) * scroll / (extent - visible))
    };
    let w = bar.rect.w;
    bar.rect.y = y;
    bar.resize(w, h);
}

pub fn sync_list_scroller(root: &mut Node) {
    let Some(list) = root.find(LIST) else { return };
    let (extent, visible, scroll) = (list.extent, list.rect.h, list.scroll);
    if let Some(content) = root.find_mut("tab_content") {
        sync_scroller(content, extent, visible, scroll);
    }
}

fn set_enabled(node: &mut Node, name: &str, enabled: bool) {
    if let Some(n) = node.find_mut(name) {
        n.state = if enabled { State::Default } else { State::Disabled };
    }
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

fn friend_rows(layouts: &FriendListLayouts, input: &Input, measure: &mut impl Measure, faces: &mut Vec<Face>) -> Vec<Node> {
    let filter = input.filter.to_string();
    let mut rows = Vec::new();
    let categories: Vec<(bool, usize, usize, std::ops::Range<usize>)> = input
        .friends
        .categories
        .iter()
        .map(|c| {
            let mut c = c.clone();
            let range = c.page_range(&filter);
            (c.open, c.page, c.page_count(&filter), range)
        })
        .collect();
    for (category, (open, page, pages, range)) in input.friends.categories.iter().zip(categories) {
        let odd = rows.len() % 2 == 1;
        rows.push(category_row(layouts, category, &filter, (open, page, pages), odd, input.options, measure));
        if !open {
            continue;
        }
        for entry in category.filtered(&filter).skip(range.start).take(range.len()) {
            let odd = rows.len() % 2 == 1;
            rows.push(friend_row(layouts, entry, odd, input.options));
            if shows_face(&entry.friend) {
                faces.push(Face { slot: face_slot(entry.friend.id), portrait: Portrait::of(&entry.friend) });
            }
        }
    }
    rows
}

fn category_name(measure: &impl Measure, id: i32) -> String {
    measure.text(if id == OFFLINE { "friendlist.friends.offlinecaption" } else { "friendlist.friends" })
}

fn category_row(
    layouts: &FriendListLayouts,
    category: &Category,
    filter: &str,
    (open, page, pages): (bool, usize, usize),
    odd: bool,
    options: Options,
    measure: &mut impl Measure,
) -> Node {
    let mut row = layouts.friend_entry.root.clone();
    hide_children(&mut row);
    row.name = format!("cat_{}", category.id).into();
    row.rect.h = ROW_HEIGHT;
    row.color = Some(row_shading(TabId::Friends, odd));
    let count = category.filtered_count(filter);
    if let Some(caption) = show(&mut row, "caption", true) {
        caption.caption = format!("{} ({count})", category_name(measure, category.id));
    }
    refresh_button(&mut row, "arrow_down_black", open);
    refresh_button(&mut row, "arrow_right_black", !open);
    let (arrow, offset) = if open { ("arrow_down_black", CATEGORY_ARROW_DOWN) } else { ("arrow_right_black", CATEGORY_ARROW_RIGHT) };
    place_arrow(&mut row, "caption", arrow, offset, measure);
    let all_selected = category.friends.iter().all(|f| f.selected);
    if let Some(region) = row.find_mut("select_all_region") {
        region.visible = options.select_all && open && count >= SELECT_ALL_MIN && category.id == ONLINE;
        if region.visible
            && let Some(text) = region.find_mut("select_all_text")
        {
            text.caption = measure.text(if all_selected { "friendlist.unselect_all" } else { "friendlist.select_all" });
        }
    }
    if pages >= 2 && open {
        let color = row_shading(TabId::Friends, odd);
        if let Some(pager) = show(&mut row, "pager", true) {
            let area = pager.rect.w;
            let (mut x, mut y) = (0, 0);
            for index in 0..pages {
                let mut link = layouts.pagelink.root.clone();
                link.name = format!("page_{index}").into();
                link.caption = format!("{}-{}", index * PAGE_SIZE + 1, (index + 1) * PAGE_SIZE);
                link.vars.insert("underline".into(), if index != page { "true" } else { "false" }.into());
                link.color = Some(color);
                link.rect.w = measure.text_width(&link) + PAGELINK_PAD;
                if x > 0 && x + link.rect.w > area {
                    x = 0;
                    y += PAGER_ROW;
                }
                link.rect.x = x;
                link.rect.y = y;
                x += link.rect.w;
                pager.children.push(link);
            }
            pager.rect.h = lowest_point(pager);
        }
    }
    row.rect.h = lowest_point(&row).max(ROW_HEIGHT);
    row
}

fn shows_face(friend: &Friend) -> bool {
    friend.online && !friend.figure.is_empty()
}

fn friend_row(layouts: &FriendListLayouts, entry: &FriendEntry, odd: bool, options: Options) -> Node {
    let friend = &entry.friend;
    let mut row = layouts.friend_entry.root.clone();
    hide_children(&mut row);
    row.name = friend_row_name(friend.id).into();
    row.rect.h = ROW_HEIGHT;
    row.color = Some(if entry.selected { SELECTED_BG } else { row_shading(TabId::Friends, odd) });
    if let Some(name) = show(&mut row, "name", true) {
        name.caption = if friend.real_name.is_empty() { friend.name.clone() } else { format!("{} ({})", friend.name, friend.real_name) };
        set_text_color(name, FRIEND_TEXT);
    }
    let persisted = options.persisted_messages && (friend.persisted_message_user || friend.pocket_user);
    refresh_button(&mut row, "start_chat", friend.online || persisted);
    refresh_button(&mut row, "follow_friend", entry.following_allowed());
    if let Some(region) = row.find_mut(RELATIONSHIP_REGION) {
        region.visible = friend.id > 0 && options.relationships;
        if let Some(status) = region.find_tag_mut("bitmap") {
            status.vars.insert("asset_uri".into(), relationship_asset(friend.relationship_status).into());
        }
    }
    if let Some(face) = row.find_mut("face") {
        face.visible = shows_face(friend);
        face.name = face_slot(friend.id).into();
    }
    show(&mut row, "user_info_region", true);
    set_eye(&mut row, false);
    row
}

fn request_rows(layouts: &FriendListLayouts, requests: &Requests, measure: &impl Measure) -> Vec<Node> {
    requests.list.iter().enumerate().map(|(i, r)| request_row(layouts, r, i % 2 == 1, measure)).collect()
}

fn request_row(layouts: &FriendListLayouts, request: &Request, odd: bool, measure: &impl Measure) -> Node {
    let mut row = layouts.request_entry.root.clone();
    hide_children(&mut row);
    row.name = format!("request_{}", request.id).into();
    let color = row_shading(TabId::Requests, odd);
    row.color = Some(color);
    show(&mut row, "bg_region", true);
    show(&mut row, "user_info_region", true);
    set_eye(&mut row, false);
    if let Some(name) = show(&mut row, "requester_name_text", true) {
        name.caption = request.name.clone();
    }
    let info = match request.state {
        RequestState::Open => None,
        RequestState::Accepted => Some("friendlist.request.accepted"),
        RequestState::Declined => Some("friendlist.request.declined"),
        RequestState::Failed => Some("friendlist.request.failed"),
    };
    match info {
        None => {
            for name in ["accept", "reject"] {
                if let Some(button) = show(&mut row, name, true) {
                    button.color = Some(color);
                }
            }
        }
        Some(key) => {
            if let Some(text) = show(&mut row, "info_text", true) {
                text.caption = measure.text(key);
            }
        }
    }
    row
}

fn search_rows(layouts: &FriendListLayouts, input: &Input, measure: &mut impl Measure, faces: &mut Vec<Face>) -> Vec<Node> {
    let Some(results) = input.search.results.as_ref() else { return Vec::new() };
    let caption = |hits: usize, none: &str, some: &str| {
        if hits == 0 { measure.text(none) } else { measure.text(some).fill_param("cnt", &hits.to_string()) }
    };
    let friends_caption = caption(results.friends.len(), "friendlist.search.nofriendsfound", "friendlist.search.friendscaption");
    let others_caption = caption(results.others.len(), "friendlist.search.noothersfound", "friendlist.search.otherscaption");
    let mut rows = vec![search_row(layouts, SearchRow::Caption(friends_caption, 0), 0)];
    for hit in &results.friends {
        let chat = hit.online || input.options.persisted_messages;
        rows.push(search_row(layouts, SearchRow::Hit { id: hit.id, name: &hit.name, figure: &hit.figure, chat, ask: false }, rows.len()));
    }
    rows.push(search_row(layouts, SearchRow::Caption(others_caption, 1), rows.len()));
    for hit in &results.others {
        let ask = hit.id != input.me && !input.search.sent.contains(&hit.id);
        rows.push(search_row(layouts, SearchRow::Hit { id: hit.id, name: &hit.name, figure: &hit.figure, chat: false, ask }, rows.len()));
    }
    for hit in results.friends.iter().chain(&results.others).filter(|h| !h.figure.is_empty()) {
        faces.push(Face { slot: face_slot(hit.id), portrait: Portrait::Avatar(parse_figure(&hit.figure)) });
    }
    rows
}

enum SearchRow<'a> {
    Caption(String, usize),
    Hit { id: i32, name: &'a str, figure: &'a str, chat: bool, ask: bool },
}

fn search_row(layouts: &FriendListLayouts, kind: SearchRow, index: usize) -> Node {
    let mut row = layouts.search_entry.root.clone();
    row.rect.h = ROW_HEIGHT;
    row.color = Some(row_shading(TabId::Search, index % 2 == 1));
    let (id, name, caption, figure, chat, ask) = match kind {
        SearchRow::Caption(text, n) => {
            row.name = format!("caption_{n}").into();
            (0, None, Some(text), "", false, false)
        }
        SearchRow::Hit { id, name, figure, chat, ask } => {
            row.name = format!("hit_{id}").into();
            (id, Some(name.to_string()), None, figure, chat, ask)
        }
    };
    if let Some(face) = row.find_mut("face") {
        face.visible = !figure.is_empty();
        face.name = face_slot(id).into();
    }
    if let Some(n) = row.find_mut("name") {
        n.visible = name.is_some();
        n.caption = name.unwrap_or_default();
    }
    if let Some(c) = row.find_mut("caption") {
        c.visible = caption.is_some();
        c.caption = caption.unwrap_or_default();
    }
    refresh_button(&mut row, "start_chat", chat);
    refresh_button(&mut row, "ask_for_friend", ask);
    set_eye(&mut row, false);
    if let Some(region) = row.find_mut("user_info_region") {
        region.visible = id > 0;
    }
    row
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Tab(TabId),
    Category(i32),
    SelectAll(i32),
    Page(i32, usize),
    Friend(i32),
    Chat(i32),
    Follow(i32),
    Profile(i32),
    Relationship(i32),
    Minimail,
    Home,
    Invite,
    OpenFilter,
    FilterField,
    ClearFilter,
    Remove,
    Accept(i32),
    Decline(i32),
    AcceptAll,
    DeclineAll,
    SearchField,
    SearchButton,
    AskFriend(i32),
    EditCategories,
}

fn id_after(name: &str, prefix: &str) -> Option<i32> {
    name.strip_prefix(prefix)?.parse().ok()
}

pub fn classify(path: &[String]) -> Option<Click> {
    let last = path.last()?.as_str();
    let row = |prefix: &str| path.iter().rev().find_map(|p| id_after(p, prefix));
    if let Some(tab) = path.iter().find_map(|p| id_after(p, "flt_")).and_then(TabId::from_index)
        && path.iter().any(|p| p == "header")
    {
        return Some(Click::Tab(tab));
    }
    if let Some(page) = path.iter().rev().find_map(|p| id_after(p, "page_")) {
        return row("cat_").map(|c| Click::Page(c, page as usize));
    }
    if let Some(cat) = row("cat_") {
        return Some(if last == "select_all_region" { Click::SelectAll(cat) } else { Click::Category(cat) });
    }
    if let Some(id) = row("friend_") {
        return Some(match last {
            "start_chat" => Click::Chat(id),
            "follow_friend" => Click::Follow(id),
            "user_info_region" => Click::Profile(id),
            RELATIONSHIP_REGION => Click::Relationship(id),
            _ => Click::Friend(id),
        });
    }
    if let Some(id) = row("request_") {
        return Some(match last {
            "accept" => Click::Accept(id),
            "reject" => Click::Decline(id),
            _ => Click::Profile(id),
        });
    }
    if let Some(id) = row("hit_") {
        return Some(match last {
            "start_chat" => Click::Chat(id),
            "ask_for_friend" => Click::AskFriend(id),
            _ => Click::Profile(id),
        });
    }
    Some(match last {
        "header_button_close" => Click::Close,
        "button_open_minimail" => Click::Minimail,
        "button_open_homepage" => Click::Home,
        "button_room_invite" => Click::Invite,
        "button_search" => Click::OpenFilter,
        "friend_search" => Click::FilterField,
        "clear_input_region" => Click::ClearFilter,
        "button_remove_friend" => Click::Remove,
        "accept_all_but" => Click::AcceptAll,
        "reject_all_but" => Click::DeclineAll,
        "search_str" => Click::SearchField,
        "search_but" => Click::SearchButton,
        "open_edit_ctgs_but" => Click::EditCategories,
        _ => return None,
    })
}

pub fn tooltip(path: &[String]) -> Option<String> {
    let last = path.last()?.as_str();
    if let Some(tab) = path.iter().find_map(|p| id_after(p, "flt_"))
        && path.iter().any(|p| p == "header")
    {
        return Some(format!("${{friendlist.tip.tab.{tab}}}"));
    }
    let key = match last {
        "start_chat" => "friendlist.tip.im",
        "follow_friend" => "friendlist.tip.follow",
        RELATIONSHIP_REGION => "friendlist.tip.relationship",
        "user_info_region" | "bg_region" => "infostand.profile.link.tooltip",
        "button_open_minimail" => "friendlist.tip.compose",
        "button_open_homepage" => "friendlist.tip.home",
        "button_room_invite" => "friendlist.tip.invite",
        "button_search" | "friend_search" | "search_but" => "friendlist.tip.search",
        "button_remove_friend" => "friendlist.tip.remove",
        "accept" => "friendlist.tip.accept",
        "reject" => "friendlist.tip.decline",
        "accept_all_but" => "friendlist.tip.acceptall",
        "reject_all_but" => "friendlist.tip.declineall",
        "ask_for_friend" => "friendlist.tip.addfriend",
        "search_str" => "friendlist.tip.searchstr",
        "open_edit_ctgs_but" => "friendlist.tip.preferences",
        _ => return None,
    };
    Some(format!("${{{key}}}"))
}

pub fn row_name(path: &[String]) -> Option<&str> {
    path.iter().rev().map(String::as_str).find(|p| p.starts_with("friend_") || p.starts_with("request_") || p.starts_with("hit_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_rows_and_buttons() {
        assert_eq!(classify(&path(&["w", "main_content", "flt_3", "header", "hdr_search"])), Some(Click::Tab(TabId::Search)));
        assert_eq!(classify(&path(&["w", "flt_1", "tab_content", "list_content", "friend_7", "start_chat"])), Some(Click::Chat(7)));
        assert_eq!(classify(&path(&["w", "flt_1", "tab_content", "list_content", "friend_7"])), Some(Click::Friend(7)));
        assert_eq!(classify(&path(&["w", "list_content", "cat_-1"])), Some(Click::Category(-1)));
        assert_eq!(classify(&path(&["w", "list_content", "cat_0", "pager", "page_2"])), Some(Click::Page(0, 2)));
        assert_eq!(classify(&path(&["w", "list_content", "request_4", "reject"])), Some(Click::Decline(4)));
        assert_eq!(classify(&path(&["w", "list_content", "hit_9", "ask_for_friend"])), Some(Click::AskFriend(9)));
        assert_eq!(classify(&path(&["w", "tab_footer", "border", "button_remove_friend"])), Some(Click::Remove));
        assert_eq!(classify(&path(&["w", "titlebar", "header_button_close"])), Some(Click::Close));
    }

    #[test]
    fn colors_come_from_the_look_and_feel() {
        assert_eq!(SELECTED_BG, 0xB8_E2_FC);
        assert_eq!(row_shading(TabId::Friends, false), 0xEE_EE_EE);
        assert_eq!(tab_text_color(false, TabId::Requests), 0xF6_F6_F6);
    }
}
