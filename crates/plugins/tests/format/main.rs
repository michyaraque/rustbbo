mod shapes;

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use plugins::api::Call;
use plugins::events::{Event, Packed};
use plugins::message::{Input, Output};
use plugins::packets::{Incoming, Outgoing};
use plugins::permission::Permission;
use plugins::ui::Figure;
use plugins::wire::Shapes;
use plugins::{ADDITIONS, API};
use serde::de::DeserializeOwned;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LAST_WITHOUT_PLUGINS: &str = "1.0.";
const UPDATE: &str = "UPDATE_FORMAT";
const HOW: &str = "UPDATE_FORMAT=1 cargo test -p plugins --test format";

#[derive(Debug, Clone, Copy)]
enum Way {
    /// From the plugin. It can grow: one built before does not say the new things.
    Asked,
    /// To the plugin, in an event. Its enums can grow: one built before does not hear an event it cannot read.
    Heard,
    /// To the plugin, in an answer. It cannot grow: one built before would break.
    Told,
}

struct Format {
    way: Way,
    shapes: shapes::Shapes,
    lines: Vec<String>,
}

impl Format {
    fn of(way: Way, visit: impl FnOnce(&mut Self)) -> Vec<String> {
        let mut format = Self { way, shapes: shapes::Shapes::default(), lines: Vec::new() };
        visit(&mut format);
        let Self { shapes, mut lines, .. } = format;
        lines.extend(shapes.lines().into_iter().map(|line| format!("{way:?} {line}")));
        lines
    }
}

impl Shapes for Format {
    fn shape<T: DeserializeOwned>(&mut self, name: &str) {
        self.lines.push(format!("{:?} {name} -> {}", self.way, self.shapes.of::<T>()));
    }
}

fn format_now() -> Vec<String> {
    let asked = Format::of(Way::Asked, |format| {
        format.shape::<Call>("call");
        format.shape::<Output<Packed>>("answer");
        format.shape::<Vec<Figure>>("canvas");
    });
    let told = Format::of(Way::Told, |format| {
        format.shape::<Input<Packed>>("message");
        Call::replies(format);
    });
    let heard = Format::of(Way::Heard, Event::messages);
    let packets = (0..).zip(Incoming::ALL).map(|(at, name): (u16, _)| format!("Asked Incoming[{at}] {}", name.name()));
    let sent = (0..).zip(Outgoing::ALL).map(|(at, name): (u16, _)| format!("Asked Outgoing[{at}] {}", name.name()));
    let permissions = Permission::ALL.iter().map(|permission| format!("Asked permission {}", permission.name()));
    let lines: BTreeSet<_> = asked.into_iter().chain(told).chain(heard).chain(packets).chain(sent).chain(permissions).collect();
    lines.iter().map(|line| as_it_travels(line)).collect()
}

struct Published {
    client: String,
    api: u32,
    additions: u32,
    lines: BTreeSet<String>,
}

fn as_it_travels(line: &str) -> String {
    line.replace("[u8]", "bytes")
}

fn written(lines: &[String]) -> String {
    let mut text = format!("{VERSION} {API} {ADDITIONS}\n");
    lines.iter().for_each(|line| writeln!(text, "{line}").expect("a text can always grow"));
    text
}

fn read(text: &str) -> Option<Published> {
    let mut lines = text.lines();
    let mut head = lines.next()?.split(' ');
    let (client, api, additions) = (head.next()?.to_owned(), head.next()?.parse().ok()?, head.next()?.parse().ok()?);
    Some(Published { client, api, additions, lines: lines.map(as_it_travels).collect() })
}

fn reaches_who_asked(line: &str) -> bool {
    ["Told EventKind[", "Told PacketName[", "Told Change[5] Slot", "Told Change[6] Canvas", "Told Change[7] Seen", "Told Change[8] Key", "Told Change[9] Moved", "Told Change[10] Submitted", "Told Change[11] Worn", "Told Input[9] Tool", "Told Input[10] StopTool"].iter().any(|start| line.starts_with(start))
}

fn is_addition(line: &str, before: &BTreeSet<String>) -> bool {
    if !line.starts_with("Told") || reaches_who_asked(line) || line.contains(" -> ") {
        return true;
    }
    let owner = line.split(['[', ' ']).nth(1).unwrap_or_default();
    !before.iter().any(|old| old.starts_with(&format!("Told {owner}[")) || old.starts_with(&format!("Told {owner} ")))
}

