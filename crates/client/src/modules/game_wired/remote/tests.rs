use proto::messages::{FURNI_SOURCE_FURNI_PICKS_1, Specifics, UpdateExtra, WiredKind};

use super::super::editor::Setup;
use super::super::elements::{self, tests::def};
use super::*;
use crate::scene::area_selection::Area;
use crate::wired::setup::{Field, FieldChange, FieldValue};

fn specifics(kind: WiredKind) -> Specifics {
    match kind {
        WiredKind::Trigger => Specifics::Trigger,
        WiredKind::Action => Specifics::Action { delay_in_pulses: 0 },
        WiredKind::Condition => {
            Specifics::Condition { quantifier_code: 0, quantifier_type: proto::messages::QuantifierType::Furni, invert: false }
        }
        WiredKind::Addon => Specifics::Addon,
        WiredKind::Selector => Specifics::Selector { filter: false, invert: false },
        WiredKind::Variable => Specifics::Variable,
    }
}

fn opened(kind: WiredKind, code: i32) -> Option<Editor> {
    let mut def = def(code, Vec::new(), "", specifics(kind));
    def.furni_limit = 5;
    def.advanced_mode = true;
    def.input_sources.allowed_furni = vec![vec![FURNI_SOURCE_FURNI_PICKS_1, 0]];
    def.input_sources.default_furni = vec![FURNI_SOURCE_FURNI_PICKS_1];
    def.furni_sources = vec![FURNI_SOURCE_FURNI_PICKS_1];
    (def.input_sources.allowed_users, def.input_sources.default_users, def.user_sources) = (vec![vec![0, 1]; 3], vec![0; 3], vec![0; 3]);
    let mut editor = Editor::open(def, "Box".into(), true, Setup::default())?;
    expand_all(&mut editor.form);
    Some(editor)
}

fn read(editor: &Editor) -> Vec<Field> {
    fields::read(editor, &|_| None)
}

fn another(value: &FieldValue) -> Option<FieldChange> {
    Some(match value {
        FieldValue::Choice { options, chosen } => FieldChange::Choose(chosen.map_or(0, |chosen| (chosen + 1) % options.len())),
        FieldValue::Marks { options } => FieldChange::Mark(0, !options.first()?.1),
        FieldValue::Number { most, .. } => FieldChange::Write(most.clone()),
        FieldValue::Text { .. } => FieldChange::Write("hello".into()),
        FieldValue::NumberOrVariable { .. } => FieldChange::Write("1".into()),
        FieldValue::Area(_) => FieldChange::Area(Some(Area { x: 2, y: 3, width: 4, length: 1 })),
        FieldValue::Tiles { .. } => FieldChange::Tiles(vec![(0, 1), (-10, 10)]),
        FieldValue::Variable { .. } => return None,
    })
}

#[test]
fn the_fields_of_every_box_are_read_and_changed_without_its_window() {
    let (mut boxes, mut changed) = (0, 0);
    for spec in elements::all() {
        let Some(editor) = opened(spec.kind, spec.code) else { continue };
        boxes += 1;
        for field in read(&editor) {
            let Some(change) = another(&field.value) else { continue };
            let mut editor = opened(spec.kind, spec.code).expect("it opened before");
            if fields::change(&mut editor, field.number, &change).is_ok() {
                changed += 1;
                read(&editor);
            }
        }
    }
    assert!(boxes > 150 && changed > 300, "{boxes} boxes, {changed} changes");
}

#[test]
fn an_effect_gets_its_furni_and_its_delay() {
    let mut editor = opened(WiredKind::Action, 0).expect("it opens");
    let delay = read(&editor).into_iter().find(|field| matches!(&field.value, FieldValue::Number { most, .. } if most == "60"));
    let delay = delay.expect("an effect waits").number;
    let change = |seconds: &str, picked: &[i32]| SetupChange {
        picked: Some(picked.to_vec()),
        fields: vec![(delay, FieldChange::Write(seconds.into()))],
        ..SetupChange::default()
    };
    apply(&mut editor, &change("1.5", &[7, 8])).expect("it takes them");
    let update = editor.update().expect("it can be saved");
    assert_eq!((update.stuff_ids, update.extra), (vec![7, 8], UpdateExtra::Delay(3)));
    apply(&mut editor, &change("0.25", &[7])).expect("a part of a second");
    assert_eq!(editor.update().expect("it can be saved").extra, UpdateExtra::Delay(-250));
    assert!(apply(&mut editor, &change("1", &[1, 2, 3, 4, 5, 6])).is_err_and(|why| why.contains("5 furni at most")));
    assert!(fields::change(&mut editor, 999, &FieldChange::Choose(0)).is_err());
}

