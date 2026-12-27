use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use platform::storage;
use plugin_host::About;
use plugins::permission::Permission;
use plugins::requests::{Network, method_name, method_named};
use serde::{Deserialize, Serialize};

use crate::host::Settings;
use crate::modules::client_plugins::disk::Disk;

const FILE: &str = "plugins.json";
const CACHE: &str = "cache";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wants {
    pub permissions: Vec<Permission>,
    pub network: Network,
}

impl Wants {
    pub fn of(permissions: Vec<Permission>, about: &About) -> Self {
        Self { permissions, network: about.network() }
    }

    pub fn is_empty(&self) -> bool {
        self.permissions.is_empty() && self.network.is_empty()
    }

    pub fn beyond(&self, known: &Self) -> Self {
        Self {
            permissions: self.permissions.iter().copied().filter(|permission| !known.permissions.contains(permission)).collect(),
            network: self.network.beyond(&known.network),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub on: bool,
    accepted: Vec<String>,
    hosts: Vec<String>,
    methods: Vec<String>,
    headers: Vec<String>,
    pub keys: BTreeMap<String, String>,
    file: Option<String>,
    since: Option<u64>,
    lost_keys: Vec<String>,
}

fn name_of(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()
}

impl Record {
    pub fn is_of(&self, path: &Path) -> bool {
        self.file.as_deref().is_none_or(|file| Some(file) == name_of(path))
    }

    pub fn accept(&mut self, wants: &Wants, path: &Path) {
        self.file = name_of(path).map(str::to_owned);
        self.accepted = wants.permissions.iter().map(|permission| permission.name().to_owned()).collect();
        self.hosts.clone_from(&wants.network.hosts);
        self.methods = wants.network.methods.iter().map(|&method| method_name(method).to_owned()).collect();
        self.headers.clone_from(&wants.network.headers);
    }

    pub fn since(&self) -> u64 {
        self.since.unwrap_or(u64::MAX)
    }

    pub fn loses(&mut self, keys: Vec<String>) -> bool {
        let is_news = keys.iter().any(|key| !self.lost_keys.contains(key));
        self.lost_keys = keys;
        is_news
    }

    pub fn accepted(&self) -> Wants {
        let permissions = self.accepted.iter().filter_map(|name| Permission::of(name)).collect();
        let methods = self.methods.iter().filter_map(|name| method_named(name)).collect();
        Wants { permissions, network: Network::declared(self.hosts.clone(), methods, self.headers.clone()) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    pub edition: u64,
    pub looked_ms: Option<i64>,
    pub looks_daily: bool,
    pub is_developer: bool,
    pub plugins: BTreeMap<String, Record>,
    pub is_gathered: bool,
}

impl Records {
    pub fn seat(&mut self, id: &str) {
        let next = self.plugins.values().filter_map(|record| record.since).max().map_or(0, |last| last + 1);
        if let Some(record) = self.plugins.get_mut(id) {
            record.since.get_or_insert(next);
        }
    }

    fn gather(&mut self, older: Self) {
        self.edition = self.edition.max(older.edition);
        self.looked_ms = self.looked_ms.max(older.looked_ms);
        self.looks_daily |= older.looks_daily;
        self.is_developer |= older.is_developer;
        for (id, record) in older.plugins {
            self.plugins.entry(id).or_insert(record);
        }
        self.is_gathered = true;
    }
}

#[derive(Debug, Clone, Default)]
pub struct RecordPlaces {
    home: Option<PathBuf>,
    before: Vec<PathBuf>,
    is_read_only: bool,
}

impl RecordPlaces {
    pub fn of(settings: &Settings) -> Self {
        let home = settings.plugins_dir.as_deref().and_then(Path::parent);
        let (Some(home), Some(cache), false) = (home, &settings.cache_dir, settings.writes_plugins) else { return Self::default() };
        Self { home: Some(home.to_owned()), before: vec![cache.clone(), home.join(CACHE)], is_read_only: settings.demo }
    }
}

#[derive(Debug, Default)]
pub struct RecordsFile {
    path: Option<PathBuf>,
    stored: Records,
}

fn read(folder: &Path) -> Option<Result<Records, serde_json::Error>> {
    storage::read(Some(folder), FILE).map(|text| serde_json::from_str(&text))
}

impl RecordsFile {
    pub fn load(places: &RecordPlaces) -> (Self, Records) {
        let Some(home) = &places.home else { return Default::default() };
        let stored = match read(home) {
            None => Records::default(),
            Some(Ok(records)) => records,
            Some(Err(e)) => {
                log::warn!("what is known of the plugins cannot be read: {e}");
                Records { is_gathered: true, ..Records::default() }
            }
        };
        let mut records = stored.clone();
        if !records.is_gathered {
            for older in places.before.iter().filter_map(|folder| read(folder)?.ok()) {
                records.gather(older);
            }
        }
        let path = (!places.is_read_only).then(|| home.join(FILE));
        (Self { path, stored }, records)
    }

    pub fn store(&mut self, records: &Records, disk: &Disk) {
        if self.stored == *records {
            return;
        }
        self.stored.clone_from(records);
        let (Some(path), Ok(text)) = (&self.path, serde_json::to_string_pretty(records)) else { return };
        if platform::RUNS_IN_A_PAGE {
            storage::save(path.parent(), FILE, text);
        } else {
            disk.write(path.clone(), Some(text.into_bytes()));
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::api::Method;
    use plugins::requests::PLAIN_METHODS;

    use super::*;

    const ID: &str = "night-light";

    struct Computer(PathBuf);

    impl Computer {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("plugin-records-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn at(&self, path: &str) -> PathBuf {
            self.0.join(path)
        }

        fn opened_from(&self, folder: &str) -> Settings {
            Settings { plugins_dir: Some(self.at("program/plugins")), cache_dir: Some(self.at(folder).join(CACHE)), ..Settings::default() }
        }

        fn leave(&self, path: &str, text: &str) {
            let path = self.at(path);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder of a file");
            std::fs::write(path, text).expect("a file");
        }

        fn everything(&self) -> Vec<PathBuf> {
            let mut found = vec![self.0.clone()];
            let mut at = 0;
            while let Some(folder) = found.get(at) {
                let inside: Vec<_> = folder.read_dir().into_iter().flatten().flatten().map(|entry| entry.path()).collect();
                found.extend(inside);
                at += 1;
            }
            found.retain(|path| path.is_file());
            found
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn accepted(records: &mut Records, id: &str) {
        let network = Network::declared(vec!["example.com".into()], Vec::new(), Vec::new());
        let wants = Wants { permissions: vec![Permission::Speak], network };
        records.plugins.entry(id.to_owned()).or_default().accept(&wants, Path::new("night-light.plugin"));
    }

    #[test]
    fn the_methods_and_headers_accepted_are_kept_and_an_older_choice_reads_and_sends() {
        let older: Record = serde_json::from_str(r#"{"on":true,"accepted":["web"],"hosts":["example.com"]}"#).expect("a record");
        assert_eq!(older.accepted().network.methods, PLAIN_METHODS, "nothing is asked again after the client is updated");
        let network = Network::declared(vec!["example.com".into()], vec![Method::Get, Method::Delete], vec!["Authorization".into()]);
        let bot = Wants { permissions: vec![Permission::Web], network };
        let mut record = Record::default();
        record.accept(&bot, Path::new("bot.plugin"));
        let kept: Record = serde_json::from_str(&serde_json::to_string(&record).expect("json")).expect("a record");
        assert_eq!(kept.accepted(), bot);
        let more = Wants { network: Network { headers: vec!["X-Api-Key".into()], ..bot.network.clone() }, ..bot.clone() };
        assert_eq!(more.beyond(&kept.accepted()).network.headers, ["X-Api-Key"]);
    }

    fn load(settings: &Settings) -> (RecordsFile, Records) {
        RecordsFile::load(&RecordPlaces::of(settings))
    }

    #[test]
    fn the_decisions_of_the_player_are_found_from_wherever_the_client_is_opened() {
        let computer = Computer::new("found");
        let (mut file, mut records) = load(&computer.opened_from("program"));
        assert_eq!(records, Records::default());
        records.edition = 7;
        accepted(&mut records, ID);
        file.store(&records, &Disk::default());
        assert_eq!(load(&computer.opened_from("elsewhere")).1, records);
        assert_eq!(computer.everything(), [computer.at("program/plugins.json")]);
        computer.leave("program/plugins.json", "{");
        assert_eq!(load(&computer.opened_from("program")).1.plugins, BTreeMap::new());
    }

    #[test]
    fn what_an_older_client_knew_is_taken_once() {
        let computer = Computer::new("older");
        let mut older = Records { edition: 4, looks_daily: true, ..Records::default() };
        accepted(&mut older, ID);
        computer.leave("desk/cache/plugins.json", &serde_json::to_string(&older).expect("json"));
        let (mut file, mut records) = load(&computer.opened_from("elsewhere"));
        assert_eq!(records, Records::default(), "nobody left anything there");
        records.edition = 5;
        file.store(&records, &Disk::default());

        let (mut file, mut records) = load(&computer.opened_from("desk"));
        assert_eq!((records.edition, records.looks_daily, &records.plugins), (5, true, &older.plugins));
        file.store(&records, &Disk::default());
        assert_eq!(load(&computer.opened_from("elsewhere")).1, records);
        records.plugins.remove(ID);
        file.store(&records, &Disk::default());
        assert_eq!(load(&computer.opened_from("desk")).1, records, "a plugin that was removed is not accepted again");
    }

    #[test]
    fn what_was_left_beside_the_program_is_taken_too() {
        let computer = Computer::new("beside");
        let mut older = Records::default();
        accepted(&mut older, ID);
        computer.leave("program/cache/plugins.json", &serde_json::to_string(&older).expect("json"));
        assert_eq!(load(&computer.opened_from("elsewhere")).1.plugins, older.plugins);
    }

    #[test]
    fn the_demo_hotel_and_who_writes_plugins_leave_nothing() {
        let computer = Computer::new("demo");
        let (mut file, mut records) = load(&computer.opened_from("program"));
        accepted(&mut records, ID);
        file.store(&records, &Disk::default());
        let before = computer.everything();
        let text = std::fs::read(&before[0]).expect("what is known");
        let settings = computer.opened_from("program");
        let demo = Settings { demo: true, ..settings.clone() };
        let writing = Settings { writes_plugins: true, ..settings.clone() };
        let forgetful = Settings { cache_dir: None, ..settings };
        for (settings, known) in [(demo, 1), (writing, 0), (forgetful, 0)] {
            let (mut file, mut records) = load(&settings);
            assert_eq!(records.plugins.len(), known);
            accepted(&mut records, "bell");
            file.store(&records, &Disk::default());
            assert_eq!(computer.everything(), before);
            assert_eq!(std::fs::read(&before[0]).expect("what is known"), text);
        }
    }
}
