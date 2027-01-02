use std::collections::BTreeMap;
use std::time::Duration;

use super::ai::{self, OpenTalk};
use super::building::class_of;
use super::calendar;
use super::steps::DOOR;
use crate::api::{
    Again, AiModel, AvatarCall, Call, ChatCall, ClientCall, ClientSetting, ClipboardCall, ClockCall, Club, ConsoleCall, FloorEditorCall, FloorPlan, Friend, FriendRequest, FriendsCall, FurnitureCall,
    HotelCall, HotelName, InventoryCall, KeyboardCall, MeCall, MoodLightCall, Myself, NotificationsCall, PastLine, PluginOffer, PluginSearch, PluginsCall, PointerCall, PurseCall,
    RandomCall, RoomCall, RoomRights, SceneryCall, SnowWarCall, SnowWarMatch, SoundsCall, StorageCall, UsersCall, WebCall, WindowsCall, WiredBox, WiredCall,
    WiredOwner, WiredValue,
};
use crate::belongings::{Carried, Currency, OwnedBadge, OwnedBot, OwnedFurni, OwnedKind, OwnedPet};
use crate::bubbles::{Bubble, Voice};
use crate::events::Speech;
use crate::files;
use crate::guest::native::Reply;
use crate::keys::Modifier;
use crate::limits::{LONGEST_MOTTO, LONGEST_SPEECH, MOST_CALLS, MOST_TIMERS, SHORTEST_WAIT};
use crate::objects::{Dance, Effect, HandItem, Look, Tile, User};
use crate::phrases::{MAIN_LANGUAGE, Phrases};
use crate::rhythm::{self, Rhythm};
use crate::color::Color;
use crate::room::{Bot, CarriedSpot, Direction, Furni, FurniClass, FurniId, FurniShape, FurniSpot, Held, Pet, RoomInfo, Spot, Target};
use crate::windows::Page;
use crate::wire;

const MY_NAME: &str = "Me";
const FIRST_ROOM: &str = "Test room";
const ROOM: i32 = 1;
const SIDE: i32 = 12;
const FIRST_ID: i32 = 100;
const PAGE_SIZE: (u32, u32) = (400, 300);

/// A wake the plugin is waiting for.
#[derive(Debug)]
pub struct Wake {
    pub number: u32,
    pub at: Duration,
    pub again: Option<Duration>,
    pub rhythm: Rhythm,
}

/// Something the plugin asked the user.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Confirm(String),
    Write { question: String, first: String },
}

/// Something the plugin does that goes through its own events, as when the user does it.
#[derive(Debug, Clone, PartialEq)]
pub enum Echo {
    Say(Speech),
    Write { chat: i32, text: String },
    Walk(Tile),
    Turn(Tile),
    Wear(Look),
    Use(FurniId),
    Go(i32),
    Run(String),
    Open(Page),
    Close(Page),
    Draw(FloorPlan),
    Box(FurniId),
}

/// Who or what is selected in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    /// A user, a bot or a pet, by their place in the room.
    Avatar(i32),
    Furni(FurniId),
}

enum Capture {
    Off,
    On { calls: Vec<Call>, reply: Option<Vec<u8>> },
}

