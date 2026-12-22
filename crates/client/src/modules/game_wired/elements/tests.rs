use super::*;
use super::super::form::Control;
use proto::messages::{InputSources, Specifics, WiredContext};

pub fn def(code: i32, ints: Vec<i32>, text: &str, specifics: Specifics) -> WiredDefinition {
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
    assert!(find(WiredKind::Variable, 10).is_none());
}

#[test]
fn says_something_reads_back_its_reference_layout() {
    let spec = find(WiredKind::Trigger, 0).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(0, vec![1, 2, 0], "hello", Specifics::Trigger), EditContext::default(), &mut form);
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
        EditContext::default(),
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
    element.edit_start(&def(3, vec![1, 0, 1], "", Specifics::Action { delay_in_pulses: 0 }), EditContext::default(), &mut form);
    assert_eq!(element.int_params(&form), vec![1, 0, 1, 0]);
}

#[test]
fn fields_read_and_write_their_own_int_params() {
    let spec = find(WiredKind::Addon, 1).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(1, vec![7, 30], "", Specifics::Addon), EditContext::default(), &mut form);
    assert_eq!(element.int_params(&form), vec![7, 30]);
    let Element::Fields { first, .. } = element else { panic!() };
    assert_eq!(form.slider(first).unwrap().value(), 30);
}

#[test]
fn radio_defaults_apply_when_params_are_missing() {
    let spec = find(WiredKind::Action, 9).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(9, vec![], "", Specifics::Action { delay_in_pulses: 0 }), EditContext::default(), &mut form);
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
    element.edit_start(&def(20, vec![4], "be quiet", Specifics::Action { delay_in_pulses: 0 }), EditContext::default(), &mut form);
    assert_eq!(element.string_param(&form), "be quiet");
    assert_eq!(element.int_params(&form), vec![4]);
}

#[test]
fn state_snapshots_force_furni_selection() {
    assert!(find(WiredKind::Condition, 13).unwrap().furni_selection());
    assert!(!find(WiredKind::Condition, 1).unwrap().furni_selection());
}

fn round_trip(kind: WiredKind, code: i32, ints: Vec<i32>, text: &str) -> (Vec<i32>, String, Form, Element) {
    let spec = find(kind, code).unwrap_or_else(|| panic!("{kind:?} {code} is not registered"));
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    element.edit_start(&def(code, ints, text, Specifics::Trigger), EditContext::default(), &mut form);
    (element.int_params(&form), element.string_param(&form), form, element)
}

#[test]
fn custom_elements_read_back_what_they_were_given() {
    let cases: &[(WiredKind, i32, &[i32], &str)] = &[
        (WiredKind::Trigger, 15, &[30, 12, 1], ""),
        (WiredKind::Action, 6, &[-25, 3], ""),
        (WiredKind::Action, 14, &[40, 0, 3], ""),
        (WiredKind::Action, 25, &[1], "Robot"),
        (WiredKind::Action, 31, &[3, 1], ""),
        (WiredKind::Action, 38, &[10, 4, 1, 2], ""),
        (WiredKind::Action, 49, &[2], "hello"),
        (WiredKind::Action, 52, &[107, 1, 1], ""),
        (WiredKind::Action, 53, &[250, 1], ""),
        (WiredKind::Action, 54, &[2, 1], ""),
        (WiredKind::Action, 57, &[1, -3, 64], ""),
        (WiredKind::Condition, 12, &[-7], ""),
        (WiredKind::Condition, 37, &[0b1010_0101], ""),
    ];
    for &(kind, code, ints, text) in cases {
        let (params, string, _, _) = round_trip(kind, code, ints.to_vec(), text);
        assert_eq!((params.as_slice(), string.as_str()), (ints, text), "{kind:?} {code}");
    }
}

#[test]
fn unlimited_score_hides_the_times_slider() {
    let (params, _, form, _) = round_trip(WiredKind::Action, 6, vec![5, 0], "");
    assert_eq!(params, vec![5, 0]);
    let hidden = form.blocks.iter().filter(|b| form.is_hidden(b)).count();
    assert_eq!(hidden, 1);
}

