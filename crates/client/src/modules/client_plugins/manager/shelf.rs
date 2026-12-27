use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use platform::update::Version;
use plugin_host::{EXTENSION, Fault, PackageError};
use plugins::actions::Place;
use plugins::keys::Shortcut;

use super::keys::{self, Claim};
use super::record::{Record, RecordPlaces, Records, RecordsFile, Wants};
use super::summary::Summary;
use crate::engine::keybinds::Shortcuts;
use crate::modules::client_plugins::disk::Disk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Damaged,
    OtherVersion,
    Undeclared,
    Repeated,
    Broken,
    TooSlow,
}

impl From<&Fault> for Trouble {
    fn from(fault: &Fault) -> Self {
        match fault {
            Fault::NotAPlugin(_) => Self::Damaged,
            Fault::OtherVersion(_) | Fault::NeedsNewerClient => Self::OtherVersion,
            Fault::Undeclared(_) => Self::Undeclared,
            Fault::Broken(_) => Self::Broken,
            Fault::TooSlow(_) => Self::TooSlow,
        }
    }
}

impl From<&PackageError> for Trouble {
    fn from(_: &PackageError) -> Self {
        Self::Damaged
    }
}

impl Trouble {
    fn is_passing(self) -> bool {
        matches!(self, Self::Broken | Self::TooSlow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    #[default]
    OfThePlayer,
    Given,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    On,
    Off,
    Waiting,
    Paused(Trouble),
    Unusable(Trouble),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub path: PathBuf,
    pub summary: Option<Summary>,
    pub trouble: Option<Trouble>,
    pub saved: u64,
}

impl Installed {
    pub fn id(&self) -> Option<&str> {
        self.summary.as_ref().map(|summary| summary.about.id.as_str())
    }

    pub fn version(&self) -> Option<Version> {
        self.summary.as_ref()?.about.version.parse().ok()
    }

    pub fn is_folder(&self) -> bool {
        self.path.extension().is_none_or(|extension| extension != EXTENSION)
    }

    pub fn is_useless(&self) -> bool {
        !self.is_folder() && (self.summary.is_none() || self.trouble == Some(Trouble::Repeated))
    }

    pub fn shortcuts(&self, record: Option<&Record>) -> Vec<keys::Bound> {
        let actions = self.summary.as_ref().map(|summary| summary.actions.as_slice()).unwrap_or_default();
        keys::bound(actions, record)
    }

    pub fn commands(&self) -> impl Iterator<Item = &str> {
        let actions = self.summary.iter().flat_map(|summary| &summary.actions);
        actions.flat_map(|action| action.places.iter()).filter_map(|place| match place {
            Place::Command(name) => Some(name.as_ref()),
            _ => None,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Holder<'a> {
    Client,
    Plugin(&'a Installed),
}

#[derive(Debug, Default)]
pub struct Shelf {
    pub records: Records,
    file: RecordsFile,
    trust: Trust,
    installed: Vec<Installed>,
}

impl Shelf {
    pub fn load(places: &RecordPlaces, trust: Trust) -> Self {
        let (file, mut records) = RecordsFile::load(places);
        records.is_developer |= trust == Trust::Given;
        Self { records, file, trust, installed: Vec::new() }
    }

    pub fn store(&mut self, disk: &Disk) {
        self.file.store(&self.records, disk);
    }

    pub fn is_for_developers(&self) -> bool {
        self.records.is_developer
    }

    pub fn trust(&self) -> Trust {
        self.trust
    }

    pub fn installed(&self) -> &[Installed] {
        &self.installed
    }

    pub fn find(&self, id: &str) -> Option<&Installed> {
        self.installed.iter().find(|installed| installed.id() == Some(id) && installed.trouble != Some(Trouble::Repeated))
    }

    pub fn at(&self, path: &Path) -> Option<&Installed> {
        self.installed.iter().find(|installed| installed.path == path)
    }

    pub fn record(&self, id: &str) -> Option<&Record> {
        self.records.plugins.get(id)
    }

    pub fn decided(&self, installed: &Installed) -> Option<&Record> {
        self.record(installed.id()?).filter(|record| record.is_of(&installed.path))
    }

    fn new_wants(&self, installed: &Installed, summary: &Summary) -> Wants {
        summary.wants().beyond(&self.decided(installed).map(Record::accepted).unwrap_or_default())
    }

    pub fn has_accepted(&self, id: &str, wants: &Wants) -> bool {
        let decided = self.find(id).and_then(|installed| self.decided(installed));
        decided.is_some_and(|record| wants.beyond(&record.accepted()).is_empty())
    }

    pub fn unaccepted(&self, installed: &Installed) -> Wants {
        match (&installed.summary, self.trust) {
            (Some(summary), Trust::OfThePlayer) => self.new_wants(installed, summary),
            _ => Wants::default(),
        }
    }

    pub fn condition(&self, installed: &Installed) -> Condition {
        let Some(summary) = &installed.summary else { return Condition::Unusable(installed.trouble.unwrap_or(Trouble::Damaged)) };
        if let Some(trouble) = installed.trouble.filter(|trouble| !trouble.is_passing()) {
            return Condition::Unusable(trouble);
        }
        let is_on = match (self.decided(installed), self.trust) {
            (Some(record), _) => record.on,
            (None, Trust::Given) => true,
            (None, Trust::OfThePlayer) => return Condition::Waiting,
        };
        if !is_on {
            return Condition::Off;
        }
        if self.trust == Trust::OfThePlayer && !self.new_wants(installed, summary).is_empty() {
            return Condition::Waiting;
        }
        installed.trouble.map_or(Condition::On, Condition::Paused)
    }

    pub fn arrive(&mut self, path: PathBuf, found: Result<Summary, Trouble>) -> Condition {
        self.leave(&path);
        let (summary, trouble) = match found {
            Ok(summary) => {
                let id = &summary.about.id;
                let is_accepted = |path: &Path| self.record(id).is_some_and(|record| record.is_of(path));
                let twin = self.installed.iter().position(|other| other.id() == Some(id) && other.trouble != Some(Trouble::Repeated));
                let gives_way = twin.filter(|&twin| is_accepted(&path) && !is_accepted(&self.installed[twin].path));
                if let Some(twin) = gives_way {
                    self.installed[twin].trouble = Some(Trouble::Repeated);
                }
                (Some(summary), (twin.is_some() && gives_way.is_none()).then_some(Trouble::Repeated))
            }
            Err(trouble) => (None, Some(trouble)),
        };
        let installed = Installed { path, summary, trouble, saved: 0 };
        if let Some(id) = installed.id().filter(|id| self.record(id).is_some_and(|record| record.on)) {
            self.records.seat(id);
        }
        let condition = self.condition(&installed);
        let at = self.installed.partition_point(|other| other.path < installed.path);
        self.installed.insert(at, installed);
        condition
    }

    pub fn leave(&mut self, path: &Path) -> Vec<PathBuf> {
        let Some(at) = self.installed.iter().position(|installed| installed.path == path) else { return Vec::new() };
        let gone = self.installed.remove(at);
        let twins = self.installed.iter().filter(|other| other.trouble == Some(Trouble::Repeated) && other.id() == gone.id());
        twins.map(|twin| twin.path.clone()).collect()
    }

    pub fn pause(&mut self, id: &str, trouble: Option<Trouble>) {
        if let Some(installed) = self.installed.iter_mut().find(|installed| installed.id() == Some(id)) {
            installed.trouble = trouble;
        }
    }

    pub fn turn_on(&mut self, id: &str) {
        self.records.plugins.entry(id.to_owned()).or_default().on = true;
        self.records.seat(id);
    }

    pub fn turn_off(&mut self, id: &str) {
        self.records.plugins.entry(id.to_owned()).or_default().on = false;
    }

    pub fn accept(&mut self, id: &str, wants: &Wants, path: &Path) {
        let record = self.records.plugins.entry(id.to_owned()).or_default();
        record.on = true;
        record.accept(wants, path);
        self.records.seat(id);
    }

    pub fn since(&self, id: &str) -> u64 {
        self.record(id).map_or(u64::MAX, Record::since)
    }

    pub fn holder(&self, shortcuts: &Shortcuts, id: &str, bound: &keys::Bound) -> Option<Holder<'_>> {
        let own = (bound.claim(self.since(id)), id);
        let client = keys::is_of_the_client(shortcuts, bound.shortcut).then_some(((Claim::Client, ""), Holder::Client));
        let others = self.installed.iter().filter(|other| self.condition(other) == Condition::On);
        let others = others.filter_map(|other| other.id().filter(|other| *other != id).map(|id| (id, other))).flat_map(|(id, other)| {
            let same = other.shortcuts(self.record(id)).into_iter().filter(|known| known.shortcut == bound.shortcut);
            same.map(move |known| ((known.claim(self.since(id)), id), Holder::Plugin(other)))
        });
        client.into_iter().chain(others).filter(|(claim, _)| *claim < own).min_by_key(|(claim, _)| *claim).map(|(_, holder)| holder)
    }

    pub fn rebind(&mut self, id: &str, slot: &str, shortcut: Option<Shortcut>) {
        if let Some(text) = shortcut.map(keys::text) {
            for (_, record) in self.records.plugins.iter_mut().filter(|(other, _)| *other != id) {
                record.keys.retain(|_, known| *known != text);
            }
        }
        let keys = &mut self.records.plugins.entry(id.to_owned()).or_default().keys;
        match shortcut {
            Some(shortcut) => keys.insert(slot.to_owned(), keys::text(shortcut)),
            None => keys.remove(slot),
        };
    }

    pub fn weigh(&mut self, sizes: &BTreeMap<PathBuf, u64>) -> bool {
        let mut has_changed = false;
        for installed in &mut self.installed {
            let saved = sizes.get(&installed.path).copied().unwrap_or_default();
            has_changed |= std::mem::replace(&mut installed.saved, saved) != saved;
        }
        has_changed
    }

    pub fn forget(&mut self, id: &str) {
        self.records.plugins.remove(id);
    }
}

#[cfg(test)]
pub mod tests {
    use plugin_host::{About, Reason};
    use plugins::permission::Permission;
    use plugins::requests::Network;

    use super::*;

    pub fn wants(permissions: &[Permission]) -> Wants {
        Wants { permissions: permissions.to_vec(), ..Wants::default() }
    }

    pub fn summary(id: &str, permissions: &[Permission]) -> Summary {
        let about = serde_json::json!({ "id": id, "version": "1.0.0", "name": { "en": "Night light" }, "authors": ["Pip"] });
        let about: About = serde_json::from_value(about).expect("a description");
        Summary { about, permissions: permissions.to_vec(), actions: Vec::new(), pictures: Vec::new() }
    }

    const ID: &str = "night-light";

    fn arrived(shelf: &mut Shelf, permissions: &[Permission]) -> Condition {
        shelf.arrive("night-light.plugin".into(), Ok(summary(ID, permissions)))
    }

    #[test]
    fn a_plugin_copied_by_hand_waits_for_the_player() {
        let mut shelf = Shelf::default();
        assert_eq!(arrived(&mut shelf, &[]), Condition::Waiting, "even one that asks for nothing");
        assert_eq!(arrived(&mut shelf, &[Permission::Speak]), Condition::Waiting);
        shelf.accept(ID, &wants(&[Permission::Speak]), Path::new("night-light.plugin"));
        assert_eq!(arrived(&mut shelf, &[Permission::Speak]), Condition::On);
    }

    #[test]
    fn the_folder_of_who_writes_plugins_needs_no_questions() {
        let mut shelf = Shelf::load(&RecordPlaces::default(), Trust::Given);
        assert_eq!(arrived(&mut shelf, &[Permission::Speak]), Condition::On);
        assert!(shelf.unaccepted(&shelf.installed()[0]).is_empty());
        shelf.turn_off(ID);
        assert_eq!(arrived(&mut shelf, &[Permission::Speak]), Condition::Off);
    }

    #[test]
    fn an_update_that_asks_for_more_waits_and_one_that_asks_for_less_does_not() {
        let mut shelf = Shelf::default();
        shelf.accept(ID, &wants(&[Permission::Speak]), Path::new("night-light.plugin"));
        assert_eq!(arrived(&mut shelf, &[Permission::Speak, Permission::Walk]), Condition::Waiting);
        assert_eq!(shelf.unaccepted(&shelf.installed()[0]), wants(&[Permission::Walk]));
        assert_eq!(arrived(&mut shelf, &[]), Condition::On);
    }

    #[test]
    fn an_update_that_asks_for_nothing_new_needs_no_question() {
        let mut shelf = Shelf::default();
        shelf.accept(ID, &wants(&[Permission::Speak]), Path::new("night-light.plugin"));
        assert!(!shelf.has_accepted(ID, &wants(&[])), "it is not installed any more");
        arrived(&mut shelf, &[Permission::Speak]);
        assert!(shelf.has_accepted(ID, &wants(&[Permission::Speak])) && shelf.has_accepted(ID, &wants(&[])));
        assert!(!shelf.has_accepted(ID, &wants(&[Permission::Speak, Permission::Walk])));
    }

    #[test]
    fn an_update_that_reaches_another_page_waits_too() {
        let mut shelf = Shelf::default();
        let mut reaching = summary(ID, &[Permission::Web]);
        let web = |hosts: &[&str]| Reason { hosts: hosts.iter().map(|&host| host.into()).collect(), ..Reason::default() };
        reaching.about.permissions.insert("web".into(), web(&["example.com"]));
        shelf.accept(ID, &reaching.wants(), Path::new("night-light.plugin"));
        assert_eq!(shelf.arrive("night-light.plugin".into(), Ok(reaching.clone())), Condition::On);
        reaching.about.permissions.insert("web".into(), web(&["example.com", "other.example"]));
        assert_eq!(shelf.arrive("night-light.plugin".into(), Ok(reaching)), Condition::Waiting);
        let new = Network { hosts: vec!["other.example".into()], ..Network::default() };
        assert_eq!(shelf.unaccepted(&shelf.installed()[0]), Wants { network: new, ..Wants::default() });
    }

    #[test]
    fn a_plugin_is_turned_off_and_on_again() {
        let mut shelf = Shelf::default();
        shelf.accept(ID, &wants(&[]), Path::new("night-light.plugin"));
        arrived(&mut shelf, &[]);
        shelf.turn_off(ID);
        assert_eq!(shelf.condition(&shelf.installed()[0]), Condition::Off);
        shelf.turn_on(ID);
        assert_eq!(shelf.condition(&shelf.installed()[0]), Condition::On);
        shelf.pause(ID, Some(Trouble::TooSlow));
        assert_eq!(shelf.condition(&shelf.installed()[0]), Condition::Paused(Trouble::TooSlow));
    }

    #[test]
    fn a_file_with_the_name_of_another_plugin_does_not_get_what_that_one_was_allowed() {
        let mut shelf = Shelf::default();
        shelf.accept(ID, &wants(&[Permission::Speak]), Path::new("folder/night-light.plugin"));
        let copy = shelf.arrive("folder/a-copy.plugin".into(), Ok(summary(ID, &[Permission::Speak])));
        assert_eq!(copy, Condition::Waiting, "it came first, but nobody accepted it");
        assert_eq!(shelf.unaccepted(&shelf.installed()[0]), wants(&[Permission::Speak]));
        assert_eq!(shelf.arrive("folder/night-light.plugin".into(), Ok(summary(ID, &[Permission::Speak]))), Condition::On);
        let copy = shelf.at(Path::new("folder/a-copy.plugin")).expect("the copy");
        assert_eq!(shelf.condition(copy), Condition::Unusable(Trouble::Repeated));
    }

    #[test]
    fn the_second_file_of_a_plugin_waits_for_the_first_to_leave() {
        let mut shelf = Shelf::default();
        shelf.accept(ID, &wants(&[]), Path::new("night-light.plugin"));
        arrived(&mut shelf, &[]);
        let other = PathBuf::from("a-copy.plugin");
        assert_eq!(shelf.arrive(other.clone(), Ok(summary(ID, &[]))), Condition::Unusable(Trouble::Repeated));
        assert_eq!(shelf.find(ID).map(|found| found.path.as_path()), Some(Path::new("night-light.plugin")));
        assert_eq!(shelf.leave(Path::new("night-light.plugin")), [other]);
    }
}
