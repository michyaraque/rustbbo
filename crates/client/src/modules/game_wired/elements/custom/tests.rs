use proto::messages::{ContextMenuEntry, Specifics, WiredKind};

use super::super::super::form::{Control, ControlId, Form};
use super::super::tests::def;
use super::super::{EditContext, Element, find};
use super::Request;

fn open(kind: WiredKind, code: i32, d: &proto::messages::WiredDefinition) -> (Element, Form) {
    let mut form = Form::default();
    let mut element = find(kind, code).unwrap().build(&mut form);
    element.edit_start(d, EditContext::default(), &mut form);
    (element, form)
}

fn dropdown_ids(form: &Form) -> Vec<i32> {
    form.controls.iter().find_map(|c| if let Control::Dropdown(d) = c { Some(d.options.iter().map(|o| o.id).collect()) } else { None }).unwrap()
}

#[test]
fn effect_selection_offers_the_fx_furniture_after_no_effect() {
    let mut d = def(83, vec![0, 1], "", Specifics::Action { delay_in_pulses: 0 });
    d.context.effect_ids = vec![0, 12, 40];
    let (element, form) = open(WiredKind::Action, 83, &d);
    assert_eq!(dropdown_ids(&form), vec![0, -1, 12, 40]);
    assert_eq!(element.int_params(&form), vec![0, 1]);
    d.int_params = vec![12, 0];
    let (element, form) = open(WiredKind::Condition, 52, &{
        let mut c = d.clone();
        c.specifics = Specifics::Condition { quantifier_code: 0, quantifier_type: proto::messages::QuantifierType::None, invert: false };
        c.code = 52;
        c
    });
    assert_eq!(element.int_params(&form), vec![12, 0]);
}

#[test]
fn group_offer_prompts_for_a_group_unless_the_saved_one_is_owned() {
    let mut d = def(66, vec![7, 1], "", Specifics::Action { delay_in_pulses: 0 });
    d.context.groups = Some(vec![(3, "Builders".into()), (5, "Racers".into())]);
    let (element, form) = open(WiredKind::Action, 66, &d);
    assert_eq!(dropdown_ids(&form), vec![0, 3, 5]);
    assert_eq!(element.int_params(&form), vec![0, 1]);
    d.int_params = vec![5];
    let (element, form) = open(WiredKind::Action, 65, &d);
    assert_eq!(dropdown_ids(&form), vec![3, 5]);
    assert_eq!(element.int_params(&form), vec![5]);
    d.context.groups = Some(Vec::new());
    let (_, form) = open(WiredKind::Action, 65, &d);
    assert_eq!(dropdown_ids(&form), vec![0]);
}

#[test]
fn context_menu_trigger_lists_the_menus_of_its_source_and_keeps_the_name() {
    let mut d = def(35, vec![1], "Wave", Specifics::Trigger);
    d.context.context_menus = Some(vec![
        ContextMenuEntry { id: 4, name: "Wave".into(), for_users: true },
        ContextMenuEntry { id: 6, name: "Open".into(), for_users: false },
    ]);
    let (mut element, mut form) = open(WiredKind::Trigger, 35, &d);
    assert_eq!(dropdown_ids(&form), vec![-1, 4]);
    assert_eq!((element.int_params(&form), element.string_param(&form)), (vec![1], "Wave".to_string()));
    let sources = ControlId(0);
    if let Some(Control::SourceType(t)) = form.control_mut(sources) {
        t.select(0);
    }
    element.changed(&mut form, Some(sources));
    assert_eq!(dropdown_ids(&form), vec![-1, 6]);
    assert_eq!((element.int_params(&form), element.string_param(&form)), (vec![0], String::new()));
}

fn action(code: i32, ints: Vec<i32>) -> proto::messages::WiredDefinition {
    def(code, ints, "", Specifics::Action { delay_in_pulses: 0 })
}

#[test]
fn start_cinematic_maps_each_permission_to_its_reference_param() {
    let ints = vec![1, 1, 0, 150, 900, 1, 0, 1, 0, 1];
    let (element, form) = open(WiredKind::Action, 76, &action(76, ints.clone()));
    assert_eq!(element.int_params(&form), ints);
    let (element, form) = open(WiredKind::Action, 76, &action(76, vec![0, 1, 0, 200, 800, 0, 0, 0, 0, 0]));
    assert_eq!(element.int_params(&form)[1], 0);
}

#[test]
fn darkness_round_trips_and_disables_the_light_when_removing() {
    let ints = vec![1, 0, 60, 0, 0, 5, 0, 2, 1, 1, 1];
    let (element, form) = open(WiredKind::Action, 79, &action(79, ints.clone()));
    assert_eq!(element.int_params(&form), ints);
    let disabled = form.blocks.iter().filter(|b| form.is_disabled(b)).count();
    assert_eq!(disabled, 3);
}

