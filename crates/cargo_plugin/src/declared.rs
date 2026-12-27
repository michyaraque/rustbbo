use std::collections::BTreeMap;

use plugin_host::{Matter, Mistake, Reason, Texts};
use plugins::api::Method;
use plugins::permission::Permission;
use plugins::phrases::{LANGUAGES, MAIN_LANGUAGE};
use plugins::requests::{self, METHODS, method_name, method_named};
use toml::Value;

use crate::uses::{Use, Uses};

pub const FIELD: &str = "permissions";
const PLUGIN: &str = "[package.metadata.plugin]";
const TABLE: &str = "[package.metadata.plugin.permissions]";
const OF_ONE: &str = "[package.metadata.plugin.permissions.";
const WEB: &str = "[package.metadata.plugin.permissions.web]";
const MANIFEST: &str = "Cargo.toml";
const HOSTS: &str = "hosts";
const DOES: &str = "does";
const METHODS_FIELD: &str = "methods";
const HEADERS: &str = "headers";
const BLANK: &str = "…";
const SLIPS: usize = 3;

pub type Permissions = BTreeMap<String, Reason>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Form {
    #[default]
    Nothing,
    List,
    InlineTable,
    Table,
}

#[derive(Debug, Default)]
pub struct Declared {
    form: Form,
    manifest: String,
    pub flaws: Vec<Mistake>,
}

#[derive(Debug, Default)]
pub struct Agreement {
    pub missing: Vec<Mistake>,
    pub unused: Vec<Mistake>,
}

fn quoted(names: &[&str]) -> String {
    names.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ")
}

fn told(names: &[&str]) -> String {
    match names {
        [names @ .., last] if !names.is_empty() => format!("{} and {last}", names.join(", ")),
        _ => names.concat(),
    }
}

fn plain(name: &str) -> String {
    let mut plain = String::with_capacity(name.len() + 2);
    for letter in name.trim().chars() {
        let begins_a_word = letter.is_uppercase() && plain.ends_with(char::is_lowercase);
        if begins_a_word {
            plain.push('_');
        }
        plain.extend(if matches!(letter, '-' | ' ') { "_".chars().collect() } else { letter.to_lowercase().collect::<Vec<_>>() });
    }
    plain
}

fn meant(name: &str) -> Option<&'static str> {
    let name = plain(name);
    let names = Permission::ALL.iter().map(|permission| permission.name());
    let far = names.map(|known| (strsim::osa_distance(known, &name), known)).min();
    far.filter(|(far, known)| *far <= known.len().div_ceil(SLIPS).min(SLIPS)).map(|(_, known)| known)
}

fn unknown(name: &str) -> String {
    let suggested = meant(name).map(|known| format!(" Did you mean {known}?")).unwrap_or_default();
    let known: Vec<&str> = Permission::ALL.iter().map(|permission| permission.name()).collect();
    format!("there is no permission \"{name}\".{suggested} There are: {}", known.join(", "))
}

fn names(list: &[Value]) -> Option<Vec<String>> {
    list.iter().map(|value| value.as_str().map(str::to_owned)).collect()
}

fn method_of(name: &str) -> Result<Method, String> {
    method_named(name).ok_or_else(|| match method_named(&name.to_ascii_uppercase()) {
        Some(method) => format!("write the method {name} in capitals: \"{}\"", method_name(method)),
        None => format!("{name} is not a method of a request. There are: {}", METHODS.map(method_name).join(", ")),
    })
}

fn does_of(name: &str, value: &Value) -> Result<Texts, String> {
    let example = format!("{DOES} = {{ {MAIN_LANGUAGE} = \"{BLANK}\" }}");
    let table = match value {
        Value::String(does) => return Err(format!("say in which language it is: {DOES} = {{ {MAIN_LANGUAGE} = \"{does}\" }}")),
        Value::Table(table) => table,
        _ => return Err(format!("what {name} does there is a text in each language: {example}")),
    };
    let mut does = Texts::new();
    for (language, value) in table {
        match value.as_str() {
            Some(text) if LANGUAGES.contains(&language.as_str()) => drop(does.insert(language.clone(), text.to_owned())),
            _ => {
                return Err(format!(
                    "{DOES} of {name} takes a text in each language, such as {example}. There are: {}",
                    LANGUAGES.join(", ")
                ));
            }
        }
    }
    if does.contains_key(MAIN_LANGUAGE) { Ok(does) } else { Err(format!("what {name} does there is not written in English: {example}")) }
}

