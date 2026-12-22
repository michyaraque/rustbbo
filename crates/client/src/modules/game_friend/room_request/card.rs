use ui::layout::TOOL_TIP_CAPTION;
use ui::window::{Frame, Window};

use crate::scene::unit_rect::UnitRect;
use crate::windows::panel::{Drag, clicked, has};

const TEXT: &str = "text";
const PROFILE: &str = "profile_region";
const PROFILE_ICON: &str = "profile_icon";
const UNDERLINE: &str = "underline";
const ICON_STYLE: i32 = 21;
const ICON_HOVERED_STYLE: i32 = 22;
const TIP_DELAY: &str = "tool_tip_delay";
const TIP_DELAY_MS: &str = "100";
const OVERLAP: f64 = 10.0;
const SNAP_DISTANCE: f64 = 5.0;
const HALVES_PER_SECOND: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Accept,
    Decline,
    Close,
    Profile,
}

fn classify(path: &[String]) -> Option<Click> {
    [
        ("accept_button", Click::Accept),
        ("decline_button", Click::Decline),
        ("close_button", Click::Close),
        (PROFILE, Click::Profile),
        (PROFILE_ICON, Click::Profile),
    ]
    .into_iter()
    .find_map(|(name, click)| has(path, name).then_some(click))
}

fn approach(from: (i32, i32), to: (f64, f64), dt: f32) -> (i32, i32) {
    let (dx, dy) = (to.0 - f64::from(from.0), to.1 - f64::from(from.1));
    let step = if dx.hypot(dy) > SNAP_DISTANCE { 1.0 - 0.5f64.powf(f64::from(dt) * HALVES_PER_SECOND) } else { 1.0 };
    ((f64::from(from.0) + dx * step) as i32, (f64::from(from.1) + dy * step) as i32)
}

pub struct Card {
    pub request_id: i32,
    pub user_id: i32,
    pub window: Window,
    drag: Drag,
    placed: bool,
    hovered: bool,
    pressed: bool,
}

impl Card {
    pub fn new(request_id: i32, user_id: i32, mut window: Window, text: String, tip: &str) -> Self {
        window.caption(TEXT, text);
        if let Some(profile) = window.node_mut(PROFILE) {
            profile.vars.insert(TOOL_TIP_CAPTION.into(), tip.into());
            profile.vars.insert(TIP_DELAY.into(), TIP_DELAY_MS.into());
        }
        window.visible = false;
        Self { request_id, user_id, window, drag: Drag::default(), placed: false, hovered: false, pressed: false }
    }

    pub fn is_held(&self) -> bool {
        self.hovered || self.pressed
    }

    pub fn click(&self, ui: &Frame, x: i32, y: i32) -> Option<Click> {
        classify(&clicked(&self.window, ui, x, y)?)
    }

    pub fn press(&mut self, ui: &Frame, x: i32, y: i32) {
        self.pressed = self.drag.press(&self.window, ui, x, y);
    }

    pub fn release(&mut self) {
        self.pressed = false;
        self.drag.release();
    }

    pub fn hover(&mut self, ui: &Frame, x: i32, y: i32) {
        self.drag.hover(&mut self.window, x, y);
        self.hovered = self.window.accepts(ui, x, y);
        let path = if self.hovered { self.window.hit(x, y).unwrap_or_default() } else { Vec::new() };
        if let Some(text) = self.window.node_mut(TEXT) {
            let underline = if has(&path, PROFILE) { "true" } else { "false" };
            if text.var(UNDERLINE) != Some(underline) {
                text.vars.insert(UNDERLINE.into(), underline.into());
            }
        }
        if let Some(icon) = self.window.node_mut(PROFILE_ICON) {
            icon.style = if has(&path, PROFILE_ICON) { ICON_HOVERED_STYLE } else { ICON_STYLE };
        }
    }

    pub fn follow(&mut self, target: UnitRect, dt: f32) {
        if self.is_held() {
            return;
        }
        let size = self.window.root.rect;
        let to = (target.left + target.width / 2.0 - f64::from(size.w / 2), target.top - f64::from(size.h) + OVERLAP);
        let bounds = self.window.bounds();
        (self.window.root.rect.x, self.window.root.rect.y) = (0, 0);
        self.window.origin = if self.placed { approach((bounds.x, bounds.y), to, dt) } else { (to.0 as i32, to.1 as i32) };
        self.placed = true;
        self.window.visible = true;
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;
    use ui::skin::Rect;

    use super::*;

    #[test]
    fn a_card_glides_towards_its_avatar_and_settles_on_it() {
        let frame = 1.0 / HALVES_PER_SECOND as f32;
        assert_eq!(approach((0, 0), (100.0, 40.0), frame), (50, 20));
        assert_eq!(approach((96, 40), (100.0, 40.0), frame), (100, 40));
        let slow = approach((0, 0), (100.0, 40.0), 2.0 * frame);
        assert_eq!(slow, (75, 30));
    }

    #[test]
    fn the_first_place_is_right_over_the_avatar() {
        let window = Window::new(Node { rect: Rect::new(0, 0, 197, 83), ..Node::default() });
        let mut card = Card::new(1, 2, window, "Hi".into(), "");
        assert!(!card.window.visible);
        card.follow(UnitRect { left: 300.0, top: 200.0, width: 50.0 }, 0.1);
        assert_eq!((card.window.origin, card.window.visible), ((227, 127), true));
    }

    #[test]
    fn buttons_win_over_the_card() {
        let path = |name: &str| vec!["master_container".to_string(), name.to_string()];
        assert_eq!(classify(&path("accept_button")), Some(Click::Accept));
        assert_eq!(classify(&path("profile_icon")), Some(Click::Profile));
        assert_eq!(classify(&path("")), None);
    }
}
