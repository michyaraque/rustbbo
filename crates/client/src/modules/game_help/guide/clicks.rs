use proto::messages::ReviewVote;

use super::session::Stage;
use crate::modules::game_help::panel::{has, is_close};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Duty,
    Tours,
    Help,
    Reviews,
    Skills,
    Create,
    Accept,
    Skip,
    Visit,
    Invite,
    Report,
    Resolve,
    CancelRequest,
    GuideProfile,
    Recommend(bool),
    Resubmit,
    Dismiss,
    Vote(ReviewVote),
    Leave,
}

pub fn classify(stage: Stage, path: &[String]) -> Option<Click> {
    if is_close(path) {
        return Some(Click::Close);
    }
    let buttons: &[(&str, Click)] = match stage {
        Stage::Closed => &[],
        Stage::GuideTool => &[
            ("guide_tool_duty", Click::Duty),
            ("handle_guide_tickets", Click::Tours),
            ("handle_helper_tickets", Click::Help),
            ("handle_guardian_tickets", Click::Reviews),
            ("guide_tool_talent", Click::Skills),
        ],
        Stage::UserCreate => &[("create_button", Click::Create), ("cancel_link", Click::Close)],
        Stage::GuideAccept | Stage::ReviewAccept => &[("accept_button", Click::Accept), ("skip_link", Click::Skip)],
        Stage::GuideOngoing => &[
            ("visit_button", Click::Visit),
            ("invite_button", Click::Invite),
            ("report_link", Click::Report),
            ("close_link", Click::Resolve),
        ],
        Stage::UserOngoing => {
            &[("guide_name_link", Click::GuideProfile), ("report_guide_link", Click::Report), ("close_link", Click::Resolve)]
        }
        Stage::UserPending => &[("cancel_button", Click::CancelRequest)],
        Stage::GuideClosed => &[("close_button", Click::Close), ("report_link", Click::Report)],
        Stage::UserFeedback => &[
            ("guide_name_link", Click::GuideProfile),
            ("report_guide_link", Click::Report),
            ("positive_button", Click::Recommend(true)),
            ("negative_button", Click::Recommend(false)),
        ],
        Stage::UserDisconnected => {
            &[("guide_name_link", Click::GuideProfile), ("report_guide_link", Click::Report), ("resubmit_button", Click::Resubmit)]
        }
        Stage::UserThanks | Stage::Error | Stage::Rejected | Stage::ReviewWaiting | Stage::ReviewResults => {
            &[("close_button", Click::Dismiss)]
        }
        Stage::ReviewGathering => &[("close_link", Click::Leave)],
        Stage::ReviewVote => &[
            ("close_link", Click::Leave),
            ("vote_ok", Click::Vote(ReviewVote::Fine)),
            ("vote_bad", Click::Vote(ReviewVote::Bad)),
            ("vote_very_bad", Click::Vote(ReviewVote::VeryBad)),
        ],
    };
    buttons.iter().find(|(name, _)| has(path, name)).map(|&(_, click)| click)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_only_answers_in_its_stage() {
        let path = |name: &str| vec![String::new(), name.to_owned()];
        assert_eq!(classify(Stage::GuideAccept, &path("accept_button")), Some(Click::Accept));
        assert_eq!(classify(Stage::GuideOngoing, &path("accept_button")), None);
        assert_eq!(classify(Stage::GuideOngoing, &path("close_link")), Some(Click::Resolve));
        assert_eq!(classify(Stage::ReviewVote, &path("close_link")), Some(Click::Leave));
        assert_eq!(classify(Stage::ReviewVote, &path("vote_very_bad")), Some(Click::Vote(ReviewVote::VeryBad)));
        assert_eq!(classify(Stage::GuideTool, &path("header_button_close")), Some(Click::Close));
    }
}
