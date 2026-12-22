use ui::window::Window;

use super::click::Click;
use super::posting::release_focus;
use super::settings::SettingsWindow;
use super::{Forums, click, compose, settings, with_look};
use crate::host::{Ctx, Event, Focus};
use crate::windows::panel;

const HELP_BUTTON: &str = "header_button_help";
const HELP_LINK: &str = "habbopages/forums";

fn open_group(ctx: &mut Ctx, group_id: i32) {
    ctx.emit(Event::ClientLink(format!("group/{group_id}")));
}

impl Forums {
    fn open_settings(&mut self, ctx: &mut Ctx) {
        let Some(forum) = &self.forum else { return };
        if let Some(settings) = self.settings.as_mut() {
            settings.focus(forum);
            return;
        }
        let (beside, width) = (self.beside(), ctx.state.screen.size().0);
        self.settings = with_look(ctx, |look| SettingsWindow::new(forum, beside, width, look));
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

    pub(super) fn windows_mut(&mut self) -> [Option<&mut Window>; 3] {
        [
            self.compose.as_mut().map(|compose| &mut compose.window),
            self.settings.as_mut().map(|settings| &mut settings.window),
            self.view.as_mut().map(|view| &mut view.window),
        ]
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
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

    pub(super) fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let mut drags = std::mem::take(&mut self.drags);
        for (drag, window) in drags.iter_mut().zip(self.windows()) {
            if window.is_some_and(|window| drag.press(window, &ctx.state.ui, x, y)) {
                break;
            }
        }
        self.drags = drags;
    }

    pub(super) fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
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
