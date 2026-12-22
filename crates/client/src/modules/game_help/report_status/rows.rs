use std::rc::Rc;

use proto::messages::{Appeal, CfhReport};

use crate::modules::game_help::dates::day;
use crate::windows::table::{Cell, TableRow};

const DELETED_COLOR: u32 = 13_762_560;
const INFO_ICON: &str = "icons_info_grey";
const NO_DATE: &str = "-";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub report: Rc<CfhReport>,
    reason: String,
    status: String,
    account: Option<String>,
    deleted: String,
}

impl Row {
    pub fn new(texts: impl Fn(&str) -> Option<String>, report: CfhReport) -> Self {
        let text = |key: &str| texts(key).unwrap_or_else(|| key.to_owned());
        Self {
            reason: text(&format!("help.cfh.topic.{}", report.topic)),
            status: text(status_key(&report)),
            account: Some(report.account.clone()).filter(|name| !name.is_empty()),
            deleted: texts("report.status.deleted").unwrap_or_else(|| "Deleted".to_owned()),
            report: Rc::new(report),
        }
    }
}

fn status_key(report: &CfhReport) -> &'static str {
    match (report.appeal, report.closed_ms) {
        (Appeal::Pending, _) => "report.status.state.appealed",
        (_, Some(_)) => "report.status.state.decided",
        (_, None) => "report.status.state.pending",
    }
}

impl TableRow for Row {
    fn id(&self) -> String {
        self.report.id.to_string()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(day(self.report.created_ms)),
            1 => match &self.account {
                Some(name) => Cell::text(name.clone()),
                None => Cell::text(self.deleted.clone()).colored(DELETED_COLOR),
            },
            2 => Cell::text(self.reason.clone()),
            _ if self.account.is_some() => Cell::text(self.status.clone()).with_button(INFO_ICON),
            _ => Cell::text(self.status.clone()),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub created_key: &'static str,
    pub created: String,
    pub decided: String,
    pub action_key: &'static str,
    pub explanation_key: Option<&'static str>,
    pub may_appeal: bool,
}

impl Details {
    pub fn of(report: &CfhReport) -> Self {
        let appealed = report.appeal != Appeal::None;
        let resolved = if appealed { report.appeal_resolved_ms } else { report.closed_ms };
        let action_key = match (resolved, report.sanctioned) {
            (None, _) => "report.status.info.sanction_pending",
            (Some(_), true) => "report.status.info.action",
            (Some(_), false) => "report.status.info.no_action",
        };
        Self {
            created_key: if appealed { "report.status.info.appealed" } else { "report.status.info.reported" },
            created: day(if appealed { report.appealed_ms } else { report.created_ms }),
            decided: resolved.map_or_else(|| NO_DATE.to_owned(), day),
            action_key,
            explanation_key: resolved.map(|_| explanation(report)),
            may_appeal: !appealed && resolved.is_some() && !report.sanctioned,
        }
    }
}

fn explanation(report: &CfhReport) -> &'static str {
    match (report.appeal, report.automatic, report.sanctioned) {
        (Appeal::Action, ..) => "report.status.info.appeal.action",
        (Appeal::NoAction, ..) => "report.status.info.appeal.no_action",
        (_, true, true) => "report.status.info.auto_moderated.action",
        (_, true, false) => "report.status.info.auto_moderated.no_action",
        (_, false, true) => "report.status.info.manually_moderated.action",
        (_, false, false) => "report.status.info.manually_moderated.no_action",
    }
}

#[cfg(test)]
pub fn sample(appeal: Appeal, closed: bool, sanctioned: bool) -> CfhReport {
    CfhReport {
        id: 4,
        created_ms: 86_400_000 * 40,
        message: "spam".into(),
        topic: 9,
        account: "Someone".into(),
        closed_ms: closed.then_some(86_400_000 * 41),
        sanctioned,
        automatic: false,
        appeal,
        appealed_ms: 86_400_000 * 42,
        appeal_resolved_ms: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_decided_report_without_action_may_be_appealed() {
        assert!(Details::of(&sample(Appeal::None, true, false)).may_appeal);
        assert!(!Details::of(&sample(Appeal::None, true, true)).may_appeal);
        assert!(!Details::of(&sample(Appeal::None, false, false)).may_appeal);
        assert!(!Details::of(&sample(Appeal::Pending, true, false)).may_appeal);
    }

    #[test]
    fn a_pending_appeal_hides_the_first_decision() {
        let details = Details::of(&sample(Appeal::Pending, true, false));
        assert_eq!((details.created_key, details.decided.as_str()), ("report.status.info.appealed", NO_DATE));
        assert_eq!((details.action_key, details.explanation_key), ("report.status.info.sanction_pending", None));
        let details = Details::of(&sample(Appeal::None, true, true));
        assert_eq!(details.explanation_key, Some("report.status.info.manually_moderated.action"));
    }

    #[test]
    fn deleted_accounts_lose_their_information_button() {
        let row = Row::new(|_| None, sample(Appeal::None, true, false));
        assert_eq!((row.cell(3).text.as_str(), row.cell(3).button), ("report.status.state.decided", Some(INFO_ICON)));
        let gone = Row::new(|_| None, CfhReport { account: String::new(), ..sample(Appeal::Pending, true, false) });
        assert_eq!((gone.cell(1).text.as_str(), gone.cell(1).color, gone.cell(3).button), ("Deleted", DELETED_COLOR, None));
        assert_eq!(gone.cell(3).text, "report.status.state.appealed");
    }
}
