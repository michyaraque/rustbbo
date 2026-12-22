use crate::content::localization::Params;
use std::sync::Arc;

use assets::gamedata::Gamedata;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::colors::ColorGrid;
use super::data::{Data, RIGHTS_MEMBERS, Settings, Step, TYPE_EXCLUSIVE, TYPE_PRIVATE, TYPE_REGULAR};
use super::editor_view::{apply_colors, color_items, items_mut, set_asset};

const HEADER_CAPTION_Y: i32 = 43;
const HEADER_DESC_Y: i32 = 69;
const EDIT_HEADER_TEXTS_OFFSET: i32 = -20;
const CREATE_HEADER_BITMAP_OFFSET: i32 = 36;
const STEP_TITLE_Y_ACTIVE: i32 = 5;
const STEP_TITLE_Y_INACTIVE: i32 = 9;
const CREDIT_Y_ACTIVE: i32 = 6;
const CREDIT_Y_INACTIVE: i32 = 10;
const BUY_BORDER_ENABLED: u32 = 0xFFC300;
const BUY_BORDER_DISABLED: u32 = 0xAAAAAA;
const BADGE_NAMESPACE: &str = "badge_image:";
pub const EDIT_TABS: [Step; 4] = [Step::Identity, Step::Badge, Step::Colors, Step::Settings];
pub const TYPE_BUTTONS: [(&str, i32); 3] =
    [("rb_type_regular", TYPE_REGULAR), ("rb_type_exclusive", TYPE_EXCLUSIVE), ("rb_type_private", TYPE_PRIVATE)];
pub const MEMBER_RIGHTS: &str = "cb_member_rights";

#[derive(Clone)]
pub struct Texts(pub Arc<Gamedata>);

impl Texts {
    pub fn get(&self, key: &str) -> String {
        self.0.texts.get(key).unwrap_or_else(|| key.to_string())
    }

    pub fn with(&self, key: &str, params: &[(&str, &str)]) -> String {
        params.iter().fold(self.get(key), |text, (name, value)| text.fill_param(name, value))
    }
}

fn node<'a>(window: &'a mut Window, name: &str) -> Option<&'a mut Node> {
    window.node_mut(name)
}

pub fn step_caption(texts: &Texts, exists: bool, step: Step) -> (String, String) {
    let (caption, desc) =
        if exists { ("group.edit.tabcaption.", "group.edit.tabdesc.") } else { ("group.create.stepcaption.", "group.create.stepdesc.") };
    (texts.get(&format!("{caption}{}", step.id())), texts.get(&format!("{desc}{}", step.id())))
}

pub fn frame(window: &mut Window, data: &Data, step: Step, texts: &Texts) {
    let tabs = !data.exists || data.is_owner;
    for tab in EDIT_TABS {
        if let Some(n) = node(window, &format!("edit_tab_{}", tab.id())) {
            n.visible = tabs;
            n.state = if tab == step { State::Selected } else { State::Default };
        }
    }
    for s in Step::ALL {
        window.show(&format!("step_cont_{}", s.id()), s == step);
        if let Some(n) = node(window, &format!("header_pic_bitmap_step_{}", s.id())) {
            n.rect.y = if data.exists { 0 } else { CREATE_HEADER_BITMAP_OFFSET };
            n.visible = s == step;
        }
    }
    let offset = if data.exists { EDIT_HEADER_TEXTS_OFFSET } else { 0 };
    let (caption, desc) = step_caption(texts, data.exists, step);
    if let Some(n) = node(window, "header_caption_txt") {
        n.caption = caption;
        n.rect.y = HEADER_CAPTION_Y + offset;
    }
    if let Some(n) = node(window, "header_desc_txt") {
        n.caption = desc;
        n.rect.y = HEADER_DESC_Y + offset;
    }
    window.show("edit_guild_tab_context", data.exists);
    window.show("footer_cont", !data.exists);
    window.show("reset_badge", step == Step::Badge && data.exists);
    window.show("reset_colors", step == Step::Colors && data.exists);
    if step == Step::Identity {
        if data.exists {
            let count = data.membership_count.to_string();
            window.caption("step_1_members_txt", texts.with("group.membercount", &[("totalMembers", &count)]));
        }
        for name in ["base_label", "base_dropmenu", "base_warning", "create_room_link_region"] {
            window.show(name, !data.exists);
        }
        window.show("step_1_members_region", data.exists);
    }
    create_header(window, data, step);
}

