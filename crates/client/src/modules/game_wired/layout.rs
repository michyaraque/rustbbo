use ui::layout::Node;
use ui::param::{H_SCALE_TRIGGER, INPUT_PROCESSOR, SCALE_TARGET, V_SCALE_TRIGGER};
use ui::skin::{Rect, State};

use super::controls::{Invalid, NumberInput, SliderBar};
use super::form::{Block, Caption, Control, ControlId, Form, HeaderButton, HeaderOption, Hit, Section, Text, TextMode, TitleSource};
use super::style::{self as s, WiredStyle};

pub trait Env {
    fn fit(&mut self, node: &mut Node);
    fn has_asset(&self, name: &str) -> bool;
    fn text(&self, key: &str) -> Option<String>;
}

const HEADER_BG: &str = "wired_header_bg";
const CONTENT: &str = "_CONTENT";
const SCALER: &str = "_SCALER";
const NUMBER_WIDTH: i32 = 40;

fn container(w: i32, h: i32, children: Vec<Node>) -> Node {
    Node { rect: Rect::new(0, 0, w, h), children, ..Node::default() }
}

fn at(mut node: Node, x: i32, y: i32) -> Node {
    node.rect.x = x;
    node.rect.y = y;
    node
}

fn stack(nodes: &mut [Node], spacing: i32) -> i32 {
    let mut y = 0;
    let mut bottom = 0;
    for n in nodes.iter_mut().filter(|n| n.visible) {
        n.rect.y = y;
        bottom = y + n.rect.h;
        y = bottom + spacing;
    }
    bottom
}

fn row(nodes: &mut [Node], spacing: i32) -> i32 {
    let mut x = 0;
    let mut right = 0;
    for n in nodes.iter_mut().filter(|n| n.visible) {
        n.rect.x = x;
        right = x + n.rect.w;
        x = right + spacing;
    }
    right
}

fn hex(color: u32) -> Box<str> {
    format!("0x{color:06x}").into()
}

pub struct Layouter<'a, E: Env> {
    style: WiredStyle<'a>,
    env: &'a mut E,
    form: &'a Form,
    focus: Option<ControlId>,
}

impl<'a, E: Env> Layouter<'a, E> {
    pub fn new(style: WiredStyle<'a>, env: &'a mut E, form: &'a Form, focus: Option<ControlId>) -> Self {
        Self { style, env, form, focus }
    }

    pub fn localize(&self, caption: &Caption) -> String {
        match caption {
            Caption::Raw(text) => text.clone(),
            Caption::Key(key) => self.env.text(key).unwrap_or_else(|| key.clone()),
            Caption::Params { key, params } => {
                let mut text = self.env.text(key).unwrap_or_else(|| key.clone());
                for (name, value) in params {
                    text = text.replace(&format!("%{name}%"), value);
                }
                text
            }
        }
    }

    fn text(&mut self, t: &Text, caption: &str, width: i32) -> Node {
        let mut node = self.style.text(t.bold);
        node.caption = caption.to_string();
        if let Some(size) = t.font_size {
            node.vars.insert("font_size".into(), size.to_string().into());
        }
        if let Some(color) = t.color {
            node.vars.insert("text_color".into(), hex(color));
        }
        if t.underline {
            node.vars.insert("underline".into(), "true".into());
        }
        if t.mode == TextMode::Multiline {
            node.vars.insert("word_wrap".into(), "true".into());
            node.rect.w = width;
        }
        self.env.fit(&mut node);
        node.rect.x = 0;
        node.rect.y = 0;
        node
    }

    pub fn frame(&mut self, blocks: &[Block], width_modifier: f32) -> Node {
        let mut frame = self.style.frame();
        let [left, top, right, bottom] = margins(&frame);
        let width = (frame.rect.w as f32 * width_modifier) as i32;
        let inner = width - left - right;
        let mut items = Vec::new();
        let mut header_height = None;
        for (i, block) in blocks.iter().enumerate() {
            let node = self.block(block, inner);
            if matches!(block, Block::Header { .. }) {
                header_height = Some(node.rect.h);
            }
            items.push(node);
            if i + 1 < blocks.len() {
                items.push(container(inner, s::SECTION_SPACING, Vec::new()));
            }
        }
        let height = stack(&mut items, 0);
        frame.color = Some(s::FRAME_COLOR);
        let scalable = frame.params & (SCALE_TARGET | H_SCALE_TRIGGER | V_SCALE_TRIGGER) != 0;
        if let Some(scaler) = frame.find_tag_mut(SCALER) {
            scaler.visible = scalable;
        }
        frame.resize(width, height + top + bottom);
        if let Some(content) = frame.find_tag_mut(CONTENT) {
            content.rect = Rect::new(left, top, inner, height);
            content.children = vec![container(inner, height, items)];
        }
        if let (Some(bg), Some(h)) = (frame.find_tag_mut(HEADER_BG), header_height) {
            bg.rect.h = h + top + s::SECTION_SPACING;
            bg.clipping = true;
        }
        frame
    }

