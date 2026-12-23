use std::path::{Path, PathBuf};

use plugin_host::{About, Category, MOST_PICTURES, check_author, is_id, picture_size};
use serde::Deserialize;

use crate::Trouble;
use crate::declared::{Declared, FIELD};
use crate::files::own_files;

const MANIFEST: &str = "Cargo.toml";
const SEVERAL: &str = "plugins";
const SECTION: &str = "[package.metadata.plugin]";
const PICTURES: &str = "pictures";
const FIELDS: [&str; 8] = ["name", "description", "icon", FIELD, "category", "details", "news", "page"];

#[derive(Debug, Deserialize)]
struct Manifest {
    package: PackageTable,
}

#[derive(Debug, Deserialize)]
struct PackageTable {
    name: String,
    version: String,
    #[serde(default)]
    authors: Vec<String>,
    metadata: Option<Metadata>,
}

#[derive(Debug, Deserialize)]
struct Metadata {
    plugin: Option<toml::Table>,
}

/// A plugin that is being written: its folder and who it is.
pub struct Project {
    pub folder: PathBuf,
    pub about: About,
    pub declared: Declared,
}

impl Project {
    /// The plugin of this folder, or of the closest one that has it inside.
    pub fn find(from: &Path) -> Result<Self, Trouble> {
        let folder = from.ancestors().find(|folder| folder.join(MANIFEST).is_file());
        Self::open(folder.ok_or_else(|| Trouble::Plain("there is no plugin here: create one with cargo plugin new".into()))?)
    }

    /// The plugin of this folder or, when it has several inside, all of them: directly, or in its folder `plugins`.
    pub fn all(from: &Path) -> Result<Vec<Self>, Trouble> {
        if let Ok(own) = Self::open(from) {
            return Ok(vec![own]);
        }
        for folder in [from.to_owned(), from.join(SEVERAL)] {
            let mut inside: Vec<PathBuf> = folder.read_dir().into_iter().flatten().flatten().map(|entry| entry.path()).collect();
            inside.sort();
            let found: Vec<Self> = inside.iter().filter(|path| is_plugin(path)).map(|path| Self::open(path)).collect::<Result<_, _>>()?;
            if !found.is_empty() {
                return Ok(found);
            }
        }
        Ok(vec![Self::find(from)?])
    }

    pub fn open(folder: &Path) -> Result<Self, Trouble> {
        let path = folder.join(MANIFEST);
        let text = std::fs::read_to_string(&path).map_err(Trouble::file(&path))?;
        let (about, declared) = read(&text)?;
        Ok(Self { folder: folder.to_owned(), about, declared })
    }

    /// What is missing in `Cargo.toml` before anybody can install it, known without building it.
    pub fn gaps(&self) -> Vec<String> {
        let about = &self.about;
        let mut gaps = Vec::new();
        if about.authors.is_empty() {
            gaps.push("it does not say who made it. In Cargo.toml, under [package], write: authors = [\"Your name\"]".to_owned());
        }
        gaps.extend(about.check().err().map(|e| format!("Cargo.toml: {e}")));
        if !about.news.is_empty() && !about.news.contains_key(&about.version) {
            let version = &about.version;
            gaps.push(format!(
                "it does not say what is new in {version}. In Cargo.toml, under [package.metadata.plugin.news], write: \"{version}\" = {{ en = \"…\" }}"
            ));
        }
        gaps
    }

    /// The pictures the shop shows of it, in the order of their names.
    pub fn pictures(&self) -> Result<Vec<Vec<u8>>, Trouble> {
        let paths = own_files(&self.folder.join(PICTURES))?;
        if paths.len() > MOST_PICTURES {
            return Err(Trouble::Plain(format!("the folder {PICTURES} has {} files, and the shop shows {MOST_PICTURES}", paths.len())));
        }
        let read = |path: &PathBuf| {
            let bytes = std::fs::read(path).map_err(Trouble::file(path))?;
            picture_size(&bytes).map_err(|e| Trouble::Plain(format!("{}: {e}", path.display())))?;
            Ok(bytes)
        };
        paths.iter().map(read).collect()
    }

