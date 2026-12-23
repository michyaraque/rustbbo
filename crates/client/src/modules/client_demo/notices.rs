use proto::messages::{CallForHelp, CallForHelpResult, CfhCategory, CfhTopic, NotificationDialog, write_motd};
use proto::wire::Reader;

use super::room::Sink;

const ALMA_INDEX: i32 = 2;
const CLOSE_RESOLVED: i32 = 3;
const TICKET_SENT: i32 = 0;
const DEMO_MUTE_SECONDS: i32 = 30;
const ALMA_LINES: [&str; 2] = ["this demo line can be reported", "and so can this one"];
const STYLE_SAMPLES: [(i32, &str); 6] = [
    (130, "Red team scores"),
    (200, "A red notification"),
    (222, "Correct answer"),
    (253, "Wired speaker line"),
    (37, "Ambassador here"),
    (2, "A bot with <b>bold</b> and <i>slanted</i> words"),
];

const MOTD: [&str; 2] = ["Welcome to the demo hotel.", "Messages of the day appear in this window."];

fn topic(name: &str, id: i32) -> CfhTopic {
    CfhTopic { name: name.into(), id, consequence: "mods".into() }
}

fn categories() -> Vec<CfhCategory> {
    vec![
        CfhCategory {
            name: "trolling_bad_behavior".into(),
            topics: vec![topic("bullying", 6), topic("trolling", 9), topic("inappropiate_room_group_event", 34)],
        },
        CfhCategory { name: "scamming".into(), topics: vec![topic("scamsites", 14)] },
    ]
}

pub fn send_topics(out: &mut impl Sink) -> Result<(), String> {
    let categories = categories();
    out.send("CfhTopicsInit", |w| {
        w.int(categories.len() as i32);
        for c in &categories {
            c.write(w);
        }
    })
}

pub fn call_for_help(out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
    let call = CallForHelp::parse(r).map_err(|e| e.to_string())?;
    log::info!("demo hotel: call for help on topic {} with {} chat lines", call.topic_id, call.chats.len());
    let dialog = NotificationDialog {
        kind: "cfh.created".into(),
        parameters: vec![("message".into(), "Your report was received by the demo hotel.".into())],
    };
    out.send("NotificationDialog", |w| dialog.write(w))
}

pub fn call_for_help_from_im(out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
    let (_, topic, user) = (r.string().map_err(|e| e.to_string())?, r.int().unwrap_or(0), r.int().unwrap_or(0));
    log::info!("demo hotel: instant message report on topic {topic} about user {user}");
    out.send("CallForHelpResult", |w| CallForHelpResult { result: 0, message: String::new() }.write(w))
}

pub fn command(out: &mut impl Sink, text: &str) -> Result<bool, String> {
    match text.trim() {
        ":cfh" => {
            out.send("CallForHelpReply", |w| {
                w.str("This is an invented reply from the demo moderators.");
            })?;
            out.send("IssueCloseNotification", |w| {
                w.int(CLOSE_RESOLVED).str("");
            })?;
        }
        ":feedback" => out.send("GuideTicketCreationResult", |w| {
            w.int(TICKET_SENT);
        })?,
        ":badge" => {
            out.send("BadgeReceived", |w| {
                w.int(91).str("ACH_Motto1").int(0).int(0);
            })?;
            out.send("AchievementNotification", |w| {
                w.int(0).int(2).int(92).str("ACH_Login2").int(10).int(5).int(0).int(1).int(4);
                w.str("ACH_Login1").str("identity").bool(false).int(0).int(0);
            })?;
        }
        ":motd" => out.send("MOTDNotification", |w| write_motd(w, &MOTD))?,
        ":alert" => out.send("Moderator", |w| {
            w.str("This is an invented moderation message for the demo hotel.").str("");
        })?,
        ":styles" => {
            for (style, line) in STYLE_SAMPLES {
                out.send("Chat", |w| {
                    w.int(ALMA_INDEX).str(line).int(0).int(style).int(0).int(0);
                })?;
            }
        }
        ":pettalk" => {
            for index in super::pets::room_pets() {
                out.send("Chat", |w| {
                    w.int(index).str("An invented bark").int(0).int(0).int(0).int(0);
                })?;
            }
        }
        ":flood" => {
            out.send("RemainingMutePeriod", |w| {
                w.int(DEMO_MUTE_SECONDS);
            })?;
            out.send("FloodControl", |w| {
                w.int(DEMO_MUTE_SECONDS);
            })?;
        }
        ":report" => {
            for line in ALMA_LINES {
                out.send("Chat", |w| {
                    w.int(ALMA_INDEX).str(line).int(0).int(0).int(0).int(0);
                })?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
