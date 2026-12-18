use proto::messages::{GuestRoom, NavigatorSetSearchCodeViewMode};

use super::popup::RoomInfoPopup;
use super::thumbnails::ThumbnailSource;
use super::tracking::{search_extra, track};
use super::view::{self, Click};
use super::{NAME, Navigator, RANDOM_ROOM, ROOM_AD_PAGE, ROOM_REPORT_ENABLED, SEARCH_FIELD};
use crate::host::{Ctx, Event, Focus};
use crate::notification::HelpRequest;
use crate::windows::drop_list;

const INFO_REGION: &str = "info_popup_click_region";

impl Navigator {
    fn room(&self, id: i32) -> Option<&GuestRoom> {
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
        let picked = popup.hit(x, y).and_then(|p| p.last().and_then(|n| n.strip_prefix("item_")).and_then(|i| i.parse::<usize>().ok()));
        if let (Some(index), Some(view)) = (picked, self.view.as_mut()) {
            view.set_filter(index, &self.typed);
        }
        popup.contains(x, y)
    }

    pub(super) fn open_filter(&mut self, ctx: &Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_ref(), ctx.state.boot.as_ref()) else { return };
        let (Some(menu), Some(rect)) = (view.window.root.find("filter_type_drop_menu"), view.window.rect_of("filter_type_drop_menu"))
        else {
            return;
        };
        let mut popup = drop_list(&boot.content.ui, menu, view.filter_index);
        popup.origin = (rect.x, rect.y + rect.h);
        popup.arrange();
        self.filter_popup = Some(popup);
    }

    pub(super) fn toggle_info(&mut self, ctx: &mut Ctx, id: i32) {
        if self.room_popup.take().is_some() {
            return;
        }
        let Some(room) = self.room(id).cloned() else { return };
        let (Some(boot), Some(view)) = (ctx.state.boot.clone(), self.view.as_ref()) else { return };
        let own = ctx.state.me.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        let texts = boot.gamedata.clone();
        let report = texts.variables.get(ROOM_REPORT_ENABLED).is_some_and(|v| v == "true" || v == "1");
        let thumbnail = self.room_thumbnails.then(|| ThumbnailSource::new(&texts.variables).popup(&room));
        let mut popup =
            RoomInfoPopup::new(&boot.content.ui, &room, &own, report, thumbnail, |k| texts.texts.get(k).unwrap_or_else(|| k.to_string()));
        let anchor = view.window.rect_at(&[&format!("room_{id}"), INFO_REGION]).map(|r| (r.x + r.w, r.y + r.h / 2));
        popup.show(anchor, &boot.content.ui, ctx.state);
        let position = anchor.map(|(x, y)| (x, y - popup.window.root.rect.h / 2));
        if position != self.popup_position {
            track(ctx, "browse.openroominfo", "Results", &room.name, room.id);
        }
        self.popup_position = position;
        self.room_popup = Some(popup);
        track(ctx, "browse.openroominfo", "Results", &room.name, room.id);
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
            let path = popup.window.hit(x, y).unwrap_or_default();
            if path.iter().any(|n| n == "report_region") {
                let (room_id, name) = (popup.room_id, popup.room_name.clone());
                self.room_popup = None;
                ctx.emit(Event::Help(HelpRequest::ReportRoom { room_id, name }));
            } else if path.iter().any(|n| n == "room_owner_region") {
                let owner = popup.owner_id;
                self.room_popup = None;
                ctx.post(&proto::messages::GetExtendedProfile { user_id: owner, open: true });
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
            Click::Room(id) => {
                ctx.send("GetGuestRoom", |w| {
                    w.int(id).int(0).int(1);
                });
                self.visible = false;
                self.room_popup = None;
                let name = self.room(id).map(|r| r.name.clone()).unwrap_or_default();
                track(ctx, "go", "mainview", &name, id);
            }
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
