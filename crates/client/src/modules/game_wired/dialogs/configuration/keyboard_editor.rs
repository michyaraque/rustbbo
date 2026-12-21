use proto::messages::WiredUiConfiguration;
use ui::layout::Node;
use ui::skin::{Rect, State};

use super::super::keyboard_layout::{self as layout, ARROWS, CHAT_KEY, ROWS, WASD};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{Block, Caption, Checks, Control, ControlId, Form, List, Text};
use crate::modules::game_wired::style::WiredStyle;

const KEY_PREFIX: &str = "wired_cfg_key_";
const CHAT_TOOLTIP: &str = "wired_cfg_chat_key";
const MAX_UNIT: i32 = 32;
const GAP: i32 = 4;
const KEY_HEIGHT: i32 = 30;
const ROW_OFFSETS: [f64; 5] = [0.0, 0.5, 0.75, 1.25, 2.5];
const ROW_UNITS: f64 = 11.75;
const ARROW_OFFSET: f64 = 8.5;
const MARGIN: i32 = 10;
const TITLE_LENGTH: usize = 80;
const SELECTED_COLOR: u32 = 0xFF9E_D6F2;
const KEY_COLOR: u32 = 0xFFFF_FFFF;
const ARROW_COLOR: u32 = 0xFF00_0000;
const OPTION: i32 = 0;

pub struct KeyboardEditor {
    title: ControlId,
    wasd: ControlId,
    repeat: ControlId,
    keyboard: ControlId,
    pub data: WiredUiConfiguration,
    pub editable: bool,
}

fn note(form: &Form, key: &str) -> Block {
    Block::Text(Text::multiline(Caption::key(key)).colored(form.metrics().soft_text_color))
}

impl KeyboardEditor {
    pub fn build(form: &mut Form) -> (Self, Block) {
        let title = form.add(Control::Input(TextInput::new(TITLE_LENGTH)));
        let label = Text { y: form.metrics().named_input_offset, ..Text::stretch(Caption::key("wired.ui.title")) };
        let named = Block::List(List::line(vec![Block::Text(label), Block::Control(title)]));
        let wasd = Checks::new(vec![(OPTION, Caption::key("wired.ui.keyboard.bind_wasd"))]).with_under(OPTION, note(form, "wired.ui.keyboard.bind_wasd.note"));
        let wasd = form.add(Control::Checks(wasd));
        let repeat =
            Checks::new(vec![(OPTION, Caption::key("wired.ui.keyboard.repeat_trigger"))]).with_under(OPTION, note(form, "wired.ui.keyboard.repeat_trigger.note"));
        let repeat = form.add(Control::Checks(repeat));
        let keyboard = form.add(Control::Embed(Box::default()));
        let block = Block::List(List::vertical(vec![named, Block::Control(keyboard), Block::Control(wasd), Block::Control(repeat)]).spaced(0));
        let editor = Self { title, wasd, repeat, keyboard, data: WiredUiConfiguration::default(), editable: true };
        (editor, block)
    }

    pub fn show(&mut self, form: &mut Form, data: &WiredUiConfiguration) {
        self.data = data.clone();
        self.data.keys.retain(|&k| k != CHAT_KEY);
        if let Some(t) = form.input_mut(self.title) {
            t.set(&data.title);
        }
        if let Some(c) = form.checks_mut(self.wasd) {
            c.set(OPTION, data.bind_wasd_to_arrows);
        }
        if let Some(c) = form.checks_mut(self.repeat) {
            c.set(OPTION, data.repeat_trigger_when_pressed);
        }
    }

    pub fn set_editable(&mut self, form: &mut Form, editable: bool) {
        self.editable = editable;
        for id in [self.title, self.wasd, self.repeat] {
            form.set_section_disabled(id, !editable);
        }
    }

    pub fn changed(&mut self, form: &Form, id: ControlId) {
        if id == self.wasd && self.editable {
            self.data.bind_wasd_to_arrows = form.checks(self.wasd).is_some_and(|c| c.get(OPTION));
        }
    }

    pub fn data(&self, form: &Form) -> WiredUiConfiguration {
        let mut data = self.data.clone();
        data.title = form.input(self.title).map(|t| t.text.clone()).unwrap_or_default();
        data.bind_wasd_to_arrows = form.checks(self.wasd).is_some_and(|c| c.get(OPTION));
        data.repeat_trigger_when_pressed = form.checks(self.repeat).is_some_and(|c| c.get(OPTION));
        data
    }

