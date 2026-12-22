use proto::messages::{
    ForumData, ForumListCode, ForumThreads, ForumsList, GetForumStats, GetForumsList, GetMessages, GetThread, GetThreads,
    NotificationDialog, ThreadMessages,
};

use super::data::{MessagesPage, PAGE_SIZE, ThreadsPage, Turn};
use super::links::ForumLink;
use super::window::{ForumWindow, Page};
use super::{Forums, data, with_look};
use crate::host::{Ctx, Event};

const ACCESS_DENIED: &str = "forums.error.access_denied";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Destination {
    thread_id: i32,
    row: i32,
}

impl Forums {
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

    pub(super) fn open_forum(&mut self, ctx: &mut Ctx, group_id: i32) {
        self.request_forum(ctx, group_id);
        ctx.post(&GetThreads { group_id, start_index: 0, amount: PAGE_SIZE });
    }

    pub(super) fn go_to(&mut self, ctx: &mut Ctx, group_id: i32, thread_id: i32, index: i32) {
        self.destination = Some(Destination { thread_id, row: index.rem_euclid(PAGE_SIZE) });
        let start_index = index.div_euclid(PAGE_SIZE) * PAGE_SIZE;
        ctx.post(&GetMessages { group_id, thread_id, start_index, amount: PAGE_SIZE });
    }

    pub(super) fn follow(&mut self, ctx: &mut Ctx, link: ForumLink) {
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

    pub(super) fn close(&mut self, ctx: &mut Ctx) {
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

    pub(super) fn on_list(&mut self, ctx: &mut Ctx, mut list: ForumsList) {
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

    pub(super) fn on_forum(&mut self, ctx: &mut Ctx, forum: ForumData) {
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

    pub(super) fn is_current(&self, group_id: i32) -> bool {
        self.forum.as_ref().is_some_and(|forum| forum.summary.group_id == group_id)
    }

    pub(super) fn on_threads(&mut self, ctx: &mut Ctx, list: ForumThreads) {
        let Some(forum) = self.forum.clone().filter(|forum| forum.summary.group_id == list.group_id) else { return };
        let threads = ThreadsPage { total: forum.summary.total_threads, start: list.start_index, threads: list.threads };
        let marks = self.marks.clone();
        if let Some(view) = self.view(ctx) {
            with_look(ctx, |look| view.show_threads(&forum, &threads, &marks, look));
        }
        self.threads = Some(threads);
    }

    pub(super) fn on_messages(&mut self, ctx: &mut Ctx, list: ThreadMessages) {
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

    pub(super) fn read(&mut self, ctx: &mut Ctx, message_id: i32, thread_id: i32, index: i32) {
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

    pub(super) fn turn(&mut self, ctx: &mut Ctx, turn: Turn) {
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

    pub(super) fn back(&mut self, ctx: &mut Ctx) {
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
}
