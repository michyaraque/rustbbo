use crate::wire::{Reader, WireResult, Writer};

const THUMBNAIL: i32 = 1;
const GROUP: i32 = 2;
const ROOM_AD: i32 = 4;
const SHOW_OWNER: i32 = 8;
const ALLOW_PETS: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorMode {
    Open,
    Doorbell,
    Password,
    Invisible,
    NoobsOnly,
    FriendsOnly,
    Other(i32),
}

impl DoorMode {
    pub fn to_wire(self) -> i32 {
        match self {
            Self::Open => 0,
            Self::Doorbell => 1,
            Self::Password => 2,
            Self::Invisible => 3,
            Self::NoobsOnly => 4,
            Self::FriendsOnly => 7,
            Self::Other(v) => v,
        }
    }

    pub fn from_wire(v: i32) -> Self {
        match v {
            0 => Self::Open,
            1 => Self::Doorbell,
            2 => Self::Password,
            3 => Self::Invisible,
            4 => Self::NoobsOnly,
            7 => Self::FriendsOnly,
            other => Self::Other(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomGroup {
    pub id: i32,
    pub name: String,
    pub badge: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomAd {
    pub name: String,
    pub description: String,
    pub expires_in_min: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestRoom {
    pub id: i32,
    pub name: String,
    pub owner_id: i32,
    pub owner_name: String,
    pub door: DoorMode,
    pub users: i32,
    pub max_users: i32,
    pub description: String,
    pub trade_mode: i32,
    pub score: i32,
    pub ranking: i32,
    pub category: i32,
    pub tags: Vec<String>,
    pub thumbnail: Option<String>,
    pub group: Option<RoomGroup>,
    pub ad: Option<RoomAd>,
    pub show_owner: bool,
    pub allow_pets: bool,
}

impl GuestRoom {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, name, owner_id, owner_name) = (r.int()?, r.string()?, r.int()?, r.string()?);
        let (door, users, max_users, description) = (DoorMode::from_wire(r.int()?), r.int()?, r.int()?, r.string()?);
        let (trade_mode, score, ranking, category) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let tags = (0..r.int()?.max(0)).map(|_| r.string()).collect::<WireResult<_>>()?;
        let bits = r.int()?;
        let thumbnail = if bits & THUMBNAIL != 0 { Some(r.string()?) } else { None };
        let group = if bits & GROUP != 0 { Some(RoomGroup { id: r.int()?, name: r.string()?, badge: r.string()? }) } else { None };
        let ad =
            if bits & ROOM_AD != 0 { Some(RoomAd { name: r.string()?, description: r.string()?, expires_in_min: r.int()? }) } else { None };
        Ok(Self {
            id,
            name,
            owner_id,
            owner_name,
            door,
            users,
            max_users,
            description,
            trade_mode,
            score,
            ranking,
            category,
            tags,
            thumbnail,
            group,
            ad,
            show_owner: bits & SHOW_OWNER != 0,
            allow_pets: bits & ALLOW_PETS != 0,
        })
    }
}

impl GuestRoom {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).int(self.owner_id).str(&self.owner_name).int(self.door.to_wire());
        w.int(self.users).int(self.max_users).str(&self.description).int(self.trade_mode).int(self.score).int(self.ranking);
        w.int(self.category).int(self.tags.len() as i32);
        for tag in &self.tags {
            w.str(tag);
        }
        let flag = |on: bool, bit: i32| if on { bit } else { 0 };
        let bits = flag(self.thumbnail.is_some(), THUMBNAIL)
            | flag(self.group.is_some(), GROUP)
            | flag(self.ad.is_some(), ROOM_AD)
            | flag(self.show_owner, SHOW_OWNER)
            | flag(self.allow_pets, ALLOW_PETS);
        w.int(bits);
        if let Some(t) = &self.thumbnail {
            w.str(t);
        }
        if let Some(g) = &self.group {
            w.int(g.id).str(&g.name).str(&g.badge);
        }
        if let Some(a) = &self.ad {
            w.str(&a.name).str(&a.description).int(a.expires_in_min);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSearch {
    pub id: i32,
    pub code: String,
    pub filter: String,
    pub localization: String,
}

impl SavedSearch {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, code: r.string()?, filter: r.string()?, localization: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopLevelContext {
    pub code: String,
    pub quick_links: Vec<SavedSearch>,
}

pub fn parse_navigator_metadata(r: &mut Reader) -> WireResult<Vec<TopLevelContext>> {
    (0..r.int()?.max(0))
        .map(|_| {
            let code = r.string()?;
            let quick_links = (0..r.int()?.max(0)).map(|_| SavedSearch::parse(r)).collect::<WireResult<_>>()?;
            Ok(TopLevelContext { code, quick_links })
        })
        .collect()
}

pub fn parse_saved_searches(r: &mut Reader) -> WireResult<Vec<SavedSearch>> {
    (0..r.int()?.max(0)).map(|_| SavedSearch::parse(r)).collect()
}

pub fn parse_collapsed_categories(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0)).map(|_| r.string()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAction {
    None,
    ShowMore,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Rows,
    Tiles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultBlock {
    pub code: String,
    pub text: String,
    pub action: BlockAction,
    pub force_closed: bool,
    pub view: ViewMode,
    pub rooms: Vec<GuestRoom>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResults {
    pub code: String,
    pub filter: String,
    pub blocks: Vec<ResultBlock>,
}

pub fn parse_search_results(r: &mut Reader) -> WireResult<SearchResults> {
    let (code, filter) = (r.string()?, r.string()?);
    let blocks = (0..r.int()?.max(0))
        .map(|_| {
            let (code, text) = (r.string()?, r.string()?);
            let action = match r.int()? {
                1 => BlockAction::ShowMore,
                2 => BlockAction::Back,
                _ => BlockAction::None,
            };
            let force_closed = r.bool()?;
            let view = if r.int()? == 1 { ViewMode::Tiles } else { ViewMode::Rows };
            let rooms = (0..r.int()?.max(0)).map(|_| GuestRoom::parse(r)).collect::<WireResult<_>>()?;
            Ok(ResultBlock { code, text, action, force_closed, view, rooms })
        })
        .collect::<WireResult<_>>()?;
    Ok(SearchResults { code, filter, blocks })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestRoomResult {
    pub enter_room: bool,
    pub room: GuestRoom,
    pub forward: bool,
    pub staff_pick: bool,
    pub group_member: bool,
    pub all_muted: bool,
    pub moderation: RoomModeration,
    pub can_mute: bool,
    pub flood_sensitivity: i32,
    pub opening_connection: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoomModeration {
    pub who_can_mute: i32,
    pub who_can_kick: i32,
    pub who_can_ban: i32,
}

pub fn parse_guest_room_result(r: &mut Reader) -> WireResult<GuestRoomResult> {
    Ok(GuestRoomResult {
        enter_room: r.bool()?,
        room: GuestRoom::parse(r)?,
        forward: r.bool()?,
        staff_pick: r.bool()?,
        group_member: r.bool()?,
        all_muted: r.bool()?,
        moderation: RoomModeration { who_can_mute: r.int()?, who_can_kick: r.int()?, who_can_ban: r.int()? },
        can_mute: r.bool()?,
        flood_sensitivity: r.int()?,
        opening_connection: r.bool()?,
    })
}
