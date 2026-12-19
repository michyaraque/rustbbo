use proto::messages::GroupEntry;

use super::super::super::controls::{NumberInput, TextInput};
use super::super::super::form::{Block, Caption, Control, ControlId, DropdownOption, Form, Radio, RadioItem, section};
use super::super::super::value::Init;
use super::variables::{GLOBAL_AND_CONTEXT, finalize_value, init_value, value_id, value_of, value_section};
use super::{Def, Logic, Request, checked, checks, number, number_value, p, radio_value, set_checked, set_number, set_radio, usage_info};
use crate::wired_variables::NO_VARIABLE_ID;
use crate::wired_varpick::History;

const COMPARE_MODE_OFFSET: i32 = 4;
const COMPARE_TYPES: usize = 3;
const COMPARE_WIDTH: i32 = 35;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionEvaluation {
    mode: ControlId,
    compares: [ControlId; COMPARE_TYPES],
}

impl Logic for ConditionEvaluation {
    fn build(form: &mut Form) -> Self {
        let compares = std::array::from_fn(|_| number(form, NumberInput::new(0, 0, 1000, COMPARE_WIDTH, 0, false)));
        let mut items: Vec<RadioItem> = (0..4).map(|i| RadioItem::text(i, p(&format!("eval_mode.{i}")))).collect();
        for (i, &c) in compares.iter().enumerate() {
            let mut item = RadioItem::text(COMPARE_MODE_OFFSET + i as i32, p(&format!("eval_mode.cmp.{i}")));
            item.beside = Some(Block::Control(c));
            items.push(item);
        }
        let mode = form.add(Control::Radio(Radio::grid(items, 1)));
        form.blocks.extend([usage_info("wiredfurni.params.cond_eval.note"), section(p("eval_mode"), Block::Control(mode))]);
        Self { mode, compares }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        for &c in &self.compares {
            set_number(form, c, 0);
        }
        let mut mode = def.int(0);
        if mode == -1 {
            let (kind, value) = (def.int(1), def.int(2));
            mode = COMPARE_MODE_OFFSET + kind;
            if let Some(&c) = usize::try_from(kind).ok().and_then(|k| self.compares.get(k)) {
                set_number(form, c, value);
            }
        }
        set_radio(form, self.mode, mode);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mode = radio_value(form, self.mode);
        if mode >= COMPARE_MODE_OFFSET {
            let kind = mode - COMPARE_MODE_OFFSET;
            let value = self.compares.get(kind as usize).map_or(0, |&c| number_value(form, c));
            return vec![-1, kind, value];
        }
        vec![mode, 0, 0]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpStrength {
    value: ControlId,
}

impl Logic for JumpStrength {
    fn build(form: &mut Form) -> Self {
        let (value, block) = value_section(form, Some("jump_strength"), (-1000, 1000), false);
        form.blocks.push(block);
        Self { value }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let option = def.int(0);
        let (variable, literal) = if option == 0 { (NO_VARIABLE_ID, def.int(1)) } else { (def.variable(0), 80) };
        let init = Init { variable_id: variable, target: def.int(2), option, literal, primary: None, same_holder: false };
        init_value(def, form, self.value, &GLOBAL_AND_CONTEXT, init);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let (option, number, target, _) = value_of(form, self.value);
        vec![option, number, target]
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![value_id(form, self.value)]
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        finalize_value(form, self.value, history);
    }
}

fn text_area(form: &mut Form, height: i32, max: usize, placeholder: Option<String>) -> ControlId {
    let mut area = TextInput::new(max);
    area.area = Some(height);
    area.placeholder = placeholder;
    form.add(Control::Input(area))
}

fn area_text(form: &Form, id: ControlId) -> String {
    form.input(id).map(TextInput::area_text).unwrap_or_default()
}

fn set_area_text(form: &mut Form, id: ControlId, text: &str) {
    if let Some(t) = form.input_mut(id) {
        t.set_area(text);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementEnabler {
    achievements: ControlId,
}

impl Logic for AchievementEnabler {
    fn build(form: &mut Form) -> Self {
        let achievements = text_area(form, 60, 2000, Some("wiredfurni.params.achievement_enabler.placeholder".into()));
        form.blocks.push(section(p("achievement_enabler"), Block::Control(achievements)));
        Self { achievements }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_area_text(form, self.achievements, def.string());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        area_text(form, self.achievements)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextConnector {
    text: ControlId,
}

impl Logic for TextConnector {
    fn build(form: &mut Form) -> Self {
        let text = text_area(form, 100, 1000, Some("wiredfurni.params.variables.connect_text.caption".into()));
        form.blocks.push(section(p("variables.connect_text.title"), Block::Control(text)));
        Self { text }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_area_text(form, self.text, def.string());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        area_text(form, self.text)
    }
}

const SHARING_CATEGORIES: [&str; 3] = ["text_connectors", "subvariable_creators", "variable_fx"];

fn sharing_categories(form: &mut Form, usage: &str) -> ControlId {
    let options = SHARING_CATEGORIES.iter().enumerate().map(|(i, c)| (i as i32, p(&format!("variables.addon_sharing.{c}")))).collect();
    let categories = checks(form, options);
    form.blocks.extend([usage_info(usage), section(p("variables.addon_sharing.categories"), Block::Control(categories))]);
    categories
}

fn categories_params(form: &Form, id: ControlId) -> Vec<i32> {
    (0..3).map(|i| i32::from(checked(form, id, i))).collect()
}

fn set_categories(def: &Def, form: &mut Form, id: ControlId) {
    for i in 0..3 {
        set_checked(form, id, i, def.flag(i as usize));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonImport {
    categories: ControlId,
}

impl Logic for AddonImport {
    fn build(form: &mut Form) -> Self {
        Self { categories: sharing_categories(form, "wiredfurni.params.variables.addon_import.usage_info") }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_categories(def, form, self.categories);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        categories_params(form, self.categories)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonShare {
    categories: ControlId,
    synchronize: ControlId,
}

impl Logic for AddonShare {
    fn build(form: &mut Form) -> Self {
        let categories = sharing_categories(form, "wiredfurni.params.variables.addon_share.usage_info");
        let synchronize = form.add(Control::Button(p("variables.addon_share.synchronize")));
        let padded = super::super::super::form::List::vertical(vec![Block::Control(synchronize)]).padded(super::super::super::style::SECTION_LEFT_RIGHT_MARGIN);
        form.blocks.push(Block::List(padded));
        Self { categories, synchronize }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_categories(def, form, self.categories);
        form.set_section_disabled(self.synchronize, !def.context.can_write);
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        categories_params(form, self.categories)
    }

    fn pressed(&mut self, _form: &mut Form, control: ControlId) -> Request {
        if control == self.synchronize { Request::SynchronizeSharedAddons } else { Request::None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSpeaker {
    payloads: ControlId,
}

impl Logic for LinkSpeaker {
    fn build(form: &mut Form) -> Self {
        let payloads = checks(form, vec![(0, p("link_speaker.message")), (1, p("link_speaker.dataframe"))]);
        form.blocks.push(section(p("link_speaker.speak_for"), Block::Control(payloads)));
        Self { payloads }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_checked(form, self.payloads, 0, def.flag(0));
        set_checked(form, self.payloads, 1, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.payloads, 0)), i32::from(checked(form, self.payloads, 1))]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSelection {
    selection: ControlId,
    group: ControlId,
    selected_group: i32,
}

impl GroupSelection {
    fn init_guilds(&self, form: &mut Form, guilds: &[GroupEntry]) {
        let options = guilds.iter().map(|g| DropdownOption::new(g.group_id, Caption::Raw(g.name.clone()))).collect();
        if let Some(d) = form.dropdown_mut(self.group) {
            d.reinit(options, self.selected_group);
        }
    }
}

macro_rules! group_selection {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(GroupSelection);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                let mut dropdown = super::super::super::form::Dropdown::new(super::super::super::form::DropdownWidth::Flexible);
                dropdown.reinit(Vec::new(), -1);
                let group = form.add(Control::Dropdown(dropdown));
                let mut certain = RadioItem::text(1, p("grouptype.1"));
                certain.under = Some(Block::Control(group));
                let selection = form.add(Control::Radio(Radio::grid(vec![RadioItem::text(0, p("grouptype.0")), certain], 1)));
                form.blocks.push(section(p("groupselection"), Block::Control(selection)));
                Self(GroupSelection { selection, group, selected_group: -1 })
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.selected_group = if def.string().is_empty() { -1 } else { def.string().trim().parse().unwrap_or(-1) };
                self.0.init_guilds(form, def.context.guilds);
                set_radio(form, self.0.selection, i32::from(!def.string().is_empty()));
            }

            fn int_params(&self, _form: &Form) -> Vec<i32> {
                Vec::new()
            }

            fn string_param(&self, form: &Form) -> String {
                if radio_value(form, self.0.selection) != 1 {
                    return String::new();
                }
                form.dropdown(self.0.group).filter(|d| d.index().is_some()).map(|d| d.selected.to_string()).unwrap_or_default()
            }

            fn wants_guilds(&self) -> bool {
                true
            }

            fn guilds(&mut self, form: &mut Form, guilds: &[GroupEntry]) {
                self.0.init_guilds(form, guilds);
            }
        }
    };
}

group_selection!(ActorIsGroupMember);
group_selection!(UsersInGroup);
