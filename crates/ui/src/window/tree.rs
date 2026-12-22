use std::cell::Cell;
use std::hash::Hasher;
use std::ops::{Deref, DerefMut};

use super::routes::Routes;
use crate::layout::Node;
use crate::skin::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Print {
    pub content: u64,
    pub caret: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Tree {
    node: Node,
    print: Cell<Option<Print>>,
    routes: Routes,
}

impl Tree {
    pub fn new(node: Node) -> Self {
        Self { node, print: Cell::new(None), routes: Routes::default() }
    }

    pub fn into_node(self) -> Node {
        self.node
    }

    pub fn find(&self, name: &str) -> Option<&Node> {
        self.node_at(&[name])
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.node_at_mut(&[name])
    }

    pub fn node_at(&self, path: &[&str]) -> Option<&Node> {
        self.routes.follow(&self.node, path)
    }

    pub fn node_at_mut(&mut self, path: &[&str]) -> Option<&mut Node> {
        let node = self.routes.follow_mut(&mut self.node, path)?;
        self.print.set(None);
        self.routes.outdate();
        Some(node)
    }

    pub fn rect_at(&self, path: &[&str]) -> Option<Rect> {
        self.routes.area(&self.node, path)
    }

    pub fn amend<R>(&mut self, path: &[&str], change: impl FnOnce(&mut Node) -> R) -> Option<R> {
        let node = self.routes.follow_mut(&mut self.node, path)?;
        let before = content(node);
        let changed = change(node);
        if content(node) != before {
            self.print.set(None);
            self.routes.outdate();
        }
        Some(changed)
    }

    pub fn print(&self) -> Print {
        if let Some(print) = self.print.get() {
            return print;
        }
        let print = Print { content: content(&self.node), caret: self.node.shows_caret() };
        self.print.set(Some(print));
        print
    }
}

fn content(node: &Node) -> u64 {
    let mut hasher = ahash::AHasher::default();
    node.fingerprint(&mut hasher);
    hasher.finish()
}

impl From<Node> for Tree {
    fn from(node: Node) -> Self {
        Self::new(node)
    }
}

impl Deref for Tree {
    type Target = Node;

    fn deref(&self) -> &Node {
        &self.node
    }
}

impl DerefMut for Tree {
    fn deref_mut(&mut self) -> &mut Node {
        self.print.set(None);
        self.routes.outdate();
        &mut self.node
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amendment_renews_the_print_only_when_it_changes_the_node() {
        let mut tree = Tree::new(Node { children: vec![Node { name: "field".into(), ..Node::default() }], ..Node::default() });
        let first = tree.print();
        tree.amend(&["field"], |node| node.visible = true);
        assert_eq!(tree.print.get(), Some(first));
        tree.amend(&["field"], |node| node.visible = false);
        assert_eq!(tree.print.get(), None);
        assert_ne!(tree.print(), first);
        assert_eq!(tree.amend(&["absent"], |_| ()), None);
    }

    #[test]
    fn reading_keeps_the_print_and_any_change_renews_it() {
        let child = Node { name: "label".into(), kind: "text".into(), caption: "Hi".into(), ..Node::default() };
        let mut tree = Tree::new(Node { children: vec![child], ..Node::default() });
        let first = tree.print();
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.print.get(), Some(first));
        tree.children[0].caption.push('!');
        assert_eq!(tree.print.get(), None);
        assert_ne!(tree.print(), first);
        tree.children[0].caption.pop();
        assert_eq!(tree.print(), first);
        tree.children[0].vars.insert("caret".into(), "true".into());
        assert!(tree.print().caret);
    }

    #[test]
    fn a_found_node_and_its_area_follow_every_change() {
        let child = |name: &str, x: i32| Node { name: name.into(), rect: Rect::new(x, 1, 5, 5), ..Node::default() };
        let mut tree = Tree::new(Node { rect: Rect::new(10, 20, 50, 50), children: vec![child("a", 2), child("b", 3)], ..Node::default() });
        assert_eq!(tree.rect_at(&["b"]), Some(Rect::new(13, 21, 5, 5)));
        tree.children.remove(0);
        assert_eq!((tree.rect_at(&["b"]), tree.rect_at(&["a"])), (Some(Rect::new(13, 21, 5, 5)), None));
        tree.amend(&["b"], |node| node.children.push(child("a", 4)));
        assert_eq!(tree.rect_at(&["a"]), Some(Rect::new(17, 22, 5, 5)));
        assert_eq!(tree.find_mut("a").map(|node| std::mem::replace(&mut node.name, "c".into())).as_deref(), Some("a"));
        assert_eq!((tree.find("a").is_some(), tree.find("c").is_some()), (false, true));
    }

    #[test]
    fn asking_for_an_absent_node_to_change_keeps_the_print() {
        let mut tree = Tree::new(Node::default());
        let first = tree.print();
        assert!(tree.find_mut("absent").is_none());
        assert_eq!(tree.print.get(), Some(first));
    }
}
