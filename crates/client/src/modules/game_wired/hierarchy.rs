use ui::layout::Node;
use ui::skin::Rect;
use ui::tag;

use super::form::Caption;
use super::shades::{Palette, ink, opaque, restyle_scrollbar};

pub const KEYBOARD: &str = "keyboard";
const KEY_ORDER: [&str; 6] = ["key_left", "key_right", "key_up", "key_down", "key_space", "key_enter"];
pub const MAX_COLUMN_HEIGHT: i32 = 300;
const MIN_COLUMN_WIDTH: i32 = 180;
const MAX_COLUMN_WIDTH: i32 = 280;
const COLUMN_BORDER: i32 = 4;
const LABEL_INSET: i32 = 30;
const ARROW_INSET: i32 = 16;
const HOVER_COLOR: u32 = 0xFFE0_E0E0;
const SELECTED_COLOR: u32 = 0xFFB8_E2FC;
const EVEN_COLOR: u32 = 0xFFEF_EFEF;
const ODD_COLOR: u32 = 0xFFF9_F9FA;
const COLUMN_PREFIX: &str = "hierarchy_column_";
pub const ROW_PREFIX: &str = "hierarchy_row_";
const UNSELECTED: &str = "wired.ui.input.select";
const SEPARATOR: &str = ">";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: Caption,
    pub value: Option<String>,
    pub children: Vec<Choice>,
}

impl Choice {
    pub fn branch(&self) -> bool {
        !self.children.is_empty()
    }

    fn key(&self) -> &str {
        match &self.label {
            Caption::Raw(text) | Caption::Key(text) => text,
            _ => "",
        }
    }
}

pub struct Leaf {
    pub path: &'static str,
    pub label: Caption,
    pub value: String,
}

pub fn grouped(leaves: impl IntoIterator<Item = Leaf>, group_label: impl Fn(&str) -> Caption) -> Vec<Choice> {
    let mut root: Vec<Choice> = Vec::new();
    let mut groups: Vec<(&str, usize)> = Vec::new();
    for Leaf { path, label, value } in leaves {
        let leaf = Choice { label, value: Some(value), children: Vec::new() };
        let Some((group, _)) = path.split_once('.') else {
            root.push(leaf);
            continue;
        };
        let at = match groups.iter().find(|(name, _)| *name == group) {
            Some(&(_, at)) => at,
            None => {
                root.push(Choice { label: group_label(group), value: None, children: Vec::new() });
                groups.push((group, root.len() - 1));
                root.len() - 1
            }
        };
        root[at].children.push(leaf);
    }
    root
}

pub fn from_paths(paths: &[String]) -> Vec<Choice> {
    let mut root: Vec<Choice> = Vec::new();
    for path in paths {
        let parts: Vec<&str> = path.split('.').collect();
        let mut level = &mut root;
        for (d, part) in parts.iter().enumerate() {
            let at = match level.iter().position(|c| c.key() == *part) {
                Some(at) => at,
                None => {
                    let value = (d == parts.len() - 1).then(|| path.clone());
                    level.push(Choice { label: Caption::Raw(part.to_string()), value, children: Vec::new() });
                    level.len() - 1
                }
            };
            level = &mut level[at].children;
        }
    }
    if let Some(keyboard) = root.iter_mut().find(|c| c.key() == KEYBOARD) {
        keyboard.children.sort_by(|a, b| {
            let rank = |c: &Choice| KEY_ORDER.iter().position(|k| *k == c.key());
            match (rank(a), rank(b)) {
                (None, None) => a.key().cmp(b.key()),
                (x, y) => x.map_or(-1, |v| v as i32).cmp(&y.map_or(-1, |v| v as i32)),
            }
        });
    }
    root
}

fn find_path(options: &[Choice], value: &str) -> Option<Vec<usize>> {
    for (i, c) in options.iter().enumerate() {
        if !c.branch() && c.value.as_deref() == Some(value) {
            return Some(vec![i]);
        }
        if c.branch()
            && let Some(mut rest) = find_path(&c.children, value)
        {
            rest.insert(0, i);
            return Some(rest);
        }
    }
    None
}

fn row_color(palette: Option<&Palette>, index: usize, hovered: bool, selected: bool) -> u32 {
    let is_even = index.is_multiple_of(2);
    match palette {
        Some(palette) if hovered => palette.over,
        Some(palette) if selected => palette.choice,
        Some(palette) if is_even => palette.stripe,
        Some(palette) => palette.alternate,
        None if hovered => HOVER_COLOR,
        None if selected => SELECTED_COLOR,
        None if is_even => EVEN_COLOR,
        None => ODD_COLOR,
    }
}

