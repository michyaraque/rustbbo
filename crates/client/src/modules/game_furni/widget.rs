pub const DEFAULT_STATE: i32 = 0;
const NEXT_STATE: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FurniWidget {
    Present,
    EcotronBox,
    CreditFurni,
    MysteryBox,
    Jukebox,
    Dimmer,
    BackgroundColor,
    StackHeight,
    Mannequin,
    Trophy,
    MysteryTrophy,
    BadgeDisplay,
    Resolution,
    Recolor,
    Engraving,
    EffectBox,
    RentableSpace,
    TeleportRelink,
    RoomLink,
    InternalLink,
    GroupForum,
    Youtube,
    Vimeo,
    Placeholder,
    Crafting,
    LootBox,
    ClothingChange,
}

impl FurniWidget {
    pub fn of_logic(logic: &str) -> Option<Self> {
        match logic {
            "furniture_present" => Some(Self::Present),
            "furniture_ecotron_box" => Some(Self::EcotronBox),
            "furniture_credit" | "furniture_nft_credit" => Some(Self::CreditFurni),
            "furniture_mysterybox" => Some(Self::MysteryBox),
            "furniture_jukebox" => Some(Self::Jukebox),
            "furniture_roomdimmer" => Some(Self::Dimmer),
            "furniture_custom_stack_height" => Some(Self::StackHeight),
            "furniture_mannequin" => Some(Self::Mannequin),
            "furniture_trophy" => Some(Self::Trophy),
            "furniture_mysterytrophy" => Some(Self::MysteryTrophy),
            "furniture_badge_display" => Some(Self::BadgeDisplay),
            "furniture_achievement_resolution" => Some(Self::Resolution),
            "furniture_lovelock" | "furniture_hween_lovelock" | "furniture_wildwest_wanted" => Some(Self::Engraving),
            "furniture_clothing_change" => Some(Self::ClothingChange),
            "furniture_effectbox" => Some(Self::EffectBox),
            "furniture_rentable_space" => Some(Self::RentableSpace),
            "furniture_editable_room_link" => Some(Self::RoomLink),
            "furniture_internal_link" | "furniture_editable_internal_link" => Some(Self::InternalLink),
            "furniture_group_forum_terminal" => Some(Self::GroupForum),
            "furniture_youtube" => Some(Self::Youtube),
            "furniture_vimeo" => Some(Self::Vimeo),
            "furniture_placeholder" => Some(Self::Placeholder),
            "furniture_crafting_gizmo" => Some(Self::Crafting),
            "furniture_nft_reward_box" => Some(Self::LootBox),
            _ => None,
        }
    }

    pub fn also_uses_the_furni(self) -> bool {
        matches!(
            self,
            Self::CreditFurni
                | Self::StackHeight
                | Self::RentableSpace
                | Self::GroupForum
                | Self::Youtube
                | Self::Vimeo
                | Self::Crafting
                | Self::Jukebox
        )
    }

    pub fn used_state(self) -> i32 {
        if self == Self::Jukebox { NEXT_STATE } else { DEFAULT_STATE }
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
        assert!(FurniWidget::CreditFurni.also_uses_the_furni() && FurniWidget::StackHeight.also_uses_the_furni());
        assert_eq!((FurniWidget::CreditFurni.used_state(), FurniWidget::Jukebox.used_state()), (0, -1));
        assert!(FurniWidget::of_logic("furniture_group_forum_terminal").is_some_and(FurniWidget::also_uses_the_furni));
        assert!(!FurniWidget::Present.also_uses_the_furni());
        assert!(FurniWidget::Crafting.also_uses_the_furni() && !FurniWidget::EffectBox.also_uses_the_furni());
    }
}
