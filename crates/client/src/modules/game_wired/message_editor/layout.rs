use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::skin::State;

use super::super::form::{Caption, Control, ControlId, Detached};
use super::super::hit::Hit;
use super::super::layout::{Env, Layouter, at};
use super::toolbar::{Palette, SWATCHES, Tool, Toolbar};

const TOOLBAR: &str = "message_editor_toolbar";
const PALETTE: &str = "message_editor_palette";
const PREVIEW: &str = "message_editor_preview";
const SWATCH_LIST: &str = "swatch_list";
const SWATCH_SPACING: i32 = 3;
const BUTTON_SPACING: i32 = 5;
const EXPANDED_BOTTOM_PADDING: i32 = 5;
const CONTENT: &str = "_CONTENT";
const TAGS: [(&str, Tool, &str); 4] = [
    ("bold_button", Tool::Bold, "bold.tooltip"),
    ("italic_button", Tool::Italic, "italic.tooltip"),
    ("underline_button", Tool::Underline, "underline.tooltip"),
    ("color_button", Tool::Color, "color.tooltip"),
];

fn key(name: &str) -> Caption {
    Caption::params(format!("message_editor.{name}"))
}

fn offset_of(node: &Node, name: &str) -> Option<(i32, i32)> {
    node.children.iter().find_map(|c| {
        let (x, y) = if &*c.name == name { (0, 0) } else { offset_of(c, name)? };
        Some((c.rect.x + x, c.rect.y + y))
    })
}

impl<E: Env> Layouter<'_, E> {
    fn color_text(&self, node: &mut Node, color: u32) {
        node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
    }

    fn captioned_button(&mut self, toolbar: &mut Node, name: &str, hit: Hit, caption: &str) -> i32 {
        let caption = self.localize(&key(caption));
        let Some(button) = toolbar.find_mut(name) else { return 0 };
        button.name = hit.name().into();
        button.set_caption(&caption);
        self.env.fit(button);
        button.rect.w
    }

    pub(in crate::modules::game_wired) fn message_toolbar(&mut self, id: ControlId, toolbar: &Toolbar, e: i32) -> Node {
        let mut node = self.style.element(TOOLBAR);
        node.resize(e, node.rect.h);
        for (name, tool, tooltip) in TAGS {
            let tooltip = self.localize(&key(tooltip));
            if let Some(button) = node.find_mut(name) {
                button.name = Hit::Tool(id, tool.code()).name().into();
                button.vars.insert(TOOL_TIP_CAPTION.into(), tooltip.into());
            }
        }
        if let Some(label) = node.find_mut("color_label") {
            self.color_text(label, toolbar.color);
        }
        let align = Hit::Tool(id, Tool::Align.code());
        let placeholder = Hit::Tool(id, Tool::Placeholder.code());
        let align_width = self.captioned_button(&mut node, "align_button", align, "align");
        let placeholder_width = self.captioned_button(&mut node, "placeholder_button", placeholder, "add_placeholder");
        let x = (e - align_width - placeholder_width - BUTTON_SPACING) / 2;
        let tooltip = self.localize(&key("align.tooltip"));
        if let Some(button) = node.find_mut(&align.name()) {
            button.rect.x = x;
            button.vars.insert(TOOL_TIP_CAPTION.into(), tooltip.into());
        }
        let mut bottom_right = (0, 0);
        if let Some(button) = node.find_mut(&placeholder.name()) {
            button.rect.x = x + align_width + BUTTON_SPACING;
            bottom_right = (button.rect.x + button.rect.w, button.rect.y + button.rect.h);
            if self.form.dropdown(toolbar.placeholders).is_none_or(|d| d.options.is_empty()) {
                button.state = State::Disabled;
            }
        }
        let count = self.form.input(toolbar.area).map_or_else(String::new, |t| format!("{}/{}", t.text.chars().count(), t.max_chars));
        let soft = self.style.m.soft_text_color;
        if let Some(counter) = node.find_mut("counter") {
            counter.caption = count;
            counter.rect.x = e - counter.rect.w;
            counter.vars.insert("auto_size".into(), "right".into());
            self.color_text(counter, soft);
        }
        let mut menu = self.control(toolbar.placeholders, 0);
        menu.visible = false;
        let menu_width = menu.rect.w;
        node.children.push(at(menu, bottom_right.0 - menu_width, bottom_right.1));
        at(node, 0, 0)
    }

    fn message_palette(&mut self, id: ControlId) -> Node {
        let mut palette = self.style.element(PALETTE);
        let Some(list) = palette.find_mut(SWATCH_LIST) else { return palette };
        let template = list.children.pop().unwrap_or_default();
        let step = template.rect.w + SWATCH_SPACING;
        for (i, swatch) in SWATCHES.iter().enumerate() {
            let mut node = at(template.clone(), i as i32 * step, 0);
            node.name = Hit::Tool(id, Tool::Swatch(i).code()).name().into();
            let tooltip = self.localize(&key(&format!("color.{}.tooltip", swatch.tag)));
            node.vars.insert(TOOL_TIP_CAPTION.into(), tooltip.into());
            if let Some(color) = node.find_mut("swatch_color") {
                color.color = Some(swatch.shown_color);
            }
            list.children.push(node);
        }
        let grown = SWATCHES.len() as i32 * step - SWATCH_SPACING - list.rect.w;
        list.rect.w += grown;
        palette.rect.w += grown;
        palette
    }

    pub(in crate::modules::game_wired) fn open_palette(&mut self, frame: &mut Node, detached: &Detached) {
        let open = self.form.controls.iter().enumerate().find_map(|(i, c)| match c {
            Control::MessageToolbar(t) if t.palette == Palette::Open => Some(ControlId(i)),
            _ => None,
        });
        let Some(id) = open.filter(|_| detached.visible) else { return };
        let button = Hit::Tool(id, Tool::Color.code()).name();
        let Some(height) = frame.find(&button).map(|b| b.rect.h) else { return };
        let palette = self.message_palette(id);
        let Some(content) = frame.find_tag_mut(CONTENT) else { return };
        let Some((x, y)) = offset_of(content, &button) else { return };
        content.children.push(at(palette, x, y + height));
    }

    pub(in crate::modules::game_wired) fn message_preview(&mut self, id: ControlId, bubble: Option<(i32, i32)>, e: i32) -> Node {
        let mut node = self.style.element(PREVIEW);
        node.rect.w = e;
        let title = self.localize(&key("preview.title"));
        let soft = self.style.m.soft_text_color;
        if let Some(text) = node.find_mut("preview_title") {
            text.rect.w = e;
            text.caption = title;
            self.color_text(text, soft);
        }
        let Some(area) = node.find_mut("preview_area") else { return node };
        area.rect.w = e;
        area.clipping = true;
        let smallest = area.rect.h;
        let (width, height) = bubble.unwrap_or_default();
        area.rect.h = smallest.max(height);
        let grown = area.rect.h - smallest;
        if let Some(bitmap) = area.find_mut("preview_bitmap") {
            bitmap.name = Hit::message_bubble(id).into();
            bitmap.visible = bubble.is_some();
            bitmap.rect.w = width;
            bitmap.rect.h = height;
            bitmap.rect.x = ((e - width) / 2).max(0);
            bitmap.rect.y = (smallest + grown - height) / 2;
        }
        node.rect.h += grown + if grown > 0 { EXPANDED_BOTTOM_PADDING } else { 0 };
        at(node, 0, 0)
    }
}
