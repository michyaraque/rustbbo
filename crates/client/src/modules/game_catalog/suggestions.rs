use ui::layout::Node;
use ui::window::Window;

const CONTAINER: &str = "suggestion_container";
const LIST: &str = "suggestion_list";
const NAME: &str = "name_text";
const MESSAGE: &str = "message_input";
const ROW_PREFIX: &str = "suggestion_";
const MAX_SUGGESTIONS: usize = 10;
const ROWS_ABOVE_MESSAGE: usize = 1;
const EVEN: u32 = 0xEE_EEEE;
const ODD: u32 = 0xFF_FFFF;
const HIGHLIGHT: u32 = 0xCC_D1DA;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
}

#[derive(Debug, Clone, Default)]
pub struct Suggestions {
    names: Vec<String>,
    highlighted: usize,
    open: bool,
}

pub fn row_of(name: &str) -> Option<usize> {
    name.strip_prefix(ROW_PREFIX).and_then(|index| index.parse().ok())
}

fn lowered(text: &str) -> Vec<char> {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

fn position(name: &str, typed: &str) -> Option<usize> {
    let (name, typed) = (lowered(name), lowered(typed));
    if typed.is_empty() {
        return Some(0);
    }
    name.windows(typed.len()).position(|part| part == typed)
}

fn emphasized(name: &str, typed: &str) -> String {
    let length = typed.chars().count();
    match position(name, typed).filter(|_| length > 0) {
        Some(start) => {
            let part = |from: usize, count: usize| name.chars().skip(from).take(count).collect::<String>();
            format!("<font>{}<b>{}</b>{}</font>", part(0, start), part(start, length), part(start + length, usize::MAX))
        }
        None => name.to_string(),
    }
}

impl Suggestions {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn matching<'a>(friends: impl Iterator<Item = &'a str>, typed: &str) -> Vec<String> {
        friends.filter(|name| position(name, typed).is_some()).take(MAX_SUGGESTIONS).map(str::to_string).collect()
    }

    pub fn show(&mut self, window: &mut Window, template: &Node, names: Vec<String>, typed: &str) {
        self.names = names;
        self.highlighted = 0;
        self.open = !self.names.is_empty();
        if let Some(list) = window.node_mut(LIST) {
            list.children = self
                .names
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let mut row = template.clone();
                    row.name = format!("{ROW_PREFIX}{index}").into();
                    if let Some(text) = row.find_mut(NAME) {
                        text.kind = "html".into();
                        text.caption = emphasized(name, typed);
                    }
                    row
                })
                .collect();
        }
        self.refresh(window);
    }

    pub fn hide(&mut self, window: &mut Window) {
        if self.open {
            self.open = false;
            self.refresh(window);
        }
    }

    pub fn step(&mut self, window: &mut Window, step: Step) {
        let last = self.names.len().saturating_sub(1);
        let next = match step {
            Step::Previous => self.highlighted.checked_sub(1).unwrap_or(last),
            Step::Next if self.highlighted >= last => 0,
            Step::Next => self.highlighted + 1,
        };
        self.highlight(window, next);
    }

    pub fn highlight(&mut self, window: &mut Window, index: usize) {
        self.highlighted = index;
        self.paint_rows(window);
    }

    pub fn chosen(&self) -> Option<&str> {
        self.names.get(self.highlighted).filter(|_| self.open).map(String::as_str)
    }

    pub fn name(&self, index: usize) -> Option<&str> {
        self.names.get(index).map(String::as_str)
    }

    fn refresh(&self, window: &mut Window) {
        window.show(CONTAINER, self.open);
        window.show(MESSAGE, !self.open || self.names.len() <= ROWS_ABOVE_MESSAGE);
        self.paint_rows(window);
        window.arrange();
    }

    fn paint_rows(&self, window: &mut Window) {
        let Some(list) = window.node_mut(LIST) else { return };
        for (index, row) in list.children.iter_mut().enumerate() {
            row.color = Some(match index {
                _ if index == self.highlighted => HIGHLIGHT,
                _ if index % 2 == 0 => EVEN,
                _ => ODD,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Window {
        let child = |name: &str, children: Vec<Node>| Node { name: name.into(), children, ..Node::default() };
        Window::new(child("", vec![child(CONTAINER, vec![child(LIST, vec![])]), child(MESSAGE, vec![])]))
    }

    fn template() -> Node {
        Node { children: vec![Node { name: NAME.into(), ..Node::default() }], ..Node::default() }
    }

    fn colors(window: &Window) -> Vec<u32> {
        window.root.find(LIST).map(|list| list.children.iter().filter_map(|row| row.color).collect()).unwrap_or_default()
    }

    #[test]
    fn friends_match_anywhere_in_their_name_up_to_ten() {
        let friends = ["Alma", "Nico", "Palmera"];
        assert_eq!(Suggestions::matching(friends.into_iter(), "ALM"), ["Alma", "Palmera"]);
        assert_eq!(Suggestions::matching(friends.into_iter(), "").len(), 3);
        assert_eq!(Suggestions::matching(std::iter::repeat_n("Vera", 20), "v").len(), MAX_SUGGESTIONS);
        assert_eq!(emphasized("Palmera", "alm"), "<font>P<b>alm</b>era</font>");
        assert_eq!(emphasized("Alma", ""), "Alma");
    }

    #[test]
    fn the_highlight_wraps_and_picks_a_name() {
        let (mut window, mut list) = (window(), Suggestions::default());
        list.show(&mut window, &template(), vec!["Alma".into(), "Nico".into(), "Vera".into()], "");
        assert_eq!(colors(&window), [HIGHLIGHT, ODD, EVEN]);
        assert!(window.root.find(MESSAGE).is_some_and(|n| !n.visible));
        list.step(&mut window, Step::Previous);
        assert_eq!(list.chosen(), Some("Vera"));
        list.step(&mut window, Step::Next);
        assert_eq!((list.chosen(), colors(&window)), (Some("Alma"), vec![HIGHLIGHT, ODD, EVEN]));
        list.hide(&mut window);
        assert_eq!(list.chosen(), None);
        assert!(window.root.find(MESSAGE).is_some_and(|n| n.visible));
    }

    #[test]
    fn a_single_suggestion_leaves_the_message_visible() {
        let (mut window, mut list) = (window(), Suggestions::default());
        list.show(&mut window, &template(), vec!["Alma".into()], "al");
        assert!(list.is_open() && window.root.find(MESSAGE).is_some_and(|n| n.visible));
        list.show(&mut window, &template(), Vec::new(), "zz");
        assert!(!list.is_open() && window.root.find(CONTAINER).is_some_and(|n| !n.visible));
        assert_eq!(row_of("suggestion_4"), Some(4));
        assert_eq!(row_of("suggestion_list"), None);
    }
}
