use ui::edit::TextFilter;

use super::{Def, Logic, Request, checked, checks, dropdown, dropdown_value, input, p, radio, radio_value, set_checked, set_dropdown, set_radio, set_text, text};
use crate::modules::game_chat::bubble::ChatKind;
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{
    AssetButton, Block, Caption, Control, ControlId, DetachedId, Dropdown, DropdownOption, DropdownWidth, Form, List, Text, collapsible, keyed, section,
};
use crate::modules::game_wired::message_editor::{Preview, Toolbar};
use crate::modules::game_wired::style::StyleKind;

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
const POPUP_WIDTH: i32 = 700;
const POPUP_HEIGHT: i32 = 140;
const POPUP_PADDING: i32 = 8;
const PLACEHOLDERS_WIDTH: i32 = 180;
pub(super) const NOTIFICATION_INFO: i32 = 211;
pub(super) const WIDE_BUBBLE: i32 = 0;
const RENTABLE_BOT: i32 = 31;
const SECOND_KIND: i32 = 1;

const CHAT_TYPE_SPEAK: i32 = 0;
const CHAT_TYPE_WHISPER: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Popup {
    frame: DetachedId,
    area: ControlId,
    placeholders: ControlId,
    preview: ControlId,
}

impl Popup {
    fn build(form: &mut Form, max_lines: usize, max_chars: usize, filter: Option<TextFilter>) -> Self {
        let area = message_area(form, POPUP_HEIGHT, max_lines, max_chars, filter);
        let placeholders = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Fixed(PLACEHOLDERS_WIDTH))));
        let toolbar = form.add(Control::MessageToolbar(Toolbar::new(area, placeholders)));
        let preview = form.add(Control::MessagePreview(None));
        let spacing = form.metrics().generic_vertical_spacing;
        let editor = List::vertical([toolbar, area, preview].map(Block::Control).to_vec()).spaced(spacing).padded(POPUP_PADDING);
        let padded = List::vertical(vec![Block::Gap(POPUP_PADDING), Block::List(editor), Block::Gap(POPUP_PADDING)]).spaced(0);
        let frame = form.detach(p("message_editor.title"), POPUP_WIDTH, vec![Block::List(padded)]);
        Self { frame, area, placeholders, preview }
    }
}

