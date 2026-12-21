use super::*;
use crate::messages::Outgoing;

fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    out[6..].to_vec()
}

fn variable(id: &str) -> WiredVariable {
    WiredVariable {
        id: id.into(),
        variable_type: 0,
        name: "@points".into(),
        availability: 10,
        target: 1,
        has_value: true,
        can_write_value: true,
        text_connector: Some(TextConnector { values: vec![(1, "one".into())], fallback: Some("many".into()) }),
        ..WiredVariable::default()
    }
}

fn definition(specifics: Specifics) -> WiredDefinition {
    WiredDefinition {
        furni_limit: 5,
        stuff_ids: vec![11, 12],
        stuff_ids2: vec![13],
        stuff_type_id: 300,
        id: 77,
        string_param: "hello".into(),
        int_params: vec![1, 2, 0],
        variable_ids: vec!["v1".into()],
        furni_sources: vec![FURNI_SOURCE_FURNI_PICKS_1],
        user_sources: vec![200],
        code: 3,
        specifics,
        advanced_mode: true,
        input_sources: InputSources {
            allowed_furni: vec![vec![FURNI_SOURCE_FURNI_PICKS_1, 0], vec![FURNI_SOURCE_FURNI_PICKS_2]],
            allowed_users: vec![vec![200, 201]],
            default_furni: vec![FURNI_SOURCE_FURNI_PICKS_1],
            default_users: vec![200],
        },
        allow_wall_furni: false,
        context: WiredContext {
            room_variables_hash: Some(9),
            furni_variable: Some(VariableHolders { variable: variable("f"), holders: vec![(11, 4)] }),
            global_variable: Some(VariableValue { variable: variable("g"), value: 8 }),
            reference_variables: Some(vec![SharedVariable { room_id: 2, room_name: "Lab".into(), variable: variable("r") }]),
            ruleset_variables: Some(vec![variable("s")]),
            reference_placeholders: Some(vec![SharedPlaceholder { room_id: 2, room_name: "Lab".into(), placeholder_name: "#name".into() }]),
            text_placeholders: Some(TextPlaceholders { placeholder_names: vec!["#a".into()], capturer_names: vec!["#b".into()] }),
            leaderboard: Some(LeaderboardContext {
                overlay_instance_id: 4,
                tile: (3, 5),
                total_candidate_count: 2,
                choices: vec![LeaderboardChoice {
                    variable_id: "v1".into(),
                    technical_name: "@points".into(),
                    persistent: true,
                    has_value: true,
                    applicable_level_up_count: 1,
                }],
            }),
            groups: Some(vec![(31, "Builders".into())]),
            ui_input_paths: Some(vec!["form.name".into()]),
            context_menus: Some(vec![ContextMenuEntry { id: 6, name: "Wave".into(), for_users: true }]),
            speech_visibility: Some(false),
            effect_ids: vec![0, 12],
            ..WiredContext::default()
        },
        default_int_params: vec![0, 1, 0],
    }
}

#[test]
fn every_definition_kind_round_trips_with_its_specifics() {
    let cases = [
        Specifics::Trigger,
        Specifics::Action { delay_in_pulses: -100 },
        Specifics::Condition { quantifier_code: 1, quantifier_type: QuantifierType::Users, invert: true },
        Specifics::Addon,
        Specifics::Selector { filter: true, invert: false },
        Specifics::Variable,
    ];
    for specifics in cases {
        let def = definition(specifics);
        let b = body(|w| def.write(w));
        let mut r = Reader::new(&b);
        assert_eq!(parse_wired_definition(&mut r, specifics.kind()).unwrap(), def);
        assert_eq!(r.remaining(), 0);
    }
}

#[test]
fn input_sources_detect_furni_picking_modes() {
    let def = definition(Specifics::Trigger);
    assert!(def.input_sources.allow_furni_selection());
    assert!(def.input_sources.dual_furni_picking());
    assert!(def.input_sources.furni_selection_default());
    let single = InputSources { allowed_furni: vec![vec![FURNI_SOURCE_SNAPSHOT]], ..InputSources::default() };
    assert!(single.allow_furni_selection() && !single.dual_furni_picking() && !single.furni_selection_default());
}