#[test]
fn second_batch_reads_back_what_it_was_given() {
    let cases: &[(WiredKind, i32, &[i32], &str)] = &[
        (WiredKind::Action, 24, &[1127], "Robot"),
        (WiredKind::Action, 24, &[5], ""),
        (WiredKind::Action, 30, &[1, 0], ""),
        (WiredKind::Action, 48, &[1], ""),
        (WiredKind::Action, 59, &[], "track_a"),
        (WiredKind::Condition, 25, &[1500], ""),
        (WiredKind::Condition, 26, &[2], "Someone"),
        (WiredKind::Condition, 26, &[4], ""),
        (WiredKind::Condition, 35, &[20, 3, 1, 2], ""),
        (WiredKind::Condition, 38, &[1, 40, 2], ""),
        (WiredKind::Condition, 44, &[12, 1], ""),
    ];
    for &(kind, code, ints, text) in cases {
        let (params, string, _, _) = round_trip(kind, code, ints.to_vec(), text);
        assert_eq!((params.as_slice(), string.as_str()), (ints, text), "{kind:?} {code}");
    }
}

#[test]
fn track_ids_drop_tabs_and_hand_items_can_be_captured() {
    let (_, string, _, _) = round_trip(WiredKind::Action, 59, vec![], "a\tb");
    assert_eq!(string, "a\tb");
    let (_, _, mut form, mut element) = round_trip(WiredKind::Condition, 25, vec![2], "");
    let Element::Custom(custom) = &mut element else { panic!() };
    let capture = ControlId(1);
    assert_eq!(custom.pressed(&mut form, capture), custom::Request::CaptureHandItem);
    custom.captured(&mut form, custom::Captured::HandItem(44));
    assert_eq!(custom.int_params(&form), vec![44]);
}

#[test]
fn variable_boxes_keep_their_variable_and_switch_target() {
    let var = |id: &str, name: &str, target: i32| proto::messages::WiredVariable {
        id: id.into(),
        name: name.into(),
        target,
        can_create_and_delete: true,
        ..Default::default()
    };
    let all = vec![var("10", "points", 1), var("12", "door", 0)];
    let spec = find(WiredKind::Action, 40).unwrap();
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    let mut d = def(40, vec![1], "", Specifics::Action { delay_in_pulses: 0 });
    d.variable_ids = vec!["10".into()];
    element.edit_start(&d, EditContext { variables: Some(&all), ..EditContext::default() }, &mut form);
    assert_eq!((element.int_params(&form), element.variable_ids(&form)), (vec![1], vec!["10".to_string()]));
    let sources = ControlId(1);
    if let Some(Control::SourceType(t)) = form.control_mut(sources) {
        assert_eq!(t.options, vec![0, 1]);
        t.select(0);
    }
    element.changed(&mut form, Some(sources));
    assert_eq!((element.int_params(&form), element.variable_ids(&form)), (vec![0], vec!["n".to_string()]));
}

fn demo_variables() -> Vec<proto::messages::WiredVariable> {
    let var = |id: &str, name: &str, target: i32| proto::messages::WiredVariable {
        id: id.into(),
        name: name.into(),
        target,
        has_value: true,
        can_write_value: true,
        can_create_and_delete: true,
        can_read_creation_time: true,
        can_intercept_changes: true,
        availability: 10,
        ..Default::default()
    };
    vec![var("10", "points", 1), var("12", "door", 0), var("13", "round", -10)]
}

fn variable_round_trip(kind: WiredKind, code: i32, ints: &[i32], ids: &[&str]) -> (Vec<i32>, Vec<String>) {
    let all = demo_variables();
    let spec = find(kind, code).unwrap_or_else(|| panic!("{kind:?} {code} is not registered"));
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    let mut d = def(code, ints.to_vec(), "", Specifics::Trigger);
    d.variable_ids = ids.iter().map(|s| s.to_string()).collect();
    element.edit_start(&d, EditContext { variables: Some(&all), ..EditContext::default() }, &mut form);
    (element.int_params(&form), element.variable_ids(&form))
}

