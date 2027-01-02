use super::Told;
use crate::api::Plugins;

const PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);

thread_local! {
    static ASKED: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

fn answer(answer: crate::api::PluginAnswer) -> Told {
    match answer {
        crate::api::PluginAnswer::Waiting(progress) => Told::Later(progress),
        crate::api::PluginAnswer::Done(text) => Told::Fine(text),
        crate::api::PluginAnswer::Wrong(why) => Told::Wrong(why),
    }
}

pub(super) fn search(words: String) -> Told {
    let found = Plugins.search(&words);
    if !found.ready {
        let now = crate::api::Clock.open_for();
        let asked = ASKED.get().unwrap_or(now);
        if now.saturating_sub(asked) < PATIENCE {
            ASKED.set(Some(asked));
            return Told::Later("looking for plugins in the shop".to_owned());
        }
        ASKED.set(None);
        return Told::Wrong("the shop of plugins does not answer".to_owned());
    }
    ASKED.set(None);
    let mut lines = Vec::new();
    if !found.actions.is_empty() {
        lines.push("Installed plugins:".to_owned());
        for action in found.actions {
            let places: Vec<String> = action
                .places
                .iter()
                .map(|place| match place.kind.as_str() {
                    "command" => format!("command :{}", place.name),
                    "menu" => {
                        format!("menu \"{}\"{}", place.name, place.target.as_ref().map(|target| format!(" ({target})")).unwrap_or_default())
                    }
                    "window" => format!("window \"{}\"", place.name),
                    "panel" => format!(
                        "panel \"{}\"{}",
                        place.name,
                        place.target.as_ref().map(|target| format!(" ({target})")).unwrap_or_default()
                    ),
                    other => format!("{other} {}", place.name),
                })
                .collect();
            let parameters: Vec<String> = action
                .parameters
                .iter()
                .map(|parameter| {
                    format!("{}: {}{}", parameter.name, parameter.kind, if parameter.is_optional { " (optional)" } else { "" })
                })
                .collect();
            lines.push(format!(
                "- {}.{} ({}) [{}]: {} — {}{}",
                action.plugin,
                action.action,
                action.plugin_name,
                places.join(", "),
                action.help.trim(),
                if parameters.is_empty() { String::new() } else { format!("Parameters: {}", parameters.join(", ")) },
                ""
            ));
        }
    }
    let offers: Vec<_> = found.offers.into_iter().filter(|offer| !offer.installed).collect();
    if !offers.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push("In the shop, not installed:".to_owned());
        for offer in offers {
            let authors = offer.authors.join(", ");
            let category = offer.category.map(|category| format!(" [{category}]")).unwrap_or_default();
            lines.push(format!(
                "- {} ({}) by {}: {} (version {}){}",
                offer.name, offer.id, authors, offer.description, offer.version, category
            ));
        }
    }
    if lines.is_empty() {
        Told::Fine(format!("No installed plugin action or shop plugin matches \"{words}\"."))
    } else {
        Told::Fine(lines.join("\n"))
    }
}

pub(super) fn run(plugin: String, action: String, words: Option<String>) -> Told {
    let words = words.unwrap_or_default();
    answer(Plugins.run(&plugin, &action, &words))
}

pub(super) fn read(plugin: String, action: String, given: Option<String>) -> Told {
    let given = given.unwrap_or_default();
    answer(Plugins.read(&plugin, &action, &given))
}

pub(super) fn touch(plugin: String, action: String, given: Option<String>, control: u32, change: String) -> Told {
    let given = given.unwrap_or_default();
    answer(Plugins.touch(&plugin, &action, &given, control, &change))
}
