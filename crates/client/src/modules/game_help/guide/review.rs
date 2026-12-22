use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, civil};
use proto::messages::VoteStatus;
use ui::layout::Node;

use crate::content::localization::fill;
use crate::host::State;
use crate::modules::game_help::panel::{AGO, Panel, friendly};

const OUTCOME: &str = "guide.bully.request.guide.results.outcome.";
const DECISION: &str = "help_chat_review_decision_";
const GATHERING: &str = "help_chat_review_progress_big_";
const GATHERING_FRAMES: usize = 4;
const WAITING_FRAMES: usize = 2;
const SUSPECT_KEY: &str = "guide.bully.request.guide.vote.perpetrator";
const WITNESS_KEY: &str = "guide.bully.request.guide.vote.anonymous";
const SUSPECT: i32 = 0;
const INCIDENT_THRESHOLD: f64 = 3.0;
const ITEMLIST: &str = "_ITEMLIST";
const VOTES: [&str; 3] = ["vote_ok", "vote_bad", "vote_very_bad"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remark {
    pub user: i32,
    pub text: String,
}

fn escaped(text: &str) -> String {
    text.replace('<', "&lt;").replace('>', "&gt;")
}

pub fn remarks(record: &str) -> Vec<Remark> {
    let mut remarks: Vec<Remark> = Vec::new();
    for line in record.split('\r') {
        let mut fields = line.split(';');
        let (Some(_), Some(user), Some(text)) = (fields.next(), fields.next(), fields.next()) else { continue };
        let Ok(user) = user.trim().parse() else { continue };
        let text = escaped(text);
        match remarks.last_mut().filter(|last| last.user == user) {
            Some(last) => {
                last.text.push('\n');
                last.text.push_str(&text);
            }
            None => remarks.push(Remark { user, text }),
        }
    }
    remarks
}

pub fn incident(record: &str) -> Option<DateTime> {
    let stamp = record.split_once(';')?.0;
    let mut numbers = stamp.split(|c: char| !c.is_ascii_digit()).filter(|part| !part.is_empty()).map(|part| part.parse::<i16>().ok());
    let mut next = || numbers.next().flatten();
    let (year, month, day) = (next()?, next()?, next()?);
    let (hour, minute, second) = (next()?, next()?, next()?);
    let small = |number: i16| i8::try_from(number).ok();
    civil::DateTime::new(year, small(month)?, small(day)?, small(hour)?, small(minute)?, small(second)?, 0).ok()
}

fn seconds_since(moment: DateTime) -> f64 {
    let then = moment.to_zoned_datetime(TimeZone::system()).map(|zoned| zoned.timestamp()).unwrap_or(Timestamp::UNIX_EPOCH);
    Timestamp::now().duration_since(then).as_secs_f64()
}

pub fn show_record(state: &mut State, panel: &mut Panel, record: &str) {
    let ago = friendly(state, incident(record).map_or(0.0, seconds_since), AGO, INCIDENT_THRESHOLD);
    panel.caption("incident_time", format!("({ago})"));
    let Some(boot) = state.boot.clone() else { return };
    let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
    let (suspect, witness) = (text(SUSPECT_KEY), text(WITNESS_KEY));
    let Some(list) = panel.window.node_mut("chatlog").and_then(|list| list.find_tag_mut(ITEMLIST)) else { return };
    let templates = std::mem::take(&mut list.children);
    let template = |name: &str| templates.iter().find(|node| *node.name == *name).cloned().unwrap_or_default();
    let (reported, other) = (template("reported_user_template"), template("other_user_template"));
    let mut lines = Vec::new();
    for (index, remark) in remarks(record).into_iter().enumerate() {
        let reported_user = remark.user == SUSPECT;
        let mut node = if reported_user { reported.clone() } else { other.clone() };
        let slot = format!("remark_{index}");
        if let Some(message) = node.find_mut("message") {
            message.name = slot.as_str().into();
        }
        let name = if reported_user { suspect.clone() } else { fill(&witness, "id", &remark.user.to_string()) };
        lines.push((slot, format!("<b>{name}:</b> {}", remark.text.replace('\n', "<br>"))));
        list.children.push(node);
    }
    for (slot, html) in lines {
        panel.html(state, &slot, &html);
    }
}

const fn key(status: VoteStatus) -> &'static str {
    match status {
        VoteStatus::Waiting => "waiting",
        VoteStatus::Fine => "ok",
        VoteStatus::Bad => "bad",
        VoteStatus::VeryBad => "very_bad",
        VoteStatus::NoVote => "refused",
        VoteStatus::Searching => "searching",
    }
}

