use std::borrow::Cow;

use plugin_host::{About, Machine, Package, PackedPicture, Texts};
use plugins::actions::{Action, Place};
use plugins::permission::Permission;

use super::record::Wants;

/// What a plugin says of itself, known without running it.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub about: About,
    pub permissions: Vec<Permission>,
    pub actions: Vec<Action>,
    /// The pictures of its page that are inside of its file.
    pub pictures: Vec<PackedPicture>,
}

impl Summary {
    /// Everything there is to say of a plugin before it runs, with its words in a language.
    pub fn of(package: &Package, machine: &Machine, language: &str) -> Self {
        let mut permissions: Vec<Permission> = machine.permissions().to_vec();
        permissions.sort_by_key(|permission| Permission::ALL.iter().position(|known| known == permission));
        let phrases = package.texts(language);
        let actions = machine.description().actions.iter().map(|action| told_in(action, &phrases)).collect();
        Self { about: package.about.clone(), permissions, actions, pictures: package.pictures.clone() }
    }

    pub fn wants(&self) -> Wants {
        Wants { permissions: self.permissions.clone(), hosts: self.about.hosts().to_vec() }
    }
}

/// An action with its words in the language of the player, when the plugin has them.
fn told_in(action: &Action, phrases: &Texts) -> Action {
    let told = |text: &mut Cow<'static, str>| {
        if let Some(phrase) = phrases.get(text.as_ref()) {
            *text = phrase.clone().into();
        }
    };
    let mut action = action.clone();
    told(&mut action.help);
    for place in action.places.to_mut() {
        match place {
            Place::Menu { label, .. } | Place::Tab { label, .. } | Place::Panel { label, .. } => told(label),
            Place::Toolbar { tip, .. } => told(tip),
            Place::Window { title, .. } => told(title),
            _ => {}
        }
    }
    action
}
