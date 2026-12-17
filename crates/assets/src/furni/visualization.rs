#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visualization {
    Static,
    Label,
    Region,
    GiftWrapped,
    Billboard,
    Background,
    Stickie,
    BuilderPlaceholder,
    Animated,
    ResettingAnimated,
    Poster,
    Wheel,
    ValRandomizer,
    Bottle,
    FurniChest,
    CoinsChest,
    PlanetSystem,
    QueueTile,
    PartyBeamer,
    Cuboid,
    CounterClock,
    WaterArea,
    ScoreBoard,
    Fireworks,
    GiftWrappedFireworks,
    Recolorable,
    GuildCustomized,
    GuildIsometricBadge,
    VoteCounter,
    VoteMajority,
    SoundBlock,
    BadgeDisplay,
    ExternalImage,
    Youtube,
    Mannequin,
    TileCursor,
    Pet,
    Room,
    Other,
}

impl Visualization {
    pub fn parse(name: &str) -> Self {
        match name {
            "furniture_static" => Self::Static,
            "furniture_label" => Self::Label,
            "furniture_region" => Self::Region,
            "furniture_gift_wrapped" => Self::GiftWrapped,
            "furniture_bb" => Self::Billboard,
            "furniture_bg" => Self::Background,
            "furniture_stickie" => Self::Stickie,
            "furniture_builder_placeholder" => Self::BuilderPlaceholder,
            "furniture_animated" => Self::Animated,
            "furniture_resetting_animated" => Self::ResettingAnimated,
            "furniture_poster" => Self::Poster,
            "furniture_habbowheel" => Self::Wheel,
            "furniture_val_randomizer" => Self::ValRandomizer,
            "furniture_bottle" => Self::Bottle,
            "furniture_furnichest" => Self::FurniChest,
            "furniture_coinschest" => Self::CoinsChest,
            "furniture_planet_system" => Self::PlanetSystem,
            "furniture_queue_tile" => Self::QueueTile,
            "furniture_party_beamer" => Self::PartyBeamer,
            "furniture_cuboid" => Self::Cuboid,
            "furniture_counter_clock" => Self::CounterClock,
            "furniture_water_area" => Self::WaterArea,
            "furniture_score_board" => Self::ScoreBoard,
            "furniture_fireworks" => Self::Fireworks,
            "furniture_gift_wrapped_fireworks" => Self::GiftWrappedFireworks,
            "furniture_recolorable" => Self::Recolorable,
            "furniture_guild_customized" => Self::GuildCustomized,
            "furniture_guild_isometric_badge" => Self::GuildIsometricBadge,
            "furniture_vote_counter" => Self::VoteCounter,
            "furniture_vote_majority" => Self::VoteMajority,
            "furniture_soundblock" => Self::SoundBlock,
            "furniture_badge_display" => Self::BadgeDisplay,
            "furniture_external_image" => Self::ExternalImage,
            "furniture_youtube" => Self::Youtube,
            "furniture_mannequin" => Self::Mannequin,
            "tile_cursor" => Self::TileCursor,
            "pet_animated" => Self::Pet,
            "room" => Self::Room,
            _ => Self::Other,
        }
    }

    pub fn is_animated(self) -> bool {
        !matches!(
            self,
            Self::Static
                | Self::Label
                | Self::Region
                | Self::GiftWrapped
                | Self::Billboard
                | Self::Background
                | Self::Stickie
                | Self::BuilderPlaceholder
                | Self::Mannequin
                | Self::Pet
                | Self::Room
                | Self::Other
        )
    }
}
