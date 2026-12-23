mod images;
mod model;
mod picker;
pub(crate) mod time;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ConsoleMessage, GetGroupDetails, GroupDetails, InstantMessageError, MessageHistory, RoomInvite};
use proto::wire::Reader;
use ui::layout::localize;

use self::model::{Context, Conversations, EntryKind, Item, Me, NO_CONVERSATION, Outgoing};
use self::images::Images;
use self::picker::{MessengerPicker, SEARCH_FIELD, UnseenMarks};
use self::view::{Click, Content, MessengerView, Texts};
use crate::session::activity_points::flag;
use crate::host::{Client, Ctx, Event, Focus, Frame, MessengerAction};
use crate::content::localization::Params;
use crate::session::notification::HelpRequest;
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::windows::WindowPainter;

const LINK: &str = "messenger/";
const NAME: &str = "game_messenger";
const MINI_MAIL_ENABLED: &str = "client.minimail.embed.enabled";
const INPUT_FIELD: &str = "input";
const INPUT_WIDGET: &str = "input_widget";
const HABBICON_BUTTON: &str = "habbicon_button";
const MAX_CHARS: usize = 120;
const WHEEL_STEP: i32 = 20;
const SCROLL_TRIGGER_HEIGHT: i32 = 150;
const TIMESTAMP_INTERVAL: f32 = 6e4 / 1e3;

#[derive(Default)]
pub struct Messenger {
    conversations: Option<Conversations>,
    view: Option<MessengerView>,
    input: String,
    focused: bool,
    dirty: bool,
    drag: Option<(i32, i32)>,
    images: Images,
    picker: MessengerPicker,
    following_to_group_room: bool,
    since_refresh: f32,
    reported: Option<(usize, bool)>,
}

impl ModuleDef<Client> for Messenger {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Instant messenger conversations with friends")
        .deps(&["game_friend_list"])
        .autoload(37)
        .layer(113)
        .packets(&["MessengerInit", "NewConsole", "ConsoleMessageHistory", "InstantMessageError", "RoomInvite", "MiniMailNew", "MiniMailUnreadCount", "GroupDetails"]);
}

fn now_ms() -> i64 {
    platform::clock::unix_millis()
}

fn error_key(code: i32) -> Option<&'static str> {
    Some(match code {
        3 => "messenger.error.receivermuted",
        4 => "messenger.error.sendermuted",
        5 => "messenger.error.offline",
        6 => "messenger.error.notfriend",
        7 => "messenger.error.busy",
        8 => "messenger.error.receiverhasnochat",
        9 => "messenger.error.senderhasnochat",
        10 => "messenger.error.offline_failed",
        11 => "messenger.error.not_group_member",
        12 => "messenger.error.not_group_admin",
        13 => "messenger.error.sender_im_unavailable",
        14 => "messenger.error.recipient_im_unavailable",
        _ => return None,
    })
}

struct GameTexts<'a> {
    texts: &'a assets::gamedata::Variables,
    now: i64,
}

impl Texts for GameTexts<'_> {
    fn time(&self, at: i64) -> String {
        time::friendly_time(|k| self.texts.get(k), (self.now - at.abs()) as f64 / 1000.0)
    }

    fn localize(&self, text: &str) -> String {
        localize(text, |k| self.texts.get(k))
    }
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string())
}

fn mini_mail_enabled(ctx: &Ctx) -> bool {
    ctx.state.boot.as_ref().is_some_and(|b| flag(&b.gamedata.variables, MINI_MAIL_ENABLED))
}

fn me(ctx: &Ctx) -> Me {
    ctx.state.me.as_ref().map_or(Me { id: 0, name: String::new(), figure: String::new() }, |m| Me {
        id: m.id,
        name: m.name.clone(),
        figure: m.figure.clone(),
    })
}

impl Messenger {
    fn with<R>(&mut self, ctx: &mut Ctx, f: impl FnOnce(&mut Conversations, &Context) -> R) -> Option<R> {
        let conversations = self.conversations.as_mut()?;
        let me = me(ctx);
        let cx = Context { friends: &ctx.state.friends, me: &me, now: now_ms() };
        let result = f(conversations, &cx);
        self.dirty = true;
        Some(result)
    }

