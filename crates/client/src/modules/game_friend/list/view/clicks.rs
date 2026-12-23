use super::super::model::TabId;
use super::rows::RELATIONSHIP_REGION;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Tab(TabId),
    Category(i32),
    SelectAll(i32),
    Page(i32, usize),
    Friend(i32),
    Chat(i32),
    Follow(i32),
    Profile(i32),
    Relationship(i32),
    Minimail,
    Home,
    Invite,
    OpenFilter,
    FilterField,
    ClearFilter,
    Remove,
    Accept(i32),
    Decline(i32),
    AcceptAll,
    DeclineAll,
    SearchField,
    SearchButton,
    AskFriend(i32),
    EditCategories,
}

fn id_after(name: &str, prefix: &str) -> Option<i32> {
    name.strip_prefix(prefix)?.parse().ok()
}

/// The friend whose row it is.
pub fn friend_at(path: &[String]) -> Option<i32> {
    path.iter().rev().find_map(|name| id_after(name, "friend_"))
}

pub fn classify(path: &[String]) -> Option<Click> {
    let last = path.last()?.as_str();
    let row = |prefix: &str| path.iter().rev().find_map(|p| id_after(p, prefix));
    if let Some(tab) = path.iter().find_map(|p| id_after(p, "flt_")).and_then(TabId::from_index)
        && path.iter().any(|p| p == "header")
    {
        return Some(Click::Tab(tab));
    }
    if let Some(page) = path.iter().rev().find_map(|p| id_after(p, "page_")) {
        return row("cat_").map(|c| Click::Page(c, page as usize));
    }
    if let Some(cat) = row("cat_") {
        return Some(if last == "select_all_region" { Click::SelectAll(cat) } else { Click::Category(cat) });
    }
    if let Some(id) = row("friend_") {
        return Some(match last {
            "start_chat" => Click::Chat(id),
            "follow_friend" => Click::Follow(id),
            "user_info_region" => Click::Profile(id),
            RELATIONSHIP_REGION => Click::Relationship(id),
            _ => Click::Friend(id),
        });
    }
    if let Some(id) = row("request_") {
        return Some(match last {
            "accept" => Click::Accept(id),
            "reject" => Click::Decline(id),
            _ => Click::Profile(id),
        });
    }
    if let Some(id) = row("hit_") {
        return Some(match last {
            "start_chat" => Click::Chat(id),
            "ask_for_friend" => Click::AskFriend(id),
            _ => Click::Profile(id),
        });
    }
    Some(match last {
        "header_button_close" => Click::Close,
        "button_open_minimail" => Click::Minimail,
        "button_open_homepage" => Click::Home,
        "button_room_invite" => Click::Invite,
        "button_search" => Click::OpenFilter,
        "friend_search" => Click::FilterField,
        "clear_input_region" => Click::ClearFilter,
        "button_remove_friend" => Click::Remove,
        "accept_all_but" => Click::AcceptAll,
        "reject_all_but" => Click::DeclineAll,
        "search_str" => Click::SearchField,
        "search_but" => Click::SearchButton,
        "open_edit_ctgs_but" => Click::EditCategories,
        _ => return None,
    })
}

pub fn tooltip(path: &[String]) -> Option<String> {
    let last = path.last()?.as_str();
    if let Some(tab) = path.iter().find_map(|p| id_after(p, "flt_"))
        && path.iter().any(|p| p == "header")
    {
        return Some(format!("${{friendlist.tip.tab.{tab}}}"));
    }
    let key = match last {
        "start_chat" => "friendlist.tip.im",
        "follow_friend" => "friendlist.tip.follow",
        RELATIONSHIP_REGION => "friendlist.tip.relationship",
        "user_info_region" | "bg_region" => "infostand.profile.link.tooltip",
        "button_open_minimail" => "friendlist.tip.compose",
        "button_open_homepage" => "friendlist.tip.home",
        "button_room_invite" => "friendlist.tip.invite",
        "button_search" | "friend_search" | "search_but" => "friendlist.tip.search",
        "button_remove_friend" => "friendlist.tip.remove",
        "accept" => "friendlist.tip.accept",
        "reject" => "friendlist.tip.decline",
        "accept_all_but" => "friendlist.tip.acceptall",
        "reject_all_but" => "friendlist.tip.declineall",
        "ask_for_friend" => "friendlist.tip.addfriend",
        "search_str" => "friendlist.tip.searchstr",
        "open_edit_ctgs_but" => "friendlist.tip.preferences",
        _ => return None,
    };
    Some(format!("${{{key}}}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_rows_and_buttons() {
        assert_eq!(classify(&path(&["w", "main_content", "flt_3", "header", "hdr_search"])), Some(Click::Tab(TabId::Search)));
        assert_eq!(classify(&path(&["w", "flt_1", "tab_content", "list_content", "friend_7", "start_chat"])), Some(Click::Chat(7)));
        assert_eq!(classify(&path(&["w", "flt_1", "tab_content", "list_content", "friend_7"])), Some(Click::Friend(7)));
        assert_eq!(classify(&path(&["w", "list_content", "cat_-1"])), Some(Click::Category(-1)));
        assert_eq!(classify(&path(&["w", "list_content", "cat_0", "pager", "page_2"])), Some(Click::Page(0, 2)));
        assert_eq!(classify(&path(&["w", "list_content", "request_4", "reject"])), Some(Click::Decline(4)));
        assert_eq!(classify(&path(&["w", "list_content", "hit_9", "ask_for_friend"])), Some(Click::AskFriend(9)));
        assert_eq!(classify(&path(&["w", "tab_footer", "border", "button_remove_friend"])), Some(Click::Remove));
        assert_eq!(classify(&path(&["w", "titlebar", "header_button_close"])), Some(Click::Close));
    }
}
