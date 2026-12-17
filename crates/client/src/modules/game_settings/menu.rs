use ui::layout::Node;
use ui::window::Window;

use super::config::Config;

const SPACING: i32 = 3;
const PADDING: i32 = 7;
const LABEL: &str = "button_label";
const WORD_FILTER_ENABLED: &str = "user.custom.filter.enabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Sound,
    Chat,
    Other,
    AccountConnections,
    WordFilter,
}

impl Category {
    const ALL: [Category; 5] = [Self::Sound, Self::Chat, Self::Other, Self::AccountConnections, Self::WordFilter];

    fn name(self) -> &'static str {
        match self {
            Self::Sound => "sound",
            Self::Chat => "chat",
            Self::Other => "other",
            Self::AccountConnections => "account_connections",
            Self::WordFilter => "word_filter",
        }
    }

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Sound => ("widget.memenu.settings.audio", "Sound settings"),
            Self::Chat => ("widget.memenu.settings.chat", "Chat settings"),
            Self::Other => ("widget.memenu.settings.other", "Other settings"),
            Self::AccountConnections => ("memenu.settings.accounts.title", "Connected accounts"),
            Self::WordFilter => ("word_filter.settings.title", "Word filter"),
        }
    }

    pub fn classify(path: &[String]) -> Option<Self> {
        path.iter().rev().find_map(|n| Self::ALL.into_iter().find(|c| c.name() == n))
    }
}

pub fn categories(config: &Config) -> Vec<Category> {
    let mut list = vec![Category::Sound, Category::Chat, Category::Other, Category::AccountConnections];
    if config.flag(WORD_FILTER_ENABLED) {
        list.push(Category::WordFilter);
    }
    list
}

pub fn build(menu: &Node, template: &Node, config: &Config, categories: &[Category]) -> Window {
    let mut root = menu.clone();
    let mut bottom = None;
    for &category in categories {
        let mut button = template.clone();
        let (key, fallback) = category.label();
        if let Some(label) = button.find_mut(LABEL) {
            label.caption = config.text(key, fallback);
        }
        button.name = category.name().into();
        button.rect.x = PADDING;
        button.rect.y = bottom.map_or(PADDING, |b| b + SPACING);
        let below = button.rect.y + button.rect.h;
        bottom = Some(below);
        root.children.push(button);
        let width = root.rect.w;
        root.resize(width, below + PADDING);
    }
    Window::new(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn template() -> Node {
        let label = Node { kind: "label".into(), name: LABEL.into(), rect: Rect::new(0, 0, 60, 17), ..Node::default() };
        Node { kind: "region".into(), rect: Rect::new(0, 0, 120, 17), params: 17, children: vec![label], ..Node::default() }
    }

    #[test]
    fn buttons_stack_from_the_padding_and_the_window_grows() {
        let background = Node { kind: "border".into(), rect: Rect::new(0, 0, 192, 36), params: 2064, ..Node::default() };
        let menu = Node { kind: "region".into(), rect: Rect::new(0, 0, 192, 36), children: vec![background], ..Node::default() };
        let (texts, variables) = (assets::gamedata::Variables::parse("widget.memenu.settings.chat=Chat"), Default::default());
        let config = Config::new(&texts, &variables);
        let list = categories(&config);
        assert_eq!(list, [Category::Sound, Category::Chat, Category::Other, Category::AccountConnections]);
        let window = build(&menu, &template(), &config, &list);
        let ys: Vec<i32> = window.root.children[1..].iter().map(|c| c.rect.y).collect();
        assert_eq!(ys, [7, 27, 47, 67]);
        assert_eq!(window.root.rect.h, 67 + 17 + 7);
        assert_eq!(window.root.children[0].rect.h, window.root.rect.h);
        assert_eq!(window.root.find("chat").and_then(|c| c.find(LABEL)).map(|l| l.caption.as_str()), Some("Chat"));
        assert_eq!(window.root.find("sound").and_then(|c| c.find(LABEL)).map(|l| l.caption.as_str()), Some("Sound settings"));
        let path = vec!["".to_string(), "other".to_string(), LABEL.to_string()];
        assert_eq!(Category::classify(&path), Some(Category::Other));
    }
}
