mod asking;
mod chooser;
mod dialogs;
mod input;
mod links;
mod measure;
mod model;
mod notices;
mod opening;
mod painting;
mod prompts;
mod view;
mod views;
mod web_popup;

use ahash::AHashMap;
use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    AvatarSearchResults, FriendRequest, MessengerInit, parse_accept_failures, parse_friend_fragment, parse_friend_requests,
    parse_friend_update, parse_room_invite_error,
};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use self::chooser::RelationshipChooser;
use self::dialogs::Dialog;
use self::model::{Friends, RequestState, Requests, Search, TabId, Tabs};
use self::notices::{ALERT_TITLE, alert, error_text, follow_error_text, online_notice};
use self::view::{Face, Field};
use self::web_popup::WebPopup;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const EMBEDDED_MINIMAIL: &str = "client.minimail.embed.enabled";
const NAME: &str = "game_friend_list";
const FILTER_FIELD: &str = "filter";
const QUERY_FIELD: &str = "query";
const INVITE_FIELD: &str = "invite";
const DEFAULT_LOCATION: (i32, i32) = (110, 50);
const UPDATE_INTERVAL: f32 = 1e6 / 1e3;

#[derive(Default)]
pub struct FriendList {
    initialized: bool,
    friends: Friends,
    requests: Requests,
    requests_opened: bool,
    search: Search,
    tabs: Tabs,
    filter_field: Option<Field>,
    filter: String,
    query: Field,
    info: String,
    visible: bool,
    window: Option<Window>,
    origin: Option<(i32, i32)>,
    dirty: bool,
    drag: Option<(i32, i32)>,
    dialogs: Vec<Dialog>,
    faces: Vec<Face>,
    face_quads: AHashMap<String, Vec<Quad>>,
    composer: Composer,
    clock: f32,
    next_update: f32,
    last_invite: Option<f32>,
    scroll: i32,
    hovered_row: Option<String>,
    chooser: Option<RelationshipChooser>,
    prepared: bool,
    web_popup: WebPopup,
}

impl ModuleDef<Client> for FriendList {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("Friend list window with requests and avatar search")
        .autoload(36)
        .layer(112)
        .views(views::VIEWS)
        .packets(&[
            "MessengerInit",
            "FriendListFragment",
            "FriendListUpdate",
            "FriendRequests",
            "NewFriendRequest",
            "AcceptFriendResult",
            "SearchResult",
            "MessengerError",
            "FollowFriendFailed",
            "RoomInviteError",
        ]);
}

