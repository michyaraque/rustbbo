use proto::messages::{SharedVariable, WiredDefinition, WiredVariable};
use ui::layout::Node;

use super::super::super::controls::TextInput;
use super::super::super::form::{
    Block, Caption, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, HeaderOption, Text, section,
};
use super::super::super::sources::{self, SourceTypes};
use super::{Def, Logic, Request, checked, checks, dropdown_value, p, radio, radio_value, set_checked, set_radio, usage_info};
use crate::modules::game_wired::variables::{NO_VARIABLE_ID, locale_compare};
use crate::modules::game_wired::varpick::{History, PickFilter, VariablePicker};

const NAME_LENGTH: usize = 40;
const SPLITTER: char = '\t';
const PERMANENT: i32 = 10;
const PERMANENT_SHARED: i32 = 11;

fn normalized(name: &str) -> String {
    name.split(' ').collect::<Vec<_>>().join("_").to_lowercase()
}

fn name_section(form: &mut Form) -> ControlId {
    let name = form.add(Control::Input(TextInput::new(NAME_LENGTH)));
    form.blocks.push(section(p("variables.variable_name"), Block::Control(name)));
    name
}

fn name(form: &Form, id: ControlId) -> String {
    normalized(&form.input(id).map(|t| t.text.clone()).unwrap_or_default())
}

fn set_name(form: &mut Form, id: ControlId, value: &str) {
    if let Some(t) = form.input_mut(id) {
        t.set(&normalized(value));
    }
}

fn normalize_name(form: &mut Form, id: ControlId, control: ControlId) {
    if control == id {
        let value = name(form, id);
        set_name(form, id, &value);
    }
}

fn has_value(form: &mut Form) -> ControlId {
    let id = checks(form, vec![(0, p("variables.settings.has_value"))]);
    form.blocks.push(section(p("variables.settings"), Block::Control(id)));
    id
}

fn availability(form: &mut Form, options: &[i32]) -> ControlId {
    let options: Vec<(i32, Caption)> = options.iter().map(|&a| (a, p(&format!("variables.availability.{a}")))).collect();
    let id = radio(form, &options, 1);
    form.blocks.push(section(p("variables.availability"), Block::Control(id)));
    id
}

fn flag_or_true(def: &Def, i: usize) -> bool {
    def.def.int_params.get(i).is_none_or(|&v| v != 0)
}

fn stored(availability: i32) -> bool {
    availability == PERMANENT_SHARED || availability == PERMANENT
}

