use proto::messages::GroupDetails;
use ui::window::Window;

use super::view::badge_widget;
use crate::content::GroupLayouts;
use crate::windows::GUTTER;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Toggle,
    Info,
    Join,
    Manage,
}

pub fn classify(path: &[String]) -> Option<Action> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "title_region" => Action::Toggle,
            "info_region" => Action::Info,
            "join_button" | "request_membership_button" => Action::Join,
            "manage_button" => Action::Manage,
            _ => return None,
        })
    })
}

pub fn clear_icon(window: &mut Window) {
    let Some(icon) = window.root.find("group_base_icon").map(|icon| icon.rect) else { return };
    if let Some(header) = window.node_mut("header_txt") {
        header.rect.x = header.rect.x.max(icon.x + icon.w - GUTTER as i32);
    }
}

pub struct RoomGroupInfo {
    pub window: Option<Window>,
    pub group: Option<GroupDetails>,
    pub expected: i32,
    pub expanded: bool,
}

impl Default for RoomGroupInfo {
    fn default() -> Self {
        Self { window: None, group: None, expected: 0, expanded: true }
    }
}

impl RoomGroupInfo {
    pub fn close(&mut self) {
        if let Some(window) = self.window.as_mut() {
            window.visible = false;
            self.expected = 0;
            self.group = None;
        }
    }

    pub fn displays(&self, group_id: i32) -> bool {
        self.window.is_some() && self.group.as_ref().is_some_and(|g| g.group_id == group_id)
    }

    pub fn visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    pub fn refresh(&mut self, layouts: &GroupLayouts, badge: Option<&str>) {
        let Some(group) = self.group.as_ref().filter(|g| g.is_guild) else { return };
        let window = self.window.get_or_insert_with(|| Window::new(layouts.room_info.root.clone()));
        let expanded = self.expanded;
        window.show("bg_expanded", expanded);
        window.show("bg_contracted", !expanded);
        window.show("group_name_txt", expanded);
        window.show("join_button", expanded && group.joining_allowed());
        window.enable("join_button", true);
        window.show("request_membership_button", expanded && group.request_membership_allowed());
        window.show("manage_button", expanded && group.is_owner);
        window.show("group_logo", expanded);
        window.caption("group_name_txt", group.name.clone());
        window.show("info_region", expanded);
        if let Some(logo) = window.node_mut("group_logo") {
            badge_widget(logo, badge);
        }
        let background = if expanded { "bg_expanded" } else { "bg_contracted" };
        let height = window.root.find(background).map(|b| b.rect.h);
        if let Some(h) = height {
            window.root.rect.h = h;
        }
        window.visible = true;
        window.arrange();
    }

    pub fn height(&self) -> i32 {
        self.window.as_ref().filter(|w| w.visible).map_or(0, |w| w.root.rect.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_map_to_actions() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "title_region"])), Some(Action::Toggle));
        assert_eq!(classify(&path(&["", "content_cont", "manage_button"])), Some(Action::Manage));
        assert_eq!(classify(&path(&["", "content_cont"])), None);
    }
}
