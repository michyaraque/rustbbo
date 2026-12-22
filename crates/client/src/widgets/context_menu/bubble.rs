use ui::animation::{DelayedFade, Fading};
use ui::layout::Node;
use ui::window::{Context, Window};

use super::anchor::Anchor;
use super::buttons::{self, BUTTONS, MINIMIZE};
use super::fade::context_fade;
use super::locate::Place;
use crate::host::{Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "name";
pub const CLEARANCE: i32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Button(String),
    Inside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Kept,
    Gone,
}

pub struct Bubble {
    window: Window,
    minimized: Window,
    anchor: Anchor,
    fade: DelayedFade,
    mouse_over: bool,
}

impl Bubble {
    pub fn new(menu: &Node, minimized: &Node, fading: Fading, now_ms: f64) -> Self {
        Self {
            window: Window::new(menu.clone()).in_context(Context::Widgets),
            minimized: Window::new(minimized.clone()).in_context(Context::Widgets),
            anchor: Anchor::default(),
            fade: context_fade(now_ms, fading),
            mouse_over: false,
        }
    }

    pub fn named(mut self, name: &str) -> Self {
        self.window.caption(NAME, name);
        self
    }

    pub fn titled(mut self, node: &str, title: String) -> Self {
        self.window.caption(node, title);
        self
    }

    pub fn showing(mut self, button: Option<&str>) -> Self {
        if let Some(list) = self.window.node_mut(BUTTONS) {
            for item in &mut list.children {
                item.visible = button == Some(&*item.name);
            }
        }
        self
    }

    pub fn sized(mut self, state: &mut State) -> Self {
        if let Some(boot) = state.boot.as_ref() {
            crate::windows::autosize(&mut self.window, &boot.content.ui, &mut state.text);
        }
        self
    }

    fn active(&mut self, state: &State) -> &mut Window {
        if state.menus_minimized { &mut self.minimized } else { &mut self.window }
    }

    pub fn hover(&mut self, state: &State, x: i32, y: i32) {
        let window = self.active(state);
        let over = window.accepts(&state.ui, x, y);
        window.hover(x, y, false);
        buttons::paint_items(window, BUTTONS);
        buttons::paint_minimize(window);
        self.mouse_over = over;
    }

    pub fn clicked(&mut self, state: &mut State, x: i32, y: i32) -> Option<Click> {
        let window = self.active(state);
        let path = window.accepts(&state.ui, x, y).then(|| window.hit(x, y).unwrap_or_default())?;
        if path.iter().any(|name| name == MINIMIZE) {
            state.menus_minimized = !state.menus_minimized;
            self.mouse_over = false;
            return Some(Click::Inside);
        }
        Some(buttons::clicked_button(&path).map_or(Click::Inside, |button| Click::Button(button.to_string())))
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame, place: Place, now_ms: f64) -> Shown {
        if self.fade.gone(now_ms) {
            return Shown::Gone;
        }
        let blend = self.fade.blend(now_ms) as f32;
        let window = if state.menus_minimized { &mut self.minimized } else { &mut self.window };
        if !self.mouse_over {
            let bounds = window.root.rect;
            let (x, y) = self.anchor.place(place.0, place.1, (bounds.w, bounds.h), CLEARANCE);
            window.origin = (x - bounds.x, y - bounds.y);
        }
        let Some(boot) = state.boot.as_ref() else { return Shown::Kept };
        let start = frame.overlay.quads.len();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        for quad in &mut frame.overlay.quads[start..] {
            quad.opacity *= blend;
        }
        Shown::Kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    #[test]
    fn only_the_asked_button_is_shown() {
        let menu = named("", vec![named(BUTTONS, vec![named("breed", Vec::new()), named("use", Vec::new())])]);
        let visible = |button| {
            let bubble = Bubble::new(&menu, &Node::default(), Fading::Stays, 0.0).showing(button);
            let list = bubble.window.root.find(BUTTONS).expect("buttons").children.clone();
            list.iter().map(|item| item.visible).collect::<Vec<_>>()
        };
        assert_eq!(visible(Some("use")), [false, true]);
        assert_eq!(visible(None), [false, false]);
    }

    #[test]
    fn a_named_bubble_carries_the_name_of_its_pet() {
        let bubble = Bubble::new(&named("", vec![named(NAME, Vec::new())]), &Node::default(), Fading::Stays, 0.0).named("Biscuit");
        assert_eq!(bubble.window.root.find(NAME).map(|node| node.caption.as_str()), Some("Biscuit"));
    }
}
