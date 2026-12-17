use super::*;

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
            reference_placeholders: Some(vec![SharedPlaceholder {
                room_id: 2,
                room_name: "Lab".into(),
                placeholder_name: "#name".into(),
            }]),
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
