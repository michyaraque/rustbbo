use proto::messages::{
    ForumData, ForumMessageState, ForumMessageUpdate, ForumThread, ForumThreadUpdate, GetExtendedProfile, ModerateMessage, ModerateThread,
    UpdateThread,
};

use super::click::{MessageAction, ThreadAction};
use super::data::ThreadsPage;
use super::{Forums, rows, with_look};
use crate::host::{Ctx, Event};
use crate::session::notification::HelpRequest;

impl Forums {
    pub(super) fn on_thread(&mut self, ctx: &mut Ctx, update: ForumThreadUpdate) {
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

    pub(super) fn on_message(&mut self, ctx: &mut Ctx, update: ForumMessageUpdate) {
        let Some(forum) = self.forum.as_ref().filter(|forum| forum.summary.group_id == update.group_id) else { return };
        if self.current_thread != Some(update.thread_id) {
            return;
        }
        let Some(page) = self.messages.as_mut() else { return };
        if let (Some(index), Some(view)) = (page.replace(update.message), self.view.as_mut()) {
            with_look(ctx, |look| view.update_message(index, page, forum, look));
        }
    }

    pub(super) fn thread_action(&mut self, ctx: &mut Ctx, thread_id: i32, action: ThreadAction) {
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

    pub(super) fn message_action(&mut self, ctx: &mut Ctx, message_id: i32, action: MessageAction) {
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
