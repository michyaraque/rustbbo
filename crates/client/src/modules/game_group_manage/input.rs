use super::data::Step;
use super::editor_view::{COLOR_PREFIX, LAYER_PREFIX, PART_PREFIX, index_after};
use super::manage::{BASE_MENU, DESC_FIELD, NAME_FIELD, PRIMARY_GRID, SECONDARY_GRID};
use super::view::{MEMBER_RIGHTS, TYPE_BUTTONS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Tab(Step),
    Next,
    Previous,
    Cancel,
    Buy,
    Vip,
    CreateRoom,
    Members,
    ResetBadge,
    ResetColors,
    Input(&'static str),
    BaseMenu,
    LayerPart(usize),
    LayerPosition(usize),
    LayerColor(usize, usize),
    Part(usize),
    Primary(usize),
    Secondary(usize),
    Type(i32),
    Rights,
}

fn has(path: &[String], name: &str) -> bool {
    path.iter().any(|p| p == name)
}

fn indexed(path: &[String]) -> Option<Click> {
    let color = index_after(path, COLOR_PREFIX);
    if let Some(layer) = index_after(path, LAYER_PREFIX) {
        return match color {
            Some(color) => Some(Click::LayerColor(layer, color)),
            None if has(path, "part_button") => Some(Click::LayerPart(layer)),
            None if has(path, "position_grid") => Some(Click::LayerPosition(layer)),
            None => None,
        };
    }
    if let Some(color) = color {
        return match () {
            _ if has(path, PRIMARY_GRID) => Some(Click::Primary(color)),
            _ if has(path, SECONDARY_GRID) => Some(Click::Secondary(color)),
            _ => None,
        };
    }
    index_after(path, PART_PREFIX).filter(|_| has(path, "part_select_grid")).map(Click::Part)
}

pub fn classify(path: &[String]) -> Option<Click> {
    if let Some(click) = indexed(path) {
        return Some(click);
    }
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => Click::Close,
            "next_step_button" => Click::Next,
            "previous_step_link_region" => Click::Previous,
            "cancel_link_region" => Click::Cancel,
            "buy_button" => Click::Buy,
            "vip_required_region" => Click::Vip,
            "create_room_link_region" => Click::CreateRoom,
            "step_1_members_region" => Click::Members,
            "reset_badge" => Click::ResetBadge,
            "reset_colors" => Click::ResetColors,
            NAME_FIELD => Click::Input(NAME_FIELD),
            DESC_FIELD => Click::Input(DESC_FIELD),
            BASE_MENU => Click::BaseMenu,
            MEMBER_RIGHTS => Click::Rights,
            name => {
                if let Some(step) = name.strip_prefix("edit_tab_").and_then(|i| i.parse().ok()).and_then(Step::from_id) {
                    return Some(Click::Tab(step));
                }
                return TYPE_BUTTONS.iter().find(|(button, _)| *button == name).map(|&(_, kind)| Click::Type(kind));
            }
        })
    })
}

pub fn hovered_part(path: &[String]) -> Option<usize> {
    match indexed(path) {
        Some(Click::Part(item)) => Some(item),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_map_to_management_actions() {
        assert_eq!(classify(&path(&["groups_main_window", "edit_guild_tab_context", "edit_tab_5"])), Some(Click::Tab(Step::Settings)));
        assert_eq!(
            classify(&path(&["badge_editor", "part_edit_list", "badge_layer_3", "color_selector", "color_7"])),
            Some(Click::LayerColor(3, 7))
        );
        assert_eq!(classify(&path(&["badge_layer_1", "preview_container", "part_button"])), Some(Click::LayerPart(1)));
        assert_eq!(classify(&path(&["badge_layer_2", "position_container", "position_grid"])), Some(Click::LayerPosition(2)));
        assert_eq!(classify(&path(&["border", PRIMARY_GRID, "color_4", "foreground"])), Some(Click::Primary(4)));
        assert_eq!(classify(&path(&["part_select", "part_select_grid", "part_12", "part"])), Some(Click::Part(12)));
        assert_eq!(classify(&path(&["group_type_selector", "rb_type_private"])), Some(Click::Type(2)));
        assert_eq!(classify(&path(&["footer_cont", "buy_border", "buy_button"])), Some(Click::Buy));
        assert_eq!(classify(&path(&["step_cont_1", NAME_FIELD])), Some(Click::Input(NAME_FIELD)));
        assert_eq!(hovered_part(&path(&["part_select_grid", "part_3"])), Some(3));
        assert_eq!(classify(&path(&["step_cont_1"])), None);
    }
}