    fn block(&mut self, block: &Block, e: i32) -> Node {
        match block {
            Block::Header { name, button } => self.header(name, *button, e),
            Block::Section(section) => self.section(section, e),
            Block::Text(t) => {
                let caption = self.localize(&t.caption);
                self.text(t, &caption, e)
            }
            Block::Control(id) => self.control(*id, e),
            Block::Footer { save_disabled } => self.footer(*save_disabled, e),
        }
    }

    fn header(&mut self, name: &str, button: Option<HeaderButton>, e: i32) -> Node {
        let (top, bottom) = name_parts(name);
        let inner = e - s::HEADER_MARGIN * 2;
        let small = Text { font_size: Some(s::HEADER_TOP_FONT_SIZE), bold: true, ..Text::multiline(Caption::Raw(String::new())) };
        let large = Text {
            font_size: Some(s::HEADER_NAME_FONT_SIZE),
            color: Some(s::HEADER_NAME_COLOR),
            bold: true,
            ..Text::multiline(Caption::Raw(String::new()))
        };
        let mut names =
            vec![container(0, s::HEADER_NAME_TOP_SPACING, Vec::new()), self.text(&small, &top, inner), self.text(&large, &bottom, inner)];
        let names_height = stack(&mut names, s::HEADER_NAME_SPACING);
        let mut items = vec![at(container(inner, names_height, names), s::HEADER_NAME_X, 0)];
        if let Some(HeaderButton::Snapshot) = button {
            let caption = self.env.text("wiredfurni.applysnapshot").unwrap_or_else(|| "wiredfurni.applysnapshot".into());
            let link = Text { mode: TextMode::Stretch, underline: true, ..Text::multiline(Caption::Raw(String::new())) };
            let text = self.text(&link, &caption, 0);
            let mut textual = container(text.rect.w, text.rect.h, vec![text]);
            textual.name = Hit::Snapshot.name().into();
            textual.params |= INPUT_PROCESSOR;
            let x = (inner as f32 / 2.0 - textual.rect.w as f32 / 2.0).max(0.0) as i32;
            let h = textual.rect.h;
            items.push(container(inner, h, vec![at(textual, x, 0)]));
        }
        let lowest = stack(&mut items, s::GENERIC_HORIZONTAL_SPACING);
        let bottom_margin = if button.is_some() { s::HEADER_BOTTOM_MARGIN_WITH_LINK } else { s::HEADER_MARGIN };
        let list = at(container(inner, lowest, items), s::HEADER_MARGIN, s::HEADER_MARGIN);
        container(e, lowest + s::HEADER_MARGIN + bottom_margin, vec![list])
    }

    fn footer(&mut self, save_disabled: bool, e: i32) -> Node {
        let mut splitter = self.style.splitter();
        splitter.resize(e, splitter.rect.h);
        let inner = e - s::SECTION_LEFT_RIGHT_MARGIN * 2;
        let each = (inner - s::BUTTON_ROW_SPACING) / 2;
        let rest = inner - s::BUTTON_ROW_SPACING - each * 2;
        let mut save = self.button(Hit::Save, "wiredfurni.ready", each);
        if save_disabled {
            save.state = State::Disabled;
        }
        let cancel = self.button(Hit::Cancel, "cancel", each + rest);
        let mut buttons = vec![save, cancel];
        let right = row(&mut buttons, s::BUTTON_ROW_SPACING);
        let h = buttons.iter().map(|b| b.rect.h).max().unwrap_or(0);
        let mut items = vec![splitter, at(container(right, h, buttons), s::SECTION_LEFT_RIGHT_MARGIN, 0)];
        let height = stack(&mut items, s::SECTION_SPACING);
        container(e, height, items)
    }

