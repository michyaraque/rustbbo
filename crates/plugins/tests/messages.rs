//! Plugins with a mistake on purpose: the error has to be on its line and say what to write.
//!
//! In each file of `messages/`, `//~ words` goes at the end of the line of the mistake.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const MARK: &str = "//~ ";
const RIGHT: &str = "something_right";

struct Case {
    name: String,
    line: usize,
    words: String,
}

fn cases(folder: &Path) -> Vec<Case> {
    let files = folder.read_dir().expect("the plugins with mistakes").flatten().map(|entry| entry.path());
    let mut cases: Vec<Case> = files
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a plugin");
            let name = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let marked = text.lines().enumerate().find_map(|(line, text)| Some((line + 1, text.split_once(MARK)?.1.trim().to_owned())));
            let (line, words) = marked.unwrap_or_default();
            assert!(line > 0 || name == RIGHT, "{name} does not say what its mistake is");
            Case { name, line, words }
        })
        .collect();
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    cases
}

fn workshop(cases: &[Case], folder: &Path) -> PathBuf {
    let shown = |path: &Path| path.display().to_string().replace('\\', "/");
    let own = shown(Path::new(env!("CARGO_MANIFEST_DIR")));
    let mut manifest = format!(
        "[package]\nname = \"messages\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n\n[dependencies]\nplugins = {{ path = \"{own}\" }}\n"
    );
    for Case { name, .. } in cases {
        write!(manifest, "\n[[bin]]\nname = \"{name}\"\npath = \"{name}.rs\"\n").expect("a text");
        std::fs::copy(Path::new(&own).join("tests/messages").join(format!("{name}.rs")), folder.join(format!("{name}.rs")))
            .expect("a copy");
    }
    for file in ["images/icon.png", "views/card.html"] {
        let to = folder.join(file);
        std::fs::create_dir_all(to.parent().expect("it has a folder")).expect("a folder");
        std::fs::copy(Path::new(&own).join("tests/messages").join(file), to).expect("a copy");
    }
    let path = folder.join("Cargo.toml");
    std::fs::write(&path, manifest).expect("a manifest");
    path
}

struct Told {
    case: String,
    lines: Vec<usize>,
    said: String,
    rendered: String,
}

/// What an error says, without the lines of the plugin it shows: those have the words that are looked for.
fn said(message: &Value) -> String {
    let texts = |of: &Value, key: &str| -> Vec<String> {
        of.as_array().into_iter().flatten().filter_map(|one| Some(one[key].as_str()?.to_owned())).collect()
    };
    let own = message["message"].as_str().unwrap_or_default().to_owned();
    [vec![own], texts(&message["spans"], "label"), texts(&message["children"], "message")].concat().join("\n")
}

fn errors(told: &str) -> Vec<Told> {
    let messages = told.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let errors = messages.filter(|told| told["reason"] == "compiler-message" && told["message"]["level"] == "error");
    errors
        .filter_map(|told| {
            let message = &told["message"];
            let spans = message["spans"].as_array()?.iter().filter(|span| span["is_primary"] == true);
            Some(Told {
                case: told["target"]["name"].as_str()?.to_owned(),
                lines: spans.filter_map(|span| Some(span["line_start"].as_u64()? as usize)).collect(),
                said: said(message),
                rendered: message["rendered"].as_str()?.to_owned(),
            })
        })
        .collect()
}

#[test]
fn a_mistake_is_explained_where_it_is() {
    let cases = cases(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages"));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("messages");
    std::fs::create_dir_all(&folder).expect("a folder for the test");
    let manifest = workshop(&cases, &folder);
    let cargo = Command::new(env!("CARGO"))
        .args(["check", "--quiet", "--offline", "--keep-going", "--bins", "--message-format", "json", "--manifest-path"])
        .arg(&manifest)
        .env("CARGO_TARGET_DIR", folder.join("target"))
        .output()
        .expect("cargo runs");
    let errors = errors(&String::from_utf8_lossy(&cargo.stdout));
    assert!(!errors.is_empty(), "{}", String::from_utf8_lossy(&cargo.stderr));
    let mut wrong = String::new();
    for Case { name, line, words } in &cases {
        let own: Vec<_> = errors.iter().filter(|told| told.case == *name).collect();
        let is_right =
            if name == RIGHT { own.is_empty() } else { own.iter().any(|told| told.lines.contains(line) && told.said.contains(words)) };
        if !is_right {
            let told: String = own.iter().map(|told| told.rendered.as_str()).collect();
            write!(wrong, "== {name}: line {line} should say \"{words}\", and there is:\n{told}\n").expect("a text");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}
