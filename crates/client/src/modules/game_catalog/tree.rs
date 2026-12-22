use proto::messages::CatalogNode;

use crate::search::fuzzy::{Match, Query};

pub type Path = Vec<usize>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStyle {
    Top,
    Sub,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: Path,
    pub depth: usize,
    pub style: RowStyle,
    pub branch: bool,
    pub open: bool,
    pub active: bool,
}

pub struct Navigation {
    pub root: CatalogNode,
    deep: bool,
    filtered: Option<Vec<Path>>,
    tab: Option<usize>,
    chain: Vec<Path>,
    open: Vec<Path>,
    active: Option<Path>,
}

pub fn node_at<'a>(root: &'a CatalogNode, path: &[usize]) -> Option<&'a CatalogNode> {
    path.iter().try_fold(root, |node, &i| node.children.get(i))
}

fn has_page(node: &CatalogNode) -> bool {
    super::market::has_layout(node.page_id)
}

fn path_to_layout(node: &CatalogNode, base: &Path) -> Vec<Path> {
    for (i, child) in node.children.iter().enumerate().filter(|(_, c)| c.visible) {
        let mut path = base.clone();
        path.push(i);
        if has_page(child) {
            return vec![path];
        }
        if !child.children.is_empty() {
            let mut rest = path_to_layout(child, &path);
            if !rest.is_empty() {
                rest.insert(0, path);
                return rest;
            }
        }
    }
    Vec::new()
}

fn find(node: &CatalogNode, wanted: &impl Fn(&CatalogNode) -> bool, base: &mut Path) -> bool {
    for (i, child) in node.children.iter().enumerate() {
        base.push(i);
        if wanted(child) || find(child, wanted, base) {
            return true;
        }
        base.pop();
    }
    false
}

impl Navigation {
    pub fn new(root: CatalogNode, deep: bool) -> Self {
        Self { root, deep, filtered: None, tab: None, chain: Vec::new(), open: Vec::new(), active: None }
    }

    pub fn tabs(&self) -> impl Iterator<Item = (usize, &CatalogNode)> {
        self.root.children.iter().enumerate().filter(|(_, c)| c.visible)
    }

    pub fn tab(&self) -> Option<usize> {
        self.tab
    }

    pub fn node(&self, path: &[usize]) -> Option<&CatalogNode> {
        node_at(&self.root, path)
    }

    pub fn select_tab(&mut self, tab: usize) -> Option<i32> {
        let node = self.root.children.get(tab).filter(|n| n.visible)?;
        self.filtered = None;
        self.tab = Some(tab);
        let base = vec![tab];
        let path = path_to_layout(node, &base);
        if path.is_empty() {
            return has_page(node).then_some(node.page_id);
        }
        let last = path.len() - 1;
        let mut page = None;
        for (i, p) in path.into_iter().enumerate() {
            if i == last || !self.chain.contains(&p) {
                page = self.activate(&p).or(page);
            }
        }
        page
    }

    pub fn activate(&mut self, path: &[usize]) -> Option<i32> {
        let node = node_at(&self.root, path)?;
        let page = has_page(node).then_some(node.page_id);
        let was_current = self.chain.iter().any(|p| p == path);
        let was_open = self.open.iter().any(|p| p == path);
        self.chain.retain(|p| p.len() < path.len());
        let chain = &self.chain;
        self.open.retain(|p| chain.contains(p));
        if !(was_current && was_open) {
            self.open.push(path.to_vec());
        }
        if !self.chain.iter().any(|p| p == path) {
            self.chain.push(path.to_vec());
        }
        self.active = Some(path.to_vec());
        page
    }

    pub fn find(&self, wanted: impl Fn(&CatalogNode) -> bool) -> Option<Path> {
        let mut path = Path::new();
        find(&self.root, &wanted, &mut path).then_some(path)
    }

    pub fn page_node(&self, page_id: i32) -> Option<&CatalogNode> {
        self.find(|n| n.page_id == page_id).and_then(|p| node_at(&self.root, &p))
    }

