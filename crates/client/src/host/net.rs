use std::sync::Arc;

use platform::socket::Endpoint;
use proto::protocol::Protocol;
use proto::session::Credentials;

pub enum NetCommand {
    Connect { endpoint: Endpoint, protocol: Arc<Protocol>, credentials: Credentials },
    Disconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    #[default]
    Offline,
    Connecting,
    Handshaking,
    Online,
}

#[derive(Default)]
pub struct Net {
    pub commands: Vec<NetCommand>,
    pub link: Link,
    pub account_id: i32,
    pub login_actions: proto::messages::LoginActions,
    pub latency_ms: Option<u32>,
    pub hotel: Option<String>,
    pub hotel_at_login: Option<String>,
    pub is_outdated: bool,
    pub remarks: Vec<String>,
}
