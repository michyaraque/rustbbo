mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ChatRecord, GetRoomChatlog, GetUserChatlog, UserChatlog};
use proto::wire::{Reader, WireResult};
use ui::layout::Node;
use ui::window::Window;

use super::event::{Anchor, ModerationEvent, ToolKind};
use super::evidence::{self, Evidence, Highlighted, Outcome};
use super::look::{Look, has};
use super::shelf::{Shelf, Tool, instantiate};
use crate::host::{Client, Ctx, Event, Frame};

pub const NAME: &str = "game_moderation_chatlog";
const VIEW: &str = "evidence_frame";
const CLOSE: &str = "header_button_close";
const RESIZE_PAUSE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LogKey {
    Room(i32),
    User(i32),
}

struct Received {
    title: String,
    records: Vec<ChatRecord>,
    highlighted: Highlighted,
}

struct ChatlogWindow {
    key: LogKey,
    window: Window,
    evidence: Evidence,
    waiting: bool,
    received: Option<Received>,
    settle_at: Option<f64>,
    dirty: bool,
}

#[derive(Default)]
pub struct Chatlogs {
    shelf: Shelf<ChatlogWindow>,
}

impl ModuleDef<Client> for Chatlogs {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Chatlogs of rooms and users for moderators")
        .deps(&["game_moderation"])
        .layer(151)
        .packets(&["RoomChatlog", "UserChatlog"]);
}

impl Tool for ChatlogWindow {
    type Key = LogKey;

    fn key(&self) -> &LogKey {
        &self.key
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        if let Some(Received { title, records, highlighted }) = self.received.take() {
            self.window.root.set_caption(&title);
            self.evidence.show(&mut self.window, records, highlighted, look);
            self.dirty = true;
        }
        if self.evidence.prepare(&mut self.window, look) || std::mem::take(&mut self.dirty) {
            look.arrange(&mut self.window);
        }
    }
}

impl ChatlogWindow {
    fn new(key: LogKey, mut root: Node) -> Self {
        let evidence = Evidence::new(Evidence::take_templates(&mut root));
        Self { key, window: Window::new(root), evidence, waiting: true, received: None, settle_at: None, dirty: true }
    }

    fn follow_size(&mut self, now: f64) {
        if self.window.take_resize().is_some() {
            self.settle_at = Some(now + RESIZE_PAUSE);
        }
        if self.settle_at.take_if(|at| now >= *at).is_some() {
            self.evidence.remeasure();
        }
    }
}

impl Chatlogs {
    fn toggle(&mut self, ctx: &mut Ctx, key: LogKey, anchor: Option<Anchor>) -> bool {
        if self.shelf.close(&key) {
            return false;
        }
        let Some(root) = instantiate(ctx, VIEW) else { return false };
        self.shelf.show(ChatlogWindow::new(key, root), anchor, ctx.state.screen.size());
        true
    }

    fn receive(&mut self, key: LogKey, received: Received) {
        if let Some(log) = self.shelf.find_mut(&key).filter(|log| log.waiting) {
            log.waiting = false;
            log.received = Some(received);
        }
    }

    fn handle(&mut self, name: &str, r: &mut Reader) -> WireResult<()> {
        if name == "RoomChatlog" {
            let record = ChatRecord::parse(r)?;
            let title = format!("Room Chatlog: {}", record.context.room_name);
            let key = LogKey::Room(record.context.room_id);
            self.receive(key, Received { title, records: vec![record], highlighted: Highlighted::default() });
        } else {
            let log = UserChatlog::parse(r)?;
            let title = format!("User Chatlog: {}", log.user_name);
            let highlighted = Highlighted { first: Some(log.user_id), second: None };
            self.receive(LogKey::User(log.user_id), Received { title, records: log.rooms, highlighted });
        }
        Ok(())
    }

    fn click(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(click) = self.shelf.handle(&ctx.state.ui, event) else { return };
        if has(&click.path, CLOSE) {
            return self.shelf.remove(click.index);
        }
        let (Some(log), Some(boot)) = (self.shelf.get(click.index), ctx.state.boot.clone()) else { return };
        let caller = log.window.bounds();
        let Some(chosen) = log.evidence.click(&click.path, &boot.gamedata.variables) else { return };
        if evidence::perform(ctx, chosen, None, caller, Some(Anchor::right_of(caller))) == Outcome::Closed {
            self.shelf.remove(click.index);
        }
    }
}

impl Module<Client> for Chatlogs {
    fn packet(&mut self, _: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(error) = self.handle(name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Event::Moderation(ModerationEvent::Toggle { tool, anchor }) = event else { return self.click(ctx, event) };
        match *tool {
            ToolKind::RoomChatlog { room_id } if self.toggle(ctx, LogKey::Room(room_id), *anchor) => {
                ctx.post(&GetRoomChatlog(room_id));
            }
            ToolKind::UserChatlog { user_id } if self.toggle(ctx, LogKey::User(user_id), *anchor) => {
                ctx.post(&GetUserChatlog(user_id));
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        self.shelf.iter_mut().for_each(|log| log.follow_size(now));
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
    }
}
