use ui::window::{Frame, Window};

use crate::host::{Event, State};
pub use crate::windows::dialog::fit_to_content;


pub struct Dialog {
    pub window: Window,
    grab: Option<(i32, i32)>,
}

impl Dialog {
    pub fn new(window: Window) -> Self {
        Self { window, grab: None }
    }

    pub fn open(mut window: Window, state: &mut State) -> Self {
        if let Some(boot) = state.boot.as_ref() {
            crate::windows::autosize(&mut window, &boot.content.ui, &mut state.text);
        }
        state.ui.activate(window.id());
        Self::new(window)
    }

    pub fn centered(mut window: Window, state: &mut State) -> Self {
        window.center(state.screen.size());
        Self::open(window, state)
    }

    pub fn from_view(state: &mut State, view: &str) -> Option<Self> {
        let window = Window::new(state.instantiate(view)?);
        Some(Self::centered(window, state))
    }

    pub fn fit(&mut self, state: &mut State) {
        if let Some(boot) = state.boot.as_ref() {
            crate::windows::autosize(&mut self.window, &boot.content.ui, &mut state.text);
        }
    }

    pub fn show_caption(&mut self, name: &str, text: &str) {
        if let Some(node) = self.window.node_mut(name) {
            node.set_caption(text);
        }
    }

    pub fn clicked(&mut self, frame: &Frame, event: &Event) -> Option<Vec<String>> {
        match *event {
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if self.window.accepts(frame, x, y) && self.window.drag_handle(x, y) {
                    self.grab = Some((x - self.window.origin.0, y - self.window.origin.1));
                }
                None
            }
            Event::Release { .. } => {
                self.grab = None;
                None
            }
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some((dx, dy)) = self.grab {
                    self.window.origin = (x - dx, y - dy);
                }
                self.window.hover(x, y, false);
                None
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let reached = self.window.accepts(frame, x, y) && !self.window.is_disabled_at(x, y);
                reached.then(|| self.window.hit(x, y)).flatten()
            }
            _ => None,
        }
    }
}
