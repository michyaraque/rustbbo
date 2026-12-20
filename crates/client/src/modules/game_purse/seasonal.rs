use assets::gamedata::Gamedata;
use ui::animation::easing;
use ui::layout::Node;
use ui::window::Window;

use crate::session::activity_points::{self, icon_style, seasonal_colors};

const ENABLED: &str = "seasonalcurrencyindicator.enabled";
const ACTIVE: &str = "seasonalcurrencyindicator.active";
const PAGE: &str = "seasonalcurrencyindicator.page";
const ZERO_TEXT: &str = "purse.snowflakes.zero.amount.text";
const ZERO_FALLBACK: &str = "Info";
const BG_COLOR_LIGHT: u32 = 0x78746D;
const BG_COLOR_DARK: u32 = 0x55534E;
const BG_TAG: &str = "BGCOLOR";
const OVERLAY: &str = "change_overlay";
const OVERLAY_TICK: f32 = 0.04;
const OVERLAY_PHASE_STEP: f32 = 0.025;
pub const FIRST_SLOT: usize = 5;

pub fn active_types(gamedata: &Gamedata) -> Vec<i32> {
    if !activity_points::flag(&gamedata.variables, ENABLED) {
        return Vec::new();
    }
    parse_types(&gamedata.variables.get(ACTIVE).unwrap_or_default())
}

fn parse_types(value: &str) -> Vec<i32> {
    let mut types = Vec::new();
    for part in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if let Ok(number) = part.parse::<f64>()
            && number.is_finite()
        {
            let kind = number.trunc() as i32;
            if !types.contains(&kind) {
                types.push(kind);
            }
        }
    }
    types
}

pub fn catalog_page(gamedata: &Gamedata) -> String {
    gamedata.variables.get(PAGE).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Overlay {
    phase: f32,
    clock: f32,
    start: i32,
    end: i32,
}

fn lerp(t: f32, from: f32, to: f32) -> f32 {
    easing::lerp(f64::from(from), f64::from(to), f64::from(t)) as f32
}

fn find_tag_mut<'a>(node: &'a mut Node, tag: &str) -> Option<&'a mut Node> {
    if node.has_tag(tag) {
        return Some(node);
    }
    node.children.iter_mut().find_map(|c| find_tag_mut(c, tag))
}

pub struct SeasonalIndicator {
    pub kind: i32,
    pub window: Window,
    balance: i32,
    zero_text: String,
    overlay: Option<Overlay>,
    hovered: bool,
}

impl SeasonalIndicator {
    pub fn new(template: &Node, kind: i32, gamedata: &Gamedata) -> Self {
        let mut window = Window::new(template.clone());
        let vars = &gamedata.variables;
        let colors = seasonal_colors(kind, vars);
        if let Some(icon) = window.node_mut("seasonal_icon") {
            icon.style = icon_style(kind, true, vars);
        }
        if let Some(name) = window.node_mut("seasonal_name") {
            name.caption = activity_points::name(kind, gamedata);
            name.vars.insert("text_color".into(), format!("0x{:06x}", colors.text & 0xFFFFFF).into());
        }
        for name in ["seasonal_bg", OVERLAY] {
            if let Some(n) = window.node_mut(name) {
                n.color = Some(colors.background & 0xFFFFFF);
            }
        }
        let zero_text = gamedata.texts.get(ZERO_TEXT).unwrap_or_else(|| ZERO_FALLBACK.to_string());
        let mut indicator = Self { kind, window, balance: -1, zero_text, overlay: None, hovered: false };
        indicator.set_amount(0);
        indicator
    }

    fn set_amount(&mut self, amount: i32) {
        let zero = amount == 0;
        let text = if zero { self.zero_text.clone() } else { amount.to_string() };
        if let Some(n) = self.window.node_mut("amount") {
            n.caption = text;
            n.vars.insert("underline".into(), if zero { "true" } else { "false" }.into());
        }
    }

    pub fn on_balance(&mut self, balance: i32) {
        self.set_amount(balance);
        if self.balance != -1 {
            self.animate_change(self.balance, balance);
        }
        self.balance = balance;
    }

    fn animate_change(&mut self, start: i32, end: i32) {
        if let Some(n) = self.window.node_mut("change") {
            n.caption = format!("{}{}", if end > start { "+" } else { "" }, end - start);
        }
        self.overlay = Some(Overlay { phase: 0.0, clock: 0.0, start, end });
        self.overlay_tick();
    }

    fn overlay_tick(&mut self) {
        let Some(mut overlay) = self.overlay else { return };
        let amount = lerp((overlay.phase * 2.0 - 1.0).max(0.0), overlay.start as f32, overlay.end as f32).trunc() as i32;
        self.set_amount(amount);
        let width = self.window.root.rect.w;
        let r = (overlay.phase - 0.5).powi(3) * 4.0 + 0.5;
        if let Some(n) = self.window.node_mut(OVERLAY) {
            n.visible = true;
            n.blend = 1.0 - (0.5 - r).abs() * 2.0;
            n.rect.x = lerp(r, 0.0, (width - n.rect.w) as f32) as i32;
        }
        overlay.phase += OVERLAY_PHASE_STEP;
        if overlay.phase >= 1.0 {
            self.window.show(OVERLAY, false);
            self.overlay = None;
            self.set_amount(overlay.end);
        } else {
            self.overlay = Some(overlay);
        }
    }

    pub fn update(&mut self, dt: f32) -> bool {
        let Some(overlay) = self.overlay.as_mut() else { return false };
        overlay.clock += dt;
        if overlay.clock < OVERLAY_TICK {
            return false;
        }
        overlay.clock -= OVERLAY_TICK;
        self.overlay_tick();
        true
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let inside = self.window.contains(x, y);
        if inside == self.hovered {
            return;
        }
        self.hovered = inside;
        if let Some(bg) = find_tag_mut(&mut self.window.root, BG_TAG) {
            bg.color = Some(if inside { BG_COLOR_LIGHT } else { BG_COLOR_DARK });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_types_are_trimmed_truncated_and_unique() {
        assert_eq!(parse_types(" 101, 102 ,,x,101,103.7"), [101, 102, 103]);
        assert!(parse_types("").is_empty());
    }

    #[test]
    fn overlay_counts_up_then_settles_on_the_new_balance() {
        let template = Node {
            rect: ui::skin::Rect::new(0, 0, 192, 29),
            children: vec![
                Node { name: "amount".into(), kind: "text".into(), ..Node::default() },
                Node { name: OVERLAY.into(), rect: ui::skin::Rect::new(44, 0, 33, 29), visible: false, ..Node::default() },
                Node { name: "change".into(), kind: "text".into(), ..Node::default() },
            ],
            ..Node::default()
        };
        let mut indicator = SeasonalIndicator {
            kind: 101,
            window: Window::new(template),
            balance: -1,
            zero_text: "Info".into(),
            overlay: None,
            hovered: false,
        };
        indicator.on_balance(0);
        assert_eq!(indicator.window.root.find("amount").map(|n| n.caption.as_str()), Some("Info"));
        indicator.on_balance(40);
        assert_eq!(indicator.window.root.find("change").map(|n| n.caption.as_str()), Some("+40"));
        assert_eq!(indicator.window.root.find("amount").map(|n| n.caption.as_str()), Some("Info"));
        for _ in 0..60 {
            indicator.update(OVERLAY_TICK);
        }
        assert!(indicator.overlay.is_none());
        assert_eq!(indicator.window.root.find("amount").map(|n| n.caption.as_str()), Some("40"));
        assert!(!indicator.window.root.find(OVERLAY).unwrap().visible);
    }
}
