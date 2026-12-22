use ui::layout::Node;

const PRESSED_OFFSET: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Look {
    #[default]
    Inactive,
    Active,
    Hilite,
}

pub struct Arrow {
    pub button: &'static str,
    images: [&'static str; 3],
    place: (i32, i32),
    look: Look,
    pressed: bool,
}

impl Arrow {
    pub fn new(root: &Node, button: &'static str, images: [&'static str; 3]) -> Self {
        let place = root.find(button).map_or((0, 0), |node| (node.rect.x, node.rect.y));
        Self { button, images, place, look: Look::default(), pressed: false }
    }

    pub fn set_active(&mut self, active: bool) {
        self.look = match (active, self.look) {
            (false, _) => Look::Inactive,
            (true, Look::Hilite) => Look::Hilite,
            (true, _) => Look::Active,
        };
    }

    pub fn hover(&mut self, over: bool) {
        if self.look != Look::Inactive {
            self.look = if over { Look::Hilite } else { Look::Active };
        }
    }

    pub fn press(&mut self) {
        self.pressed = true;
    }

    pub fn release(&mut self) {
        self.pressed = false;
    }

    pub fn is_held(&self) -> bool {
        self.pressed && self.look != Look::Inactive
    }

    pub fn apply(&self, root: &mut Node) {
        let Some(node) = root.find_mut(self.button) else { return };
        let image = self.images[self.look as usize];
        if node.var("asset_uri") != Some(image) {
            node.vars.insert("asset_uri".into(), image.into());
        }
        let offset = if self.pressed { PRESSED_OFFSET } else { 0 };
        (node.rect.x, node.rect.y) = (self.place.0 + offset, self.place.1 + offset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inactive_arrow_ignores_the_pointer_but_still_sinks() {
        let button = Node { name: "button".into(), ..Node::default() };
        let mut root = Node { children: vec![button], ..Node::default() };
        let mut arrow = Arrow::new(&root, "button", ["off", "on", "over"]);
        arrow.hover(true);
        arrow.press();
        arrow.apply(&mut root);
        assert_eq!((root.children[0].var("asset_uri"), root.children[0].rect.x, arrow.is_held()), (Some("off"), 1, false));
        arrow.set_active(true);
        arrow.hover(true);
        arrow.apply(&mut root);
        assert_eq!((root.children[0].var("asset_uri"), arrow.is_held()), (Some("over"), true));
        arrow.release();
        arrow.set_active(false);
        arrow.apply(&mut root);
        assert_eq!((root.children[0].var("asset_uri"), root.children[0].rect.x), (Some("off"), 0));
    }
}
