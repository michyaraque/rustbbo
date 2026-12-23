use std::hash::{Hash, Hasher};

use ahash::AHashMap;

use crate::dom::{self, Element};
use crate::param::{self, H_CENTER, H_MOVE, H_STRETCH, V_CENTER, V_MOVE, V_STRETCH};
use crate::skin::{Rect, State};
use crate::style::DynamicStyle;
use crate::wording::{Place, Worded};

pub const INHERIT_STYLE: i32 = -1;
const LOADING_TAG: &str = "_LOADING";
pub const TOOL_TIP_CAPTION: &str = "tool_tip_caption";

#[derive(Debug, Clone)]
pub struct Node {
    pub kind: Box<str>,
    pub name: Box<str>,
    pub rect: Rect,
    pub params: u32,
    pub style: i32,
    pub visible: bool,
    pub caption: String,
    pub color: Option<u32>,
    pub alpha: u8,
    pub vars: AHashMap<Box<str>, Box<str>>,
    pub tags: Vec<Box<str>>,
    pub dynamic: Option<DynamicStyle>,
    pub blend: f32,
    pub background: bool,
    pub clipping: bool,
    pub children: Vec<Node>,
    pub state: State,
    pub scroll: i32,
    pub extent: i32,
    pub scrolled: bool,
    pub items: Vec<String>,
    pub selection: Option<usize>,
    pub width_limits: (i32, i32),
    pub height_limits: (i32, i32),
    pub margins: [i32; 4],
    pub worded: Vec<Worded>,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            kind: "container".into(),
            name: "".into(),
            rect: Rect::default(),
            params: 0,
            style: 0,
            visible: true,
            caption: String::new(),
            color: None,
            alpha: 255,
            vars: AHashMap::new(),
            tags: Vec::new(),
            dynamic: None,
            blend: 1.0,
            background: false,
            clipping: true,
            children: Vec::new(),
            state: State::Default,
            scroll: 0,
            extent: 0,
            scrolled: false,
            items: Vec::new(),
            selection: None,
            width_limits: (0, 0),
            height_limits: (0, 0),
            margins: [0; 4],
            worded: Vec::new(),
        }
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(c) = s.get(i + 1..i + 6).and_then(|code| code.strip_prefix('u')).and_then(|hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32)
        {
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            i += 6;
            continue;
        }
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn tags(raw: &str) -> Vec<Box<str>> {
    percent_decode(raw).split(',').map(str::trim).filter(|t| !t.is_empty()).map(Into::into).collect()
}

pub fn text_key(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("${")?;
    match rest.find('}') {
        Some(end) => (end + 1 == rest.len()).then(|| &rest[..end]),
        None => Some(rest.char_indices().last().map_or("", |(end, _)| &rest[..end])),
    }
}

pub fn localize(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let text = percent_decode(text);
    match text_key(&text) {
        Some(key) => lookup(key).unwrap_or_default(),
        None => text,
    }
}

pub fn localize_at(place: Place, text: &str, lookup: impl Fn(&str) -> Option<String>, worded: &mut Vec<Worded>) -> String {
    let text = percent_decode(text);
    let Some(key) = text_key(&text) else { return text };
    let found = lookup(key).unwrap_or_default();
    worded.push(Worded::new(place, key, &found));
    found
}

pub const TEXT_KINDS: [&str; 7] = ["text", "input", "password", "label", "formatted_text", "html", "link"];

impl Node {
    pub fn shows_caret(&self) -> bool {
        let editable = TEXT_KINDS.contains(&&*self.kind) && self.var("caret") == Some("true");
        self.visible && (editable || self.children.iter().any(Node::shows_caret))
    }

    pub fn fingerprint(&self, h: &mut impl Hasher) {
        let Node {
            kind,
            name,
            rect,
            params,
            style,
            visible,
            caption,
            color,
            alpha,
            vars,
            tags,
            dynamic,
            blend,
            background,
            clipping,
            children,
            state,
            scroll,
            extent,
            scrolled,
            items,
            selection,
            width_limits,
            height_limits,
            margins,
            worded: _,
        } = self;
        (kind, name, rect, params, style, visible, caption, color, alpha).hash(h);
        let entries = vars.iter().fold(0u64, |sum, entry| {
            let mut one = ahash::AHasher::default();
            entry.hash(&mut one);
            sum.wrapping_add(one.finish())
        });
        (vars.len(), entries, tags, dynamic, blend.to_bits(), background, clipping, state).hash(h);
        (scroll, extent, scrolled, items, selection, width_limits, height_limits, margins).hash(h);
        children.len().hash(h);
        for child in children {
            child.fingerprint(h);
        }
    }

