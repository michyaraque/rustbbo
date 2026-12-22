use assets::gamedata::Variables;
use ui::skin::State;
use ui::window::Window;

use crate::content::UiContent;
use crate::content::localization::Params;
use crate::engine::text::TextCache;

const NOTE_GAP: i32 = 10;
const BUTTON_GAP: i32 = 12;
const CANCEL_GAP: i32 = 6;
const ACKNOWLEDGE: &str = "acknowledge";
const CANCEL: &str = "cancel";
const OPT_OUT_SECONDS: f32 = 5.0;
const PAUSE_SECONDS: f64 = 60.0;

#[derive(Debug, Default)]
pub struct Reminder {
    acknowledged: bool,
    paused_until: f64,
}

impl Reminder {
    pub fn is_due(&self, now: f64) -> bool {
        !self.acknowledged && now >= self.paused_until
    }

    pub fn acknowledge(&mut self) {
        self.acknowledged = true;
    }

    pub fn pause(&mut self, now: f64) {
        self.paused_until = now + PAUSE_SECONDS;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    Reminder,
    OptOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningClick {
    Accepted,
    Cancelled,
}

pub struct SafetyWarning {
    pub window: Window,
    pub kind: WarningKind,
    left: f32,
    shown: i32,
}

fn below(dialog: &mut ui::layout::Node, name: &str, top: i32) -> i32 {
    dialog.find_mut(name).map_or(top, |n| {
        n.rect.y = top;
        top + n.rect.h
    })
}

impl SafetyWarning {
    pub fn new(ui: &UiContent, texts: &Variables, cache: &mut TextCache, screen: (i32, i32), kind: WarningKind) -> Self {
        let mut window = crate::windows::modal::window(ui.wired_ui.safety_warning.root.clone());
        if let Some(close) = window.root.find_tag_mut("close") {
            close.visible = false;
        }
        if kind == WarningKind::OptOut {
            let text = |key: &str| texts.get(key).unwrap_or_default();
            if let Some(dialog) = crate::windows::modal::dialog_mut(&mut window) {
                dialog.set_caption(&text("wired.ui.safety.ignore.title"));
            }
            window.caption("warning_text", text("wired.ui.safety.ignore.message"));
            window.caption("session_note", text("wired.ui.safety.ignore.note"));
        }
        window.show(CANCEL, kind == WarningKind::OptOut);
        crate::windows::autosize(&mut window, ui, cache);
        let dialog = crate::windows::modal::dialog_mut(&mut window).expect("modal dialog");
        let text_bottom = dialog.find("warning_text").map_or(0, |n| n.rect.y + n.rect.h);
        let note_bottom = below(dialog, "session_note", text_bottom + NOTE_GAP);
        let accept_bottom = below(dialog, ACKNOWLEDGE, note_bottom + BUTTON_GAP);
        let cancel_bottom = below(dialog, CANCEL, accept_bottom + CANCEL_GAP);
        let bottom = if kind == WarningKind::OptOut { cancel_bottom } else { accept_bottom };
        let content_h = dialog.find_tag("_CONTENT").map_or(0, |c| c.rect.h);
        let (w, h) = (dialog.rect.w, dialog.rect.h + bottom + BUTTON_GAP - content_h);
        dialog.resize(w, h);
        window.arrange();
        crate::windows::modal::fit(&mut window, screen);
        let left = if kind == WarningKind::OptOut { OPT_OUT_SECONDS } else { 0.0 };
        let mut warning = Self { window, kind, left, shown: -1 };
        warning.refresh(texts);
        warning
    }

    pub fn update(&mut self, dt: f32, texts: &Variables) {
        if self.left > 0.0 {
            self.left -= dt;
            self.refresh(texts);
        }
    }

    fn refresh(&mut self, texts: &Variables) {
        let seconds = self.left.max(0.0).ceil() as i32;
        if seconds == self.shown {
            return;
        }
        self.shown = seconds;
        let text = |key: &str| texts.get(key).unwrap_or_default();
        let caption = match (self.kind, seconds) {
            (WarningKind::Reminder, _) => text("wired.ui.safety.acknowledge"),
            (WarningKind::OptOut, 0) => text("wired.ui.safety.ignore.confirm"),
            (WarningKind::OptOut, s) => text("wired.ui.safety.ignore.countdown").fill_param("seconds", &s.to_string()),
        };
        if let Some(button) = self.window.node_mut(ACKNOWLEDGE) {
            button.set_caption(&caption);
        }
        self.window.enable(ACKNOWLEDGE, seconds == 0);
    }

    pub fn clicked(&self, path: &[String]) -> Option<WarningClick> {
        let enabled = self.window.root.find(ACKNOWLEDGE).is_some_and(|n| n.state != State::Disabled);
        path.iter().rev().find_map(|name| match name.as_str() {
            ACKNOWLEDGE if enabled => Some(WarningClick::Accepted),
            CANCEL if self.kind == WarningKind::OptOut => Some(WarningClick::Cancelled),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_the_room_with_the_reminder_open_pauses_it_for_a_minute() {
        let mut reminder = Reminder::default();
        assert!(reminder.is_due(0.0));
        reminder.pause(100.0);
        assert!(!reminder.is_due(159.9));
        assert!(reminder.is_due(160.0));
        reminder.acknowledge();
        assert!(!reminder.is_due(1_000.0));
    }
}
