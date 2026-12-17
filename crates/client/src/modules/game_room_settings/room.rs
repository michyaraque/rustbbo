use proto::messages::{FlatCategory, GuestRoomResult};
use ui::layout::Node;

pub const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;

#[derive(Debug, Clone, Default)]
pub struct Navigation {
    pub entered: Option<GuestRoomResult>,
    pub entering: i32,
    pub owner: bool,
    pub controller_level: i32,
    pub home_room: i32,
    pub categories: Vec<FlatCategory>,
    pub rating: i32,
    pub can_rate: bool,
    pub favourites: Vec<i32>,
    pub favourites_limit: i32,
}

impl Navigation {
    pub fn can_edit(&self, security_level: i32) -> bool {
        self.entered.is_some() && (self.owner || security_level >= MODERATOR)
    }

    pub fn entered_id(&self) -> i32 {
        self.entered.as_ref().map_or(0, |e| e.room.id)
    }

    pub fn group_id(&self) -> i32 {
        self.entered.as_ref().and_then(|e| e.room.group.as_ref()).map_or(0, |g| g.id)
    }

    pub fn listed_categories(&self, current: i32) -> impl Iterator<Item = &FlatCategory> {
        self.categories.iter().filter(move |c| (c.visible || c.id == current) && !c.automatic)
    }

    pub fn is_favourite(&self) -> bool {
        self.favourites.contains(&self.entered_id())
    }

    pub fn favourites_full(&self) -> bool {
        self.favourites.len() as i32 >= self.favourites_limit
    }

    pub fn leave(&mut self) {
        self.entered = None;
        self.owner = false;
        self.controller_level = 0;
    }
}

pub fn lowest_point(node: &Node) -> i32 {
    node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0)
}

pub fn column(node: &mut Node, names: &[&str], mut y: i32, spacing: i32) {
    for name in names {
        if let Some(child) = node.children.iter_mut().find(|c| &*c.name == *name)
            && child.visible
            && child.rect.h > 0
        {
            child.rect.y = y;
            y += child.rect.h + spacing;
        }
    }
}

pub fn hide_children(node: &mut Node) {
    for child in &mut node.children {
        child.visible = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn child(name: &str, h: i32, visible: bool) -> Node {
        Node { name: name.into(), rect: Rect::new(0, 50, 10, h), visible, ..Node::default() }
    }

    #[test]
    fn columns_skip_hidden_and_empty_children() {
        let mut parent = Node {
            children: vec![child("a", 10, true), child("b", 20, false), child("c", 0, true), child("d", 5, true)],
            ..Node::default()
        };
        column(&mut parent, &["a", "b", "c", "d"], 3, 2);
        let ys: Vec<i32> = parent.children.iter().map(|c| c.rect.y).collect();
        assert_eq!(ys, [3, 50, 50, 15]);
        assert_eq!(lowest_point(&parent), 50);
    }

    #[test]
    fn categories_skip_automatic_and_hidden_unless_current() {
        let cat = |id, visible, automatic| FlatCategory {
            id,
            name: format!("c{id}"),
            visible,
            automatic,
            automatic_key: String::new(),
            global_key: String::new(),
            staff_only: false,
        };
        let nav = Navigation { categories: vec![cat(1, true, false), cat(2, false, false), cat(3, true, true)], ..Navigation::default() };
        assert_eq!(nav.listed_categories(0).map(|c| c.id).collect::<Vec<_>>(), [1]);
        assert_eq!(nav.listed_categories(2).map(|c| c.id).collect::<Vec<_>>(), [1, 2]);
        assert!(!nav.can_edit(9));
    }
}
