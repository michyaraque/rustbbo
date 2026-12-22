use ahash::AHashMap;
use proto::messages::WiredVariable;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::skin::Rect;
use ui::window::{Context, Window};

use crate::modules::game_wired::variables::{self as vars, TYPE_CUSTOM, TYPE_DYNAMIC, TYPE_INTERNAL};

const TYPE_REFERENCE: i32 = 2;
const MAX_HISTORY: usize = 20;
const MAX_LIST_HEIGHT: i32 = 300;
const SCROLLBAR_WIDTH: i32 = 9;
const HOVER_BG: u32 = 4292927712;
const MODE1_BG: u32 = 4293914607;
const MODE2_BG: u32 = 4294638330;
const TAB_SELECTED: (u32, u32) = (14737632, 4289374890);
const TAB_HOVER: (u32, u32) = (15724527, 4291611852);
const TAB_NONE: (u32, u32) = (16448250, 4292730333);
const DISABLED_BLEND: f32 = 0.55;
const ILLUMINA_STYLE: i32 = 105;
const TAB_PREFIX: &str = "vp_tab_";
const NODE_PREFIX: &str = "vp_node_";
pub const INPUT: &str = "input_field";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    All,
    Recent,
    UserCreated,
    Dynamic,
    Internal,
    Search,
}

impl Tab {
    const ALL: [Tab; 6] = [Self::All, Self::Recent, Self::UserCreated, Self::Dynamic, Self::Internal, Self::Search];

