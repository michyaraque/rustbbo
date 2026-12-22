mod actions;
mod create;
pub mod doorbell;
mod creating;
pub mod enforce_category;
mod errors;
mod group_marks;
mod home;
mod links;
pub mod password;
mod popup;
mod prefs;
mod results;
pub mod room_limit;
mod search;
mod searching;
mod thumbnails;
mod tracking;
mod view;
mod window;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CanCreateRoomEvent, ConvertGlobalRoomId, ConvertedRoomId, DoorMode, FlatCategory, GroupDetails, GuestRoom, NavigatorSettings, NavigatorWindowPreferences, PerkAllowances, ResultBlock, SavedSearch, SearchResults,
    parse_collapsed_categories, parse_flat_categories, parse_guest_room_result, parse_lifted_rooms, parse_navigator_metadata,
    parse_saved_searches, parse_search_results,
};
use proto::wire::Reader;

use self::actions::Anchor;
use self::create::CreateRoomView;
use self::group_marks::KnownGroups;
use self::links::NavigatorLink;
use self::popup::RoomInfoPopup;
use self::prefs::WindowPrefs;
use self::results::{Rendering, apply_hotel_view_defaults, is_open};
use self::search::{SearchCache, SearchHistory};
use crate::imaging::room_thumbnail::{CAMERA_PERK, ThumbnailSource};
use self::view::NavigatorView;
use crate::windows::dropdown::DropPopup;
use crate::content::localization::fill;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame, ToolbarIcon};
use crate::session::notification::HelpRequest;
use ui::window::Window;

const ROOM_REPORT_ENABLED: &str = "room.report.enabled";

const NAME: &str = "game_navigator";
const MODERATOR: i32 = 5;
const SEARCH_FIELD: &str = "search";
const DEFAULT_CODE: &str = "official_view";
const WHEEL_STEP: i32 = 20;
const HOTEL_VIEW: &str = "hotel_view";
const FORWARD_TITLE: &str = "${navigator.forward_confirmation.title}";
const FORWARD_TEXT: &str = "navigator.forward_confirmation.desc";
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
    requested_at: Option<(i32, i32)>,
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
    favourites: Vec<i32>,
    groups: KnownGroups,
    hovered_room: Option<(i32, Anchor)>,
    asked_forward: Option<i32>,
    reported_name: Option<String>,
}

impl ModuleDef<Client> for Navigator {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS).describe("Room navigator window and start room entry").layer(110).packets(&[
        "NavigatorSettings",
        "RoomEntryInfo",
        "RoomForward",
        "NoOwnedRoomsAlert",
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
        "Favourites",
        "FavouriteChanged",
        "GroupDetails",
        "GenericError",
        "ConvertedRoomId",
        "CanCreateRoomEvent",
    ]);
}

pub fn open_room(ctx: &mut Ctx, room_id: i32) {
    open_locked_room(ctx, room_id, "");
}

pub fn open_locked_room(ctx: &mut Ctx, room_id: i32, password: &str) {
    start_session(ctx, room_id);
    ctx.send("OpenFlatConnection", |w| {
        w.int(room_id).str(password).int(-1);
    });
    if let Some(entry) = ctx.state.boot.as_ref().and_then(|b| home::tracking(&b.gamedata.variables, &ctx.state.hotel)) {
        track_legacy(ctx, entry.category, entry.action, &room_id.to_string(), 0);
    }
}

fn track_legacy(ctx: &mut Ctx, category: &str, action: &str, extra: &str, value: i32) {
    ctx.send("EventLog", |w| {
        w.str("Navigation").str(category).str(action).str(extra).int(value);
    });
}

fn request_entry(ctx: &mut Ctx, room_id: i32) {
    ctx.send("GetGuestRoom", |w| {
        w.int(room_id).int(0).int(1);
    });
}

fn start_session(ctx: &mut Ctx, room_id: i32) {
    log::info!("opening room {room_id}");
    ctx.emit(Event::RoomSessionStarted { room_id });
}

fn block_title(ctx: &Ctx, block: &ResultBlock) -> String {
    if block.text.is_empty() { text(ctx, &format!("navigator.searchcode.title.{}", block.code), &block.code) } else { expand(ctx, &block.text) }
}

fn expand(ctx: &Ctx, value: &str) -> String {
    ctx.state.boot.as_ref().map_or_else(|| value.to_string(), |b| b.gamedata.texts.expand(value))
}

fn text(ctx: &Ctx, key: &str, fallback: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| fallback.to_string())
}

impl Navigator {
    fn go_home(&mut self, ctx: &mut Ctx) {
        let home = self.home_room;
        if home < 1 {
            return;
        }
        open_room(ctx, home);
    }

    fn go_to(&mut self, ctx: &mut Ctx, room_id: i32, origin: &str) {
        request_entry(ctx, room_id);
        self.visible = false;
        self.room_popup = None;
        let name = self.room(room_id).map(|room| room.name.clone()).unwrap_or_default();
        tracking::track(ctx, "go", origin, &name, room_id);
    }

    fn follow(&mut self, ctx: &mut Ctx, link: NavigatorLink) {
        match link {
            NavigatorLink::Home => self.go_to(ctx, self.home_room, "external"),
            NavigatorLink::Room(id) => self.go_to(ctx, id, "mainview"),
            NavigatorLink::SomeRoom(kind) => ctx.send("ForwardToSomeRoom", |w| {
                w.str(&kind);
            }),
            NavigatorLink::Search(filter) => self.search(ctx, HOTEL_VIEW, &filter),
            NavigatorLink::Tab(code) => self.search(ctx, &code, ""),
            NavigatorLink::Report { room, name } => {
                self.reported_name = Some(name);
                ctx.post(&ConvertGlobalRoomId(room));
            }
            NavigatorLink::AskForward(id) => {
                self.asked_forward = Some(id);
                ctx.send("GetGuestRoom", |w| {
                    w.int(id).int(0).int(0);
                });
            }
        }
    }

