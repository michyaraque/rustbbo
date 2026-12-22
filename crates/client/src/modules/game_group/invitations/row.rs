use assets::gamedata::Variables;
use proto::messages::{GroupSection, ListedGroup, ListedGroupDetail};
use ui::layout::{Node, TOOL_TIP_CAPTION};

use super::texts::{text, text_with};

pub const ROW_PREFIX: &str = "group_row_";
const BADGE_PREFIX: &str = "group_badge_";
const BADGE: &str = "group_badge";
pub const ACTIONS: &str = "invitation_actions";
const METADATA: &str = "metadata";
const METADATA_REGION: &str = "metadata_region";
const MEMBER: i32 = 1;
const ADMIN: i32 = 2;
const OWNER: i32 = 3;
const INVITED_COLOR: u32 = 0xFF_ED_D3;
const OWNER_COLOR: u32 = 0xFF_F2_CC;
const ADMIN_COLOR: u32 = 0xE2_EC_F8;
const MEMBER_COLOR: u32 = 0xE3_ED_DB;
const OTHER_COLOR: u32 = 0xEF_EF_E8;

struct Metadata {
    x: i32,
    width: i32,
    font_size: &'static str,
    color: &'static str,
}

const INVITATION_METADATA: Metadata = Metadata { x: 140, width: 198, font_size: "11", color: "0x626457" };
const PLAIN_METADATA: Metadata = Metadata { x: 174, width: 160, font_size: "12", color: "0x4d7545" };

pub fn row_name(index: usize) -> String {
    format!("{ROW_PREFIX}{index}")
}

pub fn badge_name(index: usize) -> String {
    format!("{BADGE_PREFIX}{index}")
}

fn set_text(row: &mut Node, name: &str, text: &str) {
    if let Some(node) = row.find_mut(name) {
        node.set_caption(text);
    }
}

fn set_visible(row: &mut Node, name: &str, visible: bool) {
    if let Some(node) = row.find_mut(name) {
        node.visible = visible;
    }
}

fn role_color(role: i32, invited: bool) -> u32 {
    match role {
        _ if invited => INVITED_COLOR,
        OWNER => OWNER_COLOR,
        ADMIN => ADMIN_COLOR,
        MEMBER => MEMBER_COLOR,
        _ => OTHER_COLOR,
    }
}

fn describe(entry: &ListedGroup, section: GroupSection, texts: &Variables) -> (String, String) {
    match &entry.detail {
        ListedGroupDetail::Created { date } if section == GroupSection::New => {
            (text_with(texts, "groups.created", &[("date", date)]), String::new())
        }
        ListedGroupDetail::Invitation { invitation_id, inviter } if *invitation_id != 0 => {
            if inviter.user_id == 0 {
                (text(texts, "groups.invitation.by_wired"), String::new())
            } else if inviter.name.is_empty() {
                (text(texts, "groups.invitation.by_user_unavailable"), String::new())
            } else {
                let name = [("name", inviter.name.as_str())];
                (text_with(texts, "groups.invitation.by_user", &name), text_with(texts, "groups.invitation.by_user.tooltip", &name))
            }
        }
        _ => (String::new(), String::new()),
    }
}

fn place_metadata(row: &mut Node, look: &Metadata, visible: bool, tip: &str, text: &str) {
    if let Some(region) = row.find_mut(METADATA_REGION) {
        region.visible = visible;
        region.rect.x = look.x;
        let height = region.rect.h;
        region.resize(look.width, height);
        region.vars.insert(TOOL_TIP_CAPTION.into(), tip.into());
    }
    if let Some(node) = row.find_mut(METADATA) {
        node.set_caption(text);
        node.vars.insert("font_size".into(), look.font_size.into());
        node.vars.insert("text_color".into(), look.color.into());
    }
}

