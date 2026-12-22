use ahash::AHashSet;
use avatar::figure::parse_figure;
use proto::messages::GroupMembers;
use render::Quad;
use ui::window::Window;

use super::members::{AVATAR_PREFIX, PAGE_RATE_LIMIT, SEARCH_DELAY};
use super::view::Texts;
use super::{FILTER_FIELD, Groups, LEVEL_ALL, NAME, PAGE_FIELD, members, profile_view, texts};
use crate::host::Ctx;
use crate::imaging::portrait::Faces;
use crate::windows::drop_list;

const MEMBERS_ENABLED: &str = "groupMembers.enabled";
const BLOCKING_ENABLED: &str = "group.blocking.enabled";
const PLACEHOLDER_COLOR: &str = "0x9f9f9f";
const INPUT_COLOR: &str = "0x000000";

#[derive(Default)]
pub(super) struct MemberSearch {
    group_id: i32,
    pub(super) data: Option<GroupMembers>,
    pub(super) filter: String,
    selection: usize,
    pending_page: i32,
    last_request: Option<f64>,
    pub(super) deadline: Option<f64>,
    pub(super) renewing: bool,
    options: &'static [proto::messages::MemberSearch],
    pub(super) cancelling: AHashSet<i32>,
    pub(super) menu: Option<Window>,
    pub(super) page_text: String,
}

impl MemberSearch {
    fn level(&self) -> i32 {
        self.options.get(self.selection).map_or(LEVEL_ALL, |option| option.to_wire())
    }

    pub(super) fn renew_later(&mut self, now: f64) {
        if self.deadline.is_none() || self.renewing {
            self.renewing = true;
            self.deadline = Some(now + SEARCH_DELAY);
        }
    }
}

#[derive(Default)]
pub(super) struct MemberFace {
    pub(super) slot: String,
    figure: Vec<avatar::figure::FigureEntry>,
    pub(super) quads: Vec<Quad>,
    size: (i32, i32),
    parts: usize,
}

impl Groups {
    pub(super) fn open_members(&mut self, ctx: &mut Ctx, group_id: i32, level: i32) {
        if !texts(ctx).is_some_and(|t| t.flag(MEMBERS_ENABLED)) {
            return;
        }
        if self.members.visible() && self.search.group_id == group_id {
            self.close_members(ctx);
            return;
        }
        self.search.filter.clear();
        self.search.group_id = group_id;
        ctx.send("GetGuildMembers", |w| {
            w.int(group_id).int(0).str("").int(level);
        });
    }

    pub(super) fn close_members(&mut self, ctx: &mut Ctx) {
        self.search.group_id = 0;
        self.search.menu = None;
        self.members.close();
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    pub(super) fn on_members(&mut self, ctx: &mut Ctx, data: GroupMembers) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        members::set_loading(self.members.window.get_or_insert_with(|| members::build(&boot.content.ui.groups)), false);
        let renewed = std::mem::take(&mut self.search.renewing)
            && data.lists_invitations()
            && self.search.data.as_ref().is_some_and(|known| known.group_id == data.group_id && known.name_filter == data.name_filter);
        self.search.data = Some(data);
        self.refresh_members(ctx);
        if let Some(w) = self.members.window.as_mut() {
            w.visible = true;
        }
        self.populate_search(ctx);
        if renewed {
            self.search.renew_later(ctx.time());
        }
    }

