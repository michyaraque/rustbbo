use plugins::events::EventKind;

use crate::modules::client_demo::rehearsal::Cue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Hotel(Cue),
    Player(&'static str),
}

const TRADE: &str = "add something to the trade and accept it";
const ASKED: &str = "it is the answer of the hotel to something the plugin asks for";

pub fn source(kind: EventKind) -> Source {
    use Source::{Hotel, Player};
    match kind {
        EventKind::Started => Player("turn the plugin off and on"),
        EventKind::SettingsChanged => Player("change something in the window of the plugin"),
        EventKind::Walk => Player("click on a tile"),
        EventKind::Turn => Player("click on somebody"),
        EventKind::Arrived => Player("walk and stop"),
        EventKind::Moved => Player("walk"),
        EventKind::EnterRoom | EventKind::RoomEntered | EventKind::RoomLeft => Player("go to another room in the navigator"),
        EventKind::RoomChange => Player("change the floor or the walls of the room"),
        EventKind::Click => Player("click on something of the room"),
        EventKind::DoubleClick => Player("click twice on something of the room"),
        EventKind::RightClick => Player("click on something of the room with the right button"),
        EventKind::Hover => Player("move the pointer over the room"),
        EventKind::KeyPressed | EventKind::KeyReleased => Player("press a key"),
        EventKind::FurniAdded => Hotel(Cue::Furni),
        EventKind::FurniChanged => Hotel(Cue::Change),
        EventKind::FurniMoved | EventKind::MoveFurni => Player("move a furni of the room"),
        EventKind::FurniRemoved => Hotel(Cue::Remove),
        EventKind::UseFurni => Player("click twice on a furni"),
        EventKind::PlaceFurni => Player("place a furni of the inventory"),
        EventKind::PickUpFurni => Player("pick up a furni of the room"),
        EventKind::RoomShow => Player("play an effect of the room, such as :shake"),
        EventKind::Zoom => Player("move the wheel over the room"),
        EventKind::Mirror => Player("write :flip"),
        EventKind::WiredClick => Player("click on a user in a room with wired"),
        EventKind::FloorPlan => Player("draw in the editor of the floor"),
        EventKind::SnowWar => Player("play the snow game"),
        EventKind::Chat => Hotel(Cue::Say),
        EventKind::Speak => Player("say something"),
        EventKind::Typing | EventKind::ChatWritten => Player("write in the chat box"),
        EventKind::Complete => Player("press Tab in the chat box"),
        EventKind::ChatBlocked => Hotel(Cue::Mute),
        EventKind::UserEntered => Hotel(Cue::Enter),
        EventKind::PageOpening | EventKind::PageOpened | EventKind::PageClosed => Player("open or close a window of the client"),
        EventKind::Answered => Player("answer a question of the plugin"),
        EventKind::InventoryLoaded => Player("open the inventory"),
        EventKind::FurniArrived => Hotel(Cue::Gift),
        EventKind::FurniGone => Hotel(Cue::Lose),
        EventKind::BadgeArrived | EventKind::AchievementUnlocked => Hotel(Cue::Badge),
        EventKind::PetArrived | EventKind::BotArrived => Player("pick a pet or a bot up"),
        EventKind::Payment => Hotel(Cue::Pay),
        EventKind::TradeAsked => Player("ask Alma for a trade in her menu"),
        EventKind::TradeOpened => Hotel(Cue::Trade),
        EventKind::TradeChanged | EventKind::TradeCompleted => Player(TRADE),
        EventKind::TradeClosed => Hotel(Cue::EndTrade),
        EventKind::ShopPages
        | EventKind::ShopOffers
        | EventKind::MarketFound
        | EventKind::MarketPrices
        | EventKind::MarketSales
        | EventKind::FoundRooms
        | EventKind::Achievements
        | EventKind::Quests
        | EventKind::DailyTasks
        | EventKind::WebPage
        | EventKind::WebReply
        | EventKind::Badges
        | EventKind::Profile
        | EventKind::Wardrobe
        | EventKind::CollectibleLooks
        | EventKind::FeaturedLooks
        | EventKind::AiReply
        | EventKind::AiTool
        | EventKind::MyGroups
        | EventKind::Group
        | EventKind::GroupMembers
        | EventKind::Collections
        | EventKind::RoomSettings
        | EventKind::RoomRights
        | EventKind::RoomBans
        | EventKind::Moods
        | EventKind::PetCare
        | EventKind::PetOrders
        | EventKind::WiredValues
        | EventKind::WiredBox
        | EventKind::WiredLoad
        | EventKind::WiredErrors
        | EventKind::WiredVariables => Player(ASKED),
        EventKind::RoomSearch | EventKind::NavigatorResults => Player("look for a room in the navigator"),
        EventKind::QuestAdvanced | EventKind::QuestCompleted => Player("accept a quest"),
        EventKind::TaskAdvanced | EventKind::TrackAdvanced => Hotel(Cue::Task),
        EventKind::PrizeWon => Player("open a present of the calendar"),
        EventKind::PacketIn | EventKind::PacketOut => Player("do something that uses those messages"),
        EventKind::UserLeft => Hotel(Cue::Leave),
        EventKind::UserChanged => Hotel(Cue::Dress),
        EventKind::UserRenamed => Hotel(Cue::Rename),
        EventKind::UserMoved | EventKind::UserArrived => Hotel(Cue::Walk),
        EventKind::UserPosed => Hotel(Cue::Sit),
        EventKind::UserExpressed => Hotel(Cue::Wave),
        EventKind::UserSigned => Hotel(Cue::Sign),
        EventKind::UserEffect => Hotel(Cue::Effect),
        EventKind::Doorbell => Hotel(Cue::Ring),
        EventKind::WiredValue => Hotel(Cue::Points),
        EventKind::UserDanced => Hotel(Cue::Dance),
        EventKind::UserTyping => Hotel(Cue::Type),
        EventKind::UserAway => Hotel(Cue::Sleep),
        EventKind::UserHandItem => Hotel(Cue::Hold),
        EventKind::UserRespected => Hotel(Cue::Respect),
        EventKind::Wear => Player("change your clothes"),
        EventKind::FriendOnline => Hotel(Cue::Online),
        EventKind::FriendOffline => Hotel(Cue::Offline),
        EventKind::FriendRequest => Hotel(Cue::Request),
        EventKind::PrivateMessage => Hotel(Cue::Message),
        EventKind::SendPrivateMessage => Player("write to a friend"),
        EventKind::Invitation => Hotel(Cue::Invite),
        EventKind::ForumOpened => Player("open the forum of a group"),
        EventKind::Notification => Hotel(Cue::Notice),
        EventKind::HotelAlert => Hotel(Cue::Alert),
        EventKind::ModeratorAlert => Hotel(Cue::Moderator),
        EventKind::Sound => Hotel(Cue::Message),
        EventKind::QuizAsked => Hotel(Cue::Quiz),
        EventKind::QuizVoted => Hotel(Cue::Vote),
        EventKind::QuizFinished => Hotel(Cue::EndQuiz),
        EventKind::PollOffered => Hotel(Cue::Poll),
        EventKind::PhotoTaken => Player("take a photo with the camera"),
        EventKind::TextShown => Hotel(Cue::Say),
        EventKind::MessageShown => Hotel(Cue::Message),
        EventKind::WordsClicked => Player("click on the words the plugin chose in a text"),
        EventKind::FriendBarClicked => Player("click a tab that the plugin added to the friend bar"),
        EventKind::SongStarted => Player("turn a jukebox on"),
    }
}