pub fn build(template: &Node, index: usize, entry: &ListedGroup, section: GroupSection, texts: &Variables) -> Node {
    let mut row = template.clone();
    let group = &entry.group;
    let invited = entry.invitation_id().is_some();
    row.name = row_name(index).into();
    set_text(&mut row, "group_name", &group.name);
    set_text(&mut row, "group_description", &group.description);
    set_text(&mut row, "member_count", &text_with(texts, "groups.members", &[("count", &group.members.to_string())]));
    if let Some(open) = row.find_mut("open_group") {
        open.vars.insert(TOOL_TIP_CAPTION.into(), group.name.as_str().into());
    }
    if let Some(badge) = row.find_mut(BADGE) {
        badge.name = badge_name(index).into();
    }
    let role_shown = invited || group.role != 0;
    let role = match (role_shown, invited) {
        (false, _) => String::new(),
        (true, true) => text(texts, "groups.role.invited"),
        (true, false) => text(texts, &format!("groups.role.{}", group.role)),
    };
    set_text(&mut row, "role", &role);
    if let Some(badge) = row.find_mut("role_badge") {
        badge.visible = role_shown;
        badge.color = Some(role_color(group.role, invited));
    }
    set_visible(&mut row, "home_room_link", section != GroupSection::Invitations && group.home_room_id > 0);
    set_visible(&mut row, ACTIONS, invited);
    let look = if invited { INVITATION_METADATA } else { PLAIN_METADATA };
    let (metadata, tip) = describe(entry, section, texts);
    place_metadata(&mut row, &look, section == GroupSection::New || invited, &tip, &metadata);
    row
}

#[cfg(test)]
mod tests {
    use proto::messages::{GroupInviter, GroupSummary};

    use super::*;

    fn template() -> Node {
        let named = |name: &str| Node { name: name.into(), ..Node::default() };
        let region = Node { children: vec![named(METADATA)], ..named(METADATA_REGION) };
        Node { children: vec![named("home_room_link"), named(ACTIONS), named("role_badge"), named("role"), region], ..Node::default() }
    }

    fn entry(role: i32, detail: ListedGroupDetail) -> ListedGroup {
        ListedGroup { group: GroupSummary { group_id: 1, role, home_room_id: 5, ..GroupSummary::default() }, detail }
    }

    fn visible(row: &Node, name: &str) -> bool {
        row.find(name).is_some_and(|node| node.visible)
    }

    #[test]
    fn invitations_show_their_actions_and_who_sent_them() {
        let texts = Variables::default();
        let invitation =
            |user_id| ListedGroupDetail::Invitation { invitation_id: 4, inviter: GroupInviter { user_id, name: String::new() } };
        let row = build(&template(), 0, &entry(0, invitation(0)), GroupSection::Invitations, &texts);
        assert!(
            visible(&row, ACTIONS) && visible(&row, METADATA_REGION) && visible(&row, "role_badge") && !visible(&row, "home_room_link")
        );
        assert_eq!(row.find("role_badge").and_then(|node| node.color), Some(INVITED_COLOR));
        let region = row.find(METADATA_REGION).expect("metadata");
        assert_eq!((region.rect.x, region.rect.w), (140, 198));
        assert_eq!(describe(&entry(0, invitation(0)), GroupSection::Invitations, &texts).0, text(&texts, "groups.invitation.by_wired"));
        assert_eq!(
            describe(&entry(0, invitation(9)), GroupSection::Invitations, &texts).0,
            text(&texts, "groups.invitation.by_user_unavailable")
        );
    }

    #[test]
    fn groups_without_a_role_hide_its_label() {
        let row = build(&template(), 3, &entry(0, ListedGroupDetail::Trending { score: 1 }), GroupSection::Trending, &Variables::default());
        assert_eq!(&*row.name, "group_row_3");
        assert!(
            !visible(&row, "role_badge") && !visible(&row, METADATA_REGION) && !visible(&row, ACTIONS) && visible(&row, "home_room_link")
        );
        let row = build(&template(), 0, &entry(OWNER, ListedGroupDetail::Plain), GroupSection::All, &Variables::default());
        assert_eq!(row.find("role_badge").and_then(|node| node.color), Some(OWNER_COLOR));
    }
}
