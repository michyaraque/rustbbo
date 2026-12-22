use assets::gamedata::Variables;
use proto::messages::{UI_WARNING, WiredUiConfiguration};
use ui::layout::Node;
use ui::skin::Rect;

use super::super::dialog::Dialog;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::modules::game_wired::style::WiredStyle;

const REGION_PREFIX: &str = "wired_cfg_field_";
pub const INLINE_FIELD: &str = "wired_cfg_inline";
const ADD: &str = "wired_cfg_add";
const REMOVE: &str = "wired_cfg_remove";
const ADD_WIDTH: i32 = 26;
const ADD_GAP: i32 = 26;
const MIN_REGION_HEIGHT: i32 = 22;
const REMOVE_RAISE: i32 = 6;
const TITLE_RAISE: i32 = 4;
const BUTTON_INSET: i32 = 8;
const UNDERLINE_OFFSET: i32 = 5;
const TITLE_MARGIN: i32 = 8;
const CLOSE_GAP: i32 = 6;
const TITLE_SLACK: i32 = 4;
const BODY_SCROLLBAR: i32 = 18;
const EDIT_TOOLTIP: &str = "wired.ui.editor.edit";
const EMPTY_BODY: &str = "wired.ui.editor.empty_body";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Body,
    Primary,
    Secondary,
}

impl Field {
    fn max_length(self) -> usize {
        match self {
            Self::Title => 80,
            Self::Body => 2000,
            Self::Primary | Self::Secondary => 40,
        }
    }

    fn button(self) -> bool {
        matches!(self, Self::Primary | Self::Secondary)
    }

    pub fn multiline(self) -> bool {
        self == Self::Body
    }
}