    pub fn open_at(&mut self, path: &[usize]) -> Option<i32> {
        self.filtered = None;
        self.tab = path.first().copied();
        self.chain.clear();
        self.open.clear();
        for depth in 2..path.len() {
            self.open.push(path[..depth].to_vec());
            self.chain.push(path[..depth].to_vec());
        }
        self.activate(path)
    }

    fn style(&self, depth: usize) -> RowStyle {
        let top = if self.deep { depth <= 2 } else { depth == 1 };
        if top { RowStyle::Top } else { RowStyle::Sub }
    }

    pub fn has_visible_offer(&self, offer_id: i32) -> bool {
        self.find(|n| n.visible && n.offer_ids.contains(&offer_id)).is_some()
    }

    pub fn pages_with_offer(&self, offer_id: i32, out: &mut Vec<i32>) {
        fn walk(node: &CatalogNode, offer_id: i32, out: &mut Vec<i32>) {
            for child in &node.children {
                if child.visible && child.offer_ids.contains(&offer_id) && !out.contains(&child.page_id) {
                    out.push(child.page_id);
                }
                walk(child, offer_id, out);
            }
        }
        walk(&self.root, offer_id, out);
    }

    pub fn filter(&mut self, query: &mut Query, lines: &[String], pages: &[i32]) {
        let mut marked = self.matching(query, Match::Words, lines, pages);
        if marked.is_empty() {
            marked = self.matching(query, Match::Typo, lines, pages);
        }
        self.chain.clear();
        self.open.clear();
        self.active = None;
        self.filtered = Some(marked);
    }

    fn matching(&self, query: &mut Query, loosest: Match, lines: &[String], pages: &[i32]) -> Vec<Path> {
        fn navigable(node: &CatalogNode) -> bool {
            super::market::is_navigable(node)
        }
        fn matches(node: &CatalogNode, query: &mut Query, loosest: Match, lines: &[String], pages: &[i32]) -> bool {
            if pages.contains(&node.page_id) {
                return true;
            }
            if [&node.localization, &node.page_name].into_iter().filter_map(|name| query.find(name)).any(|found| found <= loosest) {
                return true;
            }
            let text: String = format!("{} {}", node.page_name, node.localization)
                .to_lowercase()
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
                .collect();
            lines.iter().any(|l| text.contains(l.as_str()))
        }
        fn subtree(node: &CatalogNode, path: &Path, out: &mut Vec<Path>) {
            if navigable(node) {
                out.push(path.clone());
            }
            for (i, child) in node.children.iter().enumerate() {
                let mut p = path.clone();
                p.push(i);
                subtree(child, &p, out);
            }
        }
        fn mark(
            node: &CatalogNode,
            path: &Path,
            (query, loosest): (&mut Query, Match),
            (lines, pages): (&[String], &[i32]),
            out: &mut Vec<Path>,
        ) -> bool {
            if navigable(node) && matches(node, query, loosest, lines, pages) {
                subtree(node, path, out);
                return true;
            }
            let mut any = false;
            for (i, child) in node.children.iter().enumerate() {
                let mut p = path.clone();
                p.push(i);
                any |= mark(child, &p, (&mut *query, loosest), (lines, pages), out);
            }
            if any && navigable(node) {
                out.push(path.clone());
            }
            any
        }
        let mut marked = Vec::new();
        mark(&self.root, &Path::new(), (query, loosest), (lines, pages), &mut marked);
        marked
    }

