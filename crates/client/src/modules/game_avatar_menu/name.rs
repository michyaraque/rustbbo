use proto::messages::UnitKind;
use ui::layout::Node;
use ui::window::{Context, Window};

use super::anchor::{AVATAR_OFFSET, Anchor};

pub const PET_OFFSET: i32 = 4;
const HEIGHT: i32 = 39;
const FADE_DELAY_MS: f64 = 3000.0;
const FADE_MS: f64 = 500.0;
const BORDER: &str = "border";
const NAME: &str = "name";

pub struct NameTag {
    pub window: Window,
    pub index: i32,
    pub clearance: i32,
    pub anchor: Anchor,
    fades: bool,
    shown_ms: f64,
}

pub struct Shown<'a> {
    pub index: i32,
    pub name: &'a str,
    pub kind: UnitKind,
    pub own: bool,
    pub relationship: i32,
}

impl NameTag {
    pub fn new(template: &Node, shown: Shown, now_ms: f64) -> Self {
        let mut window = Window::new(template.clone()).in_context(Context::Widgets);
        window.caption(NAME, shown.name);
        window.show("change_name_container", false);
        resize_height(&mut window, HEIGHT);
        super::view::relationship_icon(&mut window, shown.relationship);
        let clearance = if shown.kind == UnitKind::Pet { PET_OFFSET } else { AVATAR_OFFSET };
        Self { window, index: shown.index, clearance, anchor: Anchor::default(), fades: !shown.own, shown_ms: now_ms }
    }

    pub fn blend(&self, now_ms: f64) -> f64 {
        if !self.fades {
            return 1.0;
        }
        let fading = now_ms - self.shown_ms - FADE_DELAY_MS;
        if fading <= 0.0 { 1.0 } else { 1.0 - fading / FADE_MS }
    }
}

fn resize_height(window: &mut Window, height: i32) {
    if let Some(border) = window.node_mut(BORDER) {
        border.rect.h = height;
    }
    if &*window.root.name != BORDER {
        window.root.rect.h = height;
    }
}

pub fn fit(window: &mut Window, before: i32) {
    let Some(name) = window.root.find(NAME) else { return };
    let grown = name.rect.w - before;
    if name.params & ui::param::REFLECT_H == 0 || grown == 0 {
        return;
    }
    if let Some(border) = window.node_mut(BORDER) {
        border.rect.w += grown;
    }
    if &*window.root.name != BORDER {
        window.root.rect.w += grown;
    }
}

pub fn name_width(window: &Window) -> i32 {
    window.root.find(NAME).map_or(0, |n| n.rect.w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_other_avatars_fade_after_the_delay() {
        let shown = |own| Shown { index: 1, name: "Ana", kind: UnitKind::User, own, relationship: 0 };
        let other = NameTag::new(&Node::default(), shown(false), 1000.0);
        assert_eq!(other.blend(3000.0), 1.0);
        assert_eq!(other.blend(4250.0), 0.5);
        assert!(other.blend(4600.0) <= 0.0);
        let own = NameTag::new(&Node::default(), shown(true), 1000.0);
        assert_eq!(own.blend(9000.0), 1.0);
    }

    #[test]
    fn pets_rest_closer_to_their_head() {
        let pet = NameTag::new(&Node::default(), Shown { index: 2, name: "Rex", kind: UnitKind::Pet, own: false, relationship: 0 }, 0.0);
        assert_eq!(pet.clearance, PET_OFFSET);
    }
}