#[test]
fn variable_boxes_read_back_their_parameters() {
    let cases: &[(WiredKind, i32, &[i32], &[&str])] = &[
        (WiredKind::Condition, 42, &[1, 5, 0, 0, 25, 1, 0], &["10", "n"]),
        (WiredKind::Condition, 42, &[1, 2, 1, 0, 0, -10, 0], &["10", "13"]),
        (WiredKind::Action, 41, &[1, 3, 0, -1, -4, 1, 0], &["10", "n"]),
        (WiredKind::Action, 41, &[1, 103, 0, 0, 0, 1, 0], &["10", "n"]),
        (WiredKind::Action, 39, &[1, 0, 7, 1, 0, 1, 0], &["10", "n"]),
        (WiredKind::Condition, 43, &[1, 2, 1, 0, 30, 3, 0, 1], &["10", "n"]),
        (WiredKind::Addon, 13, &[3, 1, 0, 1], &["10", "n"]),
        (WiredKind::Selector, 18, &[4, 1, 0, 9, 1, 0], &["10", "n"]),
        (WiredKind::Selector, 17, &[1, 0, 0, 0, 0, 0], &["12", "n"]),
        (WiredKind::Trigger, 22, &[1, 1, 0, 5, -1, 0], &["10"]),
    ];
    for &(kind, code, ints, ids) in cases {
        let (params, variables) = variable_round_trip(kind, code, ints, ids);
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        assert_eq!((params.as_slice(), &variables), (ints, &ids), "{kind:?} {code}");
    }
}

#[test]
fn chest_and_selector_boxes_read_back_their_parameters() {
    let cases: &[(WiredKind, i32, &[i32], &[&str])] = &[
        (WiredKind::Addon, 10, &[7, 0, 1], &["n"]),
        (WiredKind::Addon, 11, &[1, 1, -10], &["13"]),
        (WiredKind::Selector, 19, &[1, 25], &[]),
        (WiredKind::Selector, 19, &[0, 0], &[]),
        (WiredKind::Selector, 14, &[7], &[]),
        (WiredKind::Condition, 45, &[500, 0, 1, 3], &["n"]),
        (WiredKind::Condition, 46, &[1, 1, -10, 2], &["13"]),
        (WiredKind::Action, 45, &[0, 40, 0, 1, 1, 13], &["n"]),
        (WiredKind::Action, 46, &[1, 1, 0, 1, 0, 2], &["n"]),
    ];
    for &(kind, code, ints, ids) in cases {
        let (params, variables) = variable_round_trip(kind, code, ints, ids);
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        let expected = if ids.is_empty() { Vec::new() } else { ids };
        assert_eq!((params.as_slice(), variables), (ints, expected), "{kind:?} {code}");
    }
    let (_, names, _, _) = round_trip(WiredKind::Selector, 11, vec![], "Ana\tBea");
    assert_eq!(names, "Ana\tBea");
}

#[test]
fn addon_and_group_boxes_read_back_their_parameters() {
    let cases: &[(WiredKind, i32, &[i32], &str)] = &[
        (WiredKind::Addon, 0, &[2, 0, 0], ""),
        (WiredKind::Addon, 0, &[-1, 1, 7], ""),
        (WiredKind::Addon, 2001, &[], "ACH_One\nACH_Two"),
        (WiredKind::Addon, 1000, &[], "0=off\n1=on"),
        (WiredKind::Addon, 1003, &[1, 0, 1], ""),
        (WiredKind::Addon, 1004, &[0, 1, 0], ""),
        (WiredKind::Addon, 2003, &[1, 1], ""),
        (WiredKind::Condition, 10, &[], ""),
        (WiredKind::Selector, 15, &[], ""),
    ];
    for &(kind, code, ints, text) in cases {
        let (params, string, _, _) = round_trip(kind, code, ints.to_vec(), text);
        assert_eq!((params.as_slice(), string.as_str()), (ints, text), "{kind:?} {code}");
    }
    let (params, ids) = variable_round_trip(WiredKind::Addon, 22, &[0, 120, 1], &["n"]);
    assert_eq!((params, ids), (vec![0, 120, 1], vec!["n".to_string()]));
}

#[test]
fn group_boxes_list_the_memberships_they_receive() {
    let guild = proto::messages::GroupEntry { group_id: 77, name: "Builders".into(), ..Default::default() };
    let (_, _, mut form, mut element) = round_trip(WiredKind::Condition, 10, vec![], "77");
    assert!(element.wants_guilds());
    assert_eq!(element.string_param(&form), "");
    element.guilds(&mut form, std::slice::from_ref(&guild));
    assert_eq!(element.string_param(&form), "77");
}