#[test]
fn the_changes_asked_for_while_it_arrives_are_saved_together() {
    let first = SetupChange { picked: Some(vec![1]), fields: vec![(1, FieldChange::Choose(0))], ..SetupChange::default() };
    let next = SetupChange { picked: Some(vec![2]), fields: vec![(2, FieldChange::Choose(1))], ..SetupChange::default() };
    let both = merged(first, next);
    assert_eq!((both.picked, both.fields.len()), (Some(vec![2]), 2));
}

fn lost(editor: &Editor, change: &SetupChange) -> Option<Vec<String>> {
    Some(not_kept(editor, &editor.update().ok()?, change, Setup::default()))
}

#[test]
fn a_change_is_the_same_after_it_is_saved_and_opened_again() {
    let (mut kept, mut told) = (0, 0);
    for spec in elements::all() {
        let Some(first) = opened(spec.kind, spec.code) else { continue };
        for field in read(&first) {
            let Some(change) = another(&field.value) else { continue };
            let mut editor = opened(spec.kind, spec.code).expect("it opened before");
            let change = SetupChange { fields: vec![(field.number, change)], ..SetupChange::default() };
            if apply(&mut editor, &change).is_err() {
                told += 1;
                continue;
            }
            match lost(&editor, &change) {
                Some(lost) if lost.is_empty() => kept += 1,
                _ => told += 1,
            }
        }
    }
    assert!(kept > 1250 && told < 90, "{kept} are kept and {told} say why not");
}

#[test]
fn a_selector_gets_its_area_and_its_tiles() {
    let selectors = || elements::all().filter(|spec| spec.kind == WiredKind::Selector);
    let (mut areas, mut tiles) = (0, 0);
    for spec in selectors() {
        let Some(mut editor) = opened(spec.kind, spec.code) else { continue };
        for field in read(&editor) {
            let change = match field.value {
                FieldValue::Area(None) => FieldChange::Area(Some(Area { x: 2, y: 3, width: 4, length: 1 })),
                FieldValue::Tiles { reach, .. } => FieldChange::Tiles(vec![(-reach, 0), (0, 1)]),
                _ => continue,
            };
            let change = SetupChange { fields: vec![(field.number, change)], ..SetupChange::default() };
            apply(&mut editor, &change).expect("it takes it");
            assert_eq!(lost(&editor, &change), Some(Vec::new()), "{} {}", spec.code, field.title);
            let is_area = matches!(change.fields[0].1, FieldChange::Area(_));
            if is_area {
                areas += 1;
                assert_eq!(editor.update().expect("it can be saved").int_params, [2, 3, 4, 1]);
            } else {
                tiles += 1;
                assert!(fields::change(&mut editor, field.number, &FieldChange::Tiles(vec![(11, 0)])).is_err());
            }
        }
    }
    assert_eq!((areas, tiles), (2, 2));
}

#[test]
fn what_the_window_would_ask_is_told_and_does_not_stop_it() {
    let mut editor = opened(WiredKind::Action, 30).expect("it opens");
    let options = read(&editor).into_iter().find(|field| matches!(field.value, FieldValue::Marks { .. })).expect("its options").number;
    let change = SetupChange { fields: vec![(options, FieldChange::Mark(0, true))], ..SetupChange::default() };
    let warnings = apply(&mut editor, &change).expect("it takes it");
    assert!(warnings.len() == 1 && warnings[0].contains("signal_warning"), "{warnings:?}");
    assert_eq!(editor.update().expect("it can be saved").int_params, [1, 0]);
}
