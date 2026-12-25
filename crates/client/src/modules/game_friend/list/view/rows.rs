use avatar::figure::parse_figure;
use proto::messages::Friend;
use ui::layout::Node;

use super::super::model::{Category, FriendEntry, OFFLINE, ONLINE, PAGE_SIZE, Request, RequestState, Requests, TabId};
use super::colors::{FRIEND_TEXT, SELECTED_BG, row_shading};
use super::nodes::{
    CATEGORY_ARROW_DOWN, CATEGORY_ARROW_RIGHT, hide_children, lowest_point, place_arrow, refresh_button, set_eye, set_text_color, show,
};
use super::tabs::{PAGELINK_PAD, PAGER_ROW};
use super::{Face, INFO, Input, Measure, Options, Portrait};
use crate::content::FriendListLayouts;
use crate::content::localization::Params;

const ROW_HEIGHT: i32 = 20;
const SELECT_ALL_MIN: usize = 5;
const REQUEST_STATE: &str = "request_state";

fn relationship_asset(status: i16) -> &'static str {
    match status {
        1 => "relationship_status_heart",
        2 => "relationship_status_smile",
        3 => "relationship_status_bobba",
        _ => "relationship_status_none",
    }
}

pub const RELATIONSHIP_REGION: &str = "relationship_status";

pub fn friend_row_name(id: i32) -> String {
    format!("friend_{id}")
}

pub fn face_slot(id: i32) -> String {
    format!("face_{id}")
}

pub(super) fn friend_rows(layouts: &FriendListLayouts, input: &Input, measure: &mut impl Measure, faces: &mut Vec<Face>) -> Vec<Node> {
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

pub(super) fn request_rows(layouts: &FriendListLayouts, requests: &Requests, measure: &impl Measure) -> Vec<Node> {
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
            if let Some(text) = show(&mut row, INFO, true) {
                text.caption = measure.text(key);
            }
        }
    }
    if let Some(text) = row.find_mut(INFO) {
        text.name = REQUEST_STATE.into();
    }
    row
}

pub(super) fn search_rows(layouts: &FriendListLayouts, input: &Input, measure: &mut impl Measure, faces: &mut Vec<Face>) -> Vec<Node> {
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

pub fn row_name(path: &[String]) -> Option<&str> {
    path.iter().rev().map(String::as_str).find(|p| p.starts_with("friend_") || p.starts_with("request_") || p.starts_with("hit_"))
}
