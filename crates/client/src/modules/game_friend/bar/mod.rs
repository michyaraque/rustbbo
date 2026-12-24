mod activity;
mod strip;
mod views;

use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::games::CheckGameDirectoryStatus;
use proto::messages::{Friend, FriendActivity, FriendChange, FriendNotification, GetExtendedProfileByName, parse_account_preferences, parse_friend_fragment, parse_friend_update};
use proto::wire::Reader;
use render::Quad;
use ui::layout::Node;

use self::activity::{Activities, News, is_on_game};
use self::strip::{BarFriend, FriendBar, MessengerIcon, Tab, Templates};
use crate::additions::{AdditionUse, FriendMenu};
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Frame, FriendListAction, MessengerAction};
use crate::imaging::portrait::{FaceIcon, Faces, ICON_SIZE};
use crate::imaging::still::{Outcome, Settled};
use crate::modules::game_settings::UiFlag;
use crate::widgets::counter;
use crate::widgets::spotlight::Source;
use crate::windows::{WindowPainter, autosize};

const ALL_FRIENDS: &str = "icon_all_friends";
const REQUESTS_ENABLED: &str = "friendbar.requests.enabled";
const NOTIFICATIONS_ENABLED: &str = "friendbar.notifications.enabled";
const MESSAGE_VIEW: &str = "message_piece";
const COUNTER_CORNER: (i32, i32) = (5, 0);
const LINK: &str = "friendbar";
const CANVAS: i32 = 10;
const BLINK_INTERVAL: f32 = 0.5;
const ACTIONS: [&str; 5] = ["btn_visit", "btn_chat", "button_profile", "region_profile", "button"];

