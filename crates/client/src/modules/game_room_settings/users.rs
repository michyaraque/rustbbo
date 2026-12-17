use proto::messages::RoomUser;
use ui::layout::Node;

pub const DISPLAY_LIMIT: usize = 200;
const ROW_HEIGHT: i32 = 20;
const ODD: u32 = 0xFFFFFF;
const EVEN: u32 = 0xE9E9E1;
const HIGHLIGHT: u32 = 0xB6D9FF;
const SELECTED: u32 = 0x9AB8D9;
const ROW_PREFIX: &str = "user_";
const NAME: &str = "user_name_txt";
const ARROW: &str = "arrow_icon";
const EYE_OFF: &str = "icon_eye_off";
const EYE_OVER: &str = "icon_eye_over";
pub const INFO: &str = "user_info_region";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserList {
    Rights,
    Friends,
    Banned,
}

impl UserList {
    pub const ALL: [UserList; 3] = [Self::Rights, Self::Friends, Self::Banned];

    pub fn list(self) -> &'static str {
        match self {
            Self::Rights => "users_with_rights_item_list",
            Self::Friends => "friends_item_list",
            Self::Banned => "moderation_banned_users",
        }
    }
}

pub fn visible_users<'a>(users: &'a [RoomUser], filter: &str) -> Vec<&'a RoomUser> {
    let needle = filter.to_lowercase();
    users.iter().filter(|u| filter.is_empty() || u.name.to_lowercase().contains(&needle)).take(DISPLAY_LIMIT).collect()
}

pub fn background(index: usize, highlighted: bool, selected: Option<usize>) -> u32 {
    if selected == Some(index) {
        return SELECTED;
    }
    if highlighted {
        HIGHLIGHT
    } else if !index.is_multiple_of(2) {
        ODD
    } else {
        EVEN
    }
}

pub fn rows(template: &Node, users: &[&RoomUser], highlighted: i32, selected: Option<usize>) -> Vec<Node> {
    users
        .iter()
        .enumerate()
        .map(|(i, user)| {
            let mut row = template.clone();
            row.name = format!("{ROW_PREFIX}{i}").into();
            row.color = Some(background(i, user.id == highlighted, selected));
            row.alpha = u8::MAX;
            row.rect.h = ROW_HEIGHT;
            if let Some(name) = row.find_mut(NAME) {
                name.caption = user.name.clone();
            }
            for (icon, visible) in [(EYE_OFF, true), (EYE_OVER, false), (ARROW, false)] {
                if let Some(n) = row.find_mut(icon) {
                    n.visible = visible;
                }
            }
            row
        })
        .collect()
}

pub fn hover(list: &mut Node, hovered: Option<usize>, highlighted: &[bool], selected: Option<usize>) {
    for (i, row) in list.children.iter_mut().enumerate() {
        let over = hovered == Some(i);
        row.alpha = u8::MAX;
        row.color = Some(if over { HIGHLIGHT } else { background(i, highlighted.get(i).copied().unwrap_or(false), selected) });
        if let Some(arrow) = row.find_mut(ARROW) {
            arrow.visible = over;
        }
    }
}

pub fn row_at(path: &[String]) -> Option<usize> {
    path.iter().find_map(|n| n.strip_prefix(ROW_PREFIX)?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn user(id: i32, name: &str) -> RoomUser {
        RoomUser { id, name: name.into() }
    }

    #[test]
    fn rows_alternate_and_highlight_the_last_changed_user() {
        let name = Node { name: NAME.into(), ..Node::default() };
        let template = Node { name: "user_container".into(), rect: Rect::new(0, 0, 111, 20), children: vec![name], ..Node::default() };
        let users = [user(1, "Ana"), user(2, "Bo"), user(3, "Cy")];
        let shown = visible_users(&users, "");
        let built = rows(&template, &shown, 2, None);
        let colors: Vec<_> = built.iter().map(|r| r.color).collect();
        assert_eq!(colors, [Some(EVEN), Some(HIGHLIGHT), Some(EVEN)]);
        assert_eq!(built[2].find(NAME).unwrap().caption, "Cy");
        assert_eq!(visible_users(&users, "b").len(), 1);
        assert_eq!(row_at(&["list".into(), "user_2".into(), "bg_region".into()]), Some(2));
        assert_eq!(background(1, false, Some(1)), SELECTED);
    }
}
