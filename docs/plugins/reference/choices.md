# Choices

This page is written from the code. Do not change it by hand.

Every enum. All of them have `ALL`, a list with every choice, and `name()` and `description()`. They can be settings, and `ui.choice` and `ui.radio` show them.

[Again](#again) · [AlertSource](#alertsource) · [Alike](#alike) · [BanTime](#bantime) · [Belongings](#belongings) · [Bubble](#bubble) · [ClientSetting](#clientsetting) · [Club](#club) · [Corner](#corner) · [Currency](#currency) · [Cursor](#cursor) · [Dance](#dance) · [Direction](#direction) · [Door](#door) · [Expression](#expression) · [FloorChange](#floorchange) · [Gender](#gender) · [GroupDoor](#groupdoor) · [GroupRole](#grouprole) · [Holder](#holder) · [HotelName](#hotelname) · [Key](#key) · [LookIn](#lookin) · [LookPart](#lookpart) · [MarketOrder](#marketorder) · [Menu](#menu) · [Modifier](#modifier) · [NameTag](#nametag) · [NotificationKind](#notificationkind) · [Page](#page) · [Panel](#panel) · [PetOrder](#petorder) · [Pose](#pose) · [Posture](#posture) · [PrizeSource](#prizesource) · [Relationship](#relationship) · [RoomList](#roomlist) · [RoomPart](#roompart) · [RoomRights](#roomrights) · [RoomShow](#roomshow) · [SaleState](#salestate) · [ScreenPart](#screenpart) · [Sign](#sign) · [SnowWarStage](#snowwarstage) · [Sound](#sound) · [Speaker](#speaker) · [TaskState](#taskstate) · [TextPlace](#textplace) · [Trading](#trading) · [Voice](#voice) · [Volume](#volume) · [Vote](#vote) · [WallSide](#wallside) · [Weekday](#weekday) · [WhoCan](#whocan) · [WiredKind](#wiredkind) · [WordLook](#wordlook) · [Zoom](#zoom)

## Again

Whether something happens one time or goes on.

| Choice | What it is |
|---|---|
| `Again::Once` | Only one time. |
| `Again::Always` | Until it is stopped. |

## AlertSource

Who sends an alert.

| Choice | What it is |
|---|---|
| `AlertSource::Hotel` | The hotel, to everybody. |
| `AlertSource::MessageOfTheDay` | The message of the day. |

## Alike

What makes a furni be like another, to paint them together.

| Choice | What it is |
|---|---|
| `Alike::Color` | They are painted with the same colour, whatever they are. |
| `Alike::Kind` | They are of the same kind, with any colour. |
| `Alike::KindAndColor` | They are of the same kind and painted with the same colour. |

## BanTime

How long a user stays out of a room.

| Choice | What it is |
|---|---|
| `BanTime::Hour` | One hour. |
| `BanTime::Day` | One day. |
| `BanTime::Forever` | Until the owner forgives them. |

## Belongings

A part of the inventory.

| Choice | What it is |
|---|---|
| `Belongings::Furni` | The furni. |
| `Belongings::Badges` | The badges. |
| `Belongings::Bots` | The bots. |
| `Belongings::Pets` | The pets. |

## Bubble

A bubble of the chat.

| Method | What it does | Permission |
|---|---|---|
| `say(text: impl ToString)` | Says it to the room with this bubble, when it is one of yours. | [speak](permissions.md#speak) |
| `shout(text: impl ToString)` | Shouts it to the room with this bubble, when it is one of yours. | [speak](permissions.md#speak) |
| `whisper(name: impl ToString, text: impl ToString)` | Whispers it to a user with this bubble, when it is one of yours. | [speak](permissions.md#speak) |
| `notice(text: impl ToString)` | Shows a line only you can see with this bubble, whichever it is. |  |

| Choice | What it is |
|---|---|
| `Bubble::Normal` | The usual white bubble. |
| `Bubble::Generic` | The bubble of the messages of the room. Only for your own notices. |
| `Bubble::Bot` | The bubble of a bot of the hotel. Only for your own notices. |
| `Bubble::Red` | A red bubble. |
| `Bubble::Blue` | A blue bubble. |
| `Bubble::Yellow` | A yellow bubble. |
| `Bubble::Green` | A green bubble. |
| `Bubble::Grey` | A grey bubble. |
| `Bubble::FortuneTeller` | The fortune teller. Only for your own notices. |
| `Bubble::ZombieHand` | A zombie hand, of the club. |
| `Bubble::Skeleton` | A skeleton, of the club. |
| `Bubble::SkyBlue` | A sky blue bubble, of the club. |
| `Bubble::Pink` | A pink bubble, of the club. |
| `Bubble::Purple` | A purple bubble, of the club. |
| `Bubble::DarkYellow` | A dark yellow bubble, of the club. |
| `Bubble::DarkTurquoise` | A dark turquoise bubble, of the club. |
| `Bubble::Hearts` | Hearts, of the club. |
| `Bubble::GothicRose` | A gothic rose, of the club. |
| `Bubble::Piglet` | A piglet, of the club. |
| `Bubble::SausageDog` | A sausage dog, of the club. |
| `Bubble::Laser` | A mouth that fires a laser, of the club. |
| `Bubble::Dragon` | A dragon, of the club. |
| `Bubble::Staff` | The bubble of the staff. |
| `Bubble::Bats` | Bats, of the club. |
| `Bubble::Console` | An old console, of the club. |
| `Bubble::SteampunkPipe` | A steampunk pipe, of the club. |
| `Bubble::Storm` | A storm, of the club. |
| `Bubble::Parrot` | A parrot. Only for your own notices. |
| `Bubble::Pirate` | A pirate, of the club. |
| `Bubble::GuideBot` | The bot that guides new users. Only for your own notices. |
| `Bubble::RentableBot` | The bots of the rooms. Only for your own notices. |
| `Bubble::Skelestock` | The skeleton that sells. Only for your own notices. |
| `Bubble::LargeFrank` | The butler of the hotel, large. Only for your own notices. |
| `Bubble::Notice` | A plain notice. Only for your own notices. |
| `Bubble::Goat` | A goat. Only for your own notices. |
| `Bubble::Santa` | Santa. Only for your own notices. |
| `Bubble::Ambassador` | The bubble of the ambassadors. |
| `Bubble::Radio` | A radio. Only for your own notices. |
| `Bubble::SnowStormRed` | The red team of the snow game. Only for your own notices. |
| `Bubble::SnowStormBlue` | The blue team of the snow game. Only for your own notices. |
| `Bubble::TeamRed` | The red team of a game. Only for your own notices. |
| `Bubble::TeamBlue` | The blue team of a game. Only for your own notices. |
| `Bubble::TeamYellow` | The yellow team of a game. Only for your own notices. |
| `Bubble::TeamGreen` | The green team of a game. Only for your own notices. |
| `Bubble::NoticeRed` | A red notice. Only for your own notices. |
| `Bubble::NoticeGreen` | A green notice. Only for your own notices. |
| `Bubble::NoticeBlue` | A blue notice. Only for your own notices. |
| `Bubble::NoticeAlert` | A notice with an alert sign. Only for your own notices. |
| `Bubble::NoticeInfo` | A notice with an information sign. Only for your own notices. |
| `Bubble::NoticeWarning` | A notice with a warning sign. Only for your own notices. |
| `Bubble::NoticeWrong` | A notice with a cross. Only for your own notices. |
| `Bubble::NoticeWrongCircle` | A notice with a cross in a circle. Only for your own notices. |
| `Bubble::NoticeCorrect` | A notice with a tick. Only for your own notices. |
| `Bubble::NoticeCorrectCircle` | A notice with a tick in a circle. Only for your own notices. |
| `Bubble::NoticeQuestion` | A notice with a question mark. Only for your own notices. |
| `Bubble::NoticeQuestionCircle` | A notice with a question mark in a circle. Only for your own notices. |
| `Bubble::NoticeUp` | A notice with an arrow up. Only for your own notices. |
| `Bubble::NoticeUpCircle` | A notice with an arrow up in a circle. Only for your own notices. |
| `Bubble::NoticeDown` | A notice with an arrow down. Only for your own notices. |
| `Bubble::NoticeDownCircle` | A notice with an arrow down in a circle. Only for your own notices. |
| `Bubble::NoticeSkull` | A notice with a skull. Only for your own notices. |
| `Bubble::NoticeSkullTwo` | A notice with another skull. Only for your own notices. |
| `Bubble::NoticeMagnifier` | A notice with a magnifier. Only for your own notices. |
| `Bubble::WiredSpeaker` | The speaker of the wired. Only for your own notices. |
| `Bubble::AvatarBronze` | The bronze avatar, a collectible. |
| `Bubble::AvatarGold` | The gold avatar, a collectible. |
| `Bubble::AvatarDiamond` | The diamond avatar, a collectible. |
| `Bubble::AvatarRainbow` | The rainbow avatar, a collectible. |
| `Bubble::AvatarTrippy` | The trippy avatar, a collectible. |
| `Bubble::AvatarUltraTrippy` | The ultra trippy avatar, a collectible. |
| `Bubble::Mvhq` | The headquarters bubble, a collectible. |
| `Bubble::MetaKey` | The key bubble, a collectible. |
| `Bubble::AvatarCrafted` | The crafted avatar, a collectible. |
| `Bubble::BalloonOrange` | An orange balloon, a collectible. |
| `Bubble::BalloonBlue` | A blue balloon, a collectible. |
| `Bubble::OrigamiOrange` | Orange origami, a collectible. |
| `Bubble::OrigamiBlue` | Blue origami, a collectible. |
| `Bubble::ChocolateDark` | Dark chocolate, a collectible. |
| `Bubble::ChocolateWhite` | White chocolate, a collectible. |
| `Bubble::Clay` | Clay, a collectible. |
| `Bubble::Scroll` | A scroll, a collectible. |
| `Bubble::Pillow` | A pillow, a collectible. |
| `Bubble::Bobba` | The bobba bubble, a collectible. |
| `Bubble::PinkTube` | A pink tube, a collectible. |
| `Bubble::Keycaps` | The keys of a keyboard, a collectible. |
| `Bubble::Christmas` | The Christmas bubble, a collectible. |
| `Bubble::Rocky` | A rock, a collectible. |
| `Bubble::Ice` | Ice, a collectible. |
| `Bubble::Aurora` | An aurora, a collectible. |
| `Bubble::Money` | Money, a collectible. |
| `Bubble::GoldBar` | A gold bar, a collectible. |
| `Bubble::Recycled` | A recycled bubble, from the shop. |
| `Bubble::PaintSplatter` | Splashes of paint, from the shop. |

## ClientSetting

A setting the player can toggle in the client settings, although plugins can also override it.

| Method | What it does |
|---|---|
| `is_on() -> bool` | Whether it is on now. |
| `turn_on()` | Turns it on while the plugin runs. The player gets their own back when it stops. |
| `turn_off()` | Turns it off while the plugin runs. The player gets their own back when it stops. |
| `reset()` | Leaves it as the player has it. |

| Choice | What it is |
|---|---|
| `ClientSetting::VerticalSync` | The pictures wait for the monitor, so that they are not cut when something moves. |
| `ClientSetting::PerformancePanel` | The panel with the pictures each second, the times and the memory. |
| `ClientSetting::MuteInBackground` | The client is silent while another window is in front. |
| `ClientSetting::Translator` | The translator of the chat. The player is asked before a language is downloaded. |
| `ClientSetting::TranslateReceived` | With the translator on, what others say is translated. |
| `ClientSetting::TranslateSent` | With the translator on, what you say is translated. |
| `ClientSetting::FollowAvatar` | The camera stays on you as you walk. |
| `ClientSetting::ClickThroughAvatars` | The clicks on a user reach what is behind them. |

## Club

The club you belong to.

| Choice | What it is |
|---|---|
| `Club::None` | None. |
| `Club::Club` | The club. |
| `Club::Vip` | The VIP club. |

## Corner

A corner of the room.

| Choice | What it is |
|---|---|
| `Corner::TopLeft` | Above and on the left. |
| `Corner::TopRight` | Above and on the right. |
| `Corner::BottomLeft` | Below and on the left, over the bottom bar. |
| `Corner::BottomRight` | Below and on the right, over the bottom bar. |

## Currency

A kind of money.

| Method | What it does | Permission |
|---|---|---|
| `amount() -> i32` | How much you have. | [purse](permissions.md#purse) |

| Choice | What it is |
|---|---|
| `Currency::Credits` | The credits. |
| `Currency::Duckets` | The duckets. |
| `Currency::Diamonds` | The diamonds. |
| `Currency::Silver` | The silver of the collectibles. |
| `Currency::Emeralds` | The emeralds of the collectibles. |
| `Currency::SeasonalOne` | The first currency of the season, which changes with the hotel. |
| `Currency::SeasonalTwo` | The second currency of the season. |
| `Currency::SeasonalThree` | The third currency of the season. |
| `Currency::SeasonalFour` | The fourth currency of the season. |
| `Currency::SeasonalFive` | The fifth currency of the season. |

## Cursor

The pointer of the mouse over something of the room.

| Choice | What it is |
|---|---|
| `Cursor::Usual` | The one the client puts there. |
| `Cursor::Arrow` | The arrow. |
| `Cursor::Hand` | The hand of what can be clicked. |
| `Cursor::Text` | The bar of what can be written. |
| `Cursor::Help` | The arrow with a question mark. |
| `Cursor::Crosshair` | A thin cross, to aim. |
| `Cursor::Move` | The four arrows of what can be moved. |
| `Cursor::Grab` | An open hand. |
| `Cursor::Grabbing` | A closed hand. |
| `Cursor::Wait` | The clock of what is not ready. |
| `Cursor::NotAllowed` | The sign of what cannot be done. |
| `Cursor::ZoomIn` | A magnifier with a plus. |
| `Cursor::ZoomOut` | A magnifier with a minus. |
| `Cursor::Hidden` | None at all. |

## Dance

A dance.

| Choice | What it is |
|---|---|
| `Dance::Stop` | Standing still. |
| `Dance::Normal` | The usual dance. |
| `Dance::PogoMogo` | The Pogo Mogo, of the club. |
| `Dance::DuckFunk` | The Duck Funk, of the club. |
| `Dance::Rollie` | The Rollie, of the club. |

## Direction

Where something looks. `South` and `East` look to the front of the screen.

| Method | What it does |
|---|---|
| `from(tile: impl Into<Tile>) -> Tile` | The tile beside another one in this direction. |

| Choice | What it is |
|---|---|
| `Direction::North` | To the right and back. |
| `Direction::NorthEast` | To the right. |
| `Direction::East` | To the right and front. |
| `Direction::SouthEast` | To the front. |
| `Direction::South` | To the left and front. |
| `Direction::SouthWest` | To the left. |
| `Direction::West` | To the left and back. |
| `Direction::NorthWest` | To the back. |

## Door

Who can enter a room.

| Choice | What it is |
|---|---|
| `Door::Open` | Everybody. |
| `Door::Doorbell` | The ones the owner lets in. |
| `Door::Password` | The ones who know the password. |
| `Door::Invisible` | The ones who can see it. |
| `Door::Limited` | Some people, as the hotel decides. |

## Expression

A gesture of your avatar.

| Method | What it does | Permission |
|---|---|---|
| `show()` | Does it with your avatar. | [look](permissions.md#look) |

| Choice | What it is |
|---|---|
| `Expression::Wave` | Waves the hand. |
| `Expression::Kiss` | Blows a kiss, for the club. |
| `Expression::Laugh` | Laughs, for the club. |
| `Expression::Sleep` | Falls asleep. |
| `Expression::Jump` | Jumps, for the club. |
| `Expression::ThumbUp` | Gives respect with the thumb. |
| `Expression::SixSeven` | The 67, for the club and only when the hotel has it on. |

## FloorChange

Why what is drawn in the editor of the floor changed.

| Choice | What it is |
|---|---|
| `FloorChange::Loaded` | It came from the room: the editor opened, or went back to the floor of the room. |
| `FloorChange::Drawn` | The player drew something, and has let go of the button of the mouse. |
| `FloorChange::ByPlugin` | A plugin changed it with `FloorEditor.set_plan(…)`. |

## Gender

The gender of an avatar, which decides the clothes it can wear.

| Choice | What it is |
|---|---|
| `Gender::Male` | Clothes for boys. |
| `Gender::Female` | Clothes for girls. |

## GroupDoor

Who may enter a group.

| Choice | What it is |
|---|---|
| `GroupDoor::Open` | Anybody. |
| `GroupDoor::OnRequest` | Those its administrators accept. |
| `GroupDoor::Closed` | Nobody. |

## GroupRole

What somebody is in a group.

| Choice | What it is |
|---|---|
| `GroupRole::Outsider` | They are not in it. |
| `GroupRole::Waiting` | They asked to enter and wait. |
| `GroupRole::Member` | A member. |
| `GroupRole::Admin` | An administrator. |
| `GroupRole::Owner` | The owner. |
| `GroupRole::Blocked` | They may not enter. |
| `GroupRole::Invited` | They have been invited. |

## Holder

What has a variable of the wired.

| Choice | What it is |
|---|---|
| `Holder::Furni` | Each furni has its own value. |
| `Holder::User` | Each user has their own value. |
| `Holder::Room` | The room has one value. |
| `Holder::Run` | It only exists while a wired runs. |

## HotelName

A hotel, by the end of its address.

| Choice | What it is |
|---|---|
| `HotelName::Com` | The one in English, `.com`. |
| `HotelName::Nl` | The Dutch one, `.nl`. |
| `HotelName::De` | The German one, `.de`. |
| `HotelName::Fr` | The French one, `.fr`. |
| `HotelName::It` | The Italian one, `.it`. |
| `HotelName::Es` | The Spanish one, `.es`. |
| `HotelName::Fi` | The Finnish one, `.fi`. |
| `HotelName::ComBr` | The Brazilian one, `.com.br`. |
| `HotelName::ComTr` | The Turkish one, `.com.tr`. |

## Key

A key of the keyboard.

| Choice | What it is |
|---|---|
| `Key::F1` | The F1 key. |
| `Key::F2` | The F2 key. |
| `Key::F3` | The F3 key. |
| `Key::F4` | The F4 key. |
| `Key::F5` | The F5 key. |
| `Key::F6` | The F6 key. |
| `Key::F7` | The F7 key. |
| `Key::F8` | The F8 key. |
| `Key::F9` | The F9 key. |
| `Key::F10` | The F10 key. |
| `Key::F11` | The F11 key. |
| `Key::F12` | The F12 key. |
| `Key::A` | The A key. |
| `Key::B` | The B key. |
| `Key::C` | The C key. |
| `Key::D` | The D key. |
| `Key::E` | The E key. |
| `Key::F` | The F key. |
| `Key::G` | The G key. |
| `Key::H` | The H key. |
| `Key::I` | The I key. |
| `Key::J` | The J key. |
| `Key::K` | The K key. |
| `Key::L` | The L key. |
| `Key::M` | The M key. |
| `Key::N` | The N key. |
| `Key::O` | The O key. |
| `Key::P` | The P key. |
| `Key::Q` | The Q key. |
| `Key::R` | The R key. |
| `Key::S` | The S key. |
| `Key::T` | The T key. |
| `Key::U` | The U key. |
| `Key::V` | The V key. |
| `Key::W` | The W key. |
| `Key::X` | The X key. |
| `Key::Y` | The Y key. |
| `Key::Z` | The Z key. |
| `Key::Digit0` | The 0 key. |
| `Key::Digit1` | The 1 key. |
| `Key::Digit2` | The 2 key. |
| `Key::Digit3` | The 3 key. |
| `Key::Digit4` | The 4 key. |
| `Key::Digit5` | The 5 key. |
| `Key::Digit6` | The 6 key. |
| `Key::Digit7` | The 7 key. |
| `Key::Digit8` | The 8 key. |
| `Key::Digit9` | The 9 key. |
| `Key::Space` | The space bar. |
| `Key::Enter` | The Enter key. |
| `Key::Escape` | The Escape key. |
| `Key::Tab` | The Tab key. |
| `Key::Backspace` | The key that erases backwards. |
| `Key::Delete` | The Delete key. |
| `Key::Insert` | The Insert key. |
| `Key::Home` | The Home key. |
| `Key::End` | The End key. |
| `Key::PageUp` | The Page Up key. |
| `Key::PageDown` | The Page Down key. |
| `Key::Up` | The up arrow. |
| `Key::Down` | The down arrow. |
| `Key::Left` | The left arrow. |
| `Key::Right` | The right arrow. |
| `Key::Plus` | The + key. |
| `Key::Minus` | The - key. |
| `Key::Comma` | The comma key. |
| `Key::Period` | The full stop key. |
| `Key::Ctrl` | The Ctrl key on its own. |
| `Key::Alt` | The Alt key on its own. |
| `Key::Shift` | The Shift key on its own. |

## LookIn

Where the navigator looks for the words.

| Choice | What it is |
|---|---|
| `LookIn::Anything` | Anywhere. |
| `LookIn::Name` | The name of the room. |
| `LookIn::Owner` | The name of its owner. |
| `LookIn::Tag` | Its tags. |
| `LookIn::Group` | The name of its group. |

## LookPart

A part of a look.

| Choice | What it is |
|---|---|
| `LookPart::Body` | The face and the body, with the colour of the skin. |
| `LookPart::Hair` | The hair. |
| `LookPart::Hat` | The hat. |
| `LookPart::HeadAccessory` | What goes on the head: crowns, ears, helmets. |
| `LookPart::Glasses` | The glasses. |
| `LookPart::FaceAccessory` | What goes on the face: masks, beards. |
| `LookPart::Shirt` | The shirt. |
| `LookPart::Print` | The print of the shirt. |
| `LookPart::Jacket` | The jacket. |
| `LookPart::ChestAccessory` | What goes on the chest: necklaces, scarves. |
| `LookPart::Trousers` | The trousers or the skirt. |
| `LookPart::Shoes` | The shoes. |
| `LookPart::Belt` | The belt. |
| `LookPart::Pet` | The small pet that goes with the avatar. |
| `LookPart::Extra` | Everything else: what goes on the back, in the hands or around the avatar. |

## MarketOrder

The order of the offers of the marketplace.

| Choice | What it is |
|---|---|
| `MarketOrder::Expensive` | The most expensive first. |
| `MarketOrder::Cheap` | The cheapest first. |
| `MarketOrder::MostSold` | The ones that sell most first. |
| `MarketOrder::LeastSold` | The ones that sell least first. |
| `MarketOrder::MostOffers` | The ones with more offers first. |
| `MarketOrder::FewestOffers` | The ones with fewer offers first. |

## Menu

A menu that opens over something of the room.

| Choice | What it is |
|---|---|
| `Menu::User` | The menu of another user. The method receives the `User`. |
| `Menu::Me` | Your own menu. The method receives your `User`. |
| `Menu::Bot` | The menu of a bot. The method receives the `Bot`. |
| `Menu::Pet` | The menu of a pet. The method receives the `Pet`. |
| `Menu::Furni` | The menu of a furni of the floor. The method receives the `Furni`. |
| `Menu::Friend` | The menu of a friend, in the friend list with the right button and in the friend bar. The method receives the `Friend`. |

## Modifier

A key held while another one is pressed.

| Method | What it does |
|---|---|
| `is_held() -> bool` | Whether it is held now: `Modifier::Shift.is_held()`. |

| Choice | What it is |
|---|---|
| `Modifier::Ctrl` | The Ctrl key, Cmd on a Mac. |
| `Modifier::Alt` | The Alt key, Option on a Mac. |
| `Modifier::Shift` | The Shift key. |

## NameTag

A name the client writes over a user, a bot or a pet.

| Choice | What it is |
|---|---|
| `NameTag::Hover` | The dark one, with the pointer on them or after a click. |
| `NameTag::Friend` | The green one of a friend who comes in or was already there. |

## NotificationKind

What a notification is about.

| Choice | What it is |
|---|---|
| `NotificationKind::Info` | Something to know. |
| `NotificationKind::Achievement` | An achievement of yours. |
| `NotificationKind::BadgeReceived` | A new badge. |
| `NotificationKind::Respect` | Somebody gave you respect. |
| `NotificationKind::RecyclerFinished` | The recycler has finished. |
| `NotificationKind::PetLevel` | A pet has a new level. |
| `NotificationKind::RoomMessagesPosted` | New messages in the forum of the room. |
| `NotificationKind::SoundMachine` | The song that plays. |
| `NotificationKind::Wired` | Something of the wired. |
| `NotificationKind::ChatIconReceived` | A new icon for the chat. |
| `NotificationKind::Earning` | Something you have earned. |
| `NotificationKind::FriendOnline` | A friend has come. |
| `NotificationKind::TreasureHunt` | The treasure hunt. |
| `NotificationKind::CollectibleOpening` | A collectible being opened. |
| `NotificationKind::Limited` | A limited edition. |
| `NotificationKind::Show` | The countdown to a show of the hotel. |

## Page

A window of the client.

| Method | What it does |
|---|---|
| `open()` | Opens it, or brings it to the front. |
| `close()` | Closes it. |
| `unlock()` | Lets it open always, also with the commands and the buttons of the client, until it is locked again or the plugin stops. These have conditions: `UserList`, `FurniList`, `FloorEditor`, `Camera` and `WiredMenu`. What is done in it is still for the hotel to accept. |
| `lock()` | Gives it its conditions back. |
| `is_open() -> bool` | Whether it is open now. |
| `size() -> Option<(u32, u32)>` | How wide and high it is, when it is open. |
| `resize(width: u32, height: u32)` | Makes it as wide and as high as you say, when it is open and the player can stretch it by its corner. It stays within what the player could do by hand and within the screen. |

| Choice | What it is |
|---|---|
| `Page::Settings` | The settings. |
| `Page::Inventory` | The inventory. |
| `Page::Catalog` | The shop. |
| `Page::Navigator` | The navigator, to look for rooms. |
| `Page::Friends` | The list of friends. |
| `Page::Messages` | The conversations with your friends. |
| `Page::LookEditor` | The editor of your look, with your effects. |
| `Page::Achievements` | The achievements. |
| `Page::Quests` | The quests. |
| `Page::DailyTasks` | The tasks of the day. |
| `Page::RewardTrack` | The first of your reward tracks. |
| `Page::Leaderboards` | The rankings of badges. |
| `Page::Calendar` | The calendar of the campaign, when there is one. |
| `Page::Earnings` | The safe with what you have earned. |
| `Page::Club` | The club: its days and its gifts. |
| `Page::Collectibles` | Your collectibles. |
| `Page::Groups` | The groups of the hotel and your invitations. |
| `Page::Forums` | The forums of your groups. |
| `Page::WiredMenu` | The menu of the wired of the room. |
| `Page::SafetyBook` | The book about safety. |
| `Page::RuleBook` | The book with the rules of the hotel. |
| `Page::Help` | The help. |
| `Page::Camera` | The camera. |
| `Page::ChatHistory` | What was said in the room. |
| `Page::RoomInfo` | The information of the room. |
| `Page::FloorEditor` | The editor of the floor of the room. |
| `Page::FurniList` | The list of the furni of the room. |
| `Page::UserList` | The list of the users of the room. |
| `Page::Profile` | The profile of a user. |

## Panel

A place beside the room where a view of the plugin can be.

| Choice | What it is |
|---|---|
| `Panel::User` | In the information of a user that is selected. The method can receive the `User` after the `Ui`. |
| `Panel::Furni` | In the information of a furni that is selected, on the floor or on a wall. The method can receive the `Furni` after the `Ui`. |
| `Panel::Side` | In the column on the right, always there. |
| `Panel::Pet` | In the information of a pet that is selected. The method can receive the `Pet` after the `Ui`. |
| `Panel::Bot` | In the information of a bot that is selected. The method can receive the `Bot` after the `Ui`. |
| `Panel::Bottom` | In a strip over the chat box, as wide as what it has, that the player can move by its left side. A `ui.title` is written above it. |

## PetOrder

Something a pet can be told to do. Each kind of pet learns some of them as its level grows.

| Choice | What it is |
|---|---|
| `PetOrder::Free` | Do what it wants. |
| `PetOrder::Sit` | Sit down. |
| `PetOrder::Down` | Lie down. |
| `PetOrder::Here` | Come to you. |
| `PetOrder::Beg` | Beg. |
| `PetOrder::PlayDead` | Play dead. |
| `PetOrder::Stay` | Stay where it is. |
| `PetOrder::Follow` | Follow you. |
| `PetOrder::Stand` | Stand up. |
| `PetOrder::Jump` | Jump. |
| `PetOrder::Speak` | Say something. |
| `PetOrder::Play` | Play. |
| `PetOrder::Silent` | Be quiet. |
| `PetOrder::Nest` | Go to its nest. |
| `PetOrder::Drink` | Drink. |
| `PetOrder::FollowLeft` | Follow you on your left. |
| `PetOrder::FollowRight` | Follow you on your right. |
| `PetOrder::PlayFootball` | Play football. |
| `PetOrder::ComeHere` | Come where you are. |
| `PetOrder::Bounce` | Bounce. |
| `PetOrder::Flat` | Lie flat. |
| `PetOrder::Dance` | Dance. |
| `PetOrder::Spin` | Spin round. |
| `PetOrder::SwitchTv` | Change the channel of the television. |
| `PetOrder::MoveForward` | Go forward. |
| `PetOrder::TurnLeft` | Turn to the left. |
| `PetOrder::TurnRight` | Turn to the right. |
| `PetOrder::Relax` | Relax. |
| `PetOrder::Croak` | Croak. |
| `PetOrder::Dip` | Take a dip. |
| `PetOrder::Wave` | Wave. |
| `PetOrder::Mambo` | Dance the mambo. |
| `PetOrder::HighJump` | Jump high. |
| `PetOrder::ChickenDance` | Dance like a chicken. |
| `PetOrder::TripleJump` | Jump three times. |
| `PetOrder::SpreadWings` | Spread its wings. |
| `PetOrder::BreatheFire` | Breathe fire. |
| `PetOrder::Hang` | Hang. |
| `PetOrder::Torch` | Light a torch. |
| `PetOrder::Swing` | Swing. |
| `PetOrder::Roll` | Roll over. |
| `PetOrder::RingOfFire` | Make a ring of fire. |
| `PetOrder::Eat` | Eat. |
| `PetOrder::WagTail` | Wag its tail. |
| `PetOrder::Count` | Count. |

## Pose

What the body of an avatar does.

| Choice | What it is |
|---|---|
| `Pose::Stand` | Standing still. |
| `Pose::Walk` | Walking. |
| `Pose::Sit` | Sitting. |
| `Pose::Lie` | Lying. |
| `Pose::Other` | Something else, such as swimming or what only a pet does. |

## Posture

How your avatar rests.

| Choice | What it is |
|---|---|
| `Posture::Stand` | Standing up. |
| `Posture::Sit` | Sitting on the floor. |

## PrizeSource

Where a prize comes from.

| Choice | What it is |
|---|---|
| `PrizeSource::Calendar` | A door of the calendar. |
| `PrizeSource::Recycler` | The recycler. |
| `PrizeSource::Crafting` | Making something out of other furni. |

## Relationship

What a friend is to you. The others see it in your profile.

| Choice | What it is |
|---|---|
| `Relationship::Heart` | Love: a heart. |
| `Relationship::Smile` | Friendship: a smile. |
| `Relationship::Skull` | Hate: a skull. |

## RoomList

A tab of the navigator.

| Choice | What it is |
|---|---|
| `RoomList::Official` | The public rooms. |
| `RoomList::Everyone` | The rooms of everybody. |
| `RoomList::Events` | The rooms with an event. |
| `RoomList::Mine` | Yours, your favourites, the last ones you visited and the ones of your friends. |

## RoomPart

What changes in a room.

| Choice | What it is |
|---|---|
| `RoomPart::Floor` | The pattern of the floor. |
| `RoomPart::Walls` | The pattern of the walls. |
| `RoomPart::Landscape` | The landscape of the windows. |
| `RoomPart::Thickness` | How thick the walls and the floor are, or whether there are walls. |
| `RoomPart::Shape` | The shape of the floor. |
| `RoomPart::HiddenArea` | A part of the floor that is hidden or shown again. |
| `RoomPart::Settings` | Its name, its description or its settings. |

## RoomRights

What you may do in the room where you are.

| Choice | What it is |
|---|---|
| `RoomRights::Visitor` | Nothing special. |
| `RoomRights::Rights` | You have rights. |
| `RoomRights::Member` | You are a member of its group and may decorate it. |
| `RoomRights::Admin` | You are an administrator of its group. |
| `RoomRights::Owner` | It is yours. |
| `RoomRights::Moderator` | You are a moderator of the hotel. |

## RoomShow

Something the whole room does for a moment.

| Method | What it does |
|---|---|
| `play()` | Does it now, only for you. |

| Choice | What it is |
|---|---|
| `RoomShow::Spin` | It turns. |
| `RoomShow::Shake` | It shakes. |
| `RoomShow::Disco` | The lights of a disco. |

## SaleState

What has happened to something you sell.

| Choice | What it is |
|---|---|
| `SaleState::Waiting` | Nobody has bought it yet. |
| `SaleState::Sold` | Somebody has bought it. |
| `SaleState::Expired` | Its time is over. |

## ScreenPart

A part of the screen that can be hidden.

| Method | What it does |
|---|---|
| `hide()` | Hides it until it is shown again or the plugin stops. |
| `show()` | Shows it again. |

| Choice | What it is |
|---|---|
| `ScreenPart::Information` | The information of the user or the furni that is selected. |
| `ScreenPart::RoomTools` | The tools of the room, on the left. |
| `ScreenPart::Side` | The column on the right: your money, the group of the room, the events and the offers. |
| `ScreenPart::Friends` | Your friends, in the bottom bar. |
| `ScreenPart::Bar` | The bottom bar with its icons. |
| `ScreenPart::IgnoredMark` | The mark over the head of those you ignore. |

## Sign

A sign your avatar holds up.

| Method | What it does | Permission |
|---|---|---|
| `show()` | Holds it up with your avatar. | [look](permissions.md#look) |

| Choice | What it is |
|---|---|
| `Sign::Zero` | The number 0. |
| `Sign::One` | The number 1. |
| `Sign::Two` | The number 2. |
| `Sign::Three` | The number 3. |
| `Sign::Four` | The number 4. |
| `Sign::Five` | The number 5. |
| `Sign::Six` | The number 6. |
| `Sign::Seven` | The number 7. |
| `Sign::Eight` | The number 8. |
| `Sign::Nine` | The number 9. |
| `Sign::Ten` | The number 10. |
| `Sign::Heart` | A heart. |
| `Sign::Skull` | A skull. |
| `Sign::Exclamation` | An exclamation mark. |
| `Sign::Football` | A football. |
| `Sign::Smile` | A smile. |
| `Sign::RedCard` | A red card. |
| `Sign::YellowCard` | A yellow card. |

## SnowWarStage

The part of a SnowWar match.

| Choice | What it is |
|---|---|
| `SnowWarStage::Gathering` | The players are gathering. |
| `SnowWarStage::Loading` | The arena is loading. |
| `SnowWarStage::Countdown` | The countdown before it starts. |
| `SnowWarStage::Playing` | The snowballs are flying. |
| `SnowWarStage::Ending` | The time is over. |
| `SnowWarStage::Over` | The results are shown. |

## Sound

A sound of the client.

| Method | What it does |
|---|---|
| `play()` | Plays it once. |
| `stop()` | Stops it, when it is playing. |

| Choice | What it is |
|---|---|
| `Sound::CameraShutter` | The shutter of the camera. |
| `Sound::CuckooClock` | The cuckoo clock of the furni. |
| `Sound::GameCountdown` | The countdown before a game. |
| `Sound::GameLost` | Losing a game. |
| `Sound::GameWon` | Winning a game. |
| `Sound::SnowballPickedUp` | Picking up a snowball. |
| `Sound::SnowballHit` | A snowball that hits, first take. |
| `Sound::SnowballHitAgain` | A snowball that hits, second take. |
| `Sound::SnowballHitThird` | A snowball that hits, third take. |
| `Sound::SnowballMade` | Making a snowball. |
| `Sound::SnowballMissed` | A snowball that misses. |
| `Sound::SnowballThrown` | Throwing a snowball. |
| `Sound::StepsOnSnow` | Steps on the snow. |
| `Sound::CallForHelp` | A new call for help, for moderators. |
| `Sound::Credits` | Credits that arrive or are spent. |
| `Sound::Duckets` | Duckets that arrive or are spent. |
| `Sound::GuideInvitation` | A guide invites you to their room. |
| `Sound::GuideRequest` | Somebody asks for a guide. |
| `Sound::MessageReceived` | A message of a friend. |
| `Sound::MessageSent` | A message sent to a friend. |
| `Sound::Respect` | Somebody gave you respect. |

## Speaker

Somebody who speaks in a room.

| Choice | What it is |
|---|---|
| `Speaker::User` | A user. |
| `Speaker::Pet` | A pet. |
| `Speaker::Bot` | A bot. |

## TaskState

How a daily task is.

| Choice | What it is |
|---|---|
| `TaskState::Active` | There is something left to do. |
| `TaskState::Completed` | It is done, and its prize is waiting. |
| `TaskState::Claimed` | You already have its prize. |

## TextPlace

Where a text is read.

| Choice | What it is |
|---|---|
| `TextPlace::Bubble` | A bubble of the room: what somebody says, and what a wired shows. |
| `TextPlace::History` | The history of the chat. |
| `TextPlace::Note` | A note of a wall. |
| `TextPlace::PrivateMessage` | A private message. It comes in the event `message_shown`. |
| `TextPlace::Motto` | The motto of a user, in their card or in their profile. |
| `TextPlace::RoomDescription` | The description of a room or of its event. |
| `TextPlace::GroupDescription` | The description of a group. |
| `TextPlace::ForumMessage` | A message of the forum of a group. |
| `TextPlace::WiredSpeech` | What somebody says in a scene of the wired. |

## Trading

Who may trade in a room.

| Choice | What it is |
|---|---|
| `Trading::Nobody` | Nobody. |
| `Trading::WithRights` | Those with rights. |
| `Trading::Everybody` | Everybody. |

## Voice

How something is said.

| Choice | What it is |
|---|---|
| `Voice::Say` | Said to those who are near. |
| `Voice::Shout` | Shouted to the whole room. |
| `Voice::Whisper` | Whispered to one user. |

## Volume

What a volume is of.

| Method | What it does |
|---|---|
| `percent() -> u32` | How loud it is, from 0 to 100. |
| `set(percent: u32)` | Makes it louder or quieter while the plugin runs, from 0 to 100. The player gets theirs back when it stops. |

| Choice | What it is |
|---|---|
| `Volume::Client` | The sounds of the client. |
| `Volume::Furni` | The sounds of the furni. |
| `Volume::Music` | The music. |
| `Volume::Samples` | The sounds others play in the room. |

## Vote

The answer to a question of the room.

| Choice | What it is |
|---|---|
| `Vote::Dislike` | A thumb down. |
| `Vote::Like` | A thumb up. |

## WallSide

One of the two walls that are seen at a tile.

| Choice | What it is |
|---|---|
| `WallSide::Left` | The one on the left of the screen. |
| `WallSide::Right` | The one on the right of the screen. |

## Weekday

A day of the week.

| Choice | What it is |
|---|---|
| `Weekday::Monday` | The first day of the week. |
| `Weekday::Tuesday` | The second day of the week. |
| `Weekday::Wednesday` | The third day of the week. |
| `Weekday::Thursday` | The fourth day of the week. |
| `Weekday::Friday` | The fifth day of the week. |
| `Weekday::Saturday` | The sixth day of the week. |
| `Weekday::Sunday` | The last day of the week. |

## WhoCan

Who may do something in a room.

| Choice | What it is |
|---|---|
| `WhoCan::Owner` | Only its owner. |
| `WhoCan::WithRights` | Those with rights. |
| `WhoCan::Everybody` | Everybody. |
| `WhoCan::GroupAdmins` | The administrators of its group. |
| `WhoCan::GroupAdminsAndRights` | The administrators of its group and those with rights. |

## WiredKind

What a box of the wired is.

| Choice | What it is |
|---|---|
| `WiredKind::Trigger` | It says when the wired works. |
| `WiredKind::Effect` | It does something. |
| `WiredKind::Condition` | The wired only goes on when it is so. |
| `WiredKind::Addon` | It changes how the rest of the wired works. |
| `WiredKind::Selector` | It chooses the furni or the users the wired works with. |
| `WiredKind::Variable` | It makes a variable. |

## WordLook

How the words that can be clicked look. Under the pointer all of them light up.

| Choice | What it is |
|---|---|
| `WordLook::Underlined` | Always underlined. |
| `WordLook::Plain` | Like the rest of the text until the pointer is over them. |

## Zoom

How close the room is seen. In all of them every pixel is sharp.

| Choice | What it is |
|---|---|
| `Zoom::Half` | Half the usual size. |
| `Zoom::Normal` | The usual size. |
| `Zoom::Double` | Two times the usual size. |
| `Zoom::Four` | Four times the usual size. |
| `Zoom::Eight` | Eight times the usual size. |
| `Zoom::Sixteen` | Sixteen times the usual size. |
