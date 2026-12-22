use proto::messages::{GuideParty, GuideTicket};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Undecided,
    Guide,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Closed,
    Error,
    Rejected,
    UserCreate,
    UserPending,
    UserOngoing,
    UserFeedback,
    UserThanks,
    UserDisconnected,
    GuideTool,
    GuideAccept,
    GuideOngoing,
    GuideClosed,
    ReviewAccept,
    ReviewGathering,
    ReviewVote,
    ReviewWaiting,
    ReviewResults,
}

impl Stage {
    pub const fn view(self) -> &'static str {
        match self {
            Self::Closed => "",
            Self::Error => "error_window",
            Self::Rejected => "rejected_window",
            Self::UserCreate => "user_create",
            Self::UserPending => "user_pending",
            Self::UserOngoing => "user_ongoing",
            Self::UserFeedback => "user_feedback",
            Self::UserThanks => "user_thanks",
            Self::UserDisconnected => "user_guide_disconnected",
            Self::GuideTool => "guide_tool",
            Self::GuideAccept => "guide_accept",
            Self::GuideOngoing => "guide_ongoing",
            Self::GuideClosed => "guide_closed",
            Self::ReviewAccept => "guardian_chat_review_accept",
            Self::ReviewGathering => "guardian_chat_review_wait_for_voters",
            Self::ReviewVote => "guardian_chat_review_vote",
            Self::ReviewWaiting => "guardian_chat_review_wait_for_results",
            Self::ReviewResults => "guardian_chat_review_results",
        }
    }

    pub const fn closable(self) -> bool {
        matches!(
            self,
            Self::Error
                | Self::Rejected
                | Self::UserCreate
                | Self::UserThanks
                | Self::UserDisconnected
                | Self::GuideTool
                | Self::GuideClosed
                | Self::ReviewWaiting
                | Self::ReviewResults
        )
    }

    pub const fn is_ongoing(self) -> bool {
        matches!(self, Self::UserOngoing | Self::GuideOngoing)
    }

    const fn is_review(self) -> bool {
        matches!(self, Self::ReviewAccept | Self::ReviewGathering | Self::ReviewVote | Self::ReviewWaiting | Self::ReviewResults)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub role: Role,
    pub stage: Stage,
    pub ticket: GuideTicket,
    pub description: String,
    pub requester: GuideParty,
    pub guide: GuideParty,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            role: Role::default(),
            stage: Stage::default(),
            ticket: GuideTicket::NewUserTour,
            description: String::new(),
            requester: GuideParty::default(),
            guide: GuideParty::default(),
        }
    }
}

impl Session {
    pub fn is_active(&self) -> bool {
        self.is_user() || self.is_guide() || self.stage.is_review()
    }

    pub fn is_user(&self) -> bool {
        self.role == Role::User && matches!(self.stage, Stage::UserCreate | Stage::UserPending | Stage::UserOngoing | Stage::UserFeedback)
    }

    pub fn is_guide(&self) -> bool {
        self.role == Role::Guide && matches!(self.stage, Stage::GuideAccept | Stage::GuideOngoing | Stage::GuideClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_active_only_in_the_stages_of_its_role() {
        let session = |role: Role, stage: Stage| Session { role, stage, ..Session::default() };
        assert!(session(Role::User, Stage::UserPending).is_user());
        assert!(!session(Role::Guide, Stage::UserPending).is_active());
        assert!(session(Role::Guide, Stage::GuideClosed).is_guide());
        assert!(!session(Role::User, Stage::UserDisconnected).is_active());
        assert!(!session(Role::User, Stage::GuideTool).is_active());
        assert!(session(Role::Undecided, Stage::ReviewVote).is_active());
    }
}
