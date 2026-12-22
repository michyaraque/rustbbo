use assets::gamedata::Variables;
use proto::messages::{
    BanScope, CfhSanction, DefaultSanction, ModAlert, ModBan, ModKick, ModMessage, ModMute, ModToolSanction, ModTradingLock,
    ModeratorPermissions, SanctionSubject, Sanctioned,
};
use ui::window::Window;

use super::super::actions::warn;
use super::super::event::{Anchor, Recipient};
use super::super::field::{Field, Typing};
use super::super::look::{Look, caption};
use crate::windows::menu::{Choice, Menu, MenuClick};
use super::super::sanction::{TOPICS, chosen_topic, describe, list_topics};
use super::super::shelf::{Shelf, Tool, instantiate};
use crate::host::{Ctx, Event, Frame};
use crate::windows::dropdown::populate;

const VIEW: &str = "modact_summary";
const MESSAGE: &str = "message_input";
const KINDS: &str = "sanction_type";
const DEFAULT_BUTTON: &str = "default_sanction_button";
const DEFAULT_LABEL: &str = "default_sanction_label";
const TOPIC_ACTIONS: &str = "cfh.topic_id.to.sanction_type_id";
const NO_PERMISSION: &str = "You have insufficient permissions.";
const NO_TOPIC_CHOSEN: &str = "Please select a topic.";
const MINUTES_IN_HOUR: i32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sanction {
    Alert,
    Mute,
    Ban { kind: i32, scope: BanScope },
    Kick,
    TradingLock { hours: i32 },
    Message,
}

struct ActionType {
    id: i32,
    name: &'static str,
    sanction: Sanction,
}

const fn ban(id: i32, name: &'static str, kind: i32, scope: BanScope) -> ActionType {
    ActionType { id, name, sanction: Sanction::Ban { kind, scope } }
}

const ACTIONS: [ActionType; 12] = [
    ActionType { id: 1, name: "Alert", sanction: Sanction::Alert },
    ActionType { id: 2, name: "Mute 1h", sanction: Sanction::Mute },
    ban(3, "Ban 18h", 3, BanScope::Account),
    ban(4, "Ban 7 days", 4, BanScope::Account),
    ban(5, "Ban 30 days (step 1)", 5, BanScope::Account),
    ban(7, "Ban 30 days (step 2)", 7, BanScope::Account),
    ban(6, "Ban 100 years", 6, BanScope::Account),
    ban(106, "Ban avatar-only 100 years", 6, BanScope::AvatarOnly),
    ActionType { id: 101, name: "Kick", sanction: Sanction::Kick },
    ActionType { id: 102, name: "Lock trade 1 week", sanction: Sanction::TradingLock { hours: 168 } },
    ActionType { id: 104, name: "Lock trade permanent", sanction: Sanction::TradingLock { hours: 876_000 } },
    ActionType { id: 105, name: "Message", sanction: Sanction::Message },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionClick {
    Close,
    Topics,
    Kinds,
    Message,
    Default,
    Custom,
}

struct ActionWindow {
    recipient: Recipient,
    window: Window,
    message: Field,
    dirty: bool,
}

#[derive(Default)]
pub struct Actions {
    shelf: Shelf<ActionWindow>,
    menu: Menu,
    typing: Typing,
}

fn classify(path: &[String]) -> Option<ActionClick> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => ActionClick::Close,
            TOPICS => ActionClick::Topics,
            KINDS => ActionClick::Kinds,
            MESSAGE => ActionClick::Message,
            DEFAULT_BUTTON => ActionClick::Default,
            "custom_sanction_button" => ActionClick::Custom,
            _ => return None,
        })
    })
}

fn suggested(variables: &Variables, topic: i32) -> Option<usize> {
    let table = variables.get(TOPIC_ACTIONS)?;
    let action_of = |wanted: i32| {
        let mut pairs = table.split(',').filter_map(|pair| {
            let (topic, action) = pair.split_once('=')?;
            Some((topic.trim().parse::<i32>().ok()?, action.trim().parse::<i32>().ok()?))
        });
        pairs.find(|(topic, _)| *topic == wanted).map(|(_, action)| action).filter(|action| *action != 0)
    };
    let action = action_of(topic).or_else(|| action_of(0))?;
    ACTIONS.iter().position(|known| known.id == action)
}

fn refusal(sanction: Sanction, allowed: ModeratorPermissions, message: &str) -> Option<&'static str> {
    match sanction {
        Sanction::Alert if !allowed.alert => Some(NO_PERMISSION),
        Sanction::Ban { .. } if !allowed.ban => Some(NO_PERMISSION),
        Sanction::Kick if !allowed.kick => Some(NO_PERMISSION),
        Sanction::Message if message.is_empty() => Some("Please write a message to user."),
        _ => None,
    }
}

fn apply(ctx: &mut Ctx, sanction: Sanction, user: Sanctioned) {
    match sanction {
        Sanction::Alert => ctx.post(&ModAlert(user)),
        Sanction::Mute => ctx.post(&ModMute(user)),
        Sanction::Ban { kind, scope } => ctx.post(&ModBan { sanctioned: user, sanction_type: kind, scope }),
        Sanction::Kick => ctx.post(&ModKick(user)),
        Sanction::TradingLock { hours } => ctx.post(&ModTradingLock { sanctioned: user, minutes: hours * MINUTES_IN_HOUR }),
        Sanction::Message => ctx.post(&ModMessage(user)),
    }
}

fn log_action(ctx: &mut Ctx, action: &'static str, kind: &'static str) {
    ctx.send("EventLog", |w| {
        w.str("Moderation").str(kind).str(action).str("").int(0);
    });
}

