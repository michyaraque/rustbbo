use ui::layout::Node;
use ui::skin::Rect;
use ui::window::{Context, Window};

const BACKDROP_ALPHA: u8 = 191;

pub fn window(dialog: Node) -> Window {
    let root = Node { background: true, color: Some(0), alpha: BACKDROP_ALPHA, children: vec![dialog], ..Node::default() };
    Window::new(root).in_context(Context::Modal)
}

pub fn dialog(window: &Window) -> Option<&Node> {
    window.root.children.first()
}

pub fn dialog_mut(window: &mut Window) -> Option<&mut Node> {
    window.root.children.first_mut()
}

pub fn fit(window: &mut Window, screen: (i32, i32)) {
    window.origin = (0, 0);
    window.root.rect = Rect::new(0, 0, screen.0, screen.1);
    if let Some(d) = window.root.children.first_mut() {
        d.rect.x = (screen.0 - d.rect.w) / 2;
        d.rect.y = (screen.1 - d.rect.h) / 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_is_centred_over_a_full_screen_backdrop() {
        let mut w = window(Node { rect: Rect::new(0, 5, 100, 40), ..Node::default() });
        fit(&mut w, (300, 200));
        assert_eq!(w.root.rect, Rect::new(0, 0, 300, 200));
        assert_eq!(dialog(&w).map(|d| (d.rect.x, d.rect.y)), Some((100, 80)));
        assert_eq!(w.context, Context::Modal);
    }
}
