use ui::skin::Rect;
use ui::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Toolbar,
    MeMenu,
    ProgressionMenu,
    Purse,
    FriendBar,
    RoomTools,
    ChatInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lit {
    pub source: Source,
    pub rect: Rect,
    pub button: Rect,
}

#[derive(Debug, Default)]
pub struct Spotlight {
    wanted: Option<String>,
    opening: bool,
    lit: Option<Lit>,
}

impl Spotlight {
    pub fn seek(&mut self, element: &str) {
        *self = Self { wanted: Some(element).filter(|name| !name.is_empty()).map(str::to_owned), opening: true, lit: None };
    }

    pub fn opens(&self, elements: impl IntoIterator<Item = &'static str>) -> bool {
        self.opening && self.wanted.as_deref().is_some_and(|wanted| elements.into_iter().any(|element| element == wanted))
    }

    pub fn offer(&mut self, source: Source, window: &Window) {
        self.offer_with_button(source, window, None);
    }

    pub fn offer_with_button(&mut self, source: Source, window: &Window, button: Option<&str>) {
        let Some(wanted) = self.wanted.as_deref() else { return };
        if self.lit.is_some_and(|lit| lit.source < source) {
            return;
        }
        if let Some(rect) = window.rect_of(wanted) {
            let button = button.and_then(|name| window.rect_of(name)).unwrap_or(rect);
            self.lit = Some(Lit { source, rect, button });
        }
    }

    pub fn finish(&mut self) -> Option<Lit> {
        std::mem::take(self).lit
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    fn node(name: &str, x: i32) -> Node {
        Node { name: name.into(), rect: Rect::new(x, 0, 10, 10), ..Node::default() }
    }

    #[test]
    fn the_first_source_that_has_the_element_wins() {
        let window = |name, x| Window::new(node(name, x));
        let mut spotlight = Spotlight::default();
        spotlight.offer(Source::Toolbar, &window("clothes", 1));
        assert_eq!(spotlight.finish(), None);
        spotlight.seek("");
        spotlight.offer(Source::Toolbar, &window("", 1));
        assert_eq!(spotlight.finish(), None);
        spotlight.seek("clothes");
        assert!(spotlight.opens(["rooms", "clothes"]) && !spotlight.opens(["rooms"]));
        spotlight.offer(Source::RoomTools, &window("clothes", 5));
        spotlight.offer(Source::MeMenu, &window("clothes", 3));
        spotlight.offer(Source::Purse, &window("clothes", 4));
        spotlight.offer(Source::Toolbar, &window("rooms", 1));
        let rect = Rect::new(3, 0, 10, 10);
        assert_eq!(spotlight.finish(), Some(Lit { source: Source::MeMenu, rect, button: rect }));
        assert!(!spotlight.opens(["clothes"]));
    }

    #[test]
    fn a_part_of_the_element_can_be_its_button() {
        let window = Window::new(Node { children: vec![node("field", 2)], ..node("chat", 20) });
        let mut spotlight = Spotlight::default();
        spotlight.seek("chat");
        spotlight.offer_with_button(Source::ChatInput, &window, Some("field"));
        let lit = spotlight.finish().unwrap();
        assert_eq!((lit.rect.x, lit.button.x), (20, 22));
    }
}
