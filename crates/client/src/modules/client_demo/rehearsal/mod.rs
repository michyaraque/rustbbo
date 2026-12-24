mod belongings;
mod people;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use assets::gamedata::Gamedata;

use self::people::People;
use super::messenger::{DemoMessenger, Presence};
use super::room::{DemoRoom, Sink};

pub const TERMINAL: &str = "plugin";

macro_rules! cues {
    ($($cue:ident = $name:literal, $words:literal, $help:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Cue {
            $($cue),*
        }

        impl Cue {
            pub const ALL: &'static [Self] = &[$(Self::$cue),*];

            pub fn name(self) -> &'static str {
                match self { $(Self::$cue => $name),* }
            }

            pub fn words(self) -> &'static str {
                match self { $(Self::$cue => $words),* }
            }

            pub fn help(self) -> &'static str {
                match self { $(Self::$cue => $help),* }
            }
        }
    };
}

cues! {
    Click = "click", "Pip", "You click on somebody or on a furni of the room";
    Select = "select", "Pip", "You see the information of somebody or of a furni of the room";
    Enter = "enter", "Pip", "Somebody enters the room";
    Leave = "leave", "Pip", "Somebody leaves the room";
    Say = "say", "Pip hello", "Somebody says something";
    Shout = "shout", "Pip hello", "Somebody shouts something";
    Whisper = "whisper", "Pip hello", "Somebody whispers something to you";
    Dance = "dance", "Pip", "Somebody starts to dance, or stops";
    Walk = "walk", "Pip", "Somebody takes a step";
    Sit = "sit", "Pip", "Somebody sits down, or stands up";
    Wave = "wave", "Pip", "Somebody waves the hand";
    Sign = "sign", "Pip 11", "Somebody holds a sign up";
    Effect = "effect", "Pip 4", "Somebody puts an effect on";
    Ring = "ring", "Pip", "Somebody rings at the door";
    Points = "points", "Pip 50", "A value of the wired of somebody changes";
    Type = "type", "Pip", "Somebody starts to write, or stops";
    Sleep = "sleep", "Pip", "Somebody falls asleep, or wakes up";
    Hold = "hold", "Pip", "Somebody takes something in the hand";
    Dress = "dress", "Pip", "Somebody changes their look and their motto";
    Rename = "rename", "Pip Leo", "Somebody changes their name";
    Respect = "respect", "Pip", "Somebody receives respect";
    Furni = "furni", "throne", "A furni appears in the room. With a tile behind, on top of what is there: `furni throne 4 7`";
    Change = "change", "", "The last furni changes its state";
    Remove = "remove", "", "The last furni goes away";
    Online = "online", "Alma", "A friend comes to the hotel";
    Offline = "offline", "Alma", "A friend leaves the hotel";
    Request = "request", "Pip", "Somebody asks to be your friend";
    Message = "message", "Alma hello", "A friend sends you a message";
    Invite = "invite", "Alma come", "A friend invites you to a room";
    Trade = "trade", "", "A trade opens";
    EndTrade = "endtrade", "", "The other one closes the trade";
    Pay = "pay", "50", "You receive credits, or lose them with a number below 0";
    Duckets = "duckets", "50", "You receive duckets";
    Gift = "gift", "throne", "A furni arrives to your inventory";
    Lose = "lose", "", "A furni leaves your inventory";
    Badge = "badge", "", "You receive a badge and an achievement";
    Task = "task", "", "You advance in a daily task and in a track of prizes";
    Quiz = "quiz", "", "Somebody asks the whole room a question";
    Vote = "vote", "Pip", "Somebody answers the question";
    EndQuiz = "endquiz", "", "The question is over";
    Poll = "poll", "", "The hotel offers a poll";
    Alert = "alert", "", "The hotel sends an alert to everybody";
    Moderator = "moderator", "", "A moderator tells you something";
    Notice = "notice", "", "The hotel shows a notification";
    Mute = "mute", "", "You have written too fast";
}

pub fn find(line: &str) -> Option<(Cue, &str)> {
    let (name, words) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    Cue::ALL.iter().copied().find(|cue| cue.name().eq_ignore_ascii_case(name)).map(|cue| (cue, words.trim()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Command(String),
    Cue(String),
}

#[derive(Debug, Default)]
struct Script {
    asked: VecDeque<String>,
    refused: VecDeque<Refusal>,
}

#[derive(Debug, Clone, Default)]
pub struct Cues(Arc<Mutex<Script>>);

impl Cues {
    fn script(&self) -> MutexGuard<'_, Script> {
        self.0.lock().expect("lock poisoned")
    }

    pub fn push(&self, line: &str) {
        self.script().asked.push_back(line.to_owned());
    }

    pub fn next(&self) -> Option<String> {
        self.script().asked.pop_front()
    }

    pub fn refuse(&self, refusal: Refusal) {
        self.script().refused.push_back(refusal);
    }

    pub fn refused(&self) -> Option<Refusal> {
        self.script().refused.pop_front()
    }
}

pub struct Stage<'a> {
    pub room: &'a mut DemoRoom,
    pub messenger: &'a mut DemoMessenger,
    pub trading: &'a mut super::trading::DemoTrading,
    pub progression: &'a mut super::progression::DemoProgression,
    pub catalog: &'a mut super::catalog::DemoCatalog,
    pub widgets: &'a mut super::room_widgets::DemoRoomWidgets,
}

