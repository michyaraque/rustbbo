use proto::messages::{GetExtendedProfile, GetGroupDetails, GuestRoom, NavigatorSetSearchCodeViewMode};

use super::popup::{PopupClick, PopupOptions, RoomInfoPopup};
use crate::imaging::room_thumbnail::ThumbnailSource;
use super::tracking::{search_extra, track};
use super::view::{self, Click};
use super::{NAME, Navigator, RANDOM_ROOM, ROOM_AD_PAGE, ROOM_REPORT_ENABLED, SEARCH_FIELD};
use crate::host::{Ctx, Event, Focus};
use crate::session::notification::HelpRequest;
use crate::windows::drop_list;

const INFO_REGION: &str = "info_popup_click_region";
const ENTRY_REGION: &str = "go_to_room_region";
const ROW_GROUP_ICON: &str = "grouphome_icon";
const BESIDE_ROW: (i32, i32) = (20, 0);
const BESIDE_TILE: (i32, i32) = (-6, 56);
const ROOM_RANKING_ENABLED: &str = "room.ranking.enabled";
const TAG_SEARCH: &str = "hotel_view";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Anchor {
    Info,
    Entry,
}

impl Navigator {
    pub(super) fn room(&self, id: i32) -> Option<&GuestRoom> {
        self.results.as_ref().and_then(|r| r.blocks.iter().flat_map(|b| &b.rooms).find(|r| r.id == id))
    }

    pub(super) fn set_collapsed(&mut self, ctx: &mut Ctx, index: usize, collapse: bool) {
        let Some(code) = self.results.as_ref().and_then(|r| r.blocks.get(index)).map(|b| b.code.clone()) else { return };
        let composer = if collapse { "NavigatorAddCollapsedCategory" } else { "NavigatorRemoveCollapsedCategory" };
        ctx.send(composer, |w| {
            w.str(&code);
        });
        let filter = self.results.as_ref().map(|r| r.filter.clone()).unwrap_or_default();
        let action = if collapse { "browse.collapsecategory" } else { "browse.uncollapsecategory" };
        track(ctx, action, "Results", &search_extra(&code, &filter), 0);
        self.collapsed.retain(|c| *c != code);
        if collapse {
            self.collapsed.push(code);
        }
        self.replace_block(ctx, index, !collapse);
    }

    pub(super) fn toggle_view(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(block) = self.results.as_mut().and_then(|r| r.blocks.get_mut(index)) else { return };
        block.view = block.view.toggled();
        let message = NavigatorSetSearchCodeViewMode { code: block.code.clone(), mode: block.view };
        ctx.post(&message);
        track(ctx, "browse.toggleviewmode", "ViewMode", "", message.mode.to_wire());
        self.replace_block(ctx, index, true);
    }

    pub(super) fn pick_filter(&mut self, x: i32, y: i32) -> bool {
        let Some(popup) = self.filter_popup.take() else { return false };
        if let (Some(index), Some(view)) = (crate::windows::dropdown::picked(&popup, x, y), self.view.as_mut()) {
            view.set_filter(index, &self.typed);
        }
        popup.contains(x, y)
    }

