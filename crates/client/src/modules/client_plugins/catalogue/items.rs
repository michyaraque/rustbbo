use std::borrow::Cow;

use assets::gamedata::FurniType;
use plugins::api::{Area, Sound};
use plugins::bubbles::Bubble;
use plugins::catalogue::ENUMS;
use plugins::choices::Choices;
use plugins::events::EventKind;
use plugins::permission::Permission;

use crate::modules::client_plugins::bubbles;
use crate::modules::client_plugins::desk::sounds;
use crate::modules::game_sound::Cue;

/// What can be seen or heard of something before using it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    None,
    Sound(Cue),
    Bubble(i32),
    Furni(Box<str>),
}

/// Something of the API: what is copied, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub code: String,
    pub detail: Cow<'static, str>,
    pub needs: Option<Permission>,
    pub preview: Preview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: &'static str,
    pub items: Vec<Item>,
}

/// What the client can show of a choice. An enum that can be seen or heard is one line here.
fn preview(list: &Choices, index: usize) -> Preview {
    let shown = match list.name {
        "Sound" => Sound::ALL.get(index).and_then(|&sound| sounds::cue(sound)).map(Preview::Sound),
        "Bubble" => Bubble::ALL.get(index).and_then(|&bubble| bubbles::number(bubble)).map(Preview::Bubble),
        _ => None,
    };
    shown.unwrap_or(Preview::None)
}

fn group(list: &Choices) -> Group {
    let items = list.choices.iter().enumerate().map(|(index, choice)| Item {
        code: format!("{}::{}", list.name, choice.name),
        detail: choice.description.into(),
        needs: None,
        preview: preview(list, index),
    });
    Group { name: list.name, items: items.collect() }
}

fn calls() -> Group {
    let entries = Area::ALL.iter().flat_map(|area| area.entries().iter().map(move |entry| (area.name(), entry)));
    let items = entries.map(|(area, entry)| Item {
        code: format!("{area}.{}", entry.name),
        detail: entry.description.into(),
        needs: entry.permission,
        preview: Preview::None,
    });
    Group { name: "Calls", items: items.collect() }
}

fn events() -> Group {
    let items = EventKind::ALL.iter().map(|event| Item {
        code: event.name().to_owned(),
        detail: event.description().into(),
        needs: event.permission(),
        preview: Preview::None,
    });
    Group { name: "Events", items: items.collect() }
}

/// Everything the API has. It is written nowhere else: it comes from its own tables.
pub fn groups() -> Vec<Group> {
    [calls(), events()].into_iter().chain(ENUMS.iter().map(group)).collect()
}

/// A furni as the API finds it: by the code that is the same in every hotel.
pub fn furni(kind: &FurniType) -> Item {
    Item {
        code: format!("FurniClass::named({:?})", &*kind.classname),
        detail: kind.name.to_string().into(),
        needs: None,
        preview: Preview::Furni(kind.classname.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_of_the_api_is_there_with_its_description() {
        let groups = groups();
        assert_eq!(groups.len(), ENUMS.len() + 2);
        let find = |code: &str| groups.iter().flat_map(|group| &group.items).find(|item| item.code == code);
        assert_eq!(find("Sound::CuckooClock").map(|item| &item.preview), Some(&Preview::Sound(Cue::CuckooClock)));
        assert!(matches!(find("Bubble::Red").map(|item| &item.preview), Some(Preview::Bubble(_))));
        assert_eq!(find("Me.walk").and_then(|item| item.needs), Some(Permission::Walk));
        assert!(find("walk").is_some(), "the event");
        assert!(groups.iter().flat_map(|group| &group.items).all(|item| !item.detail.is_empty()));
    }
}
