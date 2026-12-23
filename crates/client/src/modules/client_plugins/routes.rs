use ahash::AHashMap;
use plugins::events::{Event, PacketIn, PacketOut};
use plugins::packets::{Incoming, Outgoing, PacketName};

use super::running::Running;

/// The messages some plugin has named, so that the others are not even looked at.
#[derive(Default)]
pub struct Routes {
    received: AHashMap<&'static str, Incoming>,
    sent: AHashMap<&'static str, Outgoing>,
}

impl Routes {
    pub fn of(running: &[Running]) -> Self {
        let named = running.iter().flat_map(|plugin| plugin.packets().iter().copied().chain(plugin.blocked()));
        let mut routes = Self::default();
        for name in named {
            match name {
                PacketName::In(packet) => _ = routes.received.insert(packet.name(), packet),
                PacketName::Out(packet) => _ = routes.sent.insert(packet.name(), packet),
            }
        }
        routes
    }

    pub fn received(&self, name: &str) -> Option<PacketName> {
        self.received.get(name).copied().map(PacketName::In)
    }

    pub fn sent(&self, name: &str) -> Option<PacketName> {
        self.sent.get(name).copied().map(PacketName::Out)
    }
}

pub fn event(name: PacketName, body: &[u8]) -> Event {
    match name {
        PacketName::In(name) => PacketIn::new(name, body.to_vec()).into(),
        PacketName::Out(name) => PacketOut::new(name, body.to_vec()).into(),
    }
}

pub fn body(event: Event) -> Option<Vec<u8>> {
    match event {
        Event::PacketIn(packet) => Some(packet.body),
        Event::PacketOut(packet) => Some(packet.body),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use plugins::packets::refused;
    use proto::protocol::Protocol;

    use super::*;

    fn is_known(name: &str) -> (bool, bool) {
        let protocol = Protocol::built_in();
        (protocol.event_id(name).is_some(), protocol.composer_id(name).is_some())
    }

    #[test]
    fn every_message_has_a_name_or_is_refused() {
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../../../../proto/protocols/145.json")).expect("the protocol of the client");
        let check = |side: &str, named: Vec<&'static str>, refused: &[&'static str]| {
            let known: BTreeSet<&str> = file[side].as_object().expect("the messages").keys().map(String::as_str).collect();
            let listed: BTreeSet<&str> = named.iter().chain(refused).copied().collect();
            let missing: Vec<_> = known.difference(&listed).collect();
            assert!(missing.is_empty(), "run `python tools/plugin_packets.py`: {missing:?}");
            assert!(named.iter().all(|name| !refused.contains(name)), "a refused message has a name");
        };
        check("incoming", Incoming::ALL.iter().map(|name| name.name()).collect(), refused::RECEIVED);
        check("outgoing", Outgoing::ALL.iter().map(|name| name.name()).collect(), refused::SENT);
    }

    #[test]
    fn what_signs_in_or_says_who_you_are_is_refused() {
        for name in ["SSOTicket", "UniqueID", "ClientHello", "ChangeEmail", "GetEmailStatus", "TryPhoneNumber", "VerifyCode"] {
            assert!(refused::SENT.contains(&name) && is_known(name).1, "{name}");
        }
        for name in ["AuthenticationOK", "UniqueMachineID", "EmailStatusResult", "PhoneCollectionState", "IdentityAccounts"] {
            assert!(refused::RECEIVED.contains(&name) && is_known(name).0, "{name}");
        }
        let private = ["Email", "Phone", "SSO", "Ticket", "Handshake", "MachineID", "VerifyCode", "VerificationCode"];
        let named = Incoming::ALL.iter().map(|name| name.name()).chain(Outgoing::ALL.iter().map(|name| name.name()));
        let leaked: Vec<_> =
            named.filter(|name| private.iter().any(|word| name.contains(word)) && !name.starts_with("GuideTicket")).collect();
        assert!(leaked.is_empty(), "{leaked:?}");
    }

    #[test]
    fn what_spends_is_never_sent_by_a_plugin() {
        let spends = |name: &&Outgoing| ["Purchase", "Buy", "Mint", "Make"].iter().any(|word| name.name().starts_with(word));
        let harmless = |name: &&Outgoing| *name == &Outgoing::Game2MakeSnowball;
        let loose: Vec<_> = Outgoing::ALL.iter().filter(spends).filter(|name| !name.is_fixed() && !harmless(name)).collect();
        assert!(loose.is_empty(), "{loose:?}");
        use Outgoing::*;
        for given_away in
            [AcceptTrading, ConfirmAcceptTrading, AddItemToTrade, AddItemsToTrade, AddNftToTrade, Craft, SendPetToHoliday, ReplenishRespect]
        {
            assert!(given_away.is_fixed(), "{given_away:?}");
        }
    }
}
