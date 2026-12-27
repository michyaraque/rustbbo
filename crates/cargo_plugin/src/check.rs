use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::Path;

use plugin_host::{About, Engine, LARGEST_ICON, Machine, Matter, Mistake, Package, picture_size};
use plugins::actions::{Action, Place};
use plugins::hosts;
use plugins::permission::Permission;
use plugins::phrases::MAIN_LANGUAGE;
use plugins::requests::{method_name, method_named};
use plugins::windows::Page;

use crate::declared::Agreement;
use crate::diagnostics::{self, Finding, Told};
use crate::project::Project;
use crate::source::{Source, Text};
use crate::texts::{self, Findings};
use crate::uses::Uses;
use crate::{Trouble, build};

const ICON_SIDE: u32 = 40;
const HOLES: char = '{';

fn places(actions: &[Action]) -> impl Iterator<Item = (&Action, &Place)> {
    actions.iter().flat_map(|action| action.places.iter().map(move |place| (action, place)))
}

fn repeated(actions: &[Action]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let names = places(actions).filter_map(|(_, place)| match place {
        Place::Command(name) => Some(format!("the command :{name}")),
        Place::Key(shortcut) => {
            let held = shortcut.modifier.map(|modifier| format!("{} + ", modifier.name())).unwrap_or_default();
            Some(format!("the key {held}{}", shortcut.key.name()))
        }
        _ => None,
    });
    names.filter(|name| !seen.insert(name.clone())).map(|name| format!("{name} is used twice")).collect()
}

fn unexplained(actions: &[Action]) -> Vec<String> {
    let commands = places(actions).filter(|(action, place)| matches!(place, Place::Command(_)) && action.help.is_empty());
    commands.map(|(action, _)| format!("`{}` needs a line with /// that says what its command does", action.name)).collect()
}

fn misplaced(actions: &[Action]) -> Vec<String> {
    let tabs = places(actions).filter_map(|(action, place)| match place {
        Place::Tab { at, .. } if *at != Page::Settings => Some((action, at)),
        _ => None,
    });
    tabs.map(|(action, at)| format!("`{}` is a page of {}, and only the settings take pages of plugins", action.name, at.name())).collect()
}

fn about_itself(package: &Package) -> Vec<String> {
    let about = &package.about;
    let mut wrong = Vec::new();
    let needed = [("name", &about.name), ("description", &about.description)];
    let given = [("details", &about.details)].into_iter().chain(about.news.values().map(|news| ("news", news)));
    for (what, texts) in needed.into_iter().chain(given.filter(|(_, texts)| !texts.is_empty())) {
        if !texts.contains_key(MAIN_LANGUAGE) {
            wrong.push(format!("its {what} is not written in English: {what} = {{ {MAIN_LANGUAGE} = \"…\" }}"));
        }
    }
    match about.icon.as_deref().map(|icon| (icon, package.image(icon))) {
        None => wrong.push("it has no icon: icon = \"icon.png\"".to_owned()),
        Some((icon, None)) => wrong.push(format!("its icon images/{icon} is missing")),
        Some((icon, Some(bytes))) if bytes.len() > LARGEST_ICON => {
            wrong.push(format!("its icon images/{icon} is larger than {} KB: save it again without its metadata", LARGEST_ICON >> 10));
        }
        Some((icon, Some(bytes))) => match picture_size(bytes) {
            Ok((width, height)) if width.max(height) > ICON_SIDE => {
                wrong.push(format!("its icon images/{icon} has {width} by {height} pixels, and the largest is {ICON_SIDE} by {ICON_SIDE}"));
            }
            Ok(_) => {}
            Err(e) => wrong.push(format!("its icon images/{icon}: {e}")),
        },
    }
    wrong
}

pub fn mistakes(package: &Package, machine: &Machine) -> Vec<String> {
    let actions = &machine.description().actions;
    [about_itself(package), repeated(actions), unexplained(actions), misplaced(actions)].concat()
}

fn lints(project: &Project) -> Result<Verdict, Trouble> {
    let mut cargo = build::cargo(project);
    cargo.args(["clippy", "--quiet", "--no-deps", "--target", build::TARGET, "--message-format"]).arg(diagnostics::format());
    cargo.args(["--", "-D", "clippy::suspicious"]);
    let mut verdict = Verdict::Right;
    let status = diagnostics::follow(cargo, |told| {
        let Told::CompilerMessage { message } = told else { return };
        match message.finding() {
            Some(Finding::Advice(advice)) => note(&advice),
            Some(Finding::Wrong) => {
                verdict = Verdict::Wrong;
                message.show();
            }
            None => {}
        }
    })?;
    Ok(if status.success() { verdict } else { Verdict::Wrong })
}