/// What the pretend client knows. A test describes it and the calls of the plugin are answered with it.
pub struct World {
    pub users: Vec<User>,
    pub room: RoomInfo,
    pub room_furni: Vec<Furni>,
    pub room_bots: Vec<Bot>,
    pub room_pets: Vec<Pet>,
    pub spots: BTreeMap<i32, Spot>,
    pub wired: Vec<(WiredOwner, WiredValue)>,
    pub friends: Vec<Friend>,
    pub requests: Vec<FriendRequest>,
    pub furni: Vec<OwnedFurni>,
    pub badges: Vec<OwnedBadge>,
    /// What the Builders Club lends, by its class.
    pub lent: Vec<String>,
    /// What goes with the pointer.
    pub carried: Option<Carried>,
    pub bots: Vec<OwnedBot>,
    pub pets: Vec<OwnedPet>,
    pub money: BTreeMap<&'static str, i32>,
    pub history: Vec<PastLine>,
    pub written: String,
    pub now: Duration,
    pub wakes: Vec<Wake>,
    /// The one of the timer that is running now.
    pub rhythm: Option<Rhythm>,
    pub shown: Vec<(String, bool)>,
    pub asked: Vec<Asked>,
    /// What the plugin did that its own events have not heard yet, with the call it was.
    pub echoes: Vec<(Call, Echo)>,
    pub done: Vec<Call>,
    /// What the plugin asked for and the client did not do, with the reason.
    pub refused: Vec<String>,
    pub placed: u32,
    pub logged: Vec<String>,
    pub phrases: Phrases,
    pub language: &'static str,
    /// The pages the plugin waits for.
    pub pages: Vec<String>,
    /// The requests the plugin waits for, with the address and the tag their reply has.
    pub replies: Vec<(String, String)>,
    pub selected: Option<Selected>,
    /// The keys that are held now.
    pub held: Held,
    /// The windows of the client that are open.
    pub open_pages: Vec<Page>,
    /// The windows of the client that the plugin made larger or smaller.
    pub page_sizes: BTreeMap<Page, (u32, u32)>,
    /// What is drawn in the editor of the floor, while it is open.
    pub floor_plan: Option<FloorPlan>,
    /// The settings of the client that are on.
    pub settings: Vec<ClientSetting>,
    pub club: Club,
    pub clipboard: Option<String>,
    /// Whether the user has just clicked in a window of the plugin, which is when it can read the clipboard.
    pub is_clicked: bool,
    pub has_drawn_the_floor: bool,
    pub has_ai: bool,
    pub obeys: bool,
    pub boxes: Vec<WiredBox>,
    pub painted: BTreeMap<i32, Color>,
    pub arrived: i32,
    pub models: Vec<AiModel>,
    pub shop_plugins: Vec<PluginOffer>,
    pub shop_ready: bool,
    pub talks: Vec<OpenTalk>,
    pub acting: Option<String>,
    /// Those who were in the room and have left, to be the same ones when they come back.
    pub gone: Vec<User>,
    ids: BTreeMap<String, i32>,
    rooms: Vec<String>,
    running: String,
    calls: u32,
    kept: BTreeMap<String, Vec<u8>>,
    told: Vec<(Call, Vec<u8>)>,
    capture: Capture,
    chance: u64,
}

impl Default for World {
    fn default() -> Self {
        let me = User { id: 1, name: MY_NAME.to_owned(), is_me: true, ..User::default() };
        Self {
            users: vec![me],
            room: RoomInfo {
                id: ROOM,
                name: FIRST_ROOM.to_owned(),
                owner: String::new(),
                description: String::new(),
                most_users: 25,
                score: 0,
                tags: Vec::new(),
                rights: RoomRights::Visitor,
                width: SIDE,
                length: SIDE,
                door: Some(Tile { x: 0, y: 0 }),
            },
            room_furni: Vec::new(),
            room_bots: Vec::new(),
            room_pets: Vec::new(),
            spots: BTreeMap::new(),
            wired: Vec::new(),
            friends: Vec::new(),
            requests: Vec::new(),
            furni: Vec::new(),
            badges: Vec::new(),
            lent: Vec::new(),
            carried: None,
            bots: Vec::new(),
            pets: Vec::new(),
            money: BTreeMap::new(),
            history: Vec::new(),
            written: String::new(),
            now: Duration::ZERO,
            wakes: Vec::new(),
            rhythm: None,
            shown: Vec::new(),
            asked: Vec::new(),
            echoes: Vec::new(),
            done: Vec::new(),
            refused: Vec::new(),
            placed: 0,
            logged: Vec::new(),
            phrases: Phrases::default(),
            language: MAIN_LANGUAGE,
            pages: Vec::new(),
            replies: Vec::new(),
            selected: None,
            held: Held::default(),
            open_pages: Vec::new(),
            page_sizes: BTreeMap::new(),
            floor_plan: None,
            settings: Vec::new(),
            club: Club::None,
            clipboard: None,
            is_clicked: false,
            has_drawn_the_floor: false,
            has_ai: true,
            obeys: false,
            boxes: Vec::new(),
            painted: BTreeMap::new(),
            arrived: 0,
            models: Vec::new(),
            shop_plugins: Vec::new(),
            shop_ready: true,
            talks: Vec::new(),
            acting: None,
            gone: Vec::new(),
            ids: BTreeMap::new(),
            rooms: vec![FIRST_ROOM.to_owned()],
            running: String::new(),
            calls: 0,
            kept: BTreeMap::new(),
            told: Vec::new(),
            capture: Capture::Off,
            chance: 0,
        }
    }
}

