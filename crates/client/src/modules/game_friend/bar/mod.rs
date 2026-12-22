mod strip;
mod views;

use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{Friend, FriendChange, GetExtendedProfileByName, parse_friend_fragment, parse_friend_update};
use proto::wire::Reader;
use render::Quad;

use self::strip::{BarFriend, FriendBar, MessengerIcon, Tab, Templates};
use crate::host::{Client, Ctx, Event, Frame, FriendListAction, MessengerAction};
use crate::imaging::portrait::{FaceIcon, Faces, ICON_SIZE};
use crate::widgets::counter;
use crate::widgets::spotlight::Source;
use crate::windows::WindowPainter;

const ALL_FRIENDS: &str = "icon_all_friends";
const REQUESTS_ENABLED: &str = "friendbar.requests.enabled";
const COUNTER_CORNER: (i32, i32) = (5, 0);
const LINK: &str = "friendbar";
const CANVAS: i32 = 10;
const BLINK_INTERVAL: f32 = 0.5;
const ACTIONS: [&str; 5] = ["btn_visit", "btn_chat", "button_profile", "region_profile", "button"];

#[derive(Default)]
pub struct FriendBarModule {
    friends: Vec<BarFriend>,
    bar: Option<FriendBar>,
    width: i32,
    dirty: bool,
    composer: Composer,
    faces: Vec<(String, Vec<Quad>)>,
    faces_ready: Option<u64>,
    requests: Option<usize>,
    messenger: MessengerIcon,
    blink_clock: f32,
}

impl ModuleDef<Client> for FriendBarModule {
    const MANIFEST: Manifest = Manifest::new("game_friend_bar").views(views::VIEWS)
        .describe("Online friends along the bottom bar")
        .deps(&["client_toolbar"])
        .autoload(35)
        .packets(&["FriendListFragment", "FriendListUpdate"])
        .layer(96);
}

fn bar_friend(f: Friend) -> Option<BarFriend> {
    f.online.then(|| BarFriend {
        id: f.id,
        figure: parse_figure(&f.figure),
        name: f.name,
        real_name: f.real_name,
        allow_follow: f.following_allowed,
    })
}

fn find_new_friends(ctx: &mut Ctx) {
    ctx.send("FindNewFriends", |_| {});
    ctx.send("EventLog", |w| {
        w.str("Navigation").str("Friend Bar").str("find_friends_btn_click").str("").int(0);
    });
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
                    (Some(i), Some(e)) => self.friends[i] = e,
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

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(bar) = self.bar.as_mut() else { return };
        let path = bar.window.hit(x, y).unwrap_or_default();
        let tab = bar.tab_at(x, y);
        match path.last().map(String::as_str) {
            Some("collapse_left") => bar.collapsed = false,
            Some("collapse_right") => bar.collapsed = true,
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
        for (slot, tab) in self.faces.iter_mut().zip(tabs) {
            let Tab::Friend(id) = *tab else {
                slot.1.clear();
                continue;
            };
            let Some(friend) = self.friends.iter().find(|f| f.id == id) else { continue };
            slot.0 = Tab::face_slot(id);
            ready &= faces.icon(&mut self.composer, &friend.figure, FaceIcon::FriendBar, &mut slot.1);
            for q in &mut slot.1 {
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
            Event::Press { x, y } => self.press(x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let bar = self.bar.get_or_insert_with(|| {
            FriendBar::new(Templates {
                bar: ui.friend_bar.root.clone(),
                friend: ui.friend_tab.root.clone(),
                find: ui.find_tab.root.clone(),
                controls: ui.friend_controls.root.clone(),
                facebook: ui.friend_facebook.root.clone(),
            })
        });
        let (screen_w, screen_h) = ctx.state.screen.size();
        let width = screen_w - ctx.state.hud.toolbar_right;
        if self.dirty || width != self.width {
            bar.rebuild(&self.friends, width);
            self.width = width;
            self.dirty = false;
            self.faces_ready = None;
            self.requests = None;
        }
        let requests = if boot.gamedata.variables.boolean(REQUESTS_ENABLED) { ctx.state.social.friend_requests } else { 0 };
        if self.requests != Some(requests) {
            self.requests = Some(requests);
            if let Some(icon) = bar.window.node_mut(ALL_FRIENDS) {
                counter::pin(icon, requests as i32, ui, &mut ctx.state.text, COUNTER_CORNER);
            }
        }
        bar.place(screen_w, screen_h);
        ctx.state.hud.friend_bar = bar.reserved();
        let epoch = ctx.state.assets.epoch();
        if self.faces_ready != Some(epoch) {
            self.faces_ready = self.refresh_faces(ctx).then_some(epoch);
        }
        let state = &mut *ctx.state;
        let Some(bar) = self.bar.as_mut() else { return };
        let slots: Vec<(&str, &[Quad])> = self.faces.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut bar.window, &mut state.ui);
        state.spotlight.offer(Source::FriendBar, &bar.window);
    }
}
