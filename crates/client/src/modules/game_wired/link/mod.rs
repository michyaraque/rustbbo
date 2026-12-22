mod connections;
mod networks;
mod pane;
mod prompt;
mod state;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{NO_LINK_NETWORK, WiredLinkConfiguration, WiredLinkConnections, WiredLinkInvalidated, WiredLinkOperationResult};
use proto::wire::Reader;

use self::connections::{ConnectionsClick, ConnectionsWindow};
use self::networks::{NetworksClick, NetworksWindow};
use self::prompt::{Answer, Prompt, Question};
use self::state::{INVALID_NAME, LinkState, NETWORK_ALREADY_LINKED, Operation, Target, valid_name};
use crate::host::{Client, Ctx, Event, Focus, Frame};

const NAME: &str = "game_wired_link";
const NEW_NAME: &str = "new_network_name";
const RENAME: &str = "rename_network_name";

#[derive(Default)]
pub struct WiredLink {
    state: LinkState,
    networks: Option<NetworksWindow>,
    connections: Option<ConnectionsWindow>,
    prompt: Option<Prompt>,
}

impl ModuleDef<Client> for WiredLink {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Networks that link wired furni across the player's rooms")
        .deps(&["game_wired", "game_furni"])
        .autoload(49)
        .layer(151)
        .packets(&[
            "WiredLinkOpen",
            "WiredLinkConfiguration",
            "WiredLinkOperationResult",
            "WiredLinkConnections",
            "WiredLinkConfigurationInvalidated",
        ]);
}

fn room_id(ctx: &Ctx) -> Option<i32> {
    ctx.state.room.as_ref().map(|r| r.room_id)
}

fn owns(ctx: &Ctx, target: Target) -> bool {
    room_id(ctx) == Some(target.room_id)
        && ctx.state.furni.floor.get(&target.furni_id).is_some_and(|f| ctx.state.me.as_ref().is_some_and(|m| m.id == f.object.owner_id))
}

fn now(ctx: &Ctx) -> f64 {
    ctx.time() * 1000.0
}

impl WiredLink {
    fn matches(&self, ctx: &Ctx, room_id: i32, furni_id: i32) -> bool {
        let target = Target { room_id, furni_id };
        self.state.target() == Some(target) && owns(ctx, target)
    }

    fn editable(&mut self, ctx: &mut Ctx) -> Option<i32> {
        let target = self.state.target().filter(|t| owns(ctx, *t));
        if target.is_none() {
            self.invalidate(ctx);
        }
        target.map(|t| t.furni_id)
    }

    fn invalidate(&mut self, ctx: &mut Ctx) {
        self.state = LinkState::default();
        self.hide(ctx);
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        self.prompt = None;
        self.hide_connections(ctx);
        if let Some(networks) = self.networks.as_mut() {
            networks.pane.hide();
        }
        release_focus(ctx, NEW_NAME);
    }

    fn hide_connections(&mut self, ctx: &mut Ctx) {
        self.close_prompt(Question::DeleteNetwork);
        if let Some(connections) = self.connections.as_mut() {
            connections.hide();
        }
        release_focus(ctx, RENAME);
    }

    fn close_prompt(&mut self, question: Question) {
        self.prompt.take_if(|p| p.question == question);
    }

    fn configure(&mut self, ctx: &mut Ctx, configuration: WiredLinkConfiguration) {
        if !owns(ctx, Target { room_id: configuration.room_id, furni_id: configuration.furni_id }) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.state.configure(configuration);
        self.close_prompt(Question::ReceiveLocalInfo);
        self.hide_connections(ctx);
        release_focus(ctx, NEW_NAME);
        let texts = &boot.gamedata.texts;
        let networks = self.networks.get_or_insert_with(|| NetworksWindow::new(&boot.content.ui, texts));
        networks.configure(texts, &self.state, now(ctx));
    }

