use assets::gamedata::Variables;
use ui::skin::State;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;

pub const COUNTDOWN: i32 = 5;
const NOTE_GAP: i32 = 10;
const BUTTON_GAP: i32 = 12;
const ACKNOWLEDGE: &str = "acknowledge";

pub fn remaining(elapsed: f32) -> i32 {
    COUNTDOWN - (elapsed.max(0.0) as i32).min(COUNTDOWN)
}

pub struct SafetyWarning {
    pub window: Window,
    pub elapsed: f32,
    shown: i32,
}

impl SafetyWarning {
    pub fn new(ui: &UiContent, texts: &Variables, cache: &mut TextCache, screen: (i32, i32)) -> Self {
        let mut window = crate::modal::window(ui.wired_ui.safety_warning.root.clone());
        if let Some(close) = window.root.find_tag_mut("close") {
            close.visible = false;
        }
        crate::windows::autosize(&mut window, ui, cache);
        let dialog = crate::modal::dialog_mut(&mut window).expect("modal dialog");
        let text_bottom = dialog.find("warning_text").map_or(0, |n| n.rect.y + n.rect.h);
        let note_bottom = match dialog.find_mut("session_note") {
            Some(n) => {
                n.rect.y = text_bottom + NOTE_GAP;
                n.rect.y + n.rect.h
            }
            None => text_bottom,
        };
        let button_bottom = match dialog.find_mut(ACKNOWLEDGE) {
            Some(b) => {
                b.rect.y = note_bottom + BUTTON_GAP;
                b.rect.y + b.rect.h
            }
            None => note_bottom,
        };
        let content_h = dialog.find_tag("_CONTENT").map_or(0, |c| c.rect.h);
        let (w, h) = (dialog.rect.w, dialog.rect.h + button_bottom + BUTTON_GAP - content_h);
        dialog.resize(w, h);
        window.arrange();
        crate::modal::fit(&mut window, screen);
        let mut warning = Self { window, elapsed: 0.0, shown: -1 };
        warning.tick(texts, 0.0);
        warning
    }

    pub fn tick(&mut self, texts: &Variables, dt: f32) {
        self.elapsed += dt;
        let left = remaining(self.elapsed);
        if left == self.shown {
            return;
        }
        self.shown = left;
        let caption = if left > 0 {
            texts.get("wired.ui.safety.countdown").unwrap_or_default().replace("%seconds%", &left.to_string())
        } else {
            texts.get("wired.ui.safety.acknowledge").unwrap_or_default()
        };
        self.window.caption(ACKNOWLEDGE, caption);
        if let Some(b) = self.window.root.find_mut(ACKNOWLEDGE) {
            b.state = if left > 0 { State::Disabled } else { State::Default };
        }
    }

    pub fn acknowledged(&self, path: &[String]) -> bool {
        remaining(self.elapsed) == 0 && path.iter().any(|p| p == ACKNOWLEDGE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_countdown_runs_five_seconds() {
        assert_eq!((remaining(0.0), remaining(0.9), remaining(1.0), remaining(4.99), remaining(5.0), remaining(60.0)), (5, 5, 4, 1, 0, 0));
    }
}