fn reason(name: &str, value: &Value) -> Result<Reason, String> {
    let example = format!("{name} = true or, better, why it needs it: {name} = {{ {MAIN_LANGUAGE} = \"{BLANK}\" }}");
    let table = match value {
        Value::Boolean(true) => return Ok(Reason::default()),
        Value::Boolean(false) => return Err(format!("take the line of {name} out: what is not written is not asked for")),
        Value::String(why) => return Err(format!("say in which language it is: {name} = {{ {MAIN_LANGUAGE} = \"{why}\" }}")),
        Value::Table(table) => table,
        _ => return Err(format!("write {example}")),
    };
    let mut reason = Reason::default();
    for (key, value) in table {
        match (key.as_str(), value) {
            (HOSTS, Value::Array(hosts)) if hosts.iter().all(Value::is_str) => reason.hosts = names(hosts).unwrap_or_default(),
            (HOSTS, _) => return Err(format!("the hosts of {name} are a list: {HOSTS} = [\"example.com\"]")),
            (DOES, does) => reason.does = does_of(name, does)?,
            (METHODS_FIELD, Value::Array(methods)) if methods.iter().all(Value::is_str) => {
                reason.methods = names(methods).unwrap_or_default().iter().map(|method| method_of(method)).collect::<Result<_, _>>()?;
            }
            (METHODS_FIELD, _) => return Err(format!("the methods of {name} are a list: {METHODS_FIELD} = [\"GET\", \"POST\"]")),
            (HEADERS, Value::Array(headers)) if headers.iter().all(Value::is_str) => reason.headers = names(headers).unwrap_or_default(),
            (HEADERS, _) => return Err(format!("the headers of {name} are a list: {HEADERS} = [\"Authorization\"]")),
            (language, Value::String(why)) if LANGUAGES.contains(&language) => {
                reason.why.insert(language.to_owned(), why.clone());
            }
            (language, _) if LANGUAGES.contains(&language) => return Err(format!("the reason of {name} is a text: write {example}")),
            _ if name == Permission::Web.name() => {
                let known = [HOSTS, METHODS_FIELD, HEADERS, DOES].join(", ");
                return Err(format!(
                    "{name} has something called {key}. It has {known} and the reason in each language: {}",
                    LANGUAGES.join(", ")
                ));
            }
            _ => return Err(format!("{name} has something called {key}, which is not a language. There are: {}", LANGUAGES.join(", "))),
        }
    }
    if !reason.why.is_empty() && !reason.why.contains_key(MAIN_LANGUAGE) {
        return Err(format!("the reason of {name} is not written in English: {name} = {{ {MAIN_LANGUAGE} = \"{BLANK}\" }}"));
    }
    reason.check(name).map_err(|e| format!("{name}: {e}"))?;
    if let Some(header) = reason.headers.iter().find(|header| requests::is_own_header(header)) {
        return Err(format!("every request may write {header}: take it out of the {HEADERS} of {name}"));
    }
    Ok(reason)
}

fn is_unsaid(texts: &Texts) -> bool {
    texts.get(MAIN_LANGUAGE).is_none_or(|text| !text.chars().any(char::is_alphabetic))
}

fn entry(permission: Permission, hosts: &[String]) -> String {
    let name = permission.name();
    if permission != Permission::Web {
        return format!("{name} = true");
    }
    let hosts: Vec<&str> = if hosts.is_empty() { vec!["example.com"] } else { hosts.iter().map(String::as_str).collect() };
    format!("{name} = {{ {HOSTS} = [{}], {MAIN_LANGUAGE} = \"{BLANK}\", {DOES} = {{ {MAIN_LANGUAGE} = \"{BLANK}\" }} }}", quoted(&hosts))
}