#[derive(Default)]
struct Face {
    friend: Option<i32>,
    slot: String,
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct FriendBarModule {
    friends: Vec<BarFriend>,
    bar: Option<FriendBar>,
    width: i32,
    dirty: bool,
    composer: Composer,
    faces: Vec<Face>,
    faces_ready: Option<Settled>,
    requests: Option<usize>,
    messenger: MessengerIcon,
    blink_clock: f32,
    message: Option<Node>,
    viewed: Option<i32>,
    has_opened: bool,
    last_event: i32,
    is_collapsed: bool,
}

impl ModuleDef<Client> for FriendBarModule {
    const MANIFEST: Manifest = Manifest::new("game_friend_bar").views(views::VIEWS)
        .describe("Online friends along the bottom bar")
        .deps(&["client_toolbar"])
        .autoload(35)
        .packets(&["FriendListFragment", "FriendListUpdate", "FriendNotification", "FindFriendsProcessResult", "AccountPreferences"])
        .layer(96);
}

fn bar_friend(f: Friend) -> Option<BarFriend> {
    f.online.then(|| BarFriend {
        id: f.id,
        figure: parse_figure(&f.figure),
        name: f.name,
        real_name: f.real_name,
        allow_follow: f.following_allowed,
        activities: Activities::default(),
    })
}

fn find_new_friends(ctx: &mut Ctx) {
    ctx.send("FindNewFriends", |_| {});
    ctx.send("EventLog", |w| {
        w.str("Navigation").str("Friend Bar").str("find_friends_btn_click").str("").int(0);
    });
}

fn log_event(ctx: &mut Ctx, kind: &str, action: &str, id: i32) {
    ctx.send("EventLog", |w| {
        w.str("FriendBar").str(kind).str(action).str("").int(id);
    });
}

fn find_friends_answer(ctx: &mut Ctx, success: bool) {
    let (title, summary) = if success {
        ("${friendbar.find.success.title}", "${friendbar.find.success.text}")
    } else {
        ("${friendbar.find.error.title}", "${friendbar.find.error.text}")
    };
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

fn follow_link(ctx: &mut Ctx, link: &str) {
    let mut parts = link.split('/');
    if parts.next() != Some(LINK) {
        return;
    }
    match (parts.next(), parts.next()) {
        (Some("findfriends"), _) => find_new_friends(ctx),
        (Some("user"), Some(name)) => ctx.post(&GetExtendedProfileByName(name.to_owned())),
        _ => {}
    }
}

impl FriendBarModule {
    fn show_collapsed(&mut self, is_collapsed: bool) {
        self.is_collapsed = is_collapsed;
        if let Some(bar) = self.bar.as_mut().filter(|bar| bar.collapsed != is_collapsed) {
            (bar.collapsed, bar.selected) = (is_collapsed, None);
            self.dirty = true;
        }
    }

    fn collapse(&mut self, ctx: &mut Ctx, is_collapsed: bool) {
        self.show_collapsed(is_collapsed);
        if let Some(flags) = ctx.state.preferences.set_flag(UiFlag::FriendBarOpen, !is_collapsed) {
            ctx.send("SetUIFlags", |w| {
                w.int(flags);
            });
        }
    }

    fn apply(&mut self, ctx: &mut Ctx, change: FriendChange) {
        match change {
            FriendChange::Removed(id) => {
                if self.friends.iter().any(|f| f.id == id) {
                    ctx.emit(Event::Messenger(MessengerAction::Close(id)));
                }
                self.friends.retain(|f| f.id != id);
            }
            FriendChange::Added(f) | FriendChange::Updated(f) => {
                let id = f.id;
                let entry = bar_friend(f);
                match (self.friends.iter().position(|f| f.id == id), entry) {
                    (Some(i), Some(e)) => {
                        let activities = std::mem::take(&mut self.friends[i].activities);
                        self.friends[i] = BarFriend { activities, ..e };
                    }
                    (Some(i), None) => {
                        self.friends.remove(i);
                    }
                    (None, Some(e)) => self.friends.push(e),
                    (None, None) => {}
                }
            }
        }
        self.dirty = true;
    }

    fn notify(&mut self, ctx: &mut Ctx, notification: FriendNotification) {
        if !ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(NOTIFICATIONS_ENABLED)) {
            return;
        }
        let Some(index) = self.friends.iter().position(|friend| friend.id == notification.friend_id) else { return };
        let activity = notification.activity;
        if self.message.is_none() {
            self.message = ctx.state.instantiate(MESSAGE_VIEW);
        }
        self.dirty = true;
        let news = self.friends[index].activities.add(notification, ctx.time() * 1000.0);
        if news == News::Repeated && activity == FriendActivity::PlayingGame {
            return;
        }
        let event_id = *self.friends[index].activities.event_id.get_or_insert_with(|| {
            self.last_event += 1;
            self.last_event
        });
        if activity != FriendActivity::FinishedGame {
            self.friends[..=index].rotate_right(1);
        }
        log_event(ctx, activity.event_name(), "notified", event_id);
    }

    fn follow_selection(&mut self, ctx: &mut Ctx) {
        let selected = self.bar.as_ref().and_then(|bar| bar.selected).and_then(|tab| match tab {
            Tab::Friend(id) => Some(id),
            Tab::Find(_) => None,
        });
        if selected == self.viewed {
            return;
        }
        let left = std::mem::replace(&mut self.viewed, selected);
        self.has_opened = selected.is_some();
        for friend in &mut self.friends {
            if Some(friend.id) == left {
                friend.activities.viewed();
            }
            if Some(friend.id) == selected {
                log_event(ctx, "", "clicked", friend.activities.event_id.take().unwrap_or_default());
            }
        }
    }

    fn ask_menu(ctx: &mut Ctx, bar: &FriendBar, tab: Tab) {
        if let (Tab::Friend(friend), Some(beside)) = (tab, bar.window.rect_of(&tab.node_name())) {
            ctx.emit(Event::Addition(AdditionUse::FriendMenuAsked(FriendMenu { friend, beside })));
        }
    }

    fn right_click(&self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(bar) = &self.bar
            && let Some(tab) = bar.tab_at(x, y)
        {
            Self::ask_menu(ctx, bar, tab);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(bar) = self.bar.as_mut() else { return };
        let path = bar.window.hit(x, y).unwrap_or_default();
        let tab = bar.tab_at(x, y);
        let owner = tab.or_else(|| bar.tabs.iter().copied().find(|tab| path.contains(&tab.node_name())));
        if let Some(Tab::Friend(id)) = owner.filter(|_| is_on_game(&bar.window, (x, y), &path)) {
            bar.selected = None;
            self.dirty = true;
            return self.open_games(ctx, id);
        }
        match path.last().map(String::as_str) {
            Some("collapse_left") => return self.collapse(ctx, false),
            Some("collapse_right") => return self.collapse(ctx, true),
            Some("button_left_page") => bar.start = bar.start.saturating_sub(1),
            Some("button_right_page") => bar.start += 1,
            Some(ALL_FRIENDS) => ctx.emit(Event::FriendList(FriendListAction::Toggle)),
            Some("icon_find_friends") => ctx.emit(Event::FriendList(FriendListAction::OpenSearch)),
            Some("icon_messenger") => {
                ctx.emit(Event::Messenger(MessengerAction::Toggle));
                self.messenger.blink = None;
                bar.messenger = self.messenger;
                bar.apply_messenger();
            }
            Some(action) if tab.is_some() && ACTIONS.contains(&action) => {
                Self::act(ctx, action, tab.expect("checked"));
                bar.selected = None;
                self.dirty = true;
                return;
            }
            _ => {
                let Some(tab) = tab else { return };
                bar.selected = if bar.selected == Some(tab) { None } else { Some(tab) };
                self.dirty = true;
                return;
            }
        }
        bar.selected = None;
        self.dirty = true;
    }

    fn open_games(&self, ctx: &mut Ctx, friend_id: i32) {
        let game = self.friends.iter().find(|friend| friend.id == friend_id).and_then(|friend| friend.activities.game());
        ctx.post(&CheckGameDirectoryStatus {});
        ctx.send("EventLog", |w| {
            w.str("Navigation").str("Friend Bar").str("play_snowstorm_btn_click").str(game.unwrap_or_default()).int(self.friends.len() as i32);
        });
    }

    fn act(ctx: &mut Ctx, action: &str, tab: Tab) {
        match (action, tab) {
            ("btn_visit", Tab::Friend(id)) => {
                ctx.send("FollowFriend", |w| {
                    w.int(id);
                });
                ctx.send("EventLog", |w| {
                    w.str("Navigation").str("Friend Bar").str("go.friendbar").str("").int(0);
                });
            }
            ("button_profile" | "region_profile", Tab::Friend(id)) => ctx.send("GetExtendedProfile", |w| {
                w.int(id).bool(true);
            }),
            ("btn_chat", Tab::Friend(id)) => {
                ctx.emit(Event::Messenger(MessengerAction::Start(id)));
                ctx.send("EventLog", |w| {
                    w.str("Navigation").str("Friend Bar").str("chat_btn_click").str("").int(0);
                });
            }
            ("button", Tab::Find(_)) => find_new_friends(ctx),
            _ => {}
        }
    }

    fn press(&mut self, x: i32, y: i32) {
        let Some(bar) = self.bar.as_mut() else { return };
        if bar.selected.is_some() && bar.tab_at(x, y).is_none() {
            bar.selected = None;
            self.dirty = true;
        }
    }

    fn refresh_faces(&mut self, ctx: &mut Ctx) -> bool {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return false };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let offset = ((CANVAS - ICON_SIZE) / 2) as f32;
        let tabs = self.bar.as_ref().map_or(&[][..], |b| b.tabs.as_slice());
        self.faces.resize_with(tabs.len(), Default::default);
        let mut ready = true;
        for (face, tab) in self.faces.iter_mut().zip(tabs) {
            let Tab::Friend(id) = *tab else {
                face.quads.clear();
                continue;
            };
            let Some(friend) = self.friends.iter().find(|f| f.id == id) else { continue };
            if face.friend.replace(id) != Some(id) {
                face.slot = Tab::face_slot(id);
            }
            ready &= faces.icon(&mut self.composer, &friend.figure, FaceIcon::FriendBar, &mut face.quads);
            for q in &mut face.quads {
                *q = q.translated(offset, offset);
            }
        }
        ready
    }
}

impl Module<Client> for FriendBarModule {
    fn update(&mut self, _ctx: &mut Ctx, dt: f32) {
        let Some(phase) = self.messenger.blink else { return };
        self.blink_clock += dt;
        if self.blink_clock < BLINK_INTERVAL {
            return;
        }
        self.blink_clock = 0.0;
        self.messenger.blink = Some(!phase);
        if let Some(bar) = self.bar.as_mut() {
            bar.messenger = self.messenger;
            bar.apply_messenger();
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "FriendListFragment" => {
                if let Ok(fragment) = parse_friend_fragment(r) {
                    if fragment.index == 0 {
                        self.friends.clear();
                    }
                    self.friends.extend(fragment.friends.into_iter().filter_map(bar_friend));
                    self.dirty = true;
                }
            }
            "FriendListUpdate" => {
                for change in parse_friend_update(r).unwrap_or_default() {
                    self.apply(ctx, change);
                }
            }
            "FriendNotification" => {
                if let Ok(Some(notification)) = FriendNotification::parse(r) {
                    self.notify(ctx, notification);
                }
            }
            "AccountPreferences" => {
                if let Ok(preferences) = parse_account_preferences(r) {
                    self.show_collapsed(preferences.ui_flags & UiFlag::FriendBarOpen as i32 == 0);
                }
            }
            "FindFriendsProcessResult" => {
                if let Ok(success) = r.bool() {
                    find_friends_answer(ctx, success);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::ClientLink(link) = event {
            follow_link(ctx, link);
            return;
        }
        match *event {
            Event::Conversations { open, unread } => {
                self.messenger.visible = open > 0;
                self.messenger.blink = match (unread, self.messenger.blink) {
                    (false, _) => None,
                    (true, None) => Some(false),
                    (true, phase) => phase,
                };
                if let Some(bar) = self.bar.as_mut() {
                    bar.messenger = self.messenger;
                    bar.apply_messenger();
                }
            }
            Event::Hover { x, y } => {
                if let Some(bar) = self.bar.as_mut() {
                    bar.hover(x as i32, y as i32);
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::RightClick { x, y } => self.right_click(ctx, x as i32, y as i32),
            Event::Press { x, y } => self.press(x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        self.follow_selection(ctx);
        let is_collapsed = self.is_collapsed;
        let bar = self.bar.get_or_insert_with(|| {
            let mut bar = FriendBar::new(Templates {
                bar: ui.friend_bar.root.clone(),
                friend: ui.friend_tab.root.clone(),
                find: ui.find_tab.root.clone(),
                controls: ui.friend_controls.root.clone(),
                facebook: ui.friend_facebook.root.clone(),
            });
            bar.collapsed = is_collapsed;
            bar
        });
        let (screen_w, screen_h) = ctx.state.screen.size();
        let width = screen_w - ctx.state.hud.toolbar_right;
        if self.dirty || width != self.width {
            bar.rebuild(&self.friends, width, &boot.gamedata, self.message.as_ref().unwrap_or(&Node::default()));
            autosize(&mut bar.window, ui, &mut ctx.state.text);
            self.width = width;
            self.dirty = false;
            self.faces_ready = None;
            self.requests = None;
        }
        let requests = if boot.gamedata.variables.boolean(REQUESTS_ENABLED) { ctx.state.social.friend_requests.len() } else { 0 };
        if self.requests != Some(requests) {
            self.requests = Some(requests);
            if let Some(icon) = bar.window.node_mut(ALL_FRIENDS) {
                counter::pin(icon, requests as i32, ui, &mut ctx.state.text, COUNTER_CORNER);
            }
        }
        let now_ms = ctx.time() * 1000.0;
        for friend in &self.friends {
            if friend.activities.is_bouncing(now_ms) {
                bar.drop_icon(friend, now_ms);
            }
        }
        bar.place(screen_w, screen_h);
        ctx.state.hud.friend_bar = bar.reserved();
        if std::mem::take(&mut self.has_opened)
            && let Some(tab) = bar.selected
        {
            Self::ask_menu(ctx, bar, tab);
        }
        if !self.faces_ready.is_some_and(|settled| settled.holds(&ctx.state.assets)) {
            let outcome = Outcome::when_loaded(self.refresh_faces(ctx));
            self.faces_ready = Settled::after(outcome, &ctx.state.assets);
        }
        let state = &mut *ctx.state;
        let Some(bar) = self.bar.as_mut() else { return };
        let slots: Vec<(&str, &[Quad])> = self.faces.iter().map(|face| (face.slot.as_str(), face.quads.as_slice())).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut bar.window, &mut state.ui);
        state.spotlight.offer(Source::FriendBar, &bar.window);
    }
}

#[cfg(test)]
mod tests {
    use framework::Bus;
    use proto::wire::Writer;

    use super::*;
    use crate::engine::Engine;

    #[test]
    fn it_opens_as_the_player_left_it_and_tells_the_hotel_when_it_changes() {
        let preferences = |ui_flags: i32| {
            let mut out = Vec::new();
            let mut w = Writer::begin(&mut out, 0);
            w.int(100).int(100).int(100).bool(false).bool(false).bool(false).int(ui_flags).int(0);
            w.bool(false).bool(false).bool(false).int(0).bool(false);
            w.finish();
            out[6..].to_vec()
        };
        let mut engine = Engine::new(Default::default(), |_| {});
        let mut bus = Bus::<Client>::default();
        let ctx = &mut Ctx { state: &mut engine.state, bus: &mut bus, module: "test" };
        let mut module = FriendBarModule::default();
        for (flags, is_collapsed) in [(3, false), (2, true), (1, false)] {
            module.packet(ctx, "AccountPreferences", &mut Reader::new(&preferences(flags)));
            assert_eq!(module.is_collapsed, is_collapsed, "{flags}");
        }
        module.collapse(ctx, false);
        module.collapse(ctx, true);
        assert!(module.is_collapsed && !ctx.state.preferences.has_flag(UiFlag::FriendBarOpen));
    }
}
