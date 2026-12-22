use super::super::codec::USERNAME;
use super::super::config::OPERAND_LITERAL;
use super::*;
use crate::modules::game_wired::form::Control;
use crate::modules::game_wired::variables::{TARGET_GLOBAL, TARGET_USER};
use proto::messages::{LeaderboardChoice, WiredContext};

fn context() -> LeaderboardContext {
    let choice = |id: &str, name: &str| LeaderboardChoice {
        variable_id: id.into(),
        technical_name: name.into(),
        persistent: true,
        has_value: true,
        applicable_level_up_count: 0,
    };
    LeaderboardContext {
        overlay_instance_id: 0,
        tile: (6, 8),
        total_candidate_count: 2,
        choices: vec![choice("11", "total_points"), choice("12", "coins")],
    }
}

fn def(context: Option<LeaderboardContext>) -> WiredDefinition {
    let mut def = crate::modules::game_wired::elements::tests::addon_def(1005);
    def.context = WiredContext { leaderboard: context, ..WiredContext::default() };
    def
}

fn open(context: Option<LeaderboardContext>) -> (Addon, Form) {
    let mut form = Form::default();
    let mut addon = Addon::build(&mut form);
    addon.edit_start(&def(context), None, &mut form);
    (addon, form)
}

#[test]
fn an_unpublished_box_starts_at_its_tile_with_default_columns_and_suggested_names() {
    let (addon, form) = open(Some(context()));
    let config = addon.config.as_ref().unwrap();
    assert_eq!((config.location.tile_x, config.location.tile_y), (6, 8));
    assert_eq!(addon.columns(&form).iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), vec!["Username", "Value"]);
    assert_eq!(form.input(addon.ids.names[0]).map(|t| t.text.as_str()), Some("Total Points"));
    assert_eq!(addon.validate(), Some("wiredfurni.error.variable_leaderboard.title_required".into()));
    assert!(addon.int_params().is_empty());
}

#[test]
fn editing_the_form_produces_a_saveable_configuration() {
    let (mut addon, mut form) = open(Some(context()));
    set_text(&mut form, addon.ids.title, "Top builders");
    addon.changed(&mut form, Some(addon.ids.title));
    form.dropdown_mut(addon.ids.count).unwrap().selected = 3;
    addon.changed(&mut form, Some(addon.ids.count));
    assert_eq!(addon.columns(&form).iter().map(|c| c.kind).collect::<Vec<_>>(), vec![USERNAME, VALUE, TEXT_CONNECTION]);
    form.dropdown_mut(addon.ids.types[2]).unwrap().selected = LAST_UPDATE;
    addon.changed(&mut form, Some(addon.ids.types[2]));
    assert_eq!(form.input(addon.ids.labels[2]).map(|t| t.text.as_str()), Some("Last update"));
    assert_eq!(form.dropdown(addon.ids.widths[2]).map(|d| d.selected), Some(WIDTH_MEDIUM));
    set_text(&mut form, addon.ids.names[1], "Gold");
    addon.changed(&mut form, Some(addon.ids.names[1]));
    assert_eq!(addon.validate(), None);
    let decoded = codec::decode(&addon.int_params(), &addon.variable_ids(), &addon.string_param()).unwrap();
    assert_eq!(decoded.title, "Top builders");
    assert_eq!(decoded.display_override("12"), Some("Gold"));
    assert_eq!(decoded.display_override("11"), None);
    assert_eq!(decoded.location.tile_x, 6);
}

#[test]
fn without_a_context_the_box_cannot_be_saved() {
    let (addon, _) = open(None);
    assert_eq!(addon.validate(), Some("wiredfurni.error.variable_leaderboard.missing_context".into()));
    assert_eq!(addon.warning(), Some("warning.missing_context"));
    assert!(!addon.location_active);
}

