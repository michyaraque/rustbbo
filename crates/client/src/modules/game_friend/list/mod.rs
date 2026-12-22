mod chooser;
mod dialogs;
mod links;
mod model;
mod view;
mod views;
mod web_popup;

use ahash::AHashMap;
use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    AvatarSearchResults, Friend, FriendRequest, FriendRequestQuestComplete, MessengerInit, OnlineIndicator, RequestFriend, SetRelationshipStatus, parse_accept_failures,
    parse_friend_fragment, parse_friend_requests, parse_friend_update, parse_room_invite_error, write_decline, write_id_list,
};
use proto::wire::Reader;
use render::{Clip, Quad};
use ui::layout::{Node, localize};
use ui::window::Window;

use self::chooser::RelationshipChooser;
use self::links::Link;
use self::dialogs::{Answer, Dialog, DialogKind};
use self::model::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, Friends, RequestState, Requests, Search, TabId, Tabs};
use self::view::{Built, Click, Face, Field, Input, Measure, Options, Portrait};
use self::web_popup::{WebPage, WebPopup};
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame, FriendListAction, MessengerAction, State};
use crate::content::localization::Params;
use crate::imaging::group_badge;
use crate::imaging::portrait::Faces;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::windows::WindowPainter;

const NO_RELATIONSHIP: i16 = 0;
const EMBEDDED_MINIMAIL: &str = "client.minimail.embed.enabled";
const ONLINE_NOTICES: &str = "friend_online_indicator.enabled";
const ONLINE_TEXT: &str = "notifications.friend_online";
const NAME: &str = "game_friend_list";
const FILTER_FIELD: &str = "filter";
const QUERY_FIELD: &str = "query";
const INVITE_FIELD: &str = "invite";
const DEFAULT_LOCATION: (i32, i32) = (110, 50);
const UPDATE_INTERVAL: f32 = 1e6 / 1e3;
const ROOM_INVITATION_DELAY: f32 = 6e4 / 1e3;
const QUERY_LIMIT: usize = 25;
const WHEEL_STEP: i32 = 20;
const ALERT_TITLE: &str = "${friendlist.alert.title}";
const LIST: &str = "list_content";
const LIST_FACE_SIZE: i32 = 20;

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
    const MANIFEST: Manifest =
        Manifest::new(NAME).describe("Friend list window with requests and avatar search").autoload(36).layer(112).views(views::VIEWS).packets(&[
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

struct Measurer<'a> {
    ui: &'a UiContent,
    text: &'a mut TextCache,
    assets: &'a mut AssetStore,
    texts: &'a assets::gamedata::Variables,
}

impl Measure for Measurer<'_> {
    fn text_width(&mut self, node: &Node) -> i32 {
        crate::windows::text_width(self.ui, self.text, node)
    }

    fn image_size(&mut self, asset: &str) -> Option<(i32, i32)> {
        let ui = self.ui;
        match self.assets.peek_image(asset) {
            Some(t) => Some((t.w as i32, t.h as i32)),
            None => {
                self.assets.request_image(asset, || ui.url(asset));
                None
            }
        }
    }

    fn text(&self, key: &str) -> String {
        self.texts.get(key).unwrap_or_else(|| key.to_string())
    }
}

fn alert(ctx: &mut Ctx, title: &str, summary: impl Into<String>) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string())
}

fn variable(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).as_deref() == Some("true")
}

fn error_text(code: i32, message_id: i32) -> String {
    match code {
        1 => "${friendlist.error.friendlistownlimit}".into(),
        2 => "${friendlist.error.friendlistlimitofrequester}".into(),
        3 => "${friendlist.error.friend_requests_disabled}".into(),
        4 => "${friendlist.error.requestnotfound}".into(),
        7 => "${friendlist.error.blocked_by_them}".into(),
        8 => "${friendlist.error.blocked_by_you}".into(),
        _ => format!("Received messenger error: msg: {message_id}, errorCode: {code}"),
    }
}

