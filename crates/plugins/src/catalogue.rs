//! Every enum of the API, for the catalogue of the client.

use crate::choices::Choices;
use crate::events::{AlertSource, FloorChange};
use crate::prelude::*;

/// Every enum a plugin can choose from. A new one is one line here.
pub const ENUMS: &[Choices] = &[
    Again::LISTED,
    AlertSource::LISTED,
    Alike::LISTED,
    BanTime::LISTED,
    Belongings::LISTED,
    Bubble::LISTED,
    ClientSetting::LISTED,
    Club::LISTED,
    Corner::LISTED,
    Currency::LISTED,
    Cursor::LISTED,
    Dance::LISTED,
    Direction::LISTED,
    Door::LISTED,
    Expression::LISTED,
    FloorChange::LISTED,
    Gender::LISTED,
    GroupDoor::LISTED,
    GroupRole::LISTED,
    Holder::LISTED,
    HotelName::LISTED,
    Incoming::LISTED,
    Key::LISTED,
    LookIn::LISTED,
    LookPart::LISTED,
    MarketOrder::LISTED,
    Menu::LISTED,
    Modifier::LISTED,
    NameTag::LISTED,
    NotificationKind::LISTED,
    Outgoing::LISTED,
    Page::LISTED,
    Panel::LISTED,
    PetOrder::LISTED,
    Pose::LISTED,
    Posture::LISTED,
    PrizeSource::LISTED,
    Relationship::LISTED,
    RoomList::LISTED,
    RoomPart::LISTED,
    RoomRights::LISTED,
    RoomShow::LISTED,
    SaleState::LISTED,
    ScreenPart::LISTED,
    Sign::LISTED,
    SnowWarStage::LISTED,
    Sound::LISTED,
    Speaker::LISTED,
    TaskState::LISTED,
    TextPlace::LISTED,
    Trading::LISTED,
    Voice::LISTED,
    Volume::LISTED,
    Vote::LISTED,
    WallSide::LISTED,
    Weekday::LISTED,
    WhoCan::LISTED,
    WiredKind::LISTED,
    WordLook::LISTED,
    Zoom::LISTED,
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn declared(folder: &Path, found: &mut Vec<String>) {
        for entry in folder.read_dir().expect("the sources").flatten() {
            let path = entry.path();
            if path.is_dir() {
                declared(&path, found);
            } else {
                let text = std::fs::read_to_string(&path).expect("a source");
                let mut lines = text.lines();
                while let Some(line) = lines.next() {
                    if line == "choices! {" || line == "messages! {" {
                        let name = lines.by_ref().map(str::trim).find(|line| !line.starts_with("///"));
                        found.extend(name.and_then(|name| name.strip_suffix(" {")).map(str::to_owned));
                    }
                }
            }
        }
    }

    #[test]
    fn every_enum_is_in_the_catalogue() {
        let mut found = Vec::new();
        declared(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        found.sort_unstable();
        let listed: Vec<_> = ENUMS.iter().map(|list| list.name).collect();
        assert_eq!(listed, found, "add the enum to `ENUMS`, in alphabetical order");
    }

    #[test]
    fn a_list_says_the_same_as_its_enum() {
        let sounds: Vec<_> = Sound::ALL.iter().map(|sound| (sound.name(), sound.description())).collect();
        assert_eq!(Sound::LISTED.choices.iter().map(|choice| (choice.name, choice.description)).collect::<Vec<_>>(), sounds);
        assert_eq!((Sound::LISTED.name, Sound::LISTED.description), ("Sound", "A sound of the client."));
    }
}