    fn ask_forward(&mut self, ctx: &mut Ctx, room: &GuestRoom) {
        if self.asked_forward.take_if(|id| *id == room.id).is_none() {
            return;
        }
        let summary = fill(&text(ctx, FORWARD_TEXT, ""), "room_name", &room.name);
        let kind = AlertKind::ConfirmThen(ConfirmAction::ForwardToRoom(room.id));
        ctx.emit(Event::Alert(Alert { kind, title: FORWARD_TITLE.into(), summary }));
    }

    fn enter_forwarded(&mut self, ctx: &mut Ctx, room: &GuestRoom, group_member: bool) {
        let me = ctx.state.me.as_ref();
        let owner = me.is_some_and(|m| m.name == room.owner_name);
        let staff = me.is_some_and(|m| m.ambassador || m.security_level >= MODERATOR);
        if room.door == DoorMode::NoobsOnly && !staff && !ctx.state.hotel.newcomer.enters_newcomer_rooms() {
            return;
        }
        let (room_id, room_name) = (room.id, room.name.clone());
        match room.door {
            DoorMode::Doorbell if !group_member && !owner => ctx.emit(Event::DoorbellRequested { room_id, room_name }),
            DoorMode::Password if !group_member && !owner => ctx.emit(Event::RoomPasswordRequested { room_id, room_name }),
            _ => open_room(ctx, room_id),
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
                if let Some(popup) = self.room_popup.as_mut() {
                    popup.reset_home(s.home_room);
                }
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
            "NoOwnedRoomsAlert" => self.show_create(ctx),
            "RoomForward" => {
                if let Ok(id) = r.int() {
                    request_entry(ctx, id);
                    track_legacy(ctx, "Room Forward", "go.roomforward", "", id);
                }
            }
            "GetGuestRoomResult" => {
                let Ok(result) = parse_guest_room_result(r) else { return };
                match (result.enter_room, result.forward) {
                    (true, _) => {}
                    (false, true) if result.opening_connection => start_session(ctx, result.room.id),
                    (false, true) => self.enter_forwarded(ctx, &result.room, result.group_member),
                    (false, false) => self.ask_forward(ctx, &result.room),
                }
            }
            "GroupDetails" => {
                if let Ok(group) = GroupDetails::parse(r) {
                    self.groups.learn(&group);
                    self.mark_popup(ctx, group.group_id);
                }
            }
            "GenericError" => {
                let code = r.int().unwrap_or(0);
                if errors::needs_a_room(code) && ctx.state.room.is_none() {
                    return;
                }
                let summary = ctx.state.boot.as_ref().and_then(|boot| errors::alert_text(code, |key| boot.gamedata.texts.get(key)));
                if let Some(summary) = summary {
                    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: "${generic.alert.title}".into(), summary }));
                }
            }
            "ConvertedRoomId" => {
                let Ok(converted) = ConvertedRoomId::parse(r) else { return };
                match self.reported_name.take() {
                    Some(name) => ctx.emit(Event::Help(HelpRequest::ReportRoom { room_id: converted.room_id, name })),
                    None => {
                        request_entry(ctx, converted.room_id);
                        track_legacy(ctx, "Room Forward", "go.roomforward", "", converted.room_id);
                    }
                }
            }
            "CanCreateRoomEvent" => {
                if let Ok(answer) = CanCreateRoomEvent::parse(r)
                    && !answer.allowed
                {
                    let title = text(ctx, "navigator.cannotcreateevent.title", "");
                    let body = text(ctx, &format!("navigator.cannotcreateevent.error.{}", answer.error_code), "");
                    ctx.emit(Event::NavigatorAlert { title, text: body });
                }
            }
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
            "Favourites" => {
                if let (Ok(_), Ok(count)) = (r.int(), r.int()) {
                    self.favourites = (0..count.max(0)).map_while(|_| r.int().ok()).collect();
                }
            }
            "FavouriteChanged" => {
                if let (Ok(flat), Ok(added)) = (r.int(), r.bool()) {
                    self.favourites.retain(|f| *f != flat);
                    if added {
                        self.favourites.push(flat);
                    }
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
            &Event::OpenNavigator { at } => self.open(ctx, at),
            Event::StartRoomCreation => self.show_create(ctx),
            Event::NavigatorSearch { code } => {
                self.visible = true;
                self.search(ctx, code, "");
            }
            Event::NavigatorSearchFilter { code, filter } => {
                self.visible = true;
                self.search(ctx, code, filter);
            }
            Event::RoomEntered { .. } => self.visible = false,
            Event::ClientLink(link) => {
                if let Some(link) = links::parse(link) {
                    self.follow(ctx, link);
                }
            }
            &Event::Confirmed(ConfirmAction::ForwardToRoom(id)) => self.go_to(ctx, id, "mainview"),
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
                self.hover_info(ctx, path.as_deref());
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
        if let Some(boot) = ctx.state.boot.clone() {
            if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                view.tiles.resolve(ctx, &mut view.window, &boot.content.ui);
            }
            if let Some(popup) = self.room_popup.as_mut() {
                popup.resolve(ctx, &boot.content.ui);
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
