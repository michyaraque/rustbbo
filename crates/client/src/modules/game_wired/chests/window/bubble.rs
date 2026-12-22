use super::ChestWindow;
use super::clicks::{Click, classify};
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::autosize;
use crate::windows::rich_html::{RichText, link_style};

const RULES: [&str; 11] = ["rule1", "rule2", "rule3", "rule4", "rule5", "rule6", "rule7", "crule1", "crule2", "crule3", "crule4"];

impl ChestWindow {
    pub fn hover(&mut self, x: i32, y: i32) {
        self.window.hover(x, y, false);
        let hovered = self.window.hit(x, y).and_then(|p| classify(&p)).and_then(|c| match c {
            Click::Item(key) => Some(key),
            _ => None,
        });
        if hovered != self.hovered {
            self.hovered = hovered;
            self.outline();
        }
    }

    pub fn show_bubble(&mut self, ui: &UiContent, text: &mut TextCache) {
        let Some(button) = self.window.rect_of("lock_info_button") else { return };
        self.bubble.root.visible = true;
        self.bubble.visible = true;
        if self.rules.is_empty() {
            for name in RULES {
                let Some(node) = self.bubble.root.find_mut(name) else { continue };
                let html = std::mem::take(&mut node.caption);
                let rule = RichText::new(ui, text, node, &html, Some(&link_style()), Some(f64::from(node.rect.w)));
                node.rect.h = rule.height();
                self.rules.push((name, rule));
            }
        }
        autosize(&mut self.bubble, ui, text);
        let r = self.bubble.root.rect;
        self.bubble.origin = (button.x + button.w + 3 - r.x, button.y + 1 + button.h / 2 - r.h / 2 - r.y);
    }

    pub fn bubble_link(&self, x: i32, y: i32) -> Option<String> {
        if !self.bubble.visible {
            return None;
        }
        let (area, rule) =
            self.rules.iter().find_map(|(name, rule)| self.bubble.rect_of(name).filter(|r| r.contains(x, y)).map(|r| (r, rule)))?;
        let link = rule.link_at(x - area.x, y - area.y)?;
        Some(link.strip_prefix("event:").unwrap_or(link).to_string())
    }

    pub fn hide_bubble(&mut self) {
        self.bubble.visible = false;
    }
}