    fn filtered_rows(&self, node: &CatalogNode, base: &Path, depth: usize, marked: &[Path], rows: &mut Vec<Row>) {
        for (i, child) in node.children.iter().enumerate() {
            let mut path = base.clone();
            path.push(i);
            if child.visible && marked.contains(&path) {
                rows.push(Row {
                    depth: depth + 1,
                    style: self.style(depth + 1),
                    branch: !child.children.is_empty(),
                    open: false,
                    active: self.active.as_ref() == Some(&path),
                    path: path.clone(),
                });
                self.filtered_rows(child, &path, depth + 1, marked, rows);
            } else {
                self.filtered_rows(child, &path, depth, marked, rows);
            }
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if let Some(marked) = &self.filtered {
            self.filtered_rows(&self.root, &Path::new(), 1, marked, &mut rows);
            return rows;
        }
        if let Some(tab) = self.tab
            && let Some(node) = self.root.children.get(tab)
        {
            self.push_children(node, &vec![tab], &mut rows);
        }
        rows
    }

    fn push_children(&self, node: &CatalogNode, base: &Path, rows: &mut Vec<Row>) {
        for (i, child) in node.children.iter().enumerate().filter(|(_, c)| c.visible) {
            let mut path = base.clone();
            path.push(i);
            let open = self.open.contains(&path);
            let depth = path.len();
            rows.push(Row {
                depth,
                style: self.style(depth),
                branch: !child.children.is_empty(),
                open,
                active: self.active.as_ref() == Some(&path),
                path: path.clone(),
            });
            if open {
                self.push_children(child, &path, rows);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(page_id: i32, name: &str, children: Vec<CatalogNode>) -> CatalogNode {
        CatalogNode { visible: true, icon: 1, page_id, page_name: name.into(), localization: name.into(), offer_ids: vec![], children }
    }

    fn tree() -> CatalogNode {
        n(
            -1,
            "root",
            vec![
                n(-1, "furni", vec![n(-1, "shop", vec![n(10, "norja", vec![]), n(11, "plants", vec![])]), n(12, "lights", vec![])]),
                n(1, "front", vec![]),
            ],
        )
    }

    fn names(nav: &Navigation) -> Vec<(String, RowStyle, bool, bool)> {
        nav.rows().iter().map(|r| (nav.node(&r.path).unwrap().page_name.clone(), r.style, r.open, r.active)).collect()
    }

    #[test]
    fn selecting_a_tab_opens_the_first_page_and_its_branch() {
        let mut nav = Navigation::new(tree(), true);
        assert_eq!(nav.select_tab(0), Some(10));
        assert_eq!(
            names(&nav),
            vec![
                ("shop".into(), RowStyle::Top, true, false),
                ("norja".into(), RowStyle::Sub, true, true),
                ("plants".into(), RowStyle::Sub, false, false),
                ("lights".into(), RowStyle::Top, false, false),
            ]
        );
        assert_eq!(nav.select_tab(1), Some(1));
        assert!(nav.rows().is_empty());
    }

    #[test]
    fn activating_an_open_branch_again_closes_it() {
        let mut nav = Navigation::new(tree(), true);
        nav.select_tab(0);
        assert_eq!(nav.activate(&[0, 0]), None);
        assert_eq!(names(&nav).len(), 2);
        nav.activate(&[0, 0]);
        assert_eq!(names(&nav).len(), 4);
        assert_eq!(nav.activate(&[0, 1]), Some(12));
        assert_eq!(names(&nav).last().unwrap(), &("lights".into(), RowStyle::Top, true, true));
    }

    #[test]
    fn opening_a_page_by_name_reveals_its_branch() {
        let mut nav = Navigation::new(tree(), true);
        let path = nav.find(|n| n.page_name == "plants").unwrap();
        assert_eq!(nav.open_at(&path), Some(11));
        assert_eq!(nav.tab(), Some(0));
        let rows = names(&nav);
        assert_eq!(rows[0], ("shop".into(), RowStyle::Top, true, false));
        assert_eq!(rows[2], ("plants".into(), RowStyle::Sub, true, true));
    }

    #[test]
    fn search_lists_matching_pages_and_their_parents() {
        let mut nav = Navigation::new(tree(), true);
        nav.select_tab(0);
        for typed in ["plan", "plnats"] {
            nav.filter(&mut Query::new(typed), &[], &[]);
            assert_eq!(names(&nav), vec![("plants".into(), RowStyle::Top, false, false)], "{typed}");
        }
        nav.filter(&mut Query::new(""), &[], &[12]);
        assert!(names(&nav).iter().any(|r| r.0 == "lights"));
        assert_eq!(nav.select_tab(0), Some(10));
        assert_eq!(names(&nav).len(), 4);
    }

    #[test]
    fn finds_the_node_of_a_page() {
        let nav = Navigation::new(tree(), false);
        assert_eq!(nav.page_node(11).map(|n| n.page_name.as_str()), Some("plants"));
        assert!(nav.page_node(99).is_none());
    }
}