fn addresses(project: &Project, source: &Source) -> Vec<Mistake> {
    let refused = source.addresses.iter().filter_map(|Text { text, file, line }| {
        let changes = text.split(HOLES).next().unwrap_or_default();
        let is_host_known = changes == text || hosts::host_of(changes).is_ok_and(|host| changes.len() > host.len() + hosts::SCHEME.len());
        let is_missing_the_web = !project.about.permissions.contains_key(Permission::Web.name()) && hosts::host_of(changes).is_ok();
        let why = (is_host_known && !is_missing_the_web).then(|| hosts::refusal(changes, project.about.hosts())).flatten()?;
        Some(Mistake { message: format!("it cannot ask for {text}: {why}"), file: file.clone(), line: *line, matter: Matter::Pages })
    });
    refused.collect()
}

fn named_hosts(source: &Source) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for Text { text, .. } in &source.addresses {
        let known = text.split(HOLES).next().unwrap_or_default();
        let is_whole = known == text || known.strip_prefix(hosts::SCHEME).is_some_and(|rest| rest.contains('/'));
        if let Ok(host) = hosts::host_of(known)
            && is_whole
            && !found.iter().any(|other| other == host)
        {
            found.push(host.to_owned());
        }
    }
    found
}

fn idle_hosts(project: &Project, source: &Source) -> Vec<String> {
    let idle = project.about.hosts().iter().filter(|host| !source.known.iter().any(|text| text.contains(host.as_str())));
    idle.map(|host| format!("nothing in the code names {host}: take it out of the hosts of web if it is not asked for")).collect()
}

fn ways(project: &Project, source: &Source) -> Vec<Mistake> {
    if !project.about.permissions.contains_key(Permission::Web.name()) {
        return Vec::new();
    }
    let network = project.about.network();
    let mut told = BTreeSet::new();
    let mistake =
        |Text { file, line, .. }: &Text, message: String| Mistake { message, file: file.clone(), line: *line, matter: Matter::Pages };
    let methods = source.methods.iter().filter_map(|used| {
        let why = network.method_refusal(method_named(&used.text)?)?;
        Some(mistake(used, format!("it sends {} requests: {why}", used.text)))
    });
    let headers = source.headers.iter().filter_map(|used| {
        let why = network.header_refusal(&used.text)?;
        Some(mistake(used, format!("it writes the header {}: {why}", used.text)))
    });
    methods.chain(headers).filter(|found| told.insert(found.message.clone())).collect()
}

fn idle_ways(project: &Project, source: &Source) -> Vec<String> {
    let Some(web) = project.about.permissions.get(Permission::Web.name()) else { return Vec::new() };
    let methods =
        web.methods.iter().map(|&method| method_name(method)).filter(|name| !source.methods.iter().any(|used| used.text == *name));
    let headers = web.headers.iter().filter(|header| !source.headers.iter().any(|used| used.text.eq_ignore_ascii_case(header)));
    let methods = methods.map(|name| format!("nothing in the code sends {name}: take it out of the methods of web if it is not sent"));
    let headers =
        headers.map(|header| format!("nothing in the code writes {header}: take it out of the headers of web if it is not written"));
    methods.chain(headers).collect()
}

fn agreement(project: &Project, machine: &Machine, source: &Source) -> Agreement {
    project.declared.compare(&project.about.permissions, machine.permissions(), &Uses::of(&project.folder), &named_hosts(source))
}

pub fn findings(project: &Project, program: &[u8]) -> Findings {
    let source = Source::of(&project.folder);
    let mut findings = Findings { wrong: project.declared.flaws.clone(), doubts: Vec::new() };
    if let Ok(machine) = Machine::open(&Engine::default(), program) {
        let Agreement { missing, unused } = agreement(project, &machine, &source);
        findings.wrong.extend(missing);
        findings.doubts.extend(unused);
    }
    let Findings { wrong, doubts } = in_files(project, &source);
    findings.wrong.extend(wrong);
    findings.doubts.extend(doubts);
    findings
}

fn in_files(project: &Project, source: &Source) -> Findings {
    let mut findings = texts::check(&project.folder, source);
    findings.wrong.extend(addresses(project, source));
    findings.wrong.extend(ways(project, source));
    findings
}