#[test]
fn performed_actions_keep_their_sign_and_dance_filters() {
    for (kind, code) in [(WiredKind::Trigger, 16), (WiredKind::Condition, 32), (WiredKind::Selector, 9)] {
        for (ints, text) in [(vec![10], "7"), (vec![11], "dance 3"), (vec![11], ""), (vec![2], "")] {
            let (params, string, _, _) = round_trip(kind, code, ints.clone(), text);
            assert_eq!((params, string.as_str()), (ints, text), "{kind:?} {code}");
        }
    }
}

#[test]
fn time_and_date_filters_read_back_their_ranges() {
    let cases: &[(i32, &[i32])] = &[
        (28, &[0, 1, 1, 0, 0, 15, 15, 8, 17]),
        (28, &[1, 0, 0, 30, 45, 0, 0, 0, 0]),
        (29, &[1, 0, 0b1000001, 5, 5, 0b100000000001, 0, 0]),
        (29, &[0, 1, 0, 1, 1, 0, 2020, 2030]),
    ];
    for &(code, ints) in cases {
        let (params, zone, _, _) = round_trip(WiredKind::Condition, code, ints.to_vec(), "");
        assert_eq!((params.as_slice(), zone.as_str()), (ints, "UTC"), "{code}");
    }
}

#[test]
fn variable_definitions_read_back_their_parameters() {
    let cases: &[(i32, &[i32], &str)] = &[
        (0, &[1, 10], "score"),
        (1, &[11, 0], "lives"),
        (2, &[10], "round"),
        (3, &[1], "temp"),
        (5, &[], "quest_points\tMy quest"),
        (6, &[], "chain\tChain"),
        (8, &[], "daily\t1234"),
        (9, &[-10], "pointer"),
    ];
    for &(code, ints, text) in cases {
        let (params, string, _, _) = round_trip(WiredKind::Variable, code, ints.to_vec(), text);
        assert_eq!((params.as_slice(), string.as_str()), (ints, text), "{code}");
    }
    let (_, string, _, element) = round_trip(WiredKind::Variable, 0, vec![1, 1], "My Score");
    assert_eq!(string, "my_score");
    let Element::Custom(custom) = element else { panic!() };
    assert_eq!(custom.initial_variable_name(&def(0, vec![], "my_score", Specifics::Variable)).as_deref(), Some("my_score"));
}

#[test]
fn lowering_a_stored_user_variable_asks_for_confirmation() {
    let (_, _, mut form, element) = round_trip(WiredKind::Variable, 1, vec![10, 1], "lives");
    assert!(element.confirmation(&form).is_none());
    if let Some(Control::Radio(r)) = form.control_mut(ControlId(2)) {
        r.select(0);
    }
    assert!(element.confirmation(&form).is_some());
}

#[test]
fn movement_and_progress_boxes_read_back_their_parameters() {
    let (params, _, _, _) = round_trip(WiredKind::Action, 33, vec![-3, 7], "");
    assert_eq!(params, vec![-3, 7]);
    let (params, ids) = variable_round_trip(WiredKind::Action, 58, &[1, 0, 25, 0], &["n"]);
    assert_eq!((params, ids), (vec![1, 0, 25, 0], vec!["n".to_string()]));
    let (_, track, _, _) = round_trip(WiredKind::Action, 58, vec![0, 0, 1, 0], "season_1\ttask-2");
    assert_eq!(track, "season_1\ttask-2");
    let mut typed = super::super::controls::TextInput::new(100);
    typed.restrict = Some("a-zA-Z0-9_");
    typed.type_text("task-2");
    assert_eq!(typed.text, "task2");
    let (params, _, _, _) = round_trip(WiredKind::Action, 51, vec![0, 0, 10, 0], "");
    assert_eq!(params, vec![0, 0, 10, 0]);
}

#[test]
fn placeholder_addons_read_back_their_names() {
    let cases: &[(i32, &[i32], &str)] = &[(14, &[0], "winner"), (14, &[1], "players\t, "), (19, &[1], "prizes\t/")];
    for &(code, ints, text) in cases {
        let (params, string, _, _) = round_trip(WiredKind::Addon, code, ints.to_vec(), text);
        assert_eq!((params.as_slice(), string.as_str()), (ints, text), "{code}");
    }
    let (_, string, _, _) = round_trip(WiredKind::Addon, 14, vec![0], "Big Winner");
    assert_eq!(string, "big_winner");
    let (params, ids) = variable_round_trip(WiredKind::Addon, 18, &[1], &["n"]);
    assert_eq!((params, ids), (vec![1], vec!["n".to_string()]));
    let (params, _) = variable_round_trip(WiredKind::Addon, 16, &[1], &["n"]);
    assert_eq!(params, vec![0]);
}

