mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ChangeQueue, Membership, QueueTarget, RoomQueueStatus};
use proto::wire::Reader;
use ui::window::Window;

use crate::content::localization::Params;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::panel::{Drag, clicked, has, is_close};
use crate::windows::{WindowPainter, autosize};

const VIEW: &str = "room_queue";
const INFO: &str = "info_text";
const CANCEL: &str = "cancel_button";
const CHANGE: &str = "change_button";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Waiting {
    target: QueueTarget,
    position: i32,
    club: bool,
}

impl Waiting {
    fn of(status: &RoomQueueStatus, membership: Membership) -> Option<Self> {
        let known = |target: QueueTarget| matches!(target, QueueTarget::Visitor | QueueTarget::Spectator);
        let active = status.active().filter(|set| known(set.target))?;
        let last = status.sets.iter().rfind(|set| known(set.target))?;
        Some(Self { target: active.target, position: active.place(membership).position, club: last.place(membership).club })
    }

    fn key(self) -> &'static str {
        match (self.target, self.club) {
            (QueueTarget::Spectator, true) => "room.queue.spectator.position.hc",
            (QueueTarget::Spectator, false) => "room.queue.spectator.position",
            (_, true) => "room.queue.position.hc",
            (_, false) => "room.queue.position",
        }
    }
}

#[derive(Default)]
pub struct RoomQueues {
    session: Option<i32>,
    window: Option<Window>,
    target: Option<QueueTarget>,
    drag: Drag,
}

impl ModuleDef<Client> for RoomQueues {
    const MANIFEST: Manifest = Manifest::new("game_room_queue")
        .views(views::VIEWS)
        .describe("Position in the queue of a full room")
        .deps(&["game_room"])
        .autoload(40)
        .layer(113)
        .packets(&["RoomQueueStatus", "YouAreNotSpectator"]);
}

impl RoomQueues {
    fn show(&mut self, ctx: &mut Ctx, status: &RoomQueueStatus) {
        if self.session != Some(status.flat_id) {
            return;
        }
        let membership = if ctx.state.club.purse.days > 0 { Membership::Club } else { Membership::None };
        let Some(waiting) = Waiting::of(status, membership) else { return };
        if self.window.is_none() {
            self.window = ctx.state.instantiate(VIEW).map(Window::new);
        }
        let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.as_ref()) else { return };
        let text = boot.gamedata.texts.get(waiting.key()).unwrap_or_default();
        self.target = Some(waiting.target);
        window.caption(INFO, text.fill_param("position", &waiting.position.to_string()));
        autosize(window, &boot.content.ui, &mut ctx.state.text);
    }

    fn close(&mut self) {
        self.window = None;
        self.drag.release();
    }
}

impl Module<Client> for RoomQueues {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "YouAreNotSpectator" {
            if r.int().is_ok_and(|flat_id| self.session == Some(flat_id)) {
                self.close();
            }
            return;
        }
        match RoomQueueStatus::parse(r) {
            Ok(status) => self.show(ctx, &status),
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomSessionStarted { room_id } => {
                self.session = Some(room_id);
                self.close();
            }
            Event::RoomEntered { room_id } => {
                let same = self.session.replace(room_id) == Some(room_id);
                if !(same && ctx.state.spectator.is_watching()) {
                    self.close();
                }
            }
            Event::RoomLeft => {
                self.session = None;
                self.close();
            }
            Event::Release { .. } => self.drag.release(),
            Event::Press { x, y } => {
                if let Some(window) = self.window.as_ref() {
                    self.drag.press(window, &ctx.state.ui, x as i32, y as i32);
                }
            }
            Event::Hover { x, y } => {
                if let Some(window) = self.window.as_mut() {
                    self.drag.hover(window, x as i32, y as i32);
                }
            }
            Event::Click { x, y } => {
                let path = self.window.as_ref().and_then(|window| clicked(window, &ctx.state.ui, x as i32, y as i32));
                let Some(path) = path else { return };
                if is_close(&path) || has(&path, CANCEL) {
                    ctx.send("Quit", |_| {});
                    self.close();
                } else if has(&path, CHANGE) {
                    ctx.post(&ChangeQueue(self.target.map_or(QueueTarget::Visitor, QueueTarget::other)));
                    self.close();
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{RoomQueue, RoomQueueSet};

    use super::*;

    fn set(target: QueueTarget, queues: &[(&str, i32)]) -> RoomQueueSet {
        let queues = queues.iter().map(|&(kind, size)| RoomQueue { kind: kind.into(), size }).collect();
        RoomQueueSet { name: "queue".into(), target, queues }
    }

    #[test]
    fn the_active_queue_gives_the_position_and_the_text() {
        let status = RoomQueueStatus { flat_id: 1, sets: vec![set(QueueTarget::Visitor, &[("d", 6), ("c", 1)])] };
        let member = Waiting::of(&status, Membership::Club).unwrap();
        assert_eq!((member.position, member.key()), (2, "room.queue.position.hc"));
        let visitor = Waiting::of(&status, Membership::None).unwrap();
        assert_eq!((visitor.position, visitor.key()), (7, "room.queue.position"));
    }

    #[test]
    fn spectators_wait_with_their_own_text_and_unknown_queues_are_ignored() {
        let watching = RoomQueueStatus { flat_id: 1, sets: vec![set(QueueTarget::Spectator, &[("d", 0)])] };
        assert_eq!(Waiting::of(&watching, Membership::None).map(Waiting::key), Some("room.queue.spectator.position"));
        let unknown = RoomQueueStatus { flat_id: 1, sets: vec![set(QueueTarget::Other(9), &[("d", 0)])] };
        assert_eq!(Waiting::of(&unknown, Membership::None), None);
    }

    #[test]
    fn only_the_queue_of_the_current_session_is_shown() {
        let mut queues = RoomQueues { session: Some(4), ..RoomQueues::default() };
        let mut engine = crate::engine::Engine::new(crate::host::Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_room_queue" };
        queues.event(&mut ctx, &Event::RoomEntered { room_id: 4 });
        assert_eq!(queues.session, Some(4));
        queues.event(&mut ctx, &Event::RoomLeft);
        assert_eq!(queues.session, None);
    }
}
