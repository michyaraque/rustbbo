use proto::messages::WiredKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacedBox {
    pub kind: WiredKind,
    pub code: i32,
    pub picks: bool,
}

type Codes = &'static [(&'static str, i32)];

const PLACED: [(WiredKind, Codes, Codes); 6] = [
    (
        WiredKind::Trigger,
        &[
            ("wf_trg_walks_on_furni", 1),
            ("wf_trg_walks_off_furni", 2),
            ("wf_trg_state_changed", 4),
            ("wf_trg_bot_reached_stf", 13),
            ("wf_trg_clock_counter", 15),
            ("wf_trg_recv_signal", 17),
            ("wf_trg_click_furni", 18),
            ("wf_trg_stuff_state", 20),
            ("wf_trg_click_tile", 21),
        ],
        &[
            ("wf_trg_at_given_time", 3),
            ("wf_trg_enter_room", 7),
            ("wf_trg_game_starts", 8),
            ("wf_trg_game_ends", 9),
            ("wf_trg_score_achieved", 10),
            ("wf_trg_collision", 11),
            ("wf_trg_period_long", 12),
            ("wf_trg_bot_reached_avtr", 14),
            ("wf_trg_user_performs_action", 16),
            ("wf_trg_period_short", 19),
            ("wf_trg_var_changed", 22),
            ("wf_trg_leave_room", 23),
            ("wf_trg_click_user", 24),
            ("wf_trg_transaction_complete", 25),
            ("wf_trg_room_initializes", 28),
            ("wf_trg_receive_message", 29),
            ("wf_trg_receive_dataframe", 30),
            ("wf_trg_group_membership", 31),
            ("wf_trg_ui_closed", 32),
            ("wf_trg_cine_skip_camera", 34),
            ("wf_trg_click_context_menu", 35),
        ],
    ),
    (
        WiredKind::Action,
        &[
            ("wf_act_match_to_sshot", 3),
            ("wf_act_teleport_to", 8),
            ("wf_act_chase", 11),
            ("wf_act_flee", 12),
            ("wf_act_move_to_dir", 13),
            ("wf_act_toggle_to_rnd", 15),
            ("wf_act_move_furni_to", 16),
            ("wf_act_call_stacks", 18),
            ("wf_act_bot_teleport", 21),
            ("wf_act_bot_move", 22),
            ("wf_act_control_clock", 28),
            ("wf_act_set_altitude", 29),
            ("wf_act_rel_mov", 33),
            ("wf_act_furni_to_user", 35),
            ("wf_act_neg_call_stacks", 36),
            ("wf_act_neg_send_signal", 37),
            ("wf_act_adjust_clock", 38),
            ("wf_act_give_var", 39),
            ("wf_act_user_to_furni", 43),
            ("wf_act_place_furni", 55),
            ("wf_act_remove_furni", 56),
            ("wf_act_move_furni_as_group", 57),
            ("wf_act_set_highlight", 62),
            ("wf_act_user_walk_to_furni", 78),
            ("wf_act_move_furni_towards", 81),
        ],
        &[
            ("wf_act_reset_timers", 1),
            ("wf_act_show_message", 7),
            ("wf_act_join_team", 9),
            ("wf_act_leave_team", 10),
            ("wf_act_give_score_tm", 14),
            ("wf_act_kick_user", 19),
            ("wf_act_mute_triggerer", 20),
            ("wf_act_bot_talk", 23),
            ("wf_act_bot_give_handitem", 24),
            ("wf_act_bot_follow_avatar", 25),
            ("wf_act_bot_talk_to_avatar", 27),
            ("wf_act_unfreeze", 32),
            ("wf_act_move_rotate_user", 42),
            ("wf_act_teleport_to_room", 44),
            ("wf_act_log", 49),
            ("wf_act_neg_log", 50),
            ("wf_act_click_conf", 54),
            ("wf_act_send_message", 63),
            ("wf_act_send_dataframe", 64),
            ("wf_act_open_ui", 67),
            ("wf_act_close_ui", 68),
            ("wf_act_set_speech_visibility", 82),
            ("wf_act_give_user_effect", 83),
        ],
    ),
    (
        WiredKind::Condition,
        &[
            ("wf_cnd_match_snapshot", 0),
            ("wf_cnd_furnis_hv_avtrs", 1),
            ("wf_cnd_trggrer_on_frn", 2),
            ("wf_cnd_has_furni_on", 7),
            ("wf_cnd_not_match_snap", 13),
            ("wf_cnd_not_hv_avtrs", 14),
            ("wf_cnd_not_trggrer_on", 15),
            ("wf_cnd_not_furni_on", 18),
            ("wf_cnd_not_stuff_is", 19),
            ("wf_cnd_counter_time_matches", 35),
            ("wf_cnd_has_altitude", 36),
            ("wf_cnd_valid_moves", 39),
            ("wf_cnd_has_var", 40),
            ("wf_cnd_neg_has_var", 41),
            ("wf_cnd_var_val_match", 42),
            ("wf_cnd_var_age_match", 43),
        ],
        &[
            ("wf_cnd_time_less_than", 4),
            ("wf_cnd_user_count_in", 5),
            ("wf_cnd_actor_in_group", 10),
            ("wf_cnd_wearing_badge", 11),
            ("wf_cnd_wearing_effect", 12),
            ("wf_cnd_not_user_count", 16),
            ("wf_cnd_not_in_team", 17),
            ("wf_cnd_not_in_group", 21),
            ("wf_cnd_not_wearing_b", 22),
            ("wf_cnd_not_wearing_fx", 23),
            ("wf_cnd_date_rng_active", 24),
            ("wf_cnd_has_handitem", 25),
            ("wf_cnd_not_triggerer_match", 27),
            ("wf_cnd_match_date", 29),
            ("wf_cnd_not_has_handitem", 30),
            ("wf_cnd_team_has_rank", 31),
            ("wf_cnd_user_performs_action", 32),
            ("wf_cnd_not_user_performs_action", 33),
            ("wf_cnd_team_has_score", 34),
            ("wf_cnd_slc_quantity", 38),
            ("wf_cnd_ui_is_open", 47),
            ("wf_cnd_ui_not_open", 50),
        ],
    ),
    (
        WiredKind::Selector,
        &[
            ("wf_slc_furni_bytype", 0),
            ("wf_slc_furni_picks", 1),
            ("wf_slc_furni_onfurni", 4),
            ("wf_slc_furni_neighborhood", 6),
            ("wf_slc_users_onfurni", 8),
            ("wf_slc_users_neighborhood", 12),
        ],
        &[
            ("wf_slc_users_bytype", 2),
            ("wf_slc_users_team", 3),
            ("wf_slc_furni_signal", 5),
            ("wf_slc_furni_area", 7),
            ("wf_slc_users_byaction", 9),
            ("wf_slc_users_signal", 10),
            ("wf_slc_users_area", 13),
            ("wf_slc_users_handitem", 14),
            ("wf_slc_users_group", 15),
            ("wf_slc_furni_altitude", 16),
            ("wf_slc_furni_with_var", 17),
            ("wf_slc_users_with_var", 18),
        ],
    ),
    (
        WiredKind::Addon,
        &[],
        &[
            ("wf_xtra_or_eval", 0),
            ("wf_xtra_random", 1),
            ("wf_xtra_unseen", 2),
            ("wf_xtra_execution_limit", 5),
            ("wf_xtra_mov_no_animation", 6),
            ("wf_xtra_mov_physics", 7),
            ("wf_xtra_mov_carry_users", 8),
            ("wf_xtra_anim_time", 9),
            ("wf_xtra_filter_furni", 10),
            ("wf_xtra_filter_users", 11),
            ("wf_xtra_filter_furni_by_var", 12),
            ("wf_xtra_filter_users_by_var", 13),
            ("wf_xtra_text_output_variable", 15),
            ("wf_xtra_text_input_variable", 16),
            ("wf_xtra_exec_in_order", 17),
            ("wf_xtra_text_output_furni_name", 19),
            ("wf_xtra_var_lvlup_system", 1001),
            ("wf_xtra_var_time_util", 1002),
            ("wf_xtra_varfx_hp", 1200),
            ("wf_xtra_varfx_prog", 1201),
            ("wf_xtra_varfx_levelling", 1202),
            ("wf_xtra_varfx_status", 1203),
            ("wf_xtra_varfx_boss", 1204),
            ("wf_xtra_varfx_number", 1205),
        ],
    ),
    (
        WiredKind::Variable,
        &[],
        &[
            ("wf_var_user", 1),
            ("wf_var_room", 2),
            ("wf_var_context", 3),
            ("wf_var_reference", 4),
            ("wf_var_quest", 5),
            ("wf_var_quest_chain", 6),
            ("wf_var_echo", 7),
            ("wf_var_dailytask", 8),
        ],
    ),
];

pub fn placed(class: &str) -> Option<PlacedBox> {
    PLACED.iter().find_map(|&(kind, with_furni, without)| {
        let code = |codes: Codes| codes.iter().find(|(known, _)| *known == class).map(|(_, code)| *code);
        let found = code(with_furni).map(|code| PlacedBox { kind, code, picks: true });
        found.or_else(|| code(without).map(|code| PlacedBox { kind, code, picks: false }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::game_wired::knows;

    #[test]
    fn every_box_has_a_window() {
        for (kind, with_furni, without) in PLACED {
            for (class, code) in with_furni.iter().chain(without) {
                assert!(knows(kind, *code), "{class}");
            }
        }
        assert_eq!(placed("wf_slc_users_area"), Some(PlacedBox { kind: WiredKind::Selector, code: 13, picks: false }));
        assert_eq!(placed("chair"), None);
    }
}