    fn flush(&mut self, ctx: &mut Ctx, unread_allowed: bool) {
        let Some(conversations) = self.conversations.as_mut() else { return };
        for out in std::mem::take(&mut conversations.outgoing) {
            match out {
                Outgoing::History { chat, before } => ctx.send("GetMessengerHistory", |w| {
                    w.int(chat).str(&before);
                }),
                Outgoing::Message { chat, text, confirmation } => ctx.send("SendMsg", |w| {
                    w.int(chat).str(&text).int(confirmation);
                }),
                Outgoing::Habbicon { chat, id, confirmation } => ctx.send("SendHabbicon", |w| {
                    w.int(chat).int(id).int(confirmation);
                }),
                Outgoing::SentSound => ctx.emit(Event::Sound(SoundRequest::Play(Cue::MessageSent))),
            }
        }
        let report = (conversations.visible_count(), conversations.has_unread() && unread_allowed);
        if self.reported != Some(report) {
            self.reported = Some(report);
            ctx.emit(Event::Conversations { open: report.0, unread: report.1 });
        }
    }

    fn action(&mut self, ctx: &mut Ctx, action: MessengerAction) {
        match action {
            MessengerAction::Start(id) => {
                self.with(ctx, |c, cx| {
                    c.start(cx, id, true, None);
                    c.show(true);
                });
                self.flush(ctx, false);
                return;
            }
            MessengerAction::Toggle => {
                let open = self.conversations.as_mut().map(|c| {
                    c.toggle();
                    c.open
                });
                let Some(open) = open else { return };
                self.dirty = true;
                ctx.send("EventLog", |w| {
                    w.str("Toolbar").str("MESSENGER").str(if open { "open" } else { "close" }).str("").int(0);
                });
            }
            MessengerAction::Close(id) => {
                self.with(ctx, |c, cx| c.hide(cx, id));
            }
        }
        self.flush(ctx, true);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.picker.contains(x, y) {
            if let Some(id) = self.picker.click(ctx, x, y) {
                self.send_habbicon(ctx, id);
            }
            return;
        }
        let click = self.view.as_ref().filter(|v| v.window.visible && v.window.accepts(&ctx.state.ui, x, y)).and_then(|v| {
            let path = v.window.hit(x, y)?;
            view::classify(&path)
        });
        if click != Some(Click::Habbicon) {
            self.picker.hide(ctx, UnseenMarks::Reset);
        }
        let Some(click) = click else { return };
        let current = self.conversations.as_ref().map_or(NO_CONVERSATION, |c| c.current);
        match click {
            Click::Avatar(id) => {
                self.with(ctx, |c, cx| c.select(cx, id));
            }
            Click::ScrollLeft => {
                if let Some(c) = self.conversations.as_mut().filter(|c| c.first_visible > 0) {
                    c.first_visible -= 1;
                }
            }
            Click::ScrollRight => {
                let overflow = self.view.as_ref().is_some_and(|v| v.overflow);
                if let Some(c) = self.conversations.as_mut().filter(|_| overflow) {
                    c.first_visible += 1;
                }
            }
            Click::CloseConversation => {
                self.with(ctx, |c, cx| c.hide(cx, current));
            }
            Click::Follow if current > 0 => {
                ctx.send("FollowFriend", |w| {
                    w.int(current);
                });
                ctx.send("EventLog", |w| {
                    w.str("Navigation").str("IM").str("go.im").str("").int(0);
                });
            }
            Click::Profile if current > 0 => ctx.send("GetExtendedProfile", |w| {
                w.int(current).bool(true);
            }),
            Click::Follow if current < 0 => {
                self.following_to_group_room = true;
                ctx.post(&GetGroupDetails { group_id: -current, open: false });
            }
            Click::Profile if current < 0 => ctx.post(&GetGroupDetails { group_id: -current, open: true }),
            Click::Follow | Click::Profile => {}
            Click::Report if current > 0 => ctx.emit(Event::Help(HelpRequest::ReportInstantMessages { user_id: current })),
            Click::Report => {}
            Click::Habbicon => self.picker.toggle(ctx),
            Click::Close => {
                if let Some(c) = self.conversations.as_mut() {
                    c.open = false;
                }
            }
            Click::Input => ctx.state.focus = Some(Focus::new(NAME, INPUT_FIELD, self.input.clone())),
            Click::Submit => {
                let text = std::mem::take(&mut self.input);
                self.submit(ctx, &text);
            }
            Click::Sender(index) => {
                let sender = self.conversations.as_ref().and_then(|c| match c.items.get(index) {
                    Some(Item::Bubble(b)) => Some(b.sender_id),
                    _ => None,
                });
                if let Some(id) = sender.filter(|id| *id > 0) {
                    ctx.send("GetExtendedProfile", |w| {
                        w.int(id).bool(true);
                    });
                }
            }
        }
        self.dirty = true;
        self.flush(ctx, true);
    }

