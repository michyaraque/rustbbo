use ui::edit::TextFilter;

use super::{Def, Logic, Request, checked, checks, dropdown, dropdown_value, input, p, radio, radio_value, set_checked, set_dropdown, set_radio, set_text, text};
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{AssetButton, Block, Caption, Control, ControlId, Form, List, Text, collapsible, keyed, section};

const POPOUT_ASSET: &str = "message_editor_popout";
const POPOUT_TOOLTIP: &str = "wiredfurni.params.message_editor.open.tooltip";
const COMPACT_HEIGHT: i32 = 40;
const COMPACT_MAX_LINES: usize = 8;
const CHAT_MAX_CHARS: usize = 400;
const LINK_HEIGHT: i32 = 60;
const LINK_MAX_CHARS: usize = 1000;
const BOT_NAME_LENGTH: usize = 32;
const BOT_NAME_TOOLTIP: &str = "wiredfurni.tooltip.bot.name";
const BOT_DELIMITER: char = '\t';
const NOTIFICATION_STYLES: [i32; 20] = [34, 200, 201, 202, 210, 211, 212, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 250, 251, 252];
const BUBBLE_WIDTHS: [i32; 4] = [-1, 0, 1, 2];
const LINK_MESSAGE_TOO_LARGE: &str = "wiredfurni.params.link.message_too_large";
const CUSTOM_MESSAGE: i32 = 1;