fn create_header(window: &mut Window, data: &Data, step: Step) {
    window.show("steps_header_cont", !data.exists);
    if data.exists {
        return;
    }
    window.show("next_step_button", step.has_next());
    window.show("previous_step_link_region", step.has_previous());
    window.show("cancel_link_region", !step.has_previous());
    window.show("buy_border", !step.has_next());
    for s in [Step::Identity, Step::Badge, Step::Colors, Step::Confirm] {
        window.show(&format!("gcreate_{}_0", s.id()), s != step);
        window.show(&format!("gcreate_{}_1", s.id()), s == step);
        if let Some(n) = node(window, &format!("step_title_{}", s.id())) {
            n.rect.y = if s == step { STEP_TITLE_Y_ACTIVE } else { STEP_TITLE_Y_INACTIVE };
        }
    }
    if let Some(n) = node(window, "gcreate_icon_credit") {
        n.rect.y = if step == Step::Confirm { CREDIT_Y_ACTIVE } else { CREDIT_Y_INACTIVE };
    }
}

pub fn badge_image(window: &mut Window, data: &Data, asset: Option<&str>) {
    window.show("step_1_badge", data.exists);
    let Some(logo) = node(window, "group_logo") else { return };
    if &*logo.kind == "widget" {
        logo.kind = "static_bitmap".into();
        let plain: Vec<(Box<str>, Box<str>)> =
            logo.vars.iter().filter_map(|(k, v)| k.strip_prefix(BADGE_NAMESPACE).map(|p| (p.into(), v.clone()))).collect();
        logo.vars.extend(plain);
    }
    set_asset(logo, asset.filter(|_| data.exists));
}

pub fn attach_colors(window: &mut Window, grid: &str, template: &Node, colors: &ColorGrid) {
    let Some(list) = colors.colors.as_ref() else { return };
    if let Some(n) = node(window, grid) {
        *items_mut(n) = color_items(template, list);
    }
}

pub fn colors(window: &mut Window, grid: &str, colors: &ColorGrid, swatches: &[&str]) {
    if let Some(n) = node(window, grid) {
        apply_colors(n, colors);
    }
    let Some(color) = colors.selected_color() else { return };
    for swatch in swatches {
        if let Some(n) = node(window, swatch) {
            n.color = Some(color.color);
        }
    }
}

pub fn settings(window: &mut Window, settings: &Settings) {
    let selected = settings.selected_type();
    for (name, kind) in TYPE_BUTTONS {
        window.select(name, kind == selected);
    }
    window.select(MEMBER_RIGHTS, settings.rights_level == RIGHTS_MEMBERS);
}

pub struct Confirm<'a> {
    pub badge: Option<&'a str>,
    pub vip: bool,
    pub name: &'a str,
    pub cost: i32,
}

pub fn confirm(window: &mut Window, confirm: &Confirm, texts: &Texts) {
    if let Some(n) = node(window, "badge_preview_image")
        && confirm.badge.is_some()
    {
        n.kind = "static_bitmap".into();
        set_asset(n, confirm.badge);
    }
    window.enable("buy_button", confirm.vip);
    if let Some(n) = node(window, "buy_border") {
        n.color = Some(if confirm.vip { BUY_BORDER_ENABLED } else { BUY_BORDER_DISABLED });
    }
    window.show("vip_required_border", !confirm.vip);
    window.caption("confirmation_caption", confirm.name);
    window.caption("buy_txt", texts.with("group.create.confirm.buyinfo", &[("amount", &confirm.cost.to_string())]));
}

pub fn inputs(window: &mut Window, fields: [(&str, &str, bool); 2]) {
    for (name, text, focused) in fields {
        if let Some(n) = node(window, name) {
            if n.caption != text {
                n.caption = text.to_string();
            }
            let caret = if focused { "true" } else { "false" };
            if n.var("caret") != Some(caret) {
                n.vars.insert("caret".into(), caret.into());
            }
        }
    }
}
