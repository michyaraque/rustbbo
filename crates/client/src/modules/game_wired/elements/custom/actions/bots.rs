use super::super::{
    Def, Logic, Request, checked, checks, dropdown_value, input, p, radio, radio_value, set_checked, set_radio, set_text, text,
};
use crate::modules::game_wired::form::{Block, Control, ControlId, Form, List, section};

const BOT_NAME_LENGTH: usize = 32;
const BOT_NAME_TOOLTIP: &str = "wiredfurni.tooltip.bot.name";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotFollowAvatar {
    name: ControlId,
    follow: ControlId,
}

impl Logic for BotFollowAvatar {
    fn build(form: &mut Form) -> Self {
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let follow = radio(form, &[(1, p("start.following")), (0, p("stop.following"))], 1);
        let list = List::vertical(vec![Block::Control(name), Block::Control(follow)]);
        form.blocks.push(section(p("bot.name"), Block::List(list)));
        Self { name, follow }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_text(form, self.name, def.string());
        set_radio(form, self.follow, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.follow)]
    }

    fn string_param(&self, form: &Form) -> String {
        text(form, self.name)
    }
}

const BOT_FIGURE_DELIMITER: char = '\t';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotChangeFigure {
    name: ControlId,
    preview: ControlId,
    capture: ControlId,
}

impl Logic for BotChangeFigure {
    fn build(form: &mut Form) -> Self {
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let preview = super::super::avatar(form);
        let capture = form.add(Control::Button(p("capture.figure")));
        let list = List::vertical(vec![Block::Center(Box::new(Block::Control(preview))), Block::Control(capture)]);
        form.blocks.extend([section(p("bot.name"), Block::Control(name)), section(p("capture.figure"), Block::List(list))]);
        Self { name, preview, capture }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let mut parts = def.string().split(BOT_FIGURE_DELIMITER);
        set_text(form, self.name, parts.next().unwrap_or_default());
        super::super::set_avatar(form, self.preview, parts.next().unwrap_or_default());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        format!("{}{BOT_FIGURE_DELIMITER}{}", text(form, self.name), super::super::avatar_figure(form, self.preview))
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.capture { Request::CaptureFigure } else { Request::None }
    }

    fn captured(&mut self, form: &mut Form, value: super::super::Captured) {
        let super::super::Captured::Figure(figure) = value else { return };
        super::super::set_avatar(form, self.preview, &figure);
    }
}

const BOT_HAND_ITEMS: [i32; 11] = [0, 2, 5, 7, 8, 9, 10, 27, 1126, 1127, 1128];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotGiveHandItem {
    usage: ControlId,
    name: ControlId,
    item: ControlId,
    capture: ControlId,
}

impl Logic for BotGiveHandItem {
    fn build(form: &mut Form) -> Self {
        let usage = checks(form, vec![(0, p("bot.usage"))]);
        let name = input(form, BOT_NAME_LENGTH, Some(BOT_NAME_TOOLTIP));
        let item = super::super::hand_items(form, &BOT_HAND_ITEMS);
        let capture = form.add(Control::Button(p("capture.handitem")));
        form.blocks.extend([
            section(p("bot.name"), Block::List(List::vertical(vec![Block::Control(usage), Block::Control(name)]))),
            section(p("handitem"), Block::List(List::vertical(vec![Block::Control(item), Block::Control(capture)]))),
        ]);
        Self { usage, name, item, capture }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let used = !def.string().is_empty();
        set_text(form, self.name, def.string());
        set_checked(form, self.usage, 0, used);
        form.set_visible(self.name, used);
        super::super::select_hand_item(form, self.item, def.int(0));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let item = dropdown_value(form, self.item);
        vec![if item == -1 { 0 } else { item }]
    }

    fn string_param(&self, form: &Form) -> String {
        if checked(form, self.usage, 0) { text(form, self.name) } else { String::new() }
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.usage {
            let used = checked(form, self.usage, 0);
            form.set_visible(self.name, used);
        }
        Request::None
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.capture { Request::CaptureHandItem } else { Request::None }
    }

    fn captured(&mut self, form: &mut Form, value: super::super::Captured) {
        let super::super::Captured::HandItem(item) = value else { return };
        super::super::select_hand_item(form, self.item, item);
    }
}
