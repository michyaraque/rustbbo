use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use plugin_host::{
    About, EXTENSION, Engine, Index, LIST, LIST_FORMAT, Listed, ListedPicture, MOST_PICTURES, Machine, PICTURES, Package, is_picture_name,
    is_picture_of, picture_path, picture_size,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::Trouble;
use crate::files::own_files;

const LARGEST_ICON: usize = 4 << 10;
const NEWS_IN_THE_LIST: usize = 3;

#[derive(Default, Deserialize)]
struct Before {
    plugins: Vec<Published>,
}

#[derive(Deserialize)]
struct Published {
    id: String,
    version: String,
    #[serde(default)]
    published: Option<String>,
}

struct Calendar {
    known: BTreeMap<(String, String), String>,
    today: String,
}

impl Calendar {
    fn new(before: Before, today: String) -> Self {
        let known = before.plugins.into_iter().filter_map(|plugin| Some(((plugin.id, plugin.version), plugin.published?)));
        Self { known: known.collect(), today }
    }

    fn day(&self, about: &About) -> String {
        self.known.get(&(about.id.clone(), about.version.clone())).unwrap_or(&self.today).clone()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub struct Gallery {
    pub folder: PathBuf,
    pub commit: String,
}

impl Gallery {
    fn pictures(&self, id: &str) -> Result<Vec<ListedPicture>, Trouble> {
        let listed = |path: PathBuf| {
            let trouble = |what: &dyn std::fmt::Display| Trouble::Plain(format!("{}: {what}", path.display()));
            let name = path.file_name().and_then(|name| name.to_str()).filter(|name| is_picture_name(name));
            let name = name.ok_or_else(|| trouble(&"call it with letters, numbers, - and _, and .png at the end"))?;
            let file = picture_path(&self.commit, id, name);
            if !is_picture_of(&file, id) {
                return Err(trouble(&format!("{} is not the whole name of a commit", self.commit)));
            }
            let bytes = std::fs::read(&path).map_err(Trouble::file(&path))?;
            let (width, height) = picture_size(&bytes).map_err(|e| trouble(&e))?;
            Ok(ListedPicture { file, size: bytes.len(), sha256: hash(&bytes), width, height })
        };
        own_files(&self.folder.join(id).join(PICTURES))?.into_iter().take(MOST_PICTURES).map(listed).collect()
    }
}

fn shortened(mut about: About) -> About {
    let latest: Vec<String> = about.latest_news().iter().take(NEWS_IN_THE_LIST).map(|(version, _)| (*version).to_owned()).collect();
    about.news.retain(|version, _| latest.contains(version));
    about
}

fn listed(engine: &Engine, folder: &Path, file: &str, (calendar, gallery): (&Calendar, Option<&Gallery>)) -> Result<Listed, Trouble> {
    let path = folder.join(file);
    let bytes = std::fs::read(&path).map_err(Trouble::file(&path))?;
    let package = Package::from_bytes(&bytes)?;
    if package.about.authors.is_empty() {
        return Err(Trouble::Plain(format!("{file} does not say who made it, and the list only takes those that do")));
    }
    let machine = Machine::open(engine, &package.program)?;
    machine.agrees_with(&package.about).map_err(|e| Trouble::Plain(format!("{file}: {e}")))?;
    if let [first, ..] = package.about.unused(machine.permissions())[..] {
        return Err(Trouble::Plain(format!(
            "{file} asks for {first} and does not use it, and the list only takes those that ask for what they need"
        )));
    }
    let icon = package.about.icon.as_deref().and_then(|icon| package.image(icon));
    let picture = icon.filter(|icon| icon.len() <= LARGEST_ICON).map(hex);
    Ok(Listed {
        api: plugins::API,
        additions: machine.additions(),
        file: file.to_owned(),
        size: bytes.len(),
        sha256: hash(&bytes),
        published: Some(calendar.day(&package.about)),
        picture,
        pictures: gallery.map(|gallery| gallery.pictures(&package.about.id)).transpose()?.unwrap_or_default(),
        about: shortened(package.about),
    })
}

fn before(path: Option<&Path>) -> Result<Before, Trouble> {
    let Some(path) = path else { return Ok(Before::default()) };
    let bytes = std::fs::read(path).map_err(Trouble::file(path))?;
    serde_json::from_slice(&bytes).map_err(|e| Trouble::Plain(format!("{}: {e}", path.display())))
}

pub fn write(folder: &Path, gallery: Option<&Gallery>, published: Option<&Path>) -> Result<(), Trouble> {
    let mut files: Vec<String> = folder
        .read_dir()
        .map_err(Trouble::file(folder))?
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|extension| extension == EXTENSION))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    files.sort();
    let today = Timestamp::now().to_zoned_datetime(TimeZone::UTC).date().to_string();
    let calendar = Calendar::new(before(published)?, today);
    let engine = Engine::default();
    let plugins: Vec<Listed> = files.iter().map(|file| listed(&engine, folder, file, (&calendar, gallery))).collect::<Result<_, _>>()?;
    let count = plugins.len();
    let text = serde_json::to_string(&Index { format: LIST_FORMAT, plugins }).map_err(|e| Trouble::Plain(e.to_string()))?;
    let path = folder.join(LIST);
    std::fs::write(&path, text).map_err(Trouble::file(&path))?;
    println!("{count} plugins in {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build;

    fn about(version: &str) -> About {
        About { id: "night-light".into(), version: version.into(), ..About::default() }
    }

    #[test]
    fn a_version_keeps_the_day_it_was_published() {
        let before = r#"{"plugins":[{"id":"night-light","version":"1.0.0","published":"2001-09-09"},{"id":"bell","version":"1.0.0"}]}"#;
        let calendar = Calendar::new(serde_json::from_str(before).expect("a list"), "2001-10-10".into());
        assert_eq!((calendar.day(&about("1.0.0")), calendar.day(&about("1.0.1"))), ("2001-09-09".into(), "2001-10-10".into()));
        assert_eq!(calendar.day(&About { id: "bell".into(), ..about("1.0.0") }), "2001-10-10");
    }

    #[test]
    fn the_list_tells_only_the_last_versions() {
        let news = ["1.2.0", "1.10.0", "1.1.0", "1.9.0"].map(|version| (version.to_owned(), Default::default())).into();
        let kept = shortened(About { news, ..about("1.10.0") });
        assert_eq!(kept.latest_news().iter().map(|(version, _)| *version).collect::<Vec<_>>(), ["1.10.0", "1.9.0", "1.2.0"]);
    }

    #[test]
    fn a_plugin_says_what_it_needs_from_the_client() {
        let listed = Listed {
            about: about("1.0.0"),
            api: 2,
            additions: 7,
            file: "night-light.plugin".into(),
            size: 1,
            sha256: String::new(),
            published: Some("2001-09-09".into()),
            picture: None,
            pictures: Vec::new(),
        };
        let written = serde_json::to_value(listed).expect("a plugin of the list");
        assert_eq!((&written["api"], &written["additions"], &written["id"]), (&2.into(), &7.into(), &"night-light".into()));
    }

    #[test]
    fn a_package_without_an_author_is_not_listed() {
        let folder = std::env::temp_dir().join(format!("plugin-index-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let about = br#"{"id":"night-light","version":"1.0.0","name":{"en":"Night light"}}"#.to_vec();
        let package = build::zipped(&[("plugin.json".to_owned(), about), ("plugin.wasm".to_owned(), vec![1])]).expect("a package");
        std::fs::write(folder.join("night-light.plugin"), package).expect("a plugin");
        let error = write(&folder, None, None).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(error.contains("who made it"), "{error}");
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
    }

    #[test]
    fn the_pictures_are_listed_where_they_are_in_the_repository() {
        let folder = std::env::temp_dir().join(format!("plugin-gallery-{}", std::process::id()));
        let pictures = folder.join("night-light").join(PICTURES);
        std::fs::create_dir_all(&pictures).expect("a folder");
        let png = include_bytes!("../template/images/icon.png");
        for name in ["2-room.png", "1-window.png"] {
            std::fs::write(pictures.join(name), png).expect("a picture");
        }
        let gallery = Gallery { folder: folder.clone(), commit: "0123456789abcdef0123456789abcdef01234567".into() };
        let found = gallery.pictures("night-light").expect("the pictures");
        let expected = ["1-window.png", "2-room.png"].map(|name| picture_path(&gallery.commit, "night-light", name));
        assert_eq!(found.iter().map(|picture| picture.file.as_str()).collect::<Vec<_>>(), expected);
        assert!(Gallery { folder: folder.clone(), commit: "main".into() }.pictures("night-light").is_err());
        assert!(gallery.pictures("bell").expect("no pictures").is_empty());
        std::fs::write(pictures.join("my room.png"), png).expect("a picture");
        assert!(gallery.pictures("night-light").is_err_and(|e| e.to_string().contains("letters, numbers")));
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
    }
}
