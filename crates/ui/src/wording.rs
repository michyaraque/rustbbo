use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::layout::{Node, TOOL_TIP_CAPTION};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Caption,
    ToolTip,
    Item(usize),
}

#[derive(Debug, Clone)]
pub struct Worded {
    place: Place,
    key: Box<str>,
    written: u64,
    epoch: u32,
}

impl Worded {
    pub fn new(place: Place, key: &str, text: &str) -> Self {
        Self { place, key: key.into(), written: print(text), epoch: 0 }
    }
}

fn print(text: &str) -> u64 {
    let mut hasher = ahash::AHasher::default();
    text.hash(&mut hasher);
    hasher.finish()
}

type Lookup = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

#[derive(Clone, Default)]
pub struct Wording {
    epoch: u32,
    lookup: Option<Lookup>,
}

impl fmt::Debug for Wording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wording").field("epoch", &self.epoch).finish_non_exhaustive()
    }
}

impl Wording {
    pub fn change(&mut self, lookup: impl Fn(&str) -> Option<String> + Send + Sync + 'static) {
        self.epoch += 1;
        self.lookup = Some(Arc::new(lookup));
    }

    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    pub fn write(&self, node: &mut Node) -> bool {
        let Some(lookup) = self.lookup.as_ref() else { return false };
        let mut is_changed = false;
        for at in 0..node.worded.len() {
            let worded = &mut node.worded[at];
            if worded.epoch == self.epoch {
                continue;
            }
            worded.epoch = self.epoch;
            let place = worded.place;
            let shown = match place {
                Place::Caption => Some(node.caption.as_str()),
                Place::ToolTip => node.vars.get(TOOL_TIP_CAPTION).map(|tip| &**tip),
                Place::Item(index) => node.items.get(index).map(String::as_str),
            };
            if shown.is_none_or(|shown| print(shown) != worded.written) {
                continue;
            }
            let Some(text) = lookup(&worded.key).filter(|text| shown != Some(text)) else { continue };
            worded.written = print(&text);
            is_changed = true;
            match place {
                Place::Caption => node.set_caption(&text),
                Place::ToolTip => drop(node.vars.insert(TOOL_TIP_CAPTION.into(), text.into())),
                Place::Item(index) => node.items[index] = text,
            }
        }
        node.children.iter_mut().fold(is_changed, |is_changed, child| self.write(child) || is_changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labelled(key: &str, text: &str) -> Node {
        Node { caption: text.into(), worded: vec![Worded::new(Place::Caption, key, text)], ..Node::default() }
    }

    fn wording(texts: &'static [(&'static str, &'static str)]) -> Wording {
        let mut wording = Wording::default();
        wording.change(move |key| texts.iter().find(|(known, _)| *known == key).map(|(_, text)| (*text).to_owned()));
        wording
    }

    #[test]
    fn a_text_is_written_in_each_language_that_comes() {
        let mut root = Node { children: vec![labelled("help", "Help")], ..Node::default() };
        assert!(!Wording::default().write(&mut root));
        let mut words = wording(&[("help", "Ayuda")]);
        assert!(words.write(&mut root) && !words.write(&mut root));
        assert_eq!(root.children[0].caption, "Ayuda");
        words.change(|_| Some("Hilfe".into()));
        assert!(words.write(&mut root));
        assert_eq!(root.children[0].caption, "Hilfe");
    }

    #[test]
    fn what_somebody_wrote_or_has_no_translation_stays() {
        let mut written = labelled("coins", "0");
        written.caption = "1337".into();
        let mut root = Node { children: vec![written, labelled("new", "New")], ..Node::default() };
        assert!(!wording(&[("coins", "Monedas")]).write(&mut root));
        assert_eq!((root.children[0].caption.as_str(), root.children[1].caption.as_str()), ("1337", "New"));
    }

    #[test]
    fn tool_tips_and_options_change_too() {
        let mut node = Node {
            items: vec!["All".into(), "Mine".into()],
            worded: vec![Worded::new(Place::ToolTip, "tip", "Close"), Worded::new(Place::Item(1), "mine", "Mine")],
            ..Node::default()
        };
        node.vars.insert(TOOL_TIP_CAPTION.into(), "Close".into());
        assert!(wording(&[("tip", "Cerrar"), ("mine", "Mío")]).write(&mut node));
        assert_eq!(node.var(TOOL_TIP_CAPTION), Some("Cerrar"));
        assert_eq!(node.items, ["All", "Mío"]);
    }
}