fn short(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn matching_offers(offers: &[PluginOffer], words: &str) -> Vec<PluginOffer> {
    let words = words.trim().to_lowercase();
    let matches = |offer: &PluginOffer| {
        words.is_empty()
            || offer.name.to_lowercase().contains(&words)
            || offer.id.to_lowercase().contains(&words)
            || offer.description.to_lowercase().contains(&words)
            || offer.authors.iter().any(|author| author.to_lowercase().contains(&words))
    };
    offers.iter().filter(|offer| matches(offer)).take(20).cloned().collect()
}

fn is_called(name: &str, wanted: &str) -> bool {
    name.eq_ignore_ascii_case(wanted)
}

fn is_of(class: &FurniClass, wanted: &str) -> bool {
    is_called(&class.name, wanted) || is_called(&class.code, wanted)
}

fn straight(from: Tile, to: Tile) -> Vec<Tile> {
    let next = |at: &Tile| Tile { x: at.x + (to.x - at.x).signum(), y: at.y + (to.y - at.y).signum() };
    std::iter::successors(Some(from), |at| (*at != to).then(|| next(at))).skip(1).collect()
}

fn is_placed(call: &Call) -> bool {
    matches!(call, Call::Scenery(SceneryCall::PlaceGhost { .. } | SceneryCall::PlaceLight { .. }))
}

impl World {
    pub fn me(&mut self) -> &mut User {
        let at = self.users.iter().position(|user| user.is_me).expect("you are always in the room of a test");
        &mut self.users[at]
    }

    pub fn user(&self, name: &str) -> Option<&User> {
        self.users.iter().find(|user| is_called(&user.name, name))
    }

    /// The tiles with furni, while the editor of the floor is open.
    pub fn taken_floor(&self) -> Vec<Tile> {
        if self.floor_plan.is_none() {
            return Vec::new();
        }
        self.room_furni.iter().filter_map(|furni| furni.tile).collect()
    }

    /// The floor of the room as its editor draws it.
    pub fn floor_of_the_room(&self) -> FloorPlan {
        let row = vec![Some(0); self.room.width.max(0) as usize];
        FloorPlan { rows: vec![row; self.room.length.max(0) as usize], door: self.room.door, ..FloorPlan::default() }
    }

    /// The number of an account. The same name is always the same person.
    pub fn id_of(&mut self, name: &str) -> i32 {
        let next = FIRST_ID + self.ids.len() as i32 + 1;
        *self.ids.entry(name.to_lowercase()).or_insert(next)
    }

    /// The number of a room. The same name is always the same room.
    pub fn room_named(&mut self, name: &str) -> i32 {
        let at = self.rooms.iter().position(|known| is_called(known, name)).unwrap_or_else(|| {
            self.rooms.push(name.to_owned());
            self.rooms.len() - 1
        });
        ROOM + at as i32
    }

    /// The user who is selected, if it is one.
    pub fn selected_user(&self) -> Option<&User> {
        let Some(Selected::Avatar(index)) = self.selected else { return None };
        self.users.iter().find(|user| user.index == index)
    }

    /// The pet that is selected, if it is one.
    pub fn selected_pet(&self) -> Option<&Pet> {
        let Some(Selected::Avatar(index)) = self.selected else { return None };
        self.room_pets.iter().find(|pet| pet.index == index)
    }

    /// The bot that is selected, if it is one.
    pub fn selected_bot(&self) -> Option<&Bot> {
        let Some(Selected::Avatar(index)) = self.selected else { return None };
        self.room_bots.iter().find(|bot| bot.index == index)
    }

    /// The furni that is selected, if it is one.
    pub fn selected_furni(&self) -> Option<&Furni> {
        let Some(Selected::Furni(id)) = self.selected else { return None };
        self.room_furni.iter().find(|furni| furni.id == id)
    }

    /// Something the plugin did does not happen after all.
    pub fn take_back(&mut self, call: &Call, why: &str) {
        if let Some(at) = self.done.iter().rposition(|done| done == call) {
            self.done.remove(at);
        }
        self.refused.push(format!("{}: {why}", call.written()));
    }

    /// The plugin is about to run this method.
    pub fn runs(&mut self, method: &str) {
        (self.running, self.calls) = (method.to_owned(), 0);
    }

    /// From now on the calls are written down instead of made, and `reply` is their answer.
    pub fn listen(&mut self, reply: Option<Vec<u8>>) {
        self.capture = Capture::On { calls: Vec::new(), reply };
    }

    pub fn heard(&mut self) -> Vec<Call> {
        match std::mem::replace(&mut self.capture, Capture::Off) {
            Capture::On { calls, .. } => calls,
            Capture::Off => Vec::new(),
        }
    }

    pub fn tell(&mut self, question: Call, reply: Vec<u8>) {
        self.told.retain(|(known, _)| *known != question);
        self.told.push((question, reply));
    }

    /// # Errors
    /// Why it cannot be answered, for whoever writes the test.
    pub fn answer(&mut self, call: Call) -> Reply {
        if let Capture::On { calls, reply } = &mut self.capture {
            if let Some(reply) = reply {
                calls.push(call);
                return Ok(reply.clone());
            }
            if is_placed(&call) {
                calls.push(call);
                return Ok(wire::encode(&0u32));
            }
            if !call.is_read() {
                calls.push(call);
                return Ok(wire::encode(&()));
            }
        }
        self.calls += 1;
        if self.calls > MOST_CALLS {
            let who = &self.running;
            return Err(format!("{who} asks the client for more than {MOST_CALLS} things in one go: the client would pause the plugin"));
        }
        if let Some(why) = self.page_refusal(&call) {
            return Err(why);
        }
        if let Some(rhythm) = self.rhythm.filter(|rhythm| !rhythm.allows(&call)) {
            return Err(rhythm::explained(&call, rhythm));
        }
        let told = self.told.iter().find(|(question, _)| *question == call).map(|(_, reply)| reply.clone());
        let reply = told.or_else(|| self.seen(&call)).or_else(|| self.known(&call));
        if let Some(why) = self.why_not(&call) {
            self.refused.push(format!("{}: {why}", call.written()));
            return Ok(wire::encode(&()));
        }
        if !call.is_read() {
            self.follow(&call);
            self.obey(&call);
            if !matches!(call, Call::Clock(_)) {
                let call = self.translated(call);
                self.done.push(call);
            }
            return Ok(wire::encode(&()));
        }
        reply.ok_or_else(|| {
            let call = call.written();
            format!("the pretend client does not know the answer to `{call}`: say it before with `client.when(|| {call}, …)`")
        })
    }

    fn known(&mut self, call: &Call) -> Option<Vec<u8>> {
        Some(match call {
            Call::Ai(_) => return ai::known(self, call),
            Call::Avatar(AvatarCall::Effects {}) => wire::encode(&Vec::<Effect>::new()),
            Call::Avatar(AvatarCall::HandItems {}) => wire::encode(&Vec::<HandItem>::new()),
            Call::Chat(ChatCall::Bubble {}) => wire::encode(&Bubble::Normal),
            Call::Chat(ChatCall::MyBubbles {}) => wire::encode(Bubble::ALL),
            Call::Chat(ChatCall::Written {}) => wire::encode(&self.written),
            Call::Chat(ChatCall::BlockedSeconds {}) => wire::encode(&None::<u32>),
            Call::Chat(ChatCall::History {}) => wire::encode(&self.history),
            Call::Client(ClientCall::IsOn { setting }) => wire::encode(&self.settings.contains(setting)),
            Call::Clipboard(ClipboardCall::Read {}) => wire::encode(&self.clipboard.as_ref().filter(|_| self.is_clicked)),
            Call::Clock(ClockCall::Now {}) => wire::encode(&calendar::date(calendar::START + self.now)),
            Call::Clock(ClockCall::Seconds {}) => wire::encode(&((calendar::START + self.now).as_secs() as i64)),
            Call::Clock(ClockCall::OpenFor {}) => wire::encode(&self.now),
            Call::FloorEditor(FloorEditorCall::Plan {}) => wire::encode(&self.floor_plan),
            Call::FloorEditor(FloorEditorCall::CanSave {}) => wire::encode(&self.floor_plan.is_some()),
            Call::FloorEditor(FloorEditorCall::Taken {}) => wire::encode(&self.taken_floor()),
            Call::Friends(FriendsCall::All {}) => wire::encode(&self.friends),
            Call::Friends(FriendsCall::Online {}) => {
                wire::encode(&self.friends.iter().filter(|friend| friend.is_online).collect::<Vec<_>>())
            }
            Call::Friends(FriendsCall::Named { name }) => wire::encode(&self.friends.iter().find(|friend| is_called(&friend.name, name))),
            Call::Friends(FriendsCall::WithId { id }) => wire::encode(&self.friends.iter().find(|friend| friend.id == *id)),
            Call::Friends(FriendsCall::Requests {}) => wire::encode(&self.requests),
            Call::Furniture(FurnitureCall::All {}) => wire::encode(&self.room_furni),
            Call::Furniture(FurnitureCall::Named { name }) | Call::Furniture(FurnitureCall::OfClass { code: name }) => {
                wire::encode(&self.room_furni.iter().filter(|furni| is_of(&furni.class, name)).collect::<Vec<_>>())
            }
            Call::Furniture(FurnitureCall::Near { tile, distance }) => {
                let is_near = |furni: &&Furni| furni.tile.is_some_and(|at| at.distance_to(*tile) <= *distance);
                wire::encode(&self.room_furni.iter().filter(is_near).collect::<Vec<_>>())
            }
            Call::Furniture(FurnitureCall::Selected {}) => wire::encode(&self.selected_furni()),
            Call::Furniture(FurnitureCall::UnderPointer {}) => wire::encode(&None::<Furni>),
            Call::Furniture(FurnitureCall::WithId { id }) => wire::encode(&self.room_furni.iter().find(|furni| furni.id == *id)),
            Call::Furniture(FurnitureCall::Spot { id }) => {
                wire::encode(&self.room_furni.iter().find(|furni| furni.id == *id).and_then(|furni| furni.tile).map(FurniSpot::Floor))
            }
            Call::Hotel(HotelCall::Name {}) => wire::encode(&Some(HotelName::Com)),
            Call::Hotel(HotelCall::Ping {}) => wire::encode(&Some(42u32)),
            Call::Hotel(HotelCall::Fps {}) => wire::encode(&60u32),
            Call::Hotel(HotelCall::Language {}) => wire::encode(self.language),
            Call::Hotel(HotelCall::Translate { text }) => wire::encode(&self.phrases.say(text)),
            Call::Inventory(InventoryCall::IsLoaded { .. }) => wire::encode(&true),
            Call::Inventory(InventoryCall::Furni {}) => wire::encode(&self.furni),
            Call::Inventory(InventoryCall::Find { name }) => wire::encode(&self.furni_like(name).next()),
            Call::Inventory(InventoryCall::Count { name }) => wire::encode(&(self.furni_like(name).count() as u32)),
            Call::Inventory(InventoryCall::Carried {}) => wire::encode(&self.carried),
            Call::Inventory(InventoryCall::IsLent { name }) => wire::encode(&self.lent.contains(name)),
            Call::Inventory(InventoryCall::SearchLent { words }) => {
                let lent = self.lent.iter().filter(|name| name.contains(&words.to_lowercase()));
                wire::encode(&lent.map(|name| class_of(name)).collect::<Vec<_>>())
            }
            Call::Inventory(InventoryCall::Kinds {}) => wire::encode(&self.kinds()),
            Call::Inventory(InventoryCall::Badges {}) => wire::encode(&self.badges),
            Call::Inventory(InventoryCall::Bots {}) => wire::encode(&self.bots),
            Call::Inventory(InventoryCall::Pets {}) => wire::encode(&self.pets),
            Call::Keyboard(KeyboardCall::IsHeld { key }) => wire::encode(&match key {
                Modifier::Ctrl => self.held.ctrl,
                Modifier::Alt => self.held.alt,
                Modifier::Shift => self.held.shift,
            }),
            Call::Keyboard(KeyboardCall::IsWriting {}) => wire::encode(&false),
            Call::Me(MeCall::Tile {}) => {
                let me = self.me().index;
                wire::encode(&Some(self.spots.get(&me).unwrap_or(&DOOR).tile))
            }
            Call::Me(MeCall::User {}) => wire::encode(&Some(&*self.me())),
            Call::Me(MeCall::About {}) => wire::encode(&Some(self.myself())),
            Call::Plugins(PluginsCall::Search { words }) => wire::encode(&PluginSearch {
                ready: self.shop_ready,
                offers: if self.shop_ready { matching_offers(&self.shop_plugins, words) } else { Vec::new() },
            }),
            Call::Plugins(PluginsCall::Installed {}) => {
                let offers: Vec<PluginOffer> = if self.shop_ready {
                    self.shop_plugins.iter().filter(|offer| offer.installed).cloned().collect()
                } else {
                    Vec::new()
                };
                wire::encode(&offers)
            }
            Call::Pointer(PointerCall::Target {}) => wire::encode(&Target::Nothing),
            Call::Pointer(PointerCall::Tile {}) => wire::encode(&None::<Tile>),
            Call::Pointer(PointerCall::Held {}) => wire::encode(&self.held),
            Call::Purse(PurseCall::Amount { currency }) => wire::encode(&self.amount(*currency)),
            Call::Purse(PurseCall::Credits {}) => wire::encode(&self.amount(Currency::Credits)),
            Call::Purse(PurseCall::NameOf { currency }) => wire::encode(currency.name()),
            Call::Random(RandomCall::Bits {}) => wire::encode(&self.bits()),
            Call::Room(RoomCall::Info {}) => wire::encode(&Some(&self.room)),
            Call::Room(RoomCall::Bots {}) => wire::encode(&self.room_bots),
            Call::MoodLight(MoodLightCall::IsOn {}) => wire::encode(&None::<bool>),
            Call::Room(RoomCall::CanLike {}) => wire::encode(&false),
            Call::Room(RoomCall::Pets {}) => wire::encode(&self.room_pets),
            Call::Room(RoomCall::FloorHeight { .. }) => wire::encode(&Some(0.0f32)),
            Call::Wired(WiredCall::CanEdit {}) => wire::encode(&self.room.is_mine()),
            Call::Furniture(FurnitureCall::Shape { .. }) => {
                wire::encode(&Some(FurniShape { height: 1.0, directions: vec![Direction::North, Direction::East] }))
            }
            Call::Furniture(FurnitureCall::Fits { .. }) => wire::encode(&true),
            Call::Furniture(FurnitureCall::CarriedSpot {}) => wire::encode(&None::<CarriedSpot>),
            Call::Furniture(FurnitureCall::Color { .. }) => wire::encode(&None::<Color>),
            Call::Furniture(FurnitureCall::Palette { .. }) => wire::encode(&Vec::<Color>::new()),
            Call::Furniture(FurnitureCall::States { .. }) => wire::encode(&[0i32]),
            Call::Room(RoomCall::Way { from, to }) => wire::encode(&straight(*from, *to)),
            Call::Avatar(AvatarCall::WayTo { index, tile }) => wire::encode(&straight(self.spots.get(index).unwrap_or(&DOOR).tile, *tile)),
            Call::Room(RoomCall::Height { .. }) => wire::encode(&Some(0.0f32)),
            Call::Room(RoomCall::Tiles {}) => {
                wire::encode(&(0..self.room.length).flat_map(|y| (0..self.room.width).map(move |x| Tile { x, y })).collect::<Vec<_>>())
            }
            placed if is_placed(placed) => {
                self.done.push(call.clone());
                self.placed += 1;
                wire::encode(&self.placed)
            }
            Call::SnowWar(SnowWarCall::Current {}) => wire::encode(&None::<SnowWarMatch>),
            Call::Sounds(SoundsCall::Volume { .. }) => wire::encode(&100u32),
            Call::Storage(StorageCall::ReadBytes { name }) => wire::encode(&self.kept.get(name)),
            Call::Storage(StorageCall::Names {}) => wire::encode(&self.kept.keys().collect::<Vec<_>>()),
            Call::Storage(StorageCall::WriteBytes { name, bytes }) => {
                let refusal = files::refusal(&self.kept, name, bytes.len());
                let is_written = refusal.is_none();
                if let Some(why) = refusal {
                    self.refused.push(why);
                } else {
                    self.kept.insert(name.clone(), bytes.clone());
                    self.done.push(call.clone());
                }
                wire::encode(&is_written)
            }
            Call::Users(UsersCall::All {}) => wire::encode(&self.users),
            Call::Users(UsersCall::Named { name }) => wire::encode(&self.user(name)),
            Call::Users(UsersCall::WithId { id }) => wire::encode(&self.users.iter().find(|user| user.id == *id)),
            Call::Users(UsersCall::Selected {}) => wire::encode(&self.selected_user()),
            Call::Windows(WindowsCall::IsPageOpen { page }) => wire::encode(&self.open_pages.contains(page)),
            Call::Windows(WindowsCall::PageSize { page }) => {
                let size = self.page_sizes.get(page).copied().unwrap_or(PAGE_SIZE);
                wire::encode(&self.open_pages.contains(page).then_some(size))
            }
            Call::Avatar(AvatarCall::Spot { index }) => {
                let is_here = self.users.iter().any(|user| user.index == *index);
                wire::encode(&is_here.then(|| self.spots.get(index).copied().unwrap_or(DOOR)))
            }
            Call::Wired(WiredCall::Values { owner }) => {
                wire::encode(&self.wired.iter().filter(|(whose, _)| whose == owner).map(|(_, value)| value).collect::<Vec<_>>())
            }
            Call::Wired(WiredCall::BoxOf { furni }) => wire::encode(&Some(self.box_answer(*furni))),
            Call::Wired(WiredCall::WaitsForClicks {}) => wire::encode(&false),
            _ => return None,
        })
    }

    fn wake(&mut self, number: u32, wait: Duration, again: Again, rhythm: Rhythm) {
        let wait = wait.max(SHORTEST_WAIT);
        let again = matches!(again, Again::Always).then_some(wait);
        self.wakes.retain(|wake| wake.number != number);
        if self.wakes.len() < MOST_TIMERS {
            self.wakes.push(Wake { number, at: self.now + wait, again, rhythm });
        } else {
            self.refused.push(format!("a new timer: {MOST_TIMERS} are already waiting"));
        }
    }

    /// Why the client would leave this order out.
    fn why_not(&mut self, call: &Call) -> Option<&'static str> {
        match call {
            Call::FloorEditor(FloorEditorCall::Save {}) if self.floor_plan.is_none() => Some("the editor of the floor is closed"),
            Call::FloorEditor(FloorEditorCall::Save {}) if self.has_drawn_the_floor => {
                Some("the player has not seen what was drawn in this same click: save it in the next one")
            }
            Call::FloorEditor(FloorEditorCall::Save {}) if !std::mem::take(&mut self.is_clicked) => {
                Some("it only saves right after a click in a window of the plugin, and once for each click")
            }
            _ => None,
        }
    }

    /// What changes in the client when the plugin orders something.
    fn follow(&mut self, call: &Call) {
        if let Call::Client(ClientCall::Set { setting, is_on }) = call {
            self.settings.retain(|known| known != setting);
            self.settings.extend(is_on.then_some(*setting));
        }
        if let Some(echo) = self.echo(call) {
            self.echoes.push((call.clone(), echo));
        }
        match call {
            Call::Wired(WiredCall::SetUp { furni, change }) => self.set_up(*furni, change),
            Call::Ai(call) => self.follow_talks(call),
            Call::Chat(ChatCall::Write { text }) => self.written = short(text, LONGEST_SPEECH),
            Call::Chat(ChatCall::ClearHistory {}) => self.history.clear(),
            Call::Clipboard(ClipboardCall::Write { text }) => self.clipboard = Some(text.clone()),
            Call::FloorEditor(FloorEditorCall::SetPlan { .. }) => self.has_drawn_the_floor = true,
            Call::Clock(ClockCall::Wake { number, wait, again }) => {
                self.wake(*number, *wait, *again, Rhythm::of(self.rhythm, *again));
            }
            Call::Clock(ClockCall::Automate { number, period }) => self.wake(*number, *period, Again::Always, Rhythm::Automated),
            Call::Clock(ClockCall::Forget { number }) => self.wakes.retain(|wake| wake.number != *number),
            Call::Inventory(InventoryCall::PlaceMany { name }) => {
                let class = self.furni_like(name).next().map(|furni| furni.class.clone());
                self.carried = class.map(Carried::Furni);
            }
            Call::Inventory(InventoryCall::PlaceLent { name } | InventoryCall::PlaceManyLent { name }) if self.lent.contains(name) => {
                let class = FurniClass { code: name.clone(), ..FurniClass::default() };
                self.carried = Some(Carried::Lent { class, color: None });
            }
            Call::Furniture(FurnitureCall::CarryLike { look }) => {
                if let Some(Carried::Lent { color, .. }) = &mut self.carried {
                    *color = look.color;
                }
            }
            Call::Inventory(InventoryCall::StopPlacing {}) => self.carried = None,
            Call::Console(ConsoleCall::Log { text }) => self.logged.push(text.clone()),
            Call::Me(MeCall::ChangeMotto { motto }) => self.me().motto = short(motto, LONGEST_MOTTO),
            Call::Me(MeCall::Dance { dance }) => self.dance(call, *dance),
            Call::Storage(StorageCall::Delete { name }) => _ = self.kept.remove(name),
            Call::Web(WebCall::Ask { address } | WebCall::SendJson { address, .. }) => self.pages.push(address.clone()),
            Call::Web(WebCall::Request { request }) => self.replies.push((request.address.clone(), request.tag.clone())),
            Call::Windows(WindowsCall::ResizePage { page, width, height }) if self.open_pages.contains(page) => {
                self.page_sizes.insert(*page, (*width, *height));
            }
            Call::Windows(WindowsCall::Show { window, shown }) => self.shown.push((window.clone(), *shown)),
            Call::Windows(WindowsCall::Confirm { question }) => self.asked.push(Asked::Confirm(question.clone())),
            Call::Windows(WindowsCall::Ask { question, first }) => {
                self.asked.push(Asked::Write { question: question.clone(), first: first.clone() })
            }
            _ => {}
        }
    }

    /// What the events of the plugin itself hear of a call.
    fn echo(&self, call: &Call) -> Option<Echo> {
        let say =
            |text: &str, voice, to: &str, bubble| Some(Echo::Say(Speech::new(short(text, LONGEST_SPEECH), voice, to.to_owned(), bubble)));
        match call {
            Call::Chat(ChatCall::Say { text }) => say(text, Voice::Say, "", Bubble::Normal),
            Call::Chat(ChatCall::Shout { text }) => say(text, Voice::Shout, "", Bubble::Normal),
            Call::Chat(ChatCall::Whisper { name, text }) => say(text, Voice::Whisper, name, Bubble::Normal),
            Call::Chat(ChatCall::SayWith { voice, text, bubble }) => say(text, *voice, "", *bubble),
            Call::Chat(ChatCall::WhisperWith { name, text, bubble }) => say(text, Voice::Whisper, name, *bubble),
            Call::Chat(ChatCall::Run { line }) => Some(Echo::Run(line.clone())),
            Call::Friends(FriendsCall::Send { id, text }) => Some(Echo::Write { chat: *id, text: text.clone() }),
            Call::Furniture(FurnitureCall::UseIt { id }) => Some(Echo::Use(*id)),
            Call::Wired(WiredCall::AskBox { furni } | WiredCall::SetUp { furni, .. }) => Some(Echo::Box(*furni)),
            Call::Me(MeCall::Walk { tile }) => Some(Echo::Walk(*tile)),
            Call::Me(MeCall::LookAt { tile }) => Some(Echo::Turn(*tile)),
            Call::Me(MeCall::Wear { look }) => Some(Echo::Wear(look.clone())),
            Call::Room(RoomCall::Go { id }) => Some(Echo::Go(*id)),
            Call::FloorEditor(FloorEditorCall::SetPlan { plan }) if self.floor_plan.is_some() => Some(Echo::Draw(plan.clone())),
            Call::Windows(WindowsCall::OpenPage { page }) => Some(Echo::Open(*page)),
            Call::Windows(WindowsCall::ClosePage { page }) => Some(Echo::Close(*page)),
            _ => None,
        }
    }

    fn dance(&mut self, call: &Call, dance: Dance) {
        if self.club == Club::None && !matches!(dance, Dance::Stop | Dance::Normal) {
            return self
                .refused
                .push(format!("{}: this dance is only for the club: say `client.is_in_the_club(Club::Club)` before", call.written()));
        }
        self.me().dance = dance;
    }

    /// A call with its texts as the player reads them.
    pub fn translated(&self, mut call: Call) -> Call {
        match &mut call {
            Call::Chat(ChatCall::Notice { text } | ChatCall::NoticeWith { text, .. })
            | Call::Notifications(NotificationsCall::Show { text } | NotificationsCall::ShowWith { text, .. }) => {
                *text = self.phrases.say(text);
            }
            Call::Notifications(NotificationsCall::Alert { title, text }) => {
                (*title, *text) = (self.phrases.say(title), self.phrases.say(text));
            }
            _ => {}
        }
        call
    }

    fn furni_like(&self, name: &str) -> impl Iterator<Item = &OwnedFurni> {
        self.furni.iter().filter(move |furni| is_of(&furni.class, name))
    }

    fn kinds(&self) -> Vec<OwnedKind> {
        let mut kinds = BTreeMap::new();
        for furni in &self.furni {
            kinds.entry((&furni.class.name, &furni.class.code)).or_insert((&furni.class, 0)).1 += 1;
        }
        kinds.into_values().map(|(class, count)| OwnedKind { class: class.clone(), count }).collect()
    }

    fn amount(&self, currency: Currency) -> i32 {
        self.money.get(currency.name()).copied().unwrap_or_default()
    }

    fn myself(&mut self) -> Myself {
        let User { id, name, motto, look, .. } = self.me().clone();
        Myself {
            id,
            name,
            motto,
            look,
            club: self.club,
            respects_left: 3,
            pet_respects_left: 3,
            rights: self.room.rights,
            home_room: None,
            room: Some(self.room.id),
        }
    }

    /// Always the same numbers, so that a test gives always the same result.
    fn bits(&mut self) -> u64 {
        self.chance = self.chance.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.chance ^ (self.chance >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
}