pub fn untranslated(project: &Project) -> Result<(), Trouble> {
    for (file, lines) in texts::untranslated(&project.folder, &Source::of(&project.folder)) {
        if lines.is_empty() {
            println!("{file} has everything");
        } else {
            println!("{file} lacks {}:\n{}", lines.len(), lines.join(",\n"));
        }
    }
    Ok(())
}

fn closed(actions: &[Action], source: &Source) -> Vec<String> {
    let alone = actions.iter().filter(|action| matches!(*action.places, [Place::Window { .. }]));
    let forgotten = alone.filter(|action| !source.known.contains(&action.name.to_uppercase().replace('_', " ")));
    let told = forgotten.map(|Action { name, .. }| {
        let (command, opener) = (name.replace('_', "-"), name.to_uppercase());
        format!(
            "nothing opens the window `{name}`: write #[command(\"{command}\")] or #[toolbar(…)] over it, or Self::{opener}.open() where \
             it has to open"
        )
    });
    told.collect()
}

pub fn tests(project: &Project, name: Option<&str>, passed_on: &[String]) -> Result<(), Trouble> {
    let mut cargo = build::cargo(project);
    cargo.args(["test", "--quiet"]).args(name);
    if !passed_on.is_empty() {
        cargo.arg("--").args(passed_on);
    }
    let status = cargo.status().map_err(Trouble::file(Path::new("cargo test")))?;
    if status.success() { Ok(()) } else { Err(Trouble::Plain("its tests did not run, or one does not pass: it is explained above".into())) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Right,
    Wrong,
}

fn note(doubt: &impl Display) {
    println!("  note: {doubt}");
}

fn told(project: &Project, mistakes: &[String]) -> Result<(), Trouble> {
    for mistake in mistakes {
        eprintln!("- {mistake}");
    }
    if mistakes.is_empty() { Ok(()) } else { Err(Trouble::Plain(format!("{} is not ready yet", project.about.id))) }
}

pub fn report(project: &Project) -> Result<(), Trouble> {
    let flaws = project.declared.flaws.iter().map(ToString::to_string);
    told(project, &project.gaps().into_iter().chain(flaws).collect::<Vec<_>>())?;
    let pictures = project.pictures()?;
    tests(project, None, &[])?;
    let verdict = lints(project)?;
    let package = Package::from_bytes(&build::zipped(&build::contents(project, build::program(project)?)?)?)?;
    let machine = Machine::open(&Engine::default(), &package.program)?;
    let source = Source::of(&project.folder);
    let Findings { wrong, doubts } = in_files(project, &source);
    doubts.iter().for_each(note);
    idle_hosts(project, &source).iter().for_each(note);
    idle_ways(project, &source).iter().for_each(note);
    closed(&machine.description().actions, &source).iter().for_each(note);
    let mut mistakes = mistakes(&package, &machine);
    let Agreement { missing, unused } = agreement(project, &machine, &source);
    mistakes.extend(missing.iter().chain(&unused).map(ToString::to_string));
    mistakes.extend(wrong.iter().map(ToString::to_string));
    told(project, &mistakes)?;
    if verdict == Verdict::Wrong {
        return Err(Trouble::Plain(format!("{} is not ready yet", project.about.id)));
    }
    let About { id, version, authors, .. } = &project.about;
    println!(
        "{id} {version} by {} is right ({} KB, {} pictures)",
        authors.join(", "),
        package.program.len().div_ceil(1024),
        pictures.len()
    );
    for &permission in machine.permissions() {
        println!("  {}: {}", permission.name(), permission.description());
        if let Some(why) = project.about.why(permission, MAIN_LANGUAGE) {
            println!("    {why}");
        }
        if let Some(does) = project.about.does(MAIN_LANGUAGE).filter(|_| permission == Permission::Web) {
            println!("    {does}");
        }
    }
    let network = project.about.network();
    for host in &network.hosts {
        println!("  it asks for pages of {host}");
    }
    if !network.hosts.is_empty() {
        println!("  with {}", network.methods.iter().map(|&method| method_name(method)).collect::<Vec<_>>().join(", "));
    }
    if !network.headers.is_empty() {
        println!("  writing {}", network.headers.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use plugins::keys::{Key, Shortcut};

    use super::*;

    fn action(name: &'static str, help: &'static str, places: Vec<Place>) -> Action {
        Action { name: name.into(), help: help.into(), places: places.into(), ..Action::default() }
    }

    #[test]
    fn repeated_keys_and_commands_are_found() {
        let actions = [
            action("a", "", vec![Place::Command("go".into()), Place::Key(Shortcut::new(Key::F6))]),
            action("b", "Goes.", vec![Place::Command("go".into()), Place::Key(Shortcut::new(Key::F6))]),
        ];
        assert_eq!(repeated(&actions), ["the command :go is used twice", "the key F6 is used twice"]);
        assert_eq!(unexplained(&actions).len(), 1);
    }

    #[test]
    fn a_window_that_nothing_opens_is_found() {
        let window = || Place::Window { title: "Notes".into(), width: 300, height: 0, is_resizable: false };
        let actions = [
            action("lost", "", vec![window()]),
            action("one_note", "", vec![window()]),
            action("all", "", vec![window(), Place::Command("notes".into())]),
        ];
        let source =
            Source::from_code("fn go() { Self::ONE_NOTE.open(); } #[cfg(test)] mod tests { fn a() { client.open(Notes::LOST); } }");
        let found = closed(&actions, &source);
        assert!(found.len() == 1 && found[0].contains("`lost`") && found[0].contains("Self::LOST.open()"), "{found:?}");
    }

    #[test]
    fn an_address_whose_host_is_not_said_is_found() {
        let about = r#"{"id":"advice","version":"1.0.0","name":{},"permissions":{"web":{"hosts":["example.com"]}}}"#;
        let about = serde_json::from_str(about).expect("a plugin");
        let mut project = Project { folder: Default::default(), about, declared: Default::default() };
        let code = r#"fn ask() {
            Web.ask("https://api.example.com/advice");
            Web.ask(&format!("https://{host}/advice"));
            Web.ask(&format!("https://example.com/{day}"));
            Web.ask(&format!("https://other.com/{day}"));
            Web.ask("http://example.com");
        }"#;
        let found: Vec<String> = addresses(&project, &Source::from_code(code)).iter().map(ToString::to_string).collect();
        let add = "it cannot ask for https://api.example.com/advice: add \"api.example.com\" to the hosts of web in Cargo.toml";
        assert_eq!((found.len(), &found[0]), (3, &format!("src/lib.rs, line 2: {add}")), "{found:?}");
        assert!(found[1].contains("add \"other.com\"") && found[2].contains("has to start with https://"), "{found:?}");
        assert_eq!(named_hosts(&Source::from_code(code)), ["api.example.com", "example.com", "other.com"]);
        assert_eq!(idle_hosts(&project, &Source::from_code("fn a() {}")).len(), 1);
        project.about.permissions.clear();
        assert_eq!(addresses(&project, &Source::from_code(code)).len(), 1, "that the web is missing is told once, with all its hosts");
    }

    #[test]
    fn a_method_or_a_header_that_the_web_does_not_list_is_found_where_it_is_first_used() {
        let about = r#"{"id":"bot","version":"1.0.0","name":{},"permissions":{"web":{"hosts":["example.com"],"methods":["GET","PATCH"],
            "headers":["Authorization"]}}}"#;
        let project =
            Project { folder: Default::default(), about: serde_json::from_str(about).expect("a plugin"), declared: Default::default() };
        let code = r#"fn go() {
            Web.send("https://example.com/a", &1);
            Web.request(&Request::delete("https://example.com/b").header("X-Api-Key", "k").header("Authorization", "x"));
            Web.request(&Request::delete("https://example.com/c"));
        }"#;
        let source = Source::from_code(code);
        let found: Vec<String> = ways(&project, &source).iter().map(ToString::to_string).collect();
        assert_eq!(
            found,
            [
                "src/lib.rs, line 2: it sends POST requests: write methods = [\"GET\", \"POST\", \"PATCH\"] in the web of Cargo.toml",
                "src/lib.rs, line 3: it sends DELETE requests: write methods = [\"GET\", \"PATCH\", \"DELETE\"] in the web of Cargo.toml",
                "src/lib.rs, line 3: it writes the header X-Api-Key: add \"X-Api-Key\" to the headers of web in Cargo.toml",
            ]
        );
        let idle = idle_ways(&project, &source);
        assert!(idle.len() == 2 && idle[0].contains("sends GET") && idle[1].contains("sends PATCH"), "{idle:?}");
        let quiet = Project { about: serde_json::from_str(r#"{"id":"a","version":"1.0.0","name":{}}"#).expect("a plugin"), ..project };
        assert!(ways(&quiet, &source).is_empty(), "that the web is missing is told with the permissions");
    }

    #[test]
    fn only_the_settings_take_a_page() {
        let tab = |at| Place::Tab { at, label: "Mine".into() };
        assert_eq!(misplaced(&[action("a", "", vec![tab(Page::Settings)]), action("b", "", vec![tab(Page::Help)])]).len(), 1);
    }
}
