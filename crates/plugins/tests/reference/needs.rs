//! The permissions each method needs, for `cargo plugin check` to say which line of a plugin asks for one.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use plugins::permission::Permission;

use crate::source::Source;

const HEAD: &str = "\
//! Which permissions each method of an area or of a thing needs, to find the line of a plugin that asks for one.
//!
//! This file is written from the code. Do not change it by hand: `cargo test -p plugins --test reference -- --ignored`.

use crate::permission::Permission;

/// The area or the thing, its method and what it needs.
pub const NEEDS: &[(&str, &str, &[Permission])] = &[
";

pub fn path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/needs.rs")
}

/// The trait of an area is the area: `MeHost` is written `Me`.
fn owner(name: &str) -> &str {
    name.strip_suffix("Host").unwrap_or(name)
}

pub fn written(source: &Source) -> String {
    let areas = plugins::api::Area::ALL.iter().flat_map(|area| {
        let needing = area.entries().iter().filter_map(|entry| Some((entry.name.to_owned(), vec![entry.permission?])));
        needing.map(|(method, needs)| (area.name().to_owned(), method, needs))
    });
    let methods = source.things.iter().flat_map(|(name, thing)| {
        let needing = thing.methods.iter().filter(|method| !method.needs.is_empty());
        needing.map(|method| {
            (owner(name).to_owned(), method.name.clone(), method.needs.iter().filter_map(|need| Permission::of(need)).collect())
        })
    });
    let mut rows: Vec<(String, String, Vec<Permission>)> = areas.chain(methods).collect();
    rows.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    rows.dedup_by(|a, b| (&a.0, &a.1) == (&b.0, &b.1));
    let mut text = HEAD.to_owned();
    for (owner, method, needs) in rows {
        let needs: Vec<String> = needs.iter().map(|need| format!("Permission::{need:?}")).collect();
        let _ = writeln!(text, "    (\"{owner}\", \"{method}\", &[{}]),", needs.join(", "));
    }
    text + "];\n"
}
