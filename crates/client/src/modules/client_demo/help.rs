use proto::messages::{
    Appeal, CfhReport, GuideChatLine, GuideOnDutyStatus, GuideParty, GuideReportingStatus, GuideRoomInvitation, GuideSessionAttached,
    GuideSessionCreate, GuideSessionOnDutyUpdate, GuideSessionStarted, GuideTicket, PendingGuideTicket, PostQuizAnswers, Quiz, Sanction,
    SanctionKind,
};
use proto::wire::Reader;

use super::room::Sink;
use crate::host::ToolbarIcon;
use crate::session::notification::HelpRequest;
use crate::session::welcome::{Anchor, Side, Target, WelcomePrompt};

pub const HANDLED: [&str; 18] = [
    "GetMySanctionStatus",
    "GetCfhMyReportStatus",
    "AppealCfh",
    "GetQuizQuestions",
    "PostQuizAnswers",
    "GuideSessionOnDutyUpdate",
    "GuideSessionCreate",
    "GuideSessionGuideDecides",
    "GuideSessionMessage",
    "GuideSessionGetRequesterRoom",
    "GuideSessionInviteRequester",
    "GuideSessionRequesterCancels",
    "GuideSessionResolved",
    "GuideSessionFeedback",
    "GuideSessionReport",
    "GetPendingCallsForHelp",
    "DeletePendingCallsForHelp",
    "ChatReviewGuideVote",
];

const OWN: (i32, &str, &str) = (1, "Demo", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62");
const HELPER: (i32, &str, &str) = (7001, "HelperOfTheDemo", "hr-515-45.hd-600-1.ch-635-70.lg-716-66.sh-735-68");
const DAY_MS: i64 = 86_400_000;
const REPORT_EPOCH_MS: i64 = 978_307_200_000;
const GUEST_ROOM: i32 = 2;
const RECORD: &str = "2001-01-01 10:00:00;0;you all smell\r2001-01-01 10:00:04;1;that is not nice\r2001-01-01 10:00:09;0;so what\r2001-01-01 10:00:12;0;go away\r2001-01-01 10:00:20;2;please stop";

type Sent = Result<(), String>;

pub fn linked(link: &str) -> Option<HelpRequest> {
    let prompt = |anchor: Anchor, text: &'static str, side: Side, target: Option<Target>| {
        HelpRequest::Welcome(WelcomePrompt { anchor, text, side, target })
    };
    Some(match link.strip_prefix("demo/help/")? {
        "way" => HelpRequest::Way,
        "safety" => HelpRequest::SafetyBooklet,
        "question" => HelpRequest::Guide(GuideTicket::Instructions),
        "tour" => HelpRequest::Guide(GuideTicket::UserTour),
        "sanctions" => HelpRequest::Sanctions,
        "reports" => HelpRequest::ReportStatus,
        "prompt" => prompt(Anchor::Icon(ToolbarIcon::Navigator), "new.user.promo.social", Side::Left, Some(Target::Navigator)),
        "group" => prompt(Anchor::RoomGroup, "new.user.promo.group", Side::Right, None),
        _ => return None,
    })
}

#[derive(Default)]
pub struct DemoHelp {
    on_duty: bool,
    pending: bool,
    ticket: Option<GuideTicket>,
}

fn party((id, name, figure): (i32, &str, &str)) -> GuideParty {
    GuideParty { id, name: name.into(), figure: figure.into() }
}

fn sanctions() -> [Sanction; 2] {
    let muted = Sanction {
        current: SanctionKind { name: "MUTE".into(), hours: 1, probation_days: 7 },
        description: "You were muted for one invented hour in the demo hotel.".into(),
        gradual: true,
        probation_hours_left: 100,
        next: SanctionKind { name: "BAN".into(), hours: 72, probation_days: 30 },
    };
    let warned = Sanction { description: "Your invented room name was changed by the demo moderators.".into(), ..Sanction::default() };
    [muted, warned]
}

