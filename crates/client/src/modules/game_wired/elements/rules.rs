use proto::messages::WiredKind::{Addon, Condition, Selector};

use super::super::controls::Converter::{Integer, Pulses};
use super::Spec;
use super::build::*;
use super::custom::Kind;

pub const RULES: &[Spec] = &[
    Spec { width_modifier: 1.35, force_hide_pick_furni: true, ..with(Addon, 1005, super::Inputs::Leaderboard) },
    negated(snapshot(fields(Condition, 0, &[STATE_CONDITIONS])), 13),
    fields(
        Condition,
        1,
        &[radio(REQUIRE_ALL, &[opt(0, "wiredfurni.params.requireall.2"), opt(1, "wiredfurni.params.requireall.3")], 0, 0)],
    ),
    negated(plain(Condition, 2), 15),
    fields(Condition, 3, &[time("wiredfurni.params.allowafter2", Pulses, 1200, 1)]),
    fields(Condition, 4, &[time("wiredfurni.params.allowbefore2", Pulses, 1200, 1)]),
    negated(
        fields(
            Condition,
            5,
            &[
                slider(bar("wiredfurni.params.usercountmin", "value", Integer, (0, 125, 1), false), 0, None),
                slider(bar("wiredfurni.params.usercountmax", "value", Integer, (0, 125, 1), false), 1, None),
            ],
        ),
        16,
    ),
    negated(fields(Condition, 6, &[grid(TEAM, &ANY_TEAM, 2, 0, 0)]), 17),
    fields(
        Condition,
        7,
        &[radio(REQUIRE_ALL, &[opt(0, "wiredfurni.params.requireall.0"), opt(1, "wiredfurni.params.requireall.1")], 0, 0)],
    ),
    negated(plain(Condition, 8), 19),
    negated(fields(Condition, 11, &[text("wiredfurni.params.badgecode", 1000)]), 22),
    fields(
        Condition,
        14,
        &[radio(REQUIRE_ALL, &[opt(1, "wiredfurni.params.not_requireall.2"), opt(0, "wiredfurni.params.not_requireall.3")], 0, 0)],
    ),
    fields(
        Condition,
        18,
        &[radio(REQUIRE_ALL, &[opt(0, "wiredfurni.params.not_requireall.0"), opt(1, "wiredfurni.params.not_requireall.1")], 0, 0)],
    ),
    fields(
        Condition,
        31,
        &[
            grid(TEAM, &[line(0, "wiredfurni.params.team.triggerer"), TEAMS[0], TEAMS[1], TEAMS[2], TEAMS[3]], 2, 0, 0),
            grid(
                "wiredfurni.params.placement_selection",
                &[
                    opt(0, "wiredfurni.params.placement.1"),
                    opt(1, "wiredfurni.params.placement.2"),
                    opt(2, "wiredfurni.params.placement.3"),
                    opt(3, "wiredfurni.params.placement.4"),
                ],
                4,
                1,
                0,
            ),
        ],
    ),
    fields(
        Condition,
        34,
        &[
            grid(TEAM, &[line(0, "wiredfurni.params.team.triggerer"), TEAMS[0], TEAMS[1], TEAMS[2], TEAMS[3]], 2, 0, 0),
            comparison(2),
            slider(bar("wiredfurni.params.setscore2", "points", Integer, (0, 1000, 1), true), 1, Some(1)),
        ],
    ),
    fields(Condition, 36, &[comparison(1), slider(ALTITUDE, 0, None)]),
    plain(Condition, 39),
    fields(
        Addon,
        1,
        &[
            slider(bar("wiredfurni.params.pickamount", "picks", Integer, (1, 100, 1), false), 1, Some(0)),
            slider(bar("wiredfurni.params.skipactions", "skips", Integer, (0, 100, 1), false), 0, Some(0)),
        ],
    ),
    plain(Addon, 2),
    fields(
        Addon,
        5,
        &[
            slider(bar("wiredfurni.params.setexecutions", "amount", Integer, (1, 100, 1), false), 0, Some(0)),
            slider(bar("wiredfurni.params.settimewindow", "timewindow", Pulses, (1, 20, 1), false), 1, Some(0)),
        ],
    ),
    plain(Addon, 6),
    fields(
        Addon,
        7,
        &[checks(
            SELECT_OPTIONS,
            &[
                "wiredfurni.params.movephysics.keep_altitude",
                "wiredfurni.params.movephysics.move_through_furni",
                "wiredfurni.params.movephysics.move_through_users",
                "wiredfurni.params.movephysics.block_by_furni",
            ],
            0,
        )],
    ),
    fields(
        Addon,
        8,
        &[radio(
            "wiredfurni.params.carry_mode",
            &[opt(0, "wiredfurni.params.carry_mode.0"), opt(1, "wiredfurni.params.carry_mode.1")],
            0,
            0,
        )],
    ),
    fields(Addon, 9, &[slider(bar("wiredfurni.params.setanimationtime2", "", Integer, (50, 2000, 50), true), 0, Some(0))]),
    plain(Addon, 17),
    fields(Selector, 0, &[checks(SELECT_OPTIONS, &["wiredfurni.params.state_match"], 0)]),
    Spec { force_furni_selection: true, ..plain(Selector, 1) },
    fields(
        Selector,
        2,
        &[radio(
            "wiredfurni.params.usertype",
            &[opt(1, "wiredfurni.params.usertype.1"), opt(2, "wiredfurni.params.usertype.2"), opt(4, "wiredfurni.params.usertype.4")],
            0,
            1,
        )],
    ),
    fields(Selector, 3, &[grid(TEAM, &ANY_TEAM, 2, 0, 0)]),
    fields(
        Selector,
        4,
        &[radio(
            "wiredfurni.params.selection_type",
            &[
                opt(0, "wiredfurni.params.onfurni.0"),
                opt(1, "wiredfurni.params.onfurni.1"),
                opt(2, "wiredfurni.params.onfurni.2"),
                opt(3, "wiredfurni.params.onfurni.3"),
            ],
            0,
            0,
        )],
    ),
    plain(Selector, 5),
    plain(Selector, 8),
    plain(Selector, 10),
    fields(Selector, 16, &[comparison(1), slider(ALTITUDE, 0, Some(0))]),
    negated(custom(Condition, 12, Kind::WearingEffect), 23),
    custom(Condition, 37, Kind::FacingDirection),
    custom(Condition, 24, Kind::DateRangeActive),
    negated(custom(Condition, 25, Kind::HasHandItem), 30),
    negated(custom(Condition, 26, Kind::TriggererMatches), 27),
    custom(Condition, 35, Kind::ClockTimeMatches),
    custom(Condition, 38, Kind::InputSourceQuantity),
    custom(Condition, 44, Kind::LevelMatches),
    Spec { force_hide_pick_furni: true, ..negated(custom(Condition, 40, Kind::HasVariable), 41) },
    Spec { force_hide_pick_furni: true, ..custom(Condition, 42, Kind::VariableValue) },
    Spec { force_hide_pick_furni: true, width_modifier: 1.4, ..custom(Condition, 43, Kind::VariableAge) },
    Spec { force_hide_pick_furni: true, ..custom(Addon, 12, Kind::FurniVariableFilter) },
    Spec { force_hide_pick_furni: true, ..custom(Addon, 13, Kind::UserVariableFilter) },
    Spec { force_hide_pick_furni: true, ..custom(Selector, 17, Kind::FurniWithVariable) },
    Spec { force_hide_pick_furni: true, ..custom(Selector, 18, Kind::UsersWithVariable) },
    Spec { force_hide_pick_furni: true, ..custom(Addon, 10, Kind::FurniSelectorFilter) },
    Spec { force_hide_pick_furni: true, ..custom(Addon, 11, Kind::UserSelectorFilter) },
    custom(Selector, 11, Kind::UsersByName),
    custom(Selector, 14, Kind::UsersWithHandItem),
    custom(Selector, 19, Kind::RemoteSelector),
    Spec { force_hide_pick_furni: true, ..custom(Condition, 45, Kind::ChestHasAmount) },
    Spec { force_hide_pick_furni: true, ..custom(Condition, 46, Kind::ChestHasItemTypes) },
];
