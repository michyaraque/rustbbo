use crate::api::Chat;

choices! {
    /// A bubble of the chat.
    Bubble {
        /// The usual white bubble.
        Normal,
        /// The bubble of the messages of the room. Only for your own notices.
        Generic,
        /// The bubble of a bot of the hotel. Only for your own notices.
        Bot,
        /// A red bubble.
        Red,
        /// A blue bubble.
        Blue,
        /// A yellow bubble.
        Yellow,
        /// A green bubble.
        Green,
        /// A grey bubble.
        Grey,
        /// The fortune teller. Only for your own notices.
        FortuneTeller,
        /// A zombie hand, of the club.
        ZombieHand,
        /// A skeleton, of the club.
        Skeleton,
        /// A sky blue bubble, of the club.
        SkyBlue,
        /// A pink bubble, of the club.
        Pink,
        /// A purple bubble, of the club.
        Purple,
        /// A dark yellow bubble, of the club.
        DarkYellow,
        /// A dark turquoise bubble, of the club.
        DarkTurquoise,
        /// Hearts, of the club.
        Hearts,
        /// A gothic rose, of the club.
        GothicRose,
        /// A piglet, of the club.
        Piglet,
        /// A sausage dog, of the club.
        SausageDog,
        /// A mouth that fires a laser, of the club.
        Laser,
        /// A dragon, of the club.
        Dragon,
        /// The bubble of the staff.
        Staff,
        /// Bats, of the club.
        Bats,
        /// An old console, of the club.
        Console,
        /// A steampunk pipe, of the club.
        SteampunkPipe,
        /// A storm, of the club.
        Storm,
        /// A parrot. Only for your own notices.
        Parrot,
        /// A pirate, of the club.
        Pirate,
        /// The bot that guides new users. Only for your own notices.
        GuideBot,
        /// The bots of the rooms. Only for your own notices.
        RentableBot,
        /// The skeleton that sells. Only for your own notices.
        Skelestock,
        /// The butler of the hotel, large. Only for your own notices.
        LargeFrank,
        /// A plain notice. Only for your own notices.
        Notice,
        /// A goat. Only for your own notices.
        Goat,
        /// Santa. Only for your own notices.
        Santa,
        /// The bubble of the ambassadors.
        Ambassador,
        /// A radio. Only for your own notices.
        Radio,
        /// The red team of the snow game. Only for your own notices.
        SnowStormRed,
        /// The blue team of the snow game. Only for your own notices.
        SnowStormBlue,
        /// The red team of a game. Only for your own notices.
        TeamRed,
        /// The blue team of a game. Only for your own notices.
        TeamBlue,
        /// The yellow team of a game. Only for your own notices.
        TeamYellow,
        /// The green team of a game. Only for your own notices.
        TeamGreen,
        /// A red notice. Only for your own notices.
        NoticeRed,
        /// A green notice. Only for your own notices.
        NoticeGreen,
        /// A blue notice. Only for your own notices.
        NoticeBlue,
        /// A notice with an alert sign. Only for your own notices.
        NoticeAlert,
        /// A notice with an information sign. Only for your own notices.
        NoticeInfo,
        /// A notice with a warning sign. Only for your own notices.
        NoticeWarning,
        /// A notice with a cross. Only for your own notices.
        NoticeWrong,
        /// A notice with a cross in a circle. Only for your own notices.
        NoticeWrongCircle,
        /// A notice with a tick. Only for your own notices.
        NoticeCorrect,
        /// A notice with a tick in a circle. Only for your own notices.
        NoticeCorrectCircle,
        /// A notice with a question mark. Only for your own notices.
        NoticeQuestion,
        /// A notice with a question mark in a circle. Only for your own notices.
        NoticeQuestionCircle,
        /// A notice with an arrow up. Only for your own notices.
        NoticeUp,
        /// A notice with an arrow up in a circle. Only for your own notices.
        NoticeUpCircle,
        /// A notice with an arrow down. Only for your own notices.
        NoticeDown,
        /// A notice with an arrow down in a circle. Only for your own notices.
        NoticeDownCircle,
        /// A notice with a skull. Only for your own notices.
        NoticeSkull,
        /// A notice with another skull. Only for your own notices.
        NoticeSkullTwo,
        /// A notice with a magnifier. Only for your own notices.
        NoticeMagnifier,
        /// The speaker of the wired. Only for your own notices.
        WiredSpeaker,
        /// The bronze avatar, a collectible.
        AvatarBronze,
        /// The gold avatar, a collectible.
        AvatarGold,
        /// The diamond avatar, a collectible.
        AvatarDiamond,
        /// The rainbow avatar, a collectible.
        AvatarRainbow,
        /// The trippy avatar, a collectible.
        AvatarTrippy,
        /// The ultra trippy avatar, a collectible.
        AvatarUltraTrippy,
        /// The headquarters bubble, a collectible.
        Mvhq,
        /// The key bubble, a collectible.
        MetaKey,
        /// The crafted avatar, a collectible.
        AvatarCrafted,
        /// An orange balloon, a collectible.
        BalloonOrange,
        /// A blue balloon, a collectible.
        BalloonBlue,
        /// Orange origami, a collectible.
        OrigamiOrange,
        /// Blue origami, a collectible.
        OrigamiBlue,
        /// Dark chocolate, a collectible.
        ChocolateDark,
        /// White chocolate, a collectible.
        ChocolateWhite,
        /// Clay, a collectible.
        Clay,
        /// A scroll, a collectible.
        Scroll,
        /// A pillow, a collectible.
        Pillow,
        /// The bobba bubble, a collectible.
        Bobba,
        /// A pink tube, a collectible.
        PinkTube,
        /// The keys of a keyboard, a collectible.
        Keycaps,
        /// The Christmas bubble, a collectible.
        Christmas,
        /// A rock, a collectible.
        Rocky,
        /// Ice, a collectible.
        Ice,
        /// An aurora, a collectible.
        Aurora,
        /// Money, a collectible.
        Money,
        /// A gold bar, a collectible.
        GoldBar,
        /// A recycled bubble, from the shop.
        Recycled,
        /// Splashes of paint, from the shop.
        PaintSplatter,
    }
}

impl Bubble {
    /// Says it to the room with this bubble, when it is one of yours.
    #[track_caller]
    pub fn say(self, text: impl ToString) {
        Chat.say_with(Voice::Say, text, self);
    }

    /// Shouts it to the room with this bubble, when it is one of yours.
    #[track_caller]
    pub fn shout(self, text: impl ToString) {
        Chat.say_with(Voice::Shout, text, self);
    }

    /// Whispers it to a user with this bubble, when it is one of yours.
    #[track_caller]
    pub fn whisper(self, name: impl ToString, text: impl ToString) {
        Chat.whisper_with(name, text, self);
    }

    /// Shows a line only you can see with this bubble, whichever it is.
    #[track_caller]
    pub fn notice(self, text: impl ToString) {
        Chat.notice_with(text, self);
    }
}

choices! {
    /// How something is said.
    Voice {
        /// Said to those who are near.
        Say,
        /// Shouted to the whole room.
        Shout,
        /// Whispered to one user.
        Whisper,
    }
}

choices! {
    /// Somebody who speaks in a room.
    Speaker {
        /// A user.
        User,
        /// A pet.
        Pet,
        /// A bot.
        Bot,
    }
}
