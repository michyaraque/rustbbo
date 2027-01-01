use std::time::Duration;

use super::Client;
use super::building::class_of;
use super::world::{Selected, World};
use crate::actions::Argument;
use crate::api::{Club, Friend, FriendRequest, RoomRights};
use crate::belongings::{Currency, OwnedBadge, OwnedFurni};
use crate::bubbles::{Bubble, Voice};
use crate::events::{
    Cancel, Click, Danced, EnterRoom, Event, FurniAdded, FurniChanged, FurniMoved, Line, Payment, PrivateMessage, RoomEntered, RoomLeft,
    ShownText, Speech, TextPlace, UseFurni, Walk, WordsClicked,
};
use crate::objects::{Dance, Tile, User};
use crate::program::Program;
use crate::room::{Bot, Direction, Furni, FurniId, Held, Pet, RoomInfo, Target};

const SPEAKER: &str = "Pip";

fn line_of(user: User, text: &str, voice: Voice) -> Line {
    let mut line = Line::said(&user.name, text);
    (line.is_mine, line.user, line.voice) = (user.is_me, Some(user), voice);
    line
}

impl From<&str> for User {
    fn from(name: &str) -> Self {
        Self { name: name.to_owned(), ..Self::default() }
    }
}

/// Something of the room: a user, a bot, a pet or a furni, by its name or as it is.
pub trait Thing {
    #[doc(hidden)]
    fn given<P: Program>(self, client: &Client<P>) -> Argument;
}

impl Thing for &str {
    #[track_caller]
    fn given<P: Program>(self, client: &Client<P>) -> Argument {
        let world = client.world();
        let is_called = |name: &str| name.eq_ignore_ascii_case(self);
        let user = world.user(self).cloned().map(Argument::User);
        let bot = || world.room_bots.iter().find(|bot| is_called(&bot.name)).cloned().map(Argument::Bot);
        let pet = || world.room_pets.iter().find(|pet| is_called(&pet.name)).cloned().map(Argument::Pet);
        let furni = || world.room_furni.iter().find(|furni| is_called(&furni.class.code)).cloned().map(Argument::Furni);
        let Some(found) = user.or_else(bot).or_else(pet).or_else(furni) else { panic!("{}", nobody(&world, self)) };
        found
    }
}

macro_rules! things {
    ($($thing:ident),*) => {
        $(impl Thing for &$thing {
            fn given<P: Program>(self, _: &Client<P>) -> Argument {
                Argument::$thing(self.clone())
            }
        })*
    };
}

things!(User, Bot, Pet, Furni, Friend);

fn nobody(world: &World, name: &str) -> String {
    let users = world.users.iter().map(|user| user.name.as_str());
    let others = world.room_bots.iter().map(|bot| bot.name.as_str()).chain(world.room_pets.iter().map(|pet| pet.name.as_str()));
    let here: Vec<&str> = users.chain(others).chain(world.room_furni.iter().map(|furni| furni.class.code.as_str())).collect();
    let help = format!("put them with `client.is_here(\"{name}\")`, or `client.room_has(\"{name}\")` when it is a furni");
    format!("{name} is not here: {help}. Here are {}", here.join(", "))
}

impl<P: Program> Client<P> {
    #[track_caller]
    fn new_id(&mut self) -> i32 {
        self.next_id += 1;
        self.next_id
    }

    #[track_caller]
    fn new_index(&mut self) -> i32 {
        let world = self.world();
        let users = world.users.iter().map(|user| user.index);
        let others = world.room_bots.iter().map(|bot| bot.index).chain(world.room_pets.iter().map(|pet| pet.index));
        users.chain(others).max().unwrap_or_default() + 1
    }

    /// Somebody who is in the room since before you: only their name, or a whole `User`. The same name is always the same person.
    #[track_caller]
    pub fn is_here(&mut self, who: impl Into<User>) -> User {
        let mut user = who.into();
        let is_same = |other: &User| other.name.eq_ignore_ascii_case(&user.name);
        let known = {
            let mut world = self.world();
            world.users.retain(|other| other.is_me || !is_same(other));
            let at = world.gone.iter().position(is_same);
            at.map(|at| world.gone.remove(at))
        };
        if let Some(known) = known.filter(|_| user == User::from(user.name.as_str())) {
            user = User { dance: Dance::Stop, ..known };
        }
        if user.id == 0 {
            user.id = self.world().id_of(&user.name);
        }
        user.is_friend |= self.world().friends.iter().any(|friend| friend.name == user.name);
        user.index = self.new_index();
        self.world().users.push(user.clone());
        user
    }

