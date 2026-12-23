mod captions;
mod info;
mod list;
mod share;
mod title;
mod visits;
mod views;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GuestRoom, PerkAllowances, parse_guest_room_result};
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::Window;
use ui::wording::Wording;

use self::captions::Widening;
use self::info::{RoomInfo, Surroundings};
use self::list::HistoryList;
use self::share::{EnteredRoom, ShareWindow};
use self::title::RoomTitle;
use self::visits::RoomVisits;
use crate::content::localization::Params;
use crate::host::{CameraOrigin, Client, Ctx, Event, Frame, MAX_ROOM_LEVEL};
use crate::modules::game_settings::UiFlag;
use crate::widgets::spotlight::Source;
use crate::windows::{WindowPainter, fitting_width};

const LEFT: i32 = -5;
const FROM_BOTTOM: i32 = 55;
const RIGHT_INSET: i32 = 5;
const HIDDEN: [&str; 4] = ["button_zoom", "button_achievements", LIKE, CAMERA];
const CAMERA: &str = "button_camera";
const CAMERA_PERK: &str = "CAMERA";
const CAMERA_POSITION: &str = "camera.launch.ui.position";
const ROOM_MENU: &str = "room-menu";
const LIKE: &str = "button_like";
const LIKE_RATING: i32 = 1;
const STRETCHED: [&str; 6] = ["side_bar_collapse", "button_collapse", "side_bar_expand", "button_expand", "itemlist_buttons", "window_bg"];
const ARROWS: [&str; 2] = ["arrow_collapse", "arrow_expand"];
const BACK: &str = "button_history_back";
const FORWARD: &str = "button_history_forward";
const LIST: &str = "button_history";
const HISTORY_BUTTONS_DELAY: f64 = 2.0;
const ACHIEVEMENTS: &str = "button_achievements";
const WIRED_GAMES: &str = "wired_games";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct HistoryButtons {
    back: bool,
    forward: bool,
    list: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fitted {
    zoom: i32,
    achievements: bool,
    camera: bool,
    like: bool,
    fonts: u64,
}

#[derive(Default)]
pub struct RoomTools {
    window: Option<Window>,
    zoom_caption: String,
    zoom: i32,
    captioned: Option<i32>,
    widening: Widening,
    fitted: Option<Fitted>,
    laid_out: Option<(ui::window::Print, bool, i32)>,
    collapsed: bool,
    visits: RoomVisits,
    buttons: HistoryButtons,
    buttons_at: Option<f64>,
    list: Option<HistoryList>,
    share: Option<ShareWindow>,
    entered: Option<EnteredRoom>,
    achievements: bool,
    can_rate: bool,
    like: bool,
    liked: bool,
    camera: bool,
    info: Option<RoomInfo>,
    title: Option<RoomTitle>,
    titled: bool,
}

impl ModuleDef<Client> for RoomTools {
    const MANIFEST: Manifest = Manifest::new("game_room_tools").views(views::VIEWS)
        .describe("Zoom, settings and history at the bottom left of a room")
        .deps(&["game_room"])
        .autoload(37)
        .packets(&["GetGuestRoomResult", "RoomRating", "PerkAllowances"])
        .layer(94);
}

fn owner_line(texts: &Variables, room: &GuestRoom) -> String {
    match room.show_owner {
        true => format!("{} {}", texts.get("room.tool.room.owner.prefix").unwrap_or_else(|| "By".into()), room.owner_name),
        false => texts.get("room.tool.public.room").unwrap_or_else(|| "Public room".into()),
    }
}

impl RoomTools {
    fn like_room(&mut self, ctx: &mut Ctx) {
        if self.like && !std::mem::replace(&mut self.liked, true) {
            ctx.send("RateFlat", |w| {
                w.int(LIKE_RATING);
            });
        }
    }

    fn build(template: &Node, wording: &Wording) -> (Window, String) {
        let mut window = Window::new(template.clone());
        window.reword(wording);
        for name in HIDDEN {
            window.show(name, false);
        }
        window.arrange();
        let caption = window.root.find("zoom_text").map(|n| n.caption.clone()).unwrap_or_default();
        (window, caption)
    }

    fn collapse(&mut self, ctx: &mut Ctx, collapsed: bool) {
        self.collapsed = collapsed;
        if let Some(flags) = ctx.state.preferences.set_flag(UiFlag::RoomToolsOpen, !collapsed) {
            ctx.send("SetUIFlags", |w| {
                w.int(flags);
            });
        }
    }

    fn layout(&mut self, height: i32) {
        let collapsed = self.collapsed;
        let Some(window) = self.window.as_mut() else { return };
        let before = (window.root.print(), collapsed, height);
        if self.laid_out == Some(before) {
            return;
        }
        window.show("window_bg", !collapsed);
        window.show("side_bar_collapse", !collapsed);
        window.show("side_bar_expand", collapsed);
        window.arrange();
        let content: i32 =
            window.root.find("itemlist_buttons").map_or(0, |l| l.children.iter().filter(|c| c.visible).map(|c| c.rect.h).sum());
        for name in STRETCHED {
            if let Some(n) = window.node_mut(name) {
                n.rect.h = content;
                if name == "side_bar_expand" {
                    n.rect.y = 0;
                }
            }
        }
        for name in ARROWS {
            if let Some(n) = window.node_mut(name) {
                n.rect.y = content / 2 - n.rect.h / 2;
            }
        }
        window.root.rect.h = content;
        window.origin = (LEFT - window.root.rect.x, height - FROM_BOTTOM - content - window.root.rect.y);
        self.laid_out = (window.root.print() == before.0).then_some(before);
    }

    fn update_history_buttons(&mut self) {
        let v = &self.visits;
        self.buttons = HistoryButtons { back: v.can_go_back(), forward: v.can_go_forward(), list: v.len() > 1 };
        self.repopulate();
    }

    fn disable_history_buttons(&mut self) {
        self.buttons.back = false;
        self.buttons.forward = false;
    }

    fn repopulate(&mut self) {
        if let Some(list) = self.list.as_mut() {
            list.populate(self.visits.view());
        }
    }

    fn toggle_history(&mut self, ctx: &Ctx) {
        if self.list.take().is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let layouts = &boot.content.ui.room_tools;
        self.list = Some(HistoryList::new(&layouts.history.root, &layouts.history_item.root));
        self.repopulate();
    }

    fn toggle_share(&mut self, ctx: &Ctx) {
        if self.share.take().is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let screen = ctx.state.screen.size();
        self.share = Some(ShareWindow::new(&boot.content.ui.room_tools.share.root, &boot.gamedata, self.entered.as_ref(), screen));
    }

    fn go_to(&mut self, ctx: &mut Ctx, flat_id: Option<i32>) {
        let Some(flat_id) = flat_id else { return };
        ctx.send("GetGuestRoom", |w| {
            w.int(flat_id).int(0).int(1);
        });
        self.disable_history_buttons();
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(share) = self.share.as_ref().filter(|s| s.window.accepts(&ctx.state.ui, x, y)) {
            if share.window.hit(x, y).is_some_and(|p| p.iter().any(|n| n == "header_button_close")) {
                self.share = None;
            }
            return;
        }
        if let Some(list) = self.list.as_ref().filter(|l| l.window.accepts(&ctx.state.ui, x, y)) {
            let flat = list.window.hit(x, y).and_then(|p| list.flat_at(&p));
            if let Some(flat_id) = flat {
                ctx.send("GetGuestRoom", |w| {
                    w.int(flat_id).int(0).int(1);
                });
            }
            return;
        }
        if self.click_info(ctx, x, y) || !self.reachable(ctx, x, y) {
            return;
        }
        let Some(window) = self.window.as_ref() else { return };
        let Some(item) = window.hit(x, y).and_then(|p| p.last().cloned()) else { return };
        match item.as_str() {
            "zoom_in_btn" => ctx.emit(Event::Zoom { level: (self.zoom + 1).min(MAX_ROOM_LEVEL) }),
            "zoom_out_btn" => ctx.emit(Event::Zoom { level: (self.zoom - 1).max(0) }),
            "button_collapse" => self.collapse(ctx, true),
            "button_expand" => self.collapse(ctx, false),
            BACK if self.buttons.back => {
                let flat = self.visits.go_back().map(|v| v.flat_id);
                self.go_to(ctx, flat);
            }
            FORWARD if self.buttons.forward => {
                let flat = self.visits.go_forward().map(|v| v.flat_id);
                self.go_to(ctx, flat);
            }
            LIST if self.buttons.list => self.toggle_history(ctx),
            LIKE => self.like_room(ctx),
            CAMERA => ctx.emit(Event::ToggleCamera(CameraOrigin::RoomTool)),
            "button_share" => self.toggle_share(ctx),
            "button_chat_history" => ctx.emit(Event::ToggleChatHistory),
            "button_settings" => ctx.emit(Event::ToggleRoomInfo),
            ACHIEVEMENTS => ctx.emit(Event::ShowAchievements { category: Some(WIRED_GAMES.into()) }),
            BACK | FORWARD | LIST => {}
            other => log::info!("room tools: {other} is not ported yet"),
        }
    }

    fn background(&self) -> Option<ui::skin::Rect> {
        self.window.as_ref()?.rect_of(if self.collapsed { "side_bar_expand" } else { "window_bg" })
    }

    fn reachable(&self, ctx: &Ctx, x: i32, y: i32) -> bool {
        self.background().is_none_or(|bg| ctx.state.ui.topmost_rect(bg, x, y))
    }

    fn surroundings(&self, ctx: &Ctx) -> Surroundings {
        let height = ctx.state.screen.height as i32;
        Surroundings { toolbar_right: self.right(), height, chat_top: ctx.state.hud.chat_top }
    }

    fn show_info(&mut self, ctx: &mut Ctx, room: &GuestRoom) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let variables = &boot.gamedata.variables;
        if ctx.state.cinematic.is_running() || !variables.boolean(info::ENABLED) {
            return;
        }
        if self.info.is_none() {
            let delay = variables.get(info::COLLAPSE_DELAY).and_then(|ms| ms.parse().ok()).unwrap_or(info::DEFAULT_COLLAPSE_DELAY_MS);
            self.info = ctx.state.instantiate(info::VIEW).map(|root| RoomInfo::new(root, delay));
        }
        let owner = owner_line(&boot.gamedata.texts, room);
        let around = self.surroundings(ctx);
        if let Some(info) = self.info.as_mut() {
            info.show(room, &owner, around, &boot.content.ui, &mut ctx.state.text);
        }
    }

    fn name_room(&mut self, ctx: &Ctx, room: &GuestRoom) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        self.title = RoomTitle::of(room, &owner_line(&boot.gamedata.texts, room), ctx.state.me.as_ref().map(|me| me.id));
        self.titled = false;
    }

    fn click_info(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let around = self.surroundings(ctx);
        let Some(info) = self.info.as_mut().filter(|info| info.window.accepts(&ctx.state.ui, x, y)) else { return false };
        let link = info.click(x, y, around).map(|tag| format!("navigator/tag/{tag}"));
        if let Some(link) = link {
            ctx.emit(Event::ClientLink(link));
        }
        true
    }

    fn right(&self) -> i32 {
        let Some(window) = self.window.as_ref() else { return 0 };
        let name = if self.collapsed { "side_bar_expand" } else { "window_bg" };
        window.rect_of(name).map_or(0, |r| r.x + r.w - RIGHT_INSET)
    }
}

