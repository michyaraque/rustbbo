pub mod advanced;
mod build;
pub mod custom;
mod effects;
pub mod leaderboard;
mod rules;
#[cfg(test)]
pub(super) mod tests;
#[cfg(test)]
pub(super) use tests::def as test_definition;

use proto::messages::{WiredDefinition, WiredKind, WiredVariable};

use super::controls::{Converter, SliderSection};
use super::form::{Caption, ControlId, Form, Radio, RadioItem};

pub fn find(kind: WiredKind, code: i32) -> Option<&'static Spec> {
    effects::EFFECTS.iter().chain(rules::RULES).find(|s| s.kind == kind && (s.code == code || s.negative_code == Some(code)))
}

#[cfg(test)]
pub(super) fn all() -> impl Iterator<Item = &'static Spec> {
    effects::EFFECTS.iter().chain(rules::RULES)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliderSpec {
    pub key: &'static str,
    pub param: &'static str,
    pub converter: Converter,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub number: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioOption {
    pub id: i32,
    pub caption: &'static str,
    pub icon: Option<&'static str>,
    pub new_line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Radio { title: &'static str, options: &'static [RadioOption], columns: usize, param: usize, default: i32 },
    Checks { title: &'static str, options: &'static [&'static str], param: usize },
    Slider { slider: SliderSpec, param: usize, default: Option<i32>, offset: i32 },
    Text { title: &'static str, max_chars: usize },
}

impl Field {
    fn params(self) -> usize {
        match self {
            Self::Radio { param, .. } | Self::Slider { param, .. } => param + 1,
            Self::Checks { options, param, .. } => param + options.len(),
            Self::Text { .. } => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inputs {
    None,
    SaysSomething,
    Message,
    Fields(&'static [Field]),
    Leaderboard,
    Custom(custom::Kind),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub kind: WiredKind,
    pub code: i32,
    pub negative_code: Option<i32>,
    pub inputs: Inputs,
    pub state_snapshot: bool,
    pub width_modifier: f32,
    pub force_hide_pick_furni: bool,
    pub force_furni_selection: bool,
    pub no_delay: bool,
}

const SAYS_CHAT_TYPE_ALL: i32 = 2;
const SAYS_MAX_CHARS: usize = 1000;
const MESSAGE_MAX_CHARS: usize = 100;
const MESSAGE_TOO_LONG: &str = "wiredfurni.chatmsgtoolong";

#[derive(Debug, Clone, Copy, Default)]
pub struct EditContext<'a> {
    pub variables: Option<&'a [WiredVariable]>,
    pub context_visible: bool,
    pub can_write: bool,
    pub guilds: &'a [proto::messages::GroupEntry],
    pub timezones: &'a str,
    pub last_timezone: &'a str,
    pub achievements: &'a [String],
    pub darken_levels: &'a str,
    pub sound_packs: &'a [super::trax::SoundPack],
    pub neighborhood: super::neighborhood::Size,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    None,
    SaysSomething { input: ControlId, chat_type: ControlId, options: ControlId },
    Message { input: ControlId },
    Fields { fields: &'static [Field], first: ControlId },
    Leaderboard(Box<leaderboard::Addon>),
    Custom(Box<custom::Custom>),
}

impl Spec {
    pub fn allow_delaying(&self) -> bool {
        self.kind == WiredKind::Action && !self.no_delay
    }

    pub fn furni_selection(&self) -> bool {
        self.force_furni_selection || self.state_snapshot
    }

    pub fn build(&self, form: &mut Form) -> Element {
        match self.inputs {
            Inputs::None => Element::None,
            Inputs::SaysSomething => {
                let input = form.input_section(Caption::params("whatissaid"), SAYS_MAX_CHARS);
                let chat_type = form.radio_section(
                    Caption::params("chattriggertype"),
                    vec![(0, Caption::params("chatcontains")), (1, Caption::params("exactmatch")), (2, Caption::params("allmatch"))],
                );
                let options = form.checks_section(
                    Caption::params("select_options"),
                    vec![(1, Caption::params("chat.hide")), (0, Caption::params("chat.onlyowner"))],
                );
                Element::SaysSomething { input, chat_type, options }
            }
            Inputs::Message => Element::Message { input: form.input_section(Caption::params("message"), MESSAGE_MAX_CHARS) },
            Inputs::Fields(fields) => {
                let first = ControlId(form.controls.len());
                for field in fields {
                    build_field(form, field);
                }
                Element::Fields { fields, first }
            }
            Inputs::Leaderboard => Element::Leaderboard(Box::new(leaderboard::Addon::build(form))),
            Inputs::Custom(kind) => Element::Custom(Box::new(kind.build(form))),
        }
    }
}

fn build_field(form: &mut Form, field: &Field) -> ControlId {
    match *field {
        Field::Radio { title, options, columns, default, .. } => {
            let items = options
                .iter()
                .map(|o| RadioItem { id: o.id, caption: Caption::key(o.caption), icon: o.icon, new_line: o.new_line, under: None, beside: None, disabled: false })
                .collect();
            let mut radio = Radio::grid(items, columns);
            radio.select(default);
            form.grid_section(Caption::key(title), radio)
        }
        Field::Checks { title, options, .. } => {
            form.checks_section(Caption::key(title), options.iter().map(|&key| (-1, Caption::key(key))).collect())
        }
        Field::Slider { slider: s, default, offset, .. } => {
            let mut section = SliderSection::new(s.key, s.param, s.converter, s.min, s.max, s.step, s.number);
            if let Some(v) = default {
                section.set_value(v - offset);
            }
            form.slider_section(section)
        }
        Field::Text { title, max_chars } => form.input_section(Caption::key(title), max_chars),
    }
}

impl Element {
    fn field_ids(fields: &'static [Field], first: ControlId) -> impl Iterator<Item = (&'static Field, ControlId)> {
        fields.iter().enumerate().map(move |(i, f)| (f, ControlId(first.0 + i)))
    }

    pub fn edit_start(&mut self, def: &WiredDefinition, context: EditContext, form: &mut Form) {
        let int = |i: usize| def.int_params.get(i).copied();
        match self {
            Self::None => {}
            Self::Leaderboard(addon) => addon.edit_start(def, context.variables, form),
            Self::Custom(custom) => custom.edit_start(&custom::Def { def, context }, form),
            Self::SaysSomething { input, chat_type, options } => {
                if let Some(t) = form.input_mut(*input) {
                    t.set(&def.string_param);
                }
                if let Some(c) = form.checks_mut(*options) {
                    c.set(0, int(0).unwrap_or(0) != 0);
                    c.set(1, int(2).unwrap_or(0) != 0);
                }
                if let (Some(r), Some(v)) = (form.radio_mut(*chat_type), int(1)) {
                    r.select(v);
                }
                self.changed(form, None);
            }
            Self::Message { input } => {
                if let Some(t) = form.input_mut(*input) {
                    t.set(&def.string_param);
                }
            }
            Self::Fields { fields, first } => {
                for (field, id) in Self::field_ids(fields, *first) {
                    match *field {
                        Field::Radio { param, .. } => {
                            if let (Some(r), Some(v)) = (form.radio_mut(id), int(param)) {
                                r.select(v);
                            }
                        }
                        Field::Checks { options, param, .. } => {
                            if let Some(c) = form.checks_mut(id) {
                                for i in 0..options.len() {
                                    c.set(i as i32, int(param + i) == Some(1));
                                }
                            }
                        }
                        Field::Slider { param, offset, .. } => {
                            if let (Some(s), Some(v)) = (form.slider_mut(id), int(param)) {
                                s.set_value(v - offset);
                            }
                        }
                        Field::Text { .. } => {
                            if let Some(t) = form.input_mut(id) {
                                t.set(&def.string_param);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn changed(&mut self, form: &mut Form, control: Option<ControlId>) -> custom::Request {
        match self {
            Self::SaysSomething { input, chat_type, .. } => {
                let all = form.radio(*chat_type).is_some_and(|r| r.selected == SAYS_CHAT_TYPE_ALL);
                if let Some(t) = form.input_mut(*input) {
                    t.disabled = all;
                }
            }
            Self::Leaderboard(addon) => addon.changed(form, control),
            Self::Custom(custom) => {
                if let Some(id) = control {
                    return custom.changed(form, id);
                }
            }
            _ => {}
        }
        custom::Request::None
    }

    pub fn finalize(&mut self, form: &mut Form, history: &mut crate::modules::game_wired::varpick::History) {
        match self {
            Self::Leaderboard(addon) => addon.finalize(form, history),
            Self::Custom(custom) => custom.finalize(form, history),
            _ => {}
        }
    }

    pub fn pressed(&mut self, form: &mut Form, control: ControlId) -> custom::Request {
        match self {
            Self::Leaderboard(addon) => {
                addon.pressed(form, control);
                custom::Request::None
            }
            Self::Custom(custom) => custom.pressed(form, control),
            _ => custom::Request::None,
        }
    }

    pub fn merged_type(&self, form: &Form, id: usize) -> i32 {
        match self {
            Self::Custom(custom) => custom.merged_type(form, id),
            _ => super::sources::FURNI,
        }
    }

    pub fn set_merged_type(&mut self, form: &mut Form, id: usize, target: i32) {
        if let Self::Custom(custom) = self {
            custom.set_merged_type(form, id, target);
        }
    }

    pub fn source_disabled(&self, form: &Form, base: super::input_sources::SourceBase, id: usize) -> bool {
        matches!(self, Self::Custom(custom) if custom.source_disabled(form, base, id))
    }

    pub fn adjust_sources(&self, form: &Form, def: &mut WiredDefinition) {
        if let Self::Custom(custom) = self {
            custom.adjust_sources(form, def);
        }
    }

    pub fn detached_closed(&mut self, form: &mut Form, detached: super::form::DetachedId) -> custom::Request {
        match self {
            Self::Custom(custom) => custom.detached_closed(form, detached),
            _ => {
                form.show_detached(detached, false);
                custom::Request::None
            }
        }
    }

    pub fn opened(&self) -> custom::Request {
        match self {
            Self::Custom(custom) => custom.opened(),
            _ => custom::Request::None,
        }
    }

    pub fn closed(&self) -> custom::Request {
        match self {
            Self::Custom(custom) => custom.closed(),
            _ => custom::Request::None,
        }
    }

    pub fn width_modifier(&self) -> Option<f32> {
        match self {
            Self::Custom(custom) => custom.width_modifier(),
            _ => None,
        }
    }

    pub fn confirmation(&self, form: &Form) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Custom(custom) => custom.confirmation(form),
            _ => None,
        }
    }

    pub fn initial_variable_name(&self, def: &WiredDefinition) -> Option<String> {
        match self {
            Self::Custom(custom) => custom.initial_variable_name(def),
            _ => None,
        }
    }

    pub fn header_sources(&self) -> Option<ControlId> {
        match self {
            Self::Custom(custom) => custom.header_sources(),
            _ => None,
        }
    }

    pub fn time_based(&self) -> bool {
        matches!(self, Self::Custom(custom) if custom.time_based())
    }

    pub fn wants_guilds(&self) -> bool {
        matches!(self, Self::Custom(custom) if custom.wants_guilds())
    }

    pub fn guilds(&mut self, form: &mut Form, guilds: &[proto::messages::GroupEntry]) {
        if let Self::Custom(custom) = self {
            custom.guilds(form, guilds);
        }
    }

    pub fn captured(&mut self, form: &mut Form, value: custom::Captured) {
        if let Self::Custom(custom) = self {
            custom.captured(form, value);
        }
    }

    pub fn area(&self) -> Option<(ControlId, crate::scene::area_selection::Area)> {
        match self {
            Self::Custom(custom) => custom.area(),
            _ => None,
        }
    }

    pub fn leaderboard_revision(&self) -> Option<u64> {
        match self {
            Self::Leaderboard(addon) => addon.edit_revision(),
            _ => None,
        }
    }

    pub fn leaderboard_edit(&self) -> Option<crate::modules::game_wired::leaderboard_edit::LeaderboardEdit> {
        match self {
            Self::Leaderboard(addon) => addon.edit(),
            _ => None,
        }
    }

    pub fn set_leaderboard_location(&mut self, form: &mut Form, location: proto::messages::LeaderboardLocation) {
        if let Self::Leaderboard(addon) = self {
            addon.set_location(form, location);
        }
    }

    pub fn variable_ids(&self, form: &Form) -> Vec<String> {
        match self {
            Self::Leaderboard(addon) => addon.variable_ids(),
            Self::Custom(custom) => custom.variable_ids(form),
            _ => Vec::new(),
        }
    }

    pub fn int_params(&self, form: &Form) -> Vec<i32> {
        match self {
            Self::None | Self::Message { .. } => Vec::new(),
            Self::Leaderboard(addon) => addon.int_params(),
            Self::Custom(custom) => custom.int_params(form),
            Self::SaysSomething { chat_type, options, .. } => {
                let checks = form.checks(*options);
                let flag = |id: i32| i32::from(checks.is_some_and(|c| c.get(id)));
                vec![flag(0), form.radio(*chat_type).map_or(0, |r| r.selected), flag(1)]
            }
            Self::Fields { fields, first } => {
                let (fields, first) = (*fields, *first);
                let mut params = vec![0; fields.iter().map(|f| f.params()).max().unwrap_or(0)];
                for (field, id) in Self::field_ids(fields, first) {
                    match *field {
                        Field::Radio { param, .. } => params[param] = form.radio(id).map_or(0, |r| r.selected),
                        Field::Checks { options, param, .. } => {
                            for i in 0..options.len() {
                                params[param + i] = i32::from(form.checks(id).is_some_and(|c| c.get(i as i32)));
                            }
                        }
                        Field::Slider { param, offset, .. } => params[param] = form.slider(id).map_or(0, |s| s.value()) + offset,
                        Field::Text { .. } => {}
                    }
                }
                params
            }
        }
    }

    pub fn string_param(&self, form: &Form) -> String {
        let input = match self {
            Self::SaysSomething { input, .. } | Self::Message { input } => Some(*input),
            Self::Fields { fields, first } => {
                Self::field_ids(fields, *first).find_map(|(f, id)| matches!(f, Field::Text { .. }).then_some(id))
            }
            Self::None => None,
            Self::Leaderboard(addon) => return addon.string_param(),
            Self::Custom(custom) => return custom.string_param(form),
        };
        input.and_then(|id| form.input(id)).map(|t| t.text.clone()).unwrap_or_default()
    }

    pub fn message_preview(&self, form: &Form) -> Option<(ControlId, super::message_editor::Preview)> {
        match self {
            Self::Custom(custom) => custom.message_preview(form),
            _ => None,
        }
    }

    pub fn form_problem(&self, form: &Form) -> Option<Caption> {
        match self {
            Self::Custom(custom) => custom.form_problem(form),
            _ => None,
        }
    }

    pub fn validate(&self, form: &Form) -> Option<String> {
        match self {
            Self::Message { input } if form.input(*input).is_some_and(|t| t.text.chars().count() > MESSAGE_MAX_CHARS) => {
                Some(MESSAGE_TOO_LONG.into())
            }
            Self::Leaderboard(addon) => addon.validate(),
            Self::Custom(custom) => custom.validate(form),
            _ => None,
        }
    }
}
