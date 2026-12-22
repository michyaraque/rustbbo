use proto::messages::{CancelGroupInvitation, GetExtendedProfile, GroupInvitationAction, GroupInvitationActionResult};

use super::confirm::{Answer, Confirm, Confirmed};
use super::{FILTER_FIELD, Groups, NAME, PAGE_FIELD, members, texts};
use crate::host::{Ctx, Focus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Kick {
    pub(super) group_id: i32,
    pub(super) user_id: i32,
    pub(super) block: bool,
}

impl Groups {
    pub(super) fn request_kick(&mut self, ctx: &mut Ctx, kick: Kick) {
        self.kick = Some(kick);
        ctx.send("GetMemberGuildItemCount", |w| {
            w.int(kick.group_id).int(kick.user_id);
        });
    }

    pub(super) fn confirm(&mut self, ctx: &Ctx, title: &str, summary: &str, action: Confirmed) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        self.confirms.push(Confirm::new(&boot.content.ui.confirm.root, title, summary, action));
    }

    pub(super) fn on_furni_count(&mut self, ctx: &mut Ctx, user_id: i32, furni: i32) {
        let (Some(kick), Some(texts)) = (self.kick, texts(ctx)) else { return };
        let own = ctx.state.me.as_ref().map_or(0, |m| m.id);
        let prefix = if kick.block { "group.block" } else { "group.kick" };
        let action = Confirmed::Kick { group_id: kick.group_id, user_id: kick.user_id, block: kick.block };
        let name = self.search.data.as_ref().and_then(|d| d.user(user_id)).map(|m| m.name.clone());
        let amount = furni.to_string();
        let (title, summary) = match (furni > 0, user_id == own, name) {
            (true, true, _) => (texts.get("group.leaveconfirm.title"), texts.with("group.leaveconfirm.desc", &[("amount", &amount)])),
            (false, true, _) => (texts.get("group.leaveconfirm.title"), texts.get("group.leaveconfirm_nofurni.desc")),
            (true, false, Some(name)) => (
                texts.get(&format!("{prefix}confirm.title")),
                texts.with(&format!("{prefix}confirm.desc"), &[("amount", &amount), ("user", &name)]),
            ),
            (false, false, Some(name)) => {
                (texts.get(&format!("{prefix}confirm.title")), texts.with(&format!("{prefix}confirm_nofurni.desc"), &[("user", &name)]))
            }
            (_, false, None) => return,
        };
        self.confirm(ctx, &title, &summary, action);
    }

    pub(super) fn answer(&mut self, ctx: &mut Ctx, index: usize, answer: Answer) {
        let dialog = self.confirms.remove(index);
        if answer != Answer::Ok {
            if matches!(dialog.action, Confirmed::Kick { .. }) {
                self.kick = None;
            }
            return;
        }
        match dialog.action {
            Confirmed::Kick { group_id, user_id, block } => {
                self.kick = None;
                ctx.send("KickMember", |w| {
                    w.int(group_id).int(user_id).bool(block);
                });
            }
            Confirmed::Deactivate { group_id } => ctx.send("DeactivateGuild", |w| {
                w.int(group_id);
            }),
        }
    }

    pub(super) fn member_action(&mut self, ctx: &mut Ctx, action: members::Action) {
        let Some(data) = self.search.data.clone() else { return };
        let member = |i: usize| data.entries.get(i).cloned();
        match action {
            members::Action::Close => self.close_members(ctx),
            members::Action::Previous => self.do_search(ctx, data.limit_page(data.page_index - 1)),
            members::Action::Next => self.do_search(ctx, data.limit_page(data.page_index + 1)),
            members::Action::Filter => ctx.state.focus = Some(Focus::new(NAME, FILTER_FIELD, self.search.filter.clone())),
            members::Action::PageInput => ctx.state.focus = Some(Focus::new(NAME, PAGE_FIELD, self.search.page_text.clone())),
            members::Action::TypeMenu => self.open_type_menu(ctx),
            members::Action::Profile(i) => {
                if let Some(m) = member(i) {
                    ctx.post(&GetExtendedProfile { user_id: m.user_id, open: true });
                }
            }
            members::Action::Remove(i) => {
                let Some(m) = member(i).filter(|m| !m.is_owner()) else { return };
                if m.is_member() {
                    self.request_kick(ctx, Kick { group_id: data.group_id, user_id: m.user_id, block: false });
                } else if m.is_invited() {
                    self.cancel_invitation(ctx, data.group_id, m.invitation_id);
                } else {
                    ctx.send("RejectMembershipRequest", |w| {
                        w.int(data.group_id).int(m.user_id);
                    });
                }
            }
            members::Action::Block(i) => {
                if let Some(m) = member(i).filter(|m| !m.is_owner() && m.is_member()) {
                    self.request_kick(ctx, Kick { group_id: data.group_id, user_id: m.user_id, block: true });
                }
            }
            members::Action::Link(i) => {
                let Some(m) = member(i).filter(|m| !m.is_owner()) else { return };
                let composer = if m.is_blocked() {
                    "UnblockGroupMember"
                } else if m.is_admin() {
                    "RemoveAdminRightsFromMember"
                } else if m.is_member() {
                    "AddAdminRightsToMember"
                } else {
                    "ApproveMembershipRequest"
                };
                ctx.send(composer, |w| {
                    w.int(data.group_id).int(m.user_id);
                });
            }
        }
    }

    fn show_cancelling(&mut self) {
        if let (Some(window), Some(data)) = (self.members.window.as_mut(), self.search.data.as_ref()) {
            members::show_cancelling(window, data, &self.search.cancelling);
        }
    }

    fn cancel_invitation(&mut self, ctx: &mut Ctx, group_id: i32, invitation_id: i32) {
        if self.search.cancelling.insert(invitation_id) {
            self.show_cancelling();
            ctx.post(&CancelGroupInvitation { group_id, invitation_id });
        }
    }

    pub(super) fn on_invitation_result(&mut self, ctx: &mut Ctx, result: &GroupInvitationActionResult) {
        if result.action == GroupInvitationAction::RejectAll {
            return;
        }
        if self.search.cancelling.remove(&result.invitation_id) {
            self.show_cancelling();
        }
        if result.still_pending || result.action != GroupInvitationAction::Cancel || !self.members.visible() {
            return;
        }
        let Some(data) = self.search.data.as_mut().filter(|data| data.group_id == result.group_id && data.lists_invitations()) else {
            return;
        };
        let removed = data.remove_invitation(result.invitation_id);
        let complete = data.page_index < data.total_pages() && (data.page_index + 1) * data.page_size > data.total_entries;
        if removed {
            self.refresh_members(ctx);
        }
        if !removed || !complete {
            self.search.renew_later(ctx.time());
        }
    }
}