    fn asset(self) -> &'static str {
        match self {
            Self::All => "var_picker_all",
            Self::Recent => "var_picker_recent",
            Self::UserCreated => "var_picker_usermade",
            Self::Dynamic => "var_picker_smart",
            Self::Internal => "var_picker_internal",
            Self::Search => "var_picker_search",
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Self::All => "wiredfurni.variable_picker.tab.all",
            Self::Recent => "wiredfurni.variable_picker.tab.recent",
            Self::UserCreated => "wiredfurni.variable_picker.tab.user_created",
            Self::Dynamic => "wiredfurni.variable_picker.tab.dynamic",
            Self::Internal => "wiredfurni.variable_picker.tab.internal",
            Self::Search => "wiredfurni.variable_picker.tab.search",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeNode {
    pub name: String,
    pub variable: Option<WiredVariable>,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    fn child(&mut self, name: &str) -> Option<usize> {
        self.children.iter().position(|c| c.name == name)
    }

    fn flatten(&mut self, rename: bool) -> bool {
        if self.children.len() == 1 && self.variable.is_none() && self.children[0].flatten(false) {
            self.variable = self.children[0].variable.take();
            self.children.clear();
        }
        let leaf = self.variable.is_some() && self.children.is_empty();
        if rename && leaf {
            self.name = self.variable.as_ref().map(|v| v.name.clone()).unwrap_or_default();
        }
        leaf
    }
}

pub fn tree(variables: &[&WiredVariable], flatten: bool) -> TreeNode {
    let mut root = TreeNode::default();
    for v in variables {
        let parts: Vec<&str> = v.name.split('.').collect();
        let mut at = &mut root;
        for (i, part) in parts.iter().enumerate() {
            let index = match at.child(part) {
                Some(i) => i,
                None => {
                    let leaf = i == parts.len() - 1;
                    at.children.push(TreeNode { name: part.to_string(), variable: leaf.then(|| (*v).clone()), children: Vec::new() });
                    at.children.len() - 1
                }
            };
            at = &mut at.children[index];
        }
    }
    if flatten {
        for c in &mut root.children {
            c.flatten(true);
        }
    }
    root
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PickFilter {
    #[default]
    Any,
    Creatable {
        held: Vec<String>,
        persisted_only: bool,
    },
    LeaderboardFilter,
    NotAlwaysAvailable,
    HasValue,
    CanWrite,
    ReadsTime,
    Sortable,
    Intercepts,
    NoExecutionContext,
    PointerAccessor,
    Capturable,
    Spawnable,
    LinkCapture,
    TextConnector,
    Valued(Box<PickFilter>),
}

impl PickFilter {
    pub fn accepts(&self, v: &WiredVariable) -> bool {
        match self {
            Self::Any => true,
            Self::Creatable { held, persisted_only } => {
                v.can_create_and_delete && !held.contains(&v.id) && (!persisted_only || vars::is_persisted(v))
            }
            Self::NotAlwaysAvailable => !v.always_available,
            Self::HasValue => v.has_value,
            Self::CanWrite => v.can_write_value,
            Self::ReadsTime => v.can_read_creation_time || v.can_read_last_update_time,
            Self::Sortable => v.has_value || v.can_read_creation_time || v.can_read_last_update_time,
            Self::Intercepts => v.can_intercept_changes && !v.requires_execution_context,
            Self::NoExecutionContext => !v.requires_execution_context,
            Self::Capturable => v.has_value && v.can_create_and_delete && v.can_write_value,
            Self::Spawnable => v.target == vars::TARGET_FURNI && v.can_create_and_delete && v.variable_type == vars::TYPE_CUSTOM,
            Self::LinkCapture => {
                v.variable_type == vars::TYPE_CUSTOM
                    && v.target == vars::TARGET_CONTEXT
                    && v.has_value
                    && v.can_create_and_delete
                    && v.can_write_value
            }
            Self::TextConnector => v.text_connector.is_some(),
            Self::PointerAccessor => {
                v.variable_type == vars::TYPE_CUSTOM && v.target == vars::TARGET_CONTEXT && v.has_value && !v.requires_execution_context
            }
            Self::LeaderboardFilter => v.target == vars::TARGET_USER && vars::is_persisted(v) && !v.requires_execution_context,
            Self::Valued(inner) => v.has_value && inner.accepts(v),
        }
    }
}

#[derive(Debug, Default)]
pub struct History {
    by_room: AHashMap<(i32, i32), Vec<String>>,
}

impl History {
    pub fn add(&mut self, room: i32, v: &WiredVariable) {
        if room == 0 {
            return;
        }
        let list = self.by_room.entry((room, v.target)).or_default();
        list.retain(|id| *id != v.id);
        list.insert(0, v.id.clone());
        list.truncate(MAX_HISTORY);
    }

    fn get(&self, room: i32, target: i32) -> &[String] {
        self.by_room.get(&(room, target)).map_or(&[], Vec::as_slice)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerEvent {
    Changed(Option<WiredVariable>),
    Focus(String),
}

#[derive(Debug, Clone)]
struct Templates {
    inline: Node,
    expanded: Node,
    tab: Node,
    overview: Node,
    node: Node,
}

impl Templates {
    fn new(template: &Node) -> Option<Self> {
        let mut inline = template.clone();
        let mut wrapper = inline.take("expanded_view_wrapper")?;
        let mut expanded = wrapper.take("expanded_view")?;
        let tab = expanded.take("button_template")?;
        let overview = expanded.take("variable_overview_template")?;
        let node = expanded.take("node_template")?;
        Some(Self { inline, expanded, tab, overview, node })
    }
}

#[derive(Debug, Clone)]
pub struct VariablePicker {
    templates: Option<Templates>,
    illumina: bool,
    input_sized: bool,
    below: bool,
    header: Option<Node>,
    filter: PickFilter,
    all: Vec<WiredVariable>,
    filtered: Vec<WiredVariable>,
    target: i32,
    initial: String,
    selected: Option<WiredVariable>,
    selected_by_target: AHashMap<i32, Option<WiredVariable>>,
    text: String,
    query_changed: bool,
    width: i32,
    expanded: bool,
    tab: Tab,
    hovered_tab: Option<usize>,
    hover: Vec<usize>,
    pub popup: Option<Window>,
    room: i32,
    recent: Vec<String>,
    anchor: Rect,
}

impl VariablePicker {
    pub fn new(template: &Node, width: i32) -> Self {
        Self {
            templates: Templates::new(template),
            illumina: false,
            input_sized: false,
            below: false,
            header: None,
            filter: PickFilter::default(),
            all: Vec::new(),
            filtered: Vec::new(),
            target: 0,
            initial: String::new(),
            selected: None,
            selected_by_target: AHashMap::default(),
            text: String::new(),
            query_changed: false,
            width,
            expanded: false,
            tab: Tab::UserCreated,
            hovered_tab: None,
            hover: Vec::new(),
            popup: None,
            room: 0,
            recent: Vec::new(),
            anchor: Rect::default(),
        }
    }

    pub fn with_illumina_style(mut self) -> Self {
        self.illumina = true;
        self
    }

    pub fn sized_like_input(mut self) -> Self {
        self.input_sized = true;
        self
    }

    pub fn is_input_sized(&self) -> bool {
        self.input_sized
    }

    pub fn set_filter(&mut self, filter: PickFilter) {
        self.filter = filter;
    }

    pub fn set_header(&mut self, header: Option<Node>) {
        self.header = header;
    }

    pub fn set_template(&mut self, template: &Node) {
        self.templates = Templates::new(template);
    }

    pub fn eligible(&self) -> impl Iterator<Item = &WiredVariable> {
        self.filtered.iter().filter(|v| self.filter.accepts(v))
    }

    pub fn select_silently(&mut self, v: Option<WiredVariable>) {
        let _ = self.select(v);
    }

    pub fn init(&mut self, all: &[WiredVariable], filter: PickFilter, initial: &str, target: i32) {
        self.filter = filter;
        self.target = target;
        self.initial = initial.to_string();
        self.query_changed = false;
        self.selected_by_target.clear();
        self.all = all.to_vec();
        self.refilter();
        let initial = self.filtered.iter().find(|v| v.id == self.initial).cloned();
        self.select(initial);
        self.tab = self.initial_tab();
    }

    fn refilter(&mut self) {
        let (target, initial) = (self.target, &self.initial);
        self.filtered =
            self.all.iter().filter(|v| !v.name.is_empty() && v.target == target && (!v.invisible || v.id == *initial)).cloned().collect();
    }

    pub fn set_target(&mut self, target: i32) -> Option<PickerEvent> {
        if target == self.target {
            return None;
        }
        if !self.below {
            self.collapse();
        }
        let _ = self.update_selected();
        self.target = target;
        self.refilter();
        let remembered = self.selected_by_target.get(&target).cloned().flatten();
        let event = self.select(remembered);
        if self.expanded {
            self.hover.clear();
        }
        Some(event)
    }

    pub fn chosen(&self) -> Option<&WiredVariable> {
        self.selected.as_ref()
    }

    pub fn selected_id(&self) -> String {
        self.selected.as_ref().map_or_else(|| vars::NO_VARIABLE_ID.to_string(), |v| v.id.clone())
    }

    fn initial_tab(&self) -> Tab {
        match self.selected.as_ref().map(|v| v.variable_type) {
            Some(TYPE_DYNAMIC) => Tab::Dynamic,
            Some(TYPE_INTERNAL) => Tab::Internal,
            _ => Tab::UserCreated,
        }
    }

    pub fn set_history(&mut self, room: i32, history: &History) {
        self.room = room;
        self.recent = history.get(room, self.target).to_vec();
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width;
    }

    pub fn selected(&mut self) -> Option<WiredVariable> {
        self.update_selected();
        self.selected.clone()
    }

    pub fn finalize(&mut self, history: &mut History) {
        self.update_selected();
        if let Some(v) = self.selected.as_ref() {
            history.add(self.room, v);
        }
    }

    fn select(&mut self, v: Option<WiredVariable>) -> PickerEvent {
        if !self.below {
            self.collapse();
        }
        self.selected_by_target.insert(self.target, v.clone());
        self.text = v.as_ref().map(|v| v.name.clone()).unwrap_or_default();
        self.selected = v.clone();
        self.query_changed = false;
        PickerEvent::Changed(v)
    }

    fn by_display_name(&self, text: &str) -> Option<WiredVariable> {
        let lower = text.to_lowercase();
        self.filtered.iter().find(|v| self.filter.accepts(v) && v.name.to_lowercase() == lower).cloned()
    }

    fn update_selected(&mut self) -> Option<PickerEvent> {
        if !self.query_changed {
            if self.selected.as_ref().is_some_and(|s| s.name == self.text) {
                return None;
            }
            return (self.text.is_empty() && self.selected.is_some()).then(|| self.select(None));
        }
        let mut out = None;
        if let Some(v) = self.by_display_name(&self.text)
            && self.selected.as_ref() != Some(&v)
        {
            out = Some(self.select(Some(v)));
        }
        if self.text.is_empty() && self.selected.is_some() {
            out = Some(self.select(None));
        }
        out
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    fn collapse(&mut self) {
        self.expanded = false;
        self.popup = None;
        self.hover.clear();
        self.hovered_tab = None;
    }

    pub fn expand_below(&mut self, anchor: Rect, texts: &impl Fn(&str) -> String) -> PickerEvent {
        if !self.expanded {
            self.below = true;
            self.width = anchor.w;
            self.anchor = anchor;
            self.expanded = true;
            self.query_changed = false;
            let mut window = Window::new(Node::default()).in_context(Context::Popups);
            window.origin = (anchor.x, anchor.y + anchor.h);
            self.popup = Some(window);
            self.rebuild_popup(texts);
        }
        PickerEvent::Focus(self.text.clone())
    }

    pub fn expand(&mut self, anchor: Rect, texts: &impl Fn(&str) -> String) -> PickerEvent {
        if !self.expanded {
            self.below = false;
            self.anchor = anchor;
            self.expanded = true;
            self.query_changed = false;
            let mut window = Window::new(Node::default()).in_context(Context::Popups);
            window.origin = (anchor.x, anchor.y);
            self.popup = Some(window);
            self.rebuild_popup(texts);
            if let Some(p) = self.popup.as_mut() {
                let lift = p.root.find("search_wrapper_expanded").map_or(0, |n| n.rect.y);
                p.origin.1 -= lift;
            }
        }
        PickerEvent::Focus(self.text.clone())
    }

    fn pick(&self, pred: impl Fn(&WiredVariable) -> bool) -> Vec<&WiredVariable> {
        self.filtered.iter().filter(|v| pred(v)).collect()
    }

    fn tab_nodes(&self, tab: Tab) -> TreeNode {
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

    fn selectable(&self, n: &TreeNode) -> bool {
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
        window.root = std::mem::take(&mut root);
        window.arrange();
        let (w, h) = window.root.children.iter().fold((0, 0), |(w, h), c| (w.max(c.rect.x + c.rect.w), h.max(c.rect.y + c.rect.h)));
        window.root.rect = Rect::new(0, 0, w, h);
        window.origin = origin;
        self.popup = Some(window);
    }

    fn fill_input(&self, region: &mut Node, focused: bool) {
        if let Some(input) = region.find_mut(INPUT) {
            input.caption = self.text.clone();
            if focused {
                input.vars.insert("caret".into(), "true".into());
            }
        }
        if let Some(p) = region.find_mut("input_placeholder_text") {
            p.visible = self.text.is_empty();
        }
    }

    pub fn inline(&self, width: i32) -> Node {
        let Some(t) = self.templates.as_ref() else { return Node::default() };
        let mut node = t.inline.clone();
        let h = node.rect.h;
        node.resize(width, h);
        if let Some(c) = node.find_mut("collapsed_view") {
            c.visible = !self.expanded;
            if self.illumina {
                c.style = ILLUMINA_STYLE;
            }
        }
        if self.expanded {
            node.take("input_field_region");
        } else if let Some(region) = node.find_mut("input_field_region") {
            self.fill_input(region, false);
        }
        node
    }

    pub fn typed(&mut self, text: &str) -> bool {
        if text == self.text {
            return false;
        }
        self.text = text.to_string();
        self.query_changed = true;
        if self.expanded {
            self.tab = Tab::Search;
            self.hover.clear();
        }
        true
    }

    pub fn enter(&mut self) -> Option<PickerEvent> {
        if let Some(v) = self.by_display_name(&self.text) {
            return Some(self.select(Some(v)));
        }
        if self.text.is_empty() {
            return Some(self.select(None));
        }
        if self.expanded && self.tab == Tab::Search {
            let nodes = self.tab_nodes(Tab::Search);
            return match nodes.children.first() {
                Some(first) if self.selectable(first) => Some(self.select(first.variable.clone())),
                Some(_) => None,
                None => Some(self.select(None)),
            };
        }
        None
    }

    pub fn escape(&mut self) {
        self.collapse();
    }

    pub fn deactivate(&mut self) -> Option<PickerEvent> {
        if !self.expanded {
            return None;
        }
        let mut out = None;
        if self.query_changed {
            let v = self.by_display_name(&self.text).or_else(|| self.selected.clone());
            out = Some(self.select(v));
            self.query_changed = false;
        }
        self.collapse();
        out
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

#[cfg(test)]
mod tests {
    use super::*;

    fn var(id: &str, name: &str, kind: i32) -> WiredVariable {
        WiredVariable { id: id.into(), name: name.into(), variable_type: kind, can_create_and_delete: true, ..Default::default() }
    }

    #[test]
    fn dotted_names_group_into_a_tree_and_single_chains_flatten() {
        let (a, b, c) = (var("1", "game.score", 0), var("2", "game.round", 0), var("3", "solo.only", 0));
        let t = tree(&[&a, &b, &c], false);
        assert_eq!(t.children.len(), 2);
        assert_eq!(t.children[0].children.len(), 2);
        let flat = tree(&[&c], true);
        assert_eq!(flat.children[0].name, "solo.only");
        assert!(flat.children[0].variable.is_some());
    }

    #[test]
    fn typing_a_known_name_selects_it_and_history_keeps_twenty() {
        let all = vec![var("1", "points", 0), var("2", "@x", 1)];
        let mut p = VariablePicker::new(&Node::default(), 158);
        p.init(&all, PickFilter::default(), "", 0);
        assert!(p.typed("POINTS"));
        assert_eq!(p.selected().map(|v| v.id), Some("1".to_string()));
        let mut h = History::default();
        for i in 0..25 {
            h.add(5, &var(&i.to_string(), "v", 0));
        }
        assert_eq!(h.get(5, 0).len(), MAX_HISTORY);
        assert_eq!(h.get(5, 0)[0], "24");
    }

    #[test]
    fn variables_already_held_can_not_be_picked() {
        let filter = PickFilter::Creatable { held: vec!["1".into()], persisted_only: false };
        assert!(!filter.accepts(&var("1", "a", 0)));
        assert!(filter.accepts(&var("2", "b", 0)));
    }
}
