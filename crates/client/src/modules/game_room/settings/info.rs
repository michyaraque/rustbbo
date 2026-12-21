use ui::layout::Node;
use ui::window::Window;

use super::room::{Navigation, ROOM_CONTROLLER, column, hide_children, lowest_point};

const CONTENT_TAG: &str = "_CONTENT";
const DETAILS: [&str; 8] =
    ["room_name", "owner_name_cont", "rating_cont", "ranking_cont", "padding_cont", "tags", "room_desc", "thumbnail_container"];
const BUTTONS: [&str; 7] = [
    "room_settings_button",
    "raid_protection_settings_button",
    "room_filter_button",
    "floor_plan_editor_button",
    "staff_pick_button",
    "room_report_button",
    "room_muteall_button",
];
const SECTIONS: [&str; 5] = ["room_details", "public_space_details", "guild_info", "embed_info", "buttons_cont"];
const TAG_COUNT: usize = 4;
const TAG_ROW: i32 = 14;
const TEXT_PAD: i32 = 5;
const TAG_PAD: i32 = 3;
const GUILD_X: i32 = 11;
const FRAME_EXTRA: i32 = 45;
const ROW_SPACING: i32 = 3;
const OWNER_AREA: i32 = 1000;
const OWNER_ROW: i32 = 10;
const OWNER_SPACING: i32 = 2;
const OWNER_INDENT: i32 = 5;