impl Module<Client> for RoomTools {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "RoomRating" {
            if let (Ok(_), Ok(can_rate)) = (r.int(), r.bool()) {
                self.can_rate = can_rate;
            }
            return;
        }
        if name == "PerkAllowances" {
            let position = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(CAMERA_POSITION)).unwrap_or_default();
            let placed = position.trim().is_empty() || position == ROOM_MENU;
            self.camera = placed && PerkAllowances::parse(r).is_ok_and(|perks| perks.is_allowed(CAMERA_PERK));
            return;
        }
        let Ok(result) = parse_guest_room_result(r) else { return };
        let room = &result.room;
        self.visits.update_room_name(room.id, &room.name);
        if result.enter_room || self.entered.as_ref().is_some_and(|entered| entered.flat_id == room.id) {
            self.name_room(ctx, room);
        }
        if result.enter_room {
            self.show_info(ctx, room);
            self.like = self.can_rate;
            self.liked = false;
            self.entered = Some(EnteredRoom { flat_id: room.id, official_pic: room.thumbnail.clone() });
            self.visits.on_room_entered(room.id, &room.name);
            self.disable_history_buttons();
            self.buttons_at = Some(ctx.time() + HISTORY_BUTTONS_DELAY);
        }
        self.repopulate();
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let around = self.surroundings(ctx);
        let cinema = ctx.state.cinematic.is_running();
        if let Some(info) = self.info.as_mut().filter(|info| info.window.visible) {
            if cinema {
                info.hide();
            }
            info.update(f64::from(dt) * 1000.0, around);
        }
        if self.buttons_at.is_some_and(|at| ctx.time() >= at) {
            self.buttons_at = None;
            self.update_history_buttons();
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomLeft | Event::RoomSessionStarted { .. } = event {
            if let Some(info) = self.info.as_mut() {
                info.hide();
            }
            self.list = None;
            self.share = None;
            self.title = None;
            self.titled = false;
            return;
        }
        if let Event::LanguageChanged = event {
            self.window = None;
            return;
        }
        if let Event::LikeRoom = event {
            return self.like_room(ctx);
        }
        if let Event::RoomEntered { .. } = event {
            self.collapsed = ctx.state.hotel.newcomer.is_new() || !ctx.state.preferences.has_flag(UiFlag::RoomToolsOpen);
            return;
        }
        if let Event::WiredAchievementsUpdated = event {
            self.achievements = !ctx.state.wired_environment.enabled_achievements.is_empty();
            return;
        }
        if ctx.state.room.is_none() || ctx.state.cinematic.is_running() {
            return;
        }
        match *event {
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(share) = self.share.as_mut() {
                    if let Some((dx, dy)) = share.drag {
                        share.window.origin = (x - dx, y - dy);
                    }
                    share.window.hover(x, y, false);
                }
                if let Some(list) = self.list.as_mut() {
                    list.window.hover(x, y, false);
                }
                if let Some(info) = self.info.as_mut().filter(|info| info.window.visible) {
                    info.hover(info.window.accepts(&ctx.state.ui, x, y), x, y);
                }
                let reachable = self.reachable(ctx, x, y);
                if let Some(window) = self.window.as_mut() {
                    let (hx, hy) = if reachable { (x, y) } else { (i32::MIN, i32::MIN) };
                    window.hover(hx, hy, false);
                }
            }
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(share) = self.share.as_mut().filter(|s| s.window.drag_handle(x, y)) {
                    share.drag = Some((x - share.window.origin.0, y - share.window.origin.1));
                }
            }
            Event::Release { .. } => {
                if let Some(share) = self.share.as_mut() {
                    share.drag = None;
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if ctx.state.room.is_none() || ctx.state.cinematic.is_running() {
            ctx.state.hud.room_tools_right = 0;
            return;
        }
        let ui = &boot.content.ui;
        if self.window.is_none() {
            let (mut window, caption) = Self::build(&ui.room_tools.toolbar.root, &ctx.state.ui.wording);
            let state = &mut *ctx.state;
            if let Some(row) = state.views.root(title::VIEW, ui, &boot.gamedata.texts, &mut state.text, &[]) {
                title::attach(&mut window, row);
            }
            self.titled = false;
            self.window = Some(window);
            self.zoom_caption = caption;
            self.captioned = None;
            self.widening = Widening::default();
            self.fitted = None;
        }
        self.zoom = ctx.state.screen.room_level;
        if let Some(window) = self.window.as_mut() {
            if !std::mem::replace(&mut self.titled, true) {
                title::show(window, self.title.as_ref());
            }
            if self.captioned != Some(self.zoom) {
                self.captioned = Some(self.zoom);
                window.caption("zoom_text", self.zoom_caption.fill_param("zoom_level", &self.zoom.to_string()));
            }
            window.enable("zoom_in_btn", self.zoom < MAX_ROOM_LEVEL);
            window.enable("zoom_out_btn", self.zoom > 0);
            window.enable(BACK, self.buttons.back);
            window.enable(FORWARD, self.buttons.forward);
            window.enable(LIST, self.buttons.list);
            window.show(ACHIEVEMENTS, self.achievements);
            window.show(CAMERA, self.camera);
            window.show(LIKE, self.like);
            window.enable(LIKE, !self.liked);
            let shown = Fitted {
                zoom: self.zoom,
                achievements: self.achievements,
                camera: self.camera,
                like: self.like,
                fonts: ctx.state.text.epoch(),
            };
            if self.fitted.replace(shown) != Some(shown) {
                self.widening.fit(window, |text| fitting_width(ui, &mut ctx.state.text, text));
            }
        }
        self.layout(ctx.state.screen.height as i32);
        ctx.state.hud.room_tools_right = self.right();
        let state = &mut *ctx.state;
        let background = self.background();
        let Some(window) = self.window.as_ref() else { return };
        if let Some(bg) = background {
            let (mx, my) = state.ui.mouse;
            state.ui.claim_rect(bg, window.pointer_at(mx, my).unwrap_or(ui::window::Pointer::Arrow));
        }
        let toolbar_top = window.origin.1 + window.root.rect.y;
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.paint_tree(&window.root, window.origin);
        state.spotlight.offer(Source::RoomTools, window);
        if let Some(info) = self.info.as_mut().filter(|info| info.window.visible) {
            painter.window(&mut info.window, &mut state.ui);
        }
        if let Some(list) = self.list.as_mut() {
            list.place(state.hud.room_tools_right, toolbar_top);
            painter.window(&mut list.window, &mut state.ui);
        }
        if let Some(share) = self.share.as_mut() {
            painter.window(&mut share.window, &mut state.ui);
        }
    }
}