#[test]
fn cinematic_move_replaces_an_instant_easing_with_linear() {
    let (element, form) = open(WiredKind::Action, 72, &action(72, vec![50, 0, 1]));
    assert_eq!(element.int_params(&form), vec![100, 1, 1]);
}

fn open_with(kind: WiredKind, code: i32, d: &proto::messages::WiredDefinition, context: EditContext) -> (Element, Form) {
    let mut form = Form::default();
    let mut element = find(kind, code).unwrap().build(&mut form);
    element.edit_start(d, context, &mut form);
    (element, form)
}

#[test]
fn speech_visibility_saves_the_palette_index_and_warns_without_the_trigger() {
    let mut d = action(82, vec![3]);
    let (element, form) = open(WiredKind::Action, 82, &d);
    assert_eq!(element.int_params(&form), vec![3]);
    assert!(!form.is_hidden(&form.blocks[0]));
    d.context.speech_visibility = Some(true);
    let (element, form) = open(WiredKind::Action, 82, &{
        d.int_params = vec![42];
        d.clone()
    });
    assert_eq!(element.int_params(&form), vec![0]);
    assert!(form.is_hidden(&form.blocks[0]));
    assert!(!find(WiredKind::Action, 82).unwrap().allow_delaying());
}

#[test]
fn furni_highlight_round_trips_each_type_with_its_reference_strengths() {
    let levels = EditContext { darken_levels: "0,10,20,30,40,50,60,70,80,90,100", ..EditContext::default() };
    let tint = vec![0, 3, 50, 16734774, 0, 1, 0];
    let (element, form) = open_with(WiredKind::Action, 62, &action(62, tint.clone()), levels);
    assert_eq!(element.int_params(&form), tint);
    let (element, form) = open_with(WiredKind::Action, 62, &action(62, vec![1, 4, 38, 0, 0, 0, 1]), levels);
    assert_eq!(element.int_params(&form), vec![1, 4, 38, 16_777_215, 1, 0, 1]);
    let (element, form) = open_with(WiredKind::Action, 62, &action(62, vec![0, 2, 33, 0, 0, 0, 0]), levels);
    assert_eq!(element.int_params(&form)[1..3], [2, 30]);
    let no_levels = EditContext { darken_levels: "0", ..EditContext::default() };
    let (element, form) = open_with(WiredKind::Action, 62, &action(62, vec![0, 2, 33, 0, 0, 0, 0]), no_levels);
    assert_eq!(element.int_params(&form), vec![0, 0, 0, 16_777_215, 0, 0, 0]);
}

fn control_where(form: &Form, matches: impl Fn(&Control) -> bool) -> ControlId {
    ControlId(form.controls.iter().position(matches).unwrap())
}

#[test]
fn play_trax_sound_round_trips_and_only_saves_a_variable_when_it_uses_one() {
    let mut d = action(85, vec![12, 0, 7, -10, 1, 1]);
    d.variable_ids = vec!["10".into()];
    let (element, form) = open(WiredKind::Action, 85, &d);
    assert_eq!(element.int_params(&form), d.int_params);
    assert_eq!(element.variable_ids(&form), vec![crate::modules::game_wired::variables::NO_VARIABLE_ID.to_string()]);
}

#[test]
fn a_previewed_sample_becomes_the_literal_and_returns_to_the_configured_pack() {
    let (mut element, mut form) = open(WiredKind::Action, 85, &action(85, vec![80, 0, 1, 0, 1, 0]));
    let pad = control_where(&form, |c| matches!(c, Control::Samples(_)));
    let use_sample = ControlId(pad.0 + 1);
    assert!(!form.enabled_controls().contains(&use_sample));
    if let Some(Control::Samples(p)) = form.control_mut(pad) {
        p.selected = 3;
    }
    assert_eq!(element.changed(&mut form, Some(pad)), Request::PreviewSample(739));
    assert!(form.enabled_controls().contains(&use_sample));
    element.pressed(&mut form, use_sample);
    assert_eq!(element.int_params(&form), vec![80, 0, 3, 0, 0, 0]);
}

#[test]
fn picking_a_pack_closes_the_picker_and_clears_the_preview() {
    let (mut element, mut form) = open(WiredKind::Action, 85, &action(85, vec![80, 0, 1, 0, 0, 0]));
    let icon = control_where(&form, |c| matches!(c, Control::PackIcon(_)));
    let grid = control_where(&form, |c| matches!(c, Control::Packs(_)));
    element.pressed(&mut form, ControlId(icon.0 + 1));
    assert!(form.detached[0].visible);
    if let Some(Control::Packs(g)) = form.control_mut(grid) {
        g.picked = Some(5);
    }
    assert_eq!(element.changed(&mut form, Some(grid)), Request::StopSamplePreview);
    assert!(!form.detached[0].visible);
    assert!(matches!(form.control(icon), Some(Control::PackIcon(5))));
    assert_eq!(element.int_params(&form)[0], 5);
}
