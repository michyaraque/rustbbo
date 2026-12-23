//! Writes `docs/plugins/reference.md` and its pages, and `src/needs.rs`, from the code, and fails when they are out of date.

mod book;
mod expand;
mod needs;
mod source;
mod tables;

use std::path::{Path, PathBuf};

use crate::source::Source;

const COMMAND: &str = "cargo test -p plugins --test reference -- --ignored";

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/plugins")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n")
}

#[test]
fn the_reference_says_the_same_as_the_code() {
    let old = book::pages(&Source::read()).into_iter().filter(|page| read(&docs().join(page.path)) != page.text);
    let old: Vec<&str> = old.map(|page| page.path).collect();
    assert!(old.is_empty(), "docs/plugins: {old:?} out of date. Write them again with `{COMMAND}`");
}

#[test]
fn what_each_method_needs_is_known_out_of_the_code() {
    let is_the_same = read(&needs::path()) == needs::written(&Source::read());
    assert!(is_the_same, "src/needs.rs is out of date. Write it again with `{COMMAND}`");
}

#[test]
fn everything_has_a_line_that_says_what_it_is() {
    let pages = book::pages(&Source::read());
    let lines = pages.iter().flat_map(|page| page.text.lines());
    let is_missing =
        |line: &&str| line.starts_with("| `") && line.split(" | ").nth(1).is_some_and(|help| help.trim_matches([' ', '|']).is_empty());
    let missing: Vec<&str> = lines.filter(is_missing).collect();
    assert!(missing.is_empty(), "write a line with `///` over these, the editor shows it:\n{}", missing.join("\n"));
}

#[test]
#[ignore = "it writes the reference"]
fn write_the_reference() {
    let source = Source::read();
    for page in book::pages(&source) {
        std::fs::write(docs().join(page.path), page.text).unwrap_or_else(|e| panic!("{}: {e}", page.path));
    }
    std::fs::write(needs::path(), needs::written(&source)).expect("the source of the needs");
}
