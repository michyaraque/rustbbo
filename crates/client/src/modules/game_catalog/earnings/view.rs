use proto::messages::IncomeReward;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::rewards::{self, ALL, CATEGORIES, Totals, WIRED_CHEST};

const SNOWSTORM: &str = "snowstorm_container";
const GAMES: &str = "games_container";
const AGENCY: &str = "agency_container";
const WIRED_CHEST_CONTAINER: &str = "wiredchest_container";
const CLOSE: &str = "header_button_close";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Close,
    Claim(i8),
}

pub fn classify(path: &[String]) -> Option<Action> {
    path.iter().rev().find_map(|name| match name.as_str() {
        CLOSE => Some(Action::Close),
        other => rewards::claim_category(other).map(Action::Claim),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Features {
    pub games_icon: bool,
    pub game_earnings: bool,
}

pub struct EarningsView {
    pub window: Window,
}

impl EarningsView {
    pub fn build(layout: &Node, features: Features) -> Self {
        let mut window = Window::new(layout.clone());
        if !features.games_icon {
            window.show(SNOWSTORM, false);
        }
        if !features.game_earnings {
            window.show(GAMES, false);
            window.show(AGENCY, false);
        }
        window.show(WIRED_CHEST_CONTAINER, false);
        window.arrange();
        Self { window }
    }

    pub fn wrap_labels(&mut self, mut fitting: impl FnMut(&Node) -> i32) {
        for name in CATEGORIES {
            let Some(border) = self.window.node_mut(&format!("{name}_border")) else { continue };
            let (width, height) = (border.rect.w, border.rect.h);
            let Some(label) = border.find_mut(&format!("{name}_label")) else { continue };
            if label.rect.x + fitting(label) <= width {
                continue;
            }
            (label.rect.y, label.rect.w, label.rect.h) = (0, width - label.rect.x, height);
            for variable in ["word_wrap", "multiline"] {
                label.vars.insert(variable.into(), "true".into());
            }
        }
    }

    pub fn enabled(&self, name: &str) -> bool {
        self.window.root.find(name).is_some_and(|n| n.state != State::Disabled)
    }

    pub fn set_enabled(&mut self, name: &str, enabled: bool) {
        self.window.enable(name, enabled);
    }

    fn set_claim_enabled(&mut self, category: i8, enabled: bool) {
        if let Some(button) = rewards::claim_button(category) {
            self.set_enabled(&button, enabled);
        }
    }

    pub fn on_data(&mut self, data: &[IncomeReward]) {
        let mut pending: Vec<i8> = Vec::new();
        for (category, totals) in rewards::totals(data) {
            self.update_category(category, totals);
            if totals.any() {
                pending.push(category);
            }
        }
        let mut any = false;
        for index in 0..CATEGORIES.len() as i8 {
            let has = pending.contains(&index);
            if has && index == WIRED_CHEST {
                self.window.show(WIRED_CHEST_CONTAINER, true);
            }
            any |= has;
            self.set_claim_enabled(index, has);
        }
        self.set_claim_enabled(ALL, any);
        self.window.arrange();
    }

    pub fn on_claim_response(&mut self, category: i8, result: bool) {
        if !result {
            self.set_claim_enabled(category, true);
            return;
        }
        if category == ALL {
            for index in 0..CATEGORIES.len() as i8 {
                self.update_category(index, Totals::default());
                self.set_claim_enabled(index, false);
            }
            return;
        }
        self.update_category(category, Totals::default());
    }

    fn update_category(&mut self, category: i8, totals: Totals) {
        let Some(name) = rewards::name(category) else { return };
        self.window.caption(&format!("{name}CreditValue"), totals.credits.to_string());
        self.window.caption(&format!("{name}DucketValue"), totals.duckets.to_string());
        if totals.products > 0 {
            self.window.caption(&format!("{name}ProductValue"), totals.products.to_string());
        }
    }

    pub fn duckets(&self, category: i8) -> i64 {
        if category == ALL {
            return (0..CATEGORIES.len() as i8).map(|c| self.duckets(c)).sum();
        }
        let Some(name) = rewards::name(category) else { return 0 };
        self.window.root.find(&format!("{name}DucketValue")).map_or(0, |n| leading_int(&n.caption))
    }
}

fn leading_int(text: &str) -> i64 {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text[sign..].find(|c: char| !c.is_ascii_digit()).map_or(text.len(), |end| end + sign);
    text[..digits].parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_to_close_or_a_claim() {
        assert_eq!(classify(&path(&["VaultBase", "titlebar", "header_button_close"])), Some(Action::Close));
        assert_eq!(classify(&path(&["VaultBase", "habboclub_container", "habboclub_claim_button"])), Some(Action::Claim(4)));
        assert_eq!(classify(&path(&["VaultBase", "earningsContentArea", "claim_all_btn"])), Some(Action::Claim(ALL)));
        assert_eq!(classify(&path(&["VaultBase", "earningsContentArea"])), None);
    }

    #[test]
    fn ducket_captions_read_like_parse_int() {
        assert_eq!(leading_int("42"), 42);
        assert_eq!(leading_int(" 17abc"), 17);
        assert_eq!(leading_int("-3"), -3);
        assert_eq!(leading_int(""), 0);
        assert_eq!(leading_int("x"), 0);
    }
}
