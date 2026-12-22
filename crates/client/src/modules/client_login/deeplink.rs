use platform::deeplink::{self, LinkHandler, Mailbox};

use crate::shell::PRODUCT;

const SCHEME: &str = "habbo";
const MAILBOX: &str = "login-deeplink";
const SERVER: &str = "server";
const TOKEN: &str = "token";
pub const ARGUMENT: &str = "--deeplink";
const HANDLER: LinkHandler = LinkHandler { scheme: SCHEME, argument: ARGUMENT, name: PRODUCT };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interception {
    On,
    Off,
}

pub fn ticket(link: &str) -> Option<String> {
    let (scheme, rest) = link.trim().split_once("://")?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let query = rest.split_once('?')?.1.split('#').next()?;
    let value = |name: &str| query.split('&').find_map(|pair| pair.split_once('=').filter(|(key, value)| *key == name && !value.is_empty())).map(|(_, value)| value);
    let token = value(TOKEN)?;
    Some(match value(SERVER) {
        Some(server) => format!("{server}.{token}"),
        None => token.to_string(),
    })
}

pub fn hand_over(link: &str) -> bool {
    ticket(link).is_some() && deeplink::deliver(MAILBOX, link)
}

pub struct Interceptor {
    mailbox: Option<Mailbox>,
    state: Interception,
}

impl Interceptor {
    pub fn new() -> Option<Self> {
        if !deeplink::is_supported() {
            return None;
        }
        let state = if deeplink::is_claimed(HANDLER) { Interception::On } else { Interception::Off };
        let mut interceptor = Self { mailbox: None, state };
        interceptor.sync_mailbox();
        Some(interceptor)
    }

    pub fn state(&self) -> Interception {
        self.state
    }

    pub fn toggle(&mut self) {
        let (wanted, done) = match self.state {
            Interception::Off => (Interception::On, deeplink::claim(HANDLER)),
            Interception::On => (Interception::Off, deeplink::release(HANDLER)),
        };
        match done {
            Ok(()) => self.state = wanted,
            Err(e) => log::warn!("the login links keep their program: {e}"),
        }
        self.sync_mailbox();
    }

    fn sync_mailbox(&mut self) {
        self.mailbox = match (self.state, self.mailbox.take()) {
            (Interception::Off, _) => None,
            (Interception::On, Some(open)) => Some(open),
            (Interception::On, None) => Mailbox::open(MAILBOX).map_err(|e| log::warn!("login links open a new window: {e}")).ok(),
        };
    }

    pub fn take(&self) -> Option<String> {
        ticket(&self.mailbox.as_ref()?.take()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "00000000-1111-2222-3333-444444444444-1.V4.someone";

    #[test]
    fn a_login_link_names_the_hotel_and_the_code() {
        let expected = format!("hhes.{CODE}");
        assert_eq!(ticket(&format!("habbo://hab?server=hhes&token={CODE}")), Some(expected.clone()));
        assert_eq!(ticket(&format!("HABBO://hab/?token={CODE}&x=1&server=hhes#top")), Some(expected.clone()));
        assert_eq!(ticket(&format!("habbo://hab?token={expected}")), Some(expected));
    }

    #[test]
    fn other_links_are_ignored() {
        for link in ["", "habbo://hab", "habbo://hab?server=hhes", "habbo://hab?server=hhes&token=", "https://hab?server=hhes&token=a"] {
            assert_eq!(ticket(link), None, "{link}");
        }
    }
}