    fn submit(&mut self, ctx: &mut Ctx, text: &str) {
        self.input.clear();
        if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, INPUT_FIELD)) {
            focus.text.clear();
        }
        self.with(ctx, |c, cx| c.send(cx, text));
        self.flush(ctx, true);
    }

    fn send_habbicon(&mut self, ctx: &mut Ctx, id: i32) {
        if self.with(ctx, |c, cx| c.send_habbicon(cx, id)) == Some(true) {
            self.flush(ctx, true);
            ctx.state.habbicons.store.note_used(id);
        }
    }

    fn announce(&self, ctx: &mut Ctx) {
        if self.conversations.as_ref().is_some_and(|c| !c.open) {
            ctx.emit(Event::Sound(SoundRequest::Play(Cue::MessageReceived)));
        }
    }

    fn wheel(&mut self, ctx: &mut Ctx, x: i32, y: i32, steps: i32) {
        if self.picker.wheel(x, y, steps) {
            return;
        }
        let Some(view) = self.view.as_mut().filter(|v| v.window.visible) else { return };
        if !view.window.scroll_at(x, y, -steps * WHEEL_STEP) {
            return;
        }
        let Some(list) = view.conversation() else { return };
        if list.scroll > SCROLL_TRIGGER_HEIGHT {
            return;
        }
        self.add_missing(ctx);
    }

    fn add_missing(&mut self, ctx: &mut Ctx) {
        let gap = self.view.as_ref().and_then(|v| v.conversation()).map(|l| (l.extent - l.scroll, l.extent <= l.rect.h));
        self.with(ctx, |c, cx| c.scroll_back(cx, false));
        self.rebuild(ctx);
        if let (Some((gap, fits)), Some(view)) = (gap, self.view.as_mut()) {
            if fits {
                view.scroll_to_end();
            } else if let Some(list) = view.conversation_mut() {
                list.scroll = (list.extent - gap).max(0);
                view.window.arrange();
            }
        }
        self.flush(ctx, true);
    }

    fn rebuild(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let Some(conversations) = self.conversations.as_mut() else { return };
        let view = self.view.get_or_insert_with(|| MessengerView::new(&ui.messenger));
        let friend = ctx.state.friends.get(&conversations.current);
        let name = friend.as_ref().map(|f| f.name.clone()).unwrap_or_default();
        let texts = GameTexts { texts: &boot.gamedata.texts, now: now_ms() };
        let content = Content {
            avatars: &conversations.avatars,
            first_visible: conversations.first_visible,
            current: conversations.current,
            items: &conversations.items,
            title: text(ctx, "messenger.window.title").fill_param("open_chat_count", &conversations.visible_count().to_string()),
            separator: (conversations.current < 0 || friend.is_some())
                .then(|| text(ctx, "messenger.window.separator").fill_param("friend_name", &name)),
            input: &self.input,
            focused: self.focused,
            empty_message: text(ctx, "messenger.window.input.default").fill_param("friend_name", &name),
            submit: texts.localize("${widgets.chatinput.say}"),
        };
        view.refresh(&content, &texts);
        view.window.visible = conversations.open;
        self.images.rebuild(&conversations.avatars, &conversations.items, &view.habbicons, &me(ctx));
        let state = &mut *ctx.state;
        crate::windows::autosize(&mut view.window, ui, &mut state.text);
        view.fit_bubbles();
        if std::mem::take(&mut conversations.scroll_to_end) {
            view.scroll_to_end();
        }
        self.dirty = false;
        self.since_refresh = 0.0;
    }

    fn sync_input(&mut self, ctx: &mut Ctx) {
        let focus = ctx.state.focus.as_mut().filter(|f| f.is(NAME, INPUT_FIELD));
        let focused = focus.is_some();
        if let Some(focus) = focus {
            if focus.text.chars().count() > MAX_CHARS {
                focus.text = focus.text.chars().take(MAX_CHARS).collect();
            }
            if focus.text != self.input {
                self.input = focus.text.clone();
                self.dirty = true;
            }
        }
        if focused != self.focused {
            self.focused = focused;
            self.dirty = true;
        }
    }
}