#[cfg(test)]
mod guide {
    use std::path::{Path, PathBuf};

    use super::*;

    const COMMAND: &str = "cargo test -p client --lib write_the_page_of_the_demo_hotel -- --ignored";
    const ABOUT: &str = r#"# The demo hotel

This page is written from the code. Do not change it by hand.

What the demo hotel does when it is asked, in the terminal of `cargo plugin dev`, in the chat with `:try` in front, or in
`cargo plugin shot "enter Pip"`. [Trying and testing](../trying.md#making-things-happen) explains it.

| Order | What happens | It wakes |
|---|---|---|
"#;

    fn page() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/plugins/reference/demo-hotel.md")
    }

    fn also(cue: Cue) -> &'static [EventKind] {
        match cue {
            Cue::Click => &[EventKind::Click],
            Cue::Shout | Cue::Whisper => &[EventKind::Chat],
            Cue::Duckets => &[EventKind::Payment],
            _ => &[],
        }
    }

    fn written() -> String {
        let row = |&cue: &Cue| {
            let woken = EventKind::ALL.iter().filter(|kind| source(**kind) == Source::Hotel(cue)).chain(also(cue));
            let woken: Vec<String> = woken.map(|kind| format!("[{0}](events.md#{0})", kind.name())).collect();
            format!("| `{}` | {} | {} |\n", format!("{} {}", cue.name(), cue.words()).trim(), cue.help(), woken.join(", "))
        };
        ABOUT.to_owned() + &Cue::ALL.iter().map(row).collect::<String>()
    }

    #[test]
    fn the_guide_has_everything_the_demo_hotel_does() {
        let page = std::fs::read_to_string(page()).unwrap_or_default().replace("\r\n", "\n");
        assert!(page == written(), "docs/plugins/reference/demo-hotel.md is out of date. Write it again with `{COMMAND}`");
    }

    #[test]
    #[ignore = "it writes the page"]
    fn write_the_page_of_the_demo_hotel() {
        std::fs::write(page(), written()).expect("the page of the guide");
    }
}
