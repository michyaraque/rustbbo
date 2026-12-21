mod click;
mod compose;
mod data;
mod links;
mod markup;
mod messages;
mod rows;
mod settings;
mod texts;
mod top;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ForumData, ForumListCode, ForumMessage, ForumMessageState, ForumMessageUpdate, ForumThread, ForumThreadUpdate, ForumThreads,
    ForumsList, GetExtendedProfile, GetForumStats, GetForumsList, GetMessages, GetThread, GetThreads, GetUnreadForumsCount,
    ModerateMessage, ModerateThread, NotificationDialog, ReadMarker, ThreadMessages, UpdateForumReadMarker, UpdateThread,
};
use proto::wire::Reader;
use ui::window::Window;

use self::click::{Click, MessageAction, ThreadAction};
use self::compose::{COOLDOWN, Compose, Draft};
use self::data::{MessagesPage, PAGE_SIZE, ReadMarks, ThreadsPage, Turn};
use self::links::ForumLink;
use self::rows::Look;
use self::settings::SettingsWindow;
use self::texts::Texts;
use self::window::{ForumWindow, Page};
use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::session::notification::HelpRequest;
use crate::windows::panel::{self, Drag};

const POLL_PERIOD: &str = "groupforum.poll.period";
const DEFAULT_PERIOD: f64 = 300.0;
const ACCESS_DENIED: &str = "forums.error.access_denied";
const HELP_BUTTON: &str = "header_button_help";
const HELP_LINK: &str = "habbopages/forums";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Destination {
    thread_id: i32,
    row: i32,
}

#[derive(Default)]
pub struct Forums {
    next_poll: Option<f64>,
    requested_list: Option<ForumListCode>,
    requested_group: Option<i32>,
    forum: Option<ForumData>,
    marks: ReadMarks,
    forums: Option<ForumsList>,
    threads: Option<ThreadsPage>,
    messages: Option<MessagesPage>,
    current_thread: Option<i32>,
    destination: Option<Destination>,
    last_post: Option<f64>,
    unread: i32,
    view: Option<ForumWindow>,
    compose: Option<Compose>,
    settings: Option<SettingsWindow>,
    drags: [Drag; 3],
    seen: Vec<&'static str>,
}

impl ModuleDef<Client> for Forums {
    const MANIFEST: Manifest = Manifest::new("game_group_forums")
        .views(views::VIEWS)
        .describe("Group forums: lists, threads, messages, composing, moderation, settings and unread count")
        .deps(&["game_group_info"])
        .autoload(42)
        .layer(113)
        .packets(&[
            "ForumsList",
            "ForumData",
            "ForumThreads",
            "ThreadMessages",
            "PostThread",
            "PostMessage",
            "UpdateThread",
            "UpdateMessage",
            "UnreadForumsCount",
        ]);
}

fn with_look<T>(ctx: &mut Ctx, action: impl FnOnce(&mut Look) -> T) -> Option<T> {
    let boot = ctx.state.boot.clone()?;
    Some(action(&mut Look { ui: &boot.content.ui, texts: Texts(&boot.gamedata), cache: &mut ctx.state.text }))
}

fn release_focus(ctx: &mut Ctx) {
    if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == compose::OWNER) {
        ctx.state.focus = None;
    }
}

fn open_group(ctx: &mut Ctx, group_id: i32) {
    ctx.emit(Event::ClientLink(format!("group/{group_id}")));
}