fn follow_error_text(code: i32) -> String {
    match code {
        0 => "${friendlist.followerror.notfriend}".into(),
        1 => "${friendlist.followerror.offline}".into(),
        2 => "${friendlist.followerror.hotelview}".into(),
        3 => "${friendlist.followerror.prevented}".into(),
        _ => format!("Unknown follow friend error {code}"),
    }
}

impl FriendList {
    fn options(ctx: &Ctx) -> Options {
        let spaweb = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get("spaweb")).and_then(|v| v.parse::<i32>().ok());
        Options {
            select_all: variable(ctx, "friend_list.select_all.enabled"),
            relationships: variable(ctx, "relationship.status.enabled"),
            persisted_messages: variable(ctx, "friend_list.persistent_message_status.enabled"),
            category_management: variable(ctx, "friendship.category.management.enabled") && spaweb != Some(1),
            embedded_minimail: variable(ctx, EMBEDDED_MINIMAIL),
        }
    }

    fn limit(&self, ctx: &Ctx) -> i32 {
        let club = ctx.state.me.as_ref().is_some_and(|m| m.has_club() || m.has_vip());
        if club { self.requests.limit.max(self.requests.club_limit) } else { self.requests.limit }
    }

    fn publish(&self, ctx: &mut Ctx) {
        ctx.state.friends = self.friends.all().map(|f| (f.friend.id, f.friend.clone())).collect();
    }

    fn open_with(&mut self, tab: TabId) {
        if !self.initialized {
            return;
        }
        self.visible = true;
        if self.tabs.selected() != Some(tab) {
            self.tabs.toggle(Some(tab));
        }
        if tab == TabId::Requests {
            self.requests_opened = true;
        }
        self.dirty = true;
    }

    fn toggle(&mut self, ctx: &mut Ctx, action: FriendListAction) {
        match action {
            FriendListAction::Toggle => {
                if let Some(id) = self.window.as_ref().filter(|_| self.visible).map(Window::id)
                    && ctx.state.ui.hidden_by_others(id)
                {
                    return ctx.state.ui.activate(id);
                }
                if self.visible {
                    self.visible = false;
                } else {
                    let tab = if self.requests.open_count() > 0 { TabId::Requests } else { TabId::Friends };
                    self.open_with(tab);
                }
                let state = if self.visible { "open" } else { "close" };
                ctx.send("EventLog", |w| {
                    w.str("Toolbar").str("FRIENDLIST").str(state).str("").int(0);
                });
            }
            FriendListAction::OpenSearch if self.visible && self.tabs.selected() == Some(TabId::Search) => self.visible = false,
            FriendListAction::OpenSearch => {
                self.open_with(TabId::Search);
                ctx.state.focus = Some(Focus::new(NAME, QUERY_FIELD, self.query.text.clone()));
            }
            FriendListAction::AcceptRequest(id) => {
                self.accept(ctx, id);
                self.dirty = true;
            }
            FriendListAction::DeclineRequest(id) => {
                self.decline(ctx, id);
                self.dirty = true;
            }
        }
    }

    fn follow_link(&mut self, ctx: &mut Ctx, link: &str) {
        let own_id = ctx.state.me.as_ref().map_or(0, |me| me.id);
        let Some(link) = links::parse(link, own_id) else { return };
        self.open_with(TabId::Friends);
        if let Some(id) = self.window.as_ref().map(Window::id) {
            ctx.state.ui.activate(id);
        }
        if let Link::Chat(id) = link {
            ctx.emit(Event::Messenger(MessengerAction::Start(id)));
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Relationship(id) => return self.open_chooser(ctx, id),
            Click::Close => self.visible = false,
            Click::Tab(tab) => {
                if self.requests_opened {
                    self.requests.clear(true);
                }
                self.tabs.toggle(Some(tab));
                if self.tabs.selected() == Some(TabId::Requests) {
                    self.requests_opened = true;
                }
                self.scroll = 0;
            }
            Click::Category(id) => {
                if let Some(c) = self.friends.category_mut(id) {
                    let open = !c.open;
                    c.set_open(open);
                }
            }
            Click::SelectAll(id) => {
                let filter = self.filter.clone();
                if let Some(c) = self.friends.category_mut(id) {
                    let all = c.friends.iter().all(|f| f.selected);
                    for f in c.friends.iter_mut().filter(|f| filter.is_empty() || f.friend.name.to_lowercase().contains(&filter)) {
                        f.selected = !all;
                    }
                }
            }
            Click::Page(id, page) => {
                if let Some(c) = self.friends.category_mut(id) {
                    c.page = page;
                }
            }
            Click::Friend(id) => {
                if let Some(f) = self.friends.find_mut(id).filter(|f| f.friend.id > 0) {
                    f.selected = !f.selected;
                }
            }
            Click::Chat(id) => ctx.emit(Event::Messenger(MessengerAction::Start(id))),
            Click::Follow(id) => {
                ctx.send("FollowFriend", |w| {
                    w.int(id);
                });
                ctx.send("EventLog", |w| {
                    w.str("Navigation").str("Friend List").str("go.friendlist").str("").int(0);
                });
            }
            Click::Profile(id) => ctx.send("GetExtendedProfile", |w| {
                w.int(id).bool(true);
            }),
            Click::Minimail => {
                let recipients: Vec<i32> = self.friends.selected().iter().map(|f| f.friend.id).collect();
                if !recipients.is_empty() && !variable(ctx, EMBEDDED_MINIMAIL) {
                    self.web_popup.open(ctx, &WebPage::Compose { recipients });
                }
            }
            Click::Home => {
                let home = self.friends.selected().first().map(|f| WebPage::Home { id: f.friend.id, name: f.friend.name.clone() });
                if let Some(home) = home {
                    self.web_popup.open(ctx, &home);
                }
            }
            Click::EditCategories => self.web_popup.open(ctx, &WebPage::Preferences),
            Click::Invite => self.invite(ctx),
            Click::OpenFilter => {
                self.filter_field = Some(Field { text: String::new(), focused: true });
                ctx.state.focus = Some(Focus::new(NAME, FILTER_FIELD, ""));
            }
            Click::FilterField => {
                let text = self.filter_field.as_ref().map(|f| f.text.clone()).unwrap_or_default();
                ctx.state.focus = Some(Focus::new(NAME, FILTER_FIELD, text));
            }
            Click::ClearFilter => {
                self.filter_field = None;
                self.filter.clear();
            }
            Click::Remove => self.open_remove(ctx),
            Click::Accept(id) => self.accept(ctx, id),
            Click::Decline(id) => self.decline(ctx, id),
            Click::AcceptAll => self.accept_all(ctx),
            Click::DeclineAll => {
                ctx.send("DeclineFriend", |w| write_decline(w, &[]));
                for r in self.requests.list.iter_mut().filter(|r| !matches!(r.state, RequestState::Accepted | RequestState::Declined)) {
                    r.state = RequestState::Declined;
                    ctx.emit(Event::FriendRequestAnswered { id: r.id });
                }
            }
            Click::SearchField => ctx.state.focus = Some(Focus::new(NAME, QUERY_FIELD, self.query.text.clone())),
            Click::SearchButton => self.search_avatar(ctx),
            Click::AskFriend(id) => self.ask(ctx, id),
        }
        self.dirty = true;
    }

    fn open_chooser(&mut self, ctx: &Ctx, id: i32) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let row = view::friend_row_name(id);
        let Some(region) = self.window.as_ref().and_then(|w| w.rect_at(&[&row, view::RELATIONSHIP_REGION])) else { return };
        self.chooser = Some(RelationshipChooser::at(&boot.content.ui.friend_list, id, (region.x, region.y)));
    }

    fn accept(&mut self, ctx: &mut Ctx, id: i32) {
        let limit = self.limit(ctx);
        let count = self.friends.count(false) as i32;
        let Some(request) = self.requests.get_mut(id) else { return };
        if count >= limit {
            self.limit_alert(ctx);
            return;
        }
        request.state = RequestState::Accepted;
        ctx.send("AcceptFriend", |w| write_id_list(w, &[id]));
        ctx.emit(Event::FriendRequestAnswered { id });
    }

    fn decline(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(request) = self.requests.get_mut(id) else { return };
        request.state = RequestState::Declined;
        ctx.send("DeclineFriend", |w| write_decline(w, &[id]));
        ctx.emit(Event::FriendRequestAnswered { id });
    }

    fn accept_all(&mut self, ctx: &mut Ctx) {
        if (self.friends.count(false) + self.requests.list.len()) as i32 > self.limit(ctx) {
            self.limit_alert(ctx);
            return;
        }
        let ids: Vec<i32> = self.requests.pending().map(|r| r.id).collect();
        for id in &ids {
            if let Some(r) = self.requests.get_mut(*id) {
                r.state = RequestState::Accepted;
            }
            ctx.emit(Event::FriendRequestAnswered { id: *id });
        }
        ctx.send("AcceptFriend", |w| write_id_list(w, &ids));
    }

    fn limit_alert(&self, ctx: &mut Ctx) {
        let summary = text(ctx, "friendlist.listfull.text")
            .fill_param("mylimit", &self.limit(ctx).to_string())
            .fill_param("clublimit", &self.requests.club_limit.to_string());
        alert(ctx, "${friendlist.listfull.title}", summary);
    }

    fn ask_for_a_friend(&mut self, ctx: &mut Ctx, id: i32, name: &str) -> bool {
        self.search.sent.contains(&id)
            || (self.friends.find(id).is_none() && (self.friends.count(false) as i32) < self.limit(ctx) && {
                ctx.post(&RequestFriend(name.to_string()));
                self.search.sent.insert(id);
                ctx.state.social.friend_requests_sent.insert(id);
                ctx.post(&FriendRequestQuestComplete);
                true
            })
    }

    fn ask(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(name) = self.search.get(id).map(|h| h.name.clone()) else { return };
        let asked = self.ask_for_a_friend(ctx, id, &name);
        if asked {
            let summary = text(ctx, "friendlist.friendrequestsent.text").fill_param("user_name", &name);
            alert(ctx, "${friendlist.friendrequestsent.title}", summary);
        } else {
            self.limit_alert(ctx);
        }
    }

    fn search_avatar(&mut self, ctx: &mut Ctx) {
        let query = self.query.text.clone();
        if !query.is_empty() {
            ctx.send("Search", |w| {
                w.str(&query);
            });
        }
    }

    fn invite(&mut self, ctx: &mut Ctx) {
        if self.last_invite.is_some_and(|t| self.clock - t < ROOM_INVITATION_DELAY) {
            alert(ctx, "${friendlist.invite.frequentalert.title}", "${friendlist.invite.frequentalert.text}");
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ids: Vec<i32> = self.friends.selected().iter().map(|f| f.friend.id).collect();
        let texts = &boot.gamedata.texts;
        let dialog = dialogs::invite(&boot.content.ui.friend_list, ids, |k| texts.get(k).unwrap_or_default());
        self.replace_dialog(dialog);
        ctx.state.focus = Some(Focus::new(NAME, INVITE_FIELD, ""));
    }

    fn open_remove(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let selected = self.friends.selected();
        let ids: Vec<i32> = selected.iter().map(|f| f.friend.id).collect();
        let names = selected.iter().map(|f| f.friend.name.as_str()).collect::<Vec<_>>().join(", ");
        let texts = &boot.gamedata.texts;
        let info = dialogs::remove_info(&names, |k| texts.get(k).unwrap_or_default());
        let state = &mut *ctx.state;
        let Some(window) = state.views.window(dialogs::REMOVE_VIEW, &boot.content.ui, texts, &mut state.text, &[("remove_info", info)]) else { return };
        self.replace_dialog(dialogs::remove(window, ids));
    }

    fn replace_dialog(&mut self, dialog: Dialog) {
        let same = |d: &Dialog| std::mem::discriminant(&d.kind) == std::mem::discriminant(&dialog.kind);
        self.dialogs.retain(|d| !same(d));
        self.dialogs.push(dialog);
    }

    fn send_invite(&mut self, ctx: &mut Ctx, ids: &[i32], message: &str) -> bool {
        if message.is_empty() {
            alert(ctx, "${friendlist.invite.emptyalert.title}", "${friendlist.invite.emptyalert.text}");
            return false;
        }
        self.last_invite = Some(self.clock);
        ctx.send("SendRoomInvite", |w| {
            write_id_list(w, ids);
            w.str(message);
        });
        true
    }

    fn dialog_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(index) = self.dialogs.iter().rposition(|d| d.window.contains(x, y)) else { return false };
        let answer = self.dialogs[index].window.hit(x, y).and_then(|p| dialogs::answer(&p));
        let kind = self.dialogs[index].kind.clone();
        match (answer, kind) {
            (Some(Answer::Cancel), _) => {
                self.dialogs.remove(index);
            }
            (Some(Answer::Ok), DialogKind::Remove { ids }) => {
                ctx.send("RemoveFriend", |w| write_id_list(w, &ids));
                self.dialogs.remove(index);
            }
            (Some(Answer::Ok), DialogKind::Invite { ids, message }) => {
                if self.send_invite(ctx, &ids, &message) {
                    self.dialogs.remove(index);
                }
            }
            (Some(Answer::Message), DialogKind::Invite { message, .. }) => {
                ctx.state.focus = Some(Focus::new(NAME, INVITE_FIELD, message));
            }
            _ => {}
        }
        true
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(chooser) = self.chooser.take_if(|c| c.window.contains(x, y)) {
            if let Some(status) = chooser.status_at(x, y) {
                ctx.post(&SetRelationshipStatus { friend_id: chooser.friend_id, status });
            }
            return;
        }
        if self.dialog_click(ctx, x, y) {
            return;
        }
        let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if let Some(click) = window.hit(x, y).and_then(|p| view::classify(&p)) {
            self.handle(ctx, click);
        }
    }

    fn double_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.chooser.as_ref().is_some_and(|c| c.window.contains(x, y)) {
            return;
        }
        let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if let Some(Click::Friend(id)) = window.hit(x, y).and_then(|p| view::classify(&p))
            && self.friends.find(id).is_some_and(|f| f.friend.online)
        {
            ctx.emit(Event::Messenger(MessengerAction::Start(id)));
        }
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(chooser) = &self.chooser {
            if chooser.window.contains(x, y) {
                return;
            }
            self.chooser = None;
        }
        if let Some(dialog) = self.dialogs.iter_mut().rev().find(|d| d.window.contains(x, y)) {
            if dialog.window.drag_handle(x, y) {
                dialog.drag = Some((x - dialog.window.origin.0, y - dialog.window.origin.1));
            }
            return;
        }
        let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
        if window.accepts(&ctx.state.ui, x, y) && window.drag_handle(x, y) {
            self.drag = Some((x - window.origin.0, y - window.origin.1));
        }
    }

    fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        for dialog in &mut self.dialogs {
            if let Some((dx, dy)) = dialog.drag {
                dialog.window.origin = (x - dx, y - dy);
            }
            dialog.window.hover(x, y, false);
        }
        let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            window.origin = (x - dx, y - dy);
            self.origin = Some(window.origin);
            self.chooser = None;
        }
        window.hover(x, y, false);
        let path = window.hit(x, y).unwrap_or_default();
        let tip = view::tooltip(&path)
            .map(|t| localize(&t, |k| ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(k))))
            .unwrap_or_default();
        if tip != self.info {
            self.info = tip.clone();
            window.caption("info_text", tip);
        }
        let over = path
            .last()
            .is_some_and(|l| l == "user_info_region" || l == "bg_region")
            .then(|| view::row_name(&path).map(str::to_string))
            .flatten();
        if over != self.hovered_row {
            if let Some(previous) = self.hovered_row.take() {
                view::hover_eye(&mut window.root, &previous, false);
            }
            if let Some(row) = over.as_deref() {
                view::hover_eye(&mut window.root, row, true);
            }
            self.hovered_row = over;
        }
    }

    fn wheel(&mut self, x: i32, y: i32, steps: i32) {
        let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
        if window.scroll_at(x, y, -steps * WHEEL_STEP) {
            view::sync_list_scroller(&mut window.root);
            self.scroll = window.root.find(LIST).map_or(0, |l| l.scroll);
        }
    }

    fn submit(&mut self, ctx: &mut Ctx, focus: &Focus) {
        match focus.field {
            FILTER_FIELD => {
                self.filter = focus.text.to_lowercase();
                ctx.state.focus = Some(focus.clone());
            }
            QUERY_FIELD => {
                self.query.text = focus.text.chars().take(QUERY_LIMIT).collect();
                self.search_avatar(ctx);
            }
            INVITE_FIELD => {
                let Some(index) = self.dialogs.iter().position(|d| matches!(d.kind, DialogKind::Invite { .. })) else { return };
                let DialogKind::Invite { ids, .. } = self.dialogs[index].kind.clone() else { return };
                if self.send_invite(ctx, &ids, &focus.text) {
                    self.dialogs.remove(index);
                    ctx.state.focus = None;
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn sync_fields(&mut self, ctx: &mut Ctx) {
        let focus = ctx.state.focus.as_mut().filter(|f| f.owner == NAME);
        let field = focus.as_ref().map(|f| f.field);
        if let Some(focus) = focus
            && focus.field == QUERY_FIELD
            && focus.text.chars().count() > QUERY_LIMIT
        {
            focus.text = focus.text.chars().take(QUERY_LIMIT).collect();
        }
        let typed = ctx.state.focus.as_ref().filter(|f| f.owner == NAME).map(|f| f.text.clone()).unwrap_or_default();
        let mut changed = false;
        if let Some(filter) = self.filter_field.as_mut() {
            let focused = field == Some(FILTER_FIELD);
            let text = if focused { typed.clone() } else { filter.text.clone() };
            changed |= filter.text != text || filter.focused != focused;
            *filter = Field { text, focused };
        }
        let focused = field == Some(QUERY_FIELD);
        let text = if focused { typed.clone() } else { self.query.text.clone() };
        changed |= self.query.text != text || self.query.focused != focused;
        self.query = Field { text, focused };
        let invite_focused = field == Some(INVITE_FIELD);
        for dialog in &mut self.dialogs {
            if let DialogKind::Invite { message, .. } = &dialog.kind {
                let text = if invite_focused { typed.clone() } else { message.clone() };
                dialog.set_message(&text, invite_focused);
            }
        }
        if changed {
            self.dirty = true;
        }
    }

    fn rebuild(&mut self, ctx: &mut Ctx) {
        self.chooser = None;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let options = Self::options(ctx);
        let me = ctx.state.me.as_ref().map_or(0, |m| m.id);
        if let Some(scroll) = self.window.as_ref().and_then(|w| w.root.find(LIST)).map(|l| l.scroll) {
            self.scroll = scroll;
        }
        let state = &mut *ctx.state;
        let mut measure = Measurer { ui, text: &mut state.text, assets: &mut state.assets, texts: &boot.gamedata.texts };
        let input = Input {
            tabs: &self.tabs,
            friends: &mut self.friends,
            requests: &self.requests,
            search: &self.search,
            filter_field: self.filter_field.as_ref(),
            filter: &self.filter,
            query: &self.query,
            me,
            options,
            info: &self.info,
            scroll: self.scroll,
        };
        let Built { root, faces, complete } = view::build(&ui.friend_list, input, &mut measure);
        let mut window = match self.window.take() {
            Some(mut window) => {
                window.replace_root(root);
                window
            }
            None => Window::new(root),
        };
        if complete && !self.prepared {
            self.prepared = true;
            self.tabs.resize((DEFAULT_WINDOW_WIDTH - window.root.rect.w, DEFAULT_WINDOW_HEIGHT - window.root.rect.h));
            self.window = Some(window);
            return self.rebuild(ctx);
        }
        window.set_scalable(self.tabs.selected().is_some());
        window.origin = self.origin.unwrap_or((DEFAULT_LOCATION.0 - window.root.rect.x, DEFAULT_LOCATION.1 - window.root.rect.y));
        self.origin = Some(window.origin);
        crate::windows::autosize(&mut window, ui, &mut state.text);
        if let Some(row) = self.hovered_row.as_deref() {
            view::hover_eye(&mut window.root, row, true);
        }
        self.window = Some(window);
        self.faces = faces;
        self.face_quads.retain(|slot, _| self.faces.iter().any(|f| f.slot == *slot));
        self.dirty = !complete;
    }

    fn draw_faces(&mut self, ctx: &mut Ctx) {
        let Some(window) = self.window.as_ref() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(view) = window.rect_of(LIST) else { return };
        for face in &self.faces {
            if let Portrait::GroupBadge(code) = &face.portrait {
                group_badge::ensure(ctx, code);
            }
        }
        let state = &mut *ctx.state;
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        for face in &self.faces {
            let Some(dest) = window.rect_of(&face.slot) else { continue };
            let local = view.intersect(dest);
            if local.w <= 0 || local.h <= 0 {
                continue;
            }
            let quads = self.face_quads.entry(face.slot.clone()).or_default();
            let image = match &face.portrait {
                Portrait::Avatar(figure) => {
                    faces.user_face(&mut self.composer, &mut state.compositions, &parse_figure(figure), |crop| crop.centred_rows(LIST_FACE_SIZE))
                }
                Portrait::GroupBadge(code) => group_badge::image_for(faces.assets, &state.social, code, true),
            };
            quads.clear();
            quads.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
            let clip = ui::skin::Rect::new(local.x - dest.x, local.y - dest.y, local.w, local.h).intersect(ui::skin::Rect::new(
                0,
                0,
                LIST_FACE_SIZE,
                LIST_FACE_SIZE,
            ));
            for q in quads.iter_mut() {
                *q = q.clip(Clip::Rect { x: clip.x as f32, y: clip.y as f32, w: clip.w as f32, h: clip.h as f32 });
            }
        }
    }
}

fn online_notice(state: &State, friend: &Friend) -> Option<Notification> {
    let gamedata = &state.boot.as_ref()?.gamedata;
    let wanted = match state.preferences.online_indicator {
        OnlineIndicator::Everyone => true,
        OnlineIndicator::RelationshipStatus => friend.relationship_status != NO_RELATIONSHIP,
        OnlineIndicator::Nobody => false,
    };
    if !wanted || !gamedata.variables.boolean(ONLINE_NOTICES) {
        return None;
    }
    let text = gamedata.texts.get(ONLINE_TEXT).unwrap_or_default().fill_param("name", &friend.name);
    let face = NotificationIcon::Face(friend.figure.clone());
    Some(Notification::new(text, NotificationStyle::FriendOnline).icon(face).link(format!("messenger/{}", friend.id)))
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
        ctx.state.social.friend_requests = self.requests.open_count();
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
