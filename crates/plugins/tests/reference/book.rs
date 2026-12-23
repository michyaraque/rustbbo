//! The pages of the reference.

use std::collections::{BTreeMap, BTreeSet};

use plugins::api::{Area, Entry};
use plugins::catalogue::ENUMS;
use plugins::choices::Choices;
use plugins::events::EventKind;
use plugins::packets::{Incoming, Outgoing};
use plugins::permission::Permission;

use crate::source::{Method, Row, Source, Thing};
use crate::tables::{Sheet, code, link, needs};

const MESSAGES: [&str; 2] = ["Incoming", "Outgoing"];
/// What draws and what is drawn on, in the order it is read.
const INTERFACE: [&str; 16] = [
    "Ui",
    "Response",
    "Tab",
    "TextPart",
    "ButtonPart",
    "FieldPart",
    "TogglePart",
    "MenuPart",
    "ImagePart",
    "SectionPart",
    "Image",
    "Opener",
    "Overlay",
    "Place",
    "Shown",
    "Anchor",
];
/// The files with things that are in other pages, or that only the client reads.
const ELSEWHERE: [&str; 15] = [
    "actions", "arrange", "choice", "controls", "fields", "fixed", "given", "mod", "number", "overlay", "response", "settings", "view",
    "widget", "windows",
];
const ITSELF: &str = "This page is written from the code. Do not change it by hand.";

pub struct Page {
    pub path: &'static str,
    pub text: String,
}

struct Heard {
    kind: EventKind,
    /// The method as it is written in a plugin.
    method: String,
    message: String,
    group: String,
}

