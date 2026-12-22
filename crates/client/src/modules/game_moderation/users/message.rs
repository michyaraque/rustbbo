use proto::messages::{ModMessage, NO_TOPIC, Sanctioned};
use ui::window::Window;

use super::super::actions::{NO_MESSAGE, warn};
use super::super::event::{Anchor, Recipient};
use super::super::field::{Field, Typing};
use super::super::look::Look;
use crate::windows::menu::{Choice, Menu, MenuClick};
use super::super::shelf::{Shelf, Tool, instantiate};
use crate::host::{Ctx, Event, Frame};
use crate::windows::dropdown::populate;

const VIEW: &str = "send_msgs";
const MESSAGE: &str = "message_input";
const TEMPLATES: &str = "msgTemplatesSelect";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MessageClick {
    Close,
    Templates,
    Message,
    Send,
}

struct MessageWindow {
    recipient: Recipient,
    window: Window,
    message: Field,
    dirty: bool,
}

#[derive(Default)]
pub struct Messages {
    shelf: Shelf<MessageWindow>,
    menu: Menu,
    typing: Typing,
}

fn classify(path: &[String]) -> Option<MessageClick> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => MessageClick::Close,
            TEMPLATES => MessageClick::Templates,
            MESSAGE => MessageClick::Message,
            "send_message_but" => MessageClick::Send,
            _ => return None,
        })
    })
}

impl Tool for MessageWindow {
    type Key = String;

    fn key(&self) -> &String {
        &self.recipient.name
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

impl Messages {
    pub fn toggle(&mut self, ctx: &mut Ctx, recipient: &Recipient, anchor: Option<Anchor>) {
        if self.shelf.close(&recipient.name) {
            return;
        }
        let Some(mut root) = instantiate(ctx, VIEW) else { return };
        root.set_caption(&format!("Msg To: {}", recipient.name));
        let message = Field::with_placeholder(root.find(MESSAGE).map(|node| node.caption.clone()).unwrap_or_default());
        let mut window = Window::new(root);
        populate(&mut window, TEMPLATES, ctx.state.moderation.message_templates.clone(), -1);
        let tool = MessageWindow { recipient: recipient.clone(), window, message, dirty: true };
        self.shelf.show(tool, anchor, ctx.state.screen.size());
    }

    fn send(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(MessageWindow { recipient, message, .. }) = self.shelf.get(index) else { return };
        if message.is_missing() {
            return warn(ctx, NO_MESSAGE);
        }
        let Recipient { user_id, issue_id, .. } = *recipient;
        ctx.post(&ModMessage(Sanctioned { user_id, message: &message.text, topic_id: NO_TOPIC, issue_id }));
        self.shelf.remove(index);
    }

    fn choose(&mut self, ctx: &mut Ctx, choice: Choice) {
        let Some(tool) = self.shelf.iter_mut().find(|tool| tool.window.id() == choice.owner) else { return };
        if let Some(node) = tool.window.node_mut(choice.menu) {
            ui::dropmenu::select(node, choice.index);
        }
        if let Some(text) = ctx.state.moderation.message_templates.get(choice.index) {
            tool.message.set(text);
            self.typing.replace(ctx, &tool.window, MESSAGE, &tool.message);
        }
    }

    pub fn input(&mut self, ctx: &mut Ctx, event: &Event) {
        self.menu.track(event);
        let shelf = &mut self.shelf;
        let owner = |id, menu: &str| shelf.iter_mut().find(|tool| tool.window.id() == id)?.window.rect_of(menu);
        match self.menu.click(event, owner) {
            MenuClick::Chosen(choice) => return self.choose(ctx, choice),
            MenuClick::Dismissed => return,
            MenuClick::Elsewhere => {}
        }
        let Some(click) = self.shelf.handle(&ctx.state.ui, event) else { return };
        let Some(tool) = self.shelf.get_mut(click.index) else { return };
        match classify(&click.path) {
            Some(MessageClick::Close) => self.shelf.remove(click.index),
            Some(MessageClick::Templates) => self.menu.open(ctx, &tool.window, TEMPLATES),
            Some(MessageClick::Message) => self.typing.focus(ctx, &tool.window, MESSAGE, &mut tool.message),
            Some(MessageClick::Send) => self.send(ctx, click.index),
            None => {}
        }
    }

    pub fn sync(&mut self, ctx: &Ctx) {
        for tool in self.shelf.iter_mut() {
            self.typing.sync(ctx, &mut tool.window, MESSAGE, &mut tool.message);
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
        self.menu.draw(ctx, frame);
    }
}
