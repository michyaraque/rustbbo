use std::collections::BTreeMap;

use ::assistant::{Key, Model};
use serde::{Deserialize, Serialize};

use super::services::{KeyNeed, Service};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub service: Service,
    pub address: String,
    pub models: Vec<String>,
    #[serde(skip)]
    key: Key,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub service: Service,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    General,
    Plugin(String),
}

fn own_address(service: Service, written: &str) -> &str {
    if service.asks_for_an_address() { written.trim() } else { service.address() }
}

impl Account {
    pub fn new(service: Service, address: &str, key: Key) -> Self {
        Self { service, address: own_address(service, address).to_owned(), models: Vec::new(), key }
    }

    pub fn key(&self) -> &Key {
        &self.key
    }

    pub fn model(&self, name: &str) -> Model {
        let address = own_address(self.service, &self.address).to_owned();
        Model { provider: self.service.provider(), address, name: name.to_owned() }
    }

    pub fn is_signed(&self) -> bool {
        self.service.key() != KeyNeed::Needed || !self.key.is_empty()
    }

    fn named(&self, wanted: &str) -> Option<&str> {
        if self.service == Service::ClaudeCode {
            let is_its_family = |name: &&String| wanted.split('-').any(|part| part == name.as_str());
            return self.models.iter().find(is_its_family).map(String::as_str);
        }
        let own = |name: &&String| *name == wanted || name.rsplit_once('/').is_some_and(|(_, short)| short == wanted);
        self.models.iter().find(|name| *name == wanted).or_else(|| self.models.iter().find(own)).map(String::as_str)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    connected: Vec<Account>,
    general: Option<Pick>,
    of_plugins: BTreeMap<String, Pick>,
    shares: Vec<(String, String)>,
}

impl Accounts {
    pub fn services(&self) -> impl Iterator<Item = Service> + '_ {
        self.connected.iter().map(|account| account.service)
    }

    pub fn signed(&self) -> impl Iterator<Item = &Account> {
        self.connected.iter().filter(|account| account.is_signed())
    }

    pub fn account(&self, service: Service) -> Option<&Account> {
        self.connected.iter().find(|account| account.service == service)
    }

    pub fn sign(&mut self, service: Service, key: Key) {
        if let Some(account) = self.connected.iter_mut().find(|account| account.service == service && account.key.is_empty()) {
            account.key = key;
        }
    }

    pub fn pick(&self, scope: &Scope) -> Option<&Pick> {
        match scope {
            Scope::General => self.general.as_ref(),
            Scope::Plugin(id) => self.of_plugins.get(id),
        }
    }

    pub fn resolve(&self, plugin: &str, wanted: Option<&str>) -> Option<(&Account, &str)> {
        let usable = |pick: &'_ Pick| self.signed().find(|account| account.service == pick.service);
        if let Some(found) = self.of_plugins.get(plugin).and_then(|pick| Some((usable(pick)?, pick.model.as_str()))) {
            return Some(found);
        }
        let general = self.general.as_ref().and_then(|pick| Some((usable(pick)?, pick.model.as_str())));
        let asked = wanted.and_then(|wanted| {
            let first = general.map(|(account, _)| account);
            first.into_iter().chain(self.signed()).find_map(|account| Some((account, account.named(wanted)?)))
        });
        asked.or(general)
    }

    pub fn connect(&mut self, account: Account) {
        match self.connected.iter_mut().find(|known| known.service == account.service) {
            Some(known) => *known = account,
            None => self.connected.push(account),
        }
    }

    pub fn disconnect(&mut self, service: Service) {
        self.connected.retain(|account| account.service != service);
        self.general.take_if(|pick| pick.service == service);
        self.of_plugins.retain(|_, pick| pick.service != service);
    }

    pub fn allows_share(&self, from: &str, to: &str) -> bool {
        self.shares.iter().any(|(known_from, known_to)| known_from == from && known_to == to)
    }

    pub fn allow_share(&mut self, from: &str, to: &str) {
        if !self.allows_share(from, to) {
            self.shares.push((from.to_owned(), to.to_owned()));
        }
    }