#[test]
fn update_composers_follow_the_reference_field_order() {
    let update = WiredUpdate {
        id: 77,
        int_params: vec![1, 0],
        variable_ids: vec!["0".into()],
        string_param: "hi".into(),
        stuff_ids: vec![11],
        stuff_ids2: vec![12],
        extra: UpdateExtra::Delay(4),
        furni_sources: vec![100],
        user_sources: vec![200],
    };
    let b = body(|w| update.write(w));
    let mut r = Reader::new(&b);
    let head = (r.int().unwrap(), r.int().unwrap(), r.int().unwrap(), r.int().unwrap(), r.string().unwrap());
    assert_eq!(head, (77, 2, 1, 0, "hi".to_string()));
    assert_eq!(parse_wired_update(&mut Reader::new(&b), WiredKind::Action).unwrap(), update);
    let selector = WiredUpdate { extra: UpdateExtra::Selector { filter: true, invert: true }, ..update };
    let b = body(|w| selector.write(w));
    assert_eq!(parse_wired_update(&mut Reader::new(&b), WiredKind::Selector).unwrap(), selector);
}

#[test]
fn validation_error_carries_parameters() {
    let e = WiredValidationError { localization_key: "wiredfurni.error.x".into(), parameters: vec![("count".into(), "3".into())] };
    let b = body(|w| e.write(w));
    assert_eq!(parse_wired_validation_error(&mut Reader::new(&b)).unwrap(), e);
}

#[test]
fn furni_and_user_effect_updates_round_trip() {
    let t = WiredTransparencyUpdate {
        targets: vec![5, -9],
        transparency: WiredTransparency { transparency: 60, allow_click_through: true, easing: 4 },
    };
    let b = body(|w| t.write(w));
    assert_eq!(parse_wired_transparency(&mut Reader::new(&b)).unwrap(), t);
    let h = WiredHighlightUpdate {
        targets: vec![3],
        highlight: WiredHighlight { highlight_type: 5, strength: 80, color: 0xff8800, animation: 1, easing: 2 },
    };
    let b = body(|w| h.write(w));
    assert_eq!(parse_wired_highlight(&mut Reader::new(&b)).unwrap(), h);
}

#[test]
fn negative_target_counts_reject_the_message() {
    let b = body(|w| {
        w.int(-1).int(50).bool(false).int(0);
    });
    assert!(parse_wired_transparency(&mut Reader::new(&b)).is_err());
    let b = body(|w| {
        w.int(0).int(-2);
    });
    assert!(parse_wired_visualization_state(&mut Reader::new(&b)).is_err());
}

#[test]
fn visualization_state_lists_transparencies_then_highlights() {
    let s = WiredVisualizationState {
        transparencies: vec![(4, WiredTransparency { transparency: 100, allow_click_through: false, easing: 0 })],
        highlights: vec![(7, WiredHighlight { highlight_type: 2, strength: 45, color: 0, animation: 0, easing: 1 })],
    };
    let b = body(|w| s.write(w));
    assert_eq!(parse_wired_visualization_state(&mut Reader::new(&b)).unwrap(), s);
}

#[test]
fn environment_reads_the_ui_inputs_and_an_optional_safety_flag() {
    let b = body(|w| {
        w.bool(true).int(0).int(1).str("keyboard.key_up");
    });
    assert_eq!(
        parse_wired_environment(&mut Reader::new(&b)).unwrap(),
        WiredEnvironment { has_click_user_wired: true, ui_inputs: vec!["keyboard.key_up".into()], ..WiredEnvironment::default() }
    );
    assert!(parse_wired_environment(&mut Reader::new(&body(|w| {
        w.bool(true);
    })))
    .is_err());
    let e = WiredEnvironment {
        has_click_user_wired: false,
        enabled_achievements: vec!["ACH_Example1".into()],
        ui_inputs: Vec::new(),
        safety_warning: true,
    };
    let b = body(|w| e.write(w));
    assert_eq!(parse_wired_environment(&mut Reader::new(&b)).unwrap(), e);
}

#[test]
fn movements_split_by_kind_and_keep_optional_fields() {
    let point = |x, y, z| MovePoint { x, y, z };
    let m = WiredMovements {
        user_moves: vec![WiredUserMove {
            user_index: 2,
            source: point(1, 2, 0.5),
            target: point(1, 3, 1.25),
            move_type: MoveType::Slide,
            animation_time: 500,
            body_direction: 4,
            head_direction: 3,
            jump_power: Some(7),
        }],
        furni_moves: vec![WiredFurniMove {
            furni_id: 40,
            source: point(5, 5, 0.0),
            target: point(6, 5, 2.0),
            animation_time: 300,
            rotation: 2,
            overshooting_distance: None,
            curve_strength: Some(15),
        }],
        wall_item_moves: vec![WiredWallItemMove {
            item_id: 8,
            direction_right: true,
            old_wall: (1, 2),
            old_offset: (3, 4),
            new_wall: (5, 6),
            new_offset: (7, 8),
            animation_time: 250,
        }],
        user_direction_updates: vec![UserDirectionUpdate { user_index: 2, body_direction: 6, head_direction: 5 }],
    };
    let b = body(|w| m.write(w));
    assert_eq!(parse_wired_movements(&mut Reader::new(&b)).unwrap(), m);
}

