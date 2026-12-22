use super::help::HELP_BUNDLE;

pub const MODERATION_BUNDLE: &str = "moderation-com";

pub struct Deferred {
    pub bundle: &'static str,
    pub layouts: &'static [&'static str],
}

pub const DEFERRED: &[Deferred] = &[
    Deferred {
        bundle: HELP_BUNDLE,
        layouts: &[
            "chat_msg_notification_xml",
            "chat_msg_reminder_xml",
            "chat_msg_xml",
            "error_window_xml",
            "guardian_chat_review_accept_xml",
            "guardian_chat_review_results_xml",
            "guardian_chat_review_vote_xml",
            "guardian_chat_review_wait_for_results_xml",
            "guardian_chat_review_wait_for_voters_xml",
            "guide_accept_xml",
            "guide_closed_xml",
            "guide_ongoing_xml",
            "guide_tool_xml",
            "habbo_way_quiz_xml",
            "habbo_way_xml",
            "my_reports_xml",
            "pending_bully_request_xml",
            "pending_guide_session_xml",
            "pending_instructions_request_xml",
            "pending_request_xml",
            "pending_tour_request_xml",
            "rejected_window_xml",
            "report_window_xml",
            "safety_booklet_xml",
            "sanction_info_xml",
            "user_create_xml",
            "user_feedback_xml",
            "user_guide_disconnected_xml",
            "user_ongoing_xml",
            "user_pending_xml",
            "user_thanks_xml",
            "welcome_screen_xml",
            "welcome_tour_popup_xml",
        ],
    },
    Deferred {
        bundle: MODERATION_BUNDLE,
        layouts: &[
            "evidence_frame_xml",
            "issue_browser_xml",
            "issue_handler_xml",
            "modact_summary_xml",
            "new_moderation_tool_xml",
            "roomtool_frame_xml",
            "roomvisits_frame_xml",
            "send_msgs_xml",
            "start_panel_xml",
            "user_info_frame_xml",
            "user_info_xml",
            "userclassification_frame_xml",
        ],
    },
];
