use proto::messages::{
    NO_LINK_NETWORK, WiredLinkConfiguration, WiredLinkConnection, WiredLinkConnections, WiredLinkNetwork, WiredLinkOperationResult,
    WiredLinkSelection,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 6] = [
    "WiredLinkGetConfiguration",
    "WiredLinkSaveConfiguration",
    "WiredLinkCreateNetwork",
    "WiredLinkRenameNetwork",
    "WiredLinkDeleteNetwork",
    "WiredLinkGetConnections",
];
const COMMAND: &str = ":wiredlink";
const FURNI: i32 = 1000;
const ROOM: i32 = 1;
const OTHER_ROOM: i32 = 2;
const SAVE: i32 = 1;
const CREATE: i32 = 2;
const RENAME: i32 = 3;
const DELETE: i32 = 4;
const INVALID_NAME: i32 = 3;

pub struct DemoWiredLink {
    selected: String,
    receive_local: bool,
    networks: Vec<WiredLinkNetwork>,
    next: i32,
}

impl Default for DemoWiredLink {
    fn default() -> Self {
        let network = |id: &str, name: &str, connection_count: i32, linked_in_current_room: bool| WiredLinkNetwork {
            id: id.into(),
            name: name.into(),
            connection_count,
            linked_in_current_room,
        };
        Self {
            selected: "1".into(),
            receive_local: false,
            networks: vec![
                network("1", "Maze doors", 2, true),
                network("2", "Arcade scores", 5, false),
                network("3", "Lobby lights", 1, true),
            ],
            next: 4,
        }
    }
}

impl DemoWiredLink {
    pub fn command(&self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        if text.trim() != COMMAND {
            return Ok(false);
        }
        out.send("WiredLinkOpen", |w| {
            w.int(FURNI);
        })?;
        Ok(true)
    }

    fn connect(&mut self, id: &str, by: i32) -> Option<WiredLinkNetwork> {
        let network = self.networks.iter_mut().find(|n| n.id == id)?;
        network.connection_count += by;
        network.linked_in_current_room = by > 0;
        Some(network.clone())
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let furni_id = r.int().unwrap_or(0);
        let mut result = WiredLinkOperationResult {
            room_id: ROOM,
            furni_id,
            removed_network: NO_LINK_NETWORK.into(),
            ..WiredLinkOperationResult::default()
        };
        match name {
            "WiredLinkGetConfiguration" => {
                let configuration = WiredLinkConfiguration {
                    room_id: ROOM,
                    furni_id,
                    selected_network: self.selected.clone(),
                    receive_local: self.receive_local,
                    networks: self.networks.clone(),
                };
                return out.send("WiredLinkConfiguration", |w| configuration.write(w));
            }
            "WiredLinkGetConnections" => {
                let network = r.string().unwrap_or_default();
                let connection = |room_id: i32, room_name: &str, furni_id: i32, receive_local: bool| WiredLinkConnection {
                    room_id,
                    room_name: room_name.into(),
                    furni_id,
                    builders_club: false,
                    receive_local,
                };
                let connections = vec![
                    connection(ROOM, "Demo room", FURNI, self.receive_local),
                    connection(OTHER_ROOM, "A demo room with a name too long for its column", 77, true),
                ];
                let answer = WiredLinkConnections { room_id: ROOM, furni_id, network, connections };
                return out.send("WiredLinkConnections", |w| answer.write(w));
            }
            "WiredLinkSaveConfiguration" => {
                result.operation = SAVE;
                let network = r.string().unwrap_or_default();
                self.receive_local = r.bool().unwrap_or(false);
                if network != self.selected {
                    let previous = std::mem::replace(&mut self.selected, network.clone());
                    result.networks.extend(self.connect(&previous, -1));
                    result.networks.extend(self.connect(&network, 1));
                }
                result.configuration = Some(WiredLinkSelection { network: self.selected.clone(), receive_local: self.receive_local });
            }
            "WiredLinkCreateNetwork" => {
                result.operation = CREATE;
                let name = r.string().unwrap_or_default();
                if self.networks.iter().any(|n| n.name == name) {
                    result.result_code = INVALID_NAME;
                } else {
                    let network = WiredLinkNetwork { id: self.next.to_string(), name, ..WiredLinkNetwork::default() };
                    self.next += 1;
                    self.networks.push(network.clone());
                    result.networks.push(network);
                }
            }
            "WiredLinkRenameNetwork" => {
                result.operation = RENAME;
                let (id, name) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
                if let Some(network) = self.networks.iter_mut().find(|n| n.id == id) {
                    network.name = name;
                    result.networks.push(network.clone());
                }
            }
            _ => {
                result.operation = DELETE;
                let id = r.string().unwrap_or_default();
                self.networks.retain(|n| n.id != id);
                if self.selected == id {
                    self.selected = NO_LINK_NETWORK.into();
                    result.configuration = Some(WiredLinkSelection { network: self.selected.clone(), receive_local: self.receive_local });
                }
                result.removed_network = id;
            }
        }
        out.send("WiredLinkOperationResult", |w| result.write(w))
    }
}