    fn from_element(e: &Element, lookup: &impl Fn(&str) -> Option<String>) -> Self {
        let num = |k: &str| e.num(k).unwrap_or(0);
        let mut worded = Vec::new();
        let vars: AHashMap<Box<str>, Box<str>> = e
            .child("variables")
            .into_iter()
            .flat_map(|v| v.children_named("var"))
            .filter_map(|v| {
                let (key, value) = (v.attr("key")?, v.attr("value")?);
                let value = if key == TOOL_TIP_CAPTION { localize_at(Place::ToolTip, value, lookup, &mut worded) } else { value.to_string() };
                Some((key.into(), value.into()))
            })
            .collect();
        let items = e
            .child("variables")
            .into_iter()
            .flat_map(|v| v.children_named("var"))
            .filter(|v| v.attr("key") == Some("item_array"))
            .flat_map(|v| v.child("value").and_then(|v| v.child("Array")).into_iter())
            .flat_map(|a| a.children_named("var"))
            .filter_map(|v| v.attr("value"))
            .enumerate()
            .map(|(index, t)| localize_at(Place::Item(index), t, lookup, &mut worded))
            .collect();
        let mut margins = [0; 4];
        for side in e
            .child("variables")
            .into_iter()
            .flat_map(|v| v.children_named("var"))
            .filter(|v| v.attr("key") == Some("margins"))
            .flat_map(|v| v.child("value").and_then(|v| v.child("Map")).into_iter())
            .flat_map(|m| m.children_named("var"))
        {
            let index = match side.attr("key") {
                Some("left") => 0,
                Some("top") => 1,
                Some("right") => 2,
                Some("bottom") => 3,
                _ => continue,
            };
            margins[index] = side.num("value").unwrap_or(0) as i32;
        }
        for (index, key) in ["margin_left", "margin_top", "margin_right", "margin_bottom"].into_iter().enumerate() {
            if let Some(value) = vars.get(key).and_then(|v| v.parse::<i32>().ok()) {
                margins[index] = value;
            }
        }
        let children = e.child("children").map_or_else(Vec::new, |c| c.children.iter().map(|c| Node::from_element(c, lookup)).collect());
        let named =
            e.child("params").map(|p| p.children_named("param").filter_map(|p| p.attr("name")).fold(0, |acc, n| acc | param::named(n)));
        let style = match (e.num("style"), named) {
            (Some(style), _) => style as i32,
            (None, Some(_)) => INHERIT_STYLE,
            (None, None) => 0,
        };
        let caption = e.attr("caption").map(|c| localize_at(Place::Caption, c, lookup, &mut worded)).unwrap_or_default();
        Self {
            kind: e.name.as_str().into(),
            name: e.attr("name").unwrap_or_default().into(),
            rect: Rect::new(num("x") as i32, num("y") as i32, num("width") as i32, num("height") as i32),
            params: named.unwrap_or(num("params") as u32),
            style,
            visible: e.attr("visible") != Some("false"),
            caption,
            color: e.num("color").map(|c| (c & 0xFFFFFF) as u32),
            alpha: e.num("color").map_or(255, |c| (c >> 24) as u8),
            vars,
            tags: e.attr("tags").map(tags).unwrap_or_default(),
            dynamic: e.attr("dynamic_style").and_then(DynamicStyle::parse),
            blend: e.attr("blend").and_then(|b| b.parse().ok()).unwrap_or(1.0),
            background: e.attr("background") == Some("true"),
            clipping: e.attr("clipping") != Some("false"),
            children,
            state: State::Default,
            scroll: 0,
            extent: 0,
            scrolled: false,
            items,
            selection: None,
            width_limits: (num("width_min") as i32, num("width_max") as i32),
            height_limits: (num("height_min") as i32, num("height_max") as i32),
            margins,
            worded,
        }
    }

