use proto::messages::{SetObjectData, StuffValues};
use ui::window::Window;

use super::object_fields::{Field, ObjectFields, is_one_of};
use crate::engine::pick::Target;
use crate::host::{Ctx, Focus, State};
use crate::modules::game_furni::actions::logic_of;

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
pub struct BrandingFields(ObjectFields);

pub fn is_field(focus: &Focus) -> bool {
    is_one_of(focus, &FIELDS)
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
        let field = |input: &'static str, value: String| Field { input, key: input.to_string(), value };
        let mut fields = vec![field(IMAGE_URL, data.get(IMAGE_URL).unwrap_or_default().replacen("http:", "https:", 1))];
        if advert == Advert::Billboard {
            fields.push(field(CLICK_URL, data.get(CLICK_URL).unwrap_or_default().to_string()));
        }
        fields.extend(OFFSETS.into_iter().zip(offset).map(|(input, value)| field(input, value.to_string())));
        Self(ObjectFields::new(furni_id, fields))
    }

    pub fn add_to(&self, state: &mut State, window: &mut Window) {
        let Some(template) = state.instantiate(VIEW) else { return };
        let Some(list) = window.node_mut(LIST) else { return };
        for field in self.0.iter() {
            let mut element = template.clone();
            if let Some(name) = element.find_mut("element_name") {
                name.caption.clone_from(&field.key);
            }
            if let Some(input) = element.find_mut(VALUE) {
                input.name = field.input.into();
                input.caption.clone_from(&field.value);
            }
            list.children.push(element);
        }
    }

    pub fn click(&self, ctx: &mut Ctx, path: &[String]) -> bool {
        self.0.click(ctx, path)
    }

    pub fn follow(&mut self, focus: Option<&Focus>, window: &mut Window) {
        self.0.follow(focus, window);
    }

    pub fn save(&self, ctx: &mut Ctx) {
        ctx.post(&self.message());
    }

    fn message(&self) -> SetObjectData {
        let mut message = self.0.message();
        for (_, value) in &mut message.values {
            *value = value.replacen('\t', "", 1);
        }
        message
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
        let keys = |fields: &BrandingFields| fields.0.iter().map(|field| field.input).collect::<Vec<_>>();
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