    fn button(&mut self, hit: Hit, key: &str, width: i32) -> Node {
        let mut b = self.style.button();
        b.name = hit.name().into();
        let caption = self.env.text(key).unwrap_or_else(|| key.to_string());
        b.set_caption(&caption);
        let h = b.rect.h;
        b.resize(width, h);
        b
    }

    fn section(&mut self, sec: &Section, e: i32) -> Node {
        let t = e - 2 * s::SECTION_LEFT_RIGHT_MARGIN;
        let mut splitter = self.style.splitter();
        splitter.resize(e, splitter.rect.h);
        let child = self.block(&sec.child, t);
        let mut right: Vec<Node> = sec.right.iter().map(|o| self.header_option(o)).collect();
        let right_w = row(&mut right, s::GENERIC_HORIZONTAL_SPACING);
        let r = right.iter().map(|n| n.rect.y + n.rect.h).max().unwrap_or(0);
        let right_list = at(container(right_w, r, right), t - right_w, 0);
        let caption = match &sec.title {
            TitleSource::Fixed(c) => self.localize(c),
            TitleSource::Slider(id) => self.slider_title(*id),
        };
        let mut left_items = Vec::new();
        let a = match &sec.left {
            Some(option) => {
                let stretch = Text { mode: TextMode::Stretch, bold: true, ..Text::multiline(Caption::Raw(String::new())) };
                let title = at(self.text(&stretch, &caption, 0), 0, sec.title_y_offset);
                let left = self.header_option(option);
                let a = title.rect.h.max(left.rect.h);
                left_items.push(title);
                left_items.push(left);
                a
            }
            None => {
                let multiline = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) };
                let title = at(self.text(&multiline, &caption, t - right_w - s::GENERIC_HORIZONTAL_SPACING), 0, sec.title_y_offset);
                let a = title.rect.h;
                left_items.push(title);
                a
            }
        };
        let left_w = row(&mut left_items, s::GENERIC_HORIZONTAL_SPACING);
        let header = container(t, r.max(a), vec![container(left_w, a, left_items), right_list]);
        let mut content = vec![header, child];
        let content_h = stack(&mut content, s::SECTION_SPACING);
        let mut items = vec![splitter, at(container(t, content_h, content), s::SECTION_LEFT_RIGHT_MARGIN, 0)];
        let height = stack(&mut items, s::SECTION_SPACING);
        container(e, height, items)
    }

    fn slider_title(&self, id: ControlId) -> String {
        let Some(slider) = self.form.slider(id) else { return String::new() };
        let text = self.env.text(&slider.key).unwrap_or_default();
        text.replace(&format!("%{}%", slider.param), &slider.converter.to_string(slider.value()))
    }

    fn header_option(&mut self, option: &HeaderOption) -> Node {
        match *option {
            HeaderOption::Number(id) => {
                let number = match self.form.control(id) {
                    Some(Control::Slider(slider)) => slider.number.clone(),
                    Some(Control::Delay(delay)) => Some(delay.number.clone()),
                    _ => None,
                };
                number.map(|n| self.number(id, &n)).unwrap_or_default()
            }
            HeaderOption::DelayMode(id) => {
                let Some(delay) = self.form.delay(id) else { return Node::default() };
                let mut button = self.style.mini_button();
                let asset = s::asset_full_name(delay.mode.asset(), |n| self.env.has_asset(n));
                if let Some(click) = button.find_mut("mini_button_click") {
                    click.name = Hit::Mode(id).name().into();
                    click.color = Some(0xFFFFFF);
                }
                if let Some(icon) = button.find_mut("mini_button_icon") {
                    icon.vars.insert("asset_uri".into(), asset.into());
                }
                at(button, 0, 0)
            }
        }
    }

    fn number(&mut self, id: ControlId, n: &NumberInput) -> Node {
        let mut anchor = self.style.text_input();
        let margin = anchor.rect.w - anchor.find("field").map_or(0, |f| f.rect.w);
        let h = anchor.rect.h;
        anchor.resize(NUMBER_WIDTH.max(n.width) + margin, h);
        let focused = self.focus == Some(id);
        if let Some(field) = anchor.find_mut("field") {
            field.name = Hit::Number(id).name().into();
            field.caption = n.text.clone();
            if focused {
                field.vars.insert("caret".into(), "true".into());
            }
        }
        if let Some(invalid) = &n.invalid {
            let message = self.invalid_message(invalid);
            anchor.color = Some(s::INVALID_INPUT_BACKGROUND_COLOR);
            if let Some(text) = anchor.find_mut("error_text") {
                text.caption = message;
            }
            if let Some(warning) = anchor.find_mut("warning_display") {
                warning.visible = true;
            }
        }
        at(anchor, 0, 0)
    }

    fn invalid_message(&self, invalid: &Invalid) -> String {
        let get = |key: &str, fallback: &str| self.env.text(key).unwrap_or_else(|| fallback.to_string());
        match invalid {
            Invalid::Number => get("wiredfurni.params.number_input.invalid", "Number is invalid"),
            Invalid::Range { min: Some(min), max: Some(max) } => {
                get("wiredfurni.params.number_input.between", "Number needs to be between %min% and %max%")
                    .replace("%min%", min)
                    .replace("%max%", max)
            }
            Invalid::Range { min: Some(min), max: None } => {
                get("wiredfurni.params.number_input.min", "Number needs to be %min% or higher").replace("%min%", min)
            }
            Invalid::Range { min: None, max: Some(max) } => {
                get("wiredfurni.params.number_input.max", "Number needs to be %max% or lower").replace("%max%", max)
            }
            Invalid::Range { min: None, max: None } => get("wiredfurni.params.number_input.invalid", "Number is invalid"),
        }
    }

    fn control(&mut self, id: ControlId, e: i32) -> Node {
        match self.form.control(id) {
            Some(Control::Radio(radio)) => {
                let options: Vec<(i32, String)> = radio.options.iter().map(|(o, c)| (*o, self.localize(c))).collect();
                let selected = radio.selected;
                let count = options.len();
                let mut buttons: Vec<Node> = options
                    .iter()
                    .enumerate()
                    .map(|(i, (option, caption))| {
                        let mut button = self.style.radio_button();
                        button.name = Hit::Radio(id, *option).name().into();
                        if *option == selected {
                            button.state = State::Selected;
                        }
                        self.option(button, caption, 0, s::RADIO_BUTTON_SPACING, e, i + 1 == count)
                    })
                    .collect();
                let h = stack(&mut buttons, 0);
                container(e, h, buttons)
            }
            Some(Control::Checks(checks)) => {
                let options: Vec<(i32, String, bool)> =
                    checks.options.iter().zip(&checks.selected).map(|((o, c), on)| (*o, self.localize(c), *on)).collect();
                let count = options.len();
                let mut boxes: Vec<Node> = options
                    .iter()
                    .enumerate()
                    .map(|(i, (option, caption, on))| {
                        let mut checkbox = self.style.checkbox();
                        checkbox.name = Hit::Check(id, *option).name().into();
                        if *on {
                            checkbox.state = State::Selected;
                        }
                        self.option(checkbox, caption, s::CHECKBOX_Y_OFFSET, s::CHECKBOX_SPACING, e, i + 1 == count)
                    })
                    .collect();
                let h = stack(&mut boxes, 0);
                container(e, h, boxes)
            }
            Some(Control::Input(input)) => {
                let mut anchor = self.style.text_input();
                let h = anchor.rect.h;
                anchor.resize(e, h);
                let focused = self.focus == Some(id);
                if let Some(field) = anchor.find_mut("field") {
                    field.name = Hit::Input(id).name().into();
                    field.caption = input.text.clone();
                    if focused {
                        field.vars.insert("caret".into(), "true".into());
                    }
                    if input.disabled {
                        field.state = State::Disabled;
                    }
                }
                if input.warn() {
                    let limit = format!("{}/{}", input.text.chars().count(), input.max_chars);
                    if let Some(text) = anchor.find_mut("limit_text") {
                        text.caption = limit;
                    }
                    if let Some(warn) = anchor.find_mut("char_limit_warn") {
                        warn.visible = true;
                    }
                }
                if input.disabled {
                    anchor.blend = 0.5;
                }
                container(e, h, vec![at(anchor, 0, 0)])
            }
            Some(Control::Slider(slider)) => self.slider_bar(id, slider.bar, e),
            Some(Control::Delay(delay)) => {
                let bar = *delay.active();
                let node = self.slider_bar(id, bar, e);
                let h = node.rect.h;
                container(e, h, vec![node])
            }
            None => Node::default(),
        }
    }

    fn option(&mut self, mut button: Node, caption: &str, text_y: i32, spacing: i32, e: i32, last: bool) -> Node {
        let mut items = Vec::new();
        let bw = button.rect.w;
        button.rect.x = 0;
        button.rect.y = 0;
        let mut t = button.rect.h + button.rect.y;
        items.push(button);
        if !caption.is_empty() {
            let x = bw + spacing;
            let text = at(self.text(&Text::multiline(Caption::Raw(String::new())), caption, e - x), x, text_y);
            t = t.max(text.rect.h + text.rect.y);
            items.push(text);
        }
        let line = container(e, t, items);
        let h = if last { t } else { (t + s::MINIMUM_OPTION_SPACING).max(s::MINIMUM_OPTION_HEIGHT) };
        container(e, h, vec![line])
    }

    fn slider_bar(&mut self, id: ControlId, bar: SliderBar, e: i32) -> Node {
        let inner = e - s::LR_CONTAINER_MARGIN * 2;
        let mut left = self.style.icon_button("left");
        left.name = Hit::Left(id).name().into();
        let mut right = self.style.icon_button("right");
        right.name = Hit::Right(id).name().into();
        let width = inner - 2 * s::LR_CONTAINER_SPACING - left.rect.w - right.rect.w;
        let mut slider = self.style.slider();
        let sh = slider.rect.h;
        slider.resize(width.max(0), sh);
        let area_w = slider.find("slider_movement_area").map_or(width, |a| a.rect.w);
        if let Some(knob) = slider.find_mut("slider_button") {
            knob.name = Hit::Knob(id).name().into();
            knob.rect.x = bar.position(area_w - knob.rect.w);
        }
        let d = left.rect.h.max(slider.rect.h).max(right.rect.h);
        let mut items = vec![left, slider, right];
        row(&mut items, s::LR_CONTAINER_SPACING);
        for item in &mut items {
            item.rect.y = (d as f32 / 2.0 - item.rect.h as f32 / 2.0) as i32;
        }
        let list = at(container(inner, d, items), s::LR_CONTAINER_MARGIN, s::LR_CONTAINER_TOP_BOTTOM_PADDING);
        container(e, d + 2 * s::LR_CONTAINER_TOP_BOTTOM_PADDING, vec![list])
    }
}

