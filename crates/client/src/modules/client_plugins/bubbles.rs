use plugins::bubbles::Bubble;

const NORMAL: i32 = 0;

/// The number of the style in the table of the client.
pub fn number(bubble: Bubble) -> Option<i32> {
    Some(match bubble {
        Bubble::Normal => 0,
        Bubble::Generic => 1,
        Bubble::Bot => 2,
        Bubble::Red => 3,
        Bubble::Blue => 4,
        Bubble::Yellow => 5,
        Bubble::Green => 6,
        Bubble::Grey => 7,
        Bubble::FortuneTeller => 8,
        Bubble::ZombieHand => 9,
        Bubble::Skeleton => 10,
        Bubble::SkyBlue => 11,
        Bubble::Pink => 12,
        Bubble::Purple => 13,
        Bubble::DarkYellow => 14,
        Bubble::DarkTurquoise => 15,
        Bubble::Hearts => 16,
        Bubble::GothicRose => 17,
        Bubble::Piglet => 19,
        Bubble::SausageDog => 20,
        Bubble::Laser => 21,
        Bubble::Dragon => 22,
        Bubble::Staff => 23,
        Bubble::Bats => 24,
        Bubble::Console => 25,
        Bubble::SteampunkPipe => 26,
        Bubble::Storm => 27,
        Bubble::Parrot => 28,
        Bubble::Pirate => 29,
        Bubble::GuideBot => 30,
        Bubble::RentableBot => 31,
        Bubble::Skelestock => 32,
        Bubble::LargeFrank => 33,
        Bubble::Notice => 34,
        Bubble::Goat => 35,
        Bubble::Santa => 36,
        Bubble::Ambassador => 37,
        Bubble::Radio => 38,
        Bubble::SnowStormRed => 120,
        Bubble::SnowStormBlue => 121,
        Bubble::TeamRed => 130,
        Bubble::TeamBlue => 131,
        Bubble::TeamYellow => 132,
        Bubble::TeamGreen => 133,
        Bubble::NoticeRed => 200,
        Bubble::NoticeGreen => 201,
        Bubble::NoticeBlue => 202,
        Bubble::NoticeAlert => 210,
        Bubble::NoticeInfo => 211,
        Bubble::NoticeWarning => 212,
        Bubble::NoticeWrong => 220,
        Bubble::NoticeWrongCircle => 221,
        Bubble::NoticeCorrect => 222,
        Bubble::NoticeCorrectCircle => 223,
        Bubble::NoticeQuestion => 224,
        Bubble::NoticeQuestionCircle => 225,
        Bubble::NoticeUp => 226,
        Bubble::NoticeUpCircle => 227,
        Bubble::NoticeDown => 228,
        Bubble::NoticeDownCircle => 229,
        Bubble::NoticeSkull => 250,
        Bubble::NoticeSkullTwo => 251,
        Bubble::NoticeMagnifier => 252,
        Bubble::WiredSpeaker => 253,
        Bubble::AvatarBronze => 1000,
        Bubble::AvatarGold => 1001,
        Bubble::AvatarDiamond => 1002,
        Bubble::AvatarRainbow => 1003,
        Bubble::AvatarTrippy => 1004,
        Bubble::AvatarUltraTrippy => 1005,
        Bubble::Mvhq => 1006,
        Bubble::MetaKey => 1007,
        Bubble::AvatarCrafted => 1010,
        Bubble::BalloonOrange => 1011,
        Bubble::BalloonBlue => 1012,
        Bubble::OrigamiOrange => 1013,
        Bubble::OrigamiBlue => 1014,
        Bubble::ChocolateDark => 1015,
        Bubble::ChocolateWhite => 1016,
        Bubble::Clay => 1017,
        Bubble::Scroll => 1018,
        Bubble::Pillow => 1019,
        Bubble::Bobba => 1020,
        Bubble::PinkTube => 1021,
        Bubble::Keycaps => 1022,
        Bubble::Christmas => 1023,
        Bubble::Rocky => 1024,
        Bubble::Ice => 1025,
        Bubble::Aurora => 1026,
        Bubble::Money => 1027,
        Bubble::GoldBar => 1028,
        Bubble::Recycled => 10000,
        Bubble::PaintSplatter => 10001,
        _ => return None,
    })
}

pub fn style(bubble: Bubble) -> i32 {
    number(bubble).unwrap_or(NORMAL)
}

/// A style the client does not have is drawn as the normal one.
pub fn bubble(style: i32) -> Bubble {
    Bubble::ALL.iter().copied().find(|&bubble| number(bubble) == Some(style)).unwrap_or(Bubble::Normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bubble_has_its_own_style() {
        for &known in Bubble::ALL {
            assert_eq!(number(known).map(bubble), Some(known));
        }
        assert_eq!(bubble(-5), Bubble::Normal);
    }
}
