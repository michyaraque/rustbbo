use std::cell::{RefCell, RefMut};
use std::hash::{BuildHasher, Hasher};

use ahash::{AHashMap, AHasher, RandomState};

use crate::layout::Node;
use crate::skin::Rect;

const KEPT: usize = 512;

#[derive(Debug, Default)]
struct Route {
    names: Vec<Box<str>>,
    steps: Vec<u32>,
    age: Option<u64>,
    found: bool,
}

impl Route {
    fn leads_to(&self, path: &[&str]) -> bool {
        self.names.len() == path.len() && self.names.iter().zip(path).all(|(known, name)| **known == **name)
    }

    fn renew(&mut self, root: &Node, path: &[&str]) {
        self.steps.clear();
        let mut node = root;
        self.found = path.iter().all(|name| {
            let start = self.steps.len();
            if !descend(node, name, &mut self.steps) {
                return false;
            }
            self.steps[start..].reverse();
            node = self.steps[start..].iter().fold(node, |node, &step| &node.children[step as usize]);
            true
        });
    }
}

fn descend(node: &Node, name: &str, steps: &mut Vec<u32>) -> bool {
    if &*node.name == name {
        return true;
    }
    for (index, child) in node.children.iter().enumerate() {
        if descend(child, name, steps) {
            steps.push(index as u32);
            return true;
        }
    }
    false
}

#[derive(Debug, Default)]
pub struct Routes {
    known: RefCell<AHashMap<u64, Route>>,
    hashes: RandomState,
    age: u64,
}

impl Clone for Routes {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Routes {
    pub fn outdate(&mut self) {
        self.age += 1;
    }

    pub fn follow<'n>(&self, root: &'n Node, path: &[&str]) -> Option<&'n Node> {
        let route = self.route(root, path)?;
        Some(route.steps.iter().fold(root, |node, &step| &node.children[step as usize]))
    }

    pub fn follow_mut<'n>(&self, root: &'n mut Node, path: &[&str]) -> Option<&'n mut Node> {
        let route = self.route(root, path)?;
        Some(route.steps.iter().fold(root, |node, &step| &mut node.children[step as usize]))
    }

    pub fn area(&self, root: &Node, path: &[&str]) -> Option<Rect> {
        let route = self.route(root, path)?;
        let (_, area) = route.steps.iter().fold((root, root.rect), |(node, area), &step| {
            let child = &node.children[step as usize];
            (child, Rect::new(area.x + child.rect.x, area.y + child.rect.y, child.rect.w, child.rect.h))
        });
        Some(area)
    }

    fn route(&self, root: &Node, path: &[&str]) -> Option<RefMut<'_, Route>> {
        let mut known = self.known.borrow_mut();
        let key = self.key(path);
        if known.len() >= KEPT && !known.contains_key(&key) {
            known.clear();
        }
        let route = RefMut::map(known, |known| known.entry(key).or_default());
        self.renewed(route, root, path)
    }

    fn renewed<'r>(&self, mut route: RefMut<'r, Route>, root: &Node, path: &[&str]) -> Option<RefMut<'r, Route>> {
        let same = route.leads_to(path);
        if !same {
            route.names = path.iter().map(|&name| name.into()).collect();
        }
        if !same || route.age != Some(self.age) {
            route.renew(root, path);
            route.age = Some(self.age);
        }
        route.found.then_some(route)
    }

    fn key(&self, path: &[&str]) -> u64 {
        let mut hasher: AHasher = self.hashes.build_hasher();
        for name in path {
            hasher.write(name.as_bytes());
            hasher.write_u8(u8::MAX);
        }
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    fn steps(routes: &Routes, root: &Node, path: &[&str]) -> Option<Vec<u32>> {
        routes.route(root, path).map(|route| route.steps.clone())
    }

    #[test]
    fn a_route_leads_to_the_first_node_of_each_name() {
        let root = node("", vec![node("a", vec![node("x", vec![])]), node("b", vec![node("y", vec![]), node("x", vec![])])]);
        let routes = Routes::default();
        assert_eq!(steps(&routes, &root, &["x"]), Some(vec![0, 0]));
        assert_eq!(steps(&routes, &root, &["b", "x"]), Some(vec![1, 1]));
        assert_eq!(steps(&routes, &root, &["a", "y"]), None);
        assert_eq!(steps(&routes, &root, &[""]), Some(vec![]));
        assert_eq!(steps(&routes, &root, &[]), Some(vec![]));
    }

    #[test]
    fn an_outdated_route_is_searched_again() {
        let mut routes = Routes::default();
        let before = node("", vec![node("a", vec![])]);
        assert_eq!((steps(&routes, &before, &["a"]), steps(&routes, &before, &["b"])), (Some(vec![0]), None));
        let after = node("", vec![node("b", vec![]), node("a", vec![])]);
        routes.outdate();
        assert_eq!((steps(&routes, &after, &["a"]), steps(&routes, &after, &["b"])), (Some(vec![1]), Some(vec![0])));
    }

    #[test]
    fn known_routes_stay_bounded() {
        let routes = Routes::default();
        let root = node("", Vec::new());
        for index in 0..2 * KEPT {
            assert_eq!(steps(&routes, &root, &[&index.to_string()]), None);
        }
        assert!(routes.known.borrow().len() <= KEPT);
    }
}
