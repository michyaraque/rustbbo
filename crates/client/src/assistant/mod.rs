mod accounts;
mod rehearsal;
mod services;
pub mod texts;

use std::path::{Path, PathBuf};

use ::assistant::{Key, Model, Question, Spent, Trouble, Turn};
use crossbeam_channel::{Receiver, Sender, unbounded};
use platform::{storage, vault};

pub use self::accounts::{Account, Accounts, Pick, Scope};
pub use self::services::{KeyNeed, Service};

pub const LINK: &str = "assistant/choose";
const FILE: &str = "assistant";
const VAULT: &str = "rustbbo";

pub enum Chosen {
    Model { service: Service, model: Model, key: Key },
    Rehearsal,
}

impl Chosen {
    pub async fn ask(&self, question: &Question) -> Result<Turn, Trouble> {
        match self {
            Self::Model { model, key, .. } => ::assistant::ask(model, key, question).await,
            Self::Rehearsal => Ok(rehearsal::answer(question)),
        }
    }

    pub fn service(&self) -> Option<Service> {
        match self {
            Self::Model { service, .. } => Some(*service),
            Self::Rehearsal => None,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Model { model, .. } => &model.name,
            Self::Rehearsal => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub service: Option<Service>,
    pub note: String,
    pub progress: String,
    pub step: u32,
    pub spent: Spent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Doing {
    pub plugin: String,
    pub name: String,
    pub since: f64,
    pub progress: Progress,
}

enum News {
    Found(Service, Key),
    Unsheltered(Service),
}

pub struct Assistant {
    dir: Option<PathBuf>,
    accounts: Accounts,
    unsheltered: Vec<Service>,
    rehearses: bool,
    doing: Option<Doing>,
    revision: u32,
    sender: Sender<News>,
    news: Receiver<News>,
}

impl Default for Assistant {
    fn default() -> Self {
        let (sender, news) = unbounded();
        Self { dir: None, accounts: Accounts::default(), unsheltered: Vec::new(), rehearses: false, doing: None, revision: 0, sender, news }
    }
}

fn secret(service: Service) -> String {
    format!("assistant-{}", service.slug())
}

fn read(dir: Option<&Path>) -> Accounts {
    storage::read(dir, FILE).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

impl Assistant {
    pub fn load(dir: Option<&Path>) -> Self {
        let own = Self { dir: dir.map(Path::to_owned), accounts: read(dir), ..Self::default() };
        let signed: Vec<Service> = own.accounts.services().filter(|service| service.key() != KeyNeed::Useless).collect();
        if !signed.is_empty() {
            let sender = own.sender.clone();
            platform::task::spawn("assistant-keys", async move || {
                for service in signed {
                    match vault::read(VAULT, &secret(service)) {
                        Ok(Some(key)) => drop(sender.send(News::Found(service, Key::new(key.as_str())))),
                        Ok(None) => {}
                        Err(error) => log::warn!("the key of an AI cannot be read: {error}"),
                    }
                }
            });
        }
        own
    }

    pub fn rehearsing(dir: Option<&Path>) -> Self {
        Self { rehearses: true, ..Self::load(dir) }
    }

    pub fn follow(&mut self) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Found(service, key) => self.accounts.sign(service, key),
                News::Unsheltered(service) => self.unsheltered.push(service),
            }
            self.revision += 1;
        }
    }

    pub fn doing(&self) -> Option<&Doing> {
        self.doing.as_ref()
    }

    pub fn does(&mut self, doing: Option<Doing>) {
        self.doing = doing;
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    pub fn is_sheltered(&self, service: Service) -> bool {
        !self.unsheltered.contains(&service)
    }

    pub fn is_ready(&self, plugin: &str) -> bool {
        self.chosen(plugin, None).is_some()
    }

    pub fn chosen(&self, plugin: &str, wanted: Option<&str>) -> Option<Chosen> {
        let found = self.accounts.resolve(plugin, wanted).filter(|_| !platform::RUNS_IN_A_PAGE);
        let found =
            found.map(|(account, name)| Chosen::Model { service: account.service, model: account.model(name), key: account.key().clone() });
        found.or_else(|| self.rehearses.then_some(Chosen::Rehearsal))
    }

    fn keep(&mut self) {
        self.revision += 1;
        match serde_json::to_string(&self.accounts) {
            Ok(text) => storage::save(self.dir.as_deref(), FILE, text),
            Err(error) => log::warn!("the services of AI cannot be saved: {error}"),
        }
    }

    pub fn connect(&mut self, account: Account) {
        let (service, key, sender) = (account.service, account.key().clone(), self.sender.clone());
        self.unsheltered.retain(|known| *known != service);
        platform::task::spawn("assistant-keys", async move || {
            let name = secret(service);
            let kept = if key.is_empty() { vault::forget(VAULT, &name) } else { vault::save(VAULT, &name, key.expose()) };
            if let Err(error) = kept {
                log::warn!("the key of an AI is only kept until the client closes: {error}");
                let _ = sender.send(News::Unsheltered(service));
            }
        });
        self.accounts.connect(account);
        self.keep();
    }

    pub fn disconnect(&mut self, service: Service) {
        platform::task::spawn("assistant-keys", async move || {
            if let Err(error) = vault::forget(VAULT, &secret(service)) {
                log::warn!("the key of an AI cannot be deleted: {error}");
            }
        });
        self.accounts.disconnect(service);
        self.keep();
    }

    pub fn choose(&mut self, scope: &Scope, pick: Option<Pick>) {
        self.accounts.choose(scope, pick);
        self.keep();
    }

    pub fn allows_share(&self, from: &str, to: &str) -> bool {
        self.accounts.allows_share(from, to)
    }

    pub fn allow_share(&mut self, from: &str, to: &str) {
        self.accounts.allow_share(from, to);
        self.keep();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_asked_until_the_player_chooses_one() {
        assert!(!Assistant::default().is_ready("helper") && Assistant::default().chosen("helper", Some("m")).is_none());
        assert!(matches!(Assistant::rehearsing(None).chosen("helper", None), Some(Chosen::Rehearsal)));
    }
}