impl Forums {
    fn poll(&mut self, ctx: &mut Ctx) {
        let period = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(POLL_PERIOD)).and_then(|v| v.trim().parse().ok());
        self.next_poll = Some(ctx.time() + period.unwrap_or(DEFAULT_PERIOD));
        if self.view.is_some() {
            ctx.post(&GetForumsList { list_code: ForumListCode::MyForums.to_wire(), start_index: 0, amount: PAGE_SIZE });
        } else {
            ctx.post(&GetUnreadForumsCount);
        }
    }

    fn set_unread(&mut self, ctx: &mut Ctx, count: i32) {
        self.unread = count;
        ctx.state.pending.set_forums(count);
        if let Some(view) = self.view.as_mut() {
            with_look(ctx, |look| view.set_unread_forums(count, look));
        }
    }

    fn mark_forum_read(&mut self, ctx: &mut Ctx) {
        if let Some(forum) = &self.forum
            && self.marks.latest_message > forum.summary.last_read_message_id()
        {
            let marker = ReadMarker { group_id: forum.summary.group_id, last_message_id: self.marks.latest_message, all_read: false };
            ctx.post(&UpdateForumReadMarker(vec![marker]));
        }
        self.marks = ReadMarks::default();
    }

    fn mark_whole_forum_read(&mut self, ctx: &mut Ctx) {
        if let Some(forum) = &self.forum {
            let latest = self.marks.latest_message;
            let last_message_id = latest.max(forum.summary.total_messages);
            let marker = ReadMarker { group_id: forum.summary.group_id, last_message_id, all_read: latest == 0 };
            ctx.post(&UpdateForumReadMarker(vec![marker]));
        }
        self.marks = ReadMarks::default();
    }

    fn mark_list_read(&mut self, ctx: &mut Ctx) {
        let Some(list) = &self.forums else { return };
        let markers: Vec<ReadMarker> = list
            .forums
            .iter()
            .filter(|forum| forum.unread_messages > 0)
            .map(|forum| ReadMarker { group_id: forum.group_id, last_message_id: forum.total_messages, all_read: true })
            .collect();
        if !markers.is_empty() {
            ctx.post(&UpdateForumReadMarker(markers));
            self.set_unread(ctx, 0);
        }
    }

    fn open_list(&mut self, ctx: &mut Ctx, code: ForumListCode, start_index: i32) {
        self.mark_forum_read(ctx);
        (self.requested_list, self.requested_group) = (Some(code), None);
        ctx.post(&GetForumsList { list_code: code.to_wire(), start_index, amount: PAGE_SIZE });
    }

    fn request_forum(&mut self, ctx: &mut Ctx, group_id: i32) {
        self.mark_forum_read(ctx);
        (self.requested_list, self.requested_group) = (None, Some(group_id));
        ctx.post(&GetForumStats { group_id });
    }

    fn open_forum(&mut self, ctx: &mut Ctx, group_id: i32) {
        self.request_forum(ctx, group_id);
        ctx.post(&GetThreads { group_id, start_index: 0, amount: PAGE_SIZE });
    }

    fn go_to(&mut self, ctx: &mut Ctx, group_id: i32, thread_id: i32, index: i32) {
        self.destination = Some(Destination { thread_id, row: index.rem_euclid(PAGE_SIZE) });
        let start_index = index.div_euclid(PAGE_SIZE) * PAGE_SIZE;
        ctx.post(&GetMessages { group_id, thread_id, start_index, amount: PAGE_SIZE });
    }

    fn follow(&mut self, ctx: &mut Ctx, link: ForumLink) {
        match link {
            ForumLink::List(code) => self.open_list(ctx, code, 0),
            ForumLink::Forum(group_id) => {
                self.forums = None;
                self.open_forum(ctx, group_id);
            }
            ForumLink::Message { group_id, thread_id, index } => {
                self.forums = None;
                self.request_forum(ctx, group_id);
                ctx.post(&GetThread { group_id, thread_id });
                self.go_to(ctx, group_id, thread_id, index);
            }
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.mark_forum_read(ctx);
        self.view = None;
        self.forum = None;
        (self.requested_list, self.requested_group) = (None, None);
    }

    fn view(&mut self, ctx: &mut Ctx) -> Option<&mut ForumWindow> {
        if self.view.is_none() {
            let unread = self.unread;
            self.view = with_look(ctx, |look| {
                let mut view = ForumWindow::new(look.ui);
                view.set_unread_forums(unread, look);
                view
            });
        }
        self.view.as_mut()
    }

    fn on_list(&mut self, ctx: &mut Ctx, mut list: ForumsList) {
        if let Some(forum) = self.forum.as_ref().filter(|_| self.marks.latest_message > 0) {
            data::update_unread(&mut list, &forum.summary, self.marks.latest_message);
        }
        if data::is_own_list(&list) {
            self.set_unread(ctx, data::unread_forums(&list));
        }
        if self.requested_list == Some(ForumListCode::from_wire(list.list_code)) {
            if let Some(view) = self.view(ctx) {
                with_look(ctx, |look| view.show_forums(&list, look));
            }
            self.forums = Some(list);
        }
    }

    fn on_forum(&mut self, ctx: &mut Ctx, forum: ForumData) {
        if self.requested_group != Some(forum.summary.group_id) {
            return;
        }
        if forum.can_read() {
            self.marks.latest_message = forum.summary.last_read_message_id();
            self.forum = Some(forum);
            return;
        }
        if self.view.is_some() {
            self.close(ctx);
        }
        self.forum = None;
        self.requested_group = None;
        let message = with_look(ctx, |look| look.texts.error("read", &forum.read_error)).unwrap_or_default();
        ctx.emit(Event::NotificationDialog(NotificationDialog {
            kind: ACCESS_DENIED.into(),
            parameters: vec![("message".into(), message)],
        }));
    }

    fn is_current(&self, group_id: i32) -> bool {
        self.forum.as_ref().is_some_and(|forum| forum.summary.group_id == group_id)
    }

    fn on_threads(&mut self, ctx: &mut Ctx, list: ForumThreads) {
        let Some(forum) = self.forum.clone().filter(|forum| forum.summary.group_id == list.group_id) else { return };
        let threads = ThreadsPage { total: forum.summary.total_threads, start: list.start_index, threads: list.threads };
        let marks = self.marks.clone();
        if let Some(view) = self.view(ctx) {
            with_look(ctx, |look| view.show_threads(&forum, &threads, &marks, look));
        }
        self.threads = Some(threads);
    }

    fn on_messages(&mut self, ctx: &mut Ctx, list: ThreadMessages) {
        let Some(forum) = self.forum.clone().filter(|forum| forum.summary.group_id == list.group_id) else { return };
        if self.threads.is_none() {
            return;
        }
        self.current_thread = Some(list.thread_id);
        let Some(thread) = self.threads.as_ref().and_then(|threads| threads.find(list.thread_id)).cloned() else { return };
        let page = MessagesPage { thread_id: list.thread_id, start: list.start_index, total: thread.messages, messages: list.messages };
        let read_index = self.marks.last_index(&thread);
        let destination = self.destination.take_if(|target| target.thread_id == thread.thread_id && target.row > 0);
        if let Some(view) = self.view(ctx) {
            with_look(ctx, |look| view.show_messages(&forum, &thread, &page, read_index, look));
            if let Some(Destination { row, .. }) = destination {
                view.reveal(row as usize);
            }
        }
        if let Some(last) = page.messages.last() {
            self.read(ctx, last.message_id, thread.thread_id, last.message_index);
        }
        self.messages = Some(page);
    }

    fn read(&mut self, ctx: &mut Ctx, message_id: i32, thread_id: i32, index: i32) {
        if !self.marks.read(message_id, thread_id, index) {
            return;
        }
        let (Some(list), Some(forum)) = (self.forums.as_mut(), self.forum.as_ref()) else { return };
        data::update_unread(list, &forum.summary, message_id);
        if data::is_own_list(list) {
            let unread = data::unread_forums(list);
            self.set_unread(ctx, unread);
        }
    }

    fn close_compose(&mut self, ctx: &mut Ctx) {
        self.compose = None;
        release_focus(ctx);
    }

    fn on_posted_thread(&mut self, ctx: &mut Ctx, update: &ForumThreadUpdate) {
        self.close_compose(ctx);
        let thread = &update.thread;
        if self.is_current(update.group_id) {
            self.read(ctx, thread.last_message_id, thread.thread_id, thread.messages - 1);
        }
        if let Some(listed) = self.forums.as_mut().and_then(|list| list.forums.iter_mut().find(|forum| forum.group_id == update.group_id)) {
            listed.add_new_thread(thread);
        }
        if self.view.is_some() && self.is_current(update.group_id) {
            ctx.post(&GetThreads { group_id: update.group_id, start_index: 0, amount: PAGE_SIZE });
        }
    }

    fn on_posted_message(&mut self, ctx: &mut Ctx, update: &ForumMessageUpdate) {
        self.close_compose(ctx);
        let (group_id, thread_id) = (update.group_id, update.thread_id);
        if self.view.is_some() && self.current_thread == Some(thread_id) && self.is_current(group_id) {
            let index = update.message.message_index;
            ctx.post(&GetMessages { group_id, thread_id, start_index: index - index.rem_euclid(PAGE_SIZE), amount: PAGE_SIZE });
        }
    }

    fn on_thread(&mut self, ctx: &mut Ctx, update: ForumThreadUpdate) {
        let Some(forum) = self.forum.as_ref().filter(|forum| forum.summary.group_id == update.group_id) else { return };
        let thread = update.thread;
        let known = self.threads.as_mut().and_then(|threads| threads.replace(thread.clone()));
        match (known, self.view.as_mut()) {
            (Some(index), Some(view)) => {
                with_look(ctx, |look| view.update_thread(index, &thread, forum, &self.marks, look));
            }
            _ => self.threads = Some(ThreadsPage { total: 1, start: 0, threads: vec![thread] }),
        }
    }

    fn on_message(&mut self, ctx: &mut Ctx, update: ForumMessageUpdate) {
        let Some(forum) = self.forum.as_ref().filter(|forum| forum.summary.group_id == update.group_id) else { return };
        if self.current_thread != Some(update.thread_id) {
            return;
        }
        let Some(page) = self.messages.as_mut() else { return };
        if let (Some(index), Some(view)) = (page.replace(update.message), self.view.as_mut()) {
            with_look(ctx, |look| view.update_message(index, page, forum, look));
        }
    }

    fn turn(&mut self, ctx: &mut Ctx, turn: Turn) {
        let Some(view) = self.view.as_mut() else { return };
        let Some(page) = view.pages.turned(turn) else { return };
        let start_index = page * PAGE_SIZE;
        view.pages.current = page;
        let group_id = self.forum.as_ref().map(|forum| forum.summary.group_id);
        match (view.page, group_id) {
            (Page::Forums, _) => {
                if let Some(code) = self.forums.as_ref().map(|list| ForumListCode::from_wire(list.list_code)) {
                    self.open_list(ctx, code, start_index);
                }
            }
            (Page::Threads, Some(group_id)) => ctx.post(&GetThreads { group_id, start_index, amount: PAGE_SIZE }),
            (Page::Messages, Some(group_id)) => {
                if let Some(thread_id) = self.messages.as_ref().map(|page| page.thread_id) {
                    ctx.post(&GetMessages { group_id, thread_id, start_index, amount: PAGE_SIZE });
                }
            }
            (Page::Threads | Page::Messages, None) => {}
        }
    }

    fn back(&mut self, ctx: &mut Ctx) {
        match self.view.as_ref().map(|view| view.page) {
            Some(Page::Messages) => {
                if let (Some(forum), Some(threads)) = (&self.forum, &self.threads) {
                    ctx.post(&GetThreads { group_id: forum.summary.group_id, start_index: threads.start, amount: PAGE_SIZE });
                }
            }
            Some(Page::Threads) => {
                self.mark_whole_forum_read(ctx);
                match self.forums.as_ref().map(|list| (ForumListCode::from_wire(list.list_code), list.start_index)) {
                    Some((code, start)) => self.open_list(ctx, code, start),
                    None => self.close(ctx),
                }
            }
            Some(Page::Forums) => {
                self.mark_list_read(ctx);
                self.close(ctx);
            }
            None => {}
        }
    }

    fn beside(&self) -> (i32, i32) {
        self.view.as_ref().map_or((0, 0), |view| {
            let bounds = view.window.bounds();
            (bounds.x + bounds.w, bounds.y)
        })
    }

    fn write(&mut self, ctx: &mut Ctx, quoted: Option<ForumMessage>) {
        let Some(forum) = &self.forum else { return };
        let replying = self.view.as_ref().is_some_and(|view| view.page == Page::Messages);
        let page = self.messages.as_ref().filter(|_| replying);
        let thread = page.zip(self.threads.as_ref()).and_then(|(page, threads)| threads.find(page.thread_id));
        let draft = Draft { forum, thread, quoted: quoted.as_ref() };
        let (beside, width) = (self.beside(), ctx.state.screen.size().0);
        let compose = self.compose.take();
        self.compose = with_look(ctx, |look| match compose {
            Some(mut compose) => {
                compose.focus(draft, look.texts);
                compose
            }
            None => Compose::new(draft, beside, width, look),
        });
        if let (Some(compose), Some(focus)) = (&self.compose, ctx.state.focus.as_mut().filter(|focus| focus.owner == compose::OWNER)) {
            compose.text(focus.field).clone_into(&mut focus.text);
        }
    }

    fn open_settings(&mut self, ctx: &mut Ctx) {
        let Some(forum) = &self.forum else { return };
        if let Some(settings) = self.settings.as_mut() {
            settings.focus(forum);
            return;
        }
        let (beside, width) = (self.beside(), ctx.state.screen.size().0);
        self.settings = with_look(ctx, |look| SettingsWindow::new(forum, beside, width, look));
    }

    fn thread_action(&mut self, ctx: &mut Ctx, thread_id: i32, action: ThreadAction) {
        let (Some(forum), Some(thread)) = (&self.forum, self.threads.as_ref().and_then(|threads| threads.find(thread_id))) else { return };
        let group_id = forum.summary.group_id;
        let flags = |ForumThread { sticky, locked, .. }: &ForumThread| (*sticky, *locked);
        let (sticky, locked) = flags(thread);
        match action {
            ThreadAction::Open => {
                let index = self.marks.first_unread(thread);
                self.go_to(ctx, group_id, thread_id, index);
            }
            ThreadAction::Report => ctx.emit(Event::Help(HelpRequest::ReportForumThread { group_id, thread_id })),
            ThreadAction::Lock => ctx.post(&UpdateThread { group_id, thread_id, sticky, locked: !locked }),
            ThreadAction::Pin => ctx.post(&UpdateThread { group_id, thread_id, sticky: !sticky, locked }),
            ThreadAction::Delete => {
                let state = moderated(ForumMessageState::from_wire(thread.state), forum);
                ctx.post(&ModerateThread { group_id, thread_id, state });
            }
        }
    }

    fn message_action(&mut self, ctx: &mut Ctx, message_id: i32, action: MessageAction) {
        let (Some(forum), Some(page)) = (&self.forum, &self.messages) else { return };
        let Some(message) = page.find(message_id) else { return };
        let (group_id, thread_id) = (forum.summary.group_id, page.thread_id);
        match action {
            MessageAction::Author => ctx.post(&GetExtendedProfile { user_id: message.author_id, open: true }),
            MessageAction::Report => ctx.emit(Event::Help(HelpRequest::ReportForumMessage { group_id, thread_id, message_id })),
            MessageAction::Delete => {
                let state = moderated(ForumMessageState::from_wire(message.state), forum);
                ctx.post(&ModerateMessage { group_id, thread_id, message_id, state });
            }
            MessageAction::Reply => {
                let quoted = message.clone();
                self.write(ctx, Some(quoted));
            }
        }
    }

    fn click_main(&mut self, ctx: &mut Ctx, x: i32, y: i32, path: &[String]) {
        if let Some(link) = self.view.as_ref().and_then(|view| view.link_at(x, y)) {
            ctx.emit(Event::ClientLink(link));
            return;
        }
        match click::classify(path) {
            Some(Click::Close) => self.close(ctx),
            Some(Click::Group) => {
                if let Some(forum) = &self.forum {
                    open_group(ctx, forum.summary.group_id);
                }
            }
            Some(Click::Settings) => self.open_settings(ctx),
            Some(Click::Back) => self.back(ctx),
            Some(Click::Post) => self.write(ctx, None),
            Some(Click::Turn(turn)) => self.turn(ctx, turn),
            Some(Click::Forum(group_id)) => self.open_forum(ctx, group_id),
            Some(Click::Thread(id, action)) => self.thread_action(ctx, id, action),
            Some(Click::Message(id, action)) => self.message_action(ctx, id, action),
            None => {}
        }
    }

    fn since_post(&self, now: f64) -> f64 {
        self.last_post.map_or(COOLDOWN, |at| now - at)
    }

    fn click_compose(&mut self, ctx: &mut Ctx, x: i32, y: i32, path: &[String]) {
        let since_post = self.since_post(ctx.time());
        let Some(compose) = self.compose.as_mut() else { return };
        if let Some(link) = compose.link_at(x, y) {
            ctx.emit(Event::ClientLink(link));
            return;
        }
        match compose::classify(path) {
            Some(compose::Click::Close) => self.close_compose(ctx),
            Some(compose::Click::Group) => open_group(ctx, compose.group_id),
            Some(compose::Click::Field(field)) => {
                ctx.state.focus = Some(Focus::new(compose::OWNER, field, compose.text(field)));
            }
            Some(compose::Click::Post) => {
                let post = with_look(ctx, |look| compose.post(since_post, look.texts)).flatten();
                if let Some(post) = post {
                    release_focus(ctx);
                    ctx.post(&post);
                    self.last_post = Some(ctx.time());
                }
            }
            None => {}
        }
    }

    fn click_settings(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(settings) = self.settings.as_mut() else { return };
        match settings::classify(path) {
            Some(settings::Click::Close) => self.settings = None,
            Some(settings::Click::Group) => open_group(ctx, settings.group_id()),
            Some(settings::Click::Level { selector, level }) => settings.choose(selector, level),
            Some(settings::Click::Accept) => {
                ctx.post(&settings.update());
                self.settings = None;
            }
            None => {}
        }
    }

    fn windows(&self) -> [Option<&Window>; 3] {
        [
            self.compose.as_ref().map(|compose| &compose.window),
            self.settings.as_ref().map(|settings| &settings.window),
            self.view.as_ref().map(|view| &view.window),
        ]
    }

    fn windows_mut(&mut self) -> [Option<&mut Window>; 3] {
        [
            self.compose.as_mut().map(|compose| &mut compose.window),
            self.settings.as_mut().map(|settings| &mut settings.window),
            self.view.as_mut().map(|view| &mut view.window),
        ]
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let [compose, settings, main] = self.windows().map(|window| window.and_then(|window| panel::clicked(window, &ctx.state.ui, x, y)));
        for path in [&compose, &settings, &main].into_iter().flatten() {
            if panel::has(path, HELP_BUTTON) {
                ctx.emit(Event::ClientLink(HELP_LINK.into()));
                return;
            }
        }
        if let Some(path) = compose {
            self.click_compose(ctx, x, y, &path);
        } else if let Some(path) = settings {
            self.click_settings(ctx, &path);
        } else if let Some(path) = main {
            self.click_main(ctx, x, y, &path);
        }
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let mut drags = std::mem::take(&mut self.drags);
        for (drag, window) in drags.iter_mut().zip(self.windows()) {
            if window.is_some_and(|window| drag.press(window, &ctx.state.ui, x, y)) {
                break;
            }
        }
        self.drags = drags;
    }

    fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let drags = std::mem::take(&mut self.drags);
        for (drag, window) in drags.iter().zip(self.windows_mut()) {
            if let Some(window) = window {
                drag.hover(window, x, y);
            }
        }
        self.drags = drags;
        let seen = self.settings.as_ref().and_then(|settings| settings::hovered(&settings.window.hit(x, y)?));
        if let Some(name) = seen.filter(|name| !self.seen.contains(name)) {
            self.seen.push(name);
            ctx.send("EventLog", |w| {
                w.str("InterfaceExplorer").str("hover").str(name).str("").int(0);
            });
        }
    }
}