#[test]
fn time_util_keeps_both_subvariable_masks() {
    let mask = (1 << 3) | (1 << 10) | (1 << 21) | (1 << 26);
    let (params, _, _, _) = round_trip(WiredKind::Addon, 1002, vec![mask, 2], "");
    assert_eq!(params, vec![mask, 2]);
}

#[test]
fn variable_placeholder_reads_back_its_settings() {
    let (params, ids) = variable_round_trip(WiredKind::Addon, 15, &[1, 1, 0], &["10"]);
    assert_eq!((params, ids), (vec![1, 1, 0], vec!["10".to_string()]));
    let (params, _) = variable_round_trip(WiredKind::Addon, 15, &[1, -10, 0], &["13"]);
    assert_eq!(params, vec![0, -10, 0]);
}

#[test]
fn message_boxes_read_back_their_text_and_options() {
    let (params, text, _, _) = round_trip(WiredKind::Action, 7, vec![1, 211, 2], "hi [b]all[/b]");
    assert_eq!((params, text.as_str()), (vec![1, 211, 2], "hi [b]all[/b]"));
    let (params, text, _, _) = round_trip(WiredKind::Action, 23, vec![1, -1, 1], "Bob\tline one\nline two");
    assert_eq!((params, text.as_str()), (vec![1, -1, 1], "Bob\tline one\nline two"));
    let (params, text, _, _) = round_trip(WiredKind::Action, 27, vec![1, 0, 0], "Ann\they");
    assert_eq!((params, text.as_str()), (vec![1, 0, 0], "Ann\they"));
    let (params, text, form, _) = round_trip(WiredKind::Action, 63, vec![0], "payload");
    assert_eq!((params, text.as_str()), (vec![0], "payload"));
    assert!(form.blocks.iter().any(|b| form.is_disabled(b)));
}

#[test]
fn transparency_keeps_the_merged_target_and_warns_once_about_everyone() {
    let (params, _, mut form, mut element) = round_trip(WiredKind::Action, 61, vec![0, 100, 1, 2, 1], "");
    assert_eq!(params, vec![0, 100, 1, 2, 1]);
    if let Some(Control::Dropdown(d)) = form.control_mut(ControlId(0)) {
        d.selected = 1;
    }
    let alert = element.changed(&mut form, Some(ControlId(0)));
    assert!(matches!(alert, custom::Request::Alert { .. }));
    assert_eq!(element.changed(&mut form, Some(ControlId(0))), custom::Request::None);
    assert_eq!(element.int_params(&form), vec![1, 100, 1, 2, 1]);
    let (_, _, mut form, mut element) = round_trip(WiredKind::Action, 61, vec![1, 0, 0, 0, 0], "");
    assert_eq!(element.changed(&mut form, Some(ControlId(0))), custom::Request::None);
    assert_eq!(element.int_params(&form), vec![1, 0, 0, 0, 0]);
}

#[test]
fn bot_change_figure_keeps_the_name_and_previews_the_captured_figure() {
    let (params, text, form, _) = round_trip(WiredKind::Action, 26, vec![], "Robot\thd-180-1");
    assert_eq!((params, text.as_str()), (vec![], "Robot\thd-180-1"));
    assert_eq!(form.avatar(ControlId(1)).unwrap().figure, "hd-180-1");
    let (_, _, mut form, mut element) = round_trip(WiredKind::Action, 26, vec![], "Robot\t");
    assert_eq!(form.avatar(ControlId(1)).unwrap().figure, "");
    let Element::Custom(custom) = &mut element else { panic!() };
    assert_eq!(custom.pressed(&mut form, ControlId(2)), custom::Request::CaptureFigure);
    custom.captured(&mut form, custom::Captured::Figure("hd-200-1".into()));
    assert_eq!(element.string_param(&form), "Robot\thd-200-1");
}

const CONTEXT_MENU_INTS: [i32; 50] = [
    1, 1, 2, 1, 5, 0, 10, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0,
    -10, 1, 1, 1, 0, 1, 4, 2,
];

