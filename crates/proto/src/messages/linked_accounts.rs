use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountProvider {
    Google = 1,
    Facebook = 2,
}

impl AccountProvider {
    fn from_wire(value: i8) -> Option<Self> {
        match value {
            1 => Some(Self::Google),
            2 => Some(Self::Facebook),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Facebook => "Facebook",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedAccount {
    pub provider: AccountProvider,
    pub identifier: String,
    pub email: String,
}

pub fn parse_linked_accounts(r: &mut Reader) -> WireResult<Vec<LinkedAccount>> {
    let mut accounts = Vec::new();
    for _ in 0..r.int()?.max(0) {
        let (provider, identifier, email) = (r.byte()?, r.string()?, r.string()?);
        accounts.extend(AccountProvider::from_wire(provider).map(|provider| LinkedAccount { provider, identifier, email }));
    }
    Ok(accounts)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlinkResult {
    Success,
    SafetyLocked,
    LastMethod,
    Failed,
}

impl UnlinkResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(match r.byte()? {
            0 => Self::Success,
            2 => Self::SafetyLocked,
            3 => Self::LastMethod,
            _ => Self::Failed,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetLinkedAccounts;

impl Outgoing for GetLinkedAccounts {
    const NAME: &'static str = "GetLinkedAccounts";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlinkAccount {
    pub provider: AccountProvider,
    pub identifier: String,
}

impl Outgoing for UnlinkAccount {
    const NAME: &'static str = "UnlinkAccount";
    fn write(&self, w: &mut Writer) {
        w.byte(self.provider as i8).str(&self.identifier);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_providers_are_skipped() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.int(3).byte(1).str("a").str("alma@mail.test").byte(9).str("b").str("").byte(2).str("c").str("");
        w.finish();
        let accounts = parse_linked_accounts(&mut Reader::new(&out[6..])).unwrap();
        let found: Vec<_> = accounts.iter().map(|a| (a.provider, a.identifier.as_str(), a.email.as_str())).collect();
        assert_eq!(found, [(AccountProvider::Google, "a", "alma@mail.test"), (AccountProvider::Facebook, "c", "")]);
    }

    #[test]
    fn unlink_results_other_than_the_known_ones_are_failures() {
        for (status, expected) in
            [(0, UnlinkResult::Success), (1, UnlinkResult::Failed), (2, UnlinkResult::SafetyLocked), (3, UnlinkResult::LastMethod)]
        {
            let mut out = Vec::new();
            let mut w = Writer::begin(&mut out, 0);
            w.byte(status);
            w.finish();
            assert_eq!(UnlinkResult::parse(&mut Reader::new(&out[6..])).unwrap(), expected);
        }
    }
}
