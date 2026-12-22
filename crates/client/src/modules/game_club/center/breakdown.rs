use crate::content::localization::Params;
use assets::gamedata::Variables;
use proto::messages::KickbackInfo;
use ui::skin::Rect;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Frame, State};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const MARGIN: i32 = 8;
const CREDITS: &str = "credits";
const INFO_LINK: &str = "special_infolink";
const POINTERS: [&str; 2] = ["left", "right"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubblePress {
    Close,
    LearnMore,
}

pub struct Breakdown {
    window: Window,
}

fn hundredths(value: f64) -> f64 {
    (value * 100.0).trunc() / 100.0
}

fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_else(|| key.to_string())
}

fn factor(texts: &Variables, percentage: f64) -> String {
    match texts.get("hccenter.breakdown.paydayfactor.percent").filter(|t| !t.is_empty()) {
        Some(template) => {
            template.fill_param("percent", &(percentage * 100.0).trunc().to_string()).fill_param("multiplier", &percentage.to_string())
        }
        None => text(texts, "hccenter.breakdown.paydayfactor").fill_param("percent", &percentage.to_string()),
    }
}

fn total(texts: &Variables, info: &KickbackInfo) -> String {
    let actual = hundredths(info.kickback_percentage * f64::from(info.total_credits_spent) + f64::from(info.streak_bonus));
    text(texts, "hccenter.breakdown.total").fill_param(CREDITS, &info.reward().to_string()).fill_param("actual", &actual.to_string())
}

fn placement(anchor: Rect, size: (i32, i32), stage_width: i32) -> ((i32, i32), &'static str) {
    let y = anchor.y + (anchor.h - size.1) / 2;
    let fits = stage_width >= anchor.x + anchor.w + size.0 + MARGIN;
    if !fits && anchor.x > size.0 + MARGIN {
        ((anchor.x - size.0 - MARGIN, y), "right")
    } else {
        ((anchor.x + anchor.w + MARGIN, y), "left")
    }
}

impl Breakdown {
    pub fn new(ui: &UiContent, cache: &mut TextCache, texts: &Variables, info: &KickbackInfo, anchor: Rect, stage_width: i32) -> Self {
        let mut window = Window::new(ui.club.breakdown.root.clone());
        let credits = |key: &str, amount: i32| text(texts, key).fill_param(CREDITS, &amount.to_string());
        window.caption("info_creditsspent", credits("hccenter.breakdown.creditsspent", info.total_credits_spent));
        window.caption("info_factor", factor(texts, info.kickback_percentage));
        window.caption("info_streakbonus", credits("hccenter.breakdown.streakbonus", info.streak_bonus));
        window.caption("info_total", total(texts, info));
        let size = (window.root.rect.w, window.root.rect.h);
        let (origin, pointer) = placement(anchor, size, stage_width);
        for name in POINTERS {
            window.show(name, name == pointer);
        }
        crate::windows::autosize(&mut window, ui, cache);
        window.origin = origin;
        Self { window }
    }

    pub fn press(&self, ui: &ui::desktop::Frame, x: i32, y: i32) -> Option<BubblePress> {
        let path = self.window.accepts(ui, x, y).then(|| self.window.hit(x, y).unwrap_or_default())?;
        Some(if named(&path, INFO_LINK) { BubblePress::LearnMore } else { BubblePress::Close })
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.window.hover(x, y, false);
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame) {
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut self.window, &mut state.ui);
    }

    pub fn id(&self) -> ui::desktop::WindowId {
        self.window.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> KickbackInfo {
        KickbackInfo { kickback_percentage: 0.25, total_credits_spent: 33, streak_bonus: 5, monthly_reward: 4, ..KickbackInfo::default() }
    }

    #[test]
    fn the_factor_prefers_the_percent_text() {
        let mut texts = Variables::parse("hccenter.breakdown.paydayfactor=* %percent%");
        assert_eq!(factor(&texts, 0.1), "* 0.1");
        texts.set("hccenter.breakdown.paydayfactor.percent", "+ %percent%% (%multiplier%)");
        assert_eq!(factor(&texts, 0.1), "+ 10% (0.1)");
    }

    #[test]
    fn the_total_shows_the_rounded_and_the_exact_sum() {
        let texts = Variables::parse("hccenter.breakdown.total=%credits% from %actual%");
        assert_eq!(total(&texts, &info()), "9 from 13.25");
    }

    #[test]
    fn the_bubble_moves_to_the_left_when_the_right_side_is_full() {
        let anchor = Rect::new(500, 100, 200, 150);
        assert_eq!(placement(anchor, (374, 146), 1200), ((708, 102), "left"));
        assert_eq!(placement(anchor, (374, 146), 1000), ((118, 102), "right"));
        assert_eq!(placement(Rect::new(100, 100, 200, 150), (374, 146), 600), ((308, 102), "left"));
    }
}