    /// A friend who is in the hotel now.
    #[track_caller]
    pub fn has_friend(&mut self, name: &str) -> Friend {
        let friend = Friend {
            id: self.world().id_of(name),
            name: name.to_owned(),
            motto: String::new(),
            look: Default::default(),
            is_online: true,
            can_be_followed: true,
            relationship: None,
        };
        self.world().friends.push(friend.clone());
        friend
    }

    /// Somebody who has asked to be your friend.
    #[track_caller]
    pub fn has_friend_request(&mut self, name: &str) -> FriendRequest {
        let request = FriendRequest { id: self.world().id_of(name), name: name.to_owned() };
        self.world().requests.push(request.clone());
        request
    }

    /// The Builders Club lends this furni in the room.
    pub fn builders_lend(&mut self, class: &str) {
        self.world().lent.push(class.to_owned());
    }

    /// A furni in your inventory, by the name of its kind: `throne`.
    #[track_caller]
    pub fn has_furni(&mut self, class: &str) -> OwnedFurni {
        let furni = OwnedFurni {
            id: self.new_id(),
            class: class_of(class),
            can_be_traded: true,
            can_be_sold: true,
            can_be_recycled: true,
            expires_in: None::<Duration>,
        };
        self.world().furni.push(furni.clone());
        furni
    }

    /// A furni of the floor of the room, by the name of its kind: `throne`. Each one is on a tile of its own.
    #[track_caller]
    pub fn room_has(&mut self, class: &str) -> Furni {
        let number = self.new_id();
        let mut world = self.world();
        let place = world.room_furni.len() as i32 + 1;
        let furni = Furni {
            id: FurniId { number, on_wall: false },
            class: class_of(class),
            owner: String::new(),
            owner_id: 0,
            tile: Some(Tile { x: place % world.room.width, y: 1 + place / world.room.width }),
            height: 0.0,
            direction: Direction::North,
            state: 0,
        };
        world.room_furni.push(furni.clone());
        furni
    }

    /// A bot of the room.
    #[track_caller]
    pub fn room_has_bot(&mut self, name: &str) -> Bot {
        let (id, index) = (self.new_id(), self.new_index());
        let bot = Bot { index, id, name: name.to_owned(), motto: String::new() };
        self.world().room_bots.push(bot.clone());
        bot
    }

    /// A pet of the room.
    #[track_caller]
    pub fn room_has_pet(&mut self, name: &str) -> Pet {
        let (id, index) = (self.new_id(), self.new_index());
        let pet = Pet { index, id, name: name.to_owned(), owner: String::new(), level: 1 };
        self.world().room_pets.push(pet.clone());
        pet
    }

    /// A badge of yours, by its code.
    #[track_caller]
    pub fn has_badge(&mut self, code: &str) {
        let badge = OwnedBadge { code: code.to_owned(), name: code.to_owned(), description: String::new(), owners: None, is_worn: false };
        self.world().badges.push(badge);
    }

    /// The money you have: `client.has(50, Currency::Credits)`.
    #[track_caller]
    pub fn has(&mut self, amount: i32, currency: Currency) {
        self.world().money.insert(currency.name(), amount);
    }

    /// You are of the club, which has more dances and gestures: `client.is_in_the_club(Club::Vip)`.
    #[track_caller]
    pub fn is_in_the_club(&mut self, club: Club) {
        self.world().club = club;
    }

    /// Somebody of the room as they are now, by their name.
    #[track_caller]
    pub fn user(&self, name: &str) -> User {
        let world = self.world();
        let Some(user) = world.user(name) else { panic!("{}", nobody(&world, name)) };
        user.clone()
    }

    /// The room is yours from now on.
    #[track_caller]
    pub fn room_is_mine(&mut self) {
        let owner = self.me().name;
        self.change_room(|room| (room.rights, room.owner) = (RoomRights::Owner, owner));
    }

