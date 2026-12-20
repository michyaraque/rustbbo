use assets::gamedata::Variables;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;

const NOTE_GAP: i32 = 10;
const BUTTON_GAP: i32 = 12;
const ACKNOWLEDGE: &str = "acknowledge";

pub struct SafetyWarning {
    pub window: Window,
}

impl SafetyWarning {
    pub fn new(ui: &UiContent, texts: &Variables, cache: &mut TextCache, screen: (i32, i32)) -> Self {
        let mut window = crate::windows::modal::window(ui.wired_ui.safety_warning.root.clone());
        if let Some(close) = window.root.find_tag_mut("close") {
            close.visible = false;
        }
        crate::windows::autosize(&mut window, ui, cache);
        let dialog = crate::windows::modal::dialog_mut(&mut window).expect("modal dialog");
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
        crate::windows::modal::fit(&mut window, screen);
        window.caption(ACKNOWLEDGE, texts.get("wired.ui.safety.acknowledge").unwrap_or_default());
        Self { window }
    }

    pub fn acknowledged(&self, path: &[String]) -> bool {
        path.iter().any(|p| p == ACKNOWLEDGE)
    }
}
