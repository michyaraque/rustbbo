use assistant::Key;

use crate::assistant::{Account, Accounts, Pick, Service};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Address,
    Key,
    Search,
}

pub const FIELDS: [Field; 3] = [Field::Address, Field::Key, Field::Search];

impl Field {
    pub fn name(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Key => "key",
            Self::Search => "search",
        }
    }

    pub fn around(self) -> &'static str {
        match self {
            Self::Address => "address_box",
            Self::Key => "key_box",
            Self::Search => "search_box",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Address => "address_hint",
            Self::Key => "key_hint",
            Self::Search => "search_hint",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub service: Service,
    pub model: Option<String>,
    address: String,
    key: String,
    search: String,
}

impl Draft {
    pub fn new(service: Service, accounts: &Accounts, pick: Option<&Pick>) -> Self {
        let address = accounts.account(service).map_or(service.address(), |account| account.address.as_str());
        let model = pick.filter(|pick| pick.service == service).map(|pick| pick.model.clone());
        Self { service, model, address: address.to_owned(), key: String::new(), search: String::new() }
    }

    pub fn text(&self, field: Field) -> &str {
        match field {
            Field::Address => &self.address,
            Field::Key => &self.key,
            Field::Search => &self.search,
        }
    }

    pub fn set(&mut self, field: Field, text: &str) -> bool {
        let own = match field {
            Field::Address => &mut self.address,
            Field::Key => &mut self.key,
            Field::Search => &mut self.search,
        };
        let is_changed = own != text;
        if is_changed {
            text.clone_into(own);
        }
        is_changed
    }

    pub fn account(&self) -> Account {
        Account::new(self.service, &self.address, Key::new(self.key.as_str()))
    }

    pub fn found<'m>(&self, models: &'m [String]) -> Vec<&'m str> {
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let fits = |name: &&String| {
            let name = name.to_lowercase();
            words.iter().all(|word| name.contains(word.as_str()))
        };
        models.iter().filter(fits).map(String::as_str).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_found_by_any_of_its_words() {
        let mut draft = Draft::new(Service::OpenRouter, &Accounts::default(), None);
        let models = ["maker/large-4", "maker/small-4", "other/large"].map(str::to_owned);
        assert_eq!(draft.found(&models).len(), 3);
        assert!(draft.set(Field::Search, "Large maker") && !draft.set(Field::Search, "Large maker"));
        assert_eq!(draft.found(&models), ["maker/large-4"]);
    }

    #[test]
    fn what_was_written_for_a_service_does_not_go_to_another() {
        let mut draft = Draft::new(Service::Compatible, &Accounts::default(), None);
        draft.set(Field::Key, "secret");
        assert!(Draft::new(Service::Groq, &Accounts::default(), None).account().key().is_empty());
        let pick = Pick { service: Service::Groq, model: "m".into() };
        assert_eq!(Draft::new(Service::Groq, &Accounts::default(), Some(&pick)).model.as_deref(), Some("m"));
        assert_eq!(Draft::new(Service::Ollama, &Accounts::default(), Some(&pick)).model, None);
    }
}
