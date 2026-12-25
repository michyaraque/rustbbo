mod clicks;
mod colors;
mod nodes;
mod rows;
mod tabs;

use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::Friend;
use ui::layout::Node;

use self::nodes::refresh_button;
use self::tabs::{refresh_header, tab_content};
use super::model::{Friends, Requests, Search, TabId, Tabs};
use crate::content::FriendListLayouts;

pub use self::clicks::{Click, classify, friend_at, tooltip};
pub use self::nodes::hover_eye;
pub(super) use self::nodes::prepare_bitmap;
pub use self::rows::{RELATIONSHIP_REGION, friend_row_name, row_name};

const SCROLLER_INSET: i32 = 27;
const SCROLLBAR_WIDTH: i32 = 22;
const LIST_MARGIN: i32 = 10;
const FRAME_CHROME: i32 = 30;
const LIST: &str = "list_content";
const ITEMLIST_TAG: &str = "_ITEMLIST";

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

pub struct Built {
    pub root: Node,
    pub faces: Vec<Face>,
    pub complete: bool,
}

pub const INFO: &str = "info_text";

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
    if let Some(info) = root.find_mut(INFO) {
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