    pub(super) fn open_filter(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_ref(), ctx.state.boot.clone()) else { return };
        let (Some(menu), Some(rect)) = (view.window.root.find("filter_type_drop_menu"), view.window.rect_of("filter_type_drop_menu"))
        else {
            return;
        };
        let popup = drop_list(&boot.content.ui, &mut ctx.state.text, menu, rect, Some(view.filter_index), ctx.state.ui.desktop);
        self.filter_popup = Some(popup);
    }

    pub(super) fn toggle_info(&mut self, ctx: &mut Ctx, id: i32) {
        if self.room_popup.take().is_some() {
            return;
        }
        self.show_info(ctx, id, Anchor::Info);
    }

    pub(super) fn hover_info(&mut self, ctx: &mut Ctx, path: Option<&[String]>) {
        let hovered = path.and_then(|path| match view::classify(path)? {
            Click::Info(id) => Some((id, Anchor::Info)),
            Click::Room(id) => Some((id, Anchor::Entry)),
            _ => None,
        });
        if std::mem::replace(&mut self.hovered_room, hovered) == hovered || self.room_popup.is_none() {
            return;
        }
        if let Some((id, anchor)) = hovered {
            self.show_info(ctx, id, anchor);
        }
    }

    fn anchor(&self, id: i32, anchor: Anchor) -> Option<(i32, i32)> {
        let window = &self.view.as_ref()?.window;
        let entry = format!("room_{id}");
        let region = match anchor {
            Anchor::Info => INFO_REGION,
            Anchor::Entry => ENTRY_REGION,
        };
        let area = window.rect_at(&[&entry, region])?;
        let (dx, dy) = match anchor {
            Anchor::Info => (0, 0),
            Anchor::Entry if window.root.find(&entry).is_some_and(|node| node.find(ROW_GROUP_ICON).is_some()) => BESIDE_ROW,
            Anchor::Entry => BESIDE_TILE,
        };
        Some((area.x + area.w + dx, area.y + area.h / 2 + dy))
    }

    fn show_info(&mut self, ctx: &mut Ctx, id: i32, anchor: Anchor) {
        let Some(room) = self.room(id).cloned() else { return };
        let (Some(boot), Some(anchor)) = (ctx.state.boot.clone(), self.view.as_ref().map(|_| self.anchor(id, anchor))) else { return };
        let was_open = self.room_popup.is_some();
        let own = ctx.state.me.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        let texts = boot.gamedata.clone();
        let report = texts.variables.get(ROOM_REPORT_ENABLED).is_some_and(|v| v == "true" || v == "1");
        let ranking_enabled = texts.variables.get(ROOM_RANKING_ENABLED).is_some_and(|v| v == "true" || v == "1");
        let thumbnail = self.room_thumbnails.then(|| ThumbnailSource::new(&texts.variables).popup(&room));
        let group_id = room.group.as_ref().map(|group| group.id).filter(|id| *id != 0);
        let group = group_id.and_then(|id| self.groups.marks(id));
        if let Some(group_id) = group_id.filter(|_| group.is_none()) {
            ctx.post(&GetGroupDetails { group_id, open: false });
        }
        let options =
            PopupOptions { own_name: &own, report_enabled: report, ranking_enabled, thumbnail, group, variables: &texts.variables };
        let mut popup = RoomInfoPopup::new(&boot.content.ui, &room, options, |k| texts.texts.get(k).unwrap_or_else(|| k.to_string()));
        popup.refresh(&self.favourites, ctx.state.home_room);
        popup.show(anchor, &boot.content.ui, ctx.state);
        let position = anchor.map(|(x, y)| (x, y - popup.window.root.rect.h / 2));
        if position != self.popup_position && !was_open {
            track(ctx, "browse.openroominfo", "Results", &room.name, room.id);
        }
        self.popup_position = position;
        self.room_popup = Some(popup);
        track(ctx, "browse.openroominfo", "Results", &room.name, room.id);
    }

    pub(super) fn mark_popup(&mut self, ctx: &mut Ctx, group_id: i32) {
        let (Some(popup), Some(boot)) = (self.room_popup.as_mut().filter(|popup| popup.group_id == group_id), ctx.state.boot.clone()) else {
            return;
        };
        if let Some(marks) = self.groups.marks(group_id) {
            popup.mark_group(marks, &boot.gamedata.variables);
            crate::windows::autosize(&mut popup.window, &boot.content.ui, &mut ctx.state.text);
        }
    }

    fn popup_click(&mut self, ctx: &mut Ctx, click: PopupClick) {
        let Some(popup) = self.room_popup.as_mut() else { return };
        let flat = popup.room_id;
        match click {
            PopupClick::Favourite => {
                let favourite = !popup.is_favourite(&self.favourites);
                ctx.send(if favourite { "AddFavouriteRoom" } else { "DeleteFavouriteRoom" }, |w| {
                    w.int(flat);
                });
                popup.set_favourite(favourite);
                return;
            }
            PopupClick::Home => {
                if !popup.is_home(ctx.state.home_room) {
                    ctx.send("UpdateHomeRoom", |w| {
                        w.int(flat);
                    });
                }
                popup.set_home(true);
                return;
            }
            _ => {}
        }
        let Some(popup) = self.room_popup.take() else { return };
        match click {
            PopupClick::Report => ctx.emit(Event::Help(HelpRequest::ReportRoom { room_id: popup.room_id, name: popup.room_name })),
            PopupClick::Owner => ctx.post(&GetExtendedProfile { user_id: popup.owner_id, open: true }),
            PopupClick::Group(group_id) => ctx.post(&GetGroupDetails { group_id, open: true }),
            PopupClick::Tag(tag) => self.search(ctx, TAG_SEARCH, &format!("tag:{tag}")),
            PopupClick::Settings => ctx.emit(Event::EditRoomSettings { flat_id: popup.room_id, group_id: popup.group_id }),
            PopupClick::Favourite | PopupClick::Home => {}
        }
    }

    pub(super) fn press(&mut self, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.pick_filter(x, y) {
            return;
        }
        if let Some(popup) = self.room_popup.as_ref().filter(|p| p.window.accepts(&ctx.state.ui, x, y)) {
            let click = popup.window.hit(x, y).and_then(|path| popup.classify(&path));
            if let Some(click) = click {
                self.popup_click(ctx, click);
            }
            return;
        }
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let Some(click) = view.window.hit(x, y).and_then(|p| view::classify(&p)) else { return };
        match click {
            Click::Close => {
                self.visible = false;
                self.room_popup = None;
            }
            Click::Tab(i) => {
                if let Some(code) = view.tabs.get(i).cloned() {
                    self.search(ctx, &code, "");
                }
            }
            Click::Room(id) => self.go_to(ctx, id, "mainview"),
            Click::Info(id) => self.toggle_info(ctx, id),
            Click::TogglePane => {
                let visible = !view.left_pane_visible();
                view.set_left_pane(visible);
                self.room_popup = None;
            }
            Click::QuickLink(i) => {
                if let Some(saved) = self.saved.get(i).cloned() {
                    self.search(ctx, &saved.code, &saved.filter);
                    track(ctx, "savedsearch.execute", "SavedSearch", &search_extra(&saved.code, &saved.filter), 0);
                }
            }
            Click::RemoveQuickLink(i) => {
                if let Some(id) = self.saved.get(i).map(|s| s.id) {
                    ctx.send("NavigatorDeleteSavedSearch", |w| {
                        w.int(id);
                    });
                    track(ctx, "savedsearch.delete", "SavedSearch", "", 0);
                }
            }
            Click::AddQuickLink(i) => {
                if let Some(code) = self.results.as_ref().and_then(|r| r.blocks.get(i)).map(|b| b.code.clone()) {
                    let filter = self.results.as_ref().map(|r| r.filter.clone()).unwrap_or_default();
                    ctx.send("NavigatorAddSavedSearch", |w| {
                        w.str(&code).str(&filter);
                    });
                    track(ctx, "savedsearch.add", "SavedSearch", &search_extra(&code, &filter), 0);
                    view.set_left_pane(true);
                }
            }
            Click::ToggleView(i) => self.toggle_view(ctx, i),
            Click::Collapse(i) => self.set_collapsed(ctx, i, true),
            Click::Expand(i) => self.set_collapsed(ctx, i, false),
            Click::Toggle(i) => {
                let open = self.results.as_ref().and_then(|r| r.blocks.get(i).map(|b| super::results::is_open(r, b, &self.collapsed)));
                if let Some(open) = open {
                    self.set_collapsed(ctx, i, open);
                }
            }
            Click::ShowMore(i) => {
                if let Some(code) = self.results.as_ref().and_then(|r| r.blocks.get(i)).map(|b| b.code.clone()) {
                    let filter = self.results.as_ref().map(|r| r.filter.clone()).unwrap_or_default();
                    self.search(ctx, &code, &filter);
                    track(ctx, "browse.expandsearch", "Results", &search_extra(&code, &filter), 0);
                }
            }
            Click::Back => self.go_back(ctx),
            Click::SearchField => ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, self.typed.clone())),
            Click::ClearSearch => {
                self.typed.clear();
                ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, ""));
            }
            Click::Refresh => self.search_last(ctx),
            Click::Filter => self.open_filter(ctx),
            Click::CreateRoom => {
                self.room_popup = None;
                self.show_create(ctx);
            }
            Click::RandomRoom => {
                ctx.send("ForwardToSomeRoom", |w| {
                    w.str(RANDOM_ROOM);
                });
                self.room_popup = None;
                self.visible = false;
            }
            Click::PromoteRoom => {
                ctx.emit(Event::OpenCatalogPage(ROOM_AD_PAGE.into()));
                self.room_popup = None;
            }
        }
    }
}