fn variables() -> Vec<WiredVariable> {
    let v = |id: &str, name: &str, target: i32| WiredVariable {
        id: id.into(),
        name: name.into(),
        target,
        availability: 10,
        has_value: true,
        ..WiredVariable::default()
    };
    vec![v("31", "points", TARGET_USER), v("32", "round", TARGET_GLOBAL)]
}

fn open_with_variables() -> (Addon, Form) {
    let mut form = Form::default();
    let mut addon = Addon::build(&mut form);
    let all = variables();
    addon.edit_start(&def(Some(context())), Some(&all), &mut form);
    set_text(&mut form, addon.ids.title, "Top");
    addon.changed(&mut form, Some(addon.ids.title));
    (addon, form)
}

#[test]
fn the_filter_compares_a_user_variable_with_a_global_one() {
    let (mut addon, mut form) = open_with_variables();
    assert!(!form.checks(addon.ids.filter).unwrap().is_disabled(0));
    assert!(form.checks(addon.ids.compare).unwrap().is_disabled(0));
    set_check(&mut form, addon.ids.filter, true);
    addon.changed(&mut form, Some(addon.ids.filter));
    assert_eq!(addon.validate(), Some("wiredfurni.error.variable_leaderboard.filter_required".into()));
    form.variable_mut(addon.ids.filter_variable).unwrap().typed("points");
    addon.changed(&mut form, Some(addon.ids.filter_variable));
    assert!(!form.checks(addon.ids.compare).unwrap().is_disabled(0));
    set_check(&mut form, addon.ids.compare, true);
    addon.changed(&mut form, Some(addon.ids.compare));
    form.value_mut(addon.ids.operand).unwrap().typed("round");
    addon.changed(&mut form, Some(addon.ids.operand));
    assert_eq!(addon.validate(), None);
    let decoded = codec::decode(&addon.int_params(), &addon.variable_ids(), &addon.string_param()).unwrap();
    assert_eq!(
        (decoded.filter.variable_id.as_str(), decoded.filter.operand, decoded.filter.operand_variable_id.as_str()),
        ("31", OPERAND_VARIABLE, "32")
    );
    form.value_mut(addon.ids.operand).unwrap().typed("0x10");
    addon.changed(&mut form, Some(addon.ids.operand));
    let decoded = codec::decode(&addon.int_params(), &addon.variable_ids(), &addon.string_param()).unwrap();
    assert_eq!((decoded.filter.operand, decoded.filter.literal.as_str()), (OPERAND_LITERAL, "16"));
}

#[test]
fn the_operand_only_validates_while_its_section_is_open_and_enabled() {
    let (mut addon, mut form) = open_with_variables();
    set_check(&mut form, addon.ids.filter, true);
    form.variable_mut(addon.ids.filter_variable).unwrap().typed("points");
    addon.changed(&mut form, Some(addon.ids.filter_variable));
    set_check(&mut form, addon.ids.compare, true);
    addon.changed(&mut form, Some(addon.ids.compare));
    form.value_mut(addon.ids.operand).unwrap().typed("nothing");
    assert!(!form.enabled_controls().contains(&addon.ids.operand));
    if let Some(Control::Expand(open)) = form.control_mut(addon.ids.filter_expand) {
        *open = true;
    }
    assert!(form.enabled_controls().contains(&addon.ids.operand));
    set_check(&mut form, addon.ids.filter, false);
    addon.changed(&mut form, Some(addon.ids.filter));
    assert!(!form.enabled_controls().contains(&addon.ids.operand));
    assert!(addon.config.as_ref().is_some_and(|c| !c.filter.enabled));
}

#[test]
fn the_suggest_button_restores_every_suggestion() {
    let (mut addon, mut form) = open(Some(context()));
    set_text(&mut form, addon.ids.names[0], "Points!");
    addon.changed(&mut form, Some(addon.ids.names[0]));
    addon.pressed(&mut form, addon.ids.suggest);
    assert_eq!(form.input(addon.ids.names[0]).map(|t| t.text.as_str()), Some("Total Points"));
    assert_eq!(addon.config.as_ref().unwrap().display_override_count(), 0);
}
