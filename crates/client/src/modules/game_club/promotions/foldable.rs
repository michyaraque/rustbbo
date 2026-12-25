use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::host::State;
use crate::windows::dialog::named;

const FOLDED_HEIGHT: i32 = 33;
const CONTENT: [&str; 2] = ["content_itemlist", "promo_img"];
const SWITCHES: [&str; 2] = ["minimize_region", "maximize_region"];

pub struct Foldable {
    pub window: Window,
    height: i32,
    expanded: bool,
}

impl Foldable {
    pub fn new(ui: &UiContent, state: &mut State, root: &Node) -> Self {
        let mut window = Window::new(root.clone());
        crate::windows::autosize(&mut window, ui, &mut state.text);
        window.anchored = true;
        let height = window.root.rect.h;
        Self { window, height, expanded: true }
    }

    pub fn click(&mut self, path: &[String]) {
        if SWITCHES.iter().any(|name| named(path, name)) {
            self.toggle();
        }
    }

    fn toggle(&mut self) {
        self.expanded = !self.expanded;
        for name in CONTENT {
            self.window.show(name, self.expanded);
        }
        self.window.root.rect.h = if self.expanded { self.height } else { FOLDED_HEIGHT };
        self.window.arrange();
    }
}