pub fn shade_selector(dropdown: &mut Node, palette: &Palette) {
    if let Some(border) = dropdown.find_mut("selector_border") {
        border.style = palette.input_style();
        border.color = Some(palette.field);
    }
    if let Some(label) = dropdown.find_mut("selection_label") {
        shade_text(label, palette);
    }
    if let Some(arrow) = dropdown.find_mut("down_arrow") {
        arrow.color = Some(opaque(palette.arrow));
    }
}

fn shade_text(label: &mut Node, palette: &Palette) {
    ink(label, palette.ink);
    label.vars.insert("etching_color".into(), "0x0".into());
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Column {
    pub path: Vec<usize>,
    pub hovered: Option<usize>,
    pub rect: Rect,
    pub scroll: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hierarchy {
    pub options: Vec<Choice>,
    pub value: String,
    pub selected: Vec<usize>,
    pub columns: Vec<Column>,
    pub disabled: bool,
}

impl Hierarchy {
    fn level(&self, path: &[usize]) -> &[Choice] {
        let mut level = self.options.as_slice();
        for &i in path {
            level = &level[i].children;
        }
        level
    }

    pub fn set_options(&mut self, options: Vec<Choice>) {
        self.options = options;
        let value = self.value.clone();
        self.select(&value);
    }

    pub fn select(&mut self, value: &str) {
        self.close();
        self.value = value.to_string();
        self.selected = find_path(&self.options, value).unwrap_or_default();
    }

    pub fn caption(&self) -> Caption {
        if self.selected.is_empty() {
            return if self.value.is_empty() { Caption::key(UNSELECTED) } else { Caption::Raw(self.value.clone()) };
        }
        let mut labels = Vec::new();
        let mut level = self.options.as_slice();
        for &i in &self.selected {
            if !labels.is_empty() {
                labels.push(Caption::Raw(SEPARATOR.into()));
            }
            labels.push(level[i].label.clone());
            level = &level[i].children;
        }
        Caption::Joined(labels)
    }

    pub fn leaves(&self) -> Vec<(Caption, String)> {
        fn gather(options: &[Choice], before: &[Caption], found: &mut Vec<(Caption, String)>) {
            for choice in options {
                let mut labels = before.to_vec();
                if !labels.is_empty() {
                    labels.push(Caption::Raw(SEPARATOR.into()));
                }
                labels.push(choice.label.clone());
                match &choice.value {
                    Some(value) if !choice.branch() => found.push((Caption::Joined(labels), value.clone())),
                    _ => gather(&choice.children, &labels, found),
                }
            }
        }
        let mut found = Vec::new();
        gather(&self.options, &[], &mut found);
        found
    }

    pub fn is_open(&self) -> bool {
        !self.columns.is_empty()
    }

    pub fn open(&mut self) -> bool {
        if self.disabled || self.options.is_empty() || self.is_open() {
            return false;
        }
        self.columns.push(Column::default());
        true
    }

    pub fn close(&mut self) {
        self.columns.clear();
    }

    pub fn hover(&mut self, depth: usize, row: usize) {
        let Some(column) = self.columns.get(depth) else { return };
        if column.hovered == Some(row) {
            return;
        }
        let mut path = column.path.clone();
        self.columns.truncate(depth + 1);
        self.columns[depth].hovered = Some(row);
        path.push(row);
        if self.level(&self.columns[depth].path).get(row).is_some_and(Choice::branch) {
            self.columns.push(Column { path, ..Column::default() });
        }
    }

    pub fn scroll_to(&mut self, depth: usize, scroll: i32) {
        self.columns.truncate(depth + 1);
        if let Some(column) = self.columns.get_mut(depth) {
            column.hovered = None;
            column.scroll = scroll;
        }
    }

    pub fn choose(&mut self, depth: usize, row: usize) -> Option<String> {
        let column = self.columns.get(depth)?;
        let choice = self.level(&column.path).get(row)?.clone();
        if choice.branch() {
            self.hover(depth, row);
            return None;
        }
        let value = choice.value?;
        let mut path = column.path.clone();
        path.push(row);
        self.selected = path;
        self.value = value.clone();
        self.close();
        Some(value)
    }

    pub fn column_width(selector: i32, desktop: (i32, i32)) -> i32 {
        desktop.0.min(MIN_COLUMN_WIDTH.max(MAX_COLUMN_WIDTH.min(selector)))
    }

    pub fn column(
        &self,
        depth: usize,
        (template, row): (&Node, &Node),
        width: i32,
        desktop: (i32, i32),
        palette: Option<&Palette>,
        text: &impl Fn(&str) -> Option<String>,
    ) -> Node {
        let column = &self.columns[depth];
        let level = self.level(&column.path);
        let mut node = template.clone();
        node.visible = true;
        node.name = format!("{COLUMN_PREFIX}{depth}").into();
        let max = MAX_COLUMN_HEIGHT.min(desktop.1);
        let height = (level.len() as i32 * row.rect.h).min(row.rect.h.max(max - COLUMN_BORDER));
        node.resize(width, height + COLUMN_BORDER);
        if let Some(palette) = palette {
            node.style = palette.input_style();
            node.color = Some(palette.field);
            restyle_scrollbar(&mut node, palette);
        }
        let selected_value = (!self.selected.is_empty()).then_some(self.value.as_str());
        if let Some(nodes) = node.find_mut("nodes") {
            nodes.resize(width - COLUMN_BORDER, height);
            if let Some(list) = nodes.find_tag_mut(tag::ITEMLIST) {
                list.scroll = column.scroll;
                list.children = level
                    .iter()
                    .enumerate()
                    .map(|(i, choice)| {
                        let mut r = row.clone();
                        r.visible = true;
                        r.name = format!("{ROW_PREFIX}{depth}_{i}").into();
                        let w = width - COLUMN_BORDER;
                        let h = r.rect.h;
                        r.resize(w, h);
                        let selected = selected_value.is_some() && choice.value.as_deref() == selected_value;
                        r.color = Some(row_color(palette, i, column.hovered == Some(i), selected));
                        let inert = !choice.branch() && choice.value.is_none();
                        if let Some(label) = r.find_mut("node_label") {
                            label.caption = choice.label.localized(text);
                            label.rect.w = (w - LABEL_INSET).max(0);
                            if let Some(palette) = palette {
                                shade_text(label, palette);
                            }
                            if inert {
                                label.blend = 0.5;
                            }
                        }
                        if let Some(arrow) = r.find_mut("branch_arrow") {
                            arrow.visible = choice.branch();
                            if let Some(palette) = palette {
                                arrow.color = Some(opaque(palette.arrow));
                            }
                            arrow.rect.x = w - ARROW_INSET;
                        }
                        r
                    })
                    .collect();
            }
        }
        node
    }
}

pub fn column_scroll(popup: &Node, depth: usize) -> i32 {
    popup.find(&format!("{COLUMN_PREFIX}{depth}")).and_then(|c| c.find_tag(tag::ITEMLIST)).map_or(0, |list| list.scroll)
}

pub fn row_at(path: &[String]) -> Option<(usize, usize)> {
    let rest = path.iter().find_map(|p| p.strip_prefix(ROW_PREFIX))?;
    let (depth, row) = rest.split_once('_')?;
    Some((depth.parse().ok()?, row.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn paths_become_a_tree_with_keys_in_the_reference_order() {
        let tree = from_paths(&paths(&["keyboard.key_q", "keyboard.key_space", "keyboard.key_left", "notification.primary"]));
        let keys: Vec<&str> = tree[0].children.iter().map(Choice::key).collect();
        assert_eq!(keys, ["key_q", "key_left", "key_space"]);
        assert_eq!(tree[1].children[0].value.as_deref(), Some("notification.primary"));
    }

    #[test]
    fn dotted_leaves_share_the_group_of_their_prefix() {
        let leaf = |path: &'static str| Leaf { path, label: Caption::Raw(path.into()), value: path.into() };
        let tree = grouped([leaf(""), leaf("ranch.egg"), leaf("eye"), leaf("ranch.corn")], |g| Caption::key(g));
        assert_eq!(tree.iter().map(Choice::key).collect::<Vec<_>>(), ["", "ranch", "eye"]);
        assert_eq!(tree[1].children.len(), 2);
        let mut h = Hierarchy { options: tree, ..Hierarchy::default() };
        h.select("");
        assert_eq!(h.selected, vec![0]);
        h.select("ranch.corn");
        assert_eq!(h.selected, vec![1, 1]);
    }

    #[test]
    fn choosing_walks_the_branches_and_names_the_path() {
        let mut h = Hierarchy::default();
        h.set_options(from_paths(&paths(&["warning.primary", "warning.secondary", "close"])));
        assert_eq!(h.caption(), Caption::key(UNSELECTED));
        assert!(h.open());
        h.hover(0, 0);
        assert_eq!(h.columns.len(), 2);
        h.scroll_to(0, 40);
        assert_eq!((h.columns.len(), h.columns[0].hovered, h.columns[0].scroll), (1, None, 40));
        h.hover(0, 0);
        assert_eq!((h.columns[0].scroll, h.columns[1].scroll), (40, 0));
        assert_eq!(h.choose(1, 1).as_deref(), Some("warning.secondary"));
        assert!(!h.is_open());
        assert_eq!(h.caption().localized(&|_| None), "warning > secondary");
        h.select("unknown");
        assert_eq!(h.caption(), Caption::Raw("unknown".into()));
    }
}
