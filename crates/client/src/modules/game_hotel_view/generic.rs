use ui::layout::Node;
use ui::param::RESIZE_TO_CHILDREN;
use ui::window::Window;

use super::config::{LandingConfig, parse_int, property};
use super::elements::{self, Element, Outcome};
use super::kit::{Kit, accommodate, colorize};
use super::live::{Headings, Live, Outbox, Reply, named};

const CONTENT_AREA_START_X: i32 = 230;
const BITMAP: &str = "bitmap";
const CONTENT: &str = "content_container";

pub struct GenericWidget {
    node: Node,
    placard: Placard,
    elements: Vec<Element>,
    headings: Option<Headings>,
}

pub struct Placard {
    uri: Option<String>,
    size: Option<(i32, i32)>,
}

fn conf_key(slot: usize, code: &str, key: &str) -> String {
    if code.is_empty() { format!("landing.view.dynamic.slot.{slot}.{key}") } else { format!("landing.view.{code}.{key}") }
}

fn child_index(node: &Node, name: &str) -> Option<usize> {
    node.children.iter().position(|c| &*c.name == name)
}

fn configure_column(kit: &mut Kit, root: &mut Node, slot: usize, code: &str) -> Result<Vec<Element>, String> {
    let mut elements: Vec<Element> = Vec::new();
    let conf = property(kit.variables, &conf_key(slot, code, "conf"));
    if conf.is_empty() {
        return Ok(elements);
    }
    let wide = LandingConfig::is_wide_slot(slot);
    let pane = kit.config.pane_width(slot);
    for entry in conf.split(';') {
        match elements::build(kit, entry, wide, pane) {
            Outcome::Built(mut element) => {
                element.first = elements.iter().all(|other| other.kind != element.kind);
                let node = element.live.node().clone();
                if element.floating {
                    root.children.push(node);
                } else if let Some(content) = root.find_mut(CONTENT) {
                    content.children.push(node);
                }
                elements.push(*element);
            }
            Outcome::Broken(name) => return Err(name),
            Outcome::Wordless => {}
            Outcome::Stop => break,
        }
    }
    Ok(elements)
}

fn relocate(root: &mut Node, index: Option<usize>, apply: impl FnOnce(&mut Node)) {
    let Some(i) = index else { return };
    let before = root.children[i].rect;
    apply(&mut root.children[i]);
    if root.children[i].rect != before && root.params & RESIZE_TO_CHILDREN == RESIZE_TO_CHILDREN {
        accommodate(root);
    }
}

fn configure_layout(root: &mut Node, layout: &str, wide: bool, pane: i32) -> Option<String> {
    let (bitmap, content) = (child_index(root, BITMAP), child_index(root, CONTENT));
    content?;
    let x = if wide { CONTENT_AREA_START_X } else { 0 };
    relocate(root, content, |c| c.rect.x = x);
    root.rect.w = pane;
    let mut uri = None;
    for entry in layout.split(';') {
        let mut parts = entry.split(',');
        let (key, value) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        let number = parse_int(value);
        match (key, number) {
            ("bitmap.uri", _) => {
                if let Some(i) = bitmap {
                    root.children[i].vars.insert("asset_uri".into(), value.into());
                    uri = Some(value.to_string());
                }
            }
            ("bitmap.width", Some(v)) => relocate(root, bitmap, |b| b.rect.w = v),
            ("bitmap.height", Some(v)) => relocate(root, bitmap, |b| b.rect.h = v),
            ("bitmap.x", Some(v)) => relocate(root, bitmap, |b| b.rect.x = v),
            ("bitmap.y", Some(v)) => relocate(root, bitmap, |b| b.rect.y = v),
            ("content.x", Some(v)) => relocate(root, content, |c| c.rect.x = v),
            ("content.y", Some(v)) => relocate(root, content, |c| c.rect.y = v),
            ("content.width", Some(v)) => relocate(root, content, |c| c.rect.w = v),
            ("container.height", Some(v)) => root.rect.h = v.max(root.rect.h),
            _ => {}
        }
    }
    uri.filter(|u| !u.is_empty())
}

impl Placard {
    pub fn configure(kit: &Kit, root: &mut Node, slot: usize, code: &str) -> Self {
        let layout = property(kit.variables, &conf_key(slot, code, "layout"));
        Self { uri: configure_layout(root, &layout, LandingConfig::is_wide_slot(slot), kit.config.pane_width(slot)), size: None }
    }

    pub fn fit(&mut self, kit: &Kit, root: &mut Node) -> bool {
        let Some(uri) = self.uri.as_deref().filter(|_| self.size.is_none()) else { return false };
        self.size = kit.image_size(uri);
        self.apply(root);
        self.size.is_some()
    }

    pub fn apply(&self, root: &mut Node) {
        let Some((width, height)) = self.size else { return };
        let index = child_index(root, BITMAP);
        relocate(root, index, |bitmap| {
            bitmap.rect.w = width;
            bitmap.rect.h = height;
        });
    }
}

fn place(root: &mut Node, node: &Node) -> bool {
    let Some(current) = root.find_mut(&node.name) else { return false };
    let resized = (current.rect.w, current.rect.h) != (node.rect.w, node.rect.h);
    let mut node = node.clone();
    (node.rect.x, node.rect.y) = (current.rect.x, current.rect.y);
    *current = node;
    resized
}

