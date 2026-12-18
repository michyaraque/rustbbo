mod actions;
mod create;
mod creating;
mod home;
mod popup;
mod prefs;
mod results;
mod search;
mod thumbnails;
mod tracking;
mod view;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    FlatCategory, NavigatorSettings, NavigatorWindowPreferences, PerkAllowances, ResultBlock, SavedSearch, SearchResults,
    parse_collapsed_categories, parse_flat_categories, parse_guest_room_result, parse_lifted_rooms, parse_navigator_metadata,
    parse_saved_searches, parse_search_results,
};
use proto::wire::Reader;

use self::create::CreateRoomView;
use self::popup::RoomInfoPopup;
use self::prefs::WindowPrefs;
use self::results::{Rendering, apply_hotel_view_defaults, is_open};
use self::search::{SearchCache, SearchHistory};
use self::thumbnails::{CAMERA_PERK, ThumbnailSource};
use self::tracking::{search_extra, track};
use self::view::NavigatorView;
use crate::dropdown::DropPopup;
use crate::host::{Client, Ctx, Event, Frame, ToolbarIcon};
use ui::window::Window;

const ROOM_REPORT_ENABLED: &str = "room.report.enabled";

const NAME: &str = "game_navigator";
const SEARCH_FIELD: &str = "search";
const DEFAULT_CODE: &str = "official_view";
const WHEEL_STEP: i32 = 20;
const RANDOM_ROOM: &str = "random_friending_room";
const ROOM_AD_PAGE: &str = "room_ad";
const SEARCH_RETRY: f64 = 5.0;
const BUSY_MASK: &str = "search_waiting_for_results_mask";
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
    typed: String,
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
    room_thumbnails: bool,
    prefs: WindowPrefs,
    cache: SearchCache,
    history: SearchHistory,
    from_history: bool,
    searched_at: Option<f64>,
    busy: bool,
    rendered: bool,
    popup_position: Option<(i32, i32)>,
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
        "PerkAllowances",
        "NewNavigatorPreferences",
        "NavigatorLiftedRooms",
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

fn block_title(ctx: &Ctx, block: &ResultBlock) -> String {
    if block.text.is_empty() { text(ctx, &format!("navigator.searchcode.title.{}", block.code), &block.code) } else { block.text.clone() }
}

fn text(ctx: &Ctx, key: &str, fallback: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| fallback.to_string())
}

impl Navigator {
    fn search(&mut self, ctx: &mut Ctx, code: &str, filter: &str) {
        self.visible = true;
        self.searched_at = Some(ctx.time());
        self.set_busy(ctx, true);
        match self.cache.get(&search::key(code, filter), ctx.time()) {
            Some(cached) => self.show_results(ctx, cached),
            None => {
                ctx.send("NewNavigatorSearch", |w| {
                    w.str(code).str(filter);
                });
                self.last = Some((code.to_string(), filter.to_string()));
                track(ctx, "search", "Search", &search_extra(code, filter), 0);
            }
        }
    }

    fn search_last(&mut self, ctx: &mut Ctx) {
        let (code, filter) = self.last.clone().unwrap_or_else(|| (DEFAULT_CODE.into(), String::new()));
        self.cache.remove(&search::key(&code, &filter));
        self.search(ctx, &code, &filter);
    }

    fn go_back(&mut self, ctx: &mut Ctx) {
        if let Some((code, filter)) = self.history.back() {
            self.from_history = true;
            self.search(ctx, &code, &filter);
        }
        track(ctx, "browse.back", "Results", "", 0);
    }

    fn show_results(&mut self, ctx: &mut Ctx, results: SearchResults) {
        self.searched_at = None;
        if !self.from_history {
            self.history.push(&results.code, &results.filter);
        }
        self.from_history = false;
        self.cache.put(search::key(&results.code, &results.filter), results.clone(), ctx.time());
        self.last = Some((results.code.clone(), results.filter.clone()));
        self.typed = NavigatorView::parse_filter(&results.filter).1.to_string();
        self.results = Some(results);
        self.rendered = false;
        if self.visible {
            self.present(ctx);
        }
    }