fn message_area(form: &mut Form, height: i32, max_lines: usize, max_chars: usize, filter: Option<TextFilter>) -> ControlId {
    let mut area = TextInput::new(max_chars);
    area.area = Some(height);
    area.max_lines = max_lines;
    area.filter = filter;
    form.add(Control::Input(area))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageField {
    pub input: ControlId,
    popout: ControlId,
    popup: Option<Popup>,
}

impl MessageField {
    pub(super) fn build(form: &mut Form, height: i32, max_lines: usize, max_chars: usize, filter: Option<TextFilter>) -> (Self, Block) {
        let input = message_area(form, height, max_lines, max_chars, filter);
        let popout = form.add(Control::Asset(AssetButton { asset: POPOUT_ASSET, tooltip: POPOUT_TOOLTIP }));
        let popup = (form.style == StyleKind::Illumina).then(|| Popup::build(form, max_lines, max_chars, filter));
        let row = Block::List(List::row(vec![Block::Control(input), Block::Control(popout)]));
        (Self { input, popout, popup }, row)
    }

    pub(super) fn start(&mut self, def: &Def, form: &mut Form, message: &str) {
        for area in [Some(self.input), self.popup.as_ref().map(|p| p.area)].into_iter().flatten() {
            if let Some(area) = form.input_mut(area) {
                area.set_area(message);
            }
        }
        let names = def.def.context.text_placeholders.iter().flat_map(|t| &t.placeholder_names);
        let options = names.zip(0..).map(|(name, id)| DropdownOption::new(id, Caption::Raw(name.clone()))).collect();
        if let Some(menu) = self.popup.as_ref().and_then(|p| form.dropdown_mut(p.placeholders)) {
            menu.reinit(options, -1);
        }
    }

    pub(super) fn text(&self, form: &Form) -> String {
        form.input(self.input).map(TextInput::area_text).unwrap_or_default()
    }

    pub(super) fn pressed(&self, form: &mut Form, control: ControlId) -> Request {
        if let Some(popup) = self.popup.as_ref().filter(|_| control == self.popout) {
            form.show_detached(popup.frame, true);
        }
        Request::None
    }

    pub(super) fn hide(&self, form: &mut Form) {
        if let Some(popup) = &self.popup {
            form.show_detached(popup.frame, false);
        }
    }

    pub(super) fn changed(&self, form: &mut Form, control: ControlId) -> Request {
        let Some(popup) = &self.popup else { return Request::None };
        let (from, to) = if control == self.input { (self.input, popup.area) } else { (popup.area, self.input) };
        if control == from {
            let edited = text(form, from);
            set_text(form, to, &edited);
        }
        if control != popup.placeholders {
            return Request::None;
        }
        let Some(menu) = form.dropdown_mut(popup.placeholders) else { return Request::None };
        let picked = std::mem::replace(&mut menu.selected, -1);
        match menu.options.iter().find(|o| o.id == picked).map(|o| &o.caption) {
            Some(Caption::Raw(name)) => Request::InsertText { area: popup.area, text: format!("$({name})") },
            _ => Request::None,
        }
    }

    pub(super) fn preview(&self, form: &Form, style: i32, kind: ChatKind, width: i32, name: Option<String>) -> Option<(ControlId, Preview)> {
        let popup = self.popup.as_ref().filter(|p| form.is_detached_visible(p.frame))?;
        Some((popup.preview, Preview { text: self.text(form), name, style, kind, width }))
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

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.changed(form, control)
    }

    fn message_preview(&self, form: &Form) -> Option<(ControlId, Preview)> {
        self.message.preview(form, dropdown_value(form, self.style), ChatKind::Speak, dropdown_value(form, self.width), Some(String::new()))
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

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.changed(form, control)
    }

    fn message_preview(&self, form: &Form) -> Option<(ControlId, Preview)> {
        let kind = match (radio_value(form, self.kind) == SECOND_KIND, DIRECT) {
            (false, _) => ChatKind::Speak,
            (true, true) => ChatKind::Whisper,
            (true, false) => ChatKind::Shout,
        };
        let name = (!checked(form, self.hide_name, 0)).then(|| text(form, self.name));
        self.message.preview(form, RENTABLE_BOT, kind, dropdown_value(form, self.width), name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendLinkMessage {
    source: ControlId,
    message: MessageField,
}

impl SendLinkMessage {
    fn source_changed(&self, form: &mut Form) {
        let custom = radio_value(form, self.source) == CUSTOM_MESSAGE;
        form.set_section_disabled(self.message.input, !custom);
        if !custom {
            self.message.hide(form);
        }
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
        if control == self.source {
            self.source_changed(form);
        }
        self.message.changed(form, control)
    }

    fn message_preview(&self, form: &Form) -> Option<(ControlId, Preview)> {
        self.message.preview(form, NOTIFICATION_INFO, ChatKind::Speak, WIDE_BUBBLE, Some(String::new()))
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        self.message.pressed(form, control)
    }

    fn validate(&self, form: &Form) -> Option<String> {
        (self.message.text(form).len() > LINK_MAX_CHARS).then(|| LINK_MESSAGE_TOO_LARGE.into())
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{Specifics, TextPlaceholders, WiredKind};

    use super::*;
    use crate::modules::game_wired::elements::tests::def;
    use crate::modules::game_wired::elements::{EditContext, Element, find};

    fn open(code: i32, ints: &[i32], message: &str) -> (Element, Form) {
        let mut d = def(code, ints.to_vec(), message, Specifics::Action { delay_in_pulses: 0 });
        d.context.text_placeholders = Some(TextPlaceholders { placeholder_names: vec!["name".into(), "score".into()], capturer_names: Vec::new() });
        let mut form = Form::styled(StyleKind::Illumina);
        let mut element = find(WiredKind::Action, code).unwrap().build(&mut form);
        element.edit_start(&d, EditContext::default(), &mut form);
        (element, form)
    }

    fn nth(form: &Form, matches: impl Fn(&Control) -> bool, n: usize) -> ControlId {
        ControlId(form.controls.iter().enumerate().filter(|(_, c)| matches(c)).nth(n).unwrap().0)
    }

    fn area(form: &Form, n: usize) -> ControlId {
        nth(form, |c| matches!(c, Control::Input(t) if t.area.is_some()), n)
    }

    fn popout(element: &mut Element, form: &mut Form) {
        let button = nth(form, |c| matches!(c, Control::Asset(_)), 0);
        assert_eq!(element.pressed(form, button), Request::None);
    }

    #[test]
    fn both_editors_hold_the_same_text_whichever_is_typed_in() {
        let (mut element, mut form) = open(7, &[0, 34, -1], "one\ntwo");
        let (compact, popup) = (area(&form, 0), area(&form, 1));
        assert_eq!(text(&form, popup), "one\rtwo");
        for (typed, id, other) in [("from the popup", popup, compact), ("from the box", compact, popup)] {
            set_text(&mut form, id, typed);
            element.changed(&mut form, Some(id));
            assert_eq!((text(&form, other).as_str(), element.string_param(&form).as_str()), (typed, typed));
        }
    }

    #[test]
    fn picking_a_placeholder_inserts_it_and_clears_the_choice() {
        let (mut element, mut form) = open(7, &[0, 34, -1], "");
        let menu = nth(&form, |c| matches!(c, Control::Dropdown(d) if d.width == DropdownWidth::Fixed(PLACEHOLDERS_WIDTH)), 0);
        form.dropdown_mut(menu).unwrap().selected = 1;
        let inserted = Request::InsertText { area: area(&form, 1), text: "$(score)".into() };
        assert_eq!(element.changed(&mut form, Some(menu)), inserted);
        assert_eq!(form.dropdown(menu).unwrap().selected, -1);
    }

    #[test]
    fn the_preview_follows_the_options_of_its_box_while_the_popup_is_open() {
        let (mut element, mut form) = open(7, &[0, 211, 2], "hi");
        assert_eq!(element.message_preview(&form), None);
        popout(&mut element, &mut form);
        let (_, preview) = element.message_preview(&form).unwrap();
        assert_eq!(preview, Preview { text: "hi".into(), name: Some(String::new()), style: 211, kind: ChatKind::Speak, width: 2 });
        for (code, kind) in [(23, ChatKind::Shout), (27, ChatKind::Whisper)] {
            let (mut element, mut form) = open(code, &[1, 0, 0], "Robot\thi");
            popout(&mut element, &mut form);
            let (_, preview) = element.message_preview(&form).unwrap();
            assert_eq!(preview, Preview { text: "hi".into(), name: Some("Robot".into()), style: RENTABLE_BOT, kind, width: 0 });
        }
        let (mut element, mut form) = open(23, &[0, -1, 1], "Robot\thi");
        popout(&mut element, &mut form);
        assert_eq!(element.message_preview(&form).unwrap().1.name, None);
    }

    #[test]
    fn a_message_taken_from_the_trigger_closes_the_popup() {
        let (mut element, mut form) = open(63, &[1], "hi");
        popout(&mut element, &mut form);
        assert!(form.detached[0].visible);
        let source = nth(&form, |c| matches!(c, Control::Radio(_)), 0);
        set_radio(&mut form, source, 0);
        element.changed(&mut form, Some(source));
        assert!(!form.detached[0].visible);
    }
}
