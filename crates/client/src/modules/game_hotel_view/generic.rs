use ui::layout::Node;
use ui::window::Window;

use super::config::{LandingConfig, parse_int, property};
use super::elements::{self, Outcome};
use super::kit::{Kit, accommodate, colorize};

const CONTENT_AREA_START_X: i32 = 230;
const BITMAP: &str = "bitmap";
const CONTENT: &str = "content_container";

pub struct GenericWidget {
    pub node: Node,
    bitmap_uri: Option<String>,
    fitted: Option<(i32, i32)>,
}

fn conf_key(slot: usize, code: &str, key: &str) -> String {
    if code.is_empty() { format!("landing.view.dynamic.slot.{slot}.{key}") } else { format!("landing.view.{code}.{key}") }
}

fn child_index(node: &Node, name: &str) -> Option<usize> {
    node.children.iter().position(|c| &*c.name == name)
}

fn configure_column(kit: &mut Kit, root: &mut Node, slot: usize, code: &str) -> Result<(), String> {
    let conf = property(kit.variables, &conf_key(slot, code, "conf"));
    if conf.is_empty() {
        return Ok(());
    }
    let wide = LandingConfig::is_wide_slot(slot);
    let pane = kit.config.pane_width(slot);
    for entry in conf.split(';') {
        match elements::build(kit, entry, wide, pane) {
            Outcome::Built(element) if element.floating => root.children.push(element.node),
            Outcome::Built(element) => {
                if let Some(content) = root.find_mut(CONTENT) {
                    content.children.push(element.node);
                }
            }
            Outcome::Unported(name) => return Err(name),
            Outcome::Stop => return Ok(()),
        }
    }
    Ok(())
}

fn relocate(root: &mut Node, index: Option<usize>, apply: impl FnOnce(&mut Node)) {
    let Some(i) = index else { return };
    let before = root.children[i].rect;
    apply(&mut root.children[i]);
    if root.children[i].rect != before {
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

impl GenericWidget {
    pub fn build(kit: &mut Kit, slot: usize, code: &str) -> Result<Self, String> {
        let mut root = kit.layouts().generic.root.clone();
        configure_column(kit, &mut root, slot, code)?;
        let mut window = Window::new(root);
        window.arrange();
        let mut root = window.root;
        accommodate(&mut root);
        let layout = property(kit.variables, &conf_key(slot, code, "layout"));
        let bitmap_uri = configure_layout(&mut root, &layout, LandingConfig::is_wide_slot(slot), kit.config.pane_width(slot));
        colorize(&mut root, &kit.config.common);
        Ok(Self { node: root, bitmap_uri, fitted: None })
    }

    pub fn bitmap_uri(&self) -> Option<&str> {
        self.bitmap_uri.as_deref().filter(|_| self.fitted.is_none())
    }

    pub fn fit_bitmap(&mut self, size: (i32, i32)) {
        self.fitted = Some(size);
        let index = child_index(&self.node, BITMAP);
        relocate(&mut self.node, index, |b| {
            b.rect.w = size.0;
            b.rect.h = size.1;
        });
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
        let mut generic = GenericWidget { node: root, bitmap_uri: Some("u".into()), fitted: None };
        generic.fit_bitmap((160, 220));
        assert_eq!(generic.node.rect, Rect::new(0, 0, 480, 220));
        assert_eq!(generic.bitmap_uri(), None);
    }
}
