use proto::messages::{IgnoreUser, MessageContent, write_id_list};

use super::flow::{Container, ReportKind};
use super::report::{ForumPost, ReportedPhoto, Submission};
use super::view::UserData;
use super::{GUIDES_ENABLED, Help, modal_alert, view};
use crate::host::Ctx;

const GUARDIANS_ENABLED: &str = "guardians.enabled";

pub(super) fn message_text(content: &MessageContent) -> &str {
    match content {
        MessageContent::Text(text) => text,
        MessageContent::Habbicon(_) => "",
    }
}

impl Help {
    pub(super) fn report_instant_messages(&mut self, ctx: &mut Ctx, user_id: i32) {
        self.report.user_id = user_id;
        self.report.kind = ReportKind::InstantMessage;
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", false);
        }
        self.show(ctx, Container::Chat);
        if !self.populate_messages() {
            modal_alert(ctx, "${help.cfh.error.no_user_data}");
            self.close(ctx);
        }
    }

    pub(super) fn update_user_data(&mut self) {
        let Some(dialog) = self.dialog.as_mut() else { return };
        match self.report.kind {
            ReportKind::Room => {
                view::set_user_data(&mut dialog.window, UserData { kind: ReportKind::Room, name: &self.report.room_name, avatar: false });
            }
            kind @ (ReportKind::Default | ReportKind::InstantMessage | ReportKind::Photo) if self.report.user_id > 0 => {
                let entry = self.users.get(self.report.user_id);
                let name = entry.map_or(self.report.user_name.clone(), |e| e.name.clone());
                view::set_user_data(&mut dialog.window, UserData { kind, name: &name, avatar: entry.is_some() });
            }
            kind @ (ReportKind::ForumThread | ReportKind::ForumMessage) => {
                view::set_user_data(&mut dialog.window, UserData { kind, name: "", avatar: false });
            }
            ReportKind::Default | ReportKind::InstantMessage | ReportKind::Photo => {}
        }
    }

    pub(super) fn report_user(&mut self, ctx: &mut Ctx, user_id: i32) {
        self.report.user_id = user_id;
        self.report.kind = ReportKind::Default;
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", true);
        }
        self.populate_users(ctx);
        if self.report.user_id <= 0 {
            modal_alert(ctx, "${help.cfh.error.no_user_data}");
            self.close(ctx);
            return;
        }
        self.show(ctx, Container::Chat);
        self.populate_chats(ctx);
    }

    pub(super) fn report_room(&mut self, ctx: &mut Ctx, room_id: i32, name: String) {
        self.report.room_id = room_id;
        self.report.room_name = name;
        self.report.user_id = -1;
        self.report.user_name.clear();
        self.report.kind = ReportKind::Room;
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", false);
        }
        self.show(ctx, Container::Reason);
        self.populate_room_report(ctx);
    }

    pub(super) fn report_photo(&mut self, ctx: &mut Ctx, user: (i32, &str), photo: ReportedPhoto) {
        self.report.room_id = ctx.state.room.as_ref().map_or(-1, |room| room.room_id);
        self.report.user_id = user.0;
        self.report.user_name = user.1.to_string();
        self.report.photo = photo;
        self.report.kind = ReportKind::Photo;
        self.open_without_user(ctx);
    }

    pub(super) fn report_forum(&mut self, ctx: &mut Ctx, kind: ReportKind, post: ForumPost) {
        self.report.forum = post;
        self.report.user_id = -1;
        self.report.user_name.clear();
        self.report.kind = kind;
        self.open_without_user(ctx);
    }

    fn open_without_user(&mut self, ctx: &mut Ctx) {
        self.open(ctx);
        if let Some(d) = self.dialog.as_mut() {
            d.window.show("change_user", false);
        }
        self.show(ctx, Container::Reason);
        self.populate_reasons(ctx);
    }

    pub(super) fn submit(&mut self, ctx: &mut Ctx, from_button: bool) {
        if self.report.message.is_empty() || self.report.topic.is_none() {
            return;
        }
        if let Some(user) = self.report.ignores_reported_user() {
            ctx.post(&IgnoreUser(user));
            if ctx.state.friends.contains_key(&user) {
                ctx.send("RemoveFriend", |w| write_id_list(w, &[user]));
            }
        }
        let chat_review = from_button && Self::flag(ctx, GUIDES_ENABLED) && Self::flag(ctx, GUARDIANS_ENABLED);
        match self.report.submission(&self.chats, &self.ims, (&self.inputs[1], &self.inputs[2]), chat_review) {
            Some(Submission::Call(call)) => ctx.post(&call),
            Some(Submission::InstantMessages(call)) => ctx.post(&call),
            Some(Submission::ChatReview(review)) => ctx.post(&review),
            Some(Submission::Photo(call)) => ctx.post(&call),
            Some(Submission::ForumThread(call)) => ctx.post(&call),
            Some(Submission::ForumMessage(call)) => ctx.post(&call),
            None => {}
        }
    }
}
