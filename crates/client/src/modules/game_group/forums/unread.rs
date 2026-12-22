use proto::messages::{ForumListCode, GetForumsList, GetUnreadForumsCount, ReadMarker, UpdateForumReadMarker};

use super::data::{PAGE_SIZE, ReadMarks};
use super::{Forums, with_look};
use crate::host::Ctx;

const POLL_PERIOD: &str = "groupforum.poll.period";
const DEFAULT_PERIOD: f64 = 300.0;

impl Forums {
    pub(super) fn poll(&mut self, ctx: &mut Ctx) {
        let period = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(POLL_PERIOD)).and_then(|v| v.trim().parse().ok());
        self.next_poll = Some(ctx.time() + period.unwrap_or(DEFAULT_PERIOD));
        if self.view.is_some() {
            ctx.post(&GetForumsList { list_code: ForumListCode::MyForums.to_wire(), start_index: 0, amount: PAGE_SIZE });
        } else {
            ctx.post(&GetUnreadForumsCount);
        }
    }

    pub(super) fn set_unread(&mut self, ctx: &mut Ctx, count: i32) {
        self.unread = count;
        ctx.state.pending.set_forums(count);
        if let Some(view) = self.view.as_mut() {
            with_look(ctx, |look| view.set_unread_forums(count, look));
        }
    }

    pub(super) fn mark_forum_read(&mut self, ctx: &mut Ctx) {
        if let Some(forum) = &self.forum
            && self.marks.latest_message > forum.summary.last_read_message_id()
        {
            let marker = ReadMarker { group_id: forum.summary.group_id, last_message_id: self.marks.latest_message, all_read: false };
            ctx.post(&UpdateForumReadMarker(vec![marker]));
        }
        self.marks = ReadMarks::default();
    }

    pub(super) fn mark_whole_forum_read(&mut self, ctx: &mut Ctx) {
        if let Some(forum) = &self.forum {
            let latest = self.marks.latest_message;
            let last_message_id = latest.max(forum.summary.total_messages);
            let marker = ReadMarker { group_id: forum.summary.group_id, last_message_id, all_read: latest == 0 };
            ctx.post(&UpdateForumReadMarker(vec![marker]));
        }
        self.marks = ReadMarks::default();
    }

    pub(super) fn mark_list_read(&mut self, ctx: &mut Ctx) {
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
}