#[test]
fn heights_parse_like_javascript_numbers() {
    assert_eq!(js_number(""), 0.0);
    assert_eq!(js_number(" 1.5 "), 1.5);
    assert_eq!(js_number("0x10"), 16.0);
    assert_eq!(js_number("-Infinity"), f64::NEG_INFINITY);
    assert!(js_number("inf").is_nan());
    assert!(js_number("1,5").is_nan());
    assert!(js_number(".").is_nan());
}

#[test]
fn labels_and_regions_round_trip_and_unknown_types_reject_the_message() {
    let label = LabelEntry::Label(FurnitureLabel {
        furniture_id: 12,
        text: "hello".into(),
        bubble_color: LABEL_DEFAULT_COLOR,
        visibility: LABEL_VISIBILITY_EVERYONE,
        always_open: true,
    });
    let region = LabelEntry::Region(FurnitureRegion {
        furniture_id: 13,
        title: "area".into(),
        description: "text".into(),
        x_offset: 1,
        y_offset: 2,
        min_width: 30,
        min_height: 40,
        color: "#ff0000".into(),
        areas: vec![RegionArea { x: 0, y: 0, width: 2, height: 3 }],
    });
    let update = FurnitureLabelsUpdate { added_or_updated: vec![label.clone(), region.clone()], removed: vec![14] };
    let b = body(|w| update.write(w));
    assert_eq!(parse_furniture_labels_and_regions_update(&mut Reader::new(&b)).unwrap(), update);
    let b = body(|w| {
        w.int(1);
        label.write(w);
    });
    assert_eq!(parse_furniture_labels_and_regions(&mut Reader::new(&b)).unwrap(), vec![label]);
    let b = body(|w| {
        w.int(1).int(7).int(1).str("x");
    });
    assert!(parse_furniture_labels_and_regions(&mut Reader::new(&b)).is_err());
}

#[test]
fn wired_menu_messages_round_trip() {
    let stats = WiredRoomStats {
        execution_cost: 12.5,
        execution_cost_cap: 100.0,
        is_heavy: true,
        floor_item_count: 3,
        floor_item_cap: 2500,
        ..Default::default()
    };
    let b = body(|w| stats.write(w));
    assert_eq!(WiredRoomStats::parse(&mut Reader::new(&b)).unwrap(), stats);
    let errors = vec![WiredErrorData {
        error_id: 4,
        error_name: "loop".into(),
        category: "Action".into(),
        throw_count: 2,
        ms_since_last_occurrence: 1500,
    }];
    let b = body(|w| write_wired_error_logs(w, &errors));
    assert_eq!(parse_wired_error_logs(&mut Reader::new(&b)).unwrap(), errors);
    let settings = WiredRoomSettings { modify_permission_mask: 2, read_permission_mask: 3, timezone: "UTC".into() };
    let b = body(|w| settings.write(w));
    assert_eq!(WiredRoomSettings::parse(&mut Reader::new(&b)).unwrap(), settings);
}

#[test]
fn inspections_only_carry_the_fields_of_their_type() {
    let furni = WiredObjectInspection {
        kind: INSPECTION_TYPE_FURNI,
        object_id: 9,
        user_index: 0,
        values: vec![("-1".into(), 5)],
        configured_in_wireds: Some(vec![3]),
    };
    let b = body(|w| furni.write(w));
    assert_eq!(WiredObjectInspection::parse(&mut Reader::new(&b)).unwrap(), furni);
    let user =
        WiredObjectInspection { kind: INSPECTION_TYPE_USER, object_id: 0, user_index: 4, values: vec![], configured_in_wireds: None };
    let b = body(|w| user.write(w));
    assert_eq!(WiredObjectInspection::parse(&mut Reader::new(&b)).unwrap(), user);
    assert_eq!(b.len(), 12);
    let global = WiredObjectInspection { kind: INSPECTION_TYPE_GLOBAL, ..user };
    let b = body(|w| global.write(w));
    assert_eq!(WiredObjectInspection::parse(&mut Reader::new(&b)).unwrap().user_index, 0);
}