fn context_menu(text: &str) -> (Vec<i32>, Vec<String>, String, Option<String>) {
    let all = demo_variables();
    let spec = find(WiredKind::Addon, 2004).expect("context menu addon");
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    let mut d = def(2004, CONTEXT_MENU_INTS.to_vec(), text, Specifics::Addon);
    d.variable_ids = ["10", "n", "n", "n", "n", "n", "n", "n", "n", "n", "n", "n"].iter().map(|s| s.to_string()).collect();
    element.edit_start(&d, EditContext { variables: Some(&all), ..EditContext::default() }, &mut form);
    (element.int_params(&form), element.variable_ids(&form), element.string_param(&form), element.validate(&form))
}

#[test]
fn context_menu_addon_reads_back_its_conditions_and_restrictions() {
    let (params, ids, text, error) = context_menu("wave_hello\tWave hello");
    assert_eq!(params, CONTEXT_MENU_INTS);
    assert_eq!(ids[0], "10");
    assert_eq!(ids.len(), 12);
    assert_eq!(text, "wave_hello\tWave hello");
    assert_eq!(error, None);
}

#[test]
fn context_menu_conditions_open_without_the_advanced_mode() {
    let spec = find(WiredKind::Addon, 2004).expect("context menu addon");
    let mut form = Form::default();
    let mut element = spec.build(&mut form);
    let d = def(2004, CONTEXT_MENU_INTS.to_vec(), "wave\tWave", Specifics::Addon);
    assert!(!d.advanced_mode);
    element.edit_start(&d, EditContext::default(), &mut form);
    assert!(form.detached.iter().all(|frame| !frame.visible));
    let buttons = (0..form.controls.len()).map(ControlId).filter(|&id| matches!(form.control(id), Some(Control::Button(_))));
    let summary = buttons.collect::<Vec<_>>()[0];
    element.pressed(&mut form, summary);
    assert!(form.detached.iter().any(|frame| frame.visible));
}

#[test]
fn context_menu_addon_rejects_bad_ids_and_texts() {
    assert_eq!(context_menu("bad-id\tWave").3.as_deref(), Some("wiredfurni.error.context_menu.invalid_id"));
    assert_eq!(context_menu("wave\t  ").3.as_deref(), Some("wiredfurni.error.context_menu.invalid_text"));
    assert_eq!(context_menu("\t").3, None);
}

#[test]
fn receive_ui_input_keeps_its_inputs_and_rejects_duplicates() {
    let (_, text, form, element) = round_trip(WiredKind::Trigger, 33, Vec::new(), "keyboard.key_q\twarning.primary");
    assert_eq!(text, "keyboard.key_q\twarning.primary");
    assert_eq!(element.validate(&form), None);
    let (_, _, form, element) = round_trip(WiredKind::Trigger, 33, Vec::new(), "keyboard.key_q\tkeyboard.key_q");
    assert_eq!(element.validate(&form).as_deref(), Some("wired.ui.input.invalid_selection"));
}

#[test]
fn cinematic_fx_reads_back_timed_and_staying_effects() {
    for ints in [vec![5, 2000, 60, 1], vec![1, 0, 50, 0], vec![8, 1500, 0, 0]] {
        let (params, _, _, _) = round_trip(WiredKind::Action, 75, ints.clone(), "");
        assert_eq!(params, ints);
    }
}

#[test]
fn cinematic_speech_reads_back_its_lifetime_and_completion() {
    let ints = [1, 1, 5000, 1, 0, 1000, 0, 0, 5, -10, 1, 9];
    let (params, ids) = variable_round_trip(WiredKind::Action, 80, &ints, &["n", "n"]);
    assert_eq!(params, ints);
    assert_eq!(ids, vec!["n".to_string(), "n".to_string()]);
}

#[test]
fn global_placeholder_and_web_api_addons_read_back() {
    let (params, text, _, _) = round_trip(WiredKind::Addon, 2000, vec![0, 0, 0], "score\t42 points");
    assert_eq!((params, text.as_str()), (vec![0, 0, 0], "score\t42 points"));
    let (params, text, _, _) = round_trip(WiredKind::Addon, 2002, vec![1], "read-key\twrite-key");
    assert_eq!((params, text.as_str()), (vec![1], "read-key\twrite-key"));
    let (params, _, _, _) = round_trip(WiredKind::Addon, 2002, vec![1], "read-key\t");
    assert_eq!(params, vec![0]);
}
