use plugins::events::TextPlace;
use proto::messages::{GroupDetails, GroupType, MembershipStatus};
use ui::layout::Node;
use ui::window::Window;

use super::view::{Texts, badge_widget};
use crate::windows::words::{Author, letting_read};

const DESCRIPTION_PADDING: i32 = 5;
const LINK_STEP: i32 = 16;
const GROUP_TYPES: usize = 3;
const FORUM_LINK_Y: i32 = 137;
const FORUM_LINK_BELOW_INVITE_Y: i32 = 155;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Close,
    Members,
    PendingMembers,
    BaseRoom,
    Manage,
    Delete,
    Join,
    Leave,
    InviteFriends,
    OwnerProfile,
    BuyFurni,
    Forum,
}

pub fn classify(path: &[String]) -> Option<Action> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => Action::Close,
            "members_region" => Action::Members,
            "pending_members_region" => Action::PendingMembers,
            "group_room_link_region" => Action::BaseRoom,
            "manage_guild_region" => Action::Manage,
            "delete_guild_region" => Action::Delete,
            "join_button" | "request_membership_button" => Action::Join,
            "leave_button" => Action::Leave,
            "invite_friends_link_region" => Action::InviteFriends,
            "owner_profile_region" => Action::OwnerProfile,
            "buy_furni_link_region" => Action::BuyFurni,
            "show_forum_link_region" => Action::Forum,
            _ => return None,
        })
    })
}

pub struct Permissions {
    pub deletion_enabled: bool,
    pub moderator: bool,
}

impl Permissions {
    pub fn can_delete(&self, group: &GroupDetails) -> bool {
        group.is_guild && self.deletion_enabled && (group.is_owner || self.moderator)
    }
}

fn type_slot(kind: GroupType) -> Option<usize> {
    usize::try_from(kind.to_wire()).ok().filter(|&i| i < GROUP_TYPES)
}

pub fn fill(
    window: &mut Window,
    group: &GroupDetails,
    texts: &Texts,
    badge: Option<&str>,
    permissions: &Permissions,
    description_height: impl FnOnce(&Node) -> i32,
) {
    let decorate = window.root.find("group_decorate_icon_region").map(|r| r.rect);
    if let Some(name) = window.node_mut("group_name") {
        name.caption = group.name.clone();
        if let Some(r) = decorate {
            name.rect.x = if group.members_can_decorate { r.x + r.w } else { r.x };
        }
    }
    window.show("group_decorate_icon_region", group.members_can_decorate);
    let list_height = window.root.find("group_description_item_list").map(|l| l.rect.h);
    if let Some(description) = window.node_mut("group_description") {
        description.caption = group.description.clone();
        letting_read(description, TextPlace::GroupDescription, &Author { name: group.owner_name.clone(), id: None, is_mine: group.is_owner });
        description.rect.h = description_height(description) + DESCRIPTION_PADDING;
        let overflow = list_height.is_some_and(|h| description.rect.h > h);
        window.show("group_description_scrollbar", overflow);
    }
    let invite = group.is_guild && (group.is_owner || group.is_admin);
    window.show("invite_friends_link_region", invite);
    if let Some(forum) = window.node_mut("show_forum_link_region") {
        forum.visible = group.has_board;
        forum.rect.y = if invite { FORUM_LINK_BELOW_INVITE_Y } else { FORUM_LINK_Y };
    }
    window.show("show_forum_link", group.has_board);
    window.caption("created_txt", texts.with("group.created", &[("date", &group.creation_date), ("owner", &group.owner_name)]));
    window.caption("members_txt", texts.with("group.membercount", &[("totalMembers", &group.total_members.to_string())]));
    window.show("group_room_link_region", group.room_id > -1);
    window.caption("group_room_link", texts.with("group.linktobase", &[("room_name", &group.room_name)]));
    if let Some(logo) = window.node_mut("group_logo") {
        badge_widget(logo, badge);
    }
    window.show("join_button", group.joining_allowed());
    window.enable("join_button", true);
    window.show("request_membership_button", group.request_membership_allowed());
    window.show("leave_button", group.leave_allowed());
    window.show("membership_pending_txt", group.status == MembershipStatus::Pending);
    let simple_member = !group.is_guild && group.status == MembershipStatus::Member;
    window.show("youaremember_txt", simple_member);
    window.show("youaremember_icon", simple_member);
    let pending = group.pending_member_count > 0;
    window.show("pending_members_region", pending);
    if pending {
        window
            .caption("pending_members_txt", texts.with("group.pendingmembercount", &[("amount", &group.pending_member_count.to_string())]));
    }
    let base = window.root.find("pending_members_region").map_or(0, |r| r.rect.y);
    let manage = group.is_owner && group.is_guild;
    let manage_y = if pending { base + LINK_STEP } else { base };
    if let Some(region) = window.node_mut("manage_guild_region") {
        region.visible = manage;
        region.rect.y = manage_y;
    }
    if let Some(region) = window.node_mut("delete_guild_region") {
        region.visible = permissions.can_delete(group);
        region.rect.y = if manage { manage_y + LINK_STEP } else { base };
    }
    window.show("you_are_owner_region", group.is_guild && group.is_owner);
    window.show("you_are_admin_region", group.is_guild && group.is_admin && !group.is_owner);
    window.show("you_are_member_region", group.is_guild && group.status == MembershipStatus::Member && !(group.is_admin || group.is_owner));
    for slot in 0..GROUP_TYPES {
        window.show(&format!("grouptype_region_{slot}"), type_slot(group.kind) == Some(slot));
    }
    window.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_to_the_innermost_named_region() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            classify(&path(&["groups_info_window", "group_cont", "group_info", "members_region", "members_txt"])),
            Some(Action::Members)
        );
        assert_eq!(classify(&path(&["groups_info_window", "header_button_close"])), Some(Action::Close));
        assert_eq!(classify(&path(&["groups_info_window", "request_membership_button"])), Some(Action::Join));
        assert_eq!(classify(&path(&["groups_info_window", "group_cont"])), None);
    }

    #[test]
    fn only_the_three_known_types_have_an_icon() {
        assert_eq!(type_slot(GroupType::Private), Some(2));
        assert_eq!(type_slot(GroupType::Large), None);
    }
}
