use proto::messages::{Specifics, TextConnector, WiredDefinition, WiredKind, WiredVariable};

use super::codec;
use crate::modules::game_wired::elements::tests::def;
use crate::modules::game_wired::elements::{EditContext, Element, find};
use crate::modules::game_wired::form::{Caption, Control, ControlId, Form};
use crate::modules::game_wired::sources::{CONTEXT, FURNI, GLOBAL, USERS};
use crate::modules::game_wired::varpick::History;

fn variable(id: &str, name: &str, target: i32) -> WiredVariable {
    WiredVariable {
        id: id.into(),
        name: name.into(),
        target,
        has_value: true,
        can_create_and_delete: true,
        can_write_value: true,
        ..WiredVariable::default()
    }
}

fn variables() -> Vec<WiredVariable> {
    let connector = Some(TextConnector { values: vec![(1, "one".into())], fallback: None });
    vec![
        variable("4", "round", GLOBAL),
        WiredVariable { text_connector: connector, ..variable("5", "mood", USERS) },
        variable("6", "captured", CONTEXT),
        WiredVariable { can_write_value: false, ..variable("7", "locked", CONTEXT) },
    ]
}

fn definition(kind: WiredKind, ints: Vec<i32>, text: &str, ids: &[&str]) -> WiredDefinition {
    let (code, specifics) =
        if kind == WiredKind::Trigger { (30, Specifics::Trigger) } else { (64, Specifics::Action { delay_in_pulses: 0 }) };
    let mut d = def(code, ints, text, specifics);
    d.variable_ids = (0..codec::MAX_ROWS).map(|i| ids.get(i).copied().unwrap_or("n").to_string()).collect();
    d
}

fn open(d: &WiredDefinition) -> (Element, Form) {
    let mut form = Form::default();
    let mut element = find(d.kind(), d.code).unwrap().build(&mut form);
    let all = variables();
    element.edit_start(d, EditContext { variables: Some(&all), context_visible: true, ..EditContext::default() }, &mut form);
    (element, form)
}

fn send_ints(rows: &[[i32; 3]]) -> Vec<i32> {
    let mut ints = vec![rows.len() as i32];
    ints.extend((0..codec::MAX_ROWS).flat_map(|i| rows.get(i).copied().unwrap_or([0, 0, 0])));
    ints
}

fn receive_ints(kinds: &[i32]) -> Vec<i32> {
    let mut ints = vec![kinds.len() as i32];
    ints.extend((0..codec::MAX_ROWS).map(|i| kinds.get(i).copied().unwrap_or(0)));
    ints
}

fn assert_round_trip(d: &WiredDefinition) {
    let (mut element, mut form) = open(d);
    assert_eq!(element.form_problem(&form), None);
    element.finalize(&mut form, &mut History::default());
    assert_eq!(element.int_params(&form), d.int_params);
    assert_eq!(element.string_param(&form), d.string_param);
    assert_eq!(element.variable_ids(&form), d.variable_ids);
}

fn nth(form: &Form, matches: impl Fn(&Control) -> bool, n: usize) -> ControlId {
    ControlId(form.controls.iter().enumerate().filter(|(_, c)| matches(c)).nth(n).unwrap().0)
}

fn pick(element: &mut Element, form: &mut Form, id: ControlId, option: i32) {
    form.dropdown_mut(id).unwrap().selected = option;
    element.changed(form, Some(id));
}

