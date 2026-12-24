mod editor;
mod panel;
mod views;

use plugins::events::TextPlace;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{CanCreateRoomEvent, RoomAdError, RoomEntryInfo, RoomEventData, parse_guest_room_result};
use proto::wire::Reader;
use ui::window::Window;

use self::editor::EventEditor;
use self::panel::{AdLimits, Inputs, Panel};
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame, RoomAdExtension};
use crate::windows::WindowPainter;
use crate::windows::words::{Author, letting_read};

const LINKS_THAT_RESIZE_THE_PANEL: [&str; 2] = ["get_event", "create_link"];
const MODIFY_LINK: &str = "modify_link_region";
const LINK_LEFT: i32 = 5;
const ROOM_AD_PAGE: &str = "room_ad";
const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;
const DEFAULT_DURATION_MINUTES: i32 = 120;
const DEFAULT_MAXIMUM_TOTAL_MINUTES: i32 = 10080;

struct ActiveEvent {
    data: RoomEventData,
    expires_ms: f64,
}

pub struct RoomEvent {
    window: Option<Window>,
    event: Option<ActiveEvent>,
    owner: bool,
    expanded: bool,
    attached: bool,
    room_name: String,
    editor: Option<EventEditor>,
}

impl Default for RoomEvent {
    fn default() -> Self {
        Self { window: None, event: None, owner: false, expanded: true, attached: false, room_name: String::new(), editor: None }
    }
}

fn widen_modify_link(window: &mut Window) {
    let Some(region) = window.node_mut(MODIFY_LINK) else { return };
    let Some(link) = region.children.first_mut() else { return };
    link.rect.x = link.rect.x.max(LINK_LEFT);
    region.rect.w = region.rect.w.max(link.rect.x + link.rect.w);
}

impl ModuleDef<Client> for RoomEvent {
    const MANIFEST: Manifest = Manifest::new("game_room_event").views(views::VIEWS)
        .describe("Room event panel under the purse")
        .deps(&["game_room"])
        .packets(&["RoomEvent", "RoomEventCancel", "RoomEntryInfo", "GetGuestRoomResult", "RoomAdError", "CanCreateRoomEvent"])
        .autoload(38)
        .layer(96);
}

fn variable(ctx: &Ctx, key: &str) -> Option<String> {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key))
}

