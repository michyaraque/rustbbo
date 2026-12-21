use super::super::super::controls::{Converter, SliderSection, TextInput};
use super::super::super::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Radio, RadioItem, Text, section,
};
use super::super::super::value::Init;
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, checked, p, radio_value, set_checked, set_radio};
use crate::modules::game_wired::variables::NO_VARIABLE_ID;
use crate::modules::game_wired::varpick::History;

const AXIS_POSITIVE: i32 = 4;
const AXIS_NEGATIVE: i32 = 5;
const DISTANCE_MAX: i32 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Axis {
    direction: ControlId,
    slider: ControlId,
    text: usize,
    name: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeFurniMove {
    horizontal: Axis,
    vertical: Axis,
}

impl RelativeFurniMove {
    fn axis(form: &mut Form, name: &'static str, icons: [&'static str; 2]) -> (Axis, Block) {
        let item = |id: i32, icon: &'static str| RadioItem { icon: Some(icon), ..RadioItem::text(id, Caption::Raw(String::new())) };
        let mut radio = Radio::grid(vec![item(AXIS_POSITIVE, icons[0]), item(AXIS_NEGATIVE, icons[1])], 4);
        radio.select(AXIS_POSITIVE);
        let direction = form.add(Control::Radio(radio));
        let slider = form.add(Control::Slider(SliderSection::new("", "", Converter::Integer, 0, DISTANCE_MAX, 1, false)));
        let distance = Block::Text(Text::multiline(Self::distance(name, 0)));
        let list = List::vertical(vec![Block::Control(direction), distance, Block::Control(slider)]);
        let block = section(p(&format!("movement.{name}.selection")), Block::List(list));
        (Axis { direction, slider, text: form.blocks.len(), name }, block)
    }

    fn distance(name: &str, value: i32) -> Caption {
        Caption::Params { key: format!("wiredfurni.params.movement.{name}.distance"), params: vec![("distance", value.to_string())] }
    }

    fn refresh(form: &mut Form, axis: &Axis) {
        let value = form.slider(axis.slider).map_or(0, SliderSection::value);
        if let Some(Block::Section(s)) = form.blocks.get_mut(axis.text)
            && let Block::List(l) = s.child.as_mut()
            && let Some(Block::Text(t)) = l.items.get_mut(1)
        {
            t.caption = Self::distance(axis.name, value);
        }
    }

    fn set(form: &mut Form, axis: &Axis, value: i32) {
        if let Some(s) = form.slider_mut(axis.slider) {
            s.set_value(value.abs());
        }
        set_radio(form, axis.direction, if value < 0 { AXIS_NEGATIVE } else { AXIS_POSITIVE });
        Self::refresh(form, axis);
    }

    fn get(form: &Form, axis: &Axis) -> i32 {
        let value = form.slider(axis.slider).map_or(0, SliderSection::value);
        if radio_value(form, axis.direction) == AXIS_NEGATIVE { -value } else { value }
    }
}

