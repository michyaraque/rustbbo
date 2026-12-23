use std::path::Path;

use plugin_host::is_id;

use crate::{Trouble, author, files};

const FILES: [(&str, &str); 5] = [
    ("Cargo.toml", include_str!("../template/Cargo.toml.txt")),
    ("src/lib.rs", include_str!("../template/src/lib.rs")),
    ("texts/es.json", include_str!("../template/texts/es.json")),
    ("README.md", include_str!("../template/README.md")),
    (".gitignore", "/target\n/dist\n/shot.png\n"),
];
const ICON: &[u8] = include_bytes!("../template/images/icon.png");

fn title(name: &str) -> String {
    let text = name.replace('-', " ");
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn type_name(name: &str) -> String {
    name.split('-').map(title).collect()
}

fn is_valid(name: &str) -> bool {
    is_id(name) && name.starts_with(|c: char| c.is_ascii_lowercase())
}

fn filled(text: &str, name: &str, author: &str) -> String {
    let author = toml::Value::String(author.to_owned()).to_string();
    text.replace("{{author}}", &author).replace("{{name}}", name).replace("{{title}}", &title(name)).replace("PluginName", &type_name(name))
}

pub fn create(name: &str, author: Option<String>) -> Result<(), Trouble> {
    if !is_valid(name) {
        return Err(Trouble::Plain(format!("{name} cannot be the name: use lower case letters, numbers and dashes, such as night-light")));
    }
    let folder = Path::new(name);
    if folder.exists() {
        return Err(Trouble::Plain(format!("there is already something called {name} here")));
    }
    let author = author::find(name, author)?;
    for (file, text) in FILES {
        files::write(&folder.join(file), filled(text, name, &author).as_bytes())?;
    }
    files::write(&folder.join("images/icon.png"), ICON)?;
    println!("{name} is ready. Go into the folder and run: cargo plugin dev");
    Ok(())
}

#[cfg(test)]
mod tests {
    use plugins::permission::Permission;

    use super::*;
    use crate::uses::Uses;

    #[test]
    fn the_names_of_a_plugin_come_from_one() {
        assert_eq!((title("night-light"), type_name("night-light")), ("Night light".to_owned(), "NightLight".to_owned()));
        assert!(is_valid("night-light2"));
        for name in ["", "Night", "../up", "2night", "night-", "night light"] {
            assert!(!is_valid(name), "{name}");
        }
    }

    #[test]
    fn nothing_is_left_to_fill() {
        for (file, text) in FILES {
            let text = filled(text, "night-light", "Pip");
            assert!(!text.contains("{{") && !text.contains("PluginName"), "{file}");
        }
    }

    #[test]
    fn a_new_plugin_declares_what_its_sample_uses() {
        let uses = Uses::from_code(&filled(FILES[1].1, "night-light", "Pip"));
        let used: Vec<&str> = Permission::ALL.iter().filter(|&&one| uses.first(one).is_some()).map(|one| one.name()).collect();
        let manifest: toml::Table = toml::from_str(&filled(FILES[0].1, "night-light", "Pip")).expect("its Cargo.toml");
        let declared = manifest["package"]["metadata"]["plugin"]["permissions"].as_array().expect("a list");
        assert_eq!(declared.iter().filter_map(toml::Value::as_str).collect::<Vec<_>>(), used);
    }

    #[test]
    fn a_new_plugin_says_who_made_it_from_the_first_moment() {
        for author in ["Pip", r#"Pip "the\" Builder"#] {
            let folder = std::env::temp_dir().join(format!("new-plugin-{}", std::process::id()));
            std::fs::create_dir_all(&folder).expect("a folder");
            std::fs::write(folder.join(FILES[0].0), filled(FILES[0].1, "night-light", author)).expect("its Cargo.toml");
            let project = crate::project::Project::open(&folder).expect("a plugin");
            assert_eq!((project.about.authors.as_slice(), project.gaps().len()), (&[author.to_owned()][..], 0));
            std::fs::remove_dir_all(&folder).expect("the folder of the test");
        }
    }
}
