use proto::messages::{ForumMessage, ForumMessageUpdate, ForumThreadUpdate, GetMessages, GetThreads};

use super::compose::{COOLDOWN, Compose, Draft};
use super::data::PAGE_SIZE;
use super::window::Page;
use super::{Forums, compose, with_look};
use crate::host::Ctx;

pub(super) fn release_focus(ctx: &mut Ctx) {
    if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == compose::OWNER) {
        ctx.state.focus = None;
    }
}

impl Forums {
    pub(super) fn close_compose(&mut self, ctx: &mut Ctx) {
        self.compose = None;
        release_focus(ctx);
    }

    pub(super) fn on_posted_thread(&mut self, ctx: &mut Ctx, update: &ForumThreadUpdate) {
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

    pub(super) fn on_posted_message(&mut self, ctx: &mut Ctx, update: &ForumMessageUpdate) {
        self.close_compose(ctx);
        let (group_id, thread_id) = (update.group_id, update.thread_id);
        if self.view.is_some() && self.current_thread == Some(thread_id) && self.is_current(group_id) {
            let index = update.message.message_index;
            ctx.post(&GetMessages { group_id, thread_id, start_index: index - index.rem_euclid(PAGE_SIZE), amount: PAGE_SIZE });
        }
    }

    pub(super) fn beside(&self) -> (i32, i32) {
        self.view.as_ref().map_or((0, 0), |view| {
            let bounds = view.window.bounds();
            (bounds.x + bounds.w, bounds.y)
        })
    }

    pub(super) fn write(&mut self, ctx: &mut Ctx, quoted: Option<ForumMessage>) {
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

    pub(super) fn since_post(&self, now: f64) -> f64 {
        self.last_post.map_or(COOLDOWN, |at| now - at)
    }
}
