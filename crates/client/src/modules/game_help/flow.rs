#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Start,
    Help,
    Users,
    Reason,
    Topic,
    Message,
    Chat,
    Summary,
}

pub const TOGGLED: [&str; 9] = [
    "start_container",
    "help_container",
    "users_container",
    USER_DATA,
    "reason_container",
    "message_container",
    "chat_container",
    BACK_BUTTON,
    "summary_container",
];

pub const USER_DATA: &str = "user";
pub const BACK_BUTTON: &str = "back_button";
pub const CONTINUE_BUTTON: &str = "continue_button";

impl Container {
    pub fn node(self) -> &'static str {
        match self {
            Self::Start => "start_container",
            Self::Help => "help_container",
            Self::Users => "users_container",
            Self::Reason | Self::Topic => "reason_container",
            Self::Message => "message_container",
            Self::Chat => "chat_container",
            Self::Summary => "summary_container",
        }
    }

    pub fn needs_continue(self) -> bool {
        matches!(self, Self::Users | Self::Message | Self::Chat)
    }

    pub fn needs_user_data(self) -> bool {
        matches!(self, Self::Reason | Self::Message | Self::Chat | Self::Summary)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    Default,
    Room,
    InstantMessage,
    Photo,
    ForumThread,
    ForumMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackStep {
    Show(Container),
    Reasons,
    UsersOrStart,
}

pub fn back(current: Container) -> BackStep {
    match current {
        Container::Reason => BackStep::Show(Container::Chat),
        Container::Topic | Container::Message => BackStep::Reasons,
        Container::Chat => BackStep::UsersOrStart,
        Container::Summary => BackStep::Show(Container::Message),
        _ => BackStep::Show(Container::Start),
    }
}

pub fn back_visible(current: Container, kind: ReportKind) -> bool {
    match (current, kind) {
        (Container::Start, _) => false,
        (_, ReportKind::InstantMessage) => current != Container::Chat,
        (_, ReportKind::Room | ReportKind::Photo | ReportKind::ForumThread | ReportKind::ForumMessage) => current != Container::Reason,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_walks_the_report_steps_in_reverse() {
        assert_eq!(back(Container::Summary), BackStep::Show(Container::Message));
        assert_eq!(back(Container::Message), BackStep::Reasons);
        assert_eq!(back(Container::Topic), BackStep::Reasons);
        assert_eq!(back(Container::Reason), BackStep::Show(Container::Chat));
        assert_eq!(back(Container::Chat), BackStep::UsersOrStart);
        assert_eq!(back(Container::Help), BackStep::Show(Container::Start));
    }

    #[test]
    fn room_reports_start_at_the_reasons() {
        assert!(!back_visible(Container::Start, ReportKind::Default));
        assert!(back_visible(Container::Reason, ReportKind::Default));
        assert!(!back_visible(Container::Reason, ReportKind::Room));
        assert!(back_visible(Container::Message, ReportKind::Room));
        assert!(!back_visible(Container::Reason, ReportKind::Photo));
        assert!(!back_visible(Container::Reason, ReportKind::ForumThread) && back_visible(Container::Topic, ReportKind::ForumMessage));
        assert!(!back_visible(Container::Chat, ReportKind::InstantMessage));
        assert!(back_visible(Container::Reason, ReportKind::InstantMessage));
        assert!(Container::Chat.needs_continue() && !Container::Summary.needs_continue());
        assert!(Container::Summary.needs_user_data() && !Container::Users.needs_user_data());
    }
}
