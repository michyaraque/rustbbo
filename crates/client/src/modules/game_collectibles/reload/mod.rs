pub mod news;
mod texts;

use ui::layout::Node;

use self::news::Outcome;
use super::nodes;
use crate::host::State;
use crate::windows::view_panel::Panel;

pub const BUTTON: &str = "reload_collectibles";
const VIEW: &str = "collectibles_reload";
const HEADER: &str = "collector_hub_background";
const EDGE: &str = "reload_collectibles_edge";
const FILL: &str = "reload_collectibles_fill";
const ICON: &str = "reload_collectibles_icon";
const CAPTION: &str = "reload_collectibles_caption";
const WAIT: &str = "reload_collectibles_wait";
const TOOL_TIP: &str = "tool_tip_caption";
const BALANCES: [(&str, i32); 4] =
    [("silver_currency_border", 10), ("silver_currency_icon", 9), ("emerald_currency_border", 37), ("emerald_currency_icon", 36)];
const COOLDOWN: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Waiting,
    Ready,
    Hovered,
}

impl Look {
    fn colors(self) -> (u32, u32) {
        match self {
            Self::Waiting => (0x6B_5C_58, 0x2A_22_1E),
            Self::Ready => (0xA9_94_90, 0x3A_2F_29),
            Self::Hovered => (0xF5_F6_F8, 0x5A_4A_41),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Reload {
    ready_at: Option<f64>,
    hovered: bool,
    shown: Option<(Look, i32)>,
}

impl Reload {
    pub fn attach(panel: &mut Panel, state: &mut State) {
        let Some(boot) = state.boot.clone() else { return };
        let button = state.views.root(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &[]);
        if let Some((header, button)) = panel.window.node_mut(HEADER).zip(button) {
            for (name, top) in BALANCES {
                if let Some(balance) = header.find_mut(name) {
                    balance.rect.y = top;
                }
            }
            header.children.push(button);
        }
    }

    pub fn again(self) -> Self {
        Self { shown: None, ..self }
    }

    fn seconds_left(&self, now: f64) -> i32 {
        self.ready_at.map_or(0, |ready_at| (ready_at - now).ceil().max(0.0) as i32)
    }

    pub fn press(&mut self, now: f64) -> bool {
        let is_ready = self.seconds_left(now) == 0;
        if is_ready {
            self.ready_at = Some(now + COOLDOWN);
        }
        is_ready
    }

    pub fn hover(&mut self, is_over: bool) {
        self.hovered = is_over;
    }

    pub fn show(&mut self, panel: &mut Panel, now: f64, language: &str) {
        let left = self.seconds_left(now);
        let look = match (left, self.hovered) {
            (1.., _) => Look::Waiting,
            (_, true) => Look::Hovered,
            (_, false) => Look::Ready,
        };
        if self.shown.replace((look, left)) == Some((look, left)) {
            return;
        }
        if let Some(button) = panel.window.node_mut(BUTTON) {
            write(button, look, left, texts::of(language));
        }
        panel.resettle();
    }
}

pub fn told(outcome: Outcome, language: &str) -> Option<String> {
    let texts = texts::of(language);
    match outcome {
        Outcome::Arrived(amounts) => Some(texts.arrived(amounts)),
        Outcome::Nothing => Some(texts.nothing.to_owned()),
        Outcome::Unknown => None,
    }
}

fn write(button: &mut Node, look: Look, left: i32, texts: &texts::Texts) {
    let (edge, fill) = look.colors();
    nodes::colorize(button, EDGE, edge);
    nodes::colorize(button, FILL, fill);
    for (name, is_shown) in [(ICON, look != Look::Waiting), (CAPTION, look != Look::Waiting), (WAIT, look == Look::Waiting)] {
        nodes::show(button, name, is_shown);
    }
    nodes::caption(button, CAPTION, texts.caption);
    nodes::caption(button, WAIT, format!("{left} s"));
    button.vars.insert(TOOL_TIP.into(), texts.hint.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_a_minute_between_two_reloads() {
        let mut reload = Reload::default();
        assert!(reload.press(100.0));
        assert_eq!((reload.seconds_left(100.0), reload.seconds_left(100.5), reload.seconds_left(159.5)), (60, 60, 1));
        assert!(!reload.press(159.9));
        assert_eq!(reload.seconds_left(160.0), 0);
        assert!(reload.press(160.0));
    }

    #[test]
    fn a_window_built_again_keeps_the_wait() {
        let mut reload = Reload::default();
        reload.press(10.0);
        assert!(!reload.again().press(20.0));
    }
}
