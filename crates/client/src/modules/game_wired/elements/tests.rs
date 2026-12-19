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

pub fn addon_def(code: i32) -> WiredDefinition {
    def(code, vec![], "", Specifics::Addon)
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
    let mut element = spec.build(&mut form);
    element.edit_start(&def(0, vec![1, 2, 0], "hello", Specifics::Trigger), None, &mut form);
    assert_eq!(element.int_params(&form), vec![1, 2, 0]);
    assert_eq!(element.string_param(&form), "hello");
    let Element::SaysSomething { input, .. } = element else { panic!() };
    assert!(form.input(input).unwrap().disabled);
}

#[test]
fn time_elapsed_sliders_offset_their_value() {
    let spec = find(WiredKind::Condition, 3).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(
        &def(
            3,
            vec![10],
            "",
            Specifics::Condition { quantifier_code: 0, quantifier_type: proto::messages::QuantifierType::None, invert: false },
        ),
        None,
        &mut form,
    );
    let Element::Fields { first, .. } = element else { panic!() };
    assert_eq!(form.slider(first).unwrap().value(), 9);
    assert_eq!(element.int_params(&form), vec![10]);
}

#[test]
fn checks_map_boolean_int_params() {
    let spec = find(WiredKind::Action, 3).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(3, vec![1, 0, 1], "", Specifics::Action { delay_in_pulses: 0 }), None, &mut form);
    assert_eq!(element.int_params(&form), vec![1, 0, 1, 0]);
}

#[test]
fn fields_read_and_write_their_own_int_params() {
    let spec = find(WiredKind::Addon, 1).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(1, vec![7, 30], "", Specifics::Addon), None, &mut form);
    assert_eq!(element.int_params(&form), vec![7, 30]);
    let Element::Fields { first, .. } = element else { panic!() };
    assert_eq!(form.slider(first).unwrap().value(), 30);
}

#[test]
fn radio_defaults_apply_when_params_are_missing() {
    let spec = find(WiredKind::Action, 9).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(9, vec![], "", Specifics::Action { delay_in_pulses: 0 }), None, &mut form);
    assert_eq!(element.int_params(&form), vec![1, 0]);
    let mut form = Form::default();
    let element = find(WiredKind::Action, 42).unwrap().build(&mut form);
    assert_eq!(element.int_params(&form), vec![-1, -1]);
}

#[test]
fn text_fields_carry_the_string_param() {
    let spec = find(WiredKind::Action, 20).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(20, vec![4], "be quiet", Specifics::Action { delay_in_pulses: 0 }), None, &mut form);
    assert_eq!(element.string_param(&form), "be quiet");
    assert_eq!(element.int_params(&form), vec![4]);
}

#[test]
fn state_snapshots_force_furni_selection() {
    assert!(find(WiredKind::Condition, 13).unwrap().furni_selection());
    assert!(!find(WiredKind::Condition, 1).unwrap().furni_selection());
}
