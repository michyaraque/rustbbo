use std::collections::BTreeSet;

use assets::gamedata::Variables;
use assets::replacements::Values;

use super::Plugins;
use crate::host::{Ctx, Event};

const MOST_VARIABLES: usize = 200;
const LONGEST_NAME: usize = 200;
const LONGEST_VALUE: usize = 10_000;
const ENDS_OF_AN_ADDRESS: [char; 8] = ['/', '?', '#', ' ', ',', ';', '"', '\n'];
const BARE_SCHEMES: [&str; 2] = ["http:", "https:"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableChange {
    pub name: String,
    pub value: Option<String>,
}

fn hosts_in(value: &str) -> BTreeSet<String> {
    let value = value.replace('\\', "/").to_lowercase();
    let mut hosts = BTreeSet::new();
    if BARE_SCHEMES.iter().any(|scheme| value.ends_with(scheme)) {
        hosts.insert(String::new());
    }
    let mut rest = value.as_str();
    while let Some(at) = [rest.find("//"), rest.find(":/")].into_iter().flatten().min() {
        rest = rest[at..].trim_start_matches([':', '/']);
        let host = rest.split(ENDS_OF_AN_ADDRESS).next().unwrap_or_default();
        hosts.insert(host.to_owned());
        rest = &rest[host.len()..];
    }
    hosts
}

fn refusal(variables: &Variables, own: &Values, declared: &[String]) -> Option<String> {
    let hosts: BTreeSet<String> = own.values().flat_map(|value| hosts_in(&variables.expand(value))).collect();
    let is_of_the_hotel = |host: &str| variables.own_values().any(|value| value.contains("//") && hosts_in(value).contains(host));
    let stranger = hosts.into_iter().find(|host| host.is_empty() || !declared.contains(host) && !is_of_the_hotel(host))?;
    Some(if stranger.is_empty() {
        "the address has no host".to_owned()
    } else {
        format!("the hotel does not use {stranger}: add it to the hosts of web in Cargo.toml")
    })
}

fn too_much(own: &Values, name: &str, value: &str) -> Option<String> {
    if name.is_empty() || name.len() > LONGEST_NAME || value.len() > LONGEST_VALUE {
        return Some(format!("a name has up to {LONGEST_NAME} letters and a value up to {LONGEST_VALUE}"));
    }
    (own.len() >= MOST_VARIABLES && !own.contains_key(name))
        .then(|| format!("a plugin changes {MOST_VARIABLES} external variables at most"))
}

fn put(own: &mut Values, name: &str, value: Option<String>) -> Option<String> {
    match value {
        Some(value) => own.insert(name.to_owned(), value),
        None => own.remove(name),
    }
}

impl Plugins {
    pub(super) fn change_variable(&mut self, ctx: &mut Ctx, index: usize, change: VariableChange) {
        let VariableChange { name, value } = change;
        let own = &mut self.running[index].variables;
        if own.get(&name) == value.as_ref() {
            return;
        }
        if let Some(why) = value.as_ref().and_then(|value| too_much(own, &name, value)) {
            return self.refuse_variable(ctx, index, &name, &why);
        }
        let before = put(own, &name, value);
        let is_changed = self.share_variables(ctx);
        let plugin = &self.running[index];
        let variables = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.variables);
        match variables.and_then(|variables| refusal(variables, &plugin.variables, &plugin.reach().network.hosts)) {
            None => self.are_variables_new |= is_changed,
            Some(why) => {
                put(&mut self.running[index].variables, &name, before);
                self.share_variables(ctx);
                self.refuse_variable(ctx, index, &name, &why);
            }
        }
    }

    fn refuse_variable(&self, ctx: &Ctx, index: usize, name: &str, why: &str) {
        let id = &self.running[index].about().id;
        self.workbench.diary().trouble(id, &format!("it cannot change the external variable {name}: {why}"), ctx.time());
    }

    fn share_variables(&self, ctx: &Ctx) -> bool {
        let Some(boot) = ctx.state.boot.as_ref() else { return false };
        let mut values = Values::new();
        for plugin in self.running.iter().filter(|plugin| plugin.is_well()) {
            values.extend(plugin.variables.iter().map(|(name, value)| (name.clone(), value.clone())));
        }
        boot.gamedata.variables.replace(values)
    }

    pub(super) fn settle_variables(&mut self, ctx: &Ctx) {
        self.are_variables_new |= self.share_variables(ctx);
    }

    pub(super) fn tell_variables(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.are_variables_new) {
            ctx.emit(Event::VariablesChanged);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(variables: &Variables, own: &[(&str, &str)], declared: &[&str]) -> bool {
        let own: Values = own.iter().map(|&(name, value)| (name.to_owned(), value.to_owned())).collect();
        variables.replace(own.clone());
        let declared: Vec<String> = declared.iter().map(|&host| host.to_owned()).collect();
        refusal(variables, &own, &declared).is_some()
    }

    #[test]
    fn an_address_is_of_the_hotel_or_of_the_hosts_the_plugin_declares() {
        let variables = Variables::parse("images=//images.example/c/\npage=https://www.example/a\n");
        for value in ["true", "one/two;randomwalk;5", "${images}back.png", "https://images.example/x.png", "//IMAGES.example/x"] {
            assert!(!refused(&variables, &[("a", value)], &[]), "{value}");
        }
        for value in [
            "https://other.example/x",
            "//other.example",
            "https:/other.example",
            "https:\\\\other.example",
            "https://images.example@other.example/",
            "https://images.example.other.example/",
            "https:",
            "x //images.example/ //other.example/",
        ] {
            assert!(refused(&variables, &[("a", value)], &[]), "{value}");
        }
        assert!(!refused(&variables, &[("a", "https://other.example/x")], &["other.example"]));
    }

    #[test]
    fn an_address_cannot_be_made_of_several_variables() {
        let variables = Variables::parse("page=https://www.example\n");
        assert!(refused(&variables, &[("a", "${page}.other.example/")], &[]));
        assert!(refused(&variables, &[("a", "${b}//other.example/"), ("b", "https:")], &[]));
    }
}