    fn finished(&mut self, ctx: &mut Ctx, result: &WiredLinkOperationResult) {
        let operation = Operation::from_code(result.operation);
        if result.result_code != 0 {
            return self.failed(ctx, result.result_code, operation);
        }
        self.state.succeed(result);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = &boot.gamedata.texts;
        if self.connections.as_ref().is_some_and(|c| c.network() == result.removed_network) {
            self.hide_connections(ctx);
        }
        if let Some(connections) = self.connections.as_mut()
            && let Some(network) = result.networks.iter().find(|n| n.id == connections.network())
        {
            match operation {
                Some(Operation::Rename) => connections.renamed(texts, &network.name),
                _ => connections.update_name(texts, &network.name),
            }
            retype(ctx, RENAME, &connections.pane.name);
        }
        let Some(networks) = self.networks.as_mut() else { return };
        networks.update_rows(texts, &self.state, &result.removed_network, &result.networks, now(ctx));
        if operation == Some(Operation::Create) && result.networks.iter().any(|n| n.name == networks.pane.name) {
            networks.pane.name.clear();
            retype(ctx, NEW_NAME, "");
        }
        if operation == Some(Operation::Save) {
            networks.sync_receive(&self.state);
        }
        networks.sync_selected(texts, &self.state);
        networks.set_status("");
    }

