use proto::messages::{
    NO_LINK_NETWORK, WiredLinkConfiguration, WiredLinkConnections, WiredLinkInvalidated, WiredLinkNetwork, WiredLinkOperationResult,
};

pub const NETWORK_ALREADY_LINKED: i32 = 5;
pub const INVALID_NAME: i32 = 3;
const NAME_MAX_LENGTH: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Save,
    Create,
    Rename,
    Delete,
    Connections,
}

impl Operation {
    pub fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            1 => Self::Save,
            2 => Self::Create,
            3 => Self::Rename,
            4 => Self::Delete,
            5 => Self::Connections,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub room_id: i32,
    pub furni_id: i32,
}

#[derive(Debug, Clone)]
pub struct LinkState {
    target: Option<Target>,
    selected: String,
    saved: String,
    pending_connections: String,
    receive_local: bool,
    networks: Vec<WiredLinkNetwork>,
}

impl Default for LinkState {
    fn default() -> Self {
        Self {
            target: None,
            selected: NO_LINK_NETWORK.into(),
            saved: NO_LINK_NETWORK.into(),
            pending_connections: NO_LINK_NETWORK.into(),
            receive_local: false,
            networks: Vec::new(),
        }
    }
}

pub fn valid_name(name: &str) -> bool {
    name.encode_utf16().count() <= NAME_MAX_LENGTH && name.chars().any(|c| !c.is_whitespace())
}

impl LinkState {
    pub fn target(&self) -> Option<Target> {
        self.target
    }

    pub fn networks(&self) -> &[WiredLinkNetwork] {
        &self.networks
    }

    pub fn selected(&self) -> &str {
        &self.selected
    }

    pub fn saved(&self) -> &str {
        &self.saved
    }

    pub fn receive_local(&self) -> bool {
        self.receive_local
    }

    pub fn network(&self, id: &str) -> Option<&WiredLinkNetwork> {
        self.networks.iter().find(|n| n.id == id)
    }

    pub fn configure(&mut self, configuration: WiredLinkConfiguration) {
        *self = Self {
            target: Some(Target { room_id: configuration.room_id, furni_id: configuration.furni_id }),
            saved: configuration.selected_network.clone(),
            selected: configuration.selected_network,
            pending_connections: NO_LINK_NETWORK.into(),
            receive_local: configuration.receive_local,
            networks: configuration.networks,
        };
    }

    pub fn succeed(&mut self, result: &WiredLinkOperationResult) {
        if let Some(selection) = &result.configuration {
            self.selected.clone_from(&selection.network);
        }
        if self.saved == result.removed_network {
            self.saved = NO_LINK_NETWORK.into();
        }
        self.remove(&result.removed_network);
        for network in &result.networks {
            match self.networks.iter_mut().find(|n| n.id == network.id) {
                Some(known) => known.clone_from(network),
                None => self.networks.push(network.clone()),
            }
        }
    }

    pub fn invalidate_network(&mut self, invalidated: &WiredLinkInvalidated) {
        self.remove(&invalidated.deleted_network);
        for id in [&mut self.selected, &mut self.saved] {
            if *id == invalidated.deleted_network {
                *id = NO_LINK_NETWORK.into();
            }
        }
    }

    pub fn can_connect(&self, id: &str) -> bool {
        id == NO_LINK_NETWORK || self.network(id).is_some_and(|n| !n.linked_in_current_room || id == self.selected)
    }

    pub fn save(&mut self, id: &str, receive_local: bool) -> bool {
        if !self.can_connect(id) {
            return false;
        }
        self.saved = id.into();
        self.receive_local = receive_local;
        true
    }

    pub fn request_connections(&mut self, id: &str) {
        self.pending_connections = id.into();
    }

    pub fn accept_connections(&mut self, connections: &WiredLinkConnections) -> bool {
        let expected = connections.network == self.pending_connections;
        if expected {
            self.pending_connections = NO_LINK_NETWORK.into();
        }
        expected
    }

    fn remove(&mut self, id: &str) {
        self.networks.retain(|n| n.id != id);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::WiredLinkSelection;

    use super::*;

    fn network(id: &str, linked: bool) -> WiredLinkNetwork {
        WiredLinkNetwork { id: id.into(), name: format!("net {id}"), connection_count: 1, linked_in_current_room: linked }
    }

    fn state() -> LinkState {
        let mut state = LinkState::default();
        state.configure(WiredLinkConfiguration {
            room_id: 1,
            furni_id: 2,
            selected_network: "5".into(),
            receive_local: false,
            networks: vec![network("5", true), network("6", true), network("7", false)],
        });
        state
    }

    #[test]
    fn only_free_networks_and_the_selected_one_can_be_saved() {
        let mut state = state();
        assert!(state.can_connect("5"));
        assert!(!state.can_connect("6"));
        assert!(!state.can_connect("9"));
        assert!(!state.save("6", true));
        assert_eq!((state.saved(), state.receive_local()), ("5", false));
        assert!(state.save("7", true));
        assert_eq!((state.saved(), state.selected(), state.receive_local()), ("7", "5", true));
        assert!(state.save(NO_LINK_NETWORK, true));
    }

    #[test]
    fn a_result_updates_adds_and_removes_networks() {
        let mut state = state();
        let mut renamed = network("7", true);
        renamed.name = "renamed".into();
        state.succeed(&WiredLinkOperationResult {
            configuration: Some(WiredLinkSelection { network: "7".into(), receive_local: true }),
            removed_network: "5".into(),
            networks: vec![renamed, network("8", false)],
            ..WiredLinkOperationResult::default()
        });
        assert_eq!(state.networks().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["net 6", "renamed", "net 8"]);
        assert_eq!((state.selected(), state.saved(), state.receive_local()), ("7", NO_LINK_NETWORK, false));
    }

    #[test]
    fn a_deleted_network_is_no_longer_selected() {
        let mut state = state();
        state.invalidate_network(&WiredLinkInvalidated { deleted_network: "5".into(), ..WiredLinkInvalidated::default() });
        assert_eq!((state.selected(), state.saved()), (NO_LINK_NETWORK, NO_LINK_NETWORK));
        assert!(state.network("5").is_none());
    }

    #[test]
    fn connections_are_only_taken_for_the_network_asked_for() {
        let mut state = state();
        state.request_connections("6");
        let answer = |id: &str| WiredLinkConnections { network: id.into(), ..WiredLinkConnections::default() };
        assert!(!state.accept_connections(&answer("7")));
        assert!(state.accept_connections(&answer("6")));
        assert!(!state.accept_connections(&answer("6")));
    }

    #[test]
    fn names_need_a_visible_character_and_fit_the_limit() {
        assert!(valid_name(" a "));
        assert!(!valid_name("  \t"));
        assert!(!valid_name(""));
        assert!(valid_name(&"x".repeat(255)));
        assert!(!valid_name(&"x".repeat(256)));
    }
}
