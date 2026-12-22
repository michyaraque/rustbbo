mod browsing;
mod click;
mod compose;
mod data;
mod input;
mod links;
mod markup;
mod messages;
mod moderation;
mod posting;
mod rows;
mod settings;
mod texts;
mod top;
mod unread;
mod views;
mod window;

use self::browsing::Destination;
use self::compose::Compose;
use self::data::{MessagesPage, ReadMarks, ThreadsPage};
use self::rows::Look;
use self::settings::SettingsWindow;
use self::texts::Texts;
use self::window::ForumWindow;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::panel::{self, Drag};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ForumData, ForumListCode, ForumMessageUpdate, ForumThreadUpdate, ForumThreads, ForumsList, ThreadMessages};
use proto::wire::Reader;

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
