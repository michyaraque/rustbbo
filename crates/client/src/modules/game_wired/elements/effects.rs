use proto::messages::WiredKind::{Action, Trigger};

use super::super::controls::Converter::{Integer, Milliseconds50, Pulses, Seconds5};
use super::build::*;
use super::{Inputs, Spec};

pub const EFFECTS: &[Spec] = &[
    with(Trigger, 0, Inputs::SaysSomething),
    plain(Trigger, 1),
    plain(Trigger, 2),
    fields(Trigger, 3, &[time("wiredfurni.params.settime2", Pulses, 1200, 0)]),
    plain(Trigger, 4),
    fields(Trigger, 6, &[time("wiredfurni.params.settime3", Pulses, 120, 0)]),
    plain(Trigger, 7),
    plain(Trigger, 8),
    plain(Trigger, 9),
    fields(
        Trigger,
        10,
        &[grid(TEAM, &ANY_TEAM, 2, 1, 0), slider(bar("wiredfurni.params.setscore2", "points", Integer, (1, 1000, 1), true), 0, Some(1))],
    ),
    plain(Trigger, 11),
    fields(Trigger, 12, &[time("wiredfurni.params.settime3", Seconds5, 120, 0)]),
    fields(Trigger, 13, &[BOT_NAME]),
    fields(Trigger, 14, &[BOT_NAME]),
    plain(Trigger, 17),
    plain(Trigger, 18),
    fields(Trigger, 19, &[slider(bar("wiredfurni.params.setshorttime", "ms", Milliseconds50, (1, 10, 1), false), 0, None)]),
    snapshot(fields(
        Trigger,
        20,
        &[radio(SELECT_OPTIONS, &[opt(1, "wiredfurni.params.state_trigger.1"), opt(0, "wiredfurni.params.state_trigger.0")], 0, 0)],
    )),
    plain(Trigger, 21),
    plain(Trigger, 23),
    fields(
        Trigger,
        24,
        &[checks(
            "wiredfurni.params.click_user.settings",
            &["wiredfurni.params.click_user.block_menu_open", "wiredfurni.params.click_user.do_not_rotate"],
            0,
        )],
    ),
    fields(
        Action,
        0,
        &[radio(
            "wiredfurni.params.toggletype_selection",
            &[opt(0, "wiredfurni.params.toggletype.0"), opt(1, "wiredfurni.params.toggletype.1")],
            0,
            0,
        )],
    ),
    Spec { width_modifier: 1.06, ..plain(Action, 1) },
    snapshot(fields(Action, 3, &[STATE_CONDITIONS])),
    fields(
        Action,
        4,
        &[
            grid(
                "wiredfurni.params.movefurni",
                &[
                    line(0, "wiredfurni.params.movefurni.0"),
                    icon(4, "move_0"),
                    icon(8, "move_1"),
                    icon(5, "move_2"),
                    icon(9, "move_3"),
                    icon(6, "move_4"),
                    icon(10, "move_5"),
                    icon(7, "move_6"),
                    icon(11, "move_7"),
                    icon(2, "move_diag"),
                    icon(3, "move_vrt"),
                    icon(1, "move_rnd"),
                ],
                4,
                0,
                0,
            ),
            radio(
                "wiredfurni.params.rotatefurni",
                &[
                    opt(0, "wiredfurni.params.rotatefurni.0"),
                    labelled(1, "wiredfurni.params.rotatefurni.1", "rotate_cw"),
                    labelled(2, "wiredfurni.params.rotatefurni.2", "rotate_ccw"),
                    opt(3, "wiredfurni.params.rotatefurni.3"),
                ],
                1,
                0,
            ),
        ],
    ),
    fields(Action, 8, &[checks("wiredfurni.params.teleport.options", &["wiredfurni.params.teleport.options.0"], 0)]),
    fields(
        Action,
        9,
        &[
            grid(TEAM, &TEAMS, 2, 0, 1),
            radio(
                "wiredfurni.params.choose_type",
                &[
                    opt(0, "wiredfurni.params.team_type.0"),
                    opt(1, "wiredfurni.params.team_type.1"),
                    opt(2, "wiredfurni.params.team_type.2"),
                ],
                1,
                0,
            ),
        ],
    ),
    plain(Action, 10),
    plain(Action, 11),
    plain(Action, 12),
    fields(
        Action,
        13,
        &[
            grid("wiredfurni.params.startdir", &DIRECTIONS, 4, 0, 0),
            radio(
                "wiredfurni.params.turn",
                &[
                    opt(0, "wiredfurni.params.turn.0"),
                    opt(1, "wiredfurni.params.turn.1"),
                    opt(2, "wiredfurni.params.turn.2"),
                    opt(3, "wiredfurni.params.turn.3"),
                    opt(4, "wiredfurni.params.turn.4"),
                    opt(5, "wiredfurni.params.turn.5"),
                    opt(6, "wiredfurni.params.turn.6"),
                ],
                1,
                0,
            ),
            checks("wiredfurni.params.user_collide", &["wiredfurni.params.user_collide.0"], 2),
        ],
    ),
    plain(Action, 15),
    fields(
        Action,
        16,
        &[
            radio(
                "wiredfurni.params.movefurni",
                &[
                    opt(0, "wiredfurni.params.movefurni.0"),
                    opt(2, "wiredfurni.params.movefurni.2"),
                    opt(4, "wiredfurni.params.movefurni.4"),
                    opt(6, "wiredfurni.params.movefurni.6"),
                ],
                0,
                0,
            ),
            slider(bar("wiredfurni.params.emptytiles", "tiles", Integer, (1, 5, 1), true), 1, Some(1)),
        ],
    ),
    negated(plain(Action, 18), 36),
    with(Action, 19, Inputs::Message),
    fields(
        Action,
        20,
        &[
            text("wiredfurni.params.message", 100),
            slider(bar("wiredfurni.params.length.minutes", "minutes", Integer, (0, 10, 1), true), 0, Some(1)),
        ],
    ),
    fields(Action, 21, &[BOT_NAME]),
    fields(Action, 22, &[BOT_NAME]),
    fields(
        Action,
        28,
        &[radio(
            "wiredfurni.params.clock_control",
            &[
                opt(0, "wiredfurni.params.clock_control.0"),
                opt(1, "wiredfurni.params.clock_control.1"),
                opt(2, "wiredfurni.params.clock_control.2"),
                opt(3, "wiredfurni.params.clock_control.3"),
                opt(4, "wiredfurni.params.clock_control.4"),
            ],
            0,
            0,
        )],
    ),
    fields(
        Action,
        29,
        &[
            radio(
                "wiredfurni.params.choose_type",
                &[opt(0, "wiredfurni.params.operator.0"), opt(1, "wiredfurni.params.operator.1"), opt(2, "wiredfurni.params.operator.2")],
                1,
                0,
            ),
            slider(ALTITUDE, 0, Some(0)),
        ],
    ),
    plain(Action, 32),
    Spec { force_hide_pick_furni: true, ..plain(Action, 34) },
    plain(Action, 35),
    fields(
        Action,
        42,
        &[grid("wiredfurni.params.moveuser", &MOVE_USER, 4, 0, -1), grid("wiredfurni.params.rotateuser", &ROTATE_USER, 4, 1, -1)],
    ),
    fields(
        Action,
        43,
        &[radio(
            "wiredfurni.params.user_move.walkmode",
            &[
                opt(0, "wiredfurni.params.user_move.walkmode.0"),
                opt(1, "wiredfurni.params.user_move.walkmode.1"),
                opt(2, "wiredfurni.params.user_move.walkmode.2"),
            ],
            0,
            0,
        )],
    ),
    plain(Action, 44),
    plain(Action, 56),
];