    /// Changes what is known of the room: `client.change_room(|room| room.name = "The cave".into())`.
    #[track_caller]
    pub fn change_room(&mut self, change: impl FnOnce(&mut RoomInfo)) {
        change(&mut self.world().room);
    }

    /// Changes what is known of somebody of the room, or of you: `client.change_user("Pip", |user| user.is_friend = true)`.
    #[track_caller]
    pub fn change_user(&mut self, name: &str, change: impl FnOnce(&mut User)) -> User {
        let mut user = self.user(name);
        change(&mut user);
        let mut world = self.world();
        world.users.iter_mut().filter(|other| other.index == user.index).for_each(|other| other.clone_from(&user));
        user
    }

    /// Changes how a furni of the room is: `client.change_furni(lamp.id, |lamp| lamp.state = 1)`. The plugin is not told, as with what was
    /// already so when it began.
    #[track_caller]
    pub fn change_furni(&mut self, id: impl Into<FurniId>, change: impl FnOnce(&mut Furni)) {
        let id = id.into();
        let mut world = self.world();
        let furni = world.room_furni.iter_mut().find(|furni| furni.id == id);
        change(furni.unwrap_or_else(|| panic!("the room has no furni {id}: add it with `client.room_has(…)`")));
    }

    /// You, as you are now.
    pub fn me(&self) -> User {
        self.world().me().clone()
    }

    /// The user has copied this text, which a click in a window of the plugin can read with `Clipboard.read()`.
    pub fn copies(&mut self, text: &str) {
        self.world().clipboard = Some(text.to_owned());
    }

    /// What is written in the chat box.
    pub fn written(&self) -> String {
        self.world().written.clone()
    }
}

impl<P: Program> Client<P> {
    /// You are about to walk to a tile: `client.walk((4, 5))`.
    #[track_caller]
    pub fn walk(&mut self, tile: impl Into<Tile>) -> Walk {
        self.happens(Walk::new(tile))
    }

    #[track_caller]
    pub(super) fn select(&mut self, given: &Argument) {
        self.world().selected = match given {
            Argument::User(user) => Some(Selected::Avatar(user.index)),
            Argument::Bot(bot) => Some(Selected::Avatar(bot.index)),
            Argument::Pet(pet) => Some(Selected::Avatar(pet.index)),
            Argument::Furni(furni) => Some(Selected::Furni(furni.id)),
            Argument::Nothing | Argument::Words(_) | Argument::Friend(_) => None,
        };
    }

    /// You click on a user, a bot, a pet or a furni, by its name. If the plugin lets it, it is selected and the panels about it
    /// open.
    #[track_caller]
    pub fn click(&mut self, on: impl Thing) -> Click {
        let given = on.given(self);
        let (target, tile) = match given.clone() {
            Argument::User(user) => (Target::User(user), None),
            Argument::Bot(bot) => (Target::Bot(bot), None),
            Argument::Pet(pet) => (Target::Pet(pet), None),
            Argument::Furni(furni) => (Target::Furni(furni.clone()), furni.tile),
            Argument::Nothing | Argument::Words(_) | Argument::Friend(_) => (Target::Nothing, None),
        };
        let held = self.world().held;
        let click = self.happens(Click::new(target, tile, held));
        if !click.is_cancelled() {
            self.select(&given);
            self.redraw();
        }
        click
    }

    /// You click on a tile of the floor. If the plugin lets it, nobody is selected any more and you are about to walk there.
    #[track_caller]
    pub fn click_tile(&mut self, tile: impl Into<Tile>) -> Click {
        let tile = tile.into();
        let click = self.happens(Click::new(Target::Tile(tile), Some(tile), Held::default()));
        if !click.is_cancelled() {
            self.select(&Argument::Nothing);
            self.walk(tile);
        }
        click
    }

    /// You are about to use a furni of the room, by the name of its kind.
    #[track_caller]
    pub fn use_furni(&mut self, class: &str) -> UseFurni {
        let Argument::Furni(furni) = class.given(self) else { panic!("{class} is not a furni") };
        self.happens(UseFurni::new(furni))
    }

