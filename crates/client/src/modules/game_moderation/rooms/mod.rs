mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetModeratorRoomInfo, ModerateRoom, ModeratorAction, ModeratorRoomInfo, RoomAction};
use proto::wire::Reader;

use self::view::{Checks, MESSAGE, RoomClick, RoomWindow, TEMPLATES};
use super::actions::{NO_MESSAGE, StaffPage, go_to_room, open_staff_page, warn};
use super::event::{Anchor, ModerationEvent, ToolKind};
use super::field::Typing;
use crate::windows::menu::{Choice, Menu, MenuClick};
use super::shelf::{Shelf, Tool, instantiate};
use crate::host::{Client, Ctx, Event, Frame, State};

pub const NAME: &str = "game_moderation_rooms";
const VIEW: &str = "roomtool_frame";

#[derive(Default)]
pub struct RoomTools {
    shelf: Shelf<RoomWindow>,
    menu: Menu,
    typing: Typing,
}

impl ModuleDef<Client> for RoomTools {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Room tool of the moderators: details, messages, kicks, locks and renames")
        .deps(&["game_moderation"])
        .layer(151)
        .packets(&["ModeratorRoomInfo"]);
}

fn action(caution: bool, kick: bool) -> RoomAction {
    match (caution, kick) {
        (true, true) => RoomAction::Kick,
        (false, true) => RoomAction::MessageAndSoftKick,
        (true, false) => RoomAction::Alert,
        (false, false) => RoomAction::Message,
    }
}

fn may_send(state: &State, room_id: i32) -> bool {
    state.moderation.permissions.room_alert && state.room.as_ref().is_some_and(|room| room.room_id == room_id)
}

impl RoomTools {
    fn toggle(&mut self, ctx: &mut Ctx, room_id: i32, anchor: Option<Anchor>) {
        if self.shelf.close(&room_id) {
            return;
        }
        let Some(root) = instantiate(ctx, VIEW) else { return };
        ctx.post(&GetModeratorRoomInfo(room_id));
        self.shelf.show(RoomWindow::new(room_id, root), anchor, ctx.state.screen.size());
    }

    fn refresh_senders(&mut self, state: &State) {
        for tool in self.shelf.iter_mut() {
            tool.allow_sending(may_send(state, *tool.key()));
        }
    }

    fn send(&mut self, ctx: &mut Ctx, index: usize, caution: bool) {
        let Some(tool) = self.shelf.get(index) else { return };
        if tool.message.is_missing() {
            return warn(ctx, NO_MESSAGE);
        }
        let Checks { kick, lock, rename } = tool.checks();
        ctx.post(&ModeratorAction { action: action(caution, kick), message: &tool.message.text });
        if kick || lock || rename {
            ctx.post(&ModerateRoom { room_id: *tool.key(), lock, rename, kick });
        }
        self.shelf.remove(index);
    }

    fn act(&mut self, ctx: &mut Ctx, index: usize, click: RoomClick) {
        let Some(tool) = self.shelf.get_mut(index) else { return };
        let room_id = *tool.key();
        let anchor = Some(Anchor::right_of(tool.window().bounds()));
        match click {
            RoomClick::Close => self.shelf.remove(index),
            RoomClick::Owner => {
                if let Some(user_id) = tool.owner_id() {
                    let tool = ToolKind::UserInfo { user_id, issue_id: None };
                    ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool, anchor }));
                }
            }
            RoomClick::Enter => go_to_room(ctx, room_id),
            RoomClick::Chatlog => {
                ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool: ToolKind::RoomChatlog { room_id }, anchor }));
            }
            RoomClick::StaffPage => open_staff_page(ctx, StaffPage::Room, &room_id.to_string()),
            RoomClick::Check(name) => tool.toggle_check(name),
            RoomClick::Message => self.typing.focus(ctx, &tool.window, MESSAGE, &mut tool.message),
            RoomClick::Templates => self.menu.open(ctx, &tool.window, TEMPLATES),
            RoomClick::SendCaution => self.send(ctx, index, true),
            RoomClick::SendMessage => self.send(ctx, index, false),
        }
    }

    fn choose(&mut self, ctx: &mut Ctx, choice: Choice) {
        let Some(tool) = self.shelf.iter_mut().find(|tool| tool.window.id() == choice.owner) else { return };
        if let Some(node) = tool.window.node_mut(choice.menu) {
            ui::dropmenu::select(node, choice.index);
        }
        if let Some(text) = ctx.state.moderation.room_message_templates.get(choice.index) {
            tool.message.set(text);
            self.typing.replace(ctx, &tool.window, MESSAGE, &tool.message);
        }
    }

    fn input(&mut self, ctx: &mut Ctx, event: &Event) {
        self.menu.track(event);
        let shelf = &mut self.shelf;
        let owner = |id, menu: &str| shelf.iter_mut().find(|tool| tool.window.id() == id)?.window.rect_of(menu);
        match self.menu.click(event, owner) {
            MenuClick::Chosen(choice) => return self.choose(ctx, choice),
            MenuClick::Dismissed => return,
            MenuClick::Elsewhere => {}
        }
        let Some(click) = self.shelf.handle(&ctx.state.ui, event) else { return };
        if let Some(action) = self.shelf.get(click.index).and_then(|tool| tool.click(&click.path)) {
            self.act(ctx, click.index, action);
        }
    }
}

impl Module<Client> for RoomTools {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match ModeratorRoomInfo::parse(r) {
            Ok(info) => {
                if let Some(tool) = self.shelf.find_mut(&info.room_id) {
                    tool.receive(info, &ctx.state.moderation);
                    self.refresh_senders(ctx.state);
                }
            }
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Moderation(ModerationEvent::Toggle { tool: ToolKind::RoomInfo { room_id }, anchor }) => {
                self.toggle(ctx, room_id, anchor)
            }
            Event::RoomEntered { .. } | Event::RoomLeft => self.refresh_senders(ctx.state),
            _ => self.input(ctx, event),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        for tool in self.shelf.iter_mut() {
            self.typing.sync(ctx, &mut tool.window, MESSAGE, &mut tool.message);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
        self.menu.draw(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kicking_changes_what_a_caution_and_a_message_do() {
        assert_eq!((action(true, false), action(false, false)), (RoomAction::Alert, RoomAction::Message));
        assert_eq!((action(true, true), action(false, true)), (RoomAction::Kick, RoomAction::MessageAndSoftKick));
    }
}