const FIELDS: [(&str, Field); 5] = [
    ("message_title", Field::Title),
    ("body_scroll", Field::Body),
    ("single_button", Field::Primary),
    ("primary_button", Field::Primary),
    ("secondary_button", Field::Secondary),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline {
    index: usize,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Edit(usize),
    Add,
    Remove,
}

pub struct DialogEditor {
    preview: Dialog,
    pub data: WiredUiConfiguration,
    pub editable: bool,
    pub inline: Option<Inline>,
    hovered_secondary: bool,
    hovered_remove: bool,
    regions: [Rect; FIELDS.len()],
}

fn value(data: &WiredUiConfiguration, field: Field) -> &str {
    match field {
        Field::Title => &data.title,
        Field::Body => &data.body,
        Field::Primary => &data.primary_button_label,
        Field::Secondary => &data.secondary_button_label,
    }
}

fn set_value(data: &mut WiredUiConfiguration, field: Field, text: String) {
    match field {
        Field::Title => data.title = text,
        Field::Body => data.body = text,
        Field::Primary => data.primary_button_label = text,
        Field::Secondary => data.secondary_button_label = text,
    }
}

fn shown(data: &WiredUiConfiguration, field: usize) -> bool {
    match field {
        2 => !data.show_secondary_button,
        3 | 4 => data.show_secondary_button,
        _ => true,
    }
}

impl DialogEditor {
    pub fn new(ui: &UiContent) -> Self {
        Self {
            preview: Dialog::new(ui),
            data: WiredUiConfiguration::default(),
            editable: true,
            inline: None,
            hovered_secondary: false,
            hovered_remove: false,
            regions: [Rect::default(); FIELDS.len()],
        }
    }

    pub fn show(&mut self, data: &WiredUiConfiguration) {
        self.inline = None;
        self.data = WiredUiConfiguration {
            furni_id: data.furni_id,
            kind: data.kind,
            title: data.title.clone(),
            body: data.body.clone(),
            primary_button_label: data.primary_button_label.clone(),
            secondary_button_label: data.secondary_button_label.clone(),
            show_secondary_button: data.show_secondary_button,
            ..WiredUiConfiguration::default()
        };
        self.hovered_remove = false;
    }

    fn adds(&self) -> bool {
        self.editable && self.data.kind == UI_WARNING && !self.data.show_secondary_button
    }

    fn removes(&self) -> bool {
        self.editable && self.data.kind == UI_WARNING && self.data.show_secondary_button && (self.hovered_secondary || self.hovered_remove)
    }

    pub fn build(&mut self, ui: &UiContent, texts: &Variables, cache: &mut TextCache, style: &WiredStyle) -> Node {
        let content = ui.wired_ui.dialog.root.find_tag("_CONTENT").map_or(0, |c| c.rect.w);
        let max_single = if self.adds() { content - 2 * (ADD_GAP + ADD_WIDTH) } else { 0 };
        self.preview.preview(ui, texts, cache, &self.data, max_single);
        if self.data.body.is_empty() {
            self.preview.window.caption("body", texts.get(EMPTY_BODY).unwrap_or_else(|| EMPTY_BODY.to_string()));
            crate::windows::autosize(&mut self.preview.window, ui, cache);
        }
        self.preview.window.origin = (0, 0);
        for (i, (target, field)) in FIELDS.iter().enumerate() {
            let rect = self.preview.window.rect_of(target).unwrap_or_default();
            let width = if *field == Field::Body { rect.w - BODY_SCROLLBAR } else { rect.w };
            self.regions[i] = Rect::new(rect.x, rect.y, width, rect.h.max(MIN_REGION_HEIGHT));
        }
        let editing = self.inline.as_ref().map(|i| i.index);
        let mut root = self.preview.window.root.clone();
        let prefix = self.data.input_prefix();
        let edit_tip = texts.get(EDIT_TOOLTIP).unwrap_or_default();
        for (i, (_, field)) in FIELDS.iter().enumerate() {
            if !shown(&self.data, i) || editing == Some(i) {
                continue;
            }
            let tooltip = match field {
                _ if !self.editable => String::new(),
                Field::Primary => format!("{prefix}.primary"),
                Field::Secondary => format!("{prefix}.secondary"),
                _ => edit_tip.clone(),
            };
            let mut region = Node { kind: "region".into(), name: format!("{REGION_PREFIX}{i}").into(), rect: self.regions[i], ..Node::default() };
            region.params |= ui::param::INPUT_PROCESSOR;
            region.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tooltip.into());
            root.children.push(region);
        }
        let secondary = root.find("secondary_button").map(|b| b.rect).unwrap_or_default();
        let content_x = root.find_tag("_CONTENT").map_or(0, |c| c.rect.x);
        let mut add = style.button();
        add.name = ADD.into();
        add.set_caption("+");
        add.width_limits = (ADD_WIDTH, ADD_WIDTH);
        let h = add.rect.h;
        add.resize(ADD_WIDTH, h);
        add.rect.x = content_x + secondary.x;
        add.rect.y = self.regions[2].y;
        add.visible = self.adds();
        add.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), texts.get("wired.ui.editor.add_button").unwrap_or_default().into());
        root.children.push(add);
        let mut remove = style.element("requirement_rule").find("close_rule_region").cloned().unwrap_or_default();
        remove.name = REMOVE.into();
        let region = self.regions[4];
        remove.rect.x = region.x + region.w - remove.rect.w;
        remove.rect.y = region.y - REMOVE_RAISE;
        remove.visible = self.removes();
        remove.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), texts.get("wired.ui.editor.remove_button").unwrap_or_default().into());
        root.children.push(remove);
        if let Some(inline) = &self.inline {
            self.overlay(&mut root, inline, style, ui, cache);
        }
        root.into_node()
    }

    fn overlay(&self, root: &mut Node, inline: &Inline, style: &WiredStyle, ui: &UiContent, cache: &mut TextCache) {
        let (target, field) = FIELDS[inline.index];
        let region = self.regions[inline.index];
        if field.button() {
            let Some(button) = root.find_mut(target) else { return };
            let label = button.find("_BTN_TEXT").cloned().unwrap_or_default();
            if let Some(l) = button.find_mut("_BTN_TEXT") {
                l.visible = false;
            }
            let mut text = label.clone();
            text.name = INLINE_FIELD.into();
            text.caption = inline.text.clone();
            text.visible = true;
            text.vars.insert("caret".into(), "true".into());
            text.vars.insert("align".into(), "center".into());
            text.vars.insert("auto_size".into(), "none".into());
            text.rect = Rect::new(region.x + BUTTON_INSET, region.y + (region.h - label.rect.h) / 2, region.w - 2 * BUTTON_INSET, label.rect.h);
            let underline = Node {
                kind: "background".into(),
                rect: Rect::new(region.x + BUTTON_INSET, region.y + region.h - UNDERLINE_OFFSET, region.w - 2 * BUTTON_INSET, 1),
                background: true,
                color: Some(0xFF00_0000 | style.m.frame_color),
                ..Node::default()
            };
            root.children.push(text);
            root.children.push(underline);
            return;
        }
        if let Some(t) = root.find_mut(target) {
            t.visible = false;
        }
        let mut input = style.text_input();
        let mut width = region.w;
        if field == Field::Title {
            let probe = Node { caption: inline.text.clone(), ..input.find("field").cloned().unwrap_or_default() };
            let chrome = input.rect.w - input.find("field").map_or(0, |f| f.rect.w) + TITLE_SLACK;
            let close = root.find_tag("close").map(|c| c.rect.x - CLOSE_GAP).unwrap_or(root.rect.w - TITLE_MARGIN);
            let limit = (root.rect.w - TITLE_MARGIN).min(close);
            width = region.w.max(crate::windows::text_width(ui, cache, &probe) + chrome).min(limit - region.x);
        }
        let height = if field.multiline() { region.h } else { input.rect.h };
        input.resize(width, height);
        input.rect.x = region.x;
        input.rect.y = region.y - if field == Field::Title { TITLE_RAISE } else { 0 };
        if let Some(f) = input.find_mut("field") {
            f.name = INLINE_FIELD.into();
            f.caption = inline.text.clone();
            f.vars.insert("caret".into(), "true".into());
            if field.multiline() {
                f.vars.insert("multiline".into(), "true".into());
            }
        }
        root.children.push(input);
    }

    pub fn clicked(&self, path: &[String]) -> Option<Click> {
        if path.iter().any(|p| p == ADD) {
            return self.adds().then_some(Click::Add);
        }
        if path.iter().any(|p| p == REMOVE) {
            return self.removes().then_some(Click::Remove);
        }
        let index = path.iter().find_map(|p| p.strip_prefix(REGION_PREFIX)).and_then(|i| i.parse().ok())?;
        Some(Click::Edit(index))
    }

    pub fn hover(&mut self, path: &[String]) -> bool {
        let secondary = path.iter().any(|p| p == &format!("{REGION_PREFIX}4"));
        let remove = path.iter().any(|p| p == REMOVE);
        let changed = secondary != self.hovered_secondary || remove != self.hovered_remove;
        self.hovered_secondary = secondary;
        self.hovered_remove = remove;
        changed
    }

    pub fn start(&mut self, index: usize) -> Option<(String, bool)> {
        if !self.editable || !shown(&self.data, index) {
            return None;
        }
        let field = FIELDS[index].1;
        let current = value(&self.data, field).to_string();
        let text = if field.button() && current.is_empty() { self.preview.window.root.find(FIELDS[index].0).and_then(|b| b.find("_BTN_TEXT")).map(|l| l.caption.clone()).unwrap_or_default() } else { current };
        self.inline = Some(Inline { index, text: text.clone() });
        Some((text, field.multiline()))
    }

    pub fn typed(&mut self, text: &str) -> Option<String> {
        let inline = self.inline.as_mut()?;
        let max = FIELDS[inline.index].1.max_length();
        let accepted: String = text.chars().take(max).collect();
        inline.text = accepted.clone();
        (accepted != text).then_some(accepted)
    }

    pub fn finish(&mut self, keep: bool) -> bool {
        let Some(inline) = self.inline.take() else { return false };
        if !keep {
            return true;
        }
        let field = FIELDS[inline.index].1;
        let label = self.preview.window.root.find(FIELDS[inline.index].0).and_then(|b| b.find("_BTN_TEXT")).map(|l| l.caption.clone());
        let text = if field.button() && value(&self.data, field).is_empty() && Some(&inline.text) == label.as_ref() { String::new() } else { inline.text };
        set_value(&mut self.data, field, text);
        true
    }

    pub fn inline_multiline(&self) -> bool {
        self.inline.as_ref().is_some_and(|i| FIELDS[i.index].1.multiline())
    }

    pub fn secondary(&mut self, show: bool) {
        if !self.editable {
            return;
        }
        self.finish(true);
        self.data.show_secondary_button = show;
        if !show {
            self.hovered_remove = false;
        }
    }
}