    pub fn toggle(&mut self, path: &[String]) -> bool {
        let Some(code) = path.iter().find_map(|p| p.strip_prefix(KEY_PREFIX)).and_then(|c| c.parse::<i32>().ok()) else { return false };
        if !self.editable || code == CHAT_KEY || (self.data.bind_wasd_to_arrows && WASD.contains(&code)) {
            return true;
        }
        match self.data.keys.iter().position(|&k| k == code) {
            Some(at) => {
                self.data.keys.remove(at);
            }
            None => self.data.keys.push(code),
        }
        true
    }

    fn key(&self, style: &WiredStyle, code: i32, rect: Rect) -> Node {
        let target = if self.data.bind_wasd_to_arrows { layout::bound(code) } else { code };
        let mut button = style.button();
        button.name = format!("{KEY_PREFIX}{code}").into();
        button.width_limits = (rect.w, rect.w);
        button.resize(rect.w, KEY_HEIGHT);
        button.rect.x = rect.x;
        button.rect.y = rect.y;
        button.color = Some(if self.data.keys.contains(&target) { SELECTED_COLOR } else { KEY_COLOR });
        let tooltip = if code == CHAT_KEY { String::new() } else { format!("{}.{}", self.data.input_prefix(), layout::input_name(target).unwrap_or_default()) };
        button.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), tooltip.into());
        match layout::arrow(code) {
            Some(style_index) => {
                button.set_caption("");
                let vertical = code == 38 || code == 40;
                let (w, h) = if vertical { (9, 10) } else { (10, 9) };
                button.children.push(Node {
                    kind: "icon".into(),
                    name: "key_arrow".into(),
                    style: style_index as i32,
                    rect: Rect::new((rect.w - w) / 2, (KEY_HEIGHT - h) / 2, w, h),
                    color: Some(ARROW_COLOR),
                    params: ui::param::PARENT_CONTEXT,
                    ..Node::default()
                });
            }
            None => button.set_caption(&layout::label(code)),
        }
        if !self.editable || code == CHAT_KEY || code != target {
            button.state = State::Disabled;
            crate::windows::disable_section(&mut button, true);
        }
        button
    }

    pub fn embed(&self, form: &mut Form, style: &WiredStyle, width: i32, chat_tooltip: &str) {
        let unit = (MAX_UNIT + GAP).min(((width + GAP) as f64 / ROW_UNITS) as i32);
        let left = (width - (ROW_UNITS * unit as f64).round() as i32 + GAP) / 2;
        let mut keys = Vec::new();
        let mut chat = None;
        for (c, row) in ROWS.iter().enumerate() {
            let mut x = left + (ROW_OFFSETS[c] * unit as f64).round() as i32;
            let y = MARGIN + c as i32 * (KEY_HEIGHT + GAP);
            for &code in row.iter() {
                if ARROWS.contains(&code) {
                    continue;
                }
                let w = layout::units(code) * unit - GAP;
                let rect = Rect::new(x, y, w, KEY_HEIGHT);
                if code == CHAT_KEY {
                    chat = Some(rect);
                }
                keys.push(self.key(style, code, rect));
                x += w + GAP;
            }
        }
        let arrows_x = left + (ARROW_OFFSET * unit as f64).round() as i32;
        let arrows_y = MARGIN + 3 * (KEY_HEIGHT + GAP);
        for (c, &code) in ARROWS.iter().enumerate() {
            let column = if c == 0 { 1 } else { c as i32 - 1 };
            let y = arrows_y + if c == 0 { 0 } else { KEY_HEIGHT + GAP };
            keys.push(self.key(style, code, Rect::new(arrows_x + column * unit, y, unit - GAP, KEY_HEIGHT)));
        }
        if let Some(rect) = chat {
            let mut region = Node { kind: "region".into(), name: CHAT_TOOLTIP.into(), rect, ..Node::default() };
            region.params |= ui::param::INPUT_PROCESSOR;
            region.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), chat_tooltip.into());
            keys.push(region);
        }
        let height = MARGIN + ROWS.len() as i32 * (KEY_HEIGHT + GAP) - GAP + MARGIN;
        let node = Node { name: "wired_cfg_keyboard".into(), rect: Rect::new(0, 0, width, height), children: keys, ..Node::default() };
        if let Some(Control::Embed(slot)) = form.control_mut(self.keyboard) {
            **slot = node;
        }
    }

    pub fn embed_id(&self) -> ControlId {
        self.keyboard
    }
}
