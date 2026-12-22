use proto::messages::{Specifics, WiredKind, WiredVariable};

use super::super::super::tests::def;
use super::super::super::{EditContext, Element, find};
use super::*;
use crate::modules::game_wired::variables::TYPE_CUSTOM;

const ACTION: Specifics = Specifics::Action { delay_in_pulses: 0 };
const PLACE_FURNI: i32 = 55;

fn variables() -> Vec<WiredVariable> {
    let var = |id: &str, target: i32, has_value: bool| WiredVariable {
        id: id.into(),
        name: format!("v{id}"),
        variable_type: TYPE_CUSTOM,
        target,
        has_value,
        can_create_and_delete: true,
        ..WiredVariable::default()
    };
    vec![var("10", sources::FURNI, true), var("11", sources::FURNI, false), var("12", sources::USERS, true)]
}

fn open(ints: &[i32], ids: &[&str]) -> (Element, Form) {
    let mut form = Form::default();
    let mut element = find(WiredKind::Action, PLACE_FURNI).unwrap().build(&mut form);
    let mut d = def(PLACE_FURNI, ints.to_vec(), "", ACTION);
    d.variable_ids = ids.iter().map(|s| s.to_string()).collect();
    let all = variables();
    element.edit_start(&d, EditContext { variables: Some(&all), ..EditContext::default() }, &mut form);
    (element, form)
}

fn read(ints: &[i32], ids: &[&str]) -> (Vec<i32>, Vec<String>) {
    let (element, form) = open(ints, ids);
    (element.int_params(&form), element.variable_ids(&form))
}

fn kept(ints: &[i32], ids: &[&str]) {
    let (read_ints, read_ids) = read(ints, ids);
    assert_eq!((read_ints.as_slice(), read_ids), (ints, ids.iter().map(|s| s.to_string()).collect::<Vec<_>>()));
}

#[test]
fn every_option_reads_back_as_it_was_saved() {
    kept(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &["n", "n"]);
    kept(&[1, 1, 2, -5, 0, 1200, 0, 0, 0, 0], &["n", "n"]);
    kept(&[0, 1, 1, 0, 7, -30, 1, 0, 25, 1], &["10", "n"]);
    kept(&[1, 0, 2, 3, 4, 5, 1, 1, 0, 1], &["10", "12"]);
}

#[test]
fn a_variable_without_value_only_places_the_variable() {
    let (ints, ids) = read(&[0, 0, 0, 0, 0, 0, 1, 1, 9, 1], &["11", "12"]);
    assert_eq!((ints, ids), (vec![0, 0, 0, 0, 0, 0, 1, 0, 0, 1], vec!["11".to_string(), "n".to_string()]));
}

#[test]
fn unchecked_options_are_sent_empty() {
    let (mut element, mut form) = open(&[0, 0, 0, 4, 5, 6, 1, 0, 25, 0], &["10", "n"]);
    let Element::Custom(custom) = &element else { panic!("custom element") };
    let super::super::Custom::PlaceFurni(place) = custom.as_ref().clone() else { panic!("place furni") };
    assert!(form.enabled_controls().iter().all(|id| *id != place.value), "the section starts collapsed");
    set_checked(&mut form, place.offsets, 1, false);
    set_checked(&mut form, place.spawn, SPAWN_WITH_VARIABLE, false);
    element.changed(&mut form, Some(place.spawn));
    assert_eq!(element.int_params(&form), vec![0, 0, 0, 4, 0, 6, 0, 0, 0, 0]);
    assert_eq!(element.variable_ids(&form), vec!["n", "n"]);
}

#[test]
fn only_furni_variables_that_can_be_created_are_offered() {
    let [value, plain, user] = &variables()[..] else { panic!("three variables") };
    assert!(PickFilter::Spawnable.accepts(value) && PickFilter::Spawnable.accepts(plain));
    assert!(!PickFilter::Spawnable.accepts(user));
    let fixed = WiredVariable { can_create_and_delete: false, ..value.clone() };
    let reference = WiredVariable { variable_type: TYPE_CUSTOM + 1, ..value.clone() };
    assert!(!PickFilter::Spawnable.accepts(&fixed) && !PickFilter::Spawnable.accepts(&reference));
}
