//! Compiles every Rust example of the guide and runs the tests they have.
//!
//! Each page becomes a module with the same path and the same lines, where only the examples are left. That is why the
//! compiler names the page and the line of the document that is wrong.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use crate::pages::{FENCE, Page, root, written};

const RUST: &str = "rust";
const IMPORTS: &str = "use plugins::prelude::*;";
const ITEMS: [&str; 5] = ["use ", "struct ", "enum ", "impl ", "const "];
const PLACES: [&str; 9] =
    ["#[key(", "#[command(", "#[menu(", "#[toolbar(", "#[every(", "#[window(", "#[settings]", "#[panel(", "#[overlay"];
const ICON: &str = "crates/cargo_plugin/template/images/icon.png";
const MANIFEST: &str = r#"[package]
name = "guide"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
path = "lib.rs"

[dependencies]
serde = { version = "1", features = ["derive"] }
plugins = { path = '{plugins}' }

[workspace]
"#;

/// How an example is written, which says what has to be around it.
#[derive(Debug, PartialEq, Eq)]
enum Shape {
    /// A whole plugin, or a part of one that stands on its own.
    Items,
    /// Methods with a place over them, or the `Ui` they draw on.
    Actions,
    /// Methods of `Events`.
    Events,
    /// Some lines of a method, which can use a `user`, a `furni`, the `ui` and what is `over` the room.
    Lines,
}

fn shape(code: &[&str]) -> Shape {
    let starts_with = |words: &[&str]| code.iter().any(|line| words.iter().any(|word| line.starts_with(word)));
    if starts_with(&ITEMS) {
        Shape::Items
    } else if starts_with(&PLACES) {
        Shape::Actions
    } else if starts_with(&["fn "]) {
        Shape::Events
    } else {
        Shape::Lines
    }
}

fn around(shape: &Shape) -> (&'static str, &'static str) {
    match shape {
        Shape::Items => ("", ""),
        Shape::Actions => ("#[plugin] struct Example; #[actions] impl Example {", "}"),
        Shape::Events => ("#[plugin] struct Example; #[events] impl Events for Example {", "}"),
        Shape::Lines => ("fn example(user: User, furni: Furni, ui: &mut Ui, over: &mut Overlay) {", "}"),
    }
}

/// The page with its examples and nothing else, each one in its line, and the files it shows by their path.
fn compiled(page: &Page) -> (String, BTreeMap<String, String>) {
    let (mut code, mut files) = (String::new(), BTreeMap::new());
    let mut lines = page.text.lines().enumerate();
    while let Some((at, line)) = lines.next() {
        let Some(about) = line.strip_prefix(FENCE) else {
            code.push('\n');
            continue;
        };
        let block: Vec<&str> = lines.by_ref().map(|(_, line)| line).take_while(|line| *line != FENCE).collect();
        let (language, file) = about.split_once(' ').unwrap_or((about, ""));
        if language == RUST {
            let (before, after) = around(&shape(&block));
            let _ = write!(code, "mod line_{} {{ {IMPORTS} {before}\n{}\n{after} }}\n", at + 1, block.join("\n"));
        } else {
            code.push_str(&"\n".repeat(block.len() + 2));
            if !file.is_empty() {
                files.insert(file.to_owned(), block.join("\n"));
            }
        }
    }
    (code, files)
}

fn put(path: &Path, bytes: &[u8]) {
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return;
    }
    let folder = path.parent().expect("a file is in a folder");
    std::fs::create_dir_all(folder).and_then(|()| std::fs::write(path, bytes)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

#[test]
fn every_example_compiles() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("guide");
    let mut files = BTreeMap::new();
    let mut modules = String::from("#![allow(warnings)]\n");
    for (number, page) in written().iter().enumerate() {
        let (code, shown) = compiled(page);
        let _ = write!(modules, "#[path = \"{}\"]\nmod page_{number};\n", page.path);
        put(&folder.join(&page.path), code.as_bytes());
        for (file, text) in shown {
            let before = files.insert(file.clone(), text.clone());
            assert!(before.is_none_or(|before| before == text), "{}: {file} is shown twice with different contents", page.path);
        }
    }
    for (file, text) in &files {
        put(&folder.join(file), text.as_bytes());
    }
    put(&folder.join("images/icon.png"), &std::fs::read(root().join(ICON)).expect("the icon of a new plugin"));
    put(&folder.join("lib.rs"), modules.as_bytes());
    put(&folder.join("Cargo.toml"), MANIFEST.replace("{plugins}", env!("CARGO_MANIFEST_DIR")).as_bytes());
    if !folder.join("Cargo.lock").exists() {
        put(&folder.join("Cargo.lock"), &std::fs::read(root().join("Cargo.lock")).expect("the versions of the client"));
    }
    let checked = Command::new(env!("CARGO"))
        .args(["test", "--quiet", "--lib", "--color", "never", "--target-dir"])
        .arg(folder.join("target"))
        .current_dir(&folder)
        .output()
        .expect("cargo builds the examples");
    let told = [checked.stdout, checked.stderr].concat();
    assert!(checked.status.success(), "an example of the guide is wrong:\n\n{}", String::from_utf8_lossy(&told));
}

#[test]
fn an_example_stays_in_its_line_and_gets_what_it_lacks() {
    let text =
        "# Title\n\n```rust\nuser.hide();\n```\n\n```json texts/es.json\n{}\n```\n```rust\n#[key(Key::F6)]\nfn a(&mut self) {}\n```\n";
    let (code, files) = compiled(&Page { path: "x.md".into(), text: text.into() });
    let lines: Vec<&str> = code.lines().collect();
    assert_eq!((lines.len(), lines[3], lines[11]), (13, "user.hide();", "fn a(&mut self) {}"));
    assert!(lines[2].starts_with("mod line_3 {") && lines[2].contains("user: User") && lines[9].contains("#[actions]"));
    assert_eq!(files["texts/es.json"], "{}");
    assert_eq!(shape(&["fn walk(&mut self, step: &mut Walk) {", "}"]), Shape::Events);
    assert_eq!(shape(&["#[plugin]", "struct A;"]), Shape::Items);
}
