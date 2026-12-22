use proto::messages::WiredVariable;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::skin::Rect;
use ui::window::{Context, Window};

use super::super::variables::{TYPE_CUSTOM, TYPE_DYNAMIC, TYPE_INTERNAL};
use super::tree::{TreeNode, tree};
use super::{ILLUMINA_STYLE, INPUT, PickerEvent, Tab, VariablePicker};

const TYPE_REFERENCE: i32 = 2;
const MAX_LIST_HEIGHT: i32 = 300;
const SCROLLBAR_WIDTH: i32 = 9;
const HOVER_BG: u32 = 4292927712;
const MODE1_BG: u32 = 4293914607;
const MODE2_BG: u32 = 4294638330;
const TAB_SELECTED: (u32, u32) = (14737632, 4289374890);
const TAB_HOVER: (u32, u32) = (15724527, 4291611852);
const TAB_NONE: (u32, u32) = (16448250, 4292730333);
const DISABLED_BLEND: f32 = 0.55;
const TAB_PREFIX: &str = "vp_tab_";
const NODE_PREFIX: &str = "vp_node_";

#[derive(Debug, Clone)]
pub(super) struct Templates {
    pub(super) inline: Node,
    expanded: Node,
    tab: Node,
    overview: Node,
    node: Node,
}

impl Templates {
    pub(super) fn new(template: &Node) -> Option<Self> {
        let mut inline = template.clone();
        let mut wrapper = inline.take("expanded_view_wrapper")?;
        let mut expanded = wrapper.take("expanded_view")?;
        let tab = expanded.take("button_template")?;
        let overview = expanded.take("variable_overview_template")?;
        let node = expanded.take("node_template")?;
        Some(Self { inline, expanded, tab, overview, node })
    }
}

impl VariablePicker {
    fn pick(&self, pred: impl Fn(&WiredVariable) -> bool) -> Vec<&WiredVariable> {
        self.filtered.iter().filter(|v| pred(v)).collect()
    }

    pub(super) fn tab_nodes(&self, tab: Tab) -> TreeNode {
        match tab {
            Tab::All => tree(&self.pick(|_| true), false),
            Tab::Recent => {
                let list: Vec<&WiredVariable> = self.recent.iter().filter_map(|id| self.filtered.iter().find(|v| v.id == *id)).collect();
                tree(&list, true)
            }
            Tab::UserCreated => tree(&self.pick(|v| v.variable_type == TYPE_CUSTOM || v.variable_type == TYPE_REFERENCE), false),
            Tab::Dynamic => tree(&self.pick(|v| v.variable_type == TYPE_DYNAMIC), false),
            Tab::Internal => tree(&self.pick(|v| v.variable_type == TYPE_INTERNAL), false),
            Tab::Search => {
                if self.text.is_empty() {
                    return TreeNode::default();
                }
                let words: Vec<String> = self.text.split(' ').map(str::to_lowercase).collect();
                tree(&self.pick(|v| words.iter().all(|w| v.name.to_lowercase().contains(w.as_str()))), true)
            }
        }
    }

    pub(super) fn selectable(&self, n: &TreeNode) -> bool {
        n.variable.as_ref().is_some_and(|v| self.filter.accepts(v))
    }

    fn disabled(&self, n: &TreeNode) -> bool {
        !self.selectable(n) && n.children.iter().all(|c| self.disabled(c))
    }

