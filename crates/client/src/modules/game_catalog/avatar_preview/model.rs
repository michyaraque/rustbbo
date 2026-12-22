use assets::gamedata::Furnidata;
use proto::messages::CatalogOffer;
use room::motion::MovingObject;

use super::stance::{Action, Stance};
use crate::host::{Boot, Me};
use crate::imaging::figure_container::dressed;
use crate::imaging::purchasable_clothing::{FIGURE_PURCHASABLE_SET, wearable_sets};
use crate::imaging::still::subject;
use crate::modules::game_avatar::Unit;
use crate::modules::game_catalog::product::{EFFECT, FLOOR, Pricing, main_product, pricing};
use crate::modules::game_catalog::product_images::product_image;

const INDEX: i32 = i32::MIN + 1;
const DIRECTION_ANGLE: i32 = 45;
const SMILE: i32 = 1;
const WAVE: i32 = 1;
const NO_EXPRESSION: i32 = 0;
const DANCE: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outfit {
    Clothes { furni: i32 },
    Effect(u32),
}

impl Outfit {
    pub fn of(furnidata: &Furnidata, offer: &CatalogOffer) -> Option<Self> {
        let product = main_product(offer).filter(|_| matches!(pricing(offer), Pricing::Single | Pricing::Multi))?;
        if product_image(&offer.localization).is_some() {
            return None;
        }
        match product.kind.as_str() {
            EFFECT => u32::try_from(product.class_id).ok().map(Self::Effect),
            FLOOR => furnidata
                .floor(product.class_id)
                .filter(|furni| furni.special_type == FIGURE_PURCHASABLE_SET)
                .map(|furni| Self::Clothes { furni: furni.id }),
            _ => None,
        }
    }

    pub fn effect(self) -> Option<u32> {
        match self {
            Self::Effect(effect) => Some(effect),
            Self::Clothes { .. } => None,
        }
    }

    fn figure(self, boot: &Boot, me: &Me) -> String {
        match self {
            Self::Effect(_) => me.figure.clone(),
            Self::Clothes { furni } => {
                let params = boot.gamedata.furnidata.floor(furni).map_or("", |furni| &*furni.custom_params);
                dressed(&me.figure, &me.gender, &wearable_sets(params, &boot.content.avatar.figure, &me.gender))
            }
        }
    }
}

pub struct Model {
    outfit: Outfit,
    figure: String,
    gender: String,
    pub appearance: u64,
    pub unit: Unit,
}

impl Model {
    pub fn dress(outfit: Outfit, boot: &Boot, me: &Me, stance: Stance, now_ms: f64) -> Self {
        let mut unit = Unit::on_display(INDEX, &outfit.figure(boot, me), &me.gender, now_ms);
        unit.actions.set_gesture(SMILE, now_ms);
        unit.effect.update(outfit.effect().unwrap_or_default(), 0, now_ms);
        let appearance = subject((outfit, &me.figure, &me.gender));
        let mut model = Self { outfit, figure: me.figure.clone(), gender: me.gender.clone(), appearance, unit };
        model.act(stance, now_ms);
        model
    }

    pub fn wears(&self, outfit: Outfit, me: &Me) -> bool {
        self.outfit == outfit && self.figure == me.figure && self.gender == me.gender
    }

    pub fn act(&mut self, stance: Stance, now_ms: f64) {
        let unit = &mut self.unit;
        unit.posture = Some(stance.action.posture().to_string());
        unit.dance = (stance.action == Action::Dance).then_some(DANCE);
        unit.actions.set_expression(if stance.action == Action::Wave { WAVE } else { NO_EXPRESSION }, now_ms);
        self.face(stance);
    }

    pub fn face(&mut self, stance: Stance) {
        self.unit.body = stance.body * DIRECTION_ANGLE;
        self.unit.head = stance.head * DIRECTION_ANGLE;
        self.unit.motion = MovingObject::at(stance.action.spot());
    }

    pub fn tick(&mut self, now_ms: f64) {
        self.unit.actions.tick(now_ms);
        self.unit.effect.tick(now_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::CatalogProduct;

    fn offer(localization: &str, products: &[(&str, i32)]) -> CatalogOffer {
        let product =
            |&(kind, class_id): &(&str, i32)| CatalogProduct { kind: kind.into(), class_id, extra: String::new(), count: 1, limited: None };
        CatalogOffer {
            id: 1,
            localization: localization.into(),
            rent: false,
            credits: 1,
            points: 0,
            points_type: 0,
            silver: 0,
            giftable: false,
            products: products.iter().map(product).collect(),
            club_level: 0,
            bundle_allowed: false,
            preview_image: String::new(),
        }
    }

    #[test]
    fn only_clothing_and_effects_are_worn() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":1,"classname":"chair","specialtype":1},{"id":2,"classname":"clothing_cap","specialtype":23,"customparams":"3001"}]},"wallitemtypes":{"furnitype":[]}}"#,
        )
        .unwrap();
        let worn = |products: &[(&str, i32)]| Outfit::of(&furnidata, &offer("offer", products));
        assert_eq!(worn(&[("s", 2)]), Some(Outfit::Clothes { furni: 2 }));
        assert_eq!(worn(&[("b", 0), ("s", 2)]), Some(Outfit::Clothes { furni: 2 }));
        assert_eq!(worn(&[("e", 5)]), Some(Outfit::Effect(5)));
        assert_eq!([worn(&[("s", 1)]), worn(&[("i", 2)]), worn(&[("s", 2), ("s", 1)])], [None; 3]);
    }

    #[test]
    fn a_new_figure_or_outfit_asks_for_a_new_model() {
        let me = Me { figure: "hd-180-1.ch-210-66".into(), gender: "M".into(), ..Me::default() };
        let unit = Unit::on_display(INDEX, &me.figure, &me.gender, 0.0);
        let outfit = Outfit::Clothes { furni: 2 };
        let mut model = Model { outfit, figure: me.figure.clone(), gender: me.gender.clone(), appearance: 0, unit };
        assert!(model.wears(outfit, &me) && !model.wears(Outfit::Effect(5), &me));
        assert!(!model.wears(outfit, &Me { figure: "hd-180-1.ch-215-66".into(), ..me.clone() }));
        model.act(Stance { action: Action::Wave, body: 3, head: 3 }, 0.0);
        assert_eq!((model.unit.body, model.unit.actions.expression, model.unit.dance), (135, WAVE, None));
        model.act(Stance { action: Action::Dance, ..Stance::default() }, 10.0);
        assert_eq!(
            (model.unit.body, model.unit.head, model.unit.actions.expression, model.unit.dance),
            (90, 135, NO_EXPRESSION, Some(DANCE))
        );
    }
}