#[test]
fn rows_decode_only_when_the_text_matches_their_count() {
    let text = r#"[["a","x"],["b",""]]"#;
    assert_eq!(codec::decode(text, 2), Some(vec![("a".into(), "x".into()), ("b".into(), String::new())]));
    assert_eq!(codec::decode(text, 1), None);
    assert_eq!(codec::decode("", 0), Some(Vec::new()));
    assert_eq!(codec::decode("[]", 0), Some(Vec::new()));
    assert_eq!(codec::decode("", 1), None);
    assert_eq!(codec::decode("[]", -1), None);
    assert_eq!(codec::decode("[]", 13), None);
    assert_eq!(codec::decode(r#"[["a"]]"#, 1), None);
    assert_eq!(codec::decode(r#"[["a","b","c"]]"#, 1), None);
    assert_eq!(codec::decode(r#"[["a",1]]"#, 1), None);
}

#[test]
fn rows_encode_as_compact_json() {
    let rows = [("a".to_string(), "say \"hi\"\n\u{1}".to_string())];
    assert_eq!(codec::encode(&rows), r#"[["a","say \"hi\"\n\u0001"]]"#);
    assert_eq!(codec::encode(&[]), "[]");
}

#[test]
fn keys_are_normalized_and_checked() {
    assert_eq!(codec::normalize_key("  My _Key_ "), "my__key");
    assert_eq!(codec::key_error("__"), Some("wiredfurni.error.link.key_length"));
    assert_eq!(codec::key_error(&"a".repeat(41)), Some("wiredfurni.error.link.key_length"));
    assert_eq!(codec::key_error("a-b"), Some("wiredfurni.error.variables.name_syntax"));
    assert_eq!(codec::key_error("Red Team"), None);
}

#[test]
fn placeholder_names_are_words_and_not_the_reserved_one() {
    assert_eq!(codec::placeholder_error(""), Some("wiredfurni.error.placeholder.name_length"));
    assert_eq!(codec::placeholder_error("a b"), Some("wiredfurni.error.placeholder.name_syntax"));
    assert_eq!(codec::placeholder_error("Trigger_Text"), Some("wiredfurni.error.placeholder.reserved"));
    assert_eq!(codec::placeholder_error("answer"), None);
}

#[test]
fn oversized_configurations_are_rejected() {
    let too_large = Some("wiredfurni.error.link.configuration_too_large");
    assert_eq!(codec::storage_error(&"\u{e9}".repeat(1500), &[1, 2], &[]), None);
    assert_eq!(codec::storage_error(&"\u{e9}".repeat(1501), &[1, 2], &[]), too_large);
    assert_eq!(codec::storage_error("", &[1_000_000_000; 37], &[]), too_large);
    assert_eq!(codec::storage_error("", &[], &vec!["1".repeat(20); 12]), too_large);
}

#[test]
fn sent_rows_round_trip_every_source() {
    let rows = [[0, 25, FURNI], [1, 0, GLOBAL], [2, 0, USERS], [3, 0, FURNI], [2, 0, CONTEXT]];
    let text = r#"[["score",""],["round",""],["mood",""],["note","Hello there"],["empty",""]]"#;
    assert_round_trip(&definition(WiredKind::Action, send_ints(&rows), text, &["n", "4", "5"]));
    assert_round_trip(&definition(WiredKind::Action, send_ints(&[]), "[]", &[]));
}

#[test]
fn received_rows_round_trip_both_destinations() {
    let d = definition(WiredKind::Trigger, receive_ints(&[0, 1]), r#"[["score","answer"],["round",""]]"#, &["n", "6"]);
    assert_round_trip(&d);
}

#[test]
fn malformed_dataframes_open_empty_and_cannot_be_saved() {
    let invalid = Some(Caption::key(codec::INVALID_DATAFRAME));
    let d = definition(WiredKind::Action, vec![1], r#"[["a",""]]"#, &[]);
    let (element, form) = open(&d);
    assert_eq!((element.int_params(&form)[0], element.form_problem(&form)), (0, invalid.clone()));
    let d = definition(WiredKind::Trigger, receive_ints(&[0, 0]), r#"[["a","b"]]"#, &[]);
    let (element, form) = open(&d);
    assert_eq!((element.string_param(&form), element.form_problem(&form)), ("[]".to_string(), invalid));
}

#[test]
fn a_row_error_names_its_row() {
    let d = definition(WiredKind::Trigger, receive_ints(&[0, 1]), r#"[["a","b"],["c",""]]"#, &["n", "7"]);
    let (element, form) = open(&d);
    let problem = element.form_problem(&form).unwrap();
    let text = |key: &str| match key {
        "wiredfurni.params.link.row_error" => Some("Row %number%: %error%".to_string()),
        "wiredfurni.error.link.invalid_capture_variable" => Some("not a capture variable".to_string()),
        _ => None,
    };
    assert_eq!(problem.localized(&text), "Row 2: not a capture variable");
}

#[test]
fn repeated_keys_and_destinations_are_conflicts() {
    let d = definition(WiredKind::Trigger, receive_ints(&[0, 0]), r#"[["Red Team","a"],["red_team","b"]]"#, &[]);
    let (element, form) = open(&d);
    assert_eq!(element.form_problem(&form), Some(Caption::key("wiredfurni.error.variables.name_uniq")));
    let d = definition(WiredKind::Trigger, receive_ints(&[1, 1]), r#"[["a",""],["b",""]]"#, &["6", "6"]);
    let (element, form) = open(&d);
    assert_eq!(element.form_problem(&form), Some(Caption::key("wiredfurni.error.link.destination_conflict")));
}

#[test]
fn the_row_count_shows_and_drops_rows() {
    let d = definition(WiredKind::Action, send_ints(&[[0, 1, FURNI]]), r#"[["a",""]]"#, &[]);
    let (mut element, mut form) = open(&d);
    let inputs = |form: &Form| form.enabled_controls().iter().filter(|id| form.input(**id).is_some()).count();
    assert_eq!(inputs(&form), 1);
    let count = nth(&form, |c| matches!(c, Control::Dropdown(d) if d.options.len() == codec::MAX_ROWS + 1), 0);
    pick(&mut element, &mut form, count, 3);
    assert_eq!((inputs(&form), element.int_params(&form)[0]), (3, 3));
    assert_eq!(element.string_param(&form), r#"[["a",""],["",""],["",""]]"#);
}

#[test]
fn changing_the_source_clears_values_it_cannot_hold() {
    let d = definition(WiredKind::Action, send_ints(&[[1, 0, GLOBAL]]), r#"[["a",""]]"#, &["4"]);
    let (mut element, mut form) = open(&d);
    let kind = nth(&form, |c| matches!(c, Control::Dropdown(d) if d.options.len() == 3), 0);
    pick(&mut element, &mut form, kind, 2);
    assert_eq!(element.int_params(&form)[1..4], [2, 0, GLOBAL]);
    assert_eq!((element.variable_ids(&form)[0].as_str(), element.form_problem(&form)), ("n", None));
    pick(&mut element, &mut form, kind, 0);
    assert_eq!((element.int_params(&form)[1], element.form_problem(&form)), (0, None));
    pick(&mut element, &mut form, kind, 3);
    let message = nth(&form, |c| matches!(c, Control::Input(t) if t.max_chars == codec::MAX_MESSAGE_BYTES), 0);
    form.input_mut(message).unwrap().set(&"\u{e9}".repeat(101));
    let too_long = Caption::Params { key: "wiredfurni.error.too_much_text".into(), params: vec![("limit", "200".into())] };
    let Some(Caption::Filled { params, .. }) = element.form_problem(&form) else { panic!("the message is too long") };
    assert_eq!(params[1], ("error", too_long));
}