impl Module<Client> for Messenger {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "MessengerInit" => {
                self.conversations = Some(Conversations::new());
                self.dirty = true;
            }
            "MiniMailNew" | "MiniMailUnreadCount" if !mini_mail_enabled(ctx) => return,
            "MiniMailNew" => {
                let count = ctx.state.pending.mini_mail() + 1;
                ctx.state.pending.set_mini_mail(count);
                ctx.emit(Event::Sound(SoundRequest::Play(Cue::MessageReceived)));
            }
            "GroupDetails" => {
                if !std::mem::take(&mut self.following_to_group_room) {
                    return;
                }
                let Ok(group) = GroupDetails::parse(r) else { return };
                ctx.emit(Event::RoomSessionStarted { room_id: group.room_id });
                ctx.send("OpenFlatConnection", |w| {
                    w.int(group.room_id).str("").int(-1);
                });
                return;
            }
            "MiniMailUnreadCount" => {
                if let Ok(count) = r.int() {
                    ctx.state.pending.set_mini_mail(count);
                }
            }
            "NewConsole" => {
                let Ok(message) = ConsoleMessage::parse(r) else { return };
                let is_own = message.confirmation_id > 0;
                self.with(ctx, |c, cx| c.console_message(cx, message));
                if !is_own {
                    self.announce(ctx);
                }
            }
            "ConsoleMessageHistory" => {
                let Ok(history) = MessageHistory::parse(r) else { return };
                let current = self.with(ctx, |c, cx| c.history(cx, history.chat_id, history.entries)).unwrap_or(false);
                if current {
                    self.add_missing(ctx);
                }
            }
            "InstantMessageError" => {
                let Ok(error) = InstantMessageError::parse(r) else { return };
                let Some(key) = error_key(error.error_code) else { return };
                let notice =
                    if error.message.is_empty() { format!("${{{key}}}") } else { format!("{}: {}", text(ctx, key), error.message) };
                self.with(ctx, |c, cx| c.notice(cx, error.user_id, EntryKind::Notification, notice, false));
            }
            "RoomInvite" => {
                let Ok(invite) = RoomInvite::parse(r) else { return };
                let notice = format!("{} {}", text(ctx, "messenger.invitation"), invite.text);
                self.with(ctx, |c, cx| c.notice(cx, invite.sender_id, EntryKind::Invitation, notice, true));
                self.announce(ctx);
            }
            _ => return,
        }
        self.flush(ctx, true);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Messenger(action) => self.action(ctx, *action),
            Event::PrivateMessage { chat, text } => {
                self.with(ctx, |c, cx| {
                    c.start(cx, *chat, false, None);
                    c.send_to(cx, *chat, text);
                    c.outgoing.retain(|out| *out != Outgoing::SentSound);
                });
                self.flush(ctx, true);
            }
            Event::ClientLink(link) => {
                if let Some(id) = link.strip_prefix(LINK).and_then(|id| id.split('/').next()?.parse().ok()) {
                    self.action(ctx, MessengerAction::Start(id));
                }
            }
            Event::FriendOnline { id, online } => {
                let (id, online) = (*id, *online);
                self.with(ctx, |c, cx| c.set_online(cx, id, online));
                self.flush(ctx, true);
            }
            Event::Click { x, y } => self.click(ctx, *x as i32, *y as i32),
            Event::Press { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                if self.picker.contains(x, y) {
                    return;
                }
                let Some(view) = self.view.as_ref().filter(|v| v.window.visible && v.window.accepts(&ctx.state.ui, x, y)) else { return };
                self.picker.raise();
                if view.window.drag_handle(x, y) {
                    self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
                }
            }
            Event::Release { .. } => self.drag = None,
            Event::Hover { x, y } => {
                self.picker.hover(*x as i32, *y as i32);
                let Some(view) = self.view.as_mut().filter(|v| v.window.visible) else { return };
                if let Some((dx, dy)) = self.drag {
                    view.window.origin = (*x as i32 - dx, *y as i32 - dy);
                }
                view.window.hover(*x as i32, *y as i32, false);
            }
            Event::Wheel { steps, x, y } => self.wheel(ctx, *x as i32, *y as i32, *steps),
            Event::Cancel { focus } if focus.is(NAME, SEARCH_FIELD) => self.picker.cancel(ctx),
            Event::Submit { focus } if focus.is(NAME, INPUT_FIELD) => {
                let text = focus.text.clone();
                self.submit(ctx, &text);
            }
            _ => {}
        }
    }

    fn update(&mut self, _ctx: &mut Ctx, dt: f32) {
        self.since_refresh += dt;
        if self.since_refresh >= TIMESTAMP_INTERVAL {
            self.dirty = true;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.sync_input(ctx);
        let open = self.conversations.as_ref().is_some_and(|c| c.open);
        if !open {
            if let Some(view) = self.view.as_mut() {
                view.window.visible = false;
            }
            self.picker.hide(ctx, UnseenMarks::Reset);
            return;
        }
        if self.dirty || self.view.is_none() {
            self.rebuild(ctx);
        }
        let Some(view) = self.view.as_mut() else { return };
        self.images.refresh(ctx, view);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let slots = self.images.slots();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut view.window, &mut state.ui);
        if view.window.take_resize().is_some() {
            view.follow_frame();
            self.dirty = true;
        }
        let (button, input) = (view.window.rect_of(HABBICON_BUTTON), view.window.rect_of(INPUT_WIDGET));
        self.picker.draw(ctx, frame, button, input);
    }
}
