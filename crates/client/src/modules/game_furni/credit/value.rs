use assets::furni::FurniModel;
use assets::gamedata::Variables;

use crate::content::localization::fill;

const EMERALD_LOGIC: &str = "furniture_nft_credit";
const EMERALD_HAND: (&str, i32) = ("nft_emerald_emerhand", 15_000);
const EMERALD_EGG: (&str, i32) = ("nft_emerald_eggmerald", 2_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreditValue {
    Credits(i32),
    Emeralds(i32),
}

fn emeralds(class: &str) -> i32 {
    let digits = class.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    class[digits..]
        .parse()
        .ok()
        .or_else(|| [EMERALD_HAND, EMERALD_EGG].into_iter().find(|(name, _)| *name == class).map(|(_, value)| value))
        .unwrap_or(0)
}

impl CreditValue {
    pub fn of(model: &FurniModel, class: &str) -> Self {
        if &*model.logic_type == EMERALD_LOGIC { Self::Emeralds(emeralds(class)) } else { Self::Credits(model.credits.unwrap_or(0)) }
    }

    pub fn description(self, texts: &Variables) -> String {
        let text = |key: &str| texts.get(key).unwrap_or_default();
        match self {
            Self::Credits(value) => fill(&text("widgets.furniture.credit.redeem.value"), "value", &value.to_string()),
            Self::Emeralds(value) => {
                let contents = fill(&text("nft.creditfurni.redeem.description"), "value", &value.to_string());
                format!("{contents} {}", text("nft.creditfurni.redeem.prompt"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emerald_furni_are_worth_the_number_in_their_name() {
        assert_eq!(emeralds("nft_emerald_250"), 250);
        assert_eq!(emeralds("nft_emerald_emerhand"), 15_000);
        assert_eq!(emeralds("nft_emerald_eggmerald"), 2_000);
        assert_eq!(emeralds("nft_emerald"), 0);
    }

    #[test]
    fn the_description_names_the_value_and_its_currency() {
        let texts = Variables::parse(
            "widgets.furniture.credit.redeem.value=Holds %value% Credits\nnft.creditfurni.redeem.description=Holds %value% emeralds.\nnft.creditfurni.redeem.prompt=Convert?",
        );
        assert_eq!(CreditValue::Credits(50).description(&texts), "Holds 50 Credits");
        assert_eq!(CreditValue::Emeralds(20).description(&texts), "Holds 20 emeralds. Convert?");
    }
}
