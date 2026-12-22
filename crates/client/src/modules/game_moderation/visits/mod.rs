mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetRoomVisits, RoomVisit, RoomVisits};
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::Window;

use super::actions::go_to_room;
use super::event::{Anchor, ModerationEvent, ToolKind};
use super::look::{Look, caption, has, numbered, paint};
use super::shelf::{Shelf, Tool, instantiate};
use super::striped::StripedRows;
use crate::host::{Client, Ctx, Event, Frame};

pub const NAME: &str = "game_moderation_visits";
const VIEW: &str = "roomvisits_frame";
const LIST: &str = "visits_list";
const CLOSE: &str = "header_button_close";
const ROW_PREFIX: &str = "visit_";
const ROOM: &str = "room_name_txt";
const ENTER: &str = "view_room_txt";

struct VisitsWindow {
    user_id: i32,
    window: Window,
    rows: StripedRows,
    visits: Vec<RoomVisit>,
    waiting: bool,
    dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Tool(i32),
    Enter(i32),
}

#[derive(Default)]
pub struct Visits {
    shelf: Shelf<VisitsWindow>,
}

impl ModuleDef<Client> for Visits {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Rooms a user visited, for moderators")
        .deps(&["game_moderation"])
        .layer(151)
        .packets(&["RoomVisits"]);
}

fn fill(row: &mut Node, index: usize, visit: &RoomVisit, color: u32) {
    row.name = format!("{ROW_PREFIX}{index}").into();
    caption(row, ROOM, &visit.room_name);
    caption(row, "time_txt", &format!("{:02}:{:02}", visit.hour, visit.minute));
    paint(row, ROOM, color);
    paint(row, ENTER, color);
}

impl Tool for VisitsWindow {
    type Key = i32;

    fn key(&self) -> &i32 {
        &self.user_id
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        let visits = &self.visits;
        let changed = self.rows.prepare(&mut self.window.root, |index, row, color| fill(row, index, &visits[index], color));
        if std::mem::take(&mut self.dirty) || changed {
            look.arrange(&mut self.window);
        }
    }
}

impl VisitsWindow {
    fn new(user_id: i32, mut root: Node) -> Self {
        let rows = StripedRows::new(LIST, &mut root);
        Self { user_id, window: Window::new(root), rows, visits: Vec::new(), waiting: true, dirty: true }
    }

    fn receive(&mut self, visits: RoomVisits) {
        if !std::mem::take(&mut self.waiting) {
            return;
        }
        self.visits = visits.visits;
        self.window.root.set_caption(&format!("Room visits: {}", visits.user_name));
        self.rows.show(&mut self.window, self.visits.len());
        self.dirty = true;
    }

    fn click(&self, path: &[String]) -> Option<Click> {
        let room_id = self.visits.get(numbered(path, ROW_PREFIX)?)?.room_id;
        if has(path, ROOM) {
            return Some(Click::Tool(room_id));
        }
        has(path, ENTER).then_some(Click::Enter(room_id))
    }
}

impl Visits {
    fn toggle(&mut self, ctx: &mut Ctx, user_id: i32, anchor: Option<Anchor>) {
        if self.shelf.close(&user_id) {
            return;
        }
        let Some(root) = instantiate(ctx, VIEW) else { return };
        ctx.post(&GetRoomVisits(user_id));
        self.shelf.show(VisitsWindow::new(user_id, root), anchor, ctx.state.screen.size());
    }

    fn click(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(click) = self.shelf.handle(&ctx.state.ui, event) else { return };
        if has(&click.path, CLOSE) {
            return self.shelf.remove(click.index);
        }
        let Some(window) = self.shelf.get(click.index) else { return };
        match window.click(&click.path) {
            Some(Click::Tool(room_id)) => {
                let anchor = Some(Anchor::right_of(window.window.bounds()));
                ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool: ToolKind::RoomInfo { room_id }, anchor }));
            }
            Some(Click::Enter(room_id)) => go_to_room(ctx, room_id),
            None => {}
        }
    }
}

impl Module<Client> for Visits {
    fn packet(&mut self, _: &mut Ctx, name: &str, r: &mut Reader) {
        match RoomVisits::parse(r) {
            Ok(visits) => {
                if let Some(window) = self.shelf.find_mut(&visits.user_id) {
                    window.receive(visits);
                }
            }
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Moderation(ModerationEvent::Toggle { tool: ToolKind::RoomVisits { user_id }, anchor }) => {
                self.toggle(ctx, user_id, anchor)
            }
            _ => self.click(ctx, event),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        for window in self.shelf.iter_mut() {
            window.dirty |= window.rows.follow_size(&mut window.window, now);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visit_opens_the_room_tool_or_the_room() {
        let mut window = VisitsWindow::new(1, Node::default());
        let visit = |room_id| RoomVisit { room_id, room_name: "Lobby".into(), hour: 9, minute: 5 };
        window.receive(RoomVisits { user_id: 1, user_name: "Alma".into(), visits: vec![visit(10), visit(11)] });
        let click = |names: [&str; 2]| window.click(&names.map(str::to_owned));
        assert_eq!(click(["visit_1", ROOM]), Some(Click::Tool(11)));
        assert_eq!(click(["visit_0", ENTER]), Some(Click::Enter(10)));
        assert_eq!((click(["visit_7", ENTER]), click(["visit_0", "time_txt"])), (None, None));
    }

    #[test]
    fn rows_show_the_room_and_a_two_digit_time() {
        let text = |name: &str| Node { kind: "text".into(), name: name.into(), ..Node::default() };
        let mut row = Node { children: vec![text(ROOM), text("time_txt")], ..Node::default() };
        fill(&mut row, 3, &RoomVisit { room_id: 1, room_name: "Lobby".into(), hour: 9, minute: 5 }, 0xFF_FFFF);
        assert_eq!((&*row.name, row.children[1].caption.as_str(), row.children[0].color), ("visit_3", "09:05", Some(0xFF_FFFF)));
    }
}
