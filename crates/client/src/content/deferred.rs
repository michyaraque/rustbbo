pub const MODERATION_BUNDLE: &str = "moderation-com";

pub struct Deferred {
    pub bundle: &'static str,
    pub layouts: &'static [&'static str],
}

pub const DEFERRED: &[Deferred] = &[Deferred {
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
}];
