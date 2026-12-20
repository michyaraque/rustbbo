use ui::layout::Node;

use crate::modules::game_avatar::avatar_effects::Effect;
use crate::content::layouts::EffectsLayouts;

pub const ROW_PREFIX: &str = "effect_row_";
const DAY: i32 = 3600 * 24;
const PLAY: &str = "memenu_fx_play";
const PAUSE: &str = "memenu_fx_pause";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Selected,
    Unselected,
    Inactive,
}

impl Look {
    pub fn of(effect: &Effect) -> Self {
        if effect.in_use {
            Self::Selected
        } else if effect.active {
            Self::Unselected
        } else {
            Self::Inactive
        }
    }

    fn template(self, layouts: &EffectsLayouts) -> &Node {
        match self {
            Self::Selected => &layouts.selected.root,
            Self::Unselected => &layouts.unselected.root,
            Self::Inactive => &layouts.inactive.root,
        }
    }
}

pub fn row_kind(path: &[String]) -> Option<i32> {
    path.iter().find_map(|p| p.strip_prefix(ROW_PREFIX)?.parse().ok())
}

fn two(value: i32) -> String {
    format!("{}{value}", if value < 10 { "0" } else { "" })
}

pub fn time_left(seconds: i32, texts: &impl Fn(&str) -> Option<String>) -> String {
    if seconds > DAY {
        let text = texts("widgets.memenu.effects.active.daysleft").unwrap_or_default();
        return text.replacen("%days_left%", &(seconds / DAY).to_string(), 1);
    }
    let text = texts("widgets.memenu.effects.active.timeleft").unwrap_or_default();
    let (hours, minutes, secs) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    let shown = if hours > 0 { format!("{}:{}:{}", two(hours), two(minutes), two(secs)) } else { format!("{}:{}", two(minutes), two(secs)) };
    text.replacen("%time_left%", &shown, 1)
}

pub fn bar_width(seconds: i32, duration: i32, max: i32) -> i32 {
    let width = f64::from(seconds) / f64::from(duration) * f64::from(max);
    if width.is_nan() { 0 } else { width.clamp(0.0, f64::from(max)) as i32 }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowView {
    pub kind: i32,
    pub look: Look,
    shown_seconds: Option<i32>,
    bar_max: i32,
}

impl RowView {
    pub fn build(layouts: &EffectsLayouts, effect: &Effect, now: f64, texts: &impl Fn(&str) -> Option<String>) -> (Self, Node) {
        let look = Look::of(effect);
        let mut node = look.template(layouts).clone();
        node.name = format!("{ROW_PREFIX}{}", effect.kind).into();
        if let Some(name) = node.find_mut("effect_name") {
            name.caption = texts(&format!("fx_{}", effect.kind)).unwrap_or_default();
        }
        if let Some(amount) = node.find_mut("effect_amount") {
            amount.caption = effect.amount.to_string();
        }
        if effect.amount < 2
            && let Some(badge) = node.find_mut("effect_amount_bg1")
        {
            badge.visible = false;
        }
        if look != Look::Inactive
            && let Some(hilite) = node.find_mut("effect_hilite")
        {
            set_image(hilite, if effect.in_use { PAUSE } else { PLAY });
            hilite.visible = false;
        }
        if let Some(icon) = node.find_mut("effect_icon") {
            set_image(icon, &format!("fx_icon_{}_png", effect.kind));
        }
        let bar_max = node.find("loader_bar").map_or(0, |b| b.rect.w);
        let mut view = Self { kind: effect.kind, look, shown_seconds: None, bar_max };
        view.tick(&mut node, effect, now, texts);
        (view, node)
    }

    pub fn tick(&mut self, node: &mut Node, effect: &Effect, now: f64, texts: &impl Fn(&str) -> Option<String>) -> bool {
        let seconds = effect.seconds_left(now);
        if self.shown_seconds == Some(seconds) {
            return false;
        }
        self.shown_seconds = Some(seconds);
        if let Some(bar) = node.find_mut("loader_bar") {
            bar.rect.w = if effect.active { bar_width(seconds, effect.duration, self.bar_max) } else { 0 };
        }
        if let Some(text) = node.find_mut("time_left") {
            text.caption = if effect.active {
                time_left(seconds, texts)
            } else {
                texts("widgets.memenu.effects.activate").unwrap_or_default()
            };
        }
        true
    }

    pub fn hovers(&self, effect: &Effect) -> bool {
        self.look != Look::Inactive && effect.active
    }

    pub fn clicked(&self, path: &[String]) -> bool {
        self.look != Look::Inactive || path.iter().any(|p| p == "activate_effect")
    }
}

fn set_image(node: &mut Node, asset: &str) {
    node.vars.insert("asset_uri".into(), asset.into());
    node.vars.insert("stretched_x".into(), "false".into());
    node.vars.insert("stretched_y".into(), "false".into());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(key: &str) -> Option<String> {
        match key {
            "widgets.memenu.effects.active.timeleft" => Some("Left %time_left%".into()),
            "widgets.memenu.effects.active.daysleft" => Some("%days_left% days".into()),
            _ => None,
        }
    }

    #[test]
    fn time_left_pads_like_the_reference() {
        assert_eq!(time_left(65, &texts), "Left 01:05");
        assert_eq!(time_left(3600 + 61, &texts), "Left 01:01:01");
        assert_eq!(time_left(DAY, &texts), "Left 24:00:00");
        assert_eq!(time_left(DAY * 3 + 5, &texts), "3 days");
    }

    #[test]
    fn the_bar_shrinks_with_the_time_left() {
        assert_eq!(bar_width(1800, 3600, 94), 47);
        assert_eq!(bar_width(1, 3600, 94), 0);
        assert_eq!(bar_width(0, 0, 94), 0);
    }

    #[test]
    fn rows_are_found_by_their_effect() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(row_kind(&path(&["", "list", "effect_row_12", "activate_effect"])), Some(12));
        assert_eq!(row_kind(&path(&["", "close"])), None);
    }
}