impl Declared {
    pub fn read(own: &mut toml::Table, manifest: &str) -> (Self, Permissions) {
        let written = own.remove(FIELD);
        let form = match &written {
            None => Form::Nothing,
            Some(Value::Table(_)) if manifest.lines().any(|line| line.starts_with(TABLE) || line.starts_with(OF_ONE)) => Form::Table,
            Some(Value::Table(_)) => Form::InlineTable,
            Some(_) => Form::List,
        };
        let mut declared = Self { form, manifest: manifest.to_owned(), flaws: Vec::new() };
        let mut permissions = Permissions::new();
        match written {
            None => {}
            Some(Value::Array(names)) if names.iter().all(Value::is_str) => {
                for name in names.iter().filter_map(Value::as_str) {
                    if permissions.contains_key(name) {
                        declared.blame(Some(name), format!("{name} is written twice"));
                    }
                    declared.add(&mut permissions, name, Ok(Reason::default()));
                }
            }
            Some(Value::Table(table)) => {
                for (name, value) in &table {
                    declared.add(&mut permissions, name, reason(name, value));
                }
            }
            Some(_) => declared.blame(None, format!("the permissions are a list of names: {FIELD} = [\"chat\", \"walk\"]")),
        }
        if let Some(hosts) = own.remove(HOSTS) {
            declared.blame(
                None,
                format!("the hosts go with the permission that asks for them: write web = {{ {HOSTS} = {hosts} }} under {TABLE}"),
            );
        }
        (declared, permissions)
    }

    fn add(&mut self, permissions: &mut Permissions, name: &str, reason: Result<Reason, String>) {
        if Permission::of(name).is_none() {
            return self.blame(Some(name), unknown(name));
        }
        let is_web_without_hosts = name == Permission::Web.name() && reason.as_ref().is_ok_and(|reason| reason.hosts.is_empty());
        if is_web_without_hosts {
            let entry = entry(Permission::Web, &[]);
            self.blame(
                Some(name),
                format!("say which pages {name} asks for: write {entry} under {TABLE}, with the rest of the permissions"),
            );
        }
        let is_read = reason.is_ok();
        let reason = reason.unwrap_or_else(|why| {
            self.blame(Some(name), why);
            Reason::default()
        });
        if is_read
            && !is_web_without_hosts
            && name == Permission::Web.name()
            && let Some(unsaid) = self.unexplained(&reason)
        {
            self.blame(Some(name), unsaid);
        }
        permissions.insert(name.to_owned(), reason);
    }

    fn unexplained(&self, web: &Reason) -> Option<String> {
        let why = (is_unsaid(&web.why), format!("{MAIN_LANGUAGE} = \"{BLANK}\""));
        let does = (is_unsaid(&web.does), format!("{DOES} = {{ {MAIN_LANGUAGE} = \"{BLANK}\" }}"));
        let missing = match (why.0, does.0) {
            (false, false) => return None,
            (true, true) => "why it needs the internet and what it does there",
            (true, false) => "why it needs the internet",
            (false, true) => "what it does there",
        };
        let lines: Vec<String> = [why, does].into_iter().filter(|(is_missing, _)| *is_missing).map(|(_, line)| line).collect();
        let place = if self.manifest.lines().any(|line| line.trim_start().starts_with(WEB)) {
            format!("under {WEB}, write, in place of {BLANK}:\n{}", lines.join("\n"))
        } else {
            format!("inside web = {{ … }}, write, in place of {BLANK}: {}", lines.join(", "))
        };
        Some(format!("web has to tell the player, in your words, {missing}: {place}"))
    }

    fn blame(&mut self, name: Option<&str>, message: String) {
        let flaw = self.mistake(name, message);
        self.flaws.push(flaw);
    }

    fn mistake(&self, name: Option<&str>, message: String) -> Mistake {
        Mistake { message, file: MANIFEST.to_owned(), line: self.line_of(name), matter: Matter::Permissions }
    }

    fn line_of(&self, name: Option<&str>) -> u32 {
        let is_first = |line: &str| line.starts_with(FIELD) || line.starts_with(TABLE) || line.starts_with(OF_ONE);
        let lines = || (1..).zip(self.manifest.lines().map(str::trim_start));
        let Some((first, _)) = lines().find(|(_, line)| is_first(line)) else {
            return lines().find(|(_, line)| line.starts_with(PLUGIN)).map_or(1, |(at, _)| at);
        };
        let Some(name) = name else { return first };
        let is_begun_by = |line: &str| line.strip_prefix(name).is_some_and(|rest| rest.trim_start().starts_with(['=', '.']));
        let has =
            |line: &str| line.split(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != '-').any(|word| word == name);
        let inside = || lines().skip_while(|(at, _)| *at < first);
        let found = inside().find(|(_, line)| is_begun_by(line)).or_else(|| inside().find(|(_, line)| has(line)));
        found.map_or(first, |(at, _)| at)
    }