impl GenericWidget {
    pub fn build(kit: &mut Kit, slot: usize, code: &str) -> Option<Self> {
        let mut root = kit.layouts().generic.root.clone();
        root.name = kit.actions.widget_name();
        let elements = configure_column(kit, &mut root, slot, code)
            .map_err(|element| log::info!("landing view: generic widget {code} uses the element {element}, which never shows"))
            .ok()?;
        let mut window = Window::new(root);
        window.arrange();
        let mut node = window.root.into_node();
        accommodate(&mut node);
        let placard = Placard::configure(kit, &mut node, slot, code);
        colorize(&mut node, &kit.config.common);
        Some(Self { node, placard, elements, headings: None })
    }

    fn rearrange(&mut self) {
        let mut window = Window::new(std::mem::take(&mut self.node));
        window.arrange();
        self.node = window.root.into_node();
        accommodate(&mut self.node);
    }

    fn override_headings(&mut self, kit: &mut Kit) -> Option<bool> {
        let headings = self.elements.iter().find_map(|element| element.live.overrides())?;
        if self.headings.as_ref() == Some(&headings) {
            return None;
        }
        let mut resized = false;
        for (kind, text) in [("caption", &headings.caption), ("bodytext", &headings.body)] {
            let Some(name) = self.elements.iter().find(|element| element.kind == kind).map(|element| element.live.node().name.clone())
            else {
                continue;
            };
            if let Some(mut node) = self.node.find(&name).cloned() {
                node.caption.clone_from(text);
                resized |= place(&mut self.node, &kit.autosize(node));
            }
        }
        self.headings = Some(headings);
        Some(resized)
    }
}

impl Live for GenericWidget {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        for element in self.elements.iter_mut().filter(|element| element.first) {
            element.live.refresh(out);
        }
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        for element in &mut self.elements {
            element.live.receive(reply, out);
        }
    }

    fn prepare(&mut self, kit: &mut Kit, out: &mut Outbox) -> bool {
        let (mut changed, mut resized) = (false, false);
        for element in &mut self.elements {
            if element.live.prepare(kit, out) {
                changed = true;
                resized |= place(&mut self.node, element.live.node());
            }
        }
        if changed && let Some(moved) = self.override_headings(kit) {
            resized |= moved;
        }
        if resized {
            self.rearrange();
        }
        self.placard.fit(kit, &mut self.node) || changed
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        if let Some(element) = self.elements.iter_mut().find(|element| named(path, &element.live.node().name)) {
            element.live.click(path, out);
        }
    }

    fn hover(&mut self, path: &[String]) {
        for element in &mut self.elements {
            element.live.hover(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn widget() -> Node {
        let child = |name: &str, rect: Rect| Node { name: name.into(), rect, ..Node::default() };
        Node {
            rect: Rect::new(0, 0, 250, 140),
            params: RESIZE_TO_CHILDREN,
            children: vec![child(BITMAP, Rect::new(10, 10, 20, 20)), child(CONTENT, Rect::new(0, 0, 250, 140))],
            ..Node::default()
        }
    }

    #[test]
    fn wide_slots_move_the_column_and_relocations_rewrap_the_container() {
        let mut root = widget();
        let uri = configure_layout(&mut root, "bitmap.uri,https://x/y.png;bitmap.x,50;bitmap.y,0;container.height,250", true, 500);
        assert_eq!(uri.as_deref(), Some("https://x/y.png"));
        assert_eq!(root.children[0].rect, Rect::new(50, 0, 20, 20));
        assert_eq!(root.children[1].rect.x, 230);
        assert_eq!(root.rect, Rect::new(0, 0, 480, 250));
    }

    #[test]
    fn narrow_slots_without_layout_keep_the_pane_width() {
        let mut root = widget();
        assert_eq!(configure_layout(&mut root, "", false, 250), None);
        assert_eq!(root.rect, Rect::new(0, 0, 250, 140));
        let mut wide = widget();
        configure_layout(&mut wide, "", true, 500);
        assert_eq!(wide.rect, Rect::new(0, 0, 500, 140));
    }

    #[test]
    fn a_loaded_bitmap_resizes_the_widget_to_its_children() {
        let mut root = widget();
        configure_layout(&mut root, "bitmap.uri,u;bitmap.x,50;bitmap.y,0;container.height,250", true, 500);
        Placard { uri: Some("u".into()), size: Some((160, 220)) }.apply(&mut root);
        assert_eq!(root.rect, Rect::new(0, 0, 480, 220));
        let mut fixed = Node { params: 0, ..widget() };
        Placard { uri: Some("u".into()), size: Some((900, 220)) }.apply(&mut fixed);
        assert_eq!(fixed.rect, Rect::new(0, 0, 250, 140));
    }

    #[test]
    fn a_changed_element_keeps_its_place() {
        let mut root = widget();
        let changed = Node { name: BITMAP.into(), rect: Rect::new(0, 0, 20, 20), caption: "new".into(), ..Node::default() };
        assert!(!place(&mut root, &changed));
        assert_eq!((root.children[0].caption.as_str(), root.children[0].rect), ("new", Rect::new(10, 10, 20, 20)));
        assert!(place(&mut root, &Node { rect: Rect::new(0, 0, 20, 40), ..changed }));
    }
}