impl Logic for RelativeFurniMove {
    fn build(form: &mut Form) -> Self {
        let (horizontal, h_block) = Self::axis(form, "horizontal", ["move_2", "move_6"]);
        form.blocks.push(h_block);
        let (vertical, v_block) = Self::axis(form, "vertical", ["move_4", "move_0"]);
        form.blocks.push(v_block);
        Self { horizontal, vertical }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        Self::set(form, &self.horizontal, def.int(0));
        Self::set(form, &self.vertical, def.int(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![Self::get(form, &self.horizontal), Self::get(form, &self.vertical)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        for axis in [&self.horizontal, &self.vertical] {
            if control == axis.slider {
                Self::refresh(form, axis);
            }
        }
        Request::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressAchievement {
    achievement: ControlId,
    mode: ControlId,
    score: ControlId,
    names: Vec<String>,
}

impl Logic for ProgressAchievement {
    fn build(form: &mut Form) -> Self {
        let achievement = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Flexible)));
        let mode = super::radio(form, &[(1, p("progress_achievement.mode.1")), (0, p("progress_achievement.mode.0"))], 1);
        let (score, score_block) = value_section(form, Some("progress_achievement.score"), (0, i32::MAX), false, (0, 1));
        form.blocks.extend([
            section(p("progress_achievement.name"), Block::Control(achievement)),
            section(p("progress_achievement.mode"), Block::Control(mode)),
            score_block,
        ]);
        Self { achievement, mode, score, names: Vec::new() }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.names = def.context.achievements.to_vec();
        let selected = self.names.iter().position(|n| n == def.string()).map_or(-1, |i| i as i32);
        let options = self.names.iter().enumerate().map(|(i, n)| DropdownOption::new(i as i32, Caption::Raw(n.clone()))).collect();
        if let Some(d) = form.dropdown_mut(self.achievement) {
            d.reinit(options, selected);
        }
        set_radio(form, self.mode, def.int(0));
        let variable = def.def.variable_ids.first().map_or("", String::as_str);
        let init = Init { variable_id: variable, target: def.int(3), option: def.int(1), literal: def.int(2), primary: None, same_holder: false };
        init_value(def, form, self.score, &GLOBAL_AND_CONTEXT, init);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.score);
        vec![radio_value(form, self.mode), option, number, target]
    }

    fn string_param(&self, form: &Form) -> String {
        let index = form.dropdown(self.achievement).filter(|d| d.index().is_some()).map_or(-1, |d| d.selected);
        usize::try_from(index).ok().and_then(|i| self.names.get(i)).cloned().unwrap_or_default()
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.score)]
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.score, history);
    }
}

const ID_LENGTH: usize = 100;
const ID_RESTRICT: &str = "a-zA-Z0-9_";

fn named_input(form: &mut Form, label: &str) -> (ControlId, Block) {
    let mut input = TextInput::new(ID_LENGTH);
    input.restrict = Some(ID_RESTRICT);
    let id = form.add(Control::Input(input));
    let text = Text { y: form.metrics().named_input_offset, ..Text::stretch(Caption::key(label)) };
    (id, Block::List(List::line(vec![Block::Text(text), Block::Control(id)])))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressRewardTrack {
    track: ControlId,
    task: ControlId,
    add: ControlId,
    score: ControlId,
}

impl Logic for ProgressRewardTrack {
    fn build(form: &mut Form) -> Self {
        let (track, track_row) = named_input(form, "wiredfurni.params.reward_track.track_id");
        let (task, task_row) = named_input(form, "wiredfurni.params.reward_track.task_id");
        let add = form.add(Control::Checks(Checks::new(vec![(0, p("reward_track.add_to_existing_score"))])));
        let (score, score_block) = value_section(form, Some("reward_track.score"), (1, i32::MAX), false, (0, 1));
        form.blocks.extend([
            section(p("reward_track.progress.ids"), Block::List(List::vertical(vec![track_row, task_row]))),
            section(p("reward_track.progress.mode"), Block::Control(add)),
            score_block,
        ]);
        Self { track, task, add, score }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let mut parts = def.string().split('\t');
        for id in [self.track, self.task] {
            let value = parts.next().unwrap_or_default().to_string();
            if let Some(t) = form.input_mut(id) {
                t.set(&value);
            }
        }
        set_checked(form, self.add, 0, def.flag(0));
        let option = def.int(1);
        let variable = if option == 0 { NO_VARIABLE_ID } else { def.variable(0) };
        let init = Init { variable_id: variable, target: def.int(3), option, literal: def.int(2), primary: None, same_holder: false };
        init_value(def, form, self.score, &GLOBAL_AND_CONTEXT, init);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.score);
        vec![i32::from(checked(form, self.add, 0)), option, number, target]
    }

    fn string_param(&self, form: &Form) -> String {
        let text = |id| form.input(id).map(|t: &TextInput| t.text.clone()).unwrap_or_default();
        format!("{}\t{}", text(self.track), text(self.task))
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.score)]
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.score, history);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveLinkMessage;

impl Logic for ReceiveLinkMessage {
    fn build(form: &mut Form) -> Self {
        let text = Text::multiline(p("link.receive_message_info")).colored(form.metrics().soft_text_color);
        form.blocks.push(section(p("general_box_info"), Block::Text(text)));
        Self
    }

    fn edit_start(&mut self, _def: &Def, _form: &mut Form) {}

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }
}
