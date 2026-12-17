use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HabbiconState {
    #[default]
    NotOwned,
    Claimable,
    Owned,
    Favourited,
    Purchasable,
    Reward,
    Unknown(i32),
}

impl HabbiconState {
    pub fn from_wire(value: i32) -> Self {
        match value {
            0 => Self::NotOwned,
            1 => Self::Claimable,
            2 => Self::Owned,
            3 => Self::Favourited,
            4 => Self::Purchasable,
            5 => Self::Reward,
            other => Self::Unknown(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::NotOwned => 0,
            Self::Claimable => 1,
            Self::Owned => 2,
            Self::Favourited => 3,
            Self::Purchasable => 4,
            Self::Reward => 5,
            Self::Unknown(other) => other,
        }
    }

    pub fn is_stored(self) -> bool {
        matches!(self, Self::Claimable | Self::Owned | Self::Favourited)
    }

    pub fn is_owned(self) -> bool {
        matches!(self, Self::Owned | Self::Favourited)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HabbiconData {
    pub habbicon_id: i32,
    pub name: String,
    pub collection_id: i32,
    pub state: HabbiconState,
    pub price_credits: i32,
    pub price_activity_points: i32,
    pub activity_point_type: i32,
}

impl HabbiconData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            habbicon_id: r.int()?,
            name: r.string()?,
            collection_id: r.int()?,
            state: HabbiconState::from_wire(r.int()?),
            price_credits: r.int()?,
            price_activity_points: r.int()?,
            activity_point_type: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.habbicon_id).str(&self.name).int(self.collection_id).int(self.state.to_wire());
        w.int(self.price_credits).int(self.price_activity_points).int(self.activity_point_type);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HabbiconCollection {
    pub collection_id: i32,
    pub name: String,
    pub completed: bool,
    pub reward_habbicon_id: i32,
    pub reward_state: HabbiconState,
    pub price_credits: i32,
    pub price_activity_points: i32,
    pub activity_point_type: i32,
    pub habbicons: Vec<HabbiconData>,
}

impl HabbiconCollection {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (collection_id, name, completed) = (r.int()?, r.string()?, r.bool()?);
        let (reward_habbicon_id, reward_state) = (r.int()?, HabbiconState::from_wire(r.int()?));
        let (price_credits, price_activity_points, activity_point_type) = (r.int()?, r.int()?, r.int()?);
        let habbicons = (0..r.int()?.max(0)).map(|_| HabbiconData::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self {
            collection_id,
            name,
            completed,
            reward_habbicon_id,
            reward_state,
            price_credits,
            price_activity_points,
            activity_point_type,
            habbicons,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.collection_id).str(&self.name).bool(self.completed).int(self.reward_habbicon_id).int(self.reward_state.to_wire());
        w.int(self.price_credits).int(self.price_activity_points).int(self.activity_point_type).int(self.habbicons.len() as i32);
        for habbicon in &self.habbicons {
            habbicon.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HabbiconShopData {
    pub collections: Vec<HabbiconCollection>,
}

impl HabbiconShopData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { collections: (0..r.int()?.max(0)).map(|_| HabbiconCollection::parse(r)).collect::<WireResult<_>>()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.collections.len() as i32);
        for collection in &self.collections {
            collection.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UserHabbicon {
    pub habbicon_id: i32,
    pub state: HabbiconState,
}

impl UserHabbicon {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { habbicon_id: r.int()?, state: HabbiconState::from_wire(r.int()?) })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.habbicon_id).int(self.state.to_wire());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserHabbicons {
    pub habbicons: Vec<UserHabbicon>,
    pub recent: Vec<i32>,
}

impl UserHabbicons {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let habbicons = (0..r.int()?.max(0)).map(|_| UserHabbicon::parse(r)).collect::<WireResult<_>>()?;
        let recent = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        Ok(Self { habbicons, recent })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.habbicons.len() as i32);
        for habbicon in &self.habbicons {
            habbicon.write(w);
        }
        w.int(self.recent.len() as i32);
        for id in &self.recent {
            w.int(*id);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomUseHabbicon {
    pub room_index: i32,
    pub habbicon_id: i32,
}

impl RoomUseHabbicon {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_index: r.int()?, habbicon_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_index).int(self.habbicon_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round<T>(write: impl FnOnce(&mut Writer), parse: impl FnOnce(&mut Reader) -> WireResult<T>) -> T {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        write(&mut w);
        w.finish();
        let mut r = Reader::new(&buf[6..]);
        let value = parse(&mut r).unwrap();
        assert_eq!(r.remaining(), 0);
        value
    }

    #[test]
    fn shop_data_round_trips_collections_and_entries() {
        let shop = HabbiconShopData {
            collections: vec![HabbiconCollection {
                collection_id: 4,
                name: "demo_set".into(),
                completed: false,
                reward_habbicon_id: 90,
                reward_state: HabbiconState::Reward,
                price_credits: 12,
                price_activity_points: 0,
                activity_point_type: 5,
                habbicons: vec![HabbiconData {
                    habbicon_id: 41,
                    name: "demo_smile".into(),
                    collection_id: 4,
                    state: HabbiconState::Owned,
                    price_credits: 3,
                    price_activity_points: 7,
                    activity_point_type: 5,
                }],
            }],
        };
        assert_eq!(round(|w| shop.write(w), HabbiconShopData::parse), shop);
    }

    #[test]
    fn user_habbicons_keep_states_and_recent_order() {
        let user = UserHabbicons {
            habbicons: vec![
                UserHabbicon { habbicon_id: 3, state: HabbiconState::Favourited },
                UserHabbicon { habbicon_id: 8, state: HabbiconState::Claimable },
            ],
            recent: vec![8, 3],
        };
        assert_eq!(round(|w| user.write(w), UserHabbicons::parse), user);
        assert!(HabbiconState::Claimable.is_stored() && !HabbiconState::Claimable.is_owned());
        assert_eq!(HabbiconState::from_wire(9), HabbiconState::Unknown(9));
    }

    #[test]
    fn room_use_reads_index_then_id() {
        let used = round(
            |w| {
                w.int(2).int(55);
            },
            RoomUseHabbicon::parse,
        );
        assert_eq!(used, RoomUseHabbicon { room_index: 2, habbicon_id: 55 });
    }
}