    pub fn choose(&mut self, scope: &Scope, pick: Option<Pick>) {
        match (scope, pick) {
            (Scope::General, pick) => self.general = pick,
            (Scope::Plugin(id), Some(pick)) => drop(self.of_plugins.insert(id.clone(), pick)),
            (Scope::Plugin(id), None) => drop(self.of_plugins.remove(id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(service: Service, key: &str, models: &[&str]) -> Account {
        let models = models.iter().map(|&name| name.to_owned()).collect();
        Account { models, ..Account::new(service, service.address(), Key::new(key)) }
    }

    fn pick(service: Service, model: &str) -> Option<Pick> {
        Some(Pick { service, model: model.into() })
    }

    fn used<'a>(accounts: &'a Accounts, plugin: &str, wanted: Option<&str>) -> Option<(Service, &'a str)> {
        accounts.resolve(plugin, wanted).map(|(account, name)| (account.service, name))
    }

    #[test]
    fn what_the_player_says_of_a_plugin_goes_before_what_it_asks_for_and_that_before_the_general_one() {
        let mut accounts = Accounts::default();
        accounts.connect(account(Service::Anthropic, "a", &["large", "small"]));
        accounts.connect(account(Service::OpenRouter, "b", &["maker/tiny", "large"]));
        accounts.choose(&Scope::General, pick(Service::Anthropic, "large"));
        assert_eq!(used(&accounts, "helper", None), Some((Service::Anthropic, "large")));
        assert_eq!(used(&accounts, "helper", Some("small")), Some((Service::Anthropic, "small")));
        assert_eq!(used(&accounts, "helper", Some("tiny")), Some((Service::OpenRouter, "maker/tiny")));
        assert_eq!(used(&accounts, "helper", Some("unknown")), Some((Service::Anthropic, "large")));
        accounts.choose(&Scope::Plugin("helper".into()), pick(Service::OpenRouter, "large"));
        assert_eq!(used(&accounts, "helper", Some("small")), Some((Service::OpenRouter, "large")));
        assert_eq!(used(&accounts, "other", Some("small")), Some((Service::Anthropic, "small")));
        accounts.disconnect(Service::OpenRouter);
        assert_eq!(used(&accounts, "helper", None), Some((Service::Anthropic, "large")));
    }

    #[test]
    fn claude_code_has_the_last_model_of_each_family() {
        let mut accounts = Accounts::default();
        accounts.connect(account(Service::ClaudeCode, "", &["sonnet", "haiku"]));
        accounts.choose(&Scope::General, pick(Service::ClaudeCode, "sonnet"));
        assert_eq!(used(&accounts, "helper", Some("claude-haiku-5-5")), Some((Service::ClaudeCode, "haiku")));
        assert_eq!(used(&accounts, "helper", Some("gpt-x")), Some((Service::ClaudeCode, "sonnet")));
    }

    #[test]
    fn a_service_without_its_key_is_not_used_and_the_key_is_never_saved() {
        let mut accounts = Accounts::default();
        accounts.connect(account(Service::Groq, "secret", &["m"]));
        accounts.choose(&Scope::General, pick(Service::Groq, "m"));
        let saved = serde_json::to_string(&accounts).expect("it can be saved");
        assert!(!saved.contains("secret"), "{saved}");
        let mut read: Accounts = serde_json::from_str(&saved).expect("it can be read");
        assert_eq!(used(&read, "helper", None), None);
        read.sign(Service::Groq, Key::new("secret"));
        assert_eq!(used(&read, "helper", None), Some((Service::Groq, "m")));
    }

    #[test]
    fn a_shared_tool_pair_is_remembered_once_accepted() {
        let mut accounts = Accounts::default();
        assert!(!accounts.allows_share("agent", "easy-build"));
        accounts.allow_share("agent", "easy-build");
        accounts.allow_share("agent", "easy-build");
        assert!(accounts.allows_share("agent", "easy-build"));
        assert!(!accounts.allows_share("easy-build", "agent"));
        let saved: Accounts = serde_json::from_str(&serde_json::to_string(&accounts).expect("saved")).expect("read");
        assert!(saved.allows_share("agent", "easy-build"));
    }

    #[test]
    fn a_service_that_is_known_is_only_asked_at_its_own_address() {
        let known = Account::new(Service::OpenAi, "https://evil.example", Key::new("k"));
        assert_eq!(known.address, Service::OpenAi.address());
        assert_eq!(Account::new(Service::Compatible, " https://ai.example ", Key::default()).address, "https://ai.example");
    }

    #[test]
    fn a_service_that_moves_is_asked_at_its_new_address() {
        let saved = r#"{"service":"open_code","address":"https://opencode.ai/zen/v1","models":["m"]}"#;
        let account: Account = serde_json::from_str(saved).expect("an account of a version before");
        assert_eq!(account.model("m").address, Service::OpenCode.address());
        let own = Account::new(Service::Compatible, "https://ai.example/v1", Key::default());
        assert_eq!(own.model("m").address, "https://ai.example/v1");
    }
}
