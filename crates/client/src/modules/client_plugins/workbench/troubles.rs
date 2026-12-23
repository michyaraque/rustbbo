use std::collections::BTreeMap;
use std::path::Path;

use plugin_host::{MISTAKES, Matter, Mistake};

const PANIC: &str = "panicked at ";

/// What the mistakes about something are called.
fn title(matter: Matter, plugin: &str) -> String {
    match matter {
        Matter::Build => format!("{plugin} does not build"),
        Matter::Texts => format!("The languages of {plugin}"),
        Matter::Pages => format!("The pages of {plugin}"),
        Matter::Permissions => format!("The permissions of {plugin}"),
    }
}

/// What does not build, by the name of the folder of each plugin.
pub type Mistakes = BTreeMap<String, Vec<Mistake>>;

/// Reads what does not build now in a folder of plugins.
pub fn mistakes(folder: &Path) -> Mistakes {
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let read = entries.filter_map(|entry| {
        let mistakes = serde_json::from_slice(&std::fs::read(entry.path().join(MISTAKES)).ok()?).ok()?;
        Some((entry.file_name().to_string_lossy().into_owned(), mistakes))
    });
    read.collect()
}

/// An error of a running plugin with its place first: `src/lib.rs, line 16: the kettle is there`.
fn located(why: &str) -> String {
    let found = why.split_once(PANIC).and_then(|(_, panic)| {
        let (place, message) = panic.split_once('\n')?;
        let mut parts = place.trim_end_matches(':').rsplitn(3, ':').skip(1);
        let (line, file) = (parts.next()?, parts.next()?);
        Some(format!("{}, line {line}: {}", file.replace('\\', "/"), message.trim()))
    });
    found.unwrap_or_else(|| why.to_owned())
}

/// What is wrong now with the plugins of a folder. It stays until it is fixed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Troubles {
    pub builds: Mistakes,
    failures: BTreeMap<String, String>,
    /// What each plugin uses and does not say.
    lies: BTreeMap<String, String>,
}

impl Troubles {
    /// A plugin could not be started, or stopped while it ran.
    pub fn fail(&mut self, plugin: &str, why: &str) {
        self.failures.insert(plugin.to_owned(), located(why));
    }

    pub fn show_lie(&mut self, plugin: &str, lie: Option<String>) {
        match lie {
            Some(lie) => self.lies.insert(plugin.to_owned(), lie),
            None => self.lies.remove(plugin),
        };
    }

    /// Whether `cargo plugin dev` says already what a plugin has to declare, which it does better: it knows the code.
    fn says_the_permissions(&self, plugin: &str) -> bool {
        self.builds.get(plugin).is_some_and(|mistakes| mistakes.iter().any(|mistake| mistake.matter == Matter::Permissions))
    }

    pub fn is_fixed(&mut self, plugin: &str) {
        self.failures.remove(plugin);
    }

    /// Each trouble with its title and what it says.
    pub fn told(&self) -> Vec<(String, String)> {
        let builds = self
            .builds
            .iter()
            .flat_map(|(plugin, mistakes)| mistakes.iter().map(move |mistake| (title(mistake.matter, plugin), mistake.to_string())));
        let lies = self.lies.iter().filter(|(plugin, _)| !self.says_the_permissions(plugin));
        let lies = lies.map(|(plugin, lie)| (title(Matter::Permissions, plugin), lie.clone()));
        builds.chain(lies).chain(self.failures.iter().map(|(plugin, why)| (format!("{plugin} stopped"), why.clone()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_begins_with_its_place() {
        assert_eq!(located("it stopped: panicked at src\\lib.rs:16:18:\nthe kettle"), "src/lib.rs, line 16: the kettle");
        assert_eq!(located("it took too long"), "it took too long");
    }

    #[test]
    fn a_trouble_stays_until_it_is_fixed() {
        let folder = std::env::temp_dir().join("plugin-troubles");
        let own = folder.join("statue");
        std::fs::create_dir_all(&own).expect("a folder for the test");
        let mut troubles = Troubles::default();
        let written = r#"[{"message":"cannot find type `Wlk`","file":"src/lib.rs","line":12},
            {"message":"it is not good JSON","file":"texts/es.json","line":3,"matter":"Texts"}]"#;
        std::fs::write(own.join(MISTAKES), written).expect("a trouble");
        troubles.builds = mistakes(&folder);
        troubles.fail("clock", "it took too long");
        let expected = [
            ("statue does not build".to_owned(), "src/lib.rs, line 12: cannot find type `Wlk`".to_owned()),
            ("The languages of statue".to_owned(), "texts/es.json, line 3: it is not good JSON".to_owned()),
            ("clock stopped".to_owned(), "it took too long".to_owned()),
        ];
        assert_eq!(troubles.told(), expected);
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
        troubles.builds = mistakes(&folder);
        troubles.show_lie("statue", Some("it uses walk".into()));
        assert_eq!(troubles.told()[0], ("The permissions of statue".to_owned(), "it uses walk".to_owned()));
        let better = Mistake { message: "write it".into(), file: "Cargo.toml".into(), line: 9, matter: Matter::Permissions };
        troubles.builds.insert("statue".into(), vec![better]);
        assert_eq!(troubles.told()[0].1, "Cargo.toml, line 9: write it", "it is told once");
        troubles.builds.clear();
        troubles.show_lie("statue", None);
        troubles.is_fixed("clock");
        assert!(troubles.told().is_empty());
    }
}