    fn failed(&mut self, ctx: &Ctx, code: i32, operation: Option<Operation>) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let text = boot.gamedata.texts.get(&format!("wiredlink.error.{code}")).unwrap_or_default();
        if operation == Some(Operation::Save)
            && let Some(networks) = self.networks.as_mut()
        {
            networks.sync_receive(&self.state);
        }
        let in_connections = match operation {
            Some(Operation::Connections | Operation::Delete) => true,
            Some(Operation::Rename) => self.connections.as_ref().is_some_and(|c| c.network() != NO_LINK_NETWORK),
            _ => false,
        };
        if in_connections {
            if let Some(connections) = self.connections.as_mut() {
                connections.show_error(&text);
            }
        } else if let Some(networks) = self.networks.as_mut() {
            networks.set_status(&text);
        }
    }

    fn network_deleted(&mut self, ctx: &mut Ctx, invalidated: &WiredLinkInvalidated) {
        self.state.invalidate_network(invalidated);
        if self.connections.as_ref().is_some_and(|c| c.network() == invalidated.deleted_network) {
            self.hide_connections(ctx);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = &boot.gamedata.texts;
        if let Some(networks) = self.networks.as_mut() {
            networks.update_rows(texts, &self.state, &invalidated.deleted_network, &[], now(ctx));
            networks.sync_selected(texts, &self.state);
            networks.set_status(&texts.get("wiredlink.deleted").unwrap_or_default());
        }
    }

    fn connections_received(&mut self, ctx: &Ctx, received: WiredLinkConnections) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        if !self.state.accept_connections(&received) {
            return;
        }
        if let Some(networks) = self.networks.as_mut() {
            networks.set_status("");
        }
        if let Some(connections) = self.connections.as_mut().filter(|c| c.network() == received.network) {
            connections.show_connections(&boot.gamedata.texts, received.connections, now(ctx));
        }
    }

    fn save(&mut self, ctx: &mut Ctx, network: &str, receive_local: bool) {
        let Some(furni_id) = self.editable(ctx) else { return };
        if !self.state.save(network, receive_local) {
            return self.failed(ctx, NETWORK_ALREADY_LINKED, Some(Operation::Save));
        }
        ctx.send("WiredLinkSaveConfiguration", |w| {
            w.int(furni_id).str(network).bool(receive_local);
        });
    }

    fn toggle_receive(&mut self, ctx: &mut Ctx) {
        let Some(networks) = self.networks.as_mut() else { return };
        let receive_local = networks.toggle_receive();
        if receive_local == self.state.receive_local() {
            return;
        }
        let saved = self.state.saved().to_owned();
        self.save(ctx, &saved, receive_local);
        let unlinked = self.state.target().is_some() && self.state.saved() == NO_LINK_NETWORK;
        if receive_local && unlinked && self.prompt.is_none() {
            self.ask(ctx, Question::ReceiveLocalInfo);
        }
    }

    fn ask(&mut self, ctx: &mut Ctx, question: Question) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.prompt = Some(Prompt::new(&boot, &mut ctx.state.text, question));
    }

    fn create(&mut self, ctx: &mut Ctx) {
        let Some(name) = self.networks.as_ref().map(|n| n.pane.name.clone()) else { return };
        if !valid_name(&name) {
            return self.failed(ctx, INVALID_NAME, Some(Operation::Create));
        }
        let Some(furni_id) = self.editable(ctx) else { return };
        ctx.send("WiredLinkCreateNetwork", |w| {
            w.int(furni_id).str(&name);
        });
    }

    fn rename(&mut self, ctx: &mut Ctx) {
        let Some((network, name)) = self.connections.as_ref().map(|c| (c.network().to_owned(), c.pane.name.clone())) else { return };
        if self.state.network(&network).is_none() {
            return;
        }
        if !valid_name(&name) {
            return self.failed(ctx, INVALID_NAME, Some(Operation::Rename));
        }
        let Some(furni_id) = self.editable(ctx) else { return };
        ctx.send("WiredLinkRenameNetwork", |w| {
            w.int(furni_id).str(&network).str(&name);
        });
    }

    fn delete(&mut self, ctx: &mut Ctx) {
        let Some(network) = self.connections.as_ref().map(|c| c.network().to_owned()) else { return };
        if self.state.network(&network).is_none() {
            return;
        }
        let Some(furni_id) = self.editable(ctx) else { return };
        ctx.send("WiredLinkDeleteNetwork", |w| {
            w.int(furni_id).str(&network);
        });
    }

    fn manage(&mut self, ctx: &mut Ctx, network: &str) {
        let Some(name) = self.state.network(network).map(|n| n.name.clone()) else { return };
        let Some(furni_id) = self.editable(ctx) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.state.request_connections(network);
        self.close_prompt(Question::DeleteNetwork);
        release_focus(ctx, RENAME);
        let texts = &boot.gamedata.texts;
        let connections = self.connections.get_or_insert_with(|| ConnectionsWindow::new(&boot.content.ui, texts));
        connections.show_loading(texts, network, &name);
        ctx.send("WiredLinkGetConnections", |w| {
            w.int(furni_id).str(network);
        });
    }

    fn act(&mut self, ctx: &mut Ctx, click: NetworksClick) {
        match click {
            NetworksClick::Close => self.hide(ctx),
            NetworksClick::Create => self.create(ctx),
            NetworksClick::Clear => {
                let receive_local = self.state.receive_local();
                self.save(ctx, NO_LINK_NETWORK, receive_local);
            }
            NetworksClick::ToggleReceive => self.toggle_receive(ctx),
            NetworksClick::Name => {
                let name = self.networks.as_ref().map(|n| n.pane.name.clone()).unwrap_or_default();
                ctx.state.focus = Some(Focus::new(NAME, NEW_NAME, name));
            }
            NetworksClick::Connect(network) => {
                let receive_local = self.state.receive_local();
                self.save(ctx, &network, receive_local);
            }
            NetworksClick::Manage(network) => self.manage(ctx, &network),
        }
    }

    fn act_connections(&mut self, ctx: &mut Ctx, click: ConnectionsClick) {
        match click {
            ConnectionsClick::Close => self.hide_connections(ctx),
            ConnectionsClick::Rename => self.rename(ctx),
            ConnectionsClick::Delete if self.prompt.as_ref().is_some_and(|p| p.question == Question::DeleteNetwork) => {}
            ConnectionsClick::Delete => self.ask(ctx, Question::DeleteNetwork),
            ConnectionsClick::Name => {
                let name = self.connections.as_ref().map(|c| c.pane.name.clone()).unwrap_or_default();
                ctx.state.focus = Some(Focus::new(NAME, RENAME, name));
            }
            ConnectionsClick::Visit(room_id) => ctx.send("GetGuestRoom", |w| {
                w.int(room_id).bool(false).bool(true);
            }),
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some((question, answer)) = self.prompt.as_ref().and_then(|p| Some((p.question, p.click(ctx, x, y)?))) {
            self.prompt = None;
            if (question, answer) == (Question::DeleteNetwork, Answer::Accepted) {
                self.delete(ctx);
            }
            return;
        }
        if let Some(connections) = self.connections.as_ref().filter(|c| c.pane.is_showing())
            && let Some(path) = connections.pane.dialog.clicked(&ctx.state.ui, x, y)
        {
            if let Some(click) = connections.click(&path) {
                self.act_connections(ctx, click);
            }
            return;
        }
        if let Some(networks) = self.networks.as_ref().filter(|n| n.pane.is_showing())
            && let Some(click) = networks.pane.dialog.clicked(&ctx.state.ui, x, y).and_then(|path| networks.click(&path))
        {
            self.act(ctx, click);
        }
    }

    fn sync_names(&mut self, ctx: &Ctx) {
        let typed = |field: &str| ctx.state.focus.as_ref().filter(|f| f.is(NAME, field)).map(|f| f.text.as_str());
        if let Some(networks) = self.networks.as_mut() {
            networks.pane.sync_name(typed(NEW_NAME));
        }
        if let Some(connections) = self.connections.as_mut() {
            connections.pane.sync_name(typed(RENAME));
        }
    }
}