    fn present(&mut self, ctx: &mut Ctx) {
        self.ensure_view(ctx);
        self.render(ctx);
        self.rendered = self.view.is_some();
        self.set_busy(ctx, false);
        self.room_popup = None;
    }

    fn set_busy(&mut self, ctx: &Ctx, busy: bool) {
        self.busy = busy;
        let Some(view) = self.view.as_mut() else { return };
        let title = if busy { text(ctx, "navigator.title.is.busy", "") } else { text(ctx, "navigator.title", "") };
        view.window.root.set_caption(&title);
        view.window.show(BUSY_MASK, busy);
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        if let Some(id) = self.view.as_ref().filter(|_| self.visible).map(|v| v.window.id())
            && ctx.state.ui.hidden_by_others(id)
        {
            return ctx.state.ui.activate(id);
        }
        self.visible = !self.visible;
        if !self.visible {
            self.room_popup = None;
            return;
        }
        self.reveal(ctx);
        if self.searched_at.is_none_or(|at| ctx.time() - at >= SEARCH_RETRY) {
            self.search_last(ctx);
        }
    }

    fn reveal(&mut self, ctx: &mut Ctx) {
        self.ensure_view(ctx);
        if self.results.is_some() {
            if !self.rendered {
                self.present(ctx);
            }
        } else if !self.busy {
            self.search(ctx, DEFAULT_CODE, "");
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
        self.set_busy(ctx, self.busy);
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
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(results) = self.results.as_ref() {
            apply_hotel_view_defaults(results, &mut self.collapsed);
        }
        let (Some(view), Some(results)) = (self.view.as_mut(), self.results.as_ref()) else { return };
        let source = ThumbnailSource::new(&boot.gamedata.variables);
        let rendering = Rendering { search_code: &results.code, thumbnails_allowed: self.room_thumbnails, source: &source };
        view.show_results(results, &self.collapsed, &rendering, |b| block_title(ctx, b));
        crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
    }

    fn replace_block(&mut self, ctx: &mut Ctx, index: usize, open: bool) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (Some(view), Some(results)) = (self.view.as_mut(), self.results.as_ref()) else { return };
        let Some(block) = results.blocks.get(index) else { return };
        let open = open && is_open(results, block, &self.collapsed);
        let source = ThumbnailSource::new(&boot.gamedata.variables);
        let rendering = Rendering { search_code: &results.code, thumbnails_allowed: self.room_thumbnails, source: &source };
        view.replace_block(index, block, open, &rendering, block_title(ctx, block));
        crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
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
            "PerkAllowances" => {
                if let Ok(perks) = PerkAllowances::parse(r) {
                    self.room_thumbnails = perks.is_allowed(CAMERA_PERK);
                }
            }
            "NewNavigatorPreferences" => {
                if let Ok(prefs) = NavigatorWindowPreferences::parse(r) {
                    self.receive_preferences(&prefs);
                }
            }
            "NavigatorLiftedRooms" => {
                if let Ok(rooms) = parse_lifted_rooms(r) {
                    log::debug!("navigator lifted rooms: {}", rooms.len());
                }
            }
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
                    self.show_results(ctx, results);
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
                let path = view.window.hit(x as i32, y as i32);
                view.hover_quick_links(path.as_deref());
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
        let state = &mut *ctx.state;
        if let Some(boot) = state.boot.as_ref() {
            if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                view.thumbnails.resolve(&mut view.window, &mut state.assets, &boot.content.ui);
            }
            if let Some(popup) = self.room_popup.as_mut() {
                popup.resolve_thumbnail(&mut state.assets, &boot.content.ui);
            }
        }
        self.update_preferences(ctx, dt);
        if let Some(create) = self.create.as_mut().filter(|_| self.create_visible) {
            create.animate(dt);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_navigator(ctx, frame);
        self.draw_create(ctx, frame);
    }
}