impl Tool for ActionWindow {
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

impl ActionWindow {
    fn suggest(&mut self, action: Option<usize>) {
        let Some(menu) = self.window.node_mut(KINDS) else { return };
        match action {
            Some(index) => {
                ui::dropmenu::select(menu, index);
            }
            None => {
                let kinds = std::mem::take(&mut menu.items);
                ui::dropmenu::populate(menu, kinds);
            }
        }
    }

    fn chosen_action(&self) -> Option<&'static ActionType> {
        ACTIONS.get(self.window.root.find(KINDS).and_then(ui::dropmenu::selection)?)
    }
}

impl Actions {
    pub fn toggle(&mut self, ctx: &mut Ctx, recipient: &Recipient, anchor: Option<Anchor>) {
        if self.shelf.close(&recipient.name) {
            return;
        }
        let Some(mut root) = instantiate(ctx, VIEW) else { return };
        root.set_caption(&format!("Mod action on: {}", recipient.name));
        let mut window = Window::new(root);
        window.enable(DEFAULT_BUTTON, false);
        list_topics(&mut window, ctx.state, None);
        populate(&mut window, KINDS, ACTIONS.iter().map(|action| action.name.to_owned()).collect(), -1);
        let tool = ActionWindow { recipient: recipient.clone(), window, message: Field::default(), dirty: true };
        self.shelf.show(tool, anchor, ctx.state.screen.size());
    }

    pub fn show_default(&mut self, sanction: &CfhSanction) {
        for tool in self.shelf.iter_mut().filter(|tool| tool.recipient.user_id == sanction.account_id) {
            caption(&mut tool.window.root, DEFAULT_LABEL, &describe(sanction));
            tool.window.enable(DEFAULT_BUTTON, true);
            tool.dirty = true;
        }
    }

    fn sanction_by_default(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(tool) = self.shelf.get(index) else { return };
        let Some(topic_id) = chosen_topic(&tool.window, &ctx.state.moderation.topics) else { return warn(ctx, NO_TOPIC_CHOSEN) };
        log_action(ctx, "action.default", "");
        let Recipient { user_id, issue_id, .. } = tool.recipient;
        ctx.post(&DefaultSanction { user_id, topic_id, message: &tool.message.text, issue_id });
        self.shelf.remove(index);
    }

    fn sanction(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(tool) = self.shelf.get(index) else { return };
        let Some(topic_id) = chosen_topic(&tool.window, &ctx.state.moderation.topics) else { return warn(ctx, NO_TOPIC_CHOSEN) };
        let Some(action) = tool.chosen_action() else { return warn(ctx, "Please select a sanction.") };
        let message = tool.message.text.as_str();
        if let Some(refused) = refusal(action.sanction, ctx.state.moderation.permissions, message) {
            return warn(ctx, refused);
        }
        let Recipient { user_id, issue_id, .. } = tool.recipient;
        apply(ctx, action.sanction, Sanctioned { user_id, message, topic_id, issue_id });
        log_action(ctx, "action.custom", "unknown");
        self.shelf.remove(index);
    }

    fn choose(&mut self, ctx: &mut Ctx, choice: Choice) {
        let Some(tool) = self.shelf.iter_mut().find(|tool| tool.window.id() == choice.owner) else { return };
        if let Some(node) = tool.window.node_mut(choice.menu) {
            ui::dropmenu::select(node, choice.index);
        }
        if choice.menu != TOPICS {
            return;
        }
        let topic_id = chosen_topic(&tool.window, &ctx.state.moderation.topics).unwrap_or(0);
        let action = ctx.state.boot.as_ref().and_then(|boot| suggested(&boot.gamedata.variables, topic_id));
        tool.suggest(action);
        ctx.post(&ModToolSanction { subject: SanctionSubject::Account(tool.recipient.user_id), topic_id });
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
            Some(ActionClick::Close) => self.shelf.remove(click.index),
            Some(ActionClick::Topics) => self.menu.open(ctx, &tool.window, TOPICS),
            Some(ActionClick::Kinds) => self.menu.open(ctx, &tool.window, KINDS),
            Some(ActionClick::Message) => self.typing.focus(ctx, &tool.window, MESSAGE, &mut tool.message),
            Some(ActionClick::Default) => self.sanction_by_default(ctx, click.index),
            Some(ActionClick::Custom) => self.sanction(ctx, click.index),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_suggest_their_action_or_the_one_of_every_other_topic() {
        let mut variables = Variables::default();
        let name = |variables: &Variables, topic| suggested(variables, topic).map(|index| ACTIONS[index].name);
        assert_eq!(name(&variables, 3), None);
        variables.extend("cfh.topic_id.to.sanction_type_id=0=1,3=6,13=106,7=0,broken");
        assert_eq!(name(&variables, 3), Some("Ban 100 years"));
        assert_eq!(name(&variables, 13), Some("Ban avatar-only 100 years"));
        assert_eq!((name(&variables, 99), name(&variables, 7)), (Some("Alert"), Some("Alert")));
    }

    #[test]
    fn sanctions_need_their_permission_and_messages_a_text() {
        let nothing = ModeratorPermissions::default();
        let everything = ModeratorPermissions { alert: true, kick: true, ban: true, ..nothing };
        let lock = Sanction::Ban { kind: 3, scope: BanScope::Account };
        assert_eq!((refusal(lock, nothing, ""), refusal(lock, everything, "")), (Some(NO_PERMISSION), None));
        assert_eq!((refusal(Sanction::Mute, nothing, ""), refusal(Sanction::Kick, nothing, "")), (None, Some(NO_PERMISSION)));
        assert!(refusal(Sanction::Message, everything, "").is_some() && refusal(Sanction::Message, nothing, "hi").is_none());
    }
}
