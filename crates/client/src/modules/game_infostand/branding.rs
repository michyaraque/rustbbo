use proto::messages::{SetObjectData, StuffValues};
use ui::window::Window;

use crate::engine::pick::Target;
use crate::host::{Ctx, Focus, State};
use crate::modules::game_furni::actions::logic_of;
use crate::windows::dialog::{Caret, show_input};

const OWNER: &str = "game_infostand";
const VIEW: &str = "furni_view_branding_element";
const LIST: &str = "infostand_element_list";
const VALUE: &str = "element_value";
const BACKGROUND: &str = "furniture_bg";
const BILLBOARD: &str = "furniture_bb";
const IMAGE_URL: &str = "imageUrl";
const CLICK_URL: &str = "clickUrl";
const OFFSETS: [&str; 3] = ["offsetX", "offsetY", "offsetZ"];
const FIELDS: [&str; 5] = [IMAGE_URL, CLICK_URL, OFFSETS[0], OFFSETS[1], OFFSETS[2]];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Advert {
    Background,
    Billboard,
}

impl Advert {
    fn of_logic(logic: &str) -> Option<Self> {
        match logic {
            BACKGROUND => Some(Self::Background),
            BILLBOARD => Some(Self::Billboard),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrandingFields {
    furni_id: i32,
    values: Vec<(&'static str, String)>,
    editing: Option<&'static str>,
}

fn field_of(path: &[String]) -> Option<&'static str> {
    FIELDS.into_iter().find(|field| path.iter().any(|name| name == field))
}

pub fn is_field(focus: &Focus) -> bool {
    focus.owner == OWNER && FIELDS.contains(&focus.field)
}

impl BrandingFields {
    pub fn of(state: &State, target: Target) -> Option<Self> {
        let Target::Furni(id) = target else { return None };
        let advert = Advert::of_logic(logic_of(state, id)?)?;
        let furni = state.furni.floor.get(&id)?;
        let offset = furni.visual.branding().map_or([0; 3], |branding| branding.offset());
        Some(Self::read(id, advert, &furni.object.data.values, offset))
    }

    fn read(furni_id: i32, advert: Advert, data: &StuffValues, offset: [i32; 3]) -> Self {
        let mut values = vec![(IMAGE_URL, data.get(IMAGE_URL).unwrap_or_default().replacen("http:", "https:", 1))];
        if advert == Advert::Billboard {
            values.push((CLICK_URL, data.get(CLICK_URL).unwrap_or_default().to_string()));
        }
        values.extend(OFFSETS.into_iter().zip(offset.map(|value| value.to_string())));
        Self { furni_id, values, editing: None }
    }

    pub fn add_to(&self, state: &mut State, window: &mut Window) {
        let Some(template) = state.instantiate(VIEW) else { return };
        let Some(list) = window.node_mut(LIST) else { return };
        for (key, value) in &self.values {
            let mut element = template.clone();
            if let Some(name) = element.find_mut("element_name") {
                name.caption = (*key).to_string();
            }
            if let Some(input) = element.find_mut(VALUE) {
                input.name = (*key).into();
                input.caption.clone_from(value);
            }
            list.children.push(element);
        }
    }

    pub fn click(&self, ctx: &mut Ctx, path: &[String]) -> bool {
        let Some(field) = field_of(path) else { return false };
        let Some((key, value)) = self.values.iter().find(|(key, _)| *key == field) else { return false };
        ctx.state.focus = Some(Focus::new(OWNER, key, value.clone()));
        true
    }

    pub fn follow(&mut self, focus: Option<&Focus>, window: &mut Window) {
        let focus = focus.filter(|focus| is_field(focus));
        let before = std::mem::replace(&mut self.editing, focus.map(|focus| focus.field));
        for (key, value) in &mut self.values {
            let editing = focus.filter(|focus| focus.field == *key);
            let typed = editing.filter(|focus| focus.text != *value);
            if let Some(focus) = typed {
                value.clone_from(&focus.text);
            }
            if typed.is_some() || editing.is_some() != (before == Some(*key)) {
                show_input(window, key, value, Caret::of(editing));
            }
        }
    }

    pub fn save(&self, ctx: &mut Ctx) {
        ctx.post(&self.message());
    }

    fn message(&self) -> SetObjectData {
        let values = self.values.iter().map(|(key, value)| ((*key).to_string(), value.replacen('\t', "", 1))).collect();
        SetObjectData { furni_id: self.furni_id, values }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_billboards_have_a_link_and_the_whole_address_is_saved() {
        let data = StuffValues::Map(vec![
            ("state".into(), "0".into()),
            ("imageUrl".into(), "http://site.test/a.png?size=2".into()),
            ("clickUrl".into(), "navigator/goto/7".into()),
        ]);
        let keys = |fields: &BrandingFields| fields.values.iter().map(|(key, _)| *key).collect::<Vec<_>>();
        let billboard = BrandingFields::read(4, Advert::Billboard, &data, [1, -2, 30]);
        assert_eq!(keys(&billboard), FIELDS);
        let background = BrandingFields::read(4, Advert::Background, &data, [0; 3]);
        assert_eq!(keys(&background), [IMAGE_URL, "offsetX", "offsetY", "offsetZ"]);
        let sent = billboard.message();
        assert_eq!(sent.furni_id, 4);
        assert_eq!(sent.values[0], ("imageUrl".to_string(), "https://site.test/a.png?size=2".to_string()));
        assert_eq!(sent.values[3].1, "-2");
    }
}