    fn correction(&self, used: &[Permission], missing: &[Permission], hosts: &[String]) -> String {
        let entries = |permissions: &[Permission]| permissions.iter().map(|&one| entry(one, hosts)).collect::<Vec<_>>();
        match self.form {
            Form::Table => format!("under {TABLE}, write:\n{}", entries(missing).join("\n")),
            Form::InlineTable => format!("inside of {FIELD} = {{ … }}, write: {}", entries(missing).join(", ")),
            Form::Nothing | Form::List if used.contains(&Permission::Web) => {
                let instead = if self.form == Form::List { format!(" instead of {FIELD} = […]") } else { String::new() };
                format!("at the end of {MANIFEST}{instead}, write:\n{TABLE}\n{}", entries(used).join("\n"))
            }
            Form::Nothing | Form::List => format!("under {PLUGIN}, write:\n{}", self.list(used)),
        }
    }

    fn list(&self, used: &[Permission]) -> String {
        format!("{FIELD} = [{}]", quoted(&used.iter().map(|permission| permission.name()).collect::<Vec<_>>()))
    }

    pub fn compare(&self, permissions: &Permissions, used: &[Permission], uses: &Uses, hosts: &[String]) -> Agreement {
        let mut used = used.to_vec();
        used.sort_by_key(|permission| permission.name());
        let missing: Vec<Permission> = used.iter().copied().filter(|one| !permissions.contains_key(one.name())).collect();
        let mut agreement = Agreement::default();
        if !missing.is_empty() {
            let names: Vec<&str> = missing.iter().map(|permission| permission.name()).collect();
            let message = format!("it uses {}, and does not say so: {}", told(&names), self.correction(&used, &missing, hosts));
            agreement.missing.push(self.mistake(None, message));
        }
        agreement.missing.extend(missing.iter().map(|&permission| {
            let name = permission.name();
            match uses.first(permission) {
                Some(Use { what, file, line, .. }) => Mistake {
                    message: format!("{what} needs the permission {name}"),
                    file: file.clone(),
                    line: *line,
                    matter: Matter::Permissions,
                },
                None => self.mistake(None, format!("no line of src was found that asks for {name}: \"{}\"", permission.description())),
            }
        }));
        let is_used = |name: &str| used.iter().any(|permission| permission.name() == name);
        for name in permissions.keys().filter(|name| !is_used(name)) {
            let message = match self.form {
                _ if used.is_empty() => format!("nothing in the plugin uses {name}: take the permissions out"),
                Form::List if missing.is_empty() => format!("nothing in the plugin uses {name}: write {}", self.list(&used)),
                _ => format!("nothing in the plugin uses {name}: take it out"),
            };
            agreement.unused.push(self.mistake(Some(name), message));
        }
        agreement
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "[package]\nname = \"x\"\n\n[package.metadata.plugin]\nicon = \"icon.png\"\n";

    fn read(own: &str) -> (Declared, Permissions) {
        let manifest = format!("{HEAD}{own}\n");
        let mut table: toml::Table = toml::from_str(&manifest).expect("it is TOML");
        let own = ["package", "metadata", "plugin"]
            .iter()
            .fold(&mut table, |table, name| table.get_mut(*name).and_then(Value::as_table_mut).expect("a table"));
        Declared::read(own, &manifest)
    }

    fn flaws(own: &str) -> Vec<String> {
        read(own).0.flaws.iter().map(ToString::to_string).collect()
    }

    fn compared(own: &str, used: &[Permission], hosts: &[&str]) -> [Vec<String>; 2] {
        let (declared, permissions) = read(own);
        let uses = Uses::from_code("fn go() {\n    Me.walk((1, 2));\n}");
        let hosts: Vec<String> = hosts.iter().map(|&host| host.to_owned()).collect();
        let Agreement { missing, unused } = declared.compare(&permissions, used, &uses, &hosts);
        [missing, unused].map(|found| found.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn a_list_and_a_table_say_the_same() {
        let (list, listed) = read("permissions = [\"chat\", \"walk\"]");
        let (table, tabled) = read("\n[package.metadata.plugin.permissions]\nchat = true\nwalk = true");
        let (_, inline) = read("permissions = { chat = true, walk = true }");
        assert_eq!((&listed, &listed, listed.len()), (&tabled, &inline, 2));
        assert_eq!((list.flaws.len(), table.flaws.len(), read("").1.len()), (0, 0, 0));
        let why = read(
            "[package.metadata.plugin.permissions]\nwalk = { en = \"To follow you\", es = \"Para seguirte\" }\n\
             web = { hosts = [\"example.com\"], en = \"To read the prices\", does = { en = \"Reads the prices of the day\" } }",
        );
        assert_eq!((why.0.flaws, why.1["walk"].why["es"].as_str(), why.1["web"].hosts.len()), (Vec::new(), "Para seguirte", 1));
    }

    #[test]
    fn a_name_that_does_not_exist_says_which_one_was_meant_and_lists_them() {
        for (written, known) in [
            ("wlak", "walk"),
            ("Walk", "walk"),
            ("RoomSettings", "room_settings"),
            ("room-settings", "room_settings"),
            ("trades", "trade"),
            ("read clipboard", "read_clipboard"),
        ] {
            let found = flaws(&format!("permissions = [\"chat\", \"{written}\"]"));
            assert!(found.len() == 1 && found[0].contains(&format!("Did you mean {known}?")), "{found:?}");
            assert!(found[0].starts_with("Cargo.toml, line 6: ") && found[0].contains("walk, click, furni"), "{found:?}");
        }
        assert!(!flaws("permissions = [\"camera\"]")[0].contains("Did you mean"));
    }

    #[test]
    fn what_is_badly_written_says_how_it_is_written_and_where() {
        let table = |line: &str| flaws(&format!("\n[package.metadata.plugin.permissions]\nchat = true\n{line}"));
        for (line, told) in [
            ("walk = \"To follow you\"", "walk = { en = \"To follow you\" }"),
            ("walk = false", "take the line of walk out"),
            ("walk = 3", "walk = true"),
            ("walk = { es = \"Para seguirte\" }", "not written in English"),
            ("walk = { why = \"To follow you\" }", "called why, which is not a language"),
            ("walk = { en = \"See example.com\" }", "cannot lead anywhere"),
            ("walk = { hosts = [\"example.com\"] }", "only web has them"),
            ("walk = { does = { en = \"It walks\" } }", "walk has does, and only web has them"),
            ("web = true", "web = { hosts = [\"example.com\"], en = \"…\", does = { en = \"…\" } }"),
            ("web = { hosts = \"example.com\" }", "are a list"),
            ("web = { hosts = [\"https://example.com\"] }", "is not the name of a host"),
            ("web = { hosts = [\"example.com\"] }", "in your words, why it needs the internet and what it does there: inside web = { … }"),
            ("web = { hosts = [\"example.com\"], en = \"To read\", does = \"It reads\" }", "does = { en = \"It reads\" }"),
            ("web = { hosts = [\"example.com\"], methods = [\"get\"] }", "write the method get in capitals: \"GET\""),
            ("web = { hosts = [\"example.com\"], methods = [\"HEAD\"] }", "There are: GET, POST, PUT, PATCH, DELETE"),
            ("web = { hosts = [\"example.com\"], methods = \"GET\" }", "methods = [\"GET\", \"POST\"]"),
            ("web = { hosts = [\"example.com\"], headers = [\"Accept\"] }", "every request may write Accept"),
            ("web = { hosts = [\"example.com\"], headers = [\"Cookie\"] }", "Cookie is not a header that a plugin can write"),
            ("web = { hosts = [\"example.com\"], why = \"To read\" }", "It has hosts, methods, headers, does and the reason"),
        ] {
            let found = table(line);
            assert!(found.len() <= 2 && found.iter().any(|flaw| flaw.contains(told)), "{line}: {found:?}");
            assert!(found.iter().all(|flaw| flaw.starts_with("Cargo.toml, line 9: ")), "{found:?}");
        }
        assert!(flaws("permissions = \"chat\"")[0].contains("[\"chat\", \"walk\"]"));
        assert!(flaws("permissions = [\"chat\", \"chat\"]")[0].contains("twice"));
        assert!(flaws("hosts = [\"example.com\"]")[0].contains("web = { hosts = [\"example.com\"] }"));
    }

    #[test]
    fn what_is_missing_says_what_to_write_and_what_asks_for_it() {
        let both = [Permission::Walk, Permission::Chat];
        let [missing, unused] = compared("permissions = [\"chat\"]", &both, &[]);
        let write = "Cargo.toml, line 6: it uses walk, and does not say so: under [package.metadata.plugin], write:\npermissions = [\"chat\", \"walk\"]";
        assert_eq!((missing, unused.len()), (vec![write.to_owned(), "src/lib.rs, line 2: `Me.walk` needs the permission walk".into()], 0));
        let [missing, _] = compared("", &both, &[]);
        assert!(missing[0].starts_with("Cargo.toml, line 4: it uses chat and walk, and") && missing[0].ends_with("[\"chat\", \"walk\"]"));
        assert!(missing[1].contains("asks for chat: \"Read what is said"), "{missing:?}");
        let [missing, _] = compared("\n[package.metadata.plugin.permissions]\nchat = { en = \"To hear\" }", &both, &[]);
        assert!(missing[0].ends_with("under [package.metadata.plugin.permissions], write:\nwalk = true"), "{missing:?}");
        let [missing, _] = compared("permissions = { chat = true }", &both, &[]);
        assert!(missing[0].ends_with("inside of permissions = { … }, write: walk = true"), "{missing:?}");
    }

    #[test]
    fn the_web_is_written_with_the_hosts_of_the_code() {
        let used = [Permission::Web, Permission::Chat];
        let [missing, _] = compared("permissions = [\"chat\"]", &used, &["example.com", "api.example.com"]);
        let section = "[package.metadata.plugin.permissions]\nchat = true\n\
                       web = { hosts = [\"example.com\", \"api.example.com\"], en = \"…\", does = { en = \"…\" } }";
        assert!(missing[0].ends_with(&format!("at the end of Cargo.toml instead of permissions = […], write:\n{section}")), "{missing:?}");
        assert!(read(&format!("\n{}", section.replace(BLANK, "Words of the author"))).0.flaws.is_empty(), "what it says is right");
        let blank = read(&format!("\n{section}")).0.flaws;
        assert!(blank.len() == 1 && blank[0].to_string().contains("in place of …"), "the blanks are not words: {blank:?}");
    }

    #[test]
    fn the_web_says_in_its_own_section_why_it_is_needed_and_what_it_does_there() {
        let (declared, permissions) = read(
            "\n[package.metadata.plugin.permissions.web]\nhosts = [\"discord.com\"]\nmethods = [\"GET\", \"POST\", \"PATCH\", \"DELETE\"]\n\
             headers = [\"Authorization\"]\nen = \"To keep a copy of your chats\"\n\
             does = { en = \"Posts each message in a channel\", es = \"Publica cada mensaje en un canal\" }",
        );
        let web = &permissions["web"];
        assert_eq!(declared.flaws, Vec::new());
        assert_eq!(
            (web.methods.len(), web.headers.as_slice(), web.does["es"].as_str()),
            (4, ["Authorization".to_owned()].as_slice(), "Publica cada mensaje en un canal")
        );
        let unsaid = flaws("\n[package.metadata.plugin.permissions.web]\nhosts = [\"discord.com\"]\nen = \"…\"");
        let write = "under [package.metadata.plugin.permissions.web], write, in place of …:\nen = \"…\"\ndoes = { en = \"…\" }";
        assert!(unsaid.len() == 1 && unsaid[0].starts_with("Cargo.toml, line 7: ") && unsaid[0].ends_with(write), "{unsaid:?}");
        let half = flaws("\n[package.metadata.plugin.permissions.web]\nhosts = [\"discord.com\"]\nen = \"To keep a copy\"");
        assert!(half[0].contains("in your words, what it does there") && half[0].ends_with("of …:\ndoes = { en = \"…\" }"), "{half:?}");
    }

    #[test]
    fn what_is_not_used_is_not_asked_for() {
        let [missing, unused] = compared("permissions = [\"chat\", \"walk\"]", &[Permission::Chat], &[]);
        assert_eq!(
            (missing.len(), unused),
            (0, vec!["Cargo.toml, line 6: nothing in the plugin uses walk: write permissions = [\"chat\"]".into()])
        );
        let [_, unused] = compared("\n[package.metadata.plugin.permissions]\nchat = true\nwalk = true", &[Permission::Chat], &[]);
        assert_eq!(unused, ["Cargo.toml, line 9: nothing in the plugin uses walk: take it out"]);
        assert!(compared("permissions = [\"walk\"]", &[], &[])[1][0].ends_with("take the permissions out"));
    }
}