#[test]
fn variable_diffs_and_transaction_logs_round_trip() {
    let variable = WiredVariable { id: "7".into(), name: "points".into(), has_value: true, ..Default::default() };
    let diffs = WiredVariablesDiffs {
        all_variables_hash: 77,
        is_last_chunk: true,
        removed: vec!["3".into()],
        added_or_updated: vec![(variable.clone(), 11)],
    };
    let b = body(|w| diffs.write(w));
    assert_eq!(WiredVariablesDiffs::parse(&mut Reader::new(&b)).unwrap(), diffs);
    let holders = VariableHolders { variable, holders: vec![(1, 2)] };
    let b = body(|w| write_all_variable_holders(w, &holders));
    assert_eq!(parse_all_variable_holders(&mut Reader::new(&b)).unwrap(), holders);
    let logs = WiredTransactionLogList {
        list_type: LOG_LIST_TYPE_ROOM,
        list_id: 1,
        total_logs: 1,
        current_page: 1,
        amount: 10,
        logs: vec![WiredTransactionInfo { user_name: "someone".into(), ..Default::default() }],
    };
    let b = body(|w| logs.write(w));
    assert_eq!(WiredTransactionLogList::parse(&mut Reader::new(&b)).unwrap(), logs);
}

#[test]
fn transaction_details_and_outcomes_round_trip() {
    let poster = ChestItemType { is_wall_item: true, type_id: 12, legacy_poster_id: "9".into() };
    let floor = ChestItemType { is_wall_item: false, type_id: 34, legacy_poster_id: String::new() };
    let details = WiredTransactionDetails {
        transaction_info: WiredTransactionInfo {
            transaction_id: 7,
            transaction_type: 2,
            user_name: "someone".into(),
            chest_count: 1,
            ..Default::default()
        },
        chest_ids: vec![3, 4],
        deposited_furnis: vec![(poster, 2), (floor.clone(), 1)],
        withdrawn_furnis: vec![(floor.clone(), 5)],
        is_incomplete_data: true,
    };
    let b = body(|w| details.write(w));
    let mut r = Reader::new(&b);
    assert_eq!(WiredTransactionDetails::parse(&mut r).unwrap(), details);
    assert_eq!(r.remaining(), 0);

    let fail = WiredTransactionFail { failure_type: 4 };
    let b = body(|w| fail.write(w));
    assert_eq!(WiredTransactionFail::parse(&mut Reader::new(&b)).unwrap(), fail);

    let reward = WiredTransactionSuccess {
        success_type: TRANSACTION_SUCCESS_REWARD,
        reward_contents: Some(TradeRequirementRule {
            nodes: vec![
                TradeRequirementNode { kind: TRADE_REQUIREMENT_COIN, amount: 15, item_type: None },
                TradeRequirementNode { kind: TRADE_REQUIREMENT_FURNI, amount: 1, item_type: Some(floor.clone()) },
            ],
        }),
        reward_text: Some("thanks".into()),
        open_by_default: true,
    };
    let b = body(|w| reward.write(w));
    let mut r = Reader::new(&b);
    assert_eq!(WiredTransactionSuccess::parse(&mut r).unwrap(), reward);
    assert_eq!(r.remaining(), 0);

    let plain = WiredTransactionSuccess { success_type: 1, ..Default::default() };
    let b = body(|w| plain.write(w));
    assert_eq!(WiredTransactionSuccess::parse(&mut Reader::new(&b)).unwrap(), plain);
}