fn outcome(state: &State, key: &str) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(&format!("{OUTCOME}{key}"))).unwrap_or_default()
}

fn image(status: VoteStatus, frame: usize) -> String {
    match status {
        VoteStatus::Waiting | VoteStatus::Searching => format!("{DECISION}{}_{}", key(status), frame % WAITING_FRAMES + 1),
        _ => format!("{DECISION}{}", key(status)),
    }
}

fn set_image(node: Option<&mut Node>, asset: String) {
    if let Some(node) = node {
        node.vars.insert("asset_uri".into(), asset.into());
    }
}

pub fn show_result(state: &State, panel: &mut Panel, winning: VoteStatus) {
    let text = if winning == VoteStatus::NoVote { "inconclusive" } else { key(winning) };
    panel.caption("result_text", outcome(state, text));
    panel.image("result_image", format!("{DECISION}{}", key(winning)));
}

#[derive(Default)]
pub struct Votes {
    statuses: Vec<VoteStatus>,
    frame: usize,
}

impl Votes {
    pub fn show_own(&mut self, state: &State, panel: &mut Panel, vote: VoteStatus) {
        self.statuses.clear();
        panel.caption("vote_text", outcome(state, key(vote)));
        panel.image("vote_image", format!("{DECISION}{}", key(vote)));
    }

    pub fn show(&mut self, state: &State, panel: &mut Panel, statuses: Vec<VoteStatus>) {
        let Some(list) = panel.window.node_mut("results") else { return };
        let Some(own) = list.children.first().cloned() else { return };
        list.children.truncate(1);
        for (index, &status) in statuses.iter().enumerate() {
            let mut row = own.clone();
            if index + 1 == statuses.len() {
                row.take("vote_separator");
            }
            if let Some(text) = row.find_mut("vote_text") {
                text.caption = outcome(state, key(status));
            }
            set_image(row.find_mut("vote_image"), image(status, self.frame));
            list.children.push(row);
        }
        self.statuses = statuses;
        panel.resettle();
    }

    pub fn animate(&mut self, panel: &mut Panel, frame: usize) {
        if frame == self.frame {
            return;
        }
        self.frame = frame;
        if let Some(waiting) = panel.window.node_mut("waiting_animation") {
            set_image(Some(waiting), format!("{GATHERING}{}", frame % GATHERING_FRAMES + 1));
        }
        let moving = |status: &VoteStatus| matches!(status, VoteStatus::Waiting | VoteStatus::Searching);
        if !self.statuses.iter().any(moving) {
            return;
        }
        let Some(list) = panel.window.node_mut("results") else { return };
        for (row, &status) in list.children.iter_mut().skip(1).zip(&self.statuses).filter(|(_, status)| moving(status)) {
            set_image(row.find_mut("vote_image"), image(status, frame));
        }
    }
}

pub fn highlight_votes(panel: &mut Panel, hovered: Option<&str>, down: bool) {
    for vote in VOTES {
        let suffix = match (hovered == Some(vote), down) {
            (false, _) => "",
            (true, false) => "_over",
            (true, true) => "_down",
        };
        let button = panel.window.node_mut(vote).and_then(|region| region.children.first_mut());
        set_image(button, format!("help_chat_review_{vote}{suffix}"));
    }
}

pub fn vote_at(path: &[String]) -> Option<&'static str> {
    VOTES.into_iter().find(|vote| path.iter().any(|name| name == vote))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORD: &str = "2001-02-03 04:05:06;0;you <b>\r2001-02-03 04:05:07;0;again\r2001-02-03 04:05:08;2;stop; it\r\rbroken";

    #[test]
    fn consecutive_remarks_of_one_user_are_joined() {
        let shown = remarks(RECORD);
        assert_eq!(shown[0], Remark { user: 0, text: "you &lt;b&gt;\nagain".into() });
        assert_eq!(shown[1], Remark { user: 2, text: "stop".into() });
        assert_eq!(shown.len(), 2);
    }

    #[test]
    fn the_incident_starts_with_the_first_remark() {
        assert_eq!(incident(RECORD), Some(civil::date(2001, 2, 3).at(4, 5, 6, 0)));
        assert_eq!(incident("yesterday;0;hi"), None);
    }

    #[test]
    fn only_undecided_votes_are_animated() {
        assert_eq!(image(VoteStatus::Searching, 3), "help_chat_review_decision_searching_2");
        assert_eq!(image(VoteStatus::NoVote, 3), "help_chat_review_decision_refused");
        assert_eq!(vote_at(&["".to_owned(), "vote_very_bad".to_owned()]), Some("vote_very_bad"));
    }
}
