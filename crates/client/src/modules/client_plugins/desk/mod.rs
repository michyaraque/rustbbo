mod ai;
mod avatar;
mod tool_api;
mod chat;
mod classes;
mod client;
mod clipboard;
mod clock;
mod collectibles;
mod console;
mod floor_editor;
mod friend_bar;
mod friends;
mod games;
mod groups;
mod hotel;
mod inventory;
mod looks;
mod market;
mod me;
mod mood_light;
mod my_room;
mod navigator;
mod notifications;
mod packets;
mod pets;
mod progress;
mod purse;
mod random;
mod room;
mod scenery;
mod shop;
pub mod sounds;
mod storage;
mod theme;
pub mod things;
mod trade;
mod users;
mod view;
mod web;
mod windows;
mod wired;

use platform::clock::Instant;
use plugin_host::Package;
use plugins::api::{BarTab, Call};
use plugins::events::EventKind;
use plugins::phrases::Phrases;
use plugins::rhythm;
use plugins::wire;
use plugins::windows::Page;

pub use self::avatar::{pose_named, pose_of, tile_of};
pub use self::floor_editor::floor_change_of;
pub use self::games::snow_war_of;
pub use self::inventory::carried_by;
pub use self::looks::{colors_of, garments_of, set_gender};
pub use self::things::degrees;
pub use self::view::{level_of, show_of, zoom_of};
use super::changes::ChatChange;
use super::kept::{Charge, Kept};
use crate::host::Ctx;
use crate::modules::client_plugins::MOST_WISHES;
use crate::modules::client_plugins::theme::ThemeChange;
use crate::modules::client_plugins::variables::VariableChange;

const DROPPED: &str = "dropped: too many in a short time";

pub enum Wish {
    Theme(ThemeChange),
    FriendBar(Vec<BarTab>),
    Confirm {
        question: String,
    },
    Ask {
        question: String,
        first: String,
    },
    Show {
        window: String,
        shown: bool,
    },
    Close(Page),
    Chat(ChatChange),
    Variable(VariableChange),
    Wait {
        kind: EventKind,
        about: i32,
    },
    Untold(EventKind),
    Listen,
    Visit {
        address: String,
    },
}

pub struct Desk<'a, 'c> {
    ctx: &'a mut Ctx<'c>,
    kept: &'a mut Kept,
    package: &'a Package,
    phrases: &'a Phrases,
    pub wishes: Vec<Wish>,
}

fn short(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

impl<'a, 'c> Desk<'a, 'c> {
    pub fn new(ctx: &'a mut Ctx<'c>, package: &'a Package, phrases: &'a Phrases, kept: &'a mut Kept) -> Self {
        Self { ctx, package, phrases, kept, wishes: Vec::new() }
    }

    fn await_answer(&mut self, kind: EventKind, about: i32) {
        self.wishes.push(Wish::Wait { kind, about });
    }

    fn send_number(&mut self, name: &'static str, number: i32) {
        self.ctx.send(name, |w| {
            w.int(number);
        });
    }

    fn leaves_out(&mut self, call: &Call) -> bool {
        let is_left_out = self.kept.automation.is_asked() && self.kept.rhythm.is_some_and(|rhythm| !rhythm.allows(call));
        self.kept.has_left_out |= is_left_out;
        if let Some(rhythm) = self.kept.rhythm.filter(|_| is_left_out && self.kept.automation.explains()) {
            self.kept.diary.trouble(&self.package.about.id, &rhythm::explained(call, rhythm), self.ctx.time());
        }
        is_left_out
    }

    pub fn record_output(&mut self, text: &str) {
        self.ctx.state.plugin_tools.record_output(&self.package.about.id, text);
    }

    pub fn record_blocked(&mut self, why: &str) {
        self.ctx.state.plugin_tools.record_blocked(&self.package.about.id, why);
    }

    pub fn answer(&mut self, call: Call) -> Vec<u8> {
        if self.leaves_out(&call) {
            return wire::encode(&());
        }
        let watched = self.kept.diary.watches(&call).then(|| (call.clone(), Instant::now()));
        let before = self.ctx.bus.mark();
        let reply = call.answer(self);
        self.wishes.truncate(MOST_WISHES);
        let charge = self.kept.allowance.charge(self.ctx, before, &self.package.about.id);
        if let Some((call, start)) = watched {
            let answer = if charge == Charge::Dropped { DROPPED.to_owned() } else { call.told(&reply).unwrap_or_default() };
            self.kept.diary.called(&self.package.about.id, &call, &answer, (self.ctx.time(), start.elapsed()));
        }
        reply
    }
}