    fn populate_search(&mut self, ctx: &mut Ctx) {
        let (Some(texts), Some(data), Some(window)) = (texts(ctx), self.search.data.as_ref(), self.members.window.as_mut()) else {
            return;
        };
        self.search.options = members::search_options(data.allowed_to_manage, texts.flag(BLOCKING_ENABLED));
        self.search.selection = members::populate_search_types(window, data, texts.flag(BLOCKING_ENABLED), &texts);
        if self.search.filter != data.name_filter {
            self.search.filter = data.name_filter.clone();
            if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, FILTER_FIELD)) {
                focus.text = data.name_filter.clone();
            }
        }
        self.search.deadline = None;
        window.show("searching_icon", false);
    }

    pub(super) fn refresh_members(&mut self, ctx: &mut Ctx) {
        let (Some(texts), Some(boot)) = (texts(ctx), ctx.state.boot.clone()) else { return };
        let Some(data) = self.search.data.as_ref() else { return };
        let badge = self.images.asset(ctx, &data.badge_code);
        let context = members::Context {
            texts: &texts,
            own_id: ctx.state.me.as_ref().map_or(0, |m| m.id),
            blocking_enabled: texts.flag(BLOCKING_ENABLED),
            badge: badge.as_deref(),
            cancelling: &self.search.cancelling,
        };
        let Some(window) = self.members.window.as_mut() else { return };
        members::fill(window, &boot.content.ui.groups, data, &context);
        crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
        if data.page_index == self.search.pending_page {
            self.search.pending_page = -1;
        }
        self.search.page_text = (data.page_index + 1).to_string();
        self.faces.clear();
    }

    pub(super) fn do_search(&mut self, ctx: &mut Ctx, page: i32) {
        let Some(group_id) = self.search.data.as_ref().map(|d| d.group_id) else { return };
        let now = ctx.time();
        if self.search.last_request.is_some_and(|last| last > now - PAGE_RATE_LIMIT) {
            return;
        }
        self.search.pending_page = page;
        self.search.last_request = Some(now);
        self.search.deadline = None;
        if let Some(w) = self.members.window.as_mut() {
            w.show("searching_icon", true);
            members::set_loading(w, true);
        }
        let (filter, level) = (self.search.filter.clone(), self.search.level());
        ctx.send("GetGuildMembers", |w| {
            w.int(group_id).int(page).str(&filter).int(level);
        });
    }

    pub(super) fn navigate_to_input_page(&mut self, ctx: &mut Ctx) {
        let Some(data) = self.search.data.as_ref() else { return };
        let typed: i32 = self.search.page_text.parse().unwrap_or(0);
        let page = data.limit_page(typed - 1) + 1;
        self.search.page_text = page.to_string();
        self.do_search(ctx, page - 1);
    }

    pub(super) fn open_type_menu(&mut self, ctx: &mut Ctx) {
        let (Some(window), Some(boot)) = (self.members.window.as_ref(), ctx.state.boot.clone()) else { return };
        let (Some(menu), Some(rect)) = (window.root.find("type_drop_menu"), window.rect_of("type_drop_menu")) else { return };
        let desktop = ctx.state.ui.desktop;
        self.search.menu = Some(drop_list(&boot.content.ui, &mut ctx.state.text, menu, rect, Some(self.search.selection), desktop));
    }

    pub(super) fn pick_type(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(popup) = self.search.menu.take() else { return false };
        if let Some(index) = crate::windows::dropdown::picked(&popup, x, y) {
            self.search.selection = index;
            let caption = self
                .members
                .window
                .as_ref()
                .and_then(|w| w.root.find("type_drop_menu"))
                .and_then(|m| m.items.get(index).cloned())
                .unwrap_or_default();
            if let Some(w) = self.members.window.as_mut() {
                w.caption("_DROPLIST_TITLETEXT", caption);
            }
            self.do_search(ctx, 0);
        }
        popup.contains(x, y)
    }

    pub(super) fn refresh_faces(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let (Some(boot), Some(data)) = (state.boot.as_ref(), self.search.data.as_ref()) else { return };
        if !self.members.visible() {
            return;
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let template = boot.content.ui.groups.member_entry.root.find(members::AVATAR_SLOT).map(|n| n.rect);
        if self.faces.len() != data.entries.len() {
            self.faces = data
                .entries
                .iter()
                .enumerate()
                .map(|(i, m)| MemberFace { slot: format!("{AVATAR_PREFIX}{i}"), figure: parse_figure(&m.figure), ..MemberFace::default() })
                .collect();
        }
        for face in &mut self.faces {
            let size = faces.at_origin(&mut self.composer, &face.figure, members::HEAD, &mut face.quads);
            if size == (0, 0) || (size, face.quads.len()) == (face.size, face.parts) {
                continue;
            }
            (face.size, face.parts) = (size, face.quads.len());
            let image = faces.head_image(&mut self.composer, &face.figure, members::HEAD);
            if let (Some(slot), Some(window), Some(image)) = (template, self.members.window.as_mut(), image) {
                profile_view::place_head(window, &face.slot, slot, image);
            }
        }
    }

    pub(super) fn sync_inputs(&mut self, ctx: &Ctx) {
        let Some(window) = self.members.window.as_mut() else { return };
        let Some(texts) = ctx.state.boot.as_ref().map(|b| Texts(b.gamedata.clone())) else { return };
        let focus = ctx.state.focus.as_ref();
        let filter_focused = focus.is_some_and(|f| f.is(NAME, FILTER_FIELD));
        let placeholder = !filter_focused && self.search.filter.is_empty();
        if let Some(input) = window.node_mut("filter_members_input") {
            input.caption = if placeholder { texts.get("group.members.searchinfo") } else { self.search.filter.clone() };
            input.vars.insert("text_color".into(), if placeholder { PLACEHOLDER_COLOR } else { INPUT_COLOR }.into());
            input.vars.insert("caret".into(), if filter_focused { "true" } else { "false" }.into());
        }
        let page_focused = focus.is_some_and(|f| f.is(NAME, PAGE_FIELD));
        if let Some(input) = window.node_mut("pagina_number_input") {
            input.caption = self.search.page_text.clone();
            input.vars.insert("caret".into(), if page_focused { "true" } else { "false" }.into());
        }
    }

    pub(super) fn follow_search(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        let focused = ctx.state.focus.as_ref().filter(|f| f.owner == NAME).map(|f| (f.field, f.text.clone()));
        match focused {
            Some((FILTER_FIELD, text)) if text != self.search.filter => {
                self.search.filter = text;
                self.search.deadline = Some(now + SEARCH_DELAY);
                self.search.renewing = false;
                if let Some(w) = self.members.window.as_mut() {
                    w.show("searching_icon", true);
                }
            }
            Some((PAGE_FIELD, text)) => {
                let digits: String = text.chars().filter(char::is_ascii_digit).collect();
                if let Some(f) = ctx.state.focus.as_mut().filter(|_| digits != text) {
                    f.text = digits.clone();
                }
                self.search.page_text = digits;
            }
            _ => {}
        }
        if self.search.deadline.is_some_and(|d| now >= d) {
            self.search.deadline = None;
            let renewing = std::mem::take(&mut self.search.renewing);
            let page = self.search.data.as_ref().filter(|_| renewing).map_or(0, |data| data.limit_page(data.page_index));
            if self.members.visible() {
                self.do_search(ctx, page);
            }
        }
    }
}