fn reports() -> Vec<CfhReport> {
    let report = |id: i64, topic: i32, account: &str| CfhReport {
        id,
        created_ms: REPORT_EPOCH_MS + id * DAY_MS,
        message: "An invented report".into(),
        topic,
        account: account.into(),
        closed_ms: Some(REPORT_EPOCH_MS + (id + 1) * DAY_MS),
        sanctioned: false,
        automatic: false,
        appeal: Appeal::None,
        appealed_ms: 0,
        appeal_resolved_ms: None,
    };
    let mut reports = vec![
        report(1, 6, "DemoTroll"),
        CfhReport { sanctioned: true, automatic: true, ..report(2, 9, "DemoSpammer") },
        CfhReport { closed_ms: None, ..report(3, 14, "DemoScammer") },
        CfhReport { appeal: Appeal::Pending, appealed_ms: REPORT_EPOCH_MS + 9 * DAY_MS, ..report(4, 9, "DemoShouter") },
        report(5, 6, ""),
    ];
    reports.extend((6..16).map(|id| report(id, 9, "DemoCrowd")));
    reports
}

impl DemoHelp {
    fn attach(&mut self, out: &mut impl Sink, as_guide: bool, ticket: GuideTicket, description: &str) -> Sent {
        self.ticket = Some(ticket);
        let attached = GuideSessionAttached { as_guide, ticket, description: description.into(), wait_seconds: 45 };
        out.send("GuideSessionAttached", |w| attached.write(w))
    }

    fn start(&self, out: &mut impl Sink, requester: (i32, &str, &str), guide: (i32, &str, &str)) -> Sent {
        out.send("GuideSessionStarted", |w| GuideSessionStarted { requester: party(requester), guide: party(guide) }.write(w))
    }

    fn end(out: &mut impl Sink, reason: i32) -> Sent {
        out.send("GuideSessionEnded", |w| {
            w.int(reason);
        })
    }