fn release_focus(ctx: &mut Ctx, field: &str) {
    ctx.state.focus.take_if(|f| f.is(NAME, field));
}

fn retype(ctx: &mut Ctx, field: &'static str, text: &str) {
    if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, field) && f.text != text) {
        *focus = Focus::new(NAME, field, text);
    }
}

macro_rules! each_pane {
    ($self:ident, $pane:ident => $body:expr) => {
        if let Some($pane) = $self.networks.as_mut().map(|n| &mut n.pane).filter(|p| p.is_showing()) {
            $body;
        }
        if let Some($pane) = $self.connections.as_mut().map(|c| &mut c.pane).filter(|p| p.is_showing()) {
            $body;
        }
    };
}

impl Module<Client> for WiredLink {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "WiredLinkOpen" => {
                let (Ok(furni_id), Some(room_id)) = (r.int(), room_id(ctx)) else { return };
                if owns(ctx, Target { room_id, furni_id }) {
                    ctx.send("WiredLinkGetConfiguration", |w| {
                        w.int(furni_id);
                    });
                }
            }
            "WiredLinkConfiguration" => match WiredLinkConfiguration::parse(r) {
                Ok(configuration) => self.configure(ctx, configuration),
                Err(e) => log::warn!("link configuration: {e}"),
            },
            "WiredLinkOperationResult" => match WiredLinkOperationResult::parse(r) {
                Ok(result) if self.matches(ctx, result.room_id, result.furni_id) => self.finished(ctx, &result),
                Ok(_) => {}
                Err(e) => log::warn!("link result: {e}"),
            },
            "WiredLinkConnections" => match WiredLinkConnections::parse(r) {
                Ok(received) if self.matches(ctx, received.room_id, received.furni_id) => self.connections_received(ctx, received),
                Ok(_) => {}
                Err(e) => log::warn!("link connections: {e}"),
            },
            _ => match WiredLinkInvalidated::parse(r) {
                Ok(invalidated) if self.matches(ctx, invalidated.room_id, invalidated.furni_id) => self.network_deleted(ctx, &invalidated),
                Ok(_) => {}
                Err(e) => log::warn!("link invalidated: {e}"),
            },
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => self.invalidate(ctx),
            Event::Submit { focus } if focus.is(NAME, RENAME) => self.rename(ctx),
            &Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.press(ctx, x, y);
                }
                each_pane!(self, pane => {
                    if pane.dialog.press(&ctx.state.ui, x, y) {
                        let path = pane.dialog.window.hit(x, y).unwrap_or_default();
                        pane.table.press_or_away(&path);
                    } else {
                        pane.table.click_away();
                    }
                });
            }
            Event::Release { .. } => {
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.release();
                }
                each_pane!(self, pane => pane.dialog.release());
            }
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.hover(x, y);
                }
                each_pane!(self, pane => pane.dialog.hover(x, y));
            }
            &Event::Wheel { steps, x, y } => {
                let (x, y) = (x as i32, y as i32);
                each_pane!(self, pane => if pane.dialog.window.accepts(&ctx.state.ui, x, y) {
                    pane.dialog.window.scroll_at(x, y, -steps * super::WHEEL_STEP);
                });
            }
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.state.target().is_some_and(|t| !owns(ctx, t)) {
            self.invalidate(ctx);
        }
        self.sync_names(ctx);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let now = now(ctx);
        each_pane!(self, pane => pane.draw(&boot.content.ui, ctx.state, frame, now));
        if let Some(prompt) = self.prompt.as_mut() {
            prompt.draw(ctx, &boot.content.ui, frame);
        }
    }
}