    /// The name of the program cargo builds.
    pub fn program(&self) -> String {
        format!("{}.wasm", self.about.id.replace('-', "_"))
    }
}

fn is_plugin(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(MANIFEST)).is_ok_and(|text| text.lines().any(|line| line.trim() == SECTION))
}

/// The name of an author without the email that cargo lets write after it.
fn name_only(author: &str) -> String {
    let name = author.split_once('<').filter(|(name, _)| !name.trim().is_empty()).map_or(author, |(name, _)| name);
    name.trim().to_owned()
}

/// Says which field is wrong, instead of leaving it out in silence.
fn check_fields(own: &toml::Table) -> Result<(), Trouble> {
    if let Some(field) = own.keys().find(|field| !FIELDS.contains(&field.as_str())) {
        return Err(Trouble::Plain(format!("Cargo.toml: {SECTION} has no field called {field}. There are: {}", FIELDS.join(", "))));
    }
    if let Some(category) = own.get("category")
        && category.as_str().and_then(Category::of).is_none()
    {
        let names = Category::ALL.map(Category::name).join(", ");
        return Err(Trouble::Plain(format!("Cargo.toml: category = {category} is not one of the shop. There are: {names}")));
    }
    Ok(())
}

fn read(manifest: &str) -> Result<(About, Declared), Trouble> {
    let manifest = manifest.replace("\r\n", "\n");
    let Manifest { package } = toml::from_str(&manifest)?;
    let own = package.metadata.and_then(|metadata| metadata.plugin);
    let mut own =
        own.ok_or_else(|| Trouble::Plain("Cargo.toml needs a [package.metadata.plugin] section with the name of the plugin".into()))?;
    let (declared, permissions) = Declared::read(&mut own, &manifest);
    check_fields(&own)?;
    if !is_id(&package.name) {
        return Err(Trouble::Plain(format!("Cargo.toml: {} cannot be the name: use lower case letters, numbers and dashes", package.name)));
    }
    let authors: Vec<String> = package.authors.iter().map(|author| name_only(author)).collect();
    if let Some(e) = authors.iter().find_map(|author| check_author(author).err()) {
        return Err(Trouble::Plain(format!("Cargo.toml: authors: {e}")));
    }
    let authors = authors.into_iter().map(toml::Value::String).collect();
    own.extend([
        ("id".to_owned(), toml::Value::String(package.name)),
        ("version".to_owned(), toml::Value::String(package.version)),
        ("authors".to_owned(), toml::Value::Array(authors)),
    ]);
    Ok((About { permissions, ..own.try_into()? }, declared))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(manifest: &str) -> Result<About, Trouble> {
        read(manifest).map(|(about, _)| about)
    }

    #[test]
    fn who_a_plugin_is_comes_from_its_cargo_file() {
        let about = about(
            r#"
            [package]
            name = "night-light"
            version = "1.2.0"
            authors = ["Pip"]

            [package.metadata.plugin]
            icon = "icon.png"
            name = { en = "Night light", es = "Luz de noche" }
            description = { en = "Dims the room" }
            "#,
        )
        .expect("a plugin");
        assert_eq!(
            (about.id.as_str(), about.version.as_str(), about.authors.as_slice()),
            ("night-light", "1.2.0", &["Pip".to_owned()][..])
        );
        assert_eq!((about.name["es"].as_str(), about.icon.as_deref()), ("Luz de noche", Some("icon.png")));
    }

    #[test]
    fn several_plugins_are_found_from_the_folder_that_has_them() {
        let folder = std::env::temp_dir().join(format!("several-plugins-{}", std::process::id()));
        for name in ["clock", "statue"] {
            let own = folder.join(SEVERAL).join(name);
            std::fs::create_dir_all(&own).expect("a folder for the test");
            let manifest = format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n\n{SECTION}\nname = {{ en = \"{name}\" }}\n");
            std::fs::write(own.join(MANIFEST), manifest).expect("a plugin");
        }
        std::fs::create_dir_all(folder.join(SEVERAL).join("notes")).expect("a folder that is not a plugin");
        let ids = |from: &Path| -> Vec<String> {
            Project::all(from).expect("some plugins").into_iter().map(|project| project.about.id).collect()
        };
        assert_eq!(ids(&folder), ["clock", "statue"]);
        assert_eq!(ids(&folder.join(SEVERAL)), ["clock", "statue"]);
        assert_eq!(ids(&folder.join(SEVERAL).join("clock")), ["clock"]);
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
    }

    fn written(authors: &str, own: &str) -> Result<About, String> {
        let manifest =
            format!("[package]\nname = \"x\"\nversion = \"1.1.0\"\nauthors = {authors}\n{SECTION}\nname = {{ en = \"X\" }}\n{own}");
        about(&manifest).map_err(|e| e.to_string())
    }

    #[test]
    fn everything_the_shop_shows_comes_from_the_same_file() {
        let own = r#"
            category = "sounds"
            page = "https://example.com/pip"
            details = { en = """
One line.

Another one.""" }
            [package.metadata.plugin.news]
            "1.1.0" = { en = "It can ring too" }
        "#;
        assert_eq!(written(r#"["Pip"]"#, &own.replace('\n', "\r\n")), written(r#"["Pip"]"#, own), "whatever the editor writes");
        let about = written(r#"["Pip"]"#, own).expect("a plugin");
        assert_eq!((about.category, about.page.as_deref()), (Some(Category::Sounds), Some("https://example.com/pip")));
        assert_eq!((about.details["en"].as_str(), about.news["1.1.0"]["en"].as_str()), ("One line.\n\nAnother one.", "It can ring too"));
    }

    #[test]
    fn a_wrong_field_is_told_with_the_ones_there_are() {
        let category = written("[]", r#"category = "cooking""#).expect_err("a wrong category");
        assert!(category.contains("cooking") && category.contains("chat, rooms, building"), "{category}");
        let field = written("[]", r#"catgory = "chat""#).expect_err("a wrong field");
        assert!(field.contains("catgory") && field.contains("category"), "{field}");
    }

    #[test]
    fn the_author_is_needed_and_never_brings_an_email() {
        let authors = |list: &str| written(list, "").map(|about| about.authors);
        assert_eq!(authors(r#"["Pip <pip@example.com>", "Alma"]"#), Ok(vec!["Pip".into(), "Alma".into()]));
        assert!(authors(r#"["pip@example.com"]"#).is_err_and(|e| e.contains("only the name")));
        let gaps = |list: &str, own: &str| {
            Project { folder: PathBuf::new(), about: written(list, own).expect("a plugin"), declared: Declared::default() }.gaps()
        };
        assert!(gaps("[]", "").iter().any(|gap| gap.contains("authors = [")));
        assert_eq!(gaps(r#"["Pip"]"#, ""), [""; 0]);
        let late = "[package.metadata.plugin.news]\n\"1.0.0\" = { en = \"First\" }";
        assert!(gaps(r#"["Pip"]"#, late)[0].contains("\"1.1.0\" ="));
    }

    #[test]
    fn a_name_that_is_a_path_is_refused_before_anything_is_written_there() {
        for name in ["../../elsewhere", "C:/elsewhere", "/elsewhere", "Night", ""] {
            let manifest = format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n{SECTION}\nname = {{ en = \"X\" }}");
            assert!(about(&manifest).is_err_and(|e| e.to_string().contains("cannot be the name")), "{name}");
        }
    }

    #[test]
    fn a_crate_that_is_not_a_plugin_says_what_it_lacks() {
        let error = about("[package]\nname = \"x\"\nversion = \"1.0.0\"").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(error.contains("package.metadata.plugin"), "{error}");
    }
}
