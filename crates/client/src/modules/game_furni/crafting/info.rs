use assets::gamedata::Variables;

use crate::session::owned_furni::FurniKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Info {
    Start,
    MixerEmpty,
    MixerNoHit,
    MixerHit,
    MixerHitPlusOthers(i32),
    MixerOthers(i32),
    RecipeEmpty,
    RecipeIncomplete(FurniKind),
    RecipeComplete(FurniKind),
    NotInInventory(FurniKind),
    Crafted(FurniKind),
    Working,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Kept,
    Empty,
    Shown(FurniKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftButton {
    Kept,
    Hidden,
    Ready,
    Refused(&'static str),
}

const NO_RECIPE: CraftButton = CraftButton::Refused("crafting.status.mixer.notavailable");

impl Info {
    pub fn of_mixture(count: i32, complete: bool) -> Self {
        match (complete, count) {
            (true, 0) => Self::MixerHit,
            (true, others) => Self::MixerHitPlusOthers(others),
            (false, others) if others > 0 => Self::MixerOthers(others),
            (false, _) => Self::MixerNoHit,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Start | Self::Working => Icon::Kept,
            Self::RecipeIncomplete(kind) | Self::RecipeComplete(kind) | Self::NotInInventory(kind) | Self::Crafted(kind) => {
                Icon::Shown(kind)
            }
            _ => Icon::Empty,
        }
    }

    pub fn button(self) -> CraftButton {
        match self {
            Self::Start | Self::RecipeEmpty | Self::Crafted(_) | Self::Working => CraftButton::Hidden,
            Self::MixerEmpty | Self::MixerNoHit | Self::MixerOthers(_) => NO_RECIPE,
            Self::MixerHit | Self::MixerHitPlusOthers(_) | Self::RecipeComplete(_) => CraftButton::Ready,
            Self::RecipeIncomplete(_) => CraftButton::Refused("crafting.status.recipe.incomplete"),
            Self::NotInInventory(_) => CraftButton::Kept,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Start => "crafting.info.start",
            Self::MixerEmpty => "crafting.info.mixer.empty",
            Self::MixerNoHit => "crafting.info.mixer.nohit",
            Self::MixerHit => "crafting.info.mixer.hit",
            Self::MixerHitPlusOthers(_) => "crafting.info.mixer.hit.plus.others",
            Self::MixerOthers(_) => "crafting.info.mixer.others",
            Self::RecipeEmpty => "crafting.info.product.empty",
            Self::RecipeIncomplete(_) => "crafting.info.product.incomplete",
            Self::RecipeComplete(_) => "crafting.info.product.complete",
            Self::NotInInventory(_) => "crafting.info.mixer.notininventory",
            Self::Crafted(_) => "crafting.info.result.ok",
            Self::Working => "crafting.info.working",
        }
    }

    pub fn texts(self, texts: &Variables, name: impl Fn(FurniKind) -> String) -> [String; 2] {
        let text = texts.get(self.key()).unwrap_or_else(|| self.key().into());
        match self {
            Self::MixerHitPlusOthers(count) | Self::MixerOthers(count) => [text.replacen("%number%", &count.to_string(), 1), String::new()],
            Self::NotInInventory(kind) => [text.replacen("%product%", &name(kind), 1), String::new()],
            Self::RecipeIncomplete(kind) | Self::RecipeComplete(kind) | Self::Crafted(kind) => [text, name(kind)],
            _ => [text, String::new()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAMP: FurniKind = FurniKind { type_id: 3, wall: false };

    #[test]
    fn mixtures_are_judged_by_their_recipes() {
        assert_eq!(Info::of_mixture(0, true), Info::MixerHit);
        assert_eq!(Info::of_mixture(2, true), Info::MixerHitPlusOthers(2));
        assert_eq!(Info::of_mixture(4, false), Info::MixerOthers(4));
        assert_eq!(Info::of_mixture(0, false), Info::MixerNoHit);
    }

    #[test]
    fn only_known_recipes_can_be_crafted() {
        assert_eq!((Info::MixerHit.button(), Info::RecipeComplete(LAMP).button()), (CraftButton::Ready, CraftButton::Ready));
        assert_eq!((Info::MixerOthers(1).button(), Info::Working.button()), (NO_RECIPE, CraftButton::Hidden));
        assert_eq!((Info::Working.icon(), Info::MixerHit.icon(), Info::Crafted(LAMP).icon()), (Icon::Kept, Icon::Empty, Icon::Shown(LAMP)));
    }

    #[test]
    fn texts_name_the_product_and_the_count() {
        let texts = Variables::parse("crafting.info.mixer.others=%number% have this\ncrafting.info.product.complete=You get:");
        let name = |_| "Lamp".to_string();
        assert_eq!(Info::MixerOthers(3).texts(&texts, name), ["3 have this".to_string(), String::new()]);
        assert_eq!(Info::RecipeComplete(LAMP).texts(&texts, name), ["You get:".to_string(), "Lamp".into()]);
    }
}
