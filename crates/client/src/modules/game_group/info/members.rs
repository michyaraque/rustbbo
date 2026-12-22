use crate::content::localization::Params;
use ahash::AHashSet;
use avatar::compose::{Portrait, Scale};
use proto::messages::{GroupMember, GroupMembers, MemberRank, MemberSearch};
use ui::layout::Node;
use ui::window::Window;

use super::view::{Texts, badge_widget, bitmap_slot};
use crate::content::GroupLayouts;
use crate::windows::disable_section;

pub const ENTRY_PREFIX: &str = "member_";

pub fn set_loading(window: &mut ui::window::Window, on: bool) {
    if let Some(list) = window.node_mut("members_cont").filter(|n| n.is_loading() != on) {
        list.set_loading(on);
    }
}
pub const AVATAR_PREFIX: &str = "member_avatar_";
pub const AVATAR_SLOT: &str = "avatar_image";
const SOUTH_EAST: u8 = 2;
pub const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };
const SPACING: (i32, i32) = (5, 5);
const LINK_HOVER: u32 = 0x2AA1FC;
const LINK_NORMAL: u32 = 0x6F6E65;
pub const PAGE_RATE_LIMIT: f64 = 0.5;
pub const SEARCH_DELAY: f64 = 1.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Close,
    Previous,
    Next,
    Filter,
    PageInput,
    TypeMenu,
    Profile(usize),
    Remove(usize),
    Block(usize),
    Link(usize),
}

fn entry_index(path: &[String]) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(ENTRY_PREFIX).and_then(|i| i.parse().ok()))
}

pub fn classify(path: &[String]) -> Option<Action> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => Action::Close,
            "previous_page_button" => Action::Previous,
            "next_page_button" => Action::Next,
            "filter_members_input" => Action::Filter,
            "pagina_number_input" => Action::PageInput,
            "type_drop_menu" | "_DROPLIST_REGION" => Action::TypeMenu,
            "remove_region" => Action::Remove(entry_index(path)?),
            "block_region" => Action::Block(entry_index(path)?),
            "action_link_region" => Action::Link(entry_index(path)?),
            "bg_region" => Action::Profile(entry_index(path)?),
            _ => return None,
        })
    })
}

fn search_key(search: MemberSearch) -> &'static str {
    match search {
        MemberSearch::All => "${group.members.search.all}",
        MemberSearch::Admins => "${group.members.search.admins}",
        MemberSearch::Pending => "${group.members.search.pending}",
        MemberSearch::Blocked => "${group.members.search.blocked}",
        MemberSearch::Invited => "${group.members.search.invited}",
    }
}

pub fn search_options(allowed_to_manage: bool, blocking_enabled: bool) -> &'static [MemberSearch] {
    use MemberSearch::{Admins, All, Blocked, Invited, Pending};
    match (allowed_to_manage, blocking_enabled) {
        (false, _) => &[All, Admins],
        (true, false) => &[All, Admins, Pending, Invited],
        (true, true) => &[All, Admins, Pending, Blocked, Invited],
    }
}

pub struct Context<'a> {
    pub texts: &'a Texts,
    pub own_id: i32,
    pub blocking_enabled: bool,
    pub badge: Option<&'a str>,
    pub cancelling: &'a AHashSet<i32>,
}

pub fn build(layouts: &GroupLayouts) -> Window {
    let mut window = Window::new(layouts.members_window.root.clone());
    window.visible = false;
    window
}

fn action_key(member: &GroupMember) -> (&'static str, bool) {
    if member.is_blocked() {
        ("group.members.unblock", false)
    } else if member.is_owner() {
        ("group.members.owner", false)
    } else if member.is_admin() {
        ("group.members.removerights", true)
    } else if member.is_member() {
        ("group.members.giverights", true)
    } else {
        ("group.members.accept", true)
    }
}

fn set_admin_icons(entry: &mut Node, member: bool, admin: bool) {
    if let Some(n) = entry.find_mut("icon_admin_off") {
        n.visible = member && admin;
    }
    if let Some(n) = entry.find_mut("icon_admin_over") {
        n.visible = member && !admin;
    }
}

fn set_close_icons(region: &mut Node, over: bool) {
    for (name, visible) in [("icon_close_off", !over), ("icon_close_over", over), ("icon_close_down", false)] {
        if let Some(n) = region.find_mut(name) {
            n.visible = visible;
        }
    }
}

fn set_link_color(entry: &mut Node, hover: bool) {
    if let Some(link) = entry.find_mut("action_link") {
        let color = if hover { LINK_HOVER } else { LINK_NORMAL };
        link.vars.insert("text_color".into(), format!("0x{color:06x}").into());
    }
}

