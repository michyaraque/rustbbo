use proto::messages::{
    InputSources, QuantifierType, Specifics, UpdateExtra, WiredDefinition, WiredKind, WiredUpdate, WiredVariable, parse_wired_update,
};
use proto::wire::{Reader, Writer};

use super::super::editor::{Editor, Setup};
use super::super::elements::{self, custom};
use super::super::form::{Control, ControlId, Form};
use super::super::input_sources::{PickSlot, SourceBase};
use super::super::sources::{CONTEXT, FURNI, GLOBAL, USERS};
use super::*;

const ALLOWED: [i32; 3] = [0, 200, 201];

fn def(code: i32, ints: &[i32], specifics: Specifics, counts: (usize, usize)) -> WiredDefinition {
    let mut def = elements::test_definition(code, ints.to_vec(), "", specifics);
    def.advanced_mode = true;
    def.input_sources = InputSources {
        allowed_furni: vec![ALLOWED.to_vec(); counts.0],
        allowed_users: vec![ALLOWED.to_vec(); counts.1],
        default_furni: vec![0; counts.0],
        default_users: vec![0; counts.1],
    };
    def.furni_sources = (0..counts.0).map(|i| ALLOWED[i % 3]).collect();
    def.user_sources = (0..counts.1).map(|i| ALLOWED[(i + 1) % 3]).collect();
    def
}

fn action() -> Specifics {
    Specifics::Action { delay_in_pulses: 0 }
}

fn condition() -> Specifics {
    Specifics::Condition { quantifier_code: 0, quantifier_type: QuantifierType::None, invert: false }
}

fn open(def: WiredDefinition) -> Editor {
    let named =
        |id: &str, target| WiredVariable { id: id.into(), name: format!("v{id}"), target, has_value: true, ..WiredVariable::default() };
    let variables = vec![named("7", FURNI), named("8", USERS), named("9", GLOBAL)];
    let setup = Setup { variables: Some(variables), context_visible: true, can_write: true, ..Setup::default() };
    Editor::open(def, "box".into(), true, setup).unwrap()
}

fn source(form: &Form, base: SourceBase, id: usize) -> ControlId {
    let found = form.controls.iter().position(|c| matches!(c, Control::Source(s) if s.base == base && s.id == id));
    ControlId(found.unwrap_or_else(|| panic!("no {base:?} source {id}")))
}

fn retype(editor: &mut Editor, id: usize, target: i32) {
    let selector = editor.form.source(source(&editor.form, SourceBase::Merged, id)).and_then(|s| s.selector).unwrap();
    assert!(editor.form.source_types_mut(selector).unwrap().select(target));
    editor.retype_source(selector);
    editor.refresh_sources();
}

fn sent(editor: &Editor, kind: WiredKind) -> WiredUpdate {
    let update = editor.update().unwrap();
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    update.write(&mut w);
    w.finish();
    assert_eq!(parse_wired_update(&mut Reader::new(&out[6..]), kind).unwrap(), update);
    update
}

fn expanded(editor: &Editor) -> bool {
    editor.advanced().expand.is_some_and(|id| editor.form.expanded(id))
}

#[test]
fn every_merged_source_is_reachable_once() {
    let specs = elements::all().filter(|s| !Advanced::of(s.kind, s.code).merged.is_empty());
    let mut checked = 0;
    for spec in specs {
        let mut form = Form::default();
        spec.build(&mut form);
        for merged in Advanced::of(spec.kind, spec.code).merged {
            let claims = form.controls.iter().filter(|c| match c {
                Control::Value(v) => v.source.as_ref().is_some_and(|s| s.is_pair(merged.furni, merged.users)),
                Control::Source(s) => s.source.is_pair(merged.furni, merged.users),
                _ => false,
            });
            let claims = claims.count();
            assert!(claims <= 1 && (claims == 0 || merged.picker == TypePicker::Own), "{:?} {}", spec.kind, spec.code);
        }
        checked += 1;
    }
    assert!(checked > 30);
}

#[test]
fn every_value_field_claims_a_listed_source() {
    for spec in elements::all() {
        let mut form = Form::default();
        spec.build(&mut form);
        let merged = Advanced::of(spec.kind, spec.code).merged;
        for control in &form.controls {
            if let Control::Value(v) = control {
                let listed = v.source.as_ref().is_none_or(|s| merged.iter().any(|m| s.is_pair(m.furni, m.users)));
                assert!(listed, "{:?} {}", spec.kind, spec.code);
            }
        }
    }
}

