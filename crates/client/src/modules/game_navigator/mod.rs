mod create;
mod creating;
mod home;
mod popup;
mod view;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    FlatCategory, NavigatorSettings, SavedSearch, SearchResults, parse_collapsed_categories, parse_flat_categories,
    parse_guest_room_result, parse_navigator_metadata, parse_saved_searches, parse_search_results,
};
use proto::wire::Reader;

use self::create::CreateRoomView;
use self::popup::RoomInfoPopup;
use self::view::{Click, NavigatorView};
use crate::dropdown::DropPopup;
use crate::host::{Client, Ctx, Event, Focus, Frame, ToolbarIcon};
use crate::notification::HelpRequest;
use crate::windows::{WindowPainter, drop_list};
use ui::window::Window;

const ROOM_REPORT_ENABLED: &str = "room.report.enabled";

const NAME: &str = "game_navigator";
const SEARCH_FIELD: &str = "search";
const DEFAULT_CODE: &str = "official_view";
const WHEEL_STEP: i32 = 20;
const RANDOM_ROOM: &str = "random_friending_room";
const ROOM_AD_PAGE: &str = "room_ad";
const CLUB_BUY_DISABLED: &str = "habbo_club_buy_disabled";

#[derive(Default)]
pub struct Navigator {
    entered: bool,
    home_room: i32,
    view: Option<NavigatorView>,
    visible: bool,
    placed: bool,
    contexts: Vec<String>,
    collapsed: Vec<String>,
    last: Option<(String, String)>,
    results: Option<SearchResults>,
    drag: Option<(i32, i32)>,
    filter_popup: Option<Window>,
    room_popup: Option<RoomInfoPopup>,
    saved: Vec<SavedSearch>,
    categories: Vec<FlatCategory>,
    create: Option<CreateRoomView>,
    create_visible: bool,
    create_popup: Option<DropPopup>,
    create_drag: Option<(i32, i32)>,
    create_typing: Option<&'static str>,
}

impl ModuleDef<Client> for Navigator {
    const MANIFEST: Manifest = Manifest::new(NAME).describe("Room navigator window and start room entry").layer(110).packets(&[
        "NavigatorSettings",
        "RoomEntryInfo",
        "RoomForward",
        "NavigatorMetaData",
        "NavigatorSearchResultBlocks",
        "NavigatorCollapsedCategories",
        "NavigatorSavedSearches",
        "GetGuestRoomResult",
        "UserFlatCats",
        "FlatCreated",
    ]);
}

pub fn open_room(ctx: &mut Ctx, room_id: i32) {
    start_session(ctx, room_id);
    ctx.send("OpenFlatConnection", |w| {
        w.int(room_id).str("").int(-1);
    });
}

fn start_session(ctx: &mut Ctx, room_id: i32) {
    log::info!("opening room {room_id}");
    ctx.emit(Event::RoomSessionStarted { room_id });
}

fn text(ctx: &Ctx, key: &str, fallback: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| fallback.to_string())
}

impl Navigator {
    fn search(&mut self, ctx: &mut Ctx, code: &str, filter: &str) {
        ctx.send("NewNavigatorSearch", |w| {
            w.str(code).str(filter);
        });
        self.last = Some((code.to_string(), filter.to_string()));
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        if let Some(id) = self.view.as_ref().filter(|_| self.visible).map(|v| v.window.id())
            && ctx.state.ui.hidden_by_others(id)
        {
            return ctx.state.ui.activate(id);
        }
        self.visible = !self.visible;
        if self.visible {
            let (code, filter) = self.last.clone().unwrap_or_else(|| (DEFAULT_CODE.into(), String::new()));
            self.search(ctx, &code, &filter);
        }
    }

    fn go_home(&mut self, ctx: &mut Ctx) {
        let home = self.home_room;
        if home < 1 {
            return;
        }
        open_room(ctx, home);
        let tracking = ctx.state.boot.as_ref().and_then(|b| home::tracking(&b.gamedata.variables));
        if let Some(t) = tracking {
            ctx.send("EventLog", |w| {
                w.str("Navigation").str(t.category).str(t.action).str(&home.to_string()).int(0);
            });
        }
    }