    pub fn var(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(|v| &**v)
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| &**t == tag)
    }

    pub fn set_loading(&mut self, loading: bool) {
        let at = self.tags.iter().position(|t| &**t == LOADING_TAG);
        match (loading, at) {
            (true, None) => self.tags.push(LOADING_TAG.into()),
            (false, Some(i)) => {
                self.tags.remove(i);
            }
            _ => {}
        }
    }

    pub fn is_loading(&self) -> bool {
        self.has_tag(LOADING_TAG)
    }

    pub fn colorize(&mut self, color: u32) {
        self.color = Some(color);
        fn skin(node: &mut Node, color: u32) {
            for child in node.children.iter_mut().filter(|c| c.has_tag(crate::expand::INTERNAL)) {
                if child.has_tag(crate::expand::COLORIZE) {
                    child.color = Some(color);
                }
                skin(child, color);
            }
        }
        skin(self, color);
    }

    pub fn find(&self, name: &str) -> Option<&Node> {
        if &*self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    pub fn take(&mut self, name: &str) -> Option<Node> {
        if let Some(i) = self.children.iter().position(|c| &*c.name == name) {
            return Some(self.children.remove(i));
        }
        self.children.iter_mut().find_map(|c| c.take(name))
    }

    pub fn find_tag_mut(&mut self, tag: &str) -> Option<&mut Node> {
        if self.has_tag(tag) {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_tag_mut(tag))
    }

    pub fn find_tag(&self, tag: &str) -> Option<&Node> {
        if self.has_tag(tag) {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find_tag(tag))
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Node> {
        if &*self.name == name {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(name))
    }

    pub fn set_caption(&mut self, text: &str) {
        fn inherited(node: &mut Node, text: &str) {
            for child in node.children.iter_mut().filter(|c| c.has_tag(crate::expand::INTERNAL)) {
                if child.params & param::INHERIT_CAPTION != 0 {
                    child.caption = text.to_string();
                }
                inherited(child, text);
            }
        }
        self.caption = text.to_string();
        inherited(self, text);
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        let (dw, dh) = (width - self.rect.w, height - self.rect.h);
        self.rect.w = width;
        self.rect.h = height;
        if dw == 0 && dh == 0 {
            return;
        }
        for c in &mut self.children {
            c.follow_parent(dw, dh, (width, height));
        }
    }

    pub fn resize_aligned(&mut self, width: i32, height: i32) {
        let old = (self.rect.w, self.rect.h);
        self.resize(width, height);
        self.realign(old);
    }

    pub fn resize_child(&mut self, name: &str, width: i32, height: i32) -> bool {
        let parent = (self.rect.w, self.rect.h);
        let Some(child) = self.children.iter_mut().find(|c| &*c.name == name) else {
            return self.children.iter_mut().any(|c| c.resize_child(name, width, height));
        };
        child.resize_aligned(width, height);
        if child.params & H_CENTER == H_CENTER {
            child.rect.x = child.centered(parent.0, width);
        }
        if child.params & V_CENTER == V_CENTER {
            child.rect.y = child.centered(parent.1, height);
        }
        true
    }

    pub(crate) fn realign(&mut self, old: (i32, i32)) {
        use crate::param::{ALIGN_BOTTOM, ALIGN_CENTER, ALIGN_MIDDLE, ALIGN_RIGHT};
        let (dw, dh) = (self.rect.w - old.0, self.rect.h - old.1);
        match self.params & ALIGN_CENTER {
            ALIGN_CENTER => self.rect.x -= dw / 2,
            ALIGN_RIGHT => self.rect.x -= dw,
            _ => {}
        }
        match self.params & ALIGN_MIDDLE {
            ALIGN_MIDDLE => self.rect.y = (2 * self.rect.y - dh) / 2,
            ALIGN_BOTTOM => self.rect.y -= dh,
            _ => {}
        }
    }

    pub fn follow_parent(&mut self, dw: i32, dh: i32, parent: (i32, i32)) {
        let (mut w, mut h) = (self.rect.w, self.rect.h);
        match self.params & H_CENTER {
            H_MOVE => self.rect.x += dw,
            H_STRETCH => w += dw,
            H_CENTER => self.rect.x = self.centered(parent.0, w),
            _ => {}
        }
        match self.params & V_CENTER {
            V_MOVE => self.rect.y += dh,
            V_STRETCH => h += dh,
            V_CENTER => self.rect.y = self.centered(parent.1, h),
            _ => {}
        }
        self.resize(w, h);
    }

    pub(crate) fn centered(&self, parent: i32, size: i32) -> i32 {
        if parent < size && self.params & crate::param::PARENT_CONTEXT != 0 {
            0
        } else {
            parent.div_euclid(2) - size.div_euclid(2)
        }
    }
}

pub struct Layout {
    pub name: Box<str>,
    pub root: Node,
}

impl Layout {
    pub fn nodes(xml: &str) -> Result<(Rect, Vec<Node>), quick_xml::Error> {
        let doc = dom::parse(xml)?;
        let size = Rect::new(0, 0, doc.num("width").unwrap_or(0) as i32, doc.num("height").unwrap_or(0) as i32);
        let nodes = doc.child("window").map_or_else(Vec::new, |w| w.children.iter().map(|c| Node::from_element(c, &|_| None)).collect());
        Ok((size, nodes))
    }

    pub fn parse(xml: &str, lookup: impl Fn(&str) -> Option<String>) -> Result<Self, quick_xml::Error> {
        let doc = dom::parse(xml)?;
        let name = doc.attr("name").unwrap_or_default().into();
        let window = doc.child("window").and_then(|w| w.children.first()).cloned().unwrap_or_default();
        Ok(Self { name, root: Node::from_element(&window, &lookup) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_centred_child_stays_centred_when_it_changes_its_own_size() {
        let child = Node { name: "figure".into(), rect: Rect::new(22, 21, 34, 84), params: H_CENTER | V_CENTER, ..Node::default() };
        let region = Node { rect: Rect::new(17, 2, 78, 126), children: vec![child], ..Node::default() };
        let mut root = Node { children: vec![region], ..Node::default() };
        assert!(root.resize_child("figure", 60, 100));
        assert_eq!(root.children[0].children[0].rect, Rect::new(9, 13, 60, 100));
        assert!(!root.resize_child("missing", 1, 1));
    }

    #[test]
    fn captions_decode_byte_and_unicode_escapes() {
        assert_eq!(percent_decode("%u203A a%20b%C3%A1 5%"), "\u{203A} a b\u{E1} 5%");
        assert_eq!(percent_decode("%uZZZZ"), "%uZZZZ");
    }

    #[test]
    fn colorize_recolours_internal_colorize_parts_only() {
        let tagged = |tags: &[&str], children: Vec<Node>| Node {
            tags: tags.iter().map(|t| (*t).into()).collect(),
            children,
            color: Some(1),
            ..Node::default()
        };
        let skin = tagged(&["_INTERNAL"], vec![tagged(&["_INTERNAL", "_COLORIZE"], Vec::new())]);
        let content = tagged(&["_COLORIZE"], Vec::new());
        let mut frame = Node { children: vec![tagged(&["_INTERNAL", "_COLORIZE"], Vec::new()), skin, content], ..Node::default() };
        frame.colorize(7);
        assert_eq!(frame.color, Some(7));
        assert_eq!(frame.children[0].color, Some(7));
        assert_eq!(frame.children[1].color, Some(1));
        assert_eq!(frame.children[1].children[0].color, Some(7));
        assert_eq!(frame.children[2].color, Some(1));
    }

    #[test]
    fn captions_missing_their_closing_brace_drop_the_last_character_of_the_key() {
        let lookup = |k: &str| (k == "a.b").then(|| "Done".to_string());
        assert_eq!(localize("${a.b)", lookup), "Done");
        assert_eq!(localize("${a.b}", lookup), "Done");
        assert_eq!(localize("plain", lookup), "plain");
        assert_eq!(localize("${a.b} and ${a.b}", lookup), "${a.b} and ${a.b}");
    }

    #[test]
    fn parses_tree_and_anchors_on_resize() {
        let xml = r#"<layout name="w" width="100" height="50"><window><container x="0" y="0" width="100" height="50" params="16" style="3" name="root"><children>
            <border x="10" y="10" width="80" height="20" params="128" style="8" name="b" color="0x0e5e5e5"/>
            <text x="90" y="40" width="10" height="10" params="1088" style="0" name="t" caption="%24%7Bhello%7D"/>
            <region x="0" y="0" width="1" height="1" params="0" style="0" name="hidden" visible="false"/>
        </children></container></window></layout>"#;
        let mut layout = Layout::parse(xml, |k| (k == "hello").then(|| "Hi".to_string())).unwrap();
        assert_eq!(&*layout.name, "w");
        let root = &mut layout.root;
        assert_eq!(root.children.len(), 3);
        assert_eq!(root.children[1].caption, "Hi");
        assert_eq!(root.children[0].color, Some(0xe5e5e5));
        assert!(!root.children[2].visible);
        root.resize(140, 60);
        assert_eq!(root.children[0].rect, Rect::new(10, 10, 120, 20));
        assert_eq!(root.children[1].rect, Rect::new(130, 50, 10, 10));
    }

    fn print(node: &Node) -> u64 {
        let mut h = ahash::AHasher::default();
        node.fingerprint(&mut h);
        h.finish()
    }

    #[test]
    fn fingerprint_follows_every_painted_change() {
        let child = Node { name: "label".into(), caption: "Hi".into(), ..Node::default() };
        let mut root = Node { children: vec![child], ..Node::default() };
        root.vars.insert("a".into(), "1".into());
        root.vars.insert("b".into(), "2".into());
        let before = print(&root);
        assert_eq!(print(&root.clone()), before);
        let mut changed = root.clone();
        changed.children[0].caption.push('!');
        assert_ne!(print(&changed), before);
        let mut changed = root.clone();
        changed.children[0].state = State::Hovering;
        assert_ne!(print(&changed), before);
        let mut changed = root.clone();
        changed.vars.insert("a".into(), "2".into());
        changed.vars.insert("b".into(), "1".into());
        assert_ne!(print(&changed), before);
        let mut changed = root.clone();
        changed.blend = 0.5;
        assert_ne!(print(&changed), before);
    }
}
