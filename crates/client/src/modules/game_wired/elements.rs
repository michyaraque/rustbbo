use proto::messages::{WiredDefinition, WiredKind};

use super::controls::{Converter, SliderSection};
use super::form::{Caption, ControlId, Form};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliderSpec {
    pub key: &'static str,
    pub param: &'static str,
    pub converter: Converter,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub number: bool,
    pub offset: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inputs {
    None,
    SaysSomething,
    Slider(SliderSpec),
    Radio { title: &'static str, options: &'static [(i32, &'static str)] },
    Checks { title: &'static str, options: &'static [&'static str] },
    Message,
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
}

const fn plain(kind: WiredKind, code: i32) -> Spec {
    Spec {
        kind,
        code,
        negative_code: None,
        inputs: Inputs::None,
        state_snapshot: false,
        width_modifier: 1.0,
        force_hide_pick_furni: false,
        force_furni_selection: false,
    }
}

const fn with(kind: WiredKind, code: i32, inputs: Inputs) -> Spec {
    Spec { inputs, ..plain(kind, code) }
}

const fn negated(kind: WiredKind, code: i32, negative: i32) -> Spec {
    Spec { negative_code: Some(negative), ..plain(kind, code) }
}

const fn slider(key: &'static str, param: &'static str, converter: Converter, max: i32, number: bool, offset: i32) -> Inputs {
    Inputs::Slider(SliderSpec { key, param, converter, min: 1, max, step: 1, number, offset })
}

use WiredKind::{Action, Addon, Condition, Selector, Trigger};

const REQUIRE_ALL: &str = "wiredfurni.params.requireall";

pub const SPECS: &[Spec] = &[
    with(Trigger, 0, Inputs::SaysSomething),
    plain(Trigger, 1),
    plain(Trigger, 2),
    with(Trigger, 3, slider("wiredfurni.params.settime2", "", Converter::Pulses, 1200, true, 0)),
    plain(Trigger, 4),
    with(Trigger, 6, slider("wiredfurni.params.settime3", "", Converter::Pulses, 120, true, 0)),
    plain(Trigger, 7),
    plain(Trigger, 8),
    plain(Trigger, 9),
    plain(Trigger, 11),
    with(Trigger, 12, slider("wiredfurni.params.settime3", "", Converter::Seconds5, 120, true, 0)),
    plain(Trigger, 17),
    plain(Trigger, 18),
    with(Trigger, 19, slider("wiredfurni.params.setshorttime", "ms", Converter::Milliseconds50, 10, false, 0)),
    Spec {
        state_snapshot: true,
        ..with(
            Trigger,
            20,
            Inputs::Radio {
                title: "wiredfurni.params.select_options",
                options: &[(1, "wiredfurni.params.state_trigger.1"), (0, "wiredfurni.params.state_trigger.0")],
            },
        )
    },
    plain(Trigger, 21),
    plain(Trigger, 23),
    with(
        Action,
        0,
        Inputs::Radio {
            title: "wiredfurni.params.toggletype_selection",
            options: &[(0, "wiredfurni.params.toggletype.0"), (1, "wiredfurni.params.toggletype.1")],
        },
    ),
    Spec { width_modifier: 1.06, ..plain(Action, 1) },
    Spec {
        state_snapshot: true,
        ..with(
            Action,
            3,
            Inputs::Checks {
                title: "wiredfurni.params.conditions",
                options: &[
                    "wiredfurni.params.condition.state",
                    "wiredfurni.params.condition.direction",
                    "wiredfurni.params.condition.position",
                    "wiredfurni.params.condition.altitude",
                ],
            },
        )
    },
    plain(Action, 10),
    plain(Action, 11),
    plain(Action, 12),
    plain(Action, 15),
    negated(Action, 18, 36),
    with(Action, 19, Inputs::Message),
    plain(Action, 32),
    Spec { force_hide_pick_furni: true, ..plain(Action, 34) },
    plain(Action, 35),
    plain(Action, 44),
    plain(Action, 56),
    with(
        Condition,
        1,
        Inputs::Radio { title: REQUIRE_ALL, options: &[(0, "wiredfurni.params.requireall.2"), (1, "wiredfurni.params.requireall.3")] },
    ),
    negated(Condition, 2, 15),
    with(Condition, 3, slider("wiredfurni.params.allowafter2", "", Converter::Pulses, 1200, true, 1)),
    with(Condition, 4, slider("wiredfurni.params.allowbefore2", "", Converter::Pulses, 1200, true, 1)),
    with(
        Condition,
        7,
        Inputs::Radio { title: REQUIRE_ALL, options: &[(0, "wiredfurni.params.requireall.0"), (1, "wiredfurni.params.requireall.1")] },
    ),
    negated(Condition, 8, 19),
    with(
        Condition,
        14,
        Inputs::Radio {
            title: REQUIRE_ALL,
            options: &[(1, "wiredfurni.params.not_requireall.2"), (0, "wiredfurni.params.not_requireall.3")],
        },
    ),
    with(
        Condition,
        18,
        Inputs::Radio {
            title: REQUIRE_ALL,
            options: &[(0, "wiredfurni.params.not_requireall.0"), (1, "wiredfurni.params.not_requireall.1")],
        },
    ),
    plain(Condition, 39),
    plain(Addon, 2),
    plain(Addon, 6),
    plain(Addon, 17),
    Spec { force_furni_selection: true, ..plain(Selector, 1) },
    plain(Selector, 5),
    plain(Selector, 8),
    plain(Selector, 10),
];

pub fn find(kind: WiredKind, code: i32) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.kind == kind && (s.code == code || s.negative_code == Some(code)))
}

const SAYS_CHAT_TYPE_ALL: i32 = 2;
const SAYS_MAX_CHARS: usize = 1000;
const MESSAGE_MAX_CHARS: usize = 100;
const MESSAGE_TOO_LONG: &str = "wiredfurni.chatmsgtoolong";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    None,
    SaysSomething { input: ControlId, chat_type: ControlId, options: ControlId },
    Slider { slider: ControlId, offset: i32 },
    Radio { group: ControlId },
    Checks { group: ControlId, count: usize },
    Message { input: ControlId },
}

impl Spec {
    pub fn allow_delaying(&self) -> bool {
        self.kind == WiredKind::Action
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
            Inputs::Slider(s) => {
                let section = SliderSection::new(s.key, s.param, s.converter, s.min, s.max, s.step, s.number);
                Element::Slider { slider: form.slider_section(section), offset: s.offset }
            }
            Inputs::Radio { title, options } => {
                let options = options.iter().map(|&(id, key)| (id, Caption::key(key))).collect();
                Element::Radio { group: form.radio_section(Caption::key(title), options) }
            }
            Inputs::Checks { title, options } => {
                let list = options.iter().map(|&key| (-1, Caption::key(key))).collect();
                Element::Checks { group: form.checks_section(Caption::key(title), list), count: options.len() }
            }
            Inputs::Message => Element::Message { input: form.input_section(Caption::params("message"), MESSAGE_MAX_CHARS) },
        }
    }
}

impl Element {
    pub fn edit_start(self, def: &WiredDefinition, form: &mut Form) {
        let int = |i: usize| def.int_params.get(i).copied();
        match self {
            Self::None => {}
            Self::SaysSomething { input, chat_type, options } => {
                if let Some(t) = form.input_mut(input) {
                    t.set(&def.string_param);
                }
                if let Some(c) = form.checks_mut(options) {
                    c.set(0, int(0).unwrap_or(0) != 0);
                    c.set(1, int(2).unwrap_or(0) != 0);
                }
                if let (Some(r), Some(v)) = (form.radio_mut(chat_type), int(1)) {
                    r.select(v);
                }
                self.changed(form);
            }
            Self::Slider { slider, offset } => {
                if let (Some(s), Some(v)) = (form.slider_mut(slider), int(0)) {
                    s.set_value(v - offset);
                }
            }
            Self::Radio { group } => {
                if let (Some(r), Some(v)) = (form.radio_mut(group), int(0)) {
                    r.select(v);
                }
            }
            Self::Checks { group, count } => {
                if let Some(c) = form.checks_mut(group) {
                    for i in 0..count {
                        c.set(i as i32, int(i) == Some(1));
                    }
                }
            }
            Self::Message { input } => {
                if let Some(t) = form.input_mut(input) {
                    t.set(&def.string_param);
                }
            }
        }
    }

    pub fn changed(self, form: &mut Form) {
        if let Self::SaysSomething { input, chat_type, .. } = self {
            let all = form.radio(chat_type).is_some_and(|r| r.selected == SAYS_CHAT_TYPE_ALL);
            if let Some(t) = form.input_mut(input) {
                t.disabled = all;
            }
        }
    }

    pub fn int_params(self, form: &Form) -> Vec<i32> {
        match self {
            Self::None | Self::Message { .. } => Vec::new(),
            Self::SaysSomething { chat_type, options, .. } => {
                let checks = form.checks(options);
                let flag = |id: i32| i32::from(checks.is_some_and(|c| c.get(id)));
                vec![flag(0), form.radio(chat_type).map_or(0, |r| r.selected), flag(1)]
            }
            Self::Slider { slider, offset } => vec![form.slider(slider).map_or(0, |s| s.value()) + offset],
            Self::Radio { group } => vec![form.radio(group).map_or(0, |r| r.selected)],
            Self::Checks { group, count } => {
                let checks = form.checks(group);
                (0..count).map(|i| i32::from(checks.is_some_and(|c| c.get(i as i32)))).collect()
            }
        }
    }

    pub fn string_param(self, form: &Form) -> String {
        match self {
            Self::SaysSomething { input, .. } | Self::Message { input } => form.input(input).map(|t| t.text.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    pub fn validate(self, form: &Form) -> Option<&'static str> {
        match self {
            Self::Message { input } if form.input(input).is_some_and(|t| t.text.chars().count() > MESSAGE_MAX_CHARS) => {
                Some(MESSAGE_TOO_LONG)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{InputSources, Specifics, WiredContext};

    fn def(code: i32, ints: Vec<i32>, text: &str, specifics: Specifics) -> WiredDefinition {
        WiredDefinition {
            furni_limit: 5,
            stuff_ids: vec![],
            stuff_ids2: vec![],
            stuff_type_id: 1,
            id: 9,
            string_param: text.into(),
            int_params: ints,
            variable_ids: vec![],
            furni_sources: vec![],
            user_sources: vec![],
            code,
            specifics,
            advanced_mode: false,
            input_sources: InputSources::default(),
            allow_wall_furni: false,
            context: WiredContext::default(),
            default_int_params: vec![],
        }
    }

    #[test]
    fn registry_resolves_negative_codes_per_kind() {
        assert_eq!(find(WiredKind::Action, 36).map(|s| s.code), Some(18));
        assert_eq!(find(WiredKind::Condition, 19).map(|s| s.code), Some(8));
        assert!(find(WiredKind::Trigger, 36).is_none());
        assert!(find(WiredKind::Variable, 0).is_none());
    }

    #[test]
    fn says_something_reads_back_its_reference_layout() {
        let spec = find(WiredKind::Trigger, 0).unwrap();
        let mut form = Form::default();
        let element = spec.build(&mut form);
        element.edit_start(&def(0, vec![1, 2, 0], "hello", Specifics::Trigger), &mut form);
        assert_eq!(element.int_params(&form), vec![1, 2, 0]);
        assert_eq!(element.string_param(&form), "hello");
        let Element::SaysSomething { input, .. } = element else { panic!() };
        assert!(form.input(input).unwrap().disabled);
    }

    #[test]
    fn time_elapsed_sliders_offset_their_value() {
        let spec = find(WiredKind::Condition, 3).unwrap();
        let mut form = Form::default();
        let element = spec.build(&mut form);
        element.edit_start(
            &def(
                3,
                vec![10],
                "",
                Specifics::Condition { quantifier_code: 0, quantifier_type: proto::messages::QuantifierType::None, invert: false },
            ),
            &mut form,
        );
        let Element::Slider { slider, .. } = element else { panic!() };
        assert_eq!(form.slider(slider).unwrap().value(), 9);
        assert_eq!(element.int_params(&form), vec![10]);
    }

    #[test]
    fn checks_map_boolean_int_params() {
        let spec = find(WiredKind::Action, 3).unwrap();
        let mut form = Form::default();
        let element = spec.build(&mut form);
        element.edit_start(&def(3, vec![1, 0, 1], "", Specifics::Action { delay_in_pulses: 0 }), &mut form);
        assert_eq!(element.int_params(&form), vec![1, 0, 1, 0]);
    }
}
