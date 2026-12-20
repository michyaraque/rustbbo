use std::time::Duration;

use avatar::figure::parse_figure;
use proto::messages::Chat;
use ui::layout::Node;

use super::flow::{Container, ReportKind};
use super::registry::ChatLine;
use super::report::{ROOM_REPORT_CATEGORY, ROOM_REPORT_TOPIC_ID};
use super::view::{self, AVATAR_PREFIX, REASON_PREFIX, REPORTED_AVATAR, ROOM_REPORT, TOPIC_PREFIX};
use super::{HEAD, Help};
use crate::host::Ctx;
use crate::imaging::portrait::Faces;
use crate::windows;

impl Help {
    pub(super) fn with_text_height<T>(ctx: &mut Ctx, f: impl FnOnce(&mut dyn FnMut(&Node) -> i32) -> T) -> Option<T> {
        let boot = ctx.state.boot.clone()?;
        let text = &mut ctx.state.text;
        let mut measure = |n: &Node| windows::text_height(&boot.content.ui, text, n);
        Some(f(&mut measure))
    }

    pub(super) fn populate_users(&mut self, ctx: &mut Ctx) -> bool {
        let caption = Self::text(ctx, "help.emergency.main.step.two.room.name");
        let rows = self.report.users(&self.users, &self.chats, |room| crate::content::localization::fill(&caption, "room_name", room));
        let Some(dialog) = self.dialog.as_mut() else { return false };
        view::fill_users(&mut dialog.window, &dialog.templates.user, &rows);
        self.faces_ready = false;
        !rows.is_empty()
    }

    pub(super) fn populate_chats(&mut self, ctx: &mut Ctx) {
        self.chats.hold_purges = true;
        let own = ctx.state.me.as_ref().map_or(0, |m| m.id);
        let rows = self.report.chat_rows(&self.chats, own);
        let Some(mut dialog) = self.dialog.take() else { return };
        Self::with_text_height(ctx, |measure| {
            view::fill_chats(&mut dialog.window, &dialog.templates.chat, &rows, Some(&mut |n: &Node| measure(n)))
        });
        self.dialog = Some(dialog);
    }

    pub(super) fn populate_messages(&mut self) -> bool {
        self.ims.hold_purges = true;
        let rows = self.report.message_rows(&self.ims);
        let Some(dialog) = self.dialog.as_mut() else { return false };
        view::fill_chats::<fn(&Node) -> i32>(&mut dialog.window, &dialog.templates.chat, &rows, None);
        !rows.is_empty()
    }

    pub(super) fn populate_reasons(&mut self, ctx: &mut Ctx) {
        let rows: Vec<(String, String)> = self
            .categories
            .iter()
            .enumerate()
            .map(|(i, c)| (format!("{REASON_PREFIX}{i}"), Self::text(ctx, &format!("help.cfh.reason.{}", c.name))))
            .collect();
        self.fill_rows(ctx, &rows);
    }

    pub(super) fn topic_caption(&self, ctx: &Ctx, id: i32) -> String {
        let name = self.users.get(self.report.user_id).map_or(self.report.user_name.clone(), |u| u.name.clone());
        crate::content::localization::fill(&Self::text(ctx, &format!("help.cfh.topic.{id}")), "name", &name)
    }

    pub(super) fn populate_topics(&mut self, ctx: &mut Ctx, category: usize) {
        let Some(c) = self.categories.get(category).filter(|c| !c.topics.is_empty()).cloned() else { return };
        let rows: Vec<(String, String)> =
            c.topics.iter().enumerate().map(|(i, t)| (format!("{TOPIC_PREFIX}{i}"), self.topic_caption(ctx, t.id))).collect();
        self.report.category = c.name.clone();
        self.fill_rows(ctx, &rows);
        let kind = self.report.kind;
        if let Some(d) = self.dialog.as_mut() {
            d.current = Container::Topic;
            view::set_back_visible(&mut d.window, Container::Topic, kind);
        }
    }

    pub(super) fn populate_room_report(&mut self, ctx: &mut Ctx) {
        let rows = vec![(ROOM_REPORT.to_string(), self.topic_caption(ctx, ROOM_REPORT_TOPIC_ID))];
        self.fill_rows(ctx, &rows);
        self.report.category = ROOM_REPORT_CATEGORY.into();
    }

    pub(super) fn fill_rows(&mut self, ctx: &mut Ctx, rows: &[(String, String)]) {
        let Some(mut dialog) = self.dialog.take() else { return };
        Self::with_text_height(ctx, |measure| view::fill_rows(&mut dialog.window, &dialog.templates.reason, rows, &mut |n| measure(n)));
        self.dialog = Some(dialog);
    }

    pub(super) fn register_chat(&mut self, ctx: &Ctx, chat: &Chat) {
        let Some((room_id, room_name)) = self.entered.as_ref() else { return };
        let Some(unit) = ctx.state.units.get(chat.index).filter(|u| u.info.kind == proto::messages::UnitKind::User) else { return };
        let notification = ctx.state.boot.as_ref().is_some_and(|b| b.content.chat.is_notification(chat.style));
        if notification {
            return;
        }
        let line = ChatLine { room_id: *room_id, room_name, user_id: unit.info.web_id, user_name: &unit.info.name, text: &chat.text };
        self.chats.add(line, Duration::from_secs_f64(ctx.time()));
    }

    pub(super) fn draw_faces(&mut self, ctx: &mut Ctx) {
        let Some(dialog) = self.dialog.as_ref() else { return };
        if self.faces_ready {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let mut wanted: Vec<(String, String, bool)> = Vec::new();
        if let Some(list) = view::list(&dialog.window.root, "user_list").filter(|_| dialog.current == Container::Users) {
            for item in &list.children {
                if let Some(id) = item.name.strip_prefix(view::USER_PREFIX).and_then(|i| i.parse::<i32>().ok())
                    && let Some(user) = self.users.get(id)
                {
                    wanted.push((format!("{AVATAR_PREFIX}{id}"), user.figure.clone(), false));
                }
            }
        }
        if dialog.current.needs_user_data()
            && matches!(self.report.kind, ReportKind::Default | ReportKind::InstantMessage)
            && let Some(user) = self.users.get(self.report.user_id)
        {
            wanted.push((REPORTED_AVATAR.to_string(), user.figure.clone(), true));
        }
        let state = &mut *ctx.state;
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        self.faces.resize_with(wanted.len(), Default::default);
        let mut ready = true;
        for ((slot, quads), (name, figure, cropped)) in self.faces.iter_mut().zip(wanted) {
            *slot = name;
            if cropped {
                faces.at_origin(&mut self.composer, &parse_figure(&figure), HEAD, quads);
            } else {
                faces.canvas(&mut self.composer, &parse_figure(&figure), HEAD, 1.0, quads);
            }
            ready &= !quads.is_empty();
        }
        self.faces_ready = ready;
    }
}