fn boolean(ctx: &Ctx, key: &str) -> bool {
    variable(ctx, key).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

fn is_new_identity(ctx: &Ctx) -> bool {
    ctx.state.boot.as_ref().is_some_and(|boot| ctx.state.hotel.is_new_identity(&boot.gamedata.variables))
}

fn integer(ctx: &Ctx, key: &str, default: i32) -> i32 {
    variable(ctx, key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

impl RoomEvent {
    fn enabled(ctx: &Ctx) -> bool {
        let identity = !is_new_identity(ctx) || !boolean(ctx, "new.identity.hide.ui");
        boolean(ctx, "eventinfo.enabled") && identity
    }

    fn can_extend(&self, ctx: &Ctx) -> bool {
        let Some(event) = &self.event else { return false };
        let limits = AdLimits {
            limit_total_time: boolean(ctx, "roomad.limit_total_time"),
            duration_minutes: integer(ctx, "room_ad.duration.minutes", DEFAULT_DURATION_MINUTES),
            maximum_total_minutes: integer(ctx, "room_ad.maximum_total_time.minutes", DEFAULT_MAXIMUM_TOTAL_MINUTES),
        };
        limits.can_extend(ctx.time() * 1000.0, event.expires_ms)
    }

    fn refresh(&mut self, ctx: &mut Ctx) {
        if !Self::enabled(ctx) {
            return;
        }
        if ctx.state.room.is_none() {
            return;
        }
        let moderator = ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR);
        let inputs = Inputs {
            has_event: self.event.is_some(),
            owner: self.owner,
            modifier: self.owner || moderator || ctx.state.controller_level() == ROOM_CONTROLLER,
            expanded: self.expanded,
            can_extend: self.can_extend(ctx),
        };
        let Some(panel) = Panel::of(inputs) else {
            self.detach(ctx);
            return;
        };
        let author = Author { name: String::new(), id: None, is_mine: self.owner };
        let event = self.event.as_ref().map(|e| (e.data.event_name.clone(), e.data.event_description.clone()));
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(window) = self.prepare(ctx) else { return };
        window.show("event_bg_owner", panel.owner_background);
        window.show("event_bg_visitor", panel.visitor_background);
        window.show("event_bg_contracted", panel.contracted_background);
        window.show(MODIFY_LINK, panel.modify);
        window.show("extend_event_region", panel.extend);
        window.show("get_event", panel.get_event);
        window.show("create_link", false);
        window.show("in_progress_txt", panel.in_progress);
        window.show("desc_txt", panel.description);
        window.show("header_txt", panel.header);
        window.visible = panel.visible;
        if let Some((name, description)) = event {
            window.caption("header_txt", name);
            window.caption("desc_txt", description);
            if let Some(text) = window.node_mut("desc_txt") {
                letting_read(text, TextPlace::RoomDescription, &author);
            }
        }
        let background = if panel.tall { "event_bg_visitor" } else { "event_bg_contracted" };
        window.root.rect.h = window.rect_of(background).map_or(window.root.rect.h, |r| r.h);
        let height = window.root.rect.h;
        crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
        widen_modify_link(window);
        ctx.state.extensions.attach_before(Extension::RoomEvent, height, |e| matches!(e, Extension::QuestTracker(_)));
        self.attached = true;
    }

    fn prepare(&mut self, ctx: &Ctx) -> Option<&mut Window> {
        if self.window.is_none() {
            let layout = &ctx.state.boot.as_ref()?.content.ui.event_info;
            let mut window = Window::new(layout.root.clone());
            for name in LINKS_THAT_RESIZE_THE_PANEL {
                if let Some(link) = window.node_mut(name) {
                    link.params &= !ui::param::REFLECT_H;
                }
            }
            self.window = Some(window);
        }
        self.window.as_mut()
    }

    fn detach(&mut self, ctx: &mut Ctx) {
        ctx.state.extensions.detach(Extension::RoomEvent);
        self.attached = false;
    }

    fn close(&mut self, ctx: &mut Ctx) {
        if let Some(window) = self.window.as_mut().filter(|w| w.visible) {
            window.visible = false;
            self.detach(ctx);
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "RoomEvent" => {
                let Ok(data) = RoomEventData::parse(r) else { return };
                let expires_ms = ctx.time() * 1000.0 + f64::from(data.minutes_until_expiration) * 60_000.0;
                self.event = (data.owner_avatar_id > 0).then_some(ActiveEvent { data, expires_ms });
            }
            "RoomEventCancel" => self.event = None,
            "RoomEntryInfo" => {
                let Ok(info) = RoomEntryInfo::parse(r) else { return };
                self.owner = info.owner;
                self.hide_editor(ctx);
            }
            "GetGuestRoomResult" => {
                let Ok(result) = parse_guest_room_result(r) else { return };
                if result.enter_room {
                    self.room_name.clone_from(&result.room.name);
                }
                if !result.enter_room || result.room.group.as_ref().is_none_or(|g| g.id <= 0) {
                    return;
                }
                self.expanded = false;
            }
            "RoomAdError" => {
                if let (Some(editor), Ok(error)) = (self.editor.as_mut(), RoomAdError::parse(r)) {
                    editor.reject(ctx, error);
                }
                return;
            }
            "CanCreateRoomEvent" => {
                if CanCreateRoomEvent::parse(r).is_ok_and(|answer| answer.allowed) {
                    self.toggle_editor(ctx);
                }
                return;
            }
            _ => return,
        }
        self.refresh(ctx);
    }

    fn toggle_editor(&mut self, ctx: &mut Ctx) {
        if self.editor.as_ref().is_some_and(EventEditor::is_shown) {
            return self.hide_editor(ctx);
        }
        if self.editor.is_none() {
            self.editor = EventEditor::open(ctx);
        }
        if let Some(editor) = self.editor.as_mut() {
            editor.show(ctx, self.event.as_ref().map(|event| &event.data));
        }
    }

    fn hide_editor(&mut self, ctx: &mut Ctx) {
        if let Some(editor) = self.editor.as_mut() {
            editor.hide(ctx);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        let on = |name: &str| path.iter().any(|p| p == name);
        if on(MODIFY_LINK) {
            self.toggle_editor(ctx);
        } else if on("extend_event_region") {
            let room_name = self.room_name.clone();
            if let Some(event) = &self.event {
                let extension = RoomAdExtension {
                    name: event.data.event_name.clone(),
                    description: event.data.event_description.clone(),
                    room_name,
                    expires_ms: event.expires_ms,
                    category_id: event.data.category_id,
                };
                ctx.emit(Event::ExtendRoomAd(Box::new(extension)));
            }
        } else if on("bg_region") {
            if self.event.is_some() {
                self.expanded = !self.expanded;
                self.refresh(ctx);
            } else {
                ctx.emit(Event::OpenCatalogPage(ROOM_AD_PAGE.into()));
            }
        }
    }
}

impl Module<Client> for RoomEvent {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        self.handle(ctx, name, r);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomLeft = event {
            self.event = None;
            self.owner = false;
            self.close(ctx);
            self.hide_editor(ctx);
            return;
        }
        if let Some(editor) = self.editor.as_mut().filter(|editor| editor.is_shown()) {
            editor.event(ctx, event, self.event.as_ref().map(|event| &event.data));
        }
        let Some(window) = self.window.as_mut().filter(|w| w.visible && self.attached) else { return };
        match *event {
            Event::Hover { x, y } => window.hover(x as i32, y as i32, false),
            Event::Click { x, y } => {
                if let Some(path) = window.hit(x as i32, y as i32) {
                    self.click(ctx, &path);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(editor) = self.editor.as_mut() {
            editor.sync(ctx, self.event.as_ref().map(|event| &event.data));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(editor) = self.editor.as_mut() {
            editor.draw(ctx, frame);
        }
        let Some(window) = self.window.as_mut().filter(|w| w.visible && self.attached) else { return };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let Some(top) = state.extensions.top(Extension::RoomEvent) else { return };
        window.origin = (Extensions::left(state.screen.width), top);
        window.anchored = true;
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
