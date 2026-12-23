use markup::html::{Content, Element};
use ui::layout::Node;

use super::style::CARD_LETTERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Window,
    Card,
}

impl Ground {
    pub fn words(self, text: &str, size: &str, is_bold: bool) -> Node {
        let mut node = Node { kind: "text".into(), caption: text.to_owned(), ..Node::default() };
        if self == Self::Card {
            let face = if is_bold { "Volter Bold" } else { "Volter" };
            node.vars.extend([("font_face", face), ("font_size", CARD_LETTERS)].map(|(name, value)| (name.into(), value.into())));
            return node;
        }
        node.style = 3;
        node.vars.insert("font_size".into(), size.into());
        node.vars.insert("bold".into(), if is_bold { "true" } else { "false" }.into());
        node
    }
}

pub fn darken(element: &mut Element) {
    if matches!(&*element.tag, "p" | "span")
        && let Some((_, class)) = element.attrs.iter_mut().find(|(name, _)| &**name == "class")
    {
        *class = class.replace("skin-3", "").replace("weight-bold", "strong").into();
    }
    for child in &mut element.children {
        if let Content::Element(child) = child {
            darken(child);
        }
    }
}
