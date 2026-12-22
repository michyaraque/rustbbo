use super::CONTENT;
use crate::modules::game_inventory::by_room;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Furni,
    Rooms,
    Collectibles,
    Pets,
    Bots,
    Badges,
}

impl Category {
    pub const ALL: [Self; 6] = [Self::Furni, Self::Rooms, Self::Collectibles, Self::Pets, Self::Bots, Self::Badges];

    pub fn name(self) -> &'static str {
        match self {
            Self::Furni => "furni",
            Self::Rooms => "furni_by_room",
            Self::Collectibles => "collectibles",
            Self::Pets => "pets",
            Self::Bots => "bots",
            Self::Badges => "badges",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    FurniMain,
    FurniType,
    FurniSort,
    RoomOwner,
    PetType,
    PetLocation,
    PetRarity,
    TokenKind,
    BadgeKind,
    BadgeRarity,
}

impl Menu {
    pub(super) const ALL: [Self; 10] = [
        Self::FurniMain,
        Self::FurniType,
        Self::FurniSort,
        Self::RoomOwner,
        Self::PetType,
        Self::PetLocation,
        Self::PetRarity,
        Self::TokenKind,
        Self::BadgeKind,
        Self::BadgeRarity,
    ];

    pub fn category(self) -> Category {
        match self {
            Self::FurniMain | Self::FurniType | Self::FurniSort => Category::Furni,
            Self::RoomOwner => Category::Rooms,
            Self::PetType | Self::PetLocation | Self::PetRarity => Category::Pets,
            Self::TokenKind => Category::Collectibles,
            Self::BadgeKind | Self::BadgeRarity => Category::Badges,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::FurniMain | Self::PetType | Self::TokenKind | Self::BadgeKind => "filter.options",
            Self::FurniType => "placement.options",
            Self::FurniSort => "sort.options",
            Self::RoomOwner => by_room::OWNERSHIP,
            Self::PetLocation => "filter.location",
            Self::PetRarity | Self::BadgeRarity => "filter.rarity",
        }
    }

    pub(super) fn path(self) -> [&'static str; 3] {
        [CONTENT, self.category().name(), self.name()]
    }
}
