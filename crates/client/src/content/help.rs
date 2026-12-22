use ui::layout::Layout;

pub const NOTIFICATIONS_BUNDLE: &str = "notifications-com";
pub const HELP_BUNDLE: &str = "help-com";

pub struct NotificationLayouts {
    pub bubble: Layout,
    pub wired: Layout,
    pub friend_online: Layout,
    pub motd: Layout,
    pub motd_item: Layout,
    pub popup: Layout,
    pub config: String,
}

pub struct HelpLayouts {
    pub topics_flow: Layout,
    pub reporter_feedback: Layout,
}

type Parse<'a> = &'a dyn Fn(&str) -> Result<Layout, String>;

impl NotificationLayouts {
    pub fn load(parse: Parse, config: String) -> Result<Self, String> {
        Ok(Self {
            bubble: parse("layout_notification_xml")?,
            wired: parse("layout_notification_wired_xml")?,
            friend_online: parse("layout_notification_friendonline_xml")?,
            motd: parse("motd_notification_xml")?,
            motd_item: parse("motd_notification_item_xml")?,
            popup: parse("layout_notification_popup_xml")?,
            config,
        })
    }
}

impl HelpLayouts {
    pub fn load(parse: Parse) -> Result<Self, String> {
        Ok(Self { topics_flow: parse("topics_flow_help_xml")?, reporter_feedback: parse("chat_review_reporter_feedback_xml")? })
    }
}
