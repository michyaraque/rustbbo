use plugins::events::TextPlace;
use proto::messages::{GroupDetails, GroupType, MembershipStatus};
use ui::layout::TOOL_TIP_CAPTION;
use ui::window::Window;

use super::view::{Texts, badge_widget};
use crate::content::GroupLayouts;
use crate::windows::disable_section;
use crate::windows::words::{Author, letting_read};

const OWNER_ICON: &str = "newnavigator_icon_group_owner";
const ADMIN_ICON: &str = "newnavigator_icon_group_admin";
const MEMBER_ICON: &str = "group_groups_small_icon";
const JOIN_BUTTONS: [&str; 2] = ["join_button", "request_membership_button"];

pub fn build(layouts: &GroupLayouts) -> Window {
    let mut window = Window::new(layouts.info_window.root.clone());
    window.visible = false;
    set_disabled(&mut window, "closed_group_button", true);
    window.arrange();
    window
}

fn set_disabled(window: &mut Window, name: &str, disabled: bool) {
    if let Some(node) = window.node_mut(name) {
        disable_section(node, disabled);
    }
}

pub fn set_joining(window: &mut Window, joining: bool) {
    for name in JOIN_BUTTONS {
        set_disabled(window, name, joining);
    }
}

fn role(group: &GroupDetails) -> (&'static str, &'static str) {
    let icon = if group.is_owner {
        OWNER_ICON
    } else if group.is_admin {
        ADMIN_ICON
    } else {
        MEMBER_ICON
    };
    let text = match group.status {
        _ if group.is_owner => "groups.detail.role.owner",
        _ if group.is_admin => "groups.detail.role.admin",
        MembershipStatus::Member => "groups.detail.role.member",
        MembershipStatus::Pending => "group.membershippending",
        _ => "groups.detail.not_member",
    };
    (icon, text)
}

pub fn fill(window: &mut Window, group: &GroupDetails, texts: &Texts, badge: Option<&str>, deletable: bool) {
    window.caption("group_name", group.name.clone());
    window.caption("group_description", group.description.clone());
    if let Some(description) = window.node_mut("group_description") {
        letting_read(description, TextPlace::GroupDescription, &Author { name: group.owner_name.clone(), id: None, is_mine: group.is_owner });
    }
    window.show("group_description", !group.description.is_empty());
    window.caption("group_type", texts.get(&format!("groups.detail.type.{}", group.kind.to_wire())));
    window.show("group_decorate_icon_region", group.members_can_decorate);
    window.caption("created_txt", texts.with("groups.detail.created", &[("date", &group.creation_date)]));
    window.caption("owner_name", group.owner_name.clone());
    if let Some(owner) = window.node_mut("owner_profile_region") {
        owner.visible = !group.owner_name.is_empty();
        owner.vars.insert(TOOL_TIP_CAPTION.into(), group.owner_name.as_str().into());
    }
    if let Some(logo) = window.node_mut("group_logo") {
        badge_widget(logo, badge);
    }
    window.show("group_room_link_region", group.room_id > -1);
    window.show("invite_friends_link_region", group.is_guild && (group.is_owner || group.is_admin));
    window.show("join_button", group.joining_allowed());
    window.show("request_membership_button", group.request_membership_allowed());
    window.show("closed_group_button", group.status == MembershipStatus::NotMember && group.kind == GroupType::Private);
    set_joining(window, false);
    window.caption("members_region_detail", texts.with("groups.members", &[("count", &group.total_members.to_string())]));
    set_disabled(window, "show_forum_link_region", !group.has_board);
    window.show("pending_members_region", group.pending_member_count > 0);
    window.caption("pending_members_txt", texts.with("groups.detail.pending", &[("count", &group.pending_member_count.to_string())]));
    window.show("leave_button", group.leave_allowed());
    window.show("delete_guild_region", deletable);
    window.show("manage_guild_region", group.is_guild && group.is_owner);
    let (icon, text) = role(group);
    if let Some(node) = window.node_mut("role_icon") {
        node.vars.insert("asset_uri".into(), icon.into());
    }
    window.caption("membership_role", texts.get(text));
    window.arrange();
}