impl Module<Client> for FriendList {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "MessengerInit" => {
                let Ok(init) = MessengerInit::parse(r) else { return };
                self.initialized = true;
                self.requests = Requests { list: Vec::new(), limit: init.user_friend_limit, club_limit: init.extended_friend_limit };
                self.next_update = self.clock + UPDATE_INTERVAL;
                ctx.send("GetFriendRequests", |_| {});
            }
            "FriendListFragment" => {
                let Ok(fragment) = parse_friend_fragment(r) else { return };
                self.friends.fragment(fragment.index, fragment.total, fragment.friends);
                self.publish(ctx);
            }
            "FriendListUpdate" if self.initialized => {
                let outcome = self.friends.apply(parse_friend_update(r).unwrap_or_default());
                for &(id, online) in &outcome.status {
                    ctx.emit(Event::FriendOnline { id, online });
                }
                for &id in &outcome.returned {
                    if let Some(notice) = self.friends.find(id).and_then(|entry| online_notice(ctx.state, &entry.friend)) {
                        ctx.emit(Event::Notify(notice));
                    }
                }
                if outcome.came_online {
                    self.tabs.highlight(TabId::Friends);
                }
                self.publish(ctx);
            }
            "FriendRequests" if self.initialized => {
                let requests = parse_friend_requests(r).unwrap_or_default();
                self.requests.clear(false);
                let any = !requests.is_empty();
                for q in requests {
                    self.requests.add(q);
                }
                if any {
                    self.tabs.highlight(TabId::Requests);
                }
            }
            "NewFriendRequest" if self.initialized => {
                let Ok(request) = FriendRequest::parse(r) else { return };
                self.requests.add(request);
                self.tabs.highlight(TabId::Requests);
            }
            "AcceptFriendResult" => {
                for (sender, code) in parse_accept_failures(r).unwrap_or_default() {
                    if let Some(q) = self.requests.list.iter_mut().find(|q| q.id == sender) {
                        q.state = RequestState::Failed;
                    }
                    alert(ctx, ALERT_TITLE, error_text(code, sender));
                }
            }
            "SearchResult" => {
                let Ok(results) = AvatarSearchResults::parse(r) else { return };
                self.search.results = Some(results);
            }
            "MessengerError" => {
                let (Ok(message), Ok(code)) = (r.int(), r.int()) else { return };
                alert(ctx, ALERT_TITLE, error_text(code, message));
            }
            "FollowFriendFailed" => {
                let Ok(code) = r.int() else { return };
                alert(ctx, ALERT_TITLE, follow_error_text(code));
            }
            "RoomInviteError" => {
                let Ok((code, failed)) = parse_room_invite_error(r) else { return };
                let recipients = failed.iter().map(i32::to_string).collect::<Vec<_>>().join(", ");
                alert(ctx, ALERT_TITLE, format!("Received room invite error: errorCode: {code}, recipients: {recipients}"));
            }
            _ => return,
        }
        self.dirty = true;
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => ctx.send("MessengerInit", |_| {}),
            Event::FriendList(action) => self.toggle(ctx, *action),
            Event::ClientLink(link) if self.initialized => self.follow_link(ctx, link),
            Event::AskForFriend { id, name } if self.initialized => {
                self.ask_for_a_friend(ctx, *id, name);
            }
            Event::Click { x, y } => self.click(ctx, *x as i32, *y as i32),
            Event::RightClick { x, y } => self.right_click(ctx, *x as i32, *y as i32),
            Event::DoubleClick { x, y } => self.double_click(ctx, *x as i32, *y as i32),
            Event::Press { x, y } => self.press(ctx, *x as i32, *y as i32),
            Event::Release { .. } => {
                self.drag = None;
                for d in &mut self.dialogs {
                    d.drag = None;
                }
            }
            Event::Hover { x, y } => self.hover(ctx, *x as i32, *y as i32),
            Event::Wheel { steps, x, y } => self.wheel(*x as i32, *y as i32, *steps),
            Event::Submit { focus } if focus.owner == NAME => {
                let focus = focus.clone();
                self.submit(ctx, &focus);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        ctx.state.social.friend_list_ready = self.initialized;
        self.requests.publish(&mut ctx.state.social.friend_requests);
        ctx.state.social.friend_list_full = (self.friends.count(false) as i32) >= self.limit(ctx);
        self.clock += dt;
        self.web_popup.update(dt);
        if self.initialized && self.clock >= self.next_update {
            self.next_update = self.clock + UPDATE_INTERVAL;
            ctx.send("FriendListUpdate", |_| {});
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.sync_fields(ctx);
        if self.visible && (self.dirty || self.window.is_none()) {
            self.rebuild(ctx);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.visible {
            self.draw_faces(ctx);
        }
        let state = &mut *ctx.state;
        let screen = state.screen.size();
        let visible = self.visible;
        if let Some(window) = self.window.as_mut().filter(|_| visible) {
            let slots: Vec<(&str, &[Quad])> = self.face_quads.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(window, &mut state.ui);
            if let Some(delta) = window.take_resize() {
                self.tabs.resize(delta);
                self.dirty = true;
            }
        }
        if let Some(chooser) = self.chooser.as_mut().filter(|_| visible) {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut chooser.window, &mut state.ui);
        }
        let main = self.window.as_ref().filter(|_| self.visible).map(|w| w.bounds());
        for dialog in &mut self.dialogs {
            if !dialog.placed {
                crate::windows::autosize(&mut dialog.window, ui, &mut state.text);
                let r = dialog.window.root.rect;
                let (x, y) = match main {
                    Some(m) => (m.x + (m.w - r.w) / 2, m.y + (m.h - r.h) / 2),
                    None => ((screen.0 - r.w) / 2, (screen.1 - r.h) / 2),
                };
                dialog.window.origin = (x - r.x, y - r.y);
                dialog.placed = true;
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut dialog.window, &mut state.ui);
        }
        self.web_popup.draw(ctx, frame);
    }
}