    fn ensure_view(&mut self, ctx: &mut Ctx) {
        if self.view.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(mut view) = NavigatorView::new(boot.content.ui.navigator.root.clone()) else {
            log::warn!("navigator layout is missing templates");
            return;
        };
        view.set_placeholder(text(ctx, "navigator.filter.input.placeholder", "filter rooms by..."));
        view.set_filter(0, "");
        self.view = Some(view);
        self.refresh_tabs(ctx);
        self.refresh_links(ctx);
    }

    fn refresh_tabs(&mut self, ctx: &mut Ctx) {
        let codes = self.contexts.clone();
        let captions: Vec<String> = codes.iter().map(|c| text(ctx, &format!("navigator.toplevelview.{c}"), c)).collect();
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.clone()) else { return };
        let text = &mut ctx.state.text;
        let widths = view.tab_widths(&captions, |n| crate::windows::text_width(&boot.content.ui, text, n));
        view.set_tabs(
            codes,
            |c| captions[self.contexts.iter().position(|x| x == c).unwrap_or(0)].clone(),
            |t| captions.iter().position(|c| c == t).map_or(0, |i| widths[i]),
        );
    }

    fn render(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(results)) = (self.view.as_mut(), self.results.as_ref()) else { return };
        let texts = ctx.state.boot.as_ref().map(|b| b.gamedata.clone());
        view.show_results(results, &self.collapsed, |b| {
            if b.text.is_empty() {
                texts
                    .as_ref()
                    .and_then(|t| t.texts.get(&format!("navigator.searchcode.title.{}", b.code)))
                    .unwrap_or_else(|| b.code.clone())
            } else {
                b.text.clone()
            }
        });
        if let Some(boot) = ctx.state.boot.clone() {
            crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        }
    }

    fn set_collapsed(&mut self, ctx: &mut Ctx, index: usize, collapse: bool) {
        let Some(code) = self.results.as_ref().and_then(|r| r.blocks.get(index)).map(|b| b.code.clone()) else { return };
        let composer = if collapse { "NavigatorAddCollapsedCategory" } else { "NavigatorRemoveCollapsedCategory" };
        ctx.send(composer, |w| {
            w.str(&code);
        });
        self.collapsed.retain(|c| *c != code);
        if collapse {
            self.collapsed.push(code);
        }
        self.render(ctx);
    }

    fn pick_filter(&mut self, x: i32, y: i32) -> bool {
        let Some(popup) = self.filter_popup.take() else { return false };
        let picked = popup.hit(x, y).and_then(|p| p.last().and_then(|n| n.strip_prefix("item_")).and_then(|i| i.parse::<usize>().ok()));
        if let (Some(index), Some(view)) = (picked, self.view.as_mut()) {
            let text = NavigatorView::parse_filter(&self.last.as_ref().map(|l| l.1.clone()).unwrap_or_default()).1.to_string();
            view.set_filter(index, &text);
        }
        popup.contains(x, y)
    }

    fn open_filter(&mut self, ctx: &Ctx) {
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

    fn refresh_links(&mut self, ctx: &mut Ctx) {
        let captions: Vec<String> = self
            .saved
            .iter()
            .map(|s| {
                let title = match s.code.strip_prefix("category__") {
                    Some(category) => category.to_string(),
                    None => text(ctx, &format!("navigator.searchcode.title.{}", s.code), &s.code),
                };
                if s.filter.is_empty() { title } else { format!("{title} - {}", s.filter) }
            })
            .collect();
        if let Some(view) = self.view.as_mut() {
            view.set_quick_links(&captions);
        }
    }

    fn toggle_info(&mut self, ctx: &mut Ctx, id: i32) {
        if self.room_popup.take().is_some_and(|p| p.room_id == id) {
            return;
        }
        let Some(room) = self.results.as_ref().and_then(|r| r.blocks.iter().flat_map(|b| &b.rooms).find(|r| r.id == id)).cloned() else {
            return;
        };
        let (Some(boot), Some(view)) = (ctx.state.boot.clone(), self.view.as_ref()) else { return };
        let own = ctx.state.me.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        let texts = boot.gamedata.clone();
        let report = texts.variables.get(ROOM_REPORT_ENABLED).is_some_and(|v| v == "true" || v == "1");
        let mut popup = RoomInfoPopup::new(&boot.content.ui, &room, &own, report, |k| texts.texts.get(k).unwrap_or_else(|| k.to_string()));
        let anchor = view.window.rect_of(&format!("room_{id}")).map(|row| (row.x + row.w, row.y + row.h / 2));
        popup.show(anchor, &boot.content.ui, ctx.state);
        self.room_popup = Some(popup);
    }

    fn press(&mut self, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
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
        let current = self.last.clone().unwrap_or_else(|| (DEFAULT_CODE.into(), String::new()));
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
            }
            Click::Info(id) => self.toggle_info(ctx, id),
            Click::TogglePane => {
                let visible = !view.left_pane_visible();
                view.set_left_pane(visible);
            }
            Click::QuickLink(i) => {
                if let Some(saved) = self.saved.get(i).cloned() {
                    self.search(ctx, &saved.code, &saved.filter);
                }
            }
            Click::RemoveQuickLink(i) => {
                if let Some(id) = self.saved.get(i).map(|s| s.id) {
                    ctx.send("NavigatorDeleteSavedSearch", |w| {
                        w.int(id);
                    });
                }
            }
            Click::AddQuickLink(i) => {
                if let Some(code) = self.results.as_ref().and_then(|r| r.blocks.get(i)).map(|b| b.code.clone()) {
                    let filter = self.results.as_ref().map(|r| r.filter.clone()).unwrap_or_default();
                    ctx.send("NavigatorAddSavedSearch", |w| {
                        w.str(&code).str(&filter);
                    });
                    view.set_left_pane(true);
                }
            }
            Click::Collapse(i) => self.set_collapsed(ctx, i, true),
            Click::Expand(i) => self.set_collapsed(ctx, i, false),
            Click::ShowMore(i) => {
                if let Some(code) = self.results.as_ref().and_then(|r| r.blocks.get(i)).map(|b| b.code.clone()) {
                    let filter = self.results.as_ref().map(|r| r.filter.clone()).unwrap_or_default();
                    self.search(ctx, &code, &filter);
                }
            }
            Click::Back => self.search(ctx, &current.0, ""),
            Click::SearchField => {
                let text = NavigatorView::parse_filter(&current.1).1.to_string();
                ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, text));
            }
            Click::ClearSearch => view.set_search_text("", false),
            Click::Refresh => self.search(ctx, &current.0, &current.1),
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