#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub can_edit: bool,
    pub custom_filter: bool,
    pub report: bool,
    pub mute_all: bool,
    pub embed: bool,
    pub thumbnail: Thumbnail,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Thumbnail {
    #[default]
    Hidden,
    Shown {
        url: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoClick {
    Close,
    RoomSettings,
    MakeHome,
    AddFavourite,
    RemoveFavourite,
    MuteAll,
    RemoveRights,
    OwnerName,
    FloorPlanEditor,
    ReportRoom,
    AddThumbnail,
    Unported(&'static str),
}

pub fn classify(path: &[String]) -> Option<InfoClick> {
    path.iter().rev().find_map(|n| match n.as_str() {
        "header_button_close" => Some(InfoClick::Close),
        "room_settings_button" => Some(InfoClick::RoomSettings),
        "make_home_region" => Some(InfoClick::MakeHome),
        "make_favourite_region" => Some(InfoClick::AddFavourite),
        "favourite_region" => Some(InfoClick::RemoveFavourite),
        "room_muteall_button" => Some(InfoClick::MuteAll),
        "remove_rights_region" => Some(InfoClick::RemoveRights),
        "owner_name_cont" => Some(InfoClick::OwnerName),
        "room_filter_button" => Some(InfoClick::Unported("room filter")),
        "floor_plan_editor_button" => Some(InfoClick::FloorPlanEditor),
        "room_report_button" => Some(InfoClick::ReportRoom),
        "add_thumbnail_region" => Some(InfoClick::AddThumbnail),
        "embed_info_region" => Some(InfoClick::Unported("embed info")),
        _ => None,
    })
}

fn bitmap(window: &mut Window, name: &str, visible: bool) {
    if let Some(n) = window.node_mut(name) {
        n.visible = visible;
        n.vars.insert("asset_uri".into(), format!("{name}_png").into());
    }
}

fn layout_in_area(node: &mut Node, width: i32, row: i32, spacing: i32, indent: i32) {
    let (mut x, mut y) = (indent, 0);
    for child in node.children.iter_mut().filter(|c| c.visible) {
        if x > 0 && x + child.rect.w > width {
            x = 0;
            y += row;
        }
        child.rect.x = x;
        child.rect.y = y;
        x += child.rect.w + spacing;
    }
}

pub struct InfoView {
    pub window: Window,
}

impl InfoView {
    pub fn new(template: &Node) -> Self {
        Self { window: Window::new(template.clone()) }
    }

    pub fn refresh(
        &mut self,
        nav: &Navigation,
        flags: &Flags,
        tag: &Node,
        localize: &dyn Fn(&str) -> String,
        measure: &mut dyn FnMut(&Node) -> (i32, i32),
    ) {
        let Some(entered) = nav.entered.as_ref() else { return };
        let room = &entered.room;
        let w = &mut self.window;
        if let Some(content) = w.root.find_tag_mut(CONTENT_TAG) {
            hide_children(content);
        }
        let home = room.id == nav.home_room;
        bitmap(w, "remove_rights", nav.controller_level == ROOM_CONTROLLER && !nav.owner);
        for name in ["make_home", "favourite", "make_favourite"] {
            bitmap(w, name, true);
        }
        w.show("make_home_region", !home);
        w.show("favourite_region", !nav.owner && nav.is_favourite());
        w.show("make_favourite_region", !nav.owner && !nav.is_favourite());
        bitmap(w, "home", home);
        bitmap(w, "icon_weblink", true);
        if let Some(name) = w.node_mut("room_name") {
            name.caption = room.name.clone();
            name.rect.h = measure(name).1 + TEXT_PAD;
        }
        let show_owner = room.show_owner && room.owner_id > 0;
        w.show("owner_name_cont", show_owner);
        w.caption("owner_name", room.owner_name.clone());
        w.show("icon_eye_over", false);
        if let Some(owner) = w.node_mut("owner_name_cont") {
            layout_in_area(owner, OWNER_AREA, OWNER_ROW, OWNER_SPACING, OWNER_INDENT);
        }
        self.refresh_tags(&room.tags, tag, measure);
        let w = &mut self.window;
        if let Some(desc) = w.node_mut("room_desc") {
            desc.caption = room.description.clone();
            desc.visible = !room.description.is_empty();
            if desc.visible {
                desc.rect.h = measure(desc).1 + TEXT_PAD;
            }
        }
        w.show("rating_region", nav.can_rate);
        w.caption("rating_txt", nav.rating.to_string());
        w.show("ranking_cont", room.ranking > 0);
        w.caption("ranking_txt", room.ranking.to_string());
        for (cont, caption, value) in [("rating_cont", "rating_caption", "rating_txt"), ("ranking_cont", "ranking_caption", "ranking_txt")]
        {
            label_and_value(w, cont, caption, value, measure);
        }
        if let (Some(txt), Some(region)) = (w.root.find("rating_txt").map(|t| t.rect), w.node_mut("rating_region")) {
            region.rect.x = txt.x + txt.w + TEXT_PAD;
        }
        w.show("thumbnail_container", flags.thumbnail != Thumbnail::Hidden);
        if let Thumbnail::Shown { url } = &flags.thumbnail {
            w.show("add_thumbnail_region", flags.can_edit);
            if let Some(image) = w.node_mut("thumbnail_image") {
                image.vars.insert("asset_uri".into(), url.as_str().into());
            }
        }
        if let Some(details) = w.node_mut("room_details") {
            let top = details.find("room_name").map_or(0, |n| n.rect.y);
            column(details, &DETAILS, top, 0);
            details.visible = true;
            details.rect.h = lowest_point(details);
        }
        self.refresh_embed(flags.embed);
        self.refresh_buttons(nav, flags, localize);
        self.layout_content();
    }

    fn refresh_tags(&mut self, tags: &[String], template: &Node, measure: &mut dyn FnMut(&Node) -> (i32, i32)) {
        let Some(details) = self.window.node_mut("room_details") else { return };
        let width = details.rect.w;
        let Some(container) = details.find_mut("tags") else { return };
        container.children.clear();
        for (i, text) in tags.iter().take(TAG_COUNT).enumerate().filter(|(_, t)| !t.is_empty()) {
            let mut tag = template.clone();
            tag.name = format!("tag.{i}").into();
            if let Some(txt) = tag.find_mut("txt") {
                txt.caption = format!("#{text}");
                txt.rect.w = measure(txt).0 + TEXT_PAD;
            }
            let txt_w = tag.find("txt").map_or(0, |t| t.rect.w);
            tag.resize(txt_w + TAG_PAD, tag.rect.h);
            for piece in ["l", "m", "r"] {
                if let Some(bg) = tag.find_mut(&format!("bg_{piece}")) {
                    bg.vars.insert("asset_uri".into(), format!("tag_{piece}_png").into());
                }
            }
            container.children.push(tag);
        }
        let area = width - container.rect.x;
        layout_in_area(container, area, TAG_ROW, 0, 0);
        container.rect.h = lowest_point(container);
        container.visible = !tags.is_empty();
    }

    fn refresh_embed(&mut self, enabled: bool) {
        let Some(embed) = self.window.node_mut("embed_info") else { return };
        if !enabled {
            embed.visible = false;
            return;
        }
        embed.visible = true;
        for name in ["embed_info_txt", "embed_src_txt", "embed_info_region"] {
            if let Some(n) = embed.find_mut(name) {
                n.visible = false;
            }
        }
        embed.rect.h = lowest_point(embed) + TEXT_PAD;
        let height = embed.rect.h;
        if let Some(region) = embed.find_mut("embed_info_region") {
            region.visible = true;
            region.rect.h = height;
        }
    }

    fn refresh_buttons(&mut self, nav: &Navigation, flags: &Flags, localize: &dyn Fn(&str) -> String) {
        let Some(entered) = nav.entered.as_ref() else { return };
        let w = &mut self.window;
        w.show("room_settings_button", flags.can_edit);
        w.show("raid_protection_settings_button", false);
        w.show("room_filter_button", flags.can_edit && flags.custom_filter);
        if !flags.report {
            w.show("room_report_button", false);
        }
        w.show("staff_pick_button", false);
        w.show("room_muteall_button", entered.can_mute && flags.mute_all);
        let mute = if entered.all_muted { "${navigator.muteall_on}" } else { "${navigator.muteall_off}" };
        if let Some(button) = w.node_mut("room_muteall_button") {
            button.set_caption(&localize(mute));
        }
        w.show("floor_plan_editor_button", nav.controller_level >= ROOM_CONTROLLER);
        if let Some(buttons) = w.node_mut("buttons_cont") {
            column(buttons, &BUTTONS, 0, ROW_SPACING);
            buttons.visible = buttons.children.iter().any(|c| c.visible);
            buttons.rect.h = lowest_point(buttons);
        }
    }

    fn layout_content(&mut self) {
        let Some(content) = self.window.root.find_tag_mut(CONTENT_TAG) else { return };
        column(content, &SECTIONS, 0, ROW_SPACING);
        if let Some(guild) = content.find_mut("guild_info") {
            guild.rect.x = GUILD_X;
        }
        let height = lowest_point(content) + FRAME_EXTRA;
        let width = self.window.root.rect.w;
        self.window.root.resize(width, height);
        self.window.arrange();
    }
}

fn label_and_value(w: &mut Window, cont: &str, caption: &str, value: &str, measure: &mut dyn FnMut(&Node) -> (i32, i32)) {
    let Some(container) = w.node_mut(cont) else { return };
    let Some(label) = container.find_mut(caption) else { return };
    label.rect.w = measure(label).0;
    let (mut x, y) = (label.rect.x, label.rect.y);
    for name in [caption, value] {
        if let Some(n) = container.children.iter_mut().find(|c| &*c.name == name).filter(|n| n.visible) {
            n.rect.x = x;
            n.rect.y = y;
            x += n.rect.w + ROW_SPACING;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_map_to_the_reference_handlers() {
        let path = |n: &str| vec!["event_window".to_string(), n.to_string()];
        assert_eq!(classify(&path("room_settings_button")), Some(InfoClick::RoomSettings));
        assert_eq!(classify(&path("make_favourite_region")), Some(InfoClick::AddFavourite));
        assert_eq!(classify(&path("floor_plan_editor_button")), Some(InfoClick::FloorPlanEditor));
        assert_eq!(classify(&path("room_report_button")), Some(InfoClick::ReportRoom));
        assert_eq!(classify(&path("room_name")), None);
    }

    #[test]
    fn area_layout_wraps_rows() {
        let child = |w| Node { rect: ui::skin::Rect::new(0, 0, w, 10), ..Node::default() };
        let mut node = Node { children: vec![child(40), child(40), child(40)], ..Node::default() };
        layout_in_area(&mut node, 100, 14, 0, 0);
        let at: Vec<_> = node.children.iter().map(|c| (c.rect.x, c.rect.y)).collect();
        assert_eq!(at, [(0, 0), (40, 0), (0, 14)]);
    }
}
