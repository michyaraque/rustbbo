use proto::messages::GroupDetails;

use super::confirm::Confirmed;
use super::member_actions::Kick;
use super::tracking::{TRACKING_CATEGORY, event_log};
use super::{Groups, LEVEL_ALL, details, overview, texts};
use crate::host::{Ctx, Event};

const LEVEL_PENDING: i32 = 2;
const GROUP_FURNITURE_PAGE: &str = "guild_custom_furni";
const FORUM_LINK: &str = "groupforum";

impl Groups {
    pub(super) fn details_action(&mut self, ctx: &mut Ctx, action: details::Action) {
        let Some(group) = self.shown.clone() else { return };
        if action == details::Action::Close {
            self.close_details();
            return;
        }
        self.group_action(ctx, group, action, false);
    }

    pub(super) fn group_action(&mut self, ctx: &mut Ctx, group: GroupDetails, action: details::Action, in_profile: bool) {
        match action {
            details::Action::Close => {}
            details::Action::Members => self.open_members(ctx, group.group_id, LEVEL_ALL),
            details::Action::PendingMembers => self.open_members(ctx, group.group_id, LEVEL_PENDING),
            details::Action::BaseRoom => {
                ctx.send("GetGuestRoom", |w| {
                    w.int(group.room_id).int(0).int(1);
                });
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "base");
            }
            details::Action::Manage => ctx.send("GetGuildEditInfo", |w| {
                w.int(group.group_id);
            }),
            details::Action::Delete => {
                let Some(texts) = texts(ctx) else { return };
                self.confirm(
                    ctx,
                    &texts.get("group.deleteconfirm.title"),
                    &texts.get("group.deleteconfirm.desc"),
                    Confirmed::Deactivate { group_id: group.group_id },
                );
            }
            details::Action::Join => {
                if in_profile {
                    if let Some(w) = self.profile.window_mut() {
                        w.enable("join_button", false);
                    }
                } else if let Some(w) = self.details.window.as_mut() {
                    overview::set_joining(w, true);
                }
                join(ctx, group.group_id);
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "join");
            }
            details::Action::Leave => {
                let own = ctx.state.me.as_ref().map_or(0, |m| m.id);
                self.request_kick(ctx, Kick { group_id: group.group_id, user_id: own, block: false });
            }
            details::Action::InviteFriends => {
                ctx.emit(Event::InviteFriendsToGroup { group_id: group.group_id, group_name: group.name });
            }
            details::Action::OwnerProfile => ctx.send("GetExtendedProfileByName", |w| {
                w.str(&group.owner_name);
            }),
            details::Action::BuyFurni => ctx.emit(Event::OpenCatalogPage(GROUP_FURNITURE_PAGE.into())),
            details::Action::Forum => ctx.emit(Event::ClientLink(format!("{FORUM_LINK}/{}", group.group_id))),
        }
    }
}

pub(super) fn join(ctx: &mut Ctx, group_id: i32) {
    ctx.send("JoinGroup", |w| {
        w.int(group_id);
    });
}