impl Module<Client> for Navigator {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "NavigatorSettings" => {
                let Ok(s) = NavigatorSettings::parse(r) else { return };
                self.home_room = s.home_room;
                if !self.entered {
                    self.entered = true;
                    if s.room_to_enter > 0 {
                        open_room(ctx, s.room_to_enter);
                    }
                }
            }
            "RoomEntryInfo" => {
                if let Ok(id) = r.int() {
                    ctx.send("GetGuestRoom", |w| {
                        w.int(id).int(1).int(0);
                    });
                }
            }
            "RoomForward" => {
                if let Ok(id) = r.int() {
                    open_room(ctx, id);
                }
            }
            "GetGuestRoomResult" => match parse_guest_room_result(r) {
                Ok(result) if !result.enter_room && result.forward && result.opening_connection => start_session(ctx, result.room.id),
                Ok(result) if !result.enter_room && result.forward => open_room(ctx, result.room.id),
                _ => {}
            },
            "UserFlatCats" => self.categories = parse_flat_categories(r).unwrap_or_default(),
            "FlatCreated" => {
                if let Ok(id) = r.int() {
                    self.close_create();
                    open_room(ctx, id);
                }
            }
            "NavigatorMetaData" => {
                if let Ok(contexts) = parse_navigator_metadata(r) {
                    self.contexts = contexts.into_iter().map(|c| c.code).collect();
                    self.refresh_tabs(ctx);
                }
            }
            "NavigatorCollapsedCategories" => self.collapsed = parse_collapsed_categories(r).unwrap_or_default(),
            "NavigatorSavedSearches" => {
                self.saved = parse_saved_searches(r).unwrap_or_default();
                self.refresh_links(ctx);
            }
            "NavigatorSearchResultBlocks" => {
                if let Ok(results) = parse_search_results(r) {
                    self.last = Some((results.code.clone(), results.filter.clone()));
                    self.results = Some(results);
                    self.ensure_view(ctx);
                    self.render(ctx);
                    self.visible = true;
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => ctx.send("NewNavigatorInit", |_| {}),
            Event::Toolbar(ToolbarIcon::Navigator) => self.toggle(ctx),
            Event::Toolbar(ToolbarIcon::Home) => self.go_home(ctx),
            Event::NavigatorSearch { code } => {
                self.visible = true;
                self.search(ctx, code, "");
            }
            Event::NavigatorSearchFilter { code, filter } => {
                self.visible = true;
                self.search(ctx, code, filter);
            }
            Event::RoomEntered { .. } => self.visible = false,
            &Event::Click { x, y } => {
                if !self.click_create(ctx, x as i32, y as i32) {
                    self.click(ctx, x as i32, y as i32);
                }
            }
            Event::Release { .. } => {
                self.drag = None;
                self.create_drag = None;
            }
            &Event::Press { x, y } => {
                if !self.press_create(ctx, x as i32, y as i32) {
                    self.press(x as i32, y as i32);
                }
            }
            &Event::Hover { x, y } => {
                self.hover_create(x as i32, y as i32);
                let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
                if let Some((dx, dy)) = self.drag {
                    view.window.origin = (x as i32 - dx, y as i32 - dy);
                }
                view.window.hover(x as i32, y as i32, false);
                if let Some(popup) = self.filter_popup.as_mut() {
                    popup.hover(x as i32, y as i32, false);
                }
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(create) = self.create.as_mut().filter(|_| self.create_visible)
                    && create.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP)
                {
                    return;
                }
                if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            Event::Submit { focus } if focus.is(NAME, SEARCH_FIELD) => {
                let code = self.last.as_ref().map_or(DEFAULT_CODE.to_string(), |l| l.0.clone());
                let prefix = self.view.as_ref().map_or("", |v| v.filter_prefix());
                self.search(ctx, &code, &format!("{prefix}{}", focus.text));
                ctx.state.focus = None;
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.room_popup.take_if(|p| p.expired(dt, ctx.state.ui.mouse));
        if let Some(create) = self.create.as_mut().filter(|_| self.create_visible) {
            create.animate(dt);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_navigator(ctx, frame);
        self.draw_create(ctx, frame);
    }
}

impl Navigator {
    fn draw_navigator(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.visible {
            return;
        }
        self.ensure_view(ctx);
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (self.view.as_mut(), state.boot.as_ref()) else { return };
        if !self.placed {
            let b = view.window.root.rect;
            view.window.origin = ((state.screen.width as i32 - b.w) / 2 - b.x, (state.screen.height as i32 - b.h) / 2 - b.y);
            self.placed = true;
        }
        match state.focus.as_ref().filter(|f| f.is(NAME, SEARCH_FIELD)) {
            Some(focus) => view.set_search_text(&focus.text, true),
            None => {
                let typed = self.last.as_ref().map(|l| NavigatorView::parse_filter(&l.1).1.to_string()).unwrap_or_default();
                view.set_search_text(&typed, false);
            }
        }
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut view.window, &mut state.ui);
        if let Some(popup) = self.filter_popup.as_mut() {
            painter.window(popup, &mut state.ui);
        }
        if let Some(popup) = self.room_popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
