use ahash::AHashMap;

use crate::layout::{INHERIT_STYLE, Layout, Node};
use crate::param::{H_SCALE_TRIGGER, INHERIT_CAPTION, SCALE_TARGET, V_SCALE_TRIGGER};
use crate::skin::{Descriptions, Rect};

const TEXT_STYLE: &str = "text_style";
pub(crate) const BUTTON_TEXT: &str = "_BTN_TEXT";
pub const CONTENT: &str = "_CONTENT";
pub const COLORIZE: &str = "_COLORIZE";
const ITEMLIST: &str = "_ITEMLIST";
const SELECTOR: &str = "_SELECTOR";
pub const INTERNAL: &str = "_INTERNAL";
const HELP_PAGE: &str = "help_page";
const HELP_BUTTON: &str = "header_button_help";
const MENU_BUTTON: &str = "header_button_menu";
const ITEMGRID: &str = "_ITEMGRID";
const POINTER: &str = "_POINTER";
const SCALER: &str = "_SCALER";
const SCROLLABLE_LIST: &str = "scrollable_itemlist_vertical";
const SCROLLABLE_GRID: &str = "scrollable_itemgrid_vertical";
const LIST_PROPERTIES: [&str; 6] = [
    "spacing",
    "scale_to_fit_items",
    "resize_on_item_update",
    "allow_shift_scroll_horizontal",
    "auto_arrange_items",
    "inverse_resize_on_item_update",
];
const GRID_PROPERTIES: [&str; 5] =
    ["spacing", "scale_to_fit_items", "resize_on_item_update", "allow_shift_scroll_horizontal", "auto_arrange_items"];

#[derive(Debug, Clone)]
pub struct WindowTemplate {
    size: Rect,
    nodes: Vec<Node>,
}

#[derive(Debug, Default)]
pub struct Templates {
    templates: AHashMap<Box<str>, WindowTemplate>,
}

impl Templates {
    pub fn insert(&mut self, name: &str, xml: &str) -> Result<(), quick_xml::Error> {
        let (size, nodes) = Layout::nodes(xml)?;
        self.templates.insert(name.into(), WindowTemplate { size, nodes });
        Ok(())
    }

    pub fn insert_nodes(&mut self, name: &str, size: Rect, nodes: Vec<Node>) {
        self.templates.insert(name.into(), WindowTemplate { size, nodes });
    }

    pub fn get(&self, name: &str) -> Option<(Rect, &[Node])> {
        self.templates.get(name).map(|t| (t.size, t.nodes.as_slice()))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.templates.keys().map(|k| &**k)
    }

    pub fn layout_size(&self, descriptions: &Descriptions, kind: &str, style: i32) -> Option<Rect> {
        let name = descriptions.get(kind, style)?.window_layout.as_deref()?;
        self.templates.get(name).map(|t| t.size)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.templates.contains_key(name)
    }

    pub fn kinds(&self) -> impl Iterator<Item = (&str, i32)> {
        fn walk<'a>(nodes: &'a [Node], out: &mut Vec<(&'a str, i32)>) {
            for n in nodes {
                out.push((&n.kind, n.style));
                walk(&n.children, out);
            }
        }
        let mut out = Vec::new();
        for t in self.templates.values() {
            walk(&t.nodes, &mut out);
        }
        out.into_iter()
    }
}

fn inherit(node: &mut Node, style: i32, caption: &str, color: Option<u32>) {
    if node.style == INHERIT_STYLE {
        node.style = style;
    }
    if node.params & INHERIT_CAPTION != 0 {
        node.caption = caption.to_string();
    }
    if node.has_tag(COLORIZE) && color.is_some() {
        node.color = color;
    }
    for child in &mut node.children {
        inherit(child, style, caption, color);
    }
}

fn margin(node: &Node, key: &str) -> Option<i32> {
    node.var(key).and_then(|v| v.parse().ok())
}

fn mark_internal(node: &mut Node) {
    if !node.has_tag(INTERNAL) {
        node.tags.push(INTERNAL.into());
    }
    for child in &mut node.children {
        mark_internal(child);
    }
}

