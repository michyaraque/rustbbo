use ui::window::Window;

use crate::content::FriendListLayouts;

pub struct RelationshipChooser {
    pub friend_id: i32,
    pub window: Window,
}

fn status(item: &str) -> Option<i32> {
    match item {
        "item_none" => Some(0),
        "item_heart" => Some(1),
        "item_smile" => Some(2),
        "item_bobba" => Some(3),
        _ => None,
    }
}

impl RelationshipChooser {
    pub fn at(layouts: &FriendListLayouts, friend_id: i32, (x, y): (i32, i32)) -> Self {
        let mut window = Window::new(layouts.relationship_chooser.root.clone());
        window.arrange();
        window.origin = (x - window.root.rect.x, y - window.root.rect.y);
        Self { friend_id, window }
    }

    pub fn status_at(&self, x: i32, y: i32) -> Option<i32> {
        self.window.hit(x, y)?.iter().rev().find_map(|name| status(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_sets_its_status() {
        let statuses = ["item_none", "item_heart", "item_smile", "item_bobba", "items"].map(status);
        assert_eq!(statuses, [Some(0), Some(1), Some(2), Some(3), None]);
    }
}
