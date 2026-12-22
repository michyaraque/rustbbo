use ui::layout::Node;
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::widgets::countdown;

pub const IMAGE_SLOT: &str = "avatar_image";
pub const CLOSE: &str = "close";
pub const BAR_SIZE: (i32, i32) = (162, 16);
const BAR_HIGHLIGHT: i32 = 4;
const BAR_BORDER: u32 = 14_342_874;
const BAR_BACKGROUND: u32 = 3_815_994;
pub const HAPPINESS: (u32, u32) = (39_616, 2_085_362);
pub const EXPERIENCE: (u32, u32) = (8_734_654, 10_513_106);
pub const ENERGY: (u32, u32) = (6_200_576, 9_094_430);
pub const WELLBEING: (u32, u32) = (6_200_576, 9_094_430);
const BUTTONS_MAX_WIDTH: i32 = 250;
const BUTTON_HEIGHT: i32 = 25;
const BUTTON_MARGIN: i32 = 5;
const BORDER_PADDING: i32 = 20;
const RESPECT_ICON_GAP: i32 = 2;
const ICONS: [(&str, &str); 6] = [
    ("petrespect_icon", "icon_petrespect"),
    ("status_happiness_icon", "icon_pet_happiness"),
    ("status_experience_icon", "icon_pet_experience"),
    ("status_energy_icon", "icon_pet_energy"),
    ("skill_level_indicator", "pet_skill_level_0"),
    ("status_wellbeing_icon", "icon_pet_wellbeing"),
];
const GROWTH: &str = "growth_status_widget";
const RARITY: &str = "rarity_item_overlay_widget";
const RARITY_LEVEL: &str = "level";
pub const BARS: [&str; 4] = ["happiness", "experience", "energy", "wellbeing"];
pub const BAR_SLOTS: [&str; 4] = ["status_happiness_bitmap", "status_experience_bitmap", "status_energy_bitmap", "status_wellbeing_bitmap"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bar {
    pub value: i32,
    pub max: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Content {
    pub name: String,
    pub breed: String,
    pub level: Option<String>,
    pub skill: Option<(String, usize)>,
    pub monster_plant: bool,
    pub bars: [Option<Bar>; 4],
    pub rarity: Option<String>,
    pub growth: Option<i32>,
    pub rarity_level: Option<i32>,
    pub respect: Option<String>,
    pub age: String,
    pub owner: String,
    pub buttons: Vec<&'static str>,
    pub respect_button: String,
    pub rename_button: String,
}

pub fn prepare(template: &Node) -> Window {
    let mut window = Window::new(template.clone()).in_context(Context::Widgets);
    if let Some(close) = window.root.find_tag_mut(CLOSE) {
        close.name = CLOSE.into();
    }
    for (node, asset) in ICONS {
        if let Some(n) = window.node_mut(node) {
            n.kind = "static_bitmap".into();
            n.vars.insert("asset_uri".into(), asset.into());
        }
    }
    for bar in BAR_SLOTS {
        if let Some(n) = window.node_mut(bar) {
            n.rect.w = BAR_SIZE.0;
            n.rect.h = BAR_SIZE.1;
        }
    }
    for widget in [GROWTH, RARITY] {
        if let Some(n) = window.node_mut(widget) {
            n.kind = "container".into();
            n.visible = false;
        }
    }
    window
}

fn show_growth(window: &mut Window, seconds: Option<i32>, ui: &UiContent, texts: impl Fn(&str) -> String) {
    let Some(widget) = window.node_mut(GROWTH) else { return };
    widget.visible = seconds.is_some();
    if let Some(seconds) = seconds {
        widget.children = vec![countdown::clock(&ui.landing.countdown.root, countdown::DIGITS, seconds, texts)];
    }
}

fn show_rarity(window: &mut Window, level: Option<i32>, ui: &UiContent) {
    let Some(widget) = window.node_mut(RARITY) else { return };
    widget.visible = level.is_some();
    if let Some(level) = level {
        let mut overlay = ui.pets.rarity.root.clone();
        if let Some(text) = overlay.find_mut(RARITY_LEVEL) {
            text.caption = level.to_string();
        }
        widget.children = vec![overlay];
    }
}

pub fn apply(window: &mut Window, content: &Content, ui: &UiContent, text: &mut TextCache, texts: impl Fn(&str) -> String) {
    window.caption("name_text", content.name.clone());
    window.show("name_text", true);
    window.caption("breed_text", content.breed.clone());
    window.show("level_text", content.level.is_some());
    if let Some(level) = &content.level {
        window.caption("level_text", level.clone());
    }
    window.show("status_skill_text", content.skill.is_some());
    window.show("skill_level_indicator", content.skill.is_some());
    if let Some((caption, index)) = &content.skill {
        window.caption("status_skill_text", caption.clone());
        if let Some(n) = window.node_mut("skill_level_indicator") {
            n.vars.insert("asset_uri".into(), format!("pet_skill_level_{index}").into());
        }
    }
    window.show("status_item_list_default", !content.monster_plant);
    window.show("status_item_list_monsterplant", content.monster_plant);
    for (name, bar) in BARS.iter().zip(&content.bars) {
        if let Some(bar) = bar {
            window.caption(&format!("status_{name}_value_text"), bar.text.clone());
        }
    }
    window.show("growth_status_text", content.growth.is_some());
    show_growth(window, content.growth, ui, texts);
    show_rarity(window, content.rarity_level, ui);
    for rarity in ["status_item_list_default", "status_item_list_monsterplant"] {
        let Some(list) = window.node_mut(rarity) else { continue };
        if let Some(n) = list.find_mut("status_rarity_level") {
            n.visible = content.rarity.is_some();
            n.caption = content.rarity.clone().unwrap_or_default();
        }
    }
    window.show("petrespect_text", content.respect.is_some());
    window.show("petrespect_icon", content.respect.is_some());
    window.caption("petrespect_text", content.respect.clone().unwrap_or_default());
    window.caption("age_text", content.age.clone());
    window.caption("owner_text", content.owner.clone());
    for (button, caption) in [("btn_petrespect", &content.respect_button), ("btn_rename", &content.rename_button)] {
        if let Some(n) = window.node_mut(button) {
            n.set_caption(caption);
        }
    }
    crate::windows::autosize(window, ui, text);
    let respect = window.root.find("petrespect_text").map(|n| n.rect);
    if let (Some(local), Some(icon)) = (respect, window.node_mut("petrespect_icon")) {
        icon.rect.x = local.x + local.w + RESPECT_ICON_GAP;
    }
    arrange_buttons(window, &content.buttons, false);
}

pub fn arrange_buttons(window: &mut Window, shown: &[&str], reverse: bool) {
    let Some(list) = window.node_mut("button_list") else { return };
    let mut regions: Vec<&mut Node> = list.children.iter_mut().filter(|c| c.has_tag("CMD_BUTTON_REGION")).collect();
    if reverse {
        regions.reverse();
    }
    let (mut right, mut top) = (BUTTONS_MAX_WIDTH, 0);
    for region in regions {
        region.visible = shown.contains(&&*region.name);
        if let Some(width) = region.children.first().map(|b| b.rect.w) {
            region.rect.w = width;
        }
        if !region.visible {
            continue;
        }
        if right - region.rect.w < 0 {
            right = BUTTONS_MAX_WIDTH;
            top += BUTTON_HEIGHT + BUTTON_MARGIN;
        }
        region.rect.x = right - region.rect.w;
        region.rect.y = top;
        right = region.rect.x - BUTTON_MARGIN;
    }
    list.rect.w = BUTTONS_MAX_WIDTH;
    list.rect.h = top + BUTTON_HEIGHT;
}

pub fn fit(window: &mut Window) {
    window.arrange();
    let Some(list) = window.node_mut("infostand_element_list") else { return };
    list.rect.h = list.extent;
    let list_h = list.rect.h;
    let buttons_w = window.node_mut("button_list").filter(|b| b.visible).map_or(0, |b| b.rect.w);
    let Some(border) = window.node_mut("info_border") else { return };
    border.rect.h = list_h + BORDER_PADDING;
    let width = border.rect.w.max(buttons_w);
    window.root.rect.w = width;
    window.arrange();
    for child in &mut window.root.children {
        child.rect.x = width - child.rect.w;
    }
    window.root.rect.h = window.root.extent;
}

pub fn span(start: f64, length: f64, limit: i32) -> Option<(i32, i32)> {
    let from = (start as i32).max(0);
    let to = ((start + length).ceil() as i32).min(limit);
    (from < to).then_some((from, to - from))
}

pub fn bar(value: f64, max: f64, (content, highlight): (u32, u32), white: render::TexRect, out: &mut Vec<render::Quad>) {
    out.clear();
    let max = max.max(1.0);
    let value = value.max(0.0).min(max);
    let ratio = value / max;
    let (w, h) = BAR_SIZE;
    let mut fill = |x: i32, y: i32, fw: i32, fh: i32, color: u32| {
        out.push(render::Quad::sprite(white, x as f32, y as f32, false).scaled(fw as f32, fh as f32).tint(color, 255));
    };
    fill(0, 0, w, h, BAR_BORDER);
    fill(1, 1, w - 2, h - 2, BAR_BACKGROUND);
    if let Some((x, fw)) = span(1.0, ratio * f64::from(w - 2), w) {
        fill(x, 1 + BAR_HIGHLIGHT, fw, h - 2 - BAR_HIGHLIGHT, content);
        fill(x, 1, fw, BAR_HIGHLIGHT, highlight);
    }
}

pub fn format_seconds(seconds: i32) -> String {
    let total = seconds.max(0);
    let (hours, minutes, rest) = (total / 3600, (total % 3600) / 60, total % 60);
    format!("{hours}:{minutes:02}:{rest:02}")
}

pub fn skill_level(level: i32, thresholds: &[i32]) -> usize {
    thresholds.iter().filter(|&&t| t > 0 && level >= t).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_spans_round_like_bitmap_fill_rect() {
        assert_eq!(span(1.0, 0.0, 162), None);
        assert_eq!(span(1.0, 0.4, 162), Some((1, 1)));
        assert_eq!(span(1.0, 80.0, 162), Some((1, 80)));
        assert_eq!(span(1.0, 160.0, 162), Some((1, 160)));
    }

    #[test]
    fn wellbeing_time_and_skill_levels_follow_the_reference() {
        assert_eq!(format_seconds(3725), "1:02:05");
        assert_eq!(format_seconds(59), "0:00:59");
        assert_eq!(skill_level(6, &[0, 2, 5, 8]), 2);
        assert_eq!(skill_level(1, &[2, 5]), 0);
    }
}
