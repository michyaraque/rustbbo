use std::path::Path;

use assets::gamedata::Variables;
use platform::storage;

const FILE: &str = "environment";
const LIST: &str = "live.environment.list";
const NAME_PREFIX: &str = "connection.info.name.";
const DEFAULT: &str = "en";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct Environments {
    list: Vec<Environment>,
    selected: usize,
}

impl Environments {
    pub fn new(configuration: &Variables, current: &str) -> Self {
        let ids = configuration.get(LIST).unwrap_or_default();
        let list = ids
            .split('/')
            .filter(|id| !id.is_empty())
            .map(|id| Environment { id: id.into(), name: configuration.get(&format!("{NAME_PREFIX}{id}")).unwrap_or_default() })
            .collect();
        let mut environments = Self { list, selected: 0 };
        environments.follow(current);
        environments
    }

    pub fn follow(&mut self, id: &str) {
        self.selected = self.list.iter().position(|environment| environment.id == id).unwrap_or(0);
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn selected(&self) -> Option<&Environment> {
        self.list.get(self.selected)
    }

    pub fn remember(&self, dir: Option<&Path>, id: &str) {
        let listed = self.list.iter().any(|environment| environment.id == id);
        if !listed || remembered(dir) == id {
            return;
        }
        if let Err(e) = storage::write(dir, FILE, id) {
            log::warn!("environment not saved: {e}");
        }
    }
}

pub fn normalized(id: &str) -> String {
    id.replacen("hh", "", 1).replacen("br", "pt", 1).replacen("us", "en", 1)
}

pub fn remembered(dir: Option<&Path>) -> String {
    let stored = storage::read(dir, FILE).map(|id| normalized(id.trim()));
    stored.filter(|id| !id.is_empty()).unwrap_or_else(|| DEFAULT.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration() -> Variables {
        Variables::parse("live.environment.list=en/pt//s2\nconnection.info.name.en=First\nconnection.info.name.s2=Third")
    }

    #[test]
    fn environments_come_from_the_configuration() {
        let mut environments = Environments::new(&configuration(), "s2");
        assert_eq!((environments.selected_index(), environments.selected().map(|e| e.name.as_str())), (2, Some("Third")));
        environments.follow("nowhere");
        assert_eq!(environments.selected().map(|e| e.id.as_str()), Some("en"));
        environments.select(9);
        assert_eq!(environments.selected(), None);
    }

    #[test]
    fn only_listed_environments_are_remembered_between_runs() {
        let environments = Environments::new(&configuration(), "en");
        let dir = std::env::temp_dir().join(format!("environment-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(remembered(Some(&dir)), "en");
        environments.remember(Some(&dir), "s2");
        assert_eq!(remembered(Some(&dir)), "s2");
        environments.remember(Some(&dir), "0123456789abcdef");
        assert_eq!(remembered(Some(&dir)), "s2");
        std::fs::write(dir.join(FILE), "hhbr").unwrap();
        assert_eq!(remembered(Some(&dir)), "pt");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(remembered(None), "en");
    }
}