    fn line(out: &mut impl Sink, text: &str, sender_id: i32) -> Sent {
        out.send("GuideSessionMessage", |w| GuideChatLine { text: text.into(), sender_id }.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
        match name {
            "GetMySanctionStatus" => out.send("MySanctionStatus", |w| {
                let sanctions = sanctions();
                w.int(sanctions.len() as i32);
                sanctions.iter().for_each(|sanction| sanction.write(w));
            }),
            "GetCfhMyReportStatus" => out.send("MyCfhReportStatus", |w| {
                let reports = reports();
                w.int(reports.len() as i32);
                reports.iter().for_each(|report| report.write(w));
            }),
            "GetQuizQuestions" => {
                let quiz = Quiz { code: r.string().unwrap_or_default(), questions: vec![1, 2, 3, 4, 5] };
                out.send("QuizData", |w| quiz.write(w))
            }
            "PostQuizAnswers" => {
                let answers = PostQuizAnswers::parse(r).map_err(|e| e.to_string())?;
                let wrong = answers.answers.iter().zip(1..).filter(|(answer, _)| **answer != 0).map(|(_, id)| id).collect();
                out.send("QuizResults", |w| Quiz { code: answers.code, questions: wrong }.write(w))
            }
            "GuideSessionOnDutyUpdate" => {
                self.on_duty = GuideSessionOnDutyUpdate::parse(r).is_ok_and(|update| update.on_duty);
                let status = GuideOnDutyStatus { on_duty: self.on_duty, guides: 3, helpers: 12, guardians: 5 };
                out.send("GuideOnDutyStatus", |w| status.write(w))
            }
            "GuideSessionCreate" => {
                let create = GuideSessionCreate::parse(r).map_err(|e| e.to_string())?;
                self.attach(out, false, create.ticket, &create.description)
            }
            "GuideSessionGuideDecides" => match r.bool() {
                Ok(true) => self.start(out, HELPER, OWN),
                _ => out.send("GuideSessionDetached", |_| {}),
            },
            "GuideSessionMessage" => {
                Self::line(out, &r.string().unwrap_or_default(), OWN.0)?;
                Self::line(out, "An invented answer from the other side.", HELPER.0)
            }
            "GuideSessionGetRequesterRoom" => out.send("GuideSessionRequesterRoom", |w| {
                w.int(0);
            }),
            "GuideSessionInviteRequester" => {
                out.send("GuideSessionInvitedToGuideRoom", |w| GuideRoomInvitation { room_id: 1, room_name: "Demo".into() }.write(w))
            }
            "GuideSessionResolved" => Self::end(out, 2),
            "GuideSessionRequesterCancels" | "GuideSessionFeedback" | "GuideSessionReport" => out.send("GuideSessionDetached", |_| {}),
            "GetPendingCallsForHelp" => out.send("CallForHelpPendingCalls", |w| {
                w.int(i32::from(self.pending));
                if self.pending {
                    w.str("1").str("").str("An invented call for help that nobody answered yet.");
                }
            }),
            "DeletePendingCallsForHelp" => {
                self.pending = false;
                out.send("CallForHelpPendingCallsDeleted", |_| {})
            }
            "ChatReviewGuideVote" => out.send("ChatReviewSessionVotingStatus", |w| {
                w.int(3).int(1).int(0).int(5);
            }),
            _ => Ok(()),
        }
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let pending = |ticket: GuideTicket, is_guide: bool| PendingGuideTicket {
            ticket,
            seconds_ago: 300,
            is_guide,
            party_name: HELPER.1.into(),
            party_figure: HELPER.2.into(),
            description: "Where can I find the invented demo pool?".into(),
            room_name: "Demo".into(),
        };
        let mut status = |ticket: PendingGuideTicket| out.send("GuideReportingStatus", |w| GuideReportingStatus::write_pending(&ticket, w));
        match text.trim() {
            ":pending guide" => status(pending(GuideTicket::UserTour, true))?,
            ":pending tour" => status(pending(GuideTicket::UserTour, false))?,
            ":pending question" => status(pending(GuideTicket::Instructions, false))?,
            ":pending bully" => status(pending(GuideTicket::BullyReport, false))?,
            ":pending calls" => self.pending = true,
            ":guide question" => self.attach(out, true, GuideTicket::Instructions, "How do I trade an invented chair?")?,
            ":guide tour" => self.attach(out, true, GuideTicket::UserTour, "Please, show me the demo hotel.")?,
            ":guide start" => self.start(out, OWN, HELPER)?,
            ":guide talk" => {
                Self::line(out, "Hello! What can I do for you?", HELPER.0)?;
                Self::line(out, "Take your time.", HELPER.0)?;
                let invitation = GuideRoomInvitation { room_id: GUEST_ROOM, room_name: "Demo".into() };
                out.send("GuideSessionInvitedToGuideRoom", |w| invitation.write(w))?;
                out.send("GuideSessionPartnerIsTyping", |w| {
                    w.bool(true);
                })?;
            }
            ":guide end" => Self::end(out, 1)?,
            ":guide lost" => Self::end(out, 0)?,
            ":guide error" => out.send("GuideSessionError", |w| {
                w.int(0);
            })?,
            ":guide reject" => out.send("GuideSessionError", |w| {
                w.int(1);
            })?,
            ":review" => out.send("ChatReviewSessionOfferedToGuide", |w| {
                w.int(30);
            })?,
            ":review start" => out.send("ChatReviewSessionStarted", |w| {
                w.int(90).str(RECORD);
            })?,
            ":review results" => out.send("ChatReviewSessionResults", |w| {
                w.int(1).int(1).int(3).int(1).int(3).int(4);
            })?,
            ":caution" => out.send("ModeratorCaution", |w| {
                w.str("This is an invented caution for the demo hotel.").str("");
            })?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::protocol::Protocol;

    #[test]
    fn every_handled_message_exists() {
        let protocol = Protocol::of_hotel("com");
        for name in HANDLED {
            assert!(protocol.composer_id(name).is_some(), "{name}");
        }
    }
}