fn moderated(state: ForumMessageState, forum: &ForumData) -> i32 {
    let state = if rows::is_hidden(state) {
        ForumMessageState::RestoredByAdmin
    } else if forum.is_staff {
        ForumMessageState::PermanentlyHiddenByMod
    } else {
        ForumMessageState::HiddenByAdmin
    };
    state.to_wire().into()
}

impl Module<Client> for Forums {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "ForumsList" => {
                let Ok(list) = ForumsList::parse(r) else { return };
                self.on_list(ctx, list);
            }
            "ForumData" => {
                let Ok(forum) = ForumData::parse(r) else { return };
                self.on_forum(ctx, forum);
            }
            "ForumThreads" => {
                let Ok(list) = ForumThreads::parse(r) else { return };
                self.on_threads(ctx, list);
            }
            "ThreadMessages" => {
                let Ok(list) = ThreadMessages::parse(r) else { return };
                self.on_messages(ctx, list);
            }
            "PostThread" => {
                let Ok(update) = ForumThreadUpdate::parse(r) else { return };
                self.on_posted_thread(ctx, &update);
            }
            "PostMessage" => {
                let Ok(update) = ForumMessageUpdate::parse(r) else { return };
                self.on_posted_message(ctx, &update);
            }
            "UpdateThread" => {
                let Ok(update) = ForumThreadUpdate::parse(r) else { return };
                self.on_thread(ctx, update);
            }
            "UpdateMessage" => {
                let Ok(update) = ForumMessageUpdate::parse(r) else { return };
                self.on_message(ctx, update);
            }
            _ => {
                let Ok(count) = r.int() else { return };
                self.set_unread(ctx, count);
            }
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => self.poll(ctx),
            Event::ClientLink(link) => {
                if let Some(link) = links::parse(link) {
                    self.follow(ctx, link);
                }
            }
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Release { .. } => self.drags.iter_mut().for_each(Drag::release),
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Wheel { steps, x, y } => {
                for window in self.windows_mut().into_iter().flatten() {
                    panel::wheel(window, steps, x as i32, y as i32);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        if self.next_poll.is_some_and(|at| now >= at) {
            self.poll(ctx);
        }
        let since_post = self.since_post(now);
        if let Some(compose) = self.compose.as_mut() {
            compose.sync_focus(ctx.state.focus.as_ref());
            with_look(ctx, |look| compose.check(now, since_post, look.texts));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(view) = self.view.as_mut() {
            view.draw(ctx, frame);
        }
        if let Some(settings) = self.settings.as_mut() {
            settings.draw(ctx, frame);
        }
        if let Some(compose) = self.compose.as_mut() {
            compose.draw(ctx, frame);
        }
    }
}
