mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::UnitKind;
use ui::skin::State;
use ui::window::Window;

use super::event::{Anchor, ModerationEvent, ToolKind};
use super::look::{Look, caption, color_text, has};
use super::shelf::{Shelf, Tool, instantiate};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame};

pub const NAME: &str = "game_moderation_panel";
const VIEW: &str = "start_panel";
const LABEL: &str = "offence_name";
const HOVER: &str = "mouseover";
const ROOM_TOOL: &str = "room_tool_but";
const CHATLOG: &str = "chatlog_but";
const USER_INFO: &str = "userinfo_but";
const ISSUES: &str = "ticket_queue_but";
const CLOSE: &str = "header_button_close";
const BUTTONS: [&str; 4] = [ROOM_TOOL, CHATLOG, USER_INFO, ISSUES];
const DIMMED: u32 = 0x66_6666;
const LIT: u32 = 0;

struct StartPanel {
    window: Window,
    user_id: i32,
    room_id: i32,
    dirty: bool,
}

#[derive(Default)]
pub struct ModeratorPanel {
    shelf: Shelf<StartPanel>,
}

impl ModuleDef<Client> for ModeratorPanel {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Start panel of the moderation tools")
        .deps(&["game_moderation"])
        .later(&[super::users::NAME, super::rooms::NAME, super::visits::NAME, super::chatlog::NAME, super::issues::NAME])
        .layer(150);
}

impl Tool for StartPanel {
    type Key = ();

    fn key(&self) -> &() {
        &()
    }

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }

    fn prepare(&mut self, look: &mut Look) {
        if std::mem::take(&mut self.dirty) {
            look.arrange(&mut self.window);
        }
    }
}

impl StartPanel {
    fn light(&mut self, button: &str, color: u32) {
        if let Some(label) = self.window.node_at_mut(&[button, LABEL]) {
            color_text(label, color);
        }
    }

    fn select_user(&mut self, user_id: i32, name: &str) {
        self.user_id = user_id;
        self.window.enable(USER_INFO, true);
        self.light(USER_INFO, LIT);
        if let Some(button) = self.window.node_mut(USER_INFO) {
            caption(button, LABEL, &format!("User info: {name}"));
        }
        self.dirty = true;
    }

    fn enter_room(&mut self, room_id: i32, chatlogs: bool) {
        self.room_id = room_id;
        self.window.enable(ROOM_TOOL, true);
        self.light(ROOM_TOOL, LIT);
        if chatlogs {
            self.window.enable(CHATLOG, true);
            self.light(CHATLOG, LIT);
        }
    }

    fn leave_room(&mut self) {
        self.window.enable(ROOM_TOOL, false);
        self.window.enable(CHATLOG, false);
    }

    fn hover(&mut self, hovered: Option<&'static str>) {
        for name in BUTTONS {
            let Some(button) = self.window.node_mut(name) else { continue };
            let lit = hovered == Some(name) && button.state != State::Disabled;
            if let Some(mark) = button.find_mut(HOVER) {
                mark.visible = lit;
            }
        }
    }

    fn event_of(&self, button: &str) -> ModerationEvent {
        let room_id = self.room_id;
        let tool = match button {
            ROOM_TOOL => ToolKind::RoomInfo { room_id },
            CHATLOG => ToolKind::RoomChatlog { room_id },
            USER_INFO => ToolKind::UserInfo { user_id: self.user_id, issue_id: None },
            _ => return ModerationEvent::ShowIssues,
        };
        ModerationEvent::Toggle { tool, anchor: Some(Anchor::right_of(self.window.bounds())) }
    }
}

fn button_in(path: &[String]) -> Option<&'static str> {
    BUTTONS.into_iter().find(|name| has(path, name))
}