fn heard(source: &Source) -> Vec<Heard> {
    let methods: BTreeMap<&str, &Method> = source.thing("Events").methods.iter().map(|method| (method.name.as_str(), method)).collect();
    let read = |kind: &EventKind| {
        let written = &methods[kind.name()].row.code;
        let message = written.rsplit(['&', ' ']).next().unwrap_or_default().trim_end_matches(')').to_owned();
        let group = match message.as_str() {
            "Friend" | "FriendRequest" => "friends",
            "RoomSettings" => "my_room",
            "Song" => "notifications",
            "User" => "users",
            own => Some(source.thing(own))
                .filter(|thing| thing.is_event)
                .map(|thing| thing.file.as_str())
                .unwrap_or_else(|| panic!("say in which group of the reference goes the event with `{own}`")),
        };
        let method = format!("fn {}", written.replacen('(', "(&mut self, ", 1));
        Heard { kind: *kind, method, group: group.to_owned(), message }
    };
    EventKind::ALL.iter().map(read).collect()
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn entry(area: Area, entry: &Entry, source: &Source) -> Vec<String> {
    let host = source.thing(&format!("{}Host", area.name()));
    let written = host.methods.iter().find(|method| method.name == entry.name);
    let written = written.unwrap_or_else(|| panic!("`{}.{}` is not in its source", area.name(), entry.name));
    vec![
        code(&format!("{}.{}", area.name(), written.row.code)),
        entry.description.to_owned(),
        needs(&entry.permission.iter().map(|p| p.name()).collect(), ""),
    ]
}

fn calls(source: &Source) -> Page {
    let about = "Every call, by area. An area is a part of the client: write its name, a dot, and the editor lists the rest. \
                 A call with `->` answers at once. One without it is an order. \
                 `impl ToString` takes a text, a `format!(…)` or a number, and `impl Into<Tile>` a `Tile` or its two numbers: `(4, 7)`.";
    let mut sheet = Sheet::titled("Calls", ITSELF);
    sheet.text(about);
    sheet.text(&Area::ALL.iter().map(|area| link(area.name(), "")).collect::<Vec<_>>().join(" · "));
    for area in Area::ALL {
        sheet.title(2, area.name());
        sheet.text(&source.thing(&format!("{}Host", area.name())).help);
        let own = source.things.get(area.name()).into_iter().flat_map(|thing| &thing.methods);
        let own = own
            .map(|method| vec![code(&format!("{}.{}", area.name(), method.row.code)), method.row.help.clone(), needs(&method.needs, "")]);
        sheet.table(&["Call", "What it does", "Permission"], own.chain(area.entries().iter().map(|call| entry(*area, call, source))));
    }
    Page { path: "reference/calls.md", text: sheet.finish() }
}

fn events(source: &Source) -> Page {
    let about = "Every method you can write in `#[events] impl Events for …`. With `&mut` it has not happened yet: `cancel()` \
                 stops it, and the fields that say so can be changed. With `&` it already happened.";
    let heard = heard(source);
    let groups: BTreeSet<&str> = heard.iter().map(|event| event.group.as_str()).collect();
    let mut sheet = Sheet::titled("Events", ITSELF);
    sheet.text(about);
    for group in &groups {
        let names = heard.iter().filter(|event| event.group == *group).map(|event| link(event.kind.name(), ""));
        sheet.text(&format!("**{}**: {}", capital(group), names.collect::<Vec<_>>().join(", ")));
    }
    for group in groups {
        sheet.title(2, &format!("{} events", capital(group)));
        for event in heard.iter().filter(|event| event.group == group) {
            sheet.title(3, event.kind.name());
            sheet.text(&format!("```\n{}\n```", event.method));
            let thing = source.thing(&event.message);
            assert_eq!(thing.is_cancellable, event.kind.can_be_changed(), "`{}` and its event do not say the same", event.message);
            let can = if thing.is_cancellable { " `cancel()` stops it." } else { "" };
            let needed = event.kind.permission().map(|permission| format!(" Permission: {}.", link(permission.name(), "permissions.md")));
            sheet.text(&format!("{}{can}{}", event.kind.description(), needed.unwrap_or_default()));
            if thing.is_event {
                sheet.rows("Field", &thing.fields);
                sheet.methods(&event.message, &thing.methods.iter().collect::<Vec<_>>());
            } else {
                sheet.text(&format!("It receives a {}.", link(&event.message, "things.md")));
            }
        }
    }
    let others = source.things.iter().filter(|(name, thing)| {
        let is_message = heard.iter().any(|event| event.message == **name);
        thing.is_event && !is_message && !is_choice(name) && !["Events", "Listens", "Cancel"].contains(&name.as_str())
    });
    sheet.title(2, "Inside the events");
    others.for_each(|(name, thing)| describe(&mut sheet, name, thing, 3));
    Page { path: "reference/events.md", text: sheet.finish() }
}

fn is_choice(name: &str) -> bool {
    ENUMS.iter().any(|list| list.name == name)
}

fn describe(sheet: &mut Sheet, name: &str, thing: &Thing, level: usize) {
    sheet.title(level, name);
    sheet.text(&thing.help);
    let also: Vec<String> =
        SHARED.iter().filter(|shared| thing.traits.contains(**shared)).map(|shared| link(shared, "things.md")).collect();
    if !also.is_empty() {
        sheet.text(&format!("It also has the methods of {}.", also.join(" and ")));
    }
    let (constants, variants): (Vec<Row>, Vec<Row>) = thing.variants.iter().cloned().partition(|row| row.code.contains("::"));
    sheet.rows("One of", &variants);
    sheet.rows("Constant", &constants);
    sheet.rows("Field", &thing.fields);
    let mut kinds: Vec<&Option<String>> = thing.methods.iter().map(|method| &method.only).collect();
    kinds.dedup();
    for only in kinds {
        if let Some(only) = only {
            sheet.text(&format!("Only for `{}`:", only.to_lowercase()));
        }
        sheet.methods(name, &thing.methods.iter().filter(|method| method.only == *only).collect::<Vec<_>>());
    }
}

/// The traits whose methods several things share.
const SHARED: [&str; 2] = ["InRoom", "Painted"];

fn things(source: &Source) -> Page {
    let is_area = |name: &str| Area::ALL.iter().any(|area| area.name() == name || name.strip_suffix("Host") == Some(area.name()));
    let shown: Vec<_> = source
        .things
        .iter()
        .filter(|(name, thing)| {
            let is_elsewhere = thing.file.is_empty() || thing.is_event || ELSEWHERE.contains(&thing.file.as_str());
            !is_elsewhere && !is_area(name) && !is_choice(name) && !name.ends_with("Call") && *name != "Shortcut"
        })
        .collect();
    let mut sheet = Sheet::titled("The things of the client", ITSELF);
    sheet.text(
        "What the calls and the events give you, with its fields and what can be done with it. A thing is a picture of the moment when \
         you asked: it does not change on its own.",
    );
    sheet.text(&shown.iter().map(|(name, _)| link(name, "")).collect::<Vec<_>>().join(" · "));
    shown.iter().for_each(|(name, thing)| describe(&mut sheet, name, thing, 2));
    Page { path: "reference/things.md", text: sheet.finish() }
}

fn interface(source: &Source) -> Page {
    let mut sheet = Sheet::titled("Windows and drawings", ITSELF);
    sheet.text("What a method with `ui: &mut Ui` or `over: &mut Overlay` can use.");
    sheet.text(&INTERFACE.iter().map(|name| link(name, "")).collect::<Vec<_>>().join(" · "));
    INTERFACE.iter().for_each(|name| describe(&mut sheet, name, source.thing(name), 2));
    Page { path: "reference/interface.md", text: sheet.finish() }
}

fn choices(source: &Source) -> Page {
    let listed: Vec<&Choices> = ENUMS.iter().filter(|list| !MESSAGES.contains(&list.name)).collect();
    let mut sheet = Sheet::titled("Choices", ITSELF);
    sheet.text(
        "Every enum. All of them have `ALL`, a list with every choice, and `name()` and `description()`. They can be settings, and \
         `ui.choice` and `ui.radio` show them.",
    );
    sheet.text(&listed.iter().map(|list| link(list.name, "")).collect::<Vec<_>>().join(" · "));
    for list in listed {
        sheet.title(2, list.name);
        sheet.text(list.description);
        let methods = source.things.get(list.name).map(|thing| thing.methods.as_slice()).unwrap_or_default();
        sheet.methods(list.name, &methods.iter().collect::<Vec<_>>());
        let rows = list.choices.iter().map(|choice| vec![code(&format!("{}::{}", list.name, choice.name)), choice.description.to_owned()]);
        sheet.table(&["Choice", "What it is"], rows);
    }
    Page { path: "reference/choices.md", text: sheet.finish() }
}

fn messages(source: &Source) -> Page {
    let mut sheet = Sheet::titled("Messages", ITSELF);
    sheet.text("The messages of `#[packets(…)]`, `block()` and `send(…)`. A plugin can see and stop the ones with a \\* behind, but not change them or send them.");
    let names = |list: &mut dyn Iterator<Item = (&'static str, bool)>| {
        list.map(|(name, is_fixed)| format!("`{name}`{}", if is_fixed { "\\*" } else { "" })).collect::<Vec<_>>().join(", ")
    };
    for (name, listed) in [
        ("Incoming", names(&mut Incoming::ALL.iter().map(|name| (name.name(), name.is_fixed())))),
        ("Outgoing", names(&mut Outgoing::ALL.iter().map(|name| (name.name(), name.is_fixed())))),
    ] {
        sheet.title(2, name);
        sheet.text(ENUMS.iter().find(|list| list.name == name).map(|list| list.description).unwrap_or_default());
        let methods = source.things.get(name).map(|thing| thing.methods.as_slice()).unwrap_or_default();
        sheet.methods(name, &methods.iter().filter(|method| method.name != "name").collect::<Vec<_>>());
        sheet.text(&listed);
    }
    describe(&mut sheet, "Fields", source.thing("Fields"), 2);
    Page { path: "reference/messages.md", text: sheet.finish() }
}

fn permissions(source: &Source) -> Page {
    let mut sheet = Sheet::titled("Permissions", ITSELF);
    sheet.text(
        "What a plugin has to write in the `permissions` of its `Cargo.toml` when it uses one of these calls or events, and what the \
         player reads about it before turning it on. What is not here needs none. [Permissions and limits](../limits.md#permissions) \
         tells how to write them.",
    );
    let heard = heard(source);
    for permission in Permission::ALL {
        sheet.title(2, permission.name());
        sheet.text(permission.description());
        let calls = Area::ALL.iter().flat_map(|area| {
            let calls = area.entries().iter().filter(|entry| entry.permission == Some(*permission));
            calls.map(|entry| format!("[`{0}.{1}`](calls.md#{2})", area.name(), entry.name, area.name().to_lowercase()))
        });
        let calls: Vec<String> = calls.collect();
        let events: Vec<String> = heard
            .iter()
            .filter(|event| event.kind.permission() == Some(*permission))
            .map(|event| link(event.kind.name(), "events.md"))
            .collect();
        for (what, list) in [("Calls", calls), ("Events", events)] {
            if !list.is_empty() {
                sheet.text(&format!("{what}: {}.", list.join(", ")));
            }
        }
    }
    Page { path: "reference/permissions.md", text: sheet.finish() }
}

fn places(source: &Source) -> Page {
    let mut sheet = Sheet::titled("Places and attributes", ITSELF);
    sheet.text("What is written over a struct, a field or a method.");
    sheet.title(2, "Where a method appears");
    sheet.text("Inside `#[actions] impl …`. A method can have several.");
    sheet.table(&["Place", "What it does"], source.places.iter().map(|row| vec![row.code.clone(), row.help.clone()]));
    sheet.title(2, "What a method can receive");
    sheet.text("After `&mut self`, or after the `ui` when it draws.");
    sheet.rows("Type", &source.given);
    sheet.title(2, "The rest");
    sheet.table(&["Name", "What it does"], source.macros.iter().map(|row| vec![code(&row.code), row.help.clone()]));
    sheet.title(2, "What a plugin and each of its parts can do with their settings");
    sheet.text("`self.settings()` is about the whole plugin, and `self.look.settings()` only about the part `look`.");
    sheet.methods("self", &source.thing("Settings").methods.iter().collect::<Vec<_>>());
    Page { path: "reference/places.md", text: sheet.finish() }
}

fn testing(_: &Source) -> Page {
    let source = Source::of_the_tests();
    let mut sheet = Sheet::titled("The pretend client", ITSELF);
    sheet.text("What a test of a plugin uses: `use plugins::testing::Client;`.");
    ["Client", "Window"].iter().for_each(|name| describe(&mut sheet, name, source.thing(name), 2));
    Page { path: "reference/testing.md", text: sheet.finish() }
}

fn front(source: &Source) -> Page {
    let mut sheet =
        Sheet::titled("Reference", "Everything the API has. These pages are written from the code, so they are never behind it.");
    let count = |thing: usize, what: &str| format!("{thing} {what}");
    let calls = Area::ALL.iter().map(|area| area.entries().len()).sum();
    let rows = [
        ("calls", "Calls", count(calls, "calls in ") + &count(Area::ALL.len(), "areas: what you can ask of the client")),
        ("events", "Events", count(EventKind::ALL.len(), "events: what you can listen to, change and stop")),
        ("places", "Places and attributes", "where a method appears and what goes over a struct or a field".to_owned()),
        ("interface", "Windows and drawings", "the controls of a window and what is drawn over the room".to_owned()),
        ("things", "Things", "users, furni, rooms, looks…: their fields and what can be done with them".to_owned()),
        ("choices", "Choices", count(ENUMS.len() - MESSAGES.len(), "enums: sounds, keys, bubbles, windows…")),
        ("permissions", "Permissions", count(Permission::ALL.len(), "permissions and what needs each one")),
        ("messages", "Messages", count(Incoming::ALL.len() + Outgoing::ALL.len(), "messages between the client and the hotel")),
        ("testing", "The pretend client", "what the tests of a plugin can do and ask".to_owned()),
    ];
    sheet.table(&["Page", "What it has"], rows.map(|(file, title, about)| vec![format!("[{title}](reference/{file}.md)"), about]));
    sheet.title(2, "Areas");
    let area = |area: &Area| {
        let page = format!("reference/calls.md#{}", area.name().to_lowercase());
        vec![format!("[{}]({page})", area.name()), source.thing(&format!("{}Host", area.name())).help.clone()]
    };
    sheet.table(&["Area", "What it is"], Area::ALL.iter().map(area));
    Page { path: "reference.md", text: sheet.finish() }
}

pub fn pages(source: &Source) -> Vec<Page> {
    [front, calls, events, places, interface, things, choices, permissions, messages, testing].map(|page| page(source)).into()
}