#[test]
fn stored_sources_survive_a_save_in_every_family() {
    let cases: [(WiredKind, i32, &[i32], Specifics); 8] = [
        (WiredKind::Trigger, 1, &[], Specifics::Trigger),
        (WiredKind::Action, 57, &[1, 3, -2], action()),
        (WiredKind::Action, 73, &[1], action()),
        (WiredKind::Condition, 38, &[0, 4, 2], condition()),
        (WiredKind::Addon, 7, &[1, 0, 0, 1], Specifics::Addon),
        (WiredKind::Selector, 0, &[1], Specifics::Selector { filter: true, invert: false }),
        (WiredKind::Selector, 5, &[], Specifics::Selector { filter: false, invert: false }),
        (WiredKind::Variable, 3, &[], Specifics::Variable),
    ];
    for (kind, code, ints, specifics) in cases {
        let stored = def(code, ints, specifics, (3, 3));
        let update = sent(&open(stored.clone()), kind);
        assert_eq!((update.furni_sources, update.user_sources), (stored.furni_sources, stored.user_sources), "{kind:?} {code}");
        if !ints.is_empty() {
            assert_eq!(update.int_params, ints, "{kind:?} {code}");
        }
    }
}

#[test]
fn arrows_change_the_source_of_their_own_section() {
    for (kind, code, specifics) in [
        (WiredKind::Trigger, 1, Specifics::Trigger),
        (WiredKind::Action, 16, action()),
        (WiredKind::Condition, 8, condition()),
        (WiredKind::Addon, 7, Specifics::Addon),
        (WiredKind::Selector, 1, Specifics::Selector { filter: false, invert: false }),
        (WiredKind::Variable, 0, Specifics::Variable),
    ] {
        let mut editor = open(def(code, &[], specifics, (2, 2)));
        let (furni, users) = (source(&editor.form, SourceBase::Furni, 1), source(&editor.form, SourceBase::Users, 0));
        editor.step_source(furni, true);
        editor.step_source(users, false);
        let update = sent(&editor, kind);
        assert_eq!((update.furni_sources, update.user_sources), (vec![0, 201], vec![0, 201]), "{kind:?} {code}");
    }
}