    /// A furni of the room is in another place or looks somewhere else, and the plugin is told. Give it back with what changed:
    /// `let mut lamp = client.room_has("lamp"); lamp.height = 2.0; client.furni_moves(lamp);`.
    #[track_caller]
    pub fn furni_moves(&mut self, furni: Furni) {
        let from = {
            let mut world = self.world();
            let known = world.room_furni.iter_mut().find(|known| known.id == furni.id).expect("a furni of the room");
            std::mem::replace(known, furni.clone()).tile
        };
        self.happens(FurniMoved { furni, from });
    }

    /// A furni appears in the room.
    #[track_caller]
    pub fn furni_appears(&mut self, class: &str) -> Furni {
        let furni = self.room_has(class);
        self.happens(FurniAdded { furni: furni.clone() });
        furni
    }

    /// A furni of the room changes its state.
    #[track_caller]
    pub fn furni_changes(&mut self, class: &str, state: i32) {
        let Argument::Furni(mut furni) = class.given(self) else { panic!("{class} is not a furni") };
        furni.state = state;
        self.world().room_furni.iter_mut().filter(|other| other.id == furni.id).for_each(|other| other.state = state);
        self.happens(FurniChanged { furni });
    }

    /// You are about to go to another room. If the plugin lets it, you leave this one and enter that one, where there is nobody.
    /// The same name is always the same room, and the one you begin in is "Test room".
    #[track_caller]
    pub fn enter_room(&mut self, name: &str) -> EnterRoom {
        let (before, id) = {
            let mut world = self.world();
            (world.room.id, world.room_named(name))
        };
        let enter = self.happens(EnterRoom::new(id));
        if enter.is_cancelled() {
            return enter;
        }
        self.happens(RoomLeft { id: before });
        let room = {
            let mut world = self.world();
            (world.room.id, world.room.name) = (enter.id, name.to_owned());
            world.users.retain(|user| user.is_me);
            world.room_furni.clear();
            world.room_bots.clear();
            world.room_pets.clear();
            world.selected = None;
            world.room.clone()
        };
        self.happens(RoomEntered { room, was_here: false });
        enter
    }

    /// Somebody enters the room: only their name, or a whole `User`.
    #[track_caller]
    pub fn enters(&mut self, who: impl Into<User>) -> User {
        let user = self.is_here(who);
        self.hears(Event::UserEntered(user.clone()));
        user
    }

    /// Somebody leaves the room.
    #[track_caller]
    pub fn leaves(&mut self, name: &str) {
        let user = self.user(name);
        self.world().users.retain(|other| other.index != user.index);
        self.world().gone.push(user.clone());
        self.hears(Event::UserLeft(user));
    }

    /// Somebody says something in the room. They are there from then on, if they were not.
    #[track_caller]
    pub fn says(&mut self, name: &str, text: &str) -> Line {
        self.speaks(name, text, Voice::Say)
    }

    /// Somebody shouts something in the room.
    #[track_caller]
    pub fn shouts(&mut self, name: &str, text: &str) -> Line {
        self.speaks(name, text, Voice::Shout)
    }

    /// Somebody whispers something to you.
    #[track_caller]
    pub fn whispers(&mut self, name: &str, text: &str) -> Line {
        self.speaks(name, text, Voice::Whisper)
    }

    /// Somebody is about to read a text, and it is given back as the plugin leaves it: `client.reads(ShownText::said("Pip", "hi"))`. With
    /// `TextPlace::PrivateMessage` it goes to `message_shown`.
    #[track_caller]
    pub fn reads(&mut self, text: ShownText) -> ShownText {
        let is_private = text.place == TextPlace::PrivateMessage;
        match self.hears(if is_private { Event::MessageShown(text.clone()) } else { Event::TextShown(text.clone()) }) {
            Event::TextShown(shown) | Event::MessageShown(shown) => shown,
            _ => text,
        }
    }

    /// Pip says something in the room and you click these words of it: `client.clicks_words("say :sit", ":sit")`. It fails when
    /// the plugin has not made them clickable.
    #[track_caller]
    pub fn clicks_words(&mut self, text: &str, words: &str) {
        self.clicks_words_with(ShownText::said(SPEAKER, text), words, Held::default());
    }

