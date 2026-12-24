use plugins::events::TextPlace;
use ui::layout::Node;
use ui::skin::Rect;

use super::choices::Author;

const PLACE: &str = "read_as";
const NAME: &str = "read_name";
const ID: &str = "read_id";
const MINE: &str = "read_mine";
const CARET: &str = "caret";

pub struct MarkedText<'n> {
    pub node: &'n Node,
    pub rect: Rect,
    pub seen: Rect,
}

pub fn letting_read(node: &mut Node, place: TextPlace, author: &Author) {
    node.vars.insert(PLACE.into(), place.name().into());
    node.vars.insert(NAME.into(), author.name.as_str().into());
    node.vars.insert(MINE.into(), author.is_mine.to_string().into());
    match author.id {
        Some(id) => node.vars.insert(ID.into(), id.to_string().into()),
        None => node.vars.remove(ID),
    };
}

pub fn reading_of(node: &Node) -> Option<(TextPlace, Author)> {
    let place = node.var(PLACE)?;
    let place = TextPlace::ALL.iter().copied().find(|known| known.name() == place)?;
    let id = node.var(ID).and_then(|id| id.parse().ok());
    Some((place, Author { name: node.var(NAME).unwrap_or_default().to_owned(), id, is_mine: node.var(MINE) == Some("true") }))
}

pub fn marked_texts<'n>(node: &'n Node, origin: (i32, i32), outer: Option<Rect>, out: &mut Vec<MarkedText<'n>>) {
    if !node.visible {
        return;
    }
    let rect = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
    let seen = outer.map_or(rect, |outer| outer.intersect(rect));
    if node.vars.contains_key(PLACE) && node.var(CARET) != Some("true") && !node.caption.is_empty() && seen.w > 0 && seen.h > 0 {
        out.push(MarkedText { node, rect, seen });
    }
    let inner = if node.clipping { Some(seen) } else { outer };
    node.children.iter().for_each(|child| marked_texts(child, (rect.x, rect.y), inner, out));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marked_text_is_read_while_it_is_seen_and_not_being_written() {
        let author = Author { name: "Pip".into(), id: Some(7), is_mine: false };
        let mut text = Node { caption: ":sit".into(), rect: Rect::new(4, -10, 50, 60), ..Node::default() };
        letting_read(&mut text, TextPlace::Motto, &author);
        assert_eq!(reading_of(&text), Some((TextPlace::Motto, author)));
        let mut root = Node { children: vec![text], rect: Rect::new(0, 0, 40, 30), clipping: true, ..Node::default() };
        let seen = |root: &Node| {
            let mut found = Vec::new();
            marked_texts(root, (100, 200), None, &mut found);
            found.first().map(|text| text.seen)
        };
        assert_eq!(seen(&root), Some(Rect::new(104, 200, 36, 30)));
        root.children[0].vars.insert(CARET.into(), "true".into());
        assert_eq!(seen(&root), None);
        root.children[0].vars.remove(CARET);
        root.visible = false;
        assert_eq!(seen(&root), None);
    }
}
