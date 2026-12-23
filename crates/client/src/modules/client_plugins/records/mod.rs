pub mod collectibles;
mod fragments;
pub mod inventory;
pub mod market;
pub mod my_room;
pub mod navigator;
pub mod progress;
pub mod purse;
pub mod shop;
pub mod trade;

use std::hash::{DefaultHasher, Hash, Hasher};

use plugins::events::Event;
use plugins::permission::Permission;
use proto::messages::{ConcurrentUsersGoal, RoomDimmerPresets, RoomSettingsData};
use proto::wire::{Reader, WireResult};

use self::collectibles::Collectibles;
use self::inventory::Inventory;
use self::market::Market;
use self::progress::Progress;
use self::purse::Purse;
use self::trade::Trade;
use crate::host::State;

/// What the hotel has said about the things plugins ask for. Only what some plugin can see is written down.
#[derive(Default)]
pub struct Records {
    pub online: Option<i32>,
    pub inventory: Option<Inventory>,
    pub collectibles: Option<Collectibles>,
    pub trade: Option<Trade>,
    pub purse: Option<Purse>,
    market: Option<Market>,
    pub progress: Option<Progress>,
    pub favourites: Vec<i32>,
    pub can_like: bool,
    /// The settings a plugin asked for, to save them with what it does not see.
    pub room_settings: Option<RoomSettingsData>,
}

/// A number for what is asked, to know its answer.
pub fn about(asked: &impl Hash) -> i32 {
    let mut hasher = DefaultHasher::new();
    asked.hash(&mut hasher);
    (hasher.finish() >> 33) as i32
}

fn keep<T: Default>(record: &mut Option<T>, is_needed: bool) {
    if is_needed {
        record.get_or_insert_default();
    } else {
        *record = None;
    }
}

impl Records {
    /// Forgets what no plugin can see any more.
    pub fn watch(&mut self, is_needed: impl Fn(Permission) -> bool) {
        keep(&mut self.inventory, is_needed(Permission::Inventory));
        keep(&mut self.collectibles, is_needed(Permission::Inventory));
        keep(&mut self.trade, is_needed(Permission::SeeTrade));
        keep(&mut self.purse, is_needed(Permission::Purse));
        keep(&mut self.market, is_needed(Permission::Shop));
        keep(&mut self.progress, is_needed(Permission::Progress));
    }

    /// Writes down a message that arrives and what it means.
    pub fn hear(&mut self, state: &State, name: &str, body: &[u8], happened: &mut Vec<Event>) {
        if let Err(e) = self.write_down(state, name, body, happened) {
            log::warn!("{name} is not told to the plugins: {e}");
        }
    }

    /// Writes down what is asked to the hotel, for the answers that do not say it.
    pub fn sent(&mut self, name: &str, body: &[u8]) {
        self.can_like &= name != "RateFlat";
        if let Some(market) = &mut self.market
            && let Err(e) = market.sent(name, &mut Reader::new(body))
        {
            log::warn!("{name} is not understood: {e}");
        }
    }

    /// What a message answers and about what, when it is one of those plugins ask for.
    pub fn answer(&mut self, state: &State, name: &str, body: &[u8]) -> Option<(i32, Event)> {
        let reader = || Reader::new(body);
        let found = match name {
            "RoomSettingsData" => RoomSettingsData::parse(&mut reader()).map(|data| {
                let answer = (data.room_id, my_room::settings(&data).into());
                self.room_settings = Some(data);
                Some(answer)
            }),
            "RoomDimmerPresets" => {
                RoomDimmerPresets::parse(&mut reader()).map(|found| Some((found.item_id, my_room::moods(&found).into())))
            }
            "CatalogIndex" | "CatalogPage" => shop::answer(state, name, &mut reader()),
            "Achievements" | "Quests" | "DailyTasksActiveList" => progress::answer(state, name, &mut reader()),
            "NftCollections" => self.collectibles.as_ref()?.answer(state, name, &mut reader()),
            navigator::RESULTS => navigator::answer(name, &mut reader()),
            _ => self.market.as_mut()?.answer(state, name, &mut reader()),
        };
        found.unwrap_or_else(|e| {
            log::warn!("{name} is not told to the plugins: {e}");
            None
        })
    }

    fn mark_favourites(&mut self, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "Favourites" => {
                r.int()?;
                self.favourites = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
            }
            "FavouriteChanged" => {
                let room = r.int()?;
                self.favourites.retain(|favourite| *favourite != room);
                if r.bool()? {
                    self.favourites.push(room);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn write_down(&mut self, state: &State, name: &str, body: &[u8], happened: &mut Vec<Event>) -> WireResult<()> {
        let reader = || Reader::new(body);
        if name == "ConcurrentUsersGoalProgress" {
            self.online = Some(ConcurrentUsersGoal::parse(&mut reader())?.user_count);
        }
        if name == "RoomRating" {
            let mut r = reader();
            r.int()?;
            self.can_like = r.bool()?;
        }
        self.mark_favourites(name, &mut reader())?;
        if let Some(inventory) = &mut self.inventory {
            inventory.hear(state, name, &mut reader(), happened)?;
        }
        if let Some(collectibles) = &mut self.collectibles {
            collectibles.hear(name, &mut reader())?;
        }
        if let Some(trade) = &mut self.trade {
            trade.hear(state, name, &mut reader(), happened)?;
        }
        if let Some(purse) = &mut self.purse {
            purse.hear(state, name, &mut reader(), happened)?;
        }
        if let Some(progress) = &mut self.progress {
            progress.hear(state, name, &mut reader(), happened)?;
        }
        Ok(())
    }
}
