use proto::messages::GuestRoom;
use ui::animation::Tween;
use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;

pub const VIEW: &str = "room_tools_info";
pub const ENABLED: &str = "room.enter.info.enabled";
pub const COLLAPSE_DELAY: &str = "room.enter.info.collapse.delay";
pub const DEFAULT_COLLAPSE_DELAY_MS: f64 = 5000.0;
const MARGIN: i32 = 12;
const FROM_BOTTOM: i32 = 55;
const MOVE_MS: f64 = 100.0;
const FITTING_PASSES: usize = 2;
const LONGEST_TAG: usize = 16;
const TAG_COLOR: &str = "0x1b79ab";
const TAG_COLOR_HOVER: &str = "0x47a8e6";
const TAGS: [TagNodes; 2] = [
    TagNodes { border: "tag1_border", region: "tag1_region", text: "tag1" },
    TagNodes { border: "tag2_border", region: "tag2_region", text: "tag2" },
];

struct TagNodes {
    border: &'static str,
    region: &'static str,
    text: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surroundings {
    pub toolbar_right: i32,
    pub height: i32,
    pub chat_top: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Collapse {
    Never,
    In(f64),
    Held,
}

pub struct RoomInfo {
    pub window: Window,
    tags: Vec<String>,
    collapsed: bool,
    slide: Option<Tween>,
    collapse: Collapse,
    delay_ms: f64,
    lit: Option<usize>,
}

fn trimmed(tag: &str) -> String {
    match tag.char_indices().nth(LONGEST_TAG) {
        Some((end, _)) => format!("#{}...", &tag[..end]),
        None => format!("#{tag}"),
    }
}

fn slide_to(collapsed: bool, width: i32, around: Surroundings) -> i32 {
    let from = if collapsed { -width } else { 0 };
    from + around.toolbar_right + MARGIN
}

impl RoomInfo {
    pub fn new(root: Node, delay_ms: f64) -> Self {
        let mut window = Window::new(root);
        window.visible = false;
        Self { window, tags: Vec::new(), collapsed: true, slide: None, collapse: Collapse::Never, delay_ms, lit: None }
    }

    pub fn show(&mut self, room: &GuestRoom, owner: &str, around: Surroundings, ui: &UiContent, text: &mut TextCache) {
        self.hide();
        self.place(around);
        self.window.caption("room_name", room.name.clone());
        self.window.caption("room_owner", owner.to_owned());
        self.tags.clone_from(&room.tags);
        for (index, nodes) in TAGS.iter().enumerate() {
            let tag = self.tags.get(index);
            self.window.show(nodes.border, tag.is_some());
            if let Some(tag) = tag {
                self.window.caption(nodes.text, trimmed(tag));
            }
        }
        for _ in 0..FITTING_PASSES {
            crate::windows::autosize(&mut self.window, ui, text);
        }
        self.set_collapsed(false, around);
    }

    pub fn hide(&mut self) {
        self.window.visible = false;
        self.collapsed = true;
        self.slide = None;
        self.collapse = Collapse::Never;
    }

    fn place(&mut self, around: Surroundings) {
        self.move_to(slide_to(self.collapsed, self.window.bounds().w, around));
        self.stand(around);
    }

    fn stand(&mut self, around: Surroundings) {
        let height = self.window.bounds().h;
        let bottom = around.height - FROM_BOTTOM;
        let bottom = around.chat_top.filter(|&chat| chat < bottom).map_or(bottom, |chat| chat - MARGIN);
        self.window.origin.1 = bottom - height - self.window.root.rect.y;
    }

    fn move_to(&mut self, left: i32) {
        self.window.origin.0 = left - self.window.root.rect.x;
    }

    fn set_collapsed(&mut self, collapsed: bool, around: Surroundings) {
        if self.collapsed == collapsed {
            return;
        }
        self.collapsed = collapsed;
        self.collapse = if collapsed { Collapse::Never } else { Collapse::In(self.delay_ms) };
        self.window.visible = true;
        let bounds = self.window.bounds();
        self.slide = Some(Tween::new(f64::from(bounds.x), f64::from(slide_to(collapsed, bounds.w, around)), MOVE_MS));
    }

    pub fn update(&mut self, dt_ms: f64, around: Surroundings) {
        self.stand(around);
        if let Some(slide) = self.slide.as_mut() {
            let (left, arrived) = slide.advance(dt_ms);
            self.move_to(left.round() as i32);
            if arrived {
                self.slide = None;
                self.window.visible = !self.collapsed;
            }
        }
        if let Collapse::In(left) = self.collapse {
            let left = left - dt_ms;
            self.collapse = Collapse::In(left);
            if left <= 0.0 {
                self.set_collapsed(true, around);
            }
        }
    }

    fn tag_at(&self, x: i32, y: i32) -> Option<usize> {
        let path = self.window.hit(x, y)?;
        TAGS.iter().position(|nodes| path.iter().any(|name| name == nodes.region))
    }

    pub fn hover(&mut self, over: bool, x: i32, y: i32) {
        self.collapse = match self.collapse {
            Collapse::In(_) if over => Collapse::Held,
            Collapse::Held if !over => Collapse::In(self.delay_ms),
            other => other,
        };
        let lit = if over { self.tag_at(x, y) } else { None };
        if lit == self.lit {
            return;
        }
        for (index, color) in [(self.lit, TAG_COLOR), (lit, TAG_COLOR_HOVER)] {
            if let Some(node) = index.and_then(|index| self.window.node_mut(TAGS[index].text)) {
                node.vars.insert("text_color".into(), color.into());
            }
        }
        self.lit = lit;
    }

    pub fn click(&mut self, x: i32, y: i32, around: Surroundings) -> Option<&str> {
        let tag = self.tag_at(x, y);
        self.set_collapsed(true, around);
        self.tags.get(tag?).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    const AROUND: Surroundings = Surroundings { toolbar_right: 150, height: 700, chat_top: Some(640) };

    fn info() -> RoomInfo {
        RoomInfo::new(Node { rect: Rect::new(-1, 0, 255, 77), ..Node::default() }, 5000.0)
    }

    #[test]
    fn it_slides_out_of_the_toolbar_and_back_after_the_delay() {
        let mut info = info();
        info.place(AROUND);
        assert_eq!((info.window.bounds().x, info.window.bounds().y), (150 + MARGIN - 255, 640 - 77 - MARGIN));
        info.set_collapsed(false, AROUND);
        info.update(MOVE_MS, AROUND);
        assert_eq!((info.window.visible, info.window.bounds().x), (true, 162));
        info.update(5000.0, AROUND);
        info.update(MOVE_MS, AROUND);
        assert!(!info.window.visible);
    }

    #[test]
    fn the_pointer_holds_it_open() {
        let mut info = info();
        info.set_collapsed(false, AROUND);
        info.hover(true, 0, 0);
        info.update(9000.0, AROUND);
        assert!(!info.collapsed);
        info.hover(false, 0, 0);
        info.update(5000.0, AROUND);
        assert!(info.collapsed);
    }

    #[test]
    fn long_tags_are_cut() {
        assert_eq!(trimmed("party"), "#party");
        assert_eq!(trimmed("abcdefghijklmnopqrs"), "#abcdefghijklmnop...");
    }
}
