use proto::messages::{Vote, VoteCounts};
use ui::window::Window;

use crate::host::State;
use crate::views::measure;
use crate::windows::autosize;

const TOPIC: &str = "quiz_topic";
const TOPIC_TOP: i32 = 3;
const TOPIC_WIDTH: i32 = 660;
const TOPIC_SLACK: i32 = 6;
const TEXT_GUTTERS: i32 = 4;
const TOP: i32 = 6;
const LIKES: &str = "lbl_like_count";
const DISLIKES: &str = "lbl_dislike_count";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Question,
    Result,
}

impl Kind {
    fn view(self) -> &'static str {
        match self {
            Self::Question => "wordquiz_question",
            Self::Result => "wordquiz_result",
        }
    }
}

pub struct Panel {
    kind: Kind,
    pub window: Window,
}

pub fn vote_at(path: &[String]) -> Option<Vote> {
    path.iter().find_map(|part| match part.as_str() {
        "button_like" => Some(Vote::Like),
        "button_dislike" => Some(Vote::Dislike),
        _ => None,
    })
}

impl Panel {
    pub fn open(state: &mut State, kind: Kind, topic: &str) -> Option<Self> {
        let mut window = Window::new(state.instantiate(kind.view())?);
        let boot = state.boot.as_ref()?;
        let ui = &boot.content.ui;
        if let Some(node) = window.node_mut(TOPIC) {
            topic.clone_into(&mut node.caption);
            let (width, _) = measure(ui, &mut state.text, node, Some(TOPIC_WIDTH as f32));
            node.rect.w = (width as i32 - TEXT_GUTTERS + TOPIC_SLACK).min(TOPIC_WIDTH);
            node.rect.y = TOPIC_TOP;
        }
        autosize(&mut window, ui, &mut state.text);
        Some(Self { kind, window })
    }

    pub fn is_question(&self) -> bool {
        self.kind == Kind::Question
    }

    pub fn count(&mut self, state: &mut State, counts: VoteCounts) {
        if self.is_question() {
            return;
        }
        self.window.caption(DISLIKES, counts.dislikes.to_string());
        self.window.caption(LIKES, counts.likes.to_string());
        if let Some(boot) = state.boot.as_ref() {
            autosize(&mut self.window, &boot.content.ui, &mut state.text);
        }
    }

    pub fn place(&mut self, screen_width: i32) {
        let rect = self.window.root.rect;
        let width = self.window.root.children.first().map_or(rect.w, |content| content.rect.w);
        self.window.origin = ((screen_width - width) / 2 - rect.x, TOP - rect.y);
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;
    use ui::skin::Rect;

    use super::*;

    #[test]
    fn the_panel_is_centred_by_its_content() {
        let content = Node { rect: Rect::new(0, 0, 200, 60), ..Node::default() };
        let root = Node { rect: Rect::new(-1, 0, 360, 60), children: vec![content], ..Node::default() };
        let mut panel = Panel { kind: Kind::Result, window: Window::new(root) };
        panel.place(1000);
        let bounds = panel.window.bounds();
        assert_eq!((bounds.x, bounds.y), (400, TOP));
    }

    #[test]
    fn the_thumbs_are_the_votes() {
        let path = |name: &str| vec!["ui_container".to_string(), name.to_string(), "border".to_string()];
        assert_eq!(vote_at(&path("button_like")), Some(Vote::Like));
        assert_eq!(vote_at(&path("button_dislike")), Some(Vote::Dislike));
        assert_eq!(vote_at(&path("quiz_topic")), None);
    }
}
