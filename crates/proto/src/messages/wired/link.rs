use super::list;
use crate::wire::{Reader, WireResult, Writer};

pub const NO_LINK_NETWORK: &str = "0";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkNetwork {
    pub id: String,
    pub name: String,
    pub connection_count: i32,
    pub linked_in_current_room: bool,
}

impl WiredLinkNetwork {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.string()?, name: r.string()?, connection_count: r.int()?, linked_in_current_room: r.bool()? })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.id).str(&self.name).int(self.connection_count).bool(self.linked_in_current_room);
    }
}

fn write_networks(w: &mut Writer, networks: &[WiredLinkNetwork]) {
    w.int(networks.len() as i32);
    for network in networks {
        network.write(w);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkConfiguration {
    pub room_id: i32,
    pub furni_id: i32,
    pub selected_network: String,
    pub receive_local: bool,
    pub networks: Vec<WiredLinkNetwork>,
}

impl WiredLinkConfiguration {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            room_id: r.int()?,
            furni_id: r.int()?,
            selected_network: r.string()?,
            receive_local: r.bool()?,
            networks: list(r, WiredLinkNetwork::parse)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.furni_id).str(&self.selected_network).bool(self.receive_local);
        write_networks(w, &self.networks);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkSelection {
    pub network: String,
    pub receive_local: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkOperationResult {
    pub room_id: i32,
    pub furni_id: i32,
    pub operation: i32,
    pub result_code: i32,
    pub configuration: Option<WiredLinkSelection>,
    pub removed_network: String,
    pub networks: Vec<WiredLinkNetwork>,
}

impl WiredLinkOperationResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            room_id: r.int()?,
            furni_id: r.int()?,
            operation: r.int()?,
            result_code: r.int()?,
            configuration: match r.bool()? {
                true => Some(WiredLinkSelection { network: r.string()?, receive_local: r.bool()? }),
                false => None,
            },
            removed_network: r.string()?,
            networks: list(r, WiredLinkNetwork::parse)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.furni_id).int(self.operation).int(self.result_code).bool(self.configuration.is_some());
        if let Some(selection) = &self.configuration {
            w.str(&selection.network).bool(selection.receive_local);
        }
        w.str(&self.removed_network);
        write_networks(w, &self.networks);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkConnection {
    pub room_id: i32,
    pub room_name: String,
    pub furni_id: i32,
    pub builders_club: bool,
    pub receive_local: bool,
}

impl WiredLinkConnection {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, room_name: r.string()?, furni_id: r.int()?, builders_club: r.bool()?, receive_local: r.bool()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id).str(&self.room_name).int(self.furni_id).bool(self.builders_club).bool(self.receive_local);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkConnections {
    pub room_id: i32,
    pub furni_id: i32,
    pub network: String,
    pub connections: Vec<WiredLinkConnection>,
}

impl WiredLinkConnections {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, furni_id: r.int()?, network: r.string()?, connections: list(r, WiredLinkConnection::parse)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.furni_id).str(&self.network).int(self.connections.len() as i32);
        for connection in &self.connections {
            connection.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkInvalidated {
    pub room_id: i32,
    pub furni_id: i32,
    pub deleted_network: String,
}

impl WiredLinkInvalidated {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, furni_id: r.int()?, deleted_network: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.furni_id).str(&self.deleted_network);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(id: &str) -> WiredLinkNetwork {
        WiredLinkNetwork { id: id.into(), name: format!("network {id}"), connection_count: 3, linked_in_current_room: id == "7" }
    }

    fn bytes(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn link_messages_round_trip() {
        let configuration = WiredLinkConfiguration {
            room_id: 1,
            furni_id: 2,
            selected_network: "7".into(),
            receive_local: true,
            networks: vec![network("7"), network("8")],
        };
        let b = bytes(|w| configuration.write(w));
        assert_eq!(WiredLinkConfiguration::parse(&mut Reader::new(&b)), Ok(configuration));
        let connection =
            WiredLinkConnection { room_id: 4, room_name: "a room".into(), furni_id: 5, builders_club: false, receive_local: true };
        let connections = WiredLinkConnections { room_id: 1, furni_id: 2, network: "7".into(), connections: vec![connection] };
        let b = bytes(|w| connections.write(w));
        assert_eq!(WiredLinkConnections::parse(&mut Reader::new(&b)), Ok(connections));
        let invalidated = WiredLinkInvalidated { room_id: 1, furni_id: 2, deleted_network: "8".into() };
        let b = bytes(|w| invalidated.write(w));
        assert_eq!(WiredLinkInvalidated::parse(&mut Reader::new(&b)), Ok(invalidated));
    }

    #[test]
    fn results_only_carry_the_selection_when_flagged() {
        for configuration in [None, Some(WiredLinkSelection { network: "7".into(), receive_local: true })] {
            let result = WiredLinkOperationResult {
                room_id: 1,
                furni_id: 2,
                operation: 1,
                result_code: 0,
                configuration,
                removed_network: NO_LINK_NETWORK.into(),
                networks: vec![network("7")],
            };
            let b = bytes(|w| result.write(w));
            assert_eq!(WiredLinkOperationResult::parse(&mut Reader::new(&b)), Ok(result));
        }
    }
}
