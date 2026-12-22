use proto::messages::{EmailStatus, TalentTask};

use super::texts::Texts;
use crate::widgets::badge;
use crate::windows::dialog::{Caret, show_input};
use crate::windows::view_panel::{Panel, has, is_close};

pub const VIEW: &str = "task_progress_dialog";
pub const TOUR_VIEW: &str = "tour_task_progress_dialog";
pub const EMAIL_FIELD: &str = "email_txt";
const TOUR: &str = "ACH_GuideAdvertisementReader1";
const EMAIL: &str = "ACH_EmailVerification1";
const EMAIL_SENT: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Errand {
    Way,
    GuideGroup,
    SafetyBooklet,
    Navigator,
    AvatarEditor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Act(Errand),
    ChangeEmail,
    EditEmail,
    TakeTour,
    DeclineTour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Task,
    Email,
    Tour,
}

impl Errand {
    fn of(badge: &str) -> Option<Self> {
        Some(match badge {
            "ACH_HabboWayGraduate1" => Self::Way,
            "ACH_GuideGroupMember1" => Self::GuideGroup,
            "ACH_SafetyQuizGraduate1" => Self::SafetyBooklet,
            "ACH_RoomEntry1" | "ACH_RoomEntry2" => Self::Navigator,
            "ACH_AvatarLooks1" => Self::AvatarEditor,
            _ => return None,
        })
    }
}

pub fn is_tour(task: &TalentTask) -> bool {
    task.badge == TOUR
}

pub struct TaskDialog {
    pub panel: Panel,
    pub badge: String,
    pub email: String,
    kind: Kind,
}

impl TaskDialog {
    pub fn tour(panel: Panel) -> Self {
        Self { panel, badge: TOUR.into(), email: String::new(), kind: Kind::Tour }
    }

    pub fn task(mut panel: Panel, task: &TalentTask, texts: &Texts, may_change_email: bool) -> Self {
        badge::build(&mut panel.window.root);
        panel.caption("instruction", texts.instruction(&task.badge));
        panel.caption("title", texts.achievement_name(&task.badge));
        let progress = texts.get("talent.track.task.progress.dialog.progress");
        panel.caption("progress_text", format!("{progress} {}/{}", task.score, task.total_score));
        if let Some(picture) = panel.window.node_mut("badge") {
            badge::show(picture, &task.badge);
        }
        let kind = if task.badge == EMAIL && may_change_email { Kind::Email } else { Kind::Task };
        let mut dialog = Self { panel, badge: task.badge.clone(), email: String::new(), kind };
        if kind == Kind::Email {
            dialog.show_email_result(None, String::new());
        }
        dialog
    }

    pub fn asks_for_email(&self) -> bool {
        self.kind == Kind::Email
    }

    pub fn closes_outside(&self) -> bool {
        self.kind != Kind::Tour
    }

    pub fn show_email_status(&mut self, status: EmailStatus) {
        if self.kind == Kind::Tour {
            return;
        }
        self.panel.show("unverified_container", !status.verified);
        self.panel.show("verified_txt", status.verified);
        self.email = status.email;
    }

    pub fn show_email_result(&mut self, result: Option<i32>, error: String) {
        if self.kind == Kind::Tour {
            return;
        }
        let failed = result.is_some_and(|result| result != EMAIL_SENT);
        self.panel.caption("error_txt", error);
        self.panel.show("error_txt", failed);
        self.panel.show("error_border", failed);
        self.panel.show("change_email_region", result.is_none());
        self.panel.show("changed_container", result == Some(EMAIL_SENT));
    }

    pub fn show_email(&mut self, caret: Caret) {
        if self.kind == Kind::Email {
            show_input(&mut self.panel.window, EMAIL_FIELD, &self.email, caret);
        }
    }

    pub fn click(&self, path: &[String]) -> Option<Click> {
        if is_close(path) {
            return Some(Click::Close);
        }
        match self.kind {
            Kind::Tour if has(path, "take_tour_button") => Some(Click::TakeTour),
            Kind::Tour if has(path, "decline_tour_region") => Some(Click::DeclineTour),
            Kind::Tour => None,
            Kind::Email if has(path, "change_email_region") => Some(Click::ChangeEmail),
            Kind::Email if has(path, EMAIL_FIELD) => Some(Click::EditEmail),
            Kind::Task | Kind::Email => Errand::of(&self.badge).filter(|_| has(path, "action_link")).map(Click::Act),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_task_has_its_errand() {
        assert_eq!(Errand::of("ACH_RoomEntry2"), Some(Errand::Navigator));
        assert_eq!(Errand::of("ACH_GuideGroupMember1"), Some(Errand::GuideGroup));
        assert_eq!(Errand::of("ACH_EmailVerification1"), None);
    }
}