fn entry(template: &Node, index: usize, member: &GroupMember, data: &GroupMembers, ctx: &Context) -> Node {
    let mut node = template.clone();
    node.name = format!("{ENTRY_PREFIX}{index}").into();
    let width = node.rect.w;
    let height = node.rect.h;
    node.rect.x = if index.is_multiple_of(2) { 0 } else { width + SPACING.0 };
    node.rect.y = (index / 2) as i32 * (height + SPACING.1);
    if let Some(n) = node.find_mut("user_name_txt") {
        n.caption = member.name.clone();
    }
    if let Some(n) = node.find_mut("icon_owner") {
        n.visible = member.is_owner();
    }
    set_admin_icons(&mut node, member.is_member(), member.is_admin());
    let me = member.user_id == ctx.own_id;
    if let Some(n) = node.find_mut("admin_container") {
        n.visible = !member.is_invited() && (member.is_admin() || data.allowed_to_manage);
    }
    for region in ["remove_region", "block_region"] {
        if let Some(n) = node.find_mut(region) {
            set_close_icons(n, false);
        }
    }
    set_link_color(&mut node, false);
    let manageable = !member.is_owner() && !me && data.allowed_to_manage && !member.is_blocked();
    let remove_tip = ctx.texts.get(match member.rank {
        MemberRank::Invited => "groups.invitation.cancel",
        _ if member.is_member() => "group.members.kick",
        _ => "group.members.reject",
    });
    if let Some(n) = node.find_mut("remove_region") {
        n.visible = manageable;
        n.vars.insert("tool_tip_caption".into(), remove_tip.into());
        disable_section(n, member.is_invited() && ctx.cancelling.contains(&member.invitation_id));
    }
    if let Some(n) = node.find_mut("block_region") {
        n.visible = member.is_member() && manageable && ctx.blocking_enabled;
        n.vars.insert("tool_tip_caption".into(), ctx.texts.get("group.members.block").into());
    }
    let link_visible = !member.is_invited() && !me && data.allowed_to_manage;
    if let Some(n) = node.find_mut("action_link_region") {
        n.visible = link_visible;
    }
    let since = if member.is_invited() { "groups.invitation.since" } else { "group.members.since" };
    let since = ctx.texts.with(since, &[("date", &member.member_since)]);
    if let Some(n) = node.find_mut("member_since_txt") {
        n.visible = !link_visible && !member.member_since.is_empty();
        n.caption = since;
    }
    if let Some(n) = node.find_mut(AVATAR_SLOT) {
        bitmap_slot(n, format!("{AVATAR_PREFIX}{index}"));
    }
    let (key, underline) = action_key(member);
    if let Some(n) = node.find_mut("action_link") {
        n.caption = ctx.texts.get(key);
        n.vars.insert("underline".into(), if underline { "true" } else { "false" }.into());
    }
    node
}

pub fn fill(window: &mut Window, layouts: &GroupLayouts, data: &GroupMembers, ctx: &Context) {
    let title = ctx.texts.with("group.members.title", &[("groupName", &data.group_name)]);
    window.root.set_caption(&title);
    let entries: Vec<Node> = (0..data.page_size.max(0) as usize)
        .filter_map(|i| data.entries.get(i).map(|m| entry(&layouts.member_entry.root, i, m, data, ctx)))
        .collect();
    if let Some(container) = window.node_mut("members_cont") {
        container.children = entries;
    }
    if let Some(logo) = window.node_mut("group_logo") {
        badge_widget(logo, ctx.badge);
    }
    let info = ctx.texts.get("group.members.pageinfo");
    if let Some((start, end)) = info.split_once("%page%").filter(|(_, end)| !end.contains("%page%")) {
        window.caption("pagina_text_start", start.fill_param("amount", &data.total_entries.to_string()));
        window.caption("pagina_text_end", end.fill_param("totalPages", &data.total_pages().to_string()));
        window.caption("pagina_number_input", (data.page_index + 1).to_string());
    }
    window.show("previous_page_button", data.page_index != data.limit_page(data.page_index - 1));
    window.show("next_page_button", data.page_index != data.limit_page(data.page_index + 1));
    window.arrange();
}

pub fn populate_search_types(window: &mut Window, data: &GroupMembers, blocking_enabled: bool, texts: &Texts) -> usize {
    let options = search_options(data.allowed_to_manage, blocking_enabled);
    let items: Vec<String> = options.iter().map(|option| texts.localize(search_key(*option))).collect();
    let selection = options.iter().position(|option| option.to_wire() == data.search_type).unwrap_or(0);
    let caption = items.get(selection).cloned().unwrap_or_default();
    if let Some(menu) = window.node_mut("type_drop_menu") {
        menu.items = items;
    }
    window.caption("_DROPLIST_TITLETEXT", caption);
    selection
}

pub fn show_cancelling(window: &mut Window, data: &GroupMembers, cancelling: &AHashSet<i32>) {
    let Some(container) = window.node_mut("members_cont") else { return };
    for (node, member) in container.children.iter_mut().zip(&data.entries).filter(|(_, member)| member.is_invited()) {
        if let Some(region) = node.find_mut("remove_region") {
            disable_section(region, cancelling.contains(&member.invitation_id));
        }
    }
}

pub fn hover(window: &mut Window, data: &GroupMembers, path: Option<&[String]>) {
    let target = path.and_then(classify);
    let Some(container) = window.node_mut("members_cont") else { return };
    for (i, node) in container.children.iter_mut().enumerate() {
        let Some(member) = data.entries.get(i) else { continue };
        let remove = target == Some(Action::Remove(i));
        let block = target == Some(Action::Block(i));
        let link = target == Some(Action::Link(i)) && !member.is_owner();
        if let Some(region) = node.find_mut("remove_region") {
            set_close_icons(region, remove);
        }
        if let Some(region) = node.find_mut("block_region") {
            set_close_icons(region, block);
        }
        set_link_color(node, link);
        let admin = if link { !member.is_admin() } else { member.is_admin() };
        set_admin_icons(node, member.is_member(), admin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_and_controls_classify() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["w", "members_cont", "member_3", "remove_region"])), Some(Action::Remove(3)));
        assert_eq!(classify(&path(&["w", "members_cont", "member_0", "bg_region"])), Some(Action::Profile(0)));
        assert_eq!(classify(&path(&["w", "footer_cont", "next_page_button"])), Some(Action::Next));
        assert_eq!(classify(&path(&["w", "members_cont"])), None);
    }

    #[test]
    fn search_types_depend_on_management_rights() {
        assert_eq!(search_options(false, true), [MemberSearch::All, MemberSearch::Admins]);
        assert_eq!(search_options(true, false).last(), Some(&MemberSearch::Invited));
        assert_eq!(search_options(true, true)[3..], [MemberSearch::Blocked, MemberSearch::Invited]);
    }
}