fn advice(published: &Published, now: &[String], api: u32, additions: u32) -> Result<(), String> {
    let lines: BTreeSet<_> = now.iter().cloned().collect();
    let lost = published.lines.iter().find(|line| !lines.contains(*line));
    let added: Vec<_> = now.iter().filter(|line| !published.lines.contains(*line)).collect();
    let broken = lost.or_else(|| added.iter().copied().find(|line| !is_addition(line, &published.lines)));
    match broken {
        Some(line) if api == published.api => Err(format!(
            "the plugins people have would break: `{line}` is not as in the client {}. Put new things at the end of their list, or, \
             if it has to change, raise `API` and leave `ADDITIONS` at 0",
            published.client
        )),
        None if !added.is_empty() && (api, additions) <= (published.api, published.additions) => {
            Err(format!("the API has gained `{}` since the client {}: raise `ADDITIONS`", added[0], published.client))
        }
        _ => Ok(()),
    }
}

#[test]
fn the_plugins_people_have_go_on_working() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/format/published.txt");
    let now = format_now();
    let published = std::fs::read_to_string(&path).ok().and_then(|text| read(&text));
    if let Some(published) = &published {
        advice(published, &now, API, ADDITIONS).unwrap_or_else(|advice| panic!("{advice}"));
    }
    if std::env::var_os(UPDATE).is_some() {
        std::fs::write(&path, written(&now)).expect("the format can be written");
        return;
    }
    let is_written = published.map_or(VERSION.starts_with(LAST_WITHOUT_PLUGINS), |published| published.client == VERSION);
    assert!(is_written, "the client {VERSION} is about to be published: keep its format with `{HOW}`");
}

#[test]
fn a_file_travels_the_same_byte_by_byte_and_whole() {
    let file: Vec<u8> = (0..=u8::MAX).cycle().take(1_000).collect();
    let whole = Some(serde_bytes::ByteBuf::from(file.clone()));
    let travelled = plugins::wire::encode(&Some(&file));
    assert_eq!(plugins::wire::encode(&whole), travelled);
    assert_eq!(plugins::wire::decode(&travelled), Some(whole));
}

#[cfg(test)]
mod advice_tests {
    use super::*;

    const BEFORE: [&str; 5] =
        ["Asked Call[0] Walk Unit", "Told Color Struct", "Told Sound[0] Bell Unit", "Told EventKind[0] Walk Unit", "Heard walk -> Color"];

    fn with(change: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
        let mut lines: Vec<_> = BEFORE.map(str::to_owned).into();
        change(&mut lines);
        lines
    }

    fn told(now: &[String], api: u32, additions: u32) -> Result<(), String> {
        let lines = BEFORE.map(str::to_owned).into();
        advice(&Published { client: "2.0.0".into(), api: 1, additions: 3, lines }, now, api, additions)
    }

    #[test]
    fn what_an_old_plugin_does_not_see_only_raises_the_additions() {
        for new in ["Asked Call[1] Run Unit", "Told EventKind[1] Run Unit", "Heard run -> Speed", "Heard Part[1] Sky", "Told Speed Struct"]
        {
            let now = with(|lines| lines.push(new.into()));
            assert!(told(&now, 1, 3).is_err_and(|advice| advice.contains("raise `ADDITIONS`")), "{new}");
            assert_eq!(told(&now, 1, 4), Ok(()), "{new}");
        }
        assert_eq!(told(&with(|_| ()), 1, 3), Ok(()));
    }

    #[test]
    fn what_an_old_plugin_would_misread_raises_the_version() {
        let moved = with(|lines| lines[0] = "Asked Call[0] Run Unit".into());
        let gone = with(|lines| drop(lines.remove(1)));
        let grown = with(|lines| lines.push("Told Sound[1] Horn Unit".into()));
        for now in [moved, gone, grown] {
            assert!(told(&now, 1, 9).is_err_and(|advice| advice.contains("raise `API`")), "{now:?}");
            assert_eq!(told(&now, 2, 0), Ok(()));
        }
    }
}