#[test]
fn room_logs_and_variable_owners_round_trip() {
    let entry = WiredLogEntry { id: 9, level: 1, source: 2, message: "hello".into(), timestamp: 5, timestamp_text: "now".into() };
    let page = WiredLogPage { total_entries: 1, current_page: 1, amount: 50, entries: vec![entry], level_filter: 2, source_filter: -1, query: Some("x".into()) };
    let b = body(|w| page.write(w));
    assert_eq!(WiredLogPage::parse(&mut Reader::new(&b)).unwrap(), page);
    let storage = VariableStorage { value: 3, creation_time_text: "a".into(), ..Default::default() };
    let owners = VariableOwnersPage {
        variable_id: "7".into(),
        total_entries: 1,
        current_page: 1,
        amount: 50,
        owners: vec![VariableOwner { entity_type: 1, entity_id: 4, entity_name: "someone".into(), storage }],
        user_type_filter: -1,
        sort_type_filter: 0,
    };
    let b = body(|w| owners.write(w));
    assert_eq!(VariableOwnersPage::parse(&mut Reader::new(&b)).unwrap(), owners);
    let pet = PermanentVariables {
        entity_type: 2,
        entity_id: 8,
        owner_id: 3,
        owner_name: "owner".into(),
        storage: vec![VariableStorage { variable_id: Some("7".into()), value: 1, ..Default::default() }],
        ..Default::default()
    };
    let b = body(|w| pet.write(w));
    let parsed = PermanentVariables::parse(&mut Reader::new(&b)).unwrap();
    assert_eq!(parsed, pet);
    assert!(parsed.holds("7"));
}

#[test]
fn wired_ui_configurations_round_trip_per_type() {
    let dialog = |kind, show| WiredUiConfiguration {
        furni_id: 7,
        kind,
        title: "Gate".into(),
        body: "Open it?".into(),
        primary_button_label: "Yes".into(),
        secondary_button_label: if show { "No".into() } else { String::new() },
        show_secondary_button: show,
        ..WiredUiConfiguration::default()
    };
    let keyboard = WiredUiConfiguration { kind: UI_KEYBOARD, keys: vec![65, 32], bind_wasd_to_arrows: false, ..WiredUiConfiguration::default() };
    let cutscene = WiredUiConfiguration {
        kind: UI_CUTSCENE,
        ui_id: "intro".into(),
        options: vec![WiredUiOption { id: String::new(), text: "Go".into() }, WiredUiOption { id: "stay".into(), text: "Stay".into() }],
        ..WiredUiConfiguration::default()
    };
    for c in [dialog(UI_NOTIFICATION, false), dialog(UI_WARNING, true), dialog(UI_WARNING, false), dialog(UI_CONFIRMATION, true), keyboard, cutscene.clone()] {
        let b = body(|w| c.write(w));
        assert_eq!(WiredUiConfiguration::parse(&mut Reader::new(&b)).unwrap(), c);
    }
    assert_eq!((cutscene.input_prefix(), cutscene.option_input_name(0), cutscene.option_input_name(1)), ("cutscene.intro".into(), "1".into(), "stay".into()));
    let result = WiredUiInputResult { furni_id: 7, request_id: 3, input: "primary".into(), result: UI_INPUT_ACCEPTED, value: String::new() };
    let b = body(|w| result.write(w));
    assert_eq!(WiredUiInputResult::parse(&mut Reader::new(&b)).unwrap(), result);
}

#[test]
fn wired_context_menus_round_trip() {
    let menu = vec![
        WiredContextMenuItem { id: 4, name: "Wave".into(), enabled: true },
        WiredContextMenuItem { id: 9, name: "Dance".into(), enabled: false },
    ];
    let click = WiredClickUserResponse { index: 7, open_menu: true, menu: menu.clone() };
    let bytes = body(|w| click.write(w));
    assert_eq!(WiredClickUserResponse::parse(&mut Reader::new(&bytes)).unwrap(), click);
    let furni = WiredFurniContextMenu { id: -12, menu };
    let bytes = body(|w| furni.write(w));
    assert_eq!(WiredFurniContextMenu::parse(&mut Reader::new(&bytes)).unwrap(), furni);
    let selected = body(|w| WiredContextMenuOptionSelected { user: false, target: -12, option: 4 }.write(w));
    assert_eq!(selected, body(|w| {
        w.bool(false).int(-12).int(4);
    }));
}

#[test]
fn wired_ui_configuration_saves_round_trip() {
    let result = WiredUiSaveConfigurationResult { furni_id: 31, error_code: 2 };
    let bytes = body(|w| result.write(w));
    assert_eq!(WiredUiSaveConfigurationResult::parse(&mut Reader::new(&bytes)).unwrap(), result);
    let config = WiredUiConfiguration { furni_id: 31, kind: UI_WARNING, title: "Careful".into(), show_secondary_button: true, ..WiredUiConfiguration::default() };
    let bytes = body(|w| WiredUiSaveConfiguration(config.clone()).write(w));
    assert_eq!(WiredUiConfiguration::parse(&mut Reader::new(&bytes)).unwrap(), config);
}