    fn list_node(&self, t: &Templates, nodes: &[TreeNode], level: usize, width: i32, root: bool, texts: &impl Fn(&str) -> String) -> Node {
        let mut list = t.overview.clone();
        if !root {
            list.style = 12;
        }
        let height = (nodes.len() as i32 * t.node.rect.h).min(MAX_LIST_HEIGHT);
        let scrollbar = nodes.len() as i32 * t.node.rect.h > MAX_LIST_HEIGHT;
        let row_w = width - if scrollbar { SCROLLBAR_WIDTH } else { 0 } - if root { 0 } else { 3 };
        let rows: Vec<Node> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let mut row = t.node.clone();
                row.name = format!("{NODE_PREFIX}{level}_{i}").into();
                let hovered = self.hover.get(level) == Some(&i);
                row.color = Some(if hovered {
                    HOVER_BG
                } else if i % 2 == 0 {
                    MODE1_BG
                } else {
                    MODE2_BG
                });
                let disabled = self.disabled(n);
                let tip = if disabled {
                    texts("wiredfurni.variable_picker.tooltip_disabled")
                } else if self.selectable(n) {
                    String::new()
                } else {
                    texts("wiredfurni.variable_picker.tooltip_not_selectable")
                };
                if !tip.is_empty() {
                    row.vars.insert(TOOL_TIP_CAPTION.into(), tip.into());
                }
                if let Some(icon) = row.find_mut("right_triangle_icon") {
                    icon.visible = !n.children.is_empty();
                    icon.blend = if disabled { DISABLED_BLEND } else { 1.0 };
                }
                if let Some(name) = row.find_mut("node_name") {
                    name.caption = n.name.clone();
                    name.blend = if disabled { DISABLED_BLEND } else { 1.0 };
                }
                let h = row.rect.h;
                row.resize(row_w, h);
                if !root {
                    row.rect.x = 1;
                }
                row
            })
            .collect();
        let h = list.rect.h - list.find("nodes_list").map_or(0, |n| n.rect.h) + if nodes.is_empty() { 10 } else { height };
        list.resize(width, h);
        if let Some(items) = list.find_mut("nodes_list") {
            let w = items.rect.w;
            items.resize(w, if nodes.is_empty() { 10 } else { height });
            if !scrollbar {
                if let Some(bar) = items.children.iter_mut().find(|c| ui::scrollbar::is_scrollbar(c)) {
                    bar.visible = false;
                }
                if let Some(inner) = items.find_tag_mut("_ITEMLIST") {
                    let h = inner.rect.h;
                    inner.resize(w - inner.rect.x, h);
                }
            }
            match items.find_tag_mut("_ITEMLIST") {
                Some(inner) => inner.children = rows,
                None => items.children = rows,
            }
        }
        list
    }

    pub fn rebuild_popup(&mut self, texts: &impl Fn(&str) -> String) {
        let (Some(t), true) = (self.templates.as_ref(), self.expanded) else { return };
        let mut expanded = t.expanded.clone();
        if self.illumina {
            expanded.style = ILLUMINA_STYLE;
        }
        let h = expanded.rect.h;
        expanded.resize(self.width, h);
        let count = Tab::ALL.len() as i32;
        let base = (expanded.rect.w - 3) / count;
        let mut extra = (expanded.rect.w - 3) % count;
        let tabs: Vec<Node> = Tab::ALL
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let mut b = t.tab.clone();
                b.name = format!("{TAB_PREFIX}{i}").into();
                let w = base + if extra > 0 { 1 } else { 0 };
                extra -= 1;
                let h = b.rect.h;
                b.resize(w, h);
                b.vars.insert(TOOL_TIP_CAPTION.into(), texts(tab.tooltip()).into());
                let active = *tab == self.tab;
                let hovered = self.hovered_tab == Some(i);
                let (bg, shadow) = if active {
                    TAB_SELECTED
                } else if hovered {
                    TAB_HOVER
                } else {
                    TAB_NONE
                };
                if let Some(n) = b.find_mut("button_border") {
                    n.color = Some(bg);
                }
                if let Some(n) = b.find_mut("button_shadow") {
                    n.color = Some(shadow);
                }
                if let Some(n) = b.find_mut("button_img") {
                    n.vars.insert("asset_uri".into(), tab.asset().into());
                    n.blend = if active {
                        0.6
                    } else if hovered {
                        0.5
                    } else {
                        0.4
                    };
                }
                b
            })
            .collect();
        if let Some(list) = expanded.find_mut("button_list") {
            list.children = tabs;
        }
        if let (Some(header), Some(main)) = (self.header.clone(), expanded.find_mut("main_cont")) {
            main.children.insert(0, header);
        }
        if let Some(wrapper) = expanded.find_mut("search_wrapper_expanded")
            && let Some(region) = t.inline.find("input_field_region")
        {
            let mut region = region.clone();
            let (w, h) = (wrapper.rect.w, wrapper.rect.h);
            region.resize(w, h);
            self.fill_input(&mut region, true);
            wrapper.children = vec![region];
        }
        if let Some(cancel) = expanded.find_mut("cancel_search") {
            cancel.visible = !self.text.is_empty();
        }
        let nodes = self.tab_nodes(self.tab);
        let content_w = expanded.find("content_box").map_or(0, |c| c.rect.w);
        let mut extra_lists = Vec::new();
        if let Some(content) = expanded.find_mut("content_box") {
            let empty = nodes.children.is_empty();
            if let Some(e) = content.find_mut("empty_container") {
                e.visible = empty;
            }
            let height = if empty {
                content.find("empty_container").map_or(content.rect.h, |e| e.rect.h)
            } else {
                let list = self.list_node(t, &nodes.children, 0, content_w, true, texts);
                let h = list.rect.h;
                content.children.retain(|c| &*c.name == "empty_container");
                content.children.push(list);
                h
            };
            content.rect.h = height;
        }
        let mut level_nodes = &nodes.children;
        let mut x = expanded.find("content_box").map_or(0, |c| c.rect.x) + content_w;
        let mut y = expanded.find("content_box").map_or(0, |c| c.rect.y);
        for (level, &i) in self.hover.iter().enumerate() {
            let Some(n) = level_nodes.get(i) else { break };
            if n.children.is_empty() {
                break;
            }
            let row_h = t.node.rect.h;
            let mut list = self.list_node(t, &n.children, level + 1, content_w, false, texts);
            list.rect.x = x;
            list.rect.y = y + 3 + i as i32 * row_h;
            y = list.rect.y - 3;
            x += content_w;
            extra_lists.push(list);
            level_nodes = &n.children;
        }
        let mut children = vec![expanded];
        children.extend(extra_lists);
        let mut root = Node { children, ..Node::default() };
        let mut window = self.popup.take().unwrap_or_else(|| Window::new(Node::default()).in_context(Context::Popups));
        let origin = window.origin;
        window.root = std::mem::take(&mut root).into();
        window.arrange();
        let (w, h) = window.root.children.iter().fold((0, 0), |(w, h), c| (w.max(c.rect.x + c.rect.w), h.max(c.rect.y + c.rect.h)));
        window.root.rect = Rect::new(0, 0, w, h);
        window.origin = origin;
        self.popup = Some(window);
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.popup.as_ref().is_some_and(|p| p.contains(x, y))
    }

    fn node_at<'a>(&self, nodes: &'a TreeNode, level: usize, index: usize) -> Option<&'a TreeNode> {
        let mut list = &nodes.children;
        for &i in self.hover.iter().take(level) {
            list = &list.get(i)?.children;
        }
        list.get(index)
    }

    fn parse(name: &str, prefix: &str) -> Option<(usize, usize)> {
        let rest = name.strip_prefix(prefix)?;
        let (a, b) = rest.split_once('_')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    }

    pub fn hover(&mut self, x: i32, y: i32) -> bool {
        let Some(path) = self.popup.as_ref().and_then(|p| p.hit(x, y)) else { return false };
        let mut changed = false;
        let tab = path.iter().find_map(|p| p.strip_prefix(TAB_PREFIX)?.parse::<usize>().ok());
        if tab != self.hovered_tab {
            self.hovered_tab = tab;
            changed = true;
        }
        if let Some((level, index)) = path.iter().find_map(|p| Self::parse(p, NODE_PREFIX))
            && self.hover.get(level) != Some(&index)
        {
            self.hover.truncate(level);
            self.hover.push(index);
            changed = true;
        }
        changed
    }

    pub fn click_popup(&mut self, x: i32, y: i32, texts: &impl Fn(&str) -> String) -> Vec<PickerEvent> {
        let Some(path) = self.popup.as_ref().and_then(|p| p.hit(x, y)) else { return Vec::new() };
        if let Some(i) = path.iter().find_map(|p| p.strip_prefix(TAB_PREFIX)?.parse::<usize>().ok()) {
            self.tab = Tab::ALL[i.min(Tab::ALL.len() - 1)];
            self.hover.clear();
            self.rebuild_popup(texts);
            return vec![PickerEvent::Focus(self.text.clone())];
        }
        if path.iter().any(|p| p == "cancel_search") {
            self.text.clear();
            let changed = self.select(None);
            let focus = if self.below { self.expand_below(self.anchor, texts) } else { self.expand(self.anchor, texts) };
            return vec![changed, focus];
        }
        if let Some((level, index)) = path.iter().find_map(|p| Self::parse(p, NODE_PREFIX)) {
            let nodes = self.tab_nodes(self.tab);
            let picked = self.node_at(&nodes, level, index).filter(|n| self.selectable(n)).map(|n| n.variable.clone());
            if let Some(v) = picked {
                return vec![self.select(v)];
            }
        }
        if path.iter().any(|p| p == INPUT || p == "input_field_region") {
            return vec![PickerEvent::Focus(self.text.clone())];
        }
        Vec::new()
    }
}