type RetypeCase = (WiredKind, i32, usize, &'static [i32], Specifics, (usize, usize));

#[test]
fn the_header_selector_moves_the_element_to_the_other_target_and_back() {
    let cases: [RetypeCase; 5] = [
        (WiredKind::Action, 57, 0, &[1, 0, 0], action(), (1, 0)),
        (WiredKind::Action, 73, 0, &[1], action(), (0, 1)),
        (WiredKind::Action, 62, 6, &[0, 0, 1, 0, 0, 0, 1], action(), (0, 1)),
        (WiredKind::Condition, 38, 0, &[1, 5, 0], condition(), (0, 0)),
        (WiredKind::Selector, 6, 0, &[1, 0, 0], Specifics::Selector { filter: false, invert: false }, (0, 0)),
    ];
    for (kind, code, param, ints, specifics, (furni, users)) in cases {
        let mut editor = open(def(code, ints, specifics, (2, 2)));
        assert!(expanded(&editor));
        let before = sent(&editor, kind);
        retype(&mut editor, 0, FURNI);
        let update = sent(&editor, kind);
        assert_eq!((update.int_params[param], update.furni_sources[furni]), (0, 0), "{kind:?} {code}");
        editor.step_source(source(&editor.form, SourceBase::Merged, 0), true);
        assert_eq!(sent(&editor, kind).furni_sources[furni], 200, "{kind:?} {code}");
        retype(&mut editor, 0, USERS);
        let update = sent(&editor, kind);
        assert_eq!((update.int_params[param], update.user_sources[users]), (1, before.user_sources[users]), "{kind:?} {code}");
        retype(&mut editor, 0, FURNI);
        assert_eq!(sent(&editor, kind).furni_sources[furni], 200, "{kind:?} {code}");
    }
}

#[test]
fn a_section_that_picks_its_own_target_drives_its_arrows() {
    let mut stored = def(40, &[USERS], condition(), (1, 1));
    stored.variable_ids = vec!["8".into()];
    let mut editor = open(stored);
    let merged = source(&editor.form, SourceBase::Merged, 0);
    assert!(editor.form.source(merged).is_some_and(|s| s.selector.is_none()));
    editor.step_source(merged, true);
    assert_eq!(sent(&editor, WiredKind::Condition).user_sources, vec![201]);
    let own = editor.form.controls.iter().position(|c| matches!(c, Control::SourceType(t) if t.options.contains(&CONTEXT))).unwrap();
    let own = ControlId(own);
    assert!(editor.form.source_types_mut(own).unwrap().select(CONTEXT));
    editor.element.changed(&mut editor.form, Some(own));
    editor.refresh_sources();
    let view = editor.form.source(merged).and_then(|s| s.source.view.clone()).unwrap();
    assert!(view.fixed);
    assert_eq!(sent(&editor, WiredKind::Condition).int_params, vec![CONTEXT]);
}

#[test]
fn sections_open_only_for_choices_other_than_the_defaults() {
    let mut plain = def(1, &[], Specifics::Trigger, (1, 0));
    assert!(!expanded(&open(plain.clone())));
    plain.furni_sources = vec![200];
    assert!(expanded(&open(plain.clone())));
    plain.advanced_mode = false;
    assert!(open(plain).advanced().expand.is_none());
}

#[test]
fn conditions_keep_and_change_their_quantifier() {
    let mut stored = def(8, &[], Specifics::Condition { quantifier_code: 1, quantifier_type: QuantifierType::Furni, invert: true }, (2, 0));
    let mut editor = open(stored.clone());
    assert!(expanded(&editor));
    assert_eq!(sent(&editor, WiredKind::Condition).extra, UpdateExtra::Quantifier(1));
    let id = editor.advanced().quantifier.unwrap();
    assert_eq!(editor.form.radio(id).unwrap().items[1].caption, Caption::params("quantifier.furni.neg.1"));
    editor.form.radio_mut(id).unwrap().select(0);
    assert_eq!(sent(&editor, WiredKind::Condition).extra, UpdateExtra::Quantifier(0));
    stored.advanced_mode = false;
    assert_eq!(sent(&open(stored), WiredKind::Condition).extra, UpdateExtra::Quantifier(0));
}

#[test]
fn the_buttons_of_two_furni_lists_choose_which_one_a_click_fills() {
    let mut stored = def(16, &[], action(), (2, 0));
    stored.input_sources.allowed_furni = vec![vec![100, 0], vec![101, 0]];
    stored.input_sources.default_furni = vec![100, 101];
    stored.furni_sources = vec![100, 101];
    let mut editor = open(stored);
    assert!(editor.stuff_selected(4));
    let second = source(&editor.form, SourceBase::Furni, 1);
    pick(&mut editor.form, second);
    assert_eq!(editor.form.picks.active, PickSlot::Second);
    assert!(editor.stuff_selected(5));
    let update = sent(&editor, WiredKind::Action);
    assert_eq!((update.stuff_ids, update.stuff_ids2), (vec![4], vec![5]));
}

#[test]
fn unused_sources_cannot_be_stepped() {
    let mut editor = open(def(48, &[1], action(), (1, 1)));
    let furni = source(&editor.form, SourceBase::Furni, 0);
    editor.step_source(furni, true);
    assert_eq!(sent(&editor, WiredKind::Action).furni_sources, vec![0]);
}

#[test]
fn context_menu_conditions_offer_the_sources_of_their_menu() {
    let mut ints = vec![0; 1 + 12 / 2 * 7 + 6];
    ints[0] = USERS;
    let mut stored = def(2004, &ints, Specifics::Addon, (12, 12));
    stored.furni_sources = vec![0; 12];
    stored.user_sources = vec![0; 12];
    stored.variable_ids = vec!["n".into(); 12];
    let mut editor = open(stored);
    let first = source(&editor.form, SourceBase::Merged, 0);
    assert!(editor.form.source(first).is_some_and(|s| s.disabled));
    let header = editor.element.header_sources().unwrap();
    assert!(editor.form.enabled_controls().contains(&header), "the buttons beside the title can be clicked");
    assert_eq!(editor.def.input_sources.allowed_users, vec![vec![0, 11]; 12]);
    assert!(editor.form.source_types_mut(header).unwrap().select(FURNI));
    assert_eq!(editor.element.changed(&mut editor.form, Some(header)), custom::Request::None);
    editor.refresh_sources();
    assert_eq!(editor.def.input_sources.allowed_users, vec![vec![0]; 12]);
    assert_eq!(sent(&editor, WiredKind::Addon).user_sources, vec![0; 12]);
}
