use ahash::AHashMap;

use crate::dom::{self, Element};
use crate::skin::{Rect, State};
use crate::style::DynamicStyle;

const H_MASK: u32 = 192;
const H_MOVE: u32 = 64;
const H_STRETCH: u32 = 128;
const V_MASK: u32 = 3072;
const V_MOVE: u32 = 1024;
const V_STRETCH: u32 = 2048;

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
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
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

pub fn localize(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let text = percent_decode(text);
    match text.strip_prefix("${").and_then(|t| t.strip_suffix('}')) {
        Some(key) => lookup(key).unwrap_or_default(),
        None => text,
    }
}

impl Node {
    fn from_element(e: &Element, lookup: &impl Fn(&str) -> Option<String>) -> Self {
        let num = |k: &str| e.num(k).unwrap_or(0);
        let vars: AHashMap<Box<str>, Box<str>> = e
            .child("variables")
            .into_iter()
            .flat_map(|v| v.children_named("var"))
            .filter_map(|v| Some((v.attr("key")?.into(), v.attr("value")?.into())))
            .collect();
        let mut children: Vec<Node> =
            e.child("children").map_or_else(Vec::new, |c| c.children.iter().map(|c| Node::from_element(c, lookup)).collect());
        if e.name == "bubble" {
            let margin = |key: &str| vars.get(key).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
            let (left, top) = (margin("margin_left"), margin("margin_top"));
            for child in &mut children {
                child.rect.x += left;
                child.rect.y += top;
            }
        }
        Self {
            kind: e.name.as_str().into(),
            name: e.attr("name").unwrap_or_default().into(),
            rect: Rect::new(num("x") as i32, num("y") as i32, num("width") as i32, num("height") as i32),
            params: num("params") as u32,
            style: num("style") as i32,
            visible: e.attr("visible") != Some("false"),
            caption: e.attr("caption").map(|c| localize(c, lookup)).unwrap_or_default(),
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
        }
    }

    pub fn var(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(|v| &**v)
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| &**t == tag)
    }

    pub fn find(&self, name: &str) -> Option<&Node> {
        if &*self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Node> {
        if &*self.name == name {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(name))
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        let (dw, dh) = (width - self.rect.w, height - self.rect.h);
        self.rect.w = width;
        self.rect.h = height;
        if dw == 0 && dh == 0 {
            return;
        }
        for c in &mut self.children {
            let (mut w, mut h) = (c.rect.w, c.rect.h);
            match c.params & H_MASK {
                H_MOVE => c.rect.x += dw,
                H_STRETCH => w += dw,
                H_MASK => c.rect.x += dw / 2,
                _ => {}
            }
            match c.params & V_MASK {
                V_MOVE => c.rect.y += dh,
                V_STRETCH => h += dh,
                V_MASK => c.rect.y += dh / 2,
                _ => {}
            }
            c.resize(w, h);
        }
    }
}

pub struct Layout {
    pub name: Box<str>,
    pub root: Node,
}

impl Layout {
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
}