impl ModeratorPanel {
    fn open(&mut self, ctx: &mut Ctx) {
        if !self.shelf.is_empty() {
            return;
        }
        let Some(root) = instantiate(ctx, VIEW) else { return };
        let mut panel = StartPanel { window: Window::new(root), user_id: 0, room_id: 0, dirty: true };
        for name in [USER_INFO, ROOM_TOOL, CHATLOG] {
            panel.window.enable(name, false);
            panel.light(name, DIMMED);
        }
        panel.window.show(CLOSE, false);
        if !ctx.state.moderation.permissions.issues {
            panel.window.enable(ISSUES, false);
        }
        self.shelf.put(panel);
    }
}

impl Module<Client> for ModeratorPanel {
    fn load(&mut self, ctx: &mut Ctx) {
        self.open(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Moderation(ModerationEvent::Ready) = event {
            return self.open(ctx);
        }
        let clicked = self.shelf.handle(&ctx.state.ui, event);
        let Some(panel) = self.shelf.get_mut(0) else { return };
        match *event {
            Event::Selected(Some(Target::Unit(index))) => {
                if let Some(unit) = ctx.state.units.get(index).filter(|unit| unit.info.kind == UnitKind::User) {
                    panel.select_user(unit.info.web_id, &unit.info.name);
                }
            }
            Event::RoomEntered { room_id } => panel.enter_room(room_id, ctx.state.moderation.permissions.chatlogs),
            Event::RoomLeft => panel.leave_room(),
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let path = panel.window.accepts(&ctx.state.ui, x, y).then(|| panel.window.hit(x, y)).flatten();
                panel.hover(path.as_deref().and_then(button_in));
            }
            _ => {
                if let Some(button) = clicked.and_then(|click| button_in(&click.path)) {
                    ctx.emit(Event::Moderation(panel.event_of(button)));
                }
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    fn panel() -> StartPanel {
        let button = |name: &str| Node {
            name: name.into(),
            children: vec![
                Node { name: HOVER.into(), visible: false, ..Node::default() },
                Node { kind: "label".into(), name: LABEL.into(), ..Node::default() },
            ],
            ..Node::default()
        };
        let root = Node { children: BUTTONS.map(button).into(), ..Node::default() };
        StartPanel { window: Window::new(root), user_id: 0, room_id: 0, dirty: false }
    }

    fn enabled(panel: &StartPanel, name: &str) -> bool {
        panel.window.root.find(name).is_some_and(|node| node.state != State::Disabled)
    }

    #[test]
    fn the_room_buttons_follow_the_room_and_the_permissions() {
        let mut panel = panel();
        panel.leave_room();
        panel.enter_room(8, false);
        assert!(enabled(&panel, ROOM_TOOL) && !enabled(&panel, CHATLOG));
        panel.enter_room(8, true);
        assert!(enabled(&panel, CHATLOG));
        let ModerationEvent::Toggle { tool, .. } = panel.event_of(CHATLOG) else { panic!("the chatlog is a tool") };
        assert_eq!(tool, ToolKind::RoomChatlog { room_id: 8 });
        panel.leave_room();
        assert!(!enabled(&panel, ROOM_TOOL) && !enabled(&panel, CHATLOG));
    }

    #[test]
    fn only_enabled_buttons_light_up_under_the_pointer() {
        let mut panel = panel();
        let lit = |panel: &StartPanel, name: &str| panel.window.node_at(&[name, HOVER]).is_some_and(|mark| mark.visible);
        panel.window.enable(ROOM_TOOL, false);
        panel.hover(Some(ROOM_TOOL));
        assert!(!lit(&panel, ROOM_TOOL));
        panel.hover(Some(ISSUES));
        assert!(lit(&panel, ISSUES));
        panel.hover(None);
        assert!(!lit(&panel, ISSUES));
    }

    #[test]
    fn the_chosen_user_is_named_on_its_button() {
        let mut panel = panel();
        panel.select_user(4, "Alma");
        assert_eq!(panel.window.node_at(&[USER_INFO, LABEL]).map(|label| label.caption.as_str()), Some("User info: Alma"));
        assert_eq!(panel.event_of(ISSUES), ModerationEvent::ShowIssues);
    }
}