    /// You click these words of any text while some keys are held.
    #[track_caller]
    pub fn clicks_words_with(&mut self, text: ShownText, words: &str, held: Held) {
        let shown = self.reads(text);
        let chosen = if shown.is_cancelled() { &[][..] } else { &shown.clickable };
        let clickable: Vec<_> = chosen.iter().filter_map(|part| Some((part.start, shown.text.get(part.start..part.end)?))).collect();
        let Some(&(start, _)) = clickable.iter().find(|(_, part)| *part == words) else {
            let clickable: Vec<_> = clickable.iter().map(|(_, part)| part).collect();
            panic!("\"{words}\" cannot be clicked in \"{}\". What can be clicked: {clickable:?}", shown.text);
        };
        let ShownText { text, place, name, user_id, is_mine, .. } = shown;
        self.happens(WordsClicked { words: words.to_owned(), start, text, place, name, user_id, is_mine, held });
    }

    #[track_caller]
    fn speaks(&mut self, name: &str, text: &str, voice: Voice) -> Line {
        let known = self.world().user(name).cloned();
        let user = known.unwrap_or_else(|| self.is_here(name));
        self.happens(line_of(user, text, voice))
    }

    /// You are about to say something in the room. If the plugin lets it, everybody hears it. For the commands of the plugin use
    /// `command`.
    #[track_caller]
    pub fn say(&mut self, text: &str) -> Speech {
        self.speak(Speech::new(text.to_owned(), Voice::Say, String::new(), Bubble::Normal))
    }

    #[track_caller]
    pub(super) fn speak(&mut self, speech: Speech) -> Speech {
        let speech = self.happens(speech);
        if !speech.is_cancelled() {
            self.happens(line_of(self.me(), &speech.text, speech.voice));
        }
        speech
    }

    /// Somebody of the room starts to dance, or stops with `Dance::Stop`.
    #[track_caller]
    pub fn dances(&mut self, name: &str, dance: Dance) {
        let mut user = self.user(name);
        user.dance = dance;
        self.world().users.iter_mut().filter(|other| other.index == user.index).for_each(|other| other.dance = dance);
        self.happens(Danced { user, dance });
    }

    /// A friend comes to the hotel.
    #[track_caller]
    pub fn comes_online(&mut self, name: &str) {
        let friend = self.friend(name, true);
        self.hears(Event::FriendOnline(friend));
    }

    /// A friend leaves the hotel.
    #[track_caller]
    pub fn goes_offline(&mut self, name: &str) {
        let friend = self.friend(name, false);
        self.hears(Event::FriendOffline(friend));
    }

    #[track_caller]
    fn friend(&mut self, name: &str, is_online: bool) -> Friend {
        let known = self.world().friends.iter().any(|friend| friend.name == name);
        if !known {
            self.has_friend(name);
        }
        let mut world = self.world();
        let at = world.friends.iter().position(|friend| friend.name == name).expect("the friend is there since a moment ago");
        world.friends[at].is_online = is_online;
        world.friends[at].clone()
    }

    /// A friend sends you a private message.
    #[track_caller]
    pub fn writes(&mut self, name: &str, text: &str) -> PrivateMessage {
        let friend = self.friend(name, true);
        let message = PrivateMessage::new(friend.id, friend.id, friend.name, text.to_owned());
        match self.hears(Event::PrivateMessage(message.clone())) {
            Event::PrivateMessage(message) => message,
            _ => message,
        }
    }

    /// You are about to send a private message to a friend.
    #[track_caller]
    pub fn write_to(&mut self, name: &str, text: &str) -> PrivateMessage {
        let (friend, me) = (self.friend(name, true), self.me());
        let message = PrivateMessage::new(friend.id, me.id, me.name, text.to_owned());
        match self.hears(Event::SendPrivateMessage(message.clone())) {
            Event::SendPrivateMessage(message) => message,
            _ => message,
        }
    }

    /// You gain money, or spend it with a negative amount.
    #[track_caller]
    pub fn earns(&mut self, amount: i32, currency: Currency) {
        let before = self.world().money.get(currency.name()).copied().unwrap_or_default();
        self.has(before + amount, currency);
        self.happens(Payment { currency, before, now: before + amount });
    }
}