pub struct Rehearsal {
    gamedata: Arc<Gamedata>,
    people: People,
    duckets: i32,
}

impl Rehearsal {
    pub fn new(gamedata: Arc<Gamedata>) -> Self {
        Self { gamedata, people: People::default(), duckets: belongings::DUCKETS }
    }

    pub fn enter_room(&mut self) {
        self.people.move_on();
    }

    pub fn play(&mut self, out: &mut impl Sink, stage: &mut Stage, cue: Cue, words: &str) -> Result<(), String> {
        match cue {
            Cue::Click | Cue::Select => Err("only the client can click".into()),
            Cue::Enter => self.people.enter(out, stage.room, words),
            Cue::Leave => self.people.leave(out, words),
            Cue::Say => self.people.speak(out, stage.room, "Chat", words),
            Cue::Shout => self.people.speak(out, stage.room, "Shout", words),
            Cue::Whisper => self.people.speak(out, stage.room, "Whisper", words),
            Cue::Dance => self.people.dance(out, stage.room, words),
            Cue::Walk => self.people.walk(out, stage.room, words),
            Cue::Sit => self.people.sit(out, stage.room, words),
            Cue::Wave => self.people.wave(out, stage.room, words),
            Cue::Sign => self.people.sign(out, stage.room, words),
            Cue::Effect => self.people.glow(out, stage.room, words),
            Cue::Ring => people::ring(out, words),
            Cue::Points => self.people.score(out, stage.room, words),
            Cue::Type => self.people.write(out, stage.room, words),
            Cue::Sleep => self.people.sleep(out, stage.room, words),
            Cue::Hold => self.people.hold(out, stage.room, words),
            Cue::Dress => self.people.dress(out, stage.room, words),
            Cue::Rename => self.people.rename(out, stage.room, words),
            Cue::Respect => self.people.respect(out, stage.room, words),
            Cue::Request => self.people.ask_as_friend(out, words),
            Cue::Furni => self.appear(out, stage.room, words),
            Cue::Change => stage.room.furni.len().checked_sub(1).map_or(Ok(()), |last| stage.room.use_furni(out, belongings::number(last))),
            Cue::Remove => stage.room.furni.len().checked_sub(1).map_or(Ok(()), |last| stage.room.pickup(out, belongings::number(last))),
            Cue::Online => stage.messenger.turn(out, words, Presence::Online),
            Cue::Offline => stage.messenger.turn(out, words, Presence::Offline),
            Cue::Message => stage.messenger.receive(out, words),
            Cue::Invite => stage.messenger.invite(out, words),
            Cue::Trade => stage.trading.command(out, stage.room, super::trading::TRADE_COMMAND).map(drop),
            Cue::EndTrade => stage.trading.leave(out),
            Cue::Pay => {
                stage.catalog.credits = (stage.catalog.credits + belongings::amount(words)).max(0);
                stage.catalog.send_balance(out)
            }
            Cue::Duckets => self.earn_duckets(out, words),
            Cue::Gift => self.give(out, stage.room, words),
            Cue::Lose => belongings::lose(out, stage.room),
            Cue::Badge => super::notices::command(out, ":badge").map(drop),
            Cue::Task => stage.progression.command(out, super::progression::PROGRESS_COMMAND).map(drop),
            Cue::Quiz => stage.widgets.command(out, ":quiz").map(drop),
            Cue::Vote => self.people.vote(out, stage.room, stage.widgets, words),
            Cue::EndQuiz => stage.widgets.command(out, ":quizend").map(drop),
            Cue::Poll => stage.widgets.command(out, ":poll").map(drop),
            Cue::Alert => out.send("Broadcast", |w| {
                w.str("This is an invented alert of the demo hotel.");
            }),
            Cue::Moderator => super::notices::command(out, ":alert").map(drop),
            Cue::Notice => belongings::notice(out),
            Cue::Mute => super::notices::command(out, ":flood").map(drop),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cue_is_its_name_and_the_rest_are_its_words() {
        assert_eq!(find(" say Pip  hello there "), Some((Cue::Say, "Pip  hello there")));
        assert_eq!((find("MUTE"), find("nothing"), find("")), (Some((Cue::Mute, "")), None, None));
    }

    #[test]
    fn no_two_cues_are_written_alike() {
        for cue in Cue::ALL {
            assert_eq!(find(cue.name()), Some((*cue, "")), "{cue:?}");
        }
    }
}
