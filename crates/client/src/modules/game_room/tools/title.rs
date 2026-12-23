use proto::messages::GuestRoom;
use ui::layout::Node;
use ui::window::Window;

pub const VIEW: &str = "room_tools_title";
pub const ROW: &str = "room_title";
const ROWS: &str = "itemlist_buttons";
const NAME: &str = "room_title_name";
const OWNER: &str = "room_title_owner";
const ZOOM_TEXT: &str = "zoom_text";
const ZOOM_HEIGHT: i32 = 30;
const ZOOM_HEIGHT_UNDER_TITLE: i32 = 22;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomTitle {
    pub name: String,
    pub owner: String,
}

impl RoomTitle {
    pub fn of(room: &GuestRoom, owner: &str, my_id: Option<i32>) -> Option<Self> {
        let is_mine = room.show_owner && my_id == Some(room.owner_id);
        (!is_mine).then(|| Self { name: room.name.trim().to_owned(), owner: owner.to_owned() })
    }
}

pub fn attach(window: &mut Window, row: Node) {
    if let Some(rows) = window.node_mut(ROWS) {
        rows.children.insert(0, row);
    }
}

pub fn show(window: &mut Window, title: Option<&RoomTitle>) {
    window.show(ROW, title.is_some());
    if let Some(title) = title {
        window.caption(NAME, title.name.as_str());
        window.caption(OWNER, title.owner.as_str());
    }
    let zoom = window.node_mut(ROWS).and_then(|rows| rows.children.iter_mut().find(|row| row.find(ZOOM_TEXT).is_some()));
    let Some(zoom) = zoom else { return };
    zoom.rect.h = if title.is_some() { ZOOM_HEIGHT_UNDER_TITLE } else { ZOOM_HEIGHT };
    for line in zoom.children.iter_mut().filter(|child| child.background) {
        line.visible = title.is_none();
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    fn node(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), children, ..Node::default() }
    }

    fn toolbar() -> Window {
        let line = Node { background: true, ..Node::default() };
        let zoom = Node { rect: Rect::new(0, 0, 130, ZOOM_HEIGHT), ..node("", vec![node(ZOOM_TEXT, Vec::new()), line]) };
        let mut window = Window::new(node("", vec![node(ROWS, vec![zoom])]));
        attach(&mut window, node(ROW, vec![node(NAME, Vec::new()), node(OWNER, Vec::new())]));
        window
    }

    fn zoom(window: &Window) -> (i32, bool) {
        let zoom = &window.root.find(ROWS).unwrap().children[1];
        (zoom.rect.h, zoom.children[1].visible)
    }

    #[test]
    fn the_line_goes_under_the_title_while_there_is_one() {
        let mut window = toolbar();
        show(&mut window, Some(&RoomTitle { name: "Lounge".into(), owner: "By Ada".into() }));
        assert_eq!((window.root.find(NAME).unwrap().caption.as_str(), zoom(&window)), ("Lounge", (ZOOM_HEIGHT_UNDER_TITLE, false)));
        show(&mut window, None);
        assert_eq!((window.root.find(ROW).unwrap().visible, zoom(&window)), (false, (ZOOM_HEIGHT, true)));
    }
}