pub fn setup_scaling(frame: &mut Node) {
    let triggers = match frame.params {
        p if p & SCALE_TARGET != 0 => H_SCALE_TRIGGER | V_SCALE_TRIGGER,
        p => p & (H_SCALE_TRIGGER | V_SCALE_TRIGGER),
    };
    if let Some(scaler) = frame.children.iter_mut().find(|c| c.has_tag(SCALER)) {
        scaler.params = scaler.params & !(H_SCALE_TRIGGER | V_SCALE_TRIGGER) | triggers;
        scaler.visible = triggers != 0;
    }
}

fn forwarded_properties(kind: &str) -> &'static [&'static str] {
    match kind {
        SCROLLABLE_LIST => &LIST_PROPERTIES,
        SCROLLABLE_GRID => &GRID_PROPERTIES,
        _ => &[],
    }
}

fn forward_properties(node: &Node, items: &mut Node) {
    for &key in forwarded_properties(&node.kind) {
        if let Some(value) = node.vars.get(key) {
            items.vars.insert(key.into(), value.clone());
        }
    }
}

pub fn expand(node: &mut Node, descriptions: &Descriptions, templates: &Templates) {
    for child in &mut node.children {
        expand(child, descriptions, templates);
    }
    let Some(description) = descriptions.get(&node.kind, node.style) else { return };
    let Some(template) = description.window_layout.as_deref().and_then(|n| templates.templates.get(n)) else { return };
    let color = node.color.or(description.color);
    let mut shell = Node { rect: template.size, children: template.nodes.clone(), ..Node::default() };
    for internal in &mut shell.children {
        inherit(internal, node.style, &node.caption, color);
        expand(internal, descriptions, templates);
        mark_internal(internal);
    }
    if let Some(style) = node.vars.get(TEXT_STYLE)
        && let Some(label) = shell.find_mut(BUTTON_TEXT)
    {
        label.vars.insert(TEXT_STYLE.into(), style.clone());
    }
    shell.resize(node.rect.w, node.rect.h);
    if &*node.kind == "frame" {
        let has_help = node.var(HELP_PAGE).is_some_and(|page| !page.is_empty());
        for (name, is_shown) in [(HELP_BUTTON, has_help), (MENU_BUTTON, false)] {
            if let Some(button) = shell.find_mut(name).filter(|_| !is_shown) {
                button.visible = false;
            }
        }
    }
    let mut originals = std::mem::take(&mut node.children);
    if let Some(selector) = shell.children.iter_mut().find_map(|c| c.find_tag_mut(SELECTOR)) {
        let (tabs, rest): (Vec<Node>, Vec<Node>) =
            originals.into_iter().partition(|c| matches!(&*c.kind, "tab_button" | "tab_container_button"));
        selector.children = tabs;
        originals = rest;
    }
    let target =
        [CONTENT, ITEMLIST, ITEMGRID].into_iter().find(|t| shell.children.iter().any(|c| c.find_tag(t).is_some())).unwrap_or(CONTENT);
    match shell.children.iter_mut().find_map(|c| c.find_tag_mut(target)) {
        Some(content) => {
            if let (Some(left), Some(top), Some(right), Some(bottom)) =
                (margin(node, "margin_left"), margin(node, "margin_top"), margin(node, "margin_right"), margin(node, "margin_bottom"))
            {
                content.rect = Rect::new(left, top, node.rect.w - left - right, node.rect.h - top - bottom);
            }
            forward_properties(node, content);
            content.children = originals;
        }
        None => shell.children.extend(originals),
    }
    node.children = shell.children;
    if &*node.kind == "frame" {
        setup_scaling(node);
    }
    if let Some(first) = node.items.first().cloned()
        && let Some(title) = node.find_mut("_DROPLIST_TITLETEXT")
        && title.caption.is_empty()
    {
        title.caption = first;
    }
    if let Some(direction) = node.var("direction").map(str::to_string) {
        for pointer in node.children.iter_mut().filter(|c| c.has_tag(POINTER)) {
            pointer.visible = *pointer.name == *direction;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTIONS: &str = r#"<skin><windows>
        <window type="frame" style="3" renderer="skin" asset="frame_skin" window_layout="frame_layout" color="0xff418db0"/>
        <window type="label" style="0" renderer="skin" asset="label_skin"/>
    </windows></skin>"#;
    const FRAME: &str = r#"<layout width="64" height="64"><window>
        <label name="title" x="4" y="2" width="12" height="15" tags="_TITLE, _COLORIZE"><params><param name="relative_horizontal_scale_center"/><param name="inherit_caption"/></params></label>
        <container name="content_area" x="3" y="36" width="58" height="25" tags="_CONTENT"><params><param name="relative_horizontal_scale_strech"/><param name="relative_vertical_scale_strech"/></params></container>
    </window></layout>"#;

    #[test]
    fn frames_get_internal_children_and_hold_content() {
        let descriptions = Descriptions::parse(DESCRIPTIONS).unwrap();
        let mut templates = Templates::default();
        templates.insert("frame_layout", FRAME).unwrap();
        let mut root = Layout::parse(
            r#"<layout><window><frame x="0" y="0" width="200" height="100" params="0" style="3" caption="Navigator"><children>
                <text x="1" y="2" width="10" height="10" params="0" style="0" name="inner"/></children></frame></window></layout>"#,
            |_| None,
        )
        .unwrap()
        .root;
        expand(&mut root, &descriptions, &templates);
        let title = root.find("title").unwrap();
        assert_eq!((title.caption.as_str(), title.style, title.color), ("Navigator", 3, Some(0x418db0)));
        assert_eq!(title.rect.x, 200 / 2 - 12 / 2);
        let content = root.find("content_area").unwrap();
        assert_eq!(content.rect, Rect::new(3, 36, 194, 61));
        assert_eq!(&*content.children[0].name, "inner");
    }

    #[test]
    fn only_scalable_frames_get_a_working_grip() {
        let grip = |params: u32| {
            let scaler = Node { tags: vec![SCALER.into()], ..Node::default() };
            let mut frame = Node { kind: "frame".into(), params, children: vec![scaler], ..Node::default() };
            setup_scaling(&mut frame);
            (frame.children[0].visible, frame.children[0].params)
        };
        assert_eq!(grip(0), (false, 0));
        assert_eq!(grip(SCALE_TARGET), (true, H_SCALE_TRIGGER | V_SCALE_TRIGGER));
        assert_eq!(grip(V_SCALE_TRIGGER), (true, V_SCALE_TRIGGER));
    }

    #[test]
    fn frames_hide_the_help_button_without_a_help_page() {
        let descriptions = Descriptions::parse(DESCRIPTIONS).unwrap();
        let mut templates = Templates::default();
        templates
            .insert("frame_layout", r#"<layout width="64" height="64"><window><container name="header_button_help" x="40" y="2" width="19" height="20"/></window></layout>"#)
            .unwrap();
        let frame = |vars: &str| {
            let xml = format!(r#"<layout><window><frame x="0" y="0" width="200" height="100" params="0" style="3">{vars}</frame></window></layout>"#);
            let mut root = Layout::parse(&xml, |_| None).unwrap().root;
            expand(&mut root, &descriptions, &templates);
            root.find(HELP_BUTTON).unwrap().visible
        };
        assert!(!frame(""));
        assert!(frame(r#"<variables><var key="help_page" value="navigator" type="String"/></variables>"#));
    }

    #[test]
    fn frames_hide_the_menu_button_of_their_header() {
        let descriptions = Descriptions::parse(DESCRIPTIONS).unwrap();
        let mut templates = Templates::default();
        templates
            .insert("frame_layout", r#"<layout width="64" height="64"><window><container name="titlebar"><children><container name="header_button_menu" width="15" height="15"/></children></container></window></layout>"#)
            .unwrap();
        let xml = r#"<layout><window><frame x="0" y="0" width="200" height="100" params="0" style="3"/></window></layout>"#;
        let mut root = Layout::parse(xml, |_| None).unwrap().root;
        expand(&mut root, &descriptions, &templates);
        assert!(!root.find(MENU_BUTTON).unwrap().visible);
    }

    #[test]
    fn a_frame_hides_its_own_help_button_and_not_a_nested_one() {
        let descriptions = Descriptions::parse(DESCRIPTIONS).unwrap();
        let mut templates = Templates::default();
        templates
            .insert(
                "frame_layout",
                r#"<layout width="64" height="64"><window><container name="content_area" x="0" y="30" width="64" height="30" tags="_CONTENT"/><container name="header_button_help" x="40" y="2" width="19" height="20"/></window></layout>"#,
            )
            .unwrap();
        let xml = r#"<layout><window><frame x="0" y="0" width="200" height="100" params="0" style="3"><children>
            <frame x="0" y="0" width="100" height="60" params="0" style="3"><variables><var key="help_page" value="inner" type="String"/></variables></frame>
            </children></frame></window></layout>"#;
        let mut root = Layout::parse(xml, |_| None).unwrap().root;
        expand(&mut root, &descriptions, &templates);
        let own = root.children.iter().find(|c| &*c.name == HELP_BUTTON).unwrap();
        let content = root.find("content_area").unwrap();
        assert!(!own.visible);
        assert!(content.find(HELP_BUTTON).unwrap().visible);
    }

    #[test]
    fn scrollable_lists_and_grids_give_their_properties_to_their_items() {
        let descriptions = Descriptions::parse(
            r#"<skin><windows>
                <window type="scrollable_itemlist_vertical" style="0" renderer="skin" asset="list" window_layout="list_layout"/>
                <window type="scrollable_itemgrid_vertical" style="0" renderer="skin" asset="grid" window_layout="grid_layout"/>
            </windows></skin>"#,
        )
        .unwrap();
        let mut templates = Templates::default();
        for (name, kind, tag) in [("list_layout", "itemlist_vertical", ITEMLIST), ("grid_layout", "itemgrid_vertical", ITEMGRID)] {
            let layout = format!(
                r#"<layout width="40" height="40"><window><{kind} name="{tag}" x="0" y="0" width="23" height="40" tags="{tag}"><variables>
                    <var key="scale_to_fit_items" value="false" type="Boolean"/><var key="spacing" value="0" type="int"/></variables></{kind}></window></layout>"#
            );
            templates.insert(name, &layout).unwrap();
        }
        let items = |kind: &str, tag: &str, vars: &str| {
            let xml = format!(
                r#"<layout><window><{kind} name="outer" x="0" y="0" width="40" height="90" params="0" style="0"><variables>{vars}</variables><children>
                    <container name="a" x="0" y="0" width="20" height="10"/><container name="b" x="0" y="0" width="20" height="10"/></children></{kind}></window></layout>"#
            );
            let mut root = Layout::parse(&xml, |_| None).unwrap().root;
            expand(&mut root, &descriptions, &templates);
            let mut window = crate::window::Window::new(root);
            window.arrange();
            window.root.find_tag(tag).unwrap().clone()
        };
        let set = r#"<var key="spacing" value="12" type="int"/><var key="scale_to_fit_items" value="true" type="Boolean"/>
            <var key="inverse_resize_on_item_update" value="true" type="Boolean"/><var key="tool_tip_delay" value="1" type="int"/>"#;
        for (kind, tag, inverse) in [(SCROLLABLE_LIST, ITEMLIST, Some("true")), (SCROLLABLE_GRID, ITEMGRID, None)] {
            let spaced = items(kind, tag, set);
            assert_eq!((spaced.var("spacing"), spaced.var("scale_to_fit_items")), (Some("12"), Some("true")), "{kind}");
            assert_eq!((spaced.var("inverse_resize_on_item_update"), spaced.var("tool_tip_delay")), (inverse, None), "{kind}");
            assert_eq!((spaced.children[1].rect.y, spaced.extent), (22, 32), "{kind}");
            let plain = items(kind, tag, "");
            assert_eq!((plain.var("spacing"), plain.children[1].rect.y), (Some("0"), 10), "{kind}");
        }
    }

    #[test]
    fn buttons_give_their_text_style_to_their_label() {
        let descriptions = Descriptions::parse(DESCRIPTIONS).unwrap();
        let mut templates = Templates::default();
        templates
            .insert("frame_layout", r#"<layout width="20" height="22"><window><label name="_BTN_TEXT" x="0" y="0" width="20" height="22"><variables><var key="text_style" value="plain" type="String"/></variables></label></window></layout>"#)
            .unwrap();
        for (vars, style) in [("", "plain"), (r#"<variables><var key="text_style" value="white" type="String"/></variables>"#, "white")] {
            let xml = format!(r#"<layout><window><frame x="0" y="0" width="60" height="22" params="0" style="3">{vars}</frame></window></layout>"#);
            let mut root = Layout::parse(&xml, |_| None).unwrap().root;
            expand(&mut root, &descriptions, &templates);
            assert_eq!(root.find(BUTTON_TEXT).unwrap().var(TEXT_STYLE), Some(style));
        }
    }
}
