use plugins::api::{PluginAction, PluginAnswer, PluginOffer, PluginSearch, PluginsHost};
use plugins::permission::Permission;
use plugins::rhythm::Rhythm;

use super::Desk;
use crate::modules::client_plugins::plugin_tools::Call;
use crate::search::fuzzy::{self, Query};

const MOST_OFFERS: usize = 20;
const MOST_ACTIONS: usize = 80;

pub(super) fn search(offers: &[PluginOffer], words: &str) -> Vec<PluginOffer> {
    if words.trim().is_empty() {
        return offers.iter().take(MOST_OFFERS).cloned().collect();
    }
    let mut query = Query::new(words);
    let mut found: Vec<(fuzzy::Match, &PluginOffer)> = offers
        .iter()
        .filter_map(|offer| {
            let authors = offer.authors.join(" ");
            let rank = query.find_in([offer.name.as_str(), offer.id.as_str()], [offer.description.as_str(), &authors])?;
            Some((rank, offer))
        })
        .collect();
    fuzzy::keep_best(&mut found);
    found.sort_by_cached_key(|(rank, offer)| (*rank, offer.name.to_lowercase(), offer.id.clone()));
    found.into_iter().take(MOST_OFFERS).map(|(_, offer)| offer.clone()).collect()
}

fn search_actions(actions: &[PluginAction], words: &str) -> Vec<PluginAction> {
    let tokens: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    if tokens.is_empty() {
        return actions.iter().take(MOST_ACTIONS).cloned().collect();
    }
    actions
        .iter()
        .filter(|action| {
            let places: String = action.places.iter().map(|place| format!("{} {}", place.kind, place.name)).collect::<Vec<_>>().join(" ");
            let parameters: String =
                action.parameters.iter().map(|parameter| format!("{} {}", parameter.name, parameter.kind)).collect::<Vec<_>>().join(" ");
            let haystack = format!("{} {} {} {} {} {}", action.plugin, action.plugin_name, action.action, action.help, places, parameters)
                .to_lowercase();
            tokens.iter().all(|token| haystack.contains(token))
        })
        .take(MOST_ACTIONS)
        .cloned()
        .collect()
}

impl Desk<'_, '_> {
    fn can_use_plugins(&self) -> bool {
        self.kept.reach.permissions.contains(&Permission::Plugins)
    }

    fn may_act_in_tools(&self) -> bool {
        matches!(self.kept.rhythm, None | Some(Rhythm::Automated | Rhythm::Once))
    }

    fn tool_call(&mut self, call: Call, acts: bool) -> PluginAnswer {
        if !self.can_use_plugins() {
            return PluginAnswer::Wrong("this plugin may not use other plugins".to_owned());
        }
        if acts && !self.may_act_in_tools() {
            return PluginAnswer::Wrong("not done: the player has to allow acting first, with Ai.automate".to_owned());
        }
        let caller = self.package.about.id.clone();
        let now = self.ctx.time();
        self.ctx.state.plugin_tools.call(&caller, call, now)
    }
}

impl PluginsHost for Desk<'_, '_> {
    fn search(&mut self, words: &str) -> PluginSearch {
        if !self.can_use_plugins() {
            return PluginSearch::default();
        }
        let ready = self.ctx.state.plugin_shop.ready;
        if !ready {
            self.ctx.state.plugin_tools.wants_shop = true;
        }
        let own = self.package.about.id.as_str();
        let actions =
            search_actions(&self.ctx.state.plugin_tools.actions, words).into_iter().filter(|action| action.plugin != own).collect();
        PluginSearch { ready, actions, offers: if ready { search(&self.ctx.state.plugin_shop.offers, words) } else { Vec::new() } }
    }

    fn run(&mut self, plugin: &str, action: &str, words: &str) -> PluginAnswer {
        self.tool_call(Call::Run { plugin: plugin.to_owned(), action: action.to_owned(), words: words.to_owned() }, true)
    }

    fn read(&mut self, plugin: &str, action: &str, given: &str) -> PluginAnswer {
        self.tool_call(Call::Read { plugin: plugin.to_owned(), action: action.to_owned(), given: given.to_owned() }, false)
    }

    fn touch(&mut self, plugin: &str, action: &str, given: &str, control: u32, change: &str) -> PluginAnswer {
        self.tool_call(
            Call::Touch {
                plugin: plugin.to_owned(),
                action: action.to_owned(),
                given: given.to_owned(),
                control,
                change: change.to_owned(),
            },
            true,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugins::api::{PluginParameter, PluginPlace};

    fn offer(id: &str, name: &str, description: &str, authors: &[&str]) -> PluginOffer {
        PluginOffer {
            id: id.to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            authors: authors.iter().map(|author| (*author).to_owned()).collect(),
            version: "1.0.0".to_owned(),
            category: None,
            installed: false,
        }
    }

    fn action(plugin: &str, action: &str, help: &str, place: &str) -> PluginAction {
        PluginAction {
            plugin: plugin.to_owned(),
            plugin_name: plugin.to_owned(),
            action: action.to_owned(),
            help: help.to_owned(),
            places: vec![PluginPlace { kind: "command".to_owned(), name: place.to_owned(), target: None }],
            parameters: vec![PluginParameter { name: "furni".to_owned(), kind: "a furni".to_owned(), is_optional: false }],
        }
    }

    #[test]
    fn it_searches_names_descriptions_and_authors_and_keeps_the_best() {
        let offers = [
            offer("night-light", "Night light", "Turns the room dark when it is late", &["Pip"]),
            offer("wired-box", "Wired box", "Shows what the wired of the room does", &["Ada"]),
        ];
        let names = |words: &str| search(&offers, words).into_iter().map(|offer| offer.id).collect::<Vec<_>>();
        assert_eq!(names("dark"), ["night-light"]);
        assert_eq!(names("Pip"), ["night-light"]);
        assert_eq!(names("wired"), ["wired-box"]);
        assert_eq!(names("zzzz"), Vec::<String>::new());
        assert_eq!(names(""), ["night-light", "wired-box"]);
    }

    #[test]
    fn what_installed_plugins_can_do_is_searched_by_help_place_and_parameters() {
        let actions = [
            action("furni-price", "show", "Show what a furni costs", "price"),
            action("robosort", "sort", "Sort the stack of a furni", "sort"),
        ];
        let names = |words: &str| search_actions(&actions, words).into_iter().map(|action| action.action).collect::<Vec<_>>();
        assert_eq!(names("costs"), ["show"]);
        assert_eq!(names("price"), ["show"]);
        assert_eq!(names("furni"), ["show", "sort"]);
        assert_eq!(names("nothing"), Vec::<String>::new());
    }
}
