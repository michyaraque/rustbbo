use ui::layout::Node;

use crate::windows::lists;

pub const LIST: &str = "navigationList";
const TITLE: &str = "ITEM_TITLE";
const HIGHLIGHT: &str = "SELECTION_HILIGHT";
const COLORED: &str = "SELECTION_COLOR";
const TEXT_COLOR: &str = "text_color";
const ETCHING: &str = "etching_color";
const SELECTED_TEXT: &str = "0xffffff";

pub struct Navigation {
    prefix: &'static str,
    template: Node,
    rows: usize,
    active: Option<usize>,
    hovered: Option<usize>,
}

impl Navigation {
    pub fn new(root: &mut Node, prefix: &'static str) -> Option<Self> {
        let items = lists::items_mut(root, LIST)?;
        let mut template = (!items.children.is_empty()).then(|| items.children.remove(0))?;
        if let Some(highlight) = template.find_tag_mut(HIGHLIGHT) {
            highlight.visible = false;
        }
        Some(Self { prefix, template, rows: 0, active: None, hovered: None })
    }

    pub fn len(&self) -> usize {
        self.rows
    }

    pub fn active(&self) -> Option<usize> {
        self.active
    }

    pub fn clear(&mut self, root: &mut Node) {
        (self.rows, self.active, self.hovered) = (0, None, None);
        if let Some(items) = lists::items_mut(root, LIST) {
            items.children.clear();
            items.scroll = 0;
        }
    }

    pub fn push(&mut self, root: &mut Node, title: String, finish: impl FnOnce(&mut Node)) {
        let Some(items) = lists::items_mut(root, LIST) else { return };
        let mut row = self.template.clone();
        row.name = format!("{}{}", self.prefix, self.rows).into();
        if let Some(label) = row.find_tag_mut(TITLE) {
            label.caption = title;
        }
        finish(&mut row);
        items.children.push(row);
        self.rows += 1;
    }

    pub fn row_mut<'a>(&self, root: &'a mut Node, index: usize) -> Option<&'a mut Node> {
        root.find_mut(&format!("{}{index}", self.prefix))
    }

    pub fn index_of(&self, path: &[String]) -> Option<usize> {
        path.iter().find_map(|name| name.strip_prefix(self.prefix)?.parse().ok())
    }

    pub fn is_hovered(&self, index: usize) -> bool {
        self.hovered == Some(index)
    }

    fn look(&self, root: &mut Node, index: usize) {
        let lit = self.active == Some(index) || self.hovered == Some(index);
        let normal = self.template.find_tag(TITLE).map(|label| (label.vars.get(TEXT_COLOR).cloned(), label.vars.get(ETCHING).cloned()));
        let Some(row) = self.row_mut(root, index) else { return };
        if let Some(label) = row.find_tag_mut(COLORED) {
            let (color, etching) = normal.unwrap_or_default();
            label.vars.insert(TEXT_COLOR.into(), if lit { SELECTED_TEXT.into() } else { color.unwrap_or_default() });
            match etching.filter(|_| lit) {
                Some(etching) => label.vars.insert(ETCHING.into(), etching),
                None => label.vars.insert(ETCHING.into(), "0x00000000".into()),
            };
        }
        if let Some(highlight) = row.find_tag_mut(HIGHLIGHT) {
            highlight.visible = lit;
        }
    }

    pub fn hover(&mut self, root: &mut Node, hovered: Option<usize>) -> Option<[Option<usize>; 2]> {
        if self.hovered == hovered {
            return None;
        }
        let changed = [std::mem::replace(&mut self.hovered, hovered), hovered];
        for index in changed.into_iter().flatten() {
            self.look(root, index);
        }
        Some(changed)
    }

    pub fn activate(&mut self, root: &mut Node, index: usize) -> bool {
        if self.active == Some(index) {
            return false;
        }
        let before = self.active.replace(index);
        for index in before.into_iter().chain([index]) {
            self.look(root, index);
        }
        true
    }
}
