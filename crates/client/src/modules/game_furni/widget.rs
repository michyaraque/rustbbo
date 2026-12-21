#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FurniWidget {
    Present,
    EcotronBox,
    CreditFurni,
    MysteryBox,
}

impl FurniWidget {
    pub fn of_logic(logic: &str) -> Option<Self> {
        match logic {
            "furniture_present" => Some(Self::Present),
            "furniture_ecotron_box" => Some(Self::EcotronBox),
            "furniture_credit" | "furniture_nft_credit" => Some(Self::CreditFurni),
            "furniture_mysterybox" => Some(Self::MysteryBox),
            _ => None,
        }
    }

    pub fn also_uses_the_furni(self) -> bool {
        self == Self::CreditFurni
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnedItem {
    Floor(i32),
    Wall(i32),
    Pet(i32),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openable_furni_ask_for_their_widget() {
        assert_eq!(FurniWidget::of_logic("furniture_present"), Some(FurniWidget::Present));
        assert_eq!(FurniWidget::of_logic("furniture_nft_credit"), Some(FurniWidget::CreditFurni));
        assert_eq!(FurniWidget::of_logic("furniture_multistate"), None);
        assert!(FurniWidget::CreditFurni.also_uses_the_furni());
        assert!(!FurniWidget::Present.also_uses_the_furni());
    }
}