fn margins(frame: &Node) -> [i32; 4] {
    let m = |k: &str| frame.var(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    [m("margin_left"), m("margin_top"), m("margin_right"), m("margin_bottom")]
}

pub fn name_parts(name: &str) -> (String, String) {
    let mut parts = name.splitn(3, ':');
    let first = parts.next().unwrap_or_default().to_uppercase();
    let second = parts.next().unwrap_or_default().trim_start_matches(' ').to_string();
    (first, second)
}

pub fn slider_reference(window: &Node, id: ControlId) -> Option<(Rect, i32)> {
    fn walk(node: &Node, origin: (i32, i32), knob: &str) -> Option<(Rect, i32)> {
        let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
        if &*node.name == "slider_movement_area"
            && node.visible
            && let Some(k) = node.children.iter().find(|c| &*c.name == knob)
        {
            return Some((r, r.w - k.rect.w));
        }
        node.children.iter().find_map(|c| walk(c, (r.x, r.y), knob))
    }
    walk(window, (0, 0), &Hit::Knob(id).name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_split_on_the_first_colon_only() {
        assert_eq!(name_parts("Wired Trigger: Avatar says"), ("WIRED TRIGGER".into(), "Avatar says".into()));
        assert_eq!(name_parts("a:b:c"), ("A".into(), "b".into()));
        assert_eq!(name_parts("Plain"), ("PLAIN".into(), String::new()));
    }

    #[test]
    fn stacks_skip_hidden_items() {
        let mut nodes = vec![container(5, 10, vec![]), Node { visible: false, ..container(5, 10, vec![]) }, container(5, 7, vec![])];
        assert_eq!(stack(&mut nodes, 5), 22);
        assert_eq!(nodes[2].rect.y, 15);
    }
}