const CHAT_TYPE_SPEAK: i32 = 0;
const CHAT_TYPE_WHISPER: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMessageEditor {
    pub input: ControlId,
    pub max_chars: usize,
    pub max_lines: usize,
    pub filter: Option<TextFilter>,
    pub placeholders: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageField {
    pub input: ControlId,
    popout: ControlId,
    placeholders: Vec<String>,
}

impl MessageField {
    pub(super) fn build(form: &mut Form, height: i32, max_lines: usize, max_chars: usize, filter: Option<TextFilter>) -> (Self, Block) {
        let mut area = TextInput::new(max_chars);
        area.area = Some(height);
        area.max_lines = max_lines;
        area.filter = filter;
        let input = form.add(Control::Input(area));
        let popout = form.add(Control::Asset(AssetButton { asset: POPOUT_ASSET, tooltip: POPOUT_TOOLTIP }));
        let row = Block::List(List::row(vec![Block::Control(input), Block::Control(popout)]));
        (Self { input, popout, placeholders: Vec::new() }, row)
    }

    pub(super) fn start(&mut self, def: &Def, form: &mut Form, message: &str) {
        if let Some(area) = form.input_mut(self.input) {
            area.set_area(message);
        }
        self.placeholders = def.def.context.text_placeholders.as_ref().map(|t| t.placeholder_names.clone()).unwrap_or_default();
    }

    pub(super) fn text(&self, form: &Form) -> String {
        form.input(self.input).map(TextInput::area_text).unwrap_or_default()
    }

    pub(super) fn pressed(&self, form: &Form, control: ControlId) -> Request {
        if control != self.popout {
            return Request::None;
        }
        let Some(area) = form.input(self.input) else { return Request::None };
        Request::OpenMessageEditor(OpenMessageEditor {
            input: self.input,
            max_chars: area.max_chars,
            max_lines: area.max_lines,
            filter: area.filter,
            placeholders: self.placeholders.clone(),
        })
    }
}

fn collapsed(form: &mut Form, title: Caption, child: Block) -> Block {
    let open = form.add(Control::Expand(false));
    collapsible(title, child, open)
}

pub(super) fn usage_info(form: &mut Form, key: &str) -> Block {
    let info = Text::multiline(Caption::key(key)).colored(form.metrics().soft_text_color);
    collapsed(form, p("general_box_info"), Block::Text(info))
}

fn bubble_widths(form: &mut Form) -> (ControlId, Block) {
    let options = BUBBLE_WIDTHS.iter().map(|&w| (w, p(&format!("show_message.bubble_width.{w}")))).collect();
    let width = dropdown(form, options);
    let block = collapsed(form, p("show_message.bubble_width.title"), Block::Control(width));
    (width, block)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    message: MessageField,
    visibility: ControlId,
    style: ControlId,
    width: ControlId,
}

impl Logic for Chat {
    fn build(form: &mut Form) -> Self {
        let usage = usage_info(form, "wiredfurni.params.show_message.usage_info");
        let (message, row) = MessageField::build(form, COMPACT_HEIGHT, COMPACT_MAX_LINES, CHAT_MAX_CHARS, Some(TextFilter::Emoji));
        let visibility = radio(form, &[(0, p("show_message.visibility_selection.0")), (1, p("show_message.visibility_selection.1"))], 1);
        let visibility_block = collapsed(form, p("show_message.visibility_selection.title"), Block::Control(visibility));
        let styles = NOTIFICATION_STYLES.iter().map(|&s| (s, p(&format!("show_message.style_selection.{s}")))).collect();
        let style = dropdown(form, styles);
        let style_block = collapsed(form, p("show_message.style_selection.title"), Block::Control(style));
        let (width, width_block) = bubble_widths(form);
        form.blocks.extend([usage, section(p("message"), row), visibility_block, style_block, width_block]);
        Self { message, visibility, style, width }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.message.start(def, form, def.string());
        set_radio(form, self.visibility, def.int(0));
        set_dropdown(form, self.style, def.int(1));
        set_dropdown(form, self.width, def.int(2));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.visibility), dropdown_value(form, self.style), dropdown_value(form, self.width)]
    }

    fn string_param(&self, form: &Form) -> String {
        self.message.text(form)
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.pressed(form, control)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotSpeech<const DIRECT: bool> {
    name: ControlId,
    message: MessageField,
    kind: ControlId,
    hide_name: ControlId,
    width: ControlId,
}

pub type BotTalk = BotSpeech<false>;
pub type BotTalkDirectToAvatar = BotSpeech<true>;

impl<const DIRECT: bool> Logic for BotSpeech<DIRECT> {
    fn build(form: &mut Form) -> Self {
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let (message, row) = MessageField::build(form, COMPACT_HEIGHT, COMPACT_MAX_LINES, CHAT_MAX_CHARS, Some(TextFilter::Emoji));
        let kinds = if DIRECT { [(CHAT_TYPE_WHISPER, p("whisper")), (CHAT_TYPE_SPEAK, p("talk"))] } else { [(0, p("talk")), (1, p("shout"))] };
        let kind = radio(form, &kinds, 1);
        let hide_name = checks(form, vec![(-1, p("bot_talk.hide_bot_name"))]);
        let list = List::vertical(vec![row, Block::Control(kind), Block::Control(hide_name)]);
        let (width, width_block) = bubble_widths(form);
        form.blocks.extend([section(p("bot.name"), Block::Control(name)), section(p("message"), Block::List(list)), width_block]);
        Self { name, message, kind, hide_name, width }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let parts: Vec<&str> = def.string().split(BOT_DELIMITER).collect();
        set_text(form, self.name, parts.first().copied().unwrap_or_default());
        let message = if parts.len() == 2 { parts[1] } else { "" };
        self.message.start(def, form, message);
        set_radio(form, self.kind, def.int(0));
        set_dropdown(form, self.width, def.int(1));
        set_checked(form, self.hide_name, 0, def.flag(2));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.kind), dropdown_value(form, self.width), i32::from(checked(form, self.hide_name, 0))]
    }

    fn string_param(&self, form: &Form) -> String {
        format!("{}{BOT_DELIMITER}{}", text(form, self.name), self.message.text(form))
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.pressed(form, control)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendLinkMessage {
    source: ControlId,
    message: MessageField,
}

impl SendLinkMessage {
    fn source_changed(&self, form: &mut Form) -> Request {
        let custom = radio_value(form, self.source) == CUSTOM_MESSAGE;
        form.set_section_disabled(self.message.input, !custom);
        if custom { Request::None } else { Request::HideMessageEditor }
    }
}

impl Logic for SendLinkMessage {
    fn build(form: &mut Form) -> Self {
        let source = radio(form, &[(0, p("link.from_trigger")), (CUSTOM_MESSAGE, p("link.custom_message"))], 1);
        let (message, row) = MessageField::build(form, LINK_HEIGHT, 0, LINK_MAX_CHARS, None);
        let message_block = keyed(section(p("message"), row), message.input);
        form.blocks.extend([section(p("link.message_source"), Block::Control(source)), message_block]);
        Self { source, message }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.message.start(def, form, def.string());
        set_radio(form, self.source, def.int(0));
        self.source_changed(form);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.source)]
    }

    fn string_param(&self, form: &Form) -> String {
        self.message.text(form)
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.source { self.source_changed(form) } else { Request::None }
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.pressed(form, control)
    }

    fn validate(&self, form: &Form) -> Option<String> {
        (self.message.text(form).len() > LINK_MAX_CHARS).then(|| LINK_MESSAGE_TOO_LARGE.into())
    }
}