fn first_part(def: &WiredDefinition) -> Option<String> {
    Some(def.string_param.split(SPLITTER).next().unwrap_or_default().to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurniVariable {
    name: ControlId,
    has_value: ControlId,
    availability: ControlId,
}

impl Logic for FurniVariable {
    fn build(form: &mut Form) -> Self {
        let name = name_section(form);
        let has_value = has_value(form);
        let availability = availability(form, &[1, PERMANENT]);
        Self { name, has_value, availability }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_checked(form, self.has_value, 0, flag_or_true(def, 0));
        set_radio(form, self.availability, def.def.int_params.get(1).copied().unwrap_or(1));
        set_name(form, self.name, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.has_value, 0)), radio_value(form, self.availability)]
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        Request::None
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserVariable {
    name: ControlId,
    has_value: ControlId,
    availability: ControlId,
    initial_availability: i32,
}

impl Logic for UserVariable {
    fn build(form: &mut Form) -> Self {
        let name = name_section(form);
        let has_value = has_value(form);
        let availability = availability(form, &[0, PERMANENT, PERMANENT_SHARED]);
        Self { name, has_value, availability, initial_availability: -1 }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let availability = def.int(0);
        set_checked(form, self.has_value, 0, flag_or_true(def, 1));
        self.initial_availability = availability;
        set_radio(form, self.availability, availability);
        set_name(form, self.name, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.availability), i32::from(checked(form, self.has_value, 0))]
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        Request::None
    }

    fn confirmation(&self, form: &Form) -> Option<(&'static str, &'static str)> {
        (stored(self.initial_availability) && !stored(radio_value(form, self.availability)))
            .then_some(("${wiredfurni.variables.availability_change.title}", "${wiredfurni.variables.availability_change.body}"))
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalVariable {
    name: ControlId,
    availability: ControlId,
    inspection: usize,
}

impl Logic for GlobalVariable {
    fn build(form: &mut Form) -> Self {
        let name = name_section(form);
        let inspection = form.blocks.len();
        form.blocks.push(section(p("variables.inspection"), Block::Text(Text::multiline(p("variables.inspection.current_value")))));
        let availability = availability(form, &[1, PERMANENT, PERMANENT_SHARED]);
        Self { name, availability, inspection }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_radio(form, self.availability, def.def.int_params.first().copied().unwrap_or(1));
        set_name(form, self.name, def.string());
        let value = def.def.context.global_variable.as_ref().map_or(0, |g| g.value);
        let caption = Caption::Params { key: "wiredfurni.params.variables.inspection.current_value".into(), params: vec![("value", value.to_string())] };
        if let Some(Block::Section(s)) = form.blocks.get_mut(self.inspection)
            && let Block::Text(t) = s.child.as_mut()
        {
            t.caption = caption;
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![radio_value(form, self.availability)]
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        Request::None
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextVariable {
    name: ControlId,
    has_value: ControlId,
}

impl Logic for ContextVariable {
    fn build(form: &mut Form) -> Self {
        let name = name_section(form);
        let has_value = has_value(form);
        Self { name, has_value }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_checked(form, self.has_value, 0, flag_or_true(def, 0));
        set_name(form, self.name, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.has_value, 0))]
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        Request::None
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTask {
    name: ControlId,
    task: ControlId,
}

impl NamedTask {
    fn build(form: &mut Form, title: Caption, max: usize, placeholder: Option<&str>) -> Self {
        let name = name_section(form);
        let mut input = TextInput::new(max);
        input.placeholder = placeholder.map(str::to_string);
        let task = form.add(Control::Input(input));
        form.blocks.push(section(title, Block::Control(task)));
        Self { name, task }
    }

    fn edit_start(&self, def: &Def, form: &mut Form) {
        let mut parts = def.string().split(SPLITTER);
        set_name(form, self.name, parts.next().unwrap_or_default());
        let task = parts.next().unwrap_or_default().to_string();
        if let Some(t) = form.input_mut(self.task) {
            t.set(&task);
        }
    }

    fn string_param(&self, form: &Form) -> String {
        let task = form.input(self.task).map(|t| t.text.clone()).unwrap_or_default();
        format!("{}{SPLITTER}{task}", name(form, self.name))
    }
}

macro_rules! named_task {
    ($name:ident, $title:expr, $max:expr, $placeholder:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name(NamedTask);

        impl Logic for $name {
            fn build(form: &mut Form) -> Self {
                Self(NamedTask::build(form, $title, $max, $placeholder))
            }

            fn edit_start(&mut self, def: &Def, form: &mut Form) {
                self.0.edit_start(def, form);
            }

            fn int_params(&self, _form: &Form) -> Vec<i32> {
                Vec::new()
            }

            fn string_param(&self, form: &Form) -> String {
                self.0.string_param(form)
            }

            fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
                normalize_name(form, self.0.name, control);
                Request::None
            }

            fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
                first_part(def)
            }
        }
    };
}

named_task!(QuestVariable, p("variables.quest_name"), 500, None);
named_task!(QuestChainVariable, p("variables.quest_chain_name"), 500, None);
named_task!(DailyTaskVariable, Caption::key("wiredfurni.params.variables.daily_task_name"), 100, Some("1234.."));

fn flat_name(v: &WiredVariable) -> String {
    v.name.replacen('@', "", 1).replacen('~', "", 1).replace('.', "_")
}

fn picker(form: &mut Form) -> ControlId {
    form.add(Control::Variable(Box::new(VariablePicker::new(&Node::default(), 0).with_illumina_style())))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchoVariable {
    name: ControlId,
    picker: ControlId,
    sources: ControlId,
    latest: Option<WiredVariable>,
}

impl Logic for EchoVariable {
    fn build(form: &mut Form) -> Self {
        let name = name_section(form);
        let picker = picker(form);
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        let Block::Section(mut s) = section(p("variables.variable_selection"), Block::Control(picker)) else { unreachable!() };
        s.right.push(HeaderOption::SourceType(sources));
        form.blocks.push(Block::Section(s));
        Self { name, picker, sources, latest: None }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let variable = def.variable(0);
        let target = def.variables().iter().find(|v| v.id == variable).map_or(sources::USERS, |v| v.target);
        if let Some(p) = form.variable_mut(self.picker) {
            p.init(def.variables(), PickFilter::NoExecutionContext, variable, target);
        }
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(vec![sources::FURNI, sources::USERS, sources::GLOBAL, sources::CONTEXT], target);
        }
        self.latest = form.variable_mut(self.picker).and_then(VariablePicker::selected);
        set_name(form, self.name, def.string());
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        Vec::new()
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![form.variable(self.picker).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        if control == self.sources {
            let target = form.source_types(self.sources).map_or(sources::USERS, |t| t.selected);
            if let Some(p) = form.variable_mut(self.picker) {
                let _ = p.set_target(target);
            }
        }
        if control == self.picker || control == self.sources {
            let selected = form.variable_mut(self.picker).and_then(VariablePicker::selected);
            let current = name(form, self.name);
            if current.is_empty() || self.latest.as_ref().is_some_and(|l| flat_name(l) == current) {
                set_name(form, self.name, &selected.as_ref().map(flat_name).unwrap_or_default());
            }
            self.latest = selected;
        }
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.picker) {
            p.finalize(history);
        }
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerVariable {
    sources: ControlId,
    name: ControlId,
    accessor: ControlId,
}

impl Logic for PointerVariable {
    fn build(form: &mut Form) -> Self {
        let sources = form.add(Control::SourceType(SourceTypes::default()));
        form.blocks.push(usage_info(form, "wiredfurni.params.variables.pointer.usage_info"));
        let name = name_section(form);
        let accessor = picker(form);
        form.blocks.push(section(p("variables.pointer.accessor"), Block::Control(accessor)));
        Self { sources, name, accessor }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        if let Some(p) = form.variable_mut(self.accessor) {
            p.init(def.variables(), PickFilter::PointerAccessor, def.variable(0), sources::CONTEXT);
        }
        if let Some(t) = form.source_types_mut(self.sources) {
            t.reinit(vec![sources::FURNI, sources::USERS, sources::GLOBAL, sources::CONTEXT], def.int(0));
        }
        set_name(form, self.name, def.string());
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![form.source_types(self.sources).map_or(sources::FURNI, |t| t.selected)]
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        vec![form.variable(self.accessor).map_or_else(|| NO_VARIABLE_ID.to_string(), VariablePicker::selected_id)]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        Request::None
    }

    fn finalize(&mut self, form: &mut Form, history: &mut History) {
        if let Some(p) = form.variable_mut(self.accessor) {
            p.finalize(history);
        }
    }

    fn header_sources(&self) -> Option<ControlId> {
        Some(self.sources)
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceVariable {
    name: ControlId,
    room: ControlId,
    variable: ControlId,
    read_only: ControlId,
    shared: Vec<SharedVariable>,
    listed: Vec<WiredVariable>,
    latest: Option<WiredVariable>,
    room_id: i32,
}

impl ReferenceVariable {
    fn rooms(&self) -> Vec<(i32, String)> {
        let mut rooms: Vec<(i32, String)> = Vec::new();
        for s in &self.shared {
            if !rooms.iter().any(|(id, _)| *id == s.room_id) {
                rooms.push((s.room_id, s.room_name.clone()));
            }
        }
        rooms.sort_by(|a, b| locale_compare(&a.1, &b.1));
        rooms
    }

    fn refresh_variables(&mut self, form: &mut Form, room: i32, selected: &str) {
        self.listed = self.shared.iter().filter(|s| s.room_id == room).map(|s| s.variable.clone()).collect();
        let options = self.listed.iter().enumerate().map(|(i, v)| DropdownOption::new(i as i32, Caption::Raw(v.name.clone()))).collect();
        let index = self.listed.iter().position(|v| v.id == selected).map_or(-1, |i| i as i32);
        if let Some(d) = form.dropdown_mut(self.variable) {
            d.reinit(options, index);
        }
    }

    fn variable_selected(&mut self, form: &mut Form, variable: Option<WiredVariable>) {
        let current = name(form, self.name);
        if current.is_empty() || self.latest.as_ref().is_some_and(|l| l.name == current) {
            set_name(form, self.name, &variable.as_ref().map(|v| v.name.clone()).unwrap_or_default());
        }
        self.latest = variable;
    }
}

impl Logic for ReferenceVariable {
    fn build(form: &mut Form) -> Self {
        let name = name_section(form);
        let room = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Flexible)));
        let variable = form.add(Control::Dropdown(Dropdown::new(DropdownWidth::Flexible)));
        let read_only = checks(form, vec![(0, p("variables.settings.read_only"))]);
        form.blocks.extend([
            section(p("variables.room_selection"), Block::Control(room)),
            section(p("variables.variable_ref_selection"), Block::Control(variable)),
            section(p("variables.settings"), Block::Control(read_only)),
        ]);
        Self { name, room, variable, read_only, shared: Vec::new(), listed: Vec::new(), latest: None, room_id: -1 }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        let selected = def.variable(0).to_string();
        set_checked(form, self.read_only, 0, flag_or_true(def, 0));
        let list = def.def.context.reference_variables.as_ref();
        self.shared = list.cloned().unwrap_or_default();
        let room = self.shared.iter().find(|s| s.variable.id == selected).map_or(-1, |s| s.room_id);
        self.room_id = room;
        let options = self.rooms().into_iter().map(|(id, n)| DropdownOption::new(id, Caption::Raw(n))).collect();
        if let Some(d) = form.dropdown_mut(self.room) {
            d.reinit(options, room);
        }
        self.refresh_variables(form, room, &selected);
        self.latest = self.shared.iter().find(|s| s.variable.id == selected).map(|s| s.variable.clone());
        set_name(form, self.name, def.string());
        let editable = list.is_some();
        for id in [self.name, self.room, self.variable, self.read_only] {
            form.set_section_disabled(id, !editable);
        }
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![i32::from(checked(form, self.read_only, 0))]
    }

    fn string_param(&self, form: &Form) -> String {
        name(form, self.name)
    }

    fn variable_ids(&self, form: &Form) -> Vec<String> {
        let index = dropdown_value(form, self.variable);
        let id = usize::try_from(index).ok().and_then(|i| self.listed.get(i)).map_or(NO_VARIABLE_ID, |v| v.id.as_str());
        vec![id.to_string()]
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        normalize_name(form, self.name, control);
        if control == self.room && dropdown_value(form, self.room) != self.room_id {
            self.room_id = dropdown_value(form, self.room);
            self.refresh_variables(form, self.room_id, NO_VARIABLE_ID);
            self.variable_selected(form, None);
        } else if control == self.variable {
            let index = dropdown_value(form, self.variable);
            let variable = usize::try_from(index).ok().and_then(|i| self.listed.get(i)).cloned();
            self.variable_selected(form, variable);
        }
        Request::None
    }

    fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        Some(def.string_param.clone())
    }
}
