use ui::window::{Context, Window};

use super::super::pictures::show_default_pictures;
use crate::host::{Frame, State};
use crate::windows::WindowPainter;

const VIEW: &str = "snowwar_loading_background";
const REPEATED: [&str; 3] = ["vista_1", "vista_2", "vista_3"];
const STRETCHED: &str = "sky";

pub struct Background {
    window: Window,
}

impl Background {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut root = state.instantiate(VIEW)?;
        show_default_pictures(&mut root);
        for name in REPEATED {
            if let Some(node) = root.find_mut(name) {
                node.vars.insert("pivot_point".into(), "top left".into());
                node.vars.insert("wrap_x".into(), "true".into());
            }
        }
        if let Some(sky) = root.find_mut(STRETCHED) {
            sky.vars.insert("stretched_x".into(), "true".into());
        }
        let mut window = Window::new(root).in_context(Context::Widgets);
        window.anchored = true;
        Some(Self { window })
    }

    pub fn draw(&mut self, state: &mut State, desktop: (i32, i32), frame: &mut Frame) {
        let size = (self.window.root.rect.w, self.window.root.rect.h);
        if size != desktop {
            self.window.root.resize(desktop.0, desktop.1);
        }
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .without_placeholders()
            .window(&mut self.window, &mut state.ui);
    }
}
