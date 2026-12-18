use ui::layout::Node;
use ui::window::Window;

use super::visits::Visit;

const PADDING: i32 = 5;
const SPACING: i32 = 2;
const ITEM: &str = "history_item_";

pub struct HistoryList {
    pub window: Window,
    flats: Vec<i32>,
}

impl HistoryList {
    pub fn new(frame: &Node) -> Self {
        Self { window: Window::new(frame.clone()), flats: Vec::new() }
    }

    pub fn populate(&mut self, item: &Node, visits: &[Visit]) {
        let root = &mut self.window.root;
        root.children.retain(|c| !c.name.starts_with(ITEM));
        self.flats.clear();
        let mut bottom = None;
        for (i, visit) in visits.iter().enumerate() {
            let mut node = item.clone();
            node.name = format!("{ITEM}{i}").into();
            if let Some(label) = node.find_mut("room_name") {
                label.caption = visit.room_name.clone();
            }
            node.rect.x = PADDING;
            node.rect.y = bottom.map_or(PADDING, |b| b + SPACING);
            bottom = Some(node.rect.y + node.rect.h);
            root.children.push(node);
            self.flats.push(visit.flat_id);
        }
        root.rect.h = bottom.map_or(2 * PADDING, |b| b + 2 * PADDING);
    }

    pub fn place(&mut self, right: i32, toolbar_top: i32) {
        let rect = self.window.root.rect;
        self.window.origin = (right - rect.w - rect.x, toolbar_top - rect.h - rect.y);
    }

    pub fn flat_at(&self, path: &[String]) -> Option<i32> {
        path.iter().find_map(|p| p.strip_prefix(ITEM)).and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.flats.get(i).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::layout::Layout;

    const FRAME: &str = r#"<layout><window><border x="0" y="0" width="152" height="97" params="0" style="2"/></window></layout>"#;
    const ITEM_XML: &str = r#"<layout><window><region x="0" y="0" width="169" height="24" params="1" style="3"><children>
        <label x="3" y="3" width="145" height="17" params="16" style="3" name="room_name" caption="x"/></children></region></window></layout>"#;

    #[test]
    fn items_stack_with_padding_and_map_back_to_flats() {
        let frame = Layout::parse(FRAME, |_| None).unwrap().root;
        let item = Layout::parse(ITEM_XML, |_| None).unwrap().root;
        let mut list = HistoryList::new(&frame);
        list.populate(&item, &[]);
        assert_eq!(list.window.root.rect.h, 10);
        let visits = [Visit { flat_id: 7, room_name: "first".into() }, Visit { flat_id: 9, room_name: "second".into() }];
        list.populate(&item, &visits);
        let ys: Vec<i32> = list.window.root.children.iter().map(|c| c.rect.y).collect();
        assert_eq!(ys, [5, 31]);
        assert_eq!(list.window.root.rect.h, 31 + 24 + 10);
        assert_eq!(list.window.root.find("history_item_1").and_then(|n| n.find("room_name")).map(|n| n.caption.as_str()), Some("second"));
        assert_eq!(list.flat_at(&["history_item_1".into(), "room_name".into()]), Some(9));
        list.place(200, 500);
        assert_eq!(list.window.origin, (48, 500 - 65));
    }
}
